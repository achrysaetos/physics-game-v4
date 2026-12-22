//! Things too small or too many to track one by one.

use crate::dsp::*;
use crate::space::Emitter;
use std::f32::consts::PI;

pub const GRAINS: usize = 48;

/// Short decaying partials for things too small or too many to track one by one.
pub struct Pool {
    pub bank: Bank<GRAINS>,
    next: usize,
    pub hot: bool,
}

impl Pool {
    pub fn new() -> Self {
        let mut bank = Bank::new();
        bank.used = GRAINS;
        bank.gain = [0.0; GRAINS];
        Pool { bank, next: 0, hot: false }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) {
        self.bank.tune(b.dt, false);
        if self.hot {
            let zero = [0.0f32; MAX_BLOCK];
            self.bank.drive(&zero[..b.n], out);
            self.hot = self.bank.level() > 2e-6;
        }
    }
    /// Starts one partial at an exact time inside the block. Call after `render`.
    pub fn strike(&mut self, b: &Block, t: f64, f: f32, sigma: f32, amp: f32, out: &mut [f32]) {
        if f > b.top() {
            return;
        }
        let mut slot = self.next;
        for k in 0..6 {
            let i = (self.next + k) % GRAINS;
            let m = self.bank.re[i].abs() + self.bank.im[i].abs();
            if m < self.bank.re[slot].abs() + self.bank.im[slot].abs() {
                slot = i;
            }
        }
        self.next = (self.next + 7) % GRAINS;
        self.bank.set_mode(slot, f, sigma);
        let dt = b.dt as f32;
        let r = (-sigma * dt).exp();
        let (s, c) = (2.0 * PI * f * dt).sin_cos();
        let (pr, pi) = (r * c, r * s);
        let i0 = (((t - b.t) / b.dt).max(0.0) as usize).min(b.n - 1);
        let (mut re, mut im) = (amp, 0.0);
        for o in out[i0..].iter_mut() {
            let a = re * pr - im * pi;
            im = re * pi + im * pr;
            re = a;
            *o += im;
        }
        self.bank.re[slot] = re;
        self.bank.im[slot] = im;
        self.hot = true;
    }
}

#[derive(Clone, Copy)]
pub enum Rain {
    /// Falls from between two heights, then clatters out.
    Fall { h0: f32, h1: f32, settle: f32 },
    /// Starts at once and dies away.
    Fade { tau: f32 },
    /// Grows as a front runs outward, stops at `t`, then ticks for a while.
    Front { t: f32, after: f32 },
}

/// Many small knocks whose timing follows from what is happening, handed to the pools.
pub struct Shower {
    pub e: [usize; 3],
    pub t0: f64,
    pub rain: Rain,
    pub count: f32,
    pub f: (f32, f32),
    /// Loss factor of a grain: decay is pi f loss.
    pub loss: f32,
    pub amp: f32,
    pub spread: f32,
    pub rng: Rng,
}

impl Shower {
    fn rate(&self, t: f32) -> f32 {
        if t < 0.0 {
            return 0.0;
        }
        match self.rain {
            Rain::Fall { h0, h1, settle } => {
                let g = 9.81;
                let (t0, t1) = ((2.0 * h0 / g).sqrt(), (2.0 * h1 / g).sqrt());
                let fall = |t: f32| if t > t0 && t < t1 { g * t / (h1 - h0).max(0.01) } else { 0.0 };
                let after = if t > t0 {
                    let peak = 1.0 / settle;
                    let u = (t.min(t1) - t0) / (t1 - t0).max(0.01);
                    peak * u * u * (-(t - t1).max(0.0) / settle).exp()
                } else {
                    0.0
                };
                self.count * (0.45 * fall(t) + 0.55 * after * 0.7)
            }
            Rain::Fade { tau } => self.count / tau * (-t / tau).exp(),
            Rain::Front { t: d, after } => {
                if t < d {
                    self.count * 0.8 * 2.0 * t / (d * d)
                } else {
                    self.count * 0.2 / after * (-(t - d) / after).exp()
                }
            }
        }
    }
    fn over(&self, t: f32) -> bool {
        match self.rain {
            Rain::Fall { h1, settle, .. } => t > (2.0 * h1 / 9.81).sqrt() + settle * 6.0,
            Rain::Fade { tau } => t > tau * 7.0,
            Rain::Front { t: d, after } => t > d + after * 7.0,
        }
    }
    pub fn render(&mut self, b: &Block, pools: &mut [Pool], emitters: &mut [Emitter]) -> bool {
        let mut left = b.n;
        let mut at = 0;
        while left > 0 {
            let step = left.min(32);
            let sub = Block { t: b.t + b.dt * at as f64, dt: b.dt, n: step };
            let t = (sub.t - self.t0) as f32;
            let span = (b.dt * step as f64) as f32;
            let want = self.rate(t + 0.5 * span) * span;
            let mut k = want.floor() + if self.rng.uni() < want.fract() { 1.0 } else { 0.0 };
            let boost = if k > 14.0 { (k / 14.0).sqrt() } else { 1.0 };
            k = k.min(14.0);
            for _ in 0..k as usize {
                let u = self.rng.uni();
                let f = self.rng.log_range(self.f.0, self.f.1);
                let a = self.amp * boost * self.rng.spread(self.spread);
                let when = b.t + b.dt * (at as f64 + self.rng.uni() as f64 * step as f64);
                let e = self.e[(u * 2.999) as usize];
                let out = &mut emitters[e].inp[..b.n];
                let sign = if self.rng.next() & 1 == 0 { a } else { -a };
                let s = PI * f * self.loss * self.rng.range(0.6, 1.6);
                pools[e].strike(b, when, f, s, sign, out);
                if self.rng.next() & 1 == 0 {
                    pools[e].strike(b, when, f * self.rng.range(1.9, 3.4), s * 2.5, sign * 0.6, out);
                }
            }
            at += step;
            left -= step;
        }
        !self.over((b.t - self.t0) as f32)
    }
}
