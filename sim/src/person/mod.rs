//! One simulated adult: 22 rigid segments held together and moved only by joint torques.
pub mod aim;
pub mod anatomy;
pub mod balance;
pub mod def;
pub mod handle;
pub mod escape;
pub mod instinct;
pub mod stagger;
pub mod mind;
pub mod hands;
pub mod harm;
pub mod limb;
pub mod pickup;
/// Floats in a face of the views.
pub const FACE: usize = 11;
pub mod mien;
pub mod plight;

pub mod policy;
pub mod reflex;
pub mod sense;
pub mod shooter;
pub mod steady;
pub mod stoop;
pub mod track;

use crate::body::*;
use crate::joint::*;
use crate::math::*;
use crate::world::*;
pub use anatomy::{flesh_give, self_collides};
pub use def::*;
use parry3d_f64::shape::SharedShape;
use balance::flat;
use policy::Policy;
use sense::*;
use std::sync::Arc;

pub const JOINTS: usize = SEGS - 1;
/// Latency of the spinal stretch reflex.
const REFLEX_S: f64 = 0.035;

/// Muscles acting across one joint.
#[derive(Clone, Debug)]
pub struct Muscle {
    pub kp: V3,
    pub kd: V3,
    pub tneg: V3,
    pub tpos: V3,
    pub vmax: f64,
    pub dry: f64,
    /// Where the nervous system wants the joint, and the same after activation lag.
    pub want: V3,
    pub lag: V3,
    /// Extra voluntary target that replaces the policy's for this joint (aiming, reaching, guarding), with weight.
    pub over: V3,
    pub over_w: V3,
    /// Added to the target whoever set it.
    pub bias: V3,
    /// The same from a flinch.
    pub jolt: V3,
    /// Torque ordered outright, for loads and movements that are known in advance, and the same after activation lag.
    pub push: V3,
    push_lag: V3,
    /// Stiffening by pulling with both sides at once, 1 at ordinary tone.
    pub stiff: V3,
    /// Stretch reflex relative to ordinary.
    pub quick: f64,
    /// Share of strength left: 1 healthy, 0 destroyed. Kept per direction so a cut extensor still flexes.
    pub cap_neg: V3,
    pub cap_pos: V3,
    pub tired_neg: V3,
    pub tired_pos: V3,
}

#[derive(Clone, Debug)]
pub struct Command {
    /// Wanted ground velocity in world x, z.
    pub vel: [f64; 2],
    pub heading: f64,
    /// 0 standing tall, 1 a deep crouch.
    pub crouch: f64,
    /// Ground point to stay over when `vel` is zero.
    pub anchor: [f64; 2],
    /// Thrown rather than walking: the feet go where the weight has gone, however badly.
    pub thrown: bool,
}

impl Muscle {
    /// Skip the activation lag: the muscle has been doing this for a while.
    pub fn settle(&mut self) {
        self.lag = self.want + (self.over - self.want) * self.over_w + self.bias;
        self.push_lag = self.push;
    }
}

/// Either of the two learned controllers, by the mark at the start of its weights file.
#[derive(Clone, PartialEq)]
pub enum Brain { Policy(Arc<Policy>), Skills(Arc<track::Skills>) }

impl Brain {
    pub fn read(b: &[u8]) -> Option<Self> { track::Skills::read(b).map(|s| Brain::Skills(Arc::new(s))).or_else(|| Policy::read(b).map(|p| Brain::Policy(Arc::new(p)))) }
}

