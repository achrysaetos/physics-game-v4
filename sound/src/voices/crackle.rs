//! The roughness of a blast: small shocks thrown off by the jet of gas.

use crate::dsp::*;

/// Length of one small shock, s, and of the finest turbulence.
const SHOCK: f32 = 20e-6;
const FINE: f32 = 2e-6;
/// Small shocks per second while the jet blows.
const RATE: f32 = 42e3;

/// A train of small shocks, more pushes than pulls, that swells and dies away. `rms` is the
/// level at its strongest. At full speed it is a rough hiss; slowed down each shock is heard.
pub struct Crackle {
    pub e: usize,
    pub t0: f64,
    rise: f32,
    fall: f32,
    amp: f32,
    slow: f32,
    fast: f32,
    rng: Rng,
}

impl Crackle {
    pub fn new(e: usize, t0: f64, rise: f32, fall: f32, rms: f32, rng: Rng) -> Self {
        let top = rise * (1.0 + fall / rise).ln();
        let most = (1.0 - (-top / rise).exp()) * (-top / fall).exp();
        Crackle { e, t0, rise, fall, amp: rms / most, slow: 0.0, fast: 0.0, rng }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let env = |t: f32| if t <= 0.0 { 0.0 } else { (1.0 - (-t / self.rise).exp()) * (-t / self.fall).exp() };
        let t = (b.t - self.t0) as f32;
        let (ks, kf) = (1.0 - (-dt / SHOCK).exp(), 1.0 - (-dt / FINE).exp());
        // Campbell: a train of pulses a exp(-t/s) at rate r has variance r a^2 s / 2. Strengths
        // are exponential with mean one (mean square two) and three in four push.
        let a = self.amp / (RATE * SHOCK).sqrt();
        let push = a * SHOCK / dt;
        let mean = 0.5 * a * SHOCK * RATE;
        let fine = 0.35 * self.amp * (2.0 * FINE.max(dt) / dt).sqrt() * (SHOCK / (SHOCK + FINE)).sqrt();
        let share = RATE * dt;
        let mut next = self.rng.expo() / share;
        for (i, o) in out.iter_mut().enumerate() {
            let g = env(t + dt * (i as f32 + 0.5));
            let mut x = 0.0;
            while next < (i + 1) as f32 {
                let s = self.rng.expo();
                x += if self.rng.next() & 3 == 0 { -s } else { s };
                next += self.rng.expo() / share;
            }
            self.slow += ks * (x * push * g - self.slow);
            self.fast += kf * (self.rng.white() * fine * g - self.fast);
            *o += self.slow - mean * g + self.fast * 0.5;
        }
        t < 6.0 * self.rise + 9.0 * self.fall
    }
}
