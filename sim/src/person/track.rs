//! Senses of the controller learned from tracked motion, and how its output becomes muscle targets.
//! Shared by the game and the sixteen-lane trainer so both feel exactly the same thing.
use super::{def::*, policy::Policy, Person};
use crate::{math::*, world::World};
use parry3d_f64::shape::SharedShape;
use std::sync::Arc;

pub const ACTS: usize = 47;
/// Muscle targets, then co-contraction of legs, trunk and arms.
pub const OUT: usize = ACTS + 3;
/// Felt with the nerve delay.
pub const FELT: usize = 1 + 6 * 3 + 6 + 2 * ACTS + 9 + 12;
/// Known without delay: what the muscles were last told, where activation has got to, strength left, build.
pub const KNOWN: usize = 2 * ACTS + JOINTS + 4;
pub const SELF: usize = FELT + KNOWN;
const JOINTS: usize = SEGS - 1;
/// What the game asks: velocity, turn, crouch, way back to its spot, arms in use elsewhere, wall, down, load in each hand.
pub const ASK: usize = 14;
/// A wall further than this from the pelvis is not there.
pub const NEAR: f64 = 1.2;
/// Seconds between decisions, and how many of them the senses lag.
pub const BEAT: f64 = 0.02;
pub const DELAY: usize = 3;
/// How far from its spot a standing body notices.
const REACH: f64 = 0.6;

/// One body at one instant, in world axes.
#[derive(Clone)]
pub struct Snap {
    pub o: [V3; SEGS],
    pub pelvis: Q,
    pub chest: Q,
    pub head: Q,
    pub v: V3,
    pub w: V3,
    pub com: V3,
    pub com_v: V3,
    pub c: [f32; ACTS],
    pub cdot: [f32; ACTS],
    /// Outside force on each segment over body weight.
    pub load: [f32; SEGS],
    pub floor: f64,
    pub leg: f64,
}

fn put(o: &mut [f32], n: &mut usize, v: V3, s: f64) { for x in [v.x, v.y, v.z] { o[*n] = (x * s) as f32; *n += 1; } }

/// Fills `o[..FELT]` in the body's own heading frame and returns that heading.
pub fn feel(s: &Snap, o: &mut [f32]) -> f64 {
    let yaw = yaw_of(s.pelvis);
    let r = rot_y(-yaw);
    let mut n = 0;
    o[n] = (((s.o[0].y - s.floor) / s.leg - 1.0) * 4.0) as f32;
    n += 1;
    put(o, &mut n, r * (s.pelvis * V3::Y), 1.0);
    put(o, &mut n, r * s.v, 0.7);
    put(o, &mut n, r * s.w, 0.3);
    put(o, &mut n, r * (s.chest * V3::Y), 1.0);
    put(o, &mut n, r * (s.chest * V3::Z), 1.0);
    put(o, &mut n, r * (s.head * V3::Y), 1.0);
    put(o, &mut n, r * (s.com - s.o[0]), 3.0);
    put(o, &mut n, r * s.com_v, 0.7);
    for x in s.c { o[n] = x; n += 1; }
    for x in s.cdot { o[n] = x * 0.1; n += 1; }
    for g in [FOOT_L, TOES_L, FOOT_R, TOES_R, HAND_L, HAND_R, 15, 19] { o[n] = s.load[g].min(3.0); n += 1; }
    o[n] = [0, 1, 2, 3, 4, 5].iter().map(|&g| s.load[g]).sum::<f32>().min(3.0);
    n += 1;
    for g in [FOOT_L, FOOT_R, HAND_L, HAND_R] { put(o, &mut n, r * (s.o[g] - s.o[0]), 1.0 / s.leg); }
    debug_assert_eq!(n, FELT);
    yaw
}

/// Fills `o[..KNOWN]`. `want` and `lag` are joint coordinates of the active axes.
pub fn known(want: &[f32], lag: &[f32], rest: &[f32], scale: &[f32], strength: &[f32], height: f32, mass: f32, vigor: f32, tone: f32, o: &mut [f32]) {
    for i in 0..ACTS {
        o[i] = (want[i] - rest[i]) / scale[i];
        o[ACTS + i] = (lag[i] - rest[i]) / scale[i];
    }
    let n = 2 * ACTS;
    o[n..n + JOINTS].copy_from_slice(&strength[..JOINTS]);
    let n = n + JOINTS;
    o[n] = (height - 1.72) * 5.0;
    o[n + 1] = (mass / (height * height) - 24.0) * 0.15;
    o[n + 2] = vigor;
    o[n + 3] = tone;
}

