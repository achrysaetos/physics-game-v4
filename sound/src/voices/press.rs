//! Soft things taking up weight, giving it back and slipping: soles, cloth, flesh.
//!
//! A rough soft surface never loads smoothly. The load comes on in small jumps, one patch
//! letting go or landing after another, a few large ones among many small. Each jump is a
//! short pulse whose width is the size of the patch. The voice draws those pulses in eight
//! classes of width, so the same step is a dull knock and a crackle at full speed and a row
//! of separate knocks when time is slowed.

use crate::dsp::*;
use std::f32::consts::PI;

/// Classes of pulse width, each 2.2 times shorter than the one before.
pub const WIDTHS: usize = 13;
const LANES: usize = 8;
const Q: f32 = 0.7;
/// Pareto exponent and cut of the pulse sizes, and what they do to the mean square.
const TAIL: f32 = 2.4;
const LARGEST: f32 = 14.0;
/// Time a report of a contact covers when it does not say.
pub const WINDOW: f64 = 1.0 / 240.0;
/// Room for the modes of what is pressed and of what it is pressed against.
pub const TONES: usize = 16;

/// Centre frequency of class `j` in Hz.
pub fn width(j: usize) -> f32 {
    64.0 * 2.2f32.powi(j as i32)
}

/// What a contact does during one window: level in pascal and pulses a second for each class,
/// and the share of the power too finely divided to tell pulses apart, as in threads rubbing.
#[derive(Clone, Copy)]
pub struct Work {
    pub level: [f32; WIDTHS],
    pub rate: [f32; WIDTHS],
    pub fine: [f32; WIDTHS],
    /// Share of the level that lingers once the load holds still, and for how long: the
    /// contact goes on giving way, patch by patch, after it was loaded.
    pub creep: (f32, f32),
}

impl Work {
    pub fn none() -> Self {
        Work { level: [0.0; WIDTHS], rate: [1.0; WIDTHS], fine: [0.0; WIDTHS], creep: (0.0, 0.1) }
    }
}

/// One patch of the contact landing on its own, and ringing what it lands on.
#[derive(Clone, Copy)]
pub struct Bump {
    pub t: f64,
    pub f: f32,
    pub pa: f32,
    /// The whole edge of a heel or a hip, which rings all there is and not only what lies near `f`.
    pub whole: bool,
}

/// One resonance of what is pressed.
#[derive(Clone, Copy)]
pub struct Tone {
    pub f: f32,
    /// Decay, 1/s.
    pub sigma: f32,
    /// How far it stands out of the slow press of the weight.
    pub press: f32,
    /// Share of a whole blow.
    pub blow: f32,
}

/// Rubber gripping and letting go: a note that slides as it dies.
#[derive(Clone, Copy)]
pub struct Squeak {
    pub t0: f64,
    pub f: f32,
    /// Where the pitch ends, as a multiple.
    pub end: f32,
    pub len: f32,
    pub pa: f32,
}

pub struct Press {
    pub key: u64,
    pub e: usize,
    from: [f32; WIDTHS],
    work: Work,
    t0: f64,
    /// Time the last report is spread over, and whether another is due right after it.
    span: f32,
    steady: bool,
    bumps: Vec<Bump>,
    /// What blows under way still have to give each mode, and when.
    kicks: Vec<(f64, [f32; TONES])>,
    squeak: Option<Squeak>,
    /// Phase of the squeak, and its unsteady strength.
    turn: (f32, f32),
    first: usize,
    dt: f64,
    a1: [f32; LANES],
    a2: [f32; LANES],
    a3: [f32; LANES],
    kl: [f32; LANES],
    s1: [f32; LANES],
    s2: [f32; LANES],
    lp: [[f32; LANES]; 2],
    shell: Bank<TONES>,
    ring: [f32; TONES],
    blow: [f32; TONES],
    /// How many of the modes are the person's own.
    own: usize,
    /// Below this the source is too small to move much air.
    floor: f32,
    dc: f32,
    peak: f32,
    rng: Rng,
}

