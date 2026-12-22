//! Many bodies following motion clips under real delays and shoves. This is only the lesson: no clip reaches the game.
use super::clips::{mirrored, Clip};
use super::simd::L;
use super::*;
use crate::math::{cos, rot_y, sin, v3, yaw_of, Rng, Q as Quat, PI};
use crate::person::track::{self, Reach, Snap, Way, ACTS, ASK, FELT, OUT, SELF};
use crate::person::{self, PersonDef};
use std::sync::Arc;

/// How far ahead the follower sees the clip, in control steps.
const AHEAD: [usize; 5] = [1, 3, 6, 12, 25];
const PER: usize = ACTS + 3 + 3 + 2 + 4;
pub const GOAL: usize = AHEAD.len() * PER;
pub const OBS: usize = SELF + GOAL;
const EXTRA: usize = 14;
pub const PRI: usize = OBS + FELT + EXTRA;
pub const INFO: usize = 14;
const KEYS: [usize; 10] = [5, 8, 12, 9, 13, 15, 19, 16, 20, 17];
const BIN: usize = 50;
const RING: usize = 6;

#[derive(Clone, Copy)]
struct Frame { root: [f32; 3], yaw: f32, up: [f32; 3], tip: [f32; 4], vel: [f32; 3], spin: f32, c: [f32; ACTS], keys: [[f32; 3]; KEYS.len()], contact: [f32; 4] }

impl Frame {
    /// On the floor, on hands and knees, or on the way between that and standing.
    fn down(&self) -> bool { self.root[1] < 0.6 || self.up[1] < 0.5 }
}

/// How a limp body came to lie: height of the pelvis, how it is turned but for the heading, and the joints.
#[derive(Clone, Copy)]
struct Heap { y: f32, tip: Quat, c: [f32; ACTS] }

/// One body in full, for the learned model of the dynamics: root, joints, muscle state, felt extras, costs, command, push, build, clip.
pub const STATE: usize = 3 + 4 + 3 + 3 + 3 * ACTS + 3 + 36 + COSTS + ACTS + 3 + 21 + JOINTS + 9 + 6 + 1 + 1 + 7 + ACTS + 3 + 1 + AIM + 5;
/// Slip, hardest foot load, effort, power, and how hard the head and the trunk were hit.
pub const COSTS: usize = 6;
/// Clip frame as the trainer sees it.
pub const ROW: usize = 3 + 1 + 3 + 3 + 1 + ACTS + 4 + 24;

/// Which way the arms' posture has the gun point for the chest and how far it is raised, where it is meant to point in the
/// room and how fast that turns, where the hips were taken to face, then the stiffness of the spine's three twists.
pub const AIM: usize = 10;
/// Arm joints work against each other round a pistol: collar bone, shoulder, elbow, wrist, as `shooter::BRACED`.
const FIRM: [f32; 4] = [2.0, 2.2, 2.5, 3.0];
/// Seconds by which arms get ahead of the chest's turning.
pub const LEAD: f32 = 0.03;
/// Damping of the chest's turning while a gun is raised, N·m·s.
pub const CALM: f32 = 40.0;

/// Postures of arms, neck and spine round a pistol, from the game, and how they change with its direction for the chest.
#[derive(Clone, Default)]
pub struct Aims { pub rows: Vec<[f32; ACTS + 5]>, fit: Vec<[f32; 5]> }

impl Aims {
    pub fn read(b: &[u8]) -> Self {
        let rows: Vec<[f32; ACTS + 5]> = b.chunks_exact(4 * (ACTS + 5)).map(|r| std::array::from_fn(|i| f32::from_le_bytes(r[4 * i..4 * i + 4].try_into().unwrap()))).collect();
        // Least squares on 1, y, p, y², yp, p² over the raised ones.
        let on: Vec<&[f32; ACTS + 5]> = rows.iter().filter(|r| r[ACTS + 2] > 0.99).collect();
        let f = |r: &[f32]| { let (y, p) = (r[ACTS] as f64, r[ACTS + 1] as f64); [1.0, y, p, y * y, y * p, p * p] };
        let fit = (0..ACTS).map(|k| {
            let mut m = [[0f64; 7]; 6];
            for r in &on { let x = f(&r[..]); for i in 0..6 { for j in 0..6 { m[i][j] += x[i] * x[j]; } m[i][6] += x[i] * r[k] as f64; } }
            for i in 0..6 { m[i][i] += 1e-3; }
            for i in 0..6 { let d = m[i][i]; for x in &mut m[i] { *x /= d; } for j in 0..6 { if j != i { let q = m[j][i]; for c in 0..7 { m[j][c] -= q * m[i][c]; } } } }
            std::array::from_fn(|i| m[i + 1][6] as f32)
        }).collect();
        Aims { rows, fit }
    }
    /// Change of axis `i` with yaw and with pitch of the gun, for the chest.
    pub fn slope(&self, i: usize, y: f32, p: f32, raise: f32) -> [f32; 2] {
        let c = &self.fit[i];
        let k = raise.max(0.4);
        [(c[0] + 2.0 * c[2] * y + c[3] * p) * k, (c[1] + c[3] * y + 2.0 * c[4] * p) * k]
    }
}

/// Close to the angle whose sine is `s`, and no more than 1.24.
pub fn bend(s: f32) -> f32 { let q = s * s; s * (1.0 + q * (1.0 / 6.0 + 0.075 * q)) }

struct Track { name: String, weight: f32, f: Vec<Frame>, bin0: usize, use_: Vec<Use>,
    /// Seconds from each frame until it stands, and whether left and right are swapped.
    left: Vec<f32>, odd: bool }

/// Seconds from each frame until the next one that stands.
fn left(f: &[Frame]) -> Vec<f32> {
    let mut n = 0.0;
    let mut o: Vec<f32> = f.iter().rev().map(|x| { n = if x.root[1] > 0.85 && x.up[1] > 0.9 { 0.0 } else { n + track::BEAT as f32 }; n }).collect();
    o.reverse();
    o
}


/// What a frame can teach someone on the floor.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Use { None, Rise, Crawl }

/// Rising is whatever comes before standing without going down much again; crawling is moving along with the trunk level.
fn uses(f: &[Frame]) -> Vec<Use> {
    let up = |x: &Frame| x.root[1] > 0.85 && x.up[1] > 0.9;
    let mut o = vec![Use::None; f.len()];
    let (mut low, mut on) = (0.0f32, false);
    for i in (0..f.len()).rev() {
        if up(&f[i]) { (on, low) = (true, f[i].root[1]); } else { low = low.min(f[i].root[1]); }
        if on && low > f[i].root[1] - 0.25 { o[i] = Use::Rise; }
    }
    for i in 25..f.len().saturating_sub(25) {
        let level = (i - 25..=i + 25).all(|k| f[k].up[1] < 0.6 && f[k].root[1] > 0.4);
        if level { o[i] = Use::Crawl; }
    }
    o
}

