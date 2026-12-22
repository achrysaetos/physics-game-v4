//! Breath and the voice that escapes with it.
//!
//! Air through a throat, a nose and a mouth: turbulence shaped by the tube, and folds that
//! close on it only when the body is struck or in pain. The simulation gives the flow; depth
//! decides nose or mouth, how far the jaw drops and how loud the turbulence is.

use super::law;
use crate::dsp::*;
use std::f32::consts::PI;

const PARTS: usize = 10;

/// Resonances of the airway heard through turbulence: frequency, bandwidth, share. Fitted to
/// the fine spectra of two recorded men, one at rest and one after a run; it is these narrow
/// resonances, 200 Hz wide, that tell a breath from the sea. Signs alternate so that
/// neighbors do not cancel.
type Tube = [(f32, f32, f32); PARTS];
const CALM_IN: Tube = [(160.0, 90.0, 0.10), (459.0, 217.0, -0.44), (1073.0, 151.0, 0.28), (1405.0, 153.0, -0.29), (1790.0, 174.0, 0.41), (2777.0, 700.0, -0.61), (3765.0, 362.0, 0.49), (4480.0, 519.0, -0.30), (5869.0, 556.0, 0.26), (8685.0, 2512.0, -0.12)];
const CALM_OUT: Tube = [(241.0, 427.0, 0.25), (513.0, 264.0, -0.58), (1101.0, 178.0, 0.15), (1456.0, 202.0, -0.26), (1664.0, 282.0, 0.34), (2690.0, 644.0, -0.58), (3948.0, 330.0, 0.44), (4636.0, 660.0, -0.38), (6287.0, 857.0, 0.46), (9342.0, 4261.0, -0.37)];
const HARD_IN: Tube = [(290.0, 174.0, 0.38), (542.0, 429.0, -0.45), (1016.0, 241.0, 0.40), (1295.0, 232.0, -0.44), (1699.0, 178.0, 0.56), (2499.0, 296.0, -0.55), (3773.0, 974.0, 0.52), (4552.0, 582.0, -0.37), (5456.0, 886.0, 0.12), (9198.0, 4564.0, -0.02)];
const HARD_OUT: Tube = [(240.0, 307.0, 0.25), (589.0, 163.0, -0.36), (1073.0, 347.0, 0.17), (1509.0, 171.0, -0.37), (1541.0, 378.0, 0.75), (1935.0, 348.0, -0.97), (3368.0, 277.0, 0.48), (5020.0, 461.0, -0.11), (6423.0, 441.0, 0.04), (11_088.0, 3174.0, -0.02)];

/// Something forced out through the folds.
#[derive(Clone, Copy)]
pub struct Cry {
    pub t0: f64,
    pub len: f32,
    /// Share of it that is air before the folds close.
    pub lead: f32,
    /// Highest pitch as a multiple of the resting voice, and where it ends.
    pub top: f32,
    pub end: f32,
    /// How hard the folds are pressed together, 0 a sigh to 1 a cry.
    pub hard: f32,
    /// How far the jaw drops, 0 through closed lips to 1.
    pub open: f32,
    /// Level in pascal at one metre.
    pub pa: f32,
}

/// Air driven out by a blow: peak in L/s and how long the ribs take to spring back.
#[derive(Clone, Copy)]
struct Gust {
    t0: f64,
    flow: f32,
    tau: f32,
}

