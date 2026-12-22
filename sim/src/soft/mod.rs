//! Soft things on hard bones: clothes that lag, swing, slap and drape. See README.md.
pub mod bones;
pub mod cage;
pub mod lanes;
pub mod layer;

use crate::math::*;
use crate::person::{Person, CHEST, PELVIS, SEGS};
use crate::world::World;
use bones::{fold_weights, Skeleton};
use cage::Cage;
use lanes::*;
use layer::*;
use parry3d_f64::bounding_volume::Aabb;
use std::sync::Arc;

/// Base steps between two steps of the cloth, at ordinary times and while a jolt runs through it.
const EASY: u64 = 20;
const BRISK: u64 = 5;
/// How long a jolt keeps it brisk, s.
const JOLT: f64 = 0.06;
/// Speed against its own running mean that rouses a sleeper, m/s, and the change of lean that does, m/s2.
const STIR: f32 = 0.10;
const TILT: f32 = 0.6;
/// Quiet for this long is asleep, s.
const QUIET: f64 = 0.3;

#[derive(Clone)]
pub struct Soft {
    pub cage: Arc<Cage>,
    /// One for each sheet of the cage. Shared by saved worlds until it moves.
    pub layers: Arc<Vec<Layer>>,
    pub asleep: bool,
    last: u64,
    fresh: bool,
    calm: f64,
    brisk: u64,
    /// Running mean of every segment's speed, and the lean the cloth went to sleep under.
    mean: [F3; SEGS],
    before: [F3; SEGS],
    lean: F3,
}

impl Soft {
    pub fn new(cage: Arc<Cage>) -> Soft {
        let layers = Arc::new(cage.sheets.iter().map(Layer::still).collect());
        Soft { cage, layers, asleep: true, last: 0, fresh: false, calm: 0.0, brisk: 0, mean: [F3::ZERO; SEGS], before: [F3::ZERO; SEGS], lean: F3::ZERO }
    }
}

/// The folds were made with the trunk upright, so only what its lean adds to gravity pulls on them.
fn lean(p: &Person, w: &World) -> F3 {
    let up = |s: usize| w.kin[p.seg[s] as usize].q * V3::Y;
    let trunk = (up(PELVIS) + up(CHEST)).normalize_or(V3::Y);
    F3::from(w.gravity - trunk * w.gravity.dot(V3::Y))
}

