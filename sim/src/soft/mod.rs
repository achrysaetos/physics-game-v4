//! Soft things on hard bones: clothes that lag, swing, slap and drape. See README.md.
pub mod bones;
pub mod cage;
pub mod flesh;
pub mod hide;
pub mod lanes;
pub mod layer;

use crate::body::Tag;
use crate::math::*;
use crate::person::{Person, CHEST, HAND_L, HAND_R, PELVIS, SEGS};
use crate::world::World;
use bones::{fold_weights, Joints, Skeleton};
use cage::{draped, facing, Cage, Sheet, LIMBS};
use lanes::*;
use layer::*;
use parry3d_f64::bounding_volume::Aabb;
use std::sync::Arc;

/// Base steps between two looks at whether the cloth has to move on, and the most it ever waits.
const BRISK: u64 = 10;
const EASY: u64 = 60;
/// It moves on before the body under it, or the cloth itself, has strayed this far from the straight line it was last seen on, m.
const ASTRAY: f32 = 0.004;
/// Segments that no cloth hangs on: neck, head, hands, feet and toes.
const BARE: u32 = 1 << 4 | 1 << 5 | 1 << 9 | 1 << 13 | 1 << 16 | 1 << 17 | 1 << 20 | 1 << 21;
/// Speed against its own running mean that rouses a sleeper, m/s, and the change of lean that does, m/s2.
const STIR: f32 = 0.10;
const TILT: f32 = 0.6;
/// Quiet for this long is asleep, s.
const QUIET: f64 = 0.3;
/// Belly, left thigh, right thigh: the segment that carries it, how often it swings a second on someone slim, and how far it goes at most, m.
const PLUMP: [(usize, f32, f32); 3] = [(1, 9.0, 0.010), (14, 11.0, 0.007), (18, 11.0, 0.007)];
/// Over a body at rest cloth gives up straightening itself within this time, s.
const EASE: f64 = 0.4;

#[derive(Clone)]
pub struct Soft {
    pub cage: Arc<Cage>,
    /// One for each sheet of the cage. Shared by saved worlds until it moves.
    pub layers: Arc<Vec<Layer>>,
    lumps: Arc<Vec<Lump>>,
    joints: Arc<Joints>,
    /// What `show` says while it is asleep.
    seen: Arc<Vec<f32>>,
    pub asleep: bool,
    last: u64,
    fresh: bool,
    calm: f64,
    /// How long the body has lain still, s.
    idle: f64,
    /// How long the cloth can go straight on by its own doing, s.
    due: f32,
    /// Running mean of every segment's speed; speed and turn at the last step; the lean the cloth went to sleep under.
    mean: [F3; SEGS],
    before: [[F3; 2]; SEGS],
    lean: [F3; LIMBS],
    /// Belly and thighs: how far off their bones and how fast against them.
    quiver: [[F3; 2]; 3],
}

impl Soft {
    pub fn new(cage: Arc<Cage>, lumps: Vec<Lump>, joints: Joints) -> Soft {
        let layers = Arc::new(cage.sheets.iter().map(Layer::still).collect());
        Soft { cage, layers, lumps: Arc::new(lumps), joints: Arc::new(joints), seen: Arc::new(vec![0.0]), asleep: true, last: 0, fresh: false, calm: 0.0, idle: 0.0, due: 0.0, mean: [F3::ZERO; SEGS], before: [[F3::ZERO; 2]; SEGS], lean: [F3::ZERO; LIMBS], quiver: [[F3::ZERO; 2]; 3] }
    }
}

/// The rest shape hangs from the shoulders under its own weight, and a sleeve from the elbow and the shoulder. The tension that carries it goes
/// when the weight does, but never pushes: in someone who falls, or whose speed grows by `gain(segment)` m/s2, cloth has no more weight than he has.
/// So a sleeve lies on top of an arm that is held out, and hangs below it.
fn lean(p: &Person, w: &World, gain: impl Fn(usize) -> F3) -> [F3; LIMBS] {
    let g = F3::from(w.gravity);
    let beyond = |up: V3, gain: F3| {
        let up = F3::from(up.normalize_or(V3::Y));
        let carried = (-g.dot(up)).max(0.0);
        g + up * (carried + gain.dot(up)).clamp(0.0, carried)
    };
    let turn = |s: usize| w.kin[p.seg[s] as usize].q;
    std::array::from_fn(|k| match k {
        0 => beyond(turn(PELVIS) * V3::Y + turn(CHEST) * V3::Y, (gain(PELVIS) + gain(CHEST)) * 0.5),
        _ => { let s = [7, 8, 11, 12][k - 1]; beyond(turn(s) * (p.def.joint(s) - p.def.joint(s + 1)), gain(s)) }
    })
}

