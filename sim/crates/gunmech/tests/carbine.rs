use glam::{DQuat, DVec3};
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;
use std::time::Instant;

fn spec() -> Arc<CarbineSpec> {
    Arc::new(CarbineSpec::new())
}

fn ready(rounds: usize, seed: u64) -> Carbine {
    let s = spec();
    Carbine::new(s.clone(), seed).with_magazine(CarbineMagazine::loaded(&s, rounds, seed)).with_chambered(Round::live(0.3)).with_hammer_cocked()
}

#[derive(Default, Debug)]
struct Shot {
    fired: Option<Muzzle>,
    unlock: Option<f64>,
    rear: Option<f64>,
    home: Option<f64>,
    thrown: Vec<(Round, DVec3)>,
    pull: f64,
    seen: Vec<Hit>,
}

fn squeeze(t: f64) -> f64 {
    if t < 0.07 { (0.0005 + t * 0.12).min(0.0046) } else { 0.0 }
}

/// Squeeze over 40 ms, hold, let go.
fn shoot(rig: &mut Rig<Carbine>, seconds: f64) -> Shot {
    let mut s = Shot::default();
    let mut at = 0.0;
    rig.run(seconds, |r, o, t| {
        r.finger.want = squeeze(t);
        if s.fired.is_none() {
            s.pull = s.pull.max(r.finger.force);
        }
        if let Some(m) = &o.muzzle {
            at = t;
            s.fired = Some(*m);
        }
        for e in r.gun.events() {
            s.seen.push(e.hit);
            match e.hit {
                Hit::BufferRear if s.rear.is_none() => s.rear = Some(t - at),
                Hit::BoltTurn if s.unlock.is_none() && s.fired.is_some() => s.unlock = Some(t - at),
                _ => {}
            }
        }
        if s.rear.is_some() && s.home.is_none() && r.gun.carrier().0 > -3.0e-4 {
            s.home = Some(t - at);
        }
        s.thrown.extend(o.rounds.iter().map(|l| (l.what, l.vel)));
    });
    s
}

fn string(rounds: usize, hold: Hold, seed: u64) -> (Rig<Carbine>, Vec<Shot>) {
    let mut rig = Rig::new(ready(rounds, seed), hold);
    rig.run(0.03, |_, _, _| {});
    let mut shots = Vec::new();
    for _ in 0..=rounds {
        let s = shoot(&mut rig, 0.15);
        if s.fired.is_none() {
            break;
        }
        shots.push(s);
        if rig.gun.locked_open() {
            break;
        }
    }
    (rig, shots)
}

fn within(what: &str, x: f64, lo: f64, hi: f64) {
    assert!(x >= lo && x <= hi, "{what} is {x}, wanted {lo} to {hi}");
}

#[test]
fn weighs_what_a_carbine_does_and_rounds_add_to_it() {
    let s = spec();
    let empty = Carbine::new(s.clone(), 1).with_magazine(CarbineMagazine::empty(&s)).mass_props();
    within("empty mass", empty.mass, 2.8, 3.3);
    let full = Carbine::new(s.clone(), 1).with_magazine(CarbineMagazine::loaded(&s, 30, 1)).mass_props();
    let ck = &s.cartridge;
    let round = ck.case_mass + ck.bullet_mass + ck.powder_mass;
    within("thirty rounds", full.mass - empty.mass, 29.99 * round, 30.01 * round);
    assert!(full.com.y < empty.com.y - 0.005, "rounds hang below the gun");
}

#[test]
fn a_full_magazine_runs_until_the_follower_lifts_the_catch() {
    for (seed, hold) in [(1, Hold::SHOULDER), (2, Hold::SHOULDER), (3, Hold::HIP), (4, Hold::RELAXED)] {
        let (rig, shots) = string(30, hold, seed);
        assert_eq!(shots.len(), 31, "seed {seed}");
        assert!(rig.gun.locked_open(), "seed {seed} did not lock open");
        assert!(shots[30].seen.contains(&Hit::FollowerCatch) && shots[30].seen.contains(&Hit::BoltCatch));
        assert_eq!(rig.gun.rounds().count(), 0);
        for (i, s) in shots.iter().enumerate() {
            assert!(s.thrown.len() == 1 && s.thrown[0].0.spent, "seed {seed} shot {i} throws its own case, {:?}", s.thrown);
            assert!(s.thrown[0].1.x < -1.0, "seed {seed} shot {i} throws it to the right, {:?}", s.thrown);
        }
    }
}

