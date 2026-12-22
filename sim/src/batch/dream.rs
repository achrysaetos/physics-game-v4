//! Practice inside a learned model of the body. The real simulator teaches the model what one control step does; the model
//! then gives exact slopes from muscle commands to where the body ends up, which trial and error in the simulator cannot.
use super::follow::{aimed, arm, one, fidget, jolt, Aims, Gym, Lesson, AIM, CALM, LEAD, COSTS, CROUCH, DOTS, HIP, OBS, reach, ROW, STATE};
use super::{JOINTS, SEGS};
use super::nn::*;
use super::simd::*;
use super::tape::*;
use crate::math::{rot_y, v3, yaw_of, Rng, Q as Quat};
use crate::person::{track::{self, ease, halt, sink, Way, ACTS, ASK, FELT, NEAR, OUT, SELF}, NAMES};
use std::ops::Range;

const A: usize = ACTS;
const DT: f32 = 0.02;
const AHEAD: [usize; 5] = [1, 3, 6, 12, 25];
const DELAY: usize = 3;
pub const ROOM: usize = 26;

const fn after(r: Range<usize>, n: usize) -> Range<usize> { r.end..r.end + n }
// The gym's state vector.
const P: Range<usize> = 0..3;
const QT: Range<usize> = after(P, 4);
const VEL: Range<usize> = after(QT, 3);
const W: Range<usize> = after(VEL, 3);
const C: Range<usize> = after(W, A);
const CD: Range<usize> = after(C, A);
const LAG: Range<usize> = after(CD, A);
const BL: Range<usize> = after(LAG, 3);
const GEO: Range<usize> = after(BL, 15);
const LOAD: Range<usize> = after(GEO, 9);
const ENDS: Range<usize> = after(LOAD, 12);
const COST: Range<usize> = after(ENDS, COSTS);
const WANT: Range<usize> = after(COST, A);
const BR: Range<usize> = after(WANT, 3);
const PUSH: Range<usize> = after(BR, 21);
/// Strength of each joint, build, then friction and weight held.
const STILL: Range<usize> = after(PUSH, 28);
const SIZE: usize = STILL.end;
const LEG: usize = SIZE + 1;
const CLIP: usize = LEG + 1;
const OVER: usize = CLIP + 6;
const KIND: usize = OVER + 1;
/// Wanted velocity, heading, crouch and spot, whether the arms are busy, and where they are then held.
const WISH: usize = KIND + 1;
const BUSY: usize = WISH + 6;
const HELD: usize = BUSY + 1;
const WALL: usize = HELD + A;
const DOWN: usize = WALL + 3;
const AIMS: usize = DOWN + 1;
/// What the wish is on its way to, and whether a player asks.
const TO: usize = AIMS + AIM;
// A clip row.
const F_P: usize = 0;
const F_YAW: usize = 3;
const F_UP: usize = 4;
const F_V: usize = 7;
const F_SPIN: usize = 10;
const F_C: usize = 11;
const F_CON: usize = F_C + A;
const F_GEO: usize = F_CON + 4;
const F_ENDS: usize = F_GEO + 12;

pub const IN: usize = FELT + 3 * A + 6 + 28 + 21 + 7 * DOTS + 3 + DOTS + 2;
/// Changes of speed, small corrections of place, then load on the limbs and what the step cost.
pub const OUTS: usize = 12 + 2 * A + 9 + COSTS;

/// The last few seconds of every body.
pub struct Past { x: Vec<f32>, start: Vec<usize>, pub t: usize, pub n: usize, pub i: usize,
    /// When and who went down with nobody pushing and nothing wrong with them.
    trips: std::collections::VecDeque<(usize, usize)>, pub tripped: usize }

impl Past {
    pub fn new(t: usize, n: usize) -> Self { Past { x: vec![0.0; t * n * STATE], start: vec![0; t * n], t, n, i: 0, trips: Default::default(), tripped: 0 } }
    /// Where the gym should write its next states.
    pub fn next(&mut self) -> &mut [f32] { let k = self.i % self.t * self.n * STATE; &mut self.x[k..k + self.n * STATE] }
    pub fn took(&mut self) {
        let k = self.i % self.t * self.n;
        let was = (self.i + self.t - 1) % self.t * self.n;
        for e in 0..self.n { self.start[k + e] = if self.i == 0 || self.x[(k + e) * STATE + OVER] == 1.0 { self.i } else { self.start[was + e] }; }
        for e in 0..self.n { if self.start[k + e] < self.i && self.x[(k + e) * STATE + DOWN] > 0.5 && self.x[(was + e) * STATE + DOWN] < 0.5 && self.own(self.i, e) { self.trips.push_back((self.i, e)); self.tripped += 1; } }
        self.i += 1;
        while self.trips.front().is_some_and(|x| x.0 < self.oldest() + 40) { self.trips.pop_front(); }
    }
    /// Whether someone who is down at `t` has only itself to blame, not how it was put into the world.
    fn own(&self, t: usize, e: usize) -> bool {
        if t < self.from(t, e) + 100 { return false; }
        let x = self.at(t, e);
        x[STILL.start..STILL.start + JOINTS].iter().all(|s| *s > 0.7) && x[STILL.start + 24] > 0.95 && (t.saturating_sub(60).max(self.from(t, e))..t).all(|t| self.at(t, e)[PUSH].iter().all(|p| *p == 0.0))
    }
    /// Someone on its feet up to a second before it trips.
    fn eve(&self, r: &mut Rng) -> Option<(usize, usize)> {
        if self.trips.is_empty() { return None; }
        let (t, e) = self.trips[(r.next() % self.trips.len() as u64) as usize];
        let i = t.checked_sub(8 + (r.next() % 45) as usize)?;
        (i >= self.oldest() + DELAY && i >= self.from(t, e) && plight(self.at(i, e)) == 0).then_some((i, e))
    }
    pub fn at(&self, t: usize, e: usize) -> &[f32] { &self.x[(t % self.t * self.n + e) * STATE..][..STATE] }
    fn from(&self, t: usize, e: usize) -> usize { self.start[t % self.t * self.n + e] }
    fn oldest(&self) -> usize { self.i.saturating_sub(self.t) }
    /// A stretch of k steps with no new body inside.
    pub fn run(&self, k: usize, r: &mut Rng) -> (usize, usize) {
        loop {
            let (t, e) = (self.oldest() + (r.next() % (self.i - k - self.oldest()) as u64) as usize, (r.next() % self.n as u64) as usize);
            if self.from(t + k, e) <= t { return (t, e); }
        }
    }
}

pub struct Clips { rows: Vec<f32>, at: Vec<u32>, rest: Vec<f32>, scale: Vec<f32>, lo: Vec<f32>, hi: Vec<f32>, share: Vec<f32>, builds: Vec<Vec<f32>>, place: [[Option<usize>; 3]; JOINTS], joint: Vec<usize>, aims: Aims, shape: super::Shape, leg: f32 }

impl Clips {
    pub fn of(g: &Gym) -> Self {
        let (rows, at) = g.rows();
        let [rest, scale, lo, hi, w] = g.axes().map(|x| x.to_vec());
        Clips { rows, at, rest, scale, lo: lo.iter().map(|x| x - 0.4).collect(), hi: hi.iter().map(|x| x + 0.4).collect(), share: w.iter().map(|x| x * 0.25).collect(), builds: g.builds(), place: g.places(), joint: g.shape().act.iter().map(|a| a.0).collect(), aims: g.aims.clone(), shape: g.shape().clone(), leg: g.shape().leg }
    }
    fn left(&self, x: &[f32]) -> usize { let t = x[CLIP] as usize; (self.at[t + 1] - self.at[t]) as usize - x[CLIP + 1] as usize }
    /// Whether the body is still near enough to its clip to get back to it.
    fn near(&self, x: &[f32]) -> bool {
        let f = self.row(x, 0);
        let y = f[F_P + 1] * x[SIZE] + x[CLIP + 5];
        let q = Quat::from_xyzw(x[3] as f64, x[4] as f64, x[5] as f64, x[6] as f64);
        let u = rot_y(-yaw_of(q)) * (q * crate::math::V3::Y);
        let (far, tilt) = if f[F_P + 1] < 0.6 || f[F_UP + 1] < 0.5 { (0.2, 0.6) } else { (0.10, 0.93) };
        (y - x[1]).abs() < far && u.dot(v3(f[F_UP] as f64, f[F_UP + 1] as f64, f[F_UP + 2] as f64)) > tilt
    }
    fn row(&self, x: &[f32], h: usize) -> &[f32] { &self.rows[(self.at[x[CLIP] as usize] as usize + x[CLIP + 1] as usize + h) * ROW..][..ROW] }
}

/// A row of network inputs: tape values times k plus c.
#[derive(Clone, Copy)]
struct Seg { x: X, k: f32, c: f32 }
fn seg(x: X, k: f32) -> Seg { Seg { x, k, c: 0.0 } }

/// The moving part of a body.
#[derive(Clone)]
struct Body { p: X, q: X, v: X, w: X, c: X, cd: X, lag: X, bl: X, geo: X, load: X, ends: X, want: X, up: X, h: X, dots: X, skid: X, felt: Vec<Seg> }

fn heading(t: &mut Tape, q: X) -> (X, X) {
    let [x, y, z, w] = [0, 1, 2, 3].map(|i| q.at(i, 1));
    let two = |t: &mut Tape, a: X, b: X, c: X, d: X, s: f32| { let (m, n) = (t.mul(a, b), t.mul(c, d)); let n = t.scale(n, s); let r = t.add(m, n); t.scale(r, 2.0) };
    let ux = two(t, x, y, w, z, -1.0);
    let uy = two(t, x, x, z, z, 1.0);
    let uy = t.line(uy, -1.0, 1.0);
    let uz = two(t, y, z, w, x, 1.0);
    let up = t.row(&[ux, uy, uz]);
    let fx = two(t, x, z, w, y, 1.0);
    let fy = two(t, y, z, w, x, -1.0);
    let fz = two(t, x, x, y, y, 1.0);
    let fz = t.line(fz, -1.0, 1.0);
    let on = t.get(uy)[0].abs().gt(F::of(0.2));
    let (m, o) = (t.put(&[on.keep(F::ONE)]), t.put(&[on.not().keep(F::ONE)]));
    let (num, den) = (t.mul(fy, m), t.mul(uy, m));
    let den = t.add(den, o);
    let k = t.div(num, den);
    let (a, b) = (t.mul(ux, k), t.mul(uz, k));
    let (gx, gz) = (t.sub(fx, a), t.sub(fz, b));
    let (a, b) = (t.mul(gx, gx), t.mul(gz, gz));
    let n = t.add(a, b);
    let n = t.line(n, 1.0, 1e-9);
    let n = t.sqrt(n);
    let (s, c) = (t.div(gx, n), t.div(gz, n));
    (up, t.row(&[s, c]))
}

/// q turned by the small rotation vector r.
fn spin(t: &mut Tape, q: X, r: X) -> X {
    let a = t.scale(r, 0.5);
    let s = t.mul(a, a);
    let s = t.sum(s);
    let aw = t.line(s, -0.5, 1.0);
    let (b, bw) = (q.at(0, 3), q.at(3, 1));
    let m = t.each(b, aw);
    let n = t.each(a, bw);
    let y = t.add(m, n);
    let (a2, b2) = (t.row(&[a.at(1, 1), a.at(2, 1), a.at(0, 1)]), t.row(&[b.at(2, 1), b.at(0, 1), b.at(1, 1)]));
    let (a3, b3) = (t.row(&[a.at(2, 1), a.at(0, 1), a.at(1, 1)]), t.row(&[b.at(1, 1), b.at(2, 1), b.at(0, 1)]));
    let (m, n) = (t.mul(a2, b2), t.mul(a3, b3));
    let x = t.sub(m, n);
    let y = t.add(y, x);
    let d = t.mul(a, b);
    let d = t.sum(d);
    let w = t.mul(aw, bw);
    let w = t.sub(w, d);
    let y = t.row(&[y, w]);
    let n = t.mul(y, y);
    let n = t.sum(n);
    let n = t.sqrt(n);
    let one = t.all(1.0, 1);
    let i = t.div(one, n);
    t.each(y, i)
}

fn rig(t: &mut Tape, cl: &Clips, rows: &[&[f32]; L]) -> usize {
    let b = gather(t, |l| &cl.builds[rows[l][KIND] as usize]);
    let b = t.get(b);
    let v = |i: usize| V { x: b[i], y: b[i + 1], z: b[i + 2] };
    let r = Rig {
        off: std::array::from_fn(|s| v(3 * s)), com: std::array::from_fn(|s| v(3 * (SEGS + s))), m: std::array::from_fn(|s| b[6 * SEGS + s]), dot: std::array::from_fn(|i| v(7 * SEGS + 3 * i)),
        f: std::array::from_fn(|j| { let i = 7 * SEGS + 3 * DOTS + 4 * j; Q { x: b[i], y: b[i + 1], z: b[i + 2], w: b[i + 3] } }), place: cl.place,
    };
    t.rig(r)
}

impl Body {
    fn of(t: &mut Tape, x: X, s: &Set) -> Self {
        let g = |r: Range<usize>| x.at(r.start, r.len());
        let (up, h) = heading(t, g(QT));
        let mut b = Body { p: g(P), q: g(QT), v: g(VEL), w: g(W), c: g(C), cd: g(CD), lag: g(LAG), bl: g(BL), geo: g(GEO), load: g(LOAD), ends: g(ENDS), want: g(WANT), up, h, dots: x, skid: x, felt: vec![] };
        b.sense(t, s);
        b
    }

    /// As `track::feel`, with points of the skin besides: place under the pelvis and height, then speed.
    fn sense(&mut self, t: &mut Tape, s: &Set) {
        // Speeds of points come from where they were a moment ago.
        const E: f32 = 0.005;
        let a = t.lay(s.rig, self.q, self.c);
        let w = t.scale(self.w, -E);
        let q = spin(t, self.q, w);
        let d = t.scale(self.cd, -E);
        let c = t.add(self.c, d);
        let b = t.lay(s.rig, q, c);
        let d = t.sub(a.at(0, Rig::ENDS), b.at(0, Rig::ENDS));
        let d = t.scale(d, 1.0 / E);
        let h = self.h;
        let back = |t: &mut Tape, v: X| t.turn(v, h, -1.0);
        let vh = back(t, self.v);
        let speed = |t: &mut Tape, i: usize| { let v = t.turn(d.at(i, 3), h, -1.0); t.add(v, vh) };
        let (com, cv) = (t.scale(a.at(Rig::COM, 3), 3.0), speed(t, Rig::COM));
        let cv = t.scale(cv, 0.7);
        let com = back(t, com);
        let g = [0, 3, 6].map(|i| back(t, a.at(Rig::GEO + i, 3)));
        self.geo = t.row(&[g[0], g[1], g[2], com, cv]);
        let e = [0, 3, 6, 9].map(|i| back(t, a.at(Rig::ENDS + i, 3)));
        let e = t.row(&e);
        self.ends = t.each(e, s.short);
        let go: Vec<X> = (0..DOTS).map(|i| speed(t, Rig::DOTS + 3 * i)).collect();
        self.skid = t.row(&go);
        let mut at = vec![];
        for i in 0..DOTS {
            let v = back(t, a.at(Rig::DOTS + 3 * i, 3));
            let y = t.add(v.at(1, 1), self.p.at(1, 1));
            at.extend([v.at(0, 1), y, v.at(2, 1)]);
        }
        self.dots = t.row(&at);
        let y = t.mul(self.p.at(1, 1), s.four);
        let (u, w) = (back(t, self.up), back(t, self.w));
        self.felt = vec![Seg { x: y, k: 1.0, c: -4.0 }, seg(u, 1.0), seg(vh, 0.7), seg(w, 0.3), seg(self.geo, 1.0), seg(self.c, 1.0), seg(self.cd, 0.1), seg(self.load, 1.0), seg(self.ends, 1.0)];
    }
}