/// Boxes a person's clothes may touch.
fn solids(p: &Person, w: &World, bones: &Skeleton) -> Vec<Solid> {
    let (mut lo, mut hi) = (V3::splat(1e9), V3::splat(-1e9));
    for s in 0..SEGS { let x = w.origin(p.seg[s]); lo = lo.min(x); hi = hi.max(x); }
    let _ = bones;
    let bb = Aabb::new(lo - V3::splat(0.25), hi + V3::splat(0.25));
    let mut near: Vec<u32> = vec![];
    w.around(&bb, |c| near.push(c));
    near.sort_unstable();
    near.dedup();
    near.iter().filter_map(|&c| {
        let col = &w.colliders[c as usize];
        let h = col.half.filter(|h| col.alive && h.min_element() > 0.008)?;
        let (at, k) = (w.collider_pose(col), &w.kin[col.body as usize]);
        Some(Solid { frame: Frame::new(at.rotation, at.translation), half: [h.x as f32, h.y as f32, h.z as f32], vel: (k.v + k.w.cross(at.translation - k.x)).into(), spin: k.w.into() })
    }).collect()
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
        let mut stir = 0.0f32;
        for s in 0..SEGS {
            let v = F3::from(w.kin[p.seg[s] as usize].v);
            if (v - self.before[s]).square() > (250.0 * span as f32).powi(2) { self.brisk = w.tick + (JOLT / h) as u64; }
            self.before[s] = v;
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
            (self.asleep, self.fresh, self.last, self.calm) = (false, true, w.tick, 0.0);
            return;
        }
        let passed = w.tick - self.last;
        if passed < if w.tick < self.brisk { BRISK } else { EASY } { return; }
        let dt = passed as f64 * h;
        let bones = Skeleton::of(p, w);
        let solids = solids(p, w, &bones);
        let cage = self.cage.clone();
        let layers = Arc::make_mut(&mut self.layers);
        let mut fastest = 0.0f32;
        let folds: Vec<_> = cage.sheets.iter().map(|s| s.drive.as_ref().map_or(Default::default(), |d| fold_weights(d, &bones.turns))).collect();
        let under = cage.sheets.iter().position(|s| s.name == "legs").map_or(Default::default(), |k| folds[k]);
        for (k, (l, s)) in layers.iter_mut().zip(&cage.sheets).enumerate() {
            let m = Moment { bones: &bones.frames, folds: folds[k], under, lean, dt: dt as f32, solids: &solids, flip: (w.tick / BRISK) & 1 == 0, fresh: self.fresh };
            fastest = fastest.max(l.step(s, &m));
        }
        self.fresh = false;
        self.last = w.tick;
        self.calm = if fastest < 0.03 * 0.03 && stir < 0.5 * STIR * STIR { self.calm + dt } else { 0.0 };
        if self.calm > QUIET {
            for (l, s) in layers.iter_mut().zip(&cage.sheets) { l.sleep(s, &bones.frames); }
            self.asleep = true;
            self.lean = lean;
        }
    }

    /// For every node four words: offset and turn of the surface in rest space, and how much the cloth is drawn together, as
    /// pairs of 16-bit fractions of `REACH`, 1 and 1.
    pub fn show(&self, p: &Person, w: &World, o: &mut Vec<f32>) {
        let still = self.asleep && self.layers.iter().all(|l| l.at.iter().all(|d| d.square() < 1e-10));
        o.push(if still { 0.0 } else { self.cage.nodes() as f32 });
        if still { return; }
        let late = ((w.tick - self.last) as f64 * w.rates.h) as f32;
        let bones = (!self.asleep).then(|| Skeleton::of(p, w));
        for (l, s) in self.layers.iter().zip(&self.cage.sheets) {
            let n = s.rest.len();
            let folds = bones.as_ref().and_then(|b| s.drive.as_ref().map(|d| fold_weights(d, &b.turns))).unwrap_or_default();
            let mut off = vec![F3::ZERO; n];
            let mut rest = vec![F3::ZERO; n];
            for i in 0..n {
                rest[i] = draped(s, i, &folds);
                off[i] = match &bones {
                    Some(b) => { let f = Frame::blend(&b.frames, &s.bone[i], &s.weight[i]); f.undo(l.at[i] + l.vel[i] * late - f.point(rest[i])) }
                    None => l.at[i],
                };
            }
            let (mut was, mut now) = (vec![F3::ZERO; n], vec![F3::ZERO; n]);
            for t in &s.tri {
                let [a, b, c] = t.map(|i| i as usize);
                let (u, v) = (rest[b] - rest[a], rest[c] - rest[a]);
                let (x, y) = (u.cross(v), (u + off[b] - off[a]).cross(v + off[c] - off[a]));
                for i in [a, b, c] { was[i] += x; now[i] += y; }
            }
            let mut drawn = vec![(0.0f32, 0.0f32); n];
            for [i, j] in &s.pair {
                let (i, j) = (*i as usize, *j as usize);
                let r = rest[j] - rest[i];
                let (a, b) = (r.len(), (r + off[j] - off[i]).len());
                for k in [i, j] { drawn[k].0 += a; drawn[k].1 += b; }
            }
            for i in 0..n {
                let (a, b) = (was[i].unit(), now[i].unit());
                let c = (2.0 * (1.0 + a.dot(b)).max(0.02)).sqrt();
                let turn = a.cross(b) * (1.0 / c);
                let tight = drawn[i].1 / drawn[i].0.max(1e-6) - 1.0;
                let d = off[i] * (1.0 / REACH);
                o.extend([[d.0[0], d.0[1]], [d.0[2], tight], [turn.0[0], turn.0[1]], [turn.0[2], 0.0]].map(pack));
            }
        }
    }

    /// How it is doing, for the test pictures.
    pub fn tell(&self) -> String {
        if self.asleep { return "asleep".into(); }
        let (mut over, mut fast, mut far) = ((0.0f32, F3::ZERO), 0.0f32, (0.0f32, F3::ZERO));
        for (l, s) in self.layers.iter().zip(&self.cage.sheets) {
            for (e, [i, j]) in s.pair.iter().enumerate() {
                let x = (l.at[*i as usize] - l.at[*j as usize]).len() / s.length[e].max((l.aim[*i as usize] - l.aim[*j as usize]).len()) - 1.0;
                if x > over.0 { over = (x, s.rest[*i as usize]); }
            }
            for i in 0..l.at.len() { let x = (l.at[i] - l.aim[i]).len(); if x > far.0 { far = (x, s.rest[i]); } }
            for v in &l.vel { fast = fast.max(v.len()); }
        }
        format!("stretch {:.0} % at {:.2?}, fastest {fast:.2} m/s, farthest {:.1} cm at {:.2?}", over.0 * 100.0, &over.1.0[..3], far.0 * 100.0, &far.1.0[..3])
    }

    pub fn eat(&self, mut f: impl FnMut(f64)) {
        for l in self.layers.iter() { for v in l.at.iter().chain(&l.vel) { for k in 0..3 { f(v.0[k] as f64); } } }
    }
}

/// Farthest offset a view can say, m.
pub const REACH: f32 = 0.5;

fn pack(v: [f32; 2]) -> f32 {
    let q = v.map(|x| (x.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32);
    f32::from_bits(q[0] | q[1] << 16)
}

pub fn dress(w: &mut World, person: usize, file: &[u8]) -> bool {
    let Some(cage) = Cage::read(file) else { return false };
    let twin = w.people.iter().filter_map(|p| p.soft.as_ref()).find(|s| s.cage.person == cage.person).map(|s| s.cage.clone());
    w.people[person].soft = Some(Box::new(Soft::new(twin.unwrap_or_else(|| Arc::new(cage)))));
    true
}
