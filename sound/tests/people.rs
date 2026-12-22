use sound::engine::{Engine, EVENT};

const SR: f32 = 48_000.0;

/// Four seconds of one steady contact, reported `rate` times a second, as the source gives it.
fn steady(kind: f32, mats: [&str; 2], p: [f32; 4], rate: f32) -> Vec<f32> {
    let mut e = Engine::new(1, SR);
    e.set_room(include_str!("../../spec/room.json")).unwrap();
    e.set_listener([0.0, 1.2, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
    (e.raw, e.dry) = (true, true);
    let m = mats.map(|m| e.mats.id(m) as f32);
    for i in 0..(4.0 * rate) as usize {
        let t = i as f32 / rate;
        let row: [f32; EVENT] = [kind, t, 7.0, 0.0, m[0], m[1], 0.0, 0.02, 0.0, 0.0, 1.0, 0.0, p[0], p[1], p[2], if kind == 2.0 { 1.0 / rate } else { p[3] }];
        e.schedule(t as f64, row);
    }
    let mut out = Vec::new();
    let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
    while out.len() < 4 * SR as usize {
        e.render(&mut l, &mut r);
        out.extend(l);
    }
    out.split_off(SR as usize / 2)
}

/// Mean power, and how deep it pulses at `f`.
fn pulse(x: &[f32], f: f32) -> (f32, f32) {
    let (mut re, mut im, mut all) = (0.0, 0.0, 0.0);
    for (i, w) in x.windows(2).enumerate() {
        let (p, a) = ((w[1] - w[0]).powi(2) as f64, std::f64::consts::TAU * (f * i as f32 / SR) as f64);
        (re, im, all) = (re + p * a.cos(), im + p * a.sin(), all + p);
    }
    ((all / x.len() as f64) as f32, (2.0 * f64::hypot(re, im) / all) as f32)
}

#[test]
fn a_rub_does_not_know_how_often_it_is_reported() {
    for (kind, mats, p) in [(12.0, ["concrete", "concrete"], [0.4, 0.1, 0.0, 0.0]), (2.0, ["cloth", "plaster"], [200.0, 1.0, 0.0, 0.0])] {
        let mut level = Vec::new();
        for rate in [60.0, 100.0, 240.0] {
            let (power, depth) = pulse(&steady(kind, mats, p, rate), rate);
            assert!(depth < 0.05, "event {kind} at {rate} a second pulses {depth}");
            level.push(10.0 * power.log10());
        }
        let far = level.iter().fold(f32::MIN, |a, b| a.max(*b)) - level.iter().fold(f32::MAX, |a, b| a.min(*b));
        assert!(far < 1.5, "event {kind}: {level:?}");
    }
}
