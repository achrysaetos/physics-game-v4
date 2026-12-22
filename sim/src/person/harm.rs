//! What injuries do to a person: weakened muscles, lost blood, lost breath, lost consciousness, and the
//! blood that shows. Also breathing, because effort and injury change it.
use super::*;
use crate::damage::{place, Mark, MARK_SMEAR};
use crate::events::*;
use crate::specks::{Speck, BLOOD};
use failure::body::{blunt, wound, Anatomy, Axis, Site, Vital, Wound};
use failure::{Bullet, Exit, Hit, Material as Stuff, Outcome, Response};

/// Seconds between updates.
const EVERY: f64 = 0.01;
/// Time constant of the numbness round a wound, s.
const NUMB: f64 = 30.0;
/// Share of a stopped bullet's energy that body armour passes on to the body behind it.
const BEHIND_ARMOUR: f64 = 0.14;

/// What a place that shows blood is: a hole a bullet went in or came out by, or a palm that has blood on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Entry, Exit, Palm }

/// A hole in clothes and skin, or in a vest alone, or blood on a hand from one.
#[derive(Clone, Debug)]
pub struct Opening {
    pub kind: Kind,
    pub seg: usize,
    /// In the segment's own space.
    pub at: V3,
    pub n: V3,
    pub radius: f64,
    /// mL that have come out here, and mL/min that still want to.
    pub lost: f64,
    pub flow: f64,
    pub born: u64,
    pub seed: f64,
    drop: f64,
    wiped: V3,
}

/// A place that hurts: where something went in, came out, or was stopped by a vest.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub seg: usize,
    /// In the segment's own space.
    pub at: V3,
    pub n: V3,
    /// Which entry of `Harm::record` made it, and mL/min that come out here.
    pub wound: usize,
    pub flow: f64,
}

#[derive(Clone, Copy, Debug)]
struct Shock { joint: usize, axis: usize, up: bool, amount: f64, born: u64 }

#[derive(Clone, Debug)]
pub struct Harm {
    inside: Arc<Anatomy>,
    pub openings: Vec<Opening>,
    /// Every wound as it happened, with its tick.
    pub record: Vec<(u64, Arc<Wound>)>,
    pub spots: Vec<Spot>,
    /// Permanent share of strength left per joint and direction.
    left: [[V3; 2]; JOINTS],
    shock: Vec<Shock>,
    grip_left: [f64; 2],
    grip_shock: [(f64, u64); 2],
    /// mL gone, inside and out, and total mL/min.
    pub lost: f64,
    pub flow: f64,
    pub heart: bool,
    pub brain: bool,
    lungs: f64,
    pub winded: f64,
    pub pain: f64,
    /// What the pain settles to after the first of it.
    ache: f64,
    pub effort: f64,
    /// Blood pressure and the oxygen left in the brain, 1 normal.
    pub pressure: f64,
    pub oxygen: f64,
    /// 1 awake to 0 out.
    pub awake: f64,
    /// The breath they are on, and how much of the first gasping after a hit is left.
    breath: Breath,
    fresh: f64,
    /// Set by whoever knows what they feel, 0 to 1.
    pub fright: f64,
    /// Flow in L/s, out is positive.
    pub air: f64,
    /// Litres in the lungs above what rests there.
    pub fill: f64,
    /// For how much longer the throat stays shut, s.
    hold: f64,
    rng: Rng,
}

/// One breath: how far it has got, in, out and the rest after it, all in s. `litres` go in, or out once it turns.
#[derive(Clone, Copy, Debug)]
struct Breath { at: f64, inn: f64, out: f64, rest: f64, litres: f64, turned: bool, snag: Option<(f64, f64)> }

impl Breath {
    fn over(&self) -> bool { self.at >= self.inn + self.out + self.rest }

    /// L/s at this moment, out is positive.
    fn flow(&self) -> f64 {
        if self.at < self.inn { -self.litres / self.inn * swell(self.at / self.inn, 0.20) }
        else if self.at < self.inn + self.out { self.litres / self.out * swell((self.at - self.inn) / self.out, 0.12) } else { 0.0 }
    }
}

