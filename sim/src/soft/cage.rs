//! The immutable part of a person's soft bodies, read from the file `assets/people/build/soft.py` writes.
use super::lanes::*;
use crate::person::{NAMES, SEGS};
use serde::Deserialize;
use std::collections::HashMap;

pub const TARGETS: usize = 8;
/// Cloth whose ends come nearer than this share of the way they hang at rest gives way sideways instead.
const SLACK: f32 = 0.95;
/// How far a patch gives way as the bones it hangs on turn against each other, m.
const BENT: f32 = 0.6;
/// Segments, finger joints, eyes, then the helpers that spread roll and knee bend.
pub const BONES: usize = SEGS + 30 + 2 + 8;

/// What cloth over this bone can come to lie on. An arm on the belly presses the shirt flat and is left out.
fn near(b: u32) -> u32 {
    let s = match b { 0..=21 => b, 22..=36 => 9, 37..=51 => 13, 52 | 53 => 5, _ => [7, 8, 14, 15, 11, 12, 18, 19][b as usize - 54] };
    let of: &[u32] = match s { 7..=9 => &[7, 8, 9], 11..=13 => &[11, 12, 13], 14 => &[0, 1, 14, 15], 18 => &[0, 1, 18, 19], 15..=17 => &[14, 15, 16, 17], 19..=21 => &[18, 19, 20, 21], _ => &[0, 1, 2, 3, 4, 6, 10, 14, 18] };
    of.iter().map(|b| 1 << b).sum()
}

/// Upper arms to fingers of both sides, with their helpers.
/// What cloth that hangs on bone `b` hangs from: the shoulders, or left upper arm and forearm, or those on the right.
fn limb(b: u32) -> usize { match b { 7 | 54 => 1, 8 | 9 | 55 | 22..=36 => 2, 11 | 58 => 3, 12 | 13 | 59 | 37..=51 => 4, _ => 0 } }
pub const LIMBS: usize = 5;
fn arm(b: u32) -> bool { matches!(b, 7..=9 | 11..=13 | 22..=51 | 54 | 55 | 58 | 59) }

/// The body, or the trousers, behind a node: a point of it with its own weights, and the cylinder that fits it there.
pub struct Back {
    pub at: F3,
    pub normal: F3,
    pub axis: F3,
    pub radius: f32,
    /// How near the node may come.
    pub room: f32,
    /// Which of the sheet's `blends` it goes with.
    pub blend: u32,
    /// Offsets of the blend targets of what it belongs to, when that has any.
    pub folds: Option<Box<[F3; TARGETS]>>,
    /// Part of an arm, which is round however it bends.
    pub arm: bool,
    /// Segments, as bits, that may get in its way.
    pub near: u32,
}

/// Four edges that share no node, so that they can be worked on together. An unused place joins the spare node after the last with nothing.
pub struct Knot {
    pub a: [u16; 4],
    pub b: [u16; 4],
    /// Pull of a difference in displacement, 1/s2, and the loss of one in speed, 1/s.
    pub pull: Four,
    pub loss: Four,
    /// Length of the cloth between the two, and how near they may come, m.
    pub length: Four,
    pub least: Four,
    /// One where the second end can move, nothing where it is held.
    pub free: Four,
}

/// What the free nodes 4k to 4k+3 are like. Past the last free node it is repeated.
pub struct Foursome {
    pub grip: Four,
    pub loss: Four,
    pub radius: Four,
    pub room: Four,
    /// How much a fold of the patch counts as sliding off it.
    pub bent: Four,
    /// Segments, as bits, that may get in the way of any of the four.
    pub near: u32,
    /// Which two of the `LIMBS` each hangs from, and the share of the second, unless all four hang from the shoulders.
    pub sleeve: Option<([[u8; 4]; 2], Four)>,
}

/// A blend target's offset of one node in units of `FOLD`, and the target.
#[derive(Clone, Copy)]
pub struct Fold { by: [i16; 4], target: u32 }
const FOLD: f32 = 1.0e-5;