/// Co-contraction from the last three outputs.
pub fn brace(a: f32) -> f32 { (1.0 + 0.5 * a).clamp(0.35, 1.8) }

/// What is wanted of a body and what is around it, in world axes.
#[derive(Clone, Copy)]
pub struct Wish {
    pub vel: [f64; 2],
    pub heading: f64,
    pub crouch: f64,
    pub anchor: [f64; 2],
    pub busy: bool,
    /// Towards the wall, and how far it is from the pelvis.
    pub wall: [f64; 3],
    pub down: bool,
    /// Kilograms in each hand.
    pub held: [f64; 2],
}

/// The same in the heading frame the body felt itself in.
pub fn asked(k: &Wish, root: V3, yaw: f64, o: &mut [f32]) {
    let back = rot_y(-yaw);
    let v = back * v3(k.vel[0], 0.0, k.vel[1]);
    let e = k.heading - yaw;
    let d = if k.vel == [0.0; 2] { back * v3(k.anchor[0] - root.x, 0.0, k.anchor[1] - root.z) } else { V3::ZERO };
    let d = d * (REACH / d.length().max(REACH));
    let near = (NEAR - k.wall[2]).clamp(0.0, NEAR);
    let w = back * v3(k.wall[0], 0.0, k.wall[1]) * near;
    for (o, x) in o.iter_mut().zip([v.x, v.z, sin(e), cos(e), k.crouch, d.x * 2.0, d.z * 2.0, k.busy as u8 as f64, w.x, w.z, near, k.down as u8 as f64, k.held[0] * 0.25, k.held[1] * 0.25]) { *o = x as f32; }
}

/// Pelvis height over leg length from which a body that was down is on its feet again.
pub const UP: f64 = 0.75;
/// Nobody crawls faster, m/s.
pub const CRAWL: f64 = 0.45;
/// How much stronger than in everyday movement someone is who gets off the floor.
pub const ZEAL: f64 = 1.5;
/// Seconds of hardly moving after which someone tries to get up over the other side.
const PATIENCE: f64 = 0.8;
/// Whether a body counts as on the floor, by its pelvis height over leg length: once down, until well up again.
pub fn floored(was: bool, high: f64) -> bool { high < if was { UP } else { 0.4 } }

impl Wish {
    /// On the floor there are three things to ask for: to get up (no crouch), to crawl (crouched, with a speed) or to
    /// lie there (crouched, without one). `root` and `yaw` are where the body feels it is.
    pub fn on_floor(&mut self, up: bool, root: V3, yaw: f64) {
        let v = self.vel[0].hypot(self.vel[1]);
        self.crouch = if up { 0.0 } else { 1.0 };
        self.anchor = [root.x, root.z];
        let k = if up || v < 0.05 { 0.0 } else { (CRAWL / v).min(1.0) };
        self.heading = if k > 0.0 { self.vel[0].atan2(self.vel[1]) } else { yaw };
        self.vel = self.vel.map(|x| x * k);
    }
}

/// Whoever feels the strength go sinks into a crouch while there is some left.
pub fn sink(tone: f64) -> f64 { ((0.92 - tone) / 0.42).clamp(0.0, 1.0) }

/// How far someone has let go of the muscles, from the last beat's value. `lain` is how long they have been on the
/// floor with nothing to do there, `pace` how fast the body still moves.
pub fn let_go(slack: f64, lain: f64, pace: f64) -> f64 {
    (slack + if lain > 0.35 && (pace < 0.9 || lain > 1.2) { BEAT / 0.6 } else { -BEAT / 0.3 }).clamp(0.0, 1.0)
}

/// A muscle that has let go follows the joint, with a faint pull towards lying straight.
pub fn slacken(want: f32, slack: f64, c: f32, rest: f32) -> f32 { want + (c + 0.12 * (rest - c) - want) * slack as f32 }

