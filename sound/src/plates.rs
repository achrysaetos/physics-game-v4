//! How the built-in parts of a room bend and radiate: the modes of sheets, boards, planks, panes
//! and tubes from their size, stiffness and what holds them.

use crate::dsp::Rng;
use crate::voices::{Leaf, LEAVES};
use std::f32::consts::PI;

const RHO_C: f32 = 413.0;

/// A flat part. Lengths in metres; `a` runs along the stiffer direction.
#[derive(Clone, Copy, Debug)]
pub struct Plate {
    pub a: f32,
    pub b: f32,
    pub h: f32,
    pub rho: f32,
    /// Young's modulus along `a` and `b`, Pa.
    pub e: [f32; 2],
    /// Edges held (true) or free, at the ends of `a` and of `b`.
    pub held: [bool; 2],
    /// Loss inside the part and into what lies against it.
    pub eta: f32,
    /// Loss through the fixings, 1/s.
    pub leak: f32,
    /// Closes off its back, so that it radiates well below the pitch where its size fits a wave.
    pub baffled: bool,
}

/// Wave number of the n-th bend between held or free ends.
fn bend(n: f32, long: f32, held: bool) -> f32 {
    match (held, n as i32) {
        (true, _) => (n + 0.35) * PI / long,
        (false, 0) => 0.0,
        // Twisting: the ends turn against each other without bending across.
        (false, 1) => 0.0,
        (false, _) => (n - 0.5) * PI / long,
    }
}

impl Plate {
    fn area(&self) -> f32 {
        self.a * self.b
    }
    fn weight(&self) -> f32 {
        self.rho * self.h
    }
    fn stiff(&self) -> (f32, f32, f32) {
        let k = self.h.powi(3) / 12.0 / 0.93;
        let (dx, dy) = (self.e[0] * k, self.e[1] * k);
        // Shear carries twisting; wood is as weak in it as across the grain.
        (dx, dy, 0.7 * (dx * dy).sqrt())
    }
    fn pitch(&self, u: f32, v: f32) -> f32 {
        let (dx, dy, dt) = self.stiff();
        let (kx, ky) = (bend(u, self.a, self.held[0]), bend(v, self.b, self.held[1]));
        let twist = |n: f32, held: bool, k: f32, long: f32| if !held && n == 1.0 { 12.0 / (long * long) } else { k * k };
        let (tx, ty) = (twist(u, self.held[0], kx, self.a), twist(v, self.held[1], ky, self.b));
        ((dx * kx.powi(4) + dy * ky.powi(4) + 2.0 * dt * tx * ty) / self.weight()).sqrt() / (2.0 * PI)
    }
    /// Pressure at one metre from a push of one newton second where the mode moves most.
    fn gain(&self, f: f32, u: f32, v: f32) -> f32 {
        let (dx, dy, _) = self.stiff();
        let s = self.area();
        let mass = self.weight() * s;
        // Above this pitch the bending wave outruns sound in air and the part radiates fully.
        let fc = 344.0f32.powi(2) / (2.0 * PI) * (self.weight() / (dx * dy).sqrt()).sqrt();
        let edge = 2.0 * (self.a + self.b) * 344.0 / fc / (PI * PI * s);
        let x = f / fc;
        let mut sigma = if x < 1.0 { (edge * (1.0 + 2.0 * x) + x.powi(6)).min(1.0) } else { (1.0 / (1.0 - 1.0 / x).max(0.4).sqrt()).min(1.5) };
        let small = 2.0 * PI * f / 344.0 * self.b.min(self.a);
        if !self.baffled {
            sigma *= (small * small / (1.0 + small * small)).powf(1.5);
        }
        let spread = RHO_C * (sigma * s / (2.0 * PI)).sqrt() * 2.0 / mass;
        // Slow bends with an odd number of bellies pump air as one.
        let odd = |n: f32| n as i32 % 2 == 1;
        let pump = if self.baffled && self.held == [true; 2] && odd(u) && odd(v) {
            let wave = 2.0 * PI * f / 344.0 * s.sqrt() * 0.4;
            1.2 * f * 4.0 / mass * s * 4.0 / (PI * PI * u * v) / (1.0 + wave * wave)
        } else {
            0.0
        };
        spread.max(pump)
    }
    fn leaf(&self, u: f32, v: f32, share: f32, rng: &mut Rng) -> Leaf {
        let f = self.pitch(u, v) * (1.0 + 0.02 * rng.bi());
        let sigma = PI * f * self.eta * rng.range(0.75, 1.35) + self.leak * rng.range(0.7, 1.4);
        let sign = if rng.next() & 1 == 0 { share } else { -share };
        Leaf { f, sigma, gain: self.gain(f, u, v) * sign, u, v, hold: self.held }
    }
    /// Modes from `lo` to `hi` Hz: the lowest one by one, then one for each crowd of neighbours.
    pub fn leaves(&self, lo: f32, hi: f32, rng: &mut Rng) -> Vec<Leaf> {
        let least = |held: bool| if held { 1 } else { 0 };
        let mut low: Vec<(f32, f32, f32)> = Vec::with_capacity(100);
        for u in least(self.held[0])..9 {
            for v in least(self.held[1])..9 {
                let (u, v) = (u as f32, v as f32);
                let f = self.pitch(u, v);
                if f > lo {
                    low.push((f, u, v));
                }
            }
        }
        low.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        low.truncate(26);
        let mut out: Vec<Leaf> = Vec::with_capacity(LEAVES);
        // Past this pitch the table above misses some.
        let full = self.pitch(9.0, least(self.held[1]) as f32).min(self.pitch(least(self.held[0]) as f32, 9.0));
        low.retain(|m| m.0 < full && m.0 < hi);
        out.extend(low.iter().map(|&(_, u, v)| self.leaf(u, v, 1.0, rng)));
        let from = low.last().map_or(lo, |m| m.0);
        let left = LEAVES - out.len();
        let (dx, dy, _) = self.stiff();
        let crowd = 0.5 * self.area() * (self.weight() / (dx * dy).sqrt()).sqrt();
        let step = (hi / from).max(1.0).powf(1.0 / left as f32);
        for i in 0..left {
            let f = from * step.powf(i as f32 + 0.5 + 0.4 * rng.bi());
            let turn = rng.range(0.03, 0.97) * PI / 2.0;
            let k = 2.0 * PI * f * self.weight().sqrt();
            // Wave number that gives this pitch in this direction.
            let (c, s) = (turn.cos(), turn.sin());
            let d = dx * c.powi(4) + dy * s.powi(4) + 1.4 * (dx * dy).sqrt() * (c * s).powi(2);
            let q = (k / d.sqrt()).sqrt();
            let (u, v) = ((q * c * self.a / PI).round(), (q * s * self.b / PI).round());
            let (u, v) = (u.max(least(self.held[0]) as f32), v.max(least(self.held[1]) as f32));
            let many = (crowd * f * (step - 1.0)).max(1.0);
            let mut l = self.leaf(u, v, many.sqrt(), rng);
            l.sigma *= f / l.f.max(1.0);
            l.f = f;
            out.push(l);
        }
        out
    }
}
