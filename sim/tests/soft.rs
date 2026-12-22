//! Clothes and flesh: the same again after going back, no jumps between two pictures however slow the film runs, and rest once nothing moves.
use sim::math::*;
use sim::person::{self, *};
use sim::play::{input, Input, Play};
use sim::world::*;
use std::sync::Arc;

fn room(who: &[(&str, V3)]) -> World {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 6.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let brain = Brain::read(&read("web/public/assets/brain.bin"));
    for (id, at) in who {
        let def: PersonDef = serde_json::from_slice(&read(&format!("spec/people/{id}.json"))).unwrap();
        let i = person::spawn(&mut w, Arc::new(def), *at, 0.0);
        w.people[i].set_brain(brain.clone());
        for kind in ["cage", "flesh"] { assert!(sim::soft::dress(&mut w, i, &read(&format!("web/public/assets/people/soft/{id}.{kind}")))); }
    }
    w
}

fn shown(w: &World, who: usize) -> Vec<f32> {
    let (p, mut o) = (&w.people[who], vec![]);
    sim::soft::show(p, w, true, &mut o);
    o
}

/// Offsets from the skin that a picture is drawn with, m, one for each node.
fn offsets(o: &[f32]) -> Vec<V3> {
    let part = |w: f32, k: u32| (w.to_bits() >> (16 * k)) as u16 as i16 as f64 / 32767.0 * sim::soft::REACH as f64;
    o[1..].chunks_exact(4).map(|n| v3(part(n[0], 0), part(n[0], 1), part(n[1], 0))).collect()
}

fn shove(at: V3, body: u32, j: V3) -> Input { Input { kind: input::SHOVE, a: [body as f64, at.x, at.y, at.z, j.x, j.y, j.z, 0.0] } }

#[test]
fn going_back_shows_the_same_cloth_again() {
    let mut p = Play::new(room(&[("p01", V3::ZERO), ("p03", v3(1.5, 0.0, 0.0))]));
    let chest = p.world.people[0].seg[CHEST];
    p.run(3000);
    p.input(shove(p.world.origin(chest), chest, v3(60.0, 0.0, 120.0)));
    let from = p.world.tick;
    let mut film = vec![];
    for _ in 0..60 { p.run(97); film.push((p.world.tick, shown(&p.world, 0), shown(&p.world, 1), p.world.hash())); }
    assert!(film.iter().any(|f| f.1[0] > 0.0), "nothing was seen to move");
    // Back in steps of odd sizes, as someone looking for a moment does.
    for (tick, a, b, hash) in film.iter().rev().step_by(7).chain(film.iter().step_by(11)) {
        p.seek(*tick);
        assert_eq!(p.world.hash(), *hash, "another world at {} ticks", tick - from);
        assert!(shown(&p.world, 0).iter().zip(a).chain(shown(&p.world, 1).iter().zip(b)).all(|(x, y)| x.to_bits() == y.to_bits()), "other cloth at {} ticks", tick - from);
    }
}

/// Greatest distance any node of the clothes is drawn from where it was one base step before.
fn jumps(w: &mut World, who: usize, ticks: usize) -> (f64, usize) {
    let mut last = offsets(&shown(w, who));
    let mut worst = (0.0, 0);
    for k in 0..ticks {
        w.step();
        let now = offsets(&shown(w, who));
        if now.len() == last.len() { for (a, b) in now.iter().zip(&last) { let d = (*a - *b).length(); if d > worst.0 { worst = (d, k); } } }
        last = now;
    }
    worst
}

#[test]
fn cloth_moves_without_jumps_at_a_hundredth_of_the_speed() {
    let mut w = room(&[("p01", V3::ZERO)]);
    for _ in 0..3000 { w.step(); }
    let chest = w.people[0].seg[CHEST];
    w.impulse_at(chest, w.origin(chest), v3(90.0, 0.0, 120.0));
    let (far, when) = jumps(&mut w, 0, 6000);
    println!("worst {:.2} mm, {when} base steps after", far * 1e3);
    // Cloth may slap at up to 15 m/s against the skin, which is 2.5 mm a base step.
    assert!(far < 0.003, "{:.1} mm in one base step, {when} after the shove", far * 1e3);
}

