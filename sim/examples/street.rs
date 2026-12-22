//! street WHAT [AREAS] [...]: checks of the simulation outdoors that print numbers. AREAS is a comma list, `street` when left out, `-` for the shop alone; `walk` also knows `flat`, a level floor to compare with, and `flat:KERB:FALL:SPLAY`.
//! `smoke [road|wall|passage|shop] [SECONDS]`: one shot, and where its smoke and dust go.
//! `list`: ids of everything in the joined room.  `map`: the ground people can walk on, and the breeze.  `speed [in|out] [SECONDS]`: ms a picture for the game's cast of five in the shop or in the street, standing, then under fire.
//! `flee [RUNS] [SECONDS]`: the street's own cast shot past from where the shooter stands, and where each of them gets to.
//! `what X,Y,Z,X,Y,Z`: everything whose box meets that box.
//! `fetch`: a pistol let go of on the level, at the kerb and on the slope, and whether he gets it back into his hands.
//! `break [TARGET|all] [SECONDS]`: a shot at brick, tile, shutter, glass, steel, road, kerb and lamp, what came off, and how it lies on the ground below.
//! `falls [PLACE|all] [RUNS]`: people struck down in the road, at a shopfront, over the kerb, a bollard, the skip and in the passage: limp and shoved, then alive and shot.
//! `rise [PLACE|all]`: everyone pushed over with a pistol in hand, and who gets up again.
//! `walk [COURSE|all] [player|p01..] [RUNS] [ASIDE]`: walks over the kerbs, the road and the passage at three speeds, looking ASIDE degrees from the way they go, and where they fell.
use sim::math::*;
use sim::play::{Input, Play};
use sim::scene::Room;
use sim::stage;
use sim::view::Views;
use sim::world::World;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let areas = a.get(2).map_or("street", |x| x.as_str());
    let ids: Vec<&str> = if areas == "-" { vec![] } else { areas.split(',').collect() };
    match a[1].as_str() {
        "list" => {
            let r = Room::with(&ids);
            for s in &r.solids { println!("{}", s.id); }
            for s in &r.panes { println!("{}", s.id); }
            for s in &r.props { println!("{}", s.id); }
        }
        "map" => {
            let t = std::time::Instant::now();
            let w = stage::place(&ids);
            println!("{:.0} ms", t.elapsed().as_secs_f64() * 1e3);
            let o = w.out.as_ref().expect("an area");
            println!("{}", o.draw(2));
            println!("pit {}", o.pit);
            for x in (0..26).map(|i| -32.5 + 2.0 * i as f64) { println!("{x:6.1} {}", (0..15).map(|j| { let v = o.wind(v3(x, 1.5, -14.0 + 2.0 * j as f64), 0.0); format!("{:5.2} {:5.2} |", v.x, v.z) }).collect::<String>()); }
        }
        "smoke" => smoke(&ids, a.get(3).map_or("road", |x| x.as_str()), a.get(4).map_or(12.0, |x| x.parse().unwrap())),
        "speed" => speed(&ids, a.get(3).map_or("in", |x| x.as_str()) == "out", a.get(4).map_or(2.0, |x| x.parse().unwrap())),
        "walk" => walk(&ids, a.get(3).map_or("all", |x| x.as_str()), a.get(4).map_or("player", |x| x.as_str()), a.get(5).map_or(6, |x| x.parse().unwrap()), a.get(6).map_or(0.0, |x| x.parse::<f64>().unwrap().to_radians())),
        "flee" => flee(&ids, a.get(3).map_or(3, |x| x.parse().unwrap()), a.get(4).map_or(8.0, |x| x.parse().unwrap())),
        "what" => {
            let v: Vec<f64> = a[3].split(',').map(|x| x.parse().unwrap()).collect();
            let mut w = stage::place(&ids);
            w.step();
            let bb = parry3d_f64::bounding_volume::Aabb::new(v3(v[0], v[1], v[2]), v3(v[3], v[4], v[5]));
            let mut c = vec![];
            w.around(&bb, |k| c.push(k));
            c.sort();
            c.dedup();
            for k in c { let c = &w.colliders[k as usize]; let b = c.shape.compute_aabb(&w.collider_pose(c)); println!("{k} body {} {:?} {:.3?} to {:.3?}", c.body, sim::damage::stuff(c.mat), b.mins.to_array(), b.maxs.to_array()); }
        }
        "climb" => {
            let mut w = stage::place(&ids);
            w.step();
            let v: Vec<f64> = a[3].split(',').map(|x| x.parse().unwrap()).collect();
            let at = v3(v[0], w.under(v3(v[0], 2.0, 5.2), 4.0).unwrap(), 5.2);
            let p = stage::enter(&mut w, &[if a[4] == "player" { stage::Part::player(at, PI / 2.0) } else { stage::Part::new(&a[4], at, PI / 2.0) }])[0];
            for t in 0..(v[2] * 5.0) as usize {
                if t > 2 { w.people[p].cmd.vel = [v[1], 0.0]; }
                stage::run(&mut w, 0.2);
                let q = &w.people[p];
                let (h, f) = (w.origin(q.seg[0]), [16, 20].map(|s| w.origin(q.seg[s])));
                let g = w.under(h, 3.0).unwrap_or(-9.0);
                println!("{:.1} s x {:.2} ground {g:.3} floor felt {:+.3} hips {:.3} feet {:.2} {:.2} tilt {:.2} {}", w.time(), h.x, q.balance.floor - g, h.y - g, f[0].x - h.x, f[1].x - h.x, (w.kin[q.seg[3] as usize].q * V3::Y).x, q.instinct.as_ref().map_or(String::new(), |d| d.tell(q, &w).split('|').last().unwrap().to_string()));
            }
        }
        "fetch" => fetch(&ids),
        "break" => shatter(&ids, a.get(3).map_or("all", |x| x.as_str()), a.get(4).map_or(6.0, |x| x.parse().unwrap())),
        "rise" => rise(&ids, a.get(3).map_or("all", |x| x.as_str())),
        "falls" => falls(&ids, a.get(3).map_or("all", |x| x.as_str()), a.get(4).map_or(6, |x| x.parse().unwrap())),
        x => panic!("no check {x}"),
    }
}