fn ease(a: f64, b: f64, x: f64) -> f64 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// Air flows quickly at once, evenly, then runs out. Mean 1 over `u` 0 to 1, up at `rise`.
fn swell(u: f64, rise: f64) -> f64 {
    ease(0.0, rise, u) * exp(-(u - 0.55).max(0.0) / 0.45) * (1.0 - ease(0.92, 1.0, u)) / (0.82 - 0.5 * rise)
}

impl Harm {
    pub fn new(def: &PersonDef, id: u32) -> Self {
        let mut joint = [V3::ZERO; SEGS];
        let mut tip = [V3::ZERO; SEGS];
        let mut boxes = [(V3::ZERO, V3::ZERO); SEGS];
        for s in 0..SEGS {
            joint[s] = def.joint(s);
            tip[s] = def.tip(s);
            let (mut lo, mut hi) = (V3::splat(1e9), V3::splat(-1e9));
            for p in &def.hulls[NAMES[s]] { let p = arr(*p) - joint[s]; lo = lo.min(p); hi = hi.max(p); }
            boxes[s] = (lo, hi);
        }
        let mut rng = Rng::new(id as u64 * 104_729 + 5 + std::env::var("BR").map_or(0, |x| x.parse::<u64>().unwrap()));
        Harm {
            inside: Arc::new(Anatomy::new(&joint, &tip, &boxes)), openings: vec![], record: vec![], spots: vec![], left: [[V3::ONE; 2]; JOINTS], shock: vec![],
            grip_left: [1.0; 2], grip_shock: [(0.0, 0); 2], lost: 0.0, flow: 0.0, heart: false, brain: false, lungs: 1.0, winded: 0.0, pain: 0.0, ache: 0.0, effort: 0.08,
            pressure: 1.0, oxygen: 1.0, awake: 1.0, breath: Breath { at: 0.0, inn: 0.0, out: 0.0, rest: 4.0 * rng.f(), litres: 0.0, turned: true, snag: None },
            fresh: 0.0, fright: 0.0, air: 0.0, fill: 0.0, hold: 0.0, rng,
        }
    }

    pub fn hurt(&self) -> bool { !self.record.is_empty() }

    /// Share of grip strength left in the left and right hand.
    pub fn grip(&self, tick: u64, h: f64) -> [f64; 2] {
        [0, 1].map(|i| { let (a, t) = self.grip_shock[i]; self.grip_left[i] * (1.0 - a * exp(-(tick.saturating_sub(t) as f64) * h / NUMB)) })
    }

    fn take(&mut self, tick: u64, w: &Wound) {
        for e in &w.effects {
            let up = e.toward > 0.0;
            let k = match e.axis {
                Axis::Flex => 0,
                Axis::Side => 1,
                Axis::Twist => 2,
                Axis::Grip => {
                    let i = if e.joint == HAND_R { 1 } else { 0 };
                    self.grip_left[i] *= 1.0 - e.loss;
                    if e.shock > self.grip_shock[i].0 { self.grip_shock[i] = (e.shock, tick); }
                    continue;
                }
            };
            if e.joint == 0 { continue; }
            self.left[e.joint - 1][up as usize][k] *= 1.0 - e.loss;
            self.shock.push(Shock { joint: e.joint - 1, axis: k, up, amount: e.shock, born: tick });
        }
        let mut dead = |from: usize, to: usize| for j in from..to { self.left[j - 1] = [V3::ZERO; 2]; };
        for v in &w.vitals {
            match v {
                Vital::Brain => self.brain = true,
                Vital::Heart => self.heart = true,
                Vital::Lung(_) => self.lungs *= 0.6,
                Vital::Airway => self.lungs *= 0.45,
                Vital::Cord { arms } => {
                    dead(14, 22);
                    if *arms { dead(6, 14); self.grip_left = [0.0; 2]; }
                }
            }
        }
        self.flow += w.flow;
        self.pain = self.pain.max(w.pain);
        self.ache = self.ache.max(w.pain * if w.entry > 0.0 { 0.8 } else { 0.2 });
        self.winded = (self.winded + w.winded).min(1.0);
        // The throat shuts on whatever is in the lungs, and what is there comes out first.
        if w.pain > 0.15 || w.winded > 0.0 {
            self.hold = self.hold.max(2.6 * w.winded).max((0.2 + 0.6 * w.pain) * self.rng.range(0.6, 1.4));
            self.breath = Breath { at: 0.0, inn: 0.0, out: self.rng.range(0.22, 0.5), rest: 0.0, litres: self.fill.max(0.1), turned: true, snag: None };
            self.fresh = self.fresh.max((1.6 * w.pain).max(w.winded).min(1.0));
        }
    }

