//! The simulation out of doors, with the street open beside the shop. `cargo test --release --test street`
use failure::Kind;
use sim::body::Tag;
use sim::damage::Muzzle;
use sim::math::*;
use sim::out::Out;
use sim::person::escape::{escape, seen};
use sim::person::PELVIS;
use sim::specks::Speck;
use sim::stage::{self, Part};
use sim::world::*;
use std::sync::OnceLock;

fn street() -> World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| { let mut w = stage::place(&["street"]); w.step(); w }).clone()
}

fn ground(w: &World, x: f64, z: f64) -> V3 { v3(x, w.under(v3(x, 2.0, z), 4.0).expect("ground"), z) }

fn shoot(w: &mut World, kind: Kind, from: V3, to: V3) {
    let (gun, speed, gas) = match kind { Kind::Nine => (0, 360.0, 0.35e-3), Kind::Buck => (2, 400.0, 1.9e-3), _ => (1, 900.0, 1.65e-3) };
    let dir = (to - from).normalize();
    w.fire(&Muzzle { kind, gun, dt: 0.0, pos: from, dir, vel: dir * speed, gas_mass: gas, gas_pressure: 35e6, gas_temperature: 1400.0 });
}

#[test]
fn the_shop_alone_knows_nothing_of_outdoors() {
    let w = stage::place(&[]);
    assert!(w.out.is_none() && w.air.out.is_none());
    assert!(street().out.is_some() && stage::place(&["street", "yard"]).out.is_some());
}

/// Things, people, pieces and specks past the end of the street are gone in a few seconds, and nothing goes on being worked out.
#[test]
fn nothing_falls_for_ever() {
    let mut w = street();
    stage::run(&mut w, 0.5);
    let edge = |i: usize| v3(-12.0 + i as f64, 0.5, 33.0);
    let props: Vec<u32> = (1..w.bodies.len() as u32).filter(|&b| matches!(w.bodies[b as usize].tag, Tag::Prop(_)) && w.kin[b as usize].x.x < -7.0).take(4).collect();
    assert!(props.len() == 4);
    for (i, &b) in props.iter().enumerate() { w.wake(b); w.kin[b as usize].x = edge(i); }
    let who = stage::enter(&mut w, &[Part::player(edge(5), 0.0), Part::new("p02", edge(7), 0.0)]);
    for i in 0..50 { w.specks.add(w.tick, Speck::new(sim::specks::CRUMB, 0, edge(i % 9), v3(0.0, 0.0, 0.1), 1e-3, 1e-5, 1.0, 0.0, 0.3)); }
    shoot(&mut w, Kind::FiveFiveSix, v3(-12.0, 1.0, 29.0), v3(-12.0, -0.4, 29.9));
    stage::run(&mut w, 4.0);
    let below: Vec<_> = w.moving().iter().filter(|&&b| w.kin[b as usize].x.y < -0.6).map(|&b| w.bodies[b as usize].tag).collect();
    assert!(below.is_empty(), "still falling: {below:?}");
    for b in props { assert!(!w.bodies[b as usize].alive); }
    for p in who { assert!(w.people[p].seg.iter().all(|&b| !w.bodies[b as usize].alive)); }
    assert_eq!((w.specks.moving(), w.debris.moving()), (0, 0));
}

#[test]
fn nobody_walks_off_the_end_of_the_street() {
    let mut w = street();
    let at = ground(&w, -12.0, 24.2);
    let p = stage::enter(&mut w, &[Part::player(at, 0.0)])[0];
    let t = stage::walk(&mut w, p, &[[-12.0, 40.0]], 1.45, 0.0, 6.0);
    assert!(t.fell.is_none() && !t.there, "{t:?}");
    assert!(w.people[p].com(&w).0.z < 30.0);
}

/// Over both kerbs and the crown of the road, and up the passage, for the player and for people without his help, who trip now
/// and then anywhere: about one walk in fifty.
#[test]
fn the_kerb_the_road_and_the_passage_can_be_walked() {
    std::thread::scope(|s| for (who, path, speed) in [
        ("player", &[[-7.6, 3.0], [-11.0, 3.0], [-7.6, 3.0]][..], 1.45), ("player", &[[-6.4, 5.2], [2.0, 5.2]], 2.6),
        ("p01", &[[-7.4, 3.0], [-17.4, 5.0]], 1.45), ("p03", &[[-4.0, 5.2], [4.0, 5.2]], 1.45),
    ] { s.spawn(move || {
        let world = street();
        let tries = if who == "player" { 1 } else { 3 };
        let trips: Vec<_> = (0..tries).map(|k| {
            let mut w = world.clone();
            let at = ground(&w, path[0][0], path[0][1] + 0.1 * k as f64);
            let yaw = (path[1][0] - path[0][0]).atan2(path[1][1] - path[0][1]);
            let p = stage::enter(&mut w, &[if who == "player" { Part::player(at, yaw) } else { Part::new(who, at, yaw) }])[0];
            stage::walk(&mut w, p, &path[1..], speed, 0.0, 14.0)
        }).collect();
        assert!(trips.iter().filter(|t| !t.there).count() <= tries / 3, "{who} {path:?} {speed}: {trips:?}");
    }); });
}

