//! Things that make sound. Every voice writes pressure at one metre into its emitter.

use crate::dsp::*;
use crate::space::Emitter;
use std::f32::consts::PI;

pub const MODES: usize = 24;
pub const GRAINS: usize = 48;

pub const GAMMA: f32 = 0.435;
/// Loudness law: a source of `pa` pascal at one metre is drawn at K pa^GAMMA of full scale, so
/// a breath and a rifle fit one output while each waveform stays linear.
pub fn law(pa: f32) -> f32 {
    const K: f32 = 0.25;
    K * pa.max(1e-5).powf(GAMMA - 1.0)
}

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

/// A tumbling bullet leaving: a hoarse tone that beats with its tumble and falls.
pub struct Whine {
    pub e: usize,
    pub t0: f64,
    pub life: f32,
    pub f: f32,
    pub drop: f32,
    pub p: f32,
    pub tumble: f32,
    pub phase: [f32; 2],
    pub rng: Rng,
    pub svf: Svf,
}

impl Whine {
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let t = (b.t - self.t0) as f32;
        let f = self.f * (1.0 - self.drop * (t / self.life).clamp(0.0, 1.0));
        self.svf.set(f, 5.0, dt);
        let na = band_noise_amp(f.min(b.top()), 5.0, b.rate());
        for (i, o) in out.iter_mut().enumerate() {
            let u = (t + dt * i as f32) / self.life;
            if u <= 0.0 {
                continue;
            }
            let env = (u * 30.0).min(1.0) * (1.0 - u).max(0.0).powi(2);
            self.phase[0] += f * dt;
            self.phase[1] += self.tumble * dt;
            let am = 0.5 + 0.5 * (2.0 * PI * self.phase[1]).cos();
            let tone = (2.0 * PI * self.phase[0]).sin() + 0.4 * (4.0 * PI * self.phase[0]).sin();
            *o += self.p * env * (0.25 + 0.75 * am * am) * (0.35 * tone + self.svf.band(self.rng.white() * na));
        }
        for p in self.phase.iter_mut() {
            *p -= p.floor();
        }
        t < self.life
    }
}

/// Continuous soft rubbing: cloth on cloth, sole on floor, a body being dragged.
pub struct Scuff {
    pub key: u64,
    pub e: usize,
    pub until: f64,
    pub rms: f32,
    pub f: f32,
    pub q: f32,
    /// How broken up the rub is, 0 smooth to 1 crackling.
    pub crackle: f32,
    env: f32,
    gate: f32,
    goal: f32,
    svf: Svf,
    low: Svf,
    rng: Rng,
}

impl Scuff {
    pub fn new(key: u64, e: usize, seed: u64) -> Self {
        Scuff {
            key,
            e,
            until: 0.0,
            rms: 0.0,
            f: 2000.0,
            q: 0.6,
            crackle: 0.5,
            env: 0.0,
            gate: 0.5,
            goal: 0.5,
            svf: Svf::default(),
            low: Svf::default(),
            rng: Rng::new(seed),
        }
    }
    pub fn level(&self) -> f32 {
        self.env
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let target = if b.t < self.until { self.rms } else { 0.0 };
        let ke = 1.0 - (-dt / 0.012).exp();
        let kg = 1.0 - (-dt / 0.006).exp();
        let f = self.f.min(b.top());
        self.svf.set(f, self.q, dt);
        self.low.set((f * 0.28).min(b.top()), 0.7, dt);
        let a = band_noise_amp(f, self.q, b.rate());
        for o in out.iter_mut() {
            self.env += ke * (target - self.env);
            if self.rng.uni() < 90.0 * dt {
                let u = self.rng.uni();
                self.goal = 1.0 - self.crackle + self.crackle * 2.6 * u * u;
            }
            self.gate += kg * (self.goal - self.gate);
            let w = self.rng.white();
            *o += self.env * self.gate * (self.svf.band(w * a) + 0.35 * self.low.band(w * a));
        }
        b.t < self.until + 0.1
    }
}

/// Breath and the voice that leaks into it: turbulence and a weak glottis through a tract.
pub struct Breath {
    pub key: u64,
    pub e: usize,
    pub size: f32,
    pub female: bool,
    pub goal: [f32; 4],
    now: [f32; 4],
    pub heard: f64,
    air: [Svf; 5],
    vow: [Svf; 3],
    bubbles: Bank<8>,
    phase: f32,
    pitch: f32,
    strain: f32,
    moan: f32,
    moan_goal: f32,
    out_t: f32,
    gurgle: f32,
    gurgle_goal: f32,
    wander: f32,
    rng: Rng,
    pub raw: bool,
}

const NOSE: [(f32, f32, f32); 5] = [(300.0, 0.55, 1.6), (980.0, 0.75, 1.8), (2150.0, 0.45, 2.2), (3300.0, 0.18, 2.5), (5200.0, 0.10, 1.0)];
const MOUTH_OUT: [(f32, f32, f32); 5] = [(640.0, 0.60, 2.2), (1280.0, 0.75, 2.8), (2500.0, 0.50, 3.5), (3550.0, 0.22, 3.5), (5600.0, 0.10, 0.9)];
const MOUTH_IN: [(f32, f32, f32); 5] = [(520.0, 0.28, 2.0), (1650.0, 0.70, 2.8), (2800.0, 0.48, 3.2), (3900.0, 0.26, 3.0), (6400.0, 0.15, 0.9)];

