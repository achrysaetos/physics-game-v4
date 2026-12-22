//! What reaches the learned controller and how its orders reach the muscles. Training and the game share
//! every line of this, so the network meets the same numbers in both.
use super::*;

/// How often the senses are sampled and how often an order goes out.
pub const SENSE_HZ: f64 = 60.0;
pub const THINK_HZ: f64 = 30.0;
/// Sensing delay in samples: 67 ms from touch or tilt to a decision.
pub const DELAY: usize = 4;

/// Pelvis height over leg length below which a person is down rather than standing.
pub const DOWN: f64 = 0.45;

/// Coordinates the nervous system drives.
pub const ACT: usize = 47;
/// Joint targets, then stiffness of left leg, right leg, trunk and arms.
pub const ORDERS: usize = ACT + 4;
pub const FRAME: usize = 28 + 2 * ACT + SEGS + 18;
const OLD: usize = 23;
/// Senses also remembered from this many samples earlier.
const BACK: [usize; 2] = [3, 7];
pub const SPAN: usize = DELAY + BACK[1] + 2;
pub const WISHES: usize = 5 + 3 + 13 + 4;
const SELF: usize = JOINTS + 4;
pub const OBS: usize = FRAME + 2 * OLD + SELF + ACT + ORDERS + WISHES;
/// Where the wishes start. They are zero for most of a life, so training must not scale them by their spread.
pub const WISH_AT: usize = OBS - WISHES;

/// One moment of one body.
#[derive(Clone)]
pub struct Snap {
    pub o: [V3; SEGS],
    pub com: [V3; SEGS],
    pub q: [Q; SEGS],
    pub v: [V3; SEGS],
    pub w: [V3; SEGS],
    pub c: [V3; JOINTS],
    pub cdot: [V3; JOINTS],
    /// Outside force on each segment as a share of body weight, averaged since the last sample.
    pub load: [f64; SEGS],
    pub floor: f64,
}

/// Fixed facts about one body.
#[derive(Clone)]
pub struct Build {
    pub m: [f64; SEGS],
    pub mass: f64,
    pub leg: f64,
    pub height: f64,
    pub act: Vec<(usize, usize)>,
    pub rest_c: Vec<f64>,
    pub scale: Vec<f64>,
}

/// What the person is trying to do, beyond staying upright.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drives {
    /// Velocity over the ground in world x, z, and where to face.
    pub vel: [f64; 2],
    pub heading: f64,
    /// 0 standing tall, 1 a deep crouch, 2 staying down on the floor.
    pub crouch: f64,
    /// Nearest wall within reach: direction towards it in world x, z, and distance. Zero direction for none.
    pub wall: [f64; 3],
    /// A place on the body to cover with the hands (world point) and how much it matters, 0 to 1.
    pub guard: V3,
    pub guard_w: f64,
    /// Where danger is, as a world direction x, z, and how frightening it is.
    pub threat: [f64; 2],
    pub fear: f64,
    /// Something to grab (world point), how much it is wanted, and which hands hold on.
    pub grab: V3,
    pub grab_w: f64,
    pub holding: [f64; 2],
    /// Share of each arm that someone else controls (aiming, reloading), and mass in each hand in kilograms.
    pub arm_taken: [f64; 2],
    pub carried: [f64; 2],
}

#[derive(Clone, Default)]
pub struct Mind {
    pub frames: Vec<[f32; FRAME]>,
    pub last: Vec<f32>,
    pub delay: usize,
}

pub struct Ground { pub yaw: f64, pub turn: Q, pub com: V3, pub vel: V3 }

/// Heading, centre of mass and its velocity.
pub fn ground(b: &Build, s: &Snap) -> Ground {
    let yaw = yaw_of(s.q[PELVIS]);
    let (mut c, mut v) = (V3::ZERO, V3::ZERO);
    for i in 0..SEGS { c += s.com[i] * b.m[i]; v += s.v[i] * b.m[i]; }
    let m: f64 = b.m.iter().sum();
    Ground { yaw, turn: rot_y(-yaw), com: c / m, vel: v / m }
}