#[derive(Clone)]
pub struct Person {
    pub def: Arc<PersonDef>,
    pub id: u32,
    pub seg: [u32; SEGS],
    pub joint: [u32; JOINTS],
    pub muscles: Vec<Muscle>,
    pub act: Vec<(usize, usize)>,
    pub rest_c: Vec<f64>,
    pub scale: Vec<f64>,
    pub cmd: Command,
    /// 1 awake, 0 unconscious or dead: every active torque is multiplied by it.
    pub tone: f64,
    /// Share of their strength that the legs, left and right, put into holding the body up.
    pub stand: [f64; 2],
    pub mien: mien::Mien,
    /// Middle of each palm from the wrist, and the way it faces, in rest pose.
    palms: [(V3, V3); 2],
    /// The least that hips and ankles still do when the knees give, to push the back against a wall.
    pub push: f64,
    /// Global multiplier on strength (fitness, blood loss).
    pub vigor: f64,
    /// How much harder than usual they go at it, as people do to get off the floor.
    pub strain: f64,
    /// Co-contraction of left leg, trunk, arms and right leg.
    pub brace: [f64; 4],
    brace_lag: [f64; 4],
    pub weight: f64,
    pub leg: f64,
    /// Centre of each sole from its ankle, and half its usable breadth and length, measured on the hulls.
    pub sole: [V3; 2],
    pub tread: V3,
    /// Control delay in 50 Hz steps before activation lag.
    pub delay: usize,
    pub history: Vec<Vec<f32>>,
    pub load: [f64; SEGS],
    load_acc: [f64; SEGS],
    load_n: u32,
    pub action: Vec<f32>,
    pub policy: Option<Arc<Policy>>,
    pub life: Option<Box<track::Life>>,
    /// Walls seen last in eight directions, as planes, and which to look for next.
    walls: Vec<Option<(V3, f64)>>,
    wall_turn: usize,
    pub balance: balance::Balance,
    pub mind: mind::Mind,
    pub drives: mind::Drives,
    build: Option<Arc<mind::Build>>,
    pub reflex_gain: f64,
    past: Vec<[V3; JOINTS]>,
    past_i: usize,
    pub external: bool,
    pub shooter: Option<Box<shooter::Shooter>>,
    pub harm: harm::Harm,
    pub instinct: Option<Box<instinct::Instinct>>,
    /// The player's own shooter only.
    pub steady: Option<steady::Steady>,
    /// Clothes and flesh, when their cage was handed in.
    pub soft: Option<Box<crate::soft::Soft>>,
}

