//! What a quiet town street sounds like when nothing happens in it: a main road somewhere, a little wind, a bird far off.
//! Runs in simulated time like everything else, so it sinks and slows with it.

use crate::dsp::*;
use crate::room::*;
use crate::space::Listener;
use std::f32::consts::PI;

/// Level of the whole bed on the output's own scale, where the shop's tone is about 0.9e-3.
const LEVEL: f32 = 2.3e-3;

/// One whistled or cooed note: start, length s, pitch at its start, middle and end Hz, level.
#[derive(Clone, Copy)]
struct Note(f32, f32, [f32; 3], f32);

struct Bird {
    /// Which way it sits from the street, and how far off, m.
    dir: V3,
    far: f32,
    /// Shortest and longest wait between calls, s.
    rest: (f32, f32),
    level: f32,
    next: f32,
    at: f32,
    notes: Vec<Note>,
    phase: f32,
    lp: f32,
}

pub struct Bed {
    rng: Rng,
    /// North and south along the street: rumble, body, hiss of the road.
    road: [[Svf; 3]; 2],
    wind: [Svf; 4],
    gust: [f32; 2],
    /// One car on the main road: where it is on its way 0..1, how long it takes, how loud, and which way it goes.
    car: (f32, f32, f32, f32),
    sway: f32,
    birds: [Bird; 3],
}

impl Bed {
    pub fn new(seed: u64) -> Bed {
        let mut rng = Rng::new(seed ^ 0xbed);
        let bird = |dir: V3, far: f32, rest: (f32, f32), level: f32, next: f32| Bird { dir: unit(dir, [0.0, 1.0, 0.0]), far, rest, level, next, at: 0.0, notes: Vec::with_capacity(16), phase: 0.0, lp: 0.0 };
        let (a, b, c) = (rng.range(2.0, 5.0), rng.range(6.0, 14.0), rng.range(3.0, 9.0));
        Bed {
            road: Default::default(),
            wind: Default::default(),
            gust: [0.0; 2],
            car: (0.0, rng.range(5.0, 9.0), 0.4, 1.0),
            sway: 0.0,
            // A blackbird on a chimney down the side street, a wood pigeon behind the terrace, sparrows on a gutter.
            birds: [bird([-1.0, 0.35, 0.5], 55.0, (6.0, 15.0), 2.1, a), bird([0.6, 0.4, -1.0], 75.0, (16.0, 38.0), 2.0, b), bird([-0.3, 0.4, 1.0], 38.0, (7.0, 21.0), 1.0, c)],
            rng,
        }
    }

    /// A shot: they break off, and it is a while before one of them dares again.
    pub fn hush(&mut self) {
        for bird in &mut self.birds {
            bird.notes.retain(|n| n.0 < bird.at);
            if bird.next < bird.at + 20.0 {
                bird.next = bird.at + self.rng.range(20.0, 60.0);
            }
        }
    }