fn twin(s: usize) -> usize { match s { 6..=9 | 14..=17 => s + 4, 10..=13 | 18..=21 => s - 4, _ => s } }

/// For each active axis, which one is its mirror image and with what sign.
pub fn mirror_axes(act: &[(usize, usize)]) -> Vec<(usize, f32)> {
    act.iter().map(|&(j, k)| { let t = twin(j + 1); (act.iter().position(|&x| x == (t - 1, k)).unwrap(), if t == j + 1 && k > 0 { -1.0 } else { 1.0 }) }).collect()
}

/// Index and sign that turn a controller's inputs, and its outputs, into their left-right mirror image.
pub fn mirrors(act: &[(usize, usize)]) -> (Vec<(usize, f32)>, Vec<(usize, f32)>) {
    let joints = mirror_axes(act);
    let mut o: Vec<(usize, f32)> = vec![(0, 1.0)];
    // Directions flip across, spins flip along.
    let vec = |o: &mut Vec<(usize, f32)>, src: usize, spin: bool| for i in 0..3 { o.push((src + i, if (i == 0) != spin { -1.0 } else { 1.0 })); };
    for k in 0..8 { vec(&mut o, 1 + 3 * k, k == 2); }
    for _ in 0..2 { let at = o.len(); for &(i, s) in &joints { o.push((at + i, s)); } }
    let at = o.len();
    for i in [2, 3, 0, 1, 5, 4, 7, 6, 8] { o.push((at + i, 1.0)); }
    let at = o.len();
    for i in [1, 0, 3, 2] { vec(&mut o, at + 3 * i, false); }
    debug_assert_eq!(o.len(), FELT);
    for _ in 0..2 { let at = o.len(); for &(i, s) in &joints { o.push((at + i, s)); } }
    let at = o.len();
    for j in 0..JOINTS { o.push((at + twin(j + 1) - 1, 1.0)); }
    let at = o.len();
    for i in 0..4 { o.push((at + i, 1.0)); }
    debug_assert_eq!(o.len(), SELF);
    for (i, s) in [(0, -1.0), (1, 1.0), (2, -1.0), (3, 1.0), (4, 1.0), (5, -1.0), (6, 1.0), (7, 1.0), (8, -1.0), (9, 1.0), (10, 1.0), (11, 1.0), (13, 1.0), (12, 1.0)] { o.push((SELF + i, s)); }
    let mut a = joints;
    for i in 0..OUT - ACTS { a.push((ACTS + i, 1.0)); }
    (o, a)
}

/// What turns senses and wishes into muscle targets.
#[derive(Clone, Debug, PartialEq)]
pub enum Net {
    /// The will nudges in a space of skills; the habits say which skill usually follows from the senses alone; the body turns senses and skill into targets.
    Three { will: Policy, habits: Policy, body: Policy },
    /// One network that learned from those three.
    One(Policy),
}

impl Net {
    fn read(b: &[u8]) -> Option<Self> {
        let whole = |p: &Policy| p.inputs() == SELF + ASK;
        let Some(mut b) = b.strip_prefix(b"PGS1") else { return Policy::read(b).filter(whole).map(Net::One) };
        let mut next = || Policy::read(part(&mut b)?);
        let (will, habits, body) = (next()?, next()?, next()?);
        (whole(&will) && habits.inputs() == SELF).then_some(Net::Three { will, habits, body })
    }

    /// Muscle orders from `SELF + ASK` inputs.
    fn decide(&self, o: &[f32]) -> Vec<f32> {
        let mut out = vec![];
        match self {
            Net::One(p) => p.eval(o, &mut out),
            Net::Three { will, habits, body } => {
                let (mut nudge, mut z) = (vec![], vec![]);
                will.eval(o, &mut nudge);
                habits.eval(&o[..SELF], &mut z);
                let mut x = o[..SELF].to_vec();
                x.extend(z.iter().zip(&nudge).map(|(a, b)| a + b));
                body.eval(&x, &mut out);
            }
        }
        out
    }
}