thread_local! { static DESK: std::cell::RefCell<Desk> = Default::default(); }

/// Boxes a person's clothes may touch, and those that hang on the belt over them.
fn solids(p: &Person, w: &World) -> (Vec<Solid>, Vec<Solid>) {
    let (mut lo, mut hi) = (V3::splat(1e9), V3::splat(-1e9));
    for s in 0..SEGS { let x = w.origin(p.seg[s]); lo = lo.min(x); hi = hi.max(x); }
    let pelvis = p.seg[PELVIS];
    let worn: Vec<u32> = w.holds.iter().filter(|h| h.alive && h.a == pelvis).map(|h| h.b).collect();
    let bb = Aabb::new(lo - V3::splat(0.25), hi + V3::splat(0.25));
    let mut near: Vec<u32> = vec![];
    w.around(&bb, |c| near.push(c));
    // What moves is on no list unless bullets are about.
    for &b in &w.awake {
        let body = &w.bodies[b as usize];
        if matches!(body.tag, Tag::Segment { .. } | Tag::Round(_)) || (w.kin[b as usize].x - (lo + hi) * 0.5).length() > (hi - lo).length() * 0.5 + 0.6 { continue; }
        near.extend(&body.colliders);
    }
    near.sort_unstable();
    near.dedup();
    let (mut free, mut on) = (vec![], vec![]);
    for c in near {
        let col = &w.colliders[c as usize];
        let Some(h) = col.half.filter(|h| col.alive && h.min_element() > 0.008) else { continue };
        let (at, k) = (w.collider_pose(col), &w.kin[col.body as usize]);
        let solid = Solid { frame: Frame::new(at.rotation, at.translation), half: [h.x as f32, h.y as f32, h.z as f32], vel: (k.v + k.w.cross(at.translation - k.x)).into(), spin: k.w.into(), on: u64::MAX };
        if worn.contains(&col.body) { on.push(solid) } else { free.push(solid) }
    }
    // Each hand is over the other's sleeve when they hold one thing.
    let hands = [HAND_L, HAND_R].map(|h| w.origin(p.seg[h]));
    if (hands[0] - hands[1]).length() < 0.25 { for side in 0..2 { on.push(palm(p, w, side, ARM[1 - side])); } }
    (free, on)
}

/// Bones of a forearm and hand: left, right.
const ARM: [u64; 2] = [1 << 8 | 1 << 9 | 1 << 55, 1 << 12 | 1 << 13 | 1 << 59];

/// The flat of a hand as a box, for cloth on the bones in `on`.
fn palm(p: &Person, w: &World, side: usize, on: u64) -> Solid {
    let (h, body) = (p.def.hand(side), p.seg[[HAND_L, HAND_R][side]]);
    let k = w.now(body);
    let (o, q) = w.shown(body);
    let far = (h.fingers[2][0] + h.fingers[3][0]) * 0.5;
    let long = far.length();
    let (along, flat) = (far / long, h.palm);
    // The ball of the thumb makes it thicker towards the palm.
    let mid = far * 0.42 + flat * (0.04 * long);
    let half = [0.45, 0.23, 0.39].map(|x| x * long as f32);
    Solid { frame: Frame { m: [q * along, q * flat, q * along.cross(flat)].map(F3::from), o: (o + q * mid).into() }, half, vel: (k.v + k.w.cross(o + q * mid - k.x)).into(), spin: k.w.into(), on }
}

pub fn step(w: &mut World) {
    let mut people = std::mem::take(&mut w.people);
    for p in people.iter_mut() {
        if w.tick % BRISK == 0 { if let Some(mut s) = p.soft.take() { s.advance(p, w); p.soft = Some(s); } }
        if let Some(mut f) = p.flesh.take() { f.advance(p, w); p.flesh = Some(f); }
    }
    w.people = people;
}

