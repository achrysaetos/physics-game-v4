use glam::DVec3;
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;
use std::time::Instant;

const PULL: f64 = 0.24;

fn spec() -> Arc<Spec> {
    Arc::new(Spec::pistol())
}

fn ready(rounds: usize, seed: u64) -> Pistol {
    let s = spec();
    Pistol::new(s.clone(), seed).with_magazine(Magazine::loaded(&s, rounds, seed)).with_chambered(Round::live(0.3)).with_hammer_cocked()
}

#[derive(Default, Debug)]
struct Shot {
    fired: Option<Muzzle>,
    rear: Option<f64>,
    home: Option<f64>,
    thrown: Vec<(Round, DVec3)>,
    pull: f64,
    seen: Vec<Hit>,
}

/// Squeeze over 60 ms, then let go.
fn shoot(rig: &mut Rig<Pistol>, seconds: f64) -> Shot {
    let mut s = Shot::default();
    let mut at = 0.0;
    rig.run(seconds, |r, o, t| {
        r.finger.want = if t < 0.06 { t * PULL } else { 0.0 };
        if s.fired.is_none() {
            s.pull = s.pull.max(r.finger.force);
        }
        if let Some(m) = &o.muzzle {
            at = t;
            s.fired = Some(*m);
        }
        for e in r.gun.events() {
            s.seen.push(e.hit);
            if e.hit == Hit::SlideRear && s.rear.is_none() {
                s.rear = Some(t - at);
            }
        }
        if s.fired.is_some() && s.home.is_none() && t > at + 0.012 && r.gun.slide().0 > -3.0e-4 {
            s.home = Some(t - at);
        }
        s.thrown.extend(o.rounds.iter().map(|l| (l.what, l.vel)));
    });
    s
}

fn string(hold: Hold, seed: u64) -> (usize, Rig<Pistol>, Vec<Shot>) {
    let mut rig = Rig::new(ready(16, seed), hold);
    rig.run(0.05, |_, _, _| {});
    let mut shots = Vec::new();
    for _ in 0..17 {
        let s = shoot(&mut rig, 0.25);
        if s.fired.is_none() {
            break;
        }
        shots.push(s);
        if rig.gun.locked_open() || !rig.gun.in_battery() || rig.gun.chambered().is_none_or(|r| r.spent) {
            break;
        }
    }
    (shots.len(), rig, shots)
}

fn within(what: &str, x: f64, lo: f64, hi: f64) {
    assert!(x >= lo && x <= hi, "{what} is {x}, wanted {lo} to {hi}");
}

#[test]
fn weighs_about_a_kilogram_and_rounds_add_to_it() {
    let s = spec();
    let empty = Pistol::new(s.clone(), 1).with_magazine(Magazine::empty(&s)).mass_props();
    within("empty mass", empty.mass, 0.95, 1.06);
    let full = Pistol::new(s.clone(), 1).with_magazine(Magazine::loaded(&s, 16, 1)).mass_props();
    let ck = &s.cartridge;
    let round = ck.case_mass + ck.bullet_mass + ck.powder_mass;
    within("sixteen rounds", full.mass - empty.mass, 15.99 * round, 16.01 * round);
    assert!(full.com.y < empty.com.y, "rounds sit in the grip");
    within("grip to bore", -empty.com.y, 0.015, 0.045);
}

#[test]
fn full_magazine_runs_to_slide_lock() {
    for seed in 1..=4 {
        for hold in [Hold::FIRM, Hold::RELAXED] {
            let (n, rig, shots) = string(hold, seed);
            assert_eq!(n, 17, "seed {seed}");
            assert!(rig.gun.locked_open(), "seed {seed} did not lock open");
            assert_eq!(rig.gun.rounds().count(), 0);
            assert!(shots.iter().all(|s| s.thrown.len() == 1 && s.thrown[0].0.spent), "every shot throws its own case");
            assert!(shots.iter().all(|s| s.thrown[0].1.x < -0.5), "cases leave to the right");
        }
    }
}

