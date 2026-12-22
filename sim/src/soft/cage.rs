//! The immutable part of a person's soft bodies, read from the file `assets/people/build/soft.py` writes.
use super::lanes::*;
use crate::person::{NAMES, SEGS};
use serde::Deserialize;
use std::collections::HashMap;

pub const TARGETS: usize = 8;
/// Segments, finger joints, eyes, then the helpers that spread roll and knee bend.
pub const BONES: usize = SEGS + 30 + 2 + 8;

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
}

/// One layer of soft stuff over the bones: a garment, or skin. All arrays but the edges have one entry a node, in rest space.
pub struct Sheet {
    pub name: String,
    pub rest: Vec<F3>,
    pub normal: Vec<F3>,
    pub bone: Vec<[u32; 4]>,
    pub weight: Vec<[f32; 4]>,
    pub back: Vec<Back>,
    /// Pull back to the skinned place, 1/s2, and loss of speed relative to it, 1/s. Infinite pull: the node is sewn on.
    pub grip: Vec<f32>,
    pub loss: Vec<f32>,
    pub pinned: Vec<bool>,
    /// Drag of the air per speed, 1/m.
    pub drag: f32,
    pub pair: Vec<[u32; 2]>,
    /// Length of the cloth between the two, m.
    pub length: Vec<f32>,
    /// Pull of a difference in displacement, 1/s2.
    pub pull: Vec<f32>,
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
struct HeadSheet { name: String, count: usize, edges: usize, rho: f64, drive: Option<Drive> }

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
            let dressed = words(k, "back_moved")?;
            let back = (0..h.count).map(|i| {
                Back { at: at[i], normal: normal[i], axis: axis[i], radius: radius[i], room: room[i], bone: bone[i], weight: weight[i], folds: dressed.iter().position(|&d| d as usize == i).map(|p| Box::new(std::array::from_fn(|t| moved[p * TARGETS + t]))) }
            }).collect();
            let s = Sheet {
                name: h.name.clone(), rest: points("rest")?, normal: points("normal")?, bone: quads("bone")?, weight: floats4("weight")?, back,
                grip: floats("grip")?, loss: floats("loss")?, pinned: floats("pinned")?.iter().map(|p| *p > 0.5).collect(),
                drag: (0.5 * 1.2 * 1.3 / h.rho) as f32,
                pair: words(k, "pair")?.chunks_exact(2).map(|c| [c[0], c[1]]).collect(), length: floats("length")?, pull: floats("pull")?,
                tri: words(k, "tri")?.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(), folds, drive: h.drive.clone(),
            };
            let n = h.count as u32;
            let sound = s.rest.len() == h.count && s.bone.len() == h.count && s.pair.len() == h.edges
                && s.pair.iter().flatten().chain(s.tri.iter().flatten()).all(|&i| i < n) && s.bone.iter().flatten().all(|&i| (i as usize) < BONES);
            if !sound { return None; }
            sheets.push(s);
        }
        Some(Cage { person: head.person, sheets })
    }

    pub fn nodes(&self) -> usize { self.sheets.iter().map(|s| s.rest.len()).sum() }
}

pub fn segment(name: &str, side: &str) -> usize {
    let own = format!("{name}_{side}");
    NAMES.iter().position(|n| *n == name || *n == own).unwrap_or_else(|| panic!("no segment {name}"))
}
