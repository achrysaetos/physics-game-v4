//! One sheet in motion. Every node is a point mass in the room; the skinned mesh is only where it would hang if nothing moved.
use super::cage::*;
use super::lanes::*;

/// Friction of cloth on skin, cloth and floor.
const FRICTION: f32 = 0.45;
/// Share of an error in length or depth made good in one step.
const MEND: f32 = 0.35;
/// Cloth drawn out to more than this, squared, is caught on the wrong side of something and passes through it to its place.
pub const TORN: f32 = 3.0;
/// And no faster than this on a body at rest, m/s, or cloth in a place too tight for it never comes to rest itself.
pub const HASTE: f32 = 0.4;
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
}
/// How far beside a worn thing the cloth is still held down by it, m.
const HEM: f32 = 0.02;

impl Solid {
    /// How far a point under or in this has to go outward from the body, along `out`, to touch its inside; less than nothing when it is past it.
    fn over(&self, at: F3, out: F3) -> Option<f32> {
        let r = at - self.frame.o;
        if r.square() > 0.04 { return None; }
        let (p, u) = (self.frame.back(r).array(), self.frame.back(out).array());
        let (mut near, mut far) = (-0.12f32, 0.15f32);
        for k in 0..3 {
            let wide = self.half[k] + HEM * (1.0 - u[k].abs());
            if u[k].abs() < 1e-3 { if p[k].abs() > wide { return None; } continue; }
            let (a, c) = ((-wide - p[k]) / u[k], (wide - p[k]) / u[k]);
            near = near.max(a.min(c));
            far = far.min(a.max(c));
        }
        (near < far).then_some(near)
    }
}

/// The hull of one body segment in its own frame, for cloth that has strayed from the patch of skin it was cut for.
#[derive(Default)]
pub struct Lump { pub centre: F3, pub reach: f32, pub planes: Vec<(F3, f32)> }
/// The same where it is now.
pub struct Flesh<'a> { pub lump: &'a Lump, pub frame: Frame, pub centre: F3, pub vel: F3, pub spin: F3, /** Trousers over it, m. */ pub over: f32 }
/// How far cloth may slide over its patch or hang off it before the rest of the body matters, m.
const STRAY: f32 = 0.012;
/// How far a patch gives way as the bones it hangs on turn against each other, m.
const BENT: f32 = 0.6;

