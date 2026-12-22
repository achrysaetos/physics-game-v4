use sound::engine::{Engine, EVENT};

const SR: f32 = 48_000.0;
const ROOM: &str = include_str!("../../spec/room.json");

type Ev = [f32; EVENT];

fn ev(e: &Engine, kind: f32, t: f32, mat: &str, at: [f32; 3], n: [f32; 3], p: [f32; 4]) -> Ev {
    let m = e.mats.id(mat) as f32;
    [kind, t, 7.0, 0.0, m, e.mats.id("concrete") as f32, at[0], at[1], at[2], n[0], n[1], n[2], p[0], p[1], p[2], p[3]]
}
fn shot(e: &Engine, t: f32, at: [f32; 3]) -> Ev {
    ev(e, 4.0, t, "steel", at, [1.0, 0.0, 0.0], [0.0, 36e6, 0.4e-3, 365.0])
}
fn shop() -> Engine {
    let mut e = Engine::new(1, SR);
    e.set_room(ROOM).unwrap();
    e.set_listener([-1.5, 1.7, 1.6], [1.0, -0.1, -0.5], [0.0, 1.0, 0.0]);
    e
}
fn run(e: &mut Engine, seconds: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
    while out.len() < (seconds * SR) as usize {
        e.render(&mut l, &mut r);
        out.extend(l.iter().zip(&r).map(|(a, b)| [*a, *b]));
    }
    out
}
fn peak(x: &[[f32; 2]]) -> f32 {
    x.iter().flatten().fold(0.0, |m, v| m.max(v.abs()))
}
fn energy(x: &[[f32; 2]]) -> f32 {
    x.iter().flatten().map(|v| v * v).sum()
}
fn bright(x: &[[f32; 2]]) -> f32 {
    x.windows(2).map(|w| (w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sum::<f32>() / energy(x)
}

#[test]
fn every_material_has_acoustic_data() {
    assert_eq!(Engine::new(1, SR).mats.unknown(), Vec::<&str>::new());
}

#[test]
fn the_shop_rings_as_long_as_a_bare_masonry_unit_should() {
    let e = shop();
    for f in [250.0, 500.0, 1000.0, 2000.0] {
        let t = e.room.rt60(f);
        assert!((0.75..=1.25).contains(&t), "{f} Hz: {t} s");
    }
}

#[test]
fn a_shot_arrives_after_its_flight_time() {
    let mut e = shop();
    e.tone_on = false;
    let at = [-4.0, 1.45, 0.1];
    let s = shot(&e, 0.0, at);
    e.push(&s, 0.0, 1.0 / 60.0);
    let x = run(&mut e, 0.2);
    let first = x.iter().position(|v| v[0].abs().max(v[1].abs()) > 0.3).unwrap() as f32 / SR;
    let flight = ((2.5f32).powi(2) + 0.25f32.powi(2) + 1.5f32.powi(2)).sqrt() / 344.0;
    assert!((flight..flight + 0.012).contains(&first), "heard at {first}, flight {flight}");
}

#[test]
fn broken_events_never_reach_the_speakers() {
    let mut e = shop();
    let mut list = Vec::new();
    for k in 0..16 {
        for bad in [f32::NAN, f32::INFINITY, 1e30, 9e8, -9e8, 0.0, -1.0] {
            list.push(ev(&e, k as f32, 0.001, "steel", [1.0, 1.0, 1.0], [0.0; 3], [bad; 4]));
            list.push(ev(&e, k as f32, 0.001, "pine", [bad; 3], [bad, 0.0, 0.0], [5.0, 3.0, 0.1, 0.01]));
            let mut v = ev(&e, k as f32, 0.002, "brass", [0.0; 3], [0.0, 1.0, 0.0], [0.02, 2.0, 0.004, 0.6]);
            v[4] = bad;
            v[2] = bad;
            list.push(v);
        }
    }
    for scale in [1.0, 0.01, 0.0] {
        e.set_time_scale(scale);
        e.push(&list.concat(), 1.0, 1.02);
        let x = run(&mut e, 0.5);
        assert!(x.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1.0));
    }
    e.set_time_scale(1.0);
    run(&mut e, 4.0);
    let s = shot(&e, 0.0, [-4.0, 1.45, 0.1]);
    e.push(&s, 9.0, 9.02);
    assert!(peak(&run(&mut e, 0.3)) > 0.5, "the engine still plays after rubbish");
}

#[test]
fn a_rewind_leaves_nothing_of_the_old_future() {
    let mut e = shop();
    e.tone_on = false;
    let s = [shot(&e, 0.0, [-4.0, 1.45, 0.1]), shot(&e, 0.3, [-4.0, 1.45, 0.1])].concat();
    e.push(&s, 5.0, 5.4);
    run(&mut e, 0.1);
    e.reset();
    assert_eq!(peak(&run(&mut e, 0.6)), 0.0);
    let s = shot(&e, 0.0, [-4.0, 1.45, 0.1]);
    e.push(&s, 2.0, 2.02);
    assert!(peak(&run(&mut e, 0.1)) > 0.5, "time that jumped back still plays");
}

#[test]
fn a_bullet_hit_long_over_leaves_nothing_in_a_later_sound() {
    let mut fresh = shop();
    fresh.tone_on = false;
    let c = ev(&fresh, 1.0, 0.0, "brass", [-4.0, 0.0, 0.6], [0.0, 1.0, 0.0], [0.004, 0.8, 0.004, 0.6]);
    fresh.push(&c, 3.0, 3.02);
    let want = energy(&run(&mut fresh, 0.1));

    let mut used = shop();
    used.tone_on = false;
    let hit = ev(&used, 6.0, 0.0, "concrete", [5.9, 1.9, 0.3], [-1.0, 0.0, 0.0], [480.0, 350.0, 0.0, 0.0]);
    used.push(&hit, 0.0, 0.02);
    run(&mut used, 3.0);
    used.push(&c, 3.0, 3.02);
    let got = energy(&run(&mut used, 0.1));
    assert!((0.9..1.1).contains(&(got / want)), "a case lands with {got} after an old hit, {want} without");
}

/// A bullet of `joule` that stops at `speed` in a wall of this material, close by in the open.
fn hit(mat: &str, joule: f32, speed: f32) -> Vec<[f32; 2]> {
    let mut e = Engine::new(1, SR);
    e.set_room(r#"{"size": [12, 3.2, 7.5], "open": true}"#).unwrap();
    e.set_listener([0.0, 1.5, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    (e.raw, e.tone_on) = (true, false);
    let mut h = ev(&e, 6.0, 0.02, "lead", [1.5, 1.5, 0.0], [-1.0, 0.0, 0.0], [joule, speed, 0.0, 0.0]);
    h[5] = e.mats.id(mat) as f32;
    e.push(&h, 0.0, 1.0);
    run(&mut e, 0.3)
}

#[test]
fn walls_tell_themselves_apart_under_a_bullet() {
    let [drywall, brick, concrete] = ["drywall", "brick", "concrete"].map(|m| bright(&hit(m, 520.0, 360.0)));
    assert!(1.5 * drywall < brick && 1.5 * brick < concrete, "{drywall} {brick} {concrete}");
}

#[test]
fn more_energy_is_louder_and_duller() {
    let (small, large) = (hit("concrete", 5.0, 360.0), hit("concrete", 520.0, 360.0));
    // Pressure grows with the cube root of the energy, and a small blow is partly too short to hear.
    let louder = peak(&large) / peak(&small);
    assert!((4.0..25.0).contains(&louder), "{louder}");
    assert!(bright(&large) < bright(&small));
}

#[test]
fn frozen_time_falls_silent_and_picks_up_where_it_stopped() {
    let mut e = shop();
    e.tone_on = false;
    let s = shot(&e, 0.0, [-4.0, 1.45, 0.1]);
    e.push(&s, 0.0, 0.02);
    run(&mut e, 0.06);
    e.set_time_scale(0.0);
    run(&mut e, 1.0);
    let frozen = peak(&run(&mut e, 0.5));
    assert!(frozen < 0.02, "still {frozen} while frozen");
    e.set_time_scale(1.0);
    let after = peak(&run(&mut e, 0.3));
    assert!(after > 0.02, "the tail that was in the air comes back, got {after}");
}

#[test]
fn whole_glass_muffles_and_broken_glass_does_not() {
    let hear = |broken: bool| {
        let mut e = shop();
        e.tone_on = false;
        let i = e.room.panes.iter().position(|s| (s.c[0] + 3.0).abs() < 0.1).unwrap();
        e.set_pane(i, broken);
        e.set_listener([-2.4, 1.5, 2.7], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        run(&mut e, 0.05);
        let k = ev(&e, 1.0, 0.0, "steel", [-3.6, 1.2, 2.7], [0.0, 1.0, 0.0], [0.4, 3.0, 0.2, 0.6]);
        e.push(&k, 0.0, 0.02);
        let through = run(&mut e, 0.0105);
        (through, run(&mut e, 0.1))
    };
    let (shut, open) = (hear(false), hear(true));
    assert!(energy(&open.0) > 30.0 * energy(&shut.0), "straight through: open {} shut {}", energy(&open.0), energy(&shut.0));
    assert!(bright(&open.0) > 1.5 * bright(&shut.0), "open {} shut {}", bright(&open.0), bright(&shut.0));
    assert!(energy(&shut.1) > 0.2 * energy(&open.1), "the room still carries it over the top");
}

#[test]
fn the_near_ear_hears_first_and_louder() {
    let mut e = shop();
    e.tone_on = false;
    e.set_listener([0.0, 1.6, 0.1], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
    let k = ev(&e, 1.0, 0.0, "steel", [1.2, 1.6, 0.1], [0.0, 1.0, 0.0], [0.4, 3.0, 0.2, 0.6]);
    e.push(&k, 0.0, 0.02);
    let x = run(&mut e, 0.012);
    let first = |c: usize| x.iter().position(|v| v[c].abs() > 0.15 * x.iter().fold(0.0f32, |m, v| m.max(v[c].abs()))).unwrap() as f32 / SR;
    let sum = |c: usize| x.iter().map(|v| v[c] * v[c]).sum::<f32>();
    let gap = first(0) - first(1);
    assert!((0.4e-3..0.9e-3).contains(&gap), "source on the right, left ear late by {gap} s");
    assert!(sum(1) > 4.0 * sum(0));
}

#[test]
fn poll_size_does_not_move_events() {
    let onset = |polls: usize| {
        let mut e = shop();
        e.tone_on = false;
        let mut out = Vec::new();
        for i in 0..polls {
            let (t0, t1) = (0.2 * i as f64 / polls as f64, 0.2 * (i + 1) as f64 / polls as f64);
            let mut list = Vec::new();
            if (t0..t1).contains(&0.1) {
                list.extend(shot(&e, (0.1 - t0) as f32, [-4.0, 1.45, 0.1]));
            }
            e.push(&list, t0, t1);
            out.extend(run(&mut e, 0.2 / polls as f32));
        }
        out.extend(run(&mut e, 0.2));
        out.iter().position(|v| v[0].abs() > 0.3).unwrap() as f32 / SR
    };
    let (a, b) = (onset(12), onset(24));
    assert!((a - b).abs() < 0.02, "{a} against {b}");
}

#[test]
fn props_from_the_room_file_sound_like_what_they_are() {
    use sound::json::Json;
    use sound::objects::{kind_of, Kind};
    let e = shop();
    let doc = Json::parse(ROOM).unwrap();
    let kind = |mesh: &str| {
        let i = doc.get("props").arr().iter().position(|p| p.get("mesh").str() == mesh).unwrap();
        let k = e.room.props[i];
        kind_of(&e.mats.list[k.mat], e.mats.name(k.mat), k.mass, Some(&k))
    };
    assert!(matches!(kind("rusty_can"), Kind::Tin { full: false, .. }));
    assert!(matches!(kind("paint_tin"), Kind::Tin { full: true, .. }));
    assert!(matches!(kind("claw_hammer"), Kind::Bar { .. }));
    assert!(matches!(kind("screw"), Kind::Bar { .. }));
    assert!(matches!(kind("tile_loose"), Kind::Sheet { .. }));
}