/// Someone on his feet who is struck down lies still on whatever is there, not in it.
#[test]
fn the_fallen_lie_still_on_kerbs_and_slopes_and_against_steel() {
    std::thread::scope(|s| for (name, at, d) in [("kerb", [-8.9, 10.0], v3(-1.0, 0.0, 0.0)), ("bollard", [-8.25, 0.6], v3(-1.0, 0.0, 0.0)), ("skip", [-9.65, -1.9], v3(-1.0, 0.0, 0.0)), ("passage", [0.0, 5.2], v3(-1.0, 0.0, 0.0))] { s.spawn(move || {
        let mut w = street();
        let at = ground(&w, at[0], at[1]);
        let p = stage::enter(&mut w, &[Part { taught: false, ..Part::new("p01", at, d.x.atan2(d.z)) }])[0];
        w.step();
        let mut b = w.people[p].clone();
        b.set_tone(&mut w, 0.0);
        w.people[p] = b;
        let hips = w.people[p].seg[PELVIS];
        let x = w.kin[hips as usize].x;
        w.impulse_at(hips, x, d * 90.0);
        let r = stage::settle(&mut w, &[p], 5.0);
        println!("{name}: {r:?}");
        assert!(r.inside.is_none() && r.deep < if name == "bollard" { 0.04 } else { 0.02 } && r.lies < 6e-3, "{name}: {r:?}");
        assert!(r.still < 4.8 && r.creep < 0.5e-3 && r.fast < 8.0, "{name}: {r:?}");
    }); });
}

/// People run along ground that is there, and to where the gun does not see them when there is such a place.
#[test]
fn a_way_out_goes_round_things_and_out_of_sight() {
    let w = street();
    let o = w.out.as_ref().unwrap();
    let mut hidden = 0;
    let from = [[-13.4, 1.4], [-7.7, 5.4], [-12.6, -4.9], [-9.6, 9.0], [-7.4, -4.0], [-16.9, 7.4]];
    for (i, f) in from.iter().enumerate() {
        let (at, gun) = (v3(f[0], 1.0, f[1]), v3(-8.0, 1.4, -0.4));
        let way = escape(&w, at, gun, 0.0, 0.7, &[], &mut Rng::new(i as u64 + 1)).expect("a way");
        let mut p = at;
        for t in &way.turns {
            let q = v3(t[0], 1.0, t[1]);
            for k in 0..=20 { let x = p + (q - p) * (k as f64 / 20.0); assert!(k == 0 || o.walk(x.x, x.z).is_some(), "{at} by {:?} through something at {x}", way.turns); }
            p = q;
        }
        assert!((p - gun).length() > (at - gun).length() - 1.0, "from {at} toward the gun, to {p}");
        hidden += !seen(&w, gun, v3(p.x, o.ground(p.x, p.z).unwrap() + 0.75, p.z)) as u32;
    }
    assert!(hidden >= 5, "{hidden} of {} out of sight", from.len());
}

/// What comes off lies on the ground below it, on the footway, the road and the slope, and stays.
#[test]
fn pieces_lie_on_the_ground_that_is_there() {
    let front = |p: V3| p.x < -6.35 && p.x > -18.0 || p.z > 3.98 && p.z < 6.4 && p.x > -6.35;
    for (name, kind, from, to) in [("tile", Kind::FiveFiveSix, [-10.0, 1.3, 7.3], [-6.33, 0.30, 7.4]), ("road", Kind::FiveFiveSix, [-8.0, 1.5, 3.0], [-12.0, 0.0, 3.4]), ("passage", Kind::FiveFiveSix, [0.6, 1.9, 5.8], [0.0, 1.6, 3.98]), ("plate", Kind::Buck, [-9.5, 1.4, 7.0], [-6.26, 1.5, 7.46])] {
        let mut w = street();
        shoot(&mut w, kind, v3(from[0], from[1], from[2]), v3(to[0], to[1], to[2]));
        stage::run(&mut w, 5.0);
        let (mut n, mut on, mut heavy) = (0, 0, 0.0f64);
        for c in w.debris.chips.iter().filter(|c| c.alive) {
            assert!(c.x.y > -0.6, "{name}: a piece under the ground at {}", c.x);
            assert!(c.mass() < 12.0, "{name}: a piece of {} kg", c.mass());
            if name == "tile" { assert!(c.mass() < 0.7, "a tile of {} kg", c.mass()); }
            if let Some(g) = &c.glass { heavy = heavy.max(g.mass()); }
            let l = c.low(&w);
            // What lies in the hole, on a ledge or on other pieces is left out.
            let floor = w.under(l + V3::Y * 0.05, 1.0).unwrap_or(f64::NEG_INFINITY);
            if c.on != Some(0) || w.filled(c.x, 1e-4) || !front(l) || l.y > 0.05 + if name == "passage" { 1.0 } else { 0.0 } { continue; }
            n += 1;
            on += ((l.y - floor).abs() < 0.03 && l.y > -0.08) as u32;
        }
        println!("{name}: {on} of {n} on the ground, heaviest glass {heavy:.2} kg, {} moving", w.debris.moving());
        assert!(n >= 4 && on == n && w.debris.moving() < 6, "{name}: {on} of {n}, {} moving", w.debris.moving());
        if name == "plate" { assert!(heavy > 1.0, "the heaviest shard is {heavy} kg"); }
        // Behind the house fronts there is no floor: a few crumbs get in there and roll under the paving.
        let (mut lie, mut under) = (0, 0);
        for s in w.specks.live().filter(|s| s.resting() && s.on == 0 && front(s.pos)) { lie += 1; under += (s.pos.y < -0.1) as u32; }
        println!("{name}: {under} of {lie} crumbs under the ground");
        assert!(under * 20 <= lie, "{name}: {under} of {lie} crumbs under the ground");
    }
}

