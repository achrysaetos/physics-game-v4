//! Thousands of people learning to stay on their feet, sixteen to a solver. Rewards, resets and the motion
//! prior's view of a body live here; the senses are `person::mind`, the same code the game runs. Native, AVX-512.
use crate::batch::{self, simd::L, Batch, Pose, Shape};
use crate::body::Material;
use crate::math::*;
use crate::person::{self, mind::*, *};
use crate::world::World;
use std::sync::Arc;

/// Sampled poses the motion prior judges together: this many decisions ago.
pub const AGO: [usize; 4] = [6, 3, 1, 0];
const KEEP: usize = 7;
/// Coordinates of hands and forearm roll are left out: the captures are poor there.
const STILL: usize = 65;
pub const STYLE: usize = AGO.len() * STILL + 3;
pub const EXTRA: usize = 48;
pub const PRIV: usize = OBS + FRAME + EXTRA;
pub const INFO: usize = 20;
pub const KNOBS: usize = 24;

#[derive(Clone, Copy, Debug)]
pub struct Task {
    pub push: f64, pub speed: f64, pub turn: f64, pub crouch: f64, pub hurt: f64, pub vary: f64, pub play_falls: f64, pub load: f64, pub still: f64, pub effort: f64,
    pub clip_start: f64, pub smooth: f64, pub slip: f64, pub calm: f64, pub care: f64, pub arms: f64, pub wall: f64, pub limp: f64, pub drives: f64, pub down: f64, pub jolt: f64, pub run: f64, pub guide: f64, pub lead: f64,
}
impl Task {
    fn from(k: &[f32]) -> Self {
        let f = |i: usize| k[i] as f64;
        Task { push: f(0), speed: f(1), turn: f(2), crouch: f(3), hurt: f(4), vary: f(5), play_falls: f(6), load: f(7), still: f(8), effort: f(9), clip_start: f(10), smooth: f(11), slip: f(12), calm: f(13), care: f(14), arms: f(15), wall: f(16), limp: f(17), drives: f(18), down: f(19), jolt: f(20), run: f(21), guide: f(22), lead: f(23) }
    }
}

/// A pose as the motion prior sees it.
#[derive(Clone)]
pub struct Still { o: [V3; SEGS], q: Q, c: [V3; JOINTS] }
const STILL0: Still = Still { o: [V3::ZERO; SEGS], q: Q::IDENTITY, c: [V3::ZERO; JOINTS] };

fn judged(act: &[(usize, usize)]) -> Vec<(usize, usize)> { act.iter().copied().filter(|&(j, k)| !matches!(j + 1, HAND_L | HAND_R) && !(matches!(j + 1, 8 | 12) && k == 2)).collect() }

/// Whether each number of the prior's view belongs to an arm.
fn style_arms(seen: &[(usize, usize)]) -> Vec<bool> {
    let mut m = vec![];
    for _ in AGO {
        m.extend([false; 9]);
        m.extend(seen.iter().map(|&(j, _)| (5..13).contains(&j)));
        for hand in [false, false, true, true, false] { m.extend([hand; 3]); }
    }
    m.extend([false; 3]);
    m
}

/// Four poses seen from where the last one stands and faces, then whether it should be calm, how tall, and whether
/// the arms are busy with something the examples know nothing about, which hides them.
fn style(p: [&Still; 4], leg: f64, seen: &[(usize, usize)], calm: bool, tall: f64, busy: bool, out: &mut [f32]) {
    let now = p[3];
    let turn = rot_y(-yaw_of(now.q));
    let base = v3(now.o[0].x, 0.0, now.o[0].z);
    let l = 1.0 / leg;
    let mut n = 0;
    let mut put = |x: f64| { out[n] = x as f32; n += 1; };
    for s in p {
        for v in [turn * (s.o[0] - base) * l, turn * (s.q * V3::Y), turn * (s.q * V3::Z)] { for x in v.to_array() { put(x); } }
        for &(j, k) in seen { put(if busy && (5..13).contains(&j) { 0.0 } else { s.c[j][k] }); }
        for i in [FOOT_L, FOOT_R, HAND_L, HAND_R, HEAD] { for x in (turn * (s.o[i] - base) * l).to_array() { put(if busy && matches!(i, HAND_L | HAND_R) { 0.0 } else { x }); } }
    }
    put(if calm { 1.0 } else { 0.0 });
    put((tall - 1.0) * 3.0);
    put(if busy { 1.0 } else { 0.0 });
}

fn style_mirror(seen: &[(usize, usize)]) -> Vec<(usize, f32)> {
    let twin = |s: usize| match s { 6..=9 | 14..=17 => s + 4, 10..=13 | 18..=21 => s - 4, _ => s };
    let mut m = vec![];
    for f in 0..AGO.len() {
        let b = f * STILL;
        let vec = |m: &mut Vec<(usize, f32)>, at: usize| for i in 0..3 { m.push((b + at + i, if i == 0 { -1.0 } else { 1.0 })); };
        for k in 0..3 { vec(&mut m, 3 * k); }
        for &(j, k) in seen {
            let t = twin(j + 1);
            m.push((b + 9 + seen.iter().position(|&x| x == (t - 1, k)).unwrap(), if t == j + 1 && k > 0 { -1.0 } else { 1.0 }));
        }
        let at = 9 + seen.len();
        for i in [1, 0, 3, 2, 4] { vec(&mut m, at + 3 * i); }
    }
    m.push((AGO.len() * STILL, 1.0));
    m.push((AGO.len() * STILL + 1, 1.0));
    m.push((AGO.len() * STILL + 2, 1.0));
    m
}

/// Recorded motion at 60 Hz. Used to start episodes mid-movement and as the prior's examples.
#[derive(Default)]
pub struct Clips {
    /// Pelvis position and rotation, joint coordinates.
    pose: Vec<(V3, Q, [[f32; 3]; JOINTS])>,
    still: Vec<Still>,
    calm: Vec<bool>,
    tall: Vec<f64>,
    /// Frames an episode may start from and the prior may learn from, by kind of clip: 0 upright life, 1 floor and falls.
    pub usable: [Vec<u32>; 2],
    /// Upright frames where the person is on the way somewhere.
    going: Vec<u32>,
    /// One past the last frame of the clip each frame belongs to.
    end: Vec<u32>,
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
            c.still.push(Still { o: p.o, q, c: k.map(|x| v3(x[0] as f64, x[1] as f64, x[2] as f64)) });
            c.pose.push((o, q, k));
        }
        let mut at = 0usize;
        for (n, k) in len.iter().zip(kind) {
            let n = *n as usize;
            for i in at..at + n {
                c.end.push((at + n) as u32);
                let (a, b) = (i.saturating_sub(24).max(at), (i + 24).min(at + n - 1));
                let far = |s: usize| { let d = c.still[a].o[s] - c.still[b].o[s]; let e = c.still[i].o[s] - c.still[b].o[s]; d.length().max(e.length()) };
                c.calm.push(far(FOOT_L) < 0.025 && far(FOOT_R) < 0.025 && far(0) < 0.10);
                c.tall.push((a..=b).map(|x| c.still[x].o[0].y).sum::<f64>() / (b - a + 1) as f64 / c.leg);
                if i >= at + 14 && i + 4 < at + n {
                    c.usable[*k as usize].push(i as u32);
                    let e = c.still[i + 4].o[0] - c.still[i - 14].o[0];
                    if *k == 0 && v3(e.x, 0.0, e.z).length() > 0.3 * 0.25 { c.going.push(i as u32); }
                }
            }
            at += n;
        }
        c
    }

    /// How much a body moves like frame `i`, 0 to 1, whichever way either faces.
    fn like(&self, i: usize, s: &Snap, act: &[(usize, usize)], leg: f64) -> f64 {
        let r = &self.still[i];
        let (a, b) = (rot_y(-yaw_of(s.q[0])), rot_y(-yaw_of(r.q)));
        let mut e = 0.0;
        for &(j, k) in act { e += (s.c[j][k] - r.c[j][k]).powi(2) * match j { 13.. => 1.0, 0..=4 => 0.6, 8 | 12 => 0.0, _ => 0.25 }; }
        let mut f = 0.0;
        for i in [FOOT_L, FOOT_R] { f += (a * (s.o[i] - s.o[0]) / leg - b * (r.o[i] - r.o[0]) / self.leg).length_squared(); }
        let t = (s.o[0].y / leg - r.o[0].y / self.leg).powi(2) * 8.0 + (a * (s.q[0] * V3::Y) - b * (r.q * V3::Y)).length_squared() * 2.0;
        0.45 * exp(-1.5 * e) + 0.4 * exp(-12.0 * f) + 0.15 * exp(-t)
    }

    /// Velocity over the ground around frame `i`.
    fn vel(&self, i: usize) -> V3 {
        let (a, b) = (i - 8, (i + 12).min(self.end[i] as usize - 1));
        let e = self.still[b].o[0] - self.still[a].o[0];
        v3(e.x, 0.0, e.z) * (60.0 / (b - a) as f64)
    }

    fn style(&self, i: usize, seen: &[(usize, usize)], out: &mut [f32]) {
        style(AGO.map(|a| &self.still[i - 2 * a]), self.leg, seen, self.calm[i], self.tall[i], false, out);
    }
}

