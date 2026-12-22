//! Ricochets.

use crate::dsp::*;
use std::f32::consts::PI;

/// A tumbling bullet leaving: a hoarse tone that beats with its tumble and falls.
pub struct Whine {
    pub e: usize,
    pub t0: f64,
    pub life: f32,
    pub f: f32,
    pub drop: f32,
    pub p: f32,
    pub tumble: f32,
    pub phase: [f32; 2],
    pub rng: Rng,
    pub svf: Svf,
}

impl Whine {
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let t = (b.t - self.t0) as f32;
        let f = self.f * (1.0 - self.drop * (t / self.life).clamp(0.0, 1.0));
        self.svf.set(f, 5.0, dt);
        let na = band_noise_amp(f.min(b.top()), 5.0, b.rate());
        for (i, o) in out.iter_mut().enumerate() {
            let u = (t + dt * i as f32) / self.life;
            if u <= 0.0 {
                continue;
            }
            let env = (u * 30.0).min(1.0) * (1.0 - u).max(0.0).powi(2);
            self.phase[0] += f * dt;
            self.phase[1] += self.tumble * dt;
            let am = 0.5 + 0.5 * (2.0 * PI * self.phase[1]).cos();
            let tone = (2.0 * PI * self.phase[0]).sin() + 0.4 * (4.0 * PI * self.phase[0]).sin();
            *o += self.p * env * (0.25 + 0.75 * am * am) * (0.35 * tone + self.svf.band(self.rng.white() * na));
        }
        for p in self.phase.iter_mut() {
            *p -= p.floor();
        }
        t < self.life
    }
}