#[test]
fn ballistics_and_timing_match_a_service_pistol() {
    let (_, _, shots) = string(Hold::FIRM, 1);
    for s in &shots {
        let m = s.fired.as_ref().unwrap();
        within("bullet speed", m.vel.length(), 345.0, 375.0);
        within("peak pressure", m.peak_pressure, 190.0e6, 250.0e6);
        within("time in the barrel", m.barrel_time, 0.35e-3, 1.0e-3);
        within("slide at the rear", s.rear.unwrap(), 0.006, 0.015);
        within("single action pull", s.pull, 15.0, 25.0);
    }
    for s in &shots[..16] {
        within("cycle", s.home.unwrap(), 0.040, 0.060);
    }
    let v: Vec<f64> = shots.iter().map(|s| s.fired.as_ref().unwrap().vel.length()).collect();
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
    within("shot to shot spread", sd, 0.5, 8.0);
}

#[test]
fn momentum_of_gun_balances_bullet_and_gas() {
    let mut rig = Rig::new(ready(16, 5), Hold::FREE);
    rig.gravity = DVec3::ZERO;
    rig.run(0.01, |_, _, _| {});
    let s = rig.gun.spec.clone();
    let centre = |r: &Rig<Pistol>| r.pos + r.rot * r.gun.mass_props().com;
    let mut was = centre(&rig);
    let mut out: Option<Muzzle> = None;
    let mut pushed = DVec3::ZERO;
    let mut left = DVec3::ZERO;
    let mut checked = 0;
    rig.run(0.07, |r, o, t| {
        r.finger.want = t * PULL;
        pushed -= r.rot * DVec3::Z * r.finger.force * DT;
        if let Some(m) = &o.muzzle {
            out = Some(*m);
        }
        let now = centre(r);
        let gun = (now - was) / DT * r.gun.mass_props().mass;
        was = now;
        let Some(m) = &out else { return };
        if r.gun.pressure() == 0.0 && r.gun.rounds().any(|(c, ..)| c.spent) {
            left += gun - pushed + m.vel * s.cartridge.bullet_mass + m.dir * m.gas_momentum;
            checked += 1;
        }
    });
    assert!(checked > 40, "the case stayed long enough to check, {checked}");
    let m = out.unwrap();
    let off = left.length() / checked as f64 / (m.vel.length() * s.cartridge.bullet_mass + m.gas_momentum);
    println!("free gun: momentum off by {:.3} %", off * 100.0);
    assert!(off < 0.01, "momentum off by {:.3} %", off * 100.0);
}

#[test]
fn a_clamped_gun_passes_on_every_newton_second() {
    let mut gun = ready(16, 5);
    let s = gun.spec.clone();
    let mut inp = Inputs::at_rest(DVec3::ZERO);
    let mut given = DVec3::ZERO;
    let mut was = gun.mass_props().com;
    let mut out: Option<(f64, Muzzle)> = None;
    let (mut left, mut checked) = (DVec3::ZERO, 0);
    for i in 0..900 {
        let t = i as f64 * DT;
        inp.finger = (t * 600.0).min(24.0);
        let o = gun.step(&inp);
        given += (o.force + DVec3::Z * inp.finger) * DT;
        if let Some(m) = o.muzzle {
            out = Some((t, m));
        }
        let p = gun.mass_props();
        let inside = (p.com - was) / DT * p.mass;
        was = p.com;
        // After the barrel has settled and before the ejector.
        if let Some((at, m)) = out.as_ref().filter(|(at, _)| (0.003..0.006).contains(&(t - at))) {
            assert!(*at > 0.0);
            left += given + inside + m.vel * s.cartridge.bullet_mass + m.dir * m.gas_momentum;
            checked += 1;
        }
    }
    let m = out.unwrap().1;
    let off = left.length() / checked as f64 / (m.vel.length() * s.cartridge.bullet_mass + m.gas_momentum);
    println!("clamped gun: momentum off by {:.3} %", off * 100.0);
    assert!(off < 0.002, "momentum off by {:.3} %", off * 100.0);
}

