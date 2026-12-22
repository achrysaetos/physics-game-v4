//! Ricochets.

use crate::dsp::*;
use std::f32::consts::PI;

/// A bullet that leaves tumbling. Its drag swings twice a turn, unevenly since it is bent, and a
/// swinging force on air is a buzz with overtones. It sinks as air brakes the tumble.
pub struct Whine {
    pub e: usize,
    /// Whose flight this is, so that its next hit can end it.
    pub id: i32,
    pub t0: f64,
    pub end: f64,
    /// Takes this long to begin and to end, s.
    pub fade: f32,
    /// Turns per second at first, the share it settles to, and how fast, s.
    pub turn: f32,
    pub last: f32,
    pub tau: f32,
    pub p: f32,
    /// Speed along the line of sight at first and later, over that of sound, and seconds between.
    pub away: [f32; 2],
    pub swing: f32,
    /// Seconds to double its distance.
    pub far: f32,
    pub parts: [f32; 7],
    pub phase: f64,
    pub rng: Rng,
    pub svf: Svf,
}

impl Whine {
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let t = ((b.t - self.t0) as f32).max(0.0);
        let went = t / (t + self.swing);
        let away = self.away[0] + (self.away[1] - self.away[0]) * went;
        let slow = self.last + (1.0 - self.last) * (-t / self.tau).exp();
        let f = self.turn * slow / (1.0 + away).max(0.3);
        // The push goes with the square of the speed and radiates in step with the pitch.
        let level = self.p * slow * slow / (1.0 + t / self.far);
        let hiss = (3.1 * f).min(b.top());
        self.svf.set(hiss, 1.2, dt);
        let na = band_noise_amp(hiss, 1.2, b.rate());
        for (i, o) in out.iter_mut().enumerate() {
            let now = b.t + b.dt * i as f64;
            if now < self.t0 || now > self.end {
                continue;
            }
            self.phase += (f * dt) as f64;
            let x = 2.0 * PI * self.phase.fract() as f32;
            let mut y = 0.0;
            for (k, a) in self.parts.iter().enumerate() {
                let n = (k + 1) as f32;
                if n * f < 0.45 / dt {
                    y += a * (n * x + 1.3 * n * n).sin();
                }
            }
            let gust = 0.6 + 0.4 * (2.0 * x).sin();
            let edge = ((now - self.t0).min(self.end - now) as f32 / self.fade).min(1.0);
            *o += level * edge * (y + 0.16 * gust * self.svf.band(self.rng.white() * na));
        }
        b.end() < self.end
    }
}
