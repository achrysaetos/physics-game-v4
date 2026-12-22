use failure::Kind;
use sim::damage::Muzzle;
use sim::math::*;
use sim::person::{self, PersonDef};
use sim::scene::{self, Room};
use sim::world::*;
use std::sync::Arc;

fn shop() -> World {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let r: Room = serde_json::from_str(include_str!("../../spec/room.json")).unwrap();
    scene::load(&mut w, &r);
    w.step();
    w
}

fn muzzle(from: V3, to: V3) -> Muzzle {
    let dir = (to - from).normalize();
    Muzzle { kind: Kind::Nine, gun: 0, dt: 0.0, pos: from, dir, vel: dir * 360.0, gas_mass: 0.35e-3, gas_pressure: 35e6, gas_temperature: 1400.0 }
}

fn man(w: &mut World, x: V3, yaw: f64) -> usize { person::spawn(w, Arc::new(PersonDef::standard("man", true, 1.8, 82.0)), x, yaw) }
fn run(w: &mut World, t: f64) { for _ in 0..(t / w.rates.h).round() as u64 { w.step(); } }
fn momentum(w: &World, p: usize) -> V3 { w.people[p].seg.iter().map(|&b| w.kin[b as usize].v / w.kin[b as usize].im.max(1e-12) * (w.kin[b as usize].im > 0.0) as u8 as f64).sum() }

#[test]
fn bullet_through_drywall_hits_the_man_behind_more_weakly() {
    let shot = |wall: bool| {
        let mut w = shop();
        // The bay with drywall on both faces, between two studs.
        let (a, b) = if wall { (v3(-1.0, 1.25, 2.18), v3(3.0, 1.25, 2.18)) } else { (v3(1.9, 1.25, 2.18), v3(3.0, 1.25, 2.18)) };
        let p = man(&mut w, v3(3.2, 0.0, 2.18), -PI / 2.0);
        w.step();
        let before = w.damage.scars.len();
        w.fire(&muzzle(a, b));
        run(&mut w, 0.02);
        let r = &w.people[p].harm.record;
        assert!(!r.is_empty(), "missed: {:?}", w.damage.paths);
        let first: f64 = r.iter().map(|x| x.1.energy).sum();
        (w.damage.scars.len() - before, first, w.specks.live().count(), w.events.iter().filter(|e| e.kind == 6).map(|e| (e.mb, e.p)).collect::<Vec<_>>())
    };
    let (s0, e0, _, _) = shot(false);
    let (s1, e1, specks, hits) = shot(true);
    println!("{s0} {e0} | {s1} {e1} {specks} {hits:?}");
    assert!(s1 >= 2, "both sheets keep a hole");
    assert!(e1 < e0, "the wall took some of it");
    assert!(specks > 20);
}

#[test]
fn a_bullet_gives_a_man_its_momentum_and_no_more() {
    let mut w = shop();
    let p = man(&mut w, v3(3.2, 0.0, 0.1), -PI / 2.0);
    w.gravity = V3::ZERO;
    let feet: Vec<u32> = (0..w.bodies[0].colliders.len() as u32).collect();
    let _ = feet;
    w.step();
    let was = momentum(&w, p);
    w.fire(&muzzle(v3(0.0, 1.3, 0.1), v3(3.2, 1.3, 0.1)));
    let mut got = V3::ZERO;
    for _ in 0..120 { w.step(); if w.damage.flying.is_empty() && !w.people[p].harm.record.is_empty() { got = momentum(&w, p) - was; break; } }
    println!("{got:?} {:?}", w.people[p].harm.record.iter().map(|r| (r.1.segment, r.1.depth, r.1.left, r.1.energy)).collect::<Vec<_>>());
    assert!(got.x > 1.0 && got.x < 2.95, "{got:?}");
}

#[test]
fn second_bullet_flies_through_the_first_ones_hole() {
    let mut w = shop();
    let m = muzzle(v3(-1.0, 1.25, 2.18), v3(3.0, 1.25, 2.18));
    w.fire(&m);
    run(&mut w, 0.03);
    let hits = |w: &World| w.events.iter().filter(|e| e.kind == 6 && e.mb == w.mat("drywall")).count();
    let first = hits(&w);
    assert!(first >= 2);
    w.fire(&m);
    run(&mut w, 0.03);
    assert_eq!(hits(&w), first, "{:?}", w.events.iter().filter(|e| e.kind == 6).map(|e| (e.mb, e.pos)).collect::<Vec<_>>());
}