#[test]
fn a_loose_hold_jams_and_a_firm_one_does_not() {
    let jams = |hold: Hold| (1..=8).filter(|&seed| !string(hold, seed).1.gun.locked_open()).count();
    assert_eq!(jams(Hold::FIRM), 0);
    let limp = jams(Hold::LIMP);
    assert!(limp >= 6, "only {limp} of 8 limp magazines jammed");
}

#[test]
fn a_loose_hold_robs_the_slide() {
    let speed = |hold: Hold| {
        let mut rig = Rig::new(ready(4, 3), hold);
        rig.run(0.05, |_, _, _| {});
        let mut hit = 0.0f64;
        rig.run(0.09, |r, _, t| {
            r.finger.want = t * PULL;
            for e in r.gun.events().iter().filter(|e| e.hit == Hit::SlideRear) {
                hit = hit.max(e.speed);
            }
        });
        hit
    };
    let (firm, limp) = (speed(Hold::FIRM), speed(Hold::LIMP));
    assert!(limp < 0.6 * firm, "rear stop at {firm:.2} m/s firm, {limp:.2} m/s limp");
}

fn trail(gun: &Pistol) -> Vec<u64> {
    let mut v: Vec<u64> = Pistol::PARTS.iter().filter_map(|&p| gun.part_pose(p)).flat_map(|(p, q)| [p.x, p.y, p.z, q.x, q.y, q.z, q.w]).map(f64::to_bits).collect();
    v.extend(gun.rounds().flat_map(|(_, p, q)| [p.x, p.y, p.z, q.x]).map(f64::to_bits));
    v
}

#[test]
fn same_seed_same_bits_and_a_clone_carries_on_alike() {
    let mut a = Rig::new(ready(16, 9), Hold::RELAXED);
    let mut b = Rig::new(ready(16, 9), Hold::RELAXED);
    shoot(&mut a, 0.09);
    shoot(&mut b, 0.09);
    assert_eq!(trail(&a.gun), trail(&b.gun));
    let mut mid = Rig::new(ready(16, 9), Hold::RELAXED);
    mid.run(0.055, |r, _, t| r.finger.want = t * PULL);
    let mut twin = mid.clone();
    mid.run(0.03, |_, _, _| {});
    twin.run(0.03, |_, _, _| {});
    assert_eq!(trail(&mid.gun), trail(&twin.gun));
    let mut other = Rig::new(ready(16, 10), Hold::RELAXED);
    shoot(&mut other, 0.09);
    assert_ne!(trail(&a.gun), trail(&other.gun));
}

#[test]
fn empty_chamber_only_clicks() {
    let s = spec();
    let mut rig = Rig::new(Pistol::new(s.clone(), 1).with_magazine(Magazine::empty(&s)).with_hammer_cocked(), Hold::FIRM);
    let shot = shoot(&mut rig, 0.2);
    assert!(shot.fired.is_none());
    assert!(shot.seen.contains(&Hit::SearBreak) && shot.seen.contains(&Hit::HammerPin), "{:?}", shot.seen);
    assert!(!rig.gun.is_cocked());
    assert!(rig.gun.slide().0.abs() < 1.0e-3);
}

#[test]
fn double_action_is_long_and_heavy_and_fires() {
    let s = spec();
    let gun = Pistol::new(s.clone(), 2).with_magazine(Magazine::loaded(&s, 3, 2)).with_chambered(Round::live(0.0));
    let mut rig = Rig::new(gun, Hold::FIRM);
    rig.run(0.05, |_, _, _| {});
    let (mut pull, mut way, mut fired) = (0.0f64, 0.0f64, false);
    rig.run(0.25, |r, o, t| {
        r.finger.want = if fired { 0.0 } else { t * 0.12 };
        if !fired {
            pull = pull.max(r.finger.force);
            way = way.max(r.pad_travel());
        }
        fired |= o.muzzle.is_some();
    });
    assert!(fired);
    within("double action pull", pull, 38.0, 60.0);
    within("double action travel", way, 0.010, 0.020);
    assert!(rig.gun.is_cocked(), "the slide cocked the hammer for the next shot");
}

