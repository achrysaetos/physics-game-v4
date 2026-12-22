//! skin OUT.jpg WHO TIMES [key=value ...]: the drawn skin of two hands against the drawn pistol. Prints how deep it sinks into the metal
//! and how far pads stay off it, and draws the hands: red where skin is in metal, blue where it is within a millimetre.
//! TIMES: seconds from the shot, as -0.1,0.004,...  view=x,y,z (from the gun)  look=x,y,z  tall=METRES  size=WxH  cols=
//! bunch (red where skin is pushed together)  wave (red where it has moved on its bones since the first picture, full at 2 mm)  cuffs (the simulated sheet of the sleeves too, blue left, green right)  hide (leave out the gun)  plain (skin in its own colour)  stiff (skin as it was before it gave way)
//! Needs the people unpacked: assets/people/build/unpack.mjs into /tmp/people/soft/<id>.
use sim::film::{art::Art, Film};
use sim::gun::{self, field::Field, gunmech};
use sim::math::*;
use sim::person::{self, shooter::{self, Order}, *};
use sim::soft::{bones::*, lanes::*};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

fn floats(p: &str) -> Vec<f32> { std::fs::read(p).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() }

const DIGITS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];

/// Which vertices of the drawn skin hang on which nodes, as the page reads it.
struct Hung { nodes: usize, at: Vec<u16>, node: Vec<[u16; 4]>, share: Vec<[u8; 4]> }
impl Hung {
    fn read(b: &[u8]) -> Hung {
        let n = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
        let head: serde_json::Value = serde_json::from_slice(&b[8..8 + n]).unwrap();
        let raw = |k: &str, wide: usize| { let p = &head["places"][k]; let (at, len) = (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize); &b[8 + n + at..8 + n + at + len * wide] };
        let halves = |k: &str| raw(k, 2).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>();
        Hung {
            nodes: (head["flesh"]["count"].as_u64().unwrap() + head["flesh"]["hide"].as_u64().unwrap()) as usize,
            at: halves("skin.at"), node: halves("skin.node").chunks_exact(4).map(|c| c.try_into().unwrap()).collect(), share: raw("skin.share", 1).chunks_exact(4).map(|c| c.try_into().unwrap()).collect(),
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().find_map(|x| x.strip_prefix(&format!("{k}=")).map(str::to_string));
    let list = |k: &str, d: &str| -> Vec<f64> { get(k).unwrap_or(d.into()).split(',').map(|x| x.parse().unwrap()).collect() };
    let flag = |k: &str| a.iter().any(|x| x == k);
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let who = &a[2];
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 6.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}/spec/people/{who}.json")).unwrap()).unwrap();
    let id = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    w.people[id].set_brain(Brain::read(&std::fs::read(format!("{root}/web/public/assets/brain.bin")).unwrap()));
    let g = gun::add(&mut w, gunmech::AnyGun::loaded(0, 15, 1), v3(0.0, 1.5, 0.5), Q::IDENTITY);
    shooter::arm(&mut w, id, g, &[], Order::at(v3(0.0, get("aim").map_or(1.45, |a| a.parse().unwrap()), 7.0), 1.0));
    let metal = std::fs::read(format!("{root}/web/public/assets/guns/pistol.field")).unwrap();
    w.know(0, &metal);
    let field = Field::read(&metal).unwrap();
    let flesh = std::fs::read(format!("{root}/web/public/assets/people/soft/{who}.flesh")).unwrap();
    if !flag("stiff") { for file in [std::fs::read(format!("{root}/web/public/assets/people/soft/{who}.cage")).unwrap(), flesh.clone()] { assert!(sim::soft::dress(&mut w, id, &file)); } }
    let hung = Hung::read(&flesh);
    let art = Art::load(&format!("{root}/web/public/assets"), &[]);
    let d = format!("/tmp/people/soft/{who}/skin");
    let v: Vec<F3> = floats(&format!("{d}.v")).chunks_exact(3).map(|c| F3::new(c[0], c[1], c[2])).collect();
    let four = |k: &str| floats(&format!("{d}.{k}")).chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect::<Vec<_>>();
    let (bone, weight) = (four("j").iter().map(|j| j.map(|x| x as u32)).collect::<Vec<_>>(), four("w"));
    let tris: Vec<[usize; 3]> = std::fs::read(format!("{d}.t")).unwrap().chunks_exact(12).map(|c| [0, 4, 8].map(|i| u32::from_le_bytes(c[i..i + 4].try_into().unwrap()) as usize)).collect();
    // The hand, or finger and joint, every vertex belongs to most: side * 16, then 0 for the palm or 1 + 3 * finger + joint.
    let part: Vec<Option<usize>> = bone.iter().zip(&weight).map(|(b, w)| { let k = (0..4).max_by(|&i, &j| w[i].total_cmp(&w[j])).unwrap(); match b[k] { 9 => Some(0), 13 => Some(16), b @ 22..=51 => Some((b as usize - 22) / 15 * 16 + 1 + (b as usize - 22) % 15), _ => None } }).collect();
    let mut area = vec![0.0f32; v.len()];
    for t in &tris { let s = (v[t[1]] - v[t[0]]).cross(v[t[2]] - v[t[0]]).len() / 6.0; for &i in t { area[i] += s; } }
    let times: Vec<f64> = a[3].split(',').map(|x| x.parse().unwrap()).collect();
    let size: Vec<usize> = get("size").unwrap_or("600x600".into()).split('x').map(|x| x.parse().unwrap()).collect();
    let cols = list("cols", "3")[0].min(times.len() as f64) as usize;
    let (cw, ch) = (size[0], size[1]);
    let mut sheet = vec![0u8; cw * cols * ch * times.len().div_ceil(cols) * 3];
    let (hz, mut shot, mut lay) = (1.0 / w.rates.h, None, None);
    for (n, t) in times.iter().enumerate() {
        while w.tick < shot.map_or(((1.5 + t.min(0.0)) * hz) as u64, |s| s + (t * hz) as u64) || shot.is_none() && *t >= 0.0 {
            w.people[id].shooter.as_mut().unwrap().order.trigger = w.tick as f64 > 1.5 * hz && shot.is_none();
            w.step();
            if shot.is_none() && w.guns[g].fired > 0 { shot = Some(w.tick); }
        }
        let p = &w.people[id];
        let bones = Skeleton::of(&Joints::of(&p.def), p, &w, true);
        let mut sent = vec![];
        let clock = std::time::Instant::now();
        sim::soft::show(p, &w, true, &mut sent);
        let took = clock.elapsed();
        let nodes = &sent[1..];
        let cloth = nodes.len() / 4 - if flag("stiff") { nodes.len() / 4 } else { hung.nodes };
        let part16 = |i: usize, k: usize| { let w = nodes[4 * (cloth + i) + k / 2].to_bits(); ((w >> (16 * (k % 2))) as i16) as f32 / 32767.0 };
        let mut moved = v.clone();
        let mut bunch = vec![0.0f32; v.len()];
        if !flag("stiff") { for (n, &i) in hung.at.iter().enumerate() {
            let sum = |from: usize| { let mut s = F3::ZERO; for (node, share) in hung.node[n].iter().zip(hung.share[n]) { if share > 0 { s += F3::new(part16(*node as usize, from), part16(*node as usize, from + 1), part16(*node as usize, from + 2)) * (share as f32 / 255.0); } } s };
            moved[i as usize] = v[i as usize] + sum(0) * sim::soft::REACH;
            bunch[i as usize] = hung.node[n].iter().zip(hung.share[n]).map(|(node, share)| { let k = *node as usize; part16(k, 3).hypot(part16(k, 7)) * share as f32 / 255.0 }).sum();
        } }
        let at: Vec<F3> = (0..v.len()).map(|i| Frame::blend(&bones.frames, &bone[i], &weight[i]).point(moved[i])).collect();
        // How far the skin has come from where it lay in the first picture, beyond what its bones do.
        let off: Vec<F3> = (0..v.len()).map(|i| moved[i] - v[i]).collect();
        let first = lay.get_or_insert_with(|| off.clone());
        for (side, name) in ["left", "right"].iter().enumerate() {
            let arm = |i: usize| { let k = (0..4).max_by(|&p, &q| weight[i][p].total_cmp(&weight[i][q])).unwrap(); bone[i][k] == [8, 12][side] || bone[i][k] == [52 + 2 + 1, 52 + 2 + 5][side] };
            let show = |what: &str, on: &dyn Fn(usize) -> bool| { let mut d: Vec<f32> = (0..v.len()).filter(|&i| on(i)).map(|i| (off[i] - first[i]).len() * 1e3).collect(); d.sort_by(f32::total_cmp); if !d.is_empty() { print!("  {name} {what} {:.2} {:.2}", d[d.len() / 2], d[d.len() * 99 / 100]); } };
            show("fingers", &|i| part[i].is_some_and(|p| p / 16 == side && p % 16 > 0));
            show("hand", &|i| part[i] == Some(16 * side));
            show("arm", &arm);
        }
        println!("  mm (middle, most)");
        let metal = w.guns[g].metal(&w, &field);
        let gap: Vec<Option<(f32, F3)>> = (0..v.len()).map(|i| part[i].and_then(|_| metal.gap(at[i], 1.0))).collect();
        let pose = w.guns[g].pose(&w);
        println!("{t:.4} s after the shot, gun at {:.4?}, laid in {took:.1?}", pose.translation.to_array());
        for side in 0..2 {
            for f in 0..6 {
                let mine = |i: &usize| part[*i].is_some_and(|p| p / 16 == side && if f == 0 { p % 16 == 0 } else { p % 16 != 0 && (p % 16 - 1) / 3 == f - 1 });
                let all: Vec<usize> = (0..v.len()).filter(mine).collect();
                let of = |lo: f32, hi: f32| all.iter().filter(|&&i| gap[i].is_some_and(|g| g.0 >= lo && g.0 < hi)).map(|&i| area[i]).sum::<f32>() * 1e4;
                let low = all.iter().filter_map(|&i| Some((gap[i]?.0, i))).min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((d, i)) = low else { println!("   {} {:7} off the gun", ["left ", "right"][side], if f == 0 { "palm" } else { DIGITS[f - 1] }); continue };
                let x = pose.inverse_transform_point(at[i].into()) * 1e3;
                println!("   {} {:7} deepest {:5.1} mm at [{:4.0} {:5.0} {:5.0}] | cm2 deeper than 3 mm {:4.1}, 1 to 3 mm {:4.1}, touching {:4.1}, 1 to 3 mm off {:4.1}", ["left ", "right"][side], if f == 0 { "palm" } else { DIGITS[f - 1] }, -d * 1e3, x.x, x.y, x.z, of(-1.0, -0.003), of(-0.003, -0.001), of(-0.001, 0.001), of(0.001, 0.003));
            }
        }
        let (view, look) = (list("view", "0.5,0.12,0.05"), list("look", "0,-0.05,-0.03"));
        let c = pose.transform_point(v3(look[0], look[1], look[2]));
        let fov = 0.3;
        let to = (pose.rotation * v3(view[0], view[1], view[2])).normalize();
        let mut film = Film::new(cw, ch, c + to * (list("tall", "0.2")[0] / (2.0 * libm::tan(fov * 0.5))), c, fov);
        film.begin();
        let mut nrm = vec![V3::ZERO; at.len()];
        for t in &tris { let [a, b, c] = t.map(|i| V3::from(at[i])); let x = (b - a).cross(c - a); for i in *t { nrm[i] += x; } }
        let l_ = (to * 0.5 + V3::Y * 0.6 + to.cross(V3::Y).normalize() * 0.9).normalize();
        for t in tris.iter().filter(|t| t.iter().any(|&i| part[i].is_some())) {
            let n: V3 = t.iter().map(|&i| nrm[i]).sum::<V3>().normalize_or_zero();
            let g = t.iter().map(|&i| gap[i].map_or(0.007, |g| g.0)).sum::<f32>() / 3.0;
            let col = if flag("wave") { let k = (t.iter().map(|&i| (off[i] - lay.as_ref().unwrap()[i]).len()).sum::<f32>() / 3.0 / 0.002).min(1.0) as f64; [0.85, 0.75 - 0.7 * k, 0.7 - 0.65 * k] } else if flag("bunch") { let k = (t.iter().map(|&i| bunch[i]).sum::<f32>() / 3.0 * 5.0).min(1.0) as f64; [0.85, 0.75 - 0.7 * k, 0.7 - 0.65 * k] } else if flag("plain") { [0.8, 0.6, 0.5] } else if g < -0.0002 { let k = (-g / 0.005).min(1.0) as f64; [0.9, 0.55 * (1.0 - k), 0.4 * (1.0 - k)] } else if g < 0.001 { [0.45, 0.55, 0.9] } else { [0.8, 0.68, 0.6] };
            let s = 0.25 + 0.8 * n.dot(l_).max(0.0) + 0.15 * n.dot(to).max(0.0);
            film.tri(t.map(|i| at[i].into()), col.map(|c| c * s), false, 0.0);
        }
        if let (true, Some(soft)) = (flag("cuffs"), &p.soft) { for (l, sheet) in soft.layers.iter().zip(&soft.cage.sheets) {
            if l.node.is_empty() { println!("   cloth asleep"); continue; }
            for t in sheet.tri.iter().filter(|t| t.iter().all(|&i| (i as usize) < sheet.held)) {
                let q = t.map(|i| V3::from(l.node[i as usize].aim + l.node[i as usize].off));
                let col = match sheet.bone[t[0] as usize][0] { 8 | 9 | 55 | 22..=36 => [0.3, 0.4, 0.9], 12 | 13 | 59 | 37..=51 => [0.3, 0.8, 0.3], _ => continue };
                let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero();
                film.tri(q, col.map(|c| c * (0.3 + 0.7 * n.dot(l_).abs())), false, 0.0);
            }
        } }
        if !flag("hide") { film.gun(&w, &w.guns[g], &art); }
        let px = film.frame();
        for y in 0..ch { let d = ((n / cols * ch + y) * cw * cols + n % cols * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&px[y * cw * 3..(y + 1) * cw * 3]); }
    }
    let mut o = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * times.len().div_ceil(cols)), "-i", "-", "-q:v", "3", &a[1]]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    o.stdin.take().unwrap().write_all(&sheet).unwrap();
    o.wait().unwrap();
}
