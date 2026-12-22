//! The things in the street: loose ones stand still, glass breaks as its kind does, bullets go through what they
//! should, and people who fall on them lie on top of them.
use failure::Kind;
use sim::damage::Muzzle;
use sim::math::*;
use sim::person::{self, PersonDef, CHEST};
use sim::scene::{self, Placed, Room};
use sim::world::*;
use std::sync::Arc;

struct Street { w: World, room: Room, placed: Placed }

fn street() -> Street {
    let read = |p: &str| std::fs::read(format!("{}/../{p}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    let room: Room = serde_json::from_slice(&read("web/areas/street/area.json")).unwrap();
    let placed = scene::load(&mut w, &room);
    w.step();
    Street { w, room, placed }
}

fn run(w: &mut World, t: f64) { for _ in 0..(t / w.rates.h).round() as u64 { w.step(); } }

fn fire(w: &mut World, from: V3, to: V3) {
    let dir = (to - from).normalize();
    w.fire(&Muzzle { kind: Kind::Nine, gun: 0, dt: 0.0, pos: from, dir, vel: dir * 360.0, gas_mass: 0.35e-3, gas_pressure: 35e6, gas_temperature: 1400.0 });
}

#[test]
fn loose_things_stand_still() {
    let mut s = street();
    let at = |w: &World| -> Vec<(V3, Q)> { s.placed.props.iter().map(|&b| (w.kin[b as usize].x, w.kin[b as usize].q)).collect() };
    let was = at(&s.w);
    let mut bad = vec![];
    run(&mut s.w, 3.0);
    let late = at(&s.w);
    run(&mut s.w, 1.0);
    let now = at(&s.w);
    for i in 0..was.len() {
        let (d, a) = ((now[i].0 - was[i].0).length(), now[i].1.angle_between(was[i].1));
        let creep = (now[i].0 - late[i].0).length();
        if d > 4e-3 || a > 0.02 || creep > 2e-4 { bad.push(format!("{} moved {:.1} mm, turned {:.2} degrees, {:.2} mm in the last second", s.room.props[i].id, d * 1e3, a.to_degrees(), creep * 1e3)); }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn a_side_window_falls_out_and_a_windscreen_holds() {
    let mut s = street();
    let pane = |id: &str| s.room.panes.iter().position(|p| p.id == id).unwrap();
    let (side, screen) = (pane("car_fl"), pane("car_windscreen"));
    let mid = |i: usize| scene_at(&s.room, i);
    let (a, b) = (mid(side), mid(screen));
    fire(&mut s.w, a.0 + a.1 * 2.0, a.0);
    fire(&mut s.w, b.0 + b.1 * 2.0, b.0);
    run(&mut s.w, 1.5);
    let share = |i: usize| {
        let p = &s.w.damage.panes[i].pane;
        let up: f64 = (0..p.shards.len()).filter(|&k| p.is_standing(k)).map(|k| p.shards[k].area).sum();
        let all: f64 = p.shards.iter().map(|k| k.area).sum();
        (p.whole(), up, all)
    };
    let ((w0, up0, all0), (w1, up1, all1)) = (share(side), share(screen));
    println!("side window {up0:.3} of {all0:.3} m2 stands, windscreen {up1:.3} of {all1:.3}");
    assert!(!w0 && !w1, "both are hit");
    assert!((all0 - 0.306).abs() < 0.02 && (all1 - 0.971).abs() < 0.03, "the pieces make up the whole pane");
    assert!(up0 < 0.7 * all0, "tempered glass falls out");
    assert!(up1 > 0.98 * all1, "the film holds the windscreen");
}

/// Middle of a pane and the way out of the car.
fn scene_at(room: &Room, i: usize) -> (V3, V3) {
    let p = &room.panes[i];
    let (x, n) = (arr(p.pos), scene::quat(p.quat) * V3::Z);
    (x, if n.dot(x - v3(-10.26, 0.6, -8.6)) < 0.0 { -n } else { n })
}

#[test]
fn a_round_goes_through_a_door_and_stops_in_the_engine() {
    // How far across the car the round itself comes; ids from 2^31 on are its splinters.
    let reach = |s: &Street| s.w.damage.paths.iter().filter(|p| p.0 < 1 << 31).map(|p| p.2.x).fold(0.0, f64::min);
    let mut s = street();
    // Across the front seats: in by one door.
    fire(&mut s.w, v3(-7.5, 0.62, -8.35), v3(-10.26, 0.55, -8.35));
    run(&mut s.w, 0.012);
    let door = reach(&s);
    // Through the front corner into the block.
    let mut t = street();
    fire(&mut t.w, v3(-7.5, 0.80, -5.9), v3(-10.15, 0.42, -7.24));
    run(&mut t.w, 0.012);
    let block = reach(&t);
    println!("through the door it gets to x {door:.3}, through the corner to {block:.3}");
    assert!(door < -9.75, "stopped by the door at {door}");
    assert!(block > -10.42 && block < -9.6, "not stopped by the engine: {block}");
}

fn overlap(w: &World) -> (f64, String) {
    let mut worst = (0.0, String::new());
    for p in &w.pairs {
        if !matches!(w.bodies[p.a as usize].tag, sim::body::Tag::Segment { .. }) && !matches!(w.bodies[p.b as usize].tag, sim::body::Tag::Segment { .. }) { continue; }
        for q in &p.pts { if -q.sep > worst.0 { worst = (-q.sep, format!("{:?} {:?} {:?}", w.bodies[p.a as usize].tag, w.bodies[p.b as usize].tag, w.colliders[p.ca as usize].verts.is_some())); } }
    }
    worst
}

/// A limp person thrown at something: never deep in it, and at rest within the time.
fn thrown(name: &str, x: f64, z: f64, j: V3) -> Result<(), String> {
    let mut s = street();
    let f = std::fs::read(format!("{}/../spec/people/p02.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let d: Arc<PersonDef> = Arc::new(serde_json::from_slice(&f).unwrap());
    let w = &mut s.w;
    let floor = 2.2 - w.ray(v3(x, 2.2, z), v3(0.0, -1.0, 0.0), 3.0, |_, _| false).unwrap().t;
    let p = person::spawn(w, d, v3(x, floor, z), (-j.x).atan2(-j.z));
    w.step();
    let mut b = w.people[p].clone(); b.set_tone(w, 0.0); w.people[p] = b;
    let chest = w.people[p].seg[CHEST];
    let at = w.kin[chest as usize].x;
    w.impulse_at(chest, at, j);
    let segs = w.people[p].seg.to_vec();
    let (mut deep, mut rest, mut last) = ((0.0, String::new()), 0.0, 0.0);
    // A collar bone hung over the skip's rim has its middle 5 mm from the steel at a depth that is allowed below.
    for ms in 0..3500 {
        run(w, 1e-3);
        let o = overlap(w);
        rest = o.0;
        if ms > 200 && o.0 > deep.0 { deep = (o.0, format!("{} at {ms} ms", o.1)); }
        if segs.iter().any(|&b| w.kin[b as usize].v.length() > 0.05) { last = ms as f64 * 1e-3; }
        for (k, &b) in segs.iter().enumerate() { if ms % 20 == 0 && w.filled(w.kin[b as usize].x, 0.004) { return Err(format!("{name}: segment {k} is inside something after {ms} ms")); } }
    }
    println!("{name}: {:.1} mm deep at worst ({}), {:.1} mm at the end, last moved at {last:.2} s", deep.0 * 1e3, deep.1, rest * 1e3);
    // On hard ground a head or a hand goes in three centimetres for a moment.
    if deep.0 > 0.035 || rest > 8e-3 { return Err(format!("{name}: {:.0} mm deep ({}), {:.1} mm at the end", deep.0 * 1e3, deep.1, rest * 1e3)); }
    Ok(())
}

#[test]
fn people_fall_on_things_and_not_into_them() {
    let list: Vec<(&'static str, f64, f64, V3)> = vec![
        ("car side", -9.0, -8.4, v3(-190.0, 0.0, 0.0)),
        ("car bonnet", -10.3, -6.0, v3(0.0, 0.0, -190.0)),
        ("car boot", -10.2, -11.1, v3(0.0, 0.0, 190.0)),
        ("car wing", -11.6, -6.9, v3(190.0, 0.0, 0.0)),
        ("skip side", -9.0, -1.9, v3(-190.0, 0.0, 0.0)),
        ("skip end", -10.9, 0.55, v3(0.0, 0.0, -190.0)),
        ("covered car side", -13.2, 9.6, v3(-190.0, 0.0, 0.0)),
        ("covered car front", -14.6, 6.9, v3(0.0, 0.0, 190.0)),
        ("barrier", -10.2, 12.2, v3(0.0, 0.0, 190.0)),
        ("cones", -9.0, 0.4, v3(-190.0, 0.0, 60.0)),
        ("slabs", -9.1, 1.9, v3(-190.0, 0.0, 0.0)),
        ("bins", -7.5, -7.7, v3(190.0, 0.0, 0.0)),
        ("sacks", -7.7, -5.8, v3(-190.0, 0.0, 0.0)),
        ("blackboard", -8.2, 6.9, v3(0.0, 0.0, 190.0)),
        ("cafe table", -8.0, 11.0, v3(190.0, 0.0, 0.0)),
        ("bollard", -8.0, 0.6, v3(-190.0, 0.0, 0.0)),
        ("litter bin", -8.0, -7.0, v3(-190.0, 0.0, 0.0)),
        ("shelter", -16.8, -12.0, v3(-190.0, 0.0, 0.0)),
        ("cabinet", -17.1, 10.5, v3(-190.0, 0.0, 0.0)),
    ];
    let bad: Vec<String> = std::thread::scope(|t| {
        let all: Vec<_> = list.into_iter().map(|(n, x, z, j)| t.spawn(move || thrown(n, x, z, j))).collect();
        all.into_iter().filter_map(|h| h.join().unwrap().err()).collect()
    });
    assert!(bad.is_empty(), "{bad:#?}");
}
