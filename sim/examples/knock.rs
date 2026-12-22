//! knock OUTDIR [CASE ...]: things happen at the workbench and the east wall of the real room, one case a sheet of pictures and a line of numbers.
//! Cases: sweep (an arm takes the box of screws off the front edge), nudge (the same, barely over it), tug (someone hangs on the bench edge),
//! hip (a limp man meets its long edge sideways at speed= m/s), catch (a hand holds on to the edge with force= N for 0.3 s), ram (one push), drop (a limp man onto the bench), slide (a limp man down the wall), sit (the same from half sitting).
//! knock settle count=N writes to assets/room/screws.json how N screws poured into the box come to rest, then the ones that lie loose on the bench.
//! press (60 kg of flesh comes down on the box, on the floor, from drop= m), flop (a limp man does). empty: no screws in it. push: who presses on the bench.
//! at=x,y,z tall=METRES yaw= tilt= secs= size=WxH n=PICTURES seed=
use sim::body::Tag;
use sim::film::{faces, Film};
use sim::math::*;
use sim::person::{self, *};
use sim::play::{input, Input, Play};
use sim::scene::{self, Room};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

struct Case { name: &'static str, who: Option<(&'static str, V3, f64)>, secs: f64, at: V3, tall: f64, yaw: f64, tilt: f64 }

const FRONT: f64 = 3.6;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "settle" { return settle(a.iter().find_map(|x| x.strip_prefix("count=")).map_or(120, |n| n.parse().unwrap())); }
    let out = a[0].clone();
    std::fs::create_dir_all(&out).unwrap();
    let all = [
        Case { name: "sweep", who: None, secs: 4.0, at: v3(4.76, 0.45, 0.95), tall: 1.5, yaw: -2.4, tilt: 0.5 },
        Case { name: "nudge", who: None, secs: 4.0, at: v3(4.76, 0.45, 0.95), tall: 1.5, yaw: -2.4, tilt: 0.5 },
        Case { name: "tug", who: None, secs: 3.0, at: v3(5.0, 0.5, 1.4), tall: 2.0, yaw: -2.4, tilt: 0.4 },
        Case { name: "catch", who: None, secs: 2.0, at: v3(5.0, 0.5, 1.4), tall: 2.0, yaw: -2.4, tilt: 0.4 },
        Case { name: "hip", who: Some(("p01", v3(4.95, 0.0, 0.76), PI / 2.0)), secs: 3.0, at: v3(5.0, 0.6, 1.2), tall: 2.4, yaw: -2.4, tilt: 0.35 },
        Case { name: "press", who: None, secs: 2.0, at: v3(4.6, 0.15, 0.4), tall: 0.8, yaw: -2.4, tilt: 0.35 },
        Case { name: "flop", who: Some(("p01", v3(4.62, 0.0, 0.05), 0.0)), secs: 2.5, at: v3(4.6, 0.45, 0.45), tall: 1.7, yaw: -2.0, tilt: 0.3 },
        Case { name: "ram", who: None, secs: 3.0, at: v3(5.0, 0.5, 1.4), tall: 2.0, yaw: -2.4, tilt: 0.4 },
        Case { name: "drop", who: Some(("p01", v3(4.75, 0.0, 0.62), 0.0)), secs: 5.0, at: v3(4.8, 0.6, 0.9), tall: 2.4, yaw: -2.2, tilt: 0.45 },
        Case { name: "slide", who: Some(("p01", v3(5.78, 0.0, 0.25), -FRONT.min(PI / 2.0))), secs: 6.0, at: v3(5.7, 0.7, 0.35), tall: 2.2, yaw: -1.1, tilt: 0.3 },
        Case { name: "sit", who: Some(("p01", v3(5.45, 0.0, 0.25), -PI / 2.0)), secs: 6.0, at: v3(5.5, 0.5, 0.3), tall: 1.9, yaw: -1.1, tilt: 0.3 },
    ];
    let want: Vec<&String> = a[1..].iter().filter(|x| !x.contains('=') && *x != "log").collect();
    std::thread::scope(|s| for c in all.iter().filter(|c| want.is_empty() || want.iter().any(|w| *w == c.name)) {
        let (a, out) = (&a, &out);
        s.spawn(move || println!("{}", run(c, a, out)));
    });
}

