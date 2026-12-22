//! The immutable part of a person's soft bodies, read from the file `assets/people/build/soft.py` writes.
use super::lanes::*;
use crate::person::{NAMES, SEGS};
use serde::Deserialize;
use std::collections::HashMap;

pub const TARGETS: usize = 8;
/// Segments, finger joints, eyes, then the helpers that spread roll and knee bend.
pub const BONES: usize = SEGS + 30 + 2 + 8;

/// What cloth over this bone can come to lie on. An arm on the belly presses the shirt flat and is left out.
fn near(b: u32) -> u32 {
    let s = match b { 0..=21 => b, 22..=36 => 9, 37..=51 => 13, 52 | 53 => 5, _ => [7, 8, 14, 15, 11, 12, 18, 19][b as usize - 54] };
    let of: &[u32] = match s { 7..=9 => &[7, 8, 9], 11..=13 => &[11, 12, 13], 14 => &[0, 1, 14, 15], 18 => &[0, 1, 18, 19], 15..=17 => &[14, 15, 16, 17], 19..=21 => &[18, 19, 20, 21], _ => &[0, 1, 2, 3, 4, 6, 10, 14, 18] };
    of.iter().map(|b| 1 << b).sum()
}

/// Upper arms to fingers of both sides, with their helpers.
fn arm(b: u32) -> bool { matches!(b, 7..=9 | 11..=13 | 22..=51 | 54 | 55 | 58 | 59) }

/// The body, or the trousers, behind a node: a point of it with its own weights, and the cylinder that fits it there.
pub struct Back {
    pub at: F3,
    pub normal: F3,
    pub axis: F3,
    pub radius: f32,
    /// How near the node may come.
    pub room: f32,
    pub bone: [u32; 4],
    pub weight: [f32; 4],
    /// Offsets of the blend targets of what it belongs to, when that has any.
    pub folds: Option<Box<[F3; TARGETS]>>,
    /// Its weights are the node's own, near enough.
    pub same: bool,
    /// Part of an arm, which is round however it bends.
    pub arm: bool,
    /// Segments, as bits, that may get in its way.
    pub near: u32,
}