pub fn spawn(w: &mut World, def: Arc<PersonDef>, pos: V3, yaw: f64) -> usize {
    let id = w.people.len() as u32;
    let r = rot_y(yaw);
    let (skin, cloth, sole) = (w.mat("skin"), w.mat("cloth"), w.mat("sole"));
    let mut seg = [0u32; SEGS];
    for s in 0..SEGS {
        let j = def.joint(s);
        let pts: Vec<V3> = def.hulls[NAMES[s]].iter().map(|p| arr(*p) - j).collect();
        let hull = SharedShape::convex_hull(&pts).expect("segment hull");
        let mp = anatomy::segment_mass(&def, s, &hull);
        let b = w.add_body(mp.m, mp.com, mp.i, pos + r * j, r, Tag::Segment { person: id, seg: s as u8 });
        let mat = match s { FOOT_L | FOOT_R | TOES_L | TOES_R => sole, HEAD | HAND_L | HAND_R => skin, _ => cloth };
        let c = w.add_collider(b, hull, Pose::IDENTITY, mat, L_BODY, u32::MAX);
        w.colliders[c as usize].firm = match s { HEAD => 3.0, HAND_L | HAND_R => 1.8, 7 | 8 | 11 | 12 | 15 | 19 => 1.5, _ => 1.0 };
        w.bodies[b as usize].can_sleep = false;
        seg[s] = b;
    }
    let size = def.mass * def.height / (82.0 * 1.80);
    let sex = |s: usize| if def.sex == "m" { 1.0 } else if s >= 14 { 0.88 } else { 0.74 };
    let mut joint = [0u32; JOINTS];
    let mut muscles = vec![];
    let mut act = vec![];
    for s in 1..SEGS {
        let p = PARENT[s];
        let sp = anatomy::spec(s);
        let f = anatomy::frame(&def, s);
        let at = def.joint(s);
        let la = at - def.joint(p) - w.bodies[seg[p] as usize].com;
        let lb = -w.bodies[seg[s] as usize].com;
        let mut j = Joint::new(seg[p], seg[s], la, lb, f, f);
        j.lo = arr(sp.lo);
        j.hi = arr(sp.hi);
        j.soft = 0.14;
        j.k_soft = arr(sp.ks) * size;
        j.damp = arr(sp.d) * size;
        joint[s - 1] = w.joints.len() as u32;
        w.joints.push(j);
        let q = size * sex(s);
        muscles.push(Muscle {
            kp: arr(sp.kp) * size, kd: arr(sp.kd) * size, tneg: arr(sp.tneg) * q, tpos: arr(sp.tpos) * q, vmax: sp.vmax, dry: sp.dry * size,
            want: V3::ZERO, lag: V3::ZERO, over: V3::ZERO, over_w: V3::ZERO, bias: V3::ZERO, jolt: V3::ZERO, push: V3::ZERO, push_lag: V3::ZERO, stiff: V3::ONE, quick: 1.0,
            cap_neg: V3::ONE, cap_pos: V3::ONE, tired_neg: V3::ZERO, tired_pos: V3::ZERO,
        });
        for k in 0..3 { if sp.act[k] { act.push((s - 1, k)); } }
    }
    let (rest_c, scale) = nominal(&act);
    let leg = def.joint(14).y;
    let sole_of = |f: usize| {
        let (mut lo, mut hi) = (V3::splat(1e9), V3::splat(-1e9));
        for s in [f, f + 1] { for p in &def.hulls[NAMES[s]] { let p = arr(*p); lo = lo.min(p); hi = hi.max(p); } }
        ((lo + hi) * 0.5 - def.joint(f), (hi - lo) * 0.5)
    };
    let (l, r) = (sole_of(FOOT_L), sole_of(FOOT_R));
    let sole = [flat(l.0), flat(r.0)];
    let tread = v3(l.1.x * 0.62, 0.0, l.1.z * 0.66);
    let palms = [0, 1].map(|i| { let s = def.hand(i); (s.fingers[2][0] * 0.65 + s.palm * 0.012, s.palm) });
    let mut p = Person {
        harm: harm::Harm::new(&def, id), sole, tread, id, seg, joint, muscles, rest_c, scale, act, weight: def.mass * G, leg, def,
        cmd: Command { vel: [0.0; 2], heading: yaw, crouch: 0.0, anchor: [pos.x, pos.z], thrown: false },
        tone: 1.0, stand: [1.0; 2], mien: mien::Mien::new(id), palms, push: 0.0, vigor: 1.0, strain: 1.0, brace: [1.0; 4], brace_lag: [1.0; 4], delay: 3, history: vec![], load: [0.0; SEGS], load_acc: [0.0; SEGS], load_n: 0,
        action: vec![], policy: None, life: None, walls: vec![], wall_turn: 0, balance: Default::default(), mind: mind::Mind::new(mind::DELAY), drives: Default::default(), build: None, reflex_gain: 0.03, past: vec![[V3::ZERO; JOINTS]; ((REFLEX_S / (w.rates.h * w.rates.muscles as f64)).round() as usize).max(1)], past_i: 0, external: false, shooter: None, instinct: None, steady: None, soft: None,
    };
    p.instinct = Some(Box::new(instinct::Instinct::new(&p, w)));
    p.build = Some(Arc::new(p.build(w)));
    p.action = vec![0.0; p.act.len() + 3];
    p.pose(w, pos, yaw);
    w.sleep_now_dirty();
    w.people.push(p);
    id as usize
}

