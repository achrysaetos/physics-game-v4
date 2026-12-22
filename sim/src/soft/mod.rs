//! Soft things on hard bones: clothes that lag, swing, slap and drape. See README.md.
pub mod bones;
pub mod cage;
pub mod lanes;
pub mod layer;

use crate::body::Tag;
use crate::math::*;
use crate::person::{Person, CHEST, PELVIS, SEGS};
use crate::world::World;
use bones::{fold_weights, Skeleton};
use cage::{draped, Cage, Sheet};
use lanes::*;
use layer::*;
use parry3d_f64::bounding_volume::Aabb;
use std::sync::Arc;

/// Base steps between two looks at whether the cloth has to move on, and the most it ever waits.
const BRISK: u64 = 5;
const EASY: u64 = 60;
/// It moves on before the body, or the cloth itself, has strayed this far from the straight line it was last seen on, m.
const ASTRAY: f32 = 0.0007;
/// Speed against its own running mean that rouses a sleeper, m/s, and the change of lean that does, m/s2.
const STIR: f32 = 0.10;
const TILT: f32 = 0.6;
/// Quiet for this long is asleep, s.
const QUIET: f64 = 0.3;
/// Over a body at rest cloth gives up straightening itself within this time, s.
const EASE: f64 = 0.4;

#[derive(Clone)]
pub struct Soft {
    pub cage: Arc<Cage>,
    /// One for each sheet of the cage. Shared by saved worlds until it moves.
    pub layers: Arc<Vec<Layer>>,
    lumps: Arc<Vec<Lump>>,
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
    lean: F3,
}

impl Soft {
    pub fn new(cage: Arc<Cage>, lumps: Vec<Lump>) -> Soft {
        let layers = Arc::new(cage.sheets.iter().map(Layer::still).collect());
        Soft { cage, layers, lumps: Arc::new(lumps), asleep: true, last: 0, fresh: false, calm: 0.0, idle: 0.0, due: 0.0, mean: [F3::ZERO; SEGS], before: [[F3::ZERO; 2]; SEGS], lean: F3::ZERO }
    }
}

/// The rest shape hangs from the shoulders under its own weight. The tension that carries it goes when the weight does, but never pushes.
fn lean(p: &Person, w: &World) -> F3 {
    let up = |s: usize| w.kin[p.seg[s] as usize].q * V3::Y;
    let trunk = (up(PELVIS) + up(CHEST)).normalize_or(V3::Y);
    F3::from(w.gravity - trunk * w.gravity.dot(trunk).min(0.0))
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
        let solid = Solid { frame: Frame::new(at.rotation, at.translation), half: [h.x as f32, h.y as f32, h.z as f32], vel: (k.v + k.w.cross(at.translation - k.x)).into(), spin: k.w.into() };
        if worn.contains(&col.body) { on.push(solid) } else { free.push(solid) }
    }
    (free, on)
}

