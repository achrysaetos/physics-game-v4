//! Built-in things that answer a blow all over: sheets, boards, planks, panes, posts.

use crate::dsp::*;
use std::f32::consts::PI;

pub const LEAVES: usize = 96;

/// One way a flat or long thing can bend.
#[derive(Clone, Copy)]
pub struct Leaf {
    pub f: f32,
    pub sigma: f32,
    /// Pressure at one metre per newton second of push where it moves most, Pa.
    pub gain: f32,
    /// Half waves along and across, and whether that edge is held (0) or free (quarter turn).
    pub u: f32,
    pub v: f32,
    pub hold: [bool; 2],
}

struct Blow {
    t0: f64,
    len: f32,
    j: f32,
    g: [f32; LEAVES],
}

/// Remembers every blow by where it landed, so each place on a door has its own clang.
pub struct Panel {
    pub key: u64,
    pub e: usize,
    bank: Bank<LEAVES>,
    leaves: Vec<Leaf>,
    blows: Vec<Blow>,
    choke: f32,
}

impl Panel {
    pub fn new(key: u64, e: usize, mut leaves: Vec<Leaf>, dt: f64) -> Self {
        leaves.truncate(LEAVES);
        leaves.sort_unstable_by(|a, b| a.f.total_cmp(&b.f));
        let mut bank = Bank::new();
        bank.tune(dt, true);
        for (i, m) in leaves.iter().enumerate() {
            bank.set_mode(i, m.f, m.sigma);
        }
        Panel { key, e, bank, leaves, blows: Vec::with_capacity(4), choke: 0.0 }
    }
    fn weights(&self, place: [f32; 2]) -> [f32; LEAVES] {
        let mut g = [0.0; LEAVES];
        for (g, l) in g.iter_mut().zip(&self.leaves) {
            let one = |n: f32, x: f32, held: bool| if held { (n * PI * x).sin() } else { (n * PI * x).cos() };
            *g = l.gain * one(l.u, place[0], l.hold[0]) * one(l.v, place[1], l.hold[1]);
        }
        g
    }
    /// Loudest it gets from a push of `j` newton seconds lasting `len`, roughly.
    pub fn answer(&self, place: [f32; 2], j: f32, len: f32) -> f32 {
        let g = self.weights(place);
        let heard = |f: f32| 1.0 / (1.0 + (f * len).powi(2)) / (1.0 + (f / 20_000.0).powi(4));
        1.4 * j * g.iter().zip(&self.leaves).map(|(g, l)| (g * heard(l.f)).powi(2)).sum::<f32>().sqrt()
    }
    /// A push of `j` newton seconds, already scaled for loudness.
    pub fn strike(&mut self, t0: f64, len: f32, j: f32, place: [f32; 2]) {
        if self.blows.len() < 16 {
            let g = self.weights(place);
            self.blows.push(Blow { t0, len, j, g });
        }
    }
    /// It has cracked through and can no longer ring: `more` is added to every decay, 1/s.
    pub fn choke(&mut self, more: f32) {
        if more > self.choke {
            for i in 0..self.leaves.len() {
                self.bank.set_mode(i, self.leaves[i].f, self.leaves[i].sigma + more);
            }
            self.choke = more;
        }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        self.bank.tune(b.dt, false);
        let mut at = 0;
        for i in 0..self.blows.len() {
            let p = &self.blows[i];
            if p.t0 >= b.end() {
                continue;
            }
            let push = |t: f64| {
                let u = (t / p.len as f64).clamp(0.0, 1.0);
                u - (2.0 * std::f64::consts::PI * u).sin() / (2.0 * std::f64::consts::PI)
            };
            let first = (((p.t0 - b.t) / b.dt).floor().max(0.0) as usize).min(b.n);
            let last = ((((p.t0 + p.len as f64 - b.t) / b.dt).ceil().max(0.0) as usize) + 1).min(b.n);
            // Blows overlap for a frame or two at most, so each is let in at its own frame.
            for k in first.max(at)..last {
                self.bank.free(&mut out[at..k]);
                at = k;
                let j = p.j * (push(b.t + b.dt * (k + 1) as f64 - p.t0) - push(b.t + b.dt * k as f64 - p.t0)) as f32;
                self.bank.kick(j, &p.g);
            }
        }
        self.bank.free(&mut out[at..b.n]);
        self.blows.retain(|p| p.t0 + (p.len as f64) + b.dt > b.end());
        self.bank.level() > 1e-6 || !self.blows.is_empty()
    }
}