/// Upright relaxed posture and how far one unit of policy output moves each coordinate.
pub fn nominal(act: &[(usize, usize)]) -> (Vec<f64>, Vec<f64>) {
    let d = PI / 180.0;
    let mut c = vec![];
    let mut s = vec![];
    for &(j, k) in act {
        let n = NAMES[j + 1].trim_end_matches("_l").trim_end_matches("_r");
        let (a, b) = match (n, k) {
            ("abdomen", _) | ("thorax", _) | ("chest", _) => (0.0, 0.25),
            ("neck", _) | ("head", _) => (0.0, 0.3),
            ("clav", _) => (0.0, 0.2),
            ("uarm", 0) => (4.0 * d, 0.9),
            ("uarm", 1) => (-34.0 * d, 0.7),
            ("uarm", _) => (-8.0 * d, 0.5),
            ("farm", 0) => (16.0 * d, 0.8),
            ("farm", _) => (0.0, 0.5),
            ("hand", 0) => (6.0 * d, 0.3),
            ("hand", _) => (0.0, 0.2),
            ("thigh", 0) => (5.0 * d, 0.5),
            ("thigh", 1) => (1.0 * d, 0.3),
            ("thigh", _) => (4.0 * d, 0.3),
            ("shank", 0) => (8.0 * d, 0.6),
            ("foot", 0) => (3.0 * d, 0.4),
            ("foot", _) => (0.0, 0.25),
            ("toes", _) => (0.0, 0.3),
            _ => (0.0, 0.3),
        };
        c.push(a);
        s.push(b);
    }
    (c, s)
}

impl Person {
    /// Put the body at rest in its relaxed posture with the soles on the floor.
    pub fn pose(&mut self, w: &mut World, pos: V3, yaw: f64) {
        for (i, &(j, k)) in self.act.iter().enumerate() {
            let c = self.rest_c[i];
            self.muscles[j].want[k] = c;
            self.muscles[j].lag[k] = c;
        }
        let lag: Vec<V3> = self.muscles.iter().map(|m| m.lag).collect();
        let r = rot_y(yaw);
        self.place(w, pos + r * self.def.joint(0), r, |j| lag[j]);
        let low = self.lowest(w);
        for &b in &self.seg { w.kin[b as usize].x.y += pos.y - low; }
        self.history.clear();
        self.mind = mind::Mind::new(mind::DELAY);
        for (i, &(j, k)) in self.act.iter().enumerate() { self.mind.last[i] = ((self.muscles[j].lag[k] - self.rest_c[i]) / self.scale[i]) as f32; }
        self.balance.rng = Rng::new(self.id as u64 * 7919 + 17);
        self.balance.reset();
        self.balance.floor = pos.y;
        for p in self.past.iter_mut() { *p = [V3::ZERO; JOINTS]; }
    }

    /// Put every segment where the given pelvis origin, pelvis rotation and joint coordinates say, at rest.
    pub fn place(&mut self, w: &mut World, at: V3, rot: Q, c: impl Fn(usize) -> V3) {
        let mut o = [at; SEGS];
        let mut q = [rot; SEGS];
        for s in 0..SEGS {
            if s > 0 {
                let p = PARENT[s];
                let f = w.joints[self.joint[s - 1] as usize].fa;
                q[s] = (q[p] * f * from_swing_twist(c(s - 1)) * f.conjugate()).normalize();
                o[s] = o[p] + q[p] * (self.def.joint(s) - self.def.joint(p));
            }
            let b = self.seg[s] as usize;
            let com = w.bodies[b].com;
            let k = &mut w.kin[b];
            k.q = q[s];
            k.rot = M3::from_quat(q[s]);
            k.x = o[s] + q[s] * com;
            k.v = V3::ZERO;
            k.w = V3::ZERO;
        }
        for &j in &self.joint { w.joints[j as usize].clear_impulses(); }
    }

    /// Height of the lowest point of the feet.
    fn lowest(&self, w: &World) -> f64 {
        [FOOT_L, TOES_L, FOOT_R, TOES_R].iter().flat_map(|&s| self.def.hulls[NAMES[s]].iter().map(move |h| (s, h)))
            .map(|(s, h)| (w.origin(self.seg[s]) + w.kin[self.seg[s] as usize].q * (arr(*h) - self.def.joint(s))).y).fold(f64::INFINITY, f64::min)
    }