impl Breath {
    pub fn new(key: u64, e: usize, size: f32, female: bool, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let wander = rng.uni();
        Breath {
            key,
            e,
            size,
            female,
            goal: [0.0; 4],
            now: [0.0; 4],
            heard: 0.0,
            air: [Svf::default(); 5],
            vow: [Svf::default(); 3],
            bubbles: Bank::new(),
            phase: 0.0,
            pitch: 1.0,
            strain: 0.0,
            moan: 0.0,
            moan_goal: 0.0,
            out_t: 0.0,
            gurgle: 0.0,
            gurgle_goal: 0.0,
            wander,
            rng,
            raw: false,
        }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let span = dt * b.n as f32;
        if b.t - self.heard > 0.12 {
            self.goal[0] = 0.0;
        }
        let was = self.now[0];
        let k = 1.0 - (-span / 0.012).exp();
        for i in 0..4 {
            self.now[i] += k * (self.goal[i] - self.now[i]);
        }
        let [flow, effort, pain, wet] = self.now;
        let u = flow.abs();
        let going_out = flow > 0.0;
        if going_out && was <= 0.0 {
            self.out_t = 0.0;
            self.wander = self.rng.uni();
            self.moan_goal = if self.rng.uni() < pain * 0.85 { pain * self.rng.range(0.4, 1.0) } else { 0.0 };
            self.pitch = self.rng.range(0.93, 1.12) * (1.0 + 0.25 * pain);
        }
        if !going_out {
            self.moan_goal = if pain > 0.6 && u > 1.2 { 0.10 * pain } else { 0.0 };
        }
        self.out_t += span;
        let blow = ((u - 2.6) / 2.0).clamp(0.0, 1.0) * going_out as i32 as f32;
        let moan_to = (self.moan_goal.max(0.8 * blow) * (u / 0.5).min(1.0)) * (-self.out_t / 0.7).exp().max(0.0);
        self.moan += (1.0 - (-span / 0.03).exp()) * (moan_to - self.moan);
        let open = (effort * 1.6 + pain * 0.6 + (u - 0.6).max(0.0)).clamp(0.0, 1.0);
        let k_len = 1.75 / self.size;
        let mut amp = [0.0f32; 5];
        let shape = if going_out { &MOUTH_OUT } else { &MOUTH_IN };
        let sway = 1.0 + 0.10 * (self.wander - 0.5) + 0.05 * (self.out_t * 5.0 + self.wander * 6.0).sin();
        for i in 0..5 {
            let f = (NOSE[i].0 + (shape[i].0 - NOSE[i].0) * open) * k_len * if i < 3 { sway } else { 1.0 };
            let q = NOSE[i].2 + (shape[i].2 - NOSE[i].2) * open;
            let r = NOSE[i].1 + (shape[i].1 - NOSE[i].1) * open;
            let f = f.min(b.top());
            self.air[i].set(f, q, dt);
            amp[i] = r * band_noise_amp(f, q, b.rate());
        }
        let vowel = [(480.0, 3.5, 1.0), (1120.0, 6.0, 0.45), (2450.0, 8.0, 0.14)];
        for i in 0..3 {
            self.vow[i].set((vowel[i].0 * k_len).min(b.top()), vowel[i].1, dt);
        }
        let f0 = if self.female { 195.0 } else { 104.0 } * k_len * self.pitch * (1.0 + 0.35 * blow) * (1.0 - 0.22 * (self.out_t / 0.8).min(1.0));
        // Turbulent noise from 22 dB at rest to about 55 dB SPL when panting, at one metre.
        let hiss = 1.5e-3 * u.powf(1.56) * (1.0 + 0.5 * pain);
        let loud = if self.raw { 1.0 } else { law(4.0 * hiss.max(4e-4)) };
        let turb = hiss * loud;
        let voice = 0.019 * (self.moan + blow) * loud;
        self.bubbles.tune(b.dt, false);
        if wet > 0.03 && u > 0.05 {
            let rate = 55.0 * wet * (u / 0.6).min(2.0);
            if self.rng.uni() < rate * span {
                let i = (self.rng.next() % 8) as usize;
                let f = self.rng.log_range(260.0, 1500.0);
                self.bubbles.set_mode(i, f, PI * f * self.rng.range(0.05, 0.12));
                self.bubbles.re[i] = 0.0022 * wet * (u / 0.6).min(1.6) * self.rng.spread(0.55) * loud;
                self.bubbles.im[i] = 0.0;
            }
            if self.rng.uni() < 42.0 * span {
                self.gurgle_goal = self.rng.uni() * wet;
            }
        } else {
            self.gurgle_goal = 0.0;
        }
        let kg = 1.0 - (-dt / 0.007).exp();
        for o in out.iter_mut() {
            self.gurgle += kg * (self.gurgle_goal - self.gurgle);
            self.phase += f0 * (1.0 + self.strain) * dt;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.strain = self.rng.gauss().clamp(-2.0, 2.0) * (0.012 + 0.03 * pain);
            }
            let g = if self.phase < 0.42 {
                (PI * self.phase / 0.42).sin() * 0.5
            } else if self.phase < 0.60 {
                -((self.phase - 0.42) / 0.18 * PI).sin() * 1.15
            } else {
                0.0
            };
            let w = self.rng.white() * turb * (1.0 - 0.8 * self.gurgle) * (1.0 + 0.6 * self.moan * g);
            let mut y = 0.0;
            for i in 0..5 {
                y += self.air[i].band(w * amp[i]);
            }
            let v = g * voice;
            for i in 0..3 {
                y += self.vow[i].band(v) * vowel[i].2 * 2.2;
            }
            *o += y;
        }
        let zero = [0.0f32; MAX_BLOCK];
        self.bubbles.drive(&zero[..b.n], out);
        if self.phase < 1e-20 {
            self.phase = 0.0;
        }
        b.t - self.heard < 2.0
    }
}
