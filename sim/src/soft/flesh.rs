//! Skin that gives: flesh that shakes on the bones after a knock, and hands whose skin yields to what they close on. See README.md.
use super::bones::Skeleton;
use super::cage::{along, smooth};
use super::lanes::*;
use super::REACH;
use crate::gun::field::{Field, Metal};
use crate::math::*;
use crate::person::{Person, HAND_L, HAND_R, HEAD};
use crate::world::World;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

/// Base steps from one step of the flesh to the next.
const BEAT: u64 = 4;
/// Change of speed that rouses the head and the arms, m/s2.
const ROUSE: [f32; 3] = [9.0, 20.0, 20.0];
/// Flesh that moves less than this, m, and slower, m/s, for so long, s, is at rest.
const STILL: (f32, f32, f32) = (1.0e-4, 0.02, 0.05);
/// Share of the flesh pressed away by something hard that wells up beside it.
const SWELL: f32 = 0.55;
/// Share of its thickness that flesh gains or loses at most where its skin is pushed together or drawn out, and how far skin shortens before it creases.
const HEAVE: (f32, f32, f32) = (0.36, 0.10, 0.10);
/// Skin is taken to be on a hard thing when it is this near, m.
const FILM: f32 = 2.0e-4;
/// Metal this near a node drags the flesh along, m, and how fast, 1/s.
const CLING: (f32, f32) = (0.008, 1500.0);
/// Base steps between looks at what touches a node.
const LOOK: u64 = 24;

/// The immutable part, read from the file `assets/people/build/give.py` writes.
pub struct Give {
    pub person: String,
    rest: Vec<F3>,
    bone: Vec<[u32; 4]>,
    weight: Vec<[f32; 4]>,
    pull: Vec<f32>,
    loss: Vec<f32>,
    most: Vec<f32>,
    /// Neighbours that pull on each other, 1/s2.
    pair: Vec<([u16; 2], f32)>,
    /// Nodes and pairs of the head, the left and the right arm.
    parts: [Part; 3],
    pub hide: Option<Hide>,
}
#[derive(Clone, Default)]
struct Part { nodes: std::ops::Range<usize>, pairs: std::ops::Range<usize> }

/// Every point of the skin of two hands, the left one first.
pub struct Hide {
    rest: Vec<F3>,
    bone: Vec<[u32; 4]>,
    weight: Vec<[f32; 4]>,
    node: Vec<[u16; 4]>,
    share: Vec<[f32; 4]>,
    tri: Vec<[u16; 3]>,
    /// For every triangle at rest what turns its two edges into the ways along it and across, by four, and its area.
    weave: Vec<([f32; 4], f32)>,
    facing: Vec<F3>,
    area: Vec<f32>,
    /// How thick the flesh is under each, m.
    deep: Vec<f32>,
    left: usize,
    /// Fingers as round rods, fifteen a hand: the bone, both ends at rest and the radius.
    rods: Vec<(usize, F3, F3, f32)>,
    /// The ends of bones that show in a fist: the bone they sit on, the one that bends away, place, how high skin lies over them flat and bent.
    knobs: Vec<Knob>,
    /// The knob that each point may lie on, or 255.
    over: Vec<u8>,
}
struct Knob { on: usize, next: usize, at: F3, flat: f32, bent: f32 }

#[derive(Clone, Copy, Default)]
#[repr(C, align(64))]
struct Dot { off: F3, u: F3, aim: F3, with: F3 }

#[derive(Clone)]
pub struct Flesh {
    pub give: Arc<Give>,
    dots: Arc<Vec<Dot>>,
    /// The body that touches each node, and how firmly, 0 to 1.
    held: Arc<Vec<(u32, f32)>>,
    last: u64,
    /// For the head and the arms: awake or not, how long it has been still, and the speed it was last seen at.
    awake: [bool; 3],
    calm: [f32; 3],
    before: [F3; 3],
}