    /// Bends of each finger's joints, thumb to little, left hand then right.
    pub fn fingers(&self) -> [[hands::Bend; 5]; 2] {
        let own = self.instinct.as_ref().map_or([hands::LAX; 2], |d| d.bends());
        self.shooter.as_ref().map_or(own, |s| { let (busy, b) = (s.busy(), s.bends()); [0, 1].map(|i| if busy[i] { b[i] } else { own[i] }) })
    }

    /// Lids, jaw, grimace, gaze yaw, gaze pitch, pallor, brows drawn together, brows up, squint, nose up, mouth corners back.
    pub fn face(&self, tick: u64, h: f64) -> [f64; FACE] {
        let [lids, jaw, grimace, knit, raise, squint, snarl, stretch] = self.mien.at(tick, h);
        let (yaw, pitch) = self.shooter.as_ref().map(|s| s.gaze()).unwrap_or_else(|| { let (g, d) = (self.instinct.as_ref().map_or((0.0, 0.0), |d| d.gaze()), self.mien.dart()); (g.0 + d.0, g.1 + d.1) });
        [lids, jaw, grimace, yaw, pitch, self.harm.pallor(), knit, raise, squint, snarl, stretch]
    }

    pub fn joint_pos(&self, w: &World, s: usize) -> V3 { w.origin(self.seg[s]) }

    pub fn brain(&self) -> Option<Brain> { self.life.as_ref().map(|l| Brain::Skills(l.net.clone())).or_else(|| self.policy.clone().map(Brain::Policy)) }

    pub fn set_brain(&mut self, b: Option<Brain>) {
        (self.life, self.policy) = (None, None);
        match b { Some(Brain::Skills(s)) => self.life = Some(Box::new(track::Life::new(s))), Some(Brain::Policy(p)) => self.policy = Some(p), None => {} }
    }

    pub fn com(&self, w: &World) -> (V3, V3) {
        let (mut c, mut v, mut m) = (V3::ZERO, V3::ZERO, 0.0);
        for &b in &self.seg {
            let mb = w.bodies[b as usize].m;
            c += w.kin[b as usize].x * mb;
            v += w.kin[b as usize].v * mb;
            m += mb;
        }
        (c / m, v / m)
    }

    pub fn update(&mut self, w: &mut World) {
        let h = w.rates.h;
        let ms = w.rates.muscles;
        if w.tick % w.rates.collide == 0 { self.feel(w); }
        let brain = ((0.02 / h).round() as u64).max(1);
        let mut life = self.life.take();
        if life.as_mut().is_some_and(|l| !l.rests(self)) {
            let l = life.as_mut().unwrap();
            // No order reaches the muscles of someone who is out.
            if self.tone > 0.0 && (w.tick + self.id as u64 * 7 % 10 * (brain / 10)) % brain == 0 {
                let n = self.load_n.max(1) as f64;
                for s in 0..SEGS { self.load[s] = self.load_acc[s] / n / self.weight; self.load_acc[s] = 0.0; }
                self.load_n = 0;
                self.balance.floor = self.balance.feel_floor(self, w);
                self.drives.wall = self.wall(w);
                l.beat(self, w);
            }
        } else if self.policy.as_ref().is_some_and(|p| p.inputs() == mind::OBS) { self.live(w); } else if !self.external && (w.tick + (self.id as u64 * 7 % 10) * (brain / 10)) % brain == 0 {
            self.sense(w);
            self.think(w);
            if let Some(p) = self.policy.clone() {
                let o = self.observation(w);
                let mut a = std::mem::take(&mut self.action);
                p.eval(&o, &mut a);
                self.act_on(&a);
                self.action = a;
            } else if self.balance.on { self.act_on(&vec![0.0; self.act.len() + 3]); }
        }
        self.life = life;
        if let Some(mut d) = self.instinct.take() {
            d.update(self, w);
            self.instinct = Some(d);
        }
        if let Some(mut s) = self.shooter.take() {
            s.update(self, w);
            self.shooter = Some(s);
        }
        self.suffer(w);
        if w.tick % ms == 0 {
            self.activate(w, h * ms as f64);
            if let Some(mut s) = self.steady.take() {
                s.hold(self, w, self.life.as_ref().map_or(self.cmd.vel, |l| l.going()), h * ms as f64);
                self.steady = Some(s);
            }
        }
    }