/// The same five people, told the same things, in the shop and out of it.
fn speed(ids: &[&str], out: bool, secs: f64) {
    let room = Room::with(ids);
    let mut cast = stage::cast(&Room::with(if out { ids } else { &[] }));
    cast[0].armed = Some((15, 0));
    let t = std::time::Instant::now();
    let mut w = stage::build(&room);
    println!("built in {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    stage::enter(&mut w, &cast);
    stage::run(&mut w, 1.0);
    let at: Vec<V3> = (0..5).map(|i| w.kin[w.people[i].seg[3] as usize].x).collect();
    let (mut p, mut v) = (Play::new(w), Views::default());
    let mut time = |p: &mut Play, name: &str, secs: f64, act: &mut dyn FnMut(&mut Play, u64)| {
        let (mut all, mut worst, n) = (0.0, 0.0f64, (secs * 60.0) as u64);
        for f in 0..n {
            act(p, f);
            let t = std::time::Instant::now();
            let since = p.world.tick;
            p.run(100);
            v.fill(&mut p.world, since);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            all += ms;
            worst = worst.max(ms);
        }
        println!("{name}: {:.2} ms a picture, worst {worst:.1}; {} awake, clouds {}, crumbs flying {}, pieces moving {}", all / n as f64, p.world.moving().len(), p.world.gas.clouds.len(), p.world.specks.moving(), p.world.debris.moving());
    };
    time(&mut p, "standing", secs, &mut |_, _| {});
    time(&mut p, "under fire", secs, &mut |p, f| {
        // One shot of the carbine every third of a second past or at each of the others in turn.
        if f % 20 != 0 { return; }
        let k = (f / 20) as usize % 4 + 1;
        let (from, to) = (at[0] + v3(0.0, 0.1, 0.6), at[k] + v3(0.0, 0.0, if f % 40 == 0 { 0.5 } else { 0.0 }));
        let d = (to - from).normalize();
        p.input(Input { kind: 101, a: [0.0, from.x, from.y, from.z, d.x, d.y, d.z, 0.0] });
    });
}

/// How smoke or dust goes: a shot in the open, then twice a second how much of it is left, where it is, how far it has spread, and how dark it looks
/// from above at its thickest.
fn smoke(ids: &[&str], what: &str, secs: f64) {
    let mut w = stage::place(ids);
    let (from, to, kind) = match what {
        "road" => (v3(-12.0, 1.4, 0.0), v3(-17.0, 1.2, 8.0), 100),
        "wall" => (v3(-12.0, 1.4, -6.0), v3(-6.33, 1.0, -9.1), 101),
        "passage" => (v3(-3.0, 1.7, 5.2), v3(-6.0, 1.4, 5.2), 100),
        "shop" => (v3(0.0, 1.4, 0.0), v3(4.0, 1.2, -1.0), 100),
        _ => panic!("road, wall, passage or shop"),
    };
    stage::run(&mut w, 0.2);
    let mut p = Play::new(w);
    let d = (to - from).normalize();
    p.input(Input { kind, a: [0.0, from.x, from.y, from.z, d.x, d.y, d.z, 0.0] });
    let mut cost = 0.0;
    for k in 0..=(secs * 2.0) as u64 {
        let (mut sum, mut at, mut sq, mut dust) = (0.0, V3::ZERO, 0.0, 0.0);
        for c in &p.world.gas.clouds { sum += c.area; at += c.now(p.world.tick, p.world.rates.h).0 * c.area; if c.of != sim::gas::SMOKE { dust += c.area; } }
        let at = at / f64::max(sum, 1e-12);
        for c in &p.world.gas.clouds { sq += c.area * ((c.now(p.world.tick, p.world.rates.h).0 - at).length_squared() + c.spread.trace()); }
        // Optical depth looking straight down through the middle of each, and the most of it that lies under the ground.
        let mut deep = 0.0f64;
        for q in p.world.gas.clouds.iter().map(|c| c.now(p.world.tick, p.world.rates.h).0) {
            let t: f64 = p.world.gas.clouds.iter().map(|c| { let (x, s) = (c.now(p.world.tick, p.world.rates.h).0 - q, c.spread.0); let v = (s[0] + s[2]) * 0.5; c.area / (2.0 * PI * v) * exp(-0.5 * (x.x * x.x + x.z * x.z) / v) }).sum();
            deep = deep.max(t);
        }
        let under: f64 = p.world.gas.clouds.iter().filter(|c| { let q = c.now(p.world.tick, p.world.rates.h).0; p.world.air.outside(q).is_some_and(|o| o.ground(q.x, q.z).is_some_and(|g| q.y < g - 0.02 && g < 1.2)) }).map(|c| c.area).sum::<f64>() / f64::max(sum, 1e-12);
        let (mut go, mut air) = (V3::ZERO, V3::ZERO);
        for c in &p.world.gas.clouds { go += c.v * c.area / f64::max(sum, 1e-12); air += p.world.air.at(c.now(p.world.tick, p.world.rates.h).0) * c.area / f64::max(sum, 1e-12); }
        println!("{:4.1} s: {:4} clouds, {:3} of them banks, goes {:5.2} {:5.2} {:5.2} in {:5.2} {:5.2}, {:.4} m2 ({:.4} dust), middle ({:6.2} {:5.2} {:6.2}), {:.2} m wide, thickest {:.4}, {:.0}% under, {:.2} ms", k as f64 * 0.5, p.world.gas.clouds.len(), p.world.gas.clouds.iter().filter(|c| c.bank).count(), go.x, go.y, go.z, air.x, air.z, sum, dust, at.x, at.y, at.z, (sq / f64::max(sum, 1e-12) / 3.0).sqrt(), deep, under * 100.0, cost);
        if p.world.gas.clouds.is_empty() && k > 1 { break; }
        let t = std::time::Instant::now();
        p.run(3000);
        cost = t.elapsed().as_secs_f64() * 1e3 / 30.0;
    }
}

const COURSES: [(&str, &[[f64; 2]]); 14] = [
    ("kerb", &[[-7.6, 3.0], [-11.0, 3.0], [-7.6, 3.0]]),
    ("kerb far", &[[-14.2, 0.0], [-17.2, 0.0], [-14.2, 0.0]]),
    ("kerb slant", &[[-7.4, 4.9], [-10.8, 8.3], [-7.4, 4.9]]),
    ("kerb shallow", &[[-8.7, 7.9], [-10.0, 12.4], [-8.7, 7.9]]),
    ("kerb edge", &[[-9.15, 7.9], [-9.15, 12.4], [-9.15, 7.9]]),
    ("kerb by lamp", &[[-7.6, -5.4], [-10.6, -5.4], [-7.6, -5.4]]),
    ("over", &[[-7.4, 3.0], [-17.4, 5.0]]),
    ("crown", &[[-12.6, -8.0], [-12.6, 8.0]]),
    ("skip", &[[-12.9, 2.9], [-12.9, -5.5], [-9.2, -5.5], [-9.25, -0.2], [-7.8, -0.2]]),
    ("passage up", &[[-8.0, 5.2], [-6.0, 5.2], [5.7, 5.2]]),
    ("passage down", &[[5.7, 5.2], [-6.0, 5.2], [-8.0, 5.2]]),
    ("slope up", &[[-4.0, 5.2], [4.0, 5.2]]),
    ("slope down", &[[4.0, 5.2], [-4.0, 5.2]]),
    ("cone", &[[-10.4, 1.3], [-13.4, 1.3]]),
];

fn walk(ids: &[&str], what: &str, who: &str, runs: usize, aside: f64) {
    let speeds: Vec<f64> = std::env::var("PACE").map_or(vec![0.6, 1.45, 2.6], |x| x.split(',').map(|v| v.parse().unwrap()).collect());
    use std::sync::atomic::{AtomicUsize, Ordering};
    let mut world = if let Some(x) = ids[0].strip_prefix("flat") { level(x) } else { stage::place(ids) };
    world.step();
    let jobs: Vec<(usize, f64, usize)> = (0..COURSES.len()).filter(|&c| what == "all" || what.split(',').any(|x| COURSES[c].0 == x)).flat_map(|c| speeds.iter().copied().flat_map(move |v| (0..runs).map(move |k| (c, v, k)))).collect();
    let (next, done) = (AtomicUsize::new(0), std::sync::Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..2 { s.spawn(|| loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let Some(&(c, v, k)) = jobs.get(i) else { break };
        let path = COURSES[c].1;
        let (a, b) = (v3(path[0][0], 0.0, path[0][1]), v3(path[1][0], 0.0, path[1][1]));
        let to = (b - a).normalize();
        // Each run starts a little further on and to one side, so that the feet come to the edge differently.
        let at = a + to * (0.13 * k as f64) + v3(to.z, 0.0, -to.x) * (0.06 * (k as f64 - 2.5));
        let mut w = world.clone();
        w.record_events = false;
        let at = v3(at.x, w.under(v3(at.x, 2.0, at.z), 4.0).unwrap(), at.z);
        let yaw = to.x.atan2(to.z) + aside;
        let part = if who == "player" { stage::Part::player(at, yaw) } else { stage::Part::new(who, at, yaw) };
        let p = stage::enter(&mut w, &[part])[0];
        w.people[p].balance.rng = sim::math::Rng::new(k as u64 + 1);
        stage::run(&mut w, 0.6);
        let way: f64 = path.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum();
        done.lock().unwrap().push((i, stage::walk(&mut w, p, &path[1..], v, aside, way / v.min(1.0) * 1.4 + 4.0)));
    }); });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    for (n, t) in done.chunks(runs).enumerate() {
        let (c, v, _) = jobs[n * runs];
        let fell: Vec<String> = t.iter().filter_map(|(_, t)| t.fell.map(|(s, p)| format!("{:.1} {:.2} {:.1} at {s:.1} s", p.x, p.y, p.z)).or((!t.there).then(|| "late".into()))).collect();
        println!("{:13} {v:4.2} m/s: {} of {runs}, {:.1} s  {}", COURSES[c].0, t.iter().filter(|t| t.1.there).count(), t.iter().map(|t| t.1.secs).sum::<f64>() / runs as f64, fell.join("; "));
    }
}

