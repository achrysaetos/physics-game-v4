//! Solid things that ring.

use crate::contact::Pulse;
use crate::dsp::*;
use super::law;
use crate::objects::What;
use std::f32::consts::PI;
use std::rc::Rc;

pub const MODES: usize = 64;
const LANES: usize = MODES / 8;
const BANDS: usize = 6;

#[derive(Clone, Copy, Default)]
pub struct Mode {
    pub f: f32,
    pub sigma: f32,
    /// Pressure at one metre per unit of the mode's speed.
    pub gain: f32,
}

/// Modes too close together to tell apart, as noise that dies away.
#[derive(Clone, Copy, Default)]
pub struct Hum {
    pub f: f32,
    pub sigma: f32,
    /// Rms pressure per newton second of a tap without length.
    pub gain: f32,
}

/// One touch: a force that drives each mode by its own weight.
#[derive(Clone)]
pub struct Push {
    pub t0: f64,
    pub pulse: Pulse,
    /// Per mode, in the order they were given to `Body::new`: speed of the mode per newton second.
    pub weight: Vec<f32>,
    /// Pressure per newton, from the ground giving way.
    pub direct: f32,
    pub thrown: Thrown,
    /// What the touch leaves of a ring already there.
    pub spares: f32,
}

/// A thing thrown back as a whole pushes the air on one side and pulls it on the other.
#[derive(Clone, Copy, Default)]
pub struct Thrown {
    /// Pressure at one metre per newton a second.
    pub gain: f32,
    /// Time sound takes over the radius of a ball of its size: the air slips round the thing for anything slower.
    pub tau: f32,
}

impl Push {
    /// Until the force is over and the air round the thing has settled.
    fn lasts(&self) -> f64 {
        (self.pulse.length() + 8.0 * self.thrown.tau) as f64
    }
}

#[derive(Clone, Copy, Default)]
struct Lane {
    re: [f32; 8],
    im: [f32; 8],
    pr: [f32; 8],
    pi: [f32; 8],
    out: [f32; 8],
    gain: [f32; 8],
}

impl Lane {
    /// What the modes show of the same push at every step. The air hears a surface speed up, not where it stands, so this has
    /// to come off again: a mode much faster than the push stays silent.
    fn still(&self, weight: &[f32]) -> f32 {
        (0..weight.len()).map(|k| weight[k] * self.out[k] * self.pi[k] / ((1.0 - self.pr[k]).powi(2) + self.pi[k] * self.pi[k]).max(1e-12)).sum()
    }
}

#[derive(Clone, Copy, Default)]
struct Band {
    hum: Hum,
    svf: Svf,
    amp: f32,
    /// What the last touch still has to give, and over how long.
    due: f32,
    over: f32,
}

type Lanes = [f32; 8];

#[derive(Clone, Copy)]
struct Kick {
    lanes: [Lanes; LANES],
    /// Lanes that ring from it.
    count: usize,
    still: f32,
}

/// Knocks of a rub within one block, and what each lane takes of them.
struct Drive {
    hits: [f32; MAX_BLOCK],
    kick: [Lanes; LANES],
}

/// Level at which a body has rung out: 100 dB under the loudest the output can carry.
const QUIET: f32 = 1e-5;

/// Share of the loudness of a body below which a lane need not be turned: 50 dB down.
const LEAST: f32 = 3e-3;

/// Rubbing or rolling: many small knocks. Everything here is as strong as it is; the body finds one gain for all of it.
#[derive(Clone, Default)]
pub struct Rubbing {
    pub from: f64,
    pub until: f64,
    /// Knocks per second and the impulse of a middling one, N s.
    pub rate: f32,
    pub j: f32,
    /// How long a knock lasts and how long it takes to come on, s.
    pub contact: [f32; 2],
    /// Speed of the knocks for which `contact` was worked out, m/s.
    pub up: f32,
    /// Turns per second of what rolls, or zero.
    pub spin: f32,
    pub direct: f32,
    pub weight: Vec<f32>,
    /// What presses the thing down, in its own weights.
    pub press: f32,
    /// Friction that is lost once a foot slips, N, on something that swings at `swing` hertz with `mass` at its foot,
    /// while the whole goes at `speed`.
    pub grip: f32,
    pub swing: f32,
    pub mass: f32,
    pub speed: f32,
    /// Impulse of a joint that slips a little further as the load on the thing changes.
    pub joint: f32,
    /// What the loudness law is multiplied by, or zero to leave pascals as they are.
    pub exposure: f32,
}

impl Rubbing {
    /// Knocks run into each other, so that something always presses.
    fn crowded(&self) -> bool {
        self.rate * self.contact[0] > 0.3
    }
    /// What a knock leaves of each frequency.
    fn shows(&self, f: f32) -> f32 {
        self.contact.iter().map(|c| 1.0 / (1.0 + (f * c / 0.45).powi(2)).sqrt()).product()
    }
}

/// Slip at which half of what holds a standing foot is gone, m/s: Coulomb's wood lost it by a few centimeters a second.
const SLIPS: f32 = 0.03;

/// Change of load at which a joint of a bench gives again, N, and how long that takes, s. A guess: the first sets the
/// pitch of a creak, 40 to 200 slips a second while someone leans on it and off again.
const GIVES: f32 = 6.0;
const JERK: f32 = 0.25e-3;