#[test]
fn a_held_trigger_fires_once_and_resets_on_release() {
    let mut rig = Rig::new(ready(5, 4), Hold::FIRM);
    let mut shots = 0;
    let mut resets = 0;
    rig.run(0.3, |r, o, t| {
        r.finger.want = (t * PULL).min(0.016);
        shots += o.muzzle.is_some() as u32;
        resets += r.gun.events().iter().filter(|e| e.hit == Hit::TriggerReset).count();
    });
    assert_eq!((shots, resets), (1, 0));
    rig.run(0.1, |r, _, _| {
        r.finger.want = 0.0;
        resets += r.gun.events().iter().filter(|e| e.hit == Hit::TriggerReset && e.energy > 1.0e-3).count();
    });
    assert_eq!(resets, 1);
    assert!(shoot(&mut rig, 0.2).fired.is_some());
}

/// Pull the slide back by hand against its spring, then let it go.
fn rack(rig: &mut Rig<Pistol>) {
    let grab = DVec3::new(0.0, 0.004, -0.045);
    rig.run(0.25, |r, _, _| {
        let (z, v) = r.gun.slide();
        r.touch.slide = Some((DVec3::new(0.0, 0.0, (-110.0 - 40.0 * (v + 0.4) - 4000.0 * (z + 0.0452).min(0.0)).clamp(-150.0, 0.0)), grab));
    });
    rig.touch.slide = None;
    rig.run(0.15, |_, _, _| {});
}

#[test]
fn racking_loads_the_chamber_and_throws_a_live_round() {
    let s = spec();
    let mut rig = Rig::new(Pistol::new(s.clone(), 1).with_magazine(Magazine::loaded(&s, 6, 1)), Hold::FIRM);
    rig.run(0.05, |_, _, _| {});
    rack(&mut rig);
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(false));
    assert!(rig.gun.is_cocked() && rig.gun.in_battery());
    assert_eq!(rig.gun.magazine().unwrap().count(), 5);

    let grab = DVec3::new(0.0, 0.004, -0.045);
    let mut thrown = Vec::new();
    rig.run(0.4, |r, o, t| {
        let (z, v) = r.gun.slide();
        r.touch.slide = (t < 0.1).then(|| (DVec3::new(0.0, 0.0, (-120.0 - 40.0 * (v + 1.5) - 4000.0 * (z + 0.0452).min(0.0)).clamp(-190.0, 0.0)), grab));
        thrown.extend(o.rounds.iter().map(|l| l.what));
    });
    assert_eq!(thrown.len(), 1);
    assert!(!thrown[0].spent);
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(false));
    assert_eq!(rig.gun.magazine().unwrap().count(), 4);
}

#[test]
fn reload_from_lock() {
    let (_, mut rig, _) = string(Hold::FIRM, 2);
    assert!(rig.gun.locked_open());
    let s = rig.gun.spec.clone();

    let mut fell = None;
    rig.touch.mag_catch = 25.0;
    rig.run(0.4, |_, o, _| {
        if let Some(m) = &o.magazine {
            fell = Some(m.clone());
        }
    });
    rig.touch.mag_catch = 0.0;
    let fell = fell.expect("the magazine drops free");
    assert_eq!(fell.what.count(), 0);
    assert!(fell.vel.dot(s.magazine.axis) > 0.3, "{:?}", fell.vel);
    assert!(rig.gun.magazine().is_none() && rig.gun.locked_open());

    let deep = s.magazine.well_length - 0.006;
    let full = Magazine::loaded(&s, 16, 7);
    let crooked = rig.gun.insert_magazine(full, s.magazine.origin + s.magazine.axis * deep + DVec3::X * 0.02, glam::DQuat::IDENTITY, DVec3::ZERO);
    let full = crooked.expect_err("it has to be lined up with the well");
    rig.gun.insert_magazine(full, s.magazine.origin + s.magazine.axis * deep, glam::DQuat::IDENTITY, s.magazine.axis * -0.8).unwrap();
    let mut latched = false;
    rig.run(0.3, |r, _, _| {
        let rising = -r.gun.magazine_travel().unwrap().1;
        r.touch.magazine = s.magazine.axis * -(4.0 + 60.0 * (0.8 - rising)).clamp(0.0, 60.0);
        latched |= r.gun.events().iter().any(|e| e.hit == Hit::MagLatch);
    });
    rig.touch.magazine = DVec3::ZERO;
    rig.run(0.05, |_, _, _| {});
    assert!(latched && rig.gun.magazine_travel().unwrap().2, "{:?}", rig.gun.magazine_travel());
    assert!(rig.gun.locked_open(), "still open");

    rig.touch.slide_stop = 35.0;
    rig.run(0.2, |_, _, _| {});
    rig.touch.slide_stop = 0.0;
    assert!(rig.gun.in_battery() && !rig.gun.locked_open());
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(false));
    assert_eq!(rig.gun.magazine().unwrap().count(), 15);
    assert!(shoot(&mut rig, 0.2).fired.is_some());
}

