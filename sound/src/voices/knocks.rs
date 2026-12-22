//! Things breaking, landing and brushing past: many small knocks whose times are known ahead.

use crate::dsp::*;
use crate::space::Emitter;
use std::f32::consts::PI;

/// Knocks sounding at once. More than this and the quietest are not heard anyway.
const MOST: usize = 72;

/// One knock: a push of air and a pull, and perhaps a ring of what was knocked.
#[derive(Clone, Copy, Default)]
pub struct Knock {
    /// Seconds after the voice begins.
    pub t: f32,
    /// Time constant of the push, s. Its spectrum is strongest near 0.13 / w.
    pub w: f32,
    /// Peak pressure at one metre, Pa.
    pub p: f32,
    /// Ring: frequency (0 for none), decay in 1/s, and peak in Pa.
    pub f: f32,
    pub sigma: f32,
    pub ring: f32,
    /// Which of the voice's places it happens at.
    pub at: u8,
}

struct Live {
    k: Knock,
    /// First frame of the block still to be filled.
    from: usize,
    /// `exp(-u)`, `u exp(-u)` and `u^2 exp(-u)`, where u counts time constants since it began.
    x: [f32; 3],
    q: f32,
    d: f32,
    re: f32,
    im: f32,
    pr: f32,
    pi: f32,
}

pub struct Knocks {
    pub e: [usize; 3],
    pub t0: f64,
    list: Vec<Knock>,
    next: usize,
    live: Vec<Live>,
    dt: f64,
}

/// Peak of the push `(2u - u^2) exp(-u)`.
const TOP: f32 = 0.4612;
/// `exp(-u)` at which nothing is left of it.
const OVER: f32 = 1e-8;

impl Live {
    fn tune(&mut self, dt: f32) {
        self.d = dt / self.k.w;
        self.q = (-self.d).exp();
        let r = (-self.k.sigma * dt).exp();
        let (s, c) = (2.0 * PI * self.k.f * dt).sin_cos();
        (self.pr, self.pi) = (r * c, r * s);
    }
    fn loud(&self) -> f32 {
        self.k.p * self.x[0].max(self.x[2]) + self.re.abs() + self.im.abs()
    }
    /// Frames get the mean of the push over their span, which cannot alias.
    fn render(&mut self, dt: f32, out: &mut [f32]) -> bool {
        let g = self.k.p * self.k.w / (TOP * dt);
        let [mut a, mut b, mut c] = self.x;
        let (q, d) = (self.q, self.d);
        if a > OVER {
            // A push at full speed is over after a few frames.
            let left = ((a / OVER).ln() / d) as usize + 1;
            for o in out[self.from..].iter_mut().take(left) {
                let was = c;
                c = q * (c + d * (2.0 * b + d * a));
                b = q * (b + d * a);
                a *= q;
                *o += g * (c - was);
            }
            self.x = [a, b, c];
        }
        if self.re != 0.0 || self.im != 0.0 {
            let (mut re, mut im) = (self.re, self.im);
            for o in out[self.from..].iter_mut() {
                let a = re * self.pr - im * self.pi;
                im = re * self.pi + im * self.pr;
                re = a;
                *o += im;
            }
            let over = re.abs() + im.abs() < self.k.ring * 1e-4;
            (self.re, self.im) = if over { (0.0, 0.0) } else { (re, im) };
        }
        self.from = 0;
        a > OVER || self.re != 0.0 || self.im != 0.0
    }
}

/// Highest pressure that knocks at one place reach together.
pub fn summit(list: &[Knock]) -> f32 {
    let at = |t: f32| {
        let sum = |k: &Knock| {
            let (since, u) = (t - k.t, (t - k.t) / k.w);
            if since <= 0.0 {
                return 0.0;
            }
            let push = if u < 20.0 { k.p / TOP * u * (2.0 - u) * (-u).exp() } else { 0.0 };
            push + if k.ring > 0.0 { k.ring * (-k.sigma * since).exp() * (2.0 * PI * k.f * since).sin() } else { 0.0 }
        };
        list.iter().map(sum).sum::<f32>().abs()
    };
    // Somewhere near the top of one of them.
    list.iter().map(|k| at(k.t + 0.586 * k.w)).fold(0.0, f32::max)
}

impl Knocks {
    /// `list` need not be in order.
    pub fn new(e: [usize; 3], t0: f64, mut list: Vec<Knock>) -> Self {
        list.sort_unstable_by(|a, b| a.t.total_cmp(&b.t));
        Knocks { e, t0, list, next: 0, live: Vec::with_capacity(16), dt: 0.0 }
    }
    fn begin(&mut self, k: Knock, b: &Block, emitters: &mut [Emitter]) {
        if self.live.len() >= MOST {
            let i = (0..MOST).min_by(|a, b| self.live[*a].loud().total_cmp(&self.live[*b].loud())).unwrap();
            if self.live[i].loud() > k.p.max(k.ring) {
                return;
            }
            self.live.swap_remove(i);
        }
        let at = ((self.t0 + k.t as f64 - b.t) / b.dt).clamp(0.0, b.n as f64 - 1e-3);
        let first = at as usize;
        let dt = b.dt as f32;
        let part = 1.0 - at.fract() as f32;
        let mut l = Live { k, from: first + 1, x: [0.0; 3], q: 0.0, d: 0.0, re: 0.0, im: 0.0, pr: 0.0, pi: 0.0 };
        l.tune(dt);
        let u = part * l.d;
        let q = (-u).exp();
        l.x = [q, q * u, q * u * u];
        if k.ring > 0.0 && k.f > 0.0 && k.f < b.top() {
            let r = (-k.sigma * dt * part).exp() * k.ring;
            let (s, c) = (2.0 * PI * k.f * dt * part).sin_cos();
            (l.re, l.im) = (r * c, r * s);
        }
        emitters[self.e[k.at as usize % 3]].inp[first] += k.p * k.w / (TOP * dt) * l.x[2] + l.im;
        self.live.push(l);
    }
    pub fn render(&mut self, b: &Block, emitters: &mut [Emitter]) -> bool {
        if (b.dt - self.dt).abs() > b.dt * 1e-6 {
            self.dt = b.dt;
            self.live.iter_mut().for_each(|l| l.tune(b.dt as f32));
        }
        while self.next < self.list.len() && self.t0 + (self.list[self.next].t as f64) < b.end() {
            self.begin(self.list[self.next], b, emitters);
            self.next += 1;
        }
        let e = self.e;
        self.live.retain_mut(|l| l.render(b.dt as f32, &mut emitters[e[l.k.at as usize % 3]].inp[..b.n]));
        self.next < self.list.len() || !self.live.is_empty()
    }
}