    /// The next breath. At rest one is much like another; pain, fright and work make them uneven.
    fn inhale(&mut self) -> Breath {
        let upset = (self.pain * self.awake).max(self.winded).max(0.6 * self.fright);
        let uneven = if self.awake < 0.3 { 0.45 } else { (0.05 + 0.3 * (self.effort - 0.2).max(0.0) + 0.35 * upset).min(0.45) };
        let mut vary = |by: f64| exp(by * self.rng.normal().clamp(-2.0, 2.0));
        let (pace, depth, pause) = (vary(uneven), vary(uneven), vary(2.0 * uneven));
        let rate = (13.0 + 24.0 * self.effort + 10.0 * self.winded + 14.0 * self.pain.max(0.75 * self.fright)) * if self.awake < 0.3 { 0.35 } else { 1.0 };
        let long = 60.0 / rate * pace * (1.0 - 0.6 * self.fresh);
        // A longer breath is a deeper one.
        let litres = (0.5 + 1.6 * self.effort) * (0.5 + 0.5 * self.lungs) * (1.0 - 0.35 * self.pain) * depth * pace.sqrt() * (1.0 - 0.4 * self.fresh);
        let rest = 0.18 * (1.0 - self.effort);
        let inn = 0.38 * long;
        let snag = (self.rng.f() < 0.3 * upset * self.awake).then(|| (inn * self.rng.range(0.25, 0.75), self.rng.range(0.1, 0.4)));
        Breath { at: 0.0, inn, out: (0.62 - rest) * long, rest: rest * long * pause, litres, turned: false, snag }
    }

    pub fn pallor(&self) -> f64 { ((self.lost / 1600.0).min(1.0) * 0.7 + 0.5 * (1.0 - self.pressure)).min(1.0) }
}

/// Skin closes round a small hole, over a trunk more than over a limb: most of what is lost stays inside. But a hole that meets no
/// vessel with a name still cuts hundreds without one, in skin and muscle. mL/min.
fn outward(flow: f64, seg: usize) -> f64 {
    let free = match seg { 0..=3 | 6 | 10 => 24.0, 4 | HEAD => 200.0, _ => 45.0 };
    let flow = if flow > free { (free * flow).sqrt() } else { flow };
    (flow * flow + 30.0 * 30.0).sqrt()
}

/// The panels of a vest end below the collar bones: over the shoulders run straps.
fn armoured(def: &PersonDef, seg: usize, at: V3) -> bool { def.armor.iter().any(|a| a == NAMES[seg]) && !(NAMES[seg] == "chest" && at.y > 0.04) }

