//! Finishing school of the balance controller: what a body does in long contact with floor and walls, hurt, limp or
//! shoved, practised in the solver itself, sixteen people at a time. Rewards, resets and the motion prior's view of a
//! body live here; the senses are `person::track`, the same code the game runs. Native, AVX-512.
use crate::batch::{self, follow::{self, CROUCH, HIP}, simd::L, Batch, Pose, Shape};
use crate::body::Material;
use crate::math::*;
use crate::person::{track::{self, Snap, *}, *};

/// Sampled poses the motion prior judges together: this many beats ago.
pub const AGO: [usize; 4] = [10, 5, 2, 0];
const KEEP: usize = 11;
/// Pelvis height over leg length below which there is no saving it.
const DOWN: f64 = 0.45;
/// Coordinates of hands and forearm roll are left out: the captures are poor there.
const STILL: usize = 65;
pub const STYLE: usize = AGO.len() * STILL + 4;
/// Where a style row says that the body is on the floor, and that it ought to be calm.
pub const LOW: usize = STYLE - 4;
pub const CALM: usize = STYLE - 3;
pub const OBS: usize = SELF + ASK;
pub const EXTRA: usize = 48;
pub const PRIV: usize = OBS + FELT + EXTRA;
/// Places in the diary of a life: how many beats it had, and what it did while asked to walk or while down.
pub const COUNT: usize = 19;
pub const GOING: usize = 20;
pub const INFO: usize = GOING + 14;

macro_rules! knobs { ($($k:ident),*) => {
    /// What a lesson asks for: how often things happen, how hard, and what they cost.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Task { $(pub $k: f64),* }
    impl Task { pub fn set(&mut self, name: &str, x: f64) { match name { $(stringify!($k) => self.$k = x,)* _ => panic!("no knob called {name}") } } }
} }
knobs!(push, speed, turn, crouch, hurt, vary, play_falls, load, still, effort, clip_start, smooth, slip, calm, care, arms, wall, limp, down, jolt, run, crawl, rise, hard);

/// A pose as the motion prior sees it.
#[derive(Clone)]
pub struct Still { o: [V3; SEGS], q: Q, c: [f32; ACTS] }
const STILL0: Still = Still { o: [V3::ZERO; SEGS], q: Q::IDENTITY, c: [0.0; ACTS] };

/// Which of the active axes the prior looks at.
fn judged(act: &[(usize, usize)]) -> Vec<usize> { (0..ACTS).filter(|&i| { let (j, k) = act[i]; !matches!(j + 1, HAND_L | HAND_R) && !(matches!(j + 1, 8 | 12) && k == 2) }).collect() }
fn arm_axis(act: &[(usize, usize)], i: usize) -> bool { follow::arm(act[i].0) }

/// Whether each number of the prior's view belongs to an arm.
fn style_arms(act: &[(usize, usize)], seen: &[usize]) -> Vec<bool> {
    let mut m = vec![];
    for _ in AGO {
        m.extend([false; 9]);
        m.extend(seen.iter().map(|&i| arm_axis(act, i)));
        for hand in [false, false, true, true, false] { m.extend([hand; 3]); }
    }
    m.extend([false; 4]);
    m
}

/// Four poses seen from where the last one stands and faces, then whether it is on the floor, whether it should be
/// calm, how tall, and whether the arms are busy with something the examples know nothing about, which hides them.
fn style(p: [&Still; 4], leg: f64, act: &[(usize, usize)], seen: &[usize], low: bool, calm: bool, tall: f64, busy: bool, out: &mut [f32]) {
    let now = p[3];
    let turn = rot_y(-yaw_of(now.q));
    let base = v3(now.o[0].x, 0.0, now.o[0].z);
    let l = 1.0 / leg;
    let mut n = 0;
    let mut put = |x: f64| { out[n] = x as f32; n += 1; };
    for s in p {
        for v in [turn * (s.o[0] - base) * l, turn * (s.q * V3::Y), turn * (s.q * V3::Z)] { for x in v.to_array() { put(x); } }
        for &i in seen { put(if busy && arm_axis(act, i) { 0.0 } else { s.c[i] as f64 }); }
        for i in [FOOT_L, FOOT_R, HAND_L, HAND_R, HEAD] { for x in (turn * (s.o[i] - base) * l).to_array() { put(if busy && matches!(i, HAND_L | HAND_R) { 0.0 } else { x }); } }
    }
    put(if low { 1.0 } else { 0.0 });
    put(if calm && !low { 1.0 } else { 0.0 });
    put(if low { 0.0 } else { (tall - 1.0) * 3.0 });
    put(if busy { 1.0 } else { 0.0 });
}

fn style_mirror(act: &[(usize, usize)], seen: &[usize]) -> Vec<(usize, f32)> {
    let joints = track::mirror_axes(act);
    let mut m = vec![];
    for f in 0..AGO.len() {
        let b = f * STILL;
        for v in 0..3 { for (i, s) in [-1.0, 1.0, 1.0].into_iter().enumerate() { m.push((b + 3 * v + i, s)); } }
        for &i in seen { let (t, s) = joints[i]; m.push((b + 9 + seen.iter().position(|&x| x == t).unwrap(), s)); }
        for k in [1, 0, 3, 2, 4] { for (i, s) in [-1.0, 1.0, 1.0].into_iter().enumerate() { m.push((b + 9 + seen.len() + 3 * k + i, s)); } }
    }
    for i in 0..4 { m.push((AGO.len() * STILL + i, 1.0)); }
    m
}

/// Recorded motion, a frame for every beat. Used to start episodes mid-movement and as the prior's examples.
#[derive(Default)]
pub struct Clips {
    /// Pelvis position and rotation, joint coordinates.
    pose: Vec<(V3, Q, [[f32; 3]; JOINTS])>,
    still: Vec<Still>,
    calm: Vec<bool>,
    tall: Vec<f64>,
    /// Frames an episode may start from, by kind of clip: 0 upright life, 1 getting up, 2 falls, 3 crawling.
    pub usable: [Vec<u32>; 4],
    /// Where the clip of each frame ends.
    last: Vec<u32>,
    leg: f64,
}

impl Clips {
    /// `raw` is 70 numbers a frame; `len` and `kind` describe the clips in it.
    fn read(raw: &[f32], len: &[u32], kind: &[u32], shape: &Shape) -> Self {
        let mut c = Clips { leg: shape.leg as f64, ..Default::default() };
        for f in raw.chunks_exact(70) {
            let (o, q) = (v3(f[0] as f64, f[1] as f64, f[2] as f64), Q::from_xyzw(f[3] as f64, f[4] as f64, f[5] as f64, f[6] as f64).normalize());
            let mut k = [[0f32; 3]; JOINTS];
            for j in 0..JOINTS { for a in 0..3 { k[j][a] = f[7 + 3 * j + a]; } }
            let p = Pose::of(shape, o, q, &k);
            c.still.push(Still { o: p.o, q, c: std::array::from_fn(|i| k[shape.act[i].0][shape.act[i].1]) });
            c.pose.push((o, q, k));
        }
        let mut at = 0usize;
        for (n, k) in len.iter().zip(kind) {
            let n = *n as usize;
            for i in at..at + n {
                let (a, b) = (i.saturating_sub(20).max(at), (i + 20).min(at + n - 1));
                let far = |s: usize| { let d = c.still[a].o[s] - c.still[b].o[s]; let e = c.still[i].o[s] - c.still[b].o[s]; d.length().max(e.length()) };
                c.calm.push(far(FOOT_L) < 0.025 && far(FOOT_R) < 0.025 && far(0) < 0.10);
                c.tall.push((a..=b).map(|x| c.still[x].o[0].y).sum::<f64>() / (b - a + 1) as f64 / c.leg);
                c.last.push((at + n - 1) as u32);
                if i >= at + 12 && i + 4 < at + n && (*k != 3 || c.pace(i, at, at + n - 1) > 0.15) { c.usable[*k as usize].push(i as u32); }
            }
            at += n;
        }
        c
    }

