//! street WHAT [AREAS] [...]: checks of the simulation outdoors that print numbers. AREAS is a comma list, `street` when left out, `-` for the shop alone.
//! `smoke [road|wall|passage|shop] [SECONDS]`: one shot, and where its smoke and dust go.
//! `list`: ids of everything in the joined room.  `map`: the ground people can walk on, and the breeze.  `speed [in|out] [SECONDS]`: ms a picture for the game's cast of five in the shop or in the street, standing, then under fire.
use sim::math::*;
use sim::play::{Input, Play};
use sim::scene::Room;
use sim::stage;
use sim::view::Views;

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
        for c in &p.world.gas.clouds { sum += c.area; at += c.now(&p.world) * c.area; if c.of != sim::gas::SMOKE { dust += c.area; } }
        let at = at / f64::max(sum, 1e-12);
        for c in &p.world.gas.clouds { sq += c.area * ((c.now(&p.world) - at).length_squared() + c.spread.trace()); }
        // Optical depth looking straight down through the middle of each, and the most of it that lies under the ground.
        let mut deep = 0.0f64;
        for q in p.world.gas.clouds.iter().map(|c| c.now(&p.world)) {
            let t: f64 = p.world.gas.clouds.iter().map(|c| { let (x, s) = (c.now(&p.world) - q, c.spread.0); let v = (s[0] + s[2]) * 0.5; c.area / (2.0 * PI * v) * exp(-0.5 * (x.x * x.x + x.z * x.z) / v) }).sum();
            deep = deep.max(t);
        }
        let under: f64 = p.world.gas.clouds.iter().filter(|c| { let q = c.now(&p.world); p.world.air.outside(q).is_some_and(|o| o.ground(q.x, q.z).is_some_and(|g| q.y < g - 0.02 && g < 1.2)) }).map(|c| c.area).sum::<f64>() / f64::max(sum, 1e-12);
        let (mut go, mut air) = (V3::ZERO, V3::ZERO);
        for c in &p.world.gas.clouds { go += c.v * c.area / f64::max(sum, 1e-12); air += p.world.air.at(c.now(&p.world)) * c.area / f64::max(sum, 1e-12); }
        println!("{:4.1} s: {:4} clouds, {:3} of them banks, goes {:5.2} {:5.2} {:5.2} in {:5.2} {:5.2}, {:.4} m2 ({:.4} dust), middle ({:6.2} {:5.2} {:6.2}), {:.2} m wide, thickest {:.4}, {:.0}% under, {:.2} ms", k as f64 * 0.5, p.world.gas.clouds.len(), p.world.gas.clouds.iter().filter(|c| c.bank).count(), go.x, go.y, go.z, air.x, air.z, sum, dust, at.x, at.y, at.z, (sq / f64::max(sum, 1e-12) / 3.0).sqrt(), deep, under * 100.0, cost);
        if p.world.gas.clouds.is_empty() && k > 1 { break; }
        let t = std::time::Instant::now();
        p.run(3000);
        cost = t.elapsed().as_secs_f64() * 1e3 / 30.0;
    }
}
