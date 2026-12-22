use sim::body::*;
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;

fn floor() -> World {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    w
}

fn person_from(json: &str) -> Arc<PersonDef> { Arc::new(serde_json::from_str(json).unwrap()) }
fn man() -> Arc<PersonDef> { person_from(include_str!("../../spec/people/p01.json")) }
fn woman() -> Arc<PersonDef> { person_from(include_str!("../../spec/people/p02.json")) }
fn run(w: &mut World, t: f64) { for _ in 0..(t / w.rates.h).round() as u64 { w.step(); } }

fn worst_gap(w: &World, p: usize) -> f64 {
    (0..JOINTS).map(|j| {
        let j = &w.joints[w.people[p].joint[j] as usize];
        let (a, b) = (&w.kin[j.a as usize], &w.kin[j.b as usize]);
        (a.x + a.q * j.la - b.x - b.q * j.lb).length()
    }).fold(0.0, f64::max)
}

#[test]
fn masses_add_up() {
    for d in [man(), woman()] {
        let mut w = floor();
        let p = person::spawn(&mut w, d.clone(), V3::ZERO, 0.0);
        let m: f64 = w.people[p].seg.iter().map(|&b| w.bodies[b as usize].m).sum();
        assert!((m - d.mass).abs() < 0.02 * d.mass, "{m}");
        let c = w.people[p].com(&w).0.y / d.height;
        println!("centre of mass at {c:.3} of height");
        assert!((0.53..0.59).contains(&c), "{c}");
    }
}

#[test]
fn unconscious_body_collapses_settles_and_stays() {
    for (d, yaw) in [(man(), 0.3), (woman(), 1.7)] {
        let mut w = floor();
        let p = person::spawn(&mut w, d, V3::ZERO, yaw);
        let mut b = w.people[p].clone();
        b.set_tone(&mut w, 0.0);
        w.people[p] = b;
        let mut down = 0.0;
        let mut gap: f64 = 0.0;
        for i in 0..350 {
            run(&mut w, 0.01);
            gap = gap.max(worst_gap(&w, p));
            let c = w.people[p].com(&w).0.y;
            if down == 0.0 && c < 0.35 { down = i as f64 * 0.01; }
        }
        let awake = w.people[p].seg.iter().filter(|&&b| w.bodies[b as usize].awake).count();
        let v = w.people[p].seg.iter().map(|&b| w.kin[b as usize].v.length()).fold(0.0, f64::max);
        println!("down at {down:.2} s, worst joint gap {:.2} mm, awake {awake}, fastest {v:.4}", gap * 1e3);
        assert!(down > 0.4 && down < 1.3);
        assert!(gap < 0.006);
        run(&mut w, 1.5);
        assert!(w.people[p].seg.iter().all(|&b| !w.bodies[b as usize].awake), "still moving after 5 s");
    }
}

#[test]
fn standing_needs_control() {
    let mut w = floor();
    let p = person::spawn(&mut w, man(), V3::ZERO, 0.0);
    w.people[p].balance.on = false;
    let mut t = 0.0;
    while t < 6.0 && w.people[p].com(&w).0.y > 0.6 { run(&mut w, 0.05); t += 0.05; }
    println!("frozen posture topples at {t:.2} s");
    assert!(t > 1.0 && t < 6.0, "ankles alone must not hold a person up: {t}");
}

#[test]
fn stands_and_sways() {
    for d in [man(), woman()] {
        let mut w = floor();
        let p = person::spawn(&mut w, d, V3::ZERO, 0.4);
        run(&mut w, 2.0);
        let feet = [FOOT_L, FOOT_R].map(|s| w.origin(w.people[p].seg[s]));
        let c0 = w.people[p].com(&w).0;
        let (mut far, mut low) = (0.0f64, 9.0f64);
        for _ in 0..200 {
            run(&mut w, 0.05);
            let c = w.people[p].com(&w).0;
            far = far.max(v3(c.x - c0.x, 0.0, c.z - c0.z).length());
            low = low.min(c.y);
        }
        let slid = [FOOT_L, FOOT_R].iter().zip(feet).map(|(&s, f)| (w.origin(w.people[p].seg[s]) - f).length()).fold(0.0, f64::max);
        println!("sway {:.1} mm over 10 s, feet moved {:.2} mm", far * 1e3, slid * 1e3);
        assert!(low > 0.8 && far > 0.002 && far < 0.06 && slid < 0.004);
    }
}

#[test]
fn cost_of_a_full_floor() {
    let mut w = floor();
    let brass = w.mat("brass");
    for i in 0..10 {
        let d = if i % 2 == 0 { man() } else { woman() };
        let p = person::spawn(&mut w, d, v3(-4.5 + (i % 5) as f64 * 2.2, 0.0, if i < 5 { -1.2 } else { 1.5 }), i as f64);
        let mut b = w.people[p].clone();
        b.set_tone(&mut w, 0.0);
        w.people[p] = b;
    }
    let mut r = Rng::new(3);
    for i in 0..500 {
        w.add_round(Round { r0: 0.00498, r1: 0.00483, h: 0.0096 }, 0.0041, true, brass, v3(r.range(-5.0, 5.0), r.range(0.1, 2.0), r.range(-3.0, 3.0)), qexp(v3(r.normal(), r.normal(), r.normal())), Tag::Round(i));
    }
    let t0 = std::time::Instant::now();
    run(&mut w, 1.0);
    println!("falling: {:.2} ms per 60 Hz frame", t0.elapsed().as_secs_f64() * 1000.0 / 60.0);
    run(&mut w, 7.0);
    let awake = (1..w.bodies.len()).filter(|&i| w.bodies[i].awake).count();
    let t0 = std::time::Instant::now();
    run(&mut w, 1.0);
    let ms = t0.elapsed().as_secs_f64() * 1000.0 / 60.0;
    println!("settled: {ms:.3} ms per 60 Hz frame, {awake} bodies awake");
    assert!(awake < 15);
    assert!(ms < 4.0);
}