    /// Ground speed around a frame.
    fn pace(&self, i: usize, from: usize, to: usize) -> f64 { let (a, b) = (i.saturating_sub(15).max(from), (i + 15).min(to)); let d = self.still_o(b) - self.still_o(a); d.x.hypot(d.z) / ((b - a).max(1) as f64 * BEAT) }
    fn still_o(&self, i: usize) -> V3 { self.pose[i].0 }

    fn low(&self, i: usize) -> bool { self.still[i].o[0].y / self.leg < track::UP }

    fn style(&self, i: usize, low: bool, act: &[(usize, usize)], seen: &[usize], out: &mut [f32]) {
        style(AGO.map(|a| &self.still[i - a]), self.leg, act, seen, low, self.calm[i], self.tall[i], false, out);
    }
}

struct Shove { left: f64, force: V3, seg: usize, at: V3 }

/// An injury waiting to happen: share of strength left in each joint, and what the tone falls to over how long.
#[derive(Clone, Copy)]
struct Injury { at: f64, cap: [f32; JOINTS], tone: f64, over: f64 }
const NEVER: f64 = 1e9;
const UNHURT: Injury = Injury { at: 1e9, cap: [1.0; JOINTS], tone: 1.0, over: 1.0 };

/// Someone else moving the arms: aiming, lowering, reloading, reaching for the floor.
#[derive(Clone, Copy)]
struct Script { firm: f64, twist: f64, from: [f32; ACTS], to: [f32; ACTS], start: f64, over: f64, next: f64, shots: u32, next_shot: f64, kick: f64, land: bool }
const SCRIPT0: Script = Script { firm: 1.0, twist: 0.0, from: [0.0; ACTS], to: [0.0; ACTS], start: 0.0, over: 0.3, next: 0.0, shots: 0, next_shot: 1e9, kick: 0.0, land: false };

/// A flinch as `person::instinct` makes them: a quick bend added to every joint's target, and what stays of it.
#[derive(Clone, Copy)]
struct Jolt { at: f64, size: f64, hold: f64, fade: f64, rest: f64, bend: [[f64; 3]; JOINTS] }
impl Jolt {
    fn now(&self, t: f64) -> f64 {
        if t < self.at { return 0.0; }
        let t = t - self.at;
        self.size * (if t < self.hold { 1.0 } else { exp(-(t - self.hold) / self.fade) }).max(self.rest)
    }

    fn any(r: &mut Rng, at: f64) -> Self {
        let mut b = [[0.0; 3]; JOINTS];
        let kind = r.next() % 4;
        if kind == 0 {
            // A start at a loud noise.
            for (i, x) in [(0, 0.05), (1, 0.05), (2, 0.05), (3, 0.24), (4, -0.10), (13, 0.10), (17, 0.10), (14, 0.20), (18, 0.20), (15, 0.10), (19, 0.10)] { b[i][0] = x; }
            for a in [5, 9] { b[a] = [0.38, 0.10, 0.0]; b[a + 1] = [0.30, -0.10, 0.0]; b[a + 2] = [0.75, 0.0, 0.0]; }
        } else {
            let (x, front) = (r.range(-1.0, 1.0), if r.f() < 0.8 { 1.0 } else { -0.35 });
            for (i, s) in [(0, 0.9), (1, 1.0), (2, 0.8)] { b[i] = [0.26 * front * s, 0.13 * x * s, 0.15 * x * front.signum() * s]; }
            for a in [5, 9] { let k = r.f(); b[a] = [0.3 * k, 0.2 * k, 0.0]; b[a + 1] = [0.3 * k, -0.4 * r.f(), 0.0]; b[a + 2][0] = 1.2 * r.f(); }
            if kind == 1 { for l in [13, 17] { b[l][0] = 0.18; b[l + 1][0] = 0.28; } }
            if kind == 2 { let l = if x > 0.0 { 13 } else { 17 }; b[l][0] = 0.50; b[l + 1][0] = 0.95; b[l + 2][0] = 0.25; }
        }
        Jolt { at, size: r.range(0.35, 1.1), hold: r.range(0.07, 0.18), fade: r.range(0.18, 0.45), rest: if kind > 0 && r.f() < 0.5 { r.range(0.0, 0.55) } else { 0.0 }, bend: b }
    }
}

/// What is asked of a body, as the game's `Command`.
#[derive(Clone, Copy, Default)]
struct Ask { vel: [f64; 2], heading: f64, crouch: f64, spot: [f64; 2] }

struct Env {
    rng: Rng,
    body: usize,
    ask: Ask,
    /// Arms someone else is moving, and what the hands hold, kg.
    taken: [bool; 2],
    held: [f64; 2],
    now: Snap,
    /// The last few senses with where they were felt, newest last.
    felt: Vec<([f32; FELT], V3, f64)>,
    want: [f32; ACTS],
    past: [Still; KEEP],
    ago: usize,
    t: f64,
    end: f64,
    lvl: f64,
    next_cmd: f64,
    next_push: f64,
    shoves: Vec<Shove>,
    since_push: f64,
    since_cmd: f64,
    drift: V3,
    a1: [f32; OUT],
    a2: [f32; OUT],
    mu: f64,
    noise: f64,
    /// Down once, until the end; how long; and as the body itself knows it.
    fallen: bool,
    down: f64,
    /// Seconds after going down at which it starts to get up, or to crawl; whether it ever fell in this life.
    rise: f64,
    crawl: f64,
    fell: bool,
    /// How much of a hand it still gets with getting up and with crawling. Fades as it manages.
    aid: [f64; 2],
    went: f64,
    /// The recording it started in: which frame is due, what stands over the origin, how it is turned and lifted.
    guide: Option<(usize, V3, Q, f64)>,
    near: f64,
    knows: bool,
    idling: f64,
    slack: f64,
    air: [f64; 2],
    harm: Injury,
    script: Script,
    /// Direction towards a wall in world x, z, and the plane's distance from the origin along it.
    wall: Option<(V3, f64)>,
    jolts: Vec<Jolt>,
    /// How long an order to walk or turn has gone unheeded, s.
    idle: f64,
    /// Segments that touched something at the last beat, and how fast each was going.
    met: [bool; SEGS],
    pace: [f64; SEGS],
    sum: [f32; INFO],
}

/// Sixteen people in one solver.
pub struct Pod { b: Box<Batch>, env: Vec<Env> }

pub struct School {
    pods: Vec<Pod>,
    bodies: Vec<Shape>,
    clips: Clips,
    seen: Vec<usize>,
    pub task: Task,
    ticks: usize,
}

fn d3(v: [f32; 3]) -> V3 { v3(v[0] as f64, v[1] as f64, v[2] as f64) }
fn f3(v: V3) -> [f32; 3] { [v.x as f32, v.y as f32, v.z as f32] }
fn turned(b: &Batch, l: usize, s: usize) -> Q { let q = b.q[s].get(l); Q::from_xyzw(q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64) }

impl Env {
    fn new(seed: u64) -> Self {
        let now = Snap { o: [V3::ZERO; SEGS], pelvis: Q::IDENTITY, chest: Q::IDENTITY, head: Q::IDENTITY, v: V3::ZERO, w: V3::ZERO, com: V3::ZERO, com_v: V3::ZERO, c: [0.0; ACTS], cdot: [0.0; ACTS], load: [0.0; SEGS], floor: 0.0, leg: 1.0 };
        Env {
            rng: Rng::new(seed), body: 0, ask: Ask::default(), taken: [false; 2], held: [0.0; 2], now, felt: vec![], want: [0.0; ACTS], past: [STILL0; KEEP], ago: 0, t: 0.0, end: 0.0, lvl: 0.0, next_cmd: 0.0, next_push: 0.0, shoves: vec![],
            since_push: 9.0, since_cmd: 0.0, drift: V3::ZERO, a1: [0.0; OUT], a2: [0.0; OUT], mu: 0.7, noise: 0.0, fallen: false, down: 0.0, rise: NEVER, crawl: NEVER, fell: false, aid: [1.0; 2], went: 0.0, guide: None, near: 0.0, knows: false, idling: 0.0, slack: 0.0, air: [0.0; 2], harm: UNHURT, script: SCRIPT0, wall: None, jolts: vec![], idle: 0.0, met: [false; SEGS], pace: [0.0; SEGS], sum: [0.0; INFO],
        }
    }