#[test]
fn ballistics_and_timing_match_a_short_barrelled_rifle() {
    let (_, shots) = string(10, Hold::SHOULDER, 1);
    for s in &shots {
        let m = s.fired.as_ref().unwrap();
        within("bullet speed", m.vel.length(), 830.0, 890.0);
        within("peak pressure", m.peak_pressure, 320.0e6, 400.0e6);
        within("lugs open after the bullet has left", s.unlock.unwrap(), 0.8e-3, 2.5e-3);
        within("buffer at the end of its tube", s.rear.unwrap(), 0.014, 0.025);
        within("trigger pull", s.pull, 15.0, 30.0);
    }
    for s in &shots[..10] {
        within("cycle", s.home.unwrap(), 0.040, 0.075);
    }
}

#[test]
fn port_size_decides_the_bolt_speed() {
    let speed = |port: f64| {
        let mut s = CarbineSpec::new();
        s.gas.port_area *= port;
        let s = Arc::new(s);
        let gun = Carbine::new(s.clone(), 1).with_magazine(CarbineMagazine::loaded(&s, 5, 1)).with_chambered(Round::live(0.3)).with_hammer_cocked();
        let mut rig = Rig::new(gun, Hold::SHOULDER);
        let mut v = 0.0f64;
        let mut thrown = 0;
        rig.run(0.15, |r, o, t| {
            r.finger.want = squeeze(t);
            v = v.min(r.gun.carrier().1);
            thrown += o.rounds.len();
        });
        (-v, thrown, rig.gun.chambered().is_some_and(|r| !r.spent))
    };
    let (starved, normal, wide) = (speed(0.2), speed(1.0), speed(1.6));
    assert!(starved.0 < 0.7 * normal.0 && normal.0 < 0.9 * wide.0, "{starved:?} {normal:?} {wide:?}");
    assert!(normal.2, "a full stroke feeds the next round");
    assert!(!(starved.1 == 1 && starved.2), "a starved piston strokes short and jams, {starved:?}");
}

