//! Breath and the voice that escapes with it.
//!
//! Air through a throat, a nose and a mouth: turbulence shaped by the tube, and folds that
//! close on it only when the body is struck or in pain. The simulation gives the flow; depth
//! decides nose or mouth, how far the jaw drops and how loud the turbulence is.

use super::law;
use crate::dsp::*;
use std::f32::consts::PI;

const PARTS: usize = 12;

/// Resonances of the airway heard through turbulence: frequency, bandwidth, share. Fitted to
/// the fine spectra of two recorded men, one at rest and one after a run; it is these narrow
/// resonances, 200 Hz wide, that tell a breath from the sea. Signs alternate so that
/// neighbors do not cancel.
type Tube = [(f32, f32, f32); PARTS];
const CALM_IN: Tube = [
    (160.0, 90.0, 0.10), (459.0, 217.0, -0.44), (1073.0, 151.0, 0.28), (1405.0, 153.0, -0.29), (1790.0, 174.0, 0.41),
    (2777.0, 700.0, -0.61), (3765.0, 362.0, 0.49), (4480.0, 519.0, -0.30), (5869.0, 700.0, 0.25),
    (7250.0, 1300.0, -0.34), (9000.0, 2000.0, 0.20), (12_200.0, 3800.0, -0.10),
];
const CALM_OUT: Tube = [
    (241.0, 427.0, 0.25), (513.0, 264.0, -0.58), (1101.0, 178.0, 0.15), (1456.0, 202.0, -0.26), (1664.0, 282.0, 0.34),
    (2690.0, 644.0, -0.58), (3948.0, 330.0, 0.44), (4636.0, 660.0, -0.38), (6287.0, 857.0, 0.44),
    (7600.0, 1400.0, -0.52), (9700.0, 2400.0, 0.30), (12_800.0, 4000.0, -0.18),
];
const HARD_IN: Tube = [
    (290.0, 174.0, 0.38), (542.0, 429.0, -0.45), (1016.0, 241.0, 0.40), (1295.0, 232.0, -0.44), (1699.0, 178.0, 0.56),
    (2499.0, 296.0, -0.55), (3773.0, 974.0, 0.52), (4552.0, 582.0, -0.37), (5456.0, 886.0, 0.16),
    (7200.0, 1500.0, -0.22), (9200.0, 2600.0, 0.13), (12_000.0, 4000.0, -0.06),
];
const HARD_OUT: Tube = [
    (240.0, 307.0, 0.25), (589.0, 163.0, -0.36), (1073.0, 347.0, 0.17), (1509.0, 171.0, -0.37), (1541.0, 378.0, 0.75),
    (1935.0, 348.0, -0.97), (3368.0, 277.0, 0.48), (5020.0, 461.0, -0.11), (6423.0, 700.0, 0.09),
    (7900.0, 1700.0, -0.13), (10_200.0, 3000.0, 0.08), (12_800.0, 4000.0, -0.035),
];

/// The resonances side by side, so that they turn together: `Svf::band` many abreast.
#[derive(Clone, Copy, Default)]
struct Airway {
    a1: [f32; PARTS],
    a2: [f32; PARTS],
    a3: [f32; PARTS],
    k: [f32; PARTS],
    s1: [f32; PARTS],
    s2: [f32; PARTS],
}