#[derive(Clone, Copy, Debug)]
pub struct Task {
    pub push: f64,
    pub vary: f64,
    pub hurt: f64,
    pub load: f64,
    pub effort: f64,
    /// Chance per second of moving on to another clip that passes close to the present pose.
    pub hop: f64,
    /// Chance that a body's arms are busy with something else, share of those that hold a pistol, and jolts per second.
    pub arms: f64,
    pub aim: f64,
    pub jolt: f64,
    /// Chance that a push is one nobody could stand up to, that a leg, a joint or all strength goes during a life, and that a wall is near.
    pub fell: f64,
    pub fade: f64,
    pub wall: f64,
    /// Share of bodies that start as they came to lie after a fall and have to get into a clip that rises.
    pub fallen: f64,
    /// Chance of being asked to crawl before getting up.
    pub crawl: f64,
    /// Strength of a body as a share of its own.
    pub zeal: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lesson {
    /// Outputs correct the clip's pose.
    Follow,
    /// The clip is followed from the neutral posture.
    Free,
    /// Clips only give starting poses; the body does as it is asked.
    Obey,
    /// As `Free`, from the floor up or crawling, for a pupil who is not shown the clip; it goes wherever the body goes.
    Rise,
}

/// As the game's `Command`, what it is on its way to, and when the next one comes.
#[derive(Clone, Copy, Default)]
struct Ask { vel: [f64; 2], heading: f64, crouch: f64, anchor: [f64; 2], to: Way, next: f64 }

/// Who asks.
#[derive(Clone, Copy, PartialEq)]
enum Asker {
    /// Anything a script might want, running too.
    Script,
    /// Hardly anybody, and nobody pushes.
    Quiet,
    /// Someone at the keys who wants something else every second.
    Player,
}

/// How far the practice goes, for players with a gun, for players with free arms and for scripts: always further than the game.
const LADEN: Reach = Reach { gain: 3.5, turn: 3.3, lead: 0.7, ahead: 1.6, aside: 1.1, low: 0.85, sink: 2.0 };
const REACH: [Reach; 3] = [LADEN, Reach { ahead: 3.2, ..LADEN }, Reach { gain: 4.0, turn: 3.5, lead: 0.8, ahead: 3.6, aside: 1.2, low: 1.0, sink: 2.5 }];
pub fn reach(player: bool, busy: bool) -> &'static Reach { &REACH[if player { !busy as usize } else { 2 }] }

/// What a player at the keys does next, after `examples/player.rs`. Keys go by where the player looks or by the room.
pub fn fidget(r: &mut Rng, to: &mut Way) {
    let pace = |r: &mut Rng| match r.f() { x if x < 0.6 => r.range(1.2, 1.8), x if x < 0.8 => r.range(0.3, 1.2), _ => r.range(1.8, 3.2) };
    let key = |r: &mut Rng, face: f64| { let (a, v) = (face + (r.next() % 8) as f64 * PI / 4.0, pace(r)); [sin(a) * v, cos(a) * v] };
    match r.next() % 12 {
        0..=3 => to.0 = key(r, to.1),
        4 => to.0 = to.0.map(|x| -x),
        5 | 6 => to.0 = [0.0; 2],
        7 => to.2 = if to.2 > 0.0 { 0.0 } else { r.range(0.4, 1.0) },
        8 | 9 => to.1 = r.range(-PI, PI),
        10 => { let a = r.range(-2.0, 2.0); let (s, c) = (sin(a), cos(a)); to.0 = [to.0[0] * c + to.0[1] * s, to.0[1] * c - to.0[0] * s]; to.1 = wrap(to.1 + a); }
        _ => { let v = to.0[0].hypot(to.0[1]); if v > 0.0 { let k = pace(r) / v; to.0 = to.0.map(|x| x * k); } else { to.0 = key(r, to.1); } }
    }
}

/// Who moves the arms.
#[derive(Clone, Copy, PartialEq)]
enum Busy { No, One(usize), Arms, Aiming }

impl Busy {
    /// As `dream` reads it: below zero for one arm.
    fn code(self) -> f32 { match self { Busy::No => 0.0, Busy::One(s) => -1.0 - s as f32, Busy::Arms => 1.0, Busy::Aiming => 2.0 } }
    fn share(self) -> f64 { match self { Busy::No => 0.0, Busy::One(_) => 0.5, _ => 1.0 } }
    fn takes(self, j: usize) -> bool { match self { Busy::No => false, Busy::One(s) => one(j, s), Busy::Arms => arm(j), Busy::Aiming => aimed(j) } }
}

#[derive(Clone)]
struct Lane {
    rng: Rng,
    shape: usize,
    track: usize,
    at: usize,
    /// Turn and shift from the clip's floor to the room's.
    turn: f64,
    shift: [f64; 2],
    size: f64,
    lift: f64,
    felt: [[f32; FELT]; RING],
    yaw: [f64; RING],
    root: [V3; RING],
    head: usize,
    delay: usize,
    t: f64,
    end: f64,
    next_push: f64,
    push_left: f64,
    push_f: V3,
    push_seg: usize,
    push_at: V3,
    pushed: V3,
    /// Both hands take half of the push.
    both: bool,
    held: [f32; 2],
    since_push: f64,
    want: [f32; ACTS],
    last: [f32; OUT],
    last2: [f32; OUT],
    strength: [f32; JOINTS],
    mu: f32,
    sum: [f32; INFO],
    failed: Option<(usize, bool)>,
    ask: Ask,
    busy: Busy,
    over: [f32; ACTS],
    over_to: [f32; ACTS],
    /// Extra pull that lets a busy arm bear its load, as whoever aims it knows the weight.
    bear: [f32; ACTS],
    /// What keeps the gun where it points while the chest sways.
    lean: [f32; ACTS],
    aim: [f32; AIM],
    /// Direction the gun swings to, and the posture for it.
    aim_to: [f32; 5],
    over_next: f64,
    jolt: [f32; ACTS],
    jolt_left: f64,
    /// Seconds since going down, or none.
    down: Option<f64>,
    /// Points with n . p > d are in the room.
    wall: Option<(V3, f64)>,
    /// When strength starts to go, over how long, what is left of tone and of each joint.
    ebb: (f64, f64, f64, [f32; JOINTS]),
    toll: [f32; 4],
    /// Struck or weakened beyond what anyone could stand up to.
    doomed: bool,
    /// Seconds the clip has waited for the body to catch up, and how far off its points are, m.
    waited: f64,
    off: f64,
    /// Wants to crawl rather than get up.
    crawls: bool,
    asker: Asker,
}

pub struct Gym {
    blocks: Vec<(Box<Batch>, Vec<Lane>)>,
    shapes: Vec<Shape>,
    tracks: Vec<Track>,
    pub task: Task,
    pub lesson: Lesson,
    /// Postures of arms, neck and spine while a pistol is aimed, from the game.
    pub aims: Aims,
    threads: usize,
    heaps: Vec<Heap>,
    /// Frames of clips that lie on the floor and later stand.
    beds: Vec<(u32, u32)>,
    /// All of getting up, for someone who has to carry on from somewhere else.
    ways: Vec<(u32, u32)>,
    fail: Vec<f32>,
    cum: Vec<f32>,
    bins: Vec<(u32, u32)>,
    steps: usize,
}

fn wrap(a: f64) -> f64 { let mut a = a % (2.0 * PI); if a > PI { a -= 2.0 * PI } if a < -PI { a += 2.0 * PI } a }

fn frames(c: &Clip, s: &Shape) -> Vec<Frame> {
    let n = c.rows.len();
    let pose = |i: usize| { let r = &c.rows[i]; Pose::of(s, d3(r.root), Quat::from_xyzw(r.rot[0] as f64, r.rot[1] as f64, r.rot[2] as f64, r.rot[3] as f64).normalize(), &r.c) };
    (0..n).map(|i| {
        let p = pose(i);
        let yaw = yaw_of(p.q[0]);
        let back = rot_y(-yaw);
        let (a, b) = (i.max(1) - 1, (i + 1).min(n - 1));
        let q = |i: usize| { let r = c.rows[i].rot; yaw_of(Quat::from_xyzw(r[0] as f64, r[1] as f64, r[2] as f64, r[3] as f64)) };
        let dt = ((b - a).max(1)) as f64 * 0.02;
        let mut cc = [0f32; ACTS];
        for (k, &(j, x)) in s.act.iter().enumerate() { cc[k] = c.rows[i].c[j][x]; }
        Frame {
            root: c.rows[i].root, yaw: yaw as f32, up: f3(back * (p.q[0] * V3::Y)), tip: { let t = back * p.q[0]; [t.x, t.y, t.z, t.w].map(|x| x as f32) }, vel: f3(back * (d3(c.rows[b].root) - d3(c.rows[a].root)) / dt), spin: (wrap(q(b) - q(a)) / dt) as f32,
            c: cc, keys: KEYS.map(|k| f3(back * (p.o[k] - p.o[0]))), contact: c.rows[i].contact,
        }
    }).collect()
}

/// Bodies to practise with: the game's five and two plain ones, varied in length, girth and mass.
pub fn cast(n: usize, vary: f64, seed: u64, mats: &[crate::body::Material]) -> Vec<Shape> {
    let mut defs = vec![PersonDef::standard("m", true, 1.80, 82.0), PersonDef::standard("f", false, 1.65, 62.0)];
    let mut five = vec![];
    for i in 1..=5 { five.push(serde_json::from_slice::<PersonDef>(&std::fs::read(format!("{}/../spec/people/p0{i}.json", env!("CARGO_MANIFEST_DIR"))).expect("spec/people")).unwrap()); }
    defs.extend(five);
    let mut r = Rng::new(seed ^ 77);
    (0..n).map(|i| {
        // Half are exactly the five from the game.
        let d = if i % 2 == 0 { defs[2 + (i / 2) % 5].clone() } else {
            let b = &defs[(r.next() % defs.len() as u64) as usize];
            let len = 1.0 + vary * r.range(-0.08, 0.06);
            let bmi = r.range(1.0 - 0.15 * vary, 1.0 + 0.2 * vary);
            b.scaled(len, bmi.sqrt(), b.mass * len * len * bmi)
        };
        shape_of(d, mats)
    }).collect()
}

pub fn shape_of(d: PersonDef, mats: &[crate::body::Material]) -> Shape {
    let mut w = World::new(mats.to_vec());
    person::spawn(&mut w, Arc::new(d), V3::ZERO, 0.0);
    Shape::of(&w, 0)
}

pub fn snap(b: &Batch, l: usize, s: &Shape) -> Snap {
    let mut o = [V3::ZERO; SEGS];
    let (mut com, mut cv) = (V3::ZERO, V3::ZERO);
    let mut m = 0.0;
    for i in 0..SEGS {
        o[i] = d3(b.origin(l, i, s.com[i]));
        com += d3(b.x[i].get(l)) * s.m[i] as f64;
        cv += d3(b.v[i].get(l)) * s.m[i] as f64;
        m += s.m[i] as f64;
    }
    let q = |i: usize| { let q = b.q[i].get(l); Quat::from_xyzw(q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64) };
    let (mut c, mut cd, mut load) = ([0f32; ACTS], [0f32; ACTS], [0f32; SEGS]);
    for (k, &(j, x)) in s.act.iter().enumerate() { c[k] = b.c[j].at(x).get(l); cd[k] = b.cdot[j].at(x).get(l); }
    let n = b.sums.steps.max(1.0);
    for i in 0..SEGS { load[i] = b.sums.load[i].get(l) / n; }
    let w = d3(b.w[0].get(l));
    Snap { v: d3(b.v[0].get(l)) + w.cross(o[0] - d3(b.x[0].get(l))), w, pelvis: q(0), chest: q(3), head: q(5), o, com: com / m, com_v: cv / m, c, cdot: cd, load, floor: 0.0, leg: s.leg as f64 }
}

impl Lane {
    fn new(seed: u64) -> Self {
        Lane {
            rng: Rng::new(seed), shape: 0, track: 0, at: 0, turn: 0.0, shift: [0.0; 2], size: 1.0, lift: 0.0, felt: [[0.0; FELT]; RING], yaw: [0.0; RING], root: [V3::ZERO; RING], head: 0, delay: 3, t: 0.0, end: 0.0,
            next_push: 0.0, push_left: 0.0, push_f: V3::ZERO, push_seg: 3, push_at: V3::ZERO, pushed: V3::ZERO, both: false, held: [0.0; 2], since_push: 9.0, want: [0.0; ACTS], last: [0.0; OUT], last2: [0.0; OUT], strength: [1.0; JOINTS], mu: 0.8, sum: [0.0; INFO], failed: None, ask: Ask::default(), busy: Busy::No, over: [0.0; ACTS], over_to: [0.0; ACTS], bear: [0.0; ACTS], lean: [0.0; ACTS], aim: [0.0; AIM], aim_to: [0.0; 5], over_next: 0.0, jolt: [0.0; ACTS], jolt_left: 0.0, down: None, wall: None, ebb: (1e9, 1.0, 1.0, [1.0; JOINTS]), toll: [0.0; 4], doomed: false, waited: 0.0, off: 0.0, crawls: false, asker: Asker::Script,
        }
    }

    fn goal(&self, f: &Frame) -> (V3, f64) {
        let p = rot_y(self.turn) * v3(f.root[0] as f64 * self.size, 0.0, f.root[2] as f64 * self.size);
        (v3(p.x + self.shift[0], f.root[1] as f64 * self.size + self.lift, p.z + self.shift[1]), wrap(f.yaw as f64 + self.turn))
    }

    fn pick(&mut self, g: &Shared) -> (usize, usize) {
        let x = self.rng.f() as f32 * g.cum[g.cum.len() - 1];
        let b = g.cum.partition_point(|c| *c < x).min(g.cum.len() - 1);
        let (t, i) = g.bins[b];
        let n = g.tracks[t as usize].f.len();
        (t as usize, (i as usize * BIN + (self.rng.next() % BIN as u64) as usize).min(n - 28))
    }

