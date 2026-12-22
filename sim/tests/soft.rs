//! Clothes: the same again after going back, no jumps between two pictures however slow the film runs, and rest once nothing moves.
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
        assert!(sim::soft::dress(&mut w, i, &read(&format!("web/public/assets/people/soft/{id}.cage"))));
    }
    w
}

fn shown(w: &World, who: usize) -> Vec<f32> {
    let (p, mut o) = (&w.people[who], vec![]);
    p.soft.as_ref().unwrap().show(p, w, &mut o);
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
