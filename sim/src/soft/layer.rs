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

#[derive(Default)]
pub struct Layer {
    /// Awake: every held node, and a spare one that unused places in a knot pull on. Asleep: nothing.
    pub node: Vec<Node>,
    /// The rest shape of every held node, then the body behind the `dressed` ones, with these weights of the folds. Only spares working it
    /// out again: it follows from the present pose, and a copy goes without.
    folded: Vec<F3>,
    folds: [[[f32; TARGETS]; 2]; 2],
    /// Asleep: offsets of the free nodes in rest space.
    pub still: Vec<F3>,
}

impl Clone for Layer {
    fn clone(&self) -> Layer { Layer { node: self.node.clone(), still: self.still.clone(), ..Layer::default() } }
}

/// Offset from the skinned place and speed against it, that place, and its own speed. Between two steps the node goes along with the
/// skinned place, wherever that is by then, and moves against it at `u`.
#[derive(Clone, Copy, Default)]
#[repr(C, align(64))]
pub struct Node { pub off: F3, pub u: F3, pub aim: F3, pub with: F3 }

/// A box in the room that cloth lies on or hangs against.
pub struct Solid {
    pub frame: Frame,
    pub half: [f32; 3],
    pub vel: F3,
    pub spin: F3,
    /// Bones, as bits, whose cloth it keeps down when it is worn over that.
    pub on: u64,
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
    /// Half the box that it fills around the centre.
    half: [f32; 3],
    pub planes: Vec<(F3, f32)>,
    /// The same planes by fours.
    fours: Vec<(Flock, Four)>,
    /// The plane that a ray from the centre leaves through, for `GAZE` by `GAZE` directions on each side of a cube.
    gaze: Vec<u16>,
}
const GAZE: usize = 14;

impl Lump {
    /// How far a point is outside of the plane it is farthest outside of. From the hull it is at least as far.
    pub fn apart(&self, p: F3) -> f32 { self.planes.iter().map(|(n, d)| n.dot(p) - d).fold(f32::MIN, f32::max) }

    pub fn new(centre: F3, half: [f32; 3], planes: Vec<(F3, f32)>) -> Lump {
        let reach = F3::new(half[0], half[1], half[2]).len() + 0.02;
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
        Lump { centre, reach, half, planes, fours, gaze }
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

    /// How far a point, `at` from the centre, is outside of the plane that the way there leads through. In the hull if that is less than nothing.
    #[inline(always)]
    fn toward(&self, at: F3) -> f32 {
        let r = at.array();
        let k = if r[0].abs() >= r[1].abs() && r[0].abs() >= r[2].abs() { 0 } else if r[1].abs() >= r[2].abs() { 1 } else { 2 };
        let scale = 0.5 * GAZE as f32 / r[k].abs().max(1e-9);
        let cell = |x: f32| ((x * scale + 0.5 * GAZE as f32) as usize).min(GAZE - 1);
        let side = 2 * k + (r[k] < 0.0) as usize;
        let (n, d) = &self.planes[self.gaze[(side * GAZE + cell(r[(k + 1) % 3])) * GAZE + cell(r[(k + 2) % 3])] as usize];
        n.dot(at + self.centre) - d
    }
}
/// The same where it is now.
pub struct Flesh<'a> {
    pub lump: &'a Lump,
    pub frame: Frame,
    pub vel: F3,
    pub spin: F3,
    /// Trousers over it, m.
    pub over: f32,
    /// For four points at a time: its centre and axes, half its box, and how far it reaches, squared.
    centre: Flock,
    axes: [Flock; 3],
    half: Flock,
    far: Four,
}
impl Flesh<'_> {
    pub fn new(lump: &Lump, frame: Frame, vel: F3, spin: F3, over: f32) -> Flesh<'_> {
        let h = lump.half;
        Flesh { lump, frame, vel, spin, over, centre: Flock::all(frame.point(lump.centre)), axes: frame.m.map(Flock::all), half: Flock::all(F3::new(h[0], h[1], h[2])), far: Four::all(lump.reach * lump.reach) }
    }
}
/// How far cloth may slide over its patch or hang off it before the rest of the body matters, m.
const STRAY: f32 = 0.012;
/// Steps in which the weight of a fold changes, small enough not to be seen.
const CREEP: f32 = 0.004;

