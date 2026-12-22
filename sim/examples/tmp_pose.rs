use sim::math::*;
use sim::person::{*, shooter::*, hands::NUM};
use sim::world::*;
use std::sync::Arc;
fn main() {
    let root = env!("CARGO_MANIFEST_DIR");
    let secs: f64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}/../spec/people/p01.json")).unwrap()).unwrap();
    let id = sim::person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    let s = Arc::new(gunmech::Spec::pistol());
    let mech = gunmech::Pistol::new(s.clone(), 1);
    let g = sim::gun::add(&mut w, mech, v3(0.0, 1.5, 0.5), Q::IDENTITY);
    let mags: Vec<usize> = (0..2).map(|n| { sim::gun::add_magazine(&mut w, s.clone(), gunmech::Magazine::loaded(&s, 16, 5 + n), v3(1.0 + n as f64, 0.5, 0.0), Q::IDENTITY); n as usize }).collect();
    sim::person::shooter::arm(&mut w, id, g, &mags, Order::at(v3(0.0, 1.5, 10.0), 1.0));
    // name, low, high
    let names = [("WX", -0.2, 0.08), ("WY", -0.22, 0.08), ("WZ", 0.5, 0.85), ("WP", 0.2, 0.9), ("WR", 0.2, 1.4), ("WT", -0.1, 0.6), ("HA", -1.2, 0.8), ("HB", 0.6, 1.6), ("SA", -1.5, 1.5), ("PA", -1.6, 1.6), ("PB", -0.6, 0.6), ("EK", 10.0, 90.0), ("ER", 0.17, 0.32), ("EO", 0.0, 1.0), ("EB", -0.5, 1.0)];
    let best = std::sync::Mutex::new((f64::MAX, vec![0.0; names.len()]));
    let t0 = std::time::Instant::now();
    std::thread::scope(|sc| for k in 0..4 { let (w, best) = (w.clone(), &best); sc.spawn(move || {
        let p = &w.people[id];
        let mut s = p.shooter.clone().unwrap();
        let mut rng = Rng::new(77 + k);
        while t0.elapsed().as_secs_f64() < secs {
            let (b, from) = best.lock().unwrap().clone();
            let wide = if b > 1e8 || rng.f() < 0.3 { 1.0 } else { 0.25 * rng.f().powi(2) };
            let x: Vec<f64> = names.iter().zip(&from).map(|(n, f)| if wide == 1.0 { n.1 + (n.2 - n.1) * rng.f() } else { (f + (n.2 - n.1) * wide * rng.normal()).clamp(n.1, n.2) }).collect();
            NUM.with(|n| { let mut n = n.borrow_mut(); for (a, v) in names.iter().zip(&x) { n.insert(a.0.into(), *v); } });
            let c = s.probe(p, &w, false) + ((x[5] - 0.05) / 0.2).powi(2) + ((x[2] - 0.72) / 0.08).powi(2) + ((x[4] - 0.6) / 0.3).powi(2) + ((x[3] - 0.45) / 0.2).powi(2) + (x[0] / 0.1).powi(2) + ((x[1] + 0.04) / 0.08).powi(2);
            let mut b = best.lock().unwrap();
            if c < b.0 { *b = (c, x); }
        }
    }); });
    let (c, x) = best.into_inner().unwrap();
    println!("cost {c:.1}: {}", names.iter().zip(&x).map(|(n, x)| format!("{}={x:.3}", n.0)).collect::<Vec<_>>().join(" "));
    NUM.with(|n| { let mut n = n.borrow_mut(); for (a, v) in names.iter().zip(&x) { n.insert(a.0.into(), *v); } });
    let p = &w.people[id];
    p.shooter.clone().unwrap().probe(p, &w, true);
}
