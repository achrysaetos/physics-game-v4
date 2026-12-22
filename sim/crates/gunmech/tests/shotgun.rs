use glam::DVec3;
use gunmech::rig::{Hold, Pump, Rig, Stroke, Thumb};
use gunmech::*;
use std::sync::Arc;
use std::time::Instant;

const GRAB: DVec3 = DVec3::new(0.0, -0.031, 0.2);

fn spec() -> Arc<ShotgunSpec> {
    Arc::new(ShotgunSpec::new())
}

fn ready(shells: usize, seed: u64) -> Shotgun {
    Shotgun::new(spec(), seed).with_shells(shells, seed).with_chambered(Round::live(0.3)).with_hammer_cocked()
}

#[derive(Default, Debug)]
struct Seen {
    fired: Option<(f64, Muzzle)>,
    /// When, what, velocity, spin.
    out: Vec<(f64, Round, DVec3, f64)>,
    hits: Vec<Hit>,
    pull: f64,
    /// Rearmost place of the fore-end.
    deep: f64,
}

impl Seen {
    fn saw(&self, hit: Hit) -> bool {
        self.hits.contains(&hit)
    }
}

fn squeeze(t: f64) -> f64 {
    if t < 0.06 { t * 0.12 } else { 0.0 }
}

/// Pull the trigger if asked, and work the fore-end with a hand of `most` newtons.
fn work(rig: &mut Rig<Shotgun>, pump: Option<&mut Pump>, stroke: Option<Stroke>, trigger: bool, seconds: f64) -> Seen {
    let mut s = Seen::default();
    let mut pump = pump;
    rig.run(seconds, |r, o, t| {
        r.finger.want = if trigger { squeeze(t) } else { 0.0 };
        if !s.saw(Hit::SearBreak) {
            s.pull = s.pull.max(r.finger.force);
        }
        if let Some(p) = pump.as_deref_mut() {
            p.want = Some(stroke.map_or(0.002, |s| s.want(t - 0.05)));
            p.step(r);
        }
        if let Some(m) = &o.muzzle {
            s.fired = Some((t, *m));
        }
        s.deep = s.deep.min(r.gun.forend().0);
        s.hits.extend(r.gun.events().iter().map(|e| e.hit));
        s.out.extend(o.rounds.iter().map(|l| (t, l.what, l.vel, l.ang.length())));
    });
    s
}

fn shoot_and_pump(rig: &mut Rig<Shotgun>, pump: &mut Pump, stroke: Stroke) -> Seen {
    work(rig, Some(pump), Some(stroke), true, stroke.seconds() + 0.2)
}

fn rack(rig: &mut Rig<Shotgun>, pump: &mut Pump, stroke: Stroke) -> Seen {
    work(rig, Some(pump), Some(stroke), false, stroke.seconds() + 0.2)
}

fn within(what: &str, x: f64, lo: f64, hi: f64) {
    assert!(x >= lo && x <= hi, "{what} is {x}, wanted {lo} to {hi}");
}

#[test]
fn weighs_what_a_pump_gun_does_and_shells_add_to_it() {
    let s = spec();
    let empty = Shotgun::new(s.clone(), 1).mass_props();
    within("empty mass", empty.mass, 3.1, 3.5);
    let full = Shotgun::new(s.clone(), 1).with_shells(6, 1).mass_props();
    let ck = &s.cartridge;
    let shell = ck.case_mass + ck.bullet_mass + ck.powder_mass;
    within("six shells", full.mass - empty.mass, 5.99 * shell, 6.01 * shell);
    assert!(full.com.z > empty.com.z + 0.01, "shells lie ahead");
}