/// A bullet arrives at one segment of a person.
#[allow(clippy::too_many_arguments)]
pub fn shot(w: &mut World, person: usize, seg: usize, c: u32, b: &Bullet, normal: V3, inside: bool, rng: &mut failure::Rng) -> Response {
    let tick = w.tick;
    let p = &w.people[person];
    let body = p.seg[seg];
    let (pos, rot) = (w.origin(body), w.kin[body as usize].q);
    let dir = b.vel.normalize();
    let anatomy = p.harm.inside.clone();
    let mut b = b.clone();
    let mut before = None;
    if !inside && armoured(&p.def, seg, rot.inverse() * (b.pos - pos)) {
        let r = failure::hit(&b, &Hit::new(b.pos, normal, Stuff::Kevlar), &|_, d: V3| Some(Exit { dist: 0.0075 / d.dot(normal).abs().max(0.2), normal: -normal }), rng);
        match (&r.outcome, &r.bullet) {
            (Outcome::Through { .. }, Some(x)) => { let at = b.pos; b = x.clone(); b.pos = at; before = Some(r); }
            _ => {
                let site = Site { anatomy: &anatomy, segment: seg, pos, rot, from_inside: false, to_inside: false };
                let hurt = blunt(BEHIND_ARMOUR * (r.energy.before - r.energy.bullet), &site);
                tell(w, person, seg, &hurt, b.pos, normal);
                let harm = &mut w.people[person].harm;
                let (at, n) = (rot.inverse() * (b.pos - pos), rot.inverse() * normal);
                harm.spots.push(Spot { seg, at, n, wound: harm.record.len(), flow: 0.0 });
                harm.openings.push(Opening { kind: Kind::Entry, seg, at, n, radius: 0.0045, lost: 0.0, flow: 0.0, born: tick, seed: rng.f(), drop: 0.0, wiped: V3::splat(1e9) });
                harm.record.push((tick, Arc::new(hurt.clone())));
                harm.take(tick, &hurt);
                return r;
            }
        }
    }
    let out = w.ray_out(c, b.pos + dir * 1e-5, dir).map_or(b.pos, |x| b.pos + dir * (x.0 + 2e-4));
    let to_inside = p.seg.iter().any(|&o| o != body && w.bodies[o as usize].colliders.iter().any(|&k| {
        let col = &w.colliders[k as usize];
        col.shape.contains_point(&(crate::contact::body_pose(&w.kin[o as usize]) * col.local), out)
    }));
    let site = Site { anatomy: &anatomy, segment: seg, pos, rot, from_inside: inside, to_inside };
    let (mut r, hurt) = { let w = &*w; wound(&b, &Hit::new(b.pos, normal, Stuff::Skin), &site, &|o, d| w.exit(c, o, d), rng) };
    tell(w, person, seg, &hurt, b.pos, normal);
    let back = rot.inverse();
    let holes = (hurt.entry > 0.0) as u32 + (hurt.exit > 0.0) as u32;
    let end = r.bullet.as_ref().map_or(b.pos, |x| x.pos);
    let harm = &mut w.people[person].harm;
    let wound = harm.record.len();
    let mut open = |kind: Kind, at: V3, n: V3, radius: f64| {
        let (at, n, flow) = (back * (at - pos), back * n, outward(hurt.flow_out / holes.max(1) as f64, seg));
        harm.spots.push(Spot { seg, at, n, wound, flow });
        harm.openings.push(Opening { kind, seg, at, n, radius, lost: 0.0, flow, born: tick, seed: rng.f(), drop: 0.0, wiped: V3::splat(1e9) });
    };
    if hurt.entry > 0.0 { open(Kind::Entry, b.pos, normal, hurt.entry); }
    if hurt.exit > 0.0 { open(Kind::Exit, end, dir, hurt.exit); }
    harm.record.push((tick, Arc::new(hurt.clone())));
    harm.take(tick, &hurt);
    if let Some(a) = before {
        // Both the vest and the flesh behind it took momentum at nearly the same point.
        r.impulse += a.impulse;
        r.twist += a.twist;
        r.energy.before = a.energy.before;
        r.grains.extend(a.grains);
    }
    r
}

fn tell(w: &mut World, person: usize, seg: usize, x: &Wound, at: V3, n: V3) {
    let skin = Stuff::Skin as u16;
    w.events.push(Event::new(WOUND, w.tick, person as u32, 0, skin, skin, at, n, [seg as f64, x.energy, x.depth, x.left as u32 as f64]));
}

