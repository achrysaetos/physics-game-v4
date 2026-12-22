//! Someone badly hurt with a body that will not carry them any longer: the legs give, they go down, close round the
//! wound, shift about, and tire. All of it is targets for slow, weak muscles; how the body lands is up to its weight.
use super::balance::flat;
use super::limb::{Chain, Goal, MAX};
use super::reflex::*;
use super::*;

/// The legs giving way: from when, how long that takes, and what each still does at the end.
#[derive(Clone, Copy, Debug)]
pub struct Giving { pub from: u64, pub over: f64, pub left: [f64; 2] }

impl Giving {
    /// When someone struck at `at` no longer stands, if it comes to that. `bold` 0 to 1 holds out longer.
    pub fn new(at: &Place, stopped: bool, bold: f64, now: u64, h: f64, rng: &mut Rng) -> Option<Self> {
        let (odds, when) = match at.part {
            _ if stopped => (0.25, 1.2),
            Part::Head => (0.6, 1.5),
            Part::Neck => (0.9, 3.0),
            Part::Chest => (0.92, 3.6),
            Part::Belly => (0.96, 2.2),
            Part::Hip => (0.96, if at.deep { 0.5 } else { 2.4 }),
            Part::Shoulder => (0.85, 1.9),
            Part::Arm | Part::Hand => (0.12, 6.0),
            Part::Thigh => if at.deep { (0.98, 0.35) } else { (0.75, 4.0) },
            Part::Shin => if at.deep { (0.92, 0.5) } else { (0.5, 4.0) },
            Part::Foot => (0.5, 3.5),
        };
        // Of those who stay up, some have had enough of it later.
        let when = if rng.f() < odds { when } else if rng.f() < odds - 0.4 { when * 2.6 } else { return None };
        let when = when * exp(0.4 * rng.normal()) * (0.65 + 0.7 * bold);
        let i = at.limb();
        // With sound legs they let themselves down rather than drop.
        let (least, most) = match at.part { Part::Shoulder | Part::Arm | Part::Hand => (0.40, 0.75), Part::Belly | Part::Chest => (0.12, 0.32), _ => (0.05, 0.18) };
        let mut left = [rng.range(least, most), rng.range(least, most)];
        let mut over = rng.range(0.7, 1.6);
        if at.on_leg() || at.part == Part::Hip {
            left[i] = 0.05;
            left[1 - i] = rng.range(0.16, 0.34);
            if at.deep { over = rng.range(0.25, 0.6); }
        }
        Some(Giving { from: now + (when / h) as u64, over, left })
    }

    /// Share of their strength the legs put in.
    pub fn now(&self, tick: u64, h: f64) -> [f64; 2] {
        let since = tick.saturating_sub(self.from) as f64 * h;
        let t = (since / self.over).min(1.0);
        let t = t * t * (3.0 - 2.0 * t);
        // On nearly straight knees what is left would hold them up for good. It runs out.
        let left = exp(-(since - self.over - 0.3).max(0.0) / 1.2);
        self.left.map(|l| 1.0 + (l * left - 1.0) * t)
    }
}

/// How long a slipping arm is still in the way of the fall, s.
const SLIPS: f64 = 0.4;

const TRUNK: [usize; 3] = [0, 1, 2];
const LEG: [[usize; 3]; 2] = [[13, 14, 15], [17, 18, 19]];
const LEGS: [usize; 6] = [13, 14, 15, 17, 18, 19];

/// How trunk and legs are held against or along with the learned body.
#[derive(Clone, Debug)]
pub struct Posture {
    c: [V3; JOINTS],
    share: [f64; JOINTS],
    firm: f64,
    /// How long they have lain, s, and where the slow shifting about has got to.
    lain: f64,
    turn: [f64; 3],
    /// Someone lying hurt moves in efforts with rests between.
    effort: Option<Effort>,
    last: Stir,
    rest: f64,
    sit: Option<Sit>,
    /// For how long legs that gave have left them hanging on to something, s.
    hung: f64,
    /// The arm someone lets themselves down on.
    lowers: Option<usize>,
    /// How fast they let themselves down a wall, m/s.
    sinks: f64,
    /// The legs, and the coordinates that last had the feet on the floor.
    legs: [Chain; 2],
    laid: [[V3; MAX]; 2],
}