#[test]
fn six_shots_and_six_pumps_empty_it() {
    for (seed, hold) in [(1, Hold::SHOULDER), (2, Hold::SHOULDER), (3, Hold::HIP), (4, Hold::HIP)] {
        let mut rig = Rig::new(ready(5, seed), hold);
        let mut pump = Pump::new(GRAB, 140.0);
        for i in 0..6 {
            let s = shoot_and_pump(&mut rig, &mut pump, Stroke::PRACTISED);
            assert!(s.fired.is_some(), "seed {seed} shot {i} did not fire");
            assert!(s.out.len() == 1 && s.out[0].1.spent, "seed {seed} shot {i} throws its own hull, {:?}", s.out);
            assert!(s.out[0].2.x < -1.0, "seed {seed} shot {i} throws it to the right, {:?}", s.out);
            assert!(rig.gun.is_locked() && rig.gun.is_cocked(), "seed {seed} shot {i}, fore-end at {:?}", rig.gun.forend());
            assert_eq!(rig.gun.magazine_count(), 4usize.saturating_sub(i));
            assert_eq!(rig.gun.chambered().is_some(), i < 5);
        }
        let last = work(&mut rig, Some(&mut pump), None, true, 0.2);
        assert!(last.fired.is_none() && last.saw(Hit::HammerPin), "empty, it clicks");
        assert_eq!(rig.gun.rounds().count(), 0);
    }
}

#[test]
fn ballistics_and_recoil_match_twelve_gauge_buckshot() {
    for seed in 1..=4 {
        let mut rig = Rig::new(ready(3, seed), Hold::SHOULDER);
        let s = work(&mut rig, None, None, true, 0.1);
        let m = s.fired.unwrap().1;
        within("pellet speed", m.vel.length(), 370.0, 410.0);
        within("peak pressure", m.peak_pressure, 55.0e6, 80.0e6);
        within("recoil", m.vel.length() * m.bullet_mass + m.gas_momentum, 12.0, 16.5);
        within("trigger pull", s.pull, 18.0, 30.0);
    }
}

#[test]
fn nothing_cycles_unless_a_hand_moves_the_forend() {
    for seed in 1..=6 {
        let mut rig = Rig::new(ready(4, seed), Hold::SHOULDER);
        let s = work(&mut rig, None, None, true, 1.0);
        assert!(s.fired.is_some());
        assert!(s.out.is_empty(), "seed {seed} threw {:?} by itself", s.out);
        assert_eq!(rig.gun.magazine_count(), 4);
        assert!(rig.gun.rounds().any(|(r, ..)| r.spent));
    }
}

#[test]
fn cocked_and_locked_it_opens_only_by_the_release() {
    let mut rig = Rig::new(ready(3, 1), Hold::SHOULDER);
    let mut pump = Pump::new(GRAB, 200.0);
    let s = rack(&mut rig, &mut pump, Stroke::PRACTISED);
    assert!(s.deep > -2.0e-3 && rig.gun.is_locked(), "it opened {} against its lock", s.deep);
    rig.touch.slide_stop = 25.0;
    let s = rack(&mut rig, &mut pump, Stroke::PRACTISED);
    rig.touch.slide_stop = 0.0;
    assert!(s.deep < -0.09);
    assert!(s.out.len() == 1 && !s.out[0].1.spent, "a live shell comes out, {:?}", s.out);
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(false));
    assert_eq!(rig.gun.magazine_count(), 2);
}

/// What one pump that turns round at `depth` leaves behind.
fn short(depth: f64, back: f64, seed: u64) -> (Seen, Rig<Shotgun>, Pump) {
    let mut rig = Rig::new(ready(4, seed), Hold::SHOULDER);
    let mut pump = Pump::new(GRAB, 140.0);
    let s = shoot_and_pump(&mut rig, &mut pump, Stroke { depth, back, forward: back, ..Stroke::PRACTISED });
    (s, rig, pump)
}

#[test]
fn a_stroke_that_turns_round_early_puts_the_hull_back() {
    let (s, mut rig, mut pump) = short(0.05, 0.3, 1);
    within("turning point", -s.deep, 0.035, 0.066);
    assert!(s.out.is_empty());
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(true));
    assert!(rig.gun.is_cocked() && rig.gun.is_locked());
    let click = work(&mut rig, Some(&mut pump), None, true, 0.2);
    assert!(click.fired.is_none() && click.saw(Hit::HammerPin), "a hull only clicks");
}