    fn reset(&mut self, b: &mut Batch, l: usize, g: &Shared) {
        let k = g.task;
        self.shape = (self.rng.next() % g.shapes.len() as u64) as usize;
        let s = &g.shapes[self.shape];
        self.mu = (0.83 * self.rng.range(1.0 - 0.4 * k.vary, 1.0 + 0.15 * k.vary)) as f32;
        b.load(l, s, [self.mu, 0.68, 0.63]);
        self.strength = [1.0; JOINTS];
        if self.rng.f() < k.hurt {
            for _ in 0..1 + self.rng.next() % 2 { self.strength[(self.rng.next() % JOINTS as u64) as usize] = self.rng.range(0.1, 0.9) as f32; }
        }
        for j in 0..JOINTS { b.cap[j].set(l, self.strength[j]); }
        b.vigor.set(l, (k.zeal * (1.0 + k.vary * self.rng.range(-0.25, 0.25))) as f32);
        self.held = [0.0; 2];
        self.busy = if self.rng.f() >= k.arms { Busy::No } else if g.aims.rows.is_empty() || self.rng.f() >= k.aim { if self.rng.f() < 0.5 { Busy::Arms } else { Busy::One((self.rng.next() % 2) as usize) } } else { Busy::Aiming };
        if self.busy == Busy::Aiming {
            let (m, q) = (0.8 + 2.7 * self.rng.f().powi(2), self.rng.range(0.35, 0.65));
            self.held = if self.rng.f() < 0.85 { [m * q, m * (1.0 - q)] } else { [0.0, m.min(1.6)] }.map(|x| x as f32);
            for (i, h) in [HAND_L, HAND_R].into_iter().enumerate() { b.add_mass(l, h, self.held[i]); }
        } else if self.rng.f() < k.load { for (i, h) in [HAND_L, HAND_R].into_iter().enumerate() { if self.rng.f() < 0.7 { self.held[i] = self.rng.range(0.3, 3.5) as f32; b.add_mass(l, h, self.held[i]); } } }
        (self.track, self.at) = self.pick(g);
        self.waited = 0.0;
        self.off = 0.0;
        let heap = (g.lesson != Lesson::Obey && !g.heaps.is_empty() && self.rng.f() < k.fallen).then(|| g.heaps[(self.rng.next() % g.heaps.len() as u64) as usize]);
        if let Some(h) = &heap { (self.track, self.at) = self.bed(h, g); }
        if g.lesson == Lesson::Rise {
            if heap.is_none() { (self.track, self.at) = loop { let (t, i) = self.pick(g); if g.tracks[t].use_[i] != Use::None && g.tracks[t].f[i].root[1] < 0.75 { break (t, i); } }; }
            self.crawls = g.tracks[self.track].use_[self.at] == Use::Crawl || self.rng.f() < k.crawl;
        }
        self.size = s.leg as f64 / g.leg;
        self.turn = self.rng.range(-PI, PI);
        self.shift = [0.0; 2];
        self.lift = 0.0;
        let f = g.tracks[self.track].f[self.at];
        let p = self.goal(&f).0;
        self.shift = [-p.x, -p.z];
        let (mut now, mut next) = (self.pose(g, self.at), self.pose(g, self.at + 1));
        if let Some(h) = &heap {
            self.lift = (-now.lowest(s)).clamp(-0.03, 0.03);
            let mut c = [[0f32; 3]; JOINTS];
            for (i, &(j, x)) in s.act.iter().enumerate() { c[j][x] = h.c[i]; }
            now = Pose::of(s, v3(0.0, h.y as f64 * self.size, 0.0), (rot_y(self.goal(&f).1) * h.tip).normalize(), &c);
            let low = now.lowest(s);
            now.lift(0.002 - low);
            next = now.clone();
        } else if f.contact.iter().any(|c| *c > 0.5) || f.down() {
            let low = if f.down() { now.lowest(s) } else { now.sole(s) };
            now.lift(-low);
            next.lift(-low);
            self.lift = (-low).clamp(-0.03, 0.03);
        }
        b.place(l, s, &now, &next, 0.02);
        let v = v3(self.rng.normal(), 0.0, self.rng.normal()) * 0.06;
        for i in 0..SEGS { let q = b.v[i].get(l); b.v[i].set(l, f3(d3(q) + v)); }
        for (i, &(j, x)) in s.act.iter().enumerate() { self.want[i] = now.c[j][x]; }
        self.last = [0.0; OUT];
        self.last2 = [0.0; OUT];
        self.delay = 3;
        self.t = 0.0;
        self.asker = if g.lesson != Lesson::Obey { Asker::Script } else { match self.rng.f() { x if x < 0.2 => Asker::Quiet, x if x < 0.7 => Asker::Player, _ => Asker::Script } };
        self.end = match self.asker { Asker::Script => self.rng.range(6.0, 14.0), _ => self.rng.range(12.0, 25.0) };
        let safe = match self.asker { Asker::Quiet => true, Asker::Player => self.rng.f() < 0.6, Asker::Script => false };
        self.next_push = if safe { 1e9 } else { self.rng.range(0.5, 3.0) };
        self.push_left = 0.0;
        self.since_push = 9.0;
        self.sum = [0.0; INFO];
        for (i, &(j, _)) in s.act.iter().enumerate() { self.over[i] = if j < 3 { 0.0 } else { self.want[i] }; }
        self.over_to = self.over;
        self.bear = [0.0; ACTS];
        self.aim = [0.0; AIM];
        self.over_next = 0.0;
        self.jolt = [0.0; ACTS];
        self.jolt_left = 0.0;
        let sn = snap(b, l, s);
        if heap.is_some() && !g.ways.is_empty() { self.resume(&sn, g, f64::INFINITY); }
        // Half of them are already doing what they are asked, the others are caught in the middle of something else.
        let (y, mut to) = (yaw_of(sn.pelvis), ([0.0; 2], 0.0, 0.0));
        to.1 = y;
        self.ask = Ask { vel: if self.rng.f() < 0.5 { [sn.v.x, sn.v.z] } else { [0.0; 2] }, heading: y, crouch: 0.0, anchor: [sn.o[0].x, sn.o[0].z], to, next: 0.0 };
        self.wish(sn.o[0], y, sn.v);
        self.down = None;
        self.doomed = false;
        self.wall = None;
        b.set_plane(l, 1, [0.0; 3], -1e3);
        b.tone.set(l, 1.0);
        self.ebb = (1e9, 1.0, 1.0, self.strength);
        if g.lesson == Lesson::Obey {
            let r = &mut self.rng;
            if r.f() < k.wall {
                let y = if r.f() < 0.5 { yaw_of(sn.pelvis) + 0.4 * r.normal() } else { r.range(-PI, PI) };
                let n = v3(sin(y), 0.0, cos(y));
                // No part of the body starts inside it.
                let near = (0..SEGS).map(|i| sn.o[i].dot(n)).fold(f64::INFINITY, f64::min) - 0.17;
                let d = near - 0.8 * r.f() * r.f();
                self.wall = Some((n, d));
                b.set_plane(l, 1, f3(n), d as f32);
            }
            if r.f() < k.fade {
                self.ebb.0 = r.range(0.3, 5.0);
                self.ebb.1 = 0.2 * crate::math::exp(r.f() * 3.4);
                match r.next() % 5 {
                    0 | 1 => self.ebb.2 = if r.f() < 0.5 { 0.0 } else { r.range(0.1, 0.8) },
                    2 => { let (a, left) = (if r.f() < 0.5 { 13 } else { 17 }, r.range(0.0, 0.3) as f32); self.ebb.3[a..a + 4].fill(left); self.ebb.1 = 0.1; }
                    _ => { for _ in 0..1 + r.next() % 3 { self.ebb.3[(r.next() % JOINTS as u64) as usize] = r.range(0.0, 0.6) as f32; } self.ebb.1 *= 0.5; }
                }
            }
        }
        if self.busy == Busy::Aiming {
            let y = yaw_of(sn.pelvis) as f32;
            self.aim[..4].copy_from_slice(&[0.0, 0.0, 0.2, y]);
            self.aim[6] = y;
            for j in 0..3 { self.aim[7 + j] = s.kp[j][2]; }
        }
        self.head = 0;
        let mut o = [0f32; FELT];
        let yaw = track::feel(&sn, &mut o);
        for i in 0..RING { self.felt[i] = o; self.yaw[i] = yaw; self.root[i] = sn.o[0]; }
    }

    /// The frame among some of those lying down that is most like the way this body lies.
    fn bed(&mut self, h: &Heap, g: &Shared) -> (usize, usize) {
        let down = |q: Quat| q.conjugate() * V3::Y;
        let u = down(h.tip);
        let mut best = (f64::INFINITY, g.beds[0]);
        for _ in 0..200 {
            let (t, i) = g.beds[(self.rng.next() % g.beds.len() as u64) as usize];
            let f = &g.tracks[t as usize].f[i as usize];
            let q = f.tip.map(|x| x as f64);
            let mut d = 4.0 * (down(Quat::from_xyzw(q[0], q[1], q[2], q[3])) - u).length_squared();
            for k in 0..ACTS { d += ((h.c[k] - f.c[k]) as f64).powi(2) * g.wj[k]; }
            if d < best.0 { best = (d, (t, i)); }
        }
        (best.1.0 as usize, best.1.1 as usize)
    }

    /// Nobody goes on with a movement that has gone wrong: they carry on from the one that fits how the body is now.
    fn resume(&mut self, sn: &Snap, g: &Shared, keep: f64) {
        let up = rot_y(-yaw_of(sn.pelvis)) * (sn.pelvis * V3::Y);
        let y = (sn.o[0].y - self.lift) / self.size;
        // Whoever lies or sits evenly would not know whether to go left or right: then it is always the same way, and the shorter one.
        let off = |t: usize, i: usize| {
            let tr = &g.tracks[t];
            let f = &tr.f[i];
            let mut d = 4.0 * (d3(f.up) - up).length_squared() + 12.0 * (f.root[1] as f64 - y).powi(2);
            for k in 0..ACTS { d += ((sn.c[k] - f.c[k]) as f64).powi(2) * g.wj[k]; }
            d * if tr.odd { 1.3 } else { 1.0 } + 0.1 * tr.left[i] as f64
        };
        let mut best = (if keep.is_finite() { keep * off(self.track, self.at) } else { keep }, None);
        for &(t, i) in g.ways {
            let d = off(t as usize, i as usize);
            if d < best.0 { best = (d, Some((t as usize, i as usize))); }
        }
        self.waited = 0.0;
        if let Some((t, i)) = best.1 { (self.track, self.at) = (t, i); self.onto(g); }
    }

    fn pose(&self, g: &Shared, at: usize) -> Pose {
        let f = &g.tracks[self.track].f[at];
        let s = &g.shapes[self.shape];
        let (p, yaw) = self.goal(f);
        let mut c = [[0f32; 3]; JOINTS];
        for (i, &(j, x)) in s.act.iter().enumerate() { c[j][x] = f.c[i]; }
        let t = f.tip.map(|x| x as f64);
        Pose::of(s, p, (rot_y(yaw) * Quat::from_xyzw(t[0], t[1], t[2], t[3])).normalize(), &c)
    }

    fn hop(&mut self, g: &Shared) {
        let f = g.tracks[self.track].f[self.at];
        let (p, yaw) = self.goal(&f);
        let mut best = (f32::INFINITY, 0, 0);
        for _ in 0..40 {
            let (t, i) = self.pick(g);
            let h = &g.tracks[t].f[i];
            let mut d = 0.0;
            for k in 0..ACTS { let e = h.c[k] - f.c[k]; d += e * e * if k < 28 { 0.5 } else { 1.0 }; }
            for k in 0..3 { d += 4.0 * (h.vel[k] - f.vel[k]).powi(2) + 2.0 * (h.up[k] - f.up[k]).powi(2); }
            d += 0.5 * (h.spin - f.spin).powi(2);
            for k in 0..4 { d += 0.1 * (h.contact[k] - f.contact[k]).abs(); }
            if d < best.0 { best = (d, t, i); }
        }
        (self.track, self.at) = (best.1, best.2);
        let h = &g.tracks[self.track].f[self.at];
        self.turn = wrap(yaw - h.yaw as f64);
        self.shift = [0.0; 2];
        let q = self.goal(h).0;
        self.shift = [p.x - q.x, p.z - q.z];
    }

    /// Goes on from the frame of crawling most like the present pose.
    fn crawl(&mut self, g: &Shared) {
        let f = &g.tracks[self.track].f[self.at];
        let mut best = (f32::INFINITY, self.track, self.at);
        for (t, tr) in g.tracks.iter().enumerate() {
            for i in (0..tr.f.len().saturating_sub(60)).step_by(2) {
                if tr.use_[i] != Use::Crawl || tr.use_[i + 25] != Use::Crawl { continue; }
                let h = &tr.f[i];
                let mut d = 0.02 * self.rng.f() as f32;
                for k in 0..ACTS { d += (h.c[k] - f.c[k]).powi(2) * g.wj[k] as f32 * 0.25; }
                for k in 0..3 { d += (h.up[k] - f.up[k]).powi(2); }
                if d < best.0 { best = (d, t, i); }
            }
        }
        (self.track, self.at) = (best.1, best.2);
        self.waited = 0.0;
        self.onto(g);
    }

