//! same [SCENE] [SECONDS]: the shop with no area open, played by a fixed script, and a fingerprint of everything that is shown or heard every quarter
//! second: poses, soft bodies, shards, crumbs, clouds, haze, stains, scars, events. Run it on two commits and compare: with no area open nothing may
//! differ. Scenes: `calm`, everyone just stands; `fight`, shots of all three kinds at people, glass, brick and boards, and a look back; `falls`, people pushed and gone limp.
use sim::math::*;
use sim::person::{self, *};
use sim::play::{self, Input, Play};
use sim::scene;
use sim::view::Views;
use sim::world::*;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map_or("fight", |x| x.as_str());
    let secs: f64 = a.get(2).map_or(5.0, |x| x.parse().unwrap());
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    let room: scene::Room = serde_json::from_slice(&read("spec/room.json")).unwrap();
    scene::load(&mut w, &room);
    let brain = Brain::read(&read("web/public/assets/brain.bin")).unwrap();
    let s = room.spawns.unwrap();
    for (i, s) in std::iter::once(&s.shooter).chain(&s.people[..4]).enumerate() {
        let id = if i == 0 { "shooter".into() } else { format!("p0{i}") };
        let d: PersonDef = serde_json::from_slice(&read(&format!("spec/people/{id}.json"))).unwrap();
        let p = person::spawn(&mut w, Arc::new(d), v3(s.pos[0], s.pos[1], s.pos[2]), s.yaw);
        w.people[p].set_brain(Some(brain.clone()));
        sim::soft::dress(&mut w, p, &read(&format!("web/public/assets/people/soft/{id}.cage")));
    }
    play::arm(&mut w, 0, 15, 0);
    let mut acts: Vec<(f64, u32, [f64; 8])> = vec![(0.0, 11, [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])];
    let mut act = |t: f64, kind: u32, a: &[f64]| { let mut x = [0.0; 8]; x[..a.len()].copy_from_slice(a); acts.push((t, kind, x)); };
    let body = |p: usize, s: usize| w.people[p].seg[s] as f64;
    match name {
        "calm" => {}
        "fight" => {
            act(0.2, 1, &[0.0, 0.6, 0.8, 1.2, 0.0]);
            for (k, at) in [[4.8, 1.2, 0.1], [2.25, 1.0, 2.05], [1.45, 1.3, -2.2], [-3.0, 1.2, 2.7]].iter().enumerate() {
                let t = 0.5 + 0.7 * k as f64;
                act(t - 0.35, 2, &[0.0, at[0], at[1], at[2], 1.0]);
                for n in 0..3 { act(t + 0.12 * n as f64, 3, &[0.0, 1.0]); act(t + 0.05 + 0.12 * n as f64, 3, &[0.0, 0.0]); }
            }
            act(1.4, 1, &[0.0, 0.0, 0.0, 1.2, 0.4]);
            // Bullets without a gun: a carbine and a shotgun at the windows, the tiles, the column, the boards and the back wall.
            for (t, kind, o, to) in [(0.6, 101, [-2.0, 1.4, 0.0], [-6.1, 1.2, 1.6]), (0.9, 102, [-3.0, 1.4, -1.0], [-6.1, 1.5, -2.6]), (1.3, 101, [2.0, 1.4, -1.0], [2.2, 1.2, -3.9]), (1.6, 101, [-3.0, 1.2, 0.5], [-1.2, 1.1, -0.9]), (1.9, 102, [0.0, 1.3, 2.0], [1.6, 1.2, 2.2]), (2.2, 101, [3.0, 1.3, 0.8], [6.2, 1.4, 1.0]), (2.6, 100, [-2.0, 1.4, 0.4], [-6.1, 1.4, -0.3]), (2.9, 102, [-4.0, 1.0, 1.0], [-9.0, -0.1, 1.4])] {
                act(t, kind, &[0.0, o[0], o[1], o[2], to[0] - o[0], to[1] - o[1], to[2] - o[2]]);
            }
        }
        "falls" => {
            act(0.1, 9, &[body(1, 3), 4.8, 1.3, 0.1, -110.0, 0.0, 60.0]);
            act(0.3, 9, &[body(3, 2), 4.75, 2.2, -2.85, -150.0, 0.0, 30.0]);
            act(0.5, 9, &[body(4, 3), 1.45, 1.3, -2.2, 90.0, 0.0, -90.0]);
            act(0.2, 6, &[body(2, 9), 2.25, 1.0, 2.05, 700.0]);
            for k in 0..40 { act(0.25 + 0.03 * k as f64, 7, &[2.25 - 0.04 * k as f64, 1.2, 2.05 - 0.03 * k as f64]); }
            act(1.6, 8, &[]);
            act(1.0, 5, &[0.0]);
            act(2.4, 10, &[0.0, 0.0]);
        }
        _ => panic!("no scene {name}"),
    }
    acts.sort_by(|a, b| a.0.total_cmp(&b.0));
    if name == "falls" { let mut b = w.people[1].clone(); b.set_tone(&mut w, 0.0); w.people[1] = b; }
    let hz = 1.0 / w.rates.h;
    let (mut p, mut v, mut n, mut since) = (Play::new(w), Views::default(), 0, 0);
    let mut show = |p: &mut Play, t: f64, since: &mut u64| {
        v.fill(&mut p.world, *since);
        *since = p.world.tick;
        let hash = |f: &[f32]| f.iter().fold(7u64, |h, x| (h ^ x.to_bits() as u64).wrapping_mul(0x1000_0000_01b3)) as u32;
        let mut k7 = 7u64; let mut first = String::new();
        for (i, k) in p.world.kin.iter().enumerate() { let mut h = 7u64; for x in k.x.to_array().iter().chain(k.v.to_array().iter()) { h = (h ^ x.to_bits()).wrapping_mul(0x1000_0000_01b3); } k7 = (k7 ^ h).wrapping_mul(0x1000_0000_01b3); if t > 4.2 { first += &format!(" {i}:{:x}", h as u16); } }
        if t > 4.2680 && t < 4.2690 { for (i, c) in p.world.debris.chips.iter().enumerate() { if c.v.length_squared() > 0.0 { println!("{t:.4} chip {i} alive {} on {:?} near {:?} x {:?} v {:?} l {:?} q {:?}", c.alive, c.on, c.near, c.x, c.v, c.w, c.q); } } }
        println!("{t:.4} world {:08x} kin {:08x} views {}{first}", p.world.hash() as u32, k7 as u32, v.of.iter().enumerate().map(|(i, f)| format!("{i}={:x}", hash(f) as u16)).collect::<Vec<_>>().join(" "));
    };
    let start = std::time::Instant::now();
    let steps = (secs * 60.0) as u64;
    for f in 0..steps {
        while n < acts.len() && acts[n].0 * 60.0 <= f as f64 { p.input(Input { kind: acts[n].1, a: acts[n].2 }); n += 1; }
        for s in 0..(hz / 60.0) as u64 { p.run(1); if f % 15 == 14 && s + 1 == (hz / 60.0) as u64 || f >= 250 { show(&mut p, f as f64 / 60.0 + (s + 1) as f64 / hz, &mut since); } }
    }
    let now = p.world.tick;
    p.seek(now.saturating_sub(hz as u64));
    since = p.world.tick;
    show(&mut p, (now as f64) / hz - 1.0, &mut since);
    p.run(hz as u64);
    show(&mut p, now as f64 / hz, &mut since);
    eprintln!("{:.2} ms a picture", start.elapsed().as_secs_f64() * 1e3 / (steps as f64 + 60.0));
}