#[test]
fn glass_partition_crazes_hangs_and_drops() {
    let mut w = shop();
    w.fire(&muzzle(v3(-4.5, 1.4, 2.6), v3(0.0, 1.4, 2.6)));
    let mut first = 0.0;
    let mut half = 0.0;
    let t0 = w.time();
    for _ in 0..(2.5 / w.rates.h) as u64 {
        w.step();
        let s = w.damage.panes.last().unwrap();
        if s.pane.whole() { continue; }
        let n = s.pane.shards.len();
        let gone = (0..n).filter(|&k| !s.pane.is_standing(k)).count();
        if first == 0.0 && gone * 20 > n { first = w.time() - t0; }
        if half == 0.0 && gone * 2 > n { half = w.time() - t0; }
    }
    let live = w.debris.chips.iter().filter(|c| c.alive).count();
    println!("starts {first:.3} half {half:.3}, {live} pieces, {} specks, {} awake", w.specks.live().count(), w.debris.moving());
    assert!(first > 0.02 && half > first && half < 2.0);
    // It stands in a channel on the floor and one on the wall. The top and the far end are free, so nothing may stay up there.
    let p = &w.damage.panes.last().unwrap().pane;
    let left: Vec<_> = (0..p.shards.len()).filter(|&k| p.is_standing(k)).map(|k| p.shards[k].centre).collect();
    println!("{} dice left in the channels", left.len());
    assert!(left.iter().all(|c| c.x < -0.8 || c.y < -1.0), "dice hang in the air: {left:?}");
    let low = w.debris.chips.iter().filter(|c| c.alive && c.on.map_or(true, |b| b == 0)).map(|c| c.x.y).fold(f64::INFINITY, f64::min);
    assert!(low > -0.02, "glass fell through the floor: {low}");
}

#[test]
fn a_holed_cement_sack_trickles_out_one_small_heap() {
    use sim::damage::MARK_SPILL;
    let mut w = shop();
    w.fire(&muzzle(v3(3.2, 1.10, -0.8), v3(4.55, 0.10, -2.85)));
    run(&mut w, 0.05);
    let heaps = |w: &World| w.damage.marks.iter().filter(|m| m.kind == MARK_SPILL).map(|m| (m.pos, m.size)).collect::<Vec<_>>();
    let young = heaps(&w);
    assert_eq!(young.len(), 1);
    let (mut most, mut early) = (0, 0.0);
    for k in 0..40 {
        run(&mut w, 0.05);
        most = most.max(w.specks.live().count());
        if k == 4 { early = heaps(&w)[0].1; }
    }
    let old = heaps(&w);
    println!("heap {early} then {old:?}, {most} specks");
    assert_eq!(old.len(), 1);
    assert_eq!(old[0].0, young[0].0, "the heap grows where it began");
    assert!(old[0].0.y.abs() < 0.01 && old[0].1 > early && early > young[0].1, "a heap on the floor that grows");
    assert!(most < 1500, "{most} specks from one bullet hole");
}

#[test]
fn a_broken_wall_tile_drops_its_pieces() {
    let mut w = shop();
    w.fire(&muzzle(v3(1.0, 1.35, -1.4), v3(1.20, 1.26, -3.738)));
    run(&mut w, 1.5);
    let large: Vec<f64> = w.debris.chips.iter().filter(|c| c.alive && c.reach > 0.02).map(|c| c.pose(&w, 0.0).0.y).collect();
    println!("{large:.2?}");
    assert!(large.len() > 1 && large.iter().all(|&y| y < 0.35), "a piece hangs on the wall: {large:.2?}");
}

#[test]
fn shots_replay_exactly_from_a_clone() {
    let mut w = shop();
    man(&mut w, v3(3.2, 0.0, 0.1), -PI / 2.0);
    run(&mut w, 0.05);
    let mut c = w.clone();
    let go = |w: &mut World| {
        w.fire(&muzzle(v3(-4.0, 1.4, 0.1), v3(3.2, 1.2, 0.2)));
        run(w, 0.05);
        w.fire(&muzzle(v3(-4.5, 1.4, 2.6), v3(0.0, 1.4, 2.6)));
        run(w, 0.4);
        (w.hash(), w.specks.live().map(|s| s.pos.x.to_bits() ^ s.pos.y.to_bits()).fold(0u64, |a, b| a.rotate_left(1) ^ b))
    };
    let a = go(&mut w);
    // Reading events must not change anything.
    c.events.clear();
    assert_eq!(a, go(&mut c));
}

/// Aim 9 mm rounds at a segment of a standing man from in front and see what stops working.
fn hit_segment(seg: usize, off: V3, t: f64) -> (World, usize) {
    let mut w = shop();
    let p = man(&mut w, v3(3.2, 0.0, 0.1), -PI / 2.0);
    run(&mut w, 0.05);
    let b = w.people[p].seg[seg];
    let to = w.kin[b as usize].x + off;
    w.fire(&muzzle(v3(-2.0, to.y, to.z), to));
    run(&mut w, t);
    (w, p)
}