#[derive(Deserialize)]
struct Head { person: String, flesh: Counts, places: HashMap<String, [usize; 2]> }
#[derive(Deserialize)]
struct Counts { count: usize, head: usize, hide: usize, left: usize }

impl Give {
    pub fn read(b: &[u8]) -> Option<Give> {
        if b.get(..4)? != b"SOFT" { return None; }
        let n = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize;
        let head: Head = serde_json::from_slice(b.get(8..8 + n)?).ok()?;
        let body = &b[8 + n..];
        let raw = |name: &str, wide: usize| { let [at, len] = *head.places.get(name)?; body.get(at..at + wide * len) };
        let words = |name: &str| Some(raw(name, 4)?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>());
        let floats = |name: &str| Some(words(name)?.into_iter().map(f32::from_bits).collect::<Vec<_>>());
        let halves = |name: &str| Some(raw(name, 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
        let points = |name: &str| Some(floats(name)?.chunks_exact(3).map(|c| F3::new(c[0], c[1], c[2])).collect::<Vec<_>>());
        fn fours<T: Copy>(v: Vec<T>) -> Vec<[T; 4]> { v.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect() }
        let bytes = |name: &str| Some(fours(raw(name, 1)?.to_vec()));
        let (rest, pairs, stiff, c) = (points("rest")?, words("pair")?, floats("stiff")?, &head.flesh);
        let side = |i: usize| if i < c.head { 0 } else if rest[i].x() > 0.0 { 1 } else { 2 };
        let mut pair: Vec<([u16; 2], f32)> = pairs.chunks_exact(2).zip(&stiff).map(|(p, k)| ([p[0] as u16, p[1] as u16], *k)).collect();
        if rest.len() != c.count || pair.iter().any(|(p, _)| p.iter().any(|&i| i as usize >= c.count)) { return None; }
        pair.retain(|(p, _)| side(p[0] as usize) == side(p[1] as usize));
        pair.sort_by_key(|(p, _)| (side(p[0] as usize), *p));
        let parts = std::array::from_fn(|s| Part {
            nodes: (0..c.count).position(|i| side(i) == s).unwrap_or(0)..(0..c.count).rposition(|i| side(i) == s).map_or(0, |i| i + 1),
            pairs: pair.iter().position(|p| side(p.0[0] as usize) == s).unwrap_or(0)..pair.iter().rposition(|p| side(p.0[0] as usize) == s).map_or(0, |i| i + 1),
        });
        let hide = if c.hide == 0 { None } else {
            let share = |v: [u8; 4]| v.map(|x| x as f32 / 255.0);
            Some(Hide::new(points("hide.rest")?, bytes("hide.bone")?.into_iter().map(|b| b.map(|x| x as u32)).collect(), bytes("hide.weight")?.into_iter().map(share).collect(),
                fours(halves("hide.node")?), bytes("hide.share")?.into_iter().map(share).collect(), raw("hide.deep", 1)?.iter().map(|d| *d as f32 * 1e-4).collect(), halves("hide.tri")?.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(), c.left))
        };
        Some(Give { person: head.person, rest, bone: fours(words("bone")?), weight: fours(floats("weight")?), pull: floats("pull")?, loss: floats("loss")?, most: floats("most")?, pair, parts, hide })
    }

    /// Nodes a view of it has when hands are shown to the last point, and when not.
    pub fn nodes(&self) -> (usize, usize) { (self.rest.len() + self.hide.as_ref().map_or(0, |h| h.rest.len()), self.rest.len()) }
}

/// First finger bone of a side, 0 left.
const DIGIT: [usize; 2] = [22, 37];

impl Hide {
    fn new(rest: Vec<F3>, bone: Vec<[u32; 4]>, weight: Vec<[f32; 4]>, node: Vec<[u16; 4]>, share: Vec<[f32; 4]>, deep: Vec<f32>, tri: Vec<[u16; 3]>, left: usize) -> Hide {
        let mut h = Hide { over: vec![255; rest.len()], rods: vec![], knobs: vec![], facing: vec![], area: vec![0.0; rest.len()], weave: vec![], deep, rest, bone, weight, node, share, tri, left };
        for t in &h.tri {
            let [a, b, c] = t.map(|i| i as usize);
            let (e, f) = (h.rest[b] - h.rest[a], h.rest[c] - h.rest[a]);
            let (n, s) = (e.cross(f), e.cross(f).len());
            let up = along(n.unit());
            let side = n.unit().cross(up);
            let (p, q, r, t) = (e.dot(up), e.dot(side), f.dot(up), f.dot(side));
            let k = 1.0 / (p * t - q * r).max(1e-12);
            h.weave.push(([t * k, -q * k, -r * k, p * k], s * 0.5));
            for i in [a, b, c] { h.area[i] += s / 6.0; }
        }
        h.facing = h.normals(|i| h.rest[i]);
        h
    }

    /// Learns the shape of the fingers from the skin around their joints, given from knuckle to tip.
    pub fn fit(&mut self, joints: &[[[V3; 4]; 5]; 2]) {
        for side in 0..2 {
            for f in 0..5 { for k in 0..3 {
                let b = DIGIT[side] + 3 * f + k;
                let (a, c) = (F3::from(joints[side][f][k]), F3::from(joints[side][f][k + 1]));
                let (u, long) = ((c - a).unit(), (c - a).len());
                let own: Vec<F3> = (0..self.rest.len()).filter(|&i| self.bone[i][0] as usize == b && self.weight[i][0] > 0.55).map(|i| self.rest[i]).collect();
                let mid = |lo: f32, hi: f32| { let q: Vec<F3> = own.iter().copied().filter(|p| { let s = (*p - a).dot(u) / long; s >= lo && s < hi }).collect(); if q.len() < 6 { None } else { Some(q.iter().fold(F3::ZERO, |s, p| s + *p) * (1.0 / q.len() as f32)) } };
                let (m0, m1) = (mid(0.05, 0.5).unwrap_or(a + u * (0.3 * long)), mid(0.5, 0.95).unwrap_or(a + u * (0.7 * long)));
                let v = (m1 - m0).unit();
                let (from, to) = (m0 - v * (m0 - a).dot(u).min(0.5 * long), m1 + v * (c - m1).dot(u));
                let mut r: Vec<f32> = own.iter().map(|p| away(*p, from, to).len()).collect();
                r.sort_by(f32::total_cmp);
                let r = r.get(r.len() * 2 / 5).copied().unwrap_or(0.008);
                self.rods.push((b, from, if k == 2 { to - v * r } else { to }, r));
            } }
            for f in 1..5 {
                let at = F3::from(joints[side][f][0]);
                let hand = [HAND_L, HAND_R][side];
                // The back of the hand is the side away from which the fingers curl.
                let flat = (0..self.rest.len()).filter(|&i| (i < self.left) == (side == 0)).map(|i| (self.rest[i] - at).len()).fold(1.0, f32::min);
                self.knobs.push(Knob { on: hand, next: DIGIT[side] + 3 * f, at, flat, bent: flat.max(0.0) + [0.0, 0.0042, 0.0045, 0.0038, 0.0032][f] });
            }
        }
        for i in 0..self.rest.len() {
            let own = if i < self.left { 0..4 } else { 4..8 };
            let far = |k: &usize| (self.rest[i] - self.knobs[*k].at).square();
            let k = own.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
            if far(&k) < 0.021 * 0.021 { self.over[i] = k as u8; }
        }
    }

    fn normals(&self, at: impl Fn(usize) -> F3) -> Vec<F3> {
        let mut sum = vec![F3::ZERO; self.rest.len()];
        for t in &self.tri { let [a, b, c] = t.map(|i| i as usize); let o = at(a); let n = (at(b) - o).cross(at(c) - o); for i in [a, b, c] { sum[i] += n; } }
        for n in &mut sum { *n = n.unit(); }
        sum
    }

    /// At every point: how much the skin is pushed together, times cosine and sine of twice the way it is, and how much of its area is left.
    fn strain(&self, at: &[F3]) -> Vec<[f32; 3]> {
        let n = at.len();
        let mut sum = vec![[0.0f32; 4]; n];
        for (t, ([p, q, r, s], area)) in self.tri.iter().zip(&self.weave) {
            let [a, b, c] = t.map(|i| i as usize);
            let (e, f) = (at[b] - at[a], at[c] - at[a]);
            let (u, v) = (e * *p + f * *q, e * *r + f * *s);
            let (uu, vv, uv) = (u.square(), v.square(), u.dot(v));
            let (mid, half) = ((uu + vv) * 0.5, (uu - vv) * 0.5);
            let wide = (half * half + uv * uv).sqrt();
            let short = (1.0 - HEAVE.2 - (mid - wide).max(0.0).sqrt()).max(0.0) / wide.max(1e-6);
            let add = [-half * short * area, -uv * short * area, (uu * vv - uv * uv).max(0.0).sqrt() * area, *area];
            for i in [a, b, c] { for k in 0..4 { sum[i][k] += add[k]; } }
        }
        let mean: Vec<[f32; 3]> = sum.iter().map(|s| { let k = 1.0 / s[3].max(1e-12); [s[0] * k, s[1] * k, if s[3] > 0.0 { s[2] * k } else { 1.0 }] }).collect();
        // Once more over the neighbours, or thin triangles show.
        let mut soft: Vec<([f32; 3], f32)> = mean.iter().map(|m| (*m, 1.0)).collect();
        for t in &self.tri { let [a, b, c] = t.map(|i| i as usize); let s: [f32; 3] = std::array::from_fn(|k| mean[a][k] + mean[b][k] + mean[c][k]); for i in [a, b, c] { for k in 0..3 { soft[i].0[k] += s[k]; } soft[i].1 += 3.0; } }
        soft.into_iter().map(|(s, k)| s.map(|x| x / k)).collect()
    }

    /// Where every point is, in the room: what its bones and shaking flesh make of it, then the bones under it, then the hard things it is
    /// pressed on, then the flesh those pushed aside. Also where the bones alone would have it, and its creases.
    fn lay(&self, bones: &[Frame], soft: &[F3], metal: &[(u32, Metal)], nodes: usize) -> (Vec<F3>, Vec<F3>, Vec<[f32; 3]>) {
        let n = self.rest.len();
        let (mut base, mut at, mut out, mut deep) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), vec![0.0f32; n]);
        let knobs: Vec<(F3, f32, f32)> = self.knobs.iter().map(|k| {
            let bend = (bones[k.on].m[0].dot(bones[k.next].m[0]) + bones[k.on].m[1].dot(bones[k.next].m[1]) + bones[k.on].m[2].dot(bones[k.next].m[2]) - 1.0) * 0.5;
            let w = smooth(bend.clamp(-1.0, 1.0).acos(), 0.25, 1.1);
            (bones[k.on].point(k.at), k.flat + (k.bent - k.flat) * w, w)
        }).collect();
        for i in 0..n {
            let f = Frame::blend(bones, &self.bone[i], &self.weight[i]);
            let p = f.point(self.rest[i]);
            base.push(p);
            out.push(f.turn(self.facing[i]).unit());
            let mut x = p;
            if !soft.is_empty() { for k in 0..4 { let w = self.share[i][k]; if w > 0.0 { x += soft[self.node[i][k] as usize] * w; } } }
            if self.over[i] < 255 {
                let (o, r, w) = knobs[self.over[i] as usize];
                let d = x - o;
                let l = d.len();
                // Skin slides over the end of a bone as over a ball, and lies close to it for a little way around.
                if w > 0.0 { let s = (r - l) / 0.0025; let push = if s > 6.0 { s } else { s.exp().ln_1p() } * 0.0025; x += d * (push * w / l.max(1e-4)); }
            }
            at.push(x);
        }
        // Flesh keeps its volume: where its skin has less room it rises.
        let creases = self.strain(&at);
        for i in 0..n { at[i] += out[i] * (self.deep[i] * (0.7 * (1.0 / creases[i][2].max(0.2) - 1.0)).clamp(-HEAVE.1, HEAVE.0)); }
        // Rods of the right hand under the skin of the left.
        let rods: Vec<(F3, F3, f32)> = self.rods[self.rods.len() / 2..].iter().map(|(b, p, q, r)| (bones[*b].point(*p), bones[*b].point(*q), *r)).collect();
        let (lo, hi) = rods.iter().fold((F3::new(9e9, 9e9, 9e9), F3::new(-9e9, -9e9, -9e9)), |(lo, hi), (p, q, _)| (lo.min(*p).min(*q), hi.max(*p).max(*q)));
        let reach = F3::new(0.015, 0.015, 0.015);
        let near = |x: F3| { let (a, b) = ((x - lo + reach).array(), (hi + reach - x).array()); (0..3).all(|k| a[k] > 0.0 && b[k] > 0.0) };
        let press = |i: usize, x: &mut F3| -> f32 {
            let mut done = 0.0;
            if i < self.left && near(*x) {
                for (p, q, r) in &rods {
                    let d = away(*x, *p, *q);
                    let l = d.len();
                    if l < *r { let way = (d * (1.0 / l.max(1e-4)) - out[i] * 0.8).unit(); let far = (r - l).min(0.006); *x += way * far; done += far; }
                }
            }
            for (_, m) in metal { if let Some((d, way)) = m.gap(*x) { if d < FILM { *x += way * (FILM - d); done += FILM - d; } } }
            done
        };
        // What is pressed away gathers at the nodes around it and wells up from there.
        let mut heap = vec![(0.0f32, 0.0f32); nodes];
        for i in 0..n {
            deep[i] = press(i, &mut at[i]);
            for k in 0..4 { let w = self.share[i][k] * self.area[i]; if w > 0.0 { let h = &mut heap[self.node[i][k] as usize]; h.0 += w * deep[i]; h.1 += w; } }
        }
        for i in 0..n {
            let rise: f32 = (0..4).map(|k| { let (v, a) = heap[self.node[i][k] as usize]; self.share[i][k] * v / a.max(1e-7) }).sum();
            if rise < 2e-5 { continue; }
            at[i] += out[i] * ((rise * SWELL).min(0.004) * (1.0 - (deep[i] / 0.001).min(1.0)));
            if deep[i] < 0.001 { press(i, &mut at[i]); }
        }
        (base, at, creases)
    }
}