    /// Fills `out` with the bed at both ears, and `air` with the birds alone, for the street to answer.
    pub fn run(&mut self, b: &Block, me: &Listener, out: &mut [[f32; MAX_BLOCK]; 2], air: &mut [f32; MAX_BLOCK]) {
        let (dt, span) = (b.dt as f32, b.dt as f32 * b.n as f32);
        let pan = |d: V3, wide: f32| {
            let s = dot(d, me.right);
            [(1.0 - wide * s).max(0.0).sqrt(), (1.0 + wide * s).max(0.0).sqrt()]
        };
        let r = &mut self.rng;
        self.car.0 += span / self.car.1;
        if self.car.0 > 1.0 {
            self.car = (0.0, r.range(6.0, 17.0), r.range(0.1, 1.0), if r.uni() < 0.5 { -1.0 } else { 1.0 });
        }
        let u = (self.car.0 - 0.5) * self.car.1 / 1.9;
        let (car, side) = (self.car.2 * (-u * u).exp(), (self.car.3 * u * 0.5).clamp(-1.0, 1.0));
        self.sway += (r.bi() - self.sway) * (0.3 * span).min(1.0);
        for g in &mut self.gust {
            *g += (r.uni().powi(3) * 2.4 - *g) * (0.45 * span).min(1.0);
        }
        let rate = b.rate();
        let top = b.top();
        // Tyres and engines a few hundred metres off: most of it under 1 kHz, the hiss gone in the air.
        let bands = [(85.0f32, 0.55f32, 0.62f32), (340.0, 0.45, 0.50), ((900.0f32 + 500.0 * car).min(top), 0.45, 0.24)];
        let mut amp = [[0.0f32; 3]; 2];
        for (e, (road, a)) in self.road.iter_mut().zip(&mut amp).enumerate() {
            let near = 1.0 + 1.7 * car * (1.0 + if e == 0 { -side } else { side }) * 0.5;
            for (k, &(f, q, g)) in bands.iter().enumerate() {
                road[k].set(f, q, dt);
                a[k] = LEVEL * g * (1.0 + 0.35 * self.sway) * if k == 0 { near.sqrt() } else { near } * band_noise_amp(f, q, rate);
            }
        }
        let (wl, wh) = ((160.0f32, 0.4f32), (2300.0f32.min(top), 0.5f32));
        self.wind[..2].iter_mut().for_each(|w| w.set(wl.0, wl.1, dt));
        self.wind[2..].iter_mut().for_each(|w| w.set(wh.0, wh.1, dt));
        let breeze = [0, 1].map(|e| LEVEL * (0.25 + 0.55 * self.gust[e]) * band_noise_amp(wl.0, wl.1, rate));
        let leaves = [0, 1].map(|e| LEVEL * 0.055 * (0.3 + self.gust[e]) * band_noise_amp(wh.0, wh.1, rate));
        let (north, south) = (pan([0.0, 0.0, -1.0], 0.55), pan([0.0, 0.0, 1.0], 0.55));
        for i in 0..b.n {
            let mut way = [0.0f32; 2];
            for e in 0..2 {
                let x = self.rng.white();
                way[e] = self.road[e][0].band(x * amp[e][0]) + self.road[e][1].band(x * amp[e][1]) + self.road[e][2].band(x * amp[e][2]);
            }
            for e in 0..2 {
                let w = self.rng.white();
                out[e][i] = 0.71 * (way[0] * north[e] + way[1] * south[e]) + self.wind[e].low(w * breeze[e]) + self.wind[2 + e].band(w * leaves[e]);
            }
        }
        for (k, bird) in self.birds.iter_mut().enumerate() {
            bird.at += span;
            if bird.at > bird.next {
                bird.at = 0.0;
                bird.next = self.rng.range(bird.rest.0, bird.rest.1);
                bird.notes = call(k, &mut self.rng);
                bird.next += bird.notes.last().map_or(0.0, |n| n.0 + n.1);
            }
            if bird.notes.last().is_none_or(|n| bird.at > n.0 + n.1 + span) {
                continue;
            }
            let g = pan(bird.dir, 0.7);
            let pole = pole((120_000.0 / bird.far).min(top), dt);
            for i in 0..b.n {
                let t = bird.at - span + i as f32 * dt;
                let Some(n) = bird.notes.iter().find(|n| t >= n.0 && t < n.0 + n.1) else { continue };
                let u = (t - n.0) / n.1;
                let [f0, f1, f2] = n.2;
                let f = if u < 0.5 { f0 + (f1 - f0) * 2.0 * u } else { f1 + (f2 - f1) * (2.0 * u - 1.0) };
                bird.phase = (bird.phase + f * dt).fract();
                let w = 2.0 * PI * bird.phase;
                // A pigeon breathes through its note; the others whistle with a trace of the octave.
                let x = if k == 1 { w.sin() * (1.0 + 0.10 * self.rng.bi()) } else { w.sin() + 0.09 * (2.0 * w).sin() };
                let env = (PI * u).sin().powf(if k == 2 { 0.8 } else { 0.5 });
                bird.lp += pole * (x * env * n.3 - bird.lp);
                let y = LEVEL * bird.level * bird.lp;
                out[0][i] += y * g[0];
                out[1][i] += y * g[1];
                air[i] += y;
            }
        }
    }
}

fn call(kind: usize, r: &mut Rng) -> Vec<Note> {
    let mut t = 0.0;
    let mut out: Vec<Note> = Vec::new();
    let mut add = |out: &mut Vec<Note>, len: f32, f: [f32; 3], level: f32, gap: f32| {
        out.push(Note(t, len, f, level));
        t += len + gap;
    };
    match kind {
        // Blackbird: a few mellow slurred whistles, then a scratch of high notes at half voice.
        0 => {
            for _ in 0..3 + (r.next() % 3) as usize {
                let f = r.range(1650.0, 2500.0);
                let len = r.range(0.11, 0.30);
                add(&mut out, len, [f * r.range(0.88, 1.08), f, f * r.range(0.84, 1.12)], r.range(0.6, 1.0), r.range(0.02, 0.12));
            }
            for _ in 0..2 + (r.next() % 5) as usize {
                let f = r.range(3300.0, 5200.0);
                add(&mut out, r.range(0.03, 0.07), [f * 0.9, f * 1.1, f * 0.95], 0.22, r.range(0.01, 0.04));
            }
        }
        // Wood pigeon: coo COO coo, coo-coo, three or four times over.
        1 => {
            let f = r.range(440.0, 500.0);
            for _ in 0..2 + (r.next() % 3) as usize {
                for (len, p, g, gap) in [(0.26, 0.96, 0.6, 0.09), (0.62, 1.04, 1.0, 0.13), (0.52, 1.0, 0.85, 0.24), (0.20, 1.02, 0.7, 0.06), (0.36, 0.97, 0.75, 0.30)] {
                    add(&mut out, len * r.range(0.95, 1.05), [f * p * 0.97, f * p, f * p * 0.96], g, gap);
                }
            }
        }
        // Sparrows: chips.
        _ => {
            for _ in 0..2 + (r.next() % 6) as usize {
                let f = r.range(3600.0, 4700.0);
                add(&mut out, r.range(0.05, 0.09), [f * 0.78, f * 1.12, f * 0.80], r.range(0.4, 1.0), r.range(0.10, 0.42));
            }
        }
    }
    out
}
