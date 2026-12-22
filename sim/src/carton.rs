//! An open cardboard box that gives. Its walls carry a few hundred newtons, then they buckle and it comes down to a third of its
//! height or less; its flaps turn about their creases when pressed and stay as they were bent. It is still one body: what changes is
//! where its panels sit. Numbers are in docs/room-evidence.md under "The cardboard box".
use crate::body::Tag;
use crate::events::{Event, CRACK};
use crate::math::*;
use crate::scene;
use crate::world::World;
use parry3d_f64::shape::SharedShape;

/// Moment about its crease that bends a flap for good, N m.
const CREASE: f64 = 0.15;
/// A flap folded inwards lies on the rim; folded out it meets the wall it hangs on. Angles from straight up, outwards.
const FOLD: (f64, f64) = (-1.55, 3.05);
/// How far from its crease a flap's panel begins, m.
const HINGE: f64 = 0.0005;
/// Board folds in jerks, small ones often and big ones seldom, each after this much work or more, J. This share of it is let go at once.
const JERK: f64 = 0.08;
const SNAP: f64 = 0.02;

#[derive(Clone, Debug)]
struct Panel { c: u32, pos: V3, half: V3 }

#[derive(Clone, Debug)]
struct Flap { c: u32, crease: V3, out: V3, half: V3, rest: f64, now: f64, torque: f64, pace: f64 }

#[derive(Clone, Debug)]
pub struct Carton {
    pub body: u32,
    size: V3,
    walls: Vec<Panel>,
    flaps: Vec<Flap>,
    /// What is left of its width, height and depth, and the least that ever was.
    pub left: V3,
    least: V3,
    /// Work put into its folds since it last snapped, and how much the next snap takes, J.
    work: f64,
    next: f64,
    rng: Rng,
}

impl Carton {
    /// `shapes`: the bottom, four walls, four flaps, as the room file lists them.
    pub fn new(w: &World, body: u32, shapes: &[scene::Shape]) -> Self {
        let ids = &w.bodies[body as usize].colliders;
        let half = |s: &scene::Shape| arr(s.cuboid.expect("a carton is made of flat boards"));
        let walls: Vec<Panel> = (0..5).map(|i| Panel { c: ids[i], pos: arr(shapes[i].pos), half: half(&shapes[i]) }).collect();
        let size = v3(2.0 * walls[0].half.x, walls[1].pos.y + walls[1].half.y, 2.0 * walls[0].half.z);
        let flaps = (5..9).map(|i| {
            let (s, h) = (&shapes[i], half(&shapes[i]));
            let up = scene::quat(s.quat) * V3::Y;
            let crease = arr(s.pos) - up * (h.y + HINGE);
            let out = if h.x < h.z { V3::X * crease.x.signum() } else { V3::Z * crease.z.signum() };
            let rest = libm::atan2(up.dot(out), up.y);
            Flap { c: ids[i], crease, out, half: h, rest, now: rest, torque: 0.0, pace: 40.0 }
        }).collect();
        Carton { body, size, walls, flaps, left: V3::ONE, least: V3::ONE, work: 0.0, next: JERK, rng: Rng::new(body as u64) }
    }

    /// What is left of it in each direction, then how far every flap has been bent from where it was, for drawing it.
    pub fn shown(&self) -> Option<[f64; 7]> {
        let f = |i: usize| self.flaps[i].now - self.flaps[i].rest;
        let all = [self.left.x, self.left.y, self.left.z, f(0), f(1), f(2), f(3)];
        (self.left.min_element() < 1.0 || all[3..].iter().any(|x| x.abs() > 0.0)).then_some(all)
    }

    /// The least that can be left of each side with this many screws inside.
    fn floor(&self, w: &World) -> V3 {
        let k = &w.kin[self.body as usize];
        let back = k.q.inverse();
        let o = w.origin(self.body);
        let inside = |x: V3| { let p = back * (x - o); p.y > 0.0 && p.y < self.size.y && p.x.abs() < self.size.x * 0.5 && p.z.abs() < self.size.z * 0.5 };
        let held: f64 = w.bodies.iter().zip(&w.kin).filter(|(b, k)| b.alive && b.m < 0.05 && b.m > 0.0 && matches!(b.tag, Tag::Prop(_)) && inside(k.x)).map(|(b, _)| b.m).sum();
        // Half a kilogram of screws holds the walls 36 mm apart, whichever way it is pressed.
        let full = (held / 0.5).min(1.0);
        v3((0.012 + 0.075 * full) / self.size.x, (0.008 + 0.028 * full) / self.size.y, (0.012 + 0.050 * full) / self.size.z)
    }

