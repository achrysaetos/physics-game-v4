//! Many small worlds, one person each, for training the balance controller. Native only.
use crate::body::*;
use crate::math::*;
use crate::person::sense::{heading, obs_len};
use crate::person::{self, *};
use crate::world::*;
use std::sync::Arc;

pub const AMP_FRAME: usize = 47;
pub const AMP_POINTS: usize = 15;
const EXTRA: usize = 17;
pub const INFO: usize = 14;

/// What a training run is asking for. Python sets it as a flat f32 array.
#[derive(Clone, Copy, Debug)]
pub struct Task {
    pub push: f64,
    pub speed: f64,
    pub turn: f64,
    pub crouch: f64,
    /// Share of episodes with weakened joints, and how weak.
    pub hurt: f64,
    pub vary: f64,
    /// 1 ends the episode on a fall, 0 lets it play out.
    pub end_on_fall: f64,
    pub load: f64,
    pub still: f64,
    pub effort: f64,
    pub fall_care: f64,
}

struct Env {
    w: World,
    rng: Rng,
    t: f64,
    end: f64,
    next_cmd: f64,
    next_push: f64,
    push_left: f64,
    push_f: V3,
    push_seg: usize,
    push_at: V3,
    last: Vec<f32>,
    last2: Vec<f32>,
    amp: [[f32; AMP_FRAME]; 3],
    pts: [V3; AMP_POINTS],
    mu: f64,
    down: f64,
    fallen: bool,
    steps: u32,
    airborne: [bool; 2],
    air_t: [f64; 2],
    sum: [f32; INFO],
    since_push: f64,
}

pub struct Gym {
    envs: Vec<Env>,
    mats: Vec<Material>,
    pub task: Task,
    threads: usize,
    hz: f64,
    pub acts: usize,
}

pub fn amp_points(p: &Person, w: &World) -> [V3; AMP_POINTS] {
    let j = |s: usize| w.origin(p.seg[s]);
    [j(14), j(18), j(15), j(19), j(16), j(20), j(17), j(21), j(7), j(11), j(8), j(12), j(9), j(13), j(5)]
}

/// Size-free description of a pose in motion: bone directions in the heading frame, hip height, velocity.
pub fn amp_frame(q: &[V3; AMP_POINTS], prev: &[V3; AMP_POINTS], leg: f64, dt: f64, floor: f64) -> [f32; AMP_FRAME] {
    let yaw = |p: &[V3; AMP_POINTS]| { let f = (p[0] - p[1]).cross(V3::Y); atan2(f.x, f.z) };
    let a = yaw(q);
    let r = rot_y(-a);
    let mid = |p: &[V3; AMP_POINTS], i: usize| (p[i] + p[i + 1]) * 0.5;
    let (h, s) = (mid(q, 0), mid(q, 8));
    let mut o = [0f32; AMP_FRAME];
    let mut n = 0;
    let mut put = |v: V3| { for x in [v.x, v.y, v.z] { o[n] = x as f32; n += 1; } };
    for (i, k) in [(0, 2), (1, 3), (2, 4), (3, 5), (4, 6), (5, 7), (8, 10), (9, 11), (10, 12), (11, 13)] { put(r * (q[k] - q[i]).normalize_or_zero()); }
    put(r * (s - h).normalize_or_zero());
    put(r * (q[14] - s).normalize_or_zero());
    put(r * (q[0] - q[1]).normalize_or_zero());
    put(r * (q[8] - q[9]).normalize_or_zero());
    let v = r * (h - mid(prev, 0)) / dt / leg;
    let mut d = a - yaw(prev);
    if d > PI { d -= 2.0 * PI } else if d < -PI { d += 2.0 * PI }
    o[42] = (((h.y - floor) / leg - 1.0) * 5.0) as f32;
    o[43] = (v.x * 0.7) as f32;
    o[44] = (v.y * 0.7) as f32;
    o[45] = (v.z * 0.7) as f32;
    o[46] = (d / dt * 0.5) as f32;
    o
}