    /// Lays the clip's floor so that it passes under the body as it is.
    fn onto(&mut self, g: &Shared) {
        let f = &g.tracks[self.track].f[self.at];
        let h = self.head;
        self.turn = wrap(self.yaw[h] - f.yaw as f64);
        self.shift = [0.0; 2];
        let q = self.goal(f).0;
        self.shift = [self.root[h].x - q.x, self.root[h].z - q.z];
    }

    /// What someone who does as this clip shows has been asked, in the senses of `track::asked`.
    fn asked(&self, g: &Shared, o: &mut [f32]) {
        let d = (self.head + RING - self.delay) % RING;
        let (root, yaw) = (self.root[d], self.yaw[d]);
        let tr = &g.tracks[self.track];
        let mut w = track::Wish { vel: [0.0; 2], heading: yaw, crouch: 0.0, anchor: [root.x, root.z], busy: 0.0, wall: [0.0, 0.0, track::NEAR], down: true, held: self.held.map(|x| x as f64) };
        if self.crawls {
            let v = if tr.use_[self.at] == Use::Crawl {
                let (a, b) = (&tr.f[self.at - 25], &tr.f[self.at + 25]);
                rot_y(self.turn) * v3((b.root[0] - a.root[0]) as f64, 0.0, (b.root[2] - a.root[2]) as f64) * self.size
            } else { v3(sin(yaw), 0.0, cos(yaw)) * 0.25 };
            w.vel = [v.x, v.z];
        }
        w.on_floor(!self.crawls, root, yaw);
        track::asked(&w, root, yaw, o);
    }

    /// Arms taken over by some other intent, and flinches.
    fn disturb(&mut self, b: &mut Batch, l: usize, g: &Shared) {
        let s = &g.shapes[self.shape];
        let r = &mut self.rng;
        if self.busy == Busy::Aiming {
            if self.t >= self.over_next {
                self.over_next = self.t + if r.f() < 0.3 { r.range(3.0, 9.0) } else { r.range(0.4, 3.0) };
                let k = &g.aims.rows[(r.next() % g.aims.rows.len() as u64) as usize];
                self.over_to.copy_from_slice(&k[..ACTS]);
                self.aim_to = [k[ACTS], k[ACTS + 1], k[ACTS + 2], self.ask.to.1 as f32 + k[ACTS + 3], k[ACTS + 4]];
            }
        } else if let Busy::One(_) = self.busy {
            if self.t >= self.over_next {
                self.over_next = self.t + r.range(1.0, 8.0);
                // A hand on the other shoulder, on the belly, or held up in front.
                for (i, &(j, x)) in s.act.iter().enumerate() {
                    if !arm(j) { continue; }
                    let n = NAMES[j + 1].trim_end_matches("_l").trim_end_matches("_r");
                    let (a, b) = match (n, x) { ("uarm", 0) => (0.0, 1.3), ("uarm", 1) => (-0.8, 0.3), ("uarm", _) => (-0.9, 0.9), ("farm", 0) => (0.8, 2.3), ("farm", _) => (-0.6, 0.6), ("clav", _) => (-0.1, 0.25), _ => (-0.4, 0.4) };
                    self.over_to[i] = r.range(a, b) as f32;
                }
            }
        } else if self.busy == Busy::Arms {
            if self.t >= self.over_next {
                self.over_next = self.t + r.range(0.4, 3.0);
                if r.f() < 0.4 {
                    let (t, i) = { let t = (r.next() % g.tracks.len() as u64) as usize; (t, (r.next() % g.tracks[t].f.len() as u64) as usize) };
                    self.over_to = g.tracks[t].f[i].c;
                } else {
                    // Reaching or aiming somewhere in front.
                    for (i, &(j, x)) in s.act.iter().enumerate() {
                        if !arm(j) { continue; }
                        let n = NAMES[j + 1].trim_end_matches("_l").trim_end_matches("_r");
                        let (a, b) = match (n, x) { ("uarm", 0) => (0.2, 1.7), ("uarm", 1) => (-0.8, 0.4), ("uarm", _) => (-0.5, 0.5), ("farm", 0) => (0.1, 1.7), ("farm", _) => (-0.5, 0.5), ("clav", _) => (-0.1, 0.25), _ => (-0.2, 0.2) };
                        self.over_to[i] = r.range(a, b) as f32;
                    }
                }
            }
        }
        if self.busy == Busy::Aiming { self.swing(b, l, g); }
        let r = &mut self.rng;
        if self.busy != Busy::No { for i in 0..ACTS { self.over[i] += (self.over_to[i] - self.over[i]) * 0.2; } }
        if self.jolt_left > 0.0 { self.jolt_left -= 0.02; if self.jolt_left <= 0.0 { self.jolt = [0.0; ACTS]; } } else if r.f() < g.task.jolt * 0.02 { self.jolt_left = r.range(0.08, 0.3); self.jolt = jolt(r, s); }
    }

    /// The posture that keeps the gun on its way whatever the chest does.
    fn swing(&mut self, b: &mut Batch, l: usize, g: &Shared) {
        let s = &g.shapes[self.shape];
        let a = &mut self.aim;
        for i in 0..3 { a[i] += (self.aim_to[i] - a[i]) * 0.2; }
        let turn = (wrap((self.aim_to[3] - a[3]) as f64) as f32 * 0.2).clamp(-0.12, 0.12);
        a[3] += turn;
        a[4] += (self.aim_to[4] - a[4]) * 0.2;
        a[5] = turn / 0.02;
        let sn = snap(b, l, s);
        let hips = yaw_of(sn.pelvis);
        let gone = wrap(hips - a[6] as f64);
        a[6] += ((gone - gone.clamp(-0.12, 0.12)) * 0.2) as f32;
        let (mut spin, mut tip) = (sn.w.y as f32, (rot_y(-hips) * sn.w).x as f32);
        for (i, &(j, x)) in s.act.iter().enumerate() { if j < 3 { if x == 2 { spin += sn.cdot[i]; } else if x == 0 { tip += sn.cdot[i]; } } }
        let f = f3(sn.chest * V3::Z);
        let n = (f[0] * f[0] + f[2] * f[2]).sqrt().max(0.2);
        let (sy, cy) = a[3].sin_cos();
        let y = bend(((sy * f[2] - cy * f[0]) / n).clamp(-1.0, 1.0)) - LEAD * spin;
        let p = a[4] - bend(f[1].clamp(-1.0, 1.0)) + LEAD * tip;
        let (dy, dp) = (y.clamp(-1.1, 1.1) - a[0], p.clamp(-1.3, 1.3) - a[1]);
        let hard = 1.0 + 3.0 * a[2];
        let twist = (wrap((a[3] - a[6]) as f64) as f32 - 0.1 * a[2]).clamp(-0.65, 0.65);
        for (i, &(j, x)) in s.act.iter().enumerate() {
            if j < 3 && x == 2 { self.over[i] = twist * [0.16, 0.24, 0.34][j]; self.over_to[i] = self.over[i]; }
            self.lean[i] = if aimed(j) { let k = g.aims.slope(i, a[0], a[1], a[2]); k[0] * dy + k[1] * dp } else if j < 3 && x == 2 { -CALM * a[2] * (spin - 0.7 * a[5]) / (a[7 + j] * hard) } else { 0.0 };
            if aimed(j) { self.bear[i] = (self.bear[i] + 0.1 * (self.over[i] + self.lean[i] - b.c[j].at(x).get(l))).clamp(-0.6, 0.6); }
        }
        for j in 0..JOINTS {
            let k = V3::from_array(s.kp[j].map(|x| x as f64));
            let d = V3::from_array(s.kd[j].map(|x| x as f64));
            if j < 3 { b.kp0[j].z.set(l, k.z as f32 * hard); b.kd0[j].z.set(l, d.z as f32 * hard.sqrt()); } else if arm(j) {
                let f = FIRM[(j - 5) % 4];
                b.kp0[j].set(l, f3(k * f as f64)); b.kd0[j].set(l, f3(d * (f as f64).sqrt())); b.quick[j].set(l, 1.0 / f);
            }
        }
    }

    /// A new wish, from where the body is now.
    fn wish(&mut self, at: V3, yaw: f64, speed: V3) {
        let r = &mut self.rng;
        let a = &mut self.ask;
        if self.asker == Asker::Player { a.next = self.t + r.range(0.3, 2.0); return fidget(r, &mut a.to); }
        a.next = self.t + if self.asker == Asker::Quiet { r.range(4.0, 15.0) } else { r.range(1.5, 6.0) };
        a.to.2 = if r.f() < 0.3 { r.f().sqrt() } else { 0.0 };
        let stood = a.to.0 == [0.0; 2];
        a.to.0 = [0.0; 2];
        a.to.1 = wrap(yaw + if r.f() < 0.5 { 0.15 * r.normal() } else { r.range(-PI, PI) * r.f() });
        if r.f() < 0.5 {
            let x = r.f();
            let (way, v) = if x < 0.18 { (0.1 * r.normal(), r.range(1.8, 3.6)) } else if x < 0.65 { (0.25 * r.normal(), r.range(0.3, 1.7)) } else { (r.range(-PI, PI), r.range(0.3, 0.9)) };
            let y = a.to.1 + way;
            a.to.0 = [sin(y) * v, cos(y) * v];
        } else if a.vel == [0.0; 2] && (!stood || r.f() < 0.3) {
            a.anchor = [at.x + speed.x * 0.35 + 0.05 * r.normal(), at.z + speed.z * 0.35 + 0.05 * r.normal()];
        }
    }

    /// As far as the body can go along with the wish by the next beat.
    fn ease(&mut self) {
        let d = (self.head + RING - self.delay) % RING;
        let a = &mut self.ask;
        (a.vel, a.heading, a.crouch) = track::ease(reach(self.asker == Asker::Player, self.busy != Busy::No), (a.vel, a.heading, a.crouch), a.to, self.yaw[d]);
        if a.vel != [0.0; 2] { a.anchor = track::halt(self.root[d], a.vel); }
    }

