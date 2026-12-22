use sound::engine::{Engine, EVENT};

const SR: f32 = 48_000.0;
const ROOM: &str = include_str!("../../spec/room.json");
const STREET: &str = include_str!("../../web/areas/street/area.json");

type Ev = [f32; EVENT];

fn street() -> Engine {
    let mut e = Engine::new(1, SR);
    e.set_room(ROOM).unwrap();
    e.set_area(0, STREET).unwrap();
    e.raw = true;
    e
}
fn ev(e: &Engine, kind: f32, t: f32, a: f32, ma: &str, mb: &str, at: [f32; 3], n: [f32; 3], p: [f32; 4]) -> Ev {
    [kind, t, a, 0.0, e.mats.id(ma) as f32, e.mats.id(mb) as f32, at[0], at[1], at[2], n[0], n[1], n[2], p[0], p[1], p[2], p[3]]
}
const SHOT: f32 = 0.02;
fn pistol(e: &Engine, at: [f32; 3], aim: [f32; 3]) -> Ev {
    ev(e, 4.0, SHOT, 1.0, "steel", "steel", at, aim, [0.0, 36e6, 0.4e-3, 365.0])
}
fn play(e: &mut Engine, events: &[Ev], ear: [f32; 3], fwd: [f32; 3], seconds: f32) -> Vec<f32> {
    e.set_listener(ear, fwd, [0.0, 1.0, 0.0]);
    for v in events {
        e.schedule(v[1] as f64, *v);
    }
    let mut out = Vec::new();
    let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
    while out.len() < (seconds * SR) as usize {
        e.render(&mut l, &mut r);
        out.extend(l.iter().zip(&r).map(|(a, b)| a.abs().max(b.abs())));
    }
    out
}
fn peak(x: &[f32], from_ms: f32, to_ms: f32) -> (f32, f32) {
    let at = |ms: f32| (ms * SR / 1000.0) as usize;
    let (i, p) = x[at(from_ms)..at(to_ms)].iter().enumerate().fold((0, 0.0f32), |m, (i, v)| if *v > m.1 { (i, *v) } else { m });
    (from_ms + i as f32 * 1000.0 / SR, p)
}

#[test]
fn the_ground_is_known_by_its_look_and_climbs_in_the_passage() {
    let e = street();
    let o = e.outside.as_ref().unwrap();
    let under = |x: f32, y: f32, z: f32| { let (h, g) = o.ground([x, y, z]); (h, g.map_or("", |g| g.look)) };
    assert_eq!(under(-7.5, 0.3, 0.0).1, "flags");
    assert_eq!(under(-12.0, 0.3, 0.0).1, "asphalt");
    let climb: Vec<f32> = (0..=12).map(|i| under(-6.2 + i as f32, 1.6, 5.2).0).collect();
    assert!(climb.windows(2).all(|w| w[1] >= w[0] - 1e-3), "{climb:?}");
    assert!(climb[0] < 0.1 && (climb[12] - 1.0).abs() < 0.1, "{climb:?}");
}

#[test]
fn things_outside_are_numbered_past_those_of_the_shop() {
    let e = street();
    let o = e.outside.as_ref().unwrap();
    let (panes, props) = (e.room.panes.len(), e.room.props.len());
    assert!(o.pane(panes).is_some() && panes == 11);
    let own = sound::json::Json::parse(STREET).unwrap().get("props").arr().len();
    assert!(own > 0 && o.prop(0).is_some() && e.prop(props + own - 1).is_some() && e.prop(props + own).is_none());
    let (id, _) = o.solid_at([-18.3, 1.53, 8.74], e.mats.id("brick")).unwrap();
    assert!(id >= 100_000, "{id}");
}

#[test]
fn the_houses_opposite_answer_a_shot() {
    let mut e = street();
    let (at, ear) = ([-8.0, 1.45, -9.0], [-7.6, 1.6, -9.1]);
    let s = pistol(&e, at, [-1.0, 0.0, 0.0]);
    let x = play(&mut e, &[s], ear, [-1.0, 0.0, 0.0], 0.52).split_off((SHOT * SR) as usize);
    let (first, direct) = peak(&x, 0.0, 10.0);
    let (slap, level) = peak(&x, 45.0, 85.0);
    let due = ((18.3 - 7.6) + (18.3 - 8.0)) / 344.0 * 1000.0;
    assert!((slap - first - due).abs() < 6.0, "{} ms, due {due}", slap - first);
    assert!((0.02..0.3).contains(&(level / direct)), "{}", level / direct);
    let (_, late) = peak(&x, 400.0, 490.0);
    assert!(late < 0.006 * direct, "{}", late / direct);
}

#[test]
fn a_broken_front_lets_the_shot_out() {
    let heard = |gone: bool| {
        let mut e = street();
        (0..10).for_each(|i| e.set_pane(i, gone));
        let s = pistol(&e, [-2.0, 1.45, 1.0], [1.0, 0.0, 0.1]);
        let x = play(&mut e, &[s], [-9.3, 1.6, 0.45], [1.0, 0.0, 0.0], 0.4);
        x.iter().map(|v| v * v).sum::<f32>()
    };
    let (shut, open) = (heard(false), heard(true));
    assert!(open > 5.0 * shut, "{shut} {open}");
}

