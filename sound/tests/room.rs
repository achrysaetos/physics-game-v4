//! What a listener gets back from a room.

use sound::engine::Engine;
use sound::space::{Bore, Track};
use sound::voices::{Shock, Wave};

const SR: f32 = 48_000.0;
const SHOP: &str = include_str!("../../spec/room.json");

fn at_rest(room: &str, ear: [f32; 3], speed: f32) -> Engine {
    let mut e = Engine::new(1, SR);
    e.set_room(room).unwrap();
    (e.raw, e.tone_on, e.me.mic) = (true, false, true);
    e.set_listener(ear, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    e.me.mic = true;
    e.snap_time_scale(speed);
    e.render(&mut [0.0; 5120], &mut [0.0; 5120]);
    e
}
fn hear(e: &mut Engine, seconds: f32) -> Vec<f32> {
    let mut x = vec![0.0; (seconds * SR) as usize];
    let mut y = x.clone();
    e.render(&mut x, &mut y);
    x
}
/// Keeps an octave around `f`.
fn octave(x: &[f32], f: f32) -> Vec<f32> {
    let w = 2.0 * std::f32::consts::PI * f / SR;
    let al = w.sin() * (2f32.ln() / 2.0 * w / w.sin()).sinh();
    let mut out = x.to_vec();
    for _ in 0..2 {
        let mut z = [0.0f32; 2];
        for v in &mut out {
            let y = (al * *v + z[0]) / (1.0 + al);
            z = [2.0 * w.cos() * y + z[1], -al * *v - (1.0 - al) * y];
            *v = y;
        }
    }
    out
}
fn power(x: &[f32]) -> f32 {
    x.iter().map(|v| v * v).sum()
}

#[test]
fn a_room_returns_what_its_size_and_walls_say() {
    let rooms = [
        (SHOP, [-3.0, 1.5, -1.0], [0.8, 1.7, 0.6]),
        (include_str!("rooms/washroom.json"), [-0.5, 1.3, -0.8], [0.5, 1.6, 0.7]),
        (include_str!("rooms/office.json"), [-1.5, 1.2, -0.5], [1.4, 1.6, 0.8]),
        (include_str!("rooms/hall.json"), [-6.0, 1.5, -2.0], [5.0, 1.6, 2.5]),
    ];
    for (room, src, ear) in rooms {
        let mut e = at_rest(room, ear, 1.0);
        let i = e.emitter(src, None);
        e.emitters[i].inp[0] = 1.0;
        let t = e.room.rt60(1000.0);
        let x = octave(&hear(&mut e, 0.5 + 1.2 * t), 1000.0);
        let mut one = vec![0.0; 9600];
        one[0] = 1.0;
        let unit = power(&octave(&one, 1000.0));
        let direct = 1.0 / (0..3).map(|k| (src[k] - ear[k] as f32).powi(2)).sum::<f32>();
        let want = direct + 312.0 * t / e.room.volume;
        let off = 10.0 * (power(&x) / unit / want).log10();
        assert!(off.abs() < 3.0, "{off} dB off in a room of {} m3", e.room.volume);
        // From a fifth of the decay on it falls 60 dB in the time the room says.
        let (a, b) = ((0.2 * t * SR) as usize, (0.7 * t * SR) as usize);
        let fall = 10.0 * (power(&x[a..]) / power(&x[b..])).log10();
        assert!((fall / 30.0 - 1.0).abs() < 0.25, "{fall} dB in half the decay time of {t} s");
    }
}

#[test]
fn open_air_gives_nothing_back_but_the_ground() {
    let mut e = at_rest(include_str!("rooms/field.json"), [5.0, 1.7, 0.0], 1.0);
    let i = e.emitter([0.0, 1.5, 0.0], None);
    e.emitters[i].inp[0] = 1.0;
    let x = hear(&mut e, 0.5);
    assert!(power(&x[1200..]) < 1e-7 * power(&x));
}

/// Loudest that a walking and turning listener hears of a tone away from its pitch, against the tone.
fn smear(updates: usize) -> f32 {
    let mut e = Engine::new(1, SR);
    e.set_room(SHOP).unwrap();
    (e.raw, e.tone_on) = (true, false);
    let mut env = Vec::new();
    let (mut re, mut im) = (0.0f64, 0.0f64);
    let mut n = 0u64;
    for b in 0..1500 {
        if b % (375 / updates) == 0 {
            let t = b as f32 * 128.0 / SR;
            let a = 0.4 + 1.5 * t;
            e.set_listener([-4.0 + 1.4 * t, 1.65, 1.2], [a.cos(), 0.0, a.sin()], [0.0, 1.0, 0.0]);
        }
        let i = e.emitter([2.0, 1.3, -1.5], None);
        for k in 0..128 {
            let w = 2.0 * std::f64::consts::PI * 1000.0 * (n + k) as f64 / SR as f64;
            e.emitters[i].inp[k as usize] = w.sin() as f32;
        }
        let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
        e.render(&mut l, &mut r);
        for v in l {
            let w = 2.0 * std::f64::consts::PI * 1000.0 * n as f64 / SR as f64;
            re += v as f64 * w.cos();
            im += v as f64 * w.sin();
            n += 1;
            // One turn of the tone at a time.
            if n % 48 == 0 {
                env.push([re as f32, im as f32]);
                (re, im) = (0.0, 0.0);
            }
        }
    }
    let env = &env[1000..];
    let size = (power(env.as_flattened()) / env.len() as f32).sqrt();
    // The third difference leaves what changes within a few milliseconds.
    let jolt = |w: &[[f32; 2]]| (0..2).map(|k| (w[3][k] - 3.0 * w[2][k] + 3.0 * w[1][k] - w[0][k]).powi(2)).sum::<f32>().sqrt();
    20.0 * (env.windows(4).map(jolt).fold(0.0, f32::max) / size).log10()
}

#[test]
fn a_walk_leaves_a_tone_clean() {
    for updates in [30, 60] {
        let s = smear(updates);
        assert!(s < -30.0, "{s} dB at {updates} updates a second");
    }
}

#[test]
fn a_rifle_bullet_cracks_ahead_of_the_gun_and_not_behind_it() {
    let crack = |ear: [f32; 3]| {
        let mut e = at_rest(SHOP, ear, 1.0);
        let (from, dir) = ([-3.0, 1.45, 0.3], [1.0, 0.0, 0.0]);
        let len = e.room.flight(from, dir);
        let i = e.track(Track { from, dir, v: 930.0, len, wave: 1e-4 });
        let t0 = 5120.0 / SR as f64;
        e.add_shock(Shock { e: i, t0, p: 1000.0, wave: Wave::Crack { t: 1e-4 } });
        hear(&mut e, 1.0)
    };
    let top = |x: &[f32]| x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    // Two metres off the line: 1000 Pa less three quarters of the distance in dB, after the bullet has flown 3.2 m.
    let x = crack([1.0, 1.65, 2.3]);
    let first = x.iter().position(|v| v.abs() > 0.3 * top(&x)).unwrap() as f32 / SR;
    assert!((first - 0.0097).abs() < 4e-4, "{first} s");
    assert!((350.0..650.0).contains(&top(&x[..600])), "{} Pa", top(&x[..600]));
    let y = crack([-5.0, 1.65, 0.6]);
    assert!(top(&y[..600]) < 0.02 * top(&x));
    // The room answers both alike.
    let tail = |x: &[f32]| power(&x[(0.1 * SR) as usize..]);
    assert!((tail(&x) / tail(&y)).log10().abs() < 0.2);
}

/// What the shop gives back of one sample, from the first sound on.
fn answer(src: [f32; 3], ear: [f32; 3], bore: Option<Bore>) -> Vec<f32> {
    let mut e = at_rest(SHOP, ear, 1.0);
    let i = e.emitter(src, bore);
    e.emitters[i].inp[0] = 1.0;
    let x = hear(&mut e, 0.9);
    let top = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    x[x.iter().position(|v| v.abs() > 0.1 * top).unwrap()..].to_vec()
}

#[test]
fn a_shot_does_not_ring_at_any_fixed_delay() {
    for ear in [[-1.9, 1.65, 1.8], [2.0, 1.6, 1.0]] {
        let x = answer([-1.0, 1.5, 0.4], ear, Some(Bore { dir: [1.0, 0.0, 0.1], gun: 0 }));
        // The tail held level and with its bass taken off is noise, which is like itself at no delay.
        let y: Vec<f32> = (1440..36_000).map(|i| (x[i] - x[i - 1]) * (8.0 * i as f32 / SR).exp()).collect();
        let alike = |lag: usize| y.iter().zip(&y[lag..]).map(|(a, b)| a * b).sum::<f32>() / power(&y);
        let (lag, r) = (400..2400).map(|k| (k, alike(k).abs())).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert!(r < 0.06, "{r} alike after {lag} samples");
    }
}

#[test]
fn an_echo_starts_at_full_strength_and_falls_from_there() {
    let mut early = Vec::new();
    for (src, ear) in [([-1.0, 1.5, 0.4], [-1.9, 1.65, 1.8]), ([2.0, 1.5, -1.0], [-0.5, 1.65, 0.0]), ([-3.0, 1.5, -1.0], [2.0, 1.6, 1.0]), ([4.0, 1.2, 2.0], [1.5, 1.65, 1.5])] {
        let x = octave(&answer(src, ear, None), 2000.0);
        let level = |a: f32, b: f32| 10.0 * (power(&x[(a * SR) as usize..(b * SR) as usize]) / (b - a)).log10();
        // Against the fade from 60 to 300 ms, carried back.
        let slope = (level(0.18, 0.3) - level(0.06, 0.18)) / 0.12;
        early.push(level(0.003, 0.02) - level(0.06, 0.18) + slope * 0.1085);
    }
    early.sort_by(f32::total_cmp);
    assert!(0.5 * (early[1] + early[2]) > -2.0, "{early:?} dB against the later fade");
}