struct Body { shape: Shape, build: Build }

struct Shove { left: f64, force: V3, seg: usize, at: V3 }

/// An injury waiting to happen: share of strength left in each joint, and what the tone falls to over how long.
#[derive(Clone, Copy)]
struct Injury { at: f64, cap: [f32; JOINTS], tone: f64, over: f64 }
const UNHURT: Injury = Injury { at: 1e9, cap: [1.0; JOINTS], tone: 1.0, over: 1.0 };

/// Someone else moving the arms: aiming, lowering, reloading, as far as legs and trunk can tell.
#[derive(Clone, Copy)]
struct Script { firm: f64, twist: f64, from: [f32; ACT], to: [f32; ACT], start: f64, over: f64, next: f64, shots: u32, next_shot: f64, kick: f64 }
const SCRIPT0: Script = Script { firm: 1.0, twist: 0.0, from: [0.0; ACT], to: [0.0; ACT], start: 0.0, over: 0.3, next: 0.0, shots: 0, next_shot: 1e9, kick: 0.0 };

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

/// Where a person would like the hands or the whole body to go because of a drive.
#[derive(Clone, Copy, Default)]
struct Urge { from: f64, until: f64, seg: usize, at: V3, hand: usize, held: bool }

struct Env {
    rng: Rng,
    body: usize,
    mind: Mind,
    d: Drives,
    snap: Snap,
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
    a1: [f32; ORDERS],
    a2: [f32; ORDERS],
    mu: f64,
    noise: f64,
    fallen: bool,
    down: f64,
    air: [f64; 2],
    harm: Injury,
    script: Script,
    /// Direction towards a wall in world x, z, and the plane's distance from the origin along it.
    wall: Option<(V3, f64)>,
    guard: Urge,
    dread: Urge,
    grab: Urge,
    jolts: Vec<Jolt>,
    jolted: bool,
    /// How long an order to walk or turn has gone unheeded, s.
    idle: f64,
    /// Clip frame this body is being led along, and the turn from the clip's floor to this one.
    guide: Option<(usize, f64)>,
    /// Segments that touched something at the last sample, and how fast each was going.
    met: [bool; SEGS],
    pace: [f64; SEGS],
    sum: [f32; INFO],
}

impl Env {
    /// Strength left in the legs, 0 to 1, counting tone: what standing has to work with.
    fn legs(&self, b: &Batch, l: usize) -> f64 {
        let side = |r: std::ops::Range<usize>| r.clone().map(|j| b.cap[j].get(l) as f64).fold(1.0, f64::min);
        (0.5 * (side(13..16) + side(17..20)) * b.tone.get(l) as f64).clamp(0.0, 1.0)
    }
    fn hurt(&self) -> bool { self.t > self.harm.at }
    fn busy(&self) -> bool { self.d.arm_taken != [0.0; 2] || self.d.guard_w > 0.0 || self.d.grab_w > 0.0 || self.d.fear > 0.3 }
    /// Room between the pelvis and the wall's surface.
    fn gap(&self) -> f64 { self.wall.map_or(9.0, |(n, d)| d - self.snap.o[0].dot(n)) }
}

struct Pod { b: Box<Batch>, env: Vec<Env> }

pub struct School {
    pods: Vec<Pod>,
    bodies: Vec<Body>,
    clips: Clips,
    seen: Vec<(usize, usize)>,
    pub task: Task,
    threads: usize,
    ticks: usize,
}