/// Learned step of 20 ms.
pub struct World { pub net: Net, scale: Vec<f32>, mean: Vec<f32>, keep: f32 }

/// What holds still through a dream, for one block.
struct Set { firm: X, wall: X, gap: X, still: X, four: X, short: X, x: X, rig: usize }

impl World {
    pub fn new(hid: &[usize], r: &mut Rng) -> Self {
        let mut d = vec![IN]; d.extend(hid); d.push(OUTS);
        // Activation closes 5% of the gap every 2 ms.
        World { net: Net::new(&d, 0.05, 5e6, r), scale: vec![1.0; OUTS], mean: vec![0.0; OUTS], keep: 0.95f32.powi(10) }
    }

    fn inputs(&self, t: &mut Tape, b: &Body, want: X, brace: X, push: X, s: &Set) -> Vec<Seg> {
        let (l, c) = (t.sub(want, b.lag), t.sub(want, b.c));
        let mut v = b.felt.clone();
        v.extend([seg(b.lag, 1.0), seg(l, 1.0), seg(c, 1.0), seg(b.bl, 1.0), seg(brace, 1.0), seg(s.still, 1.0)]);
        for i in 0..7 { let p = t.turn(push.at(3 * i, 3), b.h, -1.0); v.push(seg(p, 0.5)); }
        // Touch happens within millimetres, so height near the floor is also given on its own.
        let y: Vec<X> = (0..DOTS).map(|i| b.dots.at(3 * i + 1, 1)).collect();
        let y = t.row(&y);
        let y = t.clip(y, &[-0.02], &[0.04]);
        v.extend([seg(b.dots, 1.0), seg(b.skid, 1.0), seg(y, 1.0)]);
        let n = t.turn(s.wall, b.h, -1.0);
        // From the wall to the pelvis, then to each point.
        let a = t.mul(b.p, s.wall);
        let a = t.sum(a);
        let a = t.sub(a, s.gap);
        let far = t.clip(a, &[-0.2], &[1.0]);
        let g: Vec<X> = (0..DOTS).map(|i| { let d = t.mul(b.dots.at(3 * i, 3), n); let d = t.sum(d); t.add(d, a) }).collect();
        let g = t.row(&g);
        let g = t.clip(g, &[-0.02], &[0.04]);
        v.extend([seg(n.at(0, 1), 1.0), seg(n.at(2, 1), 1.0), seg(far, 1.0), seg(g, 1.0), seg(s.firm, 1.0)]);
        v
    }

    /// Reads the network's answer onto the tape.
    fn read(&self, t: &mut Tape, m: &Memo, h: usize, b: usize) -> X {
        let y = self.net.out(m, h, b);
        let i = t.v.len();
        for j in 0..OUTS { t.v.push(y[j].clamp(F::of(-100.0), F::of(100.0)).mla(F::of(self.scale[j]), F::of(self.mean[j]))); }
        X { i, n: OUTS }
    }
    fn unread(&self, t: &Tape, y: X, m: &mut Memo, h: usize, b: usize) { let d = self.net.out_slope(m, h, b); for (j, g) in t.slope(y).iter().enumerate() { d[j] = *g * self.scale[j]; } }

    fn step(&self, t: &mut Tape, n: &Body, y: X, want: X, brace: X, s: &Set) -> (Body, X) {
        let go = |t: &mut Tape, i: usize| t.turn(y.at(i, 3), n.h, 1.0);
        let (dv, dw, dp, dr) = (go(t, 0), go(t, 3), go(t, 6 + A), go(t, 9 + A));
        let fwd = |t: &mut Tape, x: X, a: X, b: X, r: X| { let m = t.add(a, b); let m = t.scale(m, 0.5 * DT); let m = t.add(m, r); t.add(x, m) };
        let (v, w, cd) = (t.add(n.v, dv), t.add(n.w, dw), t.add(n.cd, y.at(6, A)));
        let p = fwd(t, n.p, n.v, v, dp);
        let c = fwd(t, n.c, n.cd, cd, y.at(12 + A, A));
        let r = t.add(n.w, w);
        let r = t.scale(r, 0.5 * DT);
        let r = t.add(r, dr);
        let q = spin(t, n.q, r);
        let lag = |t: &mut Tape, a: X, w: X| { let (a, w) = (t.scale(a, self.keep), t.scale(w, 1.0 - self.keep)); t.add(a, w) };
        let (la, bl) = (lag(t, n.lag, want), lag(t, n.bl, brace));
        let (up, h) = heading(t, q);
        let e = 12 + 2 * A;
        let mut b = Body { p, q, v, w, c, cd, lag: la, bl, geo: y, load: y.at(e, 9), ends: y, want, up, h, dots: y, skid: y, felt: vec![] };
        b.sense(t, s);
        (b, y.at(e + 9, COSTS))
    }

    /// Sizes of what the net must put out and take in, from true steps.
    pub fn measure(&mut self, past: &Past, cl: &Clips, r: &mut Rng) {
        let n = 512;
        let (mut s, mut q) = (vec![0f64; OUTS], vec![0f64; OUTS]);
        let mut raw = vec![];
        let mut t = Tape::default();
        for _ in 0..n {
            let pick: Vec<_> = (0..L).map(|_| past.run(1, r)).collect();
            for &(i, e) in &pick {
                let y = truth(past.at(i, e), past.at(i + 1, e));
                for j in 0..OUTS { s[j] += y[j]; q[j] += y[j] * y[j]; }
            }
            t.clear();
            let (a, b) = (gather(&mut t, |l| past.at(pick[l].0, pick[l].1)), gather(&mut t, |l| past.at(pick[l].0 + 1, pick[l].1)));
            let set = set(&mut t, cl, a, &std::array::from_fn(|l| past.at(pick[l].0, pick[l].1)));
            let body = Body::of(&mut t, a, &set);
            let v = self.inputs(&mut t, &body, b.at(WANT.start, A), b.at(BR.start, 3), b.at(PUSH.start, 21), &set);
            raw.push(v.iter().flat_map(|g| t.get(g.x).iter().map(|x| x.mla(F::of(g.k), F::of(g.c))).collect::<Vec<_>>()).collect::<Vec<F>>());
        }
        let k = (n * L) as f64;
        for j in 0..OUTS {
            let m = s[j] / k;
            self.scale[j] = ((q[j] / k - m * m).max(0.0).sqrt() as f32).max(1e-5);
            self.mean[j] = if j < 12 + 2 * A { 0.0 } else { m as f32 };
        }
        self.net.norm.learn(&raw);
    }

    /// Distance of a predicted body from the true one `b`, in usual one-step changes.
    fn error(&self, t: &mut Tape, m: &Body, cost: X, b: &Body, true_cost: X) -> X {
        let s = &self.scale;
        let e = 12 + 2 * A;
        let (sv, sw) = ((s[0] + s[1] + s[2]) / 3.0, (s[3] + s[4] + s[5]) / 3.0);
        let mut all = t.all(0.0, 1);
        let mut part = |t: &mut Tape, x: X, y: X, k: &dyn Fn(usize) -> f32, w: f32| {
            let k = t.vals(&(0..x.n).map(|i| 1.0 / k(i)).collect::<Vec<_>>());
            let d = t.sub(x, y);
            let d = t.mul(d, k);
            let d = t.abs(d);
            let d = t.clip(d, &[0.0], &[30.0]);
            let d = t.sum(d);
            let d = t.scale(d, w / x.n as f32);
            all = t.add(all, d);
        };
        let far = DT * 2.0;
        part(t, m.v, b.v, &|_| sv, 1.0);
        part(t, m.w, b.w, &|_| sw, 1.0);
        part(t, m.cd, b.cd, &|i| s[6 + i], 3.0);
        part(t, m.p, b.p, &|_| sv * far, 1.0);
        // Near enough for small turns: the sign of q never flips within a stretch.
        part(t, m.q, b.q, &|_| sw * far * 0.5, 1.5);
        part(t, m.c, b.c, &|i| s[6 + i] * far, 3.0);
        part(t, m.skid, b.skid, &|_| 0.1, 2.0);
        part(t, m.dots, b.dots, &|_| 0.1 * far, 2.0);
        part(t, m.load, b.load, &|i| s[e + i], 0.5);
        part(t, cost, true_cost, &|i| s[e + 9 + i], 0.2);
        all
    }

    pub fn save(&self, f: &mut impl std::io::Write) { for x in self.scale.iter().chain(&self.mean) { f.write_all(&x.to_le_bytes()).unwrap(); } self.net.save(f); }
    pub fn load(f: &mut impl std::io::Read) -> Self {
        let mut g = || { let mut b = [0u8; 4]; f.read_exact(&mut b).unwrap(); f32::from_le_bytes(b) };
        let (scale, mean) = ((0..OUTS).map(|_| g()).collect(), (0..OUTS).map(|_| g()).collect());
        World { scale, mean, net: Net::load(f, 5e6), keep: 0.95f32.powi(10) }
    }
}

fn gather<'a>(t: &mut Tape, row: impl Fn(usize) -> &'a [f32]) -> X {
    let rows: [&[f32]; L] = std::array::from_fn(|l| row(l));
    let i = t.v.len();
    t.v.resize(i + rows[0].len(), F::ZERO);
    turn_in(rows, &mut t.v[i..]);
    X { i, n: rows[0].len() }
}

fn set(t: &mut Tape, cl: &Clips, x: X, rows: &[&[f32]; L]) -> Set {
    let leg = t.get(x)[LEG];
    let f = |k: usize| { let mut o = F::ZERO; for l in 0..L { o.set(l, rows[l][k]); } o };
    let (wall, gap) = (t.put(&[f(WALL), F::ZERO, f(WALL + 1)]), t.put(&[f(WALL + 2)]));
    // Arms and spine round a pistol are stiff.
    let mut on = F::ZERO;
    for l in 0..L { on.set(l, (rows[l][BUSY] > 1.5) as u32 as f32); }
    let firm = t.put(&[on, f(AIMS + 2) * on]);
    Set { firm, wall, gap, still: x.at(STILL.start, 28), four: t.put(&[F::of(4.0) / leg]), short: t.put(&[F::ONE / leg]), x, rig: rig(t, cl, rows) }
}

/// What the network should have said about the step a -> b.
fn truth(a: &[f32], b: &[f32]) -> [f64; OUTS] {
    let v = |x: &[f32], r: Range<usize>| v3(x[r.start] as f64, x[r.start + 1] as f64, x[r.start + 2] as f64);
    let q = |x: &[f32]| Quat::from_xyzw(x[3] as f64, x[4] as f64, x[5] as f64, x[6] as f64).normalize();
    let back = rot_y(-yaw_of(q(a)));
    let h = 0.5 * DT as f64;
    let mut o = [0.0; OUTS];
    let mut put = |i: usize, v: crate::math::V3| { let v = back * v; o[i] = v.x; o[i + 1] = v.y; o[i + 2] = v.z; };
    put(0, v(b, VEL) - v(a, VEL));
    put(3, v(b, W) - v(a, W));
    put(6 + A, v(b, P) - v(a, P) - (v(a, VEL) + v(b, VEL)) * h);
    put(9 + A, crate::math::qlog(q(b) * q(a).conjugate()) - (v(a, W) + v(b, W)) * h);
    let g = |x: &[f32], r: Range<usize>, i: usize| x[r.start + i] as f64;
    for i in 0..A {
        o[6 + i] = g(b, CD, i) - g(a, CD, i);
        o[12 + A + i] = g(b, C, i) - g(a, C, i) - (g(a, CD, i) + g(b, CD, i)) * h;
    }
    for i in 0..9 { o[12 + 2 * A + i] = b[LOAD.start + i] as f64; }
    for i in 0..COSTS { o[21 + 2 * A + i] = b[COST.start + i] as f64; }
    o
}

/// Clip frames laid out in the room for one block.
struct Frame { c: X, cj: X, con: X, p: X, up: X, v: X, spin: X, h: X, geo: X, ends: X }

fn frame(t: &mut Tape, cl: &Clips, x: &[&[f32]; L], set: &Set, h: usize) -> Frame {
    let r = gather(t, |l| cl.row(x[l], h));
    let f: Vec<F> = t.get(r).to_vec();
    let k = |t: &Tape, i: usize| t.get(set.x)[i];
    let size = k(t, SIZE);
    let (mut s, mut c, mut hs, mut hc) = (F::ZERO, F::ZERO, F::ZERO, F::ZERO);
    for l in 0..L {
        let a = x[l][CLIP + 2];
        let y = a + cl.row(x[l], h)[F_YAW];
        s.set(l, a.sin()); c.set(l, a.cos()); hs.set(l, y.sin()); hc.set(l, y.cos());
    }
    let (px, py, pz) = (f[F_P] * size, f[F_P + 1] * size, f[F_P + 2] * size);
    let p = [c * px + s * pz + k(t, CLIP + 3), py + k(t, CLIP + 5), c * pz - s * px + k(t, CLIP + 4)];
    let p = t.put(&p);
    let cj: Vec<F> = (0..A).map(|i| (f[F_C + i] - cl.rest[i]) * (1.0 / cl.scale[i])).collect();
    let cj = t.put(&cj);
    let v = [0, 1, 2].map(|i| f[F_V + i] * size);
    let v = t.put(&v);
    let h = t.put(&[hs, hc]);
    Frame { c: r.at(F_C, A), cj, con: r.at(F_CON, 4), p, up: r.at(F_UP, 3), v, spin: r.at(F_SPIN, 1), h, geo: r.at(F_GEO, 12), ends: r.at(F_ENDS, 12) }
}

/// Parts of the distance from the clip and their weights.
pub const PARTS: [(&str, f32); 17] = [("joint", 1.0), ("speed", 0.3), ("ends", 1.0), ("root", 0.6), ("high", 0.6), ("tilt", 0.6), ("yaw", 0.4), ("vel", 0.5), ("spin", 0.2), ("chest", 0.5), ("head", 0.3), ("slip", 1.0), ("hit", 0.1), ("effort", 0.06), ("power", 0.06), ("act", 0.08), ("rate", 0.3)];

struct Axes { rest: X, inv: X, scale: X, share: X }