#[test]
fn a_slightly_short_stroke_leaves_a_shell_on_the_lifter() {
    let mut left = 0;
    for seed in 1..=6 {
        let (s, rig, _) = short(0.088, 0.5, seed);
        within("turning point", -s.deep, 0.075, 0.0955);
        assert!(rig.gun.chambered().is_none_or(|r| r.spent), "the lifter never rose");
        left += rig.gun.rounds().skip(rig.gun.magazine_count()).any(|(r, p, _)| !r.spent && p.z < -0.055 && p.y < -0.025) as usize;
    }
    assert!(left >= 5, "{left} of 6 left a shell on the lifter");
}

#[test]
fn a_weak_hand_cannot_open_it() {
    let deep = |most: f64| {
        // The hammer falls on an empty chamber: the action is unlocked, and nothing recoils.
        let mut rig = Rig::new(Shotgun::new(spec(), 2).with_shells(4, 2).with_hammer_cocked(), Hold::SHOULDER);
        let mut pump = Pump::new(GRAB, most);
        work(&mut rig, Some(&mut pump), None, true, 0.35);
        work(&mut rig, Some(&mut pump), Some(Stroke::PRACTISED), false, Stroke::PRACTISED.seconds()).deep
    };
    // Friction takes 18 N, the hammer's spring up to 30 more.
    let (weak, slow, strong) = (deep(12.0), deep(35.0), deep(140.0));
    assert!(weak > -0.002 && slow > -0.05 && strong < -0.097, "weak {weak} slow {slow} strong {strong}");
}

#[test]
fn it_feeds_pointed_up_down_and_canted() {
    for (up, cant) in [(1.4, 0.0), (-1.4, 0.0), (0.0, 1.57), (0.0, -1.57), (0.6, 0.8)] {
        let (up, cant): (f64, f64) = (up, cant);
        let mut rig = Rig::new(ready(2, 5), Hold::SHOULDER);
        rig.gravity = DVec3::new(-cant.sin() * up.cos(), -cant.cos() * up.cos(), -up.sin()) * 9.81;
        let mut pump = Pump::new(GRAB, 140.0);
        for i in 0..3 {
            let s = shoot_and_pump(&mut rig, &mut pump, Stroke::PRACTISED);
            assert!(s.fired.is_some() && s.out.len() == 1, "up {up} cant {cant} shot {i}, {:?}", s.out);
            assert!(rig.gun.is_locked() && rig.gun.chambered().is_some() == (i < 2), "up {up} cant {cant} shot {i}");
        }
    }
}

#[test]
fn the_hull_flies_out_to_the_right_and_spins() {
    let mut speeds = Vec::new();
    for seed in 1..=8 {
        let (s, ..) = short(Stroke::PRACTISED.depth, 0.12, seed);
        assert_eq!(s.out.len(), 1);
        let (_, what, v, spin) = s.out[0];
        assert!(what.spent);
        within("sideways", -v.x, 1.2, 5.0);
        within("spin", spin, 30.0, 400.0);
        speeds.push(v);
    }
    let first = speeds[0];
    assert!(speeds[1..].iter().all(|v| (*v - first).length() > 1.0e-3), "no two alike, {speeds:?}");
}

/// Push a shell up through the loading port, and let go when it is home or after `seconds`.
fn load(rig: &mut Rig<Shotgun>, seconds: f64) -> bool {
    let thumb = Thumb::new(rig.gun.spec.clone(), 0.25, 60.0);
    let (at, rot) = thumb.start();
    if !rig.gun.offer_round(Round::live(0.9), at, rot, DVec3::Z * 0.2) {
        return false;
    }
    rig.run(seconds, |r, _, _| (r.touch.magazine, r.touch.tilt) = r.gun.round_in_port().map_or((DVec3::ZERO, 0.0), |c| thumb.push(&c)));
    (rig.touch.magazine, rig.touch.tilt) = (DVec3::ZERO, 0.0);
    true
}

