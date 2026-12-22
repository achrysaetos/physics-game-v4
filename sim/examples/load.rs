//! load [quiet|panic] [SECONDS]: what the browser is asked to do in `web/tools/speed.mjs`, natively, for a profiler. Prints ms a picture and the world's hash.
use sim::math::*; use sim::person::{self, *}; use sim::play::{Input, Play}; use sim::scene; use sim::world::*; use std::sync::Arc;
/// The last second, by a name a profiler can be told to begin at.
#[no_mangle]
#[inline(never)]
fn last_second(g: &mut Play, n: u64) { g.run(n); }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let panic = a.get(1).is_some_and(|x| x == "panic"); let secs: f64 = a.get(2).map_or(4.0, |x| x.parse().unwrap());
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    let room: scene::Room = serde_json::from_slice(&read("spec/room.json")).unwrap();
    scene::load(&mut w, &room);
    let brain = Brain::read(&read("web/public/assets/brain.bin"));
    let sp = room.spawns.as_ref().unwrap();
    let mut cast = vec![("shooter".to_string(), sp.shooter.pos.clone(), sp.shooter.yaw)];
    for (i, s) in sp.people.iter().take(4).enumerate() { cast.push((format!("p0{}", i + 1), s.pos.clone(), s.yaw)); }
    for (id, p, yaw) in &cast {
        let d: PersonDef = serde_json::from_slice(&read(&format!("spec/people/{id}.json"))).unwrap();
        let i = person::spawn(&mut w, Arc::new(d), v3(p[0], p[1], p[2]), *yaw);
        w.people[i].set_brain(brain.clone());
        if std::env::var("BARE").is_err() { sim::soft::dress(&mut w, i, &read(&format!("web/public/assets/people/soft/{id}.cage"))); }
    }
    sim::play::arm(&mut w, 0, 15, 0);
    let mut g = Play::new(w);
    let n = (1.0 / 60.0 / g.world.rates.h).round() as u64;
    let mut ms = vec![];
    for k in 0..(secs * 60.0) as u64 {
        let t = k as f64 / 60.0;
        if panic {
            g.input(Input { kind: 2, a: [0.0, 5.6, 1.5, if t < 2.0 { -1.3 } else { -0.2 }, 1.0, 0.0, 0.0, 0.0] });
            for (f, v) in [(0, 1.0), (6, 0.0)] { if [30, 50, 90, 110, 130, 150].contains(&(k as i64 - f)) { g.input(Input { kind: 3, a: [0.0, v, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }); } }
        }
        let c = std::time::Instant::now(); if k + 60 >= (secs * 60.0) as u64 { last_second(&mut g, n) } else { g.run(n) } ms.push(c.elapsed().as_secs_f64() * 1e3);
    }
    for (i, s) in ms.chunks(60).enumerate() { let mut s = s.to_vec(); s.sort_by(f64::total_cmp); println!("{i} s  middle {:.1}  one in ten {:.1}  worst {:.1}", s[s.len() / 2], s[s.len() * 9 / 10], s[s.len() - 1]); }
    let w = &g.world;
    println!("hash {:x}  awake {}  long steps {}  pairs {} active {}", w.hash(), w.bodies.iter().filter(|b| b.awake).count(), w.bodies.iter().filter(|b| b.awake && b.easy).count(), w.pairs.len(), w.active.len());
}