fn miss(t: &mut Tape, ax: &Axes, m: &Body, cost: X, f: &Frame, was: &Frame, a: X, last: Option<X>, free: bool, parts: &mut Vec<X>) -> X {
    let soft = |t: &mut Tape, x: X, k: f32| t.soft(x, 1.0 / k);
    let far = |t: &mut Tape, x: X, k: f32| { let x = t.len3(x); let n = x.n; let x = t.soft(x, 1.0 / k); let x = t.sum(x); t.scale(x, 1.0 / n as f32) };
    let mut p = vec![];
    let d = t.sub(m.c, f.c);
    let d = soft(t, d, 0.15);
    let d = t.mul(d, ax.share);
    p.push(t.sum(d));
    let r = t.sub(f.c, was.c);
    let r = t.scale(r, 1.0 / DT);
    let d = t.sub(m.cd, r);
    let d = soft(t, d, 2.0);
    let d = t.mul(d, ax.share);
    p.push(t.sum(d));
    let d = t.sub(m.ends, f.ends);
    p.push(far(t, d, 0.06));
    let d = t.sub(m.p, f.p);
    let zero = t.all(0.0, 1);
    let flat = t.row(&[d.at(0, 1), zero, d.at(2, 1)]);
    p.push(far(t, flat, 0.08));
    // Getting the hips off the floor is what getting up is about.
    let low = t.get(f.p)[1].lt(F::of(0.7)).keep(F::of(1.5)) + F::ONE;
    let low = t.put(&[low]);
    let y = soft(t, d.at(1, 1), 0.03);
    p.push(t.mul(y, low));
    let u = t.turn(m.up, m.h, -1.0);
    let u = t.sub(u, f.up);
    p.push(far(t, u, 0.08));
    // Chord between the two headings.
    let e = t.sub(m.h, f.h);
    let e = t.row(&[e, zero]);
    p.push(far(t, e, 0.15));
    let v = t.turn(m.v, m.h, -1.0);
    let v = t.sub(v, f.v);
    p.push(far(t, v, 0.25));
    let w = t.sub(m.w.at(1, 1), f.spin);
    p.push(soft(t, w, 0.6));
    let g = t.sub(m.geo.at(0, 9), f.geo.at(0, 9));
    p.push(far(t, g.at(0, 6), 0.1));
    p.push(far(t, g.at(6, 3), 0.1));
    p.push(t.clip(cost.at(0, 1), &[0.0], &[9.0]));
    let h = t.line(cost.at(1, 1), 1.0, -2.0);
    p.push(t.clip(h, &[0.0], &[5.0]));
    p.push(t.clip(cost.at(2, 1), &[0.0], &[90.0]));
    p.push(t.clip(cost.at(3, 1), &[0.0], &[90.0]));
    // Outputs measured from the neutral posture are large when the clip crouches, which costs nothing in itself.
    let q = if free { a.at(A, 3) } else { a };
    let q = t.mul(q, q);
    p.push(t.mean(q));
    p.push(match last { Some(l) => { let d = t.sub(a, l); let d = t.mul(d, d); t.mean(d) } None => zero });
    let mut all = t.all(0.0, 1);
    for (i, x) in p.iter().enumerate() { let y = t.clip(*x, &[-1.0], &[20.0]); let y = t.scale(y, PARTS[i].1); all = t.add(all, y); }
    parts.extend(p);
    all
}

/// Fills a network's inputs from the tape. `noise` is added to the first `felt` of them, before scaling.
fn feed(t: &Tape, net: &Net, segs: &[Seg], to: &mut [F], noise: Option<(&[F], &mut Rng, f32, usize)>) {
    let mut j = 0;
    let mut wob = noise.map(|(n, r, s, f)| (n, (r.next() % (n.len() - f) as u64) as usize, s, f));
    for s in segs {
        for x in t.get(s.x) {
            let mut v = x.mla(F::of(s.k), F::of(s.c));
            if let Some((n, i, k, f)) = &mut wob { if j < *f { v += n[*i + j] * *k; } }
            to[j] = net.scaled(j, v);
            j += 1;
        }
    }
    debug_assert_eq!(j, net.dims()[0]);
}

/// Brings slopes at a network's inputs back to the tape.
fn pull(t: &mut Tape, net: &Net, segs: &[Seg], x: &[F], d: &[F]) {
    let mut j = 0;
    for s in segs { for i in s.x.i..s.x.i + s.x.n { t.d[i] += net.slope(j, x[j], d[j]) * s.k; j += 1; } }
}

/// Slopes for the muscles, no longer than `most` for any one body: a single dream on the brink outweighs all others,
/// and those of one that ran away are not even numbers.
fn clean(o: &mut [F], d: &[F], most: f32) {
    let mut n = F::ZERO;
    for x in d { n += *x * *x; }
    let n = n.sqrt();
    let (sane, k) = (n.lt(F::of(1e6 * most)), F::of(most) / n.max(F::of(most)));
    for (o, d) in o.iter_mut().zip(d) { *o = sane.keep(*d * k); }
}

fn wrap(a: f64) -> f64 { a.sin().atan2(a.cos()) }

fn axes(t: &mut Tape, cl: &Clips) -> Axes { Axes { rest: t.vals(&cl.rest), inv: t.vals(&cl.scale.iter().map(|x| 1.0 / x).collect::<Vec<_>>()), scale: t.vals(&cl.scale), share: t.vals(&cl.share) } }

/// What `track::asked` makes of being asked to get up.
fn up(t: &mut Tape, rows: &[&[f32]; L]) -> X {
    let mut o = [[0f32; ASK]; L];
    for (o, r) in o.iter_mut().zip(rows) {
        let mut w = track::Wish { vel: [0.0; 2], heading: 0.0, crouch: 0.0, anchor: [0.0; 2], busy: 0.0, wall: [0.0, 0.0, NEAR], down: true, held: [26, 27].map(|i| r[STILL.start + i] as f64) };
        w.on_floor(true, crate::math::V3::ZERO, 0.0);
        track::asked(&w, crate::math::V3::ZERO, 0.0, &mut o[..]);
    }
    let x: Vec<F> = (0..ASK).map(|j| { let mut v = F::ZERO; for l in 0..L { v.set(l, o[l][j]); } v }).collect();
    t.put(&x)
}

/// A body's own senses and what it knows of itself.
fn own(t: &mut Tape, ax: &Axes, now: &Body, o: &Body, set: &Set) -> Vec<Seg> {
    let mut v = o.felt.clone();
    for x in [now.want, now.lag] { let y = t.sub(x, ax.rest); let y = t.mul(y, ax.inv); v.push(seg(y, 1.0)); }
    v.push(seg(set.still.at(0, 25), 1.0));
    v
}

/// The follower's inputs: how it felt `DELAY` steps ago, what it knows, and the clip ahead seen from there.
fn sight(t: &mut Tape, ax: &Axes, now: &Body, o: &Body, set: &Set, f: &[Frame], h: usize) -> Vec<Seg> {
    let mut v = own(t, ax, now, o, set);
    for k in AHEAD {
        let g = &f[h + k];
        v.push(seg(g.cj, 1.0));
        let e = t.sub(g.p, o.p);
        let e = t.turn(e, o.h, -1.0);
        v.extend([seg(e.at(0, 1), 1.0), seg(e.at(1, 1), 3.0), seg(e.at(2, 1), 1.0)]);
        let (sy, cy, s0, c0) = (g.h.at(0, 1), g.h.at(1, 1), o.h.at(0, 1), o.h.at(1, 1));
        let (a, b, c, d) = (t.mul(sy, c0), t.mul(cy, s0), t.mul(cy, c0), t.mul(sy, s0));
        let (s, c) = (t.sub(a, b), t.add(c, d));
        let r = t.row(&[s, c]);
        let u = t.turn(g.up, r, 1.0);
        v.extend([seg(u.at(0, 1), 3.0), seg(u.at(1, 1), 1.0), seg(u.at(2, 1), 3.0), seg(r, 1.0), seg(g.con, 1.0)]);
    }
    v
}

fn muscles(t: &mut Tape, cl: &Clips, ax: &Axes, a: X, at: X) -> (X, X) {
    let w = t.clip(a.at(0, A), &[-4.0], &[4.0]);
    let w = t.mul(w, ax.scale);
    let w = t.add(w, at);
    let w = t.clip(w, &cl.lo, &cl.hi);
    let b = t.line(a.at(A, 3), 0.5, 1.0);
    (w, t.clip(b, &[0.35], &[1.8]))
}

/// Random pushes for one block's dream, in body weights, in the same mix as the gym's.
fn kicks(t: &mut Tape, r: &mut Rng, rows: &[&[f32]; L], span: usize, size: f64) -> Vec<X> {
    let mut o = vec![vec![F::ZERO; 21]; span];
    if size > 0.0 {
        for l in 0..L {
            if rows[l][BUSY] > 1.5 && r.f() < 0.35 {
                // Shots, one or two, taken by the hands that hold the pistol.
                let (mut h, turn, up) = ((r.next() % span as u64) as usize, r.range(-0.7, 0.7) as f32, r.range(0.0, 0.4) as f32);
                let q = Quat::from_xyzw(rows[l][3] as f64, rows[l][4] as f64, rows[l][5] as f64, rows[l][6] as f64);
                let y = yaw_of(q) as f32 + turn;
                let j = (r.range(2.0, 12.0) / 75.0 / 9.81 / DT as f64) as f32;
                let two = rows[l][STILL.start + 26] > 0.0;
                for _ in 0..1 + r.next() % 2 {
                    if h >= span { break; }
                    for (k, w) in if two { [(3, 0.5), (4, 0.5)] } else { [(4, 1.0), (4, 1.0)] } { for (i, v) in [-y.sin(), up, -y.cos()].into_iter().enumerate() { o[h][k * 3 + i].set(l, v * j * w); } }
                    h += 5 + (r.next() % 8) as usize;
                }
                continue;
            }
            if r.f() > 0.35 { continue; }
            let k = [1, 1, 1, 1, 0, 0, 3, 4, 2, 5, 6][(r.next() % 11) as usize];
            let k = if rows[l][BUSY] > 1.5 && (k == 3 || k == 4) { 1 } else { k };
            let f = [1.0, 1.0, 0.35, 0.7, 0.7, 0.35, 0.35][k];
            let a = r.range(0.0, 2.0 * crate::math::PI);
            let dur = if r.f() < 0.35 { 1 + r.next() % 4 } else { 5 + r.next() % 16 } as usize;
            let j = size / 75.0 / 9.81 * r.range(0.05, 1.0) * f * if r.f() < 0.3 { 0.4 } else { 1.0 } / (dur as f64 * DT as f64);
            let v = [a.sin() * j, r.range(-0.15, 0.15) * j, a.cos() * j];
            let t0 = (r.next() % span as u64) as usize;
            for h in t0..(t0 + dur).min(span) { for i in 0..3 { o[h][k * 3 + i].set(l, v[i] as f32); } }
        }
    }
    o.iter().map(|x| t.put(x)).collect()
}

/// Mean difference between senses worked out from the bones and those the gym recorded, for checking.
pub fn compare(past: &Past, cl: &Clips, r: &mut Rng) -> [f32; 4] {
    let mut t = Tape::default();
    let mut far = [0f32; 4];
    for _ in 0..64 {
        t.clear();
        let pick: [(usize, usize); L] = std::array::from_fn(|_| past.run(1, r));
        let rows: [&[f32]; L] = std::array::from_fn(|l| past.at(pick[l].0, pick[l].1));
        let x = gather(&mut t, |l| rows[l]);
        let s = set(&mut t, cl, x, &rows);
        let b = Body::of(&mut t, x, &s);
        for (k, (a, r)) in [(b.geo.at(0, 12), GEO.start), (b.geo.at(12, 3), GEO.start + 12), (b.ends.at(0, 6), ENDS.start), (b.ends.at(6, 6), ENDS.start + 6)].into_iter().enumerate() {
            for j in 0..a.n { for l in 0..L { far[k] += (t.get(a)[j].get(l) - rows[l][r + j]).abs() / (64 * L * a.n) as f32; } }
        }
    }
    far
}

/// How fast the hips of real bodies turn when they are asked to stand still and nothing pushes them, with free arms and with a pistol, rad/s.
pub fn unrest(past: &Past) -> [f32; 2] {
    let mut o = [(0.0, 1e-9); 2];
    for t in past.oldest().max(1)..past.i { for e in (0..past.n).step_by(4) {
        let x = past.at(t, e);
        if plight(x) == 0 && x[WISH] == 0.0 && x[WISH + 1] == 0.0 && x[PUSH].iter().all(|p| *p == 0.0) && (x[VEL.start].powi(2) + x[VEL.start + 2].powi(2)) < 0.02 && matches!(x[BUSY], 0.0 | 2.0) {
            let k = (x[BUSY] > 1.5) as usize;
            o[k].0 += x[W.start + 1].powi(2); o[k].1 += 1.0;
        }
    } }
    o.map(|(s, n): (f32, f32)| (s / n).sqrt())
}

/// Whether a real body is doing something the clips also show.
fn plain(x: &[f32]) -> bool { plight(x) == 0 && x[WISH + 3] == 0.0 && x[BUSY] == 0.0 && x[PUSH].iter().all(|p| *p == 0.0) }

/// 0 for a body on its feet, 1 for one falling, 2 for one lying.
fn plight(x: &[f32]) -> usize {
    let q = Quat::from_xyzw(x[3] as f64, x[4] as f64, x[5] as f64, x[6] as f64);
    let v = x[VEL.start] * x[VEL.start] + x[VEL.start + 1] * x[VEL.start + 1] + x[VEL.start + 2] * x[VEL.start + 2];
    if x[DOWN] > 0.5 { if v < 0.25 { 2 } else { 1 } } else if x[1] > x[LEG] * (HIP as f32 * (1.0 - CROUCH as f32 * x[WISH + 3]) - 0.2) && (q * crate::math::V3::Y).y > 0.75 { 0 } else { 1 }
}

/// Who moves which axis: the mind's share, and what is held or added besides. A pistol keeps its direction in the room while the
/// chest sways under it, and may swing to a new one; the names are those of `follow::Lane::swing`, step by step.
struct Hold { on: Vec<X>, base: Vec<X>, by_yaw: Vec<X>, by_pitch: Vec<X>, at: Vec<X>, way: Vec<X>, calm: Vec<X>, aiming: bool, spin: [usize; 3], tip: [usize; 3] }