#[test]
fn a_magazine_let_go_short_of_the_catch_falls_out() {
    let s = spec();
    let mut rig = Rig::new(Pistol::new(s.clone(), 1), Hold::FIRM);
    let at = s.magazine.origin + s.magazine.axis * (s.magazine.well_length - 0.01);
    rig.gun.insert_magazine(Magazine::loaded(&s, 8, 1), at, glam::DQuat::IDENTITY, s.magazine.axis * -0.4).unwrap();
    let mut out = 0;
    rig.run(0.5, |_, o, _| out += o.magazine.as_ref().map_or(0, |m| m.what.count()));
    assert_eq!(out, 8, "handed back with its rounds");
    assert!(rig.gun.magazine().is_none());
}

#[test]
fn decocker_lowers_the_hammer_without_firing() {
    let mut rig = Rig::new(ready(5, 1), Hold::FIRM);
    rig.run(0.05, |_, _, _| {});
    let mut fired = false;
    rig.touch.decocker = 14.0;
    rig.run(0.2, |_, o, _| fired |= o.muzzle.is_some());
    rig.touch.decocker = 0.0;
    rig.run(0.1, |_, o, _| fired |= o.muzzle.is_some());
    assert!(!fired);
    assert!(!rig.gun.is_cocked());
    within("hammer at rest", rig.gun.hammer().0, -0.05, 0.35);
}

#[test]
fn a_drop_on_the_muzzle_or_hammer_does_not_fire() {
    for way in [DVec3::Z, DVec3::NEG_Z, DVec3::NEG_Y] {
        for cocked in [true, false] {
            let s = spec();
            let gun = Pistol::new(s.clone(), 1).with_magazine(Magazine::loaded(&s, 16, 1)).with_chambered(Round::live(0.0));
            let gun = if cocked { gun.with_hammer_cocked() } else { gun };
            let mut gun = gun;
            let mut inp = Inputs::at_rest(DVec3::ZERO);
            let mut fired = false;
            let mut moved = 0.0f64;
            for i in 0..1200 {
                // 1.5 m onto wood: 5.4 m/s stopped in about 2 ms.
                let t = i as f64 * DT;
                inp.lin = way * (5.4 * (1.0 - ((t - 0.02) / 0.002).clamp(0.0, 1.0)));
                fired |= gun.step(&inp).muzzle.is_some();
                moved = moved.max(-gun.slide().0);
            }
            assert!(!fired, "fired along {way:?}, cocked {cocked}");
            if way == DVec3::NEG_Z {
                assert!(moved > 0.0005, "the slide is free to move on its spring, moved {moved}");
            }
        }
    }
}

#[test]
fn events_name_the_whole_cycle_in_order() {
    let mut rig = Rig::new(ready(5, 1), Hold::FIRM);
    let shot = shoot(&mut rig, 0.25);
    let mut from = 0;
    for want in [
        Hit::SearBreak,
        Hit::HammerPin,
        Hit::HammerSlide,
        Hit::PinPrimer,
        Hit::Unlock,
        Hit::BarrelStop,
        Hit::CaseEjector,
        Hit::SlideRear,
        Hit::RoundStripped,
        Hit::Battery,
        Hit::TriggerReset,
    ] {
        let i = shot.seen[from..].iter().position(|&h| h == want).unwrap_or_else(|| panic!("no {want:?} after event {from}"));
        from += i;
    }
}