impl Person {
    /// The slow consequences of injury and effort, a hundred times a second.
    pub(super) fn suffer(&mut self, w: &mut World) {
        let h = w.rates.h;
        let every = (EVERY / h).round() as u64;
        if (w.tick + self.id as u64 * 13) % every != 0 { return; }
        let dt = every as f64 * h;
        self.breathe(w, dt);
        let (fear, bang) = self.instinct.as_ref().map_or((0.0, (0, 0.0)), |d| (d.fear, d.bang));
        self.mien.start(bang.0, bang.1);
        self.mien.update(&self.harm, fear, w.kin[self.seg[CHEST] as usize].v, w.tick, h);
        if !self.harm.hurt() && self.stand == [1.0; 2] { return; }
        let g = &mut self.harm;

        for j in 0..JOINTS {
            let (mut neg, mut pos) = (g.left[j][0], g.left[j][1]);
            for s in g.shock.iter().filter(|s| s.joint == j) {
                let k = 1.0 - s.amount * exp(-((w.tick - s.born) as f64) * h / NUMB);
                if s.up { pos[s.axis] *= k } else { neg[s.axis] *= k }
            }
            // Only what straightens the leg is let go.
            if j >= 13 { let k = self.stand[(j >= 17) as usize]; let k = if matches!(j, 14 | 18) { k } else { k.max(self.push) }; neg.x *= k; neg.y *= k; pos.y *= k; }
            self.muscles[j].cap_neg = neg;
            self.muscles[j].cap_pos = pos;
        }

        let volume = 70.0 * self.def.mass;
        let gone = g.lost / volume;
        g.lost += g.flow / 60.0 * dt * g.pressure * (1.0 - gone).max(0.0);
        let want = if g.heart { 0.12 } else { 1.0 - 0.9 * ease(0.18, 0.45, gone) };
        g.pressure += (want - g.pressure) * dt / if g.heart { 1.8 } else { 4.0 };
        let feed = (g.pressure - 0.45) / 0.55 * (0.4 + 0.6 * g.lungs);
        g.oxygen = (g.oxygen + dt * if feed > 0.0 { 0.3 * feed } else { feed / 6.5 }).clamp(0.0, 1.0);
        let awake = if g.brain { 0.0 } else { ease(0.12, 0.5, g.oxygen) };
        // Once out, nobody comes round here.
        g.awake = if awake < g.awake { (g.awake - dt / if g.brain { 0.04 } else { 0.6 }).max(awake) } else { g.awake };
        g.pain += (g.ache - g.pain) * dt / 5.0;
        g.ache = (g.ache - dt * 0.004).max(0.0);
        g.winded = (g.winded - dt / 9.0).max(0.0);
        self.vigor = (1.0 - 0.55 * ease(0.08, 0.35, gone)) * (1.0 - 0.45 * g.winded) * (1.0 - 0.35 * (1.0 - g.pressure));
        let tone = g.awake;
        if tone != self.tone && tone < self.tone { self.set_tone(w, tone); }
        self.bleed(w, dt);
    }

