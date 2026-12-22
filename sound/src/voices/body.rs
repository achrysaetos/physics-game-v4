//! Solid things that ring.

use crate::dsp::*;
use std::f32::consts::PI;

pub const MODES: usize = 24;

#[derive(Clone, Copy)]
struct Push {
    t0: f64,
    len: f32,
    j: f32,
    direct: f32,
    accel: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Rubbing {
    pub until: f64,
    pub force: f32,
    pub speed: f32,
    /// Distance between asperity hits, m.
    pub grain: f32,
    /// Share of the load that arrives as separate knocks.
    pub rough: f32,
    /// Rolling radius, or zero when sliding.
    pub radius: f32,
    pub contact: f32,
    pub direct: f32,
    pub loud: f32,
}

#[derive(Clone, Copy)]
pub struct Mode {
    pub f: f32,
    pub sigma: f32,
    /// Pressure at one metre per newton second of push, Pa.
    pub gain: f32,
}

/// A solid object with its own modes. It keeps ringing between contacts and is driven by
/// force over time, so the length of each contact decides which modes wake.
pub struct Body {
    pub key: u64,
    pub e: usize,
    pub pos: [f32; 3],
    pub bank: Bank<MODES>,
    base: [f32; MODES],
    free: [f32; MODES],
    /// Extra decay while something holds the object, 1/s.
    pub hold: f32,
    held: bool,
    pub held_until: f64,
    pushes: Vec<Push>,
    pub rub: Rubbing,
    rub_env: f32,
    rub_lp: f32,
    turn: f32,
    rng: Rng,
    pub level: f32,
    pub born: f64,
}

impl Body {
    pub fn new(key: u64, e: usize, pos: [f32; 3], modes: &[Mode], hold: f32, dt: f64, seed: u64, t: f64) -> Self {
        let mut b = Body {
            key,
            e,
            pos,
            bank: Bank::new(),
            base: [0.0; MODES],
            free: [0.0; MODES],
            hold,
            held: false,
            held_until: 0.0,
            pushes: Vec::with_capacity(8),
            rub: Rubbing::default(),
            rub_env: 0.0,
            rub_lp: 0.0,
            turn: 0.0,
            rng: Rng::new(seed),
            level: 0.0,
            born: t,
        };
        b.bank.tune(dt, true);
        for (i, m) in modes.iter().take(MODES).enumerate() {
            b.bank.set_mode(i, m.f, m.sigma);
            b.base[i] = m.gain;
            b.free[i] = m.sigma;
            b.bank.gain[i] = m.gain;
        }
        b
    }
    pub fn mode_sum(&self) -> f32 {
        self.base.iter().map(|g| g * g).sum::<f32>().sqrt()
    }
    /// Pushes the object. `where_` in 0..1 picks the contact point and so the mode mix.
    #[allow(clippy::too_many_arguments)]
    pub fn strike(&mut self, t0: f64, len: f32, j: f32, direct: f32, accel: f32, where_: f32, tilt: Option<(f32, f32)>) {
        for i in 0..self.bank.used {
            let phase = where_ * (i as f32 * 1.7 + 1.0) * 2.4 + i as f32 * 0.9;
            let mut g = self.base[i] * (0.25 + 0.75 * phase.cos().abs());
            if i & 1 == 1 {
                g = -g;
            }
            if let Some((f, w)) = tilt {
                g *= (-((self.bank.f[i] / f).ln() / w).powi(2) * 0.5).exp();
            }
            self.bank.gain[i] = g;
        }
        if self.pushes.len() < 12 {
            self.pushes.push(Push { t0, len, j, direct, accel });
        }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        self.bank.tune(b.dt, false);
        let hold = b.t < self.held_until;
        if hold != self.held {
            self.held = hold;
            for i in 0..self.bank.used {
                let s = self.free[i] + if hold { self.hold } else { 0.0 };
                self.bank.set_mode(i, self.bank.f[i], s);
            }
        }
        let dt = b.dt as f32;
        let mut x = [0.0f32; MAX_BLOCK];
        let n = b.n;
        for p in &self.pushes {
            let cdf = |t: f64| {
                let u = (t / p.len as f64).clamp(0.0, 1.0);
                u - (2.0 * std::f64::consts::PI * u).sin() / (2.0 * std::f64::consts::PI)
            };
            let first = (((p.t0 - b.t) / b.dt).floor().max(0.0) as usize).min(n);
            let last = ((((p.t0 + p.len as f64 - b.t) / b.dt).ceil().max(0.0) as usize) + 1).min(n);
            let mut c0 = cdf(b.t + b.dt * first as f64 - p.t0);
            let mut before = if first == 0 { (c0 - cdf(b.t - b.dt - p.t0)) as f32 } else { 0.0 };
            for i in first..last {
                let c1 = cdf(b.t + b.dt * (i + 1) as f64 - p.t0);
                let d = (c1 - c0) as f32;
                x[i] += p.j * d;
                out[i] += p.j * (p.direct * d / dt + p.accel * (d - before) / (dt * dt));
                before = d;
                c0 = c1;
            }
        }
        self.pushes.retain(|p| p.t0 + (p.len as f64) + b.dt > b.end());
        let r = self.rub;
        let on = b.t < r.until && r.speed > 1e-3;
        if on || self.rub_env > 1e-4 {
            let target = if on { 1.0 } else { 0.0 };
            let ke = 1.0 - (-dt / 0.004).exp();
            let rate = (r.speed / r.grain).min(9000.0);
            let chance = rate * dt;
            let j = r.rough * r.force / rate.max(1.0) * r.loud;
            let kl = pole(0.6 / r.contact, dt);
            let spin = if r.radius > 0.0 { r.speed / r.radius } else { 0.0 };
            let env0 = self.rub_env;
            self.rub_env = target + (env0 - target) * (1.0 - ke).powi(n as i32);
            let slope = (self.rub_env - env0) / n as f32;
            let mut hits = [0.0f32; MAX_BLOCK];
            let mut at = 0.0f32;
            loop {
                at += self.rng.expo() / chance.max(1e-9);
                if at >= n as f32 {
                    break;
                }
                let u = self.rng.uni();
                let mut a = 0.25 + 2.0 * u * u * u * u;
                if spin > 0.0 {
                    let turn = self.turn + spin * dt * at;
                    a *= 0.55 + 0.45 * turn.cos() + 0.3 * (2.0 * turn + 1.0).cos();
                }
                let sign = if self.rng.next() & 3 == 0 { -1.0 } else { 1.0 };
                hits[at as usize] += sign * j * a * (env0 + slope * at);
            }
            self.turn += spin * dt * n as f32;
            let mut lp = self.rub_lp;
            let direct = r.direct / dt;
            for i in 0..n {
                lp += kl * (hits[i] - lp) + 1e-20;
                x[i] += lp;
                out[i] += lp * direct;
            }
            self.rub_lp = if lp.abs() < 1e-15 { 0.0 } else { lp };
            if self.turn > 2.0 * PI {
                self.turn -= 2.0 * PI * (self.turn / (2.0 * PI)).floor();
            }
        }
        self.bank.drive(&x[..n], out);
        self.level = self.bank.level();
        self.level > 2e-6 || !self.pushes.is_empty() || on || self.rub_env > 1e-3
    }
}
