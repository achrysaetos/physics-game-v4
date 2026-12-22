//! Soft rubbing.

use crate::dsp::*;

/// Continuous soft rubbing: cloth on cloth, sole on floor, a body being dragged.
pub struct Scuff {
    pub key: u64,
    pub e: usize,
    pub until: f64,
    pub rms: f32,
    pub f: f32,
    pub q: f32,
    /// How broken up the rub is, 0 smooth to 1 crackling.
    pub crackle: f32,
    env: f32,
    gate: f32,
    goal: f32,
    svf: Svf,
    low: Svf,
    rng: Rng,
}

impl Scuff {
    pub fn new(key: u64, e: usize, seed: u64) -> Self {
        Scuff {
            key,
            e,
            until: 0.0,
            rms: 0.0,
            f: 2000.0,
            q: 0.6,
            crackle: 0.5,
            env: 0.0,
            gate: 0.5,
            goal: 0.5,
            svf: Svf::default(),
            low: Svf::default(),
            rng: Rng::new(seed),
        }
    }
    pub fn level(&self) -> f32 {
        self.env
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let target = if b.t < self.until { self.rms } else { 0.0 };
        let ke = 1.0 - (-dt / 0.012).exp();
        let kg = 1.0 - (-dt / 0.006).exp();
        let f = self.f.min(b.top());
        self.svf.set(f, self.q, dt);
        self.low.set((f * 0.28).min(b.top()), 0.7, dt);
        let a = band_noise_amp(f, self.q, b.rate());
        for o in out.iter_mut() {
            self.env += ke * (target - self.env);
            if self.rng.uni() < 90.0 * dt {
                let u = self.rng.uni();
                self.goal = 1.0 - self.crackle + self.crackle * 2.6 * u * u;
            }
            self.gate += kg * (self.goal - self.gate);
            let w = self.rng.white();
            *o += self.env * self.gate * (self.svf.band(w * a) + 0.35 * self.low.band(w * a));
        }
        b.t < self.until + 0.1
    }
}
