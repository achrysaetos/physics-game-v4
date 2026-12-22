//! How often everybody's clothes rest and step: "quiet" is five standing, "panic" the same under fire, "floor" ten going limp. BARE=1 leaves the clothes stiff.
use sim::math::*;
use sim::person::{self, *};
use sim::play::{Input, Play};
use sim::world::*;
use std::sync::Arc;
fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}{p}")).unwrap();
    let what = std::env::args().nth(1).unwrap_or("quiet".into());
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    let room: serde_json::Value = serde_json::from_slice(&read("spec/room.json")).unwrap();
    sim::scene::load(&mut w, &serde_json::from_value(room.clone()).unwrap());
    let brain = Brain::read(&read("web/public/assets/brain.bin"));
    let spot = |v: &serde_json::Value| (v3(v["pos"][0].as_f64().unwrap(), v["pos"][1].as_f64().unwrap(), v["pos"][2].as_f64().unwrap()), v["yaw"].as_f64().unwrap());
    let spawns = &room["spawns"];
    let cast: Vec<(String, V3, f64)> = if what == "floor" { (0..10).map(|i| (format!("p0{}", i % 4 + 1), v3(-3.5 + (i % 5) as f64 * 1.3, 0.0, -1.6 + (i / 5) as f64 * 1.6), i as f64)).collect() } else {
        (0..5).map(|k| { let (p, y) = spot(if k == 0 { &spawns["shooter"] } else { &spawns["people"][k - 1] }); (if k == 0 { "shooter".into() } else { format!("p0{k}") }, p, y) }).collect()
    };
    for (id, at, yaw) in &cast {
        let d: PersonDef = serde_json::from_slice(&read(&format!("spec/people/{id}.json"))).unwrap();
        let i = person::spawn(&mut w, Arc::new(d), *at, *yaw);
        w.people[i].set_brain(brain.clone());
        if std::env::var("BARE").is_err() { assert!(sim::soft::dress(&mut w, i, &read(&format!("web/public/assets/people/soft/{id}.cage")))); }
        if what == "floor" { let mut b = w.people[i].clone(); b.set_tone(&mut w, 0.0); w.people[i] = b; }
    }
    if what == "panic" {
        use sim::gun::{self, gunmech::AnyGun};
        let c = w.people[0].seg[CHEST] as usize;
        let (at, q) = (w.origin(c as u32) + w.kin[c].q * V3::Z * 0.5, w.kin[c].q);
        let g = gun::add(&mut w, AnyGun::loaded(0, 15, 1), at, q);
        person::shooter::arm(&mut w, 0, g, &[], person::shooter::Order::at(at + q * v3(0.0, -0.3, 6.0), 0.0));
    }
    if what != "floor" { for _ in 0..7200 { w.step(); } }
    let mut p = Play::new(w);
    let t = std::time::Instant::now();
    for s in 0..if what == "quiet" { 4 } else { 8 } {
        let mut n = [[0u32; 2]; 10];
        for k in 0..60 {
            let k = s * 60 + k;
            if what == "panic" {
                p.input(Input { kind: 2, a: [0.0, 5.6, 1.5, if k < 120 { -1.3 } else { -0.2 }, 1.0, 0.0, 0.0, 0.0] });
                for on in [30, 50, 90, 110, 130, 150] { for (at, x) in [(on, 1.0), (on + 6, 0.0)] { if k == at { p.input(Input { kind: 3, a: [0.0, x, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }); } } }
            }
            for _ in 0..100 {
                p.run(1);
                for (k, q) in p.world.people.iter().enumerate() { if let Some(s) = &q.soft { let (rest, since) = s.pace(p.world.tick); n[k][0] += rest as u32; n[k][1] += (!rest && since <= 1 && p.world.tick % 5 == 1) as u32; } }
            }
        }
        println!("{s} s  % at rest, steps a second otherwise: {}", n[..cast.len()].iter().map(|c| format!("{:3} {:5.0}", c[0] / 60, c[1] as f64 * 6000.0 / (6000 - c[0]).max(1) as f64)).collect::<Vec<_>>().join("  "));
    }
    println!("{:.1} ms a picture", t.elapsed().as_secs_f64() * 1e3 / 60.0 / if what == "quiet" { 4.0 } else { 8.0 });
}