#[test]
fn a_thumb_fills_the_tube_and_no_more_than_that_fits() {
    let mut rig = Rig::new(Shotgun::new(spec(), 1), Hold::SHOULDER);
    for n in 1..=6 {
        assert!(load(&mut rig, 0.6), "shell {n} was not taken");
        assert_eq!(rig.gun.magazine_count(), n, "shell {n}, {:?}", rig.gun.round_in_port());
        assert!(rig.gun.round_in_port().is_none());
    }
    load(&mut rig, 0.6);
    assert!(rig.gun.round_in_port().is_some());
    assert_eq!(rig.gun.magazine_count(), 6, "the tube is full");
    let mut out = 0;
    rig.run(0.5, |_, o, _| out += o.rounds.len());
    assert!(out == 1 && rig.gun.round_in_port().is_none(), "a seventh falls out again");
    assert_eq!(rig.gun.magazine_count(), 6);
}

#[test]
fn a_loaded_shell_reaches_the_chamber() {
    let mut rig = Rig::new(Shotgun::new(spec(), 3), Hold::SHOULDER);
    load(&mut rig, 0.6);
    load(&mut rig, 0.6);
    let mut pump = Pump::new(GRAB, 140.0);
    rack(&mut rig, &mut pump, Stroke::PRACTISED);
    assert_eq!(rig.gun.chambered().map(|r| r.spent), Some(false));
    assert!(shoot_and_pump(&mut rig, &mut pump, Stroke::PRACTISED).fired.is_some());
    assert!(shoot_and_pump(&mut rig, &mut pump, Stroke::PRACTISED).fired.is_some());
}

#[test]
fn momentum_of_gun_balances_shot_and_gas() {
    let mut rig = Rig::new(ready(5, 5), Hold::FREE);
    rig.gravity = DVec3::ZERO;
    rig.run(0.01, |_, _, _| {});
    let mass = rig.gun.spec.cartridge.bullet_mass;
    let centre = |r: &Rig<Shotgun>| r.pos + r.rot * r.gun.mass_props().com;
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
        if r.gun.pressure() == 0.0 {
            left += gun - pushed + m.vel * mass + m.dir * m.gas_momentum;
            checked += 1;
        }
    });
    assert!(checked > 40, "{checked}");
    let m = out.unwrap();
    let off = left.length() / checked as f64 / (m.vel.length() * mass + m.gas_momentum);
    println!("free gun: momentum off by {:.3} %", off * 100.0);
    assert!(off < 0.01, "momentum off by {:.3} %", off * 100.0);
}

fn trail(gun: &Shotgun) -> Vec<u64> {
    let mut v: Vec<u64> = Shotgun::PARTS.iter().filter_map(|&p| gun.part_pose(p)).flat_map(|(p, q)| [p.x, p.y, p.z, q.x, q.y, q.z, q.w]).map(f64::to_bits).collect();
    v.extend(gun.rounds().flat_map(|(_, p, q)| [p.x, p.y, p.z, q.x]).map(f64::to_bits));
    v
}

#[test]
fn same_seed_same_bits_and_a_clone_carries_on_alike() {
    let run = |seed: u64| {
        let mut r = Rig::new(ready(5, seed), Hold::HIP);
        let mut p = Pump::new(GRAB, 140.0);
        work(&mut r, Some(&mut p), Some(Stroke::PRACTISED), true, 0.3);
        (r, p)
    };
    let (a, b, other) = (run(9), run(9), run(10));
    assert_eq!(trail(&a.0.gun), trail(&b.0.gun));
    assert_ne!(trail(&a.0.gun), trail(&other.0.gun));
    let ((mut mid, mut hand), (mut twin, mut other)) = (a.clone(), a);
    work(&mut mid, Some(&mut hand), Some(Stroke::PRACTISED), false, 0.1);
    work(&mut twin, Some(&mut other), Some(Stroke::PRACTISED), false, 0.1);
    assert_eq!(trail(&mid.gun), trail(&twin.gun));
}

#[test]
fn a_trigger_held_through_the_pump_does_not_fire() {
    let mut rig = Rig::new(ready(4, 4), Hold::SHOULDER);
    let mut pump = Pump::new(GRAB, 140.0);
    let mut shots = 0;
    rig.run(0.7, |r, o, t| {
        r.finger.want = (t * 0.12).min(0.0060);
        pump.want = Some(Stroke::PRACTISED.want(t - 0.05));
        pump.step(r);
        shots += o.muzzle.is_some() as u32;
    });
    assert_eq!(shots, 1);
    assert!(rig.gun.is_cocked() && rig.gun.is_locked());
    work(&mut rig, Some(&mut pump), None, false, 0.1);
    assert!(work(&mut rig, Some(&mut pump), None, true, 0.2).fired.is_some(), "let go and pull again");
}

