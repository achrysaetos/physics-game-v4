//! What the player does to the world: clicks, the hand that pulls and pushes, and going back in time. Everything goes in through `Play`, as in the game.
use sim::hand;
use sim::math::*;
use sim::person::{self, *};
use sim::play::{self, input, Input, Play};
use sim::scene::{self, Room};
use sim::world::*;
use std::sync::Arc;

/// What main.ts pushes with, N.
const STRONG: f64 = 800.0;
const ME: usize = 0;
const UARM_L: usize = 7;
const FARM_L: usize = 8;

fn read(p: &str) -> Vec<u8> { std::fs::read(format!("{}/../{p}", env!("CARGO_MANIFEST_DIR"))).unwrap() }

/// The real room with these people in it: who, where, which way, and whether they are limp. The first one may hold a pistol.
fn shop(who: &[(&str, V3, f64, bool)], armed: bool) -> Play {
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    let r: Room = serde_json::from_slice(&read("spec/room.json")).unwrap();
    scene::load(&mut w, &r);
    let brain = Brain::read(&read("web/public/assets/brain.bin"));
    for (id, at, yaw, limp) in who {
        let d: PersonDef = serde_json::from_slice(&read(&format!("spec/people/{id}.json"))).unwrap();
        let i = person::spawn(&mut w, Arc::new(d), *at, *yaw);
        w.people[i].set_brain(brain.clone());
        if *limp { let mut b = w.people[i].clone(); b.set_tone(&mut w, 0.0); w.people[i] = b; }
    }
    if armed { play::arm(&mut w, ME, 15, 0); }
    for _ in 0..1200 { w.step(); }
    Play::new(w)
}

fn put(g: &mut Play, kind: u32, a: &[f64]) { let mut b = [0.0; 8]; b[..a.len()].copy_from_slice(a); g.input(Input { kind, a: b }); }
fn seconds(g: &mut Play, s: f64) { let n = (s / g.world.rates.h).round() as u64; g.run(n); }
fn body(g: &Play, person: usize, seg: usize) -> u32 { g.world.people[person].seg[seg] }
fn at(g: &Play, person: usize, seg: usize) -> V3 { g.world.kin[body(g, person, seg) as usize].x }
fn grab(g: &mut Play, b: u32, p: V3, f: f64) { put(g, input::GRAB, &[b as f64, p.x, p.y, p.z, f]); }
fn haul(g: &mut Play, p: V3) { put(g, input::HAUL, &[p.x, p.y, p.z]); }
fn push(g: &mut Play, b: u32, p: V3, way: V3, f: f64) { put(g, input::PUSH, &[b as f64, p.x, p.y, p.z, way.x, way.z, f]); }
/// Moves the hand from `a` to `b` in `s` seconds, a picture at a time, and looks at each.
fn drag(g: &mut Play, a: V3, b: V3, s: f64, mut see: impl FnMut(&Play, f64)) {
    let n = (s * 60.0).round() as usize;
    for i in 1..=n { haul(g, a + (b - a) * (i as f64 / n as f64)); g.run(100); see(g, i as f64 / 60.0); }
}
fn prop(g: &Play, id: &str) -> u32 {
    let r: Room = serde_json::from_slice(&read("spec/room.json")).unwrap();
    let k = r.props.iter().position(|p| p.id == id).unwrap_or_else(|| panic!("no {id}")) as u32;
    g.world.bodies.iter().position(|b| matches!(b.tag, sim::body::Tag::Prop(d) if d == k)).unwrap() as u32
}

/// Holds the gun on a wall until it is steady.
fn ready() -> Play {
    let mut g = shop(&[("shooter", v3(-4.6, 0.0, 0.1), 1.5708, false)], true);
    put(&mut g, input::AIM, &[0.0, 5.8, 1.2, 1.0, 1.0]);
    seconds(&mut g, 1.0);
    g
}
fn shots(g: &Play) -> u32 { g.world.guns[0].fired }