#[derive(Clone, Copy, Debug)]
struct Effort {
    /// How far through it is, and how long it takes, s.
    at: f64,
    long: f64,
    kind: Stir,
    /// Which leg does more, how far it goes compared with ordinary, and which way it turns the trunk, 1 to the left.
    leg: usize,
    size: f64,
    twist: f64,
}

/// What someone in pain on the floor does with a moment's strength.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stir { Curl, Arch, Kick, Roll,
    /// Gets the chest off the floor on a straightening arm, looks about, and sinks back.
    Rise,
}

impl Effort {
    fn first(rng: &mut Rng) -> Self { Effort { at: 0.0, long: rng.range(1.4, 2.4), kind: Stir::Curl, leg: rng.next() as usize % 2, size: 1.0, twist: 0.0 } }

    /// Something else than `last`. `legs` is what strength each leg has left, `arm` whether one will carry, `back` as `lies` has it.
    fn next(last: Stir, legs: [f64; 2], arm: bool, back: f64, rng: &mut Rng) -> Self {
        let odds = [(Stir::Rise, if arm && back < 0.5 { 2.2 } else { 0.0 }), (Stir::Curl, 1.0), (Stir::Arch, 0.8), (Stir::Kick, if legs[0].max(legs[1]) > 0.5 { 1.3 } else { 0.0 }), (Stir::Roll, 1.0)].map(|(k, o)| (k, if k == last { 0.0 } else { o }));
        let mut x = rng.f() * odds.iter().map(|o| o.1).sum::<f64>();
        let kind = odds.iter().find(|o| { x -= o.1; x < 0.0 }).map_or(Stir::Curl, |o| o.0);
        // The leg that still works does the pushing.
        let leg = if (legs[0] - legs[1]).abs() > 0.25 { (legs[1] > legs[0]) as usize } else { rng.next() as usize % 2 };
        let twist = if kind == Stir::Roll { (if rng.f() < 0.5 { 1.0 } else { -1.0 }) * rng.range(0.7, 1.2) } else { rng.range(-0.35, 0.35) };
        Effort { at: 0.0, long: match kind { Stir::Kick => rng.range(0.9, 2.0), Stir::Rise => rng.range(2.6, 5.0), _ => rng.range(1.0, 2.4) }, kind, leg, size: rng.range(0.7, 1.35), twist }
    }

    /// The pose it goes for, from how the body lies.
    fn pose(&self, at: &Place, back: f64, left: f64) -> [V3; JOINTS] {
        let (l, k) = (self.leg, self.size);
        let hard = sin(PI * self.at).max(0.0);
        let mut b = Bow(curled_up(at, back, left, if self.kind == Stir::Curl { k } else { 0.8 }, (l, hard * k)));
        match self.kind {
            Stir::Curl => {}
            Stir::Rise => {
                for (j, x) in TRUNK.into_iter().zip([-5.0f64, -8.0, -9.0]) { b.0[j].x = x.to_radians(); }
                b.leg_to(l, 48.0, 78.0).leg_to(1 - l, 14.0, 34.0);
            }
            Stir::Arch => {
                for (j, x) in TRUNK.into_iter().zip([-9.0, -9.0, -8.0]) { b.0[j].x = (x * k).to_radians(); }
                b.leg_to(l, 4.0, 14.0).leg_to(1 - l, 16.0, 38.0);
            }
            // Pushes out along the floor and is pulled up again.
            Stir::Kick => if self.at < 0.4 { b.leg_to(l, 6.0, 8.0); } else { b.leg_to(l, 40.0 + 28.0 * k, 72.0 + 36.0 * k); },
            Stir::Roll => {
                let over = (self.twist < 0.0) as usize;
                b.leg_to(over, 62.0, 85.0).leg_to(1 - over, 24.0, 40.0);
                b.0[13 + 4 * over].y -= 0.25;
            }
        }
        for j in TRUNK { b.0[j].z += self.twist * 0.30; }
        b.0
    }
}

/// Which way up a body lies: 1 on its back, -1 on its face, and 1 with its left side up.
fn lies(p: &Person, w: &World) -> (f64, f64) { let up = w.kin[p.seg[PELVIS] as usize].q.conjugate() * V3::Y; (up.z, up.x) }

