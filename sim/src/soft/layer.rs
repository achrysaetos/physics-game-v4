//! One sheet in motion. Every node is a point mass in the room; the skinned mesh is only where it would hang if nothing moved.
use super::cage::*;
use super::lanes::*;
use arrayvec::ArrayVec;

/// Friction of cloth on skin, cloth and floor.
const FRICTION: f32 = 0.45;
/// Share of an error in length or depth made good in one step.
const MEND: f32 = 0.35;
/// Cloth drawn out to more than this, squared, is caught on the wrong side of something and passes through it to its place.
pub const TORN: f32 = 3.0;
/// And no faster than this on a body at rest, m/s, or cloth in a place too tight for it never comes to rest itself.
pub const HASTE: f32 = 0.4;
/// Share of an overlap along the cloth made good in one step.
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
    /// Whether a box in the room, middle and half size, comes within reach of cloth's contact with this one.
    fn near(&self, mid: F3, half: F3) -> bool {
        let (d, h) = ((mid - self.frame.o), half.array());
        (0..3).all(|k| { let n = self.frame.m[k]; let a = n.array(); n.dot(d).abs() < self.half[k] + 0.06 + a[0].abs() * h[0] + a[1].abs() * h[1] + a[2].abs() * h[2] })
    }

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
pub struct Lump {
    pub centre: F3,
    pub reach: f32,
    pub planes: Vec<(F3, f32)>,
    /// The same planes by fours.
    fours: Vec<(Flock, Four)>,
    /// The plane that a ray from the centre leaves through, for `GAZE` by `GAZE` directions on each side of a cube.
    gaze: Vec<u16>,
}
const GAZE: usize = 14;

impl Lump {
    pub fn new(centre: F3, reach: f32, planes: Vec<(F3, f32)>) -> Lump {
        let gaze = (0..if planes.is_empty() { 0 } else { 6 * GAZE * GAZE }).map(|c| {
            let (side, a, b) = (c / (GAZE * GAZE), c / GAZE % GAZE, c % GAZE);
            let mid = |k: usize| (k as f32 + 0.5) / GAZE as f32 * 2.0 - 1.0;
            let mut v = [0.0; 3];
            (v[side / 2], v[(side / 2 + 1) % 3], v[(side / 2 + 2) % 3]) = (if side % 2 == 0 { 1.0 } else { -1.0 }, mid(a), mid(b));
            let v = F3::new(v[0], v[1], v[2]);
            let way = |(n, d): &(F3, f32)| n.dot(v) / (d - n.dot(centre)).max(1e-4);
            (0..planes.len()).max_by(|&i, &j| way(&planes[i]).total_cmp(&way(&planes[j]))).unwrap() as u16
        }).collect();
        let fours = (0..planes.len().div_ceil(4)).map(|k| { let of = |l: usize| planes[(4 * k + l).min(planes.len() - 1)]; (Flock::of(std::array::from_fn(|l| of(l).0)), Four::of(std::array::from_fn(|l| of(l).1))) }).collect();
        Lump { centre, reach, planes, fours, gaze }
    }

    /// The plane through which a point leaves by the shortest way, if it is no more than `over` outside, when `own` is the side it came from.
    fn leave(&self, q: F3, own: F3, over: f32) -> Option<(F3, f32)> {
        let (q4, own) = (Flock::all(q), Flock::all(own * 0.05));
        let (mut most, mut best, mut which) = (Four::all(f32::MIN), Four::all(f32::MIN), Four::ZERO);
        for (k, (n, d)) in self.fours.iter().enumerate() {
            let x = n.dot(q4) - *d;
            most = most.max(x);
            let fit = x + n.dot(own);
            let better = best.less(fit);
            (best, which) = (better.pick(fit, best), better.pick(Four::all(k as f32), which));
        }
        if most.array().into_iter().fold(f32::MIN, f32::max) >= over { return None; }
        let (best, which) = (best.array(), which.array());
        let l = (0..4).max_by(|&a, &b| best[a].total_cmp(&best[b])).unwrap();
        let (n, d) = self.planes[(4 * which[l] as usize + l).min(self.planes.len() - 1)];
        Some((n, n.dot(q) - d))
    }