    fn before(&mut self, a: &[f32], b: &mut Batch, l: usize, g: &Shared) {
        let s = &g.shapes[self.shape];
        let f = &g.tracks[self.track].f[self.at + 2];
        self.disturb(b, l, g);
        for (i, &(j, x)) in s.act.iter().enumerate() {
            let mut w = (if g.lesson != Lesson::Follow { s.rest_c[i] } else { f.c[i] } + s.scale[i] * a[i].clamp(-4.0, 4.0)).clamp(s.lo[j][x] - 0.4, s.hi[j][x] + 0.4);
            if self.busy.takes(j) { w = (self.over[i] + self.bear[i] + self.lean[i]).clamp(s.lo[j][x] - 0.4, s.hi[j][x] + 0.4); } else if self.busy == Busy::Aiming && j < 3 { w = if x == 2 { w / (1.0 + 3.0 * self.aim[2]) } else { w } + self.over[i] + self.lean[i]; }
            w += self.jolt[i];
            self.want[i] = w;
            b.want[j].at_mut(x).set(l, w);
        }
        for (i, k) in [0, 1, 2, 0].into_iter().enumerate() { b.brace[i].set(l, track::brace(a[ACTS + k])); }
        let k = g.task;
        if self.t > self.ebb.0 && self.t < self.ebb.0 + self.ebb.1 + 0.04 {
            let x = ((self.t - self.ebb.0) / self.ebb.1).min(1.0);
            self.doomed = true;
            b.tone.set(l, (1.0 + (self.ebb.2 - 1.0) * x) as f32);
            for j in 0..JOINTS { let v = self.strength[j] + (self.ebb.3[j] - self.strength[j]) * x as f32; b.cap[j].set(l, v); if x >= 1.0 { self.strength[j] = v; } }
        }
        if self.t > self.next_push && self.push_left <= 0.0 && (k.push > 0.0 || k.fell > 0.0) {
            let r = &mut self.rng;
            let m = s.mass as f64 / 75.0;
            let dir = r.range(-PI, PI);
            let hard = r.f() < k.fell;
            self.doomed |= hard;
            let j = m * if hard { r.range(120.0, 330.0) } else { k.push * r.range(0.05, 1.0) * if r.f() < 0.3 { 0.4 } else { 1.0 } };
            let dur = if r.f() < 0.35 { r.range(0.02, 0.08) } else { r.range(0.1, 0.4) };
            self.push_left = dur;
            self.push_f = v3(sin(dir), r.range(-0.15, 0.15), cos(dir)) * (j / dur);
            self.push_seg = [3, 3, 3, 2, 0, 0, 7, 11, 5, 14, 18][(r.next() % 11) as usize];
            // Recoil in the hands, often of two quick shots.
            self.both = false;
            let mut again = false;
            if self.busy != Busy::No && !hard && r.f() < 0.6 {
                self.both = self.held[0] > 0.0 && self.busy == Busy::Aiming;
                self.push_seg = match self.busy { Busy::One(s) => [HAND_L, HAND_R][s], Busy::Arms if r.f() < 0.5 => HAND_L, _ => HAND_R };
                self.push_left = r.range(0.01, 0.03);
                let y = self.yaw[self.head] + r.range(-0.7, 0.7);
                self.push_f = v3(-sin(y), r.range(0.0, 0.4), -cos(y)) * (r.range(2.0, 12.0) / self.push_left);
                again = r.f() < 0.6;
            } else if self.busy == Busy::Aiming && matches!(self.push_seg, 7 | 11) { self.push_seg = 3; }
            if self.push_seg == 5 || self.push_seg >= 14 { self.push_f *= 0.35; }
            if self.push_seg == 7 || self.push_seg == 11 { self.push_f *= 0.7; }
            self.push_at = v3(r.range(-0.1, 0.1), r.range(-0.08, 0.08), r.range(-0.05, 0.05));
            self.next_push = self.t + dur + if again { r.range(0.05, 0.2) } else { r.range(1.5, 5.0) };
            self.since_push = 0.0;
        }
        self.pushed = V3::ZERO;
        if self.push_left > 0.0 { b.push(true); }
    }

    fn shove(&mut self, b: &mut Batch, l: usize, h: f64) {
        if self.push_left <= 0.0 { return; }
        self.push_left -= h;
        let f = if self.push_left > 0.0 { self.push_f } else { V3::ZERO };
        self.pushed += f * h;
        let (on, f) = if self.both { (&[HAND_L, HAND_R][..], f * 0.5) } else { (&[self.push_seg][..], f) };
        for &s in on {
            let r = &b.rot[s];
            let at = d3(r.x.get(l)) * self.push_at.x + d3(r.y.get(l)) * self.push_at.y + d3(r.z.get(l)) * self.push_at.z;
            b.force[s].set(l, f3(f));
            b.torque[s].set(l, f3(at.cross(f)));
        }
    }

    /// Reward and end of the step: 0 goes on, 1 fell, 2 out of time, 3 fell from something nobody stands up to, 4 fell while aiming, 5 got up.
    fn after(&mut self, a: &[f32], b: &Batch, l: usize, g: &Shared) -> (f32, u8) {
        let s = &g.shapes[self.shape];
        self.t += 0.02;
        self.since_push += 0.02;
        if g.lesson != Lesson::Obey {
            self.at += 1;
            self.waited += 0.02;
        }
        let sn = snap(b, l, s);
        self.head = (self.head + 1) % RING;
        let h = self.head;
        self.yaw[h] = track::feel(&sn, &mut self.felt[h]);
        self.root[h] = sn.o[0];
        if g.lesson != Lesson::Obey && !g.ways.is_empty() && self.off > 0.13 && self.waited > 0.13 && !self.crawls && g.tracks[self.track].f[self.at].down() { self.resume(&sn, g, 0.7); }
        if g.lesson == Lesson::Obey { return self.obeyed(a, b, l, g, &sn); }
        let f = g.tracks[self.track].f[self.at];
        let (mut p, mut yaw) = self.goal(&f);
        // The clip follows a body that was thrown off its path rather than calling it back from far away.
        let e = v3(sn.o[0].x - p.x, 0.0, sn.o[0].z - p.z);
        let far = e.length();
        let (loose, turned) = if g.lesson == Lesson::Rise { (0.0, 0.0) } else { (0.25, 0.5) };
        if far > loose { let m = e * (1.0 - loose / far); self.shift[0] += m.x; self.shift[1] += m.z; p += m; }
        let ey = wrap(self.yaw[h] - yaw);
        if ey.abs() > turned {
            let d = ey - turned * ey.signum();
            let (qx, qz) = (p.x, p.z);
            self.turn = wrap(self.turn + d);
            let q = self.goal(&f).0;
            self.shift[0] += qx - q.x;
            self.shift[1] += qz - q.z;
            yaw = wrap(yaw + d);
        }
        let e = sn.o[0] - p;
        let ey = wrap(self.yaw[h] - yaw);
        let back = rot_y(-self.yaw[h]);
        let mut ej = 0.0;
        for i in 0..ACTS { ej += ((sn.c[i] - f.c[i]) as f64).powi(2) * g.wj[i]; }
        let mut ek = 0.0;
        for (i, &k) in KEYS.iter().enumerate() { ek += (back * (sn.o[k] - sn.o[0]) - d3(f.keys[i]) * self.size).length_squared(); }
        ek /= KEYS.len() as f64;
        self.off = ek.sqrt();
        let up = back * (sn.pelvis * V3::Y);
        let eu = (up - d3(f.up)).length_squared();
        let ev = (back * sn.v - d3(f.vel) * self.size).length_squared();
        let ew = (sn.w.y - f.spin as f64).powi(2);
        let x = |a: f64| crate::math::exp(-a);
        let (rj, rk, rr, ro, rv) = (x(9.0 * ej), x(30.0 * ek), x(12.0 * (e.x * e.x + e.z * e.z) + 80.0 * e.y * e.y), x(6.0 * eu + 3.0 * ey * ey), x(2.5 * ev + 0.15 * ew));
        let n = b.sums.steps.max(1.0);
        let slip = [FOOT_L, TOES_L, FOOT_R, TOES_R].iter().map(|&i| b.sums.slip[i].get(l)).sum::<f32>() / n;
        let hit = [FOOT_L, TOES_L, FOOT_R, TOES_R].iter().map(|&i| b.sums.peak[i].get(l)).fold(0.0, f32::max);
        let (effort, power) = (b.sums.effort.get(l) / n, b.sums.power.get(l) / n);
        let (mut rate, mut jerk) = (0f32, 0f32);
        for i in 0..OUT {
            rate += (a[i] - self.last[i]).powi(2);
            jerk += (a[i] - 2.0 * self.last[i] + self.last2[i]).powi(2);
        }
        self.last2 = self.last;
        self.last.copy_from_slice(a);
        let k = g.task;
        let rew = 0.27 * rj + 0.27 * rk + 0.18 * rr + 0.13 * ro + 0.15 * rv
            - 0.35 * slip as f64 - 0.05 * (hit - 2.0).clamp(0.0, 3.0) as f64 - k.effort * (0.010 * effort + 0.010 * power) as f64 - 0.0010 * rate.min(60.0) as f64 - 0.0010 * jerk.min(80.0) as f64;
        let trunk = !f.down() && [0, 1, 2, 3, 4, 5].iter().any(|&i| sn.load[i] > 0.05);
        let drop = p.y - sn.o[0].y > 0.28 * s.leg as f64;
        let head = f.keys[0][1] as f64 * self.size + p.y - sn.o[5].y > 0.45;
        let bad = b.broken(l);
        // Still down there is always a way to go on.
        let again = !bad && (drop || head) && f.down() && !g.ways.is_empty();
        let fell = !again && (bad || trunk || drop || head);
        for (i, v) in [rew, rj, rk, rr, ro, rv, slip as f64, effort as f64, power as f64, rate as f64, jerk as f64, hit as f64, ek.sqrt(), 1.0].into_iter().enumerate() { self.sum[i] += v as f32; }
        let bin = g.tracks[self.track].bin0 + self.at / BIN;
        if fell { self.failed = Some((bin, true)); return (if bad { 0.0 } else { rew.max(0.0) as f32 }, 1); }
        if again { self.failed = Some((bin, true)); self.crawls = false; self.resume(&sn, g, f64::INFINITY); } else if self.at % BIN == 0 { self.failed = Some((bin, false)); }
        if g.lesson == Lesson::Rise {
            let use_ = g.tracks[self.track].use_[self.at];
            // Up on hands and knees the crawling starts, and goes round until it is time to get up.
            if self.crawls && use_ != Use::Crawl && f.root[1] > 0.42 { if g.tracks[self.track].use_[self.at - 1] == Use::Crawl && self.rng.f() < 0.4 { self.crawls = false; } else { self.crawl(g); } }
            let stood = sn.o[0].y > 0.9 * s.leg as f64 * HIP && f.root[1] > 0.9;
            let use_ = if again { Use::Rise } else { use_ };
            let over = stood || self.t > self.end;
            if !over && (use_ == Use::None && !self.crawls || self.at + 28 >= g.tracks[self.track].f.len()) { self.resume(&sn, g, f64::INFINITY); }
            return (rew.max(-0.5) as f32, if stood { 5 } else if over { 2 } else { 0 });
        }
        if self.at + 28 >= g.tracks[self.track].f.len() || self.rng.f() < k.hop * 0.02 { self.hop(g); }
        (rew.max(-0.5) as f32, if self.t > self.end { 2 } else { 0 })
    }