/// Whether someone who is down sits rather than lies. With an arm to the floor beside them, half lying is `held` as well.
fn sits(p: &Person, w: &World, held: bool) -> bool {
    let up = |s: usize| (w.kin[p.seg[s] as usize].q * V3::Y).y;
    if held { up(CHEST) > 0.25 } else { up(1) > 0.6 && up(CHEST) > 0.55 }
}

/// Someone who has come to sit on the floor.
#[derive(Clone, Copy, Debug)]
struct Sit {
    /// The side they sink to, 1 for the left.
    side: f64,
    /// For how long already, and for how long something still holds them up, s.
    since: f64,
    lasts: f64,
    /// Whether the back has a wall to rest on.
    rests: bool,
    /// How far they hang over to that side already, sine.
    tilt: f64,
    /// Whether they came down on that arm.
    arm: bool,
    /// For how long they have been lying instead, s.
    lies: f64,
}

impl Sit {
    fn gone(&self) -> bool { self.since > self.lasts }

    fn upright(&self) -> bool { self.lies < 0.3 }

    /// Slumped, one knee up, sinking to one side. `ache` 0 to 1 draws them together for a moment.
    fn pose(&self, knee: usize, ache: f64) -> [V3; JOINTS] {
        let mut b = Bow([V3::ZERO; JOINTS]);
        let sinks = self.side * if self.gone() { 75.0 } else { 4.0 + 16.0 * (self.since / self.lasts).powi(2) - 34.0 * self.tilt.clamp(-0.2, 1.0) };
        let k = 13.0 * ache;
        b.trunk(if self.rests { [-3.0 + k, 1.0 + k, 4.0 + k] } else { [10.0 + k, 11.0 + k, 9.0 + k] }, sinks, 0.0);
        // Against a wall the hips open until the back lies on it.
        let open = if self.rests { 24.0 } else { 0.0 };
        b.leg(knee, 78.0 - open + 12.0 * ache, 84.0 - 0.6 * open + 14.0 * ache, -5.0).leg(1 - knee, 62.0 - open, 18.0 + 10.0 * ache, -12.0);
        b.0
    }
}

/// The pose an effort goes for. `heel` is a leg and how far it is drawn up.
fn curled_up(at: &Place, back: f64, left: f64, tight: f64, heel: (usize, f64)) -> [V3; JOINTS] {
    let mut b = Bow([V3::ZERO; JOINTS]);
    let i = at.limb();
    // How tightly each wound folds the body.
    let k = match at.part { Part::Belly => 1.0, Part::Hip => 0.7, Part::Chest => 0.6, Part::Thigh | Part::Shin | Part::Foot => 0.75, Part::Neck | Part::Head => 0.55, _ => 0.6 } * if at.front < 0.0 { 0.45 } else { 1.0 } * tight;
    if back.abs() < 0.6 {
        let top = (left < 0.0) as usize;
        b.trunk([18.0 * k, 12.0 * k, 9.0 * k], 0.0, 0.0).leg(top, 28.0 + 46.0 * k, 42.0 + 44.0 * k, 0.0).leg(1 - top, 14.0 + 48.0 * k, 30.0 + 50.0 * k, 0.0);
    } else if back > 0.0 {
        let near = if at.on_leg() || at.part == Part::Hip { i } else { heel.0 };
        b.trunk([9.0 * k, 7.0 * k, 5.0 * k], 0.0, 0.0).leg(near, 26.0 + 34.0 * k, 52.0 + 44.0 * k, -8.0).leg(1 - near, 6.0 + 26.0 * k, 12.0 + 42.0 * k, -12.0);
        b.0[13 + 4 * near].y += 0.12;
    } else {
        // Face down a knee is drawn up along the floor, out to the side.
        b.trunk([4.0 * k, 3.0 * k, 0.0], 0.0, 0.0).leg(heel.0, 38.0 * heel.1, 12.0 + 40.0 * heel.1, -20.0).leg(1 - heel.0, 2.0, 6.0, -25.0);
        b.0[13 + 4 * heel.0] += v3(0.0, 0.55, 0.55) * heel.1;
        return b.0;
    }
    b.leg(heel.0, 14.0 * heel.1, 30.0 * heel.1, 6.0 * heel.1);
    // On the back the soles stay on the floor: the knee bends twice as far as the hip.
    let flat = ((back - 0.15) / 0.4).clamp(0.0, 1.0);
    for j in [13, 17] {
        let hip = b.0[j].x.min(1.05);
        b.0[j].x += (hip - b.0[j].x) * flat;
        b.0[j + 1].x += ((2.0 * hip).min(2.15) - b.0[j + 1].x).max(0.0) * flat;
    }
    b.0
}

