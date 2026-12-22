//! room_bench [room.json]: what each part of the room costs with every emitter sounding and a listener who walks.
//! Medians over blocks, so that other programs on the machine count little.

use sound::dsp::*;
use sound::engine::Engine;
use sound::field::Field;
use sound::haze::{Bus, Haze};
use sound::space::*;
use std::time::Instant;

fn main() {
    let mut e = Engine::new(1, 48_000.0);
    if let Some(p) = std::env::args().nth(1) {
        e.set_room(&std::fs::read_to_string(&p).expect("room file")).expect("room");
    }
    for scale in [1.0f32, 0.1, 0.01] {
        let dt = scale as f64 / 48_000.0;
        let mut map = TimeMap::new(dt, REACH + 0.1);
        let mut field = Field::new(&e.room);
        let mut haze = Haze::new();
        let mut rng = Rng::new(5);
        let mut em: Vec<Emitter> = (0..13).map(|i| Emitter::new(i < 3)).collect();
        for (i, x) in em.iter_mut().enumerate() {
            let at = [0, 1, 2].map(|k| rng.range(e.room.lo[k] + 0.2, e.room.hi[k] - 0.2));
            x.wake(at, (i < 3).then_some(Bore { dir: [1.0, 0.0, 0.0], gun: i }), &map, 0.0);
        }
        let k = band_poles(48_000.0);
        let mut t = 0.0;
        let mut spent: [Vec<f64>; 5] = Default::default();
        for i in 0..3000 {
            let a = i as f32 * 0.002;
            let me = Listener::new([-1.0 + a.sin(), 1.8, 1.5 + 0.8 * a.cos()], [a.cos(), -0.4, a.sin()], [0.0, 1.0, 0.0]);
            let now = Now { room: &e.room, mats: &e.mats, me, scale, sr: 48_000.0, panes: 0, snap: false };
            let b = Block { t, dt, n: 128 };
            map.begin(t, dt);
            let mut near: Ears = [[[0.0; MAX_BLOCK]; 4]; 2];
            let mut rest = near;
            let mut mix = [Mixer::new(), Mixer::new()];
            let mut buses = std::array::from_fn(|_| Bus::new());
            let mut out = [[0.0f32; MAX_BLOCK]; 2];
            let mut part = [0.0f64; 5];
            let mut lap = Instant::now();
            let mut mark = |k: usize| {
                part[k] += lap.elapsed().as_secs_f64();
                lap = Instant::now();
            };
            field.look(&now, 128);
            mark(0);
            let turn = i % 13;
            for (j, x) in em.iter_mut().enumerate() {
                x.inp.iter_mut().for_each(|v| *v = rng.white());
                mark(4);
                x.write(&b, &map, &k);
                if x.fresh() || (j == turn && x.stale(&now)) {
                    x.look(&now, &field);
                }
                mark(1);
                x.hear(&b, &map, &now, &mut field, &mut near, &mut buses);
                x.outer_ear(&mut near, 128, &now, &k, &mut out);
                mark(2);
            }
            haze.run(&b, &map, &field.bands, false, &mut buses, &mut rest);
            field.run(&b, &map, &k, &mut mix, &mut rest);
            mix.iter_mut().zip(&mut rest).for_each(|(m, o)| m.flush(128, o));
            mark(3);
            t = b.end();
            map.w += 128;
            for (s, p) in spent.iter_mut().zip(part) {
                s.push(p);
            }
        }
        let budget = 128.0 / 48_000.0;
        print!("speed {scale}: % of a core, median (and worst twentieth)");
        for (name, s) in ["listener", "looking", "paths", "field"].iter().zip(&mut spent) {
            s.sort_by(f64::total_cmp);
            print!("  {name} {:.2} ({:.2})", 100.0 * s[s.len() / 2] / budget, 100.0 * s[s.len() * 19 / 20] / budget);
        }
        println!();
    }
}