    fn bleed(&mut self, w: &mut World, dt: f64) {
        let g = &mut self.harm;
        let press = g.pressure;
        let first = self.seg[0];
        for side in 0..2 {
            let hand = [HAND_L, HAND_R][side];
            let (x, q) = (w.origin(self.seg[hand]), w.kin[self.seg[hand] as usize].q);
            let palm = &self.palms[side];
            let mid = x + q * palm.0;
            // What the hand is held on: a hole that bleeds, and where that is.
            let Some((at, ml)) = g.openings.iter().filter(|o| o.kind != Kind::Palm && o.seg != hand && o.lost > 1.0)
                .map(|o| { let k = &w.kin[self.seg[o.seg] as usize]; (w.origin(self.seg[o.seg]) + k.q * o.at, o.flow / 60.0 * dt * press, k.q * o.n) })
                .filter(|(at, _, n)| (*at - mid).length() < 0.075 && n.dot(q * palm.1) < -0.2).map(|(at, ml, _)| (at, ml)).max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
            let i = g.openings.iter().position(|o| o.kind == Kind::Palm && o.seg == hand).unwrap_or_else(|| {
                let local = q.inverse() * (at - x);
                let at = local - palm.1 * (local - palm.0).dot(palm.1);
                g.openings.push(Opening { kind: Kind::Palm, seg: hand, at, n: palm.1, radius: 0.0, lost: 0.0, flow: 0.0, born: w.tick, seed: g.rng.f(), drop: 0.0, wiped: V3::splat(1e9) });
                g.openings.len() - 1
            });
            let o = &mut g.openings[i];
            o.lost += (0.35 * ml + 0.3 * dt).min((7.0 - o.lost).max(0.0));
        }
        for o in g.openings.iter_mut() {
            if o.kind == Kind::Palm {
                // A bloody hand prints what it is laid on and smears what it slides over.
                let body = self.seg[o.seg];
                if o.lost < 0.4 { continue; }
                let on = w.active.iter().map(|&i| &w.pairs[i as usize]).filter(|p| p.touching && (p.a == body || p.b == body))
                    .map(|p| { let own = p.a == body; (if own { p.b } else { p.a }, w.kin[p.a as usize].x + p.ca_r, if own { -p.n } else { p.n }) })
                    .find(|t| !(first..first + SEGS as u32).contains(&t.0));
                let Some((other, c, cn)) = on else { continue };
                if (c - o.wiped).length() < 0.022 { continue; }
                let slip = w.point_vel(body, c) - w.point_vel(other, c);
                let slip = slip - cn * slip.dot(cn);
                let wet = (o.lost / 5.0).min(1.0);
                if let (Some(code), p, pn) = place(w, other, c, cn) {
                    let t = if other == 0 { slip } else { w.kin[other as usize].q.inverse() * slip };
                    w.damage.marks.push(Mark { kind: MARK_SMEAR, body: code, pos: p, n: pn, t: if slip.length() > 0.02 { t.normalize_or_zero() } else { tangents(pn).0 }, size: 0.022 + 0.012 * wet, depth: 0.8e-5 + 2.5e-5 * wet, seed: g.rng.f() });
                    o.lost *= 0.93;
                }
                o.wiped = c;
                continue;
            }
            let ml = o.flow / 60.0 * dt * press * if o.lost < 1.0 { 3.5 } else { 1.0 };
            if ml <= 0.0 { continue; }
            o.lost += ml;
            let body = self.seg[o.seg];
            let k = &w.kin[body as usize];
            let (q, x) = (k.q, w.origin(body));
            let (at, n) = (x + q * o.at, q * o.n);
            // Cloth drinks the first of it. Bare skin lets it run at once.
            let bare = matches!(o.seg, 4 | HEAD | HAND_L | HAND_R);
            let past = if bare { 1.0 } else { ((o.lost - 9.0) / 30.0).clamp(0.0, 1.0) };
            o.drop += ml * past;
            // Blood goes straight onto whatever the wound is pressed against.
            let touch = w.active.iter().map(|&i| &w.pairs[i as usize]).filter(|p| p.touching && (p.a == body || p.b == body))
                .map(|p| { let own = p.a == body; let c = w.kin[p.a as usize].x + p.ca_r; (if own { p.b } else { p.a }, c, if own { -p.n } else { p.n }) })
                .filter(|t| !(first..first + SEGS as u32).contains(&t.0)).min_by(|s, t| (s.1 - at).length_squared().total_cmp(&(t.1 - at).length_squared()));
            if let Some((other, c, cn)) = touch.filter(|t| (t.1 - at).length() < 0.16 && o.lost > 3.0) {
                let slip = w.point_vel(body, c) - w.point_vel(other, c);
                let slip = slip - cn * slip.dot(cn);
                let (code, p, pn) = place(w, other, c + (at - c - cn * (at - c).dot(cn)) * 0.6, cn);
                if let Some(code) = code {
                    if slip.length() > 0.04 {
                        if (c - o.wiped).length() > 0.022 {
                            let t = if other == 0 { slip } else { w.kin[other as usize].q.inverse() * slip };
                            let wet = (o.lost / 60.0).min(1.0);
                            w.damage.marks.push(Mark { kind: MARK_SMEAR, body: code, pos: p, n: pn, t: t.normalize_or_zero(), size: 0.018 + 0.02 * wet, depth: 1.2e-5 + 4e-5 * wet, seed: g.rng.f() });
                            o.wiped = c;
                        }
                    } else if o.drop > 0.05 {
                        w.damage.stain(code, p, pn, o.drop, g.rng.f());
                        o.drop = 0.0;
                    }
                }
                continue;
            }
            let size = (o.flow * press / 60.0 / 22.0).clamp(0.035, 0.12);
            if o.drop > size {
                o.drop -= size;
                let r = (size * 1e-6 * 0.75 / PI).cbrt();
                let v = w.point_vel(body, at) + n * 0.15 + v3(g.rng.normal(), g.rng.normal(), g.rng.normal()) * 0.06;
                w.specks.add(w.tick, Speck::new(BLOOD, Stuff::Skin as u16, at + n * 0.004, v, r, size * 1.06e-3, 1.0, 0.0, g.rng.f()));
            }
        }
    }