/// What every node of a person's sheets shares during one step.
pub struct Moment<'a> {
    pub bones: &'a [Frame],
    pub folds: [[f32; TARGETS]; 2],
    /// The same for the trousers, which a shirt may hang over.
    pub under: [[f32; TARGETS]; 2],
    /// Gravity beyond what the rest shape already hangs under.
    pub lean: [F3; LIMBS],
    pub dt: f32,
    /// Greatest speed at which an error is made good, m/s.
    pub haste: f32,
    /// Greatest speed of cloth against the body, m/s.
    pub most: f32,
    /// `TORN`, or more over a body that has long been at rest.
    pub torn: f32,
    pub solids: &'a [Solid],
    /// Things hung on the body over the cloth, which they keep down.
    pub worn: &'a [Solid],
    pub flesh: &'a [Flesh<'a>],
    /// The trousers under a top.
    pub hems: Option<(&'a Hems, &'a Trousers)>,
    /// How far belly and thighs are off their bones.
    pub quiver: [F3; 3],
    /// Which way the edges are swept, so that no end of a chain is favoured.
    pub flip: bool,
    /// First step after a rest: take on the body's speed.
    pub fresh: bool,
}

impl Moment<'_> {
    fn shaken(&self, s: &Sheet, i: usize) -> F3 { let (k, much) = s.plump[i]; self.quiver[k as usize] * much }
}

impl Layer {
    pub fn still(s: &Sheet) -> Layer { Layer { still: vec![F3::ZERO; s.free], ..Layer::default() } }

    pub fn wake(&mut self, s: &Sheet, bones: &[Frame], folds: &[[f32; TARGETS]; 2]) {
        self.node.clear();
        for i in 0..s.held {
            let rest = draped(s, i, folds);
            let aim = s.threads[i].frame(bones).point(rest + s.slip[i]);
            let off = if i < s.free { Frame::blend(bones, &s.bone[i], &s.weight[i]).point(rest + self.still[i]) - aim } else { F3::ZERO };
            self.node.push(Node { off, aim, ..Node::default() });
        }
        self.node.push(Node::default());
        self.still = vec![];
    }

    /// Returns the creases it goes to rest with.
    pub fn sleep(&mut self, s: &Sheet, bones: &[Frame], folds: &[[f32; TARGETS]; 2]) -> Vec<[f32; 2]> {
        let at: Vec<F3> = self.node[..s.held].iter().map(|n| n.aim + n.off).collect();
        self.still = (0..s.free).map(|i| { let b = Frame::blend(bones, &s.bone[i], &s.weight[i]); b.undo(at[i] - b.point(draped(s, i, folds))) }).collect();
        (self.node, self.folded) = (vec![], vec![]);
        creases(s, &at)
    }

    /// One step.
    pub fn step(&mut self, s: &Sheet, m: &Moment, desk: &mut Desk) -> Pulse {
        let held = s.held;
        let folds = [m.folds, m.under].map(|f| f.map(|f| f.map(|w| (w / CREEP).round() * CREEP)));
        if self.folded.is_empty() || self.folds != folds {
            self.folds = folds;
            self.folded.clear();
            self.folded.extend((0..held).map(|i| worn(s, i, &folds[0])));
            self.folded.extend(s.dressed.iter().map(|&i| underlaid(s, i as usize, &folds[1])));
        }
        let (lo, hi) = carry(&self.folded, &mut self.node, s, m, desk);
        // Boxes that no part of this sheet comes near.
        let solids: ArrayVec<&Solid, 32> = m.solids.iter().filter(|b| b.near((lo + hi) * 0.5, (hi - lo) * 0.5)).take(32).collect();
        tie(&mut self.node[..held + 1], s, m, &mut desk.lost);
        settle(&mut self.node[..held + 1], s, m, &solids, desk)
    }
}