    /// As `after`, for a body doing as it is asked.
    fn obeyed(&mut self, a: &[f32], b: &Batch, l: usize, g: &Shared, sn: &Snap) -> (f32, u8) {
        let s = &g.shapes[self.shape];
        let h = self.head;
        let k = self.ask;
        let still = k.vel == [0.0; 2];
        let e = v3(k.anchor[0] - sn.o[0].x, 0.0, k.anchor[1] - sn.o[0].z);
        let want = if still { V3::ZERO } else { v3(k.vel[0], 0.0, k.vel[1]) };
        let dv = v3(sn.com_v.x, 0.0, sn.com_v.z) - want;
        let ey = wrap(k.heading - self.yaw[h]);
        let ew = sn.w.y - (2.5 * ey).clamp(-2.2, 2.2);
        let tall = HIP * (1.0 - CROUCH * k.crouch.max(track::sink(b.tone.get(l) as f64))) * s.leg as f64;
        let eh = sn.o[0].y - tall;
        let x = |a: f64| crate::math::exp(-a);
        let lean = 1.0 - (sn.chest * V3::Y).y;
        let n = b.sums.steps.max(1.0);
        let feet = [FOOT_L, TOES_L, FOOT_R, TOES_R];
        let slip = feet.iter().map(|&i| b.sums.slip[i].get(l)).sum::<f32>() / n;
        let hit = feet.iter().map(|&i| b.sums.peak[i].get(l)).fold(0.0, f32::max);
        let (effort, power) = (b.sums.effort.get(l) / n, b.sums.power.get(l) / n);
        self.toll = [slip, hit, effort, power];
        let (mut rate, mut jerk) = (0f32, 0f32);
        for i in 0..OUT { rate += (a[i] - self.last[i]).powi(2); jerk += (a[i] - 2.0 * self.last[i] + self.last2[i]).powi(2); }
        self.last2 = self.last;
        self.last.copy_from_slice(a);
        let step = if still { [FOOT_L, FOOT_R].iter().map(|&i| { let v = b.v[i].get(l); (v[0] * v[0] + v[2] * v[2]).sqrt() }).sum::<f32>() } else { 0.0 };
        let (rv, rw, rh, rt) = (x(4.0 * dv.length_squared()), x(1.5 * ew * ew), x(60.0 * eh * eh), x(6.0 * lean));
        let rew = 0.35 * rv + 0.2 * rw + 0.2 * rh + 0.25 * rt - 0.35 * slip as f64 - 0.05 * (hit - 2.0).clamp(0.0, 3.0) as f64 - g.task.effort * (0.01 * effort + 0.01 * power) as f64 - 0.001 * rate.min(60.0) as f64 - 0.05 * step as f64;
        // A wall may carry the trunk; the floor may not.
        let trunk = [0, 1, 2, 3, 4, 5].iter().any(|&i| b.sums.floor[i].get(l) / n > 0.05);
        let bad = b.broken(l);
        let mut over = bad;
        match &mut self.down {
            None => if trunk || sn.o[0].y < 0.4 * s.leg as f64 { self.down = Some(0.0); self.end = self.t + self.rng.range(2.0, 6.0); },
            Some(d) => { *d += 0.02; over |= self.t > self.end; }
        }
        if self.down.is_none() { for (i, v) in [rew, dv.length(), ey.abs(), eh.abs(), lean, step as f64, slip as f64, effort as f64, power as f64, rate as f64, jerk as f64, hit as f64, if still { e.length() } else { 0.0 }, 1.0].into_iter().enumerate() { self.sum[i] += v as f32; } }
        let bin = g.tracks[self.track].bin0 + self.at / BIN;
        if over { self.failed = Some((bin, true)); return (if bad { 0.0 } else { rew.max(0.0) as f32 }, if self.doomed { 3 } else if self.busy == Busy::Aiming { 4 } else { 1 }); }
        if self.t >= k.next {
            let was = self.ask.to.1;
            self.wish(sn.o[0], self.yaw[h], sn.v);
            // People turn to face what they aim at.
            if self.ask.to.1 != was { self.over_next = self.t; }
        }
        self.ease();
        (rew.max(-0.5) as f32, if self.t > self.end { 2 } else { 0 })
    }

    /// `cost` is slip, hit, effort and power of the step just made.
    fn state(&self, b: &Batch, l: usize, g: &Shared, act: &[f32], cost: [f32; COSTS], over: f32, o: &mut [f32]) {
        let s = &g.shapes[self.shape];
        let sn = snap(b, l, s);
        let mut n = 0;
        let mut put = |v: &[f32]| { o[n..n + v.len()].copy_from_slice(v); n += v.len(); };
        put(&f3(sn.o[0]));
        put(&[sn.pelvis.x as f32, sn.pelvis.y as f32, sn.pelvis.z as f32, sn.pelvis.w as f32]);
        put(&f3(sn.v)); put(&f3(sn.w)); put(&sn.c); put(&sn.cdot);
        let mut lag = [0f32; ACTS];
        for (i, &(j, x)) in s.act.iter().enumerate() { lag[i] = b.lag[j].at(x).get(l); }
        put(&lag);
        put(&[0, 1, 2].map(|i| b.brace_lag[i].get(l)));
        let f = &self.felt[self.head];
        put(&f[10..25]); put(&f[25 + 2 * ACTS..FELT]);
        put(&cost);
        put(&self.want);
        put(&[0, 1, 2].map(|i| track::brace(act[ACTS + i])));
        let mut p = [0f32; 21];
        let k = match self.push_seg { 0 => 0, 2 | 3 => 1, 5 => 2, 7 | HAND_L => 3, 11 | HAND_R => 4, 14 => 5, _ => 6 };
        let push = f3(self.pushed / (s.mass as f64 * 9.81 * 0.02));
        for k in if self.both { 3..5 } else { k..k + 1 } { p[k * 3..k * 3 + 3].copy_from_slice(&push.map(|x| if self.both { 0.5 * x } else { x })); }
        put(&p);
        let strength: [f32; JOINTS] = std::array::from_fn(|j| b.cap[j].get(l));
        put(&strength);
        put(&[(s.height - 1.72) * 5.0, (s.mass / (s.height * s.height) - 24.0) * 0.15, b.vigor.get(l), b.tone.get(l), self.mu, self.held[0], self.held[1], self.size as f32, s.leg]);
        put(&[self.track as f32, self.at as f32, self.turn as f32, self.shift[0] as f32, self.shift[1] as f32, self.lift as f32, over, self.shape as f32]);
        let a = &self.ask;
        put(&[a.vel[0] as f32, a.vel[1] as f32, a.heading as f32, a.crouch as f32, a.anchor[0] as f32, a.anchor[1] as f32, self.busy.code()]);
        put(&std::array::from_fn::<f32, ACTS, _>(|i| self.over[i] + self.bear[i]));
        put(&self.wall.map_or([0.0, 0.0, -1e3], |(n, d)| [n.x as f32, n.z as f32, d as f32]));
        put(&[self.down.is_some() as u8 as f32]);
        put(&self.aim);
        put(&[a.to.0[0] as f32, a.to.0[1] as f32, a.to.1 as f32, a.to.2 as f32, (self.asker == Asker::Player) as u8 as f32]);
        debug_assert_eq!(n, STATE);
    }

    fn observe(&mut self, b: &Batch, l: usize, g: &Shared, obs: &mut [f32], pri: &mut [f32]) {
        let s = &g.shapes[self.shape];
        let d = (self.head + RING - self.delay) % RING;
        let noise = 0.01 * g.task.vary as f32;
        for i in 0..FELT { obs[i] = self.felt[d][i] + noise * self.rng.normal() as f32; }
        let mut lag = [0f32; ACTS];
        for (i, &(j, x)) in s.act.iter().enumerate() { lag[i] = b.lag[j].at(x).get(l); }
        track::known(&self.want, &lag, &s.rest_c, &s.scale, &std::array::from_fn::<f32, JOINTS, _>(|j| b.cap[j].get(l)), s.height, s.mass, b.vigor.get(l), b.tone.get(l), &mut obs[FELT..SELF]);
        let (root, yaw) = (self.root[d], self.yaw[d]);
        let back = rot_y(-yaw);
        let mut n = SELF;
        if g.lesson == Lesson::Obey {
            let k = &self.ask;
            obs[n..].fill(0.0);
            let wall = self.wall.map_or([0.0, 0.0, track::NEAR], |(n, d)| [-n.x, -n.z, n.dot(root) - d]);
            track::asked(&track::Wish { vel: k.vel, heading: k.heading, crouch: k.crouch.max(track::sink(b.tone.get(l) as f64)), anchor: k.anchor, busy: self.busy.share(), wall, down: self.down.is_some(), held: self.held.map(|x| x as f64) }, root, yaw, &mut obs[n..n + ASK]);
        } else { for k in AHEAD {
            let f = &g.tracks[self.track].f[self.at + k];
            let (p, y) = self.goal(f);
            for i in 0..ACTS { obs[n + i] = (f.c[i] - s.rest_c[i]) / s.scale[i]; }
            n += ACTS;
            let e = back * (p - root);
            let u = rot_y(wrap(y - yaw)) * d3(f.up);
            for v in [e.x, e.y * 3.0, e.z, u.x * 3.0, u.y, u.z * 3.0, sin(y - yaw), cos(y - yaw)] { obs[n] = v as f32; n += 1; }
            for c in f.contact { obs[n] = c; n += 1; }
        } }
        for v in obs.iter_mut() { *v = v.clamp(-10.0, 10.0); }
        pri[..OBS].copy_from_slice(obs);
        pri[OBS..OBS + FELT].copy_from_slice(&self.felt[self.head]);
        let back = rot_y(-self.yaw[self.head]);
        let push = if self.push_left > 0.0 { back * self.push_f / (s.mass as f64 * 9.81) } else { V3::ZERO };
        let (p, y) = self.goal(&g.tracks[self.track].f[self.at]);
        let e = back * (p - self.root[self.head]);
        let ey = wrap(y - self.yaw[self.head]);
        let w = |i: usize| b.v[i].get(l).iter().map(|x| x * x).sum::<f32>().sqrt();
        let x = [push.x as f32, push.y as f32, push.z as f32, self.push_seg as f32 * 0.1, self.push_left as f32 * 4.0, self.mu, e.x as f32 * 3.0, e.y as f32 * 5.0, e.z as f32 * 3.0, sin(ey) as f32, w(16), w(20), self.since_push.min(3.0) as f32, ((self.end - self.t) * 0.1) as f32];
        for (i, v) in x.into_iter().enumerate() { pri[OBS + FELT + i] = v.clamp(-10.0, 10.0); }
    }
}

struct Shared<'a> { shapes: &'a [Shape], tracks: &'a [Track], task: Task, cum: &'a [f32], bins: &'a [(u32, u32)], wj: [f64; ACTS], leg: f64, lesson: Lesson, aims: &'a Aims, heaps: &'a [Heap], beds: &'a [(u32, u32)], ways: &'a [(u32, u32)] }

impl Gym {
    pub fn new(n: usize, threads: usize, hz: f64, seed: u64, clips: &[Clip], weight: &[f32], mats: &[crate::body::Material]) -> Self {
        assert!(n % L == 0, "bodies come in sixteens");
        let shapes = cast(400, 1.0, seed, mats);
        let mut tracks: Vec<Track> = vec![];
        let mut bins = vec![];
        for (c, &w) in clips.iter().zip(weight) {
            if w == 0.0 || c.rows.len() < 60 { continue; }
            for m in [None, Some(mirrored(c))] {
                let c = m.as_ref().unwrap_or(c);
                let bin0 = bins.len();
                for b in 0..c.rows.len().div_ceil(BIN) { bins.push((tracks.len() as u32, b as u32)); }
                let f = frames(c, &shapes[0]);
                tracks.push(Track { left: left(&f), odd: m.is_some(), name: c.name.clone(), weight: w, use_: uses(&f), f, bin0 });
            }
        }
        let ways = tracks.iter().enumerate().flat_map(|(t, tr)| (0..tr.f.len().saturating_sub(40)).filter(|&i| tr.use_[i] == Use::Rise && tr.f[i].root[1] < 0.85).map(move |i| (t as u32, i as u32)).collect::<Vec<_>>()).collect();
        let mut g = Gym {
            blocks: (0..n / L).map(|i| (Batch::new(Rates::at(hz)), (0..L).map(|l| Lane::new(seed.wrapping_mul(7919).wrapping_add((i * L + l) as u64 * 104729))).collect())).collect(),
            shapes, tracks, task: Task { push: 0.0, vary: 0.3, hurt: 0.0, load: 0.0, effort: 1.0, hop: 0.1, arms: 0.0, aim: 0.0, jolt: 0.0, fell: 0.0, fade: 0.0, wall: 0.0, fallen: 0.0, crawl: 0.0, zeal: 1.0 }, lesson: Lesson::Follow, aims: Aims::default(), threads, heaps: vec![], beds: vec![], ways, fail: vec![0.1; bins.len()], cum: vec![], bins, steps: 0,
        };
        g.weigh();
        let (shapes, tracks, task, cum, bins, ways) = (&g.shapes, &g.tracks, g.task, &g.cum, &g.bins, &g.ways);
        let sh = Shared { shapes, tracks, task, cum, bins, wj: weights(&shapes[0]), leg: shapes[0].leg as f64, lesson: Lesson::Follow, aims: &Aims::default(), heaps: &[], beds: &[], ways };
        for (b, lanes) in g.blocks.iter_mut() { for (l, e) in lanes.iter_mut().enumerate() { e.reset(b, l, &sh); e.end = e.rng.range(0.5, 14.0); } }
        g
    }