/// A solid object with its own modes. It keeps ringing between contacts and is driven by
/// force over time, so the length of each contact decides which modes wake.
pub struct Body {
    pub key: u64,
    pub e: usize,
    pub pos: [f32; 3],
    /// What it is, for bodies that are things and not just a handful of modes.
    pub what: Option<Rc<What>>,
    lanes: [Lane; LANES],
    /// Sorted by frequency; `order[i]` is where mode i was in the list given to `new`.
    modes: Vec<Mode>,
    order: Vec<u8>,
    /// Hertz by which the two halves of each close pair are pushed apart while the thing turns.
    apart: f32,
    bands: Vec<Band>,
    /// Extra decay while the object lies on something with its own weight, 1/s, and what it is now.
    pub hold: f32,
    held: f32,
    pub held_until: f64,
    pushes: Vec<Push>,
    /// The air round the thing while it is being thrown back, and how fast that settles.
    slip: [f32; 2],
    settles: f32,
    rub: Rubbing,
    rub_env: f32,
    rub_lp: [f32; 2],
    turned: f32,
    /// Where a foot that sticks and slips stands against the thing above it, m, and how fast it goes.
    foot: [f32; 2],
    /// Change of load the joints have still to follow, N, how fast they do, N/s, and the jerk of one going on.
    strain: f32,
    follow: f32,
    jerk: f32,
    /// Gain of all that rubs and what it goes to, or zero until they are found.
    rub_gain: f32,
    rub_goal: f32,
    rng: Rng,
    dt: f64,
    /// Lanes low enough to be heard at this speed. Of those only the first `live` are turned; the rest are too quiet.
    top: usize,
    live: usize,
    /// How long each lane has not been turned, s, and for how loud it was then and how fast its slowest mode dies, 1/s.
    behind: [f64; LANES],
    loud: [f32; LANES],
    slowest: [f32; LANES],
    /// What each mode takes of a knock of the rub going on, and what of it is no sound.
    kick: Option<Kick>,
    pub level: f32,
}