    /// The learned controller: feel at 60 Hz, decide at 30.
    fn live(&mut self, w: &mut World) {
        let sense = ((1.0 / mind::SENSE_HZ / w.rates.h).round() as u64).max(1);
        let think = sense * (mind::SENSE_HZ / mind::THINK_HZ).round() as u64;
        let t = w.tick + self.id as u64 * 7 % 10 * (think / 10);
        if t % sense != 0 && !self.mind.frames.is_empty() { return; }
        let build = self.build.clone().expect("built at spawn");
        let n = self.load_n.max(1) as f64;
        for s in 0..SEGS { self.load[s] = self.load_acc[s] / n / self.weight; self.load_acc[s] = 0.0; }
        self.load_n = 0;
        // Arms that aim or reload answer to someone else, and their grip is not a touch the balance should feel.
        for (i, from) in [5, 9].into_iter().enumerate() {
            let taken = (from..from + 4).any(|j| self.muscles[j].over_w.max_element() > 0.5);
            self.drives.arm_taken[i] = taken as u8 as f64;
            if taken { self.load[from + 4] = 0.0; }
        }
        self.balance.floor = self.balance.feel_floor(self, w);
        let snap = self.snap(w);
        self.mind.feel(mind::frame(&build, &snap));
        if t % think != 0 { return; }
        self.drives.vel = self.cmd.vel;
        self.drives.heading = self.cmd.heading;
        self.drives.crouch = if (snap.o[0].y - snap.floor) / self.leg < mind::DOWN { 2.0 } else { self.cmd.crouch };
        self.drives.wall = self.wall(w);
        let mut o = [0f32; mind::OBS];
        self.mind.observe(&build, &snap, &self.drives, &|j| (self.muscles[j].cap_neg + self.muscles[j].cap_pos).element_sum() / 6.0, self.vigor, self.tone, &|j, k| self.muscles[j].lag[k], &mut o);
        for x in o.iter_mut() { *x = x.clamp(-10.0, 10.0); }
        let mut a = std::mem::take(&mut self.action);
        if let Some(p) = &self.policy { p.eval(&o, &mut a); }
        for (i, x) in a.iter().enumerate() { self.mind.last[i] = x.clamp(-3.0, 3.0); }
        for (i, &(j, k)) in build.act.iter().enumerate() {
            let m = &mut self.muscles[j];
            m.want[k] = mind::target(&build, &a, i);
            if m.over_w[k] > 0.5 { self.mind.last[i] = (((m.over[k] - build.rest_c[i]) / build.scale[i]) as f32).clamp(-3.0, 3.0); }
        }
        for (i, g) in [(0, 0), (1, 3), (2, 1), (3, 2)] { self.brace[g] = mind::brace(&a, i); }
        self.action = a;
    }

    /// Direction to the nearest wall within reach and the room left between it and the pelvis. The eyes go round:
    /// two of eight directions at a time, and what was seen before stays where it was.
    fn wall(&mut self, w: &mut World) -> [f64; 3] {
        let from = w.origin(self.seg[0]) + v3(0.0, 0.1, 0.0);
        let first = self.wall_turn;
        self.wall_turn = (first + 1) % 4;
        for i in if self.walls.is_empty() { self.walls = vec![None; 8]; vec![0, 1, 2, 3, 4, 5, 6, 7] } else { vec![first, first + 4] } {
            let a = i as f64 * PI / 4.0;
            let d = v3(sin(a), 0.0, cos(a));
            self.walls[i] = w.ray(from, d, 1.7, |w, c| w.colliders[c as usize].body != 0).and_then(|hit| {
                let n = v3(hit.normal.x, 0.0, hit.normal.z);
                (n.length() >= 0.9).then(|| { let n = n.normalize(); (n, n.dot(from + d * hit.t)) })
            });
        }
        let mut best = [0.0, 0.0, 1.2];
        for (n, at) in self.walls.iter().flatten() {
            let gap = n.dot(from) - at;
            if gap > 0.0 && gap < best[2] { best = [-n.x, -n.z, gap]; }
        }
        best
    }

