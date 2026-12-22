//! The face: what fright, pain, breath and failing awareness do to it.
use super::*;
use super::harm::Harm;

/// Lids, jaw, grimace (never used: it is the other pulls at once, and on top of them it crushes the face), brows drawn together, brows up, squint, nose and upper lip up, mouth corners back.
pub const PULLS: usize = 8;
type Pulls = [f64; PULLS];
const EVERY: f64 = 0.01;

/// One wave of pain across the face.
#[derive(Clone)]
struct Wave { from: u64, rise: f64, last: f64, fall: f64, size: f64, beat: f64, cry: bool }

impl Wave {
    fn at(&self, tick: u64, h: f64) -> f64 {
        if tick < self.from { return 0.0; }
        let t = (tick - self.from) as f64 * h;
        let soft = |x: f64| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
        let quiver = 1.0 + 0.10 * sin(t * self.beat) + 0.06 * sin(t * self.beat * 2.7 + 1.0);
        let ebb = 1.0 - 0.4 * ((t - self.rise) / (self.last + self.fall)).clamp(0.0, 1.0);
        self.size * quiver * ebb * soft(t / self.rise) * (1.0 - soft((t - self.rise - self.last) / self.fall))
    }
    fn over(&self, tick: u64, h: f64) -> bool { tick > self.from && (tick - self.from) as f64 * h > self.rise + self.last + self.fall }
}

#[derive(Clone)]
pub struct Mien {
    was: Pulls,
    now: Pulls,
    tick: u64,
    wave: Option<Wave>,
    /// Startle: when it starts and how strong it is.
    jump: (u64, f64),
    /// When the breath is caught, with the mouth open or the teeth together.
    gasp: (u64, f64),
    next: u64,
    wounds: usize,
    /// How much of their pain a person shows.
    shows: f64,
    /// Where lids and jaw come to rest when nobody holds them.
    rest: (f64, f64),
    blink: f64,
    idle: Pulls,
    idle_next: f64,
    /// Small jumps of the eyes about what they look at.
    dart: (f64, f64),
    dart_next: f64,
    vel: V3,
    rng: Rng,
}

impl Mien {
    pub fn new(id: u32) -> Self {
        let mut rng = Rng::new(id as u64 * 7_919 + 31);
        let shows = if rng.f() < 0.2 { 0.6 } else { rng.range(0.8, 1.0) };
        let rest = (if rng.f() < 0.25 { rng.range(0.85, 1.0) } else { rng.range(0.28, 0.55) }, rng.range(0.22, 0.4));
        Mien { was: [0.0; PULLS], now: [0.0; PULLS], tick: 0, wave: None, jump: (0, 0.0), gasp: (0, 0.0), next: 0, wounds: 0, shows, rest, blink: rng.range(1.0, 5.0), idle: [0.0; PULLS], idle_next: 0.0, dart: (0.0, 0.0), dart_next: 0.0, vel: V3::ZERO, rng }
    }

    pub fn at(&self, tick: u64, h: f64) -> Pulls {
        let t = (tick.saturating_sub(self.tick) as f64 * h / EVERY).min(1.0);
        std::array::from_fn(|i| self.was[i] + (self.now[i] - self.was[i]) * t)
    }

    /// How hard a wave of pain is just now.
    pub fn pang(&self, tick: u64, h: f64) -> f64 { self.wave.as_ref().map_or(0.0, |x| x.at(tick, h)) }

    pub fn dart(&self) -> (f64, f64) { self.dart }

    /// Something loud or painful: the face shuts within 40 ms and lets go again within a third of a second.
    pub fn start(&mut self, from: u64, size: f64) { if from > self.jump.0 { self.jump = (from, size); } }

    fn wave(&mut self, from: u64, pain: f64) {
        let size = (pain.max(0.0).powf(0.6) * self.rng.range(0.65, 1.1) * self.shows).min(1.0);
        self.wave = Some(Wave { from, rise: self.rng.range(0.18, 0.4), last: self.rng.range(0.2, 1.6), fall: self.rng.range(0.7, 1.8), size, beat: self.rng.range(5.0, 11.0), cry: self.rng.f() < 0.17 });
    }