#[test]
fn every_click_is_one_shot_however_short() {
    let mut g = ready();
    for (n, held) in [0, 1, 5, 100, 600].into_iter().enumerate() {
        put(&mut g, input::TRIGGER, &[0.0, 1.0]);
        g.run(held);
        put(&mut g, input::TRIGGER, &[0.0, 0.0]);
        let from = g.world.tick;
        while shots(&g) == n as u32 && g.world.tick < from + 1200 { g.run(1); }
        println!("button down for {held} steps: shot {:.1} ms after it came up", (g.world.tick - from) as f64 * g.world.rates.h * 1e3);
        seconds(&mut g, 0.45);
        assert_eq!(shots(&g), n as u32 + 1, "a click of {held} steps");
    }
}

#[test]
fn a_click_while_the_hands_are_busy_is_not_kept_for_later() {
    let mut g = ready();
    put(&mut g, input::TRIGGER, &[0.0, 1.0]);
    put(&mut g, input::TRIGGER, &[0.0, 0.0]);
    seconds(&mut g, 0.4);
    put(&mut g, input::RELOAD, &[0.0]);
    seconds(&mut g, 0.6);
    put(&mut g, input::TRIGGER, &[0.0, 1.0]);
    seconds(&mut g, 0.05);
    put(&mut g, input::TRIGGER, &[0.0, 0.0]);
    seconds(&mut g, 3.0);
    assert_eq!(shots(&g), 1);
}

#[test]
fn a_body_dragged_by_the_wrist_follows_in_order() {
    let mut g = shop(&[("p01", v3(0.0, 0.0, 0.6), 1.5708, true)], false);
    seconds(&mut g, 2.5);
    let hand = body(&g, 0, HAND_L);
    let (p, was) = (at(&g, 0, HAND_L), [HAND_L, UARM_L, PELVIS].map(|s| at(&g, 0, s)));
    let shoulder = g.world.origin(body(&g, 0, UARM_L));
    let mut way = p - shoulder;
    way.y = 0.0;
    let way = way.normalize();
    grab(&mut g, hand, p, 1400.0);
    let mut began = [f64::NAN; 3];
    let (mut pull, mut straight) = (0.0f64, 0.0f64);
    let long = |g: &Play| (g.world.kin[hand as usize].x - g.world.origin(body(g, 0, UARM_L))).length();
    drag(&mut g, p, p + way * 1.6 + V3::Y * 0.15, 2.2, |g, t| {
        for (k, s) in [HAND_L, UARM_L, PELVIS].into_iter().enumerate() { if began[k].is_nan() && (at(g, 0, s) - was[k]).length() > 0.04 { began[k] = t; } }
        pull = pull.max(hand::feel(&g.world).unwrap().2.length());
        straight = straight.max(long(g));
    });
    let d = &g.world.people[0].def;
    let arm = (d.joint(FARM_L) - d.joint(UARM_L)).length() + (d.joint(HAND_L) - d.joint(FARM_L)).length();
    println!("began {began:.2?} s, most pull {pull:.0} N, arm {straight:.2} of {arm:.2} m, hips went {:.2} m", (at(&g, 0, PELVIS) - was[2]).length());
    assert!(began[0] < began[1] && began[1] < began[2], "hand, shoulder, hips: {began:?}");
    assert!(straight > 0.95 * arm && straight < 1.35 * arm);
    assert!(pull <= 1400.5);
    assert!((at(&g, 0, PELVIS) - was[2]).length() > 0.5);
}

#[test]
fn the_heaviest_man_goes_over_the_rail_and_down() {
    let mut g = shop(&[("p03", v3(4.4, 1.02, -2.9), 1.5708, true), ("p02", v3(4.6, 0.0, -1.2), 0.0, true)], false);
    seconds(&mut g, 2.0);
    let (chest, p) = (body(&g, 0, CHEST), at(&g, 0, CHEST));
    grab(&mut g, chest, p, 1400.0);
    let over = v3(4.6, 3.0, -2.6);
    drag(&mut g, p, over, 1.4, |_, _| {});
    seconds(&mut g, 0.8);
    let lifted = at(&g, 0, CHEST);
    drag(&mut g, over, v3(4.6, 3.0, -1.1), 1.0, |_, _| {});
    seconds(&mut g, 0.6);
    let there = at(&g, 0, CHEST);
    put(&mut g, input::RELEASE, &[]);
    let mut last = 0.0;
    for i in 0..300 { g.run(100); if (0..2).any(|p| (0..SEGS).any(|s| g.world.kin[body(&g, p, s) as usize].v.length() > 0.03)) { last = (i + 1) as f64 / 60.0; } }
    println!("lifted to {lifted:.2?}, carried to {there:.2?}, landed at {:.2?}, still after {last:.2} s", at(&g, 0, CHEST));
    assert!(lifted.y > 2.4 && there.z > -1.5, "never got him over");
    assert!(at(&g, 0, CHEST).y < 0.8 && at(&g, 0, CHEST).z > -2.0);
    assert!(last < 4.5);
}