#[test]
fn momentum_of_gun_balances_bullet_and_gas() {
    let mut rig = Rig::new(ready(30, 5), Hold::FREE);
    rig.gravity = DVec3::ZERO;
    rig.run(0.01, |_, _, _| {});
    let s = rig.gun.spec.clone();
    let centre = |r: &Rig<Carbine>| r.pos + r.rot * r.gun.mass_props().com;
    let mut was = centre(&rig);
    let mut out: Option<Muzzle> = None;
    let (mut pushed, mut left) = (DVec3::ZERO, DVec3::ZERO);
    let mut checked = 0;
    rig.run(0.09, |r, o, t| {
        r.finger.want = squeeze(t);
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

fn trail(gun: &Carbine) -> Vec<u64> {
    let mut v: Vec<u64> = Carbine::PARTS.iter().filter_map(|&p| gun.part_pose(p)).flat_map(|(p, q)| [p.x, p.y, p.z, q.x, q.y, q.z, q.w]).map(f64::to_bits).collect();
    v.extend(gun.rounds().flat_map(|(_, p, q)| [p.x, p.y, p.z, q.x]).map(f64::to_bits));
    v
}

#[test]
fn same_seed_same_bits_and_a_clone_carries_on_alike() {
    let run = |seed: u64| {
        let mut r = Rig::new(ready(30, seed), Hold::HIP);
        shoot(&mut r, 0.09);
        r
    };
    let (a, b, other) = (run(9), run(9), run(10));
    assert_eq!(trail(&a.gun), trail(&b.gun));
    assert_ne!(trail(&a.gun), trail(&other.gun));
    let mut mid = Rig::new(ready(30, 9), Hold::HIP);
    mid.run(0.055, |r, _, t| r.finger.want = squeeze(t));
    let mut twin = mid.clone();
    mid.run(0.03, |_, _, _| {});
    twin.run(0.03, |_, _, _| {});
    assert_eq!(trail(&mid.gun), trail(&twin.gun));
}

#[test]
fn an_empty_chamber_only_clicks() {
    let s = spec();
    let mut rig = Rig::new(Carbine::new(s.clone(), 1).with_hammer_cocked(), Hold::SHOULDER);
    let shot = shoot(&mut rig, 0.2);
    assert!(shot.fired.is_none());
    assert!(shot.seen.contains(&Hit::SearBreak) && shot.seen.contains(&Hit::HammerPin), "{:?}", shot.seen);
    assert!(!rig.gun.is_cocked());
    assert!(rig.gun.in_battery());
}

#[test]
fn a_held_trigger_fires_once_and_the_disconnector_hands_the_hammer_back() {
    let mut rig = Rig::new(ready(5, 4), Hold::SHOULDER);
    let mut shots = 0;
    rig.run(0.3, |r, o, t| {
        r.finger.want = (t * 0.12).min(0.0046);
        shots += o.muzzle.is_some() as u32;
    });
    assert_eq!(shots, 1);
    assert!(rig.gun.is_cocked());
    rig.run(0.1, |r, o, _| {
        r.finger.want = 0.0;
        shots += o.muzzle.is_some() as u32;
    });
    assert_eq!(shots, 1);
    assert!(rig.gun.is_cocked());
    assert!(shoot(&mut rig, 0.2).fired.is_some());
}

/// Haul the charging handle back, then let it fly.
fn rack(rig: &mut Rig<Carbine>) -> Vec<Round> {
    let s = rig.gun.spec.clone();
    let grab = DVec3::new(0.0, s.handle.y, s.handle.z_grab);
    let mut out = Vec::new();
    rig.run(0.6, |r, o, t| {
        let (z, v) = r.gun.handle();
        r.touch.slide = (t < 0.28).then(|| (DVec3::NEG_Z * (60.0 + 60.0 * (v + 0.8) + 4000.0 * (z + 0.0935).min(0.0)).clamp(0.0, 170.0), grab));
        out.extend(o.rounds.iter().map(|l| l.what));
    });
    out
}

#[test]
fn the_charging_handle_loads_the_chamber_and_clears_it() {
    let s = spec();
    let mut rig = Rig::new(Carbine::new(s.clone(), 1).with_magazine(CarbineMagazine::loaded(&s, 6, 1)), Hold::SHOULDER);
    rig.run(0.05, |_, _, _| {});
    assert!(rack(&mut rig).is_empty());
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(false));
    assert!(rig.gun.is_cocked() && rig.gun.in_battery());
    assert_eq!(rig.gun.magazine_count(), 5);
    let thrown = rack(&mut rig);
    assert_eq!(thrown.len(), 1);
    assert!(!thrown[0].spent);
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(false));
    assert_eq!(rig.gun.magazine_count(), 4);
    assert!(rig.gun.handle().0 > -5.0e-4, "the handle went home and latched");
}

#[test]
fn the_handle_stays_home_while_the_gun_fires() {
    let mut rig = Rig::new(ready(5, 2), Hold::SHOULDER);
    let mut out = 0.0f64;
    for _ in 0..3 {
        rig.run(0.15, |r, _, t| {
            r.finger.want = squeeze(t);
            out = out.min(r.gun.handle().0);
        });
    }
    assert!(out > -2.0e-3, "handle moved {out}");
}

#[test]
fn reload_from_lock_with_the_bolt_catch() {
    let (mut rig, _) = string(3, Hold::SHOULDER, 2);
    assert!(rig.gun.locked_open());
    let s = rig.gun.spec.clone();
    let mut fell = None;
    rig.touch.mag_catch = 30.0;
    rig.run(0.4, |_, o, _| if let Some(m) = &o.magazine { fell = Some(m.clone()) });
    rig.touch.mag_catch = 0.0;
    let fell = fell.expect("the magazine drops free");
    assert_eq!(fell.what.count(), 0);
    assert!(fell.vel.dot(s.magazine.axis) > 0.3, "{:?}", fell.vel);
    assert!(!rig.gun.has_magazine() && rig.gun.locked_open());

    let mouth = s.magazine.origin + s.magazine.axis * (s.magazine.well_length - 0.006);
    let full = CarbineMagazine::loaded(&s, 30, 7);
    let full = rig.gun.insert_magazine(full, mouth + DVec3::X * 0.02, DQuat::IDENTITY, DVec3::ZERO).expect_err("it has to be lined up with the well");
    rig.gun.insert_magazine(full, mouth, DQuat::IDENTITY, s.magazine.axis * -0.8).unwrap();
    let mut latched = false;
    let mut deep = mouth.y;
    rig.run(0.35, |r, _, _| {
        let at = r.gun.part_pose(Part::Magazine).unwrap().0.y;
        let rising = (at - deep) / DT;
        deep = at;
        r.touch.magazine = s.magazine.axis * -(8.0 + 80.0 * (0.8 - rising)).clamp(0.0, 90.0);
        latched |= r.gun.events().iter().any(|e| e.hit == Hit::MagLatch);
    });
    rig.touch.magazine = DVec3::ZERO;
    rig.run(0.1, |_, _, _| {});
    assert!(latched && (rig.gun.part_pose(Part::Magazine).unwrap().0 - s.magazine.origin).length() < 1.5e-3);
    assert!(rig.gun.locked_open(), "still open");

    rig.touch.slide_stop = 25.0;
    rig.run(0.2, |_, _, _| {});
    rig.touch.slide_stop = 0.0;
    assert!(rig.gun.in_battery() && !rig.gun.locked_open());
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(false));
    assert_eq!(rig.gun.magazine_count(), 29);
    assert!(shoot(&mut rig, 0.2).fired.is_some());
}

