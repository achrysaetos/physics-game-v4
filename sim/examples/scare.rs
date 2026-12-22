//! scare BRAIN [RUNS] [SECONDS]: the room as a player finds it; he fires once past everybody, each run at another point. Who is unhurt and on the floor afterwards?
use sim::math::*;
use sim::person::{self, *};
use sim::play::{Input, Play};
use sim::world::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const PEOPLE: [(&str, [f64; 3], f64); 6] = [("shooter", [-4.6, 0.0, 0.1], 1.570796), ("p01", [4.8, 0.0, 0.1], -1.570796), ("p02", [2.25, 0.0, 2.05], -1.570796), ("p03", [4.75, 1.02, -2.85], -1.570796), ("p04", [1.45, 0.0, -2.2], -1.070796), ("p05", [2.9, 0.0, -0.4], -1.570796)];

/// What someone's body rests on or knocks against, the floor under the feet left out.
fn touching(w: &World, p: &Person) -> Vec<String> {
    let mine = |b: u32| p.seg.iter().position(|x| *x == b);
    w.active.iter().map(|i| &w.pairs[*i as usize]).filter(|q| q.load() / w.rates.h > 20.0).filter_map(|q| Some(match (mine(q.a), mine(q.b)) {
        (Some(a), Some(b)) if (14..18).contains(&a.min(b)) && a.max(b) >= 18 => format!("own {}", NAMES[a]),
        (Some(s), None) | (None, Some(s)) => {
            let (o, c) = if mine(q.a).is_some() { (q.b, q.cb) } else { (q.a, q.ca) };
            if o == 0 && s >= 16 && w.colliders[c as usize].bh.y < 0.09 { return None; }
            format!("{} on {} {:.1} kg", NAMES[s], w.mats[w.colliders[c as usize].mat as usize].id, w.bodies[o as usize].m)
        }
        _ => return None,
    })).collect()
}

