//! Falls through the real room: bodies that end up still, whole, and on the right side of everything; and shots
//! that fall the same way twice but another way when the aim moves by a hand.
use failure::Kind;
use sim::damage::Muzzle;
use sim::math::*;
use sim::person::{self, PersonDef, CHEST, PELVIS};
use sim::scene::{self, Room};
use sim::world::*;
use std::sync::Arc;

fn shop() -> World {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let r: Room = serde_json::from_str(include_str!("../../spec/room.json")).unwrap();
    scene::load(&mut w, &r);
    w
}

fn somebody(id: &str) -> Arc<PersonDef> {
    let f = std::fs::read(format!("{}/../spec/people/{id}.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    Arc::new(serde_json::from_slice(&f).unwrap())
}

fn limp(w: &mut World, p: usize) { let mut b = w.people[p].clone(); b.set_tone(w, 0.0); w.people[p] = b; }

fn shove(w: &mut World, p: usize, seg: usize, j: V3) {
    let b = w.people[p].seg[seg];
    let at = w.kin[b as usize].x;
    w.impulse_at(b, at, j);
}

/// Deepest overlap now between a person and anything else, or between two parts of one that may not overlap.
fn overlap(w: &World) -> (f64, String) {
    let mut worst = (0.0, String::new());
    for p in &w.pairs {
        if !matches!(w.bodies[p.a as usize].tag, sim::body::Tag::Segment { .. }) && !matches!(w.bodies[p.b as usize].tag, sim::body::Tag::Segment { .. }) { continue; }
        for q in &p.pts { if -q.sep > worst.0 { worst = (-q.sep, format!("{:?} {:?}", w.bodies[p.a as usize].tag, w.bodies[p.b as usize].tag)); } }
    }
    worst
}

/// Let it happen, then look: how deep anything went on the way, when the last segment came to rest, and what moved after that.
fn settle(w: &mut World, people: &[usize], name: &str) {
    let hz = (1.0 / w.rates.h).round() as u64;
    let (mut deep, mut last, mut rest) = ((0.0, String::new()), 0.0, (0.0, String::new()));
    let segs: Vec<u32> = people.iter().flat_map(|&p| w.people[p].seg.to_vec()).collect();
    for ms in 0..8000u64 {
        for _ in 0..hz / 1000 { w.step(); }
        let o = overlap(w);
        if o.0 > 0.0 { rest = o.clone(); }
        // Arms that hang straight down at the start first have to find their way off the ribs.
        if ms > 200 && o.0 > deep.0 { deep = (o.0, format!("{} at {ms} ms", o.1)); }
        if segs.iter().any(|&b| w.kin[b as usize].v.length() > 0.03) { last = ms as f64 * 1e-3; }
        if std::env::var("SHOW").is_ok() && ms % 250 == 249 {
            let (k, v) = segs.iter().enumerate().map(|(k, &b)| (k, w.kin[b as usize].v.length())).fold((0, 0.0), |a, x| if x.1 > a.1 { x } else { a });
            println!("{ms} ms: fastest person {} segment {} at {v:.4} m/s, {} awake", k / 22, k % 22, segs.iter().filter(|&&b| w.bodies[b as usize].awake).count());
        }
        if ms % 20 == 0 {
            for (k, &b) in segs.iter().enumerate() { assert!(!w.filled(w.kin[b as usize].x, 0.012), "{name}: segment {} inside the room's fabric after {ms} ms", k % 22); }
        }
    }
    let was: Vec<V3> = segs.iter().map(|&b| w.kin[b as usize].x).collect();
    for _ in 0..hz { w.step(); }
    let drift = segs.iter().zip(&was).map(|(&b, x)| (w.kin[b as usize].x - *x).length()).fold(0.0, f64::max);
    println!("{name}: still after {last:.2} s, {:.1} mm deep at worst ({}), {:.1} mm at rest ({}), {:.2} mm in the last second", deep.0 * 1e3, deep.1, rest.0 * 1e3, rest.1, drift * 1e3);
    assert!(last < 5.0, "{name}: still moving after {last} s");
    assert!(drift < 0.5e-3, "{name}: creeps {drift}");
    assert!(rest.0 < 6e-3, "{name}: lies {} m deep in {}", rest.0, rest.1);
    assert!(deep.0 < 0.03, "{name}: went {} m deep into {}", deep.0, deep.1);
}

#[test]
fn a_body_down_the_stairs_comes_to_rest() {
    let mut w = shop();
    let p = person::spawn(&mut w, somebody("p02"), v3(4.15, 1.02, -3.2), -PI / 2.0);
    w.step();
    limp(&mut w, p);
    shove(&mut w, p, CHEST, v3(-110.0, 0.0, 0.0));
    settle(&mut w, &[p], "stairs");
    assert!(w.kin[w.people[p].seg[PELVIS] as usize].x.x < 3.6, "never went down");
}

#[test]
fn a_body_over_the_railing_comes_to_rest() {
    let mut w = shop();
    let p = person::spawn(&mut w, somebody("p03"), v3(4.5, 1.02, -2.45), 0.0);
    w.step();
    limp(&mut w, p);
    shove(&mut w, p, CHEST, v3(0.0, 60.0, 170.0));
    shove(&mut w, p, PELVIS, v3(0.0, 130.0, 120.0));
    settle(&mut w, &[p], "railing");
}

#[test]
fn a_body_onto_a_body_comes_to_rest() {
    let mut w = shop();
    let a = person::spawn(&mut w, somebody("p04"), v3(-0.6, 0.0, -0.4), 0.0);
    w.step();
    limp(&mut w, a);
    shove(&mut w, a, CHEST, v3(0.0, 0.0, 60.0));
    let hz = (1.0 / w.rates.h) as u64;
    for _ in 0..2 * hz { w.step(); }
    let under = w.kin[w.people[a].seg[CHEST] as usize].x;
    let b = person::spawn(&mut w, somebody("p05"), v3(under.x + 1.35, 0.0, under.z), -PI / 2.0);
    w.step();
    limp(&mut w, b);
    shove(&mut w, b, CHEST, v3(-95.0, 0.0, 0.0));
    settle(&mut w, &[a, b], "pile");
}

/// Shoot a standing man and give back where everything lies three seconds later.
fn shot_down(at: V3) -> (u64, Vec<V3>) {
    let mut w = shop();
    let p = person::spawn(&mut w, somebody("p02"), v3(1.0, 0.0, 0.1), -PI / 2.0);
    let hz = (1.0 / w.rates.h) as u64;
    for _ in 0..hz / 2 { w.step(); }
    let from = v3(-3.0, 1.45, 0.1);
    let dir = (at - from).normalize();
    w.fire(&Muzzle { kind: Kind::Nine, gun: 0, dt: 0.0, pos: from, dir, vel: dir * 360.0, gas_mass: 0.35e-3, gas_pressure: 35e6, gas_temperature: 1400.0 });
    for _ in 0..3 * hz { w.step(); }
    (w.hash(), w.people[p].seg.iter().map(|&b| w.kin[b as usize].x).collect())
}

#[test]
fn the_same_shot_falls_the_same_way_and_a_hand_aside_another() {
    let (first, a) = shot_down(v3(1.0, 1.28, 0.1));
    let (second, _) = shot_down(v3(1.0, 1.28, 0.1));
    assert_eq!(first, second);
    let (_, b) = shot_down(v3(1.0, 1.28, 0.2));
    let apart = a.iter().zip(&b).map(|(x, y)| (*x - *y).length()).sum::<f64>() / a.len() as f64;
    println!("a hand aside: segments end {apart:.2} m apart on average");
    assert!(apart > 0.12, "{apart}");
}