pub struct Breath {
    pub key: u64,
    pub e: usize,
    size: f32,
    base: f32,
    pub goal: [f32; 4],
    now: [f32; 4],
    pub heard: f64,
    pub raw: bool,
    /// Nobody left to cry out.
    pub gone: bool,
    /// Deepest flow of late, L/s.
    depth: f32,
    out: bool,
    air: [Svf; PARTS],
    amp: [f32; PARTS],
    /// What sets this throat apart from others, and this breath from the last.
    own: [f32; PARTS],
    lean: [f32; PARTS],
    lean_goal: [f32; PARTS],
    gust: Gust,
    cry: Option<Cry>,
    then: Option<Cry>,
    tract: [Svf; 5],
    teeth: Svf,
    phase: f32,
    wobble: f32,
    size_of: f32,
    twin: bool,
    pair: f32,
    drift: f32,
    /// The voice jumping to another register.
    crack: f32,
    tilt: [f32; 2],
    level: f32,
    asp: f32,
    shiver: [f32; 2],
    shiver_goal: f32,
    catch: f32,
    catch_goal: f32,
    bubbles: Bank<8>,
    rise: [f32; 8],
    /// A film of fluid bursting, heard through the same airway.
    pop: f32,
    gurgle: f32,
    gurgle_goal: f32,
    rng: Rng,
}

impl Breath {
    pub fn new(key: u64, e: usize, size: f32, female: bool, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        // Longer folds sit in longer necks, and nobody's voice follows from height alone.
        let base = if female { 200.0 } else { 108.0 } * (1.75 / size).powf(1.2) * rng.range(0.9, 1.12);
        let own = [0; PARTS].map(|_| rng.gauss().clamp(-2.0, 2.0));
        Breath {
            key,
            e,
            size: if female { size * 0.93 } else { size },
            base,
            goal: [0.0; 4],
            now: [0.0; 4],
            heard: -10.0,
            raw: false,
            gone: false,
            depth: 0.3,
            out: false,
            air: [Svf::default(); PARTS],
            amp: [0.0; PARTS],
            own,
            lean: [0.0; PARTS],
            lean_goal: [0.0; PARTS],
            gust: Gust { t0: -10.0, flow: 0.0, tau: 0.05 },
            cry: None,
            then: None,
            tract: [Svf::default(); 5],
            teeth: Svf::default(),
            phase: 0.0,
            wobble: 0.0,
            size_of: 1.0,
            twin: false,
            pair: 1.0,
            drift: 0.0,
            crack: 1.0,
            tilt: [0.0; 2],
            level: 0.0,
            asp: 0.0,
            shiver: [0.0; 2],
            shiver_goal: 0.0,
            catch: 0.0,
            catch_goal: 0.0,
            bubbles: Bank::new(),
            rise: [0.0; 8],
            pop: 0.0,
            gurgle: 0.0,
            gurgle_goal: 0.0,
            rng,
        }
    }
    /// The chest is struck: air leaves at `flow` L/s, and the folds may catch it.
    pub fn struck(&mut self, t: f64, flow: f32, tau: f32, cry: Option<Cry>) {
        self.gust = Gust { t0: t, flow, tau };
        if cry.is_some() {
            self.cry(cry);
        }
    }
    pub fn cry(&mut self, cry: Option<Cry>) {
        if self.gone {
            return;
        }
        if self.cry.is_some_and(|c| cry.is_some_and(|n| n.t0 > c.t0 + 0.5 * c.len as f64)) {
            self.then = cry;
        } else {
            self.cry = cry;
        }
    }
    pub fn quiet(&self, t: f64) -> bool {
        self.cry.is_none() && self.then.is_none() && t - self.gust.t0 > 0.6
    }