fn play(brain: &Brain, run: usize, secs: f64) -> Vec<String> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}spec/{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("materials.json")).unwrap());
    sim::scene::load(&mut w, &serde_json::from_slice(&read("room.json")).unwrap());
    for (id, at, yaw) in PEOPLE {
        let i = person::spawn(&mut w, Arc::new(serde_json::from_slice(&read(&format!("people/{id}.json"))).unwrap()), V3::from_array(at), yaw);
        w.people[i].set_brain(Some(brain.clone()));
        if let Ok(b) = std::fs::read(format!("{root}web/public/assets/people/soft/{id}.cage")) { sim::soft::dress(&mut w, i, &b); }
        if i == 0 { sim::play::arm(&mut w, i, 15, 0); }
    }
    let hz = 1.0 / w.rates.h;
    for _ in 0..(1.2 * hz) as u64 { w.step(); }
    let mut g = Play::new(w);
    let k = run as f64;
    let at = if run == 0 { v3(5.9, 1.5, -1.2) } else { v3(5.9, 0.6 + (k * 0.618).fract() * 1.8, -3.5 + (k * 0.383).fract() * 7.0) };
    g.input(Input { kind: 2, a: [0.0, at.x, at.y, at.z, 1.0, 0.0, 0.0, 0.0] });
    let shot = std::env::var("SHOTS").map_or(1, |x| x.parse().unwrap());
    let (mut out, mut down, mut touched) = (vec![], [false; 6], vec![vec![]; 6]);
    let from: Vec<V3> = g.world.people.iter().map(|p| p.com(&g.world).0).collect();
    for f in 0..((2.0 + secs) * 60.0) as u64 {
        for s in 0..shot { if f == 120 + 24 * s { g.input(Input { kind: 3, a: [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }); } else if f == 126 + 24 * s { g.input(Input { kind: 3, a: [0.0; 8] }); } }
        g.run((hz / 60.0) as u64);
        if std::env::var("LOOK") == Ok(run.to_string()) && f > 120 && f % 6 == 0 && !down[2] {
            let (w, p) = (&g.world, &g.world.people[2]);
            let c = p.com(w).0;
            let feet = [FOOT_L, FOOT_R].map(|s| w.origin(p.seg[s]));
            println!("{:.1} at {:.2} {:.2} hips {:.2} wants {:.2} {:.2} low {:.2} facing {:.2} hips {:.2} feet {:.2} {:.2} {:.2}, {:.2} {:.2} {:.2} {}", f as f64 / 60.0 - 2.0, c.x, c.z, w.origin(p.seg[0]).y, p.cmd.vel[0], p.cmd.vel[1], p.cmd.crouch, p.cmd.heading, yaw_of(w.kin[p.seg[0] as usize].q), feet[0].x, feet[0].y, feet[0].z, feet[1].x, feet[1].y, feet[1].z, touching(w, p).join(", "));
        }
        if std::env::var("MOODS").is_ok() && f >= 120 && f % 30 == 0 {
            println!("run {run:2} {:.1} s {}", f as f64 / 60.0 - 2.0, g.world.people.iter().enumerate().skip(1).map(|(i, p)| format!("{} {} low {:.2} hips {:.2} went {:.1}", PEOPLE[i].0, p.instinct.as_ref().map_or(String::new(), |x| x.tell(p, &g.world).split("fear ").last().unwrap().split_whitespace().take(2).collect::<Vec<_>>().join(" ")), p.cmd.crouch, g.world.origin(p.seg[0]).y / p.leg, { let d = p.com(&g.world).0 - from[i]; d.x.hypot(d.z) })).collect::<Vec<_>>().join(" | "));
        }
        for (i, p) in g.world.people.iter().enumerate() {
            let t = f as f64 / 60.0 - 2.0;
            for what in touching(&g.world, p) { if touched[i].iter().rev().take(6).all(|x: &(f64, String)| x.1 != what) { touched[i].push((t, what)); } }
            let y = g.world.origin(p.seg[0]).y - if i == 3 { 1.02 } else { 0.0 };
            if !down[i] && y < 0.32 * p.leg {
                down[i] = true;
                let c = p.com(&g.world).0 - from[i];
                let near: Vec<String> = touched[i].iter().filter(|x| x.0 > t - 2.5 && x.0 < t - 0.3).map(|x| format!("{:.1} {}", x.0 - t, x.1)).collect();
                out.push(format!("run {run:2} {} at {:.1} s{}: crouch {:.2} speed {:.2} went {:.1} m | {} | touched {}", PEOPLE[i].0, t, if p.harm.hurt() { ", hurt" } else { "" }, p.cmd.crouch, p.cmd.vel[0].hypot(p.cmd.vel[1]), c.x.hypot(c.z), p.instinct.as_ref().map_or(String::new(), |x| x.tell(p, &g.world).split("falling").last().unwrap().to_string()), near.join(", ")));
            }
        }
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let brain = Brain::read(&std::fs::read(&a[1]).unwrap()).unwrap();
    let runs: usize = a.get(2).map_or(20, |x| x.parse().unwrap());
    let secs: f64 = a.get(3).map_or(8.0, |x| x.parse().unwrap());
    let (next, out) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
        let k = next.fetch_add(1, Ordering::Relaxed); if std::env::var("LOOK").is_ok_and(|x| x != k.to_string()) && k < runs { continue; }
        if k >= runs { break; }
        let r = play(&brain, k, secs);
        out.lock().unwrap().push((k, r));
    }); });
    let mut out = out.into_inner().unwrap();
    out.sort_by_key(|x| x.0);
    for x in out.iter().flat_map(|x| &x.1) { println!("{x}"); }
    println!("{} of {runs} runs with somebody unhurt on the floor, {} falls", out.iter().filter(|x| x.1.iter().any(|x| !x.contains("hurt"))).count(), out.iter().flat_map(|x| &x.1).filter(|x| !x.contains("hurt")).count());
}
