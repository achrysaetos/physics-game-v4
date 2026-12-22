//! The game's own models in the proof films: skinned people with fingers, the pistol's parts, cartridges.
use super::Film;
use crate::gun::{Gun, LooseMag};
use crate::math::*;
use crate::person::*;
use crate::world::World;
use gunmech::{Mechanism, Part};
use serde_json::Value;
use std::collections::HashMap;

pub struct Mesh { pub name: String, pos: Vec<V3>, nrm: Vec<V3>, idx: Vec<[u32; 3]>, skin: Vec<([u16; 4], [f32; 4])>, pub color: [f64; 3] }

/// Bone names of a skinned file, in the order its vertices use.
pub struct Model { pub meshes: Vec<Mesh>, bones: Vec<String> }

impl Model {
    /// Packed files go through `web/tools/unpack.mjs` once; the plain copy waits under `target/`.
    pub fn load(path: &str) -> Option<Model> {
        let mut b = std::fs::read(path).ok()?;
        if b.windows(23).any(|w| w == b"EXT_meshopt_compression") {
            let root = env!("CARGO_MANIFEST_DIR");
            let name = std::path::Path::new(path).file_name()?.to_str()?;
            let plain = format!("{root}/target/plain/{:x}_{name}", b.len());
            if !std::path::Path::new(&plain).exists() {
                std::fs::create_dir_all(format!("{root}/target/plain")).ok()?;
                let part = format!("{plain}.{}", std::process::id());
                std::process::Command::new("node").arg(format!("{root}/../web/tools/unpack.mjs")).args([path, &part]).status().ok().filter(|s| s.success())?;
                std::fs::rename(&part, &plain).ok()?;
            }
            b = std::fs::read(&plain).ok()?;
        }
        let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        let n = word(12);
        let j: Value = serde_json::from_slice(&b[20..20 + n]).ok()?;
        let bin = &b[28 + n..];
        let raw = |a: usize| {
            let a = &j["accessors"][a];
            let v = &j["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
            let at = v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0);
            let comps = match a["type"].as_str().unwrap() { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, _ => 4 };
            (at as usize, a["count"].as_u64().unwrap() as usize, comps, a["componentType"].as_u64().unwrap(), v["byteStride"].as_u64().map(|s| s as usize))
        };
        let floats = |a: usize| -> Vec<f64> {
            let (at, n, c, t, stride) = raw(a);
            let size = match t { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 };
            let stride = stride.unwrap_or(size * c);
            (0..n * c).map(|i| { let p = at + i / c * stride + i % c * size; match t { 5121 => bin[p] as f64, 5123 => u16::from_le_bytes([bin[p], bin[p + 1]]) as f64, 5125 => u32::from_le_bytes(bin[p..p + 4].try_into().unwrap()) as f64, _ => f32::from_le_bytes(bin[p..p + 4].try_into().unwrap()) as f64 } }).collect()
        };
        let vec3 = |a: usize| -> Vec<V3> { floats(a).chunks_exact(3).map(|c| v3(c[0], c[1], c[2])).collect() };
        let mut meshes = vec![];
        for node in j["nodes"].as_array()? {
            let Some(m) = node["mesh"].as_u64() else { continue };
            for p in j["meshes"][m as usize]["primitives"].as_array()? {
                let at = |k: &str| p["attributes"][k].as_u64().map(|x| x as usize);
                let idx = floats(p["indices"].as_u64()? as usize).chunks_exact(3).map(|c| [c[0] as u32, c[1] as u32, c[2] as u32]).collect();
                let skin = match (at("JOINTS_0"), at("WEIGHTS_0")) {
                    (Some(a), Some(b)) => floats(a).chunks_exact(4).zip(floats(b).chunks_exact(4)).map(|(j, w)| { let t: f64 = w.iter().sum(); ([0, 1, 2, 3].map(|i| j[i] as u16), [0, 1, 2, 3].map(|i| (w[i] / t.max(1e-9)) as f32)) }).collect(),
                    _ => vec![],
                };
                let name = node["name"].as_str().unwrap_or("").to_string();
                meshes.push(Mesh { color: tint(&name), name, pos: vec3(at("POSITION")?), nrm: vec3(at("NORMAL")?), idx, skin });
            }
        }
        let bones = j["skins"][0]["joints"].as_array().map_or(vec![], |a| a.iter().map(|k| j["nodes"][k.as_u64().unwrap() as usize]["name"].as_str().unwrap().to_string()).collect());
        Some(Model { meshes, bones })
    }