/// What every step needs to know of one node, close together: reading it is much of the work.
#[repr(C, align(16))]
pub struct Thread {
    /// The body behind it, and the radius there.
    back: [f32; 4],
    normal: [i16; 4],
    axis: [i16; 4],
    /// Shares of the bones that hold it, in 32767ths, and which they are.
    weight: [i16; 4],
    by: [u8; 4],
    /// Which of the sheet's `blends` the body behind it goes with.
    pub blend: u16,
    /// One more than its place among those whose body has folds of its own, or nothing.
    pub dressed: u16,
}

impl Thread {
    #[inline(always)] pub fn back(&self) -> F3 { F3::first(self.back) }
    #[inline(always)] pub fn normal(&self) -> F3 { F3::shorts(&self.normal) * (1.0 / 32767.0) }
    #[inline(always)] pub fn axis(&self) -> F3 { F3::shorts(&self.axis) }
    #[inline(always)] fn shares(&self) -> [f32; 4] { (F3::shorts(&self.weight) * (1.0 / 32767.0)).array() }
    /// Where its bones have taken it.
    pub fn frame(&self, bones: &[Frame]) -> Frame { Frame::blend(bones, &self.by.map(|b| b as u32), &self.shares()) }
    /// Where they have taken the point `p`.
    #[inline(always)] pub fn point(&self, bones: &[Frame; BONES], p: F3) -> F3 {
        let (p, w) = (p.lanes(), self.shares());
        let of = |k: usize| { let b = &bones[self.by[k] as usize % BONES]; (b.m[0].by(p[0]) + b.m[1].by(p[1]) + b.m[2].by(p[2]) + b.o) * w[k] };
        let mut sum = of(0);
        for k in 1..4 { if self.weight[k] == 0 { break; } sum += of(k); }
        sum
    }
}
/// Rest shape of a node with the folds of the present pose.
#[inline(always)]
pub fn draped(s: &Sheet, i: usize, folds: &[[f32; TARGETS]; 2]) -> F3 {
    let (mut p, left) = (s.rest[i], s.left[i]);
    let own = &s.folds[s.fold_at[i] as usize..s.fold_at[i + 1] as usize];
    if left == 0.0 || left == 1.0 {
        let folds = &folds[(left == 0.0) as usize];
        for f in own { p += F3::shorts(&f.by) * (FOLD * folds[f.target as usize & (TARGETS - 1)]); }
    } else {
        for f in own { let t = f.target as usize & (TARGETS - 1); p += F3::shorts(&f.by) * (FOLD * (folds[1][t] + (folds[0][t] - folds[1][t]) * left)); }
    }
    p
}
/// The same as it is worn.
#[inline(always)]
pub fn worn(s: &Sheet, i: usize, folds: &[[f32; TARGETS]; 2]) -> F3 { draped(s, i, folds) + s.slip[i] }
/// The point of the body behind a node, with the folds of what it wears.
pub fn underlaid(s: &Sheet, i: usize, folds: &[[f32; TARGETS]; 2]) -> F3 {
    let (mut p, left) = (s.back[i].at, s.left[i]);
    for (k, by) in s.back[i].folds.iter().flat_map(|f| f.iter()).enumerate() { p += *by * (folds[1][k] + (folds[0][k] - folds[1][k]) * left); }
    p
}

/// What a strain of an edge says about the strain of the cloth at its two ends: along `along(normal)`, across it, and between. And one over its chord.
pub struct Tell { pub ends: [F3; 2], pub chord: f32 }