impl Hold {
    fn of(t: &mut Tape, cl: &Clips, rows: &[&[f32]; L], r: &mut Rng, span: usize) -> Self {
        let trunk = |x: usize| [0, 1, 2].map(|j| cl.place[j][x].unwrap());
        let mut o = Hold { on: vec![], base: vec![], by_yaw: vec![], by_pitch: vec![], at: vec![], way: vec![], calm: vec![], aiming: false, spin: trunk(2), tip: trunk(0) };
        let mut base = vec![F::ZERO; A];
        let mut aim = [[0f32; AIM]; L];
        let mut next = [None; L];
        for l in 0..L {
            let b = rows[l][BUSY];
            aim[l].copy_from_slice(&rows[l][AIMS..AIMS + AIM]);
            aim[l][5] = 0.0;
            for (i, &j) in cl.joint.iter().enumerate() { if taken(b, j) || (b > 1.5 && j < 3) { base[i].set(l, rows[l][HELD + i]); } }
            if b > 1.5 { o.aiming = true; if !cl.aims.rows.is_empty() && r.f() < 0.4 { next[l] = Some(((r.next() % span as u64) as usize, (r.next() % cl.aims.rows.len() as u64) as usize)); } }
        }
        for h in 0..span {
            let mut new = h == 0;
            for l in 0..L { if let Some((_, k)) = next[l].filter(|n| h >= n.0) {
                new = true;
                let (k, a) = (&cl.aims.rows[k], &mut aim[l]);
                for i in 0..3 { a[i] += (k[A + i] - a[i]) * 0.2; }
                let turn = |x: f32| { let p = std::f32::consts::PI; (x + 3.0 * p).rem_euclid(2.0 * p) - p };
                let way = (turn(rows[l][WISH + 2] + k[A + 3] - a[3]) * 0.2).clamp(-0.12, 0.12);
                a[3] += way;
                a[4] += (k[A + 4] - a[4]) * 0.2;
                a[5] = way / DT;
                let twist = (turn(a[3] - a[6]) - 0.1 * a[2]).clamp(-0.65, 0.65);
                for (i, &j) in cl.joint.iter().enumerate() {
                    if o.spin.contains(&i) { base[i].set(l, twist * [0.16, 0.24, 0.34][j]); } else if aimed(j) || j < 3 { let x = base[i].get(l); base[i].set(l, x + (k[i] - x) * 0.2); }
                }
            } }
            if !new { for v in [&mut o.on, &mut o.base, &mut o.by_yaw, &mut o.by_pitch, &mut o.at, &mut o.way, &mut o.calm] { let x = v[h - 1]; v.push(x); } continue; }
            let (mut on, mut y, mut p, mut calm) = (vec![F::ONE; A], vec![F::ZERO; A], vec![F::ZERO; A], vec![F::ZERO; A]);
            let (mut at, mut way) = ([F::ZERO; 2], [F::ZERO; 4]);
            for l in 0..L {
                let (b, a) = (rows[l][BUSY], &aim[l]);
                if b < 1.5 { for (i, &j) in cl.joint.iter().enumerate() { if taken(b, j) { on[i].set(l, 0.0); } } }
                if b < 1.5 { continue; }
                for (i, &j) in cl.joint.iter().enumerate() { if aimed(j) { on[i].set(l, 0.0); let k = cl.aims.slope(i, a[0], a[1], a[2]); y[i].set(l, k[0]); p[i].set(l, k[1]); } }
                let hard = 1.0 + 3.0 * a[2];
                for (j, &i) in o.spin.iter().enumerate() { on[i].set(l, 1.0 / hard); calm[i].set(l, -CALM * a[2] / (a[7 + j] * hard)); }
                at[0].set(l, a[0]); at[1].set(l, a[1]);
                for (k, v) in [a[3].sin(), a[3].cos(), a[4], 0.7 * a[5]].into_iter().enumerate() { way[k].set(l, v); }
            }
            o.on.push(t.put(&on)); o.base.push(t.put(&base)); o.by_yaw.push(t.put(&y)); o.by_pitch.push(t.put(&p)); o.calm.push(t.put(&calm)); o.at.push(t.put(&at)); o.way.push(t.put(&way));
        }
        o
    }

    /// How fast the chest turns and nods.
    fn rates(&self, t: &mut Tape, m: &Body) -> (X, X) {
        let sum = |t: &mut Tape, x: X, at: [usize; 3]| at.into_iter().fold(x, |x, i| t.add(x, m.cd.at(i, 1)));
        let spin = sum(t, m.w.at(1, 1), self.spin);
        let r = t.turn(m.w, m.h, -1.0);
        (spin, sum(t, r.at(0, 1), self.tip))
    }

    fn take(&self, t: &mut Tape, m: &Body, h: usize, want: X) -> X {
        let w = t.mul(want, self.on[h]);
        let w = t.add(w, self.base[h]);
        if !self.aiming { return w; }
        let bend = |t: &mut Tape, s: X| { let s = t.clip(s, &[-1.0], &[1.0]); let q = t.mul(s, s); let k = t.line(q, 0.075, 1.0 / 6.0); let k = t.mul(k, q); let k = t.line(k, 1.0, 1.0); t.mul(k, s) };
        let f = t.turn(m.geo.at(3, 3), m.h, 1.0);
        let (fx, fy, fz) = (f.at(0, 1), f.at(1, 1), f.at(2, 1));
        let (a, b) = (t.mul(fx, fx), t.mul(fz, fz));
        let n = t.add(a, b);
        let n = t.clip(n, &[0.04], &[2.0]);
        let n = t.sqrt(n);
        let way = self.way[h];
        let (a, b) = (t.mul(way.at(0, 1), fz), t.mul(way.at(1, 1), fx));
        let s = t.sub(a, b);
        let s = t.div(s, n);
        let (spin, tip) = self.rates(t, m);
        let y = bend(t, s);
        let a = t.scale(spin, -LEAD);
        let y = t.add(y, a);
        let y = t.clip(y, &[-1.1], &[1.1]);
        let y = t.sub(y, self.at[h].at(0, 1));
        let p = bend(t, fy);
        let p = t.sub(way.at(2, 1), p);
        let a = t.scale(tip, LEAD);
        let p = t.add(p, a);
        let p = t.clip(p, &[-1.3], &[1.3]);
        let p = t.sub(p, self.at[h].at(1, 1));
        let a = t.sub(spin, way.at(3, 1));
        let (y, p, a) = (t.each(self.by_yaw[h], y), t.each(self.by_pitch[h], p), t.each(self.calm[h], a));
        let w = t.add(w, y);
        let w = t.add(w, p);
        t.add(w, a)
    }
}

/// Flinches for one block's dream, `rate` a second.
fn twitches(t: &mut Tape, cl: &Clips, r: &mut Rng, span: usize, rate: f64) -> Vec<Option<X>> {
    let mut o = vec![None; span];
    if rate <= 0.0 { return o; }
    let mut v = vec![vec![F::ZERO; A]; span];
    for l in 0..L {
        if r.f() > rate * span as f64 * DT as f64 { continue; }
        let j = jolt(r, &cl.shape);
        let (a, n) = ((r.next() % span as u64) as usize, 4 + (r.next() % 11) as usize);
        for h in a..(a + n).min(span) { for i in 0..A { v[h][i].set(l, j[i]); } }
    }
    for h in 0..span { if v[h].iter().any(|x| x.abs().gt(F::ZERO).any()) { o[h] = Some(t.put(&v[h])); } }
    o
}

/// Parts of falling short of what was asked, and their weights.
pub const ASKED: [(&str, f32); 28] = [("speed", 1.0), ("spin", 0.4), ("face", 0.5), ("high", 1.0), ("lean", 0.8), ("tip", 0.8), ("feet", 0.5), ("look", 0.4), ("base", 0.4), ("calm", 0.25), ("sole", 1.0), ("pose", 0.8), ("hold", 0.15), ("gait", 1.2), ("clear", 1.0), ("toes", 0.7), ("slip", 2.5), ("hit", 0.1), ("effort", 0.06), ("power", 0.06), ("brace", 0.08), ("rate", 0.3), ("back", 0.2),
    ("head", 1.5), ("trunk", 0.5), ("knock", 0.5), ("hands", 0.4), ("rest", 0.6)];
/// Heel to ball, m.
const FOOT: f32 = 0.2;
/// How many of those are about standing.
const UPRIGHT: usize = 16;

/// How far each axis may be from the neutral stance before a person who stands about looks odd, rad, and how much that shows:
/// in the spine, the legs, neck and twist of the spine, and the arms.
fn stance(cl: &Clips) -> (Vec<f32>, [Vec<f32>; 4]) {
    let (mut loose, mut w) = (vec![0.0; A], [(); 4].map(|_| vec![0f32; A]));
    for (j, axes) in cl.place.iter().enumerate() { for (x, i) in axes.iter().enumerate() { if let Some(i) = *i {
        let n = NAMES[j + 1].trim_end_matches("_l").trim_end_matches("_r");
        let (free, part, much) = match (n, x) {
            ("abdomen" | "thorax" | "chest", 2) => (4.0, 2, 1.0), ("abdomen" | "thorax" | "chest", _) => (3.0, 0, 1.0),
            ("neck" | "head", 2) => (8.0, 2, 0.7), ("neck" | "head", _) => (4.0, 2, 1.0),
            ("thigh", 2) => (8.0, 1, 0.5), ("thigh", _) => (4.0, 1, 0.7), ("shank", _) => (4.0, 1, 1.0), ("foot", _) => (5.0, 1, 0.3),
            ("clav", _) => (4.0, 3, 0.7), ("uarm", 2) => (15.0, 3, 0.5), ("uarm", _) => (7.0, 3, 1.2), ("farm", 0) => (7.0, 3, 1.2), ("farm", _) => (20.0, 3, 0.4), ("hand", _) => (12.0, 3, 0.5),
            _ => (90.0, 1, 0.0),
        };
        loose[i] = free / 57.3;
        w[part][i] = much;
    } } }
    let n: f32 = w.iter().flatten().sum();
    for x in w.iter_mut().flatten() { *x /= n; }
    (loose, w)
}

/// Whether somebody else moves joint `j`, as the gym's rows say.
fn taken(b: f32, j: usize) -> bool { if b > 1.5 { aimed(j) } else if b > 0.5 { arm(j) } else { b < 0.0 && one(j, (-1.0 - b) as usize) } }

/// What sixteen bodies are asked to do, changing at most once in a dream.
struct Task { plain: Vec<X>, wall: X, near: X, gap: X, down: X, held: X, low: Vec<bool>, vel: Vec<X>, face: Vec<X>, crouch: Vec<X>, spot: Vec<X>, still: Vec<X>, tall: Vec<X>, slack: Vec<X>, bow: Vec<X>, busy: X, free: X, spin: [usize; 3], loose: Vec<f32>, spine: X, legs: X, neck: X, arms: X, high: Vec<X>, gun: X, now: [Way; L], to: [Way; L], at: [[f64; 2]; L], when: [usize; L], player: [bool; L], sunk: [f64; L], able: [bool; L], sound: [bool; L], laden: [bool; L], sure: [f32; L], leg: [f32; L], guide: [Option<usize>; L], gait: Vec<[X; 4]>, limbs: [X; 3] }

impl Task {
    fn of(t: &mut Tape, cl: &Clips, r: &mut Rng, rows: &[&[f32]; L], span: usize) -> Self {
        let way = |x: &[f32]| ([x[0] as f64, x[1] as f64], x[2] as f64, x[3] as f64);
        let player: [bool; L] = std::array::from_fn(|l| rows[l][TO + 4] > 0.5);
        let when: [usize; L] = std::array::from_fn(|l| if r.f() < if player[l] { 0.5 } else { 0.3 } { (r.next() % span as u64) as usize } else { span });
        let f = |k: usize| { let mut o = F::ZERO; for l in 0..L { o.set(l, rows[l][k]); } o };
        let (loose, w) = stance(cl);
        let [spine, legs, neck, arms] = w.map(|w| t.vals(&w));
        // What somebody else moves need not look like anything.
        let limbs = limbs(cl).map(|w| { let x: Vec<F> = (0..A).map(|i| { let mut x = F::ZERO; for l in 0..L { x.set(l, if taken(rows[l][BUSY], cl.joint[i]) && arm(cl.joint[i]) { 0.0 } else { w[i] }); } x }).collect(); t.put(&x) });
        Task { now: std::array::from_fn(|l| way(&rows[l][WISH..])), to: std::array::from_fn(|l| way(&rows[l][TO..])), at: std::array::from_fn(|l| [rows[l][WISH + 4] as f64, rows[l][WISH + 5] as f64]), when, player, sunk: std::array::from_fn(|l| sink(rows[l][STILL.start + 24] as f64)), able: std::array::from_fn(|l| plight(rows[l]) == 0 && rows[l][BUSY] < 0.5), sound: std::array::from_fn(|l| plight(rows[l]) == 0), laden: std::array::from_fn(|l| rows[l][BUSY] != 0.0), sure: [0.0; L], leg: std::array::from_fn(|l| rows[l][LEG]), guide: [None; L], gait: vec![], limbs, loose, spine, legs, neck, arms, high: vec![], gun: t.put(&[{ let mut b = F::ZERO; for l in 0..L { b.set(l, (rows[l][BUSY] > 1.5) as u32 as f32); } b }]), spin: [0, 1, 2].map(|j| cl.place[j][2].unwrap()), plain: vec![], wall: t.put(&[f(WALL), F::ZERO, f(WALL + 1)]), near: t.all(NEAR as f32, 1), gap: t.put(&[f(WALL + 2)]), down: t.put(&[f(DOWN)]), held: t.put(&[f(STILL.start + 26), f(STILL.start + 27)]), low: (0..L).map(|l| rows[l][DOWN] > 0.5).collect(), vel: vec![], face: vec![], crouch: vec![], spot: vec![], still: vec![], tall: vec![], slack: vec![], bow: vec![], busy: t.put(&[{ let mut b = F::ZERO; for l in 0..L { b.set(l, match rows[l][BUSY] { x if x < 0.0 => 0.5, x => x.min(1.0) }); } b }]), free: t.put(&[{ let mut b = F::ZERO; for l in 0..L { b.set(l, (rows[l][BUSY] < 1.5) as u32 as f32); } b }]) }
    }

    /// Where a person would be `LEADS` steps from now who does as is asked, seen from the present body: across, ahead, turned.
    fn ahead(&self, l: usize, p: [f64; 2], v: [f64; 2], yaw: f64) -> [[f32; 3]; 2] {
        let (mut now, mut y, mut q, mut u) = (self.now[l], yaw, p, v);
        let mut out = [[0.0; 3]; 2];
        for k in 1..=LEADS[1] {
            now = ease(reach(self.player[l], self.laden[l]), now, self.to[l], y);
            y += (2.5 * wrap(now.1 - y)).clamp(-2.2, 2.2) * DT as f64;
            for i in 0..2 {
                let to = if now.0 == [0.0; 2] { (2.0 * (self.at[l][i] - q[i])).clamp(-0.5, 0.5) } else { now.0[i] };
                u[i] += (to - u[i]) * 0.08;
                q[i] += u[i] * DT as f64;
            }
            if let Some(i) = LEADS.iter().position(|x| *x == k) {
                let d = rot_y(-yaw) * v3(q[0] - p[0], 0.0, q[1] - p[1]);
                out[i] = [d.x as f32 / self.leg[l], d.z as f32 / self.leg[l], wrap(y - yaw) as f32];
            }
        }
        out
    }