/// A byte count, then that many bytes.
fn part<'a>(b: &mut &'a [u8]) -> Option<&'a [u8]> {
    let n = u32::from_le_bytes(b.get(..4)?.try_into().unwrap()) as usize;
    let p = b.get(4..4 + n)?;
    *b = &b[4 + n..];
    Some(p)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skills {
    /// Everything on the feet, and falling.
    pub feet: Net,
    /// Getting up from the floor and crawling on it.
    pub floor: Option<Net>,
}

impl Skills {
    /// Either `PGF1` and two parts, for the feet and for the floor, or the first of them alone. A part is a byte count and
    /// one network as `Policy` reads it, or `PGS1` and three parts of one network each. Little endian.
    pub fn read(b: &[u8]) -> Option<Self> {
        let Some(mut b) = b.strip_prefix(b"PGF1") else { return Net::read(b).map(|feet| Skills { feet, floor: None }) };
        Some(Skills { feet: Net::read(part(&mut b)?)?, floor: Some(Net::read(part(&mut b)?)?) })
    }

    /// The file `read` reads, from the bytes of its two parts.
    pub fn join(feet: &[u8], floor: &[u8]) -> Vec<u8> {
        let mut o = b"PGF1".to_vec();
        for p in [feet, floor] { o.extend((p.len() as u32).to_le_bytes()); o.extend(p); }
        o
    }

    /// Muscle orders from `SELF + ASK` inputs for somebody on their feet.
    pub fn decide(&self, o: &[f32]) -> Vec<f32> { self.feet.decide(o) }
}

/// A body run by its skills.
#[derive(Clone)]
pub struct Life {
    pub net: Arc<Skills>,
    /// Newest last.
    felt: Vec<([f32; FELT], V3, f64)>,
    /// On the floor, until well up again.
    pub down: bool,
    /// For how long it has been down.
    lain: f64,
    /// For how long it has had nothing to do there, and how far the muscles have let go.
    idle: f64,
    slack: f64,
    /// What the body has made of the wishes so far: velocity, facing, crouch.
    eased: Option<Way>,
    /// How far the skills of the floor have taken over.
    low: f64,
    tumble: super::tumble::Tumble,
    /// Stepping round on the spot.
    turns: bool,
    /// How long the present try at getting up has led nowhere, and whether it is being tried the other way round.
    vain: f64,
    other: bool,
}

/// How fast wishes may change and how far they may go: m/s², rad/s, how far ahead of the hips a new facing may run,
/// speed ahead, speed sideways or backwards, crouch and how fast it comes.
pub struct Reach { pub gain: f64, pub turn: f64, pub lead: f64, pub ahead: f64, pub aside: f64, pub low: f64, pub sink: f64 }

/// What the present weights can follow without falling (`examples/player.rs`). Widen it as training does.
pub const GAME: Reach = Reach { gain: 3.0, turn: 3.0, lead: 0.6, ahead: 1.3, aside: 0.7, low: 0.5, sink: 1.5 };

/// The same with free arms, which can run.
pub const FREE: Reach = Reach { ahead: 3.0, ..GAME };

/// The speed aside or backwards of a body thrown off its feet, which does not choose its pace.
const THROWN: f64 = 1.3;

/// Velocity, facing and crouch.
pub type Way = ([f64; 2], f64, f64);

/// Speed of the steps that turn someone on the spot.
const STEPS: f64 = 0.3;

/// Nobody can be asked for a step change: speed builds and fades, the hips turn at a rate, and going sideways or
/// backwards is slower than going ahead. Everything starts on the very next beat.
pub fn ease(k: &Reach, was: Way, to: Way, yaw: f64) -> Way {
    let near = |a: f64| sin(a).atan2(cos(a));
    let (vel, heading, crouch) = to;
    let turn = near(heading - was.1).clamp(-k.turn * BEAT, k.turn * BEAT);
    let face = yaw + near(was.1 + turn - yaw).clamp(-k.lead, k.lead);
    let v = vel[0].hypot(vel[1]);
    let off = if v > 0.0 { near(vel[0].atan2(vel[1]) - face).abs() } else { 0.0 };
    let most = (k.ahead + (k.aside - k.ahead) * ((off - 0.5) / 0.6).clamp(0.0, 1.0)) * (1.0 - 0.4 * was.2);
    let to = vel.map(|x| if v > most { x * most / v } else { x });
    let d = [to[0] - was.0[0], to[1] - was.0[1]];
    let part = (k.gain * BEAT / d[0].hypot(d[1]).max(1e-9)).min(1.0);
    let low = crouch.min(k.low);
    ([was.0[0] + d[0] * part, was.0[1] + d[1] * part], face, was.2 + (low - was.2).clamp(-k.sink * BEAT, k.sink * BEAT))
}