#[test]
fn light_things_keep_their_senses() {
    let mut g = shop(&[], false);
    for id in ["screw_08", "coffee_cup", "adhesive_bucket", "f_clamp", "sledgehammer", "stepladder"] {
        let b = prop(&g, id);
        let p = g.world.kin[b as usize].x;
        let (up, far) = (p + V3::Y * 0.6, v3(p.x, 1.4, 0.1));
        grab(&mut g, b, p, 1400.0);
        let mut fast = 0.0f64;
        haul(&mut g, up);
        for _ in 0..2400 { g.run(1); fast = fast.max(g.world.kin[b as usize].v.length()); }
        // The pointer jumps, as it does in slow motion.
        haul(&mut g, far);
        for _ in 0..7200 { g.run(1); fast = fast.max(g.world.kin[b as usize].v.length()); }
        let (_, held, _) = hand::feel(&g.world).unwrap();
        let near = (held - far).length();
        let went = g.world.kin[b as usize].x;
        put(&mut g, input::RELEASE, &[]);
        seconds(&mut g, 1.5);
        let end = g.world.kin[b as usize].x;
        println!("{id}: {near:.3} m from the hand, fastest {fast:.1} m/s, then fell {:.2} m", went.y - end.y);
        assert!(near < 0.06, "{id} did not follow: {near}");
        assert!(fast < 9.0, "{id} flew at {fast} m/s");
        assert!(end.y < went.y - 0.2 && end.y > -0.02, "{id} ended at {end:?}");
    }
}

#[test]
fn what_is_held_still_falls_when_let_go() {
    let mut g = shop(&[], false);
    let b = prop(&g, "adhesive_bucket");
    let p = g.world.kin[b as usize].x;
    grab(&mut g, b, p, 1400.0);
    haul(&mut g, p + V3::Y * 0.8);
    seconds(&mut g, 4.0);
    let high = g.world.kin[b as usize].x.y;
    put(&mut g, input::RELEASE, &[]);
    seconds(&mut g, 1.0);
    assert!(high > p.y + 0.7 && g.world.kin[b as usize].x.y < p.y + 0.15);
}

#[test]
fn a_longer_push_is_a_harder_push() {
    let mut last = 0.0;
    for held in [0.02, 0.15, 0.3, 0.45, 0.9] {
        let mut g = shop(&[("p01", v3(0.0, 0.0, 0.6), 1.5708, false)], false);
        seconds(&mut g, 0.6);
        let (chest, p) = (body(&g, 0, CHEST), at(&g, 0, CHEST));
        push(&mut g, chest, p - V3::X * 0.1, V3::X, STRONG);
        let (mut j, mut fast) = (0.0, 0.0f64);
        let mut let_go = false;
        for i in 0..6000 {
            if !let_go && i as f64 * g.world.rates.h >= held { put(&mut g, input::RELEASE, &[]); let_go = true; }
            g.run(1);
            j += hand::feel(&g.world).map_or(0.0, |f| f.2.length()) * g.world.rates.h;
            fast = fast.max(g.world.people[0].com(&g.world).1.x);
        }
        seconds(&mut g, 2.0);
        println!("held {held:.2} s: {j:.0} N s, weight at {fast:.2} m/s, hips at {:.2} m after 3 s, went {:.2} m", at(&g, 0, PELVIS).y, at(&g, 0, PELVIS).x);
        assert!(j > last + 8.0 || held > 0.8);
        last = j;
    }
}