/// From the nearest point of the line between two ends to `x`.
#[inline(always)]
fn away(x: F3, a: F3, b: F3) -> F3 { let (d, r) = (b - a, x - a); r - d * (r.dot(d) / d.square().max(1e-12)).clamp(0.0, 1.0) }

/// What the hands of a person may be on: every gun and loose magazine near them, with its body.
fn held<'a>(p: &Person, w: &World, fields: &'a [Option<Arc<Field>>]) -> Vec<(u32, Metal<'a>)> {
    let hands = [HAND_L, HAND_R].map(|h| w.kin[p.seg[h] as usize].x);
    let near = |b: u32| hands.iter().any(|h| (w.kin[b as usize].x - *h).length() < 0.3);
    let field = |kind: usize| fields.get(kind).and_then(|f| f.as_deref());
    let guns = w.guns.iter().filter(|g| near(g.body)).filter_map(|g| Some((g.body, g.metal(w, field(g.mech.kind())?))));
    let mags = w.mags.iter().filter(|m| w.bodies[m.body as usize].alive && near(m.body)).filter_map(|m| {
        let f = field(m.mag.kind())?;
        let k = f.solids.iter().position(|s| s.part == Some(gunmech::Part::Magazine))?;
        Some((m.body, Metal { field: f, at: vec![(k, Frame::new(w.kin[m.body as usize].q, w.origin(m.body)))] }))
    });
    guns.chain(mags).collect()
}