pub fn frame(b: &Build, s: &Snap) -> [f32; FRAME] {
    let g = ground(b, s);
    let mut o = [0f32; FRAME];
    let mut n = 0;
    let mut put = |x: f64| { o[n] = x as f32; n += 1; };
    let l = 1.0 / b.leg;
    let hip = s.o[PELVIS];
    let r = |v: V3| g.turn * v;
    let pv = s.v[PELVIS] - s.w[PELVIS].cross(s.com[PELVIS] - hip);
    // The first OLD entries are the ones kept from earlier samples too.
    put(((hip.y - s.floor) * l - 1.0) * 2.0);
    for (v, k) in [(r(s.q[PELVIS] * V3::Y), 1.0), (r(pv), 0.5), (r(s.w[PELVIS]), 0.25), (r(g.vel), 0.5), (r(g.com - (s.o[FOOT_L] + s.o[FOOT_R]) * 0.5), l), (r(s.q[CHEST] * V3::Y), 1.0)] { for x in v.to_array() { put(x * k); } }
    for i in [FOOT_L, TOES_L, FOOT_R, TOES_R] { put(s.load[i].min(3.0)); }
    for (v, k) in [(r(s.q[PELVIS] * V3::Z), 1.0), (r(s.q[HEAD] * V3::Y), 1.0)] { for x in v.to_array() { put(x * k); } }
    for &(j, k) in &b.act { put(s.c[j][k]); }
    for &(j, k) in &b.act { put(s.cdot[j][k] * 0.1); }
    for i in 0..SEGS { if !matches!(i, FOOT_L | TOES_L | FOOT_R | TOES_R) { put(s.load[i].min(3.0)); } }
    for i in [FOOT_L, TOES_L, FOOT_R, TOES_R, HAND_L, HAND_R] { for x in r(s.o[i] - hip).to_array() { put(x * l); } }
    // Speed of the head, which the inner ear feels.
    put(r(s.w[HEAD]).x * 0.1);
    put(r(s.w[HEAD]).y * 0.1);
    put(r(s.w[HEAD]).z * 0.1);
    debug_assert_eq!(n, FRAME);
    o
}

impl Mind {
    pub fn new(delay: usize) -> Self { Mind { frames: vec![], last: vec![0.0; ORDERS], delay } }

    pub fn feel(&mut self, f: [f32; FRAME]) {
        if self.frames.is_empty() { self.frames = vec![f; SPAN]; return; }
        self.frames.remove(0);
        self.frames.push(f);
    }

    /// `cap` is the strength left in each joint and `lag` where the muscles are being pulled to now.
    pub fn observe(&self, b: &Build, s: &Snap, d: &Drives, cap: &dyn Fn(usize) -> f64, vigor: f64, tone: f64, lag: &dyn Fn(usize, usize) -> f64, out: &mut [f32]) {
        let mut n = 0;
        let now = SPAN - 1 - self.delay.min(SPAN - 1 - BACK[1]);
        out[..FRAME].copy_from_slice(&self.frames[now]);
        n += FRAME;
        for k in BACK { out[n..n + OLD].copy_from_slice(&self.frames[now - k][..OLD]); n += OLD; }
        let mut put = |x: f64| { out[n] = x as f32; n += 1; };
        for j in 0..JOINTS { put(cap(j)); }
        put((b.height - 1.72) * 5.0);
        put((b.mass / (b.height * b.height) - 24.0) * 0.15);
        put((vigor - 1.0) * 3.0);
        put(tone);
        for (i, &(j, k)) in b.act.iter().enumerate() { put((lag(j, k) - b.rest_c[i]) / b.scale[i]); }
        for i in 0..ORDERS { put(self.last[i] as f64); }
        let yaw = yaw_of(s.q[PELVIS]);
        let turn = rot_y(-yaw);
        let flat = |x: f64, z: f64| { let v = turn * v3(x, 0.0, z); (v.x, v.z) };
        let near = |p: V3| { let v = turn * (p - s.o[PELVIS]) / b.leg; let m = v.length(); if m > 1.5 { v * (1.5 / m) } else { v } };
        let v = flat(d.vel[0], d.vel[1]);
        put(v.0);
        put(v.1);
        put(sin(d.heading - yaw));
        put(cos(d.heading - yaw) - 1.0);
        put(d.crouch);
        let v = flat(d.wall[0], d.wall[1]);
        let k = if d.wall[0] == 0.0 && d.wall[1] == 0.0 { 0.0 } else { (1.2 - d.wall[2]).clamp(0.0, 1.2) };
        put(v.0 * k);
        put(v.1 * k);
        put(k);
        let p = near(d.guard) * d.guard_w;
        for x in [p.x, p.y, p.z, d.guard_w] { put(x); }
        let v = flat(d.threat[0], d.threat[1]);
        for x in [v.0 * d.fear, v.1 * d.fear, d.fear] { put(x); }
        let p = near(d.grab) * d.grab_w;
        for x in [p.x, p.y, p.z, d.grab_w, d.holding[0], d.holding[1]] { put(x); }
        for x in [d.arm_taken[0], d.arm_taken[1], d.carried[0] * 0.25, d.carried[1] * 0.25] { put(x); }
        debug_assert_eq!(n, OBS);
    }
}