impl Soft {
    fn advance(&mut self, p: &Person, w: &World) {
        let h = w.rates.h;
        let span = BRISK as f64 * h;
        let (mut stir, mut astray) = (0.0f32, 0.0f32);
        let now: [[F3; 2]; SEGS] = std::array::from_fn(|s| { let k = &w.kin[p.seg[s] as usize]; [k.v.into(), k.w.into()] });
        for s in 0..SEGS {
            let v = now[s][0];
            if BARE >> s & 1 == 0 { astray = astray.max((v - self.before[s][0]).square() + 0.01 * (now[s][1] - self.before[s][1]).square()); }
            self.mean[s] += (v - self.mean[s]) * (span / 0.05) as f32;
            stir = stir.max((v - self.mean[s]).square());
        }
        if self.asleep {
            if stir < STIR * STIR && lean(p, w, |_| F3::ZERO).iter().zip(&self.lean).all(|(a, b)| (*a - *b).square() < TILT * TILT) { return; }
            let bones = Skeleton::of(&self.joints, p, w, self.cage.fingers);
            let cage = self.cage.clone();
            for (l, s) in Arc::make_mut(&mut self.layers).iter_mut().zip(&cage.sheets) {
                l.wake(s, &bones.frames, &s.drive.as_ref().map_or(Default::default(), |d| fold_weights(d, &bones.turns)));
            }
            self.shake(p, &now, BRISK as f32 * h as f32);
            (self.asleep, self.fresh, self.last, self.calm, self.due, self.before) = (false, true, w.tick, 0.0, 0.0, now);
            return;
        }
        let passed = w.tick - self.last;
        let dt = passed as f64 * h;
        if passed < EASY && dt < self.due as f64 && astray.sqrt() * (dt as f32) < ASTRAY { return; }
        self.shake(p, &now, dt as f32);
        let lean = lean(p, w, |s| (now[s][0] - self.before[s][0]) * (1.0 / dt as f32));
        self.before = now;
        self.idle = if stir < 0.25 * STIR * STIR { self.idle + dt } else { 0.0 };
        let bones = Skeleton::of(&self.joints, p, w, self.cage.fingers);
        let (solids, worn) = solids(p, w);
        let cage = self.cage.clone();
        let layers = Arc::make_mut(&mut self.layers);
        let flesh: Vec<Flesh> = self.lumps.iter().enumerate().map(|(s, lump)| {
            let k = w.now(p.seg[s]);
            Flesh::new(lump, Frame::new(k.q, k.x), k.v.into(), k.w.into(), if matches!(s, PELVIS | 14 | 18) { 0.014 } else { 0.004 })
        }).collect();
        let ease = (self.idle / EASE) as f32;
        let (mut fastest, mut change) = (0.0f32, 0.0f32);
        let folds: Vec<_> = cage.sheets.iter().map(|s| s.drive.as_ref().map_or(Default::default(), |d| fold_weights(d, &bones.turns))).collect();
        let under = cage.sheets.iter().position(|s| s.name == "legs").map_or(Default::default(), |k| folds[k]);
        let trousers = cage.hems.as_ref().map(|h| Trousers::lay(h, &cage.sheets[h.legs], &layers[h.legs], &bones.frames, &folds[h.legs], &flesh));
        for (k, (l, s)) in layers.iter_mut().zip(&cage.sheets).enumerate() {
            let m = Moment { hems: cage.hems.as_ref().zip(trousers.as_ref()), bones: &bones.frames, folds: folds[k], under, lean, dt: dt as f32, haste: HASTE * (-ease).exp() + 4.0 * stir.sqrt(), most: (4.0 + 2.0 * stir.sqrt()).min(15.0), torn: TORN + ease * ease, solids: &solids, worn: &worn, flesh: &flesh, quiver: self.quiver.map(|q| q[0]), flip: (w.tick / BRISK) & 1 == 0, fresh: self.fresh };
            let pulse = DESK.with_borrow_mut(|desk| l.step(s, &m, desk));
            (fastest, change) = (fastest.max(pulse.fastest), change.max(pulse.change));
        }
        // Some nodes change their speed far more than most.
        self.due = (ASTRAY * dt as f32 / (2.0 * change.sqrt()).max(1e-6)).sqrt().min(1.5 * self.due.max(dt as f32));
        self.fresh = false;
        self.last = w.tick;
        self.calm = if fastest < (0.03 + 0.02 * ease).powi(2) && stir < 0.5 * STIR * STIR { self.calm + dt } else { 0.0 };
        if self.calm > QUIET {
            let mut seen = vec![cage.nodes() as f32];
            for ((l, s), f) in layers.iter_mut().zip(&cage.sheets).zip(&folds) { let c = l.sleep(s, &bones.frames, f); spell(s, &l.still, &c, &mut seen); }
            self.seen = Arc::new(seen);
            self.asleep = true;
            self.lean = lean;
            self.quiver = Default::default();
        }
    }

