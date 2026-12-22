//! How often everybody's clothes rest, step gently and step fast: five standing, then a stray of shots and shoves.
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;
fn main() {
    if std::env::var("FTZ").is_ok() { #[allow(deprecated)] unsafe { std::arch::x86_64::_mm_setcsr(std::arch::x86_64::_mm_getcsr() | 0x8040) } }
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    sim::scene::load(&mut w, &serde_json::from_slice(&read("spec/room.json")).unwrap());
    let brain = Brain::read(&read("web/public/assets/brain.bin"));
    for (k, id) in ["shooter", "p01", "p02", "p03", "p04"].iter().enumerate() {
        let d: PersonDef = serde_json::from_slice(&read(&format!("spec/people/{id}.json"))).unwrap();
        let i = person::spawn(&mut w, Arc::new(d), v3(k as f64 * 1.1 - 2.2, 0.0, 0.0), 0.0);
        w.people[i].set_brain(brain.clone());
        if std::env::var("BARE").is_err() { assert!(sim::soft::dress(&mut w, i, &read(&format!("web/public/assets/people/soft/{id}.cage")))); }
    }
    for p in &w.people { for s in &p.soft.as_ref().unwrap().cage().sheets { let n = s.free; println!("{} free {} blends {} folds {:.1} backfolds {:.2} bones {:.1}", s.name, n, s.blends.len(), s.fold_at[n] as f64 / n as f64, s.back[..n].iter().filter(|b| b.folds.is_some()).count() as f64 / n as f64, s.by_weight[..n].iter().map(|w| w.iter().filter(|w| **w > 0.0).count()).sum::<usize>() as f64 / n as f64); } }
    for s in 0..6 {
        let mut n = [[0u32; 2]; 5];
        for _ in 0..6000 {
            w.step();
            for (k, p) in w.people.iter().enumerate() { if let Some(s) = &p.soft { let (rest, since) = s.pace(w.tick); n[k][0] += rest as u32; n[k][1] += (!rest && since <= 1 && w.tick % 5 == 1) as u32; } }
        }
        println!("{s} s  % at rest, steps a second otherwise: {}", n.map(|c| format!("{:3} {:5.0}", c[0] / 60, c[1] as f64 * 6000.0 / (6000 - c[0]).max(1) as f64)).join("  "));
    }
}