    /// Strength left in the legs, 0 to 1, counting tone: what standing has to work with.
    fn legs(&self, b: &Batch, l: usize) -> f64 {
        let side = |r: std::ops::Range<usize>| r.clone().map(|j| b.cap[j].get(l) as f64).fold(1.0, f64::min);
        (0.5 * (side(13..16) + side(17..20)) * b.tone.get(l) as f64).clamp(0.0, 1.0)
    }
    fn hurt(&self) -> bool { self.t > self.harm.at }
    fn whole(&self) -> bool { !self.hurt() || (self.harm.tone == 1.0 && self.harm.cap.iter().all(|c| *c > 0.6)) }
    fn busy(&self) -> bool { self.taken != [false; 2] }
    /// Room between the pelvis and the wall's surface.
    fn gap(&self) -> f64 { self.wall.map_or(9.0, |(n, d)| d - self.now.o[0].dot(n)) }

    fn reset(&mut self, b: &mut Batch, l: usize, bodies: &[Shape], clips: &Clips, k: &Task) {
        let r = &mut self.rng;
        self.body = (r.next() % bodies.len() as u64) as usize;
        let shape = &bodies[self.body];
        let leg = shape.leg as f64;
        self.mu = 0.78 * r.range(1.0 - 0.35 * k.vary, 1.0 + 0.2 * k.vary);
        let mu = self.mu as f32;
        b.load(l, shape, [mu, mu * 0.8, mu * 0.8]);
        b.vigor.set(l, (1.0 + k.vary * r.range(-0.25, 0.2)) as f32);
        self.taken = [false; 2];
        self.held = [0.0; 2];
        self.script = SCRIPT0;
        if r.f() < k.arms {
            // A weapon: in both hands, or in one while the other arm stays the person's own.
            let m = r.range(0.7, 4.2);
            if r.f() < 0.75 { self.taken = [true; 2]; let q = r.range(0.2, 0.6); self.held = [m * q, m * (1.0 - q)]; } else { let i = (r.f() < 0.7) as usize; self.taken[i] = true; self.held[i] = m.min(1.6); }
            self.script.kick = m.min(2.0) * r.range(1.0, 4.0);
            self.script.firm = r.range(1.0, 3.2);
        } else if r.f() < k.load { for i in 0..2 { if r.f() < 0.7 { self.held[i] = r.range(0.3, 4.0); } } }
        for (i, h) in [HAND_L, HAND_R].into_iter().enumerate() { if self.held[i] > 0.0 { b.add_mass(l, h, self.held[i] as f32); } }
        let yaw = r.range(-PI, PI);
        let mut walking = None;
        let floor_start = k.play_falls > 0.5 && r.f() < k.down;
        let kind = if !floor_start { 0 } else { [1, 1, 1, 1, 1, 1, 3, 3, 3, 2][(r.next() % 10) as usize] };
        let mut low_start = false;
        self.guide = None;
        self.near = 1.0;
        if (r.f() < k.clip_start || floor_start) && !clips.usable[kind].is_empty() {
            let set = &clips.usable[kind];
            let i = set[(r.next() % set.len() as u64) as usize] as usize;
            let ((oa, qa, ca), (ob, qb, cb)) = (&clips.pose[i], &clips.pose[i + 1]);
            let turn = rot_y(yaw);
            let place = |o: V3, q: Q, c: &[[f32; 3]; JOINTS]| { let e = o - v3(oa.x, 0.0, oa.z); Pose::of(shape, turn * e * (leg / clips.leg), (turn * q).normalize(), c) };
            let (mut now, mut next) = (place(*oa, *qa, ca), place(*ob, *qb, cb));
            let low = lowest(&now, shape, floor_start) - 0.001;
            now.lift(-low);
            next.lift(-low);
            b.place(l, shape, &now, &next, BEAT as f32);
            let e = clips.pose[i + 4].0 - clips.pose[i - 11].0;
            let v = turn * v3(e.x, 0.0, e.z) * (leg / clips.leg / (15.0 * BEAT));
            if v.length() > if floor_start { 0.1 } else { 0.25 } { walking = Some(v); }
            low_start = floor_start && clips.low(i);
            if low_start && kind != 2 { self.guide = Some((i, v3(oa.x, 0.0, oa.z), turn, -low)); }
        } else {
            let mut c = [[0f32; 3]; JOINTS];
            for (i, &(j, a)) in shape.act.iter().enumerate() { c[j][a] = shape.rest_c[i] + shape.scale[i] * 0.10 * r.normal() as f32; }
            let mut p = Pose::of(shape, v3(0.0, leg, 0.0), rot_y(yaw), &c);
            let low = p.sole(shape);
            p.lift(-low);
            let v = v3(r.normal(), 0.0, r.normal()) * 0.08;
            let mut n = p.clone();
            for o in n.o.iter_mut() { *o += v * BEAT; }
            b.place(l, shape, &p, &n, BEAT as f32);
        }
        b.tone.set(l, 1.0);
        self.wall = None;
        let r = &mut self.rng;
        if r.f() < k.wall {
            let a = r.range(-PI, PI);
            let n = v3(sin(a), 0.0, cos(a));
            let reach = (0..SEGS).flat_map(|i| shape.hull[i].iter().map(move |h| (i, h))).map(|(i, h)| (d3(b.x[i].get(l)) + turned(b, l, i) * d3(*h)).dot(n)).fold(-9.0, f64::max);
            let d = reach + 0.01 + r.f() * r.f() * 1.2;
            b.set_plane(l, 1, f3(-n), -d as f32);
            self.wall = Some((n, d));
        }
        self.noise = 0.02 * k.vary;
        self.now = follow::snap(b, l, shape);
        for i in [FOOT_L, FOOT_R] { self.now.load[i] = 0.5; }
        self.felt.clear();
        self.sense();
        self.want = self.now.c;
        for i in 0..ACTS { self.a1[i] = ((self.now.c[i] - shape.rest_c[i]) / shape.scale[i]).clamp(-4.0, 4.0); }
        self.a1[ACTS..].fill(0.0);
        self.a2 = self.a1;
        self.ago = 0;
        self.t = 0.0;
        self.end = r_end(&mut self.rng);
        let r = &mut self.rng;
        self.next_push = r.range(0.6, 3.0);
        self.shoves.clear();
        self.since_push = 9.0;
        self.fallen = low_start;
        self.knows = low_start;
        (self.idling, self.slack) = (0.0, 0.0);
        self.fell = floor_start;
        self.went = 0.0;
        self.down = 0.0;
        (self.rise, self.crawl) = (NEVER, NEVER);
        if low_start { if kind == 3 { self.crawl = 0.0; } else if kind == 1 || r.f() < 0.5 { self.rise = 0.0; } }
        self.air = [0.0; 2];
        self.met = [true; SEGS];
        self.pace = [0.0; SEGS];
        self.sum = [0.0; INFO];
        self.harm = UNHURT;
        if !low_start && r.f() < k.hurt {
            self.harm.at = r.range(0.3, 6.0);
            let left = |r: &mut Rng, hi: f64| if r.f() < 0.35 { 0.0 } else { r.range(0.0, hi) as f32 };
            match r.next() % 10 {
                0..=3 => for _ in 0..1 + r.next() % 2 { self.harm.cap[(r.next() % JOINTS as u64) as usize] = left(r, 0.7); },
                4..=6 => { let j = if r.f() < 0.5 { 13 } else { 17 }; let x = left(r, 0.6); for i in j..j + 4 { self.harm.cap[i] = x; } }
                7 => { let x = left(r, 0.5); for i in 13..21 { self.harm.cap[i] = x; } }
                8 => { let j = if r.f() < 0.5 { 5 } else { 9 }; let x = left(r, 0.6); for i in j..j + 4 { self.harm.cap[i] = x; } }
                _ => { let x = 0.2 + 0.5 * r.f() as f32; for i in 0..5 { self.harm.cap[i] = x; } }
            }
        }
        if !low_start && r.f() < k.limp {
            self.harm.at = r.range(0.3, 6.0);
            self.harm.over = pow(30.0, r.f()) * 0.2;
            self.harm.tone = if r.f() < 0.8 { 0.0 } else { r.range(0.1, 0.6) };
        }
        self.jolts.clear();
        self.idle = 0.0;
        if r.f() < k.jolt { for _ in 0..1 + r.next() % 3 { let at = r.range(0.3, 9.0); self.jolts.push(Jolt::any(r, at)); } }
        self.drift = v3(self.now.com_v.x, 0.0, self.now.com_v.z);
        self.ask = Ask { heading: yaw_of(self.now.pelvis), spot: [self.now.o[0].x + 0.35 * self.drift.x, self.now.o[0].z + 0.35 * self.drift.z], ..Ask::default() };
        self.command(k);
        self.script.next = 0.0;
        self.script.to = self.want;
        if let Some(v) = walking {
            let r = &mut self.rng;
            if low_start { let v = v * (track::CRAWL / v.length()).min(1.0); self.ask.vel = [v.x, v.z]; } else if r.f() < 0.6 { self.ask = Ask { vel: [v.x, v.z], heading: yaw_of(self.now.pelvis), crouch: 0.0, ..self.ask }; self.next_cmd = r.range(1.5, 5.0); }
        }
        // What came before the start does not count against calm.
        self.since_cmd = 1.0;
    }

