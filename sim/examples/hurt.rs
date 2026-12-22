//! hurt OUT.jpg SEG DX DY [seconds] [person]: a standing person is shot in one segment from the front; a sheet of 24 pictures.
use sim::damage::Muzzle;
use sim::film::{art::Art, Film};
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: f64| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let who = a.get(6).cloned().unwrap_or("p01".into());
    let root = env!("CARGO_MANIFEST_DIR");
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 6.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}/../spec/people/{who}.json")).unwrap()).unwrap();
    let id = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    let hz = 1.0 / w.rates.h;
    for _ in 0..(1.0 * hz) as u64 { w.step(); }
    let seg = n(2, 3.0) as usize;
    let at = w.kin[w.people[id].seg[seg] as usize].x + v3(n(3, 0.0), n(4, 0.0), 0.0);
    let from = v3(0.3, 1.5, 8.0);
    let dir = (at - from).normalize();
    w.fire(&Muzzle { kind: failure::Kind::Nine, gun: 0, dt: 0.0, pos: from, dir, vel: dir * 360.0, gas_mass: 0.35e-3, gas_pressure: 35e6, gas_temperature: 1400.0 });
    let (cw, ch, cols, rows) = (360usize, 480usize, 8usize, 3usize);
    let art = Art::load(&format!("{root}/../web/public/assets"), &["p01"]);
    let every = (n(5, 3.0) * hz / (cols * rows) as f64) as u64;
    let mut sheet = vec![0u8; cw * cols * ch * rows * 3];
    for k in 0..cols * rows {
        let p = w.people[id].clone();
        let o = w.origin(p.seg[0]);
        let mut f = Film::new(cw, ch, v3(o.x + 1.8, 1.4, o.z + 2.6), v3(o.x, 0.85, o.z), 0.72);
        f.begin();
        f.body(&w, &p, &art, &[]);
        let px = f.frame();
        for y in 0..ch { let d = ((k / cols * ch + y) * cw * cols + k % cols * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&px[y * cw * 3..(y + 1) * cw * 3]); }
        for _ in 0..every { w.step(); }
        let d = w.people[id].instinct.as_ref().unwrap();
        println!("{:.2} s {}", (k + 1) as f64 * every as f64 / hz, d.tell(&w.people[id], &w));
    }
    for (t, x) in &w.people[id].harm.record { println!("wound at {:.4} s: segment {} energy {:.0} J depth {:.3} m pain {:.2} flow {:.0} mL/min, {:?}", *t as f64 / hz, NAMES[x.segment], x.energy, x.depth, x.pain, x.flow, x.vitals); }
    let mut o = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * rows), "-i", "-", "-q:v", "3", &a[1]]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    o.stdin.take().unwrap().write_all(&sheet).unwrap();
    o.wait().unwrap();
}