#[test]
fn a_place_without_air_only_counts() {
    let mut e = Engine::new(1, SR);
    e.set_room(ROOM).unwrap();
    e.set_area(0, r#"{"solids": [], "panes": [], "props": [{"mat": "steel", "mass": 3.0, "shapes": [{"box": [0.1, 0.1, 0.1]}]}]}"#).unwrap();
    assert!(e.prop(e.room.props.len()).is_some());
    let s = pistol(&e, [-4.0, 1.45, 0.1], [1.0, 0.0, 0.0]);
    let x = play(&mut e, &[s], [-1.5, 1.7, 1.6], [1.0, 0.0, 0.0], 0.3);
    assert!(x.iter().all(|v| v.is_finite()) && peak(&x, 0.0, 70.0).1 > 0.05);
}

#[test]
fn an_old_shot_does_not_change_how_a_new_one_is_heard() {
    let heard = |first: bool| {
        let mut e = street();
        (e.raw, e.tone_on) = (false, false);
        let mut a = pistol(&e, [-8.0, 1.45, -9.0], [-1.0, 0.0, 0.0]);
        let mut list = vec![];
        if first {
            list.push(a);
        }
        a[1] = 1.2;
        list.push(a);
        let x = play(&mut e, &list, [-7.6, 1.6, -9.1], [-1.0, 0.0, 0.0], 1.6);
        x[(1.215 * SR) as usize..(1.35 * SR) as usize].iter().map(|v| v * v).sum::<f32>()
    };
    let (alone, after) = (heard(false), heard(true));
    assert!((0.5..1.6).contains(&(after / alone)), "{alone} {after}");
}

#[test]
fn a_rewind_in_the_street_leaves_nothing_of_the_shot() {
    let mut e = street();
    e.tone_on = false;
    let s = pistol(&e, [-8.0, 1.45, -9.0], [-1.0, 0.0, 0.0]);
    play(&mut e, &[s], [-7.6, 1.6, -9.1], [-1.0, 0.0, 0.0], 0.8);
    e.reset();
    let x = play(&mut e, &[], [-7.6, 1.6, -9.1], [-1.0, 0.0, 0.0], 3.0);
    assert!(x.iter().all(|v| *v < 1e-5), "{:?}", peak(&x, 0.0, 2990.0));
}

#[test]
fn a_shot_is_not_answered_by_one_from_a_turn_of_the_ring_ago() {
    let heard = |first: bool| {
        let mut e = street();
        let turn = (1u32 << 20) as f32 / SR;
        let mut a = pistol(&e, [-5.0, 1.45, 0.1], [1.0, 0.0, 0.0]);
        let mut list = vec![];
        if first {
            list.push(a);
        }
        a[1] = SHOT + turn + 0.02;
        list.push(a);
        let x = play(&mut e, &list, [5.0, 1.6, 0.3], [1.0, 0.0, 0.0], turn + 0.5);
        x[((turn + 0.03) * SR) as usize..].iter().map(|v| v * v).sum::<f32>()
    };
    let (alone, after) = (heard(false), heard(true));
    assert!((after / alone - 1.0).abs() < 0.02, "{alone} {after}");
}

#[test]
fn the_houses_along_the_side_street_answer_too() {
    let mut e = street();
    let s = pistol(&e, [-24.0, 1.45, 4.0], [-1.0, 0.0, 0.16]);
    let x = play(&mut e, &[s], [-23.6, 1.6, 4.0], [-1.0, 0.0, 0.0], 0.3).split_off((SHOT * SR) as usize);
    let (first, direct) = peak(&x, 0.0, 10.0);
    // 5.0 m to the houses in the north, 5.2 m to those in the south.
    let (echo, level) = peak(&x, 22.0, 45.0);
    assert!((echo - first - 29.0).abs() < 3.0 && level > 0.06 * direct, "{} ms, {}", echo - first, level / direct);
}

#[test]
fn a_shot_does_not_make_the_echo_of_a_case_louder() {
    let echo = |shot: bool| {
        let mut e = street();
        (e.raw, e.tone_on) = (false, false);
        let case = ev(&e, 1.0, 2.0, 501.0, "brass", "concrete", [-8.0, 0.0, -8.5], [0.0, 1.0, 0.0], [0.012, 3.0, 0.004, 0.002]);
        let list = if shot { vec![pistol(&e, [-8.0, 1.45, -9.0], [-1.0, 0.0, 0.0]), case] } else { vec![case] };
        let x = play(&mut e, &list, [-7.6, 1.6, -8.8], [-1.0, 0.0, 0.0], 2.4);
        x[(2.06 * SR) as usize..(2.2 * SR) as usize].iter().map(|v| v * v).sum::<f32>()
    };
    let (alone, after) = (echo(false), echo(true));
    assert!(after < 2.0 * alone, "{alone} {after}");
}