    pub fn mesh(&self, name: &str) -> Option<&Mesh> { self.meshes.iter().find(|m| m.name == name) }
}

fn tint(name: &str) -> [f64; 3] {
    match name {
        "skin" => [0.82, 0.62, 0.50],
        "hair" | "brows" => [0.20, 0.14, 0.10],
        "top" => [0.45, 0.30, 0.26],
        "legs" => [0.24, 0.30, 0.42],
        "boots" | "soles" => [0.25, 0.18, 0.13],
        "eyes" | "wet" | "corneas" => [0.9, 0.9, 0.9],
        "frame" | "magazine" => [0.20, 0.21, 0.23],
        "slide" => [0.42, 0.44, 0.47],
        "barrel" | "extractor" => [0.72, 0.73, 0.75],
        "follower" => [0.75, 0.35, 0.10],
        "round_9mm_live" | "round_9mm_empty" => [0.86, 0.66, 0.30],
        _ => [0.33, 0.34, 0.36],
    }
}

pub struct Art { pub people: HashMap<String, Model>, pub pistol: Option<Model>, pub round: Option<Model> }

impl Art {
    pub fn load(assets: &str, people: &[&str]) -> Art {
        Art {
            people: people.iter().filter_map(|p| Model::load(&format!("{assets}/people/{p}.glb")).map(|m| (p.to_string(), m))).collect(),
            pistol: Model::load(&format!("{assets}/guns/pistol.glb")),
            round: Model::load(&format!("{assets}/guns/round9.glb")),
        }
    }
}

const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];

impl Film {
    fn mesh(&mut self, m: &Mesh, place: impl Fn(usize) -> (V3, V3)) {
        let v: Vec<(V3, V3)> = (0..m.pos.len()).map(place).collect();
        let l = v3(0.45, 0.8, 0.35).normalize();
        let eye = self.eye;
        let light: Vec<f64> = v.iter().map(|(p, n)| {
            let n = n.normalize_or_zero();
            let to = (eye - *p).normalize_or_zero();
            let half = (l + to).normalize();
            0.30 + 0.12 * n.y + 0.55 * n.dot(l).max(0.0) + 0.10 * n.dot(to).max(0.0) + 0.25 * pow(n.dot(half).max(0.0), 30.0)
        }).collect();
        for t in &m.idx {
            let i = t.map(|i| i as usize);
            self.smooth(i.map(|i| v[i].0), i.map(|i| light[i]), m.color);
        }
    }

