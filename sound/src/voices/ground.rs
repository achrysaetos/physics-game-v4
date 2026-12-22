//! The ground giving way under a blow.

use crate::contact::Pulse;
use crate::dsp::*;

/// A heavy surface pushed in by a pulse: the air in front of it is pushed the same way.
pub struct Ground {
    pub e: usize,
    pub t0: f64,
    pub pulse: Pulse,
    /// Groundure at one metre per newton.
    pub direct: f32,
}

impl Ground {
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let sub = ((b.dt / self.pulse.step as f64).ceil() as usize).clamp(1, 24);
        for (i, o) in out.iter_mut().enumerate() {
            let t = b.t + b.dt * i as f64 - self.t0;
            if t + b.dt > 0.0 {
                let sum: f32 = (0..sub).map(|s| self.pulse.at((t + b.dt * (s as f64 + 0.5) / sub as f64) as f32)).sum();
                *o += self.direct * sum / sub as f32;
            }
        }
        b.end() < self.t0 + self.pulse.length() as f64
    }
}
