//! Every point of the skin of two hands, laid for a view: over the bones, round what is held, risen beside it and creased. See README.md.
//! It is worked out four points at a time, so points are kept in an order of their own: neighbours that hang on the same bones together.
use super::cage::{along, smooth};
use super::lanes::*;
use crate::gun::field::{Field, Metal, Solid};
use crate::math::V3;
use crate::person::{HAND_L, HAND_R};

/// Share of the flesh pressed away by something hard that wells up beside it, and how far at most, m.
const SWELL: (f32, f32) = (0.55, 0.004);
/// Share of its thickness that flesh gains or loses at most where its skin is pushed together or drawn out, and how far skin shortens before it creases.
const HEAVE: (f32, f32, f32) = (0.36, 0.10, 0.10);
/// Skin is taken to be on a hard thing when it is this near, m.
const FILM: f32 = 2.0e-4;
/// First finger bone of a side, 0 left.
pub const DIGIT: [usize; 2] = [22, 37];
/// Fours of points in one patch at most, looked at together to see what is near.
const PATCH: usize = 4;

/// As it is in the file: the left hand first.
pub struct Raw {
    pub rest: Vec<F3>,
    pub bone: Vec<[u8; 4]>,
    pub weight: Vec<[f32; 4]>,
    /// Nodes of the flesh that each point goes with.
    pub node: Vec<[u16; 4]>,
    pub share: Vec<[f32; 4]>,
    /// How thick the flesh is under each, m.
    pub deep: Vec<f32>,
    pub tri: Vec<[u16; 3]>,
    pub left: usize,
}

struct Quad {
    rest: Flock,
    facing: Flock,
    deep: Four,
    /// Its part of `Hide::pull`.
    bones: (u32, u32),
    /// The knob that each point may lie on, or 255.
    over: [u8; 4],
}
struct Patch { quads: (u32, u32), left: bool, nodes: Vec<u16> }
/// Four triangles: their corners, what turns two edges of each into the ways along it and across, and the area at rest.
struct Weave { corner: [[u16; 4]; 3], turn: [Four; 4], area: Four }
/// The end of a bone that shows in a fist: the bone it sits on, the one that bends away, place, how high skin lies over it flat and bent.
struct Knob { on: usize, next: usize, at: F3, flat: f32, bent: f32 }

pub struct Hide {
    count: usize,
    /// For every place in here the point of the file, or `NONE` for a place left empty.
    order: Vec<u16>,
    quads: Vec<Quad>,
    pull: Vec<(u32, Four)>,
    patches: Vec<Patch>,
    node: Vec<[u16; 4]>,
    share: Vec<[f32; 4]>,
    area: Vec<f32>,
    /// One over the area around each point, and one over the count of those it is smoothed with.
    thin: Vec<(f32, f32)>,
    /// Area of skin that goes with every node of the flesh.
    bed: Vec<f32>,
    weave: Vec<Weave>,
    tri: Vec<[u16; 3]>,
    /// The fingers of the right hand as round rods: the bone, both ends at rest and the radius.
    rods: Vec<(usize, F3, F3, f32)>,
    knobs: Vec<Knob>,
}
const NONE: u16 = u16::MAX;

/// A solid part of something held, where it is now.
struct Hard<'a> { field: &'a Field, solid: &'a Solid, frame: Frame, thing: usize }