/// The breeze goes down the street, and round the houses rather than through them; smoke goes with it, and is gone in some seconds.
#[test]
fn smoke_drifts_down_the_street_and_thins_out() {
    let mut w = street();
    let o: &Out = w.out.as_ref().unwrap();
    let mean = (0..60).map(|t| o.wind(v3(-12.0, 1.5, 3.0), t as f64)).fold(V3::ZERO, |a, b| a + b / 60.0);
    assert!(mean.z > 0.35 && mean.z < 0.9 && mean.x.abs() < 0.3, "{mean}");
    assert!(o.wind(v3(-3.0, 1.5, 0.0), 0.0).length() < 0.05);
    shoot(&mut w, Kind::FiveFiveSix, v3(-12.0, 1.4, -2.0), v3(-12.0, 1.0, 30.0));
    let all = |w: &World| { let (mut a, mut x) = (0.0, V3::ZERO); for c in &w.gas.clouds { a += c.area; x += c.now(w.tick, w.rates.h).0 * c.area; } (a, x / f64::max(a, 1e-12)) };
    stage::run(&mut w, 1.0);
    let (first, was) = all(&w);
    stage::run(&mut w, 2.0);
    let (then, is) = all(&w);
    assert!(first > 0.01 && then > 0.1 * first, "gone at once: {first} then {then}");
    assert!(is.z - was.z > 0.3, "from {was} to {is}");
    stage::run(&mut w, 11.0);
    let (last, at) = all(&w);
    assert!(last < 0.05 * first, "{last} of {first} left at {at}");
    assert!(w.gas.clouds.iter().all(|c| c.now(w.tick, w.rates.h).0.y > -0.6));
}

/// Going back and coming forward again gives the same street.
#[test]
fn the_street_replays_bit_for_bit() {
    let run = || { let mut w = street(); shoot(&mut w, Kind::Buck, v3(-9.5, 1.4, 7.0), v3(-6.26, 1.5, 7.46)); stage::run(&mut w, 0.7); let k = w.clone(); stage::run(&mut w, 0.8); let mut k = k; stage::run(&mut k, 0.8); (w.hash(), k.hash()) };
    let (a, b) = (run(), run());
    assert_eq!(a.0, a.1);
    assert_eq!(a, b);
}

/// A gun that lies at the kerb or on the slope is fetched, though it lies higher or lower than the feet. On a level floor about half of the goes succeed.
#[test]
fn a_gun_is_picked_up_at_the_kerb_and_on_the_slope() {
    use sim::play::{input, Input, Play};
    let world = street();
    std::thread::scope(|s| for (name, at, yaw) in [("kerb from the road", [-9.55, 10.0], PI / 2.0), ("kerb from the footway", [-8.8, 10.0], -PI / 2.0), ("up the slope", [0.0, 5.2], PI / 2.0), ("down the slope", [0.0, 5.2], -PI / 2.0)] { let world = &world; s.spawn(move || {
        let (at, q) = (ground(world, at[0], at[1]), rot_y(yaw));
        let got = [[-0.3, 0.6, 0.8, 1.0], [0.0, 0.5, 0.0, 1.0], [0.3, 0.6, 0.4, -1.0], [0.2, 0.5, -0.5, -1.0]].iter().position(|l| {
            let mut w = world.clone();
            let p = stage::enter(&mut w, &[Part::player(at, yaw)])[0];
            let mut g = Play::new(w);
            let mut say = |kind: u32, secs: f64| { g.input(Input { kind, a: [p as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }); g.run((secs / g.world.rates.h) as u64); if kind == input::DROP { stage::lay(&mut g.world, 0, at + q * v3(l[0], 0.0, l[1]), yaw + l[2], l[3]); g.run(3000); } };
            say(input::DROP, 0.5);
            say(input::FETCH, 6.0);
            g.world.people[p].shooter.as_ref().unwrap().gun.is_some() && g.world.origin(g.world.guns[0].body).y > at.y + 0.6
        });
        println!("{name}: {got:?}");
        assert!(got.is_some(), "{name}: never got it");
    }); });
}