    fn breathe(&mut self, w: &mut World, dt: f64) {
        let mut power = 0.0;
        for &j in &self.joint { let j = &w.joints[j as usize]; power += (j.tau * j.cdot).abs().element_sum(); }
        let g = &mut self.harm;
        let goal = (0.07 + power / 550.0 + 0.25 * g.pain + 0.4 * (1.0 - g.lungs)).min(1.0);
        g.effort += (goal - g.effort) * dt / if goal < g.effort { 25.0 } else if g.pain > 0.1 { 2.5 } else { 7.0 };
        let alive = g.oxygen > 0.02 && !(g.brain && g.awake <= 0.0);
        if !alive { g.air += (g.fill / 0.7 - g.air) * dt / 0.08; }
        else if g.hold > 0.0 { g.hold -= dt; g.air *= exp(-dt / 0.03); }
        else {
            g.fresh = (g.fresh - dt / 2.5).max(0.0);
            g.breath.at += dt;
            if g.breath.over() { g.breath = g.inhale(); }
            let b = &mut g.breath;
            if !b.turned && b.at >= b.inn { b.turned = true; b.litres = g.fill.max(0.0); }
            if let Some((at, long)) = b.snag { if b.at > at { b.snag = None; g.hold = long; } }
            g.air = b.flow();
        }
        g.fill -= g.air * dt;
        if w.record_events && g.air.abs() > 0.02 {
            let head = self.seg[HEAD];
            let k = &w.kin[head as usize];
            let at = k.x + k.q * v3(0.0, -0.02, 0.09);
            let wet = ((1.0 - g.lungs) * 1.2).min(1.0);
            w.events.push(Event::new(BREATH, w.tick, self.id, 0, 0, 0, at, k.q * V3::Z, [g.air, g.effort, g.pain * g.awake, wet]));
        }
        if w.record_events { self.rustle(w); }
    }

    /// Sleeves and trouser legs rub as the limbs bend. One sound for each end of the body, where it moves most.
    fn rustle(&self, w: &mut World) {
        // Joint, how much cloth folds there.
        for (end, ends) in [&[(5, 0.7), (6, 1.0), (7, 0.8), (9, 0.7), (10, 1.0), (11, 0.8), (0, 0.6), (1, 0.6), (2, 0.6)][..], &[(13, 1.0), (14, 1.0), (17, 1.0), (18, 1.0)][..]].into_iter().enumerate() {
            let (mut sum, mut most) = (0.0, (0.0, 0));
            for &(j, k) in ends {
                let v = w.joints[self.joint[j] as usize].cdot.length() * k;
                sum += v;
                if v > most.0 { most = (v, j); }
            }
            // Skin slides under cloth at about a limb's radius from the joint's axis.
            let v = 0.055 * (most.0 + 0.4 * (sum - most.0));
            if v < 0.03 { continue; }
            let j = &w.joints[self.joint[most.1] as usize];
            let pull = (j.c.x.abs() / 2.0).min(1.0);
            let at = w.origin(self.seg[most.1 + 1]);
            w.events.push(Event::new(CLOTH, w.tick, self.id, 0, 0, 0, at, V3::Y, [v, 0.05 + 0.02 * ends.len() as f64, pull, end as f64]));
        }
    }
}