impl Flesh {
    pub fn new(give: Arc<Give>) -> Flesh { Flesh { dots: Arc::new(vec![Dot::default(); give.rest.len()]), held: Arc::new(vec![(0, 0.0); give.rest.len()]), give, last: 0, awake: [false; 3], calm: [0.0; 3], before: [F3::ZERO; 3] } }

    pub fn asleep(&self) -> bool { self.awake == [false; 3] }

    pub fn advance(&mut self, p: &Person, w: &World) {
        if w.tick % BEAT != 0 { return; }
        let dt = (BEAT as f64 * w.rates.h) as f32;
        let mut fresh = [false; 3];
        for (k, s) in [HEAD, HAND_L, HAND_R].into_iter().enumerate() {
            let v = F3::from(w.kin[p.seg[s] as usize].v);
            let jolt = (v - self.before[k]).square();
            self.before[k] = v;
            if jolt > (ROUSE[k] * dt).powi(2) { fresh[k] = !self.awake[k]; self.awake[k] = true; self.calm[k] = 0.0; } else { self.calm[k] += dt; }
        }
        if self.asleep() { return; }
        self.last = w.tick;
        let bones = Skeleton::of(p, w, self.give.hide.is_some());
        let g = self.give.clone();
        if fresh != [false; 3] || w.tick % LOOK == 0 { self.feel(p, w, &bones); }
        let dots = Arc::make_mut(&mut self.dots);
        let sweep = |b: u32, at: F3| { let k = &w.kin[b as usize]; F3::from(k.v) + F3::from(k.w).cross(at - F3::from(k.x)) };
        for k in 0..3 {
            if !self.awake[k] { continue; }
            let part = &g.parts[k];
            for (p, stiff) in &g.pair[part.pairs.clone()] {
                let (i, j) = (p[0] as usize, p[1] as usize);
                let (a, b) = (dots[i], dots[j]);
                let d = ((b.off - a.off) * *stiff + (b.u - a.u) * (0.12 * stiff.sqrt())) * dt;
                dots[i].u += d;
                dots[j].u -= d;
            }
            let mut most = (0.0f32, 0.0f32);
            for i in part.nodes.clone() {
                let d = &mut dots[i];
                let aim = Frame::blend(&bones.frames, &g.bone[i], &g.weight[i]).point(g.rest[i]);
                let with = if fresh[k] { F3::from(w.kin[p.seg[[HEAD, HAND_L, HAND_R][k]] as usize].v) } else { (aim - d.aim) * (1.0 / dt) };
                if !fresh[k] && d.with.square() > 0.0 { d.u -= with - d.with; }
                (d.aim, d.with) = (aim, if fresh[k] { F3::ZERO } else { with });
                let (body, firm) = self.held[i];
                if firm > 0.0 && !fresh[k] { d.u += (sweep(body, aim) - with - d.u) * (firm * CLING.1 * dt); }
                // The farther it is out, the harder it is held.
                let pull = g.pull[i] * (1.0 + 2.0 * d.off.square() / (g.most[i] * g.most[i]));
                d.u = (d.u - d.off * (pull * dt)) * (1.0 / (1.0 + g.loss[i] * dt + pull * dt * dt));
                d.off += d.u * dt;
                most = (most.0.max(d.off.square()), most.1.max(d.u.square()));
            }
            if self.calm[k] > STILL.2 && most.0 < STILL.0 * STILL.0 && most.1 < STILL.1 * STILL.1 {
                self.awake[k] = false;
                for d in &mut dots[part.nodes.clone()] { *d = Dot::default(); }
            }
        }
    }