fn cast(rng: &mut Rng, mats: &[Material], n: usize) -> Vec<Body> {
    let mut defs = vec![];
    for i in 1..=5 { defs.push(serde_json::from_slice::<PersonDef>(&std::fs::read(format!("{}/../spec/people/p0{i}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()); }
    (0..n).map(|i| {
        let d = &defs[i % 5];
        // The five of the game as they are, then relatives of theirs.
        let def = if i < 5 { d.clone() } else { let (len, bmi) = (rng.range(0.93, 1.06), rng.range(0.88, 1.15)); d.scaled(len, bmi.sqrt(), d.mass * len * len * bmi) };
        let mut w = World::new(mats.to_vec());
        let c = w.mat("concrete");
        w.add_static_box(v3(3.0, 0.1, 3.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
        Body { shape: Shape::of(&w, 0), build: w.people[0].build(&w) }
    }).collect()
}

fn d3(v: [f32; 3]) -> V3 { v3(v[0] as f64, v[1] as f64, v[2] as f64) }
fn f3(v: V3) -> [f32; 3] { [v.x as f32, v.y as f32, v.z as f32] }

fn snap(b: &Batch, l: usize, s: &Shape, out: &mut Snap, steps: f64) {
    for i in 0..SEGS {
        let q = b.q[i].get(l);
        out.com[i] = d3(b.x[i].get(l));
        out.q[i] = Q::from_xyzw(q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64);
        out.o[i] = out.com[i] - out.q[i] * d3(s.com[i]);
        out.v[i] = d3(b.v[i].get(l));
        out.w[i] = d3(b.w[i].get(l));
        out.load[i] = b.sums.load[i].get(l) as f64 / steps;
    }
    for j in 0..JOINTS { out.c[j] = d3(b.c[j].get(l)); out.cdot[j] = d3(b.cdot[j].get(l)); }
}

const SNAP0: Snap = Snap { o: [V3::ZERO; SEGS], com: [V3::ZERO; SEGS], q: [Q::IDENTITY; SEGS], v: [V3::ZERO; SEGS], w: [V3::ZERO; SEGS], c: [V3::ZERO; JOINTS], cdot: [V3::ZERO; JOINTS], load: [0.0; SEGS], floor: 0.0 };

impl Env {
    fn new(seed: u64) -> Self {
        Env {
            rng: Rng::new(seed), body: 0, mind: Mind::new(DELAY), d: Drives::default(), snap: SNAP0, past: [STILL0; KEEP], ago: 0, t: 0.0, end: 0.0, lvl: 0.0, next_cmd: 0.0, next_push: 0.0, shoves: vec![],
            since_push: 9.0, since_cmd: 0.0, drift: V3::ZERO, a1: [0.0; ORDERS], a2: [0.0; ORDERS], mu: 0.7, noise: 0.0, fallen: false, down: 0.0, air: [0.0; 2], harm: UNHURT, script: SCRIPT0, wall: None, guard: Urge::default(), dread: Urge::default(), grab: Urge::default(), jolts: vec![], jolted: false, idle: 0.0, guide: None, met: [false; SEGS], pace: [0.0; SEGS], sum: [0.0; INFO],
        }
    }

    fn reset(&mut self, b: &mut Batch, l: usize, bodies: &[Body], clips: &Clips, k: &Task) {
        let r = &mut self.rng;
        self.body = if r.f() < 0.5 { (r.next() % 5) as usize } else { (r.next() % bodies.len() as u64) as usize };
        let Body { shape, build } = &bodies[self.body];
        self.mu = 0.72 * r.range(1.0 - 0.35 * k.vary, 1.0 + 0.2 * k.vary);
        let mu = self.mu as f32;
        b.load(l, shape, [mu, mu * 0.75, mu * 0.8]);
        b.vigor.set(l, (1.0 + k.vary * r.range(-0.25, 0.2)) as f32);
        self.d = Drives::default();
        self.script = SCRIPT0;
        if r.f() < k.arms {
            // A weapon: in both hands, or in one while the other arm stays the person's own.
            let m = r.range(0.7, 4.2);
            if r.f() < 0.75 { self.d.arm_taken = [1.0; 2]; let q = r.range(0.2, 0.6); self.d.carried = [m * q, m * (1.0 - q)]; } else { let i = (r.f() < 0.7) as usize; self.d.arm_taken[i] = 1.0; self.d.carried[i] = m.min(1.6); }
            self.script.kick = m.min(2.0) * r.range(1.0, 4.0);
            self.script.firm = r.range(1.0, 2.8);
        } else if r.f() < k.load { for i in 0..2 { if r.f() < 0.7 { self.d.carried[i] = r.range(0.3, 4.0); } } }
        for (i, h) in [HAND_L, HAND_R].into_iter().enumerate() { if self.d.carried[i] > 0.0 { b.add_mass(l, h, self.d.carried[i] as f32); } }
        let yaw = r.range(-PI, PI);
        let mut walking = None;
        self.guide = None;
        let floor_start = k.play_falls > 0.5 && r.f() < k.down && !clips.usable[1].is_empty();
        if (r.f() < k.clip_start || floor_start) && !clips.usable[0].is_empty() {
            let set = &clips.usable[floor_start as usize];
            let led = !floor_start && r.f() < k.guide;
            let set = if led && r.f() < 0.75 { &clips.going } else { set };
            let i = set[(r.next() % set.len() as u64) as usize] as usize;
            if led { self.guide = Some((i, yaw)); }
            let ((oa, qa, ca), (ob, qb, cb)) = (&clips.pose[i], &clips.pose[i + 1]);
            let turn = rot_y(yaw);
            let place = |o: V3, q: Q, c: &[[f32; 3]; JOINTS]| { let e = o - v3(oa.x, 0.0, oa.z); Pose::of(shape, turn * e * (build.leg / clips.leg), (turn * q).normalize(), c) };
            let (mut now, mut next) = (place(*oa, *qa, ca), place(*ob, *qb, cb));
            let low = lowest(&now, shape, floor_start) - 0.001;
            now.lift(-low);
            next.lift(-low);
            b.place(l, shape, &now, &next, 1.0 / 60.0);
            let e = clips.pose[i + 4].0 - clips.pose[i - 14].0;
            let v = turn * v3(e.x, 0.0, e.z) * (60.0 / 18.0) * (build.leg / clips.leg);
            if v.length() > 0.25 { walking = Some(v); }
        } else {
            let mut c = [[0f32; 3]; JOINTS];
            for (i, &(j, a)) in build.act.iter().enumerate() { c[j][a] = (build.rest_c[i] + build.scale[i] * 0.10 * r.normal()) as f32; }
            let mut p = Pose::of(shape, v3(0.0, build.leg, 0.0), rot_y(yaw), &c);
            let low = p.sole(shape);
            p.lift(-low);
            let v = v3(r.normal(), 0.0, r.normal()) * 0.08;
            let mut n = p.clone();
            for o in n.o.iter_mut() { *o += v / 60.0; }
            b.place(l, shape, &p, &n, 1.0 / 60.0);
        }
        b.tone.set(l, 1.0);
        self.wall = None;
        let r = &mut self.rng;
        if r.f() < k.wall {
            let a = r.range(-PI, PI);
            let n = v3(sin(a), 0.0, cos(a));
            let reach = (0..SEGS).flat_map(|i| shape.hull[i].iter().map(move |h| (i, h))).map(|(i, h)| (d3(b.x[i].get(l)) + { let q = b.q[i].get(l); Q::from_xyzw(q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64) } * d3(*h)).dot(n)).fold(-9.0, f64::max);
            let d = reach + 0.01 + r.f() * r.f() * 1.2;
            b.set_plane(l, 1, f3(-n), -d as f32);
            self.wall = Some((n, d));
        }
        self.mind = Mind::new((DELAY as i64 + if r.f() < 0.5 { 0 } else if r.f() < 0.5 { 1 } else { -1 }) as usize);
        self.noise = 0.02 * k.vary;
        snap(b, l, shape, &mut self.snap, 1.0);
        for i in [FOOT_L, FOOT_R] { self.snap.load[i] = 0.5; }
        self.mind.feel(frame(build, &self.snap));
        // Orders that would hold the starting pose.
        for (i, &(j, a)) in build.act.iter().enumerate() { self.a1[i] = ((self.snap.c[j][a] - build.rest_c[i]) / build.scale[i]).clamp(-3.0, 3.0) as f32; }
        for i in 0..4 { self.a1[ACT + i] = 0.0; }
        self.a2 = self.a1;
        self.mind.last = self.a1.to_vec();
        self.ago = 0;
        self.t = 0.0;
        self.end = r.range(8.0, 14.0);
        self.next_push = r.range(0.6, 3.0);
        self.shoves.clear();
        self.since_push = 9.0;
        self.fallen = floor_start;
        self.down = 0.0;
        self.air = [0.0; 2];
        self.met = [true; SEGS];
        self.sum = [0.0; INFO];
        self.harm = UNHURT;
        if r.f() < k.hurt {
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
        if r.f() < k.limp {
            self.harm.at = r.range(0.3, 6.0);
            self.harm.over = pow(30.0, r.f()) * 0.2;
            self.harm.tone = if r.f() < 0.8 { 0.0 } else { r.range(0.1, 0.6) };
        }
        self.jolts.clear();
        self.jolted = false;
        self.idle = 0.0;
        if r.f() < k.jolt { for _ in 0..1 + r.next() % 3 { let at = r.range(0.3, 9.0); self.jolts.push(Jolt::any(r, at)); } }
        self.guard = Urge { until: -1.0, ..Default::default() };
        self.dread = self.guard;
        self.grab = self.guard;
        if r.f() < k.drives {
            let from = if self.harm.at < 9.0 { self.harm.at + 0.15 } else { r.range(0.3, 4.0) };
            let until = from + r.range(2.0, 8.0);
            match r.next() % 4 {
                0 | 1 => {
                    // A place on the front, sides or back that the other hand can reach.
                    let seg = [0, 1, 2, 3, 3, 4, 5, 6, 7, 10, 11, 14, 18][(r.next() % 13) as usize];
                    let h = d3(shape.hull[seg][(r.next() % shape.hull[seg].len() as u64) as usize]);
                    let hand = match seg { 6..=9 => 1, 10..=13 => 0, 14 => 0, 18 => 1, _ => (h.x < 0.0) as usize };
                    self.guard = Urge { from, until, seg, at: h, hand, held: false };
                }
                2 => { let a = r.range(-PI, PI); self.dread = Urge { from, until, at: v3(sin(a), r.range(0.3, 1.0), cos(a)), ..Default::default() }; }
                _ => { let a = r.range(-1.9, 1.9) + yaw; self.grab = Urge { from, until, at: v3(sin(a), 0.0, cos(a)) * r.range(0.25, 0.75) + v3(0.0, r.range(0.55, 1.5), 0.0), ..Default::default() }; }
            }
        }
        self.drift = ground(build, &self.snap).vel;
        self.command(k);
        self.script.next = 0.0;
        self.script.to[..].copy_from_slice(&self.a1[..ACT]);
        if let Some(v) = walking {
            let r = &mut self.rng;
            if r.f() < 0.6 { self.d.vel = [v.x, v.z]; self.d.heading = yaw_of(self.snap.q[0]); self.d.crouch = 0.0; self.next_cmd = r.range(1.5, 5.0); }
        }
        // What came before the start does not count against calm.
        self.since_cmd = 1.0;
    }

    fn command(&mut self, k: &Task) {
        let lame = self.hurt();
        let r = &mut self.rng;
        let yaw = yaw_of(self.snap.q[0]);
        if r.f() < k.still.max(if lame { 0.75 } else { 0.0 }) {
            self.d.vel = [0.0; 2];
            if self.t == 0.0 { self.d.heading = yaw; } else if r.f() < 0.35 { self.d.heading += k.turn * r.range(-1.6, 1.6); }
        } else {
            let a = if r.f() < 0.55 { r.range(-0.4, 0.4) } else { r.range(-PI, PI) };
            let back = 1.0 - 0.45 * (1.0 - cos(a)) * 0.5;
            let s = if r.f() < k.run { r.range(1.3, 2.6) } else { k.speed * r.range(0.2, 1.0) } * back;
            self.d.heading = yaw + k.turn * r.range(-1.3, 1.3) * if r.f() < 0.5 { 0.2 } else { 1.0 };
            let g = self.d.heading + a;
            self.d.vel = [s * sin(g), s * cos(g)];
        }
        self.d.crouch = if r.f() < 0.2 { k.crouch * r.f() } else { 0.0 };
        if let Some((n, d)) = self.wall {
            // Nobody means to walk into a wall.
            let v = v3(self.d.vel[0], 0.0, self.d.vel[1]);
            let toward = v.dot(n);
            if toward > 0.0 && d - self.snap.o[0].dot(n) < 0.5 + 2.0 * toward { let v = v - n * toward; self.d.vel = [v.x, v.z]; }
        }
        self.next_cmd = self.t + r.range(2.0, 7.0);
        self.since_cmd = 0.0;
    }

    fn shove(&mut self, k: &Task, mass: f64) {
        let r = &mut self.rng;
        let dir = r.range(-PI, PI);
        let lvl = if r.f() < 0.15 { r.f() } else { self.lvl };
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

    /// Injuries, borrowed arms, recoil and drives as they stand now. Returns the orders that really go out.
    fn life(&mut self, b: &mut Batch, l: usize, body: &Body, a: &[f32]) -> [f32; ORDERS] {
        let mut a: [f32; ORDERS] = a.try_into().unwrap();
        let (t, dt) = (self.t, 1.0 / THINK_HZ);
        if t > self.harm.at {
            let h = self.harm;
            if t - dt <= h.at {
                for j in 0..JOINTS { b.cap[j].set(l, h.cap[j]); }
                self.next_cmd = self.next_cmd.min(t + self.rng.range(0.2, 1.2));
                if self.rng.f() < 0.8 { let at = t + self.rng.range(0.05, 0.12); self.jolts.push(Jolt::any(&mut self.rng, at)); }
                // Whatever did this also gave a small knock.
                if self.rng.f() < 0.6 { let d = self.rng.range(-PI, PI); let seg = [0, 1, 2, 3, 3, 6, 10, 14, 15, 18, 19][(self.rng.next() % 11) as usize]; self.shoves.push(Shove { left: 0.01, force: v3(sin(d), 0.0, cos(d)) * (self.rng.range(1.0, 7.0) / 0.01), seg, at: V3::ZERO }); }
            }
            if h.tone < 1.0 { b.tone.set(l, (1.0 + (h.tone - 1.0) * ((t - h.at) / h.over).min(1.0)) as f32); }
        }
        if self.d.arm_taken != [0.0; 2] {
            let r = &mut self.rng;
            let c = &mut self.script;
            if t >= c.next {
                c.from = std::array::from_fn(|i| self.a1[i]);
                let wide = r.f() < 0.25;
                let even = r.f() < 0.6;
                for (i, &(j, x)) in body.build.act.iter().enumerate() {
                    if !(3..13).contains(&j) { continue; }
                    let (lo, hi) = (body.shape.lo[j][x] as f64, body.shape.hi[j][x] as f64);
                    let rest = body.build.rest_c[i];
                    let want = if wide { r.range(lo + 0.15 * (hi - lo), hi - 0.15 * (hi - lo)) } else {
                        rest + if j < 5 { r.range(-0.25, 0.25) } else { match ((j - 5) % 4, x) { (0, _) => r.range(-0.15, 0.2), (1, 0) => r.range(0.4, 1.5), (1, 1) => r.range(-0.4, 0.3), (1, _) => r.range(-0.7, 0.7), (2, 0) => r.range(-0.1, 1.2), (2, _) => r.range(-0.8, 0.8), _ => r.range(-0.3, 0.3) } }
                    };
                    c.to[i] = ((want.clamp(lo, hi) - rest) / body.build.scale[i]).clamp(-3.0, 3.0) as f32;
                    if even && j >= 9 { c.to[i] = c.to[body.build.act.iter().position(|&y| y == (j - 4, x)).unwrap()]; }
                }
                c.start = t;
                c.twist = r.range(-0.6, 0.6);
                c.over = r.range(0.15, 0.8);
                c.next = t + c.over + r.range(0.3, 4.0);
                if r.f() < 0.5 { c.shots = 1 + (r.next() % 6) as u32; c.next_shot = t + c.over + r.range(0.0, 0.6); }
            }
            let g = ((t - c.start) / c.over).min(1.0);
            let g = (g * g * (3.0 - 2.0 * g)) as f32;
            for (i, &(j, _)) in body.build.act.iter().enumerate() {
                let mine = match j { 3 | 4 => true, 5..=8 => self.d.arm_taken[0] > 0.0, 9..=12 => self.d.arm_taken[1] > 0.0, _ => false };
                if mine { a[i] = c.from[i] + (c.to[i] - c.from[i]) * g; }
            }
            a[ACT + 3] = 0.8;
            if c.shots > 0 && t > c.next_shot {
                // Recoil pushes back along the forearm and up.
                c.shots -= 1;
                c.next_shot = t + if r.f() < 0.4 { r.range(0.07, 0.15) } else { r.range(0.2, 0.9) };
                for i in 0..2 { if self.d.arm_taken[i] > 0.0 {
                    let (h, e) = ([HAND_L, HAND_R][i], [8, 12][i]);
                    let back = (self.snap.o[e] - self.snap.o[h]).normalize_or_zero();
                    let share = if self.d.arm_taken == [1.0; 2] { 0.5 } else { 1.0 };
                    self.shoves.push(Shove { left: 0.012, force: (back + v3(0.0, r.range(0.0, 0.4), 0.0)) * (c.kick * share * r.range(0.8, 1.2) / 0.012), seg: h, at: V3::ZERO });
                } }
            }
        }
        let on = |u: &Urge| t > u.from && t < u.until;
        self.d.guard_w = if on(&self.guard) { 1.0 } else { 0.0 };
        self.d.fear = if on(&self.dread) { self.dread.at.y } else { 0.0 };
        self.d.threat = [self.dread.at.x, self.dread.at.z];
        self.d.grab_w = if on(&self.grab) { 1.0 } else { 0.0 };
        self.d.grab = self.grab.at;
        if self.d.grab_w == 0.0 { self.d.holding = [0.0; 2]; self.grab.held = false; }
        else if !self.grab.held {
            for (i, h) in [HAND_L, HAND_R].into_iter().enumerate() {
                if !self.grab.held && self.d.arm_taken[i] == 0.0 && self.d.carried[i] == 0.0 && (self.snap.com[h] - self.grab.at).length() < 0.07 { self.grab.held = true; self.grab.hand = i; self.d.holding[i] = 1.0; }
            }
        }
        a
    }

    /// Room between a hand and what the drives want it on, in metres.
    fn reach(&self, u: &Urge) -> f64 {
        let hand = |i: usize| self.snap.com[[HAND_L, HAND_R][i]];
        if u.seg == usize::MAX { return 0.0; }
        (hand(u.hand) - self.d.guard).length()
    }

    /// Runs the outside forces of the next `dt` seconds into the solver.
    fn forces(&mut self, b: &mut Batch, l: usize, dt: f64) -> bool {
        let mut any = false;
        for s in &mut self.shoves {
            if s.left <= -dt { continue; }
            let f = s.force * (s.left / dt).clamp(0.0, 1.0);
            let q = b.q[s.seg].get(l);
            let at = Q::from_xyzw(q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64) * s.at;
            b.force[s.seg].set(l, f3(f + d3(b.force[s.seg].get(l))));
            b.torque[s.seg].set(l, f3(at.cross(f) + d3(b.torque[s.seg].get(l))));
            s.left -= dt;
            any = true;
        }
        self.shoves.retain(|s| s.left > -2.0 * dt);
        if self.grab.held {
            // A hand closed round something gives way like flesh and lets go when it is pulled too hard.
            let h = [HAND_L, HAND_R][self.grab.hand];
            let f = (self.grab.at - d3(b.x[h].get(l))) * 2500.0 - d3(b.v[h].get(l)) * 60.0;
            let m = f.length();
            if m > 900.0 { self.grab.held = false; self.grab.until = self.t; self.d.holding = [0.0; 2]; } else { let had = b.force[h].get(l); b.force[h].set(l, f3(f * (500.0 / m).min(1.0) + d3(had))); any = true; }
        }
        any
    }

    fn observe(&mut self, b: &Batch, l: usize, bodies: &[Body], obs: &mut [f32], pri: &mut [f32]) {
        let build = &bodies[self.body].build;
        if self.guard.until > 0.0 { let u = &self.guard; self.d.guard = self.snap.com[u.seg] + self.snap.q[u.seg] * u.at; }
        self.d.wall = match self.wall { Some((n, _)) if self.gap() < 1.2 => [n.x, n.z, self.gap()], _ => [0.0; 3] };
        self.mind.observe(build, &self.snap, &self.d, &|j| b.cap[j].get(l) as f64, b.vigor.get(l) as f64, b.tone.get(l) as f64, &|j, k| b.lag[j].at(k).get(l) as f64, &mut obs[..OBS]);
        pri[..OBS].copy_from_slice(obs);
        pri[OBS..OBS + FRAME].copy_from_slice(self.mind.frames.last().unwrap());
        if self.noise > 0.0 {
            let mut z = self.rng.next();
            for x in obs[..FRAME + 46].iter_mut() { z = z.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F); *x += ((z >> 40) as f32 / 8388608.0 - 1.0) * self.noise as f32; }
        }
        for x in obs.iter_mut() { *x = x.clamp(-10.0, 10.0); }
        let g = ground(build, &self.snap);
        let e = &mut pri[OBS + FRAME..];
        e.fill(0.0);
        let mut n = 0;
        let mut put = |x: f64| { e[n] = x.clamp(-10.0, 10.0) as f32; n += 1; };
        let mut f = V3::ZERO;
        let mut left = 0.0f64;
        for s in &self.shoves { if s.left > 0.0 { f += s.force; left = left.max(s.left); } }
        for x in (g.turn * f / (build.mass * 9.81)).to_array() { put(x * 2.0); }
        put(left);
        put(self.mu);
        put(self.mind.delay as f64 - DELAY as f64);
        put(self.since_push.min(3.0) * 0.5);
        put(self.since_cmd.min(3.0) * 0.5);
        put((self.end - self.t).min(3.0) * 0.5);
        put(self.fallen as u8 as f64);
        put(self.down);
        put((self.lvl - 0.5) * 2.0);
        for x in (g.turn * self.drift).to_array() { put(x); }
        for s in [FOOT_L, FOOT_R, TOES_L, TOES_R] { let v = g.turn * (self.snap.v[s]); for x in v.to_array() { put(x); } put(self.snap.com[s].y * 5.0); }
        put(self.air[0]);
        put(self.air[1]);
        put((self.next_push - self.t).clamp(-1.0, 3.0));
        put((self.harm.at - self.t).clamp(-1.0, 1.0));
        put(self.legs(b, l));
        put(self.hurt() as u8 as f64);
        put(self.gap().min(1.5));
        put((self.script.next_shot - self.t).clamp(-0.5, 1.0) * self.d.arm_taken[1]);
        put(self.script.kick * 0.2);
        for u in [&self.guard, &self.dread, &self.grab] { put((u.until - self.t).clamp(-1.0, 3.0)); }
        put(self.mu * 0.75);
        debug_assert!(n <= EXTRA);
    }
}

fn lowest(p: &Pose, s: &Shape, all: bool) -> f64 {
    let mut low = p.sole(s);
    if all { for i in 0..SEGS { let c = p.o[i] + p.q[i] * d3(s.com[i]); for h in &s.hull[i] { low = low.min((c + p.q[i] * d3(*h)).y); } } }
    low
}

impl Pod {
    #[allow(clippy::too_many_arguments)]
    fn step(&mut self, bodies: &[Body], clips: &Clips, seen: &[(usize, usize)], k: &Task, ticks: usize, act: &[f32], obs: &mut [f32], pri: &mut [f32], rew: &mut [f32], done: &mut [u8], sty: &mut [f32], ok: &mut [u8], last: &mut [f32], info: &mut [f32]) {
        let b = &mut self.b;
        let dt = 1.0 / THINK_HZ;
        let mut sent = [[0f32; ORDERS]; L];
        for (l, e) in self.env.iter_mut().enumerate() {
            let a = &e.life(b, l, &bodies[e.body], &act[l * ORDERS..(l + 1) * ORDERS]);
            sent[l] = *a;
            let build = &bodies[e.body].build;
            e.mind.last.copy_from_slice(a);
            for x in e.mind.last.iter_mut() { *x = x.clamp(-3.0, 3.0); }
            let taken = e.d.arm_taken != [0.0; 2];
            for (i, &(j, x)) in build.act.iter().enumerate() {
                // Whoever aims also twists the spine, on top of what balance asks of it.
                let more = if taken && j < 3 && x == 2 { e.script.twist * [0.16, 0.24, 0.34][j] } else { 0.0 };
                b.want[j].at_mut(x).set(l, (target(build, a, i) + more) as f32);
            }
            for (i, g) in [(0, 0), (1, 3), (2, 1), (3, 2)] { b.brace[g].set(l, (brace(a, i) * if taken && i == 2 { e.script.firm } else { 1.0 }) as f32); }
            if e.t > e.next_cmd { e.command(k); }
            if e.t > e.next_push && k.push > 0.0 { e.shove(k, build.mass); }
        }
        let mut slip = [0f64; L];
        let mut hit = [[0f64; SEGS]; L];
        let mut blow = [[0f64; SEGS]; L];
        let (mut effort, mut power) = ([0f64; L], [0f64; L]);
        let mut load = [[0f64; SEGS]; L];
        let mut floor = [[0f64; SEGS]; L];
        let want: [[[f32; 3]; JOINTS]; L] = std::array::from_fn(|l| std::array::from_fn(|j| b.want[j].get(l)));
        for half in 0..2 {
            b.clear_sums();
            let mut any = false;
            for s in 0..SEGS { b.force[s] = batch::simd::V::ZERO; b.torque[s] = batch::simd::V::ZERO; }
            for (l, e) in self.env.iter_mut().enumerate() {
                any |= e.forces(b, l, 1.0 / SENSE_HZ);
                if e.jolts.is_empty() { continue; }
                let mut add = [[0.0; 3]; JOINTS];
                for x in &e.jolts { let g = x.now(e.t + half as f64 / SENSE_HZ); for j in 0..JOINTS { for a in 0..3 { add[j][a] += x.bend[j][a] * g; } } }
                for j in 0..JOINTS { if add[j] != [0.0; 3] || e.jolted { b.want[j].set(l, std::array::from_fn(|a| want[l][j][a] + add[j][a] as f32)); } }
                e.jolted = true;
            }
            b.push(any);
            for _ in 0..ticks { b.step(); }
            let n = ticks as f64;
            for (l, e) in self.env.iter_mut().enumerate() {
                let body = &bodies[e.body];
                snap(b, l, &body.shape, &mut e.snap, n);
                for s in 0..SEGS { floor[l][s] += b.sums.floor[s].get(l) as f64 / n * 0.5; }
                // The grip on a weapon is not a touch the balance needs to know about.
                for (i, h) in [HAND_L, HAND_R].into_iter().enumerate() { if e.d.arm_taken[i] > 0.0 { e.snap.load[h] = 0.0; } }
                e.mind.feel(frame(&body.build, &e.snap));
                for s in [FOOT_L, TOES_L, FOOT_R, TOES_R] { slip[l] += b.sums.slip[s].get(l) as f64 / n * 0.5; }
                for s in 0..SEGS {
                    let met = b.sums.peak[s].get(l) > 0.03;
                    if met && !e.met[s] { blow[l][s] = blow[l][s].max(e.pace[s]); }
                    e.met[s] = met;
                    e.pace[s] = e.snap.v[s].length();
                }
                for s in 0..SEGS { hit[l][s] = hit[l][s].max(b.sums.peak[s].get(l) as f64); load[l][s] += e.snap.load[s] * 0.5; }
                effort[l] += b.sums.effort.get(l) as f64 / n * 0.5;
                power[l] += b.sums.power.get(l) as f64 / n * 0.5;
            }
        }
        for l in 0..self.env.len() {
            let e = &mut self.env[l];
            let body = &bodies[e.body];
            let (build, s) = (&body.build, &e.snap);
            let a = &sent[l];
            e.t += dt;
            e.since_push += dt;
            e.since_cmd += dt;
            for i in 0..KEEP - 1 { e.past.swap(i, i + 1); }
            e.past[KEEP - 1] = Still { o: s.o, q: s.q[0], c: s.c };
            e.ago += 1;
            let g = ground(build, s);
            e.drift += (g.vel - e.drift) * (dt / 0.25);
            let h = s.o[0].y / build.leg;
            let up = |i: usize| (s.q[i] * V3::Y).y;
            let speed = v3(e.d.vel[0], 0.0, e.d.vel[1]).length();
            let still = speed < 0.05;
            let eh = 1.0 - cos(e.d.heading - g.yaw);
            let ev = v3(e.drift.x - e.d.vel[0], 0.0, e.drift.z - e.d.vel[1]).length();
            let tall = 1.0 - 0.36 * e.d.crouch;
            let load = &load[l];
            let low = 1.0 - 0.6 * e.d.crouch;
            let mut r_vel = exp(-pow(ev / (0.13 + 0.25 * speed), 2.0));
            // The bell curve alone is flat for someone standing still who ought to be walking.
            if !still { r_vel = 0.6 * r_vel + 0.4 * ((e.drift.x * e.d.vel[0] + e.drift.z * e.d.vel[1]) / (speed * speed)).clamp(-0.5, 1.0); }
            let r_head = exp(-4.0 * eh);
            let r_h = exp(-pow((h - tall) / 0.07, 2.0));
            let r_up = 0.5 * exp(-5.0 * (1.0 - up(CHEST)) * low) + 0.5 * exp(-6.0 * (1.0 - up(HEAD)) * low);
            let (mut rate, mut jerk) = (0.0, 0.0);
            for i in 0..ORDERS { rate += ((a[i] - e.a1[i]) as f64).powi(2); jerk += ((a[i] - 2.0 * e.a1[i] + e.a2[i]) as f64).powi(2); }
            e.a2 = e.a1;
            e.a1.copy_from_slice(a);
            let feet = [load[FOOT_L] + load[TOES_L], load[FOOT_R] + load[TOES_R]];
            let legs = e.legs(b, l);
            let whole = !e.hurt() || (e.harm.tone == 1.0 && e.harm.cap.iter().all(|c| *c > 0.6));
            let away = -v3(e.d.threat[0], 0.0, e.d.threat[1]).dot(e.drift) * (e.d.fear > 0.0) as u8 as f64;
            let calm = still && e.since_push > 2.0 && e.since_cmd > 1.5 && eh < 0.03 && !e.fallen && legs > 0.8 && e.d.fear == 0.0 && e.d.grab_w == 0.0;
            let mut steps = 0.0;
            for i in 0..2 {
                if feet[i] < 0.02 { e.air[i] += dt; } else {
                    // Lifting a foot costs a little, so a sway is worth trying first. While walking it costs nothing.
                    if e.air[i] > 0.0 && still && whole && e.d.fear == 0.0 { steps += 1.0; }
                    e.air[i] = 0.0;
                }
            }
            let lifted = if calm { feet.iter().filter(|f| **f < 0.05).count() as f64 } else { 0.0 };
            let lean = if calm { (feet[0] - feet[1]).abs().min(1.0) } else { 0.0 };
            let foot_v = if calm { s.v[FOOT_L].length().min(1.0) + s.v[FOOT_R].length().min(1.0) } else { 0.0 };
            let mut over = 0.0;
            for &(j, x) in &build.act { let (c, lo, hi) = (s.c[j][x], body.shape.lo[j][x] as f64, body.shape.hi[j][x] as f64); over += (c - hi + 0.08).max(0.0) + (lo + 0.08 - c).max(0.0); }
            // Knees and elbows live at one end of their range; that end is not a strain.
            for j in [14usize, 18, 7, 11] { over -= (body.shape.lo[j][0] as f64 + 0.08 - s.c[j].x).max(0.0); }
            let bang = hit[l][FOOT_L].max(hit[l][FOOT_R]) + hit[l][TOES_L].max(hit[l][TOES_R]);
            let trunk = [0usize, 1, 2, 3, 4, 5, 14, 18].iter().any(|&i| floor[l][i] > 0.02);
            let fell = trunk || h < DOWN;
            if fell { e.fallen = true; }
            // Once down, stay down: a crouch deeper than any standing one.
            if e.fallen && h < DOWN { e.d.crouch = 2.0; }
            // What the drives are worth: a hand on the wound, distance from what frightens, a hold on something solid.
            let near = |d: f64| 0.55 * exp(-pow(d / 0.12, 2.0)) + 0.25 * exp(-d / 0.5);
            let mut urge = 0.0;
            if e.d.guard_w > 0.0 && e.d.arm_taken[e.guard.hand] == 0.0 { let g = Urge { hand: e.guard.hand, ..e.guard }; urge += near((e.reach(&g) - 0.05).max(0.0)); }
            if e.d.grab_w > 0.0 { let d = (0..2).filter(|&i| e.d.arm_taken[i] == 0.0).map(|i| (s.com[[HAND_L, HAND_R][i]] - e.d.grab).length()).fold(2.0, f64::min); urge += if e.grab.held { 1.0 } else { near(d) }; }
            // Weak legs near a wall: back or side against it, chest up, sliding rather than dropping.
            if let (Some((n, d)), true) = (e.wall, legs < 0.6) { let c = d - s.o[CHEST].dot(n); urge += 0.6 * exp(-pow((c - 0.16).max(0.0) / 0.2, 2.0)) * r_up / 0.8; }
            let mut led = 0.0;
            if let Some((f, turn)) = e.guide {
                if e.fallen || e.since_push == 0.0 || f + 20 >= clips.end[f] as usize { e.guide = None; e.next_cmd = e.t; } else {
                    // Whichever of the next few frames fits best, so nobody is punished for walking slower or faster.
                    let (f, best) = (1..=3).map(|n| (f + n, clips.like(f + n, s, &build.act, build.leg))).fold((f + 1, 0.0), |a, b| if b.1 > a.1 { b } else { a });
                    led = best;
                    e.guide = Some((f, turn));
                    let v = rot_y(turn) * clips.vel(f) * (build.leg / clips.leg);
                    e.d.vel = if v.length() > 0.12 { [v.x, v.z] } else { [0.0; 2] };
                    e.d.heading = yaw_of(rot_y(turn) * clips.still[f + 8].q);
                    e.d.crouch = ((0.94 - clips.tall[f]) / 0.36).clamp(0.0, 1.0);
                    e.next_cmd = e.t + 1.0;
                }
            }
            // Standing still when asked to walk must not be a safe way to live.
            let along = if still { 1.0 } else { (e.drift.x * e.d.vel[0] + e.drift.z * e.d.vel[1]) / (speed * speed) };
            let deaf = whole && e.guide.is_none() && !e.fallen && e.since_push > 1.5 && ((e.since_cmd > 1.2 && along < 0.25) || (e.since_cmd > 2.0 && eh > 0.3));
            e.idle = if deaf { e.idle + dt } else { (e.idle - dt).max(0.0) };
            let heed = if whole && e.guide.is_none() && e.d.fear == 0.0 && e.since_push > 1.5 && e.since_cmd > 0.8 { 0.3 + 0.7 * r_vel.clamp(0.0, 1.0) * r_head } else { 1.0 };
            let mut r;
            if !e.fallen {
                let r_vel = r_vel * (1.0 - e.d.fear) + e.d.fear * (away / 1.3).clamp(-0.5, 1.0);
                let r_h = r_h.max(1.0 - legs / 0.8).min(1.0);
                r = urge + 1.0 * r_vel + 0.4 * r_head * (1.0 - e.d.fear) + (0.3 + 0.4 * r_h + 0.3 * r_up) * heed + k.lead * led
                    - k.slip * slip[l] - 0.15 * (bang - 1.8).clamp(0.0, 4.0) - k.effort * (0.05 * effort[l] + 0.10 * power[l])
                    - k.smooth * (0.010 * rate.min(60.0) + 0.006 * jerk.min(120.0)) - 0.5 * over.min(1.5)
                    - k.calm * (0.35 * lifted + 0.10 * lean + 0.8 * foot_v) - 0.25 * steps;
            } else {
                e.down += dt;
                // Speed at which each part met the floor or a wall. The head should not meet it at all.
                let mut care = if blow[l][HEAD] > 0.0 { 1.0 + 1.6 * blow[l][HEAD] } else { 0.0 };
                for i in [0, 1, 2, 3, 4, 14, 18] { care += 0.35 * (blow[l][i] - 0.8).max(0.0); }
                let moving = (0..SEGS).map(|i| s.v[i].length().min(2.0)).sum::<f64>() / SEGS as f64;
                r = -k.care * 0.4 * care - k.smooth * (0.010 * rate.min(60.0) + 0.006 * jerk.min(120.0)) - 0.03 * effort[l] - 0.5 * over.min(1.5) + 0.5 * urge
                    + if e.d.fear > 0.0 { 0.5 * (away / 0.35).clamp(0.0, 1.0) } else if e.down > 1.2 { -0.4 * moving } else { 0.0 };
            }
            let broken = b.broken(l) || !r.is_finite();
            if broken { r = -2.0; }
            let end = broken || e.idle > 1.2 || (e.fallen && (k.play_falls < 0.5 || e.down > if e.d.fear > 0.0 { 7.0 } else { 3.5 }));
            let cut = !end && e.t > e.end;
            for (i, x) in [r, r_vel, r_head, r_h, r_up, slip[l], effort[l], power[l], rate, jerk, bang, steps, lifted, foot_v, over, calm as u8 as f64, led, e.guide.is_some() as u8 as f64, h, 1.0].into_iter().enumerate() { if !broken { e.sum[i] += x as f32; } }
            rew[l] = r as f32;
            done[l] = if end { 1 } else if cut { 2 } else { 0 };
            ok[l] = (e.ago >= KEEP && !e.fallen && !broken && whole) as u8 + if e.since_push < 1.5 { 2 } else { 0 };
            style(AGO.map(|x| &e.past[KEEP - 1 - x]), build.leg, seen, calm, tall, e.busy(), &mut sty[l * STYLE..(l + 1) * STYLE]);
            info[l * (INFO + 1)..(l + 1) * (INFO + 1) - 1].copy_from_slice(&e.sum);
            info[(l + 1) * (INFO + 1) - 1] = e.lvl as f32;
            let (o, p) = (&mut obs[l * OBS..(l + 1) * OBS], &mut pri[l * PRIV..(l + 1) * PRIV]);
            if end || cut {
                if !broken { e.observe(b, l, bodies, o, p); last[l * PRIV..(l + 1) * PRIV].copy_from_slice(p); } else { last[l * PRIV..(l + 1) * PRIV].fill(0.0); }
                e.lvl = (e.lvl + if e.fallen { -0.03 } else { 0.03 }).clamp(0.0, 1.0);
                e.reset(b, l, bodies, clips, k);
            }
            e.observe(b, l, bodies, o, p);
        }
    }
}

impl School {
    pub fn new(n: usize, threads: usize, hz: f64, seed: u64, mats: Vec<Material>, raw: &[f32], len: &[u32], kind: &[u32]) -> Self {
        let mut rng = Rng::new(seed);
        let bodies = cast(&mut rng, &mats, 160);
        let clips = Clips::read(raw, len, kind, &bodies[0].shape);
        let mut task = Task::from(&[0.0; KNOBS]);
        task.still = 1.0;
        let pods = (0..n / L).map(|i| Pod { b: Batch::new(batch::Rates::at(hz)), env: (0..L).map(|l| Env::new(seed.wrapping_mul(7919).wrapping_add((i * L + l) as u64 * 104_729))).collect() }).collect();
        School { pods, seen: judged(&bodies[0].build.act), bodies, clips, task, threads, ticks: (hz / SENSE_HZ).round() as usize }
    }

    pub fn start(&mut self, obs: &mut [f32], pri: &mut [f32]) {
        for (i, p) in self.pods.iter_mut().enumerate() { for l in 0..L {
            let e = &mut p.env[l];
            e.reset(&mut p.b, l, &self.bodies, &self.clips, &self.task);
            e.end = e.rng.range(0.5, 14.0);
            let n = i * L + l;
            e.observe(&p.b, l, &self.bodies, &mut obs[n * OBS..(n + 1) * OBS], &mut pri[n * PRIV..(n + 1) * PRIV]);
        } }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, act: &[f32], obs: &mut [f32], pri: &mut [f32], rew: &mut [f32], done: &mut [u8], sty: &mut [f32], ok: &mut [u8], last: &mut [f32], info: &mut [f32]) {
        let per = self.pods.len().div_ceil(self.threads);
        let (bodies, clips, seen, task, ticks) = (&self.bodies, &self.clips, &self.seen[..], &self.task, self.ticks);
        let mut work: Vec<_> = self.pods.iter_mut().zip(act.chunks(L * ORDERS)).zip(obs.chunks_mut(L * OBS)).zip(pri.chunks_mut(L * PRIV)).zip(rew.chunks_mut(L)).zip(done.chunks_mut(L)).zip(sty.chunks_mut(L * STYLE)).zip(ok.chunks_mut(L)).zip(last.chunks_mut(L * PRIV)).zip(info.chunks_mut(L * (INFO + 1))).collect();
        std::thread::scope(|s| {
            for part in work.chunks_mut(per) {
                s.spawn(move || for (((((((((p, a), o), v), r), d), y), k), l), i) in part.iter_mut() { p.step(bodies, clips, seen, task, ticks, a, o, v, r, d, y, k, l, i); });
            }
        });
    }
}

mod abi {
    use super::*;
    use std::slice::{from_raw_parts as rd, from_raw_parts_mut as wr};

    #[no_mangle]
    pub unsafe extern "C" fn school_new(n: usize, threads: usize, hz: f64, seed: u64, mats: *const u8, mlen: usize, raw: *const f32, frames: usize, len: *const u32, kind: *const u32, clips: usize) -> *mut School {
        let m = serde_json::from_slice(rd(mats, mlen)).expect("materials.json");
        Box::into_raw(Box::new(School::new(n, threads, hz, seed, m, rd(raw, frames * 70), rd(len, clips), rd(kind, clips))))
    }
    /// Observation, critic input, orders, style, info, knobs, first wish, usable upright frames, usable floor frames.
    #[no_mangle]
    pub unsafe extern "C" fn school_dims(g: *const School, out: *mut usize) {
        let g = &*g;
        wr(out, 9).copy_from_slice(&[OBS, PRIV, ORDERS, STYLE, INFO + 1, KNOBS, WISH_AT, g.clips.usable[0].len(), g.clips.usable[1].len()]);
    }
    #[no_mangle]
    pub unsafe extern "C" fn school_task(g: *mut School, k: *const f32) { (*g).task = Task::from(rd(k, KNOBS)); }
    /// The task as the school understood it, to catch a caller that lost it on the way.
    #[no_mangle]
    pub unsafe extern "C" fn school_task_now(g: *const School, k: *mut f32) {
        let t = &(*g).task;
        wr(k, KNOBS).copy_from_slice(&[t.push, t.speed, t.turn, t.crouch, t.hurt, t.vary, t.play_falls, t.load, t.still, t.effort, t.clip_start, t.smooth, t.slip, t.calm, t.care, t.arms, t.wall, t.limp, t.drives, t.down, t.jolt, t.run, t.guide, t.lead].map(|x| x as f32));
    }
    #[no_mangle]
    pub unsafe extern "C" fn school_levels(g: *mut School, lo: f64, hi: f64) { for p in (*g).pods.iter_mut() { for e in p.env.iter_mut() { e.lvl = e.rng.range(lo, hi); } } }
    #[no_mangle]
    pub unsafe extern "C" fn school_start(g: *mut School, obs: *mut f32, pri: *mut f32) { let g = &mut *g; let n = g.pods.len() * L; g.start(wr(obs, n * OBS), wr(pri, n * PRIV)); }
    #[no_mangle]
    pub unsafe extern "C" fn school_step(g: *mut School, act: *const f32, obs: *mut f32, pri: *mut f32, rew: *mut f32, done: *mut u8, sty: *mut f32, ok: *mut u8, last: *mut f32, info: *mut f32) {
        let g = &mut *g;
        let n = g.pods.len() * L;
        g.step(rd(act, n * ORDERS), wr(obs, n * OBS), wr(pri, n * PRIV), wr(rew, n), wr(done, n), wr(sty, n * STYLE), wr(ok, n), wr(last, n * PRIV), wr(info, n * (INFO + 1)));
    }
    /// Which numbers of a style row belong to the arms.
    #[no_mangle]
    pub unsafe extern "C" fn school_style_arms(g: *const School, out: *mut u8) { for (i, x) in style_arms(&(*g).seen).into_iter().enumerate() { *out.add(i) = x as u8; } }
    /// The prior's examples: one row for every usable upright frame.
    #[no_mangle]
    pub unsafe extern "C" fn school_examples(g: *const School, out: *mut f32, frame: *mut u32) {
        let g = &*g;
        let u = &g.clips.usable[0];
        for (i, &f) in u.iter().enumerate() { g.clips.style(f as usize, &g.seen, wr(out.add(i * STYLE), STYLE)); *frame.add(i) = f; }
    }
    /// Index and sign arrays that mirror observations, orders and style rows left to right.
    #[no_mangle]
    pub unsafe extern "C" fn school_mirrors(g: *const School, oi: *mut i64, os: *mut f32, ai: *mut i64, asg: *mut f32, si: *mut i64, ss: *mut f32) {
        let g = &*g;
        let (o, a) = mirrors(&g.bodies[0].build.act);
        for (v, i, s) in [(o, oi, os), (a, ai, asg), (style_mirror(&g.seen), si, ss)] { for (k, (x, y)) in v.iter().enumerate() { *i.add(k) = *x as i64; *s.add(k) = *y; } }
    }
}