    /// Finds the moment of people walking about that is most like body `b`, a step after `a`, and what it is to do; then keeps to it for a while.
    fn follow(&mut self, t: &mut Tape, cl: &Clips, g: &Guide, h: usize, a: &Body, b: &Body) {
        let (pa, pb, p, v, w, y) = (t.get(a.ends).to_vec(), t.get(b.ends).to_vec(), t.get(b.p).to_vec(), t.get(b.v).to_vec(), t.get(b.w)[1], t.get(b.h).to_vec());
        let mut sure = F::ZERO;
        for l in 0..L {
            if let Some(i) = &mut self.guide[l] { *i += 1; }
            if !self.sound[l] || self.now[l].2 > 0.05 { self.guide[l] = None; continue; }
            if h % 8 == 0 || self.when[l] == h {
                let e = |v: &[F], i: usize| v[i].get(l) as f64;
                let yaw = e(&y, 0).atan2(e(&y, 1));
                let u = rot_y(-yaw) * v3(e(&v, 0), 0.0, e(&v, 2));
                let ways = self.ahead(l, [e(&p, 0), e(&p, 2)], [e(&v, 0), e(&v, 2)], yaw);
                let q = traits(|i| pb[i].get(l), |i| pa[i].get(l), [u.x as f32 / self.leg[l], u.z as f32 / self.leg[l]], w.get(l), ways);
                let (far, i) = g.nearest(&q);
                let kept = self.guide[l].and_then(|i| g.far(i, &q).map(|d| (d, i)));
                let (far, i) = match kept { Some(k) if k.0 < 1.3 * far => k, _ => (far, i) };
                self.guide[l] = Some(i);
                self.sure[l] = (2.0 - (far / N as f32).sqrt() / NEARBY).max(0.0).min(1.0);
            }
            sure.set(l, self.sure[l]);
        }
        let row = |l: usize| self.guide[l].map(|i| &cl.rows[(i + 1) * ROW..(i + 2) * ROW]);
        let mut put = |from: usize, n: usize| { let v: Vec<F> = (0..n).map(|j| { let mut x = F::ZERO; for l in 0..L { if let Some(r) = row(l) { x.set(l, r[from + j]); } } x }).collect(); t.put(&v) };
        let (c, e) = (put(F_C, A), put(F_ENDS, 6));
        for l in 0..L { if self.guide[l].is_none() { sure.set(l, 0.0); } }
        let mut y = F::ZERO;
        for l in 0..L { if let Some(i) = self.guide[l] { y.set(l, cl.rows[(i + 1) * ROW + F_P + 1] / cl.leg * self.leg[l]); } }
        self.gait.push([c, e, t.put(&[y]), t.put(&[sure])]);
    }

    /// What is asked at step `h`, of a body last felt as `o`.
    fn next(&mut self, t: &mut Tape, r: &mut Rng, h: usize, o: &Body) {
        let (p, y) = (t.get(o.p), t.get(o.h));
        for l in 0..L {
            if self.when[l] == h {
                let to = &mut self.to[l];
                if self.player[l] { fidget(r, to); } else { match r.next() % 4 {
                    0 => to.0 = [0.0; 2],
                    1 => { let run = r.f() < 0.2; let (y, v) = (to.1 + if run { 0.1 } else { 0.6 } * r.normal(), if run { r.range(2.0, 3.6) } else { r.range(0.3, 1.6) }); to.0 = [y.sin() * v, y.cos() * v]; }
                    2 => to.1 += r.range(-2.5, 2.5),
                    _ => to.2 = if to.2 > 0.0 { 0.0 } else { r.f().sqrt() },
                } }
            }
            // The gym has done the first.
            if h > 0 {
                let g = |x: F| x.get(l) as f64;
                self.now[l] = ease(reach(self.player[l], self.laden[l]), self.now[l], self.to[l], g(y[0]).atan2(g(y[1])));
                if self.now[l].0 != [0.0; 2] { self.at[l] = halt(v3(g(p[0]), 0.0, g(p[2])), self.now[l].0); }
            }
        }
        let low: [f32; L] = std::array::from_fn(|l| self.now[l].2.max(self.sunk[l]) as f32);
        let (a, at) = (&self.now, &self.at);
        let g = |f: &dyn Fn(usize) -> f32| { let mut x = F::ZERO; for l in 0..L { x.set(l, f(l)); } x };
        let stop = |l: usize| a[l].0 == [0.0; 2];
        let pace = |l: usize| a[l].0[0].hypot(a[l].0[1]) as f32;
        self.vel.push(t.put(&[g(&|l| a[l].0[0] as f32), F::ZERO, g(&|l| a[l].0[1] as f32)]));
        self.face.push(t.put(&[g(&|l| a[l].1.sin() as f32), g(&|l| a[l].1.cos() as f32)]));
        self.crouch.push(t.put(&[g(&|l| low[l])]));
        self.spot.push(t.put(&[g(&|l| at[l][0] as f32), F::ZERO, g(&|l| at[l][1] as f32)]));
        self.still.push(t.put(&[g(&|l| stop(l) as u32 as f32)]));
        self.plain.push(t.put(&[g(&|l| (self.able[l] && low[l] == 0.0) as u32 as f32)]));
        self.high.push(t.put(&[g(&|l| (low[l] == 0.0) as u32 as f32)]));
        // Knees are all but straight in standing and bend with every step.
        self.tall.push(t.put(&[g(&|l| self.leg[l] * if stop(l) { HIP as f32 } else { HIP as f32 - 0.015 } * (1.0 - CROUCH as f32 * low[l]))]));
        self.slack.push(t.put(&[g(&|l| if stop(l) { 1.0 / 0.008 } else { 1.0 / (0.02 + 0.01 * pace(l)) })]));
        self.bow.push(t.put(&[g(&|l| 0.15 * low[l] + 0.03 * pace(l))]));
    }

    fn sight(&self, t: &mut Tape, ax: &Axes, now: &Body, o: &Body, set: &Set, h: usize) -> Vec<Seg> {
        let mut v = own(t, ax, now, o, set);
        let c = t.turn(self.vel[h], o.h, -1.0);
        let (sy, cy, s0, c0) = (self.face[h].at(0, 1), self.face[h].at(1, 1), o.h.at(0, 1), o.h.at(1, 1));
        let (a, b, d, e) = (t.mul(sy, c0), t.mul(cy, s0), t.mul(cy, c0), t.mul(sy, s0));
        let (s, k) = (t.sub(a, b), t.add(d, e));
        let d = self.way(t, o, h);
        // As the gym clips it to 0.6 m.
        let n = t.len3(d);
        let n = t.clip(n, &[0.6], &[1e3]);
        let f = t.all(0.6, 1);
        let f = t.div(f, n);
        let d = t.each(d, f);
        v.extend([seg(c.at(0, 1), 1.0), seg(c.at(2, 1), 1.0), seg(s, 1.0), seg(k, 1.0), seg(self.crouch[h], 1.0), seg(d.at(0, 1), 2.0), seg(d.at(2, 1), 2.0), seg(self.busy, 1.0)]);
        // The wall as the game's ray finds it, from the pelvis felt a moment ago.
        let a = t.mul(o.p, self.wall);
        let a = t.sum(a);
        let a = t.sub(a, self.gap);
        let a = t.sub(self.near, a);
        let a = t.clip(a, &[0.0], &[NEAR as f32]);
        let n = t.turn(self.wall, o.h, -1.0);
        let n = t.each(n, a);
        v.extend([seg(n.at(0, 1), -1.0), seg(n.at(2, 1), -1.0), seg(a, 1.0), seg(self.down, 1.0), seg(self.held, 0.25)]);
        v
    }

    /// From a standing body to its spot, in its own axes; nothing for a moving one.
    fn way(&self, t: &mut Tape, o: &Body, h: usize) -> X {
        let zero = t.all(0.0, 1);
        let p = t.row(&[o.p.at(0, 1), zero, o.p.at(2, 1)]);
        let d = t.sub(self.spot[h], p);
        let d = t.each(d, self.still[h]);
        t.turn(d, o.h, -1.0)
    }

    fn miss(&self, t: &mut Tape, ax: &Axes, hold: &Hold, m: &Body, cost: X, set: &Set, h: usize, a: X, last: Option<X>, parts: &mut Vec<X>) -> X {
        let far = |t: &mut Tape, x: X, k: f32| { let x = t.len3(x); t.soft(x, 1.0 / k) };
        let zero = t.all(0.0, 1);
        let mut p = vec![];
        let v = t.turn(self.vel[h], m.h, -1.0);
        let cv = t.scale(m.geo.at(12, 3), 1.0 / 0.7);
        let d = t.sub(cv, v);
        let d = t.row(&[d.at(0, 1), zero, d.at(2, 1)]);
        p.push(far(t, d, 0.25));
        // Turn at a natural pace towards the wanted heading. Only who faces it, near the spot, has come to rest.
        let (mut pace, mut rest) = (F::ZERO, F::ZERO);
        {
            let (f, o, p, s) = (t.get(self.face[h]), t.get(m.h), t.get(m.p), t.get(self.spot[h]));
            let still = t.get(self.still[h])[0];
            for l in 0..L {
                let g = |x: F| x.get(l);
                let off = (g(f[0]) * g(o[1]) - g(f[1]) * g(o[0])).atan2(g(f[1]) * g(o[1]) + g(f[0]) * g(o[0]));
                pace.set(l, (2.5 * off).clamp(-2.2, 2.2));
                let far = (g(s[0]) - g(p[0])).hypot(g(s[2]) - g(p[2]));
                rest.set(l, g(still) * (1.6 - 4.0 * off.abs()).clamp(0.0, 1.0) * (2.2 - 5.0 * far).clamp(0.0, 1.0));
            }
        }
        let (pace, at_rest) = (t.put(&[pace]), t.put(&[rest]));
        let w = t.sub(m.w.at(1, 1), pace);
        p.push(t.soft(w, 1.0 / 0.6));
        let d = t.sub(self.face[h], m.h);
        let d = t.row(&[d, zero]);
        p.push(far(t, d, 0.3));
        let y = t.sub(m.p.at(1, 1), self.tall[h]);
        // A little either way is nobody's business.
        let b = t.mul(y, self.slack[h]);
        let b = t.clip(b, &[-1.0], &[1.0]);
        let b = t.div(b, self.slack[h]);
        let y = t.sub(y, b);
        // Coarse, and fine for the last centimetre, where knees are straight or not.
        let fine = t.mul(y, self.slack[h]);
        let fine = t.soft(fine, 1.0);
        let k = t.line(fine, 0.25, 1.0);
        let fine = t.div(fine, k);
        let y = t.soft(y, 1.0 / 0.04);
        let fine = t.scale(fine, 0.3);
        p.push(t.add(y, fine));
        let c = m.geo;
        // Whoever aims high leans back for it.
        let ahead = hold.tip.into_iter().fold(c.at(2, 1), |x, i| t.sub(x, hold.base[h].at(i, 1)));
        // Going low, the trunk comes forward over the feet.
        let low = t.scale(self.crouch[h], 0.3);
        let ahead = t.sub(ahead, low);
        let l = t.row(&[c.at(0, 1), zero, ahead]);
        let l = t.len3(l);
        let l = band(t, l, 0.05);
        let l = t.sub(l, self.bow[h]);
        let l = t.clip(l, &[0.0], &[2.0]);
        p.push(t.soft(l, 1.0 / 0.12));
        // Where the body will be carried by its own speed, against the middle of its feet; only for standing.
        let r = t.scale(c.at(9, 3), 1.0 / 3.0);
        let g = t.scale(cv, 0.32);
        let r = t.add(r, g);
        let f = t.add(m.ends.at(0, 3), m.ends.at(3, 3));
        let f = t.scale(f, 0.5);
        let i = t.all(1.0, 1);
        let i = t.div(i, set.short);
        let f = t.each(f, i);
        let r = t.sub(r, f);
        let r = t.row(&[r.at(0, 1), zero, r.at(2, 1)]);
        let r = t.each(r, self.still[h]);
        let r = t.len3(r);
        let r = band(t, r, 0.03);
        let r = t.soft(r, 1.0 / 0.06);
        let k = t.line(at_rest, 0.6, 0.4);
        p.push(t.mul(r, k));
        // Feet of a standing body have no reason to travel, and get there in one quick step rather than in many small ones.
        let mut q = zero;
        for i in [0, 3, 6, 9] { let s = t.row(&[m.skid.at(3 * i, 1), zero, m.skid.at(3 * i + 2, 1)]); let s = t.len3(s); let k = t.line(s, 1.0, 0.25); let s = t.div(s, k); q = t.add(q, s); }
        let q = t.mul(q, at_rest);
        let q = t.scale(q, 0.25);
        p.push(q);
        // The face is upright unless someone else has the neck.
        let l = t.row(&[c.at(6, 1), zero, c.at(8, 1)]);
        let l = t.len3(l);
        let l = band(t, l, 0.12);
        let l = t.soft(l, 1.0 / 0.15);
        p.push(t.mul(l, self.free));
        // A standing body ends up with its feet side by side, about as wide as the hips.
        let d = t.sub(m.ends.at(0, 3), m.ends.at(3, 3));
        let long = band(t, d.at(2, 1), 0.13);
        let wide = t.line(d.at(0, 1), 1.0, -0.23);
        let wide = band(t, wide, 0.09);
        let d = t.row(&[long, zero, wide]);
        let d = far(t, d, 0.1);
        p.push(t.mul(d, at_rest));
        // Hips and spine come to rest.
        let z = t.row(&self.spin.map(|i| m.cd.at(i, 1)));
        let (w, z) = (t.len3(m.w), t.len3(z));
        let w = t.add(w, z);
        let w = t.soft(w, 1.0 / 0.2);
        p.push(t.mul(w, at_rest));
        // Both soles are down.
        let mut up = zero;
        for i in 0..12 { let y = t.line(m.dots.at(3 * i + 1, 1), 1.0, -0.012); let y = t.clip(y, &[0.0], &[0.12]); up = t.add(up, y); }
        let up = t.scale(up, 1.0 / (12.0 * 0.03));
        p.push(t.mul(up, at_rest));
        // Who stands about has a neutral stance and hanging arms.
        let d = t.sub(m.c, ax.rest);
        let d = t.sub(d, hold.base[h]);
        let lo: Vec<f32> = self.loose.iter().map(|x| -x).collect();
        let b = t.clip(d, &lo, &self.loose);
        let d = t.sub(d, b);
        let d = t.soft(d, 1.0 / 0.12);
        let [spine, legs, neck, arms] = [self.spine, self.legs, self.neck, self.arms].map(|w| { let x = t.mul(d, w); t.sum(x) });
        // Trunk and head are carried the same way in walking; legs and arms then have other work.
        let neck = t.mul(neck, self.plain[h]);
        let arms = t.mul(arms, self.plain[h]);
        let x = t.add(spine, neck);
        let x = t.mul(x, self.high[h]);
        let y = t.add(legs, arms);
        let y = t.mul(y, at_rest);
        let y = t.mul(y, self.high[h]);
        p.push(t.add(x, y));
        // The chest is a steady rest for a pistol, walking or not.
        let (spin, tip) = hold.rates(t, m);
        let spin = t.sub(spin, hold.way[h].at(3, 1));
        let (spin, tip) = (t.soft(spin, 1.0 / 0.3), t.soft(tip, 1.0 / 0.3));
        let x = t.add(spin, tip);
        p.push(t.mul(x, self.gun));
        // Whoever moves does it as people do: legs, feet, and what else is free.
        let [c, e, y, sure] = self.gait[h];
        let y = t.sub(m.p.at(1, 1), y);
        let y = t.soft(y, 1.0 / 0.015);
        let y = t.scale(y, 0.4);
        let d = t.sub(m.c, c);
        let d = t.soft(d, 1.0 / 0.15);
        let [legs, trunk, arms] = self.limbs.map(|w| { let x = t.mul(d, w); t.sum(x) });
        let d = t.sub(m.ends.at(0, 6), e);
        let feet = far(t, d, 0.05);
        let feet = t.mean(feet);
        let (trunk, arms) = (t.scale(trunk, 0.3), t.scale(arms, 0.4));
        let (trunk, arms) = (t.mul(trunk, self.free), arms);
        let x = [feet, y, trunk, arms].into_iter().fold(legs, |a, b| t.add(a, b));
        let k = t.line(at_rest, -0.5, 0.5);
        let k = t.mul(k, sure);
        p.push(t.mul(x, k));
        p.push(clash(t, m));
        // Feet point where the hips do, the toes a little outwards, and nobody stands about with twisted legs.
        let mut x = zero;
        for (heel, out) in [(0, -0.1), (6, 0.1)] {
            let (a, b) = (t.add(m.dots.at(3 * heel, 3), m.dots.at(3 * heel + 3, 3)), t.add(m.dots.at(3 * heel + 6, 3), m.dots.at(3 * heel + 9, 3)));
            let d = t.sub(b, a);
            let y = t.line(d.at(0, 1), 0.5 / FOOT, out);
            let y = band(t, y, 0.12);
            let y = t.soft(y, 1.0 / 0.25);
            x = t.add(x, y);
        }
        let k = t.line(at_rest, 0.35, 0.15);
        p.push(t.mul(x, k));
        p.push(t.clip(cost.at(0, 1), &[0.0], &[9.0]));
        let y = t.line(cost.at(1, 1), 1.0, -2.0);
        p.push(t.clip(y, &[0.0], &[5.0]));
        p.push(t.clip(cost.at(2, 1), &[0.0], &[90.0]));
        p.push(t.clip(cost.at(3, 1), &[0.0], &[90.0]));
        let b = a.at(A, 3);
        let b = t.mul(b, b);
        p.push(t.mean(b));
        p.push(match last { Some(l) => { let d = t.sub(a, l); let d = t.mul(d, d); t.mean(d) } None => zero });
        let d = self.way(t, m, h);
        let d = t.len3(d);
        let d = band(t, d, 0.2);
        p.push(t.soft(d, 1.0 / 0.2));
        // Hope of staying up fades with height. It only weighs; nothing is gained by losing it.
        let tall = t.get(self.tall[h])[0];
        let high = t.get(m.p)[1];
        let mut hope = ((high - tall) * F::of(5.0) + F::of(1.7)).clamp(F::ZERO, F::ONE);
        for l in 0..L { if self.low[l] { hope.set(l, 0.0); } }
        let (hope, lost) = (t.put(&[hope]), t.put(&[F::ONE - hope]));
        // Coming down on the head, or on the trunk, before it touches.
        let fall = |t: &mut Tape, dots: Range<usize>, from: f32| {
            let mut all = zero;
            let n = dots.len() as f32;
            for i in dots {
                let y = t.line(m.dots.at(3 * i + 1, 1), -1.0 / from, 1.0);
                let y = t.clip(y, &[0.0], &[1.0]);
                let v = t.clip(m.skid.at(3 * i + 1, 1), &[-9.0], &[0.0]);
                let v = t.mul(v, v);
                let y = t.mul(y, v);
                all = t.add(all, y);
            }
            t.scale(all, 1.0 / n)
        };
        let head = fall(t, 18..22, 0.5);
        p.push(t.clip(head, &[0.0], &[12.0]));
        let trunk = fall(t, 12..18, 0.35);
        p.push(t.clip(trunk, &[0.0], &[12.0]));
        let y = t.line(cost.at(5, 1), 0.4, 0.0);
        let y = t.add(y, cost.at(4, 1));
        p.push(t.clip(y, &[0.0], &[8.0]));
        // In a fall the hands get to the ground before the chest does.
        let mut far = zero;
        let c = t.add(m.dots.at(3 * 16 + 1, 1), m.dots.at(3 * 17 + 1, 1));
        let c = t.scale(c, 0.5);
        for i in [24, 25] { let y = t.sub(m.dots.at(3 * i + 1, 1), c); let y = t.line(y, 2.0, 0.9); let y = t.clip(y, &[0.0], &[3.0]); far = t.add(far, y); }
        let sink = { let v = t.get(m.skid)[3 * 17 + 1]; (F::ZERO - v).clamp(F::ZERO, F::ONE) };
        let sink = t.put(&[sink]);
        let far = t.mul(far, sink);
        p.push(t.mul(far, lost));
        // Down, a body comes to rest.
        let a = t.scale(m.cd, 0.3);
        let a = t.mul(a, a);
        let a = t.mean(a);
        let b = t.mul(cv, cv);
        let b = t.sum(b);
        let b = t.scale(b, 0.5);
        let a = t.add(a, b);
        let a = t.clip(a, &[0.0], &[6.0]);
        p.push(t.mul(a, lost));
        for i in 0..UPRIGHT { p[i] = t.mul(p[i], hope); }
        p[22] = t.mul(p[22], hope);
        let mut all = t.all(0.0, 1);
        for (i, x) in p.iter().enumerate() { let y = t.clip(*x, &[-1.0], &[20.0]); let y = t.scale(y, ASKED[i].1); all = t.add(all, y); }
        parts.extend(p);
        all
    }
}