/// Fades a mode out below the highest frequency the output can carry.
fn carried(cycles: f32) -> f32 {
    let u = ((0.49 - cycles) / 0.06).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl Body {
    /// A handful of modes whose gains are pressures per newton second.
    #[allow(clippy::too_many_arguments)]
    pub fn new(key: u64, e: usize, pos: [f32; 3], modes: &[Mode], hold: f32, dt: f64, seed: u64, _t: f64) -> Self {
        Self::build(key, e, pos, modes, &[], hold, dt, seed)
    }
    pub fn of(key: u64, e: usize, pos: [f32; 3], what: Rc<What>, dt: f64, seed: u64) -> Self {
        let mut b = Self::build(key, e, pos, &what.modes(), what.hums(), what.rest, dt, seed);
        b.what = Some(what);
        b
    }
    #[allow(clippy::too_many_arguments)]
    fn build(key: u64, e: usize, pos: [f32; 3], modes: &[Mode], hums: &[Hum], hold: f32, dt: f64, seed: u64) -> Self {
        let mut order: Vec<u8> = (0..modes.len().min(MODES) as u8).collect();
        order.sort_by(|a, b| modes[*a as usize].f.total_cmp(&modes[*b as usize].f));
        let mut b = Body {
            key,
            e,
            pos,
            what: None,
            lanes: [Lane::default(); LANES],
            modes: order.iter().map(|i| modes[*i as usize]).collect(),
            order,
            apart: 0.0,
            bands: hums.iter().take(BANDS).map(|h| Band { hum: *h, ..Band::default() }).collect(),
            hold,
            held: 0.0,
            held_until: 0.0,
            pushes: Vec::with_capacity(4),
            slip: [0.0; 2],
            settles: 0.0,
            rub: Rubbing::default(),
            rub_env: 0.0,
            rub_lp: [0.0; 2],
            turned: 0.0,
            foot: [0.0; 2],
            strain: 0.0,
            follow: 0.0,
            jerk: 0.0,
            rub_gain: 0.0,
            rub_goal: 0.0,
            rng: Rng::new(seed),
            dt,
            top: 0,
            live: 0,
            behind: [0.0; LANES],
            loud: [0.0; LANES],
            slowest: [0.0; LANES],
            kick: None,
            level: 0.0,
        };
        b.tune();
        b
    }

    /// Frequency of mode `i` as heard: a pair that shares one shape beats as the thing turns.
    fn heard(&self, i: usize) -> f32 {
        let f = self.modes[i].f;
        if self.apart <= 0.0 {
            return f;
        }
        let close = |j: usize| self.modes.get(j).is_some_and(|m| (m.f - f).abs() < 0.008 * f);
        // Pairs are counted from the first mode of a cluster.
        let mut first = i;
        while first > 0 && close(first - 1) && i - first < 3 {
            first -= 1;
        }
        let (other, sign) = if (i - first) % 2 == 0 { (i + 1, -1.0) } else { (i - 1, 1.0) };
        if !close(other) {
            return f;
        }
        let g = self.modes[other].f;
        0.5 * (f + g) + sign * (0.25 * (f - g) * (f - g) + self.apart * self.apart).sqrt()
    }
    fn sigma(&self, i: usize) -> f32 {
        self.modes[i].sigma + self.held
    }

    /// Turns the lanes nobody hears to where they would be by now.
    fn catch_up(&mut self) {
        for n in 0..self.modes.len().div_ceil(8) {
            let behind = std::mem::take(&mut self.behind[n]);
            if behind == 0.0 || self.loud[n] == 0.0 {
                continue;
            }
            for i in 8 * n..self.modes.len().min(8 * n + 8) {
                let r = (-self.sigma(i) as f64 * behind).exp() as f32;
                let turns = self.heard(i) as f64 * behind;
                let (s, c) = (2.0 * PI * (turns - turns.floor()) as f32).sin_cos();
                let l = &mut self.lanes[n];
                let (re, im) = (l.re[i % 8], l.im[i % 8]);
                l.re[i % 8] = r * (re * c - im * s);
                l.im[i % 8] = r * (re * s + im * c);
            }
        }
    }
    /// Loudness of a lane as it stands.
    fn weigh(&mut self, n: usize) {
        let l = &mut self.lanes[n];
        let mut size = [0.0f32; 8];
        for k in 0..8 {
            size[k] = l.re[k] * l.re[k] + l.im[k] * l.im[k];
            // Numbers so small that they slow the processor down.
            let keep = if size[k] < 1e-28 { 0.0 } else { 1.0 };
            l.re[k] *= keep;
            l.im[k] *= keep;
            size[k] = size[k].sqrt() * l.gain[k];
        }
        self.loud[n] = size.iter().sum();
    }
    /// All lanes stand where they are now and are worth turning again.
    fn awake(&mut self) {
        for n in self.live..self.modes.len().div_ceil(8) {
            self.weigh(n);
        }
        self.live = self.top;
    }
    fn poles(&self, dt: f64, more: f32, lanes: &mut [Lane]) {
        for i in 0..self.modes.len().min(8 * lanes.len()) {
            let r = (-(self.sigma(i) + more) * dt as f32).exp();
            let turns = self.heard(i) as f64 * dt;
            let (s, c) = (2.0 * PI * (turns - turns.floor()) as f32).sin_cos();
            lanes[i / 8].pr[i % 8] = r * c;
            lanes[i / 8].pi[i % 8] = r * s;
        }
    }
    fn tune(&mut self) {
        self.top = 0;
        self.kick = None;
        self.slowest = [f32::MAX; LANES];
        for i in 0..self.modes.len() {
            self.slowest[i / 8] = self.slowest[i / 8].min(self.sigma(i));
            let w = carried(self.modes[i].f * self.dt as f32);
            self.lanes[i / 8].out[i % 8] = w * self.modes[i].gain;
            self.lanes[i / 8].gain[i % 8] = self.modes[i].gain;
            if w > 0.0 {
                self.top = i / 8 + 1;
            }
        }
        self.live = self.top;
        let mut lanes = self.lanes;
        self.poles(self.dt, 0.0, &mut lanes);
        self.lanes = lanes;
    }

    /// Another load holds the thing. Only how fast it dies changes, so the poles need not be found again, unless they are
    /// too close to nothing or to one for the change to be exact.
    fn lean(&mut self, hold: f32) {
        let dt = self.dt as f32;
        let (was, more) = (self.held, hold - self.held);
        self.held = hold;
        self.rub_goal = 0.0;
        if was * dt > 12.0 || dt < 5e-6 {
            self.catch_up();
            self.tune();
            return;
        }
        let r = (-more * dt).exp();
        for (l, s) in self.lanes.iter_mut().zip(&mut self.slowest) {
            l.pr.iter_mut().chain(&mut l.pi).for_each(|x| *x *= r);
            *s += more;
        }
        self.kick = None;
    }

    /// Pressure at one metre per newton second of a short tap.
    pub fn mode_sum(&self) -> f32 {
        match &self.what {
            Some(w) => w.loudness,
            None => self.modes.iter().map(|m| m.gain * m.gain).sum::<f32>().sqrt(),
        }
    }
    /// A push of a given length, for blows whose other side is no solid thing. `place` in 0..1 picks the
    /// point struck, `heard` how much of a mode at some frequency reaches the air.
    #[allow(clippy::too_many_arguments)]
    pub fn strike(&mut self, t0: f64, len: f32, j: f32, direct: f32, accel: f32, place: f32, heard: impl Fn(f32) -> f32) {
        let mut weight = match &self.what {
            Some(w) => w.weights(w.point(2.0 * place - 1.0, &mut self.rng), 1.0, 0.5),
            None => {
                let at = |i: usize| (place * (i as f32 * 1.7 + 1.0) * 2.4 + i as f32 * 0.9).cos().abs();
                (0..self.modes.len()).map(|i| (0.25 + 0.75 * at(i)) * if i & 1 == 1 { -1.0 } else { 1.0 }).collect()
            }
        };
        for (i, o) in self.order.iter().enumerate() {
            weight[*o as usize] *= heard(self.modes[i].f);
        }
        self.push(Push { t0, pulse: Pulse::smooth(len, j), weight, direct, thrown: Thrown { gain: accel, tau: 30e-6 }, spares: 1.0 });
    }
    pub fn sounding(&self) -> bool {
        self.level > 0.0 || !self.pushes.is_empty()
    }
    /// How fast the thing turns, in hertz at which its loudest direction sweeps by.
    pub fn spin(&mut self, apart: f32) {
        self.catch_up();
        self.apart = apart;
        self.tune();
    }
    pub fn push(&mut self, mut p: Push) {
        let given = std::mem::take(&mut p.weight);
        p.weight = self.order.iter().map(|i| given[*i as usize]).collect();
        for b in &mut self.bands {
            let j = p.pulse.reach(b.hum.f) * b.hum.gain;
            b.due = (b.due * b.due + j * j).sqrt();
            b.over = p.pulse.length();
        }
        self.settles = self.settles.max(p.thrown.tau);
        self.pushes.push(p);
    }
    /// True while something presses on the spot that rubs, so that no other can take its place, and most of the time for
    /// what hops: it lands on the same edge a few times.
    pub fn stays(&mut self, up: f32, j: f32) -> bool {
        let pressed = up == 0.0 || self.rub_lp[1] > 0.002 * j || self.rng.uni() < 0.75;
        self.rub_env > 1e-3 && !self.rub.weight.is_empty() && pressed
    }
    /// Goes on rubbing as told, with the load on this spot changed by so many newtons. Without weights the spot
    /// stays the one it was: it changes only while nothing presses on it, for a load that jumps would be a blow. Other spots that
    /// rub at the same moment add their knocks.
    pub fn rub(&mut self, mut r: Rubbing, change: f32) {
        let given = std::mem::take(&mut r.weight);
        let stays = given.is_empty();
        let old = &mut self.rub;
        if r.joint > 0.0 {
            self.strain = (self.strain + change).min(20.0 * GIVES);
            self.follow = self.strain * 240.0;
        }
        if old.from == r.from {
            let (a, b) = (old.rate * old.j * old.j, r.rate * r.j * r.j);
            if a > b {
                (r.contact, r.up, r.spin) = (old.contact, old.up, old.spin);
            }
            r.rate += old.rate;
            r.j = ((a + b) / r.rate.max(1e-9)).sqrt();
            r.grip += old.grip;
            r.press += old.press;
            r.direct = r.direct.max(old.direct);
        }
        let same = stays && r.contact == old.contact;
        r.weight = if stays { std::mem::take(&mut old.weight) } else { self.order.iter().map(|i| given[*i as usize]).collect() };
        self.rub = r;
        if !same {
            self.kick = None;
        }
        self.rub_goal = 0.0;
    }

    /// Peak pressure of all that rubs: a knock, as many of them as ring at once, the joints, and the leg that swings.
    fn rubs(&self) -> f32 {
        let r = &self.rub;
        let creaks = if r.joint > 0.0 && self.strain > GIVES { r.joint } else { 0.0 };
        let at_once = |sigma: f32, rate: f32| (rate / (2.0 * sigma)).max(1.0);
        let one = |f: f32, sigma: f32, gain: f32| {
            let knock = r.j * r.shows(f) * gain;
            let jerk = creaks * gain / (1.0 + (f * JERK / 0.45).powi(2)).sqrt();
            1.4 * knock * knock * at_once(sigma, r.rate) + jerk * jerk * at_once(sigma, self.follow / GIVES)
        };
        let mut sum = 0.0;
        for (i, m) in self.modes.iter().enumerate().take_while(|m| m.1.f * (self.dt as f32) < 0.49) {
            let (gain, sigma) = (m.gain * r.weight[i], self.sigma(i));
            sum += one(m.f, sigma, gain) + (0.5 * r.grip * gain / (2.0 * sigma + 2.0 * PI * (m.f - r.swing).abs())).powi(2);
        }
        for h in self.bands.iter().filter(|h| h.hum.f * (self.dt as f32) < 0.49) {
            sum += 4.0 * one(h.hum.f, h.hum.sigma, h.hum.gain);
        }
        sum.sqrt()
    }

    /// Speed and length of the knocks of a rub going on, if they still hold for `up`.
    pub fn knocked(&self, up: f32) -> Option<(f32, f32)> {
        ((up - self.rub.up).abs() < 0.2 * self.rub.up).then_some((self.rub.up, self.rub.contact[0]))
    }

    /// A push so short that nobody can hear into it: the modes get at once what they would have by its end.
    /// `out` begins at `t`, and the push is felt from its frame `at` on.
    fn tap(&mut self, p: &Push, t: f64, at: usize, out: &mut [f32]) {
        self.catch_up();
        let middle = t + self.dt * at as f64;
        let count = self.modes.len().div_ceil(8);
        let mut kick = [[[0.0f32; 8]; 2]; LANES];
        let q = &p.pulse;
        for (i, m) in self.modes.iter().enumerate() {
            let turns = m.f as f64 * (middle - p.t0 - 0.5 * q.step as f64);
            let (s, c) = (2.0 * PI * (turns - turns.floor()) as f32).sin_cos();
            let (l, k) = (&mut kick[i / 8], i % 8);
            (l[0][k], l[1][k]) = (c, s);
        }
        let mut back = [[[0.0f32; 8]; 2]; LANES];
        for (i, m) in self.modes.iter().enumerate() {
            let (s, c) = (-2.0 * PI * m.f * q.step).sin_cos();
            (back[i / 8][0][i % 8], back[i / 8][1][i % 8]) = (c, s);
        }
        for (n, w) in p.weight.chunks(8).enumerate().take(count) {
            let ([mut a, mut b], [c, s]) = (kick[n], back[n]);
            let (mut re, mut im) = ([0.0f32; 8], [0.0f32; 8]);
            for f in &q.force[..q.used] {
                for k in 0..8 {
                    re[k] += f * a[k];
                    im[k] += f * b[k];
                    (a[k], b[k]) = (a[k] * c[k] - b[k] * s[k], a[k] * s[k] + b[k] * c[k]);
                }
            }
            let l = &mut self.lanes[n];
            for (k, w) in w.iter().enumerate() {
                l.re[k] = p.spares * l.re[k] + re[k] * w * q.step;
                l.im[k] = p.spares * l.im[k] + im[k] * w * q.step;
            }
        }
        self.awake();
        if p.direct == 0.0 && p.thrown.gain == 0.0 {
            return;
        }
        let h = self.dt / 4.0;
        let settles = p.thrown.tau.max(1e-9);
        let x = h as f32 / settles;
        let turn = ((-x).exp() * x.cos(), (-x).exp() * x.sin());
        let mut slip = [0.0f32; 2];
        let from = (((p.t0 - t) / self.dt).max(0.0) as usize).min(out.len());
        for (i, o) in out[from..].iter_mut().enumerate().take((p.lasts() / self.dt) as usize + 2) {
            for s in 0..4 {
                let mid = t + self.dt * (from + i) as f64 + h * (s as f64 + 0.5);
                slip = [slip[0] * turn.0 - slip[1] * turn.1, slip[0] * turn.1 + slip[1] * turn.0];
                let j = q.at((mid - p.t0) as f32) * h as f32;
                let kick = 2.0 * j * p.thrown.gain / (settles * settles);
                slip = [slip[0] - kick, slip[1] + kick];
                *o += p.direct * j / self.dt as f32 + 0.25 * slip[1];
            }
        }
    }

    fn free(&mut self, out: &mut [f32], drive: Option<(&Drive, usize)>) {
        const RUN: usize = 32;
        for (r, out) in out.chunks_mut(RUN).enumerate() {
            let mut sum = [[0.0f32; 8]; RUN];
            let sum = &mut sum[..out.len()];
            for (n, l) in self.lanes[..self.live].iter_mut().enumerate() {
                let (mut re, mut im) = (l.re, l.im);
                match drive {
                    Some((d, from)) => {
                        let kick = &d.kick[n];
                        for (o, x) in sum.iter_mut().zip(&d.hits[from + r * RUN..]) {
                            for k in 0..8 {
                                let a = re[k] * l.pr[k] - im[k] * l.pi[k];
                                im[k] = re[k] * l.pi[k] + im[k] * l.pr[k];
                                re[k] = a + x * kick[k];
                                o[k] += im[k] * l.out[k];
                            }
                        }
                    }
                    None => {
                        for o in sum.iter_mut() {
                            for k in 0..8 {
                                let a = re[k] * l.pr[k] - im[k] * l.pi[k];
                                im[k] = re[k] * l.pi[k] + im[k] * l.pr[k];
                                re[k] = a;
                                o[k] += im[k] * l.out[k];
                            }
                        }
                    }
                }
                (l.re, l.im) = (re, im);
            }
            for (o, s) in out.iter_mut().zip(sum.iter()) {
                *o += s.iter().sum::<f32>();
            }
        }
        for x in &mut self.behind[self.live..] {
            *x += self.dt * out.len() as f64;
        }
    }

    /// The stretch of a block in which something presses on the thing. The modes one can hear move in one step a frame, each
    /// with all of the force that fell into it; the air round a thing thrown back goes as fine as the force. What is too
    /// high to hear does not stir from a push this long.
    fn driven(&mut self, t: f64, out: &mut [f32], drive: Option<(&Drive, usize)>) {
        self.catch_up();
        let (dt, n) = (self.dt, out.len());
        let end = t + dt * n as f64;
        let pushes = || self.pushes.iter().filter(|p| p.t0 < end);
        let choke = pushes().map(|p| -p.spares.max(0.05).ln() / p.lasts() as f32).fold(0.0, f32::max);
        let mut lanes = self.lanes;
        if choke > 0.0 {
            let r = (-choke * dt as f32).exp();
            lanes[..self.top].iter_mut().flat_map(|l| l.pr.iter_mut().chain(&mut l.pi)).for_each(|x| *x *= r);
        }
        let mut force: Vec<([f32; MAX_BLOCK], [Lanes; LANES])> = Vec::with_capacity(4);
        let mut thrown = [0.0f32; MAX_BLOCK];
        for p in pushes() {
            let sums = p.pulse.sums();
            let (mut hits, mut takes) = ([0.0; MAX_BLOCK], [[0.0; 8]; LANES]);
            let mut given = p.pulse.given(&sums, (t - p.t0) as f32);
            for (i, x) in hits[..n].iter_mut().enumerate() {
                let now = p.pulse.given(&sums, (t + dt * (i + 1) as f64 - p.t0) as f32);
                *x = now - std::mem::replace(&mut given, now);
            }
            // Summing a force up over a frame blunts what of it is nearly as fast as the frames.
            let blunt = if p.pulse.length() > 3.0 * dt as f32 { PI * dt as f32 } else { 0.0 };
            for (i, (w, m)) in p.weight.iter().zip(&self.modes).enumerate().take(8 * self.top) {
                let x = blunt * m.f;
                takes[i / 8][i % 8] = if x < 0.1 || x > 1.6 { *w } else { w * x / x.sin() };
            }
            let still: f32 = lanes[..self.top].iter().zip(&takes).map(|(l, w)| l.still(w)).sum();
            for ((o, a), j) in out.iter_mut().zip(&mut thrown).zip(&hits) {
                *o += j * (p.direct / dt as f32 - still);
                *a += j * p.thrown.gain;
            }
            force.push((hits, takes));
        }
        if let Some((d, from)) = drive {
            let mut hits = [0.0; MAX_BLOCK];
            hits[..n].copy_from_slice(&d.hits[from..from + n]);
            force.push((hits, d.kick));
        }
        let mut sum = [[0.0f32; 8]; MAX_BLOCK];
        for (m, l) in lanes[..self.top].iter().enumerate() {
            let (mut re, mut im) = (l.re, l.im);
            for (i, o) in sum[..n].iter_mut().enumerate() {
                for k in 0..8 {
                    let a = re[k] * l.pr[k] - im[k] * l.pi[k];
                    im[k] = re[k] * l.pi[k] + im[k] * l.pr[k];
                    re[k] = a;
                    o[k] += im[k] * l.out[k];
                }
                for (hits, takes) in &force {
                    for k in 0..8 {
                        re[k] += hits[i] * takes[m][k];
                    }
                }
            }
            (self.lanes[m].re, self.lanes[m].im) = (re, im);
        }
        for (o, s) in out.iter_mut().zip(&sum) {
            *o += s.iter().sum::<f32>();
        }
        for x in &mut self.behind[self.top..] {
            *x += dt * n as f64;
        }
        self.live = self.top;
        if self.settles > 0.0 {
            self.air(out, &thrown);
        }
    }

    /// The slope of the force through a ball's two poles at 1 / tau: the air round a thing that is thrown back.
    /// `thrown` holds for each frame its push times how much air it moves, spread evenly over the frame.
    fn air(&mut self, out: &mut [f32], thrown: &[f32]) {
        let sub = (4.0 * self.dt as f32 / self.settles).ceil().clamp(1.0, 24.0);
        let x = self.dt as f32 / sub / self.settles;
        let turn = ((-x).exp() * x.cos(), (-x).exp() * x.sin());
        let kick = 2.0 / sub / (self.settles * self.settles).max(1e-14);
        // Where one frame takes the air and what is heard of it, from either way it can stand and from a push.
        let frame = |mut slip: [f32; 2], kick: f32| {
            let mut heard = 0.0;
            for _ in 0..sub as usize {
                slip = [slip[0] * turn.0 - slip[1] * turn.1 - kick, slip[0] * turn.1 + slip[1] * turn.0 + kick];
                // Half of a kick is still to come in the middle of its step; without that the slow part would not cancel.
                heard += (slip[1] - 0.5 * kick) / sub;
            }
            (slip, heard)
        };
        let [(a, ha), (b, hb), (c, hc)] = [frame([1.0, 0.0], 0.0), frame([0.0, 1.0], 0.0), frame([0.0; 2], kick)];
        for (o, x) in out.iter_mut().zip(thrown) {
            let [s, t] = self.slip;
            self.slip = [s * a[0] + t * b[0] + x * c[0], s * a[1] + t * b[1] + x * c[1]];
            *o += s * ha + t * hb + x * hc;
        }
    }

    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let on = b.t < self.rub.until && self.rub.j > 0.0;
        // What presses on it holds it, however hard it was just knocked.
        let hold = if on || self.rub_env > 0.01 {
            self.hold * self.rub.press.max(1.0)
        } else if b.t < self.held_until {
            self.hold
        } else {
            0.0
        };
        if (b.dt - self.dt).abs() > b.dt * 1e-6 {
            self.catch_up();
            self.held = hold;
            self.dt = b.dt;
            self.rub_goal = 0.0;
            self.tune();
        } else if (hold - self.held).abs() > 0.3 * self.held.min(hold) {
            self.lean(hold);
        }
        let n = b.n;
        let drive = if on || self.rub_env > 1e-4 {
            self.rubbed(b, on, out)
        } else {
            self.foot = [0.0; 2];
            self.rub_gain = 0.0;
            self.kick = None;
            None
        };
        let driven = drive.is_some();
        let drive = |from: usize| drive.as_ref().map(|d| (d, from));
        let span = |p: &Push| {
            let a = ((p.t0 - b.t) / b.dt).floor().clamp(0.0, n as f64) as usize;
            let z = ((p.t0 + p.lasts() - b.t) / b.dt).ceil().clamp(0.0, n as f64) as usize;
            (a, z)
        };
        let (from, to) = self.pushes.iter().map(span).filter(|s| s.1 > s.0).fold((n, 0), |s, p| (s.0.min(p.0), s.1.max(p.1)));
        let short = |p: &Push| p.lasts() < 5.0 * b.dt && p.t0 + p.lasts() < b.end();
        if self.pushes.iter().all(|p| p.t0 >= b.end() || short(p)) {
            let mut taps: Vec<(usize, Push)> = self
                .pushes
                .extract_if(.., |p| p.t0 < b.end())
                .map(|p| (((p.t0 + 0.5 * p.pulse.length() as f64 - b.t) / b.dt).ceil().clamp(0.0, n as f64) as usize, p))
                .collect();
            taps.sort_by_key(|x| x.0);
            let mut done = 0;
            for (at, p) in &taps {
                self.free(&mut out[done..*at], drive(done));
                done = *at;
                self.tap(p, b.t, done, out);
            }
            self.free(&mut out[done..], drive(done));
        } else {
            self.free(&mut out[..from], drive(0));
            self.driven(b.t + b.dt * from as f64, &mut out[from..to], drive(from));
            self.free(&mut out[to..], drive(to));
        }
        self.pushes.retain(|p| p.t0 + p.lasts() > b.end());
        if self.pushes.is_empty() {
            self.slip = [0.0; 2];
        }
        self.level = self.haze(b, out);
        for n in 0..self.modes.len().div_ceil(8) {
            self.level += if n < self.live {
                self.weigh(n);
                self.loud[n]
            } else if self.loud[n] > 0.0 {
                self.loud[n] * (-self.slowest[n] * self.behind[n] as f32).exp()
            } else {
                0.0
            };
        }
        let rubbed = self.kick.as_ref().filter(|_| driven).map_or(0, |k| k.count);
        while self.live > rubbed && self.loud[self.live - 1] <= LEAST * self.level {
            self.live -= 1;
        }
        self.level > QUIET || !self.pushes.is_empty() || on || self.rub_env > 1e-3
    }

    fn haze(&mut self, b: &Block, out: &mut [f32]) -> f32 {
        let dt = b.dt as f32;
        let held = self.held;
        let mut sum = 0.0;
        for h in &mut self.bands {
            if h.amp + h.due < 1e-7 || h.hum.f * dt > 0.49 {
                let keep = (-(h.hum.sigma + held) * dt * b.n as f32).exp();
                h.amp = (h.amp + h.due) * keep;
                h.due = 0.0;
                continue;
            }
            h.svf.set(h.hum.f, 1.2, dt);
            let a = band_noise_amp(h.hum.f, 1.2, b.rate()) * carried(h.hum.f * dt);
            let keep = (-(h.hum.sigma + held) * dt).exp();
            let rise = 1.0 - (-3.0 * dt / h.over.max(1e-6)).exp();
            for o in out.iter_mut() {
                let d = h.due * rise;
                h.due -= d;
                h.amp = (h.amp + d) * keep;
                *o += h.svf.band(self.rng.white() * a * h.amp);
            }
            sum += h.amp + h.due;
        }
        sum
    }

    fn rubbed(&mut self, b: &Block, on: bool, out: &mut [f32]) -> Option<Drive> {
        let dt = b.dt as f32;
        if self.rub_goal == 0.0 {
            self.rub_goal = if self.rub.exposure > 0.0 { law(self.rubs()) * self.rub.exposure } else { 1.0 };
        }
        // Down at once, for what comes is louder than what the gain was for; up again slowly.
        let gain0 = if self.rub_gain == 0.0 { self.rub_goal } else { self.rub_gain.min(self.rub_goal) };
        self.rub_gain = self.rub_goal + (gain0 - self.rub_goal) * (-(b.n as f32) * dt / 0.01).exp();
        let rise = (self.rub_gain - gain0) / b.n as f32;
        let loud = |i: usize| gain0 + rise * i as f32;
        let r = &self.rub;
        let ke = 1.0 - (-dt / 0.004).exp();
        let chance = r.rate.min(1.2e5) * dt;
        // Two poles give a knock its length once that is longer than a sample; before that the modes'
        // weights carry what the length takes away.
        let kl = r.contact.map(|c| pole(0.45 / c, dt));
        let env0 = self.rub_env;
        let target = if on { 1.0 } else { 0.0 };
        self.rub_env = target + (env0 - target) * (1.0 - ke).powi(b.n as i32);
        let slope = (self.rub_env - env0) / b.n as f32;
        let mut hits = [0.0f32; MAX_BLOCK];
        let mut power = 0.0f32;
        let mut at = 0.0f32;
        loop {
            at += self.rng.expo() / chance.max(1e-9);
            if at >= b.n as f32 {
                break;
            }
            let u = self.rng.uni();
            let mut a = (0.25 + 2.0 * u * u * u * u) / 0.65;
            if r.spin > 0.0 {
                let turn = 2.0 * PI * (self.turned + r.spin * dt * at);
                a *= 0.55 + 0.45 * turn.cos() + 0.3 * (2.0 * turn + 1.0).cos();
            }
            let j = loud(at as usize) * r.j * a * (env0 + slope * at);
            hits[at as usize] += j;
            power += j * j;
        }
        // The steady part of knocks that run into each other makes no sound, and it comes in steps as long as those of the
        // simulation. Where each stands alone there is nothing between them.
        let steady = r.j * chance * if r.spin > 0.0 { 0.55 } else { 1.0 };
        let crowded = r.crowded();
        if crowded {
            for (i, x) in hits[..b.n].iter_mut().enumerate() {
                *x -= loud(i) * steady * (env0 + slope * i as f32);
            }
        } else if power == 0.0 && self.rub_lp[0].max(self.rub_lp[1]) < 1e-3 * gain0 * r.j / r.contact[0] * dt && r.grip == 0.0 && r.joint == 0.0 {
            self.rub_lp = [0.0; 2];
            return None;
        }
        for h in &mut self.bands {
            h.amp = (h.amp * h.amp + power * (h.hum.gain * r.shows(h.hum.f)).powi(2)).sqrt();
        }
        self.turned = (self.turned + r.spin * dt * b.n as f32).fract();
        let [mut l0, mut l1] = self.rub_lp;
        for x in &mut hits[..b.n] {
            l0 += kl[0] * (*x - l0) + 1e-20;
            l1 += kl[1] * (l0 - l1);
            *x = l1;
        }
        self.rub_lp = [l0, l1];
        if r.grip > 0.0 {
            let stiff = r.mass * (2.0 * PI * r.swing).powi(2);
            let loses = 0.1 * r.mass * 2.0 * PI * r.swing;
            let sticks = (2.0 * r.grip / r.mass * dt).max(1e-3);
            let [mut x0, mut v0] = self.foot;
            for (i, x) in hits[..b.n].iter_mut().enumerate() {
                let slip = r.speed - v0;
                let s = (slip / sticks).clamp(-3.0, 3.0);
                let hold = r.grip * s * (27.0 + s * s) / (27.0 + 9.0 * s * s) / (1.0 + slip.abs() / SLIPS);
                v0 += (hold - stiff * x0 - loses * v0) / r.mass * dt;
                x0 += v0 * dt;
                *x += loud(i) * hold * dt * self.rub_env;
            }
            self.foot = [x0, v0];
        }
        if r.joint > 0.0 && (self.strain > GIVES || self.jerk > 1e-12) {
            let mut slips = [0.0f32; MAX_BLOCK];
            let mut at = 0.0;
            loop {
                let step = GIVES * self.rng.range(0.7, 1.3);
                at += step / (self.follow * dt).max(1e-9);
                if at >= b.n as f32 || self.strain < step {
                    break;
                }
                self.strain -= step;
                let j = loud(at as usize) * r.joint * self.rng.range(0.4, 1.6);
                slips[at as usize] += j;
                for h in &mut self.bands {
                    h.amp = h.amp.hypot(j * h.hum.gain / (1.0 + (h.hum.f * JERK / 0.45).powi(2)).sqrt());
                }
            }
            let k = pole(0.45 / JERK, dt);
            for (x, s) in hits[..b.n].iter_mut().zip(&slips) {
                self.jerk += k * (s - self.jerk) + 1e-20;
                *x += self.jerk;
            }
        }
        let kick = self.kick.unwrap_or_else(|| self.takes(&kl));
        self.kick = Some(kick);
        let still = kick.still;
        for (o, x) in out.iter_mut().zip(&hits[..b.n]) {
            *o += x * (r.direct / dt - still);
        }
        // Lanes that slept until now and hear this rub.
        if kick.count > self.live {
            self.catch_up();
            self.awake();
        }
        Some(Drive { hits, kick: kick.lanes })
    }

    /// What each mode takes of a knock that went through poles `kl`. A mode much faster than the knock only follows it like
    /// a spring, which is no sound, so lanes that hardly ring from it are left out.
    fn takes(&self, kl: &[f32; 2]) -> Kick {
        let (r, dt) = (&self.rub, self.dt as f32);
        let mut kick = Kick { lanes: [[0.0; 8]; LANES], count: 0, still: 0.0 };
        let mut power = [0.0f32; LANES];
        // Two poles fall off more slowly than the force of a knock does. Slowed down, what they leave far up would be heard.
        let least = if r.crowded() || dt > 2e-6 { 0.0 } else { 2e-3 };
        for (i, w) in r.weight.iter().enumerate().take(8 * self.top).take_while(|(i, _)| r.shows(self.modes[*i].f) > least) {
            power[i / 8] += (w * r.shows(self.modes[i].f) * self.lanes[i / 8].out[i % 8]).powi(2) / self.sigma(i);
        }
        let least = LEAST * LEAST * power.iter().sum::<f32>();
        kick.count = power.iter().rposition(|x| *x > least).map_or(0, |n| n + 1);
        for (i, w) in r.weight.iter().enumerate().take(8 * kick.count) {
            let f = self.modes[i].f;
            let digital: f32 = kl.iter().map(|k| 1.0 / (1.0 + ((1.0 - k) / k * 2.0 * (PI * f * dt).sin().abs()).powi(2)).sqrt()).product();
            kick.lanes[i / 8][i % 8] = w * (r.shows(f) / digital).min(1.0);
        }
        kick.still = self.lanes.iter().zip(&kick.lanes).map(|(l, k)| l.still(k)).sum();
        kick
    }
}