/// Moves the nodes on for the time that has passed, with the body, and applies all that works on each alone. Returns the box they fill.
#[inline(never)]
fn carry(folded: &[F3], node: &mut [Node], s: &Sheet, m: &Moment, desk: &mut Desk) -> (F3, F3) {
    let (n, held, dt, rate) = (s.free, s.held, m.dt, 1.0 / m.dt);
    let bones: &[Frame; BONES] = m.bones.try_into().unwrap();
    let folded = &folded[..held + s.dressed.len()];
    let threads = &s.threads[..held];
    let node = &mut node[..held + 1];
    let Desk { skin, lost, backs } = desk;
    backs.clear();
    backs.extend(s.blends.iter().map(|(b, w)| Frame::blend(m.bones, b, w)));
    skin.clear();
    lost.clear();
    node[held] = Node::default();
    for i in n..held {
        let goal = threads[i].point(bones, folded[i]) + m.shaken(s, i);
        let with = (goal - node[i].aim) * rate;
        node[i] = Node { off: F3::ZERO, u: F3::ZERO, aim: goal, with };
    }
    let all = Four::all;
    let trunk = Flock::all(m.lean[0]);
    let (mut lo, mut hi) = (F3::new(1e9, 1e9, 1e9), F3::new(-1e9, -1e9, -1e9));
    for (g, four) in s.fours.iter().enumerate() {
        let own: [usize; 4] = std::array::from_fn(|l| (4 * g + l).min(n - 1));
        let [mut goal, mut normal, mut centre, mut axis] = [[F3::ZERO; 4]; 4];
        for l in 0..4 {
            let i = own[l];
            let t = &threads[i];
            let shaken = m.shaken(s, i);
            goal[l] = t.point(bones, folded[i]) + shaken;
            let c = &backs[t.blend as usize];
            (normal[l], axis[l]) = (c.turn(t.normal()), c.turn(t.axis()));
            centre[l] = c.point(if t.dressed == 0 { t.back() } else { folded[held + t.dressed as usize - 1] }) + shaken;
        }
        let (goal, normal, centre, axis) = (Flock::of(goal), Flock::of(normal), Flock::of(centre), Flock::of(axis));
        let lean = four.sleeve.as_ref().map_or(trunk, |(from, share)| {
            let [a, b] = [0, 1].map(|e| Flock::of(from[e].map(|k| m.lean[k as usize % LIMBS])));
            a + (b - a) * *share
        });
        let old = own.map(|i| &node[i]);
        let part = |f: fn(&Node) -> F3| Flock::of(std::array::from_fn(|l| f(old[l])));
        let with = (goal - part(|n| n.aim)) * all(rate);
        let u = part(|n| n.u);
        let off = part(|n| n.off) + u * all(dt);
        let (was, v) = (u, u + part(|n| n.with));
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
        skin.push(Skin { out, centre: centre - out * four.radius, axis: axis * (all(1.0) / axis.square().max(all(1e-12)).root()), bent, was });
        let (off, u, goal, with) = (off.each(), u.each(), goal.each(), with.each());
        for l in 0..4 { let p = goal[l] + off[l]; lo = lo.min(p); hi = hi.max(p); }
        for l in 0..4 {
            let i = 4 * g + l;
            if i < n { node[i] = Node { off: off[l], u: u[l], aim: goal[l], with: with[l] }; }
        }
    }
    (lo, hi)
}

