//! clip FRAMES.f32 OUT.png [every]: contact sheet of motion frames (70 floats each: root, rotation, joint coordinates), to check retargeting by eye.
use sim::film::*;
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::io::Write;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let raw: Vec<f64> = std::fs::read(&a[1]).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()) as f64).collect();
    let cols: usize = a.get(3).map_or(10, |s| s.parse().unwrap());
    let n = raw.len() / 70;
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let who = std::env::var("WHO").unwrap_or("p01".into());
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let tris: Vec<Vec<[usize; 3]>> = (0..SEGS).map(|s| faces(&def.hulls[NAMES[s]].iter().map(|p| arr(*p)).collect::<Vec<_>>())).collect();
    person::spawn(&mut w, std::sync::Arc::new(def), V3::ZERO, 0.0);
    let (cw, ch) = (260usize, 300usize);
    let rows = n.div_ceil(cols);
    let mut sheet = vec![0u8; cw * cols * ch * rows * 3];
    for i in 0..n {
        let f = &raw[i * 70..(i + 1) * 70];
        let mut p = w.people.pop().unwrap();
        p.place(&mut w, v3(f[0], f[1], f[2]), Q::from_xyzw(f[3], f[4], f[5], f[6]), |j| v3(f[7 + 3 * j], f[8 + 3 * j], f[9 + 3 * j]));
        w.people.push(p);
        let yaw = yaw_of(w.kin[w.people[0].seg[0] as usize].q);
        let c = v3(f[0], 0.85, f[2]);
        let mut film = Film::new(cw, ch, c + rot_y(yaw) * v3(2.6, 0.5, 3.2), c, 0.55);
        film.begin();
        film.person(&w, &w.people[0], &tris);
        for y in 0..ch { let d = (((i / cols) * ch + y) * cw * cols + (i % cols) * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&film.frame()[y * cw * 3..(y + 1) * cw * 3]); }
    }
    let mut ff = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * rows), "-i", "-", &a[2]]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    ff.stdin.take().unwrap().write_all(&sheet).unwrap();
    ff.wait().unwrap();
}