/// The people of the game, plus two plain ones, which training then varies in length, girth and mass.
fn cast() -> &'static Vec<PersonDef> {
    static CAST: std::sync::OnceLock<Vec<PersonDef>> = std::sync::OnceLock::new();
    CAST.get_or_init(|| {
        let mut v = vec![PersonDef::standard("m", true, 1.80, 82.0), PersonDef::standard("f", false, 1.65, 62.0)];
        for i in 1..=5 { if let Ok(b) = std::fs::read(format!("{}/../spec/people/p0{i}.json", env!("CARGO_MANIFEST_DIR"))) { v.extend(serde_json::from_slice::<PersonDef>(&b).ok()); } }
        v
    })
}

impl Env {
    fn new(seed: u64) -> Self {
        Env {
            w: World::new(vec![Material { id: "x".into(), density: 1.0, mu: 1.0, rest: 0.0, hz: 100.0, ends: None }]), rng: Rng::new(seed), t: 0.0, end: 0.0, next_cmd: 0.0, next_push: 0.0,
            push_left: 0.0, push_f: V3::ZERO, push_seg: 3, push_at: V3::ZERO, last: vec![], last2: vec![], amp: [[0.0; AMP_FRAME]; 3], pts: [V3::ZERO; AMP_POINTS],
            mu: 1.0, down: 0.0, fallen: false, steps: 0, airborne: [false; 2], air_t: [0.0; 2], sum: [0.0; INFO], since_push: 9.0,
        }
    }