/// Contact with the body and with things, at the end. The nodes keep the speeds it leaves them for the next step.
#[inline(never)]
fn settle(node: &mut [Node], s: &Sheet, m: &Moment, solids: &[&Solid], desk: &Desk) -> Pulse {
    let (n, rate, all) = (s.free, 1.0 / m.dt, Four::all);
    let Desk { skin, lost, .. } = desk;
    let reach = (1u32 << m.flesh.len()) - 1;
    let hems = m.hems.filter(|_| s.top);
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
            let (p, out, back) = (here.each(), d.out.each(), r.array());
            let mut roomy = room.array();
            for l in 0..4 {
                if near >> l & 1 == 0 || b.on >> s.bone[own[l]][0] & 1 == 0 { continue; }
                // What is behind the body from here is not over it here.
                let Some(far) = b.over(p[l], out[l]).filter(|f| *f > -back[l]) else { continue };
                if under[l].map_or(true, |(f, _)| far < f) { under[l] = Some((far, b)); roomy[l] = 0.0; }
            }
            room = Four::of(roomy);
        }
        let gap_now = gap - room + slid;
        u = bounds(u, way, gap_now, rate, m.haste);
        // The rest is for few, one at a time.
        let stray = all(0.004).less(d.bent).or(all(1.5 * 1.5 * STRAY * STRAY).less(off.square())).bits();
        let low = hems.map_or(0, |(h, _)| (0..4).filter(|&l| h.room[own[l]].is_some()).map(|l| 1 << l).sum::<u32>());
        let touch = if solids.is_empty() { [0; 4] } else { touching(solids, here) };
        let meet = if stray == 0 { [0; 4] } else { meeting(m, four.near & reach, s.top, here, stray) };
        let odd = (0..4).filter(|&l| meet[l] != 0 || touch[l] != 0 || under[l].is_some()).map(|l| 1 << l).sum::<u32>() | low;
        if odd != 0 {
            let (here, out, way, turned) = (here.each(), d.out.each(), way.each(), gap_now.array());
            let (mut each, with, off) = (u.each(), with.each(), off.each());
            for l in 0..4 {
                if odd >> l & 1 == 0 { continue; }
                let mut v = each[l] + with[l];
                if let Some((far, b)) = under[l] { bound(&mut v, b.vel + b.spin.cross(here[l] - b.frame.o), -out[l], far - 0.002, rate, m.haste.max(HASTE)); }
                if meet[l] != 0 { press(&mut v, s.top, meet[l] & s.back[own[l]].near, m, here[l], with[l], off[l], out[l], if turned[l] < 0.0 { way[l] } else { F3::ZERO }, rate); }
                if let (true, Some((h, legs))) = (low >> l & 1 == 1, hems) { legs.keep_out(&mut v, here[l], h.room[own[l]].unwrap_or(0.0), rate, m.haste); }
                for (k, b) in solids.iter().enumerate() {
                    if touch[l] >> k & 1 == 0 { continue; }
                    let p = b.frame.back(here[l] - b.frame.o).array();
                    let q: [f32; 3] = std::array::from_fn(|k| p[k].abs() - b.half[k]);
                    let k = if q[0] >= q[1] && q[0] >= q[2] { 0 } else if q[1] >= q[2] { 1 } else { 2 };
                    if q[k] > 0.05 || q[(k + 1) % 3] > 0.0 || q[(k + 2) % 3] > 0.0 { continue; }
                    bound(&mut v, b.vel + b.spin.cross(here[l] - b.frame.o), b.frame.m[k] * p[k].signum(), q[k] - 0.0015, rate, m.haste);
                }
                // Between a thing and the body cloth stays on the skin, where its patch is its own.
                if turned[l] < 0.0 { bound(&mut v, with[l], way[l], turned[l], rate, m.haste.max(HASTE)); }
                each[l] = v - with[l];
            }
            u = Flock::of(each);
        }
        let v2 = u.square();
        u = u * (all(m.most) / v2.max(all(m.most * m.most)).root());
        fastest = fastest.max(v2);
        change = change + (u - d.was).square();
        let u = u.each();
        for l in 0..4 { node[own[l]].u = u[l]; }
    }
    for &i in lost.iter() {
        let i = i as usize;
        if i >= n { continue; }
        let l = node[i].off.len();
        node[i].u = -(node[i].off * ((0.2 * l * rate).min(1.5) / l.max(1e-6)));
        pulse.fastest = 1.0;
    }
    pulse.fastest = fastest.array().into_iter().fold(pulse.fastest, f32::max);
    pulse.change = change.array().iter().sum::<f32>() / n as f32;
    pulse
}