/// The coordinates `goal` changed as little as it takes to have the foot on the floor. `warm` is what this gave before.
fn grounded(ch: &Chain, hips: &Pose, goal: &[V3; MAX], warm: &mut [V3; MAX], floor: f64) {
    let l = ch.lay(hips, goal);
    let to = v3(l.o[2].x, floor + 0.055, l.o[2].z);
    let g = Goal { point: V3::ZERO, at: to, q: l.q[2], w_at: 12.0, w_q: V3::ZERO, elbow: V3::ZERO, clear: V3::ZERO, short: 0.0 };
    ch.reach(hips, warm, goal, &[1.2, 0.8, 1.0, 0.0], &g, 2);
}

impl Posture {
    pub fn new(p: &Person, w: &World, rng: &mut Rng) -> Self { Posture { c: [V3::ZERO; JOINTS], share: [0.0; JOINTS], firm: 1.0, lain: 0.0, turn: [rng.f() * 6.0, rng.f() * 6.0, rng.f() * 6.0], effort: None, last: Stir::Curl, rest: 0.0, sit: None, hung: 0.0, lowers: None, sinks: 0.3, legs: LEG.map(|j| Chain::new(p, w, PELVIS, &j)), laid: [[V3::ZERO; MAX]; 2] } }

    pub fn tell(&self) -> String { self.sit.map_or(String::new(), |s| format!(" sits {:.1} of {:.1} to {}{}", s.since, s.lasts, if s.side > 0.0 { "left" } else { "right" }, if s.rests { ", back rests" } else { "" })) }

    /// The trunk outlasts the legs by a second or two: how far it has gone as well, 0 to 1, in someone still caught on something.
    pub fn limp(&self) -> f64 { ((self.hung - 1.2) / 1.6).clamp(0.0, 1.0) }

    /// The arm that goes to the floor beside someone on the way down, before they are there.
    pub fn lowers(&self) -> Option<usize> { self.lowers }

    /// The arm that keeps someone sitting upright, as long as it does. With a wall at the back the hand has time for the
    /// wound, until they begin to go over.
    pub fn prop(&self) -> Option<usize> {
        let props = |s: &Sit| s.upright() && s.since < s.lasts + SLIPS && (s.arm && (!s.rests || s.since < 0.6) || s.since > 0.55 * s.lasts || s.tilt > 0.20);
        self.lowers.or_else(|| self.sit.filter(props).map(|s| (s.side < 0.0) as usize))
    }

    /// How hard someone who lies there is pushing the chest off the floor with an arm, 0 to 1.
    pub fn heaves(&self) -> f64 { self.effort.filter(|e| e.kind == Stir::Rise).map_or(0.0, |e| (4.0 * e.at).min(1.0) * ((1.0 - e.at) / 0.12).min(1.0)) }

    /// How much of the trunk that arm has to carry, 0 to 1.
    pub fn carries(&self) -> f64 { self.sit.map_or(0.0, |s| (2.0 * s.tilt).clamp(0.0, 1.0)) }

    /// How far that arm has slipped away along the floor, m.
    pub fn slipped(&self) -> f64 { self.sit.map_or(0.0, |s| (1.6 * (s.since - s.lasts)).max(0.0)) }

    /// For someone who sits with the back against something, how far their strength to do so has run out, 0 to 1.
    pub fn rests(&self) -> Option<f64> { self.sit.filter(|s| s.rests && s.upright() && !s.gone()).map(|s| s.since / s.lasts) }

    /// Legs that no longer hold the body up can still push and pull along the floor. `stand` is what they give on the feet.
    pub fn legs(&self, stand: [f64; 2]) -> [f64; 2] {
        let k = 0.6 * ((self.lain - 0.4) / 1.2).clamp(0.0, 1.0);
        stand.map(|s| s.max(k))
    }