    /// Turns of a breath: which way it goes, what the mouth does, whether pain speaks.
    fn turn(&mut self, t: f64) {
        for g in &mut self.lean_goal {
            *g = 0.6 * *g + 0.8 * self.rng.gauss().clamp(-2.0, 2.0);
        }
        let [flow, effort, pain, _] = self.goal;
        self.out = flow > 0.0;
        if self.out && !self.gone && pain > 0.25 && self.quiet(t) && self.rng.uni() < 0.75 * pain {
            // A breath let go over sore ribs: short, low, more air than tone.
            let len = self.rng.range(0.16, 0.5);
            let pa = 0.004 * (1.0 + 2.0 * pain * self.rng.uni()) * (1.0 + effort);
            let (top, open) = (self.rng.range(0.95, 1.25) + 0.3 * pain, self.rng.range(0.05, 0.5));
            self.cry = Some(Cry { t0: t + self.rng.range(0.02, 0.2) as f64, len, lead: self.rng.range(0.1, 0.4), top, end: 0.78, hard: 0.25 * self.rng.uni() + 0.2 * pain, open, pa });
        }
    }

    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let span = dt * b.n as f32;
        if b.t - self.heard > 0.12 {
            self.goal[0] = 0.0;
        }
        let k = 1.0 - (-span / 0.012).exp();
        for i in 0..4 {
            self.now[i] += k * (self.goal[i] - self.now[i]);
        }
        let [mut flow, effort, pain, wet] = self.now;
        if (self.goal[0] > 0.03 && !self.out) || (self.goal[0] < -0.03 && self.out) {
            self.turn(b.t);
        }
        let since = ((b.t - self.gust.t0).max(0.0) as f32 / self.gust.tau).min(20.0);
        if b.t >= self.gust.t0 {
            flow += self.gust.flow * since * (1.0 - since).exp();
        }
        self.unsteady(span, effort, pain);
        flow *= (1.0 + self.shiver[1] * (0.25 * effort * pain + 0.9 * pain * pain)).max(0.1) * (1.0 - 0.9 * self.catch);

        let u = flow.abs();
        let going_out = flow > 0.0;
        self.depth = (self.depth * (-span / 2.5).exp()).max(u).max(0.05);
        let open = (effort * 1.5 - 0.15 + pain * 0.8 + (self.depth - 0.7).max(0.0)).clamp(0.0, 1.0);
        self.shape(b, span, going_out, open, (u / self.depth).clamp(0.02, 1.3));
        // 25 dB SPL at rest and about 52 dB panting, at one metre.
        let hiss = 0.8e-3 * self.depth.powf(1.75) * (u / self.depth) * (1.0 + 0.4 * pain) * if going_out { 0.8 + 0.6 * open } else { 1.0 - 0.15 * open };
        let deep = 0.8e-3 * self.depth.powf(1.75);
        let speaks = self.voice_now(b.t);
        let loud = if self.raw { 1.0 } else { law((3.0 * deep).max(0.03).max(2.0 * speaks.map_or(0.0, |c| c.0.pa))) };
        self.wet(b, span, u, wet, loud, out);