impl Raw {
    /// The rod that a finger bone fills, seen from the skin around it.
    fn rod(&self, b: usize, a: F3, c: F3, last: bool) -> (usize, F3, F3, f32) {
        let (u, long) = ((c - a).unit(), (c - a).len());
        let own: Vec<F3> = (0..self.rest.len()).filter(|&i| self.bone[i][0] as usize == b && self.weight[i][0] > 0.55).map(|i| self.rest[i]).collect();
        let mid = |lo: f32, hi: f32| { let q: Vec<F3> = own.iter().copied().filter(|p| { let s = (*p - a).dot(u) / long; s >= lo && s < hi }).collect(); if q.len() < 6 { None } else { Some(q.iter().fold(F3::ZERO, |s, p| s + *p) * (1.0 / q.len() as f32)) } };
        let (m0, m1) = (mid(0.05, 0.5).unwrap_or(a + u * (0.3 * long)), mid(0.5, 0.95).unwrap_or(a + u * (0.7 * long)));
        let v = (m1 - m0).unit();
        let (from, to) = (m0 - v * (m0 - a).dot(u).min(0.5 * long), m1 + v * (c - m1).dot(u));
        let mut r: Vec<f32> = own.iter().map(|p| away(*p, from, to).len()).collect();
        r.sort_by(f32::total_cmp);
        let r = r.get(r.len() * 2 / 5).copied().unwrap_or(0.008);
        (b, from, if last { to - v * r } else { to }, r)
    }

    /// Points in an order where neighbours are together, in patches, each a whole number of fours.
    fn sorted(&self) -> Vec<Vec<u16>> {
        fn split(rest: &[F3], mut of: Vec<u16>, out: &mut Vec<Vec<u16>>) {
            if of.len() <= 4 * PATCH { return if !of.is_empty() { out.push(of) }; }
            let (lo, hi) = of.iter().fold((F3::new(9e9, 9e9, 9e9), F3::new(-9e9, -9e9, -9e9)), |(lo, hi), &i| (lo.min(rest[i as usize]), hi.max(rest[i as usize])));
            let wide = (hi - lo).array();
            let k = (0..3).max_by(|&a, &b| wide[a].total_cmp(&wide[b])).unwrap();
            of.sort_by(|&a, &b| rest[a as usize].array()[k].total_cmp(&rest[b as usize].array()[k]).then(a.cmp(&b)));
            let far = of.split_off(of.len().div_ceil(8 * PATCH) * 4 * PATCH);
            split(rest, of, out);
            split(rest, far, out);
        }
        let mut of = std::collections::BTreeMap::<(bool, u8), Vec<u16>>::new();
        for i in 0..self.rest.len() { of.entry((i >= self.left, self.bone[i][0])).or_default().push(i as u16); }
        let mut out = vec![];
        for v in of.into_values() { split(&self.rest, v, &mut out); }
        out
    }
}