    fn command(&mut self, k: &Task) {
        let lame = self.hurt() && !self.whole();
        let was = self.ask.vel;
        let r = &mut self.rng;
        let yaw = yaw_of(self.now.pelvis);
        if r.f() < k.still.max(if lame { 0.75 } else { 0.0 }) {
            self.ask.vel = [0.0; 2];
            if was != [0.0; 2] { self.ask.spot = [self.now.o[0].x + 0.35 * self.drift.x, self.now.o[0].z + 0.35 * self.drift.z]; }
            if self.t > 0.0 && r.f() < 0.35 { self.ask.heading += k.turn * r.range(-1.6, 1.6); }
        } else {
            let a = if r.f() < 0.6 { r.range(-0.4, 0.4) } else { r.range(-PI, PI) };
            let back = 1.0 - 0.45 * (1.0 - cos(a)) * 0.5;
            let s = if r.f() < k.run { r.range(1.5, 2.6) } else { k.speed * r.range(0.2, 1.0) } * back;
            self.ask.heading = yaw + k.turn * r.range(-1.3, 1.3) * if r.f() < 0.5 { 0.2 } else { 1.0 };
            let g = self.ask.heading + a;
            self.ask.vel = [s * sin(g), s * cos(g)];
        }
        self.ask.crouch = if r.f() < 0.2 { k.crouch * r.f() } else { 0.0 };
        if let Some((n, d)) = self.wall {
            // Nobody means to walk into a wall.
            let v = v3(self.ask.vel[0], 0.0, self.ask.vel[1]);
            let toward = v.dot(n);
            if toward > 0.0 && d - self.now.o[0].dot(n) < 0.5 + 2.0 * toward { let v = v - n * toward; self.ask.vel = if v.length() > 0.05 { [v.x, v.z] } else { [0.0; 2] }; }
        }
        self.next_cmd = self.t + r.range(2.0, 7.0);
        self.since_cmd = 0.0;
    }

    /// Just gone down: whether it will lie there, get up again or crawl off.
    fn settle(&mut self, legs: f64, tone: f64, k: &Task) {
        let whole = self.whole();
        let r = &mut self.rng;
        if whole && legs > 0.65 && r.f() < k.rise { self.rise = r.range(0.4, 2.5); } else if tone > 0.7 && r.f() < k.crawl {
            self.crawl = r.range(0.8, 2.0);
            let (a, v) = (yaw_of(self.now.pelvis) + r.range(-1.5, 1.5), r.range(0.15, track::CRAWL));
            self.ask.vel = [v * sin(a), v * cos(a)];
        }
    }
    fn rising(&self) -> bool { self.fallen && self.down >= self.rise }
    fn crawling(&self) -> bool { self.fallen && self.knows && self.down >= self.crawl }

    fn shove(&mut self, k: &Task, mass: f64) {
        let r = &mut self.rng;
        let dir = r.range(-PI, PI);
        let lvl = if r.f() < 0.15 { r.f() } else if r.f() < k.hard { r.range(0.5, 1.0) } else { self.lvl };
        let j = (12.0 + k.push * lvl) * mass / 75.0 * r.range(0.15, 1.0);
        let dur = if r.f() < 0.35 { r.range(0.02, 0.08) } else { r.range(0.08, 0.45) };
        let seg = [3, 3, 3, 3, 2, 0, 0, 7, 11, 5, 14, 18, 15, 19][(r.next() % 14) as usize];
        let share = match seg { 5 | 15 | 19 => 0.25, 14 | 18 => 0.45, 7 | 11 => 0.7, _ => 1.0 };
        self.shoves.push(Shove { left: dur, force: v3(sin(dir), r.range(-0.15, 0.15), cos(dir)) * (j * share / dur), seg, at: v3(r.range(-0.12, 0.12), r.range(-0.1, 0.1), r.range(-0.06, 0.06)) });
        // Someone leaning or tugging on them.
        if r.f() < 0.15 { let dir = r.range(-PI, PI); self.shoves.push(Shove { left: r.range(0.8, 3.0), force: v3(sin(dir), 0.0, cos(dir)) * (mass * 9.81 * 0.09 * lvl * r.f()), seg: [3, 0, 9, 13][(r.next() % 4) as usize], at: V3::ZERO }); }
        self.next_push = self.t + dur + if r.f() < 0.2 { r.range(0.3, 1.2) } else { r.range(2.5, 6.0) };
        if j * share > 6.0 { self.since_push = 0.0; }
    }