    fn reset(&mut self, mats: &[Material], hz: f64, k: &Task) {
        let r = &mut self.rng;
        let mut w = World::new(mats.to_vec());
        w.rates = Rates::at(hz);
        w.rates.collide = (hz / 250.0).round().max(1.0) as u64;
        w.rates.muscles = (hz / 500.0).round().max(1.0) as u64;
        w.rates.passes = 2;
        w.record_events = false;
        let c = w.mat("concrete");
        self.mu = 0.72 * r.range(1.0 - 0.45 * k.vary, 1.0 + 0.2 * k.vary);
        Arc::make_mut(&mut w.mats)[c as usize].mu = self.mu;
        w.add_static_box(v3(30.0, 0.1, 30.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        let cast = cast();
        let base = &cast[(r.f() * cast.len() as f64) as usize % cast.len()];
        let len = 1.0 + k.vary * r.range(-0.09, 0.07);
        let bmi = r.range(1.0 - 0.18 * k.vary, 1.0 + 0.28 * k.vary);
        let mass = base.mass * len * len * bmi;
        let def = base.scaled(len, bmi.sqrt(), mass);
        let yaw = r.range(-PI, PI);
        person::spawn(&mut w, Arc::new(def), V3::ZERO, yaw);
        let mut b = w.people.pop().unwrap();
        b.external = true;
        b.vigor = 1.0 + k.vary * r.range(-0.3, 0.25);
        b.delay = if r.f() < 0.6 { 3 } else if r.f() < 0.5 { 2 } else { 4 };
        if r.f() < k.hurt {
            for _ in 0..1 + (r.next() % 2) { let j = (r.next() % JOINTS as u64) as usize; let s = r.range(0.0, 0.8); b.weaken(j, s); }
        }
        if r.f() < k.load {
            // Something heavy held in one or both hands.
            for h in [HAND_L, HAND_R] {
                if r.f() < 0.7 {
                    let i = b.seg[h] as usize;
                    let extra = r.range(0.3, 4.0);
                    w.bodies[i].m += extra;
                    w.kin[i].im = 1.0 / w.bodies[i].m;
                }
            }
        }
        let n = b.act.len();
        for i in 0..n {
            let (j, a) = b.act[i];
            b.rest_c[i] += b.scale[i] * 0.08 * r.normal();
            b.muscles[j].want[a] = b.rest_c[i];
        }
        let keep = b.rest_c.clone();
        b.pose(&mut w, V3::ZERO, yaw);
        b.rest_c = keep;
        let (rest, _) = nominal(&b.act);
        b.rest_c = rest;
        let v0 = v3(r.normal(), 0.0, r.normal()) * 0.12;
        for &s in &b.seg { w.kin[s as usize].v = v0; }
        self.last = vec![0.0; n + 3];
        self.last2 = vec![0.0; n + 3];
        b.balance.rng = Rng::new(r.next());
        b.sense(&w);
        b.think(&w);
        self.pts = amp_points(&b, &w);
        let f = amp_frame(&self.pts, &self.pts, b.leg, 0.02, 0.0);
        self.amp = [f; 3];
        w.people.push(b);
        self.w = w;
        self.t = 0.0;
        self.end = self.rng.range(8.0, 14.0);
        self.next_cmd = 0.0;
        self.next_push = self.rng.range(0.8, 3.0);
        self.push_left = 0.0;
        self.down = 0.0;
        self.fallen = false;
        self.steps = 0;
        self.sum = [0.0; INFO];
        self.since_push = 9.0;
        self.airborne = [false; 2];
        self.air_t = [0.0; 2];
        self.command(k);
    }

    fn command(&mut self, k: &Task) {
        let r = &mut self.rng;
        let (c, v) = self.w.people[0].com(&self.w);
        let anchor = [c.x + 0.25 * v.x, c.z + 0.25 * v.z];
        let p = &mut self.w.people[0];
        let yaw = yaw_of(self.w.kin[p.seg[0] as usize].q);
        let c = r.f();
        let still = k.still;
        if c < still {
            p.cmd.vel = [0.0; 2];
            if r.f() < 0.4 { p.cmd.heading = yaw + k.turn * r.range(-1.6, 1.6); }
        } else {
            let a = if r.f() < 0.6 { r.range(-0.5, 0.5) } else { r.range(-PI, PI) };
            let back = 1.0 - 0.45 * (1.0 - cos(a)) * 0.5;
            let s = k.speed * r.range(0.25, 1.0) * back;
            p.cmd.heading = yaw + k.turn * r.range(-1.3, 1.3);
            let g = p.cmd.heading + a;
            p.cmd.vel = [s * sin(g), s * cos(g)];
        }
        p.cmd.crouch = if r.f() < 0.25 { k.crouch * r.f() } else { 0.0 };
        p.cmd.anchor = anchor;
        self.next_cmd = self.t + r.range(2.0, 6.0);
    }

    fn step(&mut self, a: &[f32], k: &Task, hz: f64) -> (f32, bool, bool) {
        self.w.people[0].act_on(a);
        let n = (hz / 50.0).round() as usize;
        if self.t > self.next_cmd { self.command(k); }
        if self.t > self.next_push && self.push_left <= 0.0 && k.push > 0.0 {
            let r = &mut self.rng;
            let m = self.w.people[0].def.mass / 75.0;
            let dir = r.range(-PI, PI);
            let j = k.push * m * r.range(0.1, 1.0) * if r.f() < 0.3 { 0.4 } else { 1.0 };
            let dur = if r.f() < 0.35 { r.range(0.02, 0.08) } else { r.range(0.1, 0.45) };
            self.push_left = dur;
            self.push_f = v3(sin(dir), r.range(-0.15, 0.15), cos(dir)) * (j / dur);
            self.push_seg = [3, 3, 3, 2, 0, 0, 7, 11, 5, 14, 18][(r.next() % 11) as usize];
            if self.push_seg == 5 || self.push_seg >= 14 { self.push_f *= 0.35; }
            if self.push_seg == 7 || self.push_seg == 11 { self.push_f *= 0.7; }
            self.push_at = v3(r.range(-0.1, 0.1), r.range(-0.08, 0.08), r.range(-0.05, 0.05));
            self.next_push = self.t + dur + r.range(1.5, 5.0);
            self.since_push = 0.0;
        }
        let first = self.w.people[0].seg[0];
        let mut effort = 0.0;
        let mut power = 0.0;
        let mut slip = 0.0;
        let mut hit: f64 = 0.0;
        let mut care = 0.0;
        let feet = [FOOT_L, TOES_L, FOOT_R, TOES_R].map(|s| first + s as u32);
        for i in 0..n {
            if self.push_left > 0.0 {
                let b = (first + self.push_seg as u32) as usize;
                let at = self.w.kin[b].rot * self.push_at;
                self.w.kin[b].f = self.push_f;
                self.w.kin[b].t = at.cross(self.push_f);
                self.push_left -= self.w.rates.h;
                if self.push_left <= 0.0 { self.w.kin[b].f = V3::ZERO; self.w.kin[b].t = V3::ZERO; }
            }
            self.w.step();
            if i % 5 == 2 {
                let pr = &self.w.people[0];
                for (jj, m) in pr.muscles.iter().enumerate() {
                    let j = &self.w.joints[pr.joint[jj] as usize];
                    for x in 0..3 {
                        let lim = if j.tau[x] > 0.0 { m.tpos[x] } else { m.tneg[x] };
                        if lim > 0.0 { effort += (j.tau[x] / lim).powi(2); }
                        power += (j.tau[x] * j.cdot[x]).max(0.0);
                    }
                }
            }
            for &q in &self.w.active {
                let q = &self.w.pairs[q as usize];
                if !q.touching { continue; }
                let b = if q.a >= first { q.a } else { q.b };
                let f = q.load() / self.w.rates.h / self.w.people[0].weight;
                if q.a == 0 && feet.contains(&b) {
                    let kb = &self.w.kin[b as usize];
                    let v = kb.v + kb.w.cross(q.cb_r);
                    let v = v3(v.x, 0.0, v.z).length();
                    if f > 0.05 { slip += v.min(2.0) * f.min(1.5) + 0.3 * kb.w.y.abs().min(4.0) * 0.1 * f.min(1.5); }
                    hit = hit.max(f);
                } else if q.a == 0 || q.b == 0 {
                    let s = (b - first) as usize;
                    let w = match s { HEAD => 6.0, 4 => 3.0, 0..=3 => 1.0, _ => 0.15 };
                    care += w * (f - if s == HEAD { 0.1 } else { 0.8 }).max(0.0);
                }
            }
        }
        effort /= (n / 5) as f64;
        power /= (n / 5) as f64 * self.w.people[0].weight;
        slip /= n as f64;
        care /= n as f64;
        self.t += 0.02;
        self.steps += 1;
        self.since_push += 0.02;

        let mut p = self.w.people.pop().unwrap();
        p.sense(&self.w);
        p.think(&self.w);
        let w = &self.w;
        let f = heading(&p, w);
        let pts = amp_points(&p, w);
        self.amp[0] = self.amp[1];
        self.amp[1] = self.amp[2];
        self.amp[2] = amp_frame(&pts, &self.pts, p.leg, 0.02, 0.0);
        self.pts = pts;

        let (com, vel) = p.com(w);
        let h = f.o.y / p.leg;
        let up = |s: usize| (w.kin[p.seg[s] as usize].q * V3::Y).y;
        let moving = p.cmd.vel[0].abs() + p.cmd.vel[1].abs() > 0.05;
        let ev = v3(vel.x - p.cmd.vel[0], 0.0, vel.z - p.cmd.vel[1]).length();
        let speed = v3(p.cmd.vel[0], 0.0, p.cmd.vel[1]).length();
        let eh = { let e = p.cmd.heading - f.yaw; 1.0 - cos(e) };
        let want_h = 0.985 - 0.36 * p.cmd.crouch;
        let r_vel = exp(-(ev / (0.18 + 0.25 * speed)).powi(2));
        let r_head = exp(-eh * 5.0);
        let r_h = exp(-((h - want_h) / 0.07).powi(2));
        let r_up = exp(-6.0 * (1.0 - up(CHEST)).max(0.0) * (1.0 - 0.6 * p.cmd.crouch)) * 0.5 + exp(-8.0 * (1.0 - up(HEAD)).max(0.0)) * 0.5;
        let r_pos = if moving { 1.0 } else { exp(-(v3(com.x - p.cmd.anchor[0], 0.0, com.z - p.cmd.anchor[1]).length() / 0.35).powi(2)) };
        let mut rate = 0.0;
        let mut jerk = 0.0;
        for i in 0..a.len() {
            rate += ((a[i] - self.last[i]) as f64).powi(2);
            jerk += ((a[i] - 2.0 * self.last[i] + self.last2[i]) as f64).powi(2);
        }
        let mut feet_r = 0.0;
        let loads = [p.load[FOOT_L] + p.load[TOES_L], p.load[FOOT_R] + p.load[TOES_R]];
        for i in 0..2 {
            let off = loads[i] < 0.02;
            if off { self.air_t[i] += 0.02; }
            if self.airborne[i] && !off {
                if moving || self.since_push < 1.5 { feet_r += (self.air_t[i] - 0.2).clamp(-0.2, 0.3) } else { feet_r -= 0.25 }
                self.air_t[i] = 0.0;
            }
            self.airborne[i] = off;
        }
        let quiet = if !moving && self.since_push > 1.5 { (loads[0] - loads[1]).abs().min(1.0) } else { 0.0 };
        let over = p.act.iter().map(|&(j, x)| { let j = &w.joints[p.joint[j] as usize]; ((j.c[x] - j.hi[x] + 0.1).max(0.0) + (j.lo[x] + 0.1 - j.c[x]).max(0.0)).min(0.4) }).sum::<f64>();

        let trunk = [0, 1, 2, 3, 4, 5].iter().any(|&s| p.load[s] > 0.03);
        let fell = trunk || h < 0.48;
        if fell { self.fallen = true; }
        let mut rew;
        if !self.fallen {
            rew = 0.25 + 1.0 * r_vel + 0.35 * r_head + 0.35 * r_h + 0.3 * r_up + 0.3 * r_pos + 1.0 * feet_r
                - 0.9 * slip - 0.25 * (hit - 1.7).max(0.0).min(3.0) - k.effort * (0.035 * effort + 0.02 * power)
                - 0.006 * rate.min(40.0) - 0.004 * jerk.min(60.0) - 0.4 * over - 0.15 * quiet;
        } else {
            // On the way down or on the floor: land softly, spare the head, then lie quietly.
            self.down += 0.02;
            let still = p.seg.iter().map(|&s| w.kin[s as usize].v.length().min(2.0)).sum::<f64>() / SEGS as f64;
            rew = k.fall_care * (-0.35 * care.min(6.0)) - 0.004 * rate.min(40.0) - 0.02 * effort - if self.down > 1.0 { 0.3 * still } else { 0.0 } - 0.4 * over
                + 0.25 * r_up * (h / want_h).min(1.0);
        }
        if fell && k.end_on_fall > 0.5 { rew = -2.0; }
        let bad = !h.is_finite() || !rew.is_finite();
        let done = bad || (self.fallen && (k.end_on_fall > 0.5 || self.down > 2.5));
        let cut = self.t > self.end;
        self.last2 = std::mem::take(&mut self.last);
        self.last = a.to_vec();
        for (i, x) in [rew, r_vel, r_head, r_h, r_up, r_pos, slip, effort, power, rate, hit, feet_r, if self.fallen { 1.0 } else { 0.0 }, 1.0].into_iter().enumerate() { self.sum[i] += x as f32; }
        self.w.people.push(p);
        (if bad { -2.0 } else { rew as f32 }, done, cut && !done)
    }

    fn observe(&mut self, obs: &mut [f32], pri: &mut [f32], amp: &mut [f32], k: &Task) {
        let p = &self.w.people[0];
        let o = p.observation(&self.w);
        let d = p.history[0].len();
        for (i, x) in o.iter().enumerate() {
            let noise = if i < d { 0.012 * k.vary * self.rng.normal() } else { 0.0 };
            obs[i] = (x + noise as f32).clamp(-10.0, 10.0);
        }
        let n = o.len();
        pri[..n].copy_from_slice(&o);
        pri[n..n + d].copy_from_slice(p.history.last().unwrap());
        let f = heading(p, &self.w);
        let (c, v) = p.com(&self.w);
        let push = if self.push_left > 0.0 { f.q * self.push_f / p.weight } else { V3::ZERO };
        let vb = f.q * v;
        let cb = f.q * (c - f.o);
        let foot = |s: usize| { let q = f.q * w_vel(&self.w, p, s); [q.x, q.y, q.z] };
        let (fl, fr) = (foot(FOOT_L), foot(FOOT_R));
        let e = [push.x, push.y, push.z, vb.x, vb.y, vb.z, cb.x, cb.y, cb.z, self.mu, self.push_left, fl[0], fl[1], fl[2], fr[0], fr[1], fr[2]];
        for (i, x) in e.iter().enumerate() { pri[n + d + i] = (*x as f32).clamp(-10.0, 10.0); }
        amp[..AMP_FRAME].copy_from_slice(&self.amp[0]);
        amp[AMP_FRAME..].copy_from_slice(&self.amp[2]);
    }
}

fn w_vel(w: &World, p: &Person, s: usize) -> V3 { w.point_vel(p.seg[s], w.origin(p.seg[s])) }

impl Gym {
    pub fn new(n: usize, threads: usize, hz: f64, seed: u64, mats: Vec<Material>) -> Self {
        let mut g = Gym {
            envs: (0..n).map(|i| Env::new(seed.wrapping_mul(7919).wrapping_add(i as u64 * 104729))).collect(), mats, threads, hz, acts: 0,
            task: Task { push: 0.0, speed: 0.0, turn: 0.0, crouch: 0.0, hurt: 0.0, vary: 0.0, end_on_fall: 1.0, load: 0.0, still: 1.0, effort: 1.0, fall_care: 1.0 },
        };
        for e in g.envs.iter_mut() { e.reset(&g.mats, hz, &g.task); e.end = e.rng.range(0.5, 14.0); }
        g.acts = g.envs[0].w.people[0].act.len();
        g
    }

    pub fn dims(&self) -> [usize; 5] {
        let o = obs_len(self.acts);
        let d = self.envs[0].w.people[0].history[0].len();
        [o, o + d + EXTRA, self.acts + 3, 2 * AMP_FRAME, INFO]
    }

    /// `done`: 0 running, 1 failed, 2 ran out of time. `amp` is the transition that just happened, before any reset.
    pub fn step(&mut self, act: &[f32], obs: &mut [f32], pri: &mut [f32], rew: &mut [f32], done: &mut [u8], amp: &mut [f32], last_pri: &mut [f32], info: &mut [f32]) {
        let [no, np, na, nm, ni] = self.dims();
        let n = self.envs.len();
        let per = n.div_ceil(self.threads);
        let (task, hz, mats) = (self.task, self.hz, &self.mats);
        std::thread::scope(|s| {
            let mut a = act.chunks(per * na);
            let mut o = obs.chunks_mut(per * no);
            let mut p = pri.chunks_mut(per * np);
            let mut r = rew.chunks_mut(per);
            let mut d = done.chunks_mut(per);
            let mut m = amp.chunks_mut(per * nm);
            let mut l = last_pri.chunks_mut(per * np);
            let mut f = info.chunks_mut(per * ni);
            for envs in self.envs.chunks_mut(per) {
                let (a, o, p, r, d, m, l, f) = (a.next().unwrap(), o.next().unwrap(), p.next().unwrap(), r.next().unwrap(), d.next().unwrap(), m.next().unwrap(), l.next().unwrap(), f.next().unwrap());
                s.spawn(move || {
                    for (i, e) in envs.iter_mut().enumerate() {
                        let (rw, dn, cut) = e.step(&a[i * na..(i + 1) * na], &task, hz);
                        r[i] = rw;
                        d[i] = if dn { 1 } else if cut { 2 } else { 0 };
                        let (o, p, m) = (&mut o[i * no..(i + 1) * no], &mut p[i * np..(i + 1) * np], &mut m[i * nm..(i + 1) * nm]);
                        e.observe(o, p, m, &task);
                        f[i * ni..(i + 1) * ni].copy_from_slice(&e.sum);
                        if dn || cut {
                            l[i * np..(i + 1) * np].copy_from_slice(p);
                            let keep: Vec<f32> = m.to_vec();
                            e.reset(mats, hz, &task);
                            e.observe(o, p, m, &task);
                            m.copy_from_slice(&keep);
                        }
                    }
                });
            }
        });
    }

    pub fn observe_all(&mut self, obs: &mut [f32], pri: &mut [f32]) {
        let [no, np, _, nm, _] = self.dims();
        let mut m = vec![0f32; nm];
        let t = self.task;
        for (i, e) in self.envs.iter_mut().enumerate() { e.observe(&mut obs[i * no..(i + 1) * no], &mut pri[i * np..(i + 1) * np], &mut m, &t); }
    }
}

/// Index and sign that turn a vector into its left-right mirror image.
pub fn mirrors(act: &[(usize, usize)]) -> (Vec<(usize, f32)>, Vec<(usize, f32)>, Vec<(usize, f32)>) {
    let twin = |s: usize| match s { 6..=9 => s + 4, 10..=13 => s - 4, 14..=17 => s + 4, 18..=21 => s - 4, _ => s };
    let find = |j: usize, k: usize| act.iter().position(|&x| x == (j, k)).unwrap();
    let mut am: Vec<(usize, f32)> = act.iter().map(|&(j, k)| {
        let s = j + 1;
        if twin(s) == s { (find(j, k), if k == 0 { 1.0 } else { -1.0 }) } else { (find(twin(s) - 1, k), 1.0) }
    }).collect();
    let n = act.len();
    let acts_only = am.clone();
    for i in 0..3 { am.push((n + i, 1.0)); }
    let mut o: Vec<(usize, f32)> = vec![];
    let vec = |o: &mut Vec<(usize, f32)>, src: usize, spin: bool| {
        for i in 0..3 { o.push((src + i, if (i == 0) != spin { -1.0 } else { 1.0 })); }
    };
    o.push((0, 1.0));
    vec(&mut o, 1, false);
    vec(&mut o, 4, false);
    vec(&mut o, 7, true);
    vec(&mut o, 10, false);
    vec(&mut o, 13, false);
    let mut at = 16;
    for _ in 0..2 { for &(i, s) in &acts_only { o.push((at + i, s)); } at += n; }
    for i in [2, 3, 0, 1, 5, 4, 7, 6] { o.push((at + i, 1.0)); }
    at += 8;
    for i in [2, 3, 0, 1, 5, 4] { vec(&mut o, at + 3 * i, false); }
    at += 18;
    for (i, s) in [(0, -1.0), (1, 1.0), (2, -1.0), (3, 1.0), (4, 1.0), (5, -1.0), (6, 1.0)] { o.push((at + i, s)); }
    at += 7;
    for j in 0..JOINTS { o.push((at + twin(j + 1) - 1, 1.0)); }
    at += JOINTS;
    for i in 0..4 { o.push((at + i, 1.0)); }
    at += 4;
    for (i, s) in [(1, 1.0), (0, 1.0), (3, 1.0), (2, 1.0), (4, 1.0), (5, -1.0), (6, 1.0), (7, -1.0), (8, 1.0), (9, 1.0)] { o.push((at + i, s)); }
    at += 10;
    for &(i, s) in &acts_only { o.push((at + i, s)); }
    let mut m: Vec<(usize, f32)> = vec![];
    for f in 0..2 {
        let b = f * AMP_FRAME;
        for i in [1, 0, 3, 2, 5, 4, 7, 6, 9, 8] { vec(&mut m, b + 3 * i, false); }
        vec(&mut m, b + 30, false);
        vec(&mut m, b + 33, false);
        // Left-minus-right lines keep their x and flip the rest.
        for c in [36, 39] { for i in 0..3 { m.push((b + c + i, if i == 0 { 1.0 } else { -1.0 })); } }
        for (i, s) in [(42, 1.0), (43, -1.0), (44, 1.0), (45, 1.0), (46, -1.0)] { m.push((b + i, s)); }
    }
    (o, am, m)
}

mod abi {
    use super::*;
    use std::slice::{from_raw_parts as rd, from_raw_parts_mut as wr};

    #[no_mangle]
    pub extern "C" fn gym_new(n: usize, threads: usize, hz: f64, seed: u64, mats: *const u8, len: usize) -> *mut Gym {
        let m = serde_json::from_slice(unsafe { rd(mats, len) }).expect("materials.json");
        Box::into_raw(Box::new(Gym::new(n, threads, hz, seed, m)))
    }
    #[no_mangle]
    pub unsafe extern "C" fn gym_dims(g: *mut Gym, out: *mut usize) { wr(out, 5).copy_from_slice(&(*g).dims()); }
    #[no_mangle]
    pub unsafe extern "C" fn gym_task(g: *mut Gym, t: *const f32) {
        let t = rd(t, 11);
        let f = |i: usize| t[i] as f64;
        (*g).task = Task { push: f(0), speed: f(1), turn: f(2), crouch: f(3), hurt: f(4), vary: f(5), end_on_fall: f(6), load: f(7), still: f(8), effort: f(9), fall_care: f(10) };
    }
    #[no_mangle]
    pub unsafe extern "C" fn gym_observe(g: *mut Gym, obs: *mut f32, pri: *mut f32) {
        let g = &mut *g;
        let [no, np, ..] = g.dims();
        let n = g.envs.len();
        g.observe_all(wr(obs, n * no), wr(pri, n * np));
    }
    #[no_mangle]
    pub unsafe extern "C" fn gym_step(g: *mut Gym, act: *const f32, obs: *mut f32, pri: *mut f32, rew: *mut f32, done: *mut u8, amp: *mut f32, last: *mut f32, info: *mut f32) {
        let g = &mut *g;
        let [no, np, na, nm, ni] = g.dims();
        let n = g.envs.len();
        g.step(rd(act, n * na), wr(obs, n * no), wr(pri, n * np), wr(rew, n), wr(done, n), wr(amp, n * nm), wr(last, n * np), wr(info, n * ni));
    }
    /// Motion-capture joint positions (frames × 15 × 3) to discriminator frames.
    #[no_mangle]
    pub unsafe extern "C" fn amp_from_points(p: *const f64, frames: usize, leg: f64, out: *mut f32) {
        let p = rd(p, frames * AMP_POINTS * 3);
        let out = wr(out, frames * AMP_FRAME);
        let get = |f: usize| { let mut q = [V3::ZERO; AMP_POINTS]; for i in 0..AMP_POINTS { let b = (f * AMP_POINTS + i) * 3; q[i] = v3(p[b], p[b + 1], p[b + 2]); } q };
        for f in 0..frames { out[f * AMP_FRAME..(f + 1) * AMP_FRAME].copy_from_slice(&amp_frame(&get(f), &get(f.max(1) - 1), leg, 0.02, 0.0)); }
    }
    /// Fills index and sign arrays for observation, action and discriminator mirroring.
    #[no_mangle]
    pub unsafe extern "C" fn gym_mirrors(g: *mut Gym, oi: *mut i64, os: *mut f32, ai: *mut i64, asg: *mut f32, mi: *mut i64, ms: *mut f32) {
        let g = &*g;
        let (o, a, m) = mirrors(&g.envs[0].w.people[0].act);
        for (v, i, s) in [(o, oi, os), (a, ai, asg), (m, mi, ms)] {
            for (k, (x, y)) in v.iter().enumerate() { *i.add(k) = *x as i64; *s.add(k) = *y; }
        }
    }
}