impl Hide {
    /// `joints` of the fingers of both hands from knuckle to tip; `nodes` of the flesh.
    pub fn new(raw: Raw, joints: &[[[V3; 4]; 5]; 2], nodes: usize) -> Hide {
        let count = raw.rest.len();
        let rods = (0..15).map(|k| { let j = joints[1][k / 3]; raw.rod(DIGIT[1] + k, j[k % 3].into(), j[k % 3 + 1].into(), k % 3 == 2) }).collect();
        let knobs: Vec<Knob> = (0..8).map(|k| {
            let (side, f) = (k / 4, k % 4 + 1);
            let at = F3::from(joints[side][f][0]);
            // The back of the hand is the side away from which the fingers curl.
            let flat = (0..count).filter(|&i| (i < raw.left) == (side == 0)).map(|i| (raw.rest[i] - at).len()).fold(1.0, f32::min);
            Knob { on: [HAND_L, HAND_R][side], next: DIGIT[side] + 3 * f, at, flat, bent: flat + [0.0, 0.0042, 0.0045, 0.0038, 0.0032][f] }
        }).collect();
        let over = |i: usize| {
            let far = |k: &usize| (raw.rest[i] - knobs[*k].at).square();
            let k = (if i < raw.left { 0..4 } else { 4..8 }).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
            if far(&k) < 0.021 * 0.021 { k as u8 } else { 255 }
        };
        let (mut facing, mut area, mut near) = (vec![F3::ZERO; count], vec![0.0f32; count], vec![1.0f32; count]);
        for t in &raw.tri {
            let [a, b, c] = t.map(|i| raw.rest[i as usize]);
            let n = (b - a).cross(c - a);
            for i in t.map(|i| i as usize) { facing[i] += n; area[i] += n.len() / 6.0; near[i] += 3.0; }
        }

        let (mut order, mut patches, mut quads, mut pull) = (vec![], vec![], vec![], vec![]);
        for p in raw.sorted() {
            let from = quads.len() as u32;
            let mut own: Vec<u16> = p.iter().flat_map(|&i| (0..4).filter(move |_| true).map(move |k| (i, k))).filter(|&(i, k)| raw.share[i as usize][k] > 0.0).map(|(i, k)| raw.node[i as usize][k]).collect();
            own.sort_unstable();
            own.dedup();
            for four in p.chunks(4) {
                // An empty place repeats the last point, and nothing asks for it.
                let at: [usize; 4] = std::array::from_fn(|l| *four.get(l).unwrap_or(four.last().unwrap()) as usize);
                let start = pull.len() as u32;
                for l in 0..4 { for k in 0..4 {
                    let b = raw.bone[at[l]][k] as u32;
                    if raw.weight[at[l]][k] == 0.0 || pull[start as usize..].iter().any(|(x, _)| *x == b) { continue; }
                    pull.push((b, Four::of(at.map(|i| (0..4).filter(|&k| raw.bone[i][k] as u32 == b).map(|k| raw.weight[i][k]).sum()))));
                } }
                quads.push(Quad { rest: Flock::of(at.map(|i| raw.rest[i])), facing: Flock::of(at.map(|i| facing[i].unit())), deep: Four::of(at.map(|i| raw.deep[i])), bones: (start, pull.len() as u32), over: at.map(over) });
                order.extend((0..4).map(|l| four.get(l).copied().unwrap_or(NONE)));
            }
            patches.push(Patch { quads: (from, quads.len() as u32), left: (p[0] as usize) < raw.left, nodes: own });
        }
        let mut place = vec![0u16; count];
        for (at, &i) in order.iter().enumerate() { if i != NONE { place[i as usize] = at as u16; } }
        fn moved<T: Copy>(order: &[u16], v: &[T], none: T) -> Vec<T> { order.iter().map(|&i| if i == NONE { none } else { v[i as usize] }).collect() }

        let mut bed = vec![0.0; nodes];
        for i in 0..count { for k in 0..4 { bed[raw.node[i][k] as usize] += raw.share[i][k] * area[i]; } }
        let mut tri: Vec<[u16; 3]> = raw.tri.iter().map(|t| t.map(|i| place[i as usize])).collect();
        tri.sort_by_key(|t| *t.iter().min().unwrap());
        let rest: Vec<F3> = moved(&order, &raw.rest, F3::ZERO);
        let weave = tri.chunks(4).map(|four| {
            // Flat ones without an area fill up the last four.
            let t: [[u16; 3]; 4] = std::array::from_fn(|l| four.get(l).copied().unwrap_or([0; 3]));
            let each = t.map(|t| {
                let [a, b, c] = t.map(|i| rest[i as usize]);
                let (e, f) = (b - a, c - a);
                let n = e.cross(f);
                let up = along(n.unit());
                let side = n.unit().cross(up);
                let (p, q, r, t) = (e.dot(up), e.dot(side), f.dot(up), f.dot(side));
                let k = 1.0 / (p * t - q * r).max(1e-12);
                ([t * k, -q * k, -r * k, p * k], n.len() * 0.5)
            });
            Weave { corner: std::array::from_fn(|c| t.map(|t| t[c])), turn: std::array::from_fn(|k| Four::of(each.map(|e| e.0[k]))), area: Four::of(each.map(|e| e.1)) }
        }).collect();
        // Three times the area that `area` gives each point, since a triangle counts in full for all of its corners.
        let thin = area.iter().zip(&near).map(|(a, n)| (if *a > 0.0 { 1.0 / (3.0 * a) } else { 0.0 }, 1.0 / n)).collect::<Vec<_>>();
        Hide { count, thin: moved(&order, &thin, (0.0, 1.0)), node: moved(&order, &raw.node, [0; 4]), share: moved(&order, &raw.share, [0.0; 4]), area: moved(&order, &area, 0.0), order, quads, pull, patches, bed, weave, tri, rods, knobs }
    }