    pub fn build(&self, w: &World) -> mind::Build {
        mind::Build { m: self.seg.map(|b| w.bodies[b as usize].m), mass: self.def.mass, leg: self.leg, height: self.def.height, act: self.act.clone(), rest_c: self.rest_c.clone(), scale: self.scale.clone() }
    }

    pub fn snap(&self, w: &World) -> mind::Snap {
        let k = |s: usize| &w.kin[self.seg[s] as usize];
        let j = |i: usize| &w.joints[self.joint[i] as usize];
        mind::Snap { o: std::array::from_fn(|s| w.origin(self.seg[s])), com: std::array::from_fn(|s| k(s).x), q: std::array::from_fn(|s| k(s).q), v: std::array::from_fn(|s| k(s).v), w: std::array::from_fn(|s| k(s).w),
            c: std::array::from_fn(|i| j(i).c), cdot: std::array::from_fn(|i| j(i).cdot), load: self.load, floor: self.balance.floor }
    }

    /// Ground and object loads on each segment, averaged between control steps.
    fn feel(&mut self, w: &World) {
        let first = self.seg[0];
        let last = first + SEGS as u32;
        for &i in &w.active {
            let p = &w.pairs[i as usize];
            let ain = p.a >= first && p.a < last;
            let bin = p.b >= first && p.b < last;
            if ain == bin { continue; }
            let s = if ain { p.a - first } else { p.b - first };
            self.load_acc[s as usize] += p.load() / w.rates.h;
        }
        self.load_n += 1;
    }

    /// Newtons pressing on a segment from outside the body, this step.
    pub fn load_now(&self, w: &World, s: usize) -> f64 {
        let b = self.seg[s];
        let mine = self.seg[0]..self.seg[0] + SEGS as u32;
        w.active.iter().map(|&i| &w.pairs[i as usize]).filter(|p| (p.a == b && !mine.contains(&p.b)) || (p.b == b && !mine.contains(&p.a))).map(|p| p.load()).sum::<f64>() / w.rates.h
    }

    pub fn sense(&mut self, w: &World) {
        let n = self.load_n.max(1) as f64;
        for s in 0..SEGS { self.load[s] = self.load_acc[s] / n / self.weight; self.load_acc[s] = 0.0; }
        self.load_n = 0;
        let o = body_senses(self, w);
        if self.history.is_empty() { self.history = vec![o; self.delay + 1]; return; }
        self.history.remove(0);
        self.history.push(o);
        while self.history.len() < self.delay + 1 { let f = self.history[0].clone(); self.history.insert(0, f); }
        while self.history.len() > self.delay + 1 { self.history.remove(0); }
    }

    pub fn observation(&self, w: &World) -> Vec<f32> {
        let mut o = self.history[0].clone();
        inner_senses(self, w, &mut o);
        o
    }

    /// Advance the balance planner by one control step.
    pub fn think(&mut self, w: &World) {
        if !self.balance.on { return; }
        let mut b = std::mem::take(&mut self.balance);
        b.update(self, w);
        self.balance = b;
    }

    pub fn act_on(&mut self, a: &[f32]) {
        for (i, &(j, k)) in self.act.iter().enumerate() {
            let x = (a[i] as f64).clamp(-3.0, 3.0);
            let base = self.balance.want.get(i).copied().unwrap_or(self.rest_c[i]);
            self.muscles[j].want[k] = base + self.scale[i] * x;
        }
        let n = self.act.len();
        for i in 0..3 { self.brace[i] = ((1.0 + 0.5 * a[n + i] as f64) * if i == 0 { self.balance.firm } else { 1.0 }).clamp(0.35, 1.8); }
        self.brace[3] = self.brace[0];
    }