pub fn step(w: &mut World) {
    if w.tick % BRISK != 0 { return; }
    let mut people = std::mem::take(&mut w.people);
    for p in people.iter_mut() {
        let Some(mut s) = p.soft.take() else { continue };
        s.advance(p, w);
        p.soft = Some(s);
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
            astray = astray.max((v - self.before[s][0]).square() + 0.01 * (now[s][1] - self.before[s][1]).square());
            self.mean[s] += (v - self.mean[s]) * (span / 0.05) as f32;
            stir = stir.max((v - self.mean[s]).square());
        }
        let lean = lean(p, w);
        if self.asleep {
            if stir < STIR * STIR && (lean - self.lean).square() < TILT * TILT { return; }
            let bones = Skeleton::of(p, w);
            let cage = self.cage.clone();
            for (l, s) in Arc::make_mut(&mut self.layers).iter_mut().zip(&cage.sheets) {
                l.wake(s, &bones.frames, &s.drive.as_ref().map_or(Default::default(), |d| fold_weights(d, &bones.turns)));
            }
            (self.asleep, self.fresh, self.last, self.calm, self.due, self.before) = (false, true, w.tick, 0.0, 0.0, now);
            return;
        }
        let passed = w.tick - self.last;
        let dt = passed as f64 * h;
        if passed < EASY && dt < self.due as f64 && astray.sqrt() * (dt as f32) < ASTRAY { return; }
        self.before = now;
        self.idle = if stir < 0.25 * STIR * STIR { self.idle + dt } else { 0.0 };
        let bones = Skeleton::of(p, w); 
        let (solids, worn) = solids(p, w);
        let cage = self.cage.clone();
        let layers = Arc::make_mut(&mut self.layers);
        let flesh: Vec<Flesh> = self.lumps.iter().enumerate().map(|(s, lump)| {
            let k = &w.kin[p.seg[s] as usize];
            let frame = Frame::new(k.q, k.x);
            Flesh { lump, centre: frame.point(lump.centre), frame, vel: k.v.into(), spin: k.w.into(), over: if matches!(s, PELVIS | 14 | 18) { 0.014 } else { 0.004 } }
        }).collect();
        let ease = (self.idle / EASE) as f32;
        let (mut fastest, mut change) = (0.0f32, 0.0f32);
        let folds: Vec<_> = cage.sheets.iter().map(|s| s.drive.as_ref().map_or(Default::default(), |d| fold_weights(d, &bones.turns))).collect();
        let under = cage.sheets.iter().position(|s| s.name == "legs").map_or(Default::default(), |k| folds[k]);
        for (k, (l, s)) in layers.iter_mut().zip(&cage.sheets).enumerate() {
            let m = Moment { bones: &bones.frames, folds: folds[k], under, lean, dt: dt as f32, haste: HASTE * (-ease).exp() + 4.0 * stir.sqrt(), torn: TORN + ease * ease, solids: &solids, worn: &worn, flesh: &flesh, flip: (w.tick / BRISK) & 1 == 0, fresh: self.fresh };
            let pulse = DESK.with_borrow_mut(|desk| l.step(s, &m, desk));
            (fastest, change) = (fastest.max(pulse.fastest), change.max(pulse.change));
        }
        // Some nodes change their speed far more than most.
        self.due = (2.0 * ASTRAY * dt as f32 / (3.0 * change.sqrt()).max(1e-6)).sqrt().min(1.5 * self.due.max(dt as f32));
        self.fresh = false;
        self.last = w.tick;
        self.calm = if fastest < (0.03 + 0.02 * ease).powi(2) && stir < 0.5 * STIR * STIR { self.calm + dt } else { 0.0 };
        if self.calm > QUIET {
            for ((l, s), f) in layers.iter_mut().zip(&cage.sheets).zip(&folds) { l.crease = creases(s, &l.at); l.sleep(s, &bones.frames, f); }
            self.asleep = true;
            self.lean = lean;
        }
    }

    /// For every node four words: offset of the surface in rest space, its turn, and the creases it has too little cage to show
    /// (how much it is pushed together, times cosine and sine of twice the way it is, counted from `along`), as pairs of 16-bit
    /// fractions of `REACH` and 1.
    pub fn show(&self, p: &Person, w: &World, o: &mut Vec<f32>) {
        let still = self.asleep && self.layers.iter().all(|l| l.at.iter().all(|d| d.square() < 1e-10));
        o.push(if still { 0.0 } else { self.cage.nodes() as f32 });
        if still { return; }
        let late = ((w.tick - self.last) as f64 * w.rates.h) as f32;
        let bones = (!self.asleep).then(|| Skeleton::of(p, w));
        for (l, s) in self.layers.iter().zip(&self.cage.sheets) {
            let n = s.rest.len();
            let folds = bones.as_ref().and_then(|b| s.drive.as_ref().map(|d| fold_weights(d, &b.turns))).unwrap_or_default();
            let rest: Vec<F3> = (0..n).map(|i| draped(s, i, &folds)).collect();
            let mut off = vec![F3::ZERO; n];
            let mut place = vec![F3::ZERO; s.held];
            for i in 0..s.held {
                let Some(b) = &bones else { off[i] = l.at[i]; continue };
                place[i] = l.at[i] + l.vel[i] * late;
                if i < s.free { let f = Frame::blend(&b.frames, &s.bone[i], &s.weight[i]); off[i] = f.undo(place[i] - f.point(rest[i])); }
            }
            let crease = if self.asleep { l.crease.clone() } else { creases(s, &place) };
            let (mut was, mut now) = (vec![F3::ZERO; n], vec![F3::ZERO; n]);
            for t in &s.tri {
                let [a, b, c] = t.map(|i| i as usize);
                if a.min(b).min(c) >= s.free { continue; }
                let (u, v) = (rest[b] - rest[a], rest[c] - rest[a]);
                let (x, y) = (u.cross(v), (u + off[b] - off[a]).cross(v + off[c] - off[a]));
                for i in [a, b, c] { was[i] += x; now[i] += y; }
            }
            for i in 0..n {
                let fold = crease.get(i).copied().unwrap_or_default();
                let (a, b) = (was[i].unit(), now[i].unit());
                let c = (2.0 * (1.0 + a.dot(b)).max(0.02)).sqrt();
                let turn = if was[i].square() == 0.0 { F3::ZERO } else { a.cross(b) * (1.0 / c) };
                let (d, turn) = ((off[i] * (1.0 / REACH)).array(), turn.array());
                o.extend([[d[0], d[1]], [d[2], fold[0]], [turn[0], turn[1]], [turn[2], fold[1]]].map(pack));
            }
        }
    }

    pub fn cage(&self) -> &Cage { &self.cage }
    /// Whether it rests, and base steps since the last of its own.
    pub fn pace(&self, tick: u64) -> (bool, u64) { (self.asleep, tick - self.last) }

    /// How it is doing, for the test pictures.
    pub fn tell(&self) -> String {
        if self.asleep { return "asleep".into(); }
        let (mut over, mut fast, mut far) = ((0.0f32, F3::ZERO), vec![], (0.0f32, F3::ZERO));
        for (l, s) in self.layers.iter().zip(&self.cage.sheets) {
            for (e, [i, j]) in s.pair.iter().enumerate() {
                let x = (l.at[*i as usize] - l.at[*j as usize]).len() / s.length[e].max((l.aim[*i as usize] - l.aim[*j as usize]).len()) - 1.0;
                if x > over.0 { over = (x, s.rest[*i as usize]); }
            }
            for i in 0..l.at.len() { let x = (l.at[i] - l.aim[i]).len(); if x > far.0 { far = (x, s.rest[i]); } }
            fast.extend(l.vel.iter().zip(&s.rest).map(|(v, r)| (v.len(), *r)));
        }
        fast.sort_by(|a, b| b.0.total_cmp(&a.0));
        let quick = fast.iter().filter(|f| f.0 > 0.1).count();
        format!("stretch {:.0} % at {:.2?}, fastest {:.2} m/s at {:.2?}, {quick} over 0.1, farthest {:.1} cm at {:.2?}", over.0 * 100.0, &over.1.array()[..3], fast[0].0, &fast[0].1.array()[..3], far.0 * 100.0, &far.1.array()[..3])
    }

    pub fn eat(&self, mut f: impl FnMut(f64)) {
        for l in self.layers.iter() { for v in l.at.iter().chain(&l.vel) { for k in 0..3 { f(v.array()[k] as f64); } } }
    }
}