#[test]
fn the_safety_blocks_the_trigger_until_it_is_turned() {
    let mut rig = Rig::new(ready(5, 3), Hold::SHOULDER);
    rig.touch.decocker = -4.0;
    rig.run(0.1, |_, _, _| {});
    rig.touch.decocker = 0.0;
    rig.run(0.05, |_, _, _| {});
    assert!(rig.gun.is_safe());
    let blocked = shoot(&mut rig, 0.2);
    assert!(blocked.fired.is_none() && rig.gun.is_cocked());
    rig.touch.decocker = 4.0;
    rig.run(0.1, |_, _, _| {});
    rig.touch.decocker = 0.0;
    rig.run(0.05, |_, _, _| {});
    assert!(!rig.gun.is_safe());
    assert!(shoot(&mut rig, 0.2).fired.is_some());
}

#[test]
fn at_rest_it_sleeps_and_a_touch_wakes_it() {
    for (rounds, chambered) in [(30, true), (0, false)] {
        let s = spec();
        let mut gun = Carbine::new(s.clone(), 1).with_magazine(CarbineMagazine::loaded(&s, rounds, 1)).with_hammer_cocked();
        if chambered {
            gun = gun.with_chambered(Round::live(0.1));
        }
        let mut inp = Inputs::at_rest(DVec3::NEG_Y * 9.81);
        for _ in 0..6000 {
            gun.step(&inp);
        }
        assert!(gun.is_asleep(), "{rounds} rounds");
        inp.finger = 5.0;
        gun.step(&inp);
        assert!(!gun.is_asleep());
    }
}

#[test]
fn a_drop_on_the_muzzle_does_not_fire() {
    let mut gun = ready(30, 2);
    let mut v = -5.0;
    let mut inp = Inputs::at_rest(DVec3::new(0.0, 0.0, 9.81));
    for i in 0..1200 {
        // Muzzle down at 5 m/s onto hard ground: stopped within 4 ms.
        if i > 60 && v < 0.0 {
            v += 5.0 / 0.004 * DT;
        }
        inp.lin = DVec3::Z * -v.min(0.0);
        assert!(gun.step(&inp).muzzle.is_none(), "fired at step {i}");
    }
}

#[test]
fn the_spec_lists_the_parts_and_sounds_the_code_uses() {
    let s = spec();
    let j = Json::parse(CARBINE_JSON);
    let texts = |list: &str, key: &str| -> Vec<String> { j.list(list).iter().map(|e| e.text(key).to_string()).collect() };
    assert_eq!(texts("parts", "id"), Carbine::PARTS.iter().map(|p| p.name()).collect::<Vec<_>>());
    for e in j.list("sounds") {
        let hit = Hit::ALL[e.num("id") as usize];
        assert_eq!((hit.name(), hit.part().name()), (e.text("name"), e.text("part")));
    }
    let named = texts("sounds", "name");
    let (_, shots) = string(3, Hold::SHOULDER, 1);
    for hit in shots.iter().flat_map(|s| &s.seen) {
        assert!(named.iter().any(|n| n == hit.name()), "{} has no sound", hit.name());
    }
    let gun = Carbine::new(s.clone(), 1).with_magazine(CarbineMagazine::empty(&s));
    for (e, &part) in j.list("parts").iter().zip(Carbine::PARTS) {
        let o = e.nums("origin");
        let at = gun.part_pose(part).unwrap().0;
        assert!((at - DVec3::new(o[0], o[1], o[2])).length() < 2.0e-4, "{} rests at {at}, spec says {o:?}", part.name());
    }
}

#[test]
#[ignore = "needs a quiet machine: cargo test --release -- --ignored --nocapture"]
fn a_step_is_cheap() {
    let busy = (0..5)
        .map(|_| {
            let mut rig = Rig::new(ready(30, 1), Hold::SHOULDER);
            let t = Instant::now();
            shoot(&mut rig, 0.1);
            t.elapsed().as_secs_f64() / (0.1 / DT)
        })
        .fold(f64::MAX, f64::min);
    println!("cycling {:.1} us per base step", busy * 1e6);
    assert!(busy < 60.0e-6, "cycling step takes {busy} s");
}