fn place() -> (World, Room) {
    let read = |f: &str| std::fs::read(format!("{}/../spec/{f}.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    (World::new(serde_json::from_slice(&read("materials")).unwrap()), serde_json::from_slice(&read("room")).unwrap())
}

fn settle(count: usize) {
    let (mut w, mut room) = place();
    let (screws, mut rest): (Vec<_>, Vec<_>) = room.props.into_iter().partition(|p| p.id.starts_with("screw_") && p.id != "screw_box");
    let loose = &screws[screws.len() - 14..];
    let tray = rest.iter().find(|p| p.id == "screw_box").unwrap().clone();
    let (at, turn) = (arr(tray.pos), Q::from_array(tray.quat));
    let mut rng = Rng::new(11);
    let mut r = |a: f64, b: f64| rng.range(a, b);
    let first = rest.len();
    for i in 0..count + loose.len() {
        let mut p = loose[if i < count { 0 } else { i - count }].clone();
        if i < count {
            let x = at + turn * v3(r(-0.036, 0.036), 0.03 + 0.010 * i as f64, r(-0.018, 0.018));
            let q = turn * Q::from_rotation_y(r(0.0, 2.0 * PI)) * Q::from_rotation_z(PI / 2.0 + r(-0.3, 0.3));
            p.pos = x.to_array();
            p.quat = q.to_array();
        }
        rest.push(p);
    }
    room.props = rest;
    let placed = scene::load(&mut w, &room);
    let m = w.mat("cardboard");
    for (half, x) in [(v3(0.004, 1.0, 0.06), v3(0.0765, 1.08, 0.0)), (v3(0.08, 1.0, 0.004), v3(0.0, 1.08, 0.054))] {
        for s in [1.0, -1.0] { w.add_static_box(half, at + turn * (x * v3(s, 1.0, s)), turn, m); }
    }
    let hz = (1.0 / w.rates.h).round() as u64;
    for _ in 0..hz * 6 { w.step(); }
    let b = placed.props[room.props.iter().position(|p| p.id == "screw_box").unwrap()];
    let (o, q) = (w.origin(b), w.kin[b as usize].q);
    let back = turn * q.inverse();
    let mut rows = vec![];
    let (mut high, mut awake, mut out) = (0.0f64, 0, 0);
    for (i, &b) in placed.props[first..].iter().enumerate() {
        let (mut x, mut q) = (w.origin(b), w.kin[b as usize].q);
        if w.bodies[b as usize].awake { awake += 1; }
        if i < count { x = at + back * (x - o); q = back * q; high = high.max(x.y - at.y); if x.y < 0.9 { out += 1; } }
        rows.push(format!("[[{:.6}, {:.6}, {:.6}], [{:.6}, {:.6}, {:.6}, {:.6}]]", x.x, x.y, x.z, q.x, q.y, q.z, q.w));
    }
    std::fs::write(format!("{}/../assets/room/screws.json", env!("CARGO_MANIFEST_DIR")), format!("[{}]", rows.join(", "))).unwrap();
    println!("{count} in the box up to {:.0} mm, {out} beside it, {awake} still awake, box moved {:.1} mm", high * 1e3, (o - at).length() * 1e3);
}

fn shapes(w: &World) -> Vec<(Vec<V3>, Vec<[usize; 3]>)> {
    w.colliders.iter().map(|c| {
        let pts: Vec<V3> = if let Some(h) = c.half { (0..8).map(|i| v3(if i & 1 > 0 { h.x } else { -h.x }, if i & 2 > 0 { h.y } else { -h.y }, if i & 4 > 0 { h.z } else { -h.z })).collect() }
            else if let Some(r) = c.round { (0..12).map(|i| { let t = (i / 2) as f64 * PI / 3.0; let (y, r) = if i & 1 > 0 { (r.h, r.r1) } else { (-r.h, r.r0) }; v3(r * cos(t), y, r * sin(t)) }).collect() }
            else if let Some(v) = &c.verts { if v.len() < 40 { v.to_vec() } else { vec![] } } else { vec![] };
        let t = if pts.len() > 3 { faces(&pts) } else { vec![] };
        (pts, t)
    }).collect()
}

fn run(c: &Case, a: &[String], out: &str) -> String {
    let get = |k: &str| a.iter().find_map(|x| x.strip_prefix(&format!("{k}=")).map(str::to_string));
    let num = |k: &str, d: f64| get(k).map_or(d, |v| v.parse().unwrap());
    let (mut w, room) = place();
    let placed = scene::load(&mut w, &room);
    let body = |id: &str| placed.props[room.props.iter().position(|p| p.id == id).unwrap()];
    let (bench, tray) = (body("bench"), body("screw_box"));
    let screws: Vec<u32> = room.props.iter().zip(&placed.props).filter(|(p, _)| p.id.starts_with("screw_") && p.id != "screw_box").map(|(_, b)| *b).collect();
    let root = env!("CARGO_MANIFEST_DIR");
    if let Some((id, at, yaw)) = &c.who {
        let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}/../spec/people/{id}.json")).unwrap()).unwrap();
        person::spawn(&mut w, Arc::new(def), *at, *yaw);
    }
    if ["press", "flop"].contains(&c.name) {
        let by = v3(4.62, 0.0003, 0.55) - w.origin(tray);
        for (i, &b) in screws.iter().chain([&tray]).enumerate() {
            if i < screws.len() && a.iter().any(|x| x == "empty") { w.remove_body(b); continue; }
            if i < 120 || b == tray { w.kin[b as usize].x += by; }
        }
        if c.name == "press" { let (h, m) = (v3(0.17, 0.10, 0.20), w.mat("skin")); w.add_prop(&[(parry3d_f64::shape::SharedShape::cuboid(h.x, h.y, h.z), Pose::IDENTITY)], 60.0, m, v3(4.62, 0.2 + num("drop", 0.4), 0.55), Q::IDENTITY, Tag::Static); }
        w.sleep_now_dirty();
    }
    let hz = (1.0 / w.rates.h).round() as u64;
    let settled = std::time::Instant::now();
    for _ in 0..if c.name == "press" { 0 } else { hz * 6 / 5 } { w.step(); }
    let before = settled.elapsed().as_secs_f64() / 1.2;
    let start = w.kin[bench as usize].x;
    let asleep = |w: &World| screws.iter().filter(|&&b| !w.bodies[b as usize].awake).count();
    let calm = asleep(&w);
    let mut acts: Vec<(f64, Input)> = vec![];
    let mut haul = |b: u32, from: V3, to: V3, t0: f64, t1: f64, f: f64| {
        acts.push((t0, Input { kind: input::GRAB, a: [b as f64, from.x, from.y, from.z, f, 0.0, 0.0, 0.0] }));
        let n = ((t1 - t0) * 240.0) as usize;
        for k in 1..=n { let q = from + (to - from) * (k as f64 / n as f64); acts.push((t0 + (t1 - t0) * k as f64 / n as f64, Input { kind: input::HAUL, a: [q.x, q.y, q.z, 0.0, 0.0, 0.0, 0.0, 0.0] })); }
        acts.push((t1, Input { kind: input::RELEASE, a: [0.0; 8] }));
    };
    let boxed = w.kin[tray as usize].x;
    match c.name {
        "sweep" => haul(tray, boxed + v3(0.0, 0.0, 0.05), boxed + v3(0.12, -0.02, -0.40), 0.1, 0.1 + num("over", 0.30), 60.0),
        "nudge" => haul(tray, boxed + v3(0.0, 0.0, 0.05), boxed + v3(0.02, 0.0, -0.105), 0.1, 0.6, 30.0),
        "tug" => haul(bench, v3(4.3, 0.9, 1.15), v3(4.3, 0.75, 0.75), 0.1, 0.6, num("force", 500.0)),
        "catch" => haul(bench, v3(4.6, 0.9, 1.15), v3(4.6, 0.6, 0.35), 0.1, 0.4, num("force", 250.0)),
        "ram" => acts.push((0.1, Input { kind: input::SHOVE, a: [bench as f64, 4.6, 0.86, 1.15, 0.0, 0.0, num("push", 60.0), 0.0] })),
        _ => {}
    }
    if c.who.is_some() {
        let mut p = w.people[0].clone(); p.set_tone(&mut w, 0.0); w.people[0] = p;
        let mass: Vec<f64> = w.people[0].seg.iter().map(|&b| w.bodies[b as usize].m).collect();
        let mut hit = |s: usize, j: V3| { let b = w.people[0].seg[s]; let x = w.kin[b as usize].x; w.impulse_at(b, x, j); };
        match c.name {
            "hip" => { let v = v3(0.0, 0.0, num("speed", 1.5)); for i in 0..SEGS { hit(i, v * mass[i]); } }
            "flop" => { hit(CHEST, v3(0.0, 0.0, 25.0)); hit(PELVIS, v3(0.0, 0.0, -10.0)); }
            "drop" => { hit(CHEST, v3(6.0, 0.0, 95.0)); hit(PELVIS, v3(0.0, 0.0, 60.0)); } "slide" => hit(CHEST, v3(30.0, 0.0, 8.0)), _ => { hit(CHEST, v3(60.0, 0.0, 10.0)); hit(PELVIS, v3(20.0, 0.0, 0.0)); } }
    }
    let (cw, ch) = get("size").map_or((480, 400), |v| { let p: Vec<usize> = v.split('x').map(|x| x.parse().unwrap()).collect(); (p[0], p[1]) });
    let (n, cols) = (num("n", 16.0) as usize, 8usize);
    let secs = num("secs", c.secs);
    let look = get("at").map_or(c.at, |v| { let p: Vec<f64> = v.split(',').map(|x| x.parse().unwrap()).collect(); v3(p[0], p[1], p[2]) });
    let (yaw, tilt, tall, fov) = (num("yaw", c.yaw), num("tilt", c.tilt), num("tall", c.tall), 0.3);
    let mut film = Film::new(cw, ch, look + v3(sin(yaw) * cos(tilt), sin(tilt), cos(yaw) * cos(tilt)) * (tall / (2.0 * libm::tan(fov * 0.5))), look, fov);
    let hulls = shapes(&w);
    let skins: Vec<Vec<Vec<[usize; 3]>>> = w.people.iter().map(|p| (0..SEGS).map(|i| faces(&p.def.hulls[NAMES[i]].iter().map(|p| arr(*p)).collect::<Vec<_>>())).collect()).collect();
    let rows = n.div_ceil(cols);
    let mut sheet = vec![255u8; cw * cols * ch * rows * 3];
    let mut p = Play::new(w);
    let begun = p.world.tick;
    let mut stamp = String::new();
    let (mut deep, mut worst, mut last, mut events) = (0.0f64, 0.0f64, vec![0.0; screws.len()], [0usize; 4]);
    let mut spent = 0.0;
    let things: Vec<(String, u32, V3)> = room.props.iter().zip(&placed.props).filter(|(q, &b)| !q.id.starts_with("screw_") && b != bench && (p.world.kin[b as usize].x - start).length() < 1.1).map(|(q, &b)| (q.id.clone(), b, p.world.kin[b as usize].x)).collect();
    let feet = [v3(-0.8, 0.0, -0.28), v3(0.8, 0.0, -0.28), v3(-0.8, 0.0, 0.28), v3(0.8, 0.0, 0.28)];
    let foot = |w: &World, k: usize| w.origin(bench) + w.kin[bench as usize].q * feet[k];
    let stood: Vec<V3> = (0..4).map(|k| foot(&p.world, k)).collect();
    let (mut rise, mut peak, mut press) = ([0.0f64; 4], 0.0f64, 0.0);
    let mut worst_pair = String::new();
    for ms in 0..=(secs * 1000.0) as u64 {
        let t = ms as f64 * 1e-3;
        while acts.first().map_or(false, |x| x.0 <= t) { let x = acts.remove(0).1; p.input(x); }
        if (ms as f64 * (n - 1) as f64 / (secs * 1000.0)).fract() < (n - 1) as f64 / (secs * 1000.0) || ms == 0 {
            let k = (ms as f64 * (n - 1) as f64 / (secs * 1000.0)) as usize;
            let w = &p.world;
            film.begin();
            for (i, c) in w.colliders.iter().enumerate().filter(|(i, c)| c.alive && !hulls[*i].1.is_empty() && (c.body == 0 || matches!(w.bodies[c.body as usize].tag, Tag::Prop(_)))) {
                let (pose, (pts, tri)) = (w.collider_pose(c), &hulls[i]);
                let q: Vec<V3> = pts.iter().map(|&x| pose.transform_point(x)).collect();
                let (lo, hi) = q.iter().fold((9.0f64, -9.0f64), |m, x| (m.0.min(x.y), m.1.max(x.y)));
                if c.body == 0 && (hi < 0.03 || lo > 1.6 || q.iter().all(|x| x.z < -1.5)) { continue; }
                let col = if c.body == bench { [0.72, 0.58, 0.40] } else if c.body == tray { [0.62, 0.45, 0.30] } else if c.body == 0 { [0.66, 0.63, 0.58] } else if screws.contains(&c.body) { [0.95, 0.75, 0.25] } else { [0.45, 0.50, 0.56] };
                for t in tri { film.tri(t.map(|i| v3(q[i].x, q[i].y.min(if c.body == 0 { 1.7 } else { 9.0 }), q[i].z)), col, true, 0.0); }
            }
            for (q, t) in w.people.iter().zip(&skins) { film.person(w, q, t); }
            let px = film.frame();
            for y in 0..ch { let d = ((k / cols * ch + y) * cw * cols + k % cols * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&px[y * cw * 3..(y + 1) * cw * 3]); }
            if a.iter().any(|x| x == "log") {
                let h = w.kin[tray as usize];
                stamp += &format!("\n  {t:.2} s  box at ({:.3} {:.3} {:.3}) up {:.2}  bench moved {:.0} mm  awake {} screws of {}", h.x.x, h.x.y, h.x.z, (h.q * V3::Y).y, (w.kin[bench as usize].x - start).length() * 1e3, screws.len() - asleep(w), screws.len());
                let mut v: Vec<(f64, f64, usize)> = screws.iter().enumerate().map(|(i, &b)| { let k = &w.kin[b as usize]; (k.v.length() * 1e3, k.w.length(), i) }).collect();
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                if c.name == "press" { let b = w.kin.len() - 1; stamp += &format!("  weight {:.0} mm up, box counts as {:.2} kg", (w.kin[b].x.y - 0.1) * 1e3, 1.0 / w.kin[tray as usize].im); }
                if let Some(f) = w.cartons[0].shown() { stamp += &format!("  left {:.2?} flaps {:.2?}", &f[..3], &f[3..]); }
                stamp += &format!("; mm/s {:?}; box {:.1} mm/s {:.2} rad/s", v[..4].iter().map(|x| ((x.0 * 10.0).round() / 10.0, (x.1 * 100.0).round() / 100.0, x.2)).collect::<Vec<_>>(), h.v.length() * 1e3, h.w.length());
            }
        }
        let t0 = std::time::Instant::now();
        if a.iter().any(|x| x == "push") {
            let mut by = std::collections::BTreeMap::new();
            for _ in 0..hz / 1000 {
                p.run(1);
                let w = &p.world;
                for q in &w.pairs { let s = if q.a == bench { q.b } else if q.b == bench { q.a } else { continue }; if let Tag::Segment { seg, .. } = w.bodies[s as usize].tag { if q.load() > 0.0 { let e = by.entry(NAMES[seg as usize]).or_insert((0.0, 0.0f64, 0.0f64)); e.0 += q.load(); e.1 = e.1.max(q.load() / w.rates.h); e.2 = e.2.max(q.pts.iter().map(|x| -x.sep).fold(0.0, f64::max)); } } }
            }
            if !by.is_empty() { stamp += &format!("\n  {ms} ms"); for (n, (j, f, d)) in by { stamp += &format!("  {n} {:.0} N (one step {f:.0}, {:.1} mm deep)", j * 1000.0, d * 1e3); } }
        } else { p.run(hz / 1000); }
        let took = t0.elapsed().as_secs_f64() * 1e3;
        spent += took;
        worst = worst.max(took);
        let w = &mut p.world;
        for e in w.events.drain(..) { if (1..=3).contains(&e.kind) { events[e.kind as usize] += 1; } }
        for q in &w.pairs { if screws.contains(&q.a) || screws.contains(&q.b) { for x in &q.pts { if -x.sep > deep { deep = -x.sep; let who = |b: u32| if screws.contains(&b) { "screw" } else if b == tray { "box" } else if b == bench { "bench" } else if b == 0 { "room" } else { "other" }; worst_pair = format!("{} on {} at {t:.2} s", who(q.a), who(q.b)); } } } }
        for k in 0..4 { rise[k] = rise[k].max((foot(w, k) - stood[k]).y); }
        let f: f64 = w.pairs.iter().filter(|q| (q.a == bench && matches!(w.bodies[q.b as usize].tag, Tag::Segment { .. })) || (q.b == bench && matches!(w.bodies[q.a as usize].tag, Tag::Segment { .. }))).map(|q| q.load() / w.rates.h).sum();
        peak = peak.max(f); press += f * 1e-3;
        for (l, &b) in last.iter_mut().zip(&screws) { let k = &w.kin[b as usize]; if k.v.length() > 0.01 { *l = t; } }
    }
    let w = &p.world;
    let _ = begun;
    if ["ram", "hip", "tug", "catch", "drop"].contains(&c.name) {
        stamp += &format!("\n  feet up at most {:?} mm, ended {:?} mm away; peak push {peak:.0} N, {press:.0} N s", rise.map(|x| (x * 1e3).round()), (0..4).map(|k| { let d = foot(w, k) - stood[k]; ((d.x * 1e3).round(), (d.z * 1e3).round()) }).collect::<Vec<_>>());
        for (id, b, x) in &things { let k = &w.kin[*b as usize]; stamp += &format!("\n    {id} {:.0} mm{}{}", (k.x - *x).length() * 1e3, if (k.q * V3::Y).y < 0.7 { " over" } else { "" }, if k.x.y < 0.6 && x.y > 0.8 { " on the floor" } else { "" }); }
    }
    // Screws that ended up stuck through a wall of the box.
    let through = w.pairs.iter().filter(|q| (q.a == tray && screws.contains(&q.b)) || (q.b == tray && screws.contains(&q.a))).filter(|q| {
        let (c, d) = if q.a == tray { (q.ca, q.cb) } else { (q.cb, q.ca) };
        let (c, d) = (&w.colliders[c as usize], &w.colliders[d as usize]);
        let (l, h) = (w.collider_pose(c).inv_mul(&w.collider_pose(d)), c.half.unwrap());
        (-20..=20).any(|k| (l.translation + l.rotation * v3(0.0, k as f64 * 0.001, 0.0)).abs().cmple(h).all())
    }).count();
    let floor: Vec<V3> = screws.iter().map(|&b| w.kin[b as usize].x).filter(|x| x.y < 0.1).collect();
    let mid = floor.iter().fold(V3::ZERO, |a, x| a + *x) / floor.len().max(1) as f64;
    let mut far: Vec<f64> = floor.iter().map(|x| (*x - mid).length()).collect();
    far.sort_by(f64::total_cmp);
    last.sort_by(f64::total_cmp);
    let q = |v: &[f64], p: f64| if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * p) as usize] };
    let mut child = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * rows), "-i", "-", "-q:v", "3", &format!("{out}/{}.jpg", c.name)]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(&sheet).unwrap();
    child.wait().unwrap();
    format!("{}: {calm} of {} screws asleep before; {} on the floor, spread half {:.2} most {:.2} all {:.2} m; at rest half {:.2} most {:.2} all {:.2} s, {} still awake; deepest {:.2} mm {worst_pair}, {through} through the box; bench moved {:.0} mm; impacts {} slides {} rolls {}; cost {:.0} ms a second before, {:.0} during, worst ms {:.2}{stamp}",
        c.name, screws.len(), floor.len(), q(&far, 0.5), q(&far, 0.9), q(&far, 1.0), q(&last, 0.5), q(&last, 0.9), q(&last, 1.0), screws.len() - asleep(w), deep * 1e3,
        (w.kin[bench as usize].x - start).length() * 1e3, events[1], events[2], events[3], before * 1e3, spent / secs, worst)
}
