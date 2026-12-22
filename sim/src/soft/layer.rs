//! One sheet in motion. Every node is a point mass in the room; the skinned mesh is only where it would hang if nothing moved.
use super::cage::*;
use super::lanes::*;

/// Friction of cloth on skin, cloth and floor.
const FRICTION: f32 = 0.45;
/// Share of an error in length or depth made good in one step.
const MEND: f32 = 0.35;
/// Cloth whose ends come nearer than this share of the way they hang at rest gives way sideways instead, and the share of that made good in one step.
const SLACK: f32 = 0.95;
const PRESS: f32 = 0.6;
/// Air close to the body goes along with it.
const CARRIED: f32 = 0.35;

#[derive(Clone, Default)]
pub struct Layer {
    /// Awake: place and speed in the room, and the skinned place at the last step. Asleep: `at` is the offset in rest space.
    pub at: Vec<F3>,
    pub vel: Vec<F3>,
    pub aim: Vec<F3>,
    /// Asleep: its creases.
    pub crease: Vec<[f32; 2]>,
}

/// A box in the room that cloth lies on or hangs against.
pub struct Solid {
    pub frame: Frame,
    pub half: [f32; 3],
    pub vel: F3,
    pub spin: F3,
    /// Hung on the body over the cloth, which it keeps down.
    pub worn: bool,
}
/// How far beside a worn thing the cloth is still held down by it, m.
const HEM: f32 = 0.02;

/// What every node of a person's sheets shares during one step.
pub struct Moment<'a> {
    pub bones: &'a [Frame],
    pub folds: [[f32; TARGETS]; 2],
    /// The same for the trousers, which a shirt may hang over.
    pub under: [[f32; TARGETS]; 2],
    /// Gravity beyond what the rest shape already hangs under.
    pub lean: F3,
    pub dt: f32,
    pub solids: &'a [Solid],
    /// Which way the edges are swept, so that no end of a chain is favoured.
    pub flip: bool,
    /// First step after a rest: take on the body's speed.
    pub fresh: bool,
}