    /// Finds which nodes of the hands are against something held.
    fn feel(&mut self, p: &Person, w: &World, bones: &Skeleton) {
        let metal = held(p, w, &w.fields);
        let on = Arc::make_mut(&mut self.held);
        let arms = self.give.parts[1].nodes.start..self.give.rest.len();
        for i in arms {
            let bone = self.give.bone[i][0] as usize;
            on[i] = (0, 0.0);
            if metal.is_empty() || !(bone == HAND_L || bone == HAND_R || bone >= DIGIT[0] && bone < DIGIT[0] + 30) { continue; }
            let x = Frame::blend(&bones.frames, &self.give.bone[i], &self.give.weight[i]).point(self.give.rest[i]);
            for (body, m) in &metal { if let Some((d, _)) = m.gap(x) { let firm = ((CLING.0 - d) / CLING.0).clamp(0.0, 1.0); if firm > on[i].1 { on[i] = (*body, firm); } } }
        }
    }

    /// Whether the view needs every point of the hands: for someone who has ever held a gun, whose hands are seen from near.
    fn close(&self, p: &Person) -> bool { self.give.hide.is_some() && p.shooter.is_some() }

    /// Four words a node, as for cloth. Returns how many nodes it wrote.
    pub fn show(&self, p: &Person, w: &World, o: &mut Vec<f32>) -> usize {
        let close = self.close(p);
        let (all, few) = self.give.nodes();
        if !close && self.asleep() { return 0; }
        let bones = Skeleton::of(p, w, self.give.hide.is_some());
        let late = ((w.tick - self.last) as f64 * w.rates.h) as f32;
        let soft: Vec<F3> = if self.asleep() { vec![] } else { self.dots.iter().map(|d| d.off + d.u * late).collect() };
        for i in 0..few {
            let d = if soft.is_empty() { F3::ZERO } else { Frame::blend(&bones.frames, &self.give.bone[i], &self.give.weight[i]).undo(soft[i]) };
            o.extend((d * (1.0 / REACH)).packed(0.0, F3::ZERO, 0.0));
        }
        if !close { return few; }
        let h = self.give.hide.as_ref().unwrap();
        let (off, now, crease) = self.hands(p, w, &bones, &soft);
        for i in 0..h.rest.len() {
            let (a, b) = (h.facing[i], now[i]);
            let turn = a.cross(b) * (1.0 / (2.0 * (1.0 + a.dot(b)).max(0.02)).sqrt());
            o.extend((off[i] * (1.0 / REACH)).packed(crease[i][0], turn, crease[i][1]));
        }
        all
    }