    /// Injuries, recoil and what someone else wants of the arms, as they stand now.
    fn life(&mut self, b: &mut Batch, l: usize, body: &Shape) {
        let t = self.t;
        if t > self.harm.at {
            let h = self.harm;
            if t - BEAT <= h.at {
                for j in 0..JOINTS { b.cap[j].set(l, h.cap[j]); }
                self.next_cmd = self.next_cmd.min(t + self.rng.range(0.2, 1.2));
                if self.rng.f() < 0.8 { let at = t + self.rng.range(0.05, 0.12); self.jolts.push(Jolt::any(&mut self.rng, at)); }
                // Whatever did this also gave a small knock.
                if self.rng.f() < 0.6 { let d = self.rng.range(-PI, PI); let seg = [0, 1, 2, 3, 3, 6, 10, 14, 15, 18, 19][(self.rng.next() % 11) as usize]; self.shoves.push(Shove { left: 0.01, force: v3(sin(d), 0.0, cos(d)) * (self.rng.range(1.0, 7.0) / 0.01), seg, at: V3::ZERO }); }
            }
            if h.tone < 1.0 { b.tone.set(l, (1.0 + (h.tone - 1.0) * ((t - h.at) / h.over).min(1.0)) as f32); }
        }
        let (lo, hi) = (|j: usize, x: usize| body.lo[j][x] as f64, |j: usize, x: usize| body.hi[j][x] as f64);
        // Once down, the hands are its own again.
        if self.knows && (self.script.land || self.rising() || self.crawling()) { self.taken = [false; 2]; self.script = SCRIPT0; }
        // In a fall the hands go for the floor by themselves, as `person::instinct` sees to in the game.
        let v = self.now.com_v;
        if !self.busy() && !self.fallen && !self.script.land && self.now.o[0].y < 0.8 * self.now.leg && v.length() > 0.7 {
            self.script.land = true;
            if self.rng.f() < 0.7 {
                let r = &mut self.rng;
                let way = rot_y(-yaw_of(self.now.pelvis)) * v;
                let (ahead, side) = (way.z / v.length(), way.x / v.length());
                self.taken = [true; 2];
                self.script = Script { from: self.want, to: self.want, start: t, over: r.range(0.15, 0.3), next: 1e9, land: true, ..SCRIPT0 };
                for (i, &(j, x)) in body.act.iter().enumerate() {
                    if !follow::arm(j) { continue; }
                    // Left is +x; the arm on the side of the fall goes out sideways.
                    let out = if j < 9 { side } else { -side }.max(0.0);
                    let want = match ((j - 5) % 4, x) { (0, 0) => 0.1, (1, 0) => if ahead > -0.3 { 1.1 } else { -0.7 }, (1, 1) => -0.2 - 0.7 * out, (1, _) => 0.0, (2, 0) => 0.35, (3, 0) => -0.6, _ => 0.0 } + 0.1 * r.normal();
                    self.script.to[i] = want.clamp(lo(j, x), hi(j, x)) as f32;
                }
            }
        }
        if !self.busy() || self.script.land { return; }
        let r = &mut self.rng;
        let c = &mut self.script;
        if t >= c.next {
            c.from = self.want;
            // Often the arms are held straight out, sights at the eye.
            let (kind, even) = (r.f(), r.f() < 0.6);
            let (wide, aim) = (kind < 0.2, kind > 0.55);
            for (i, &(j, x)) in body.act.iter().enumerate() {
                if !(3..13).contains(&j) { continue; }
                let (lo, hi, rest) = (lo(j, x), hi(j, x), body.rest_c[i] as f64);
                let want = if aim && j >= 5 { 0.08 * r.normal() + match ((j - 5) % 4, x) { (0, _) => 0.05, (1, 0) => 1.45, (1, 1) => 0.25, (2, 0) => 0.12, _ => 0.0 } } else if wide && j >= 5 { r.range(lo + 0.15 * (hi - lo), hi - 0.15 * (hi - lo)) } else {
                    rest + if j < 5 { r.range(-0.25, 0.25) } else { match ((j - 5) % 4, x) { (0, _) => r.range(-0.15, 0.2), (1, 0) => r.range(0.4, 1.5), (1, 1) => r.range(-0.4, 0.3), (1, _) => r.range(-0.7, 0.7), (2, 0) => r.range(-0.1, 1.2), (2, _) => r.range(-0.8, 0.8), _ => r.range(-0.3, 0.3) } }
                };
                c.to[i] = want.clamp(lo, hi) as f32;
                if even && j >= 9 { c.to[i] = c.to[body.act.iter().position(|&y| y == (j - 4, x)).unwrap()]; }
            }
            c.start = t;
            c.twist = r.range(-0.6, 0.6);
            c.over = r.range(0.15, 0.8);
            c.next = t + c.over + r.range(0.3, 4.0);
            if r.f() < 0.5 { c.shots = 1 + (r.next() % 6) as u32; c.next_shot = t + c.over + r.range(0.0, 0.6); }
        }
        if c.shots > 0 && t > c.next_shot {
            // Recoil pushes back along the forearm and up.
            c.shots -= 1;
            c.next_shot = t + if r.f() < 0.4 { r.range(0.07, 0.15) } else { r.range(0.2, 0.9) };
            for i in 0..2 { if self.taken[i] {
                let (h, e) = ([HAND_L, HAND_R][i], [8, 12][i]);
                let back = (self.now.o[e] - self.now.o[h]).normalize_or_zero();
                let share = if self.taken == [true; 2] { 0.5 } else { 1.0 };
                self.shoves.push(Shove { left: 0.012, force: (back + v3(0.0, r.range(0.0, 0.4), 0.0)) * (c.kick * share * r.range(0.8, 1.2) / 0.012), seg: h, at: V3::ZERO });
            } }
        }
    }

    /// What the muscles are told for one beat: the controller's orders, whoever has the arms, and flinches.
    fn orders(&mut self, a: &[f32], body: &Shape) {
        let g = ((self.t - self.script.start) / self.script.over).clamp(0.0, 1.0);
        let g = (g * g * (3.0 - 2.0 * g)) as f32;
        let busy = self.busy();
        for (i, &(j, x)) in body.act.iter().enumerate() {
            let mut w = (body.rest_c[i] + body.scale[i] * a[i].clamp(-4.0, 4.0)).clamp(body.lo[j][x] - 0.4, body.hi[j][x] + 0.4);
            let c = &self.script;
            if match j { 3 | 4 => busy && !c.land, 5..=8 => self.taken[0], 9..=12 => self.taken[1], _ => false } { w = c.from[i] + (c.to[i] - c.from[i]) * g; }
            // Whoever aims also twists the spine, and stiffens it about its middle rather than about what balance asks.
            if busy && j < 3 { w /= c.firm as f32; if x == 2 { w += (c.twist * [0.16, 0.24, 0.34][j]) as f32; } }
            w = track::slacken(w, self.slack, self.now.c[i], body.rest_c[i]);
            for q in &self.jolts { w += (q.bend[j][x] * q.now(self.t)) as f32; }
            self.want[i] = w;
        }
    }

    /// Runs the outside forces of the next `dt` seconds into the solver.
    fn forces(&mut self, b: &mut Batch, l: usize, mass: f64, dt: f64) -> bool {
        let mut any = false;
        for s in &mut self.shoves {
            if s.left <= -dt { continue; }
            let f = s.force * (s.left / dt).clamp(0.0, 1.0);
            let at = turned(b, l, s.seg) * s.at;
            b.force[s.seg].set(l, f3(f + d3(b.force[s.seg].get(l))));
            b.torque[s.seg].set(l, f3(at.cross(f) + d3(b.torque[s.seg].get(l))));
            s.left -= dt;
            any = true;
        }
        let hand = if self.rising() { V3::Y * (self.aid[0] * (1.2 * (1.0 - self.now.o[0].y / self.now.leg)).clamp(0.0, 0.8)) } else if self.crawling() {
            let v = v3(self.ask.vel[0], 0.0, self.ask.vel[1]);
            (V3::Y * 0.35 + v.normalize_or_zero() * (4.0 * (v - self.drift).dot(v) / v.length().max(0.1)).clamp(0.0, 0.35)) * self.aid[1]
        } else { V3::ZERO };
        if self.fallen && hand != V3::ZERO {
            b.force[CHEST].set(l, f3(hand * mass * 9.81 + d3(b.force[CHEST].get(l))));
            any = true;
        }
        self.shoves.retain(|s| s.left > -2.0 * dt);
        any
    }

    /// Files away what the body feels now; it will know of it a few beats later.
    fn sense(&mut self) {
        let mut o = [0f32; FELT];
        let yaw = track::feel(&self.now, &mut o);
        let x = (o, self.now.o[0], yaw);
        if self.felt.is_empty() { self.felt = vec![x; DELAY]; } else { self.felt.remove(0); }
        self.felt.push(x);
    }