    /// The free leg `l` goes down to where the weight is headed, `at` over the floor, as far as `share` says.
    pub fn step(&mut self, p: &mut Person, w: &World, l: usize, at: V3, share: f64, dt: f64) {
        let j = 13 + 4 * l;
        let now = [w.joints[p.joint[j] as usize].c, w.joints[p.joint[j + 1] as usize].c, w.joints[p.joint[j + 2] as usize].c, V3::ZERO];
        if share < 0.15 { self.laid[l] = now; }
        let hips = Pose::from_parts(w.origin(p.seg[PELVIS]), w.kin[p.seg[PELVIS] as usize].q);
        // No farther out than the leg is long, or the foot stays in the air beside the place.
        let hip = w.origin(p.seg[14 + 4 * l]);
        let high = hip.y - p.balance.floor - 0.06;
        let at = flat(hip) + flat(at - hip).clamp_length_max((0.96 * p.leg * p.leg - high * high).max(0.0).sqrt());
        let g = Goal { point: V3::ZERO, at: v3(at.x, p.balance.floor + 0.06, at.z), q: Q::IDENTITY, w_at: 12.0, w_q: V3::ZERO, elbow: V3::ZERO, clear: V3::ZERO, short: 0.0 };
        // A knee that is a little soft takes the weight better than a straight one.
        let soft = [V3::new(0.25, 0.0, 0.0), V3::new(0.45, 0.0, 0.0), V3::ZERO, V3::ZERO];
        let mut c = self.laid[l];
        self.legs[l].reach(&hips, &mut c, &soft, &[0.4, 0.3, 1.0, 0.0], &g, 3);
        for k in 0..3 {
            self.laid[l][k] += (c[k] - self.laid[l][k]).clamp(V3::splat(-10.0 * dt), V3::splat(10.0 * dt));
            let m = &mut p.muscles[j + k];
            m.over = self.laid[l][k];
            m.over_w = V3::splat(share);
        }
    }

