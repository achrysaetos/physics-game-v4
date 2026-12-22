//! soft OUT.jpg FROM TO [key=value ...]: clothes in motion, drawn plainly and fast, a sheet of n pictures (default 12).
//! people=x,z,yaw,id[,limp[,height]];...  armed (the first)  aim=METRES above its chest (or target=x,y,z: the pistol comes up at 0 s, like in a take)  shots=t;...  shoves=t,person,seg,jx,jy,jz;...  walk=t,person,vx,vz,heading,crouch;...  brain=FILE
//! on=person,segment (what the camera follows)  far=METRES  yaw=  tilt=  tall=METRES of the picture  cols=  size=WxH  hard (without the cloth)  cull (only faces turned to the camera, like the game)
//! Needs the people unpacked: assets/people/build/unpack.mjs into /tmp/people/soft/<id>.
use sim::film::Film;
use sim::math::*;
use sim::person::{self, *};
use sim::play::{Input, Play};
use sim::scene;
use sim::soft::{bones::*, cage::*, lanes::*};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

struct Mesh { name: String, v: Vec<F3>, t: Vec<[u32; 3]>, bone: Vec<[u32; 4]>, weight: Vec<[f32; 4]>, folds: Vec<Vec<F3>>, sheet: Option<(usize, Vec<[u16; 8]>, Vec<[u8; 8]>)>, col: [f64; 3] }

fn floats(p: &str) -> Vec<f32> { std::fs::read(p).unwrap_or_default().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() }

type Person = (Vec<Mesh>, Cage);

/// Sleeves go with the forearm, not with the hand: WRIST in assets/people/build/soft.py.
fn wrist(b: u32) -> u32 { match b as usize { HAND_L | 22..=36 => 8, HAND_R | 37..=51 => 12, _ => b } }

fn load(root: &str, id: &str) -> (Vec<Mesh>, Vec<u8>, Vec<u8>) {
    let d = format!("/tmp/people/soft/{id}");
    let hang = std::fs::read(format!("{root}web/public/assets/people/soft/{id}.hang")).unwrap();
    let n = u32::from_le_bytes(hang[4..8].try_into().unwrap()) as usize;
    let head: serde_json::Value = serde_json::from_slice(&hang[8..8 + n]).unwrap();
    let body = &hang[8 + n..];
    let raw = |k: &str, size: usize| { let p = &head["places"][k]; let (a, l) = (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize); &body[a..a + l * size] };
    let mut out = vec![];
    for (name, col) in [("skin", [0.8, 0.6, 0.5]), ("legs", [0.35, 0.42, 0.55]), ("top", [0.62, 0.64, 0.58]), ("vest", [0.2, 0.2, 0.22]), ("boots", [0.3, 0.22, 0.16]), ("hair", [0.2, 0.15, 0.1])] {
        let v: Vec<F3> = floats(&format!("{d}/{name}.v")).chunks_exact(3).map(|c| F3::new(c[0], c[1], c[2])).collect();
        if v.is_empty() { continue; }
        let four = |k: &str| floats(&format!("{d}/{name}.{k}")).chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect::<Vec<_>>();
        let t = std::fs::read(format!("{d}/{name}.t")).unwrap().chunks_exact(12).map(|c| [0, 4, 8].map(|i| u32::from_le_bytes(c[i..i + 4].try_into().unwrap()))).collect();
        let cloth = name == "top" || name == "legs";
        let folds = if cloth { (0..TARGETS).map(|k| floats(&format!("{d}/{name}.p{k}")).chunks_exact(3).map(|c| F3::new(c[0], c[1], c[2]) * 0.25).collect()).collect() } else { vec![] };
        let sheet = head["sheets"].as_array().unwrap().iter().position(|s| s["mesh"] == name).map(|k| (k,
            raw(&format!("{k}.node"), 2).chunks_exact(16).map(|c| std::array::from_fn(|i| u16::from_le_bytes([c[2 * i], c[2 * i + 1]]))).collect(),
            raw(&format!("{k}.weight"), 1).chunks_exact(8).map(|c| c.try_into().unwrap()).collect()));
        out.push(Mesh { name: name.into(), t, bone: four("j").iter().map(|j| j.map(|x| if cloth { wrist(x as u32) } else { x as u32 })).collect(), weight: four("w"), v, folds, sheet, col });
    }
    // Skin hangs on the nodes after those of the clothes: the bytes are laid out like a page reads them.
    let flesh = std::fs::read(format!("{root}web/public/assets/people/soft/{id}.flesh")).unwrap();
    let n = u32::from_le_bytes(flesh[4..8].try_into().unwrap()) as usize;
    let of: serde_json::Value = serde_json::from_slice(&flesh[8..8 + n]).unwrap();
    let raw = |k: &str, size: usize| { let p = &of["places"][k]; let (a, l) = (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize); &flesh[8 + n + a..8 + n + a + l * size] };
    if let Some(skin) = out.iter_mut().find(|m| m.name == "skin") {
        let (mut node, mut weight) = (vec![[0u16; 8]; skin.v.len()], vec![[0u8; 8]; skin.v.len()]);
        for ((at, on), share) in raw("skin.at", 2).chunks_exact(2).zip(raw("skin.node", 2).chunks_exact(8)).zip(raw("skin.share", 1).chunks_exact(4)) {
            let v = u16::from_le_bytes([at[0], at[1]]) as usize;
            for k in 0..4 { node[v][k] = u16::from_le_bytes([on[2 * k], on[2 * k + 1]]); weight[v][k] = share[k]; }
        }
        skin.sheet = Some((usize::MAX, node, weight));
    }
    (out, std::fs::read(format!("{root}web/public/assets/people/soft/{id}.cage")).unwrap(), flesh)
}