    fn observe(&mut self, b: &Batch, l: usize, bodies: &[Shape], obs: &mut [f32], pri: &mut [f32]) {
        let s = &bodies[self.body];
        let (felt, root, yaw) = &self.felt[0];
        obs[..FELT].copy_from_slice(felt);
        let lag: [f32; ACTS] = std::array::from_fn(|i| b.lag[s.act[i].0].at(s.act[i].1).get(l));
        let cap: [f32; JOINTS] = std::array::from_fn(|j| b.cap[j].get(l));
        track::known(&self.want, &lag, &s.rest_c, &s.scale, &cap, s.height, s.mass, b.vigor.get(l), b.tone.get(l), &mut obs[FELT..SELF]);
        let a = &self.ask;
        let wall = self.wall.map_or([0.0, 0.0, 9.0], |(n, _)| [n.x, n.z, self.gap()]);
        let mut wish = Wish { vel: a.vel, heading: a.heading, crouch: a.crouch, anchor: a.spot, busy: self.busy(), wall, down: self.knows, held: if self.script.land { [0.0; 2] } else { self.held } };
        if self.knows {
            if !self.crawling() { wish.vel = [0.0; 2]; }
            wish.on_floor(self.rising(), *root, *yaw);
        }
        track::asked(&wish, *root, *yaw, &mut obs[SELF..]);
        for x in obs.iter_mut() { *x = x.clamp(-10.0, 10.0); }
        pri[..OBS].copy_from_slice(obs);
        pri[OBS..OBS + FELT].copy_from_slice(&self.felt[DELAY].0);
        if self.noise > 0.0 {
            let mut z = self.rng.next();
            for x in obs[..FELT].iter_mut() { z = z.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F); *x += ((z >> 40) as f32 / 8388608.0 - 1.0) * self.noise as f32; }
        }
        let back = rot_y(-yaw_of(self.now.pelvis));
        let e = &mut pri[OBS + FELT..];
        e.fill(0.0);
        let mut n = 0;
        let mut put = |x: f64| { e[n] = x.clamp(-10.0, 10.0) as f32; n += 1; };
        let mut f = V3::ZERO;
        let mut left = 0.0f64;
        for s in &self.shoves { if s.left > 0.0 { f += s.force; left = left.max(s.left); } }
        for x in (back * f / (s.mass as f64 * 9.81)).to_array() { put(x * 2.0); }
        put(left);
        put(self.mu);
        put(self.since_push.min(3.0) * 0.5);
        put(self.since_cmd.min(3.0) * 0.5);
        put((self.end - self.t).min(3.0) * 0.5);
        put(self.fallen as u8 as f64);
        put(self.down);
        put((self.lvl - 0.5) * 2.0);
        for x in (back * self.drift).to_array() { put(x); }
        for i in [FOOT_L, FOOT_R, TOES_L, TOES_R] { for x in (back * d3(b.v[i].get(l))).to_array() { put(x); } put(b.x[i].get(l)[1] as f64 * 5.0); }
        put(self.air[0]);
        put(self.air[1]);
        put((self.next_push - self.t).clamp(-1.0, 3.0));
        put((self.harm.at - self.t).clamp(-1.0, 1.0));
        put(self.legs(b, l));
        put(self.hurt() as u8 as f64);
        put(self.gap().min(1.5));
        put((self.script.next_shot - self.t).clamp(-0.5, 1.0) * self.taken[1] as u8 as f64);
        put(self.script.kick * 0.2);
        put(self.held[0]);
        put(self.held[1]);
        put(self.idle);
        put((self.rise - self.down).clamp(-1.0, 3.0));
        put((self.crawl - self.down).clamp(-1.0, 3.0));
        put(if self.guide.is_some() { self.near } else { 0.0 });
        put(if self.rising() { self.aid[0] } else if self.crawling() { self.aid[1] } else { 0.0 });
        debug_assert!(n <= EXTRA);
    }
}

fn r_end(r: &mut Rng) -> f64 { r.range(8.0, 14.0) }

fn lowest(p: &Pose, s: &Shape, all: bool) -> f64 {
    let mut low = p.sole(s);
    if all { for i in 0..SEGS { let c = p.o[i] + p.q[i] * d3(s.com[i]); for h in &s.hull[i] { low = low.min((c + p.q[i] * d3(*h)).y); } } }
    low
}

impl Pod {
    pub fn start(&mut self, school: &School, obs: &mut [f32], pri: &mut [f32]) {
        for (l, e) in self.env.iter_mut().enumerate() {
            e.reset(&mut self.b, l, &school.bodies, &school.clips, &school.task);
            e.end = e.rng.range(0.5, 14.0);
            e.observe(&self.b, l, &school.bodies, &mut obs[l * OBS..(l + 1) * OBS], &mut pri[l * PRIV..(l + 1) * PRIV]);
        }
    }