        let (mut f0, mut pa, mut hard) = (self.base, 0.0, 0.0);
        let mut noise = 0.0;
        if let Some((c, x)) = speaks {
            // Air first, then the folds catch it.
            let y = ((x - c.lead) / (1.0 - c.lead)).max(0.0);
            let rise = 0.32 - 0.22 * c.hard;
            let swell = if y < rise { 0.5 - 0.5 * (PI * y / rise).cos() } else { (0.5 + 0.5 * (PI * (y - rise) / (1.0 - rise)).cos()).powf(1.3) };
            let blown = if x < c.lead { 0.5 - 0.5 * (PI * x / c.lead).cos() } else { 0.4 + 0.6 * swell };
            let x = y;
            let bend = if x < 0.28 { 0.72 + 0.28 * (0.5 * PI * x / 0.28).sin() } else { 1.0 - (1.0 - c.end / c.top) * ((x - 0.28) / 0.72).powf(0.8) };
            f0 = self.base * c.top * bend;
            pa = c.pa * swell;
            hard = c.hard;
            noise = c.pa * (1.3 - 0.6 * hard) * blown;
            let jaw = c.open * (0.4 + 0.6 * blown);
            let k = 1.75 / self.size;
            let lip = 1.0 - 0.35 * (1.0 - jaw).powi(3);
            for (i, (f, bw)) in [(300.0 + 440.0 * jaw, 90.0 + 60.0 * jaw), ((1180.0 + 200.0 * jaw) * lip, 110.0), (2450.0, 130.0), (3400.0, 170.0), (4700.0, 240.0)].into_iter().enumerate() {
                let f = f * k * (1.0 + 0.03 * self.lean[i]);
                self.tract[i].set(f.min(b.top()), f / bw, dt);
            }
        }
        let kv = 1.0 - (-dt / 0.006).exp();
        // Folds pressed together shut with a snap, which rings the upper resonances.
        let (dull, snap) = (pole(900.0, dt), 8.0 * hard * hard);
        let kt = pole(9000f32.min(b.top()), dt);
        let ks = 1.0 - (-dt / 0.007).exp();
        let kp = 1.0 - (-dt / 0.0016).exp();
        let voiced = pa + noise > 0.0 || self.level + self.asp > 1e-7;
        let turb = hiss * loud;
        let hiss_f = 6500f32.min(0.5 * b.top());
        self.teeth.set(hiss_f, 0.7, dt);
        let sharp = 0.16 * band_noise_amp(hiss_f, 0.7, b.rate());
        let whisper = band_noise_amp(2500.0, 0.35, b.rate());
        for o in out.iter_mut() {
            self.gurgle += ks * (self.gurgle_goal - self.gurgle);
            let white = self.rng.white();
            let mut part = 1.0;
            let mut y = 0.0;
            if voiced {
                self.level += kv * (pa * loud - self.level);
                self.asp += if noise * loud > self.asp { kv } else { kv * 0.12 } * (noise * loud - self.asp);
                self.phase += f0 * self.crack * (1.0 + self.wobble) * dt;
                if self.phase >= 1.0 {
                    self.cycle(hard, pain);
                }
                // Folds open for part of the cycle, then shut faster than they opened.
                let oq = 0.80 - 0.42 * hard;
                let u = self.phase / oq;
                let (flow, slope) = if u < 1.0 { (6.75 * u * u * (1.0 - u), 6.75 * (2.0 * u - 3.0 * u * u)) } else { (0.0, 0.0) };
                part = 0.5 + 0.9 * flow;
                self.tilt[0] += kt * (slope * self.size_of - self.tilt[0]);
                self.tilt[1] += dull * (self.tilt[0] - self.tilt[1]);
                let folds = self.tilt[1] + snap * (self.tilt[0] - self.tilt[1]);
                y = 0.3 * folds * self.level + 0.07 * white * whisper * self.asp * (0.25 + flow);
                for r in &mut self.tract {
                    y = r.low(y);
                }
                y += self.teeth.band(white * sharp * self.asp * part);
            }
            self.pop -= kp * self.pop;
            let w = white * (turb * (1.0 - 0.8 * self.gurgle) + self.pop + 0.3 * self.asp) * part;
            for i in 0..PARTS {
                y += self.air[i].band(w * self.amp[i]);
            }
            *o += y;
        }
        if self.phase < 1e-20 {
            self.phase = 0.0;
        }
        b.t - self.heard < 6.0 || !self.quiet(b.t)
    }

    /// The cry under way and how far through it is, 0 to 1.
    fn voice_now(&mut self, t: f64) -> Option<(Cry, f32)> {
        if self.cry.is_some_and(|c| t > c.t0 + c.len as f64) {
            self.cry = self.then.take();
        }
        self.cry.filter(|c| t >= c.t0).map(|c| (c, ((t - c.t0) / c.len as f64) as f32))
    }

    /// One turn of the folds: no two alike, and under strain every other one weaker.
    fn cycle(&mut self, hard: f32, pain: f32) {
        self.phase -= self.phase.floor();
        let rough = 0.5 + 0.7 * hard + 0.4 * pain;
        self.drift = 0.93 * self.drift + self.rng.gauss().clamp(-2.0, 2.0) * 0.010 * rough;
        self.wobble = self.drift + self.rng.gauss().clamp(-2.5, 2.5) * 0.022 * rough;
        if self.rng.uni() < 0.10 {
            self.pair = if self.rng.uni() < rough * 0.7 { self.rng.range(0.35, 0.85) } else { 1.0 };
        }
        if self.rng.uni() < 0.06 * rough {
            self.crack = if self.crack != 1.0 { 1.0 } else { self.rng.log_range(0.6, 1.7) };
        }
        self.twin = !self.twin;
        self.size_of = self.rng.spread(0.16 * rough) * if self.twin { self.pair } else { 1.0 };
    }

    /// Slow tremor of a frightened or hurt chest, and the throat shutting on it.
    fn unsteady(&mut self, span: f32, effort: f32, pain: f32) {
        let k = 1.0 - (-span / 0.035).exp();
        if self.rng.uni() < 11.0 * span {
            self.shiver_goal = self.rng.gauss().clamp(-1.6, 1.6);
        }
        self.shiver[0] += k * (self.shiver_goal - self.shiver[0]);
        self.shiver[1] += k * (self.shiver[0] - self.shiver[1]);
        if self.catch_goal > 0.0 {
            if self.rng.uni() < span / 0.07 {
                self.catch_goal = 0.0;
            }
        } else if self.rng.uni() < (1.1 * pain - 0.2).max(0.0) * (1.0 + effort) * span {
            self.catch_goal = 1.0;
        }
        self.catch += (1.0 - (-span / 0.012).exp()) * (self.catch_goal - self.catch);
    }

    fn shape(&mut self, b: &Block, span: f32, going_out: bool, open: f32, push: f32) {
        let dt = b.dt as f32;
        let k = 1.75 / self.size;
        let ease = 1.0 - (-span / 0.15).exp();
        let (calm, labored) = if going_out { (&CALM_OUT, &HARD_OUT) } else { (&CALM_IN, &HARD_IN) };
        for i in 0..PARTS {
            self.lean[i] += ease * (self.lean_goal[i] - self.lean[i]);
            let (n, m) = (calm[i], labored[i]);
            let own = self.own[i] + 0.35 * self.lean[i];
            let mix = |a: f32, b: f32| a + (b - a) * open;
            let f = (mix(n.0, m.0) * k * (1.0 + 0.05 * own)).min(b.top());
            let q = (f / mix(n.1, m.1)).max(0.5);
            self.air[i].set(f, q, dt);
            // Openings move gradually, so their shares glide.
            // Faster air hisses higher.
            let g = mix(n.2, m.2) * (0.3 * (self.own[PARTS - 1 - i] + 0.35 * self.lean[PARTS - 1 - i])).exp() * push.powf(0.07 * i as f32) * band_noise_amp(f, q, b.rate());
            self.amp[i] = if self.amp[i] == 0.0 { g } else { self.amp[i] + ease * (g - self.amp[i]) };
        }
    }

    /// Air through fluid: bubbles that climb in pitch as they shrink to the surface.
    fn wet(&mut self, b: &Block, span: f32, u: f32, wet: f32, loud: f32, out: &mut [f32]) {
        self.bubbles.tune(b.dt, false);
        let push = (u / 0.6).min(2.0);
        if wet > 0.03 && u > 0.05 {
            if self.rng.uni() < 60.0 * wet * push * span {
                let i = (self.rng.next() % 8) as usize;
                let (f, long) = (self.rng.log_range(250.0, 1000.0), self.rng.log_range(0.015, 0.09));
                let size = (wet * push).sqrt() * self.rng.spread(0.8) * loud;
                self.bubbles.set_mode(i, f, 6.9 / long);
                self.rise[i] = self.rng.range(0.3, 1.0) / long;
                self.bubbles.im[i] = 0.0;
                self.bubbles.re[i] = 0.0011 * size;
                self.pop += 0.0035 * size * self.rng.uni().powi(2);
            }
            if self.rng.uni() < 28.0 * span {
                self.gurgle_goal = (self.rng.uni() * 1.6 - 0.3).clamp(0.0, 1.0) * wet.sqrt();
            }
        } else {
            self.gurgle_goal = 0.0;
        }
        for i in 0..self.bubbles.used {
            if self.bubbles.re[i].abs() + self.bubbles.im[i].abs() > 1e-9 {
                let f = self.bubbles.f[i] * (self.rise[i] * span).exp();
                self.bubbles.set_mode(i, f.min(4000.0), self.bubbles.sigma[i]);
            }
        }
        let zero = [0.0f32; MAX_BLOCK];
        self.bubbles.drive(&zero[..b.n], out);
        self.bubbles.level();
    }
}
