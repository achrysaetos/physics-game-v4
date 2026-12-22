//! load [quiet|panic|stroll] [SECONDS]: what the browser is asked to do in `web/tools/speed.mjs`, natively, for a profiler. Prints ms a picture, the slowest ones, and the world's hash.
//! A profiler sees the last second, or with SHOTS=1 the pictures after each shot, or with AT=250-260 those pictures.
use sim::math::*; use sim::person::{self, *}; use sim::play::{Input, Play}; use sim::scene; use sim::world::*; use std::sync::Arc;

struct Meter;
static HEAP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
unsafe impl std::alloc::GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 { HEAP.fetch_add(l.size(), std::sync::atomic::Ordering::Relaxed); std::alloc::System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) { HEAP.fetch_sub(l.size(), std::sync::atomic::Ordering::Relaxed); std::alloc::System.dealloc(p, l) }
}
#[global_allocator]
static METER: Meter = Meter;
fn heap() -> usize { HEAP.load(std::sync::atomic::Ordering::Relaxed) }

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
        if std::env::var("BARE").is_err() { for kind in ["cage", "flesh"] { sim::soft::dress(&mut w, i, &read(&format!("web/public/assets/people/soft/{id}.{kind}"))); } }
    }
    if std::env::var("BARE").is_err() { w.know(0, &read("web/public/assets/guns/pistol.field")); }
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
        if a.get(1).is_some_and(|x| x == "stroll") {
            // A magazine while walking to and fro, the last of it through the glass partition.
            let (v, aim) = (if (t / 1.7) as u64 % 2 > 0 { -1.5 } else { 1.5 }, if t < 4.0 { [4.8, 1.3, 0.1] } else { [-3.0, 1.3, 2.7] });
            g.input(Input { kind: 2, a: [0.0, aim[0], aim[1], aim[2], 1.0, 0.0, 0.0, 0.0] });
            g.input(Input { kind: 1, a: [0.0, sin(PI - 0.3) * v, cos(PI - 0.3) * v, 0.5 * PI, 0.0, 0.0, 0.0, 0.0] });
            if (30..30 + 26 * 16).contains(&k) && [0, 6].contains(&((k - 30) % 26)) { g.input(Input { kind: 3, a: [0.0, ((k - 30) % 26 == 0) as u8 as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }); }
        }
        let at = std::env::var("AT").ok().map(|s| { let (a, b) = s.split_once('-').unwrap(); (a.parse::<u64>().unwrap()..b.parse().unwrap()).contains(&k) });
        let c = std::time::Instant::now(); let shot = (30..156).contains(&k) && [30, 50, 90, 110, 130, 150].iter().any(|s| (*s..s + 5).contains(&k));
        if if let Some(at) = at { at } else if std::env::var("SHOTS").is_ok() { shot } else { k + 60 >= (secs * 60.0) as u64 } { last_second(&mut g, n) } else { g.run(n) } ms.push(c.elapsed().as_secs_f64() * 1e3);
        if k % 60 == 59 { let w = &g.world; let mut kinds = [0; 12]; for s in &w.specks.all { if s.size > 0.0 && !s.resting() { kinds[(s.kind as usize).min(11)] += 1; } } println!("{} s: specks {} of kinds {kinds:?}, pieces {}", k / 60 + 1, w.specks.moving(), w.debris.moving()); }
    }
    for (i, s) in ms.chunks(60).enumerate() { let mut s = s.to_vec(); s.sort_by(f64::total_cmp); println!("{i} s  middle {:.1}  one in ten {:.1}  worst {:.1}", s[s.len() / 2], s[s.len() * 9 / 10], s[s.len() - 1]); }
    let mut slow: Vec<(usize, f64)> = ms.iter().copied().enumerate().collect(); slow.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("slowest: {}", slow.iter().take(12).map(|(k, m)| format!("{k}: {m:.0}")).collect::<Vec<_>>().join(", "));
    let w = &g.world;
    if std::env::var("WHO").is_ok() {
        for s in w.specks.all.iter().filter(|s| s.size > 0.0 && !s.resting() && s.kind == 1).step_by(40) { println!("crumb at {:.3?} v {:.3?} size {:.5} hit {:?} next in {}", s.pos.to_array(), s.vel.to_array(), s.size, s.hit, s.next as i64 - w.tick as i64); }
        for c in w.debris.chips.iter().filter(|c| c.alive && c.on.is_none()) { println!("piece {} at {:.3?} v {:.3} w {:.2} reach {:.4} still {:.3} near {:?} glass {}", c.mat, c.x.to_array(), c.v.length(), c.w.length(), c.reach, c.still, c.near.iter().map(|&k| w.bodies[w.colliders[k as usize].body as usize].tag).collect::<Vec<_>>(), c.glass.is_some()); }
    }
    if std::env::var("COPY").is_ok() {
        struct Count; 
        macro_rules! t { ($($f:ident),*) => { $( { let mut best = f64::INFINITY; let mut left = 0; for _ in 0..5 { let b = heap(); let c = std::time::Instant::now(); let x = w.$f.clone(); best = best.min(c.elapsed().as_secs_f64() * 1e3); left = heap() - b; drop(x); } println!("{:>10} {best:.3} ms {:>7} kB", stringify!($f), left / 1024); } )* } }
        let _ = Count;
        t!(kin, bodies, colliders, joints, holds, pairs, people, guns, rounds, mags, damage, debris, specks, gas, air, events);
        let b = heap(); let c = std::time::Instant::now(); let x = w.clone(); println!("all {:.2} ms {} kB", c.elapsed().as_secs_f64() * 1e3, (heap() - b) / 1024); drop(x);
    }
    println!("hash {:x}  awake {}  long steps {}  pairs {} active {}", w.hash(), w.bodies.iter().filter(|b| b.awake).count(), w.bodies.iter().filter(|b| b.awake && b.easy).count(), w.pairs.len(), w.active.len());
}