/// One layer of soft stuff over the bones: a garment, or skin. All arrays but the edges have one entry a node, in rest space.
pub struct Sheet {
    pub name: String,
    /// Worn over the trousers, if low enough.
    pub top: bool,
    pub rest: Vec<F3>,
    pub normal: Vec<F3>,
    pub bone: Vec<[u32; 4]>,
    pub weight: Vec<[f32; 4]>,
    /// The bones it is held by, which for a cuff leave out the hand.
    pub by: Vec<[u32; 4]>,
    pub by_weight: Vec<[f32; 4]>,
    pub back: Vec<Back>,
    /// Nodes that move, and those plus the ones they pull on. The rest go with the skin and nobody asks where they are.
    pub free: usize,
    pub held: usize,
    /// Pull back to the skinned place, 1/s2, and loss of speed relative to it, 1/s.
    pub grip: Vec<f32>,
    pub loss: Vec<f32>,
    /// Drag of the air per speed, 1/m.
    pub drag: f32,
    pub pair: Vec<[u32; 2]>,
    /// Length of the cloth between the two, and how near they hang at rest, folds and all, m.
    pub length: Vec<f32>,
    pub chord: Vec<f32>,
    /// Pull of a difference in displacement, 1/s2, and the loss of one in speed, 1/s.
    pub pull: Vec<[f32; 2]>,
    /// What a strain of each edge says about the strain of the cloth at its two ends: along `along(normal)`, across it, and between.
    pub tell: Vec<[[f32; 3]; 2]>,
    pub tri: Vec<[u32; 3]>,
    /// Offsets of the blend targets, `TARGETS` a node.
    pub folds: Vec<F3>,
    pub drive: Option<Drive>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Hinge { pub target: usize, pub parent: String, pub child: String, pub rest: [f64; 3], pub toward: [f64; 3], pub full: f64 }
#[derive(Deserialize, Clone, Debug)]
pub struct Reach { pub targets: Vec<usize>, pub parent: String, pub child: String, pub sharp: f64, pub keys: Vec<[f64; 3]>, pub mix: Vec<Vec<f64>> }
/// How blend targets follow the joints; the rule is in assets/people/README.md and `foldWeights` in web/src/render/people.ts.
#[derive(Deserialize, Clone, Debug)]
pub struct Drive { pub hinge: Vec<Hinge>, pub reach: Option<Reach> }

pub struct Cage { pub person: String, pub sheets: Vec<Sheet> }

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
            // The file keeps one target after another; a node's own are needed together.
            let folds = (0..h.count * TARGETS).map(|i| folds[(i % TARGETS) * h.count + i / TARGETS]).collect();
            let [at, normal, axis] = [points("back")?, points("back_normal")?, points("axis")?];
            let (bone, weight, moved, radius, room) = (quads("back_bone")?, floats4("back_weight")?, points("back_folds")?, floats("radius")?, floats("room")?);
            let (own_bone, own_weight) = (quads("by")?, floats4("by_weight")?);
            let dressed = words(k, "back_moved")?;
            let back = (0..h.count).map(|i| {
                let share = |b: u32, j: &[u32; 4], w: &[f32; 4]| (0..4).filter(|&k| j[k] == b).map(|k| w[k]).sum::<f32>();
                let apart: f32 = own_bone[i].iter().chain(&bone[i]).map(|&b| (share(b, &own_bone[i], &own_weight[i]) - share(b, &bone[i], &weight[i])).abs()).sum();
                Back { near: near(bone[i][0]), arm: bone[i].iter().zip(&weight[i]).filter(|(b, _)| arm(**b)).map(|(_, w)| w).sum::<f32>() > 0.5, same: apart < 0.12, at: at[i], normal: normal[i], axis: axis[i], radius: radius[i], room: room[i], bone: bone[i], weight: weight[i], folds: dressed.iter().position(|&d| d as usize == i).map(|p| Box::new(std::array::from_fn(|t| moved[p * TARGETS + t]))) }
            }).collect();
            let mut s = Sheet {
                name: h.name.clone(), top: h.name == "top", rest: points("rest")?, normal: points("normal")?, bone: quads("bone")?, weight: floats4("weight")?, by: quads("by")?, by_weight: floats4("by_weight")?, back,
                grip: floats("grip")?, loss: floats("loss")?, free: h.free, held: h.held,
                drag: (0.5 * 1.2 * 1.3 / h.rho) as f32,
                pair: words(k, "pair")?.chunks_exact(2).map(|c| [c[0], c[1]]).collect(), length: floats("length")?, chord: floats("chord")?, pull: floats("pull")?.iter().map(|k| [*k, 0.6 * k.sqrt()]).collect(),
                tell: vec![], tri: words(k, "tri")?.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(), folds, drive: h.drive.clone(),
            };
            let n = h.count as u32;
            let sound = h.free <= h.held && h.held <= h.count && s.pair.iter().all(|p| p[0] < h.free as u32 && p[1] < h.held as u32) && s.rest.len() == h.count && s.bone.len() == h.count && s.pair.len() == h.edges
                && s.pair.iter().flatten().chain(s.tri.iter().flatten()).all(|&i| i < n) && s.bone.iter().flatten().all(|&i| (i as usize) < BONES);
            if !sound { return None; }
            s.tell = tellers(&s);
            sheets.push(s);
        }
        Some(Cage { person: head.person, sheets })
    }

    pub fn nodes(&self) -> usize { self.sheets.iter().map(|s| s.rest.len()).sum() }
}

/// The direction in a surface that its creases are counted from, the same rule as in surface.vert.glsl.
pub fn along(n: F3) -> F3 { let y = F3::new(0.0, 1.0, 0.0); (y - n * n.dot(y)).unit() }

/// Least squares over the edges at each node: the even strain in its plane that explains theirs best.
fn tellers(s: &Sheet) -> Vec<[[f32; 3]; 2]> {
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
    s.pair.iter().map(|p| [[p[0], p[1]], [p[1], p[0]]].map(|[i, j]| (m[i as usize] * crate::math::V3::from_array(parts(i as usize, j as usize))).as_vec3().to_array())).collect()
}

pub fn segment(name: &str, side: &str) -> usize {
    let own = format!("{name}_{side}");
    NAMES.iter().position(|n| *n == name || *n == own).unwrap_or_else(|| panic!("no segment {name}"))
}
