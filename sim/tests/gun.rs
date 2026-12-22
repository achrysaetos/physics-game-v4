use gunmech::{Magazine, Mechanism, Pistol, Round, Spec};
use sim::gun::{self, Touch};
use sim::joint::Hold;
use sim::math::*;
use sim::world::*;
use std::sync::Arc;

fn floor() -> World {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    w
}

fn loaded(n: usize, seed: u64) -> Pistol {
    let s = Arc::new(Spec::pistol());
    Pistol::new(s.clone(), seed).with_magazine(Magazine::loaded(&s, n, seed)).with_chambered(Round::live(0.3)).with_hammer_cocked()
}

/// Squeeze the trigger the way a finger does, until the shot has gone.
fn squeeze(w: &mut World, g: usize, t: f64) {
    let gun = &mut w.guns[g];
    let tr = gun.mech.trigger();
    let (pad, v) = gun.mech.trigger_pad();
    let gone = tr.pivot.z + tr.pad_r * sin(tr.pad_phase) - pad.z;
    gun.touch.finger = (9.0e3 * (0.24 * t - gone) + 9.0 * v.z).clamp(0.0, 90.0);
}

#[test]
fn a_free_gun_keeps_the_momentum_books() {
    let mut w = floor();
    w.gravity = V3::ZERO;
    let g = gun::add(&mut w, loaded(8, 3), v3(0.0, 1.5, 0.0), qexp(v3(0.3, 0.7, -0.2)));
    let b = w.guns[g].body as usize;
    let (mut t, mut push, mut left, mut n) = (0.0, V3::ZERO, V3::ZERO, 0);
    while t < 0.07 {
        squeeze(&mut w, g, t);
        push -= w.kin[b].q * V3::Z * w.guns[g].touch.finger * DT;
        let x0 = w.kin[b].x;
        w.step();
        t += DT;
        let gun = (w.kin[b].x - x0) / DT * w.bodies[b].m;
        if let (Some(s), true) = (w.guns[g].last, w.rounds.is_empty()) {
            if w.guns[g].mech.pressure() == 0.0 {
                left += gun - push + s.at.vel * s.at.bullet_mass + s.at.dir * s.at.gas_momentum;
                n += 1;
            }
        }
    }
    let s = w.guns[g].last.unwrap().at;
    let off = left.length() / n as f64 / (s.vel.length() * s.bullet_mass + s.gas_momentum);
    println!("momentum off by {:.2} % over {n} steps", off * 100.0);
    assert!(n > 40 && off < 0.02);
}

#[test]
fn cycles_in_a_firm_hold_and_locks_open() {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(3, 2), v3(0.0, 1.5, 0.0), Q::IDENTITY);
    let b = w.guns[g].body;
    let hand = w.add_body(1.8, V3::ZERO, M3::from_diagonal(V3::splat(0.02)), v3(0.0, 1.44, -0.075), Q::IDENTITY, sim::body::Tag::Prop(0));
    let grip = v3(0.0, -0.06, -0.075);
    let mut t = Hold::new(hand, b, V3::ZERO, grip - w.bodies[b as usize].com, Q::IDENTITY);
    (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (3.0e4, 150.0, 55.0, 0.85, 600.0, 40.0);
    w.holds.push(t);
    let mut arm = Hold::new(0, hand, v3(0.0, 1.44, -0.075), V3::ZERO, Q::IDENTITY);
    (arm.k, arm.c, arm.ka, arm.ca, arm.f_max, arm.t_max) = (2600.0, 95.0, 60.0, 2.0, 900.0, 60.0);
    w.holds.push(arm);
    let mut fired = 0;
    for shot in 0..4 {
        let (mut t, mut at, mut home, mut up) = (0.0, 0.0, 0.0, 0.0f64);
        while t < 0.3 {
            if t < 0.06 { squeeze(&mut w, g, t); } else { w.guns[g].touch = Touch::default(); }
            w.step();
            t += DT;
            if w.guns[g].fired > shot && at == 0.0 { at = t; fired += 1; }
            let z = w.guns[g].mech.worked().0;
            if at > 0.0 && home == 0.0 && t > at + 0.01 && z > -3.0e-4 { home = t - at; }
            up = up.max(w.guns[g].bore(&w).1.y);
        }
        println!("shot {shot} at {:.1} ms, home after {:.1} ms, climb {:.1} deg, {} rounds loose", at * 1e3, home * 1e3, up.to_degrees(), w.rounds.len());
    }
    assert_eq!(fired, 4);
    assert!(w.guns[g].mech.locked_open());
    assert_eq!(w.rounds.len(), 4);
    assert!(w.rounds.iter().all(|r| r.spent));
    let a = w.clone();
    let mut c = a.clone();
    let mut a = a;
    for _ in 0..600 { a.step(); c.step(); }
    assert_eq!(a.hash(), c.hash());
}

#[test]
fn a_dropped_pistol_lands_hard_and_comes_to_rest() {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(16, 1), v3(0.0, 1.2, 0.0), qexp(v3(0.5, 0.2, 0.4)));
    let b = w.guns[g].body as usize;
    w.kin[b].v = v3(0.0, 0.0, 1.0);
    let mut top = 0.0f64;
    let mut hits = vec![];
    for i in 0..18000 {
        w.step();
        for e in w.events.drain(..) { if e.kind == sim::events::IMPACT && e.p[1] > 0.3 { hits.push((i as f64 * DT, e.p[0], e.p[1])); } }
        if i > 3300 { top = top.max(w.kin[b].x.y); }
    }
    println!("{} hits {:?}, bounced to {:.3}, rests at {:?}, awake {}", hits.len(), &hits[..hits.len().min(4)], top, w.kin[b].x, w.bodies[b].awake);
    assert_eq!(w.guns[g].fired, 0);
    assert!(!w.bodies[b].awake && w.kin[b].x.y < 0.06 && top < 0.5);
}