/// x with everything within `k` of zero counted as zero.
fn band(t: &mut Tape, x: X, k: f32) -> X { let c = t.clip(x, &[-k], &[k]); t.sub(x, c) }

/// How close the legs come to catching on each other: feet, then shins, as rows of points along their middle.
fn clash(t: &mut Tape, m: &Body) -> X {
    let mean = |t: &mut Tape, i: usize| { let x = t.add(m.dots.at(3 * i, 3), m.dots.at(3 * i + 3, 3)); t.scale(x, 0.5) };
    let (up, back) = (t.vals(&[0.0, 0.09, 0.0]), t.vals(&[0.0, 0.0, -0.05]));
    let near = |t: &mut Tape, along: &[f32], a: [(X, X); 2], room: f32, high: f32| {
        let [l, r] = a.map(|(from, to)| { let d = t.sub(to, from); along.iter().map(|k| { let x = t.scale(d, *k); t.add(from, x) }).collect::<Vec<_>>() });
        let n = along.len();
        let (a, b): (Vec<X>, Vec<X>) = (0..n * n).map(|i| (l[i / n], r[i % n])).unzip();
        let (a, b) = (t.row(&a), t.row(&b));
        let d = t.sub(a, b);
        let flat = t.vals(&[1.0, high, 1.0].repeat(n * n));
        let d = t.mul(d, flat);
        let d = t.len3(d);
        let d = t.line(d, -1.0 / 0.03, (room + 0.03) / 0.03);
        let d = t.clip(d, &vec![0.0; n * n], &vec![3.0; n * n]);
        let d = t.mul(d, d);
        t.sum(d)
    };
    let [hl, bl, hr, br] = [0, 2, 6, 8].map(|i| mean(t, i));
    let feet = near(t, &[0.0, 0.35, 0.7, 1.0, 1.3], [(hl, bl), (hr, br)], 0.10, 1.2);
    let [al, ar] = [hl, hr].map(|x| t.add(x, up));
    let [kl, kr] = [26, 27].map(|i| t.add(m.dots.at(3 * i, 3), back));
    let shins = near(t, &[0.1, 0.4, 0.7, 1.0], [(al, kl), (ar, kr)], 0.105, 1.0);
    let x = t.add(feet, shins);
    t.scale(x, 0.3)
}

/// Weights of the legs, of the twist of the trunk, and of the arms, each adding up to one.
fn limbs(cl: &Clips) -> [Vec<f32>; 3] {
    let mut w = [(); 3].map(|_| vec![0f32; A]);
    for (j, axes) in cl.place.iter().enumerate() { for (x, i) in axes.iter().enumerate() { if let Some(i) = *i { if j >= 5 || j < 3 && x == 2 { w[if j >= 13 { 0 } else if arm(j) { 2 } else { 1 }][i] = cl.share[i]; } } } }
    for w in &mut w { let s: f32 = w.iter().sum(); for x in w { *x /= s; } }
    w
}

/// Steps ahead at which a walk is compared with where it has to go.
const LEADS: [usize; 2] = [15, 30];
/// What a walk is compared by: feet and hands against the hips, how the feet move, travel, turning, and where it goes.
const N: usize = 23;
/// Within this much of each of those, on average, somebody is a good example.
const NEARBY: f32 = 0.7;

fn traits(ends: impl Fn(usize) -> f32, was: impl Fn(usize) -> f32, v: [f32; 2], spin: f32, ways: [[f32; 3]; 2]) -> [f32; N] {
    let mut o = [0.0; N];
    for i in 0..6 { o[i] = ends(i) / 0.10; o[6 + i] = (ends(i) - was(i)) / DT / 1.0; }
    (o[12], o[13], o[14]) = (v[0] / 0.25, v[1] / 0.25, spin / 1.0);
    for (k, w) in ways.iter().enumerate() { let far = [0.10, 0.15][k]; o[15 + 3 * k] = w[0] / far; o[16 + 3 * k] = w[1] / far; o[17 + 3 * k] = w[2] / [0.3, 0.35][k]; }
    (o[21], o[22]) = (ends(8) / 0.4, ends(11) / 0.4);
    o
}

/// Moments of people standing, walking and turning, to find the one a body may take as its example.
pub struct Guide { rows: Vec<u32>, slot: Vec<u32>, like: Vec<[f32; N]>, coarse: Vec<[F; N]> }
/// The search looks at one moment in so many, then around the best.
const SKIP: usize = 4;

impl Guide {
    /// `worth` says which clips are good examples, by their names.
    pub fn new(g: &Gym, cl: &Clips, worth: impl Fn(&str) -> f32) -> Self {
        let (mut o, mut at) = (Guide { rows: vec![], slot: vec![u32::MAX; cl.rows.len() / ROW], like: vec![], coarse: vec![] }, 0);
        let row = |i: usize| &cl.rows[i * ROW..(i + 1) * ROW];
        for (name, n) in g.clips() {
            for i in at + 1..(at + n).saturating_sub(LEADS[1] + 12) {
                if worth(&name) <= 0.0 { break; }
                let (x, b) = (row(i), row(i - 1));
                if x[F_P + 1] < 0.88 * cl.leg * HIP as f32 || x[F_UP + 1] < 0.93 { continue; }
                let yaw = x[F_YAW] as f64;
                let ways = LEADS.map(|k| { let y = row(i + k); let d = rot_y(-yaw) * v3((y[F_P] - x[F_P]) as f64, 0.0, (y[F_P + 2] - x[F_P + 2]) as f64); [d.x as f32 / cl.leg, d.z as f32 / cl.leg, wrap(y[F_YAW] as f64 - yaw) as f32] });
                let q = traits(|k| x[F_ENDS + k], |k| b[F_ENDS + k], [x[F_V] / cl.leg, x[F_V + 2] / cl.leg], x[F_SPIN], ways);
                let s = o.rows.len();
                if s % (SKIP * L) == 0 { o.coarse.push([F::of(1e6); N]); }
                if s % SKIP == 0 { for k in 0..N { o.coarse[s / (SKIP * L)][k].set(s / SKIP % L, q[k]); } }
                o.slot[i] = s as u32;
                o.rows.push(i as u32);
                o.like.push(q);
            }
            at += n;
        }
        o
    }

    pub fn len(&self) -> usize { self.rows.len() }

    /// Squared distance and row of the best.
    fn nearest(&self, q: &[f32; N]) -> (f32, usize) {
        let wide = q.map(F::of);
        let (mut best, mut at) = (f32::INFINITY, 0);
        for (b, x) in self.coarse.iter().enumerate() {
            let mut s = F::ZERO;
            for k in 0..N { let d = x[k] - wide[k]; s = d.mla(d, s); }
            if s.lt(F::of(best)).any() { for l in 0..L { if s.get(l) < best { (best, at) = (s.get(l), (b * L + l) * SKIP); } } }
        }
        let at = at.min(self.rows.len() - 1);
        let near = at.saturating_sub(SKIP - 1)..(at + SKIP).min(self.rows.len());
        near.map(|s| (self.off(s, q), self.rows[s] as usize)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
    }

    fn off(&self, s: usize, q: &[f32; N]) -> f32 { self.like[s].iter().zip(q).map(|(a, b)| (a - b).powi(2)).sum() }

    fn far(&self, row: usize, q: &[f32; N]) -> Option<f32> { self.slot.get(row).filter(|s| **s != u32::MAX).map(|s| self.off(*s as usize, q)) }
}

/// What the judge sees of one moment: joints and their speeds, tilt, travel, turning, trunk, head and centre of mass, feet and hands, height.
const GLANCE: usize = 2 * A + 3 + 3 + 1 + 12 + 12 + 1;
/// Steps between the two moments it compares.
const GAP: usize = 5;
/// Tells people from the simulated ones by two moments a tenth of a second apart, and so what looks human.
pub struct Judge { pub net: Net, frames: Vec<u32>, cum: Vec<f32> }

impl Judge {
    /// `worth` is how good an example each clip is, by its name.
    pub fn new(g: &Gym, worth: impl Fn(&str) -> f32, r: &mut Rng) -> Self {
        let (mut frames, mut cum, mut a, mut at) = (vec![], vec![], 0.0, 0);
        for (name, n) in g.clips() {
            let w = worth(&name);
            for i in GAP + 1..n - 1 { if w > 0.0 { a += w; frames.push((at + i) as u32); cum.push(a); } }
            at += n;
        }
        Judge { net: Net::new(&[2 * GLANCE, 512, 256, 1], 0.1, 2e6, r), frames, cum }
    }

    fn clip(&self, cl: &Clips, i: usize, o: &mut Vec<f32>) {
        let f = |i: usize| &cl.rows[i * ROW..(i + 1) * ROW];
        let (x, a, b) = (f(i), f(i - 1), f(i + 1));
        o.extend(&x[F_C..F_C + A]);
        o.extend((0..A).map(|k| (b[F_C + k] - a[F_C + k]) * 0.05 / DT));
        o.extend(&x[F_UP..F_UP + 3]);
        o.extend(x[F_V..F_V + 3].iter().map(|v| v * 0.7));
        o.push(x[F_SPIN] * 0.3);
        o.extend(&x[F_GEO..F_GEO + 24]);
        o.push(x[F_P + 1] * 4.0 / cl.leg);
    }

    /// Blocks of examples, raw.
    pub fn people(&self, cl: &Clips, n: usize, r: &mut Rng) -> Vec<Vec<F>> {
        (0..n).map(|_| {
            let rows: Vec<Vec<f32>> = (0..L).map(|_| {
                let x = r.f() as f32 * self.cum[self.cum.len() - 1];
                let i = self.frames[self.cum.partition_point(|c| *c < x).min(self.frames.len() - 1)] as usize;
                let mut o = vec![];
                self.clip(cl, i - GAP, &mut o);
                self.clip(cl, i, &mut o);
                o
            }).collect();
            let mut x = vec![F::ZERO; 2 * GLANCE];
            turn_in(std::array::from_fn(|l| &rows[l][..]), &mut x);
            x
        }).collect()
    }
}

fn glance(m: &Body) -> Vec<Seg> {
    vec![seg(m.c, 1.0), seg(m.cd, 0.1), m.felt[1], m.felt[2], seg(m.w.at(1, 1), 0.3), seg(m.geo.at(0, 12), 1.0), seg(m.ends, 1.0), Seg { c: 0.0, ..m.felt[0] }]
}

/// Numbers in the space of skills, and the spread of each when practising.
pub const Z: usize = 32;
const SPREAD: f32 = 0.3;
/// Cost of telling the body something its habits would not have done.
const TELL: f32 = 0.02;
/// How many of `sight`'s rows are the body's own senses.
const OWN: usize = 12;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// One network that corrects the clip's pose.
    Follow,
    /// A coach sees the clip and nudges the habits; the body turns nudged habits into muscle commands without seeing any clip.
    Skill,
    /// The coach's place is taken by a will that knows what the game asks and sees no clip.
    Will,
    /// One small network that learned from the will and its body, quick enough for the game.
    One,
    /// One small network that gets up from the floor. Clips say how in practice, but it never sees them.
    Riser,
}

