//! Primitives written against `dt`, the simulated seconds one output frame covers.
//! Slowing time shrinks `dt`, so every model runs at its own true rate and content
//! above 20 kHz of simulated time falls into hearing without any resampler.

use std::f32::consts::PI;

pub const MAX_BLOCK: usize = 128;

#[derive(Clone, Copy)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(mix(seed) | 1)
    }
    #[inline(always)]
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    #[inline(always)]
    pub fn uni(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    #[inline(always)]
    pub fn bi(&mut self) -> f32 {
        self.uni() * 2.0 - 1.0
    }
    /// White sample with unit variance.
    #[inline(always)]
    pub fn white(&mut self) -> f32 {
        self.bi() * 1.732_050_8
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.uni()
    }
    pub fn log_range(&mut self, a: f32, b: f32) -> f32 {
        a * (b / a).powf(self.uni())
    }
    pub fn gauss(&mut self) -> f32 {
        let u = self.uni().max(1e-7);
        (-2.0 * u.ln()).sqrt() * (2.0 * PI * self.uni()).cos()
    }
    /// Log-normal factor with median 1 and spread `s` in nepers.
    pub fn spread(&mut self, s: f32) -> f32 {
        (self.gauss().clamp(-2.5, 2.5) * s).exp()
    }
    pub fn expo(&mut self) -> f32 {
        -self.uni().max(1e-7).ln()
    }
}

pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

pub struct Block {
    /// Simulated time of the first frame.
    pub t: f64,
    pub dt: f64,
    pub n: usize,
}

impl Block {
    pub fn end(&self) -> f64 {
        self.t + self.dt * self.n as f64
    }
    pub fn rate(&self) -> f32 {
        (1.0 / self.dt) as f32
    }
    /// Highest simulated frequency this block can carry.
    pub fn top(&self) -> f32 {
        0.46 * self.rate()
    }
}

pub fn pole(f: f32, dt: f32) -> f32 {
    1.0 - (-2.0 * PI * f * dt).exp()
}

/// Two-pole state variable filter (trapezoidal). Skirts of the band output fall 6 dB per octave.
#[derive(Clone, Copy, Default)]
pub struct Svf {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    s1: f32,
    s2: f32,
    pub on: bool,
}