    /// One plane that a point outside, `r` from the centre, is most likely outside of.
    #[inline(always)]
    fn toward(&self, r: F3) -> &(F3, f32) {
        let r = r.array();
        let k = if r[0].abs() >= r[1].abs() && r[0].abs() >= r[2].abs() { 0 } else if r[1].abs() >= r[2].abs() { 1 } else { 2 };
        let scale = 0.5 * GAZE as f32 / r[k].abs().max(1e-9);
        let cell = |x: f32| ((x * scale + 0.5 * GAZE as f32) as usize).min(GAZE - 1);
        let side = 2 * k + (r[k] < 0.0) as usize;
        &self.planes[self.gaze[(side * GAZE + cell(r[(k + 1) % 3])) * GAZE + cell(r[(k + 2) % 3])] as usize]
    }
}
/// The same where it is now.
pub struct Flesh<'a> { pub lump: &'a Lump, pub frame: Frame, pub centre: F3, pub vel: F3, pub spin: F3, /** Trousers over it, m. */ pub over: f32 }
/// How far cloth may slide over its patch or hang off it before the rest of the body matters, m.
const STRAY: f32 = 0.012;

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

impl Layer {
    pub fn still(s: &Sheet) -> Layer { let n = s.held; Layer { at: vec![F3::ZERO; n], vel: vec![F3::ZERO; n], aim: vec![F3::ZERO; n], crease: vec![] } }

