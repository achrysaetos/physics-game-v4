//! Skin that gives: flesh that shakes on the bones after a knock, and hands whose skin yields to what they close on. See README.md.
use super::bones::{Joints, Skeleton};
use super::hide::{Hide, Raw, DIGIT};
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

#[derive(Clone, Copy, Default)]
#[repr(C, align(64))]
struct Dot { off: F3, u: F3, aim: F3, with: F3 }

#[derive(Clone)]
pub struct Flesh {
    pub give: Arc<Give>,
    joints: Arc<Joints>,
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
    /// `joints` of the fingers of both hands from knuckle to tip.
    pub fn read(b: &[u8], joints: &[[[V3; 4]; 5]; 2]) -> Option<Give> {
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
            Some(Hide::new(Raw {
                rest: points("hide.rest")?, bone: bytes("hide.bone")?, weight: bytes("hide.weight")?.into_iter().map(share).collect(), node: fours(halves("hide.node")?), share: bytes("hide.share")?.into_iter().map(share).collect(),
                deep: raw("hide.deep", 1)?.iter().map(|d| *d as f32 * 1e-4).collect(), tri: halves("hide.tri")?.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(), left: c.left,
            }, joints, c.count))
        };
        Some(Give { person: head.person, rest, bone: fours(words("bone")?), weight: fours(floats("weight")?), pull: floats("pull")?, loss: floats("loss")?, most: floats("most")?, pair, parts, hide })
    }

    /// Nodes a view of it has when hands are shown to the last point, and when not.
    pub fn nodes(&self) -> (usize, usize) { (self.rest.len() + self.hide.as_ref().map_or(0, |h| h.len()), self.rest.len()) }
}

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
    pub fn new(give: Arc<Give>, joints: Joints) -> Flesh { Flesh { joints: Arc::new(joints), dots: Arc::new(vec![Dot::default(); give.rest.len()]), held: Arc::new(vec![(0, 0.0); give.rest.len()]), give, last: 0, awake: [false; 3], calm: [0.0; 3], before: [F3::ZERO; 3] } }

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
        let bones = Skeleton::of(&self.joints, p, w, self.give.hide.is_some());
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
            for (body, m) in &metal { if let Some((d, _)) = m.gap(x, CLING.0) { let firm = ((CLING.0 - d) / CLING.0).clamp(0.0, 1.0); if firm > on[i].1 { on[i] = (*body, firm); } } }
        }
    }

    /// Whether the view needs every point of the hands: for someone who has ever held a gun, whose hands are seen from near.
    fn close(&self, p: &Person) -> bool { self.give.hide.is_some() && p.shooter.is_some() }

    /// Four words a node, as for cloth. Returns how many nodes it wrote.
    pub fn show(&self, p: &Person, w: &World, fine: bool, o: &mut Vec<f32>) -> usize {
        let close = fine && self.close(p);
        let (all, few) = self.give.nodes();
        if !close && self.asleep() { return 0; }
        let bones = Skeleton::of(&self.joints, p, w, self.give.hide.is_some());
        let late = ((w.tick - self.last) as f64 * w.rates.h) as f32;
        let soft: Vec<F3> = if self.asleep() { vec![] } else { self.dots.iter().map(|d| d.off + d.u * late).collect() };
        for i in 0..few {
            let d = if soft.is_empty() { F3::ZERO } else { Frame::blend(&bones.frames, &self.give.bone[i], &self.give.weight[i]).undo(soft[i]) };
            o.extend((d * (1.0 / REACH)).packed(0.0, F3::ZERO, 0.0));
        }
        if !close { return few; }
        self.give.hide.as_ref().unwrap().lay(&bones.frames, &soft, &held(p, w, &w.fields), REACH, o);
        all
    }

    /// How far flesh is from its bones at most, m: face, left arm, right arm. For tests.
    pub fn stir(&self) -> [f32; 3] { [0, 1, 2].map(|k| self.dots[self.give.parts[k].nodes.clone()].iter().map(|d| d.off.square()).fold(0.0, f32::max).sqrt()) }

    pub fn eat(&self, mut f: impl FnMut(f64)) { if !self.asleep() { for d in self.dots.iter() { for v in [d.off, d.u] { for k in 0..3 { f(v.array()[k] as f64); } } } } }
}