#[test]
#[ignore = "needs a quiet machine: cargo test --release -- --ignored --nocapture"]
fn a_step_is_cheap() {
    let mut gun = ready(16, 1);
    let inp = Inputs::at_rest(DVec3::NEG_Y * 9.81);
    for _ in 0..6000 {
        gun.step(&inp);
    }
    assert!(gun.is_asleep());
    let t = Instant::now();
    for _ in 0..100_000 {
        std::hint::black_box(gun.step(&inp));
    }
    let idle = t.elapsed().as_secs_f64() / 1e5;
    // Best of several, since the machine is shared.
    let busy = (0..5)
        .map(|_| {
            let mut rig = Rig::new(ready(16, 1), Hold::FIRM);
            let t = Instant::now();
            shoot(&mut rig, 0.11);
            t.elapsed().as_secs_f64() / (0.11 / DT)
        })
        .fold(f64::MAX, f64::min);
    println!("idle {:.3} us, cycling {:.1} us per base step", idle * 1e6, busy * 1e6);
    assert!(idle < 1.0e-6, "idle step takes {idle} s");
    assert!(busy < 40.0e-6, "cycling step takes {busy} s");
}

#[test]
fn the_spec_lists_the_parts_and_sounds_the_code_uses() {
    let s = spec();
    let j = Json::parse(PISTOL_JSON);
    let texts = |list: &str, key: &str| -> Vec<String> { j.list(list).iter().map(|e| e.text(key).to_string()).collect() };
    assert_eq!(texts("parts", "id"), Pistol::PARTS.iter().map(|p| p.name()).collect::<Vec<_>>());
    for e in j.list("sounds") {
        let hit = Hit::ALL[e.num("id") as usize];
        assert_eq!((hit.name(), hit.part().name()), (e.text("name"), e.text("part")));
    }

    let gun = Pistol::new(s.clone(), 1).with_magazine(Magazine::empty(&s));
    for (e, &part) in j.list("parts").iter().zip(Pistol::PARTS) {
        if e.has("origin") {
            let o = e.nums("origin");
            let at = gun.part_pose(part).unwrap().0;
            assert!((at - DVec3::new(o[0], o[1], o[2])).length() < 2.0e-4, "{} rests at {at}, spec says {o:?}", part.name());
        }
    }
}

#[test]
fn rests_in_a_hand_and_wakes_when_something_happens() {
    let mut gun = ready(15, 1);
    let g = DVec3::NEG_Y * 9.81;
    // A hand that trembles, breathes and walks.
    let sway = |i: u32| {
        let t = i as f64 * DT;
        Inputs { lin: DVec3::new((40.0 * t).sin(), (55.0 * t).cos(), (12.0 * t).sin()) * 0.05, ang: DVec3::new((60.0 * t).sin(), (45.0 * t).cos(), 0.0) * 0.2, finger: 2.0 + 0.05 * (30.0 * t).sin(), ..Inputs::at_rest(g) }
    };
    for i in 0..2400 {
        gun.step(&sway(i));
    }
    let before = gun.clone();
    let awake = (2400..8400).filter(|&i| { gun.step(&sway(i)); !gun.is_asleep() }).count();
    assert!(awake < 60, "worked out in {awake} of 6000 steps");
    for (name, touch) in [
        ("trigger", Inputs { finger: 6.0, ..sway(8400) }),
        ("slide", Inputs { slide: Some((DVec3::NEG_Z * 20.0, DVec3::new(0.0, 0.01, -0.02))), ..sway(8400) }),
        ("knock", Inputs { lin: DVec3::X * 1.0, ..sway(8400) }),
    ] {
        let mut gun = gun.clone();
        gun.step(&touch);
        assert!(!gun.is_asleep(), "{name} does not wake it");
    }
    for &p in gun.parts() {
        if let (Some(a), Some(b)) = (gun.part_pose(p), before.part_pose(p)) {
            assert!((a.0 - b.0).length() < 1.0e-4, "{} has crept", p.name());
        }
    }
}