    /// Offset in rest space, normal there and creases for every point of the hands.
    fn hands(&self, p: &Person, w: &World, bones: &Skeleton, soft: &[F3]) -> (Vec<F3>, Vec<F3>, Vec<[f32; 3]>) {
        let h = self.give.hide.as_ref().unwrap();
        let (base, at, creases) = h.lay(&bones.frames, soft, &held(p, w, &w.fields), self.give.rest.len());
        let off: Vec<F3> = (0..h.rest.len()).map(|i| { let d = at[i] - base[i]; if d.square() < 1e-12 { F3::ZERO } else { Frame::blend(&bones.frames, &h.bone[i], &h.weight[i]).undo(d) } }).collect();
        let now = h.normals(|i| h.rest[i] + off[i]);
        (off, now, creases)
    }

    /// How far flesh is from its bones at most, m: face, left arm, right arm. For tests.
    pub fn stir(&self) -> [f32; 3] { [0, 1, 2].map(|k| self.dots[self.give.parts[k].nodes.clone()].iter().map(|d| d.off.square()).fold(0.0, f32::max).sqrt()) }

    pub fn eat(&self, mut f: impl FnMut(f64)) { if !self.asleep() { for d in self.dots.iter() { for v in [d.off, d.u] { for k in 0..3 { f(v.array()[k] as f64); } } } } }
}