    /// A triangle with its light given at the corners.
    fn smooth(&mut self, v: [V3; 3], light: [f64; 3], col: [f64; 3]) {
        let (r, u, f, s) = self.basis();
        let pr = v.map(|p| { let d = p - self.eye; let z = d.dot(f); (self.w as f64 * 0.5 + d.dot(r) / z * s, self.h as f64 * 0.5 - d.dot(u) / z * s, z) });
        if pr.iter().any(|p| p.2 < 0.01) { return; }
        let lo = |k: fn(&(f64, f64, f64)) -> f64| pr.iter().map(k).fold(1e9, f64::min).max(0.0) as usize;
        let hi = |k: fn(&(f64, f64, f64)) -> f64, n: usize| pr.iter().map(k).fold(-1e9, f64::max).min(n as f64 - 1.0);
        let (x0, x1, y0, y1) = (lo(|p| p.0), hi(|p| p.0, self.w), lo(|p| p.1), hi(|p| p.1, self.h));
        if x1 < 0.0 || y1 < 0.0 { return; }
        let a = (pr[1].0 - pr[0].0) * (pr[2].1 - pr[0].1) - (pr[2].0 - pr[0].0) * (pr[1].1 - pr[0].1);
        if a.abs() < 1e-9 { return; }
        for y in y0..=y1 as usize { for x in x0..=x1 as usize {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let e = |i: usize, j: usize| ((pr[j].0 - pr[i].0) * (py - pr[i].1) - (px - pr[i].0) * (pr[j].1 - pr[i].1)) / a;
            let (w0, w1, w2) = (e(1, 2), e(2, 0), e(0, 1));
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }
            let z = (1.0 / (w0 / pr[0].2 + w1 / pr[1].2 + w2 / pr[2].2)) as f32;
            let i = y * self.w + x;
            if z < self.z[i] {
                self.z[i] = z;
                let k = light[0] * w0 + light[1] * w1 + light[2] * w2;
                for c in 0..3 { self.buf[i * 3 + c] = (col[c] * k * 255.0).clamp(0.0, 255.0) as u8; }
            }
        } }
    }

    /// A disc on the picture wherever nothing stands in front of it.
    pub fn dot(&mut self, at: V3, r: f64, col: [f64; 3]) {
        let (rt, u, f, s) = self.basis();
        let d = at - self.eye;
        let z = d.dot(f);
        if z < 0.05 { return; }
        let (x, y, k) = (self.w as f64 * 0.5 + d.dot(rt) / z * s, self.h as f64 * 0.5 - d.dot(u) / z * s, (r / z * s).max(1.0));
        for j in (y - k).max(0.0) as usize..((y + k).max(0.0) as usize + 1).min(self.h) { for i in (x - k).max(0.0) as usize..((x + k).max(0.0) as usize + 1).min(self.w) {
            if (i as f64 - x).hypot(j as f64 - y) > k || self.z[j * self.w + i] < z as f32 - 0.03 { continue; }
            for c in 0..3 { self.buf[(j * self.w + i) * 3 + c] = (col[c] * 255.0) as u8; }
        } }
    }

    fn placed(&mut self, m: &Mesh, at: V3, q: Q) {
        let r = M3::from_quat(q);
        self.mesh(m, |i| (at + r * m.pos[i], r * m.nrm[i]));
    }

    /// A person in their skin. `skip` leaves out meshes, for close looks past a head or a sleeve.
    pub fn body(&mut self, w: &World, p: &Person, art: &Art, skip: &[&str]) { self.body_with(w, p, art, skip, &p.fingers()); }

    pub fn body_with(&mut self, w: &World, p: &Person, art: &Art, skip: &[&str], fingers: &[[hands::Bend; 5]; 2]) {
        let Some(m) = art.people.get(&p.def.id) else { return };
        let mut bone: HashMap<String, (V3, M3, V3)> = HashMap::new();
        for s in 0..SEGS { bone.insert(NAMES[s].into(), (w.origin(p.seg[s]), w.kin[p.seg[s] as usize].rot, p.def.joint(s))); }
        for (n, side) in ["l", "r"].iter().enumerate() {
            let hand = [HAND_L, HAND_R][n];
            let h = p.def.hand(n);
            for f in 0..5 {
                let line = h.finger(f, &fingers[n][f]);
                for k in 0..3 {
                    let (o, r) = (w.origin(p.seg[hand]), w.kin[p.seg[hand] as usize].q);
                    bone.insert(format!("finger_{side}_{}_{k}", FINGERS[f]), (o + r * line[k].0, M3::from_quat(r * line[k].1), p.def.joint(hand) + h.fingers[f][k]));
                }
            }
        }
        for (e, x) in ["eye_l", "eye_r"].iter().zip(&p.def.eyes) {
            let j = p.def.joint(HEAD);
            let (o, q) = (w.origin(p.seg[HEAD]), w.kin[p.seg[HEAD] as usize].q);
            let f = p.face(w.tick, w.rates.h);
            bone.insert(e.to_string(), (o + q * (arr(*x) - j), M3::from_quat(q * rot_y(f[3]) * rot_x(-f[4])), arr(*x)));
        }
        for (n, a, b, to) in [("twist_uarm_l", 6, 7, 8), ("twist_farm_l", 7, 8, 9), ("twist_thigh_l", 0, 14, 15), ("bend_shank_l", 14, 15, 0), ("twist_uarm_r", 10, 11, 12), ("twist_farm_r", 11, 12, 13), ("twist_thigh_r", 0, 18, 19), ("bend_shank_r", 18, 19, 0)] {
            let (qa, qb) = (w.kin[p.seg[a] as usize].q, w.kin[p.seg[b] as usize].q);
            let rel = qa.conjugate() * qb;
            let at = p.def.joint(b);
            let q = if to > 0 {
                let ax = (p.def.joint(to) - at).normalize();
                let d = ax.dot(v3(rel.x, rel.y, rel.z));
                let roll = Q::from_xyzw(ax.x * d, ax.y * d, ax.z * d, rel.w).normalize();
                qa * rel * roll.conjugate() * mix(Q::IDENTITY, roll, 0.5)
            } else { qa * mix(Q::IDENTITY, rel, 0.5) };
            bone.insert(n.into(), (w.origin(p.seg[b]), M3::from_quat(q), at));
        }
        let table: Vec<(V3, M3, V3)> = m.bones.iter().map(|n| bone.get(n).copied().unwrap_or((V3::ZERO, M3::ZERO, V3::ZERO))).collect();
        for mesh in m.meshes.iter().filter(|k| !skip.contains(&k.name.as_str())) {
            self.mesh(mesh, |i| {
                let (mut x, mut n) = (V3::ZERO, V3::ZERO);
                let (js, ws) = mesh.skin[i];
                for k in 0..4 { if ws[k] > 0.0 { let (o, r, rest) = table[js[k] as usize]; x += (o + r * (mesh.pos[i] - rest)) * ws[k] as f64; n += r * mesh.nrm[i] * ws[k] as f64; } }
                (x, n)
            });
        }
    }

    pub fn gun(&mut self, w: &World, g: &Gun, art: &Art) {
        let Some(m) = &art.pistol else { return };
        let at = g.pose(w);
        if let Some(f) = m.mesh("frame") { self.placed(f, at.translation, at.rotation); }
        for &p in Part::ALL {
            if matches!(p, Part::RecoilSpring | Part::MagSpring) { continue; }
            if let (Some((x, q)), Some(k)) = (g.mech.part_pose(p), m.mesh(p.name())) { self.placed(k, at.transform_point(x), at.rotation * q); }
        }
        for (r, x, q) in g.mech.cartridges() { self.round(at.transform_point(x), at.rotation * q, r.spent, art); }
    }

    /// `at` is the head centre, the mouth lies along +Z.
    pub fn round(&mut self, at: V3, q: Q, spent: bool, art: &Art) {
        if let Some(k) = art.round.as_ref().and_then(|m| m.mesh(if spent { "round_9mm_empty" } else { "round_9mm_live" })) { self.placed(k, at, q); }
    }

    pub fn magazine(&mut self, w: &World, m: &LooseMag, art: &Art) {
        if !w.bodies[m.body as usize].alive { return; }
        let (o, q) = (w.origin(m.body), w.kin[m.body as usize].q);
        if let Some(k) = art.pistol.as_ref().and_then(|a| a.mesh("magazine")) { self.placed(k, o, q); }
        for (r, x, rq) in m.mag.rounds() { self.round(o + q * x, q * rq, r.spent, art); }
    }

    /// Every gun, cartridge and magazine in the world.
    pub fn arms(&mut self, w: &World, art: &Art) {
        for g in &w.guns { self.gun(w, g, art); }
        for m in &w.mags { self.magazine(w, m, art); }
        for r in w.rounds.iter().filter(|r| w.bodies[r.body as usize].alive) { let (x, q) = r.head(w); self.round(x, q, r.spent, art); }
    }

    /// A line that is always on top, `wide` pixels across.
    pub fn line(&mut self, a: V3, b: V3, wide: f64, col: [f64; 3]) {
        let (r, u, f, s) = self.basis();
        let pr = [a, b].map(|p| { let d = p - self.eye; let z = d.dot(f).max(0.01); (self.w as f64 * 0.5 + d.dot(r) / z * s, self.h as f64 * 0.5 - d.dot(u) / z * s) });
        let n = ((pr[1].0 - pr[0].0).abs().max((pr[1].1 - pr[0].1).abs()) as usize).clamp(1, 4000);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let (x, y) = (pr[0].0 + (pr[1].0 - pr[0].0) * t, pr[0].1 + (pr[1].1 - pr[0].1) * t);
            let k = (wide * 0.5).max(0.5);
            for yy in (y - k).max(0.0) as usize..((y + k).max(0.0) as usize + 1).min(self.h) { for xx in (x - k).max(0.0) as usize..((x + k).max(0.0) as usize + 1).min(self.w) {
                for c in 0..3 { self.buf[(yy * self.w + xx) * 3 + c] = (col[c] * 255.0) as u8; }
            } }
        }
    }
}