    pub fn update(&mut self, harm: &Harm, fear: f64, vel: V3, tick: u64, h: f64) {
        let dt = EVERY;
        let after = |s: f64| tick + (s / h) as u64;
        let (awake, pain) = (harm.awake, harm.pain);
        if harm.record.len() > self.wounds {
            let first = self.wounds == 0;
            self.wounds = harm.record.len();
            self.start(after(0.025), 1.0);
            self.gasp = (after(self.rng.range(0.07, 0.13)), if self.rng.f() < 0.6 { self.rng.range(0.25, 0.42) } else { 0.0 });
            // One in four feels next to nothing of it at first.
            let numb = first && self.rng.f() < 0.25;
            self.next = after(if numb { self.rng.range(1.2, 3.0) } else { self.rng.range(0.28, 0.8) });
        }
        let jar = (vel - self.vel).length();
        self.vel = vel;
        if self.wave.as_ref().map_or(false, |x| x.over(tick, h)) { self.wave = None; }
        if self.wounds > 0 && pain > 0.08 && self.wave.is_none() && (tick >= self.next || jar > 0.25) {
            self.wave(tick, pain);
            let gap = self.rng.range(0.8, 4.0) * (1.3 - pain);
            self.next = after(gap + self.wave.as_ref().map_or(0.0, |x| x.rise + x.last + x.fall));
        }

        self.blink -= dt;
        if self.blink < 0.0 { self.blink = self.rng.range(1.4, 6.5) * (1.0 - 0.45 * fear); }
        let (shutting, opening) = (0.075, 0.19);
        let x = shutting + opening - self.blink;
        let blink = if x < 0.0 { 0.0 } else if x < shutting { x / shutting } else { (1.0 - (x - shutting) / opening).max(0.0) };

        self.idle_next -= dt;
        if self.idle_next < 0.0 {
            self.idle_next = self.rng.range(1.2, 4.5);
            let mut some = |most: f64| { let x = self.rng.f(); x * x * most };
            self.idle = [some(0.10), some(0.03), 0.0, some(0.16), some(0.18), some(0.16), some(0.05), some(0.10)];
        }

        self.dart_next -= dt;
        if self.dart_next < 0.0 && awake > 0.5 {
            self.dart_next = self.rng.range(0.2, 1.1);
            let far = 0.022 + 0.05 * fear;
            self.dart = (self.rng.normal().clamp(-2.0, 2.0) * far, self.rng.normal().clamp(-2.0, 2.0) * far * 0.6);
        }

        let (t, size): (f64, f64) = ((tick as f64 - self.jump.0 as f64) * h, self.jump.1);
        let jump = size * if t < 0.0 { 0.0 } else { (t / 0.045).min(1.0) * (1.0 - ((t - 0.11) / 0.22).clamp(0.0, 1.0)) };
        let w = self.wave.as_ref().map_or(0.0, |x| x.at(tick, h));
        let cry = self.wave.as_ref().map_or(false, |x| x.cry);
        let sore = 0.75 * pain.sqrt() * self.shows * (1.0 - w);
        // Whoever has been hit is busy with that: what is left of the fright is in the eyes.
        let fright = fear * (1.0 - 0.7 * w) * if self.wounds > 0 { 0.35 } else { 1.0 };
        let faint = (0.5 * (1.0 - harm.pressure)).min(0.4);
        let t: f64 = (tick as f64 - self.gasp.0 as f64) * h;
        let gasp = if t < 0.0 { 0.0 } else { self.gasp.1 * (t / 0.09).min(1.0) * (1.0 - ((t - 0.25) / 0.45).clamp(0.0, 1.0)) };
        let work = ((harm.effort - 0.18) / 0.5).clamp(0.0, 1.0);
        let inward = (-harm.air / 1.2).clamp(0.0, 1.0);

        let mut to = self.idle.map(|x| x * (1.0 - w) * (1.0 - fear));
        let lids = blink.max(jump).max(0.12 * w + 0.75 * ((w - 0.45) / 0.55).max(0.0));
        to[0] = (to[0] + 0.12 * sore + faint - 0.16 * fright).max(-0.16) * (1.0 - lids) + lids;
        to[1] += gasp + 0.16 * work + 0.16 * (0.4 + work.max(harm.winded)).min(1.0) * fear.max(pain) * inward + 0.08 * fright + 0.18 * harm.winded + if cry { 0.48 * w } else { 0.10 * w } + 0.10 * faint;
        // `to[2]`, the whole grimace at once, is the sum of the ones below and stays out of it.
        to[3] += w + 0.7 * sore + 0.42 * fright + 0.45 * jump;
        to[4] += 0.55 * fright * (1.0 - jump);
        to[5] += 0.9 * w + 0.45 * sore + 0.75 * jump;
        to[6] += 0.8 * ((w - 0.25) / 0.75).max(0.0) + 0.1 * sore + 0.25 * jump;
        to[7] += (if cry { 0.85 } else { 0.6 }) * w + 0.12 * sore + 0.25 * fright + 0.55 * jump;
        for x in &mut to { *x *= awake; }
        to[0] += (1.0 - awake) * self.rest.0;
        to[1] += (1.0 - awake) * self.rest.1;

        self.was = self.at(tick, h);
        self.tick = tick;
        for i in 0..PULLS {
            let up = to[i] > self.was[i];
            let lag = if awake < 0.5 { 0.35 } else if i == 0 { 0.012 } else if up { 0.05 } else { 0.13 };
            self.now[i] = self.was[i] + (to[i].min(1.0) - self.was[i]) * (1.0 - exp(-dt / lag));
        }
    }
}