impl Press {
    /// `shell` are the modes of what presses.
    pub fn new(key: u64, e: usize, floor: f32, shell: &[Tone], rng: Rng) -> Self {
        let mut p = Press {
            key,
            e,
            from: [0.0; WIDTHS],
            work: Work::none(),
            t0: 0.0,
            span: WINDOW as f32,
            steady: false,
            bumps: Vec::with_capacity(16),
            kicks: Vec::new(),
            squeak: None,
            turn: (0.0, 1.0),
            first: 0,
            dt: 0.0,
            a1: [0.0; LANES],
            a2: [0.0; LANES],
            a3: [0.0; LANES],
            kl: [0.0; LANES],
            s1: [0.0; LANES],
            s2: [0.0; LANES],
            lp: [[0.0; LANES]; 2],
            shell: Bank::new(),
            ring: [0.0; TONES],
            blow: [0.0; TONES],
            own: shell.len(),
            floor,
            dc: 0.0,
            peak: 0.0,
            rng,
        };
        p.fit(0, shell);
        p
    }
    fn fit(&mut self, from: usize, tones: &[Tone]) {
        for (i, m) in (from..TONES).zip(tones) {
            self.shell.set_mode(i, m.f, m.sigma);
            self.ring[i] = 2.0 * m.sigma * m.press;
            self.blow[i] = m.blow;
            self.shell.gain[i] = self.ring[i] * self.dt as f32;
        }
    }
    /// Comes down on a new spot: what it meets there answers from now on.
    pub fn on(&mut self, ground: &[Tone]) {
        self.fit(self.own, ground);
    }
    pub fn level(&self) -> f32 {
        self.peak + self.now_level(self.t0)
    }
    fn now_level(&self, t: f64) -> f32 {
        let u = self.along(t);
        (0..WIDTHS).map(|j| self.at(j, u)).fold(0.0, f32::max)
    }
    /// Spans since the last report.
    fn along(&self, t: f64) -> f32 {
        ((t - self.t0) as f32 / self.span).max(0.0)
    }
    fn at(&self, j: usize, u: f32) -> f32 {
        let l = self.work.level[j];
        if u < 1.0 {
            return self.from[j] + (l - self.from[j]) * u;
        }
        let u = if self.steady { (u - 0.5).max(1.0) } else { u };
        // Only the small patches creep. The large ones have landed for good.
        let (share, tau) = self.work.creep;
        let share = if j < 4 { 0.25 * share } else { share };
        let late = (u - 1.0) * self.span / tau;
        l * ((1.0 - share) * (2.0 - u).max(0.0) + share / (1.0 + late * late).powi(2))
    }
    /// The contact's work during the last `span` seconds, heard over as many that follow. Without a
    /// span it is a rate that goes on until the next report, however far off that is.
    pub fn report(&mut self, t: f64, work: Work, span: Option<f32>, rng: Rng) {
        let u = self.along(t);
        for j in 0..WIDTHS {
            self.from[j] = self.at(j, u);
        }
        let gap = (t - self.t0) as f32;
        self.steady = span.is_none();
        self.span = span.unwrap_or(if gap < 0.08 { gap.max(0.9 * self.span) } else { 0.02 }).max(1e-3);
        self.work = work;
        self.t0 = t;
        self.rng = rng;
    }
    pub fn land(&mut self, k: Bump) {
        if self.bumps.len() < 32 {
            self.bumps.push(k);
        }
    }
    /// A blow sets off each mode by its own share, and never twice the same. It takes as long as
    /// rubber or skin takes to flatten, or as a crumb takes to spring back.
    fn kick(&mut self, k: &Bump) {
        const STEPS: usize = 24;
        let long = if k.whole { 150e-6 } else { 60e-6 };
        let share: [f32; TONES] = std::array::from_fn(|i| {
            if i >= self.shell.used || !self.shell.audible(i) {
                return 0.0;
            }
            let near = (self.shell.f[i] / k.f).ln() / 0.55;
            let g = if k.whole { self.blow[i] } else { 0.6 * (self.shell.f[i] / 1000.0).clamp(0.2, 1.0) * (-near * near).exp() };
            k.pa * g * self.rng.spread(0.4) * if self.rng.next() & 1 == 0 { 1.0 } else { -1.0 }
        });
        let steps = ((long / self.dt) as usize).clamp(1, STEPS);
        for i in 0..steps {
            let u = (i as f32 + 0.5) / steps as f32;
            let part = if steps == 1 { 1.0 } else { (1.0 - (2.0 * PI * u).cos()) / steps as f32 };
            self.kicks.push((k.t + long * u as f64, share.map(|g| g * part)));
        }
    }
    pub fn squeak(&mut self, s: Squeak) {
        if self.squeak.is_none() {
            self.squeak = Some(s);
        }
    }
    fn sing(&mut self, b: &Block, out: &mut [f32]) {
        let Some(s) = self.squeak else { return };
        let dt = b.dt as f32;
        let (mut p, mut a) = self.turn;
        for (n, o) in out.iter_mut().enumerate() {
            let x = ((b.t - s.t0) as f32 + n as f32 * dt) / s.len;
            if !(0.0..1.0).contains(&x) {
                continue;
            }
            p += s.f * (1.0 + (s.end - 1.0) * x) * dt;
            if p >= 1.0 {
                p -= 1.0;
                a = 0.6 * a + 0.4 * self.rng.range(0.3, 1.7);
            }
            let w = 2.0 * PI * p;
            let wave = w.sin() + 0.4 * (2.0 * w + 0.7).sin() + 0.22 * (3.0 * w).sin();
            *o += s.pa * a * (12.0 * x).min(1.0) * (1.0 - x * x) * wave;
        }
        self.turn = (p, a);
        if b.end() > s.t0 + s.len as f64 {
            self.squeak = None;
        }
    }
    fn tune(&mut self, b: &Block) {
        if (b.dt - self.dt).abs() <= b.dt * 1e-6 {
            return;
        }
        self.dt = b.dt;
        let dt = b.dt as f32;
        let first = (0..WIDTHS - LANES).rev().find(|j| width(j + LANES - 1) < 0.36 * b.rate()).unwrap_or(0);
        if first != self.first {
            self.first = first;
            self.s1 = [0.0; LANES];
            self.s2 = [0.0; LANES];
            self.lp = [[0.0; LANES]; 2];
        }
        for i in 0..LANES {
            let f = width(first + i).min(0.40 * b.rate());
            let g = (PI * f * dt).tan();
            self.a1[i] = 1.0 / (1.0 + g * (g + 1.0 / Q));
            self.a2[i] = g * self.a1[i];
            self.a3[i] = g * self.a2[i];
            self.kl[i] = pole(2.0 * f, dt);
        }
        self.shell.tune(b.dt, true);
        for i in 0..TONES {
            self.shell.gain[i] = self.ring[i] * dt;
        }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        self.tune(b);
        self.sing(b, out);
        let dt = b.dt as f32;
        let mut x = [[0.0f32; LANES]; MAX_BLOCK];
        let (u0, u1) = (self.along(b.t), self.along(b.end()));
        let mut busy = !self.bumps.is_empty() || !self.kicks.is_empty();
        let mut hiss = [(0.0f32, 0.0f32); LANES];
        if u0 * self.span < 5.0 * self.work.creep.1 + 2.5 * self.span {
            busy = true;
            for i in 0..LANES {
                let j = self.first + i;
                let (l0, l1) = (self.at(j, u0), self.at(j, u1));
                if l0.max(l1) <= 1e-9 {
                    continue;
                }
                let f = width(j);
                // Pulses that overlap this much already sound like steady noise.
                let rate = self.work.rate[j].clamp(1.0, 0.6 * f);
                let mean = TAIL / (TAIL - 2.0) * (1.0 - LARGEST.powf(2.0 - TAIL));
                let fine = self.work.fine[j];
                // Unit rms out of the band for white noise in signed bytes.
                let h = 1.25 * (fine * Q / (PI * f * dt)).sqrt() / 73.9;
                hiss[i] = (l0 * h, (l1 - l0) * h / b.n as f32);
                if fine >= 1.0 {
                    continue;
                }
                let k = (1.0 - fine).sqrt() / (dt * (rate * PI * f / Q * 0.66 * mean).sqrt());
                let step = 1.0 / (rate * dt);
                let mut at = self.rng.expo() * step;
                while at < b.n as f32 {
                    let n = at as usize;
                    let u = self.rng.uni().max(1e-6).powf(-1.0 / TAIL).min(LARGEST);
                    let sign = if self.rng.next() & 1 == 0 { k } else { -k };
                    // A pulse falls between two classes as often as on one.
                    let w = self.rng.uni();
                    let l = (l0 + (l1 - l0) * at / b.n as f32) * u * sign;
                    x[n][i] += l * (1.0 - 0.45 * w);
                    if i + 1 < LANES {
                        x[n][i + 1] += l * 0.45 * w;
                    }
                    at += self.rng.expo() * step;
                }
            }
        }
        if hiss.iter().any(|h| h.0 + h.1 != 0.0) {
            for (n, v) in x[..b.n].iter_mut().enumerate() {
                let bits = (self.rng.next() as u64) << 32 | self.rng.next() as u64;
                for ((v, h), r) in v.iter_mut().zip(&hiss).zip(bits.to_le_bytes()) {
                    *v += (h.0 + h.1 * n as f32) * r as i8 as f32;
                }
            }
        }
        let end = b.end();
        if !self.bumps.is_empty() {
            let (due, later) = std::mem::take(&mut self.bumps).into_iter().partition(|k| k.t < end);
            self.bumps = later;
            for k in &due {
                let n = (((k.t - b.t) / b.dt).max(0.0) as usize).min(b.n - 1);
                let bare = k.pa * if k.whole { 0.35 } else { 0.8 };
                let place = (k.f / 64.0).max(1e-3).ln() / 2.2f32.ln() - self.first as f32;
                let i = place.floor();
                let w = place - i;
                for (i, g) in [(i as i32, 1.0 - w), (i as i32 + 1, w)] {
                    if (0..LANES as i32).contains(&i) {
                        let f = width(self.first + i as usize).min(0.40 * b.rate());
                        x[n][i as usize] += bare * g * Q * 2.1 / (2.0 * PI * f * dt);
                    }
                }
            }
            due.iter().for_each(|k| self.kick(k));
        }
        if !busy && self.peak < 1e-7 {
            return b.t < self.t0 + 0.5;
        }
        let mut dry = [0.0f32; MAX_BLOCK];
        let (a1, a2, a3, kl) = (self.a1, self.a2, self.a3, self.kl);
        let (mut s1, mut s2, mut lp) = (self.s1, self.s2, self.lp);
        let mut peak = 0.0f32;
        for n in 0..b.n {
            let v = &x[n];
            for i in 0..LANES {
                let v3 = v[i] - s2[i];
                let v1 = a1[i] * s1[i] + a2[i] * v3;
                let v2 = s2[i] + a2[i] * s1[i] + a3[i] * v3;
                s1[i] = 2.0 * v1 - s1[i];
                s2[i] = 2.0 * v2 - s2[i];
                lp[0][i] += kl[i] * (v1 / Q - lp[0][i]);
                lp[1][i] += kl[i] * (lp[0][i] - lp[1][i]);
            }
            let v = &lp[1];
            let y = v.iter().sum::<f32>();
            dry[n] = y;
            peak = peak.max(y.abs());
        }
        for z in s1.iter_mut().chain(s2.iter_mut()).chain(lp.iter_mut().flatten()) {
            if z.abs() < 1e-15 {
                *z = 0.0;
            }
        }
        (self.s1, self.s2, self.lp) = (s1, s2, lp);
        // Whatever lets go or lands does so on something, and that answers.
        let mut all = dry;
        let mut from = 0;
        if !self.kicks.is_empty() {
            self.kicks.sort_by(|p, q| p.0.total_cmp(&q.0));
            let due = self.kicks.partition_point(|k| k.0 < end);
            for (t, share) in self.kicks.drain(..due) {
                let n = (((t - b.t) / b.dt).max(0.0) as usize).min(b.n - 1).max(from);
                self.shell.drive(&dry[from..n], &mut all[from..n]);
                self.shell.kick(1.0, &share);
                from = n;
            }
        }
        self.shell.drive(&dry[from..b.n], &mut all[from..b.n]);
        let kh = pole(self.floor, dt);
        for (o, y) in out.iter_mut().zip(&all[..b.n]) {
            self.dc += kh * (y - self.dc);
            *o += y - self.dc;
        }
        self.peak = peak.max(self.shell.level());
        true
    }
}
