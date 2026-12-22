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

/// A hole in the skin.
#[derive(Clone, Debug)]
pub struct Opening {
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
    /// Breathing: phase 0..1, flow in L/s (out is positive), hold in s.
    phase: f64,
    pub air: f64,
    /// Litres in the lungs above what rests there.
    pub fill: f64,
    hold: f64,
    blink: f64,
    rng: Rng,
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
        let mut rng = Rng::new(id as u64 * 104_729 + 5);
        Harm {
            inside: Arc::new(Anatomy::new(&joint, &tip, &boxes)), openings: vec![], record: vec![], spots: vec![], left: [[V3::ONE; 2]; JOINTS], shock: vec![],
            grip_left: [1.0; 2], grip_shock: [(0.0, 0); 2], lost: 0.0, flow: 0.0, heart: false, brain: false, lungs: 1.0, winded: 0.0, pain: 0.0, ache: 0.0, effort: 0.08,
            pressure: 1.0, oxygen: 1.0, awake: 1.0, phase: rng.f(), air: 0.0, fill: 0.0, hold: 0.0, blink: rng.range(1.0, 5.0), rng,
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
        self.hold = self.hold.max(2.6 * w.winded);
    }

    /// lids, jaw, grimace, gaze yaw, gaze pitch, pallor.
    pub fn face(&self) -> [f64; 6] {
        let out = 1.0 - self.awake;
        let blink = if self.blink < 0.14 { 1.0 - (self.blink / 0.07 - 1.0).abs() } else { 0.0 };
        let pale = ((self.lost / 1600.0).min(1.0) * 0.7 + 0.5 * (1.0 - self.pressure)).min(1.0);
        [(blink.max(0.62 * out)).max(0.25 * self.pain * self.awake).min(1.0), (0.12 * self.effort + 0.35 * out + 0.25 * self.winded + 0.02 * self.air.abs()).min(1.0),
            (self.pain * self.awake).min(1.0), 0.0, 0.0, pale]
    }
}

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
    if !inside && p.def.armor.iter().any(|a| a == NAMES[seg]) {
        let r = failure::hit(&b, &Hit::new(b.pos, normal, Stuff::Kevlar), &|_, d: V3| Some(Exit { dist: 0.0075 / d.dot(normal).abs().max(0.2), normal: -normal }), rng);
        match (&r.outcome, &r.bullet) {
            (Outcome::Through { .. }, Some(x)) => { let at = b.pos; b = x.clone(); b.pos = at; before = Some(r); }
            _ => {
                let site = Site { anatomy: &anatomy, segment: seg, pos, rot, from_inside: false, to_inside: false };
                let hurt = blunt(BEHIND_ARMOUR * (r.energy.before - r.energy.bullet), &site);
                tell(w, person, seg, &hurt, b.pos, normal);
                let harm = &mut w.people[person].harm;
                harm.spots.push(Spot { seg, at: rot.inverse() * (b.pos - pos), n: rot.inverse() * normal, wound: harm.record.len(), flow: 0.0 });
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
    let mut open = |at: V3, n: V3, radius: f64| {
        let (at, n, flow) = (back * (at - pos), back * n, hurt.flow_out / holes.max(1) as f64);
        harm.spots.push(Spot { seg, at, n, wound, flow });
        harm.openings.push(Opening { seg, at, n, radius, lost: 0.0, flow, born: tick, seed: rng.f(), drop: 0.0, wiped: V3::splat(1e9) });
    };
    if hurt.entry > 0.0 { open(b.pos, normal, hurt.entry); }
    if hurt.exit > 0.0 { open(end, dir, hurt.exit); }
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
        let ease = |a: f64, b: f64, x: f64| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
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
        for o in g.openings.iter_mut() {
            let ml = o.flow / 60.0 * dt * press * if o.lost < 1.0 { 2.0 } else { 1.0 };
            if ml <= 0.0 { continue; }
            o.lost += ml;
            let body = self.seg[o.seg];
            let k = &w.kin[body as usize];
            let (q, x) = (k.q, w.origin(body));
            let (at, n) = (x + q * o.at, q * o.n);
            // Cloth drinks the first of it. Bare skin lets it run at once.
            let bare = matches!(o.seg, 4 | HEAD | HAND_L | HAND_R);
            let past = if bare { 1.0 } else { ((o.lost - 6.0) / 22.0).clamp(0.0, 1.0) };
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
        g.effort += (goal - g.effort) * dt / if goal > g.effort { 7.0 } else { 25.0 };
        g.blink -= dt;
        if g.blink < 0.0 { g.blink = g.rng.range(1.2, 6.5); }
        let alive = g.oxygen > 0.02 && !(g.brain && g.awake <= 0.0);
        g.hold = (g.hold - dt).max(0.0);
        if g.hold > 0.0 || !alive { g.air *= exp(-dt / 0.08); } else {
            let rate = (13.0 + 24.0 * g.effort + 10.0 * g.winded) / 60.0 * if g.awake < 0.3 { 0.35 } else { 1.0 };
            let litres = (0.5 + 1.6 * g.effort) * (0.5 + 0.5 * g.lungs) * (1.0 - 0.35 * g.pain);
            g.phase += dt * rate;
            if g.phase >= 1.0 { g.phase -= 1.0; g.phase *= g.rng.range(0.6, 1.0); }
            // Breathing in takes about two fifths of the cycle and is stronger, then out, then a short rest.
            let rest = 0.18 * (1.0 - g.effort);
            let inn = 0.38;
            let out = 1.0 - inn - rest;
            g.air = if g.phase < inn { -litres * rate * PI / (2.0 * inn) * sin(PI * g.phase / inn) }
                else if g.phase < inn + out { litres * rate * PI / (2.0 * out) * sin(PI * (g.phase - inn) / out) } else { 0.0 };
        }
        g.fill += (-g.air - g.fill / 6.0) * dt;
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