impl Kind {
    /// Three networks rather than one.
    fn split(self) -> bool { matches!(self, Kind::Skill | Kind::Will) }
    /// Does as the game asks, with no clip.
    pub fn obeys(self) -> bool { matches!(self, Kind::Will | Kind::One) }
}

/// Follow, One, Riser: the network. Skill: coach, habits, body. Will: will, habits, body.
pub struct Mind { pub kind: Kind, pub nets: Vec<Net> }

impl Mind {
    pub fn follow(r: &mut Rng) -> Self { Mind { kind: Kind::Follow, nets: vec![Net::new(&[OBS, 768, 512, 256, OUT], 0.01, 3e7, r)] } }
    /// Takes over the follower's sense of what inputs usually are.
    pub fn skill(from: &Net, r: &mut Rng) -> Self {
        let mut n = vec![Net::new(&[OBS, 768, 512, 256, Z], 0.01, 3e7, r), Net::new(&[SELF, 512, 256, Z], 0.01, 3e7, r), Net::new(&[SELF + Z, 512, 384, 256, OUT], 0.01, 3e7, r)];
        for x in &mut n {
            let k = x.norm.mean.len();
            for i in 0..k.min(if k == SELF + Z { SELF } else { k }) { x.norm.mean[i] = from.norm.mean[i]; x.norm.var[i] = from.norm.var[i]; }
            x.norm.settle();
        }
        Mind { kind: Kind::Skill, nets: n }
    }
    /// A pupil that has its senses scaled as the will's are.
    pub fn one(from: &Mind, hid: &[usize], r: &mut Rng) -> Self {
        let mut d = vec![SELF + ASK]; d.extend(hid); d.push(OUT);
        let mut n = Net::new(&d, 0.1, 3e7, r);
        n.norm = from.nets[0].norm.clone();
        Mind { kind: Kind::One, nets: vec![n] }
    }
    /// The weights file of `person::track::Skills`.
    pub fn export(&self) -> Vec<u8> {
        assert!(self.kind.obeys() || self.kind == Kind::Riser);
        if self.nets.len() == 1 { return self.nets[0].export(); }
        let mut o = b"PGS1".to_vec();
        for n in &self.nets { let b = n.export(); o.extend((b.len() as u32).to_le_bytes()); o.extend(b); }
        o
    }
    /// More senses for the will, unused until it learns to.
    pub fn grow(&mut self) { if self.kind.obeys() { self.nets[0].grow(SELF + ASK); } }
    pub fn riser(b: &[u8]) -> Self { Mind { kind: Kind::Riser, nets: vec![Net::import(b, 3e7)] } }
    /// Reads what `export` wrote.
    pub fn import(b: &[u8]) -> Self {
        let mut b = b.strip_prefix(b"PGS1").expect("a file of three networks");
        let nets = (0..3).map(|_| { let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize; let x = Net::import(&b[4..4 + n], 3e7); b = &b[4 + n..]; x }).collect();
        Mind { kind: Kind::Will, nets }
    }
    /// A will to train on top of learned skills.
    pub fn will(mut self, r: &mut Rng) -> Self {
        let mut n = Net::new(&[SELF + ASK, 512, 384, 256, Z], 0.01, 3e7, r);
        for i in 0..SELF { n.norm.mean[i] = self.nets[1].norm.mean[i]; n.norm.var[i] = self.nets[1].norm.var[i]; }
        n.norm.settle();
        self.nets[0] = n;
        Mind { kind: Kind::Will, nets: self.nets }
    }
    pub fn lesson(&self) -> Lesson { match self.kind { Kind::Follow => Lesson::Follow, Kind::Skill => Lesson::Free, Kind::Will | Kind::One => Lesson::Obey, Kind::Riser => Lesson::Rise } }
    /// `lr`: for the first network and for the others.
    pub fn learn(&mut self, g: &[Vec<Grad>], lr: [f32; 2]) -> f32 {
        let mut all = 0f32;
        for (i, n) in self.nets.iter_mut().enumerate() { let lr = lr[i.min(1)]; if lr == 0.0 { continue; } let g: Vec<&Grad> = g.iter().map(|g| &g[i]).collect(); all += n.learn(&g, lr, 1.0).powi(2); }
        all.sqrt()
    }
    pub fn save(&self, f: &mut impl std::io::Write) { f.write_all(&(self.kind as u32).to_le_bytes()).unwrap(); f.write_all(&(self.nets.len() as u32).to_le_bytes()).unwrap(); for n in &self.nets { n.save(f); } }
    pub fn load(f: &mut impl std::io::Read) -> Self {
        let mut g = || { let mut b = [0u8; 4]; f.read_exact(&mut b).unwrap(); u32::from_le_bytes(b) };
        let (k, n) = (g(), g());
        Mind { kind: [Kind::Follow, Kind::Skill, Kind::Will, Kind::One, Kind::Riser][k as usize], nets: (0..n).map(|_| Net::load(f, 3e7)).collect() }
    }
}

/// Where one step's thinking sits on a tape.
struct Thought { sees: Vec<Seg>, tells: Vec<Seg>, nudge: X, habit: X, marks: [usize; 2] }

/// One thread's desk.
pub struct Worker { tapes: Vec<Tape>, world: Memo, mind: Vec<Memo>, live: Vec<Memo>, pub gw: Grad, pub gm: Vec<Grad>, look: Memo, seen: Memo, pub gj: Grad, pub rng: Rng, noise: Vec<F>, nb: usize }

/// Sums over a pass: the whole, then the parts.
pub type Tally = Vec<f64>;

impl Worker {
    pub fn new(seed: u64, blocks: usize, span: usize, live: usize, world: &World, mind: &Mind, judge: &Judge) -> Self {
        let mut rng = Rng::new(seed);
        let mut noise = vec![F::ZERO; 1 << 14];
        for x in &mut noise { for l in 0..L { x.set(l, rng.normal() as f32); } }
        let memos = |b: usize, s: usize| mind.nets.iter().map(|n| n.memo(b, s)).collect();
        Worker { tapes: (0..blocks).map(|_| Tape::default()).collect(), world: world.net.memo(blocks, span), mind: memos(blocks, span), live: memos(live.next_multiple_of(2), 1), gw: world.net.grads(), look: judge.net.memo(blocks, span), seen: judge.net.memo(blocks, 4), gj: judge.net.grads(), gm: mind.nets.iter().map(|n| n.grads()).collect(), rng, noise, nb: blocks }
    }

    /// Slopes of the model's error over `k` steps of real motion; `share` scales the loss to a mean over all threads.
    pub fn study(&mut self, w: &World, past: &Past, cl: &Clips, k: usize, share: f32) -> Tally {
        let mut st = vec![];
        for t in &mut self.tapes {
            t.clear();
            let pick: [(usize, usize); L] = std::array::from_fn(|_| past.run(k, &mut self.rng));
            let x: Vec<X> = (0..=k).map(|j| gather(t, |l| past.at(pick[l].0 + j, pick[l].1))).collect();
            let s = set(t, cl, x[0], &std::array::from_fn(|l| past.at(pick[l].0, pick[l].1)));
            let y: Vec<Body> = x.iter().map(|x| Body::of(t, *x, &s)).collect();
            let b = y[0].clone();
            st.push((x, s, b, t.all(0.0, 1), vec![], vec![], vec![], y));
        }
        for h in 0..k {
            for (b, (t, (x, s, n, _, segs, marks, _, _))) in self.tapes.iter_mut().zip(&mut st).enumerate() {
                marks.push(t.mark());
                let y = x[h + 1];
                let v = w.inputs(t, n, y.at(WANT.start, A), y.at(BR.start, 3), y.at(PUSH.start, 21), s);
                feed(t, &w.net, &v, w.net.slot(&mut self.world, h, b), None);
                segs.push(v);
                marks.push(t.mark());
            }
            w.net.forward(&mut self.world, h);
            for (b, (t, (x, s, n, all, _, _, outs, y0))) in self.tapes.iter_mut().zip(&mut st).enumerate() {
                let y = w.read(t, &self.world, h, b);
                outs.push(y);
                let q = x[h + 1];
                let (m, cost) = w.step(t, n, y, q.at(WANT.start, A), q.at(BR.start, 3), s);
                let e = w.error(t, &m, cost, &y0[h + 1], q.at(COST.start, 4));
                *all = t.add(*all, e);
                *n = m;
            }
        }
        let mut sum = 0.0;
        let sc = share / (k * self.nb * L) as f32;
        let mut at = vec![];
        for (t, s) in self.tapes.iter_mut().zip(&st) { t.open(); t.seed(s.3, F::of(sc)); sum += t.get(s.3)[0].sum() as f64 / (k * L * self.nb) as f64; at.push(t.mark()); }
        for h in (0..k).rev() {
            for (b, (t, s)) in self.tapes.iter_mut().zip(&st).enumerate() { t.back(s.5[2 * h + 1], at[b]); at[b] = s.5[2 * h + 1]; w.unread(t, s.6[h], &mut self.world, h, b); }
            w.net.backward(&mut self.world, h);
            for (b, (t, s)) in self.tapes.iter_mut().zip(&st).enumerate() {
                let d: Vec<F> = w.net.in_slope(&self.world, b).to_vec();
                pull(t, &w.net, &s.4[h], w.net.slot(&mut self.world, h, b), &d);
                t.back(s.5[2 * h], at[b]);
                at[b] = s.5[2 * h];
            }
        }
        w.net.slopes(&mut self.world, k, &mut self.gw);
        vec![sum]
    }

    /// The judge's slopes from clips and from bodies on their feet that were not asked to crouch or hold anything. Gives its mean mark for each.
    pub fn teach(&mut self, j: &Judge, past: &Past, cl: &Clips, share: f32) -> Tally {
        let (n, k) = (self.nb, 4);
        let half = n / 2;
        let mut marks = vec![0.0; 2];
        for h in 0..k {
            let mut x = j.people(cl, half, &mut self.rng);
            for t in &mut self.tapes[half..] {
                t.clear();
                let r = &mut self.rng;
                let pick: [(usize, usize); L] = std::array::from_fn(|_| loop {
                    let (i, e) = past.run(GAP, r);
                    let x = past.at(i + GAP, e);
                    if plain(x) { break (i, e); }
                });
                let (a, b) = (gather(t, |l| past.at(pick[l].0, pick[l].1)), gather(t, |l| past.at(pick[l].0 + GAP, pick[l].1)));
                let s = set(t, cl, a, &std::array::from_fn(|l| past.at(pick[l].0, pick[l].1)));
                let mut v = glance(&Body::of(t, a, &s));
                v.extend(glance(&Body::of(t, b, &s)));
                x.push(v.iter().flat_map(|g| t.get(g.x).iter().map(|x| x.mla(F::of(g.k), F::of(g.c))).collect::<Vec<_>>()).collect());
            }
            for (b, x) in x.iter().enumerate() {
                let i = (self.rng.next() % (self.noise.len() - 2 * GLANCE) as u64) as usize;
                for (q, (o, v)) in j.net.slot(&mut self.seen, h, b).iter_mut().zip(x).enumerate() { *o = j.net.scaled(q, *v) + self.noise[i + q] * 0.15; }
            }
            j.net.forward(&mut self.seen, h);
        }
        for h in (0..k).rev() {
            for b in 0..n {
                let (i, want) = if b < half { (0, F::ONE) } else { (1, F::of(-1.0)) };
                let y = j.net.out(&self.seen, h, b)[0];
                marks[i] += y.sum() as f64 / (half * k * L) as f64;
                j.net.out_slope(&mut self.seen, h, b)[0] = (y - want) * (share / (n * k * L) as f32);
            }
            j.net.backward(&mut self.seen, h);
        }
        j.net.slopes(&mut self.seen, k, &mut self.gj);
        marks
    }

    /// From what each block sees at step `h` to its muscle outputs, on the tapes.
    fn think(&mut self, mind: &Mind, h: usize, sees: Vec<Vec<Seg>>) -> Vec<(X, Thought)> {
        let Worker { tapes, mind: memo, rng, noise, .. } = self;
        let n = &mind.nets;
        for (b, (t, v)) in tapes.iter().zip(&sees).enumerate() {
            feed(t, &n[0], v, n[0].slot(&mut memo[0], h, b), Some((noise, rng, 0.01, FELT)));
            if mind.kind.split() { feed(t, &n[1], &v[..OWN], n[1].slot(&mut memo[1], h, b), Some((noise, rng, 0.01, FELT))); }
        }
        n[0].forward(&mut memo[0], h);
        if !mind.kind.split() {
            return tapes.iter_mut().zip(sees).enumerate().map(|(b, (t, sees))| { let m = t.mark(); let a = t.put(n[0].out(&memo[0], h, b)); (a, Thought { sees, tells: vec![], nudge: a, habit: a, marks: [m, m] }) }).collect();
        }
        n[1].forward(&mut memo[1], h);
        let th: Vec<Thought> = tapes.iter_mut().zip(sees).enumerate().map(|(b, (t, sees))| {
            let m0 = t.mark();
            let (nudge, habit) = (t.put(n[0].out(&memo[0], h, b)), t.put(n[1].out(&memo[1], h, b)));
            let i = (rng.next() % (noise.len() - Z) as u64) as usize;
            let wob: Vec<F> = noise[i..i + Z].iter().map(|x| *x * SPREAD).collect();
            let wob = t.put(&wob);
            let z = t.add(nudge, habit);
            let z = t.add(z, wob);
            let mut tells = sees[..OWN].to_vec();
            tells.push(seg(z, 1.0));
            feed(t, &n[2], &tells, n[2].slot(&mut memo[2], h, b), Some((noise, rng, 0.01, FELT)));
            Thought { sees, tells, nudge, habit, marks: [m0, t.mark()] }
        }).collect();
        n[2].forward(&mut memo[2], h);
        tapes.iter_mut().zip(th).enumerate().map(|(b, (t, d))| (t.put(n[2].out(&memo[2], h, b)), d)).collect()
    }