#[test]
fn clothes_rest_when_the_body_does() {
    let mut w = room(&[("p01", v3(0.0, 0.0, 0.0)), ("p03", v3(2.0, 0.0, 0.0)), ("shooter", v3(-2.0, 0.0, 0.0))]);
    for i in 0..3 { let mut p = w.people[i].clone(); p.set_tone(&mut w, 0.0); w.people[i] = p; }
    let mut rested = [f64::INFINITY; 3];
    for _ in 0..8 * 6000 {
        w.step();
        for i in 0..3 { if w.people[i].soft.as_ref().unwrap().asleep { rested[i] = rested[i].min(w.time()); } else { rested[i] = f64::INFINITY; } }
    }
    assert!(rested.iter().all(|t| *t < 7.0), "still awake: rest came after {rested:.1?} s");
}

/// How far the flesh of face, left arm, right arm, belly and both thighs is off the bones in millimetres, every millisecond after a knock on a segment.
fn shake(id: &str, seg: usize, off: V3, j: V3, ms: usize) -> Vec<[f32; 6]> {
    let mut w = room(&[(id, V3::ZERO)]);
    for _ in 0..6000 { w.step(); }
    let b = w.people[0].seg[seg];
    w.impulse_at(b, w.origin(b) + off, j);
    (0..ms).map(|_| {
        for _ in 0..6 { w.step(); }
        let (bare, under) = (w.people[0].flesh.as_ref().unwrap().stir(), w.people[0].soft.as_ref().unwrap().shaken());
        std::array::from_fn(|k| if k < 3 { bare[k] } else { under[k - 3] } * 1e3)
    }).collect()
}

#[test]
fn flesh_shakes_a_little_under_a_knock_and_no_longer() {
    let knocks = [
        ("a slap on the cheek", 0, HEAD, v3(0.07, 0.05, 0.08), v3(-3.0, 0.0, -1.0), 0.3..4.0),
        ("a knock on the forearm", 1, HAND_L - 1, v3(0.0, -0.15, 0.03), v3(0.0, 0.0, -1.5), 1.0..8.0),
        ("a push in the belly", 3, 1, v3(0.0, 0.05, 0.1), v3(0.0, 0.0, -20.0), 1.0..12.0),
        ("a kick on the thigh", 4, 14, v3(0.05, -0.2, 0.0), v3(-10.0, 0.0, 0.0), 0.5..10.0),
    ];
    for id in ["p01", "p02", "p03", "p04", "p05", "shooter"] {
        for (what, part, seg, off, j, fit) in knocks.clone() {
            let x: Vec<f32> = shake(id, seg, off, j, 200).iter().map(|s| s[part]).collect();
            let (when, most) = x.iter().enumerate().fold((0, 0.0), |a, (i, &x)| if x > a.1 { (i, x) } else { a });
            let after = |t: usize| x[t..].iter().fold(0.0f32, |a, &x| a.max(x));
            println!("{id:8} {what}: {most:.1} mm at {when} ms, then {:.1} after 50 ms, {:.1} after 100", after(50), after(100));
            assert!(fit.contains(&most) && when < 40, "{id}, {what}: {most:.1} mm at {when} ms");
            let tenth = x[95..105].iter().fold(0.0f32, |a, &x| a.max(x));
            assert!(tenth < 0.5f32.max(most / 3.0), "{id}, {what}: still {tenth:.1} mm of {most:.1} after a tenth of a second");
            // Then somebody who was pushed catches himself, and his flesh feels that too.
            assert!(after(100) < 2.5, "{id}, {what}: {:.1} mm long after", after(100));
        }
    }
}
