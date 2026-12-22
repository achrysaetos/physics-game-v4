//! room: loads spec/room.json and spec/people, lets everything stand for a while, and reports what moved and what it cost.
use sim::body::*;
use sim::math::*;
use sim::person::{self, *};
use sim::scene;
use sim::world::*;
use std::sync::Arc;
fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../spec/");
    let read = |f: &str| std::fs::read(format!("{root}{f}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("materials.json")).unwrap());
    let room: scene::Room = serde_json::from_slice(&read("room.json")).unwrap();
    let t0 = std::time::Instant::now();
    let placed = scene::load(&mut w, &room);
    println!("loaded {} solids, {} panes, {} props in {:.0} ms", placed.solids.len(), placed.panes.len(), placed.props.len(), t0.elapsed().as_secs_f64() * 1e3);
    let sp = room.spawns.clone().unwrap();
    for (i, s) in sp.people.iter().enumerate() {
        let d: PersonDef = serde_json::from_slice(&read(&format!("people/p0{}.json", i + 1))).unwrap();
        person::spawn(&mut w, Arc::new(d), v3(s.pos[0], s.pos[1], s.pos[2]), s.yaw);
    }
    let start: Vec<V3> = placed.props.iter().map(|&b| w.origin(b)).collect();
    for s in 0..10 {
        let t0 = std::time::Instant::now();
        for _ in 0..6000 { w.step(); }
        let ms = t0.elapsed().as_secs_f64() * 1e3 / 60.0;
        let up = w.people.iter().map(|p| if w.origin(p.seg[0]).y - p.balance.floor > 0.75 * p.leg { "up" } else { "down" }).collect::<Vec<_>>();
        println!("{} s: {ms:.2} ms a frame, props awake {}, pairs {}, people {up:?}", s + 1, placed.props.iter().filter(|&&b| w.bodies[b as usize].awake).count(), w.active.len());
    }
    for (i, &b) in placed.props.iter().enumerate() {
        let d = (w.origin(b) - start[i]).length();
        if d > 0.004 { println!("   {} moved {:.1} mm{}", room.props[i].id, d * 1e3, if w.bodies[b as usize].awake { ", still awake" } else { "" }); }
    }
    let _ = Tag::Static;
}