#[test]
fn the_safety_blocks_the_trigger_until_it_is_pushed() {
    let mut rig = Rig::new(ready(3, 3), Hold::SHOULDER);
    rig.touch.decocker = -12.0;
    rig.run(0.1, |_, _, _| {});
    rig.touch.decocker = 0.0;
    rig.run(0.05, |_, _, _| {});
    assert!(rig.gun.is_safe());
    let blocked = work(&mut rig, None, None, true, 0.2);
    assert!(blocked.fired.is_none() && rig.gun.is_cocked());
    rig.touch.decocker = 12.0;
    rig.run(0.1, |_, _, _| {});
    rig.touch.decocker = 0.0;
    rig.run(0.05, |_, _, _| {});
    assert!(!rig.gun.is_safe());
    assert!(work(&mut rig, None, None, true, 0.2).fired.is_some());
}

#[test]
fn at_rest_it_sleeps_and_a_touch_wakes_it() {
    for (shells, chambered) in [(6, true), (1, true), (0, false)] {
        let mut gun = Shotgun::new(spec(), 1).with_shells(shells, 1).with_hammer_cocked();
        if chambered {
            gun = gun.with_chambered(Round::live(0.1));
        }
        let mut inp = Inputs::at_rest(DVec3::NEG_Y * 9.81);
        for _ in 0..6000 {
            gun.step(&inp);
        }
        assert!(gun.is_asleep(), "{shells} shells");
        inp.finger = 5.0;
        gun.step(&inp);
        assert!(!gun.is_asleep());
    }
}

#[test]
fn a_drop_on_the_muzzle_does_not_fire() {
    let mut gun = ready(5, 2);
    let mut v = -4.0;
    let mut inp = Inputs::at_rest(DVec3::new(0.0, 0.0, 9.81));
    for i in 0..1200 {
        // Muzzle down at 4 m/s onto hard ground: stopped within 4 ms.
        if i > 60 && v < 0.0 {
            v += 4.0 / 0.004 * DT;
        }
        inp.lin = DVec3::Z * -v.min(0.0);
        assert!(gun.step(&inp).muzzle.is_none(), "fired at step {i}");
    }
    assert_eq!(gun.magazine_count(), 5);
}

#[test]
fn the_spec_lists_the_parts_and_sounds_the_code_uses() {
    let j = Json::parse(SHOTGUN_JSON);
    let texts = |list: &str, key: &str| -> Vec<String> { j.list(list).iter().map(|e| e.text(key).to_string()).collect() };
    assert_eq!(texts("parts", "id"), Shotgun::PARTS.iter().map(|p| p.name()).collect::<Vec<_>>());
    for e in j.list("sounds") {
        let hit = Hit::ALL[e.num("id") as usize];
        assert_eq!((hit.name(), hit.part().name()), (e.text("name"), e.text("part")));
    }
    let named = texts("sounds", "name");
    let mut rig = Rig::new(ready(2, 3), Hold::SHOULDER);
    let mut pump = Pump::new(GRAB, 140.0);
    load(&mut rig, 0.6);
    for _ in 0..5 {
        for hit in shoot_and_pump(&mut rig, &mut pump, Stroke::PRACTISED).hits {
            assert!(named.iter().any(|n| n == hit.name()), "{} has no sound", hit.name());
        }
    }
    let gun = Shotgun::new(spec(), 1);
    for (e, &part) in j.list("parts").iter().zip(Shotgun::PARTS) {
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
            let mut rig = Rig::new(ready(5, 1), Hold::SHOULDER);
            let mut pump = Pump::new(GRAB, 140.0);
            let t = Instant::now();
            work(&mut rig, Some(&mut pump), Some(Stroke::PRACTISED), true, 0.4);
            t.elapsed().as_secs_f64() / 2400.0
        })
        .fold(f64::MAX, f64::min);
    println!("{:.1} us a step while it cycles", busy * 1.0e6);
    assert!(busy < 40.0e-6);
}