/// Where a stop from here will end.
pub fn halt(root: V3, vel: [f64; 2]) -> [f64; 2] { [root.x + vel[0] * 0.2, root.z + vel[1] * 0.2] }

/// People see what stands or lies in their way and slow down before it, or go along it. What is lighter than this gets kicked aside, kg.
const LIGHT: f64 = 3.2;
fn heed(p: &Person, w: &World, vel: [f64; 2]) -> [f64; 2] {
    thread_local!(static ROOM: SharedShape = SharedShape::cylinder(0.76, 0.17));
    let mut v = v3(vel[0], 0.0, vel[1]);
    let hips = w.origin(p.seg[PELVIS]);
    let from = Pose::from_parts(v3(hips.x, p.balance.floor + 0.81, hips.z), Q::IDENTITY);
    for _ in 0..3 {
        let speed = v.length();
        if speed < 0.05 { break; }
        let (way, far) = (v / speed, 0.4 + 0.2 * speed + 0.2 * speed * speed);
        let hit = ROOM.with(|room| w.sweep(room, from, way, far, |w, c| {
            let c = &w.colliders[c as usize];
            let b = &w.bodies[c.body as usize];
            if p.seg.contains(&c.body) || (c.body != 0 && b.m < LIGHT) { return true; }
            let at = w.collider_pose(c) * c.bc - from.translation;
            (at - way * at.dot(way).clamp(0.0, far)).length() > c.bh.length() + 0.8
        }));
        let Some(hit) = hit else { break };
        let n = v3(hit.normal.x, 0.0, hit.normal.z);
        if n.length() < 0.3 { break; }
        let n = n.normalize();
        let (closing, may) = (-v.dot(n), f64::max(2.2 * (hit.t * -way.dot(n) - 0.12), 0.0));
        if closing <= may { break; }
        v += n * (closing - may);
    }
    [v.x, v.z]
}

impl Life {
    pub fn new(net: Arc<Skills>) -> Self { Life { net, felt: vec![], down: false, lain: 0.0, idle: 0.0, slack: 0.0, low: 0.0, tumble: Default::default(), turns: false, vain: 0.0, other: false, eased: None } }

    /// On the way up from the floor, or crawling.
    pub fn rises(&self) -> bool { self.low > 0.3 }
    /// Lying there or on the way up from it.
    pub fn on_floor(&self) -> bool { self.down || self.rises() }