impl Svf {
    pub fn set(&mut self, f: f32, q: f32, dt: f32) {
        self.on = f * dt < 0.46;
        let g = (PI * (f * dt).min(0.46)).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    #[inline(always)]
    fn tick(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        (v1, v2)
    }
    /// Band-pass with unit gain at the centre.
    #[inline(always)]
    pub fn band(&mut self, x: f32) -> f32 {
        self.tick(x).0 * self.k
    }
    #[inline(always)]
    pub fn low(&mut self, x: f32) -> f32 {
        self.tick(x).1
    }
}

/// Amplitude for unit-variance white samples so a band filter (f, q) outputs rms 1.
pub fn band_noise_amp(f: f32, q: f32, rate: f32) -> f32 {
    (q * rate / (PI * f)).sqrt()
}

/// Bank of decaying complex oscillators, eight wide so the compiler can vectorise it.
#[derive(Clone)]
pub struct Bank<const N: usize> {
    pub re: [f32; N],
    pub im: [f32; N],
    pr: [f32; N],
    pi: [f32; N],
    pub gain: [f32; N],
    pub f: [f32; N],
    pub sigma: [f32; N],
    pub used: usize,
    dt: f64,
}

impl<const N: usize> Bank<N> {
    pub fn new() -> Self {
        Bank {
            re: [0.0; N],
            im: [0.0; N],
            pr: [0.0; N],
            pi: [0.0; N],
            gain: [0.0; N],
            f: [0.0; N],
            sigma: [0.0; N],
            used: 0,
            dt: 0.0,
        }
    }
    fn pole_of(&mut self, i: usize) {
        let dt = self.dt as f32;
        if self.f[i] * dt < 0.46 {
            let r = (-self.sigma[i] * dt).exp();
            let (s, c) = (2.0 * PI * self.f[i] * dt).sin_cos();
            self.pr[i] = r * c;
            self.pi[i] = r * s;
        } else {
            self.pr[i] = 0.0;
            self.pi[i] = 0.0;
            self.re[i] = 0.0;
            self.im[i] = 0.0;
        }
    }
    pub fn tune(&mut self, dt: f64, force: bool) {
        if !force && (dt - self.dt).abs() <= dt * 1e-6 {
            return;
        }
        self.dt = dt;
        for i in 0..self.used {
            self.pole_of(i);
        }
    }
    pub fn set_mode(&mut self, i: usize, f: f32, sigma: f32) {
        self.f[i] = f;
        self.sigma[i] = sigma;
        self.used = self.used.max(i + 1);
        self.pole_of(i);
    }
    pub fn audible(&self, i: usize) -> bool {
        self.f[i] * (self.dt as f32) < 0.46
    }
    /// Adds the ring of every mode to `out`, driven by `x`.
    pub fn drive(&mut self, x: &[f32], out: &mut [f32]) {
        let live = (0..self.used).rev().find(|i| self.audible(*i)).map_or(0, |i| i + 1);
        let m = live.next_multiple_of(8).min(N);
        for (o, &x) in out.iter_mut().zip(x) {
            let mut acc = [0.0f32; 8];
            for c in (0..m).step_by(8) {
                let re: &mut [f32; 8] = (&mut self.re[c..c + 8]).try_into().unwrap();
                let im: &mut [f32; 8] = (&mut self.im[c..c + 8]).try_into().unwrap();
                let pr: &[f32; 8] = (&self.pr[c..c + 8]).try_into().unwrap();
                let pi: &[f32; 8] = (&self.pi[c..c + 8]).try_into().unwrap();
                let g: &[f32; 8] = (&self.gain[c..c + 8]).try_into().unwrap();
                for k in 0..8 {
                    let a = re[k] * pr[k] - im[k] * pi[k];
                    let b = re[k] * pi[k] + im[k] * pr[k];
                    re[k] = a + x * g[k];
                    im[k] = b;
                    acc[k] += b;
                }
            }
            *o += acc.iter().sum::<f32>();
        }
    }
    /// Adds what is already ringing to `out`. Modes too high for this rate stay silent.
    pub fn free(&mut self, out: &mut [f32]) {
        let loud = |b: &Self, i: usize| b.audible(i) && b.re[i].abs() + b.im[i].abs() > 1e-9;
        let live = (0..self.used).rev().find(|i| loud(self, *i)).map_or(0, |i| i + 1);
        let m = live.next_multiple_of(8).min(N);
        for o in out.iter_mut() {
            let mut acc = [0.0f32; 8];
            for c in (0..m).step_by(8) {
                let re: &mut [f32; 8] = (&mut self.re[c..c + 8]).try_into().unwrap();
                let im: &mut [f32; 8] = (&mut self.im[c..c + 8]).try_into().unwrap();
                let pr: &[f32; 8] = (&self.pr[c..c + 8]).try_into().unwrap();
                let pi: &[f32; 8] = (&self.pi[c..c + 8]).try_into().unwrap();
                for k in 0..8 {
                    let a = re[k] * pr[k] - im[k] * pi[k];
                    im[k] = re[k] * pi[k] + im[k] * pr[k];
                    re[k] = a;
                    acc[k] += im[k];
                }
            }
            *o += acc.iter().sum::<f32>();
        }
    }
    /// Pushes every mode at once, each by its own share.
    pub fn kick(&mut self, j: f32, share: &[f32; N]) {
        for (re, g) in self.re.iter_mut().zip(share) {
            *re += j * g;
        }
    }
    /// Largest sum of oscillator magnitudes; also flushes denormals.
    pub fn level(&mut self) -> f32 {
        let mut s = 0.0;
        for i in 0..self.used {
            let m = (self.re[i] * self.re[i] + self.im[i] * self.im[i]).sqrt();
            if m < 1e-12 {
                self.re[i] = 0.0;
                self.im[i] = 0.0;
            }
            s += m;
        }
        s
    }
}

/// Maps simulated time to positions in the ring buffers. Every ring is written once per
/// output frame, so one map serves them all even while the time scale is changing.
pub struct TimeMap {
    segs: Vec<(u64, f64, f64)>,
    pub w: u64,
    pub keep: f64,
}

#[derive(Clone, Copy)]
pub struct Span {
    pub i0: f64,
    pub step: f64,
    pub whole: bool,
}

impl TimeMap {
    pub fn new(dt: f64, keep: f64) -> Self {
        TimeMap { segs: vec![(1 << 24, 0.0, dt)], w: 1 << 24, keep }
    }
    pub fn begin(&mut self, t: f64, dt: f64) {
        let last = *self.segs.last().unwrap();
        if (last.2 - dt).abs() > dt * 1e-9 {
            self.segs.push((self.w, t, dt));
            let cut = t - self.keep;
            let drop = self.segs.iter().skip(1).take_while(|s| s.1 < cut).count();
            self.segs.drain(..drop);
        }
        if self.segs.len() == 2 && self.segs[1].1 < t - self.keep {
            self.segs.remove(0);
        }
    }
    pub fn index(&self, t: f64) -> f64 {
        for s in self.segs.iter().rev() {
            if t >= s.1 {
                return s.0 as f64 + (t - s.1) / s.2;
            }
        }
        let s = self.segs[0];
        s.0 as f64 + (t - s.1) / s.2
    }
    pub fn span(&self, b: &Block, delay: f64) -> Span {
        let last = self.segs.last().unwrap();
        if b.t - delay >= last.1 || self.segs.len() == 1 {
            return Span { i0: self.w as f64 - (delay / b.dt).round(), step: 1.0, whole: true };
        }
        let i0 = self.index(b.t - delay);
        let i1 = self.index(b.end() - delay);
        Span { i0, step: (i1 - i0) / b.n as f64, whole: false }
    }
}

/// Cubic read at a fractional position; averages when the read runs faster than the write.
#[inline(always)]
pub fn read_frac(ring: &[f32], mask: usize, pos: f64, step: f64) -> f32 {
    if step > 1.6 {
        let k = (step as usize).clamp(2, 12);
        let mut s = 0.0;
        for j in 0..k {
            s += ring[((pos + step * j as f64 / k as f64 - step * 0.5) as usize) & mask];
        }
        return s / k as f32;
    }
    let i = pos.floor();
    let f = (pos - i) as f32;
    let i = i as usize;
    let a = ring[i.wrapping_sub(1) & mask];
    let b = ring[i & mask];
    let c = ring[(i + 1) & mask];
    let d = ring[(i + 2) & mask];
    b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
}