/// Joint target ordered for driven coordinate `i`.
pub fn target(b: &Build, a: &[f32], i: usize) -> f64 { b.rest_c[i] + b.scale[i] * (a[i] as f64).clamp(-3.0, 3.0) }

/// Stiffness of left leg, right leg, trunk, arms.
pub fn brace(a: &[f32], i: usize) -> f64 { (1.0 + 0.5 * a[ACT + i] as f64).clamp(0.35, 1.8) }

fn twin(s: usize) -> usize { match s { 6..=9 | 14..=17 => s + 4, 10..=13 | 18..=21 => s - 4, _ => s } }

/// Index and sign that turn orders, and an observation, into their left-right mirror image.
pub fn mirrors(act: &[(usize, usize)]) -> (Vec<(usize, f32)>, Vec<(usize, f32)>) {
    let joints: Vec<(usize, f32)> = act.iter().map(|&(j, k)| {
        let t = twin(j + 1);
        let i = act.iter().position(|&x| x == (t - 1, k)).unwrap();
        (i, if t == j + 1 && k > 0 { -1.0 } else { 1.0 })
    }).collect();
    let mut a = joints.clone();
    for i in [1, 0, 2, 3] { a.push((ACT + i, 1.0)); }
    let mut o: Vec<(usize, f32)> = vec![];
    let vec = |o: &mut Vec<(usize, f32)>, src: usize, spin: bool| for i in 0..3 { o.push((src + i, if (i == 0) != spin { -1.0 } else { 1.0 })); };
    let head = |o: &mut Vec<(usize, f32)>, at: usize| {
        o.push((at, 1.0));
        for (k, spin) in [false, false, true, false, false, false].into_iter().enumerate() { vec(o, at + 1 + 3 * k, spin); }
        for i in [2, 3, 0, 1] { o.push((at + 19 + i, 1.0)); }
    };
    head(&mut o, 0);
    vec(&mut o, 23, false);
    vec(&mut o, 26, false);
    let mut at = 29;
    for _ in 0..2 { for &(i, s) in &joints { o.push((at + i, s)); } at += ACT; }
    let rest: Vec<usize> = (0..SEGS).filter(|i| !matches!(*i, FOOT_L | TOES_L | FOOT_R | TOES_R)).collect();
    for &i in &rest { o.push((at + rest.iter().position(|&x| x == twin(i)).unwrap(), 1.0)); }
    at += rest.len();
    for i in [2, 3, 0, 1, 5, 4] { vec(&mut o, at + 3 * i, false); }
    at += 18;
    vec(&mut o, at, true);
    at += 3;
    debug_assert_eq!(at, FRAME);
    for _ in 0..2 { head(&mut o, at); at += OLD; }
    for j in 0..JOINTS { o.push((at + twin(j + 1) - 1, 1.0)); }
    at += JOINTS;
    for i in 0..4 { o.push((at + i, 1.0)); }
    at += 4;
    for &(i, s) in &joints { o.push((at + i, s)); }
    at += ACT;
    for &(i, s) in &a { o.push((at + i, s)); }
    at += ORDERS;
    let mut sg = |o: &mut Vec<(usize, f32)>, l: &[(usize, f32)]| { for &(i, s) in l { o.push((at + i, s)); } at += l.len(); };
    sg(&mut o, &[(0, -1.0), (1, 1.0), (2, -1.0), (3, 1.0), (4, 1.0)]);
    sg(&mut o, &[(0, -1.0), (1, 1.0), (2, 1.0)]);
    sg(&mut o, &[(0, -1.0), (1, 1.0), (2, 1.0), (3, 1.0)]);
    sg(&mut o, &[(0, -1.0), (1, 1.0), (2, 1.0)]);
    sg(&mut o, &[(0, -1.0), (1, 1.0), (2, 1.0), (3, 1.0), (5, 1.0), (4, 1.0)]);
    sg(&mut o, &[(1, 1.0), (0, 1.0), (3, 1.0), (2, 1.0)]);
    debug_assert_eq!(o.len(), OBS);
    (o, a)
}