/// What every node of a person's sheets shares during one step.
pub struct Moment<'a> {
    pub bones: &'a [Frame],
    pub folds: [[f32; TARGETS]; 2],
    /// The same for the trousers, which a shirt may hang over.
    pub under: [[f32; TARGETS]; 2],
    /// Gravity beyond what the rest shape already hangs under.
    pub lean: F3,
    pub dt: f32,
    /// Greatest speed at which an error is made good, m/s.
    pub haste: f32,
    /// `TORN`, or more over a body that has long been at rest.
    pub torn: f32,
    pub solids: &'a [Solid],
    /// Things hung on the body over the cloth, which they keep down.
    pub worn: &'a [Solid],
    pub flesh: &'a [Flesh<'a>],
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
            let b = Frame::blend(bones, &s.by[i], &s.by_weight[i]);
            self.aim[i] = b.point(draped(s, i, folds));
            let b = Frame::blend(bones, &s.bone[i], &s.weight[i]);
            self.at[i] = b.point(draped(s, i, folds) + self.at[i]);
            self.vel[i] = F3::ZERO;
        }
    }

    pub fn sleep(&mut self, s: &Sheet, bones: &[Frame], folds: &[[f32; TARGETS]; 2]) {
        for i in 0..s.held {
            let b = Frame::blend(bones, &s.bone[i], &s.weight[i]);
            self.at[i] = b.undo(self.at[i] - b.point(draped(s, i, folds)));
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
            let b = Frame::blend(m.bones, &s.by[i], &s.by_weight[i]);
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
            let normal = c.turn(back.normal);
            // Where the body folds under it, its patch is no cylinder any more.
            let bent = if back.arm { 0.0 } else { (0.98 - normal.square().sqrt()).max(0.0) * BENT };
            let normal = normal.unit();
            let centre = c.point(back.folds.as_ref().map_or(back.at, |f| folded(back.at, &f[..], &m.under))) - normal * back.radius;
            desk.push(Node { with, off, push: m.lean - off * s.grip[i] - (vel[i] - with) * s.loss[i], out: normal, centre, axis: c.turn(back.axis).unit(), bent, free: 1.0, lost: false });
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
            limit.push([(l * l).max(own), h * h * SLACK * SLACK, *l]);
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
            if d2 > m.torn * limit[k][0] { desk[i].lost = true; desk[j].lost = true; }
            let (spare, grows) = ((limit[k][0] - d2) * 0.5 * rate, (vel[j] - vel[i]).dot(r));
            let mut excess = grows - if spare < 0.0 { (spare * MEND).max(-m.haste * limit[k][2]) } else { spare };
            if excess <= 0.0 {
                excess = grows + (d2 - limit[k][1]) * 0.5 * rate * PRESS;
                if d2 >= limit[k][1] || excess >= 0.0 { continue; }
                excess *= PRESS;
            }
            let (a, b) = (desk[i].free, desk[j].free);
            let f = r * (excess / (d2.max(0.25 * limit[k][1]) * (a + b).max(1.0)));
            vel[i] += f * a;
            vel[j] -= f * b;
        }
        let mut fastest = 0.0f32;
        for i in 0..n {
            let d = &desk[i];
            if d.lost {
                let l = d.off.len();
                vel[i] = d.with - d.off * ((0.2 * l * rate).min(1.5) / l.max(1e-6));
                fastest = 1.0;
                continue;
            }
            let w = at[i] - d.centre;
            let along = d.axis.dot(w);
            let w = w - d.axis * along;
            let r = w.len().max(1e-4);
            let (gap, slid) = (r - s.back[i].radius, (along.abs() - STRAY).max(0.0) + d.bent);
            // Deep inside, the way out is the side it came from.
            let way = if gap < 0.0 { (w * (1.0 / s.back[i].radius) - d.out * (gap / s.back[i].radius)).unit() } else { w * (1.0 / r) };
            // How far out a thing worn over it leaves it, and which.
            let under = m.worn.iter().filter_map(|b| Some((b.over(at[i], d.out)?, b))).min_by(|a, b| a.0.total_cmp(&b.0));
            let room = if under.is_some() { 0.0 } else { s.back[i].room };
            bound(&mut vel[i], d.with, way, gap - room + slid, rate, m.haste);
            if let Some((far, b)) = under { bound(&mut vel[i], b.vel + b.spin.cross(at[i] - b.frame.o), -d.out, far - 0.002, rate, m.haste.max(HASTE)); }
            if slid > 0.0 || gap > STRAY {
                let mut held_by = if gap - room + slid < 0.0 { way } else { F3::ZERO };
                for (k, f) in m.flesh.iter().enumerate() {
                    if s.back[i].near >> k & 1 == 0 { continue; }
                    let p = at[i] - f.centre;
                    if p.square() > f.lump.reach * f.lump.reach { continue; }
                    let q = f.frame.back(at[i] - f.frame.o);
                    let own = f.frame.back(d.out);
                    let (mut out, mut most, mut best, mut gap) = (F3::ZERO, f32::MIN, f32::MIN, 0.0);
                    for (n, d) in &f.lump.planes {
                        let x = n.dot(q) - d;
                        most = most.max(x);
                        // Deep inside, the way out is the side it came from.
                        let fit = x + 0.05 * n.dot(own);
                        if fit > best { (best, out, gap) = (fit, *n, x); }
                    }
                    let over = if s.top { f.over } else { 0.004 };
                    if most >= over { continue; }
                    let (u, with) = (f.frame.turn(out), f.vel + f.spin.cross(at[i] - f.frame.o));
                    // Cloth caught between two parts of the body goes with them.
                    if u.dot(held_by) < -0.1 {
                        let l = d.off.len();
                        vel[i] = (with + d.with) * 0.5 - d.off * ((0.1 * l * rate).min(0.5 * m.haste) / l.max(1e-6));
                        break;
                    }
                    held_by += u;
                    bound(&mut vel[i], with, u, gap - over, rate, m.haste);
                }
            }
            for b in m.solids {
                let p = b.frame.back(at[i] - b.frame.o).array();
                let q: [f32; 3] = std::array::from_fn(|k| p[k].abs() - b.half[k]);
                let k = if q[0] >= q[1] && q[0] >= q[2] { 0 } else if q[1] >= q[2] { 1 } else { 2 };
                if q[k] > 0.05 || q[(k + 1) % 3] > 0.0 || q[(k + 2) % 3] > 0.0 { continue; }
                bound(&mut vel[i], b.vel + b.spin.cross(at[i] - b.frame.o), b.frame.m[k] * p[k].signum(), q[k] - 0.0015, rate, m.haste);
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
pub struct Desk { node: Vec<Node>, limit: Vec<[f32; 3]> }

#[derive(Clone, Copy, Default)]
struct Node { with: F3, off: F3, push: F3, out: F3, centre: F3, axis: F3, bent: f32, free: f32, lost: bool }

/// Keeps a point `gap` away from a surface that moves at `with` and faces along `u` from going through it, and rubs it.
#[inline(always)]
fn bound(v: &mut F3, with: F3, u: F3, gap: f32, rate: f32, haste: f32) {
    let rel = *v - with;
    let toward = rel.dot(u);
    let least = if gap < 0.0 { (-gap * rate * MEND).min(haste) } else { -gap * rate };
    if toward >= least { return; }
    let push = least - toward;
    let slip = rel - u * toward;
    let l = slip.len();
    *v += u * push - slip * if l > 1e-6 { (FRICTION * push / l).min(1.0) } else { 0.0 };
}