    pub fn len(&self) -> usize { self.count }

    /// At every point: how much the skin is pushed together, times cosine and sine of twice the way it is, and how much of its area is left.
    fn strain(&self, at: &[F3]) -> Vec<F3> {
        let mut sum = vec![F3::ZERO; at.len()];
        let one = Four::all(1.0);
        for w in &self.weave {
            let [a, b, c] = w.corner.map(|c| Flock::of(c.map(|i| at[i as usize])));
            let (e, f, [p, q, r, s]) = (b - a, c - a, w.turn);
            let (u, v) = (e * p + f * q, e * r + f * s);
            let (uu, vv, uv) = (u.square(), v.square(), u.dot(v));
            let (mid, half) = ((uu + vv) * 0.5, (uu - vv) * 0.5);
            let wide = (half * half + uv * uv).root();
            let short = (one * (1.0 - HEAVE.2) - (mid - wide).max(Four::ZERO).root()).max(Four::ZERO) / wide.max(one * 1e-6) * w.area;
            let add = Flock { x: Four::ZERO - half * short, y: Four::ZERO - uv * short, z: (uu * vv - uv * uv).max(Four::ZERO).root() * w.area }.each();
            for c in w.corner { for l in 0..4 { sum[c[l] as usize] += add[l]; } }
        }
        for (s, t) in sum.iter_mut().zip(&self.thin) { *s = if t.0 > 0.0 { *s * t.0 } else { F3::new(0.0, 0.0, 1.0) }; }
        // Once more over the neighbours, or thin triangles show.
        let mut soft = sum.clone();
        for t in &self.tri { let [a, b, c] = t.map(|i| i as usize); let s = sum[a] + sum[b] + sum[c]; soft[a] += s; soft[b] += s; soft[c] += s; }
        for (s, t) in soft.iter_mut().zip(&self.thin) { *s = *s * t.1; }
        soft
    }