    /// Slopes from the muscle outputs back to what was seen.
    fn rethink(&mut self, mind: &Mind, h: usize, th: &[&(X, Thought)], most: f32) {
        let Worker { tapes, mind: memo, .. } = self;
        let n = &mind.nets;
        let take = |t: &mut Tape, i: usize, memo: &mut [Memo], v: &[Seg], b: usize| {
            let g: Vec<F> = n[i].in_slope(&memo[i], b).to_vec();
            pull(t, &n[i], v, n[i].slot(&mut memo[i], h, b), &g);
        };
        let last = n.len() - 1;
        for (b, (t, d)) in tapes.iter_mut().zip(th).enumerate() { clean(n[last].out_slope(&mut memo[last], h, b), t.slope(d.0), most); }
        n[last].backward(&mut memo[last], h);
        if mind.kind.split() {
            for (b, (t, (_, d))) in tapes.iter_mut().zip(th).enumerate() {
                take(t, 2, memo, &d.tells, b);
                t.back(d.marks[0], d.marks[1]);
                clean(n[0].out_slope(&mut memo[0], h, b), t.slope(d.nudge), most);
                clean(n[1].out_slope(&mut memo[1], h, b), t.slope(d.habit), most);
            }
            n[0].backward(&mut memo[0], h);
            n[1].backward(&mut memo[1], h);
            for (b, (t, (_, d))) in tapes.iter_mut().zip(th).enumerate() { take(t, 1, memo, &d.sees[..OWN], b); }
        }
        for (b, (t, (_, d))) in tapes.iter_mut().zip(th).enumerate() { take(t, 0, memo, &d.sees, b); }
    }

    /// Slopes of the miss over `span` dreamt steps.
    pub fn dream(&mut self, w: &World, mind: &Mind, judge: Option<(&Judge, f32)>, guide: &Guide, past: &Past, cl: &Clips, span: usize, push: f64, jolts: f64, share: f32) -> Tally {
        struct D { set: Set, ax: Axes, ask: X, f: Vec<Frame>, task: Option<Task>, twitch: Vec<Option<X>>, hold: Hold, kick: Vec<X>, hist: Vec<Body>, all: X, last: Option<X>, parts: Vec<X>, marks: Vec<[usize; 3]>, th: Vec<(X, Thought)>, style: X, looks: Vec<(Vec<Seg>, X, usize, usize)>, sw: Vec<Vec<Seg>>, y: Vec<X>, mid: Vec<(X, X)> }
        let mut st: Vec<D> = vec![];
        let will = mind.kind.obeys();
        for t in &mut self.tapes {
            t.clear();
            let r = &mut self.rng;
            let pick: [(usize, usize); L] = std::array::from_fn(|_| { let (ask, mut tries) = (match r.f() { x if x < 0.78 => 0, x if x < 0.95 => 1, _ => 2 }, 0);
                if let (true, Some(x)) = (will && r.f() < 0.3, past.eve(r)) { return x; }
                loop {
                let lo = past.oldest() + if past.i > past.t { DELAY } else { 0 };
                let (i, e) = (lo + (r.next() % (past.i - lo) as u64) as usize, (r.next() % past.n as u64) as usize);
                let x = past.at(i, e);
                tries += 1;
                if if will { plight(x) == if tries > 300 { 0 } else { ask } } else { cl.left(x) > span + ROOM && cl.near(x) } { break (i, e); }
            } });
            let x = gather(t, |l| past.at(pick[l].0, pick[l].1));
            let rows: [&[f32]; L] = std::array::from_fn(|l| past.at(pick[l].0, pick[l].1));
            let set = set(t, cl, x, &rows);
            let ax = axes(t, cl);
            let mut hist = vec![];
            for k in (1..=DELAY).rev() {
                let o = gather(t, |l| { let (i, e) = pick[l]; past.at(i.saturating_sub(k).max(past.from(i, e)), e) });
                hist.push(Body::of(t, o, &set));
            }
            hist.push(Body::of(t, x, &set));
            let f = if will { vec![] } else { (0..span + ROOM).map(|h| frame(t, cl, &rows, &set, h)).collect() };
            let task = if will { Some(Task::of(t, cl, r, &rows, span)) } else { None };
            let twitch = twitches(t, cl, r, span, jolts);
            let kick = kicks(t, r, &rows, span, push);
            let all = t.all(0.0, 1);
            let hold = Hold::of(t, cl, &rows, r, span);
            st.push(D { ask: up(t, &rows), set, ax, f, task, twitch, hold, kick, hist, all, last: None, parts: vec![], marks: vec![], th: vec![], style: all, looks: vec![], sw: vec![], y: vec![], mid: vec![] });
        }
        for h in 0..span {
            let mut sees = vec![];
            for (t, d) in self.tapes.iter_mut().zip(&mut st) {
                if let Some(k) = &mut d.task { k.next(t, &mut self.rng, h, &d.hist[h]); k.follow(t, cl, guide, h, &d.hist[h + DELAY - 1], &d.hist[h + DELAY]); }
                let m0 = t.mark();
                sees.push(match &d.task { _ if mind.kind == Kind::Riser => { let mut v = own(t, &d.ax, &d.hist[h + DELAY], &d.hist[h], &d.set); v.push(seg(d.ask, 1.0)); v } Some(k) => k.sight(t, &d.ax, &d.hist[h + DELAY], &d.hist[h], &d.set, h), None => sight(t, &d.ax, &d.hist[h + DELAY], &d.hist[h], &d.set, &d.f, h) });
                d.marks.push([m0, t.mark(), 0]);
            }
            let th = self.think(mind, h, sees);
            for (b, ((t, d), th)) in self.tapes.iter_mut().zip(&mut st).zip(th).enumerate() {
                let m = t.mark();
                let at = if mind.kind != Kind::Follow { d.ax.rest } else { d.f[h + 2].c };
                let (want, brace) = muscles(t, cl, &d.ax, th.0, at);
                let want = d.hold.take(t, &d.hist[h + DELAY], h, want);
                let want = match d.twitch[h] { Some(j) => t.add(want, j), None => want };
                let v = w.inputs(t, &d.hist[h + DELAY], want, brace, d.kick[h], &d.set);
                feed(t, &w.net, &v, w.net.slot(&mut self.world, h, b), None);
                d.sw.push(v); d.th.push(th); d.mid.push((want, brace));
                d.marks[h][1] = m;
                d.marks[h][2] = t.mark();
            }
            w.net.forward(&mut self.world, h);
            for (b, (t, d)) in self.tapes.iter_mut().zip(&mut st).enumerate() {
                let y = w.read(t, &self.world, h, b);
                d.y.push(y);
                let (m, cost) = w.step(t, &d.hist[h + DELAY], y, d.mid[h].0, d.mid[h].1, &d.set);
                let e = match &d.task { Some(k) => k.miss(t, &d.ax, &d.hold, &m, cost, &d.set, h, d.th[h].0, d.last, &mut d.parts), None => miss(t, &d.ax, &m, cost, &d.f[h + 1], &d.f[h], d.th[h].0, d.last, mind.kind != Kind::Follow, &mut d.parts) };
                d.all = t.add(d.all, e);
                let n = d.th[h].1.nudge;
                let e = if mind.kind.split() { let n = t.mul(n, n); let n = t.sum(n); t.scale(n, 0.5 / (SPREAD * SPREAD)) } else { t.all(0.0, 1) };
                d.parts.push(e);
                let e = t.scale(e, TELL);
                d.all = t.add(d.all, e);
                d.last = Some(d.th[h].0);
                d.hist.push(m);
            }
        }
        if let (Some((j, k)), true) = (judge, will) {
            for h in 1..span {
                for (b, (t, d)) in self.tapes.iter_mut().zip(&mut st).enumerate() {
                    let m = t.mark();
                    let mut v = glance(&d.hist[h + 1 + DELAY - GAP]);
                    v.extend(glance(&d.hist[h + 1 + DELAY]));
                    feed(t, &j.net, &v, j.net.slot(&mut self.look, h, b), None);
                    d.looks.push((v, d.all, m, 0));
                }
                j.net.forward(&mut self.look, h);
                for (b, (t, d)) in self.tapes.iter_mut().zip(&mut st).enumerate() {
                    let y = t.put(j.net.out(&self.look, h, b));
                    let q = d.looks.last_mut().unwrap();
                    (q.1, q.3) = (y, t.mark());
                    let e = t.line(y, -0.5, 0.5);
                    let e = t.clip(e, &[0.0], &[2.0]);
                    let e = t.mul(e, e);
                    let e = t.mul(e, d.task.as_ref().unwrap().plain[h]);
                    d.style = t.add(d.style, e);
                }
            }
            for (t, d) in self.tapes.iter_mut().zip(&mut st) { let e = t.scale(d.style, k); d.all = t.add(d.all, e); }
        }
        let np = if will { ASKED.len() } else { PARTS.len() } + 1;
        let mut sum = vec![0.0; 3 + PARTS.len().max(ASKED.len())];
        let one = 1.0 / (span * self.nb * L) as f32;
        let mut at = vec![];
        for (t, d) in self.tapes.iter_mut().zip(&st) {
            // A dream that ran away teaches nothing.
            let mut sane = t.get(d.all)[0].abs().lt(F::of(60.0 * span as f32));
            for b in &d.hist { for (x, most) in [(b.v, 15.0), (b.w, 40.0), (b.cd, 90.0), (b.geo, 30.0)] { for v in t.get(x) { sane = sane.and(v.abs().lt(F::of(most))); } } }
            t.open(); t.seed(d.all, sane.keep(F::of(one * share))); at.push(t.mark());
            sum[0] += (sane.keep(t.get(d.all)[0]).sum() * one) as f64;
            for (i, p) in d.parts.iter().enumerate() { sum[1 + i % np] += (sane.keep(t.get(*p)[0]).sum() * one) as f64; }
            sum[1 + np] += (sane.keep(t.get(d.style)[0]).sum() * one) as f64;
        }
        if let (Some((j, _)), true) = (judge, will) {
            for h in (1..span).rev() {
                for (b, (t, d)) in self.tapes.iter_mut().zip(&st).enumerate() {
                    let (_, y, _, m) = &d.looks[h - 1];
                    t.back(*m, at[b]);
                    j.net.out_slope(&mut self.look, h, b).copy_from_slice(t.slope(*y));
                }
                j.net.backward(&mut self.look, h);
                for (b, (t, d)) in self.tapes.iter_mut().zip(&st).enumerate() {
                    let (v, _, m, end) = &d.looks[h - 1];
                    let g: Vec<F> = j.net.in_slope(&self.look, b).to_vec();
                    pull(t, &j.net, v, j.net.slot(&mut self.look, h, b), &g);
                    t.back(*m, *end);
                    at[b] = *m;
                }
            }
        }
        for h in (0..span).rev() {
            for (b, (t, d)) in self.tapes.iter_mut().zip(&st).enumerate() { t.back(d.marks[h][2], at[b]); w.unread(t, d.y[h], &mut self.world, h, b); }
            w.net.backward(&mut self.world, h);
            for (b, (t, d)) in self.tapes.iter_mut().zip(&st).enumerate() {
                let g: Vec<F> = w.net.in_slope(&self.world, b).to_vec();
                pull(t, &w.net, &d.sw[h], w.net.slot(&mut self.world, h, b), &g);
                t.back(d.marks[h][1], d.marks[h][2]);
            }
            let th: Vec<&(X, Thought)> = st.iter().map(|d| &d.th[h]).collect();
            self.rethink(mind, h, &th, 15.0 * one * share);
            for (b, (t, d)) in self.tapes.iter_mut().zip(&st).enumerate() { t.back(d.marks[h][0], d.th[h].1.marks[0]); at[b] = d.marks[h][0]; }
        }
        for (n, (m, g)) in mind.nets.iter().zip(self.mind.iter_mut().zip(&mut self.gm)) { n.slopes(m, span, g); }
        sum
    }

    /// Slopes of a pupil's distance from its elder's answers `want` to the same senses.
    pub fn copy(&mut self, pupil: &Mind, obs: &[f32], want: &[f32], share: f32) -> f64 {
        let (n, m) = (&pupil.nets[0], &mut self.live[0]);
        let nb = obs.len() / OBS / L;
        let mut x = vec![F::ZERO; OBS];
        let mut y = vec![F::ZERO; OUT];
        for b in 0..nb {
            turn_in(std::array::from_fn(|l| &obs[(b * L + l) * OBS..][..OBS]), &mut x);
            let i = (self.rng.next() % (self.noise.len() - FELT) as u64) as usize;
            for j in 0..FELT { x[j] += self.noise[i + j] * 0.01; }
            for (j, s) in n.slot(m, 0, b)[..SELF + ASK].iter_mut().enumerate() { *s = n.scaled(j, x[j]); }
        }
        n.forward(m, 0);
        let mut far = 0.0;
        for b in 0..nb {
            turn_in(std::array::from_fn(|l| &want[(b * L + l) * OUT..][..OUT]), &mut y);
            for j in 0..OUT {
                let d = n.out(m, 0, b)[j] - y[j].clamp(F::of(-4.0), F::of(4.0));
                far += (d * d).sum() as f64;
                n.out_slope(m, 0, b)[j] = d * (share / (nb * L) as f32);
            }
        }
        n.backward(m, 0);
        n.slopes(m, 1, &mut self.gm[0]);
        (far / (nb * L * OUT) as f64).sqrt()
    }

    /// The mind's answers for real bodies, sixteen rows at a time.
    pub fn act(&mut self, mind: &Mind, obs: &[f32], out: &mut [f32], noise: &[f32]) {
        let nb = obs.len() / OBS / L;
        let n = &mind.nets;
        let skill = mind.kind.split();
        let mut x = vec![F::ZERO; OBS];
        let mut own = vec![];
        for b in 0..nb {
            turn_in(std::array::from_fn(|l| &obs[(b * L + l) * OBS..][..OBS]), &mut x);
            for i in 0..if skill { 2 } else { 1 } {
                let k = n[i].dims()[0];
                let s = n[i].slot(&mut self.live[i], 0, b);
                for j in 0..k { s[j] = n[i].scaled(j, x[j]); }
            }
            if skill { own.push(x[..SELF].to_vec()); }
        }
        n[0].forward(&mut self.live[0], 0);
        if skill {
            n[1].forward(&mut self.live[1], 0);
            for b in 0..nb {
                let z: Vec<F> = (0..Z).map(|j| {
                    let wob = self.noise[(self.rng.next() % self.noise.len() as u64) as usize] * SPREAD;
                    let quiet = (0..L).fold(F::ONE, |mut q, l| { if noise[b * L + l] == 0.0 { q.set(l, 0.0); } q });
                    n[0].out(&self.live[0], 0, b)[j] + n[1].out(&self.live[1], 0, b)[j] + wob * quiet
                }).collect();
                let s = n[2].slot(&mut self.live[2], 0, b);
                for j in 0..SELF { s[j] = n[2].scaled(j, own[b][j]); }
                for j in 0..Z { s[SELF + j] = n[2].scaled(SELF + j, z[j]); }
            }
            n[2].forward(&mut self.live[2], 0);
        }
        let i = n.len() - 1;
        for b in 0..nb {
            let y = n[i].out(&self.live[i], 0, b);
            for l in 0..L { let e = b * L + l; for j in 0..OUT { out[e * OUT + j] = y[j].get(l) + if noise[e] > 0.0 { noise[e] * self.rng.normal() as f32 } else { 0.0 }; } }
        }
    }
}

const _: () = assert!(TO + 5 == STATE && F_ENDS + 12 == ROW && SELF == FELT + 2 * A + 25);