    fn activate(&mut self, w: &mut World, dt: f64) {
        let k_lag = dt / 0.040;
        for i in 0..4 { self.brace_lag[i] += (self.brace[i] - self.brace_lag[i]) * k_lag; }
        let old = self.past[self.past_i];
        let mut now = [V3::ZERO; JOINTS];
        for i in 0..JOINTS {
            let j = &mut w.joints[self.joint[i] as usize];
            let m = &mut self.muscles[i];
            now[i] = j.cdot;
            let want = m.want + (m.over - m.want) * m.over_w + m.bias + m.jolt;
            m.push_lag += (m.push - m.push_lag) * k_lag;
            m.lag += (want - m.lag) * k_lag;
            let s = i + 1;
            let b = if s >= 18 { self.brace_lag[3] } else if s >= 14 { self.brace_lag[0] } else if s <= 5 { self.brace_lag[1] } else { self.brace_lag[2] };
            let live = self.tone * self.vigor * self.strain;
            let reflex = (old[i] * self.reflex_gain * m.quick * self.tone).clamp(V3::splat(-0.2), V3::splat(0.2));
            j.target = m.lag - reflex;
            for k in 0..3 {
                let v = j.cdot[k] / m.vmax;
                // Force falls as the muscle shortens faster and rises when it is stretched.
                let hill = |v: f64| if v > 0.0 { ((1.0 - v) / (1.0 + 1.3 * v)).max(0.0) } else { 1.0 + 0.3 * (-v * 6.0).min(1.0) };
                let (cn, cp) = (m.cap_neg[k] * (1.0 - 0.6 * m.tired_neg[k]), m.cap_pos[k] * (1.0 - 0.6 * m.tired_pos[k]));
                j.tpos[k] = (m.tpos[k] * live * cp * hill(v)).max(m.dry);
                j.tneg[k] = (m.tneg[k] * live * cn * hill(-v)).max(m.dry);
                let share = 0.5 * (cn + cp);
                // Dry rubbing alone holds a joint that no muscle pulls at. One that still pulls has its own damping,
                // and with its force as the limit this much more would turn a weak leg into a slow one.
                let rubs = (1.0 - live * (m.tpos[k] * cp).max(m.tneg[k] * cn) / (8.0 * m.dry).max(1e-6)).max(0.0);
                let b = b * m.stiff[k];
                j.kp[k] = m.kp[k] * b * self.tone * share;
                if j.kp[k] > 0.0 { j.target[k] += m.push_lag[k] * self.tone * share / j.kp[k]; }
                j.kd[k] = m.kd[k] * b.sqrt() * self.tone * share + m.dry * 400.0 * rubs;
                let t = j.tau[k];
                let use_n = (-t).max(0.0) / m.tneg[k].max(1e-3);
                let use_p = t.max(0.0) / m.tpos[k].max(1e-3);
                m.tired_neg[k] = (m.tired_neg[k] + dt * (use_n * use_n / 40.0 - m.tired_neg[k] / 90.0)).clamp(0.0, 1.0);
                m.tired_pos[k] = (m.tired_pos[k] + dt * (use_p * use_p / 40.0 - m.tired_pos[k] / 90.0)).clamp(0.0, 1.0);
            }
        }
        self.past[self.past_i] = now;
        self.past_i = (self.past_i + 1) % self.past.len();
    }

    /// Set every muscle's strength share at joint `j` (index of the child segment minus one).
    pub fn weaken(&mut self, j: usize, share: f64) {
        self.muscles[j].cap_neg = V3::splat(share);
        self.muscles[j].cap_pos = V3::splat(share);
    }

    /// Unconscious or dead bodies may come to rest and sleep.
    pub fn set_tone(&mut self, w: &mut World, tone: f64) {
        self.tone = tone;
        for &b in &self.seg { w.bodies[b as usize].can_sleep = tone <= 0.0; w.wake(b); }
    }
}