/// One layer of soft stuff over the bones: a garment, or skin. All arrays but the edges have one entry a node, in rest space.
pub struct Sheet {
    pub name: String,
    /// Worn over the trousers, if low enough.
    pub top: bool,
    pub rest: Vec<F3>,
    /// How far from there it is worn, for sleeves pushed up to the wrist.
    pub slip: Vec<F3>,
    pub normal: Vec<F3>,
    pub bone: Vec<[u32; 4]>,
    pub weight: Vec<[f32; 4]>,
    /// The bones it is held by, which for a cuff leave out the hand.
    pub by: Vec<[u32; 4]>,
    pub by_weight: Vec<[f32; 4]>,
    pub back: Vec<Back>,
    /// Bones and weights that several backs share.
    pub blends: Vec<([u32; 4], [f32; 4])>,
    pub threads: Vec<Thread>,
    pub fours: Vec<Foursome>,
    pub knots: Vec<Knot>,
    /// How far each node belongs to the left half, 0 to 1.
    pub left: Vec<f32>,
    /// Free nodes over a body that has folds of its own.
    pub dressed: Vec<u32>,
    /// Nodes that move, and those plus the ones they pull on. The rest go with the skin and nobody asks where they are.
    pub free: usize,
    pub held: usize,
    /// Pull back to the skinned place, 1/s2, and loss of speed relative to it, 1/s.
    pub grip: Vec<f32>,
    pub loss: Vec<f32>,
    /// Drag of the air per speed, 1/m.
    pub drag: f32,
    pub pair: Vec<[u32; 2]>,
    /// Length of the cloth between the two, and how near they hang as worn, folds and all, m.
    pub length: Vec<f32>,
    pub chord: Vec<f32>,
    /// Pull of a difference in displacement, 1/s2, and the loss of one in speed, 1/s.
    pub pull: Vec<[f32; 2]>,
    pub tell: Vec<Tell>,
    /// Normals of the triangles around each node at rest.
    pub facing: Vec<F3>,
    /// Drawn with other weights than it is held by.
    pub apart: Vec<bool>,
    /// Which soft part of the body each node lies on, and how much it goes with it: `BELLY`, or a thigh.
    pub plump: Vec<(u8, f32)>,
    pub tri: Vec<[u32; 3]>,
    /// Offsets of the blend targets: node `i` has those from `fold_at[i]` up to `fold_at[i + 1]`.
    pub folds: Vec<Fold>,
    pub fold_at: Vec<u32>,
    pub drive: Option<Hinges>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Hinge { pub target: usize, pub parent: String, pub child: String, pub rest: [f64; 3], pub toward: [f64; 3], pub full: f64 }
#[derive(Deserialize, Clone, Debug)]
pub struct Reach { pub targets: Vec<usize>, pub parent: String, pub child: String, pub sharp: f64, pub keys: Vec<[f64; 3]>, pub mix: Vec<Vec<f64>> }
/// How blend targets follow the joints; the rule is in assets/people/README.md and `foldWeights` in web/src/render/people.ts.
#[derive(Deserialize, Clone, Debug)]
pub struct Drive { pub hinge: Vec<Hinge>, pub reach: Option<Reach> }

/// The same with the segments looked up, for the left side and the right.
pub struct Hinges { pub hinge: Vec<([[usize; 2]; 2], Hinge)>, pub reach: Option<([[usize; 2]; 2], Reach)> }
impl Drive {
    fn found(&self) -> Hinges {
        let of = |a: &str, b: &str| ["l", "r"].map(|s| [segment(a, s), segment(b, s)]);
        Hinges { hinge: self.hinge.iter().map(|h| (of(&h.parent, &h.child), h.clone())).collect(), reach: self.reach.as_ref().map(|r| (of(&r.parent, &r.child), r.clone())) }
    }
}

pub struct Cage {
    pub person: String,
    pub sheets: Vec<Sheet>,
    pub hems: Option<Hems>,
    /// Whether anything hangs on a finger.
    pub fingers: bool,
}

/// A top that hangs over the trousers, and what of them it may meet when it has slid or a thigh swings into it.
pub struct Hems {
    /// The sheet of the trousers, and the nodes of it that the top can reach.
    pub legs: usize,
    pub under: Vec<u32>,
    /// How far off the trousers each free node of the top stays, or nothing for one that does not get there.
    pub room: Vec<Option<f32>>,
}

impl Hems {
    fn find(sheets: &[Sheet]) -> Option<Hems> {
        let legs = sheets.iter().position(|s| s.name == "legs")?;
        let (l, t) = (&sheets[legs], sheets.iter().find(|s| s.top)?);
        let room: Vec<_> = (0..t.free).map(|i| {
            let (k, d) = l.rest.iter().map(|p| (*p - t.rest[i]).square()).enumerate().min_by(|a, b| a.1.total_cmp(&b.1))?;
            // What is tucked in stays in.
            let out = (t.rest[i] - l.rest[k]).dot(l.normal[k]);
            (d < 0.12 * 0.12 && out > 0.0 && !t.back[i].arm).then_some(out.min(0.005))
        }).collect();
        let low = room.iter().zip(&t.rest).filter(|r| r.0.is_some()).map(|r| r.1.array()[1]).reduce(f32::min)?;
        let under = (0..l.rest.len() as u32).filter(|&i| l.rest[i as usize].array()[1] > low - 0.15).collect();
        Some(Hems { legs, under, room })
    }
}

#[derive(Deserialize)]
struct Head { person: String, sheets: Vec<HeadSheet>, places: HashMap<String, [usize; 2]> }
#[derive(Deserialize)]
struct HeadSheet { name: String, count: usize, free: usize, held: usize, edges: usize, rho: f64, drive: Option<Drive> }

impl Cage {
    pub fn read(b: &[u8]) -> Option<Cage> {
        if b.get(..4)? != b"SOFT" { return None; }
        let n = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize;
        let head: Head = serde_json::from_slice(b.get(8..8 + n)?).ok()?;
        let body = &b[8 + n..];
        let words = |k: usize, name: &str| -> Option<Vec<u32>> {
            let [at, len] = *head.places.get(&format!("{k}.{name}"))?;
            Some(body.get(at..at + 4 * len)?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect())
        };
        let mut sheets = vec![];
        for (k, h) in head.sheets.iter().enumerate() {
            let (quads, floats4) = (|name: &str| words(k, name).map(|v| v.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect::<Vec<_>>()), |name: &str| words(k, name).map(|v| v.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]].map(f32::from_bits)).collect::<Vec<_>>()));
            let floats = |name: &str| words(k, name).map(|v| v.into_iter().map(f32::from_bits).collect::<Vec<_>>());
            let points = |name: &str| floats(name).map(|v| v.chunks_exact(3).map(|c| F3::new(c[0], c[1], c[2])).collect::<Vec<_>>());
            let folds = points("folds")?;
            // The file keeps one target after another; a node's own are needed together, and most have few.
            let (mut own, mut fold_at) = (vec![], vec![0u32]);
            for i in 0..h.count {
                own.extend((0..TARGETS).map(|t| (folds[t * h.count + i], t as u32)).filter(|f| f.0.square() > 1e-8).map(|(by, target)| Fold { by: small(by, 1.0 / FOLD), target }));
                fold_at.push(own.len() as u32);
            }
            let [at, normal, axis] = [points("back")?, points("back_normal")?, points("axis")?];
            let (bone, weight, moved, radius, room) = (quads("back_bone")?, floats4("back_weight")?, points("back_folds")?, floats("radius")?, floats("room")?);
            let dressed = words(k, "back_moved")?;
            let (mut blends, mut known) = (vec![], HashMap::new());
            let mut blend = |b: [u32; 4], w: [f32; 4]| {
                // Sixteenths are near enough for what the cloth lies on.
                let mut parts: Vec<(u32, u32)> = b.iter().zip(&w).map(|(b, w)| (*b, (w * 16.0).round() as u32)).filter(|p| p.1 > 0).collect();
                parts.sort();
                *known.entry(parts.clone()).or_insert_with(|| {
                    let all: u32 = parts.iter().map(|p| p.1).sum();
                    parts.sort_by_key(|p| std::cmp::Reverse(p.1));
                    let at = |k: usize| parts.get(k).copied().unwrap_or((parts[0].0, 0));
                    blends.push((std::array::from_fn(|k| at(k).0), std::array::from_fn(|k| at(k).1 as f32 / all as f32)));
                    blends.len() as u32 - 1
                })
            };
            let back = (0..h.count).map(|i| {
                Back { near: near(bone[i][0]), arm: bone[i].iter().zip(&weight[i]).filter(|(b, _)| arm(**b)).map(|(_, w)| w).sum::<f32>() > 0.5, at: at[i], normal: normal[i], axis: axis[i], radius: radius[i], room: room[i], blend: blend(bone[i], weight[i]), folds: dressed.iter().position(|&d| d as usize == i).map(|p| Box::new(std::array::from_fn(|t| moved[p * TARGETS + t]))) }
            }).collect();
            let mut s = Sheet {
                name: h.name.clone(), top: h.name == "top", rest: points("rest")?, slip: points("slip")?, normal: points("normal")?, bone: quads("bone")?, weight: floats4("weight")?, by: quads("by")?, by_weight: floats4("by_weight")?, back, blends,
                grip: floats("grip")?, loss: floats("loss")?, free: h.free, held: h.held,
                drag: (0.5 * 1.2 * 1.3 / h.rho) as f32,
                pair: words(k, "pair")?.chunks_exact(2).map(|c| [c[0], c[1]]).collect(), length: floats("length")?, chord: floats("chord")?, pull: floats("pull")?.iter().map(|k| [*k, 0.6 * k.sqrt()]).collect(),
                tell: vec![], facing: vec![], apart: vec![], plump: vec![], tri: words(k, "tri")?.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(), folds: own, fold_at, left: vec![], dressed: vec![], threads: vec![], fours: vec![], knots: vec![], drive: h.drive.as_ref().map(Drive::found),
            };
            let n = h.count as u32;
            let sound = h.free <= h.held && h.held <= h.count && s.pair.iter().all(|p| p[0] < h.free as u32 && p[1] < h.held as u32) && s.rest.len() == h.count && s.slip.len() == h.count && s.bone.len() == h.count && s.pair.len() == h.edges
                && s.pair.iter().flatten().chain(s.tri.iter().flatten()).all(|&i| i < n) && s.bone.iter().chain(&s.by).chain(s.blends.iter().map(|b| &b.0)).flatten().all(|&i| (i as usize) < BONES) && h.count < 65535;
            if !sound { return None; }
            s.tell = tellers(&s);
            s.facing = facing(&s, |i| s.rest[i]);
            s.apart = (0..h.count).map(|i| s.by[i] != s.bone[i] || s.by_weight[i] != s.weight[i] || s.slip[i].square() > 0.0).collect();
            s.left = s.rest.iter().map(|p| smooth(p.x(), -0.03, 0.03)).collect();
            s.dressed = (0..h.free as u32).filter(|&i| s.back[i as usize].folds.is_some()).collect();
            s.threads = (0..h.held).map(|i| {
                let back = &s.back[i];
                let b = back.at.array();
                let whole: f32 = s.by_weight[i].iter().sum();
                Thread {
                    back: [b[0], b[1], b[2], back.radius], normal: small(back.normal, 32767.0), axis: small(back.axis, 32767.0),
                    by: s.by[i].map(|b| b as u8), weight: s.by_weight[i].map(|w| (w / whole * 32767.0).round() as i16), blend: back.blend as u16, dressed: s.dressed.iter().position(|&d| d as usize == i).map_or(0, |k| k as u16 + 1),
                }
            }).collect();
            s.fours = foursomes(&s);
            s.knots = knots(&s);
            sheets.push(s);
        }
        let fingers = sheets.iter().any(|s: &Sheet| s.bone.iter().chain(&s.by).chain(s.blends.iter().map(|b| &b.0)).flatten().any(|i| (22..52).contains(i)));
        Some(Cage { person: head.person, hems: Hems::find(&sheets), sheets, fingers })
    }

    /// Finds what lies over the belly and the thighs. `joint` is where a segment begins at rest.
    pub fn pad(&mut self, joint: impl Fn(usize) -> F3) {
        let bell = |t: f32| (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin();
        for s in &mut self.sheets {
            s.plump = s.rest.iter().zip(&s.normal).zip(&s.bone).map(|((x, n), b)| match b[0] {
                0..=2 => { let (lo, hi) = (joint(14).array()[1], joint(2).array()[1] + 0.05); (0, bell((x.array()[1] - lo) / (hi - lo)) * (n.array()[2] * 1.5).clamp(0.0, 1.0)) }
                14 | 18 | 56 | 60 => {
                    let k = if matches!(b[0], 14 | 56) { 14 } else { 18 };
                    let (hip, knee) = (joint(k), joint(k + 1));
                    (if k == 14 { 1 } else { 2 }, bell(((*x - hip).dot(knee - hip) / (knee - hip).square() + 0.15) / 1.1))
                }
                _ => (0, 0.0),
            }).collect();
        }
    }

    /// Leaves out of `near` what is too far from a node at rest for its cloth to get there. `apart(segment, point)` is how far that is.
    pub fn trim(&mut self, apart: impl Fn(usize, F3) -> f32) {
        const FAR: f32 = 0.1;
        for s in &mut self.sheets {
            for i in 0..s.free { let p = s.rest[i]; for k in 0..SEGS { if s.back[i].near >> k & 1 == 1 && apart(k, p) > FAR { s.back[i].near &= !(1 << k); } } }
            s.fours = foursomes(s);
        }
    }

    pub fn nodes(&self) -> usize { self.sheets.iter().map(|s| s.rest.len()).sum() }
}