    /// `fold` is the trunk's pose while on the feet, if it has one. Someone who `slides` pushes the back against the wall behind while the knees give.
    #[allow(clippy::too_many_arguments)]
    pub fn hold(&mut self, p: &mut Person, w: &World, at: Option<&Place>, fold: Option<[V3; JOINTS]>, down: bool, slides: bool, startled: f64, pain: f64, dt: f64, rng: &mut Rng) {
        self.lain = if down { self.lain + dt } else { 0.0 };
        if !down { self.sit = None; }
        self.hung = if !down && at.is_some() && p.stand[0].max(p.stand[1]) < 0.4 { self.hung + dt } else { 0.0 };
        let limp = self.limp();
        let low = limp == 0.0 && w.origin(p.seg[PELVIS]).y - p.balance.floor < 0.62 * p.leg;
        if !slides { self.sinks = rng.range(0.22, 0.60); }
        self.lowers = at.filter(|_| low && self.lain < 0.5).and_then(|a| if slides { Some(1 - a.limb()) } else { self.lowers });
        // There is less and less strength to answer the pain with.
        // What sitting up took is gone when it ends.
        // Someone who is hurt but has all the strength still is far from lying quietly.
        let life = pain.max(0.55 * ((p.vigor - 0.5) / 0.4).clamp(0.0, 1.0)) * p.harm.awake * p.vigor.min(1.0) * exp(-self.lain / 28.0) * if self.sit.map_or(false, |s| s.gone()) { 0.5 } else { 1.0 };
        for (t, r) in self.turn.iter_mut().zip([1.0, 0.63, 1.7]) { *t += dt * r * (0.9 + 0.9 * pain); }
        let wave = |k: usize, a: f64| a * sin(self.turn[k % 3] * (1.0 + 0.13 * k as f64) + 2.1 * k as f64);
        let (goal, on, firm, pace) = match at {
            Some(at) if down => {
                let able = |l: usize| (13 + 4 * l..16 + 4 * l).map(|j| (p.muscles[j].cap_neg + p.muscles[j].cap_pos).element_sum() / 6.0).fold(1.0, f64::min);
                // The landing takes the breath. Only then comes the pain, and with it the first thing they do.
                if self.lain <= dt { (self.effort, self.rest) = (None, rng.range(0.25, 0.7)); }
                match &mut self.effort {
                    Some(e) => { e.at += dt / e.long; if e.at > 1.0 { self.last = e.kind; self.effort = None; self.rest = rng.range(0.1, 0.9) / life.max(0.12); } }
                    None => { self.rest -= dt; if self.rest < 0.0 && life > 0.06 { self.effort = Some(if self.lain < 1.0 { Effort::first(rng) } else { Effort::next(self.last, [able(0), able(1)], p.vigor > 0.45, lies(p, w).0, rng) }); } }
                }
                let e = self.effort;
                let hard = e.map_or(0.0, |e| sin(PI * e.at.powf(0.7)).max(0.0));
                // Once nothing holds them up any more they move like anyone who lies there.
                let arm = self.lowers.map(|i| 1.0 - 2.0 * i as f64);
                let up = sits(p, w, arm.is_some() || self.sit.map_or(false, |s| s.arm && !s.gone())) && self.sit.map_or(true, |s| s.since < s.lasts + 1.3);
                match &mut self.sit {
                    Some(s) => {
                        s.since += dt;
                        s.lies = if up { 0.0 } else { s.lies + dt };
                        s.rests = p.drives.wall[2] < 0.45;
                        s.tilt = (w.kin[p.seg[CHEST] as usize].q * V3::Y).dot(w.kin[p.seg[PELVIS] as usize].q * V3::X) * s.side;
                    }
                    None if up => {
                        let left = w.kin[p.seg[PELVIS] as usize].q * V3::X;
                        let tilt = (w.kin[p.seg[CHEST] as usize].q * V3::Y).dot(left);
                        // Nobody topples to where something stands beside them.
                        let solid = |c: u32| { let b = w.colliders[c as usize].body; b == 0 || !matches!(w.bodies[b as usize].tag, Tag::Segment { person, .. } if person == p.id) && w.bodies[b as usize].m > 1.0 };
                        let room = |s: f64| [PELVIS, CHEST, HEAD].iter().map(|&b| w.cast(w.origin(p.seg[b]), left * s, 0.8, |c, _| solid(c)).map_or(0.8, |h| h.t)).fold(0.8, f64::min);
                        let more = room(1.0) - room(-1.0);
                        // Whoever sits on one hip goes over that way whatever is there.
                        let roll = (w.kin[p.seg[PELVIS] as usize].q * V3::Y).dot(flat(left).normalize_or_zero());
                        let side = if let Some(s) = arm { s } else if roll.abs() > 0.3 { roll } else if more.abs() > 0.15 { more } else if tilt.abs() > 0.06 { tilt } else if at.side.abs() > 0.2 { at.side } else { rng.f() - 0.5 };
                        self.sit = Some(Sit { side: side.signum(), since: 0.0, lasts: rng.range(3.0, 7.5) * (0.45 + 0.65 * p.vigor.min(1.0)), rests: false, tilt: 0.0, arm: arm.is_some(), lies: 0.0 });
                    }
                    None => {}
                }
                let gone = self.sit.map_or(false, |s| s.gone());
                let (back, left) = lies(p, w);
                let mut g = if let Some(s) = self.sit.filter(|_| up) { s.pose(1 - at.limb(), hard) } else { e.map_or_else(|| curled_up(at, back, left, 0.0, (0, 0.0)), |e| e.pose(at, back, left)) };
                for j in TRUNK { g[j] += v3(wave(j, 0.06), wave(j + 1, 0.07), wave(j + 2, 0.06)) * hard; }
                // Sitting up takes work all the time, lying only in the efforts.
                let hard = if up { hard.max(0.6) } else { hard };
                if gone && up { (g, 1.0, if self.sit.map_or(false, |s| s.since < s.lasts + 0.7) { 0.7 } else { 0.10 }, 2.6) } else {
                    // The trunk is held for as long as the blow of landing lasts.
                    let shock = (1.0 - self.lain / 0.5).max(0.0);
                    let on = hard.sqrt() * (life * 4.0).min(1.0);
                    for j in TRUNK.into_iter().chain(LEGS) {
                        let c = w.joints[p.joint[j] as usize].c;
                        g[j] = if j < 13 && shock > 0.0 && !up { self.c[j] } else { c + (g[j] - c) * on };
                    }
                    (g, 1.0, (0.16 + 2.4 * hard * life).max(0.8 * shock * p.vigor.min(1.0)), 2.2)
                }
            }
            _ => {
                // For a moment the pain decides what the trunk does, whatever that does to the balance.
                let bent = 0.62 + 0.30 * startled;
                let mut g = fold.unwrap_or([V3::ZERO; JOINTS]);
                for j in TRUNK { g[j] *= 1.0 + wave(j, 0.16); g[j] += v3(wave(j, 0.08), wave(j + 1, 0.06), wave(j + 2, 0.06)) * pain; }
                // Nobody on their feet lets the trunk hang over to one side for long, least of all on the way down a wall.
                let tilt = (w.kin[p.seg[CHEST] as usize].q * V3::Y).dot(flat(w.kin[p.seg[PELVIS] as usize].q * V3::X).normalize_or_zero());
                let tilt = tilt.clamp(-0.7, 0.7) - if slides { 0.0 } else { tilt.clamp(-0.3, 0.3) };
                if fold.is_some() { for j in TRUNK { g[j].y -= 0.6 * tilt; } }
                for j in TRUNK { let c = w.joints[p.joint[j] as usize].c; g[j] += (c - g[j]) * limp; }
                if limp > 0.0 { for j in LEGS { g[j] = w.joints[p.joint[j] as usize].c; } }
                (g, if fold.is_some() && !down { bent + (1.0 - bent) * limp } else { 0.0 }, 1.0 - 0.92 * limp, 3.0)
            }
        };
        self.firm += (firm - self.firm) * (dt / 0.12).min(1.0);
        // A leg that is moved on the floor slides along it. Left alone it lies there.
        let mut goal = goal;
        if down && at.is_some() {
            let hips = Pose::from_parts(w.origin(p.seg[PELVIS]), w.kin[p.seg[PELVIS] as usize].q);
            for l in 0..2 {
                let j = 13 + 4 * l;
                let now = [j, j + 1, j + 2].map(|j| w.joints[p.joint[j] as usize].c);
                if self.lain <= dt { self.laid[l] = [now[0], now[1], now[2], V3::ZERO]; }
                grounded(&self.legs[l], &hips, &[goal[j], goal[j + 1], goal[j + 2], V3::ZERO], &mut self.laid[l], p.balance.floor);
                for k in 0..3 { goal[j + k] = self.laid[l][k]; }
            }
        }
        // Pushing against the wall helps only for as long as the hips are over the feet. Beside them it throws the body further out.
        let under = {
            let hips = w.kin[p.seg[PELVIS] as usize].q * V3::X;
            let [a, b] = [16, 20].map(|s| (w.origin(p.seg[PELVIS]) - w.origin(p.seg[s])).dot(hips));
            let aside = if a * b < 0.0 { 0.0 } else { a.abs().min(b.abs()) };
            1.0 - ((aside - 0.05) / 0.12).clamp(0.0, 1.0)
        };
        for j in TRUNK.into_iter().chain(LEGS) {
            let to = if j >= 13 && !down { if limp > 0.0 { limp } else if slides { 0.85 } else { 0.0 } } else { on };
            if self.share[j] < 0.01 && to > 0.0 { self.c[j] = w.joints[p.joint[j] as usize].c; }
            self.share[j] += (to - self.share[j]) * (dt / if down { 0.25 } else { 0.18 }).min(1.0);
            let m = &mut p.muscles[j];
            m.stiff = V3::splat(1.0 + (self.firm - 1.0) * self.share[j]);
            if self.share[j] < 0.01 { m.over_w = V3::ZERO; self.share[j] = 0.0; continue; }
            if slides && !down && limp == 0.0 && j >= 13 {
                let c = w.joints[p.joint[j] as usize].c;
                // The faster it goes the harder they push against it, in fits and starts, for as long as the legs have it in them.
                let quick = -w.kin[p.seg[PELVIS] as usize].v.y - self.sinks * (1.0 + 1.4 * wave(j, 0.6));
                let push = (0.18 + 1.5 * quick).clamp(0.0, 0.9) * under;
                self.c[j] = c - V3::X * push * match j { 13 | 17 => 1.0, 14 | 18 => 0.8, _ => 0.5 };
                m.over = self.c[j];
                // Sideways the balance stays with the learned body.
                m.over_w = v3(self.share[j], 0.0, 0.0);
                continue;
            }
            // Coming up out of a fold hurts and takes its time, going down into one does not.
            let back = if j < 13 && !down { v3(0.4, pace, pace) } else { V3::splat(pace) };
            self.c[j] += (goal[j] - self.c[j]).clamp(-back * dt, V3::splat(pace * dt));
            m.over = self.c[j];
            m.over_w = V3::splat(self.share[j]);
        }
    }
}