#[test]
fn wounds_take_away_what_they_should() {
    // A thigh from the front: the muscle that straightens the knee is there.
    let (w, p) = hit_segment(14, v3(0.0, 0.03, 0.045), 0.3);
    let m = &w.people[p].muscles[14];
    println!("thigh: knee flex {:.2} extend {:.2}; {:?}", m.cap_pos.x, m.cap_neg.x, w.people[p].harm.record[0].1.effects);
    assert!(m.cap_neg.x < m.cap_pos.x - 0.02, "quadriceps should lose more than hamstrings");
    assert_eq!(w.people[p].tone, 1.0);

    // The head: everything goes at once.
    let (w, p) = hit_segment(5, v3(0.0, 0.02, 0.0), 0.3);
    println!("head: {:?} tone {}", w.people[p].harm.record.iter().map(|r| r.1.vitals.clone()).collect::<Vec<_>>(), w.people[p].tone);
    assert!(w.people[p].harm.brain && w.people[p].tone < 0.05);

    // A hand hit lets go.
    let (w, p) = hit_segment(13, V3::ZERO, 0.1);
    println!("hand: {:?}", w.people[p].harm.grip(w.tick, w.rates.h));
    assert!(w.people[p].harm.grip(w.tick, w.rates.h)[1] < 0.6);
}

#[test]
fn blood_drips_and_pools() {
    let (w, p) = hit_segment(14, V3::ZERO, 25.0);
    let g = &w.people[p].harm;
    println!("lost {:.0} ml, flow {:.0}, {} marks, largest {:.3} m, openings {:?}", g.lost, g.flow, w.damage.marks.len(), w.damage.marks.iter().map(|m| m.size).fold(0.0, f64::max), g.openings.iter().map(|o| (o.radius, o.lost, o.flow)).collect::<Vec<_>>());
    assert!(!w.damage.marks.is_empty());
}

#[test]
fn a_wall_of_layers_stops_a_bullet_and_throws_little_back() {
    let mut w = shop();
    w.fire(&muzzle(v3(3.0, 0.7, -0.5), v3(6.0, 0.38, -0.67)));
    let mut back = 0.0f64;
    for _ in 0..600 {
        w.step();
        for f in w.damage.flying.iter().filter(|f| f.b.pos.x < 5.9 && f.b.vel.x < 0.0) { back = back.max(f.b.vel.length()); }
    }
    let hits: Vec<_> = w.events.iter().filter(|e| e.kind == 6).map(|e| (e.mb, e.n.x, e.p)).collect();
    println!("fastest back {back:.0} m/s, {hits:?}");
    assert!(hits.iter().take(2).all(|h| h.1 < -0.99), "both layers were met square to their face");
    assert!(back < 60.0);
}

/// How long each breath in lasts and how much it draws, over `t` seconds.
fn breaths(w: &mut World, p: usize, t: f64) -> Vec<(f64, f64, f64)> {
    let mut all: Vec<(f64, f64, f64)> = vec![];
    let (h, mut inn) = (w.rates.h, false);
    for k in 0..(t / h) as u64 {
        w.step();
        w.events.clear();
        let air = w.people[p].harm.air;
        if air < -0.02 && !inn { all.push((k as f64 * h, 0.0, 0.0)); }
        if air < -0.02 { let b = all.last_mut().unwrap(); b.1 += h; b.2 -= air * h; }
        inn = if inn { air <= 0.005 } else { air < -0.02 };
    }
    all
}

#[test]
fn a_hit_catches_the_breath_and_then_it_comes_unevenly() {
    let spread = |x: &[f64]| { let m = x.iter().sum::<f64>() / x.len() as f64; (x.iter().map(|x| (x - m).powi(2)).sum::<f64>() / x.len() as f64).sqrt() / m };
    let gaps = |b: &[(f64, f64, f64)]| b.windows(2).map(|x| x[1].0 - x[0].0).collect::<Vec<_>>();
    let mut w = shop();
    let p = man(&mut w, v3(3.2, 0.0, 0.1), -PI / 2.0);
    let calm = breaths(&mut w, p, 25.0);
    let b = w.people[p].seg[6];
    let to = w.kin[b as usize].x + v3(0.0, 0.03, 0.0);
    w.fire(&muzzle(v3(-2.0, to.y, to.z), to));
    run(&mut w, 0.05);
    assert!(!w.people[p].harm.record.is_empty());
    let hurt = breaths(&mut w, p, 25.0);
    for b in &calm { println!("calm {:.2} s: {:.2} s, {:.2} l", b.0, b.1, b.2); }
    for b in &hurt { println!("hurt {:.2} s: {:.2} s, {:.2} l", b.0, b.1, b.2); }
    println!("spread {:.2} then {:.2}, first in after {:.2} s", spread(&gaps(&calm)), spread(&gaps(&hurt)), hurt[0].0);
    assert!(spread(&gaps(&calm)) < 0.15 && spread(&gaps(&hurt)) > 0.2);
    assert!(hurt[0].0 > 0.25, "the throat shuts first");
    assert!(hurt[1..4].iter().all(|b| b.1 < 0.7 * calm[1].1), "the first ones are short");
    assert!(w.people[p].harm.fill.abs() < 2.5);
}