    fn step(&mut self, w: &mut World, dt: f64) {
        let bd = &w.bodies[self.body as usize];
        if !bd.awake || !bd.alive { return; }
        let (h, com, back) = (w.rates.h, bd.com, w.kin[self.body as usize].q.inverse());
        let (mut up, mut down) = (V3::ZERO, V3::ZERO);
        let mut turn = [(0.0, 0.0); 4];
        for p in &w.pairs {
            let (mine, other, sign) = if p.a == self.body { (p.ca, p.b, -1.0) } else if p.b == self.body { (p.cb, p.a, 1.0) } else { continue };
            let load = p.load() / h;
            if load <= 0.0 { continue; }
            let o = &w.bodies[other as usize];
            // The screws in it push on its walls from inside.
            if o.m > 0.0 && o.m < 0.05 { continue; }
            let push = back * (p.n * sign * load);
            up += push.max(V3::ZERO);
            down -= push.min(V3::ZERO);
            if let Some(i) = self.flaps.iter().position(|q| q.c == mine) {
                let sum: f64 = p.pts.iter().map(|q| q.ln).sum();
                let at = p.pts.iter().fold(V3::ZERO, |s, q| s + if p.a == self.body { q.ra } else { q.rb } * q.ln) / sum.max(1e-12);
                let fl = &self.flaps[i];
                let t = (back * at + com - fl.crease * self.left).cross(push + back * p.drag() * (sign / h)).dot(V3::Y.cross(fl.out));
                if t > 0.0 { turn[i].0 += t } else { turn[i].1 -= t }
            }
        }
        let before = self.left;
        let press = up.min(down);
        if press.max_element() > 100.0 && self.left.max_element() > 0.0 {
            let least = self.floor(w);
            for i in 0..3 {
                // Upright walls stand on their edges, and fold; pressed from the side only the bottom holds it open.
                let (first, then) = if i == 1 { (500.0, 300.0) } else { (180.0, 110.0) };
                let holds = then + (first - then) * exp(-(1.0 - self.left[i]) / 0.04);
                if press[i] > holds && self.left[i] > least[i] {
                    let rate = ((press[i] - holds) / 150.0).min(if i == 1 { 5.0 } else { 1.5 });
                    self.left[i] = (self.left[i] - rate * dt / self.size[i]).max(least[i]);
                    self.work += holds * (before[i] - self.left[i]) * self.size[i];
                    self.least[i] = self.least[i].min(self.left[i]);
                }
            }
        }
        // Let go, board opens by about a third again.
        for i in 0..3 {
            let to = self.least[i] + 0.3 * (1.0 - self.least[i]);
            if press[i] < 5.0 && self.left[i] < to { self.left[i] = (self.left[i] + 0.8 * dt).min(to); }
        }
        let mut bent = false;
        for (f, t) in self.flaps.iter_mut().zip(turn) {
            // Board that lies between two things trembles in single steps; only what presses for a while bends it.
            f.torque += 0.25 * (t.0 - t.1 - f.torque);
            let (t, holds) = (f.torque, CREASE + 0.5 * t.0.min(t.1));
            if t.abs() <= holds { continue; }
            // Pushed to and fro between two things it settles in the middle.
            f.pace = if f.pace * t > 0.0 { f.pace * 1.15 } else { f.pace * -0.4 };
            f.pace = f.pace.abs().clamp(0.05, 40.0) * t.signum();
            let to = (f.now + ((t.abs() - holds) / 0.01).min(f.pace.abs()) * t.signum() * dt).clamp(FOLD.0, FOLD.1);
            bent |= to != f.now;
            self.work += holds * (to - f.now).abs();
            f.now = to;
        }
        if bent || self.left != before { self.place(w); }
        if self.work > self.next { self.snap(w); }
    }

    /// One of its folds gives, somewhere along its walls.
    fn snap(&mut self, w: &mut World) {
        let (e, turn) = (self.work * SNAP, 2.0 * PI * self.rng.f());
        self.work = 0.0;
        self.next = JERK * pow(self.rng.f().max(0.004), -0.7);
        let side = v3(cos(turn), 0.0, sin(turn));
        let at = w.origin(self.body) + w.kin[self.body as usize].q * (v3(0.5 * side.x, 0.5, 0.5 * side.z) * self.size * self.left);
        let mat = w.colliders[self.walls[0].c as usize].mat;
        if w.record_events { w.events.push(Event::new(CRACK, w.tick, self.body, 0, mat, mat, at, side, [e, 0.3 * self.size.x * self.rng.f(), 0.0, 0.0])); }
    }

    fn place(&self, w: &mut World) {
        let com = w.bodies[self.body as usize].com;
        let mut shift = 0.0f64;
        let mut set = |c: u32, pos: V3, q: Q, half: V3| {
            let c = &mut w.colliders[c as usize];
            let turn = c.local.rotation.angle_between(q);
            shift = shift.max((pos - com - c.local.translation).length() + (half - c.bh).length() + turn * half.length());
            c.local = Pose::from_parts(pos - com, q);
            if c.half != Some(half) {
                c.shape = SharedShape::cuboid(half.x, half.y, half.z);
                c.half = Some(half);
                c.bh = half;
            }
        };
        let thin = self.walls[0].half.y;
        // Board does not get thinner: only the sides along its plane shorten.
        let short = |h: V3| v3(if h.x <= thin { h.x } else { h.x * self.left.x }, if h.y <= thin { h.y } else { h.y * self.left.y }, if h.z <= thin { h.z } else { h.z * self.left.z });
        for p in &self.walls { set(p.c, p.pos * self.left, Q::IDENTITY, short(p.half)); }
        for f in &self.flaps {
            let q = Q::from_axis_angle(V3::Y.cross(f.out), f.now);
            let wide = v3(if f.out.x == 0.0 { self.left.x } else { 1.0 }, 1.0, if f.out.z == 0.0 { self.left.z } else { 1.0 });
            set(f.c, f.crease * self.left + q * V3::Y * (f.half.y + HINGE), q, f.half * wide);
        }
        w.reshaped(self.body, shift);
    }
}

/// Runs before contacts are looked for, on the loads of the last step.
pub fn step(w: &mut World) {
    if w.cartons.is_empty() { return; }
    let dt = w.rates.h * w.rates.collide as f64;
    let mut all = std::mem::take(&mut w.cartons);
    for c in &mut all { c.step(w, dt); }
    w.cartons = all;
}