    /// Belly and thighs stay behind when their bones are jolted, and swing back.
    fn shake(&mut self, p: &Person, now: &[[F3; 2]; SEGS], dt: f32) {
        let stout = (p.def.mass / p.def.height.powi(2) / 24.0).clamp(0.8, 1.5) as f32;
        for ((seg, often, most), q) in PLUMP.into_iter().zip(&mut self.quiver) {
            let (swing, most) = (std::f32::consts::TAU * often / stout, most * stout * stout);
            // First on to where it is shown already, so that no step can be seen.
            q[0] += q[1] * dt;
            // The farther it is out, the harder it is held.
            let pull = swing * swing * (1.0 + 4.0 * q[0].square() / (most * most));
            q[1] = (q[1] - (now[seg][0] - self.before[seg][0]) - q[0] * (pull * dt)) * (1.0 / (1.0 + 2.0 * 0.45 * swing * dt + pull * dt * dt));
        }
    }

    /// For every node four words: offset of the surface in rest space, its turn, and the creases it has too little cage to show
    /// (how much it is pushed together, times cosine and sine of twice the way it is, counted from `along`), as pairs of 16-bit
    /// fractions of `REACH` and 1.
    pub fn show(&self, p: &Person, w: &World, o: &mut Vec<f32>) {
        if self.asleep { o.extend_from_slice(&self.seen); return; }
        o.push(self.cage.nodes() as f32);
        let late = ((w.tick - self.last) as f64 * w.rates.h) as f32;
        let bones = Skeleton::of(&self.joints, p, w, self.cage.fingers);
        let quiver = self.quiver.map(|q| q[0] + q[1] * late);
        let shakes = quiver.iter().any(|q| q.square() > 1e-8);
        for (l, s) in self.layers.iter().zip(&self.cage.sheets) {
            let folds = s.drive.as_ref().map(|d| fold_weights(d, &bones.turns)).unwrap_or_default();
            let mut place = vec![F3::ZERO; s.held];
            let shaken = |i: usize| { let (k, much) = s.plump[i]; quiver[k as usize] * much };
            let off: Vec<F3> = (0..if shakes { s.rest.len() } else { s.held }).map(|i| {
                if i >= s.held { return Frame::blend(&bones.frames, &s.bone[i], &s.weight[i]).undo(shaken(i)); }
                let (f, rest, n) = (s.threads[i].frame(&bones.frames), draped(s, i, &folds), &l.node[i]);
                let d = n.off + n.u * late + shaken(i);
                place[i] = f.point(rest + s.slip[i]) + d;
                if i >= s.free { return Frame::blend(&bones.frames, &s.bone[i], &s.weight[i]).undo(shaken(i)); }
                if s.apart[i] { let f = Frame::blend(&bones.frames, &s.bone[i], &s.weight[i]); f.undo(place[i] - f.point(rest)) } else { f.undo(d) }
            }).collect();
            spell(s, &off, &creases(s, &place), o);
        }
    }

    pub fn cage(&self) -> &Cage { &self.cage }
    /// Whether it rests, and base steps since the last of its own.
    pub fn pace(&self, tick: u64) -> (bool, u64) { (self.asleep, tick - self.last) }

    /// How far belly and thighs are off their bones, m. For tests.
    pub fn shaken(&self) -> [f32; 3] { self.quiver.map(|q| q[0].len()) }

    /// How it is doing, for the test pictures.
    pub fn tell(&self) -> String {
        if self.asleep { return "asleep".into(); }
        let (mut over, mut fast, mut far) = ((0.0f32, F3::ZERO), vec![], (0.0f32, F3::ZERO));
        for (l, s) in self.layers.iter().zip(&self.cage.sheets) {
            let at = |i: usize| l.node[i].aim + l.node[i].off;
            for (e, [i, j]) in s.pair.iter().enumerate() {
                let (i, j) = (*i as usize, *j as usize);
                let x = (at(i) - at(j)).len() / s.length[e].max((l.node[i].aim - l.node[j].aim).len()) - 1.0;
                if x > over.0 { over = (x, s.rest[i]); }
            }
            for (n, r) in l.node[..s.free].iter().zip(&s.rest) { let x = n.off.len(); if x > far.0 { far = (x, *r); } }
            fast.extend(l.node[..s.free].iter().zip(&s.rest).map(|(n, r)| ((n.u + n.with).len(), *r)));
        }
        fast.sort_by(|a, b| b.0.total_cmp(&a.0));
        let quick = fast.iter().filter(|f| f.0 > 0.1).count();
        format!("stretch {:.0} % at {:.2?}, fastest {:.2} m/s at {:.2?}, {quick} over 0.1, farthest {:.1} cm at {:.2?}", over.0 * 100.0, &over.1.array()[..3], fast[0].0, &fast[0].1.array()[..3], far.0 * 100.0, &far.1.array()[..3])
    }