    /// One beat. `ok` bits: 1 the prior may judge it, 2 a shove was just felt, 4 the old teacher knows better.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, school: &School, act: &[f32], obs: &mut [f32], pri: &mut [f32], rew: &mut [f32], done: &mut [u8], sty: &mut [f32], ok: &mut [u8], last: &mut [f32], info: &mut [f32]) {
        let School { bodies, clips, seen, task: k, ticks, .. } = school;
        let b = &mut self.b;
        for (l, e) in self.env.iter_mut().enumerate() {
            let (a, body) = (&act[l * OUT..(l + 1) * OUT], &bodies[e.body]);
            e.life(b, l, body);
            e.orders(a, body);
            for (i, &(j, x)) in body.act.iter().enumerate() { b.want[j].at_mut(x).set(l, e.want[i]); }
            for (i, g) in [0, 1, 2, 0].into_iter().enumerate() { let k = e.slack as f32; b.brace[i].set(l, track::brace(a[ACTS + g]) * if i == 2 && e.busy() { e.script.firm as f32 } else { 1.0 } * (1.0 - k) + 0.5 * k); }
            if e.t > e.next_cmd && !e.fallen { e.command(k); }
            if e.t > e.next_push && k.push > 0.0 && !e.fallen { e.shove(k, body.mass as f64); }
        }
        b.clear_sums();
        const PARTS: usize = 2;
        for _ in 0..PARTS {
            for s in 0..SEGS { b.force[s] = batch::simd::V::ZERO; b.torque[s] = batch::simd::V::ZERO; }
            let mut any = false;
            for (l, e) in self.env.iter_mut().enumerate() { any |= e.forces(b, l, bodies[e.body].mass as f64, BEAT / PARTS as f64); }
            b.push(any);
            for _ in 0..ticks / PARTS { b.step(); }
        }
        let n = b.sums.steps as f64;
        for l in 0..self.env.len() {
            let e = &mut self.env[l];
            let body = &bodies[e.body];
            let a: [f32; OUT] = act[l * OUT..(l + 1) * OUT].try_into().unwrap();
            e.now = follow::snap(b, l, body);
            // The grip on a weapon is not a touch the balance needs to know about.
            for (i, h) in [HAND_L, HAND_R].into_iter().enumerate() { if e.taken[i] && !e.script.land { e.now.load[h] = 0.0; } }
            e.sense();
            let of = |x: &[batch::simd::F; SEGS], s: usize| x[s].get(l) as f64;
            let mut blow = [0f64; SEGS];
            for s in 0..SEGS {
                let met = of(&b.sums.peak, s) > 0.03;
                if met && !e.met[s] { blow[s] = e.pace[s]; }
                e.met[s] = met;
                e.pace[s] = d3(b.v[s].get(l)).length();
            }
            let slip = [FOOT_L, TOES_L, FOOT_R, TOES_R].iter().map(|&s| of(&b.sums.slip, s)).sum::<f64>() / n;
            let (effort, power) = (b.sums.effort.get(l) as f64 / n, b.sums.power.get(l) as f64 / n);
            let s = &e.now;
            e.t += BEAT;
            e.since_push += BEAT;
            e.since_cmd += BEAT;
            for i in 0..KEEP - 1 { e.past.swap(i, i + 1); }
            e.past[KEEP - 1] = Still { o: s.o, q: s.pelvis, c: s.c };
            e.ago += 1;
            e.drift += (v3(s.com_v.x, 0.0, s.com_v.z) - e.drift) * (BEAT / 0.25);
            let yaw = yaw_of(s.pelvis);
            let h = s.o[0].y / s.leg;
            let v = v3(e.ask.vel[0], 0.0, e.ask.vel[1]);
            let speed = v.length();
            let still = speed < 0.05;
            let eh = 1.0 - cos(e.ask.heading - yaw);
            let ey = sin(e.ask.heading - yaw).atan2(cos(e.ask.heading - yaw));
            let ev = (e.drift - v).length();
            let tall = HIP * (1.0 - CROUCH * e.ask.crouch);
            let low = 1.0 - 0.6 * e.ask.crouch;
            let along = if still { 1.0 } else { e.drift.dot(v) / (speed * speed) };
            let mut r_vel = exp(-pow(ev / (0.13 + 0.25 * speed), 2.0));
            // The bell curve alone is flat for someone standing still who ought to be walking.
            if !still { r_vel = 0.6 * r_vel + 0.4 * along.clamp(-0.5, 1.0); }
            let spin = s.w.y - (2.5 * ey).clamp(-2.2, 2.2);
            let r_head = 0.5 * exp(-4.0 * eh) + 0.5 * exp(-0.7 * spin * spin);
            let r_h = exp(-pow((h - tall) / 0.07, 2.0));
            let r_up = 0.5 * exp(-5.0 * (1.0 - (s.chest * V3::Y).y) * low) + 0.5 * exp(-6.0 * (1.0 - (s.head * V3::Y).y) * low);
            let (mut rate, mut jerk) = (0.0, 0.0);
            for i in 0..OUT { rate += ((a[i] - e.a1[i]) as f64).powi(2); jerk += ((a[i] - 2.0 * e.a1[i] + e.a2[i]) as f64).powi(2); }
            e.a2 = e.a1;
            e.a1 = a;
            let rough = 0.010 * rate.min(60.0) + 0.006 * jerk.min(120.0);
            let ld = |i: usize| s.load[i] as f64;
            let feet = [ld(FOOT_L) + ld(TOES_L), ld(FOOT_R) + ld(TOES_R)];
            let legs = e.legs(b, l);
            let whole = e.whole();
            let calm = still && e.since_push > 2.0 && e.since_cmd > 1.5 && eh < 0.03 && !e.fallen && legs > 0.8;
            let mut steps = 0.0;
            for i in 0..2 {
                if feet[i] < 0.02 { e.air[i] += BEAT; } else {
                    // Lifting a foot costs a little, so a sway is worth trying first. While walking it costs nothing.
                    if e.air[i] > 0.03 && still && whole { steps += 1.0; }
                    e.air[i] = 0.0;
                }
            }
            let lifted = if calm { feet.iter().filter(|f| **f < 0.05).count() as f64 } else { 0.0 };
            let lean = if calm { (feet[0] - feet[1]).abs().min(1.0) } else { 0.0 };
            let foot_v = if calm { [FOOT_L, FOOT_R].iter().map(|&i| d3(b.v[i].get(l)).length().min(1.0)).sum() } else { 0.0 };
            let mut over = 0.0;
            for (i, &(j, x)) in body.act.iter().enumerate() {
                let (c, lo, hi) = (s.c[i] as f64, body.lo[j][x] as f64, body.hi[j][x] as f64);
                // Knees and elbows live at one end of their range; that end is not a strain.
                over += (c - hi + 0.08).max(0.0) + if x == 0 && matches!(j, 14 | 18 | 7 | 11) { 0.0 } else { (lo + 0.08 - c).max(0.0) };
            }
            let peak = |s: usize| of(&b.sums.peak, s);
            let bang = peak(FOOT_L).max(peak(FOOT_R)) + peak(TOES_L).max(peak(TOES_R));
            let trunk = [0usize, 1, 2, 3, 4, 5, 14, 18].iter().any(|&i| of(&b.sums.floor, i) / n > 0.02);
            let (mut starts, mut up, mut dropped) = (false, false, false);
            if !e.fallen && (trunk || h < DOWN) {
                e.fallen = true;
                e.down = 0.0;
                if !e.fell && e.whole() { e.lvl = (e.lvl - 0.05).max(0.0); }
                e.fell = true;
                dropped = true;
            } else if e.fallen && h > track::UP && !trunk && e.rising() {
                // On its feet again, and none the wiser about what will be asked next.
                e.aid[0] = (e.aid[0] - 0.05).max(0.0);
                (e.fallen, e.rise, e.crawl, up) = (false, NEVER, NEVER, true);
                e.ask = Ask { vel: [0.0; 2], heading: yaw, spot: [s.o[0].x, s.o[0].z], crouch: 0.0, ..e.ask };
                (e.since_cmd, e.since_push) = (0.0, 0.0);
                e.next_cmd = e.t + e.rng.range(1.0, 4.0);
                e.next_push = e.t + e.rng.range(1.0, 5.0);
                e.end = e.end.max(e.t + 4.0);
            }
            e.knows = track::floored(e.knows, h);
            e.idling = if e.knows && !e.rising() && !e.crawling() { e.idling + BEAT } else { 0.0 };
            e.slack = track::let_go(e.slack, e.idling, s.com_v.length());
            let mut urge = 0.0;
            // Weak legs near a wall: back or side against it, chest up, sliding rather than dropping.
            if let (Some((n, d)), true) = (e.wall, legs < 0.6) { let c = d - s.o[CHEST].dot(n); urge += 0.6 * exp(-pow((c - 0.16).max(0.0) / 0.2, 2.0)) * r_up / 0.8; }
            // Standing still when asked to walk must not be a safe way to live.
            let going = !still && !e.fallen && e.since_cmd > 0.8;
            let deaf = whole && !e.fallen && e.since_push > 1.5 && ((e.since_cmd > 1.2 && along < 0.25) || (e.since_cmd > 2.0 && eh > 0.3));
            e.idle = if deaf { e.idle + BEAT } else { (e.idle - BEAT).max(0.0) };
            let away = if still { (v3(e.ask.spot[0] - s.o[0].x, 0.0, e.ask.spot[1] - s.o[0].z).length() - 0.3).clamp(0.0, 0.3) } else { 0.0 };
            let mut r;
            if !e.fallen {
                let r_h = r_h.max(1.0 - legs / 0.8).min(1.0);
                r = urge + 1.0 * r_vel + 0.4 * r_head + 0.3 + 0.4 * r_h + 0.3 * r_up - away
                    - k.slip * slip - 0.15 * (bang - 1.8).clamp(0.0, 4.0) - k.effort * (0.05 * effort + 0.10 * power) - k.smooth * rough - 0.5 * over.min(1.5)
                    - k.calm * (0.35 * lifted + 0.10 * lean + 0.8 * foot_v) - 0.4 * steps;
            } else {
                e.down += BEAT;
                // Speed at which each part met the floor or a wall. The head should not meet it at all.
                let mut care = if blow[HEAD] > 0.0 { 1.0 + 1.6 * blow[HEAD] } else { 0.0 };
                for i in [0, 1, 2, 3, 4, 14, 18] { care += 0.35 * (blow[i] - 0.8).max(0.0); }
                starts = e.down >= e.rise && e.down - BEAT < e.rise;
                let moving = (0..SEGS).map(|i| e.pace[i].min(2.0)).sum::<f64>() / SEGS as f64;
                r = -k.care * 0.6 * care - k.smooth * rough - 0.5 * over.min(1.5)
                    + if e.rising() {
                        let high = |x: f64| x.clamp(0.0, 1.0);
                        0.8 * high(h / HIP) + 0.8 * high(s.o[HEAD].y / (0.86 * body.height as f64)) - k.effort * (0.03 * effort + 0.06 * power) - 0.8 * (s.v.y.abs() - 0.7).max(0.0)
                    } else if e.crawling() {
                        let along = e.drift.dot(v) / (speed * speed).max(0.01);
                        e.went += along.clamp(-0.5, 1.5) * BEAT;
                        0.8 * along.clamp(-0.5, 1.0) + 0.4 * exp(-pow((e.drift - v).length() / 0.2, 2.0)) - k.effort * (0.03 * effort + 0.06 * power)
                    } else if e.down < 1.2 { 0.5 * urge - 0.03 * effort } else {
                        // At rest nothing is held up in the air.
                        let held = [(HAND_L, 0.22), (HAND_R, 0.22), (8, 0.22), (12, 0.22), (FOOT_L, 0.18), (FOOT_R, 0.18), (15, 0.35), (19, 0.35)].iter().map(|&(i, y)| (s.o[i].y - y).max(0.0)).sum::<f64>();
                        0.5 * urge - 0.10 * effort - 0.4 * moving - 0.6 * held.min(1.5)
                    };
            }
            let mut lost = false;
            if let (Some((f, o, turn, up)), true) = (e.guide, e.fallen) {
                // Started inside a recording: stay with it.
                let f = f + 1;
                let k = body.leg as f64 / clips.leg;
                let at = &clips.still[f];
                let place = |x: V3| turn * ((x - o) * k) + V3::Y * up;
                let far = |i: usize| (place(at.o[i]) - e.now.o[i]).length();
                let ec = seen.iter().map(|&i| ((at.c[i] - e.now.c[i]) as f64).powi(2)).sum::<f64>() / seen.len() as f64;
                let ep = [PELVIS, HEAD, FOOT_L, FOOT_R, HAND_L, HAND_R].map(|i| far(i).powi(2)).iter().sum::<f64>() / 6.0;
                let eq = 1.0 - e.now.pelvis.dot((turn * at.q).normalize()).powi(2);
                e.near = 0.4 * exp(-ec / 0.10) + 0.4 * exp(-ep / 0.04) + 0.2 * exp(-eq / 0.06);
                r += 1.6 * e.near;
                if e.crawl < NEVER { let d = clips.pose[(f + 12).min(clips.last[f] as usize)].0 - clips.pose[f - 12].0; let v = turn * v3(d.x, 0.0, d.z) * (k / (24.0 * BEAT)); let v = v * (track::CRAWL / v.length().max(0.01)).min(1.0); e.ask.vel = [v.x, v.z]; }
                let over = f + 14 >= clips.last[f] as usize || (e.crawl < NEVER && v3(e.ask.vel[0], 0.0, e.ask.vel[1]).length() < 0.1);
                e.guide = if over { None } else { Some((f, o, turn, up)) };
                if over && e.crawl < NEVER { e.end = e.t; }
                lost = far(PELVIS).max(far(HEAD)) > 0.5;
            } else { e.guide = None; }
            if dropped { e.settle(legs, b.tone.get(l) as f64, k); }
            let broken = b.broken(l) || !r.is_finite();
            if broken { r = -2.0; }
            let end = broken || lost || e.idle > 1.2 || (e.fallen && (k.play_falls < 0.5 || e.down > if e.rise < NEVER { e.rise + 7.0 } else if e.crawl < NEVER { e.crawl + 6.0 } else if e.slack > 0.95 { 0.0 } else { 3.5 }));
            let cut = !end && e.t > e.end;
            let flag = |x: bool| x as u8 as f64;
            for (i, x) in [r, r_vel, r_head, r_h, r_up, slip, effort, power, rate, jerk, bang, steps, lifted, foot_v, over, flag(calm), away, 0.0, h, 1.0, flag(going), if going { r_vel } else { 0.0 }, if going { along } else { 0.0 }, flag(e.fallen), flag(blow[HEAD] > 0.0), blow[HEAD], flag(starts), flag(up), flag(e.crawling()), if e.crawling() { e.drift.dot(v) / speed.max(0.01) } else { 0.0 }, flag(starts) * e.aid[0], flag(e.crawling()) * e.aid[1], flag(e.guide.is_some()), if e.guide.is_some() { e.near } else { 0.0 }].into_iter().enumerate() { if !broken { e.sum[i] += x as f32; } }
            rew[l] = r as f32;
            done[l] = if end { 1 } else if cut { 2 } else { 0 };
            let floor_life = e.fallen && e.knows && e.down > 0.3 && (e.rising() || e.crawling());
            ok[l] = (e.ago >= KEEP && !broken && if e.fallen { floor_life } else { whole }) as u8 + if e.since_push < 1.5 { 2 } else { 0 } + if whole && !e.fallen && e.since_push > 1.5 && e.wall.is_none() { 4 } else { 0 };
            style(AGO.map(|x| &e.past[KEEP - 1 - x]), body.leg as f64, &body.act, seen, e.fallen, calm, tall / HIP, e.busy(), &mut sty[l * STYLE..(l + 1) * STYLE]);
            info[l * (INFO + 1)..(l + 1) * (INFO + 1) - 1].copy_from_slice(&e.sum);
            info[(l + 1) * (INFO + 1) - 1] = e.lvl as f32;
            let (o, p) = (&mut obs[l * OBS..(l + 1) * OBS], &mut pri[l * PRIV..(l + 1) * PRIV]);
            if end || cut {
                if !broken { e.observe(b, l, bodies, o, p); last[l * PRIV..(l + 1) * PRIV].copy_from_slice(p); } else { last[l * PRIV..(l + 1) * PRIV].fill(0.0); }
                // Only falls that a shove can explain say anything about how hard shoves should be.
                if !e.fell { e.lvl = (e.lvl + 0.03).min(1.0); }
                if end && e.rising() { e.aid[0] = (e.aid[0] + 0.05).min(1.0); }
                let crawled = e.down - e.crawl;
                if e.crawling() && crawled > 1.5 { e.aid[1] = (e.aid[1] + if e.went > 0.6 * crawled { -0.05 } else { 0.05 }).clamp(0.0, 1.0); }
                e.reset(b, l, bodies, clips, k);
            }
            e.observe(b, l, bodies, o, p);
        }
    }
}