    /// Lets limp bodies drop in many ways and remembers how they lie.
    pub fn drop(&mut self, blocks: usize) {
        self.beds = self.tracks.iter().enumerate().flat_map(|(t, tr)| {
            let up = tr.f.iter().rposition(|f| f.root[1] > 0.85 && f.up[1] > 0.9).unwrap_or(0);
            (0..up.min(tr.f.len().saturating_sub(60))).step_by(3).filter(|&i| tr.f[i].root[1] < 0.35 && tr.f[i].down()).map(move |i| (t as u32, i as u32)).collect::<Vec<_>>()
        }).collect();
        let sh = Shared { shapes: &self.shapes, tracks: &self.tracks, task: Task { vary: 0.5, push: 0.0, fallen: 0.0, arms: 0.0, ..self.task }, cum: &self.cum, bins: &self.bins, wj: weights(&self.shapes[0]), leg: self.shapes[0].leg as f64, lesson: Lesson::Follow, aims: &self.aims, heaps: &[], beds: &[], ways: &self.ways };
        let sh = &sh;
        let up: Vec<(u32, u32)> = self.tracks.iter().enumerate().flat_map(|(t, tr)| (0..tr.f.len().saturating_sub(30)).step_by(5).filter(|&i| !tr.f[i].down()).map(move |i| (t as u32, i as u32)).collect::<Vec<_>>()).collect();
        let up = &up;
        let (steps, threads) = (180, self.threads);
        self.heaps = std::thread::scope(|sc| {
            let h: Vec<_> = (0..threads).map(|w| sc.spawn(move || {
                let mut out = vec![];
                for k in 0..blocks.div_ceil(threads) {
                    let mut b = Batch::new(Rates::at(1000.0));
                    let mut lanes: Vec<Lane> = (0..L).map(|l| Lane::new(((w * 1000 + k) * L + l) as u64 * 7907 + 11)).collect();
                    for (l, e) in lanes.iter_mut().enumerate() {
                        e.reset(&mut b, l, sh);
                        (e.track, e.at) = { let (t, i) = up[(e.rng.next() % up.len() as u64) as usize]; (t as usize, i as usize) };
                        let s = &sh.shapes[e.shape];
                        let (now, next) = (e.pose(sh, e.at), e.pose(sh, e.at + 1));
                        let low = now.sole(s);
                        let (mut now, mut next) = (now, next);
                        now.lift(-low); next.lift(-low);
                        b.place(l, s, &now, &next, 0.02);
                        let r = &mut e.rng;
                        let v = v3(r.normal(), 0.0, r.normal()) * 0.9;
                        for i in 0..SEGS { let q = d3(b.v[i].get(l)); b.v[i].set(l, f3(q + v * (0.3 + 0.7 * (b.x[i].y.get(l) as f64)))); }
                    }
                    for t in 0..steps {
                        for (l, e) in lanes.iter_mut().enumerate() {
                            b.tone.set(l, (0.6 - 0.02 * t as f32).max(0.04));
                            for (i, &(j, x)) in sh.shapes[e.shape].act.iter().enumerate() { b.want[j].at_mut(x).set(l, sh.shapes[e.shape].rest_c[i] * 0.3 + 0.7 * b.c[j].at(x).get(l)); }
                        }
                        b.push(false);
                        b.clear_sums();
                        for _ in 0..20 { b.step(); }
                    }
                    for (l, e) in lanes.iter().enumerate() {
                        let sn = snap(&b, l, &sh.shapes[e.shape]);
                        if b.broken(l) || sn.o[0].y > 0.45 || sn.v.length() > 0.2 { continue; }
                        out.push(Heap { y: sn.o[0].y as f32, tip: rot_y(-yaw_of(sn.pelvis)) * sn.pelvis, c: sn.c });
                    }
                }
                out
            })).collect();
            h.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        println!("{} ways to lie, {} frames to rise from", self.heaps.len(), self.beds.len());
    }

    /// Every 0.3 s of each way up: height of the hips, how upright they are, how far the belly points up and which side does.
    pub fn describe(&self) {
        for tr in self.tracks.iter().filter(|t| !t.odd) {
            println!("{} {:.1} s, weight {}", tr.name, tr.f.len() as f64 * track::BEAT, tr.weight);
            for (i, f) in tr.f.iter().enumerate().step_by(15) {
                let q = f.tip.map(|x| x as f64);
                let q = Quat::from_xyzw(q[0], q[1], q[2], q[3]);
                println!("   {:4.1} high {:.2} up {:5.2} belly {:5.2} left {:5.2} {:?} {:.1} to go, touching {:?}", i as f64 * track::BEAT, f.root[1], (q * V3::Y).y, (q * V3::Z).y, (q * V3::X).y, tr.use_[i], tr.left[i], f.contact.map(|c| (c * 9.0) as u8));
            }
        }
    }

    /// More ways to lie, from the game's own world (`examples/fallen.rs`), `times` as often as each of the others.
    pub fn fallen(&mut self, rows: &[f32], times: usize) {
        for r in rows.chunks_exact(5 + ACTS) {
            let h = Heap { y: r[0] / self.shapes[0].leg as f32, tip: Quat::from_xyzw(r[1] as f64, r[2] as f64, r[3] as f64, r[4] as f64).normalize(), c: r[5..].try_into().unwrap() };
            self.heaps.extend(std::iter::repeat_n(h, times));
        }
        println!("{} ways to lie", self.heaps.len());
    }

    /// The state of body `n` as it would be had it kept to its clip.
    pub fn ghost(&self, n: usize, state: &[f32]) -> Vec<f32> {
        let e = &self.blocks[n / L].1[n % L];
        let f = &self.tracks[e.track].f[e.at];
        let (p, yaw) = e.goal(f);
        let t = f.tip.map(|x| x as f64);
        let q = (rot_y(yaw) * Quat::from_xyzw(t[0], t[1], t[2], t[3])).normalize();
        let mut o = state.to_vec();
        o[..3].copy_from_slice(&f3(p));
        o[3..7].copy_from_slice(&[q.x as f32, q.y as f32, q.z as f32, q.w as f32]);
        o[13..13 + ACTS].copy_from_slice(&f.c);
        o
    }

    /// What each body is asked, for `Lesson::Rise`.
    pub fn asks(&self, o: &mut [f32]) {
        let sh = Shared { shapes: &self.shapes, tracks: &self.tracks, task: self.task, cum: &self.cum, bins: &self.bins, wj: weights(&self.shapes[0]), leg: self.shapes[0].leg as f64, lesson: self.lesson, aims: &self.aims, heaps: &self.heaps, beds: &self.beds, ways: &self.ways };
        for (e, o) in self.blocks.iter().flat_map(|b| &b.1).zip(o.chunks_mut(ASK)) { e.asked(&sh, o); }
    }

    /// Turns the follower's outputs, which correct the clip's pose, into ones that start from the neutral posture.
    pub fn lead(&self, a: &mut [f32]) {
        for (e, a) in self.blocks.iter().flat_map(|b| &b.1).zip(a.chunks_mut(OUT)) {
            let (s, f) = (&self.shapes[e.shape], &self.tracks[e.track].f[e.at + 2]);
            for i in 0..ACTS { a[i] = (a[i].clamp(-4.0, 4.0) + (f.c[i] - s.rest_c[i]) / s.scale[i]).clamp(-4.0, 4.0); }
        }
    }

    /// Everybody takes up this frame of the nth clip.
    pub fn cue(&mut self, n: usize, at: usize) {
        let sh = Shared { shapes: &self.shapes, tracks: &self.tracks, task: self.task, cum: &[1.0], bins: &[(n as u32, (at / BIN) as u32)], wj: weights(&self.shapes[0]), leg: self.shapes[0].leg as f64, lesson: self.lesson, aims: &self.aims, heaps: &self.heaps, beds: &self.beds, ways: &self.ways };
        for (b, lanes) in &mut self.blocks { for (l, e) in lanes.iter_mut().enumerate() { e.reset(b, l, &sh); e.end = 1e9; } }
    }

    /// Practise more where falls happen.
    fn weigh(&mut self) {
        let mut a = 0.0;
        self.cum = self.bins.iter().zip(&self.fail).map(|(&(t, i), f)| {
            let tr = &self.tracks[t as usize];
            let at = i as usize * BIN;
            // A clip with a weight below nothing only gives the moments when someone is all but up from the floor.
            let rises = || { let (x, y) = (&tr.f[at], &tr.f[(at + BIN).min(tr.f.len() - 1)]); let leg = self.shapes[0].leg; (0.62..0.88).contains(&(x.root[1] / leg)) && y.root[1] - x.root[1] > 0.002 * BIN as f32 };
            if (at + BIN + 28 < tr.f.len() || i == 0) && (tr.weight >= 0.0 || rises()) { a += tr.weight.abs() * (0.15 + f); }
            a
        }).collect();
    }

    pub fn step(&mut self, act: &[f32], obs: &mut [f32], pri: &mut [f32], rew: &mut [f32], done: &mut [u8], last: &mut [f32], info: &mut [f32], state: &mut [f32]) {
        let per = self.blocks.len().div_ceil(self.threads);
        let sh = Shared { shapes: &self.shapes, tracks: &self.tracks, task: self.task, cum: &self.cum, bins: &self.bins, wj: weights(&self.shapes[0]), leg: self.shapes[0].leg as f64, lesson: self.lesson, aims: &self.aims, heaps: &self.heaps, beds: &self.beds, ways: &self.ways };
        let sh = &sh;
        std::thread::scope(|sc| {
            let k = per * L;
            let it = self.blocks.chunks_mut(per).zip(act.chunks(k * OUT)).zip(obs.chunks_mut(k * OBS)).zip(pri.chunks_mut(k * PRI)).zip(rew.chunks_mut(k)).zip(done.chunks_mut(k)).zip(last.chunks_mut(k * PRI)).zip(info.chunks_mut(k * INFO)).zip(state.chunks_mut(k * STATE));
            for ((((((((blocks, a), o), p), r), d), la), inf), st) in it {
                sc.spawn(move || {
                    for (bi, (b, lanes)) in blocks.iter_mut().enumerate() {
                        let a = &a[bi * L * OUT..(bi + 1) * L * OUT];
                        b.push(false);
                        for (l, e) in lanes.iter_mut().enumerate() { e.before(&a[l * OUT..(l + 1) * OUT], b, l, sh); }
                        b.clear_sums();
                        let n = (b.rates.hz / 50.0).round() as usize;
                        let h = 1.0 / b.rates.hz;
                        for _ in 0..n {
                            for (l, e) in lanes.iter_mut().enumerate() { e.shove(b, l, h); }
                            b.step();
                        }
                        for (l, e) in lanes.iter_mut().enumerate() {
                            let i = bi * L + l;
                            let a = &a[l * OUT..(l + 1) * OUT];
                            let (was, clip) = (e.sum, (e.track, e.at));
                            let (rw, dn) = e.after(a, b, l, sh);
                            let hopped = dn == 0 && (e.track, e.at) != (clip.0, clip.1 + 1);
                            let hard = |s: &[usize]| s.iter().map(|&i| b.sums.peak[i].get(l)).fold(0.0, f32::max);
                            // Falls hit a hundred times harder than steps; the model is taught the logarithm.
                            let soft = f32::ln_1p;
                            let cost = if sh.lesson == Lesson::Obey { e.toll } else { [6, 11, 7, 8].map(|i| e.sum[i] - was[i]) };
                            let cost = [cost[0], cost[1], cost[2], cost[3], soft(hard(&[4, 5])), soft(hard(&[0, 1, 2, 3]))];
                            r[i] = rw;
                            d[i] = dn;
                            inf[i * INFO..(i + 1) * INFO].copy_from_slice(&e.sum);
                            let (o, p) = (&mut o[i * OBS..(i + 1) * OBS], &mut p[i * PRI..(i + 1) * PRI]);
                            if dn > 0 {
                                if dn == 2 { e.observe(b, l, sh, o, p); la[i * PRI..(i + 1) * PRI].copy_from_slice(p); }
                                e.reset(b, l, sh);
                            }
                            e.observe(b, l, sh, o, p);
                            e.state(b, l, sh, a, cost, if dn > 0 { 1.0 } else if hopped { 0.5 } else { 0.0 }, &mut st[i * STATE..(i + 1) * STATE]);
                        }
                    }
                });
            }
        });
        for (_, lanes) in &mut self.blocks { for e in lanes { if let Some((b, f)) = e.failed.take() { let x = &mut self.fail[b]; *x += (f as u32 as f32 - *x) * 0.05; } } }
        self.steps += 1;
        if self.steps % 50 == 0 { self.weigh(); }
    }

    pub fn observe(&mut self, obs: &mut [f32], pri: &mut [f32]) {
        let sh = Shared { shapes: &self.shapes, tracks: &self.tracks, task: self.task, cum: &self.cum, bins: &self.bins, wj: weights(&self.shapes[0]), leg: self.shapes[0].leg as f64, lesson: self.lesson, aims: &self.aims, heaps: &self.heaps, beds: &self.beds, ways: &self.ways };
        for (i, (b, lanes)) in self.blocks.iter_mut().enumerate() { for (l, e) in lanes.iter_mut().enumerate() {
            let i = i * L + l;
            e.observe(b, l, &sh, &mut obs[i * OBS..(i + 1) * OBS], &mut pri[i * PRI..(i + 1) * PRI]);
        } }
    }

    /// Every clip's frames end to end, and where each clip starts.
    pub fn rows(&self) -> (Vec<f32>, Vec<u32>) {
        let s = &self.shapes[0];
        let (mut out, mut at) = (vec![], vec![0u32]);
        for t in &self.tracks {
            for f in &t.f {
                let mut c = [[0f32; 3]; JOINTS];
                for (i, &(j, x)) in s.act.iter().enumerate() { c[j][x] = f.c[i]; }
                let t = f.tip.map(|x| x as f64);
                let p = Pose::of(s, d3(f.root), Quat::from_xyzw(t[0], t[1], t[2], t[3]).normalize(), &c);
                let (mut com, mut m) = (V3::ZERO, 0.0);
                for i in 0..SEGS { com += com_of(&p, s, i) * s.m[i] as f64; m += s.m[i] as f64; }
                out.extend(f.root); out.push(f.yaw); out.extend(f.up); out.extend(f.vel); out.push(f.spin); out.extend(f.c); out.extend(f.contact);
                for v in [p.q[3] * V3::Y, p.q[3] * V3::Z, p.q[5] * V3::Y, (com / m - p.o[0]) * 3.0] { out.extend(f3(v)); }
                for g in [FOOT_L, FOOT_R, HAND_L, HAND_R] { out.extend(f3((p.o[g] - p.o[0]) / s.leg as f64)); }
            }
            at.push((out.len() / ROW) as u32);
        }
        (out, at)
    }

    /// Lengths and weights of each practice body: joint offsets, centres of mass, share of the weight, corners of both soles, joint frames.
    pub fn builds(&self) -> Vec<Vec<f32>> { self.shapes.iter().map(build).collect() }

    pub fn shape(&self) -> &Shape { &self.shapes[0] }

    /// Where each joint's three coordinates sit among the active axes.
    pub fn places(&self) -> [[Option<usize>; 3]; JOINTS] { let mut p = [[None; 3]; JOINTS]; for (i, &(j, x)) in self.shapes[0].act.iter().enumerate() { p[j][x] = Some(i); } p }

    /// Neutral posture, output scale and range of each axis, which every body shares.
    pub fn axes(&self) -> [[f32; ACTS]; 5] {
        let s = &self.shapes[0];
        let of = |s: &Shape| { let mut r = [[0f32; ACTS]; 5]; for (i, &(j, x)) in s.act.iter().enumerate() { r[0][i] = s.rest_c[i]; r[1][i] = s.scale[i]; r[2][i] = s.lo[j][x]; r[3][i] = s.hi[j][x]; } r[4] = weights(s).map(|x| x as f32); r };
        let r = of(s);
        assert!(self.shapes.iter().all(|s| of(s) == r), "bodies differ in joint range");
        r
    }

    /// Name and length of each clip and its mirror image, as `rows` lays them out.
    pub fn clips(&self) -> Vec<(String, usize)> { self.tracks.iter().map(|t| (t.name.clone(), t.f.len())).collect() }

    /// Mean chance of a fall in each clip, worst first.
    pub fn worst(&self) -> Vec<(String, f32)> {
        let mut v: Vec<(String, f32)> = self.tracks.iter().map(|t| { let n = t.f.len().div_ceil(BIN); (t.name.clone(), self.fail[t.bin0..t.bin0 + n].iter().sum::<f32>() / n as f32) }).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }
}

pub const BUILD: usize = SEGS * 7 + 3 * DOTS + 4 * JOINTS;
/// Points of the skin that meet the floor or a wall first, by segment and the way they face: four corners under a
/// foot and two under its toes, the other side, then hips, back, head, elbows, hands and knees.
pub const DOTS: usize = 28;
pub const DOT: [(usize, [f32; 3]); DOTS] = {
    const L: f32 = -1.0;
    let (a, b, c, d) = ([L, 0.0, L], [1.0, 0.0, L], [L, 0.0, 1.0], [1.0, 0.0, 1.0]);
    let (fwd, back, left, right, tip, knee) = ([0.0, 0.0, 1.0], [0.0, 0.0, L], [1.0, 0.0, 0.0], [L, 0.0, 0.0], [0.0, L, 0.0], [0.0, 0.6, 1.0]);
    [(16, a), (16, b), (16, c), (16, d), (17, a), (17, b), (20, a), (20, b), (20, c), (20, d), (21, a), (21, b),
     (0, back), (0, fwd), (0, left), (0, right), (3, back), (3, fwd), (5, back), (5, fwd), (5, left), (5, right),
     (8, [0.0, 1.0, L]), (12, [0.0, 1.0, L]), (9, tip), (13, tip), (15, knee), (19, knee)]
};

pub fn build(s: &Shape) -> Vec<f32> {
    let mut o: Vec<f32> = s.off.iter().chain(&s.com).flatten().copied().collect();
    o.extend(s.m.iter().map(|m| m / s.mass));
    for (i, &(g, way)) in DOT.iter().enumerate() {
        // Hull points are about the centre of mass; these are wanted from the joint.
        let p: Vec<[f32; 3]> = s.hull[g].iter().map(|h| [0, 1, 2].map(|k| h[k] + s.com[g][k])).collect();
        let low = if i < 12 { p.iter().map(|q| q[1]).fold(f32::INFINITY, f32::min) + 0.012 } else { f32::INFINITY };
        let far = |q: &[f32; 3]| q[0] * way[0] + q[1] * way[1] + q[2] * way[2] * if i < 12 { 1.5 } else { 1.0 };
        o.extend(p.iter().filter(|q| q[1] < low).max_by(|a, b| far(a).total_cmp(&far(b))).unwrap());
    }
    for f in s.f { let n = f.iter().map(|x| x * x).sum::<f32>().sqrt(); o.extend(f.map(|x| x / n)); }
    assert_eq!(o.len(), BUILD);
    o
}

/// Pelvis height over leg length when standing, and the share of it a full crouch takes away.
pub const HIP: f64 = 0.99;
pub const CROUCH: f64 = 0.38;

pub fn arm(j: usize) -> bool { (6..14).contains(&(j + 1)) }
/// Those of the left or the right one.
pub fn one(j: usize, side: usize) -> bool { (5 + 4 * side..9 + 4 * side).contains(&j) }
/// Joints that aiming takes over: both arms, neck and head.
pub fn aimed(j: usize) -> bool { (4..14).contains(&(j + 1)) }

/// A flinch: the trunk folds and perhaps one leg gives.
pub fn jolt(r: &mut Rng, s: &Shape) -> [f32; ACTS] {
    let mut o = [0f32; ACTS];
    let (fold, side, leg, k) = (r.range(-0.2, 0.7), r.range(-0.3, 0.3), (r.next() % 3) as usize, r.f());
    for (i, &(j, x)) in s.act.iter().enumerate() {
        o[i] = match (j + 1, x) { (1..=3, 0) => fold / 3.0, (1..=3, 1) => side / 3.0, (14, 0) if leg == 0 => 0.5 * k, (15, 0) if leg == 0 => 0.95 * k, (18, 0) if leg == 1 => 0.5 * k, (19, 0) if leg == 1 => 0.95 * k, _ => 0.0 } as f32;
    }
    o
}

/// Share of each coordinate in the pose error: big joints count most.
fn weights(s: &Shape) -> [f64; ACTS] {
    let mut w = [0.0; ACTS];
    for (i, &(j, _)) in s.act.iter().enumerate() {
        w[i] = match NAMES[j + 1].trim_end_matches("_l").trim_end_matches("_r") { "thigh" | "shank" => 1.0, "abdomen" | "thorax" | "chest" => 0.8, "uarm" | "farm" => 0.5, "neck" | "head" => 0.5, "foot" => 0.7, "clav" => 0.4, _ => 0.2 };
    }
    let t: f64 = w.iter().sum();
    w.map(|x| x / t * 4.0)
}
