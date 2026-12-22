//! Prints what the engine makes of a room and what the worst case costs.
//! bench [room.json] [events.bin]
//! bench room.json --area area.json    the same crowd five metres further west, in the street
//!
//! With a second path, writes the full-speed event list for bench_wasm.mjs: a time in f64 and
//! 16 f32 for each.

use sound::engine::{Engine, EVENT};
use std::time::Instant;

/// Seconds this thread has spent on a core, so other programs do not count.
fn busy() -> Option<f64> {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    Some(s.split_whitespace().next()?.parse::<f64>().ok()? * 1e-9)
}

fn main() {
    let mut e = Engine::new(1, 48_000.0);
    if let Some(p) = std::env::args().nth(1) {
        let text = std::fs::read_to_string(&p).unwrap_or_else(|x| panic!("{p}: {x}"));
        e.set_room(&text).unwrap_or_else(|x| panic!("{p}: {x}"));
    }
    println!("volume {:.0} m3, surface {:.0} m2, {} solids, {} blockers", e.room.volume, e.room.surface, e.room.solids.len(), e.room.blockers.len());
    for f in [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 20_000.0, 60_000.0] {
        println!("  rt60 at {f:>6} Hz  {:.2} s", e.room.rt60(f));
    }
    for (label, scale) in [("full speed", 1.0), ("1/100 speed", 0.01)] {
        cost(&mut e, label, scale);
    }
    if let Some(p) = std::env::args().nth(3) {
        let text = std::fs::read_to_string(&p).unwrap_or_else(|x| panic!("{p}: {x}"));
        let start = Instant::now();
        e.set_area(0, &text).unwrap_or_else(|x| panic!("{p}: {x}"));
        let open = start.elapsed();
        let start = Instant::now();
        (0..20).for_each(|_| e.reset());
        println!("{p} opened in {:.0} ms, a rewind takes {:.2} ms", open.as_secs_f64() * 1e3, start.elapsed().as_secs_f64() * 50.0);
        for (label, scale) in [("in the street, full speed", 1.0), ("in the street, 1/100 speed", 0.01)] {
            cost(&mut e, label, scale);
        }
        return;
    }
    if let Some(p) = std::env::args().nth(2) {
        let mut out = Vec::new();
        for (t, v) in busy_scene(&e, 0.0, 6.0) {
            out.extend(t.to_le_bytes());
            v.iter().for_each(|x| out.extend(x.to_le_bytes()));
        }
        std::fs::write(&p, out).unwrap_or_else(|x| panic!("{p}: {x}"));
    }
}

fn ev(kind: f32, t: f32, a: f32, b: f32, ma: usize, mb: usize, at: [f32; 3], n: [f32; 3], p: [f32; 4]) -> [f32; EVENT] {
    [kind, t, a, b, ma as f32, mb as f32, at[0], at[1], at[2], n[0], n[1], n[2], p[0], p[1], p[2], p[3]]
}