fn smooth(x: f32, a: f32, b: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// Rest shape of a point with the folds of the present pose.
#[inline(always)]
fn folded(mut p: F3, by: &[F3], folds: &[[f32; TARGETS]; 2]) -> F3 {
    let left = smooth(p.x(), -0.03, 0.03);
    for k in 0..TARGETS {
        let w = folds[1][k] + (folds[0][k] - folds[1][k]) * left;
        if w != 0.0 { p += by[k] * w; }
    }
    p
}
#[inline(always)]
pub fn draped(s: &Sheet, i: usize, folds: &[[f32; TARGETS]; 2]) -> F3 { folded(s.rest[i], &s.folds[i * TARGETS..(i + 1) * TARGETS], folds) }

impl Layer {
    pub fn still(s: &Sheet) -> Layer { let n = s.held; Layer { at: vec![F3::ZERO; n], vel: vec![F3::ZERO; n], aim: vec![F3::ZERO; n], crease: vec![] } }

    pub fn wake(&mut self, s: &Sheet, bones: &[Frame], folds: &[[f32; TARGETS]; 2]) {
        for i in 0..s.held {
            let b = Frame::blend(bones, &s.bone[i], &s.weight[i]);
            self.aim[i] = b.point(draped(s, i, folds));
            self.at[i] = self.aim[i] + b.turn(self.at[i]);
            self.vel[i] = F3::ZERO;
        }
    }

    pub fn sleep(&mut self, s: &Sheet, bones: &[Frame]) {
        for i in 0..s.held {
            self.at[i] = Frame::blend(bones, &s.bone[i], &s.weight[i]).undo(self.at[i] - self.aim[i]);
            self.vel[i] = F3::ZERO;
        }
    }

    /// One step. Returns the greatest speed of any node against the body, squared.
    pub fn step(&mut self, s: &Sheet, m: &Moment, desk: &mut Desk) -> f32 {
        let (n, held) = (s.free, s.held);
        let (dt, rate) = (m.dt, 1.0 / m.dt);
        let Layer { at, vel, aim, .. } = self;
        let (at, vel, aim) = (&mut at[..held], &mut vel[..held], &mut aim[..held]);
        let (limit, desk) = (&mut desk.limit, &mut desk.node);
        desk.clear();
        limit.clear();
        for i in 0..held {
            let b = Frame::blend(m.bones, &s.bone[i], &s.weight[i]);
            let goal = b.point(draped(s, i, &m.folds));
            let with = (goal - aim[i]) * rate;
            aim[i] = goal;
            if m.fresh { vel[i] = with; }
            if i >= n {
                (at[i], vel[i]) = (goal, with);
                desk.push(Node { with, ..Node::default() });
                continue;
            }
            at[i] += vel[i] * dt;
            if !at[i].finite() { (at[i], vel[i]) = (goal, with); }
            let off = at[i] - goal;
            let back = &s.back[i];
            let c = if back.same { b } else { Frame::blend(m.bones, &back.bone, &back.weight) };
            let normal = c.turn(back.normal).unit();
            let centre = c.point(back.folds.as_ref().map_or(back.at, |f| folded(back.at, &f[..], &m.under))) - normal * back.radius;
            desk.push(Node { with, off, push: m.lean - off * s.grip[i] - (vel[i] - with) * s.loss[i], out: normal, centre, axis: c.turn(back.axis), free: 1.0 });
        }
        let desk = &mut desk[..held];
        for ([i, j], ([k, c], (l, h))) in s.pair.iter().zip(s.pull.iter().zip(s.length.iter().zip(&s.chord))) {
            let (i, j) = (*i as usize, *j as usize);
            let (a, b) = (&desk[i], &desk[j]);
            let f = (b.off - a.off) * *k + ((vel[j] - b.with) - (vel[i] - a.with)) * *c;
            desk[i].push += f;
            desk[j].push -= f;
            // Where the pose itself draws the skinned shape out, the cloth may be as long as that.
            let own = (aim[j] - aim[i]).square();
            limit.push([(l * l).max(own), h * h * SLACK * SLACK]);
        }
        for i in 0..n {
            let d = &desk[i];
            let v = vel[i] + d.push * dt;
            let past = (v - d.with * CARRIED).dot(d.out);
            vel[i] = v - d.out * (past * (1.0 - 1.0 / (1.0 + dt * s.drag * past.abs())));
        }
        let e = s.pair.len();
        for k in 0..e {
            let k = if m.flip { e - 1 - k } else { k };
            let [i, j] = s.pair[k];
            let (i, j) = (i as usize, j as usize);
            let r = at[j] - at[i];
            let d2 = r.square();
            // Half the squared length grows by r.v, so no root is needed.
            let (spare, grows) = ((limit[k][0] - d2) * 0.5 * rate, (vel[j] - vel[i]).dot(r));
            let mut excess = grows - if spare < 0.0 { spare * MEND } else { spare };
            if excess <= 0.0 {
                excess = grows + (d2 - limit[k][1]) * 0.5 * rate * PRESS;
                if d2 >= limit[k][1] || excess >= 0.0 { continue; }
                excess *= PRESS;
            }
            let (a, b) = (desk[i].free, desk[j].free);
            let f = r * (excess / (d2 * (a + b).max(1.0)));
            vel[i] += f * a;
            vel[j] -= f * b;
        }
        let mut fastest = 0.0f32;
        for i in 0..n {
            let d = &desk[i];
            let w = at[i] - d.centre;
            let w = w - d.axis * d.axis.dot(w);
            let r = w.len().max(1e-4);
            bound(&mut vel[i], d.with, w * (1.0 / r), r - s.back[i].radius - s.back[i].room, rate);
            for b in m.solids {
                let p = b.frame.back(at[i] - b.frame.o).array();
                if b.worn {
                    let u = b.frame.back(d.out).array();
                    // Where the line outward from the body through the node enters it.
                    let (mut near, mut far) = (-0.12f32, 0.15f32);
                    for k in 0..3 {
                        let wide = b.half[k] + HEM * (1.0 - u[k].abs());
                        let (a, c) = ((-wide - p[k]) / u[k], (wide - p[k]) / u[k]);
                        if u[k].abs() < 1e-3 { if p[k].abs() > wide { far = -1.0; } continue; }
                        near = near.max(a.min(c));
                        far = far.min(a.max(c));
                    }
                    if near < far { bound(&mut vel[i], b.vel + b.spin.cross(at[i] - b.frame.o), -d.out, near - 0.002, rate); }
                    continue;
                }
                let q: [f32; 3] = std::array::from_fn(|k| p[k].abs() - b.half[k]);
                let k = if q[0] >= q[1] && q[0] >= q[2] { 0 } else if q[1] >= q[2] { 1 } else { 2 };
                if q[k] > 0.05 || q[(k + 1) % 3] > 0.0 || q[(k + 2) % 3] > 0.0 { continue; }
                bound(&mut vel[i], b.vel + b.spin.cross(at[i] - b.frame.o), b.frame.m[k] * p[k].signum(), q[k] - 0.0015, rate);
            }
            let rel = vel[i] - d.with;
            let v2 = rel.square();
            if v2 > 225.0 { vel[i] = d.with + rel * (15.0 / v2.sqrt()); }
            fastest = fastest.max(v2);
        }
        fastest
    }
}

/// What one step works out, kept only to spare the allocator.
#[derive(Default)]
pub struct Desk { node: Vec<Node>, limit: Vec<[f32; 2]> }

#[derive(Clone, Copy, Default)]
struct Node { with: F3, off: F3, push: F3, out: F3, centre: F3, axis: F3, free: f32 }

/// Keeps a point `gap` away from a surface that moves at `with` and faces along `u` from going through it, and rubs it.
#[inline(always)]
fn bound(v: &mut F3, with: F3, u: F3, gap: f32, rate: f32) {
    let rel = *v - with;
    let toward = rel.dot(u);
    let least = -gap * rate * if gap < 0.0 { MEND } else { 1.0 };
    if toward >= least { return; }
    let push = least - toward;
    let slip = rel - u * toward;
    let l = slip.len();
    *v += u * push - slip * if l > 1e-6 { (FRICTION * push / l).min(1.0) } else { 0.0 };
}
