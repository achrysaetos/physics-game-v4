//! Single pressure waves.

use crate::dsp::*;

#[derive(Clone, Copy)]
pub enum Wave {
    /// Blast wave: positive phase `t`, decay `b`, then suction.
    Blast { t: f32, b: f32 },
    /// Ballistic crack of total length `t`.
    Crack { t: f32 },
    /// Smooth push of length `t`.
    Push { t: f32 },
    /// One push and one pull of total length `t`, as from a cloud of gas that burns and shrinks.
    Swell { t: f32 },
}

pub struct Shock {
    pub e: usize,
    pub t0: f64,
    pub p: f32,
    pub wave: Wave,
}

impl Shock {
    /// Integral of the wave from its start to `t`, so sampling never aliases the front edge.
    fn area(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        match self.wave {
            Wave::Blast { t: d, b } => {
                let (d, b) = (d as f64, b as f64);
                let u = t / d;
                let k = 1.0 / (b * b) - 1.0 / b;
                d * ((-b * u).exp() * (u / b + k) - k)
            }
            Wave::Crack { t: d } => {
                let u = (t / d as f64).min(1.0);
                d as f64 * (u - u * u)
            }
            Wave::Push { t: d } => {
                let u = (t / d as f64).min(1.0);
                d as f64 * (0.5 * u - (2.0 * std::f64::consts::PI * u).sin() / (4.0 * std::f64::consts::PI))
            }
            Wave::Swell { t: d } => {
                let u = (t / d as f64).min(1.0);
                d as f64 * (1.0 - (2.0 * std::f64::consts::PI * u).cos()) / (2.0 * std::f64::consts::PI)
            }
        }
    }
    fn length(&self) -> f64 {
        match self.wave {
            Wave::Blast { t, b } => t as f64 * (1.0 + 14.0 / b as f64),
            Wave::Crack { t } | Wave::Push { t } | Wave::Swell { t } => t as f64,
        }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let mut last = self.area(b.t - self.t0);
        for (i, o) in out.iter_mut().enumerate() {
            let a = self.area(b.t + b.dt * (i + 1) as f64 - self.t0);
            *o += self.p * ((a - last) / b.dt) as f32;
            last = a;
        }
        b.end() < self.t0 + self.length() + b.dt
    }
}