/// How far the shirt is under the trousers.
fn bite(t: f64, legs: &(&str, Vec<V3>, Vec<V3>), top: &(&str, Vec<V3>, Vec<V3>)) {
    let mut deep: Vec<(f64, V3)> = vec![];
    for x in &top.1 {
        let (i, d) = legs.1.iter().enumerate().map(|(i, y)| (i, (*y - *x).length_squared())).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        if d > 0.0036 { continue; }
        let k = (*x - legs.1[i]).dot(legs.2[i]);
        if k < 0.002 { deep.push((-k, *x)); }
    }
    deep.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("{t:.2} s: {} of {} points of the shirt under the trousers, deepest {:.1} cm, a tenth {:.1}", deep.len(), top.1.len(), deep.first().map_or(0.0, |x| x.0 * 100.0), deep.get(deep.len() / 10).map_or(0.0, |x| x.0 * 100.0));
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().find_map(|x| x.strip_prefix(&format!("{k}=")).map(str::to_string));
    let num = |k: &str, d: f64| get(k).map_or(d, |v| v.parse().unwrap());
    let flag = |k: &str| a.iter().any(|x| x == k);
    let f = |s: &String| s.parse::<f64>().unwrap();
    let rows = |k: &str| get(k).map_or(vec![], |v| v.split(';').map(|r| r.split(',').map(str::to_string).collect::<Vec<_>>()).collect());
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}spec/{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("materials.json")).unwrap());
    scene::load(&mut w, &serde_json::from_slice(&read("room.json")).unwrap());
    let brain = (!flag("untaught")).then(|| Brain::read(&std::fs::read(format!("{root}web/public/assets/brain.bin")).unwrap()).unwrap());
    let mut meshes: Vec<Person> = vec![];
    for r in rows("people") {
        let d: PersonDef = serde_json::from_slice(&read(&format!("people/{}.json", r[3]))).unwrap();
        let i = person::spawn(&mut w, Arc::new(d), v3(f(&r[0]), r.get(5).map_or(0.0, f), f(&r[1])), f(&r[2]));
        w.people[i].set_brain(brain.clone());
        if r.get(4).map_or(false, |l| l == "1") { let mut b = w.people[i].clone(); b.set_tone(&mut w, 0.0); w.people[i] = b; }
        let (m, cage, flesh) = load(root, &r[3]);
        assert!(flag("hard") || sim::soft::dress(&mut w, i, &cage) && sim::soft::dress(&mut w, i, &flesh), "cage");
        meshes.push((m, Cage::read(&cage).unwrap()));
    }
    let h = w.rates.h;
    if flag("armed") {
        use sim::gun::{self, gunmech::AnyGun};
        w.know(0, &std::fs::read(format!("{root}web/public/assets/guns/pistol.field")).unwrap());
        if !rows("target").is_empty() { sim::play::arm(&mut w, 0, 15, 0); }
        else {
        let c = w.people[0].seg[CHEST] as usize;
        let at = w.origin(c as u32) + w.kin[c].q * V3::Z * 0.5;
        let q = w.kin[c].q;
        let g = gun::add(&mut w, AnyGun::loaded(0, 15, 1), at, q);
        let ahead = at + q * v3(0.0, num("aim", 0.05), 6.0);
        let spares = [1, 2].map(|n| { gun::add_magazine(&mut w, gun::gunmech::AnyMagazine::loaded(0, 15, n), at, Q::IDENTITY); w.mags.len() - 1 });
        person::shooter::arm(&mut w, 0, g, &spares, person::shooter::Order::at(ahead, 1.0));
        }
    }
    let t0 = std::time::Instant::now();
    for _ in 0..(num("settle", 1.2) / h) as u64 { w.step(); }
    let settle = t0.elapsed().as_secs_f64();
    let mut acts: Vec<(f64, Input)> = vec![];
    for r in rows("shots") { let t = f(&r[0]); acts.push((t, Input { kind: 3, a: [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] })); acts.push((t + 0.12, Input { kind: 3, a: [0.0; 8] })); }
    for r in rows("shoves") { let v: Vec<f64> = r.iter().map(f).collect(); let b = w.people[v[1] as usize].seg[v[2] as usize]; let x = w.kin[b as usize].x; acts.push((v[0], Input { kind: 9, a: [b as f64, x.x, x.y, x.z, v[3], v[4], v[5], 0.0] })); }
    for r in rows("walk") { let v: Vec<f64> = r.iter().map(f).collect(); acts.push((v[0], Input { kind: 1, a: [v[1], v[2], v[3], v[4], v[5], 0.0, 0.0, 0.0] })); }
    if let Some(r) = rows("target").first() { acts.push((0.0, Input { kind: 2, a: [0.0, f(&r[0]), f(&r[1]), f(&r[2]), 1.0, 0.0, 0.0, 0.0] })); }
    acts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (from, to) = (f(&a[2]), f(&a[3]));
    let n = num("n", 12.0) as usize;
    let cols = (num("cols", 6.0) as usize).min(n);
    let size: Vec<usize> = get("size").unwrap_or("400x500".into()).split('x').map(|x| x.parse().unwrap()).collect();
    let (cw, ch) = (size[0], size[1]);
    let on: Vec<usize> = get("on").unwrap_or("0,3".into()).split(',').map(|x| x.parse().unwrap()).collect();
    let (yaw, tilt, tall) = (num("yaw", 0.6), num("tilt", 0.1), num("tall", 1.2));
    let fov: f64 = 0.25;
    let far = tall / (2.0 * libm::tan(fov * 0.5));
    let mut p = Play::new(w);
    let begun = p.world.tick;
    let mut sheet = vec![0u8; cw * cols * ch * n.div_ceil(cols) * 3];
    let (mut cost, mut ticks) = (0.0, 0u64);
    let mut look: Option<V3> = None;
    let mut art = None;
    for k in 0..n {
        let t = from + (to - from) * k as f64 / (n - 1).max(1) as f64;
        let goal = begun + (t / h).round() as u64;
        let t1 = std::time::Instant::now();
        while p.world.tick < goal {
            while acts.first().map_or(false, |x| (x.0 / h) as u64 <= p.world.tick - begun) { let x = acts.remove(0).1; p.input(x); }
            p.run(1);
            ticks += 1;
        }
        cost += t1.elapsed().as_secs_f64();
        let w = &p.world;
        let q = &w.people[on[0]];
        let mid = w.origin(q.seg[on[1]]);
        let c = if flag("fixed") { *look.get_or_insert(mid) } else { mid } + v3(num("dx", 0.0), num("dy", 0.0), num("dz", 0.0));
        let eye = c + v3(sin(yaw) * cos(tilt), sin(tilt), cos(yaw) * cos(tilt)) * far;
        let mut film = Film::new(cw, ch, eye, c, fov);
        film.begin();
        let l = v3(num("lx", 0.55), num("ly", 0.55), num("lz", 0.6)).normalize();
        for (q, (meshes, cage)) in w.people.iter().zip(&meshes) {
            let bones = Skeleton::of(&Joints::of(&q.def), q, w, true);
            let mut view = vec![];
            sim::soft::show(q, w, true, &mut view);
            let nodes: Vec<[f32; 8]> = view.get(1..).unwrap_or(&[]).chunks_exact(4).map(|c| { let mut o = [0.0; 8]; for i in 0..4 { let b = c[i].to_bits(); o[2 * i] = (b as u16 as i16) as f32 / 32767.0; o[2 * i + 1] = ((b >> 16) as u16 as i16) as f32 / 32767.0; } o }).collect();
            let mut base = 0;
            let mut starts = vec![];
            if let Some(s) = &q.soft { for l in &s.cage.sheets { starts.push(base); base += l.rest.len(); } }
            let flesh = base..nodes.len();
            let mut worn: Vec<(&str, Vec<V3>, Vec<V3>)> = vec![];
            for m in meshes {
                let folds = m.sheet.as_ref().and_then(|k| cage.sheets.get(k.0)?.drive.as_ref()).map(|d| fold_weights(d, &bones.turns)).unwrap_or_default();
                let mut top = 0.0f32;
                let at: Vec<V3> = (0..m.v.len()).map(|i| {
                    let mut x = m.v[i];
                    let left = { let t = ((x.x() + 0.03) / 0.06).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
                    for (k, f) in m.folds.iter().enumerate() { if f.is_empty() { continue; } let w = folds[1][k] + (folds[0][k] - folds[1][k]) * left; x += f[i] * w; }
                    if let (Some((k, node, weight)), false) = (&m.sheet, nodes.is_empty()) {
                        let mut d = F3::ZERO;
                        let from = starts.get(*k).copied().unwrap_or(flesh.start);
                        if weight[i][0] > 0 && (from < flesh.start || !flesh.is_empty()) { for j in 0..8 { let o = nodes[from + node[i][j] as usize]; d += F3::new(o[0], o[1], o[2]) * (sim::soft::REACH * weight[i][j] as f32 / 255.0); } }
                        top = top.max(d.len());
                        x += d;
                    }
                    Frame::blend(&bones.frames, &m.bone[i], &m.weight[i]).point(x).into()
                }).collect();
                let mut nrm = vec![V3::ZERO; at.len()];
                for t in &m.t { let [a, b, c] = t.map(|i| i as usize); let x = (at[b] - at[a]).cross(at[c] - at[a]); for i in [a, b, c] { nrm[i] += x; } }
                for t in &m.t {
                    let n: V3 = t.iter().map(|&i| nrm[i as usize]).sum::<V3>().normalize_or_zero();
                    let v = t.map(|i| at[i as usize]);
                    if flag("cull") && (v[1] - v[0]).cross(v[2] - v[0]).dot(eye - v[0]) < 0.0 { continue; }
                    let s = 0.22 + 0.85 * n.dot(l).max(0.0) + 0.12 * n.dot(v3(-0.8, 0.2, 0.2)).max(0.0);
                    film.tri(v, m.col.map(|c| c * s), false, 0.0);
                }
                if flag("bite") && (m.name == "legs" || m.name == "top") { worn.push((m.name.as_str(), at.clone(), nrm.iter().map(|n| n.normalize_or_zero()).collect())); }
                if top > 0.0 && flag("tell") { print!("{} {:.1} cm  ", m.name, top * 100.0); }
            }
            if let [a, b] = &worn[..] { let (legs, top) = if a.0 == "legs" { (a, b) } else { (b, a) }; bite(t, legs, top); }
            if let (Some(s), Some(f), true) = (&q.soft, &q.flesh, flag("tell")) { println!("{t:.3} s {}, flesh of face and arms {:.1?} mm, belly and thighs {:.1?}", s.tell(), f.stir().map(|x| x * 1e3), s.shaken().map(|x| x * 1e3)); }
        }
        for g in &w.guns { film.gun(w, g, art.get_or_insert_with(|| sim::film::art::Art::load(&format!("{root}web/public/assets"), &[]))); }
        let px = film.frame();
        for y in 0..ch { let d = ((k / cols * ch + y) * cw * cols + k % cols * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&px[y * cw * 3..(y + 1) * cw * 3]); }
    }
    let _ = draped;
    println!("settling {settle:.1} s, then {:.2} ms a picture of 1/60 s", cost / (ticks as f64 * h * 60.0).max(1e-9) * 1000.0);
    let mut o = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * n.div_ceil(cols)), "-i", "-", "-q:v", "3", &a[1]]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    o.stdin.take().unwrap().write_all(&sheet).unwrap();
    o.wait().unwrap();
}
