//! Bursts of filtered noise.

use crate::dsp::*;

/// Filtered turbulence with an attack and an exponential decay. `rms` is the level at the peak.
pub struct Burst {
    pub e: usize,
    pub t0: f64,
    pub rise: f32,
    pub fall: f32,
    pub f: f32,
    pub q: f32,
    pub low: bool,
    pub rms: f32,
    pub rng: Rng,
    svf: Svf,
}

impl Burst {
    #[allow(clippy::too_many_arguments)]
    pub fn new(e: usize, t0: f64, rise: f32, fall: f32, f: f32, q: f32, rms: f32, rng: Rng) -> Self {
        Burst { e, t0, rise, fall, f, q, low: false, rms, rng, svf: Svf::default() }
    }
    pub fn low(mut self) -> Self {
        self.low = true;
        self
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let f = self.f.min(b.top());
        self.svf.set(f, self.q, dt);
        let a = self.rms * band_noise_amp(f, self.q, b.rate()) * if self.f > f { f / self.f } else { 1.0 };
        let env = |t: f32| if t <= 0.0 { 0.0 } else { (1.0 - (-t / self.rise).exp()) * (-t / self.fall).exp() };
        let t = (b.t - self.t0) as f32;
        let e0 = env(t);
        let e1 = env(t + dt * b.n as f32);
        let start = ((self.t0 - b.t) / b.dt).max(0.0) as usize;
        for (i, o) in out.iter_mut().enumerate().skip(start) {
            let g = if start > 0 || t < 6.0 * self.rise {
                env(t + dt * i as f32)
            } else {
                e0 + (e1 - e0) * i as f32 / b.n as f32
            };
            let x = self.rng.white() * a * g;
            *o += if self.low { self.svf.low(x) } else { self.svf.band(x) };
        }
        t < self.rise * 6.0 + self.fall * 9.0
    }
}