    pub fn beat(&mut self, p: &mut Person, w: &World) {
        let arms = [5, 9].map(|a| (a..a + 4).any(|j| p.muscles[j].over_w.max_element() > 0.5));
        // What a busy hand holds is not a touch.
        for (i, h) in [HAND_L, HAND_R].into_iter().enumerate() { if arms[i] { p.load[h] = 0.0; } }
        let busy = arms[0] || arms[1];
        let held = p.shooter.as_ref().map_or(p.drives.carried, |s| s.carried(w));
        let s = self.snap(p, w);
        let mut o = [0f32; SELF + ASK];
        let yaw = feel(&s, &mut o);
        let now = (o[..FELT].try_into().unwrap(), s.o[0], yaw);
        if self.felt.is_empty() { self.felt = vec![now; DELAY]; }
        self.felt.push(now);
        while self.felt.len() > DELAY + 1 { self.felt.remove(0); }
        let (felt, root, yaw) = &self.felt[0];
        o[..FELT].copy_from_slice(felt);
        let of = |f: &dyn Fn(usize, usize) -> f64| -> [f32; ACTS] { std::array::from_fn(|i| f(p.act[i].0, p.act[i].1) as f32) };
        // What the muscles are being told, whoever is telling them.
        let pull = |m: &super::Muscle, x: V3, k: usize| if m.kp[k] > 0.0 { (x[k] / (m.kp[k] * m.stiff[k])).clamp(-0.6, 0.6) } else { 0.0 };
        let want = of(&|j, k| { let m = &p.muscles[j]; m.want[k] + (m.over[k] - m.want[k]) * m.over_w[k] + m.bias[k] + m.jolt[k] + pull(m, m.push, k) });
        let lag = of(&|j, k| { let m = &p.muscles[j]; m.lag[k] + pull(m, m.push_lag, k) });
        let f = |v: &[f64]| -> [f32; ACTS] { std::array::from_fn(|i| v[i] as f32) };
        let strength: [f32; JOINTS] = std::array::from_fn(|j| ((p.muscles[j].cap_neg + p.muscles[j].cap_pos).element_sum() / 6.0) as f32);
        known(&want, &lag, &f(&p.rest_c), &f(&p.scale), &strength, p.def.height as f32, p.def.mass as f32, (p.vigor * p.strain) as f32, p.tone as f32, &mut o[FELT..SELF]);
        let vel = if p.cmd.vel[0].abs() + p.cmd.vel[1].abs() > 0.05 { heed(p, w, p.cmd.vel) } else { [0.0; 2] };
        let high = (s.o[0].y - s.floor) / p.leg;
        self.down = floored(self.down, high);
        // The present weights turn the hips over planted feet and stay like that: a few short steps bring the feet round.
        let off = p.cmd.heading - *yaw;
        let off = sin(off).atan2(cos(off)).abs();
        let feet = [FOOT_L, FOOT_R].map(|f| { let a = p.cmd.heading - yaw_of(w.kin[p.seg[f] as usize].q); sin(a).atan2(cos(a)).abs() }).into_iter().fold(0.0, f64::max);
        self.turns = !self.down && !p.cmd.thrown && vel == [0.0; 2] && (off > 0.7 || feet > 0.8 || self.turns && (off > 0.3 || feet > 0.5));
        let vel = if self.turns { [sin(*yaw), cos(*yaw)].map(|x| x * STEPS) } else { vel };
        let reach = if busy { GAME } else { FREE };
        let reach = if p.cmd.thrown { Reach { aside: THROWN, ..reach } } else { reach };
        let (vel, heading, crouch) = ease(&reach, self.eased.unwrap_or(([0.0; 2], *yaw, 0.0)), (vel, p.cmd.heading, p.cmd.crouch), *yaw);
        self.eased = Some(if self.down { ([0.0; 2], *yaw, 0.0) } else { (vel, heading, crouch) });
        // Coming to a stop, the place to stand is wherever that ends.
        if vel != [0.0; 2] { p.cmd.anchor = halt(*root, vel); }
        let mut wish = Wish { vel, heading, crouch, anchor: p.cmd.anchor, busy, wall: p.drives.wall, down: self.down, held };
        wish.crouch = wish.crouch.max(sink(p.tone));
        self.lain = if self.down { self.lain + BEAT } else { 0.0 };
        if self.down {
            let leg = |r: std::ops::Range<usize>| strength[r].iter().fold(1.0, |a: f32, b| a.min(*b)) as f64;
            let able = 0.5 * (leg(13..16) + leg(17..20)) * p.tone > 0.65 && p.cmd.crouch < 0.5 && self.net.floor.is_some();
            // The shock has to pass first, sooner for some than for others, and soonest for who has a gun in the hand.
            let shock = if p.shooter.as_ref().is_some_and(|s| s.gun.is_some()) { 0.25 } else { 0.7 + 1.3 * (p.def.mass * 0.37).fract() };
            // The present floor part only knows how to get up: nobody crawls yet.
            wish.vel = [0.0; 2];
            wish.on_floor(able && self.lain > shock, *root, *yaw);
            // Where it ends up is where it will want to stand.
            p.cmd.anchor = wish.anchor;
        }
        self.idle = if self.down && wish.crouch == 1.0 && wish.vel == [0.0; 2] { self.idle + BEAT } else { 0.0 };
        self.slack = let_go(self.slack, self.idle, s.com_v.length());
        let busy_there = self.down && (wish.crouch == 0.0 || wish.vel != [0.0; 2]);
        self.low = if self.net.floor.is_some() { (self.low + if busy_there { BEAT / 0.2 } else { -BEAT / 0.4 }).clamp(0.0, 1.0) } else { 0.0 };
        p.strain = 1.0 + (ZEAL - 1.0) * self.low;
        // Whoever sits or lies there and gets no further tries it over the other side.
        self.vain = if busy_there && high < 0.5 && s.com_v.length() < 0.15 { self.vain + BEAT } else { 0.0 };
        if self.vain > PATIENCE { (self.vain, self.other) = (0.0, !self.other); }
        let mut decide = |net: &Net, wish: &Wish| {
            asked(wish, *root, *yaw, &mut o[SELF..]);
            net.decide(&o.map(|x| x.clamp(-10.0, 10.0)))
        };
        let mut a = if self.low < 1.0 { decide(&self.net.feet, &wish) } else { vec![0.0; OUT] };
        if let (Some(floor), true) = (&self.net.floor, self.low > 0.0) {
            // Until it has handed over, the floor's part goes on getting up.
            if !busy_there { wish.on_floor(true, *root, *yaw); wish.down = true; }
            let b = if self.other {
                let (senses, orders) = mirrors(&p.act);
                asked(&wish, *root, *yaw, &mut o[SELF..]);
                let b = floor.decide(&senses.iter().map(|&(i, s)| (o[i] * s).clamp(-10.0, 10.0)).collect::<Vec<_>>());
                orders.iter().map(|&(i, s)| b[i] * s).collect()
            } else { decide(floor, &wish) };
            for (a, b) in a.iter_mut().zip(b) { *a += (b.clamp(-4.0, 4.0) - *a) * self.low as f32; }
        }
        self.tumble.beat(s.com_v, s.chest * V3::Y, s.pelvis * V3::Z, high, *yaw, BEAT);
        let lost = self.tumble.on * (1.0 - self.low);
        // Legs that lose their strength give: the knees fold long before nothing is left.
        let give = [13, 17].map(|j| ((0.8 - (strength[j] + strength[j + 1]) as f64 * 0.5 * p.tone) / 0.45).clamp(0.0, 1.0));
        for (i, &(j, k)) in p.act.iter().enumerate() {
            let r = &w.joints[p.joint[j] as usize];
            let fold = if j < 13 || k > 0 { 0.0 } else { give[(j - 13) / 4] * [0.5, 1.2, 0.45, 0.0][(j - 13) % 4] };
            let mut want = p.rest_c[i] + p.scale[i] * a[i] as f64 + fold;
            if j >= 13 && (j - 13) % 4 < 3 {
                let to = if k == 0 { self.tumble.leg((j - 13) / 4)[(j - 13) % 4] } else { p.rest_c[i] };
                want += (to - want) * lost;
            }
            let want = want.clamp(r.lo[k] - 0.4, r.hi[k] + 0.4);
            p.muscles[j].want[k] = slacken(want as f32, self.slack, s.c[i], p.rest_c[i] as f32) as f64;
        }
        for (g, i) in [0, 1, 2, 0].into_iter().enumerate() { p.brace[g] = brace(a[ACTS + i]) as f64 * (1.0 - self.slack) + 0.5 * self.slack; }
        p.brace[0] += (self.tumble.firm() - p.brace[0]) * lost;
        p.action = a;
    }

    fn snap(&self, p: &Person, w: &World) -> Snap {
        let k = |s: usize| &w.kin[p.seg[s] as usize];
        let o: [V3; SEGS] = std::array::from_fn(|s| w.origin(p.seg[s]));
        let (com, com_v) = p.com(w);
        let j = |i: usize| &w.joints[p.joint[p.act[i].0] as usize];
        Snap { v: w.point_vel(p.seg[PELVIS], o[PELVIS]), w: k(PELVIS).w, pelvis: k(PELVIS).q, chest: k(CHEST).q, head: k(HEAD).q, o, com, com_v, c: std::array::from_fn(|i| j(i).c[p.act[i].1] as f32), cdot: std::array::from_fn(|i| j(i).cdot[p.act[i].1] as f32),
            load: p.load.map(|x| x as f32), floor: p.balance.floor, leg: p.leg }
    }
}