    pub fn wake(&mut self, s: &Sheet, bones: &[Frame], folds: &[[f32; TARGETS]; 2]) {
        for i in 0..s.held {
            let b = s.threads[i].frame(bones);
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

    /// One step.
    pub fn step(&mut self, s: &Sheet, m: &Moment, desk: &mut Desk) -> Pulse {
        let (n, held) = (s.free, s.held);
        let (dt, rate) = (m.dt, 1.0 / m.dt);
        let Layer { at, vel, aim, .. } = self;
        let (at, vel, aim) = (&mut at[..held], &mut vel[..held], &mut aim[..held]);
        if desk.node.len() < held + 1 { desk.node.resize(held + 1, Node::default()); }
        let (skin, lost, backs, node) = (&mut desk.skin, &mut desk.lost, &mut desk.backs, &mut desk.node[..held + 1]);
        backs.clear();
        backs.extend(s.blends.iter().map(|(b, w)| Frame::blend(m.bones, b, w)));
        skin.clear();
        lost.clear();
        node[held] = Node::default();
        for i in n..held {
            let goal = s.threads[i].frame(m.bones).point(draped(s, i, &m.folds));
            let with = (goal - aim[i]) * rate;
            node[i] = Node { off: F3::ZERO, u: F3::ZERO, aim: goal, with };
            (at[i], vel[i], aim[i]) = (goal, with, goal);
        }
        let all = Four::all;
        let lean = Flock::all(m.lean);
        let (mut lo, mut hi) = (F3::new(1e9, 1e9, 1e9), F3::new(-1e9, -1e9, -1e9));
        for (g, four) in s.fours.iter().enumerate() {
            let own: [usize; 4] = std::array::from_fn(|l| (4 * g + l).min(n - 1));
            let [mut goal, mut normal, mut centre, mut axis] = [[F3::ZERO; 4]; 4];
            for l in 0..4 {
                let i = own[l];
                let t = &s.threads[i];
                goal[l] = t.frame(m.bones).point(draped(s, i, &m.folds));
                let c = &backs[t.blend as usize];
                (normal[l], axis[l]) = (c.turn(t.normal()), c.turn(t.axis()));
                let mut p = t.back();
                if t.dressed { for (k, by) in s.back[i].folds.iter().flat_map(|f| f.iter()).enumerate() { p += *by * (m.under[1][k] + (m.under[0][k] - m.under[1][k]) * t.left()); } }
                centre[l] = c.point(p);
            }
            let (goal, normal, centre, axis) = (Flock::of(goal), Flock::of(normal), Flock::of(centre), Flock::of(axis));
            let with = (goal - Flock::of(own.map(|i| aim[i]))) * all(rate);
            let v = Flock::of(own.map(|i| vel[i]));
            let off = Flock::of(own.map(|i| at[i])) + v * all(dt) - goal;
            // Nothing can be this far away, and what is no number is not less than anything.
            let sound = (off.square() + v.square() * 1e-4).less(all(100.0));
            let keep = |v: Flock| Flock { x: sound.keep(v.x), y: sound.keep(v.y), z: sound.keep(v.z) };
            let off = keep(off);
            let mut u = if m.fresh { Flock::default() } else { keep(v - with) };
            u = (u + (lean - off * four.grip) * all(dt)) * (all(1.0) / (all(1.0) + (four.loss + four.grip * dt) * dt));
            let flat = normal.square().max(all(1e-12)).root();
            let out = normal * (all(1.0) / flat);
            // Where the body folds under it, its patch is no cylinder any more.
            let bent = (all(0.98) - flat).max(Four::ZERO) * four.bent;
            let past = (u + with * all(1.0 - CARRIED)).dot(out);
            u = u - out * (past * (all(1.0) - all(1.0) / (all(1.0) + past.abs() * (dt * s.drag))));
            skin.push(Skin { out, centre: centre - out * four.radius, axis: axis * (all(1.0) / axis.square().max(all(1e-12)).root()), bent });
            let (off, u, goal, with) = (off.each(), u.each(), goal.each(), with.each());
            for l in 0..4 { let p = goal[l] + off[l]; lo = lo.min(p); hi = hi.max(p); }
            for l in 0..4 {
                let i = 4 * g + l;
                if i < n { node[i] = Node { off: off[l], u: u[l], aim: goal[l], with: with[l] }; aim[i] = goal[l]; }
            }
        }
        // Boxes that no part of this sheet comes near.
        let solids: ArrayVec<&Solid, 32> = m.solids.iter().filter(|b| b.near((lo + hi) * 0.5, (hi - lo) * 0.5)).take(32).collect();
        let reach = (1u32 << m.flesh.len()) - 1;
        for pass in 0..PASSES {
            let knots = s.knots.len();
            for k in 0..knots { tie(&s.knots[if m.flip ^ (pass & 1 == 1) { knots - 1 - k } else { k }], node, m, lost); }
        }
        let mut pulse = Pulse::default();
        let (mut fastest, mut change) = (Four::ZERO, Four::ZERO);
        for (g, four) in s.fours.iter().enumerate() {
            let own: [usize; 4] = std::array::from_fn(|l| (4 * g + l).min(n - 1));
            let d = &skin[g];
            let (off, mut u) = (Flock::of(own.map(|i| node[i].off)), Flock::of(own.map(|i| node[i].u)));
            let (goal, with) = (Flock::of(own.map(|i| node[i].aim)), Flock::of(own.map(|i| node[i].with)));
            let here = goal + off;
            let w = here - d.centre;
            let along = d.axis.dot(w);
            let w = w - d.axis * along;
            let r = w.square().root().max(all(1e-4));
            let (gap, slid) = (r - four.radius, (along.abs() - all(STRAY)).max(Four::ZERO) + d.bent);
            // Deep inside, the way out is the side it came from.
            let (thin, inside) = (all(1.0) / four.radius, gap.less(Four::ZERO));
            let way = w * thin - d.out * (inside.keep(gap) * thin);
            let way = way * (all(1.0) / way.square().max(all(1e-12)).root());
            // How far out a thing worn over it leaves it, and which.
            let (mut room, mut under) = (four.room, [None; 4]);
            for b in m.worn {
                let near = (here - Flock::all(b.frame.o)).square().less(all(0.04)).bits();
                if near == 0 { continue; }
                let (p, out) = (here.each(), d.out.each());
                let mut roomy = room.array();
                for l in 0..4 {
                    if near >> l & 1 == 0 { continue; }
                    let Some(far) = b.over(p[l], out[l]) else { continue };
                    if under[l].map_or(true, |(f, _)| far < f) { under[l] = Some((far, b)); roomy[l] = 0.0; }
                }
                room = Four::of(roomy);
            }
            let gap_now = gap - room + slid;
            u = bounds(u, way, gap_now, rate, m.haste);
            // The rest is for few, one at a time.
            let stray = all(0.004).less(d.bent).or(all(STRAY * STRAY).less(off.square())).bits();
            let mut odd = stray | (0..4).filter(|&l| under[l].is_some()).map(|l| 1 << l).sum::<u32>();
            let mut touch = [0u32; 4];
            for (k, b) in solids.iter().enumerate() {
                let p = here - Flock::all(b.frame.o);
                let deep = |k: usize| p.dot(Flock::all(b.frame.m[k])).abs() - all(b.half[k]);
                let close = deep(0).max(deep(1)).max(deep(2)).less(all(0.05)).bits();
                if close != 0 { odd |= close; for l in 0..4 { touch[l] |= (close >> l & 1) << k; } }
            }
            let mut meet = [0u32; 4];
            if stray != 0 {
                let mut left = four.near & reach;
                while left != 0 {
                    let k = left.trailing_zeros();
                    left &= left - 1;
                    let f = &m.flesh[k as usize];
                    let close = (here - Flock::all(f.centre)).square().less(all(f.lump.reach * f.lump.reach)).bits() & stray;
                    if close != 0 { for l in 0..4 { meet[l] |= (close >> l & 1) << k; } }
                }
                odd &= !stray | (0..4).filter(|&l| meet[l] != 0).map(|l| 1 << l).sum::<u32>() | (0..4).filter(|&l| under[l].is_some() || touch[l] != 0).map(|l| 1 << l).sum::<u32>();
            }
            if odd != 0 {
                let (here, out, way, turned) = (here.each(), d.out.each(), way.each(), gap_now.array());
                let (mut each, with, off) = (u.each(), with.each(), off.each());
                for l in 0..4 {
                    if odd >> l & 1 == 0 { continue; }
                    let mut v = each[l] + with[l];
                    if let Some((far, b)) = under[l] { bound(&mut v, b.vel + b.spin.cross(here[l] - b.frame.o), -out[l], far - 0.002, rate, m.haste.max(HASTE)); }
                    if stray >> l & 1 == 1 { press(&mut v, s.top, meet[l] & s.back[own[l]].near, m, here[l], with[l], off[l], out[l], if turned[l] < 0.0 { way[l] } else { F3::ZERO }, rate); }
                    for (k, b) in solids.iter().enumerate() {
                        if touch[l] >> k & 1 == 0 { continue; }
                        let p = b.frame.back(here[l] - b.frame.o).array();
                        let q: [f32; 3] = std::array::from_fn(|k| p[k].abs() - b.half[k]);
                        let k = if q[0] >= q[1] && q[0] >= q[2] { 0 } else if q[1] >= q[2] { 1 } else { 2 };
                        if q[k] > 0.05 || q[(k + 1) % 3] > 0.0 || q[(k + 2) % 3] > 0.0 { continue; }
                        bound(&mut v, b.vel + b.spin.cross(here[l] - b.frame.o), b.frame.m[k] * p[k].signum(), q[k] - 0.0015, rate, m.haste);
                    }
                    each[l] = v - with[l];
                }
                u = Flock::of(each);
            }
            let v2 = u.square();
            u = u * (all(15.0) / v2.max(all(225.0)).root());
            fastest = fastest.max(v2);
            let v = u + with;
            change = change + (v - Flock::of(own.map(|i| vel[i]))).square();
            let (here, v) = (here.each(), v.each());
            for l in 0..4 { let i = 4 * g + l; if i < n { (at[i], vel[i]) = (here[l], v[l]); } }
        }
        for &i in lost.iter() {
            let i = i as usize;
            if i >= n { continue; }
            let d = &node[i];
            let l = d.off.len();
            vel[i] = d.with - d.off * ((0.2 * l * rate).min(1.5) / l.max(1e-6));
            pulse.fastest = 1.0;
        }
        pulse.fastest = fastest.array().into_iter().fold(pulse.fastest, f32::max);
        pulse.change = change.array().iter().sum::<f32>() / n as f32;
        pulse
    }
}

/// Times the edges are gone through in one step.
const PASSES: usize = 1;

/// How lively a sheet was in one step: the greatest speed of a node against the body, and the mean change of speed, both squared.
#[derive(Default, Clone, Copy)]
pub struct Pulse { pub fastest: f32, pub change: f32 }

/// What one step works out, kept only to spare the allocator.
#[derive(Default)]
pub struct Desk { node: Vec<Node>, backs: Vec<Frame>, skin: Vec<Skin>, lost: Vec<u32> }

/// Offset from the skinned place and speed against it, that place, and its own speed.
#[derive(Clone, Copy, Default)]
#[repr(C, align(64))]
struct Node { off: F3, u: F3, aim: F3, with: F3 }

/// The body behind four nodes: the way out of it, a point on the axis of its cylinder, that axis.
struct Skin { out: Flock, centre: Flock, axis: Flock, bent: Four }

/// Four edges: the springs that make neighbours move alike, then the length of the cloth, which neither gives nor can be pushed together.
#[inline(always)]
fn tie(k: &Knot, node: &mut [Node], m: &Moment, lost: &mut Vec<u32>) {
    let (dt, rate, all) = (m.dt, 1.0 / m.dt, Four::all);
    let (a, b): ([Node; 4], [Node; 4]) = (k.a.map(|i| node[i as usize]), k.b.map(|i| node[i as usize]));
    let part = |f: fn(&Node) -> F3| Flock::of(std::array::from_fn(|l| f(&b[l]) - f(&a[l])));
    let (off, u, own, with) = (part(|n| n.off), part(|n| n.u), part(|n| n.aim), part(|n| n.with));
    let share = k.free + all(1.0);
    // Pull and loss as they will be at the end of the step, so that a stiff edge cannot swing over.
    let stiff = (k.loss + k.pull * dt) * dt;
    let f = (off * (k.pull * dt) + u * stiff) * (all(1.0) / (all(1.0) + stiff * share));
    let r = own + off;
    let d2 = r.square();
    // Where the pose itself draws the skinned shape out, the cloth may be as long as that.
    let limit = (k.length * k.length).max(own.square());
    let least = k.least * k.least;
    // Half the squared length grows by r.v, so no root is needed.
    let grows = r.dot(u - f * share + with);
    let spare = (limit - d2) * (0.5 * rate);
    let long = grows - spare.less(Four::ZERO).pick((spare * MEND).max(k.length * -m.haste), spare);
    let short = grows + (d2 - least) * (0.5 * rate * PRESS);
    let (is_long, is_short) = (Four::ZERO.less(long), d2.less(least).and(short.less(Four::ZERO)));
    let e = is_long.pick(long, is_short.keep(short * PRESS));
    let f = f + r * (e / ((d2.max(least * 0.25) + all(1e-9)) * share));
    let (pa, pb) = (f.each(), (f * k.free).each());
    for l in 0..4 {
        node[k.a[l] as usize].u += pa[l];
        node[k.b[l] as usize].u -= pb[l];
    }
    let torn = (limit * m.torn).less(d2).bits();
    if torn != 0 { for l in 0..4 { if torn >> l & 1 == 1 { lost.extend([k.a[l] as u32, k.b[l] as u32]); } } }
}

/// `bound` for four, against a surface that goes along with the skinned place.
#[inline(always)]
fn bounds(u: Flock, way: Flock, gap: Four, rate: f32, haste: f32) -> Flock {
    let all = Four::all;
    let toward = u.dot(way);
    let least = gap.less(Four::ZERO).pick((gap * (-rate * MEND)).min(all(haste)), gap * -rate);
    let push = (least - toward).max(Four::ZERO);
    let slip = u - way * toward;
    let rub = (push * FRICTION / slip.square().max(all(1e-12)).root()).min(all(1.0));
    u + way * push - slip * rub
}

/// Keeps cloth that has strayed from its patch out of the rest of the body.
fn press(v: &mut F3, top: bool, near: u32, m: &Moment, at: F3, with: F3, off: F3, out: F3, mut held_by: F3, rate: f32) {
    let mut left = near;
    while left != 0 {
        let f = &m.flesh[left.trailing_zeros() as usize];
        left &= left - 1;
        let over = if top { f.over } else { 0.004 };
        let q = f.frame.back(at - f.frame.o);
        let (n, d) = f.lump.toward(q - f.lump.centre);
        if n.dot(q) - d >= over { continue; }
        let own = f.frame.back(out);
        let Some((away, gap)) = f.lump.leave(q, own, over) else { continue };
        let (u, fast) = (f.frame.turn(away), f.vel + f.spin.cross(at - f.frame.o));
        // Cloth caught between two parts of the body goes with them.
        if u.dot(held_by) < -0.1 {
            let l = off.len();
            *v = (fast + with) * 0.5 - off * ((0.1 * l * rate).min(0.5 * m.haste) / l.max(1e-6));
            break;
        }
        held_by += u;
        bound(v, fast, u, gap - over, rate, m.haste);
    }
}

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
