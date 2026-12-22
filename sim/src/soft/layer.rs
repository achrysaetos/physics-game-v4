//! One sheet in motion. Every node is a point mass in the room; the skinned mesh is only where it would hang if nothing moved.
use super::cage::*;
use super::lanes::*;

/// Friction of cloth on skin, cloth and floor.
const FRICTION: f32 = 0.45;
/// Share of an error in length or depth made good in one step.
const MEND: f32 = 0.35;
/// Air close to the body goes along with it.
const CARRIED: f32 = 0.35;

#[derive(Clone, Default)]
pub struct Layer {
    /// Awake: place and speed in the room, and the skinned place at the last step. Asleep: `at` is the offset in rest space.
    pub at: Vec<F3>,
    pub vel: Vec<F3>,
    pub aim: Vec<F3>,
}

/// A box in the room that cloth lies on or hangs against.
pub struct Solid { pub frame: Frame, pub half: [f32; 3], pub vel: F3, pub spin: F3 }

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
    let left = smooth(p.0[0], -0.03, 0.03);
    for k in 0..TARGETS {
        let w = folds[1][k] + (folds[0][k] - folds[1][k]) * left;
        if w != 0.0 { p += by[k] * w; }
    }
    p
}
#[inline(always)]
pub fn draped(s: &Sheet, i: usize, folds: &[[f32; TARGETS]; 2]) -> F3 { folded(s.rest[i], &s.folds[i * TARGETS..(i + 1) * TARGETS], folds) }

impl Layer {
    pub fn still(s: &Sheet) -> Layer { let n = s.rest.len(); Layer { at: vec![F3::ZERO; n], vel: vec![F3::ZERO; n], aim: vec![F3::ZERO; n] } }

    pub fn wake(&mut self, s: &Sheet, bones: &[Frame], folds: &[[f32; TARGETS]; 2]) {
        for i in 0..s.rest.len() {
            let b = Frame::blend(bones, &s.bone[i], &s.weight[i]);
            self.aim[i] = b.point(draped(s, i, folds));
            self.at[i] = self.aim[i] + b.turn(self.at[i]);
            self.vel[i] = F3::ZERO;
        }
    }

    pub fn sleep(&mut self, s: &Sheet, bones: &[Frame]) {
        for i in 0..s.rest.len() {
            self.at[i] = Frame::blend(bones, &s.bone[i], &s.weight[i]).undo(self.at[i] - self.aim[i]);
            self.vel[i] = F3::ZERO;
        }
    }

    /// One step. Returns the greatest speed of any node against the body, squared.
    pub fn step(&mut self, s: &Sheet, m: &Moment) -> f32 {
        let n = s.rest.len();
        let (dt, rate) = (m.dt, 1.0 / m.dt);
        let (mut off, mut push, mut with) = (vec![F3::ZERO; n], vec![F3::ZERO; n], vec![F3::ZERO; n]);
        let mut out = vec![F3::ZERO; n];
        for i in 0..n {
            let b = Frame::blend(m.bones, &s.bone[i], &s.weight[i]);
            let aim = b.point(draped(s, i, &m.folds));
            with[i] = (aim - self.aim[i]) * rate;
            self.aim[i] = aim;
            if m.fresh { self.vel[i] = with[i]; }
            if s.pinned[i] { self.at[i] = aim; self.vel[i] = with[i]; continue; }
            self.at[i] += self.vel[i] * dt;
            if !self.at[i].finite() { self.at[i] = aim; self.vel[i] = with[i]; }
            off[i] = self.at[i] - aim;
            push[i] = m.lean - off[i] * s.grip[i] - (self.vel[i] - with[i]) * s.loss[i];
            out[i] = b.turn(s.normal[i]).unit();
        }
        for (e, [i, j]) in s.pair.iter().enumerate() {
            let (i, j) = (*i as usize, *j as usize);
            let k = s.pull[e];
            let f = (off[j] - off[i]) * k + ((self.vel[j] - with[j]) - (self.vel[i] - with[i])) * (0.2 * k.sqrt());
            push[i] += f;
            push[j] -= f;
        }
        for i in 0..n {
            if s.pinned[i] { continue; }
            let v = self.vel[i] + push[i] * dt;
            let past = (v - with[i] * CARRIED).dot(out[i]);
            self.vel[i] = v - out[i] * (past * (1.0 - 1.0 / (1.0 + dt * s.drag * past.abs())));
        }
        for pass in 0..2 {
            let back = m.flip ^ (pass == 1);
            for e in 0..s.pair.len() {
                let e = if back { s.pair.len() - 1 - e } else { e };
                let [i, j] = s.pair[e];
                let (i, j) = (i as usize, j as usize);
                // Where the pose itself draws the skinned shape out, the cloth may be as long as that.
                let l = s.length[e].max((self.aim[j] - self.aim[i]).len());
                let r = self.at[j] - self.at[i];
                let d2 = r.square();
                if d2 < 0.8 * l * l { continue; }
                let d = d2.sqrt();
                let u = r * (1.0 / d);
                let spare = (l - d) * rate;
                let excess = (self.vel[j] - self.vel[i]).dot(u) - if spare < 0.0 { spare * MEND } else { spare };
                if excess <= 0.0 { continue; }
                let (a, b) = (if s.pinned[i] { 0.0 } else { 1.0 }, if s.pinned[j] { 0.0 } else { 1.0f32 });
                let k = excess / (a + b).max(1.0);
                self.vel[i] += u * (k * a);
                self.vel[j] -= u * (k * b);
            }
        }
        let mut fastest = 0.0f32;
        for i in 0..n {
            if s.pinned[i] { continue; }
            let (at, back) = (self.at[i], &s.back[i]);
            let b = Frame::blend(m.bones, &back.bone, &back.weight);
            let surface = b.point(back.folds.as_ref().map_or(back.at, |f| folded(back.at, &f[..], &m.under)));
            let axis = b.turn(back.axis).unit();
            let w = at - surface + b.turn(back.normal).unit() * back.radius;
            let w = w - axis * axis.dot(w);
            let r = w.len().max(1e-4);
            bound(&mut self.vel[i], with[i], w * (1.0 / r), r - back.radius - back.room, rate);
            for b in m.solids {
                let p = b.frame.back(at - b.frame.o);
                let q: [f32; 3] = std::array::from_fn(|k| p.0[k].abs() - b.half[k]);
                let k = if q[0] >= q[1] && q[0] >= q[2] { 0 } else if q[1] >= q[2] { 1 } else { 2 };
                if q[k] > 0.05 || q[(k + 1) % 3] > 0.0 || q[(k + 2) % 3] > 0.0 { continue; }
                let u = b.frame.m[k] * p.0[k].signum();
                bound(&mut self.vel[i], b.vel + b.spin.cross(at - b.frame.o), u, q[k] - 0.0015, rate);
            }
            let rel = self.vel[i] - with[i];
            let v2 = rel.square();
            if v2 > 225.0 { self.vel[i] = with[i] + rel * (15.0 / v2.sqrt()); }
            fastest = fastest.max(v2);
        }
        fastest
    }
}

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