#[test]
fn small_things_are_nudged_not_shot() {
    let mut g = shop(&[], false);
    let r: Room = serde_json::from_slice(&read("spec/room.json")).unwrap();
    for p in r.props.iter().filter(|p| p.mass < 2.0).step_by(9) {
        let b = prop(&g, &p.id);
        let x = g.world.kin[b as usize].x;
        push(&mut g, b, x, v3(-0.7, 0.0, -0.7), STRONG);
        let mut fast = 0.0f64;
        for _ in 0..3000 { g.run(1); let v = g.world.kin[b as usize].v; fast = fast.max(v.x.hypot(v.z)); }
        put(&mut g, input::RELEASE, &[]);
        g.run(600);
        println!("{} {:.3} kg: {fast:.1} m/s", p.id, p.mass);
        // Pushed aslant into a wall, a thing runs along it faster than the palm, which goes at up to 3.2 m/s.
        assert!(fast < 5.5, "{} flew at {fast} m/s", p.id);
    }
}

#[test]
fn going_back_brings_back_the_hand_too() {
    let mut g = shop(&[("shooter", v3(-4.6, 0.0, 0.1), 1.5708, false), ("p01", v3(0.0, 0.0, 0.6), 1.5708, false)], true);
    seconds(&mut g, 0.3);
    let mut film = vec![];
    let p = at(&g, 1, HAND_L);
    let b = body(&g, 1, HAND_L);
    for i in 0..150u64 {
        match i {
            10 => grab(&mut g, b, p, 1400.0),
            11..=60 => haul(&mut g, p + v3(-0.02, 0.004, 0.01) * (i - 10) as f64),
            61 => put(&mut g, input::RELEASE, &[]),
            80 => { let c = at(&g, 1, CHEST); let b = body(&g, 1, CHEST); push(&mut g, b, c, V3::X, STRONG) }
            95 => put(&mut g, input::RELEASE, &[]),
            100 => { put(&mut g, input::TRIGGER, &[0.0, 1.0]); put(&mut g, input::TRIGGER, &[0.0, 0.0]); }
            _ => {}
        }
        g.run(37);
        film.push((g.world.tick, g.world.hash()));
    }
    for (tick, hash) in film.iter().rev().step_by(13).chain(film.iter().step_by(17)) {
        g.seek(*tick);
        assert_eq!(g.world.hash(), *hash, "another world at tick {tick}");
    }
    // The same a little at a time, as while the picture goes on.
    for (tick, hash) in film.iter().rev().step_by(11).chain(film.iter().step_by(23)) {
        while !g.toward(*tick, 25) {}
        assert_eq!(g.world.hash(), *hash, "another world at tick {tick}");
    }
}

#[test]
fn the_overlay_adds_up_and_changes_nothing() {
    let run = |look: bool| {
        let mut g = shop(&[("shooter", v3(-4.6, 0.0, 0.1), 1.5708, false), ("p01", v3(0.0, 0.0, 0.6), 1.5708, false)], true);
        seconds(&mut g, 0.8);
        let mut o = vec![];
        for _ in 0..40 { g.run(100); if look { sim::view::overlay(&mut o, &g.world); } }
        (g, o)
    };
    let (g, o) = run(true);
    assert_eq!(g.world.hash(), run(false).0.world.hash(), "looking changed the world");
    let [lines, points, arrows, arcs, areas] = [0, 1, 2, 3, 4].map(|i| o[i] as usize);
    assert!(lines % 7 == 0 && points % 5 == 0 && arrows % 7 == 0 && arcs % 8 == 0 && areas == 2);
    // What the floor pushes with carries the two of them.
    let from = 5 + lines + points;
    let up: f64 = o[from..from + arrows].chunks_exact(7).filter(|a| a[6] == 3.0 && a[1] < 0.05).map(|a| a[4] as f64 * 1500.0).sum();
    let weight: f64 = g.world.people.iter().map(|p| p.weight).sum();
    println!("the floor pushes {up:.0} N, they weigh {weight:.0} N");
    assert!((up / weight - 1.0).abs() < 0.25);
    let mut at = from + arrows + arcs;
    for _ in 0..areas { let n = o[at + 1] as usize; assert!(n >= 3); at += 2 + 3 * n; }
    assert_eq!(at, o.len());
}