pub fn smooth(x: f32, a: f32, b: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

fn small(p: F3, scale: f32) -> [i16; 4] { let a = p.array(); [a[0], a[1], a[2], 0.0].map(|x| (x * scale).round() as i16) }

fn foursomes(s: &Sheet) -> Vec<Foursome> {
    (0..s.free.div_ceil(4)).map(|k| {
        let of = |f: &dyn Fn(usize) -> f32| Four::of(std::array::from_fn(|l| f((4 * k + l).min(s.free - 1))));
        let from: [([u8; 2], f32); 4] = std::array::from_fn(|l| {
            let i = (4 * k + l).min(s.free - 1);
            let mut w = [0.0f32; LIMBS];
            for (b, x) in s.by[i].iter().zip(&s.by_weight[i]) { w[limb(*b)] += x; }
            let mut o: [usize; LIMBS] = std::array::from_fn(|k| k);
            o.sort_by(|&a, &b| w[b].total_cmp(&w[a]));
            ([o[0] as u8, o[1] as u8], w[o[1]] / (w[o[0]] + w[o[1]]).max(1e-6))
        });
        let sleeve = from.iter().any(|f| f.0[0] != 0 || f.1 > 0.0).then(|| ([0, 1].map(|e| from.map(|f| f.0[e])), Four::of(from.map(|f| f.1))));
        Foursome { sleeve, grip: of(&|i| s.grip[i]), loss: of(&|i| s.loss[i]), radius: of(&|i| s.back[i].radius), room: of(&|i| s.back[i].room), bent: of(&|i| if s.back[i].arm { 0.0 } else { BENT }), near: (4 * k..s.free.min(4 * k + 4)).fold(0, |m, i| m | s.back[i].near) }
    }).collect()
}

/// Sorts the edges into fours, each edge into the first of the last few that has none of its nodes yet, so that neighbours stay close in memory.
fn knots(s: &Sheet) -> Vec<Knot> {
    const OPEN: usize = 24;
    let (mut open, mut done): (Vec<Vec<usize>>, Vec<Vec<usize>>) = (vec![], vec![]);
    for (e, p) in s.pair.iter().enumerate() {
        let clash = |k: &Vec<usize>| k.iter().any(|&o| s.pair[o].iter().any(|i| p.contains(i)));
        let k = open.iter().position(|k| !clash(k)).unwrap_or_else(|| { open.push(vec![]); open.len() - 1 });
        open[k].push(e);
        if open[k].len() == 4 { done.push(open.remove(k)); } else if open.len() > OPEN { done.push(open.remove(0)); }
    }
    done.append(&mut open);
    // A processor works on several at once, unless one waits for what another has just written: no node comes back within `APART`.
    const APART: usize = 8;
    let (mut rest, mut order): (std::collections::VecDeque<Vec<usize>>, Vec<Vec<usize>>) = (done.into(), vec![]);
    let mut last = vec![usize::MAX; s.held];
    while !rest.is_empty() {
        let now = order.len();
        let ago = |k: &Vec<usize>| k.iter().flat_map(|&e| s.pair[e]).map(|i| if last[i as usize] == usize::MAX { APART } else { (now - last[i as usize] - 1).min(APART) }).min().unwrap();
        let k = (0..rest.len().min(96)).max_by_key(|&k| (ago(&rest[k]), std::cmp::Reverse(k))).unwrap();
        let k = rest.remove(k).unwrap();
        for &e in &k { for i in s.pair[e] { last[i as usize] = now; } }
        order.push(k);
    }
    order.iter().map(|k| {
        let end = |at: usize| std::array::from_fn(|l| k.get(l).map_or(s.held as u16, |&e| s.pair[e][at] as u16));
        let of = |none: f32, f: &dyn Fn(usize) -> f32| Four::of(std::array::from_fn(|l| k.get(l).map_or(none, |&e| f(e))));
        Knot { a: end(0), b: end(1), pull: of(0.0, &|e| s.pull[e][0]), loss: of(0.0, &|e| s.pull[e][1]), length: of(1.0, &|e| s.length[e]), least: of(0.0, &|e| s.chord[e] * SLACK), free: of(0.0, &|e| if (s.pair[e][1] as usize) < s.free { 1.0 } else { 0.0 }) }
    }).collect()
}

/// The direction in a surface that its creases are counted from, the same rule as in surface.vert.glsl.
pub fn along(n: F3) -> F3 { let y = F3::new(0.0, 1.0, 0.0); (y - n * n.dot(y)).unit() }

/// The normal at every node, from the triangles that a node that can move belongs to, when the nodes are `at` some places.
pub fn facing(s: &Sheet, at: impl Fn(usize) -> F3) -> Vec<F3> {
    let mut sum = vec![F3::ZERO; s.rest.len()];
    for t in s.tri.iter().filter(|t| t[0].min(t[1]).min(t[2]) < s.free as u32) {
        let [a, b, c] = t.map(|i| i as usize);
        let o = at(a);
        let n = (at(b) - o).cross(at(c) - o);
        for i in [a, b, c] { sum[i] += n; }
    }
    for n in &mut sum { *n = n.unit(); }
    sum
}

/// Least squares over the edges at each node: the even strain in its plane that explains theirs best.
fn tellers(s: &Sheet) -> Vec<Tell> {
    let parts = |i: usize, j: usize| {
        let (n, r) = (s.normal[i], s.rest[j] - s.rest[i]);
        let t = along(n);
        let (a, b) = (r.dot(t), r.dot(n.cross(t)));
        let l = (a * a + b * b).max(1e-12);
        [a * a / l, b * b / l, 2.0 * a * b / l].map(f64::from)
    };
    let mut m = vec![crate::math::M3::IDENTITY * 0.15; s.rest.len()];
    for p in &s.pair {
        for [i, j] in [[p[0], p[1]], [p[1], p[0]]] {
            let g = crate::math::V3::from_array(parts(i as usize, j as usize));
            m[i as usize] += crate::math::M3::from_cols(g * g.x, g * g.y, g * g.z);
        }
    }
    let m: Vec<_> = m.iter().map(|m| m.inverse()).collect();
    s.pair.iter().map(|p| Tell { ends: [[p[0], p[1]], [p[1], p[0]]].map(|[i, j]| (m[i as usize] * crate::math::V3::from_array(parts(i as usize, j as usize))).into()), chord: 1.0 / (s.rest[p[1] as usize] - s.rest[p[0] as usize]).len().max(1e-4) }).collect()
}

pub fn segment(name: &str, side: &str) -> usize {
    let own = format!("{name}_{side}");
    NAMES.iter().position(|n| *n == name || *n == own).unwrap_or_else(|| panic!("no segment {name}"))
}