    /// Which hard things a patch may touch, or come to touch when it rises.
    fn near<'a>(&self, own: &[F3], hard: &'a [Hard]) -> Vec<&'a Hard<'a>> {
        if hard.is_empty() { return vec![]; }
        let (lo, hi) = own.iter().fold((own[0], own[0]), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let (mid, far) = ((lo + hi) * 0.5, (hi - lo).len() * 0.5 + FILM + SWELL.1);
        hard.iter().filter(|h| h.field.near(h.solid, h.frame.back(mid - h.frame.o), far)).collect()
    }

    /// Four words for every point in the file's order, to follow those in `o`: what its bones and shaking flesh make of it, then the bones under it,
    /// then the hard things it is pressed on, then the flesh those pushed aside, all as an offset at rest; the way it faces then; and its creases.
    pub fn lay(&self, bones: &[Frame], soft: &[F3], metal: &[(u32, Metal)], reach: f32, o: &mut Vec<f32>) {
        let n = self.order.len();
        let (mut base, mut turns, mut out) = (Vec::with_capacity(self.quads.len()), Vec::with_capacity(self.quads.len()), Vec::with_capacity(n));
        let mut at: Vec<F3> = Vec::with_capacity(n);
        let wide: Vec<[Flock; 4]> = bones.iter().map(|b| [b.m[0], b.m[1], b.m[2], b.o].map(Flock::all)).collect();
        let knobs: Vec<(F3, f32, f32)> = self.knobs.iter().map(|k| {
            let bend = (bones[k.on].m[0].dot(bones[k.next].m[0]) + bones[k.on].m[1].dot(bones[k.next].m[1]) + bones[k.on].m[2].dot(bones[k.next].m[2]) - 1.0) * 0.5;
            let w = smooth(bend.clamp(-1.0, 1.0).acos(), 0.25, 1.1);
            (bones[k.on].point(k.at), k.flat + (k.bent - k.flat) * w, w)
        }).collect();
        for (g, q) in self.quads.iter().enumerate() {
            let mut m = [Flock::default(); 4];
            for (b, w) in &self.pull[q.bones.0 as usize..q.bones.1 as usize] { let b = &wide[*b as usize]; for k in 0..4 { m[k] = m[k] + b[k] * *w; } }
            let turn = |v: &Flock| m[0] * v.x + m[1] * v.y + m[2] * v.z;
            let (p, f) = (turn(&q.rest) + m[3], turn(&q.facing));
            let f = f * (Four::all(1.0) / f.square().max(Four::all(1e-24)).root());
            let mut x = p.each();
            if !soft.is_empty() { for l in 0..4 { let i = 4 * g + l; for k in 0..4 { x[l] += soft[self.node[i][k] as usize] * self.share[i][k]; } } }
            if q.over != [255; 4] { for l in 0..4 {
                let Some((o, r, w)) = knobs.get(q.over[l] as usize) else { continue };
                if *w == 0.0 { continue; }
                let d = x[l] - *o;
                let long = d.len();
                // Skin slides over the end of a bone as over a ball, and lies close to it for a little way around.
                let s = (r - long) / 0.0025;
                if s > -9.0 { x[l] += d * (if s > 6.0 { s } else { s.exp().ln_1p() } * 0.0025 * w / long.max(1e-4)); }
            } }
            at.extend(x);
            out.extend(f.each());
            base.push(p);
            turns.push([m[0], m[1], m[2]]);
        }
        // Flesh keeps its volume: where its skin has less room it rises.
        let creases = self.strain(&at);
        for (g, q) in self.quads.iter().enumerate() {
            let left = Flock::of(std::array::from_fn(|l| creases[4 * g + l])).z.max(Four::all(0.2));
            let up = (q.deep * ((Four::all(1.0) / left - Four::all(1.0)) * 0.7).max(Four::all(-HEAVE.1)).min(Four::all(HEAVE.0))).array();
            for l in 0..4 { at[4 * g + l] += out[4 * g + l] * up[l]; }
        }
        self.press(bones, metal, &out, &mut at);

        let mut place = Vec::with_capacity(n);
        for (g, (q, [a, b, c])) in self.quads.iter().zip(&turns).enumerate() {
            let d = Flock::of(std::array::from_fn(|l| at[4 * g + l])) - base[g];
            let (x, y, z) = (b.cross(*c), c.cross(*a), a.cross(*b));
            let k = Four::all(1.0) / a.dot(x).max(Four::all(0.05));
            // A blend of bones cannot be undone to the last digit.
            let some = Four::all(1e-12).less(d.square());
            place.extend((q.rest + Flock { x: some.keep(x.dot(d) * k), y: some.keep(y.dot(d) * k), z: some.keep(z.dot(d) * k) }).each());
        }
        let mut now = vec![F3::ZERO; n];
        for w in &self.weave {
            let [a, b, c] = w.corner.map(|c| Flock::of(c.map(|i| place[i as usize])));
            let f = (b - a).cross(c - a).each();
            for c in w.corner { for l in 0..4 { now[c[l] as usize] += f[l]; } }
        }
        let start = o.len();
        o.resize(start + 4 * self.count, 0.0);
        let o = &mut o[start..];
        for (g, q) in self.quads.iter().enumerate() {
            let n = Flock::of(std::array::from_fn(|l| now[4 * g + l]));
            let n = n * (Four::all(1.0) / n.square().max(Four::all(1e-24)).root());
            let turn = (q.facing.cross(n) * (Four::all(1.0) / ((Four::all(1.0) + q.facing.dot(n)).max(Four::all(0.02)) * 2.0).root())).each();
            let off = ((Flock::of(std::array::from_fn(|l| place[4 * g + l])) - q.rest) * Four::all(1.0 / reach)).each();
            for l in 0..4 {
                let i = self.order[4 * g + l];
                if i == NONE { continue; }
                let c = creases[4 * g + l].array();
                o[4 * i as usize..][..4].copy_from_slice(&off[l].packed(c[0], turn[l], c[1]));
            }
        }
    }

    /// Moves skin out of what it is in, and lets the flesh well up beside.
    fn press(&self, bones: &[Frame], metal: &[(u32, Metal)], out: &[F3], at: &mut [F3]) {
        let hard: Vec<Hard> = metal.iter().enumerate().flat_map(|(thing, (_, m))| m.at.iter().map(move |(k, frame)| Hard { field: m.field, solid: &m.field.solids[*k], frame: *frame, thing })).collect();
        // Rods of the right hand under the skin of the left.
        let rods: Vec<(F3, F3, f32)> = self.rods.iter().map(|(b, p, q, r)| (bones[*b].point(*p), bones[*b].point(*q), *r)).collect();
        let push = |i: usize, x: &mut F3, rods: &[&(F3, F3, f32)], hard: &[&Hard]| -> f32 {
            let mut done = 0.0;
            for (p, q, r) in rods {
                let d = away(*x, *p, *q);
                let l = d.len();
                if l < *r { let way = (d * (1.0 / l.max(1e-4)) - out[i] * 0.8).unit(); let far = (r - l).min(0.006); *x += way * far; done += far; }
            }
            for own in hard.chunk_by(|a, b| a.thing == b.thing) {
                let deepest = own.iter().filter_map(|h| { let (d, n) = h.field.gap(h.solid, h.frame.back(*x - h.frame.o), FILM)?; Some((d, h, n)) }).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((d, h, n)) = deepest { *x += h.frame.turn(n) * (FILM - d); done += FILM - d; }
            }
            done
        };
        let range = |p: &Patch| 4 * p.quads.0 as usize..4 * p.quads.1 as usize;
        let mut deep = vec![0.0f32; at.len()];
        // What is pressed away gathers at the nodes around it and wells up from there.
        let mut heap = vec![0.0f32; self.bed.len()];
        let near: Vec<(Vec<&(F3, F3, f32)>, Vec<&Hard>)> = self.patches.iter().map(|p| {
            let own = &at[range(p)];
            let rods: Vec<_> = if p.left { let (lo, hi) = own.iter().fold((own[0], own[0]), |(lo, hi), x| (lo.min(*x), hi.max(*x))); let (mid, far) = ((lo + hi) * 0.5, (hi - lo).len() * 0.5 + SWELL.1); rods.iter().filter(|(a, b, r)| away(mid, *a, *b).square() < (far + r) * (far + r)).collect() } else { vec![] };
            (rods, self.near(own, &hard))
        }).collect();
        for (p, (rods, hard)) in self.patches.iter().zip(&near) {
            if rods.is_empty() && hard.is_empty() { continue; }
            for i in range(p) {
                deep[i] = push(i, &mut at[i], rods, hard);
                if deep[i] > 0.0 { for k in 0..4 { heap[self.node[i][k] as usize] += self.share[i][k] * self.area[i] * deep[i]; } }
            }
        }
        for (h, b) in heap.iter_mut().zip(&self.bed) { *h /= b.max(1e-7); }
        for (p, (rods, hard)) in self.patches.iter().zip(&near) {
            if p.nodes.iter().all(|&k| heap[k as usize] < 2e-5) { continue; }
            for i in range(p) {
                let rise: f32 = (0..4).map(|k| self.share[i][k] * heap[self.node[i][k] as usize]).sum();
                if rise < 2e-5 { continue; }
                at[i] += out[i] * ((rise * SWELL.0).min(SWELL.1) * (1.0 - (deep[i] / 0.001).min(1.0)));
                if deep[i] < 0.001 { push(i, &mut at[i], rods, hard); }
            }
        }
    }
}

/// From the nearest point of the line between two ends to `x`.
#[inline(always)]
fn away(x: F3, a: F3, b: F3) -> F3 { let (d, r) = (b - a, x - a); r - d * (r.dot(d) / d.square().max(1e-12)).clamp(0.0, 1.0) }