/// The trousers where a top may hang over them, as they are now.
#[derive(Default)]
pub struct Trousers { at: Vec<Flock>, out: Vec<Flock>, vel: Vec<F3> }

impl Trousers {
    pub fn lay(h: &Hems, s: &Sheet, layer: &Layer, bones: &[Frame], folds: &[[f32; TARGETS]; 2], flesh: &[Flesh]) -> Trousers {
        let mut o = Trousers::default();
        for four in h.under.chunks(4) {
            let (mut at, mut out) = ([F3::new(0.0, -1e3, 0.0); 4], [F3::ZERO; 4]);
            for (l, &i) in four.iter().enumerate() {
                let i = i as usize;
                let f = Frame::blend(bones, &s.bone[i], &s.weight[i]);
                at[l] = f.point(worn(s, i, folds)) + layer.node.get(i).filter(|_| i < s.free).map_or(F3::ZERO, |n| n.off);
                out[l] = f.turn(s.normal[i]).unit();
                // Twisting parts of a thigh go with it.
                let of = |b: u32| flesh.get(match b { 56 => 14, 60 => 18, b => b as usize });
                let (sum, whole) = s.bone[i].iter().zip(&s.weight[i]).filter_map(|(b, w)| Some((of(*b)?, *w))).fold((F3::ZERO, 1e-6), |(v, all), (k, w)| (v + (k.vel + k.spin.cross(at[l] - k.frame.o)) * w, all + w));
                o.vel.push(sum * (1.0 / whole));
            }
            o.at.push(Flock::of(at));
            o.out.push(Flock::of(out));
        }
        o
    }

    /// Keeps a node at `p` outside of the nearest part of them.
    fn keep_out(&self, v: &mut F3, p: F3, room: f32, rate: f32, haste: f32) {
        let here = Flock::all(p);
        let mut best = (1.0f32, 0);
        for (g, at) in self.at.iter().enumerate() {
            let d = (*at - here).square();
            if d.less(Four::all(best.0)).bits() == 0 { continue; }
            for (l, d) in d.array().into_iter().enumerate() { if d < best.0 { best = (d, 4 * g + l); } }
        }
        let (d, i) = best;
        if d > 0.05 * 0.05 { return; }
        let (at, out) = (self.at[i / 4].each()[i % 4], self.out[i / 4].each()[i % 4]);
        let high = (p - at).dot(out);
        // Beside the outermost of them there are none.
        if high < room && d - high * high < 0.03 * 0.03 { bound(v, self.vel[i], out, high - room, rate, haste); }
    }
}

/// How lively a sheet was in one step: the greatest speed of a node against the body, and the mean change of speed, both squared.
#[derive(Default, Clone, Copy)]
pub struct Pulse { pub fastest: f32, pub change: f32 }

/// What one step works out, kept only to spare the allocator.
#[derive(Default)]
pub struct Desk { backs: Vec<Frame>, skin: Vec<Skin>, lost: Vec<u32> }

/// The body behind four nodes: the way out of it, a point on the axis of its cylinder, that axis. And how fast they were.
struct Skin { out: Flock, centre: Flock, axis: Flock, bent: Four, was: Flock }

/// All edges once: the springs that make neighbours move alike, then the length of the cloth, which neither gives nor can be pushed together.
#[inline(never)]
fn tie(node: &mut [Node], s: &Sheet, m: &Moment, lost: &mut Vec<u32>) {
    if m.flip { for k in s.knots.iter().rev() { tighten(k, node, m, lost); } } else { for k in &s.knots { tighten(k, node, m, lost); } }
}