impl Airway {
    fn set(&mut self, i: usize, f: f32, q: f32, dt: f32) {
        let g = (PI * (f * dt).min(0.46)).tan();
        self.k[i] = 1.0 / q;
        self.a1[i] = 1.0 / (1.0 + g * (g + self.k[i]));
        self.a2[i] = g * self.a1[i];
        self.a3[i] = g * self.a2[i];
    }
    #[inline(always)]
    fn pass(&mut self, x: f32, amp: &[f32; PARTS]) -> f32 {
        let mut y = [0.0f32; PARTS];
        for i in 0..PARTS {
            let v3 = x * amp[i] - self.s2[i];
            let v1 = self.a1[i] * self.s1[i] + self.a2[i] * v3;
            let v2 = self.s2[i] + self.a2[i] * self.s1[i] + self.a3[i] * v3;
            self.s1[i] = 2.0 * v1 - self.s1[i];
            self.s2[i] = 2.0 * v2 - self.s2[i];
            y[i] = v1 * self.k[i];
        }
        let mut four = [0.0f32; 4];
        for y in y.chunks_exact(4) {
            for (f, y) in four.iter_mut().zip(y) {
                *f += y;
            }
        }
        four.iter().sum()
    }
}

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
    air: Airway,
    amp: [f32; PARTS],
    /// What sets this throat apart from others, and this breath from the last.
    own: [f32; PARTS],
    lean: [f32; PARTS],
    lean_goal: [f32; PARTS],
    /// Eddies: how far the whole and each resonance stand off their mean just now, in nepers.
    gustiness: f32,
    stir: [f32; PARTS],
    /// The throat between two breaths: when it opens again, and how far open it is.
    opens: f64,
    turned: f64,
    ajar: f32,
    /// How far the folds have closed on the air of a cry.
    shut: f32,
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
    pub rng: Rng,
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
            air: Airway::default(),
            amp: [0.0; PARTS],
            own,
            lean: [0.0; PARTS],
            lean_goal: [0.0; PARTS],
            gustiness: 0.0,
            stir: [0.0; PARTS],
            opens: -10.0,
            turned: -10.0,
            ajar: 1.0,
            shut: 0.0,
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
        let Some(new) = cry.filter(|_| !self.gone) else { return };
        // One that comes late in another waits for it.
        if self.cry.is_some_and(|c| new.t0 > c.t0 + 0.5 * c.len as f64) {
            self.then = cry;
        } else {
            self.cry = cry;
        }
    }
    /// Whether the air is about to go the other way.
    pub fn turns(&self) -> bool {
        (self.goal[0] > 0.03 && !self.out) || (self.goal[0] < -0.03 && self.out)
    }
    fn quiet(&self, t: f64) -> bool {
        self.cry.is_none() && self.then.is_none() && t - self.gust.t0 > 0.6
    }

    /// Turns of a breath: which way it goes, what the mouth does, whether pain speaks.
    fn turn(&mut self, t: f64) {
        for g in &mut self.lean_goal {
            *g = 0.6 * *g + 0.8 * self.rng.gauss().clamp(-2.0, 2.0);
        }
        let [flow, effort, pain, _] = self.goal;
        // Nobody turns from one breath to the next without a rest, and no two rests are the same.
        // Who pants hardly rests.
        let rest = self.rng.log_range(0.06, 0.24) * (1.4 - 0.5 * effort);
        self.opens = t + (rest as f64).min(0.25 * (t - self.turned));
        self.turned = t;
        self.out = flow > 0.0;
        if self.out && !self.gone && pain > 0.25 && self.quiet(t) && self.rng.uni() < 0.75 * pain {
            // A breath let go over sore ribs: short, low, more air than tone.
            let len = self.rng.range(0.16, 0.5);
            let pa = 0.004 * (1.0 + 2.0 * pain * self.rng.uni()) * (1.0 + effort);
            let (top, open) = (self.rng.range(0.95, 1.25) + 0.3 * pain, self.rng.range(0.05, 0.5));
            let (t0, lead) = (t + self.rng.range(0.02, 0.2) as f64, self.rng.range(0.1, 0.4));
            let hard = 0.25 * self.rng.uni() + 0.2 * pain;
            self.cry = Some(Cry { t0, len, lead, top, end: 0.78, hard, open, pa });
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
        if self.turns() {
            self.turn(b.t);
        }
        let since = ((b.t - self.gust.t0).max(0.0) as f32 / self.gust.tau).min(20.0);
        if b.t >= self.gust.t0 {
            flow += self.gust.flow * since * (1.0 - since).exp();
        }
        self.unsteady(span, effort, pain);
        self.eddy(b, span);
        flow *= (1.0 + self.shiver[1] * (0.25 * effort * pain + 0.9 * pain * pain)).max(0.1) * (1.0 - 0.9 * self.catch);

        let u = flow.abs();
        let going_out = flow > 0.0;
        self.depth = (self.depth * (-span / 2.5).exp()).max(u).max(0.05);
        let open = (effort * 1.5 - 0.15 + pain * 0.8 + (self.depth - 0.7).max(0.0)).clamp(0.0, 1.0);
        self.shape(b, span, going_out, open, (u / self.depth).clamp(0.02, 1.3));
        // 25 dB SPL at rest and about 52 dB panting, at one metre.
        let hiss = 0.6e-3 * self.depth.powf(1.75) * (u / self.depth) * self.ajar * self.gustiness.exp() * (1.0 + 0.4 * pain) * if going_out { 0.8 + 0.6 * open } else { 1.0 - 0.15 * open };
        let deep = 0.6e-3 * self.depth.powf(1.75);
        let speaks = self.voice_now(b.t);
        let loud = if self.raw { 1.0 } else { law((3.0 * deep).max(0.03).max(2.0 * speaks.map_or(0.0, |c| c.0.pa))) };
        self.wet(b, span, u, wet, loud, out);

        let (mut f0, mut pa, mut hard) = (self.base, 0.0, 0.0);
        let mut noise = 0.0;
        let mut held = 0.0;
        if let Some((c, x)) = speaks {
            // Air first, then the folds catch it.
            let y = ((x - c.lead) / (1.0 - c.lead)).max(0.0);
            let rise = 0.32 - 0.22 * c.hard;
            let swell = if y < rise { 0.5 - 0.5 * (PI * y / rise).cos() } else { (0.5 + 0.5 * (PI * (y - rise) / (1.0 - rise)).cos()).powf(1.3) };
            let blown = if x < c.lead { 0.3 - 0.3 * (PI * x / c.lead).cos() } else { 0.1 + 0.9 * swell + (0.5 - 0.9 * swell).max(0.0) * (1.0 - y / rise).max(0.0) };
            // What air gets past is what the folds let through, so it swells and dies with the voice.
            held = if x < c.lead { 0.0 } else { 0.85 - 0.6 * swell };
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
        self.shut += (1.0 - (-span / 0.015).exp()) * (held - self.shut);
        let kv = 1.0 - (-dt / 0.006).exp();
        // Folds pressed together shut with a snap, which rings the upper resonances.
        let (dull, snap) = (pole(900.0, dt), 8.0 * hard * hard);
        let kt = pole(9000f32.min(b.top()), dt);
        let ks = 1.0 - (-dt / 0.007).exp();
        let kp = 1.0 - (-dt / 0.0016).exp();
        let voiced = pa + noise > 0.0 || self.level + self.asp > 1e-7;
        let turb = hiss * loud * (1.0 - self.shut);
        let hiss_f = 6500f32.min(0.5 * b.top());
        self.teeth.set(hiss_f, 0.7, dt);
        let sharp = 0.16 * band_noise_amp(hiss_f, 0.7, b.rate());
        let whisper = band_noise_amp(2500.0, 0.35, b.rate());
        let amp: [f32; PARTS] = std::array::from_fn(|i| self.amp[i] * self.stir[i].exp());
        let mut air = self.air;
        for o in out.iter_mut() {
            self.gurgle += ks * (self.gurgle_goal - self.gurgle);
            let white = self.rng.white();
            let mut part = 1.0;
            let mut y = 0.0;
            if voiced {
                self.level += kv * (pa * loud - self.level);
                self.asp += if noise * loud > self.asp { kv } else { kv * 0.35 } * (noise * loud - self.asp);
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
            y += air.pass(w, &amp);
            *o += y;
        }
        self.air = air;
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
        self.drift = 0.93 * self.drift + self.rng.gauss().clamp(-2.0, 2.0) * 0.016 * rough;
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

    /// Air that breaks up: the noise flutters as a whole and in each resonance, and the mouth
    /// moves while it passes.
    fn eddy(&mut self, b: &Block, span: f32) {
        let mut wander = |x: &mut f32, tau: f32, sd: f32| {
            let k = (span / tau).min(1.0);
            *x += -k * *x + sd * (2.0 * k).sqrt() * self.rng.gauss();
        };
        wander(&mut self.gustiness, 0.035, 0.22);
        for s in &mut self.stir {
            wander(s, 0.06, 0.2);
        }
        if self.rng.uni() < 2.5 * span {
            for g in &mut self.lean_goal {
                *g = 0.85 * *g + 0.5 * self.rng.gauss().clamp(-2.0, 2.0);
            }
        }
        // A blow does not wait for the throat.
        let open = b.t >= self.opens || b.t - self.gust.t0 < 0.4 && b.t >= self.gust.t0;
        self.ajar += (1.0 - (-span / if open { 0.03 } else { 0.012 }).exp()) * (if open { 1.0 } else { 0.0 } - self.ajar);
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
            let own = self.own[i] + 0.8 * self.lean[i];
            let mix = |a: f32, b: f32| a + (b - a) * open;
            let f = (mix(n.0, m.0) * k * (1.0 + 0.045 * own)).min(b.top());
            let q = (f / mix(n.1, m.1)).max(0.5);
            self.air.set(i, f, q, dt);
            let share = mix(n.2, m.2) * (0.3 * (self.own[PARTS - 1 - i] + 1.1 * self.lean[PARTS - 1 - i])).exp();
            // Faster air hisses higher.
            let g = share * push.powf(0.07 * i as f32) * band_noise_amp(f, q, b.rate());
            // Openings move gradually, so their shares glide.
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