/// Level ground to compare with; `flat:KERB:FALL:SPLAY` has the street's kerb line with a step of so many mm, a road that rises so many mm to its crown, and kerbstones with their edge cut off by so many mm.
fn level(x: &str) -> World {
    let mut w = World::new(serde_json::from_slice(&stage::read("spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    let v: Vec<f64> = x.split(':').skip(1).map(|v| v.parse::<f64>().unwrap() * 1e-3).collect();
    let (kerb, fall) = (v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0));
    let splay = v.get(2).copied().unwrap_or(0.0);
    let kerbstone = |s: f64| [[0.0, -0.2], [0.0, -splay], [splay, 0.0], [0.15, 0.0], [0.15, -0.2]].iter().flat_map(|p| [-30.0, 30.0].map(|z| v3(s * p[0], p[1], z))).collect::<Vec<_>>();
    for (x, s) in [(-9.15, 1.0), (-15.65, -1.0)] { w.add_collider(0, parry3d_f64::shape::SharedShape::convex_hull(&kerbstone(s)).unwrap(), Pose::from_translation(v3(x, 0.0, 0.0)), c, sim::world::L_WORLD, !0); }
    w.add_static_box(v3(4.5, 0.1, 30.0), v3(-4.5, -0.1, 0.0), Q::IDENTITY, c);
    let a = libm::atan2(fall, 3.25);
    let l = 1.625 / a.cos();
    for s in [-1.0, 1.0] { w.add_static_box(v3(l, 0.1, 30.0), v3(-12.4 + s * 1.625, 0.5 * fall - kerb - 0.1 * a.cos(), 0.0) - V3::X * (s * 0.1 * a.sin()), Q::from_rotation_z(-s * a), c); }
    w.add_static_box(v3(4.0, 0.1, 30.0), v3(-19.8, -0.1, 0.0), Q::IDENTITY, c);
    w
}

/// Where they stand, and which way they are sent.
const PLACES: [(&str, [f64; 2], [f64; 2]); 7] = [
    ("road", [-12.4, 4.0], [0.0, 1.0]),
    ("shopfront", [-6.9, 8.0], [1.0, 0.0]),
    ("kerb down", [-8.9, 10.0], [-1.0, 0.0]),
    ("kerb up", [-9.6, 10.0], [1.0, 0.0]),
    ("bollard", [-8.25, 0.6], [-1.0, 0.0]),
    ("skip", [-9.65, -1.9], [-1.0, 0.0]),
    ("passage", [0.0, 5.2], [-1.0, 0.0]),
];

fn falls(ids: &[&str], what: &str, runs: usize) {
    let mut world = stage::place(ids);
    world.step();
    let jobs: Vec<(usize, bool, usize)> = (0..PLACES.len()).filter(|&c| what == "all" || what.split(',').any(|x| PLACES[c].0 == x)).flat_map(|c| [false, true].into_iter().flat_map(move |alive| (0..runs).map(move |k| (c, alive, k)))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..2 { s.spawn(|| loop {
        let Some(&(c, alive, k)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
        let (name, at, d) = PLACES[c];
        let mut w = world.clone();
        let turn = Q::from_rotation_y((k as f64 - 0.5 * (runs - 1) as f64) * 0.25);
        let d = turn * v3(d[0], 0.0, d[1]);
        let at = v3(at[0], w.under(v3(at[0], 2.0, at[1]), 4.0).unwrap(), at[1]);
        let yaw = d.x.atan2(d.z) + [0.0, PI, 0.5 * PI][k % 3];
        let p = stage::enter(&mut w, &[stage::Part { taught: alive, ..stage::Part::new(&format!("p0{}", k % 4 + 1), at, yaw) }])[0];
        if alive {
            stage::run(&mut w, 0.5);
            let chest = w.kin[w.people[p].seg[sim::person::CHEST] as usize].x;
            for n in 0..3 {
                let from = chest - d * 3.0 + v3(0.0, 0.1, 0.0);
                let to = chest + v3(0.03 * n as f64, 0.06 * (n as f64 - 1.0), 0.02 * n as f64);
                w.fire(&sim::damage::Muzzle { kind: failure::Kind::FiveFiveSix, gun: 1, dt: 0.0, pos: from, dir: (to - from).normalize(), vel: (to - from).normalize() * 900.0, gas_mass: 1.65e-3, gas_pressure: 35e6, gas_temperature: 1400.0 });
                stage::run(&mut w, 0.1);
            }
            stage::run(&mut w, 1.5);
        }
        w.step();
        let mut b = w.people[p].clone();
        b.set_tone(&mut w, 0.0);
        w.people[p] = b;
        if !alive { let b = w.people[p].seg[sim::person::CHEST]; let x = w.kin[b as usize].x; w.impulse_at(b, x, d * (50.0 + 15.0 * k as f64)); }
        let r = stage::settle(&mut w, &[p], 6.0);
        let x = w.kin[w.people[p].seg[0] as usize].x;
        println!("{name:10} {} {k}: still after {:.2} s, {:.1} mm deep on the way ({}), {:.1} at rest, creeps {:.2} mm, fastest {:.1} m/s, highest {:.2}, lies at {:.2} {:.2} {:.2}{}", if alive { "shot" } else { "limp" }, r.still, r.deep * 1e3, r.into, r.lies * 1e3, r.creep * 1e3, r.fast, r.high, x.x, x.y, x.z, r.inside.map_or(String::new(), |(s, t)| format!(", INSIDE: part {s} at {t:.2} s")));
    }); });
}

/// Everyone pushed over with the pistol in hand, and who is on his feet ten seconds later.
fn rise(ids: &[&str], what: &str) {
    let mut world = stage::place(ids);
    world.step();
    let places: Vec<_> = [("level", [-7.4, 1.4], [0.0, 1.0])].into_iter().chain(PLACES).filter(|p| what == "all" || what.split(',').any(|x| x == p.0)).collect();
    let jobs: Vec<(usize, usize, f64)> = (0..places.len()).flat_map(|c| (1..=5).flat_map(move |k| [180.0, 220.0].map(|j| (c, k, j)))).collect();
    let (next, done) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![(0, 0, 0, String::new()); places.len()]));
    std::thread::scope(|s| for _ in 0..2 { s.spawn(|| loop {
        let Some(&(c, k, j)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
        let (_, at, d) = places[c];
        let d = v3(d[0], 0.0, d[1]);
        let mut w = world.clone();
        w.record_events = false;
        let at = v3(at[0], w.under(v3(at[0], 2.0, at[1]), 4.0).unwrap(), at[1]);
        // Pushed in the chest, so he falls on his back.
        let p = stage::enter(&mut w, &[stage::Part { armed: Some((15, 0)), ..stage::Part::new(&format!("p0{k}"), at, (-d.x).atan2(-d.z)) }])[0];
        stage::run(&mut w, 1.0);
        let b = w.people[p].seg[sim::person::CHEST] as usize;
        for _ in 0..(0.2 / w.rates.h) as u64 { w.kin[b].f = d * (j / 0.2); w.step(); }
        w.kin[b].f = V3::ZERO;
        let (mut fell, mut stood) = (false, None);
        for i in 0..200 {
            stage::run(&mut w, 0.05);
            let q = &w.people[p];
            let hips = w.origin(q.seg[0]);
            let high = (hips.y - w.under(hips, 2.0).unwrap_or(q.balance.floor)) / q.leg;
            fell |= high < 0.4;
            if high < 0.85 { stood = None; } else if fell && stood.is_none() { stood = Some(i as f64 * 0.05); }
        }
        let mut done = done.lock().unwrap();
        let r = &mut done[c];
        r.0 += 1;
        r.1 += fell as usize;
        r.2 += (fell && stood.is_some()) as usize;
        r.3 += &match (fell, stood) { (false, _) => " -".into(), (_, None) => " no".into(), (_, Some(t)) => format!(" {t:.1}") };
    }); });
    for ((name, ..), r) in places.iter().zip(done.into_inner().unwrap()) { println!("{name:10} {} pushed, {} down, {} up again, after s{}", r.0, r.1, r.2, r.3); }
}

fn flee(ids: &[&str], runs: usize, secs: f64) {
    let room = Room::with(ids);
    let mut world = stage::build(&room);
    let cast: Vec<stage::Part> = stage::cast(&room).into_iter().map(|p| stage::Part { soft: false, ..p }).collect();
    let who = stage::enter(&mut world, &cast);
    stage::run(&mut world, 1.0);
    let gun = world.people[who[0]].com(&world).0 + v3(0.0, 0.4, 0.0);
    for &p in &who[1..] {
        let at = world.people[p].com(&world).0;
        for nerve in [0.3, 0.8] {
            let t = std::time::Instant::now();
            let way = sim::person::escape::escape(&world, at, gun, 0.0, nerve, &[], &mut sim::math::Rng::new(3)).unwrap_or_default();
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let e = way.turns.last().map_or(at, |t| v3(t[0], 0.0, t[1]));
            println!("plan from {:.1} {:.1} by {:?}: hidden {:?}, {ms:.1} ms", at.x, at.z, way.turns.iter().map(|t| t.map(|x| (x * 10.0).round() / 10.0)).collect::<Vec<_>>(), [0.55, 0.9, 1.25].map(|h| !sim::person::escape::seen(&world, gun, v3(e.x, h, e.z))));
        }
    }
    for k in 0..runs {
        let mut w = world.clone();
        stage::run(&mut w, 0.37 * k as f64);
        let was: Vec<V3> = who.iter().map(|&p| w.people[p].com(&w).0).collect();
        let eye = was[0] + v3(0.0, 0.5, 0.0);
        let mut low = vec![None; who.len()];
        let (mut far, mut past) = (vec![0.0f64; who.len()], vec![0.0f64; who.len()]);
        let mut worst = 0.0f64;
        for t in 0..(secs * 60.0) as u64 {
            if t % 40 == 0 && t < 200 {
                let at = was[1 + (t / 40) as usize % 4];
                let to = at + v3(0.0, 0.3, 0.0) + (at - eye).cross(V3::Y).normalize() * 0.8;
                let d = (to - eye).normalize();
                w.fire(&sim::damage::Muzzle { kind: failure::Kind::Nine, gun: 0, dt: 0.0, pos: eye + d * 0.4, dir: d, vel: d * 360.0, gas_mass: 0.35e-3, gas_pressure: 35e6, gas_temperature: 1400.0 });
            }
            let c = std::time::Instant::now();
            for _ in 0..100 { w.step(); }
            worst = worst.max(c.elapsed().as_secs_f64() * 1e3);
            for (i, &p) in who.iter().enumerate() {
                let (q, x) = (&w.people[p], w.kin[w.people[p].seg[0] as usize].x);
                past[i] += (q.com(&w).1.length() - past[i]) * 0.05;
                far[i] = far[i].max(past[i]);
                if low[i].is_none() && w.under(x, 3.0).is_none_or(|g| x.y - g < 0.32 * q.leg) { low[i] = Some((t as f64 / 60.0, past[i])); }
            }
        }
        for (i, &p) in who.iter().enumerate().skip(1) {
            let (q, c) = (&w.people[p], w.people[p].com(&w).0);
            let hid = [0.0, 0.35].map(|h| !sim::person::escape::seen(&w, eye, c + v3(0.0, h, 0.0)));
            println!("{k} {}: from {:.1} {:.1} to {:.1} {:.1} {:.1}, {:.1} m from the gun before, {:.1} after, belly {} chest {}, ran {:.1} m/s, {}{}", q.def.id, was[i].x, was[i].z, c.x, c.y, c.z, (was[i] - eye).length(), (c - eye).length(), if hid[0] { "hidden" } else { "seen" }, if hid[1] { "hidden" } else { "seen" }, far[i], q.instinct.as_ref().map_or(String::new(), |d| d.tell(q, &w).split(' ').last().unwrap().to_string()), low[i].map_or(String::new(), |(t, v)| format!(", went down at {t:.1} s from {v:.1} m/s")));
        }
        println!("{k} worst picture {worst:.1} ms");
    }
}

const TARGETS: [(&str, failure::Kind, [f64; 3], [f64; 3]); 15] = [
    ("shop tile", failure::Kind::FiveFiveSix, [1.2, 1.4, -1.0], [1.22, 0.66, -3.742]),
    ("riser", failure::Kind::FiveFiveSix, [-10.0, 1.3, 7.3], [-6.33, 0.30, 7.4]),
    ("brick up", failure::Kind::FiveFiveSix, [-10.5, 1.5, -1.6], [-6.33, 4.2, -1.75]),
    ("house front", failure::Kind::FiveFiveSix, [-10.5, 1.5, 9.4], [-6.33, 4.2, 9.5]),
    ("shutter", failure::Kind::Nine, [-9.5, 1.4, -7.6], [-6.33, 1.3, -8.0]),
    ("plate", failure::Kind::Nine, [-9.5, 1.4, 7.0], [-6.26, 1.5, 7.46]),
    ("plate buck", failure::Kind::Buck, [-9.5, 1.4, 7.0], [-6.26, 1.5, 7.46]),
    ("sash", failure::Kind::Nine, [-9.5, 1.4, -2.4], [-6.142, 4.65, -2.655]),
    ("shelter", failure::Kind::Nine, [-14.5, 1.4, -10.2], [-17.72, 1.3, -10.55]),
    ("skip", failure::Kind::FiveFiveSix, [-7.4, 1.4, -1.5], [-10.05, 0.7, -1.7]),
    ("road", failure::Kind::FiveFiveSix, [-8.0, 1.5, 3.0], [-12.0, 0.0, 3.4]),
    ("kerb", failure::Kind::FiveFiveSix, [-12.0, 1.2, 6.0], [-9.15, -0.03, 6.1]),
    ("lamp", failure::Kind::Nine, [-12.0, 1.4, 7.3], [-8.72, 1.5, 7.2]),
    ("passage wall", failure::Kind::FiveFiveSix, [0.6, 1.9, 5.8], [0.0, 1.6, 3.98]),
    ("passage floor", failure::Kind::FiveFiveSix, [-3.0, 1.8, 5.2], [0.5, 0.5, 5.4]),
];

fn shatter(ids: &[&str], what: &str, secs: f64) {
    let mut world = stage::place(ids);
    world.step();
    for (name, kind, from, to) in TARGETS.iter().filter(|t| what == "all" || what.split(',').any(|x| x == t.0)) {
        let mut w = world.clone();
        let (from, to) = (v3(from[0], from[1], from[2]), v3(to[0], to[1], to[2]));
        let d = (to - from).normalize();
        let (gun, speed, gas) = match kind { failure::Kind::Nine => (0, 360.0, 0.35e-3), failure::Kind::Buck => (2, 400.0, 1.9e-3), _ => (1, 900.0, 1.65e-3) };
        let hit = w.cast(from, d, 30.0, |_, _| true).map(|h| (sim::damage::stuff(w.colliders[h.collider as usize].mat), from + d * h.t));
        w.fire(&sim::damage::Muzzle { kind: *kind, gun, dt: 0.0, pos: from, dir: d, vel: d * speed, gas_mass: gas, gas_pressure: 35e6, gas_temperature: 1400.0 });
        let t = std::time::Instant::now();
        stage::run(&mut w, 1.0);
        let first = t.elapsed().as_secs_f64() * 1e3 / 60.0;
        stage::run(&mut w, secs - 1.0);
        // Pieces and specks at rest, by how far their lowest corner lies from what is under them.
        let mut through = 0;
        let (mut n, mut lost, mut off, mut big, mut mass) = (0, 0, (f64::INFINITY, f64::NEG_INFINITY), 0.0f64, 0.0);
        let mut areas = vec![];
        for c in &w.debris.chips {
            if !c.alive { lost += 1; if c.x.y < -2.5 { through += 1; } continue; }
            if let Some(g) = &c.glass { areas.push(g.area); big = big.max(g.mass()); mass += g.mass(); }
            if std::env::var("SHOW").is_ok() { let l = c.low(&w); let g = w.under(l + V3::Y * 0.1, 3.0); if c.on.is_none() || g.is_none_or(|g| (l.y - g).abs() > 0.005) { println!("  {:?} on {:?} at {:.3?} low {:.3} over {:.3?} speed {:.3} turning {:.1} mass {:.2} g, inside {}", sim::damage::stuff(c.mat), c.on, c.x.to_array(), l.y, g.map(|g| l.y - g), c.v.length(), c.w.length(), c.mass() * 1e3, w.filled(c.x, 0.0001)); } }
            if c.on != Some(0) { continue; }
            n += 1;
            let low = c.low(&w);
            if let Some(g) = w.under(low + V3::Y * 0.1, 3.0) { off = (off.0.min(low.y - g), off.1.max(low.y - g)); } else { lost += 1; }
        }
        let (mut sn, mut soff) = (0, (f64::INFINITY, f64::NEG_INFINITY));
        for s in w.specks.live().filter(|s| s.resting() && s.on == 0) { sn += 1; if let Some(g) = w.under(s.pos + V3::Y * 0.05, 3.0) { soff = (soff.0.min(s.pos.y - g), soff.1.max(s.pos.y - g)); } }
        areas.sort_by(|a, b| b.total_cmp(a));
        println!("{name:13} hit {:?} at {:.2?}: {} pieces, {} lying {:.1} to {:.1} mm over the ground, {} moving, {lost} gone, {through} of them through the ground; {} specks lying {:.1} to {:.1} mm, {} moving; glass {mass:.1} kg, heaviest {big:.2} kg, largest {:.2?} m2; {first:.1} ms a picture", hit.map(|h| h.0), hit.map(|h| h.1.to_array()), w.debris.chips.len(), n, off.0 * 1e3, off.1 * 1e3, w.debris.moving(), sn, soff.0 * 1e3, soff.1 * 1e3, w.specks.moving(), &areas[..areas.len().min(5)]);
    }
}

fn fetch(ids: &[&str]) {
    use sim::play::input;
    let mut world = if let Some(x) = ids.first().and_then(|i| i.strip_prefix("flat")) { level(x) } else { stage::place(ids) };
    world.step();
    // Ahead and aside of him, turned, on which side: a set that is got about as often as not on a level floor.
    const LAID: [[f64; 4]; 8] = [[0.0, 0.5, 0.0, 1.0], [0.0, 0.5, 0.0, -1.0], [-0.3, 0.6, 0.8, 1.0], [-0.3, 0.6, 0.8, -1.0], [0.5, 0.5, 2.0, -1.0], [0.3, 0.6, 0.4, -1.0], [-0.2, 0.7, 0.3, 1.0], [0.2, 0.5, -0.5, -1.0]];
    for (name, at, yaw) in [("level", [-7.6, 9.0], 0.0), ("level", [-4.6, 0.1], 0.5), ("kerb from the road", [-9.55, 10.0], 0.5), ("kerb from the footway", [-8.8, 10.0], -0.5), ("up the slope", [0.0, 5.2], 0.5), ("down the slope", [0.0, 5.2], -0.5), ("across the slope", [0.0, 4.6], 0.0)] {
        let yaw = yaw * PI;
        let Some(y) = world.under(v3(at[0], 2.0, at[1]), 4.0) else { continue };
        let (at, q) = (v3(at[0], y, at[1]), rot_y(yaw));
        let mut row = String::new();
        let mut got = 0;
        for l in LAID.iter().take(std::env::var("N").map_or(8, |v| v.parse().unwrap())) {
            let mut w = world.clone();
            let p = stage::enter(&mut w, &[stage::Part::player(at, yaw)])[0];
            let mut g = Play::new(w);
            let to = at + q * v3(0.0, 0.25, 5.0);
            let raise = std::env::var("RAISE").map_or(1.0, |v| v.parse().unwrap());
            g.input(Input { kind: input::AIM, a: [p as f64, to.x, to.y, to.z, raise, 0.0, 0.0, 0.0] });
            g.run(3000);
            g.input(Input { kind: input::DROP, a: [p as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] });
            g.run(3000);
            stage::lay(&mut g.world, 0, at + q * v3(l[0], 0.0, l[1]), yaw + l[2], l[3]);
            g.run(3600);
            let lay = g.world.origin(g.world.guns[0].body);
            g.input(Input { kind: input::FETCH, a: [p as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] });
            let (mut t, mut step) = (0.0, None);
            while g.world.people[p].shooter.as_ref().is_some_and(|s| s.gun.is_none()) && t < 11.0 {
                g.run(600);
                t += 0.1;
                let now = g.world.people[p].shooter.as_ref().and_then(|s| s.jobs.front().copied());
                if now != step && std::env::var("SHOW").is_ok() { let c = g.world.people[p].com(&g.world); println!("  {t:.1} {now:?} at {:.2} {:.2} {:.2}, cmd {:?}", c.0.x - at.x, c.0.y - at.y, c.0.z - at.z, g.world.people[p].cmd); }
                step = now;
            }
            g.run(6000);
            let up = g.world.origin(g.world.guns[0].body).y - lay.y > 0.4;
            got += up as usize;
            row += &if up { format!(" {t:.1}") } else { " no".into() };
        }
        println!("{name} yaw {yaw:.1}: got {got} of {}, after s:{row}", LAID.len());
    }
}
