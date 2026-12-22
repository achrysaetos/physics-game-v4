//! limp WHO yaw seconds: drops an unconscious person and prints what keeps moving.
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{}.json", env!("CARGO_MANIFEST_DIR"), a[1])).unwrap()).unwrap();
    person::spawn(&mut w, std::sync::Arc::new(d), V3::ZERO, a[2].parse().unwrap());
    let mut p = w.people[0].clone();
    p.set_tone(&mut w, 0.0);
    w.people[0] = p;
    let end: f64 = a[3].parse().unwrap();
    for i in 0..(end * 6000.0) as usize {
        w.step();
        if i % 1500 == 1499 {
            let p = &w.people[0];
            let mut v: Vec<(f64, f64, usize)> = (0..SEGS).map(|s| { let k = &w.kin[p.seg[s] as usize]; (k.v.length() * 1e3, k.w.length(), s) }).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            let awake = p.seg.iter().filter(|&&b| w.bodies[b as usize].awake).count();
            println!("{:.2} awake {awake} {}", (i + 1) as f64 / 6000.0, v[..5].iter().map(|x| format!("{} {:.2} mm/s {:.3}", NAMES[x.2], x.0, x.1)).collect::<Vec<_>>().join(" | "));
            if awake == 0 { break; }
        }
    }
    let p = &w.people[0];
    for s in 1..SEGS { let j = &w.joints[p.joint[s - 1] as usize]; let out: Vec<String> = (0..3).filter(|&x| j.c[x] < j.lo[x] || j.c[x] > j.hi[x]).map(|x| format!("{x}: {:.2} of {:.2}..{:.2}", j.c[x], j.lo[x], j.hi[x])).collect(); if !out.is_empty() { println!("{} past limit {}", NAMES[s], out.join(", ")); } }
    for q in w.active.iter().map(|&q| &w.pairs[q as usize]) { if q.touching { let n = |b: u32| if b >= p.seg[0] { NAMES[(b - p.seg[0]) as usize] } else { "floor" }; println!("{} on {}: {:.0} N, {} points", n(q.b), n(q.a), q.load() / w.rates.h, q.pts.len()); } }
}
