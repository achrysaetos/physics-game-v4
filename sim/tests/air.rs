use failure::Kind;
use sim::damage::Muzzle;
use sim::gas::SMOKE;
use sim::math::*;
use sim::scene::{self, Room};
use sim::view::{id, Views};
use sim::world::*;

fn shop() -> World {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let r: Room = serde_json::from_str(include_str!("../../spec/room.json")).unwrap();
    scene::load(&mut w, &r);
    w.step();
    w
}
/// A shot across the open floor, or with next to no powder so that only its hit shows.
fn fire(w: &mut World, from: V3, to: V3, powder: f64) {
    let dir = (to - from).normalize();
    w.fire(&Muzzle { kind: Kind::Nine, gun: 0, dt: 0.0, pos: from, dir, vel: dir * 360.0, gas_mass: 0.35e-3 * powder, gas_pressure: 35e6, gas_temperature: 1400.0 });
}
fn run(w: &mut World, t: f64) { for _ in 0..(t / w.rates.h).round() as u64 { w.step(); } }
const OPEN: (V3, V3) = (V3::new(-4.0, 1.4, 0.1), V3::new(4.0, 1.4, 0.1));

/// Light-blocking area of the smoke or the dust in the air, cm2.
fn area(w: &World, smoke: bool, side: impl Fn(V3) -> bool) -> f64 { w.gas.clouds.iter().filter(|c| (c.of == SMOKE) == smoke && side(c.at)).map(|c| c.area).sum::<f64>() * 1e4 }
fn joules(w: &World) -> f64 { w.gas.glow.iter().map(|g| g.joules).sum() }

#[test]
fn a_shot_leaves_the_smoke_that_was_weighed() {
    let mut w = shop();
    fire(&mut w, OPEN.0, OPEN.1, 1.0);
    run(&mut w, 0.004);
    let all = area(&w, true, |_| true);
    assert!((80.0..300.0).contains(&all), "{all} cm2, measured 80 to 300");
    let front = w.gas.clouds.iter().filter(|c| c.of == SMOKE).map(|c| c.at.x - OPEN.0.x).fold(0.0, f64::max);
    assert!((0.2..1.0).contains(&front), "after 4 ms it is {front} m ahead");
}

#[test]
fn no_two_flashes_match() {
    let mut w = shop();
    let light: Vec<f64> = (0..8).map(|_| { w.gas.glow.clear(); fire(&mut w, OPEN.0, OPEN.1, 1.0); run(&mut w, 0.012); joules(&w) }).collect();
    for (i, a) in light.iter().enumerate() { for b in &light[..i] { assert!((a / b - 1.0).abs() > 0.005, "{light:?}"); } }
    let (lo, hi) = light.iter().fold((f64::MAX, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
    assert!(hi > 1.8 * lo, "all about as bright: {light:?}");
}

#[test]
fn the_same_shot_gives_the_same_smoke() {
    let bits = || {
        let mut w = shop();
        fire(&mut w, OPEN.0, OPEN.1, 1.0);
        run(&mut w, 0.05);
        let mut v = Views::default();
        v.fill(&mut w, 0);
        [id::CLOUDS, id::GLOW, id::LIGHT].map(|i| v.of[i].iter().map(|x| x.to_bits()).collect::<Vec<_>>())
    };
    assert!(bits() == bits());
}

#[test]
fn most_plaster_dust_comes_out_of_the_far_side() {
    let mut w = shop();
    // The bay of the partition that has board on one face only.
    let (a, b) = (v3(-1.0, 1.25, 1.55), v3(3.4, 1.25, 1.55));
    fire(&mut w, a, b, 1e-6);
    let mut hit = None;
    for _ in 0..240 { w.step(); if let Some(c) = w.gas.clouds.iter().find(|c| c.of != SMOKE) { hit = Some(c.at.x); break; } }
    let x = hit.expect("no dust");
    run(&mut w, 0.02);
    let (near, far) = (area(&w, false, |p| p.x < x), area(&w, false, |p| p.x > x + 0.02));
    assert!(near > 4.0 && far > 2.0 * near, "near {near} cm2, far {far} cm2");
}

#[test]
fn nothing_vanishes_at_once() {
    let mut w = shop();
    fire(&mut w, OPEN.0, OPEN.1, 1.0);
    run(&mut w, 0.02);
    let total = |w: &World| area(w, true, |_| true) + area(w, false, |_| true);
    let mut was = total(&w);
    for k in 0..90 {
        run(&mut w, 1.0 / 60.0);
        let now = total(&w);
        // What goes, goes over to the haze a little at a time.
        assert!(now > was * 0.80 - 3.0, "{was} to {now} cm2 in picture {k}");
        was = now;
    }
    assert!(w.gas.clouds.iter().all(|c| c.at.is_finite() && c.spread.trace().is_finite() && c.area >= 0.0));
}

#[test]
fn haze_beside_walls_is_kept_and_stays_a_number() {
    let mut w = shop();
    // The air looks where the walls are when something first moves it.
    w.air.push(V3::new(0.0, 1.4, 0.0), V3::X * 0.1, 0.3);
    run(&mut w, 0.034);
    let mut r = failure::Rng::new(3);
    let mut given = 0.0;
    for _ in 0..20_000 {
        let p = V3::new(r.range(-5.9, 5.9), r.range(0.05, 3.1), r.range(-3.99, 3.99));
        w.air.soak(p, 1e-6, r.range(0.0, 0.3));
        given += 1e-6;
    }
    let mut haze = vec![];
    w.air.room(&mut haze);
    assert!(haze.iter().all(|h| h.is_finite()));
    let kept = haze.iter().map(|&h| h as f64).sum::<f64>() * sim::air::CELL.powi(3);
    assert!(kept > 0.9 * given && kept < 1.001 * given, "{kept} of {given} m2");
}