/// A magazine dump on the carbine while the glass partition comes down, forty cases bounce and
/// roll, two hundred shards land, four people breathe and move, and the camera never stops.
fn busy_scene(e: &Engine, base: f64, sim: f64) -> Vec<(f64, [f32; EVENT])> {
    let id = |n: &str| e.mats.id(n);
    let (brass, concrete, glass, cloth, sole, steel) = (id("brass"), id("concrete"), id("glass_tempered"), id("cloth"), id("sole"), id("steel"));
    let mut list: Vec<(f64, [f32; EVENT])> = Vec::new();
    let mut add = |t: f64, v: [f32; EVENT]| list.push((base + t, v));
    let mut t = sim / 300.0;
    let mut k = 0;
    while t < sim {
        let q = k as f32;
        add(t, ev(4.0, t as f32, 0.0, 0.0, 0, 0, [-4.0, 1.4 + 0.004 * q, 0.1], [1.0, 0.01 * q, 0.0], [1.0, 6.5e7, 1.7e-3, 890.0]));
        for i in 0..8 {
            add(t + 0.006 * i as f64, ev(5.0, t as f32, 9.0, 0.0, steel, steel, [-4.3, 1.4, 0.1], [0.0; 3], [i as f32, 1.5, 4.0, (3 + i) as f32]));
        }
        add(t + 0.011, ev(6.0, t as f32, 0.0, 0.0, concrete, concrete, [5.9, 1.2, 0.3], [-1.0, 0.0, 0.0], [900.0, 880.0, 0.0, 0.0]));
        t += 0.075;
        k += 1;
    }
    for r in 0..(sim / 1.5).ceil() as usize {
        add(1.5 * r as f64 + sim / 600.0, ev(8.0, 0.0, 10.0, 0.0, glass, glass, [-3.0, 1.2, 2.7], [1.0, 0.0, 0.0], [4.8, 0.0, 0.0, 0.0]));
        add(1.5 * r as f64 + sim / 300.0, ev(9.0, 0.0, 10.0, 0.0, glass, glass, [-3.0, 1.2, 2.7], [1.0, 0.0, 0.0], [4.8, 6000.0, 0.0, 0.0]));
    }
    let steps = (sim * 240.0).ceil() as usize;
    for s in 0..steps {
        let t = s as f64 / 240.0;
        for c in 0..40usize {
            let at = [-4.0 + 0.1 * c as f32, 0.01, 0.6 + 0.05 * (c % 7) as f32];
            if (s + c * 7) % 40 == 0 {
                add(t, ev(1.0, t as f32, 100.0 + c as f32, 0.0, brass, concrete, at, [0.0, 1.0, 0.0], [0.02, 2.0, 0.0061, 0.002]));
            } else {
                add(t, ev(3.0, t as f32, 100.0 + c as f32, 0.0, brass, concrete, at, [0.0, 1.0, 0.0], [0.06, 0.6, 0.0048, 1.0 / 240.0]));
            }
        }
        for c in 0..4 {
            let at = [-4.0 + 2.5 * c as f32, 1.5, 0.5 * c as f32];
            add(t, ev(11.0, t as f32, c as f32, 0.0, 0, 0, at, [0.0; 3], [1.8, 0.8, 0.5, 0.5]));
            add(t, ev(12.0, t as f32, c as f32, 0.0, cloth, cloth, at, [0.0; 3], [1.2, 0.2, 0.4, 0.0]));
            add(t, ev(2.0, t as f32, 50.0 + c as f32, 0.0, sole, concrete, [at[0], 0.0, at[2]], [0.0, 1.0, 0.0], [400.0, 0.4, 0.01, 1.0 / 240.0]));
        }
        for c in 0..4 {
            let at = [-3.0 + 0.2 * c as f32, 0.0, 2.0 + 0.3 * c as f32];
            add(t, ev(1.0, t as f32, 1000.0 + (s * 4 + c) as f32, 0.0, glass, concrete, at, [0.0, 1.0, 0.0], [0.006, 5.0, 0.0012, 0.001]));
        }
    }
    list
}

fn cost(e: &mut Engine, label: &str, scale: f32) {
    e.reset();
    e.snap_time_scale(scale);
    let heard = 6.0f64;
    let list = busy_scene(e, e.now, heard * scale as f64);
    let n = list.len();
    let west = if e.outside.is_some() { 5.0 } else { 0.0 };
    for (t, mut v) in list {
        v[6] -= west;
        e.schedule(t, v);
    }
    let frames = (heard * 48_000.0) as usize / 128;
    let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
    let (mut worst, mut sum, mut taps, mut voices) = (0.0f64, 0.0f64, 0, 0);
    let mut recent = std::collections::VecDeque::new();
    let start = busy();
    for i in 0..frames {
        let a = i as f32 * 0.002;
        e.set_listener([-1.0 - west + a.sin(), 1.8, 1.5 + 0.8 * a.cos()], [a.cos(), -0.4, a.sin()], [0.0, 1.0, 0.0]);
        let s = Instant::now();
        e.render(&mut l, &mut r);
        let d = s.elapsed().as_secs_f64();
        sum += d;
        recent.push_back(d);
        if recent.len() > 8 {
            recent.pop_front();
        }
        worst = worst.max(recent.iter().sum::<f64>() / recent.len() as f64);
        taps = taps.max(e.stats.taps);
        voices = voices.max(e.stats.voices);
    }
    let budget = 128.0 / 48_000.0;
    if let (Some(a), Some(b)) = (start, busy()) {
        sum = b - a;
    }
    println!(
        "{label}: {n} events, up to {voices} voices and {taps} reads, average {:.1} % of this core, worst 21 ms {:.1} %",
        100.0 * sum / frames as f64 / budget,
        100.0 * worst / budget
    );
}