/// How much the cloth at every node is pushed together, and which way, from where the nodes are.
fn creases(s: &Sheet, at: &[F3]) -> Vec<[f32; 2]> {
    let mut e = vec![[0.0f32; 3]; s.held];
    for ((p, h), g) in s.pair.iter().zip(&s.chord).zip(&s.tell) {
        let p = p.map(|i| i as usize);
        let x = (at[p[1]] - at[p[0]]).len() / h - 1.0;
        for k in 0..2 { for c in 0..3 { e[p[k]][c] += g[k][c] * x; } }
    }
    e.iter().map(|[x, y, z]| {
        let (mean, half) = (0.5 * (x + y), 0.5 * (x - y));
        let r = (half * half + z * z).sqrt();
        // Pushed together evenly from all sides it has no way to choose.
        let much = (r - mean - EVEN).clamp(0.0, 1.0) / (r + 0.02);
        [-half * much, -z * much]
    }).collect()
}
/// Cloth this much shorter than at rest still lies smooth.
const EVEN: f32 = 0.02;

/// Farthest offset a view can say, m.
pub const REACH: f32 = 0.5;

fn pack(v: [f32; 2]) -> f32 {
    let q = v.map(|x| (x.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32);
    f32::from_bits(q[0] | q[1] << 16)
}

fn lump(w: &World, body: u32) -> Lump {
    let b = &w.bodies[body as usize];
    let Some((c, planes)) = b.colliders.iter().map(|&c| &w.colliders[c as usize]).find_map(|c| Some((c, c.planes.as_ref()?))) else { return Lump::default() };
    let place = |p: V3| c.local.rotation * p + c.local.translation;
    Lump::new(place(c.bc).into(), c.bh.length() as f32 + 0.02, planes.iter().map(|&(n, d)| { let n = c.local.rotation * n; (n.into(), (d + n.dot(c.local.translation)) as f32) }).collect())
}

pub fn dress(w: &mut World, person: usize, file: &[u8]) -> bool {
    let Some(cage) = Cage::read(file) else { return false };
    let twin = w.people.iter().filter_map(|p| p.soft.as_ref()).find(|s| s.cage.person == cage.person).map(|s| s.cage.clone());
    let lumps = (0..SEGS).map(|s| lump(w, w.people[person].seg[s])).collect();
    w.people[person].soft = Some(Box::new(Soft::new(twin.unwrap_or_else(|| Arc::new(cage)), lumps)));
    true
}
