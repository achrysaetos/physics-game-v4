//! street WHAT [AREAS] [...]: checks of the simulation outdoors that print numbers. AREAS is a comma list, `street` when left out, `-` for the shop alone.
//! `list`: ids of everything in the joined room.  `speed [in|out] [SECONDS]`: ms a picture for the game's cast of five in the shop or in the street, standing, then under fire.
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