    pub fn eat(&self, mut f: impl FnMut(f64)) {
        for l in self.layers.iter() { for v in l.node.iter().flat_map(|n| [&n.off, &n.u]).chain(&l.still) { for k in 0..3 { f(v.array()[k] as f64); } } }
        for v in self.quiver.iter().flatten() { for k in 0..3 { f(v.array()[k] as f64); } }
    }
}

/// Farthest offset a view can say, m.
pub const REACH: f32 = 0.5;

/// The four words of every node of a sheet, from the offsets in rest space of those that are not simply skin, and the creases of the same.
fn spell(s: &Sheet, off: &[F3], crease: &[[f32; 2]], o: &mut Vec<f32>) {
    let now = facing(s, |i| off.get(i).map_or(s.rest[i], |d| s.rest[i] + *d));
    for (i, (a, b)) in s.facing.iter().zip(&now).enumerate() {
        // Nodes out of reach of any that moves have no triangles here.
        let turn = if a.square() == 0.0 { F3::ZERO } else { a.cross(*b) * (1.0 / (2.0 * (1.0 + a.dot(*b)).max(0.02)).sqrt()) };
        let (d, c) = (off.get(i).copied().unwrap_or_default(), crease.get(i).copied().unwrap_or_default());
        o.extend((d * (1.0 / REACH)).packed(c[0], turn, c[1]));
    }
}

fn lump(w: &World, body: u32) -> Lump {
    let b = &w.bodies[body as usize];
    let Some((c, planes)) = b.colliders.iter().map(|&c| &w.colliders[c as usize]).find_map(|c| Some((c, c.planes.as_ref()?))) else { return Lump::default() };
    let place = |p: V3| c.local.rotation * p + c.local.translation;
    let half = [V3::X, V3::Y, V3::Z].map(|e| (0..3).map(|k| (c.local.rotation * [V3::X, V3::Y, V3::Z][k]).dot(e).abs() * c.bh[k]).sum::<f64>() as f32);
    Lump::new(place(c.bc).into(), half, planes.iter().map(|&(n, d)| { let n = c.local.rotation * n; (n.into(), (d + n.dot(c.local.translation)) as f32) }).collect())
}

/// Every node of a person's clothes and skin, their number first: what `SOFT` in the view has for each.
pub fn show(p: &Person, w: &World, fine: bool, o: &mut Vec<f32>) {
    let at = o.len();
    let Some(s) = &p.soft else { return o.push(0.0) };
    s.show(p, w, o);
    if let Some(f) = &p.flesh { o[at] += f.show(p, w, fine, o) as f32; }
}

/// Reads a person's `.cage` or `.flesh` file.
pub fn dress(w: &mut World, person: usize, file: &[u8]) -> bool {
    let Some(mut cage) = Cage::read(file) else { return give(w, person, file) };
    let p = &w.people[person];
    let lumps: Vec<Lump> = (0..SEGS).map(|s| lump(w, p.seg[s])).collect();
    let twin = w.people.iter().filter_map(|p| p.soft.as_ref()).find(|s| s.cage.person == cage.person).map(|s| s.cage.clone());
    let cage = twin.unwrap_or_else(|| { cage.trim(|s, at| lumps[s].apart(at - p.def.joint(s).into())); cage.pad(|s| p.def.joint(s).into()); Arc::new(cage) });
    w.people[person].soft = Some(Box::new(Soft::new(cage, lumps, Joints::of(&w.people[person].def))));
    true
}

fn give(w: &mut World, person: usize, file: &[u8]) -> bool {
    let twin = w.people.iter().filter_map(|p| p.flesh.as_ref()).map(|f| f.give.clone()).find(|g| g.person == w.people[person].def.id);
    let Some(g) = twin.or_else(|| {
        let def = &w.people[person].def;
        flesh::Give::read(file, &[0, 1].map(|s| def.hand(s).fingers.map(|f| f.map(|p| p + def.joint([HAND_L, HAND_R][s]))))).map(Arc::new)
    }) else { return false };
    w.people[person].flesh = Some(Box::new(flesh::Flesh::new(g, Joints::of(&w.people[person].def))));
    true
}