#[inline(always)]
fn tighten(k: &Knot, node: &mut [Node], m: &Moment, lost: &mut Vec<u32>) {
    let (dt, rate, all) = (m.dt, 1.0 / m.dt, Four::all);
    // SAFETY: `knots` in cage.rs makes them from edges that `Cage::read` has checked against `held`, and there are `held` + 1 nodes.
    let (a, b): ([&Node; 4], [&Node; 4]) = unsafe { (k.a.map(|i| node.get_unchecked(i as usize)), k.b.map(|i| node.get_unchecked(i as usize))) };
    let part = |f: fn(&Node) -> F3| Flock::of(std::array::from_fn(|l| f(b[l]) - f(a[l])));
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
        // SAFETY: as above.
        unsafe {
            node.get_unchecked_mut(k.a[l] as usize).u += pa[l];
            node.get_unchecked_mut(k.b[l] as usize).u -= pb[l];
        }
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

/// Which boxes each of four points is within reach of, as bits.
#[inline(never)]
fn touching(solids: &[&Solid], here: Flock) -> [u32; 4] {
    let mut touch = [0u32; 4];
    for (k, b) in solids.iter().enumerate() {
        let (q, all) = ((here - Flock::all(b.frame.o)).back(&b.frame), Four::all);
        let close = (q.x.abs() - all(b.half[0])).max(q.y.abs() - all(b.half[1])).max(q.z.abs() - all(b.half[2])).less(all(0.05)).bits();
        if close != 0 { for l in 0..4 { touch[l] |= (close >> l & 1) << k; } }
    }
    touch
}

/// Which of the segments `near` each of those points is in that are among the bits of `which`.
#[inline(never)]
fn meeting(m: &Moment, near: u32, top: bool, here: Flock, which: u32) -> [u32; 4] {
    let (mut meet, mut left, all) = ([0u32; 4], near, Four::all);
    while left != 0 {
        let k = left.trailing_zeros();
        left &= left - 1;
        let f = &m.flesh[k as usize];
        let from = here - f.centre;
        if from.square().less(f.far).bits() & which == 0 { continue; }
        let over = if top { f.over } else { 0.004 };
        let q = Flock { x: from.dot(f.axes[0]), y: from.dot(f.axes[1]), z: from.dot(f.axes[2]) };
        let close = (q.x.abs() - f.half.x).max(q.y.abs() - f.half.y).max(q.z.abs() - f.half.z).less(all(over)).bits() & which;
        if close == 0 { continue; }
        let q = q.each();
        for l in 0..4 { if close >> l & 1 == 1 && f.lump.toward(q[l]) < over { meet[l] |= 1 << k; } }
    }
    meet
}

/// Keeps cloth that has strayed from its patch out of the rest of the body.
fn press(v: &mut F3, top: bool, near: u32, m: &Moment, at: F3, with: F3, off: F3, out: F3, mut held_by: F3, rate: f32) {
    let mut left = near;
    while left != 0 {
        let f = &m.flesh[left.trailing_zeros() as usize];
        left &= left - 1;
        let over = if top { f.over } else { 0.004 };
        let q = f.frame.back(at - f.frame.o);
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

/// How much the cloth at every node is pushed together, and which way, from where the nodes are.
pub fn creases(s: &Sheet, at: &[F3]) -> Vec<[f32; 2]> {
    let mut e = vec![F3::ZERO; s.held];
    for (pair, tell) in s.pair.chunks(4).zip(s.tell.chunks(4)) {
        let r = Flock::of(std::array::from_fn(|l| pair.get(l).map_or(F3::ZERO, |p| at[p[1] as usize] - at[p[0] as usize])));
        let r = r.square().root().array();
        for ((p, t), r) in pair.iter().zip(tell).zip(r) { for k in 0..2 { e[p[k] as usize] += t.ends[k] * (r * t.chord - 1.0); } }
    }
    e.iter().map(|e| {
        let [x, y, z, _] = e.array();
        let (mean, half) = (0.5 * (x + y), 0.5 * (x - y));
        let r = (half * half + z * z).sqrt();
        // Pushed together evenly from all sides it has no way to choose.
        let much = (r - mean - EVEN).clamp(0.0, 1.0) / (r + 0.02);
        [-half * much, -z * much]
    }).collect()
}
/// Cloth this much shorter than at rest still lies smooth.
const EVEN: f32 = 0.02;