impl School {
    pub fn new(n: usize, hz: f64, seed: u64, mats: Vec<Material>, raw: &[f32], len: &[u32], kind: &[u32]) -> Self {
        let bodies = follow::cast(160, 1.0, seed, &mats);
        let clips = Clips::read(raw, len, kind, &bodies[0]);
        let pods = (0..n / L).map(|i| Pod { b: Batch::new(batch::Rates::at(hz)), env: (0..L).map(|l| Env::new(seed.wrapping_mul(7919).wrapping_add((i * L + l) as u64 * 104_729))).collect() }).collect();
        School { pods, seen: judged(&bodies[0].act), bodies, clips, task: Task::default(), ticks: (hz * BEAT).round() as usize }
    }
    /// The pods, to be practised with by whoever has a core to spare.
    pub fn take(&mut self) -> Vec<Pod> { std::mem::take(&mut self.pods) }
    /// Everyone's share of the hardest shoves, from here on moved by how they cope.
    pub fn levels(&mut self, lo: f64, hi: f64) { for p in &mut self.pods { for e in &mut p.env { e.lvl = e.rng.range(lo, hi); } } }
    /// Everyone's share of a helping hand on the floor, on average.
    pub fn aids(&mut self, aid: [f64; 2]) { for p in &mut self.pods { for e in &mut p.env { e.aid = aid.map(|a| e.rng.range((2.0 * a - 1.0).max(0.0), (2.0 * a).min(1.0))); } } }
    pub fn act(&self) -> &[(usize, usize)] { &self.bodies[0].act }
    pub fn style_mirror(&self) -> Vec<(usize, f32)> { style_mirror(self.act(), &self.seen) }
    pub fn style_arms(&self) -> Vec<bool> { style_arms(self.act(), &self.seen) }
    /// The prior's examples: every usable frame with its place in the clips and what it is an example of, 0 living
    /// upright, 1 standing calmly, 2 getting up or crawling.
    pub fn examples(&self) -> (Vec<[f32; STYLE]>, Vec<u32>, Vec<usize>) {
        let c = &self.clips;
        let all = c.usable[0].iter().map(|&f| (f, c.calm[f as usize] as usize)).chain(c.usable[1].iter().chain(&c.usable[3]).filter(|&&f| c.low(f as usize)).map(|&f| (f, 2)));
        let mut o = (vec![], vec![], vec![]);
        for (f, kind) in all { let mut x = [0.0; STYLE]; c.style(f as usize, kind == 2, self.act(), &self.seen, &mut x); o.0.push(x); o.1.push(f); o.2.push(kind); }
        o
    }
}

impl Pod {
    /// What simply copying the recording asks of the muscles, for those who started in one.
    pub fn copy(&self, school: &School, ahead: usize, act: &mut [f32]) -> [bool; L] {
        std::array::from_fn(|l| {
            let e = &self.env[l];
            let Some((f, ..)) = e.guide else { return false };
            let s = &school.bodies[e.body];
            let at = &school.clips.still[(f + ahead).min(school.clips.last[f] as usize)];
            for i in 0..ACTS { act[l * OUT + i] = ((at.c[i] - s.rest_c[i]) / s.scale[i]).clamp(-4.0, 4.0); }
            act[l * OUT + ACTS..(l + 1) * OUT].fill(0.0);
            true
        })
    }
    pub fn nears(&self) -> [f64; L] { std::array::from_fn(|l| self.env[l].near) }
}
