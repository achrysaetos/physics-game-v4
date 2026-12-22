//! What a hit does to someone's footing in the first second: a knee goes, the weight runs ahead of the feet, and the
//! steps come late. Only strength and the wish to be elsewhere are set here; whether the feet catch up is up to the body.
use super::reflex::{Part, Place};
use super::*;

/// Nobody wants to be away faster than this from a standing start, m/s. More only makes them leap.
const CLEAR: f64 = 1.5;

#[derive(Clone, Copy, Debug)]
pub struct Stagger {
    /// When the knee goes, and when the feet start to follow.
    from: u64,
    feet: u64,
    until: u64,
    /// Which way over the floor at first and at the end, and how fast, m/s.
    first: V3,
    then: V3,
    /// For how long the first of them, s.
    aside: f64,
    /// What the leg that gives and the other one hold at the worst moment, for how long, and which it is, once that is known.
    knee: [f64; 2],
    weak: f64,
    near: Option<usize>,
    side: usize,
    /// How far the hips are turned by it, rad, positive to the left.
    turn: f64,
}

impl Stagger {
    /// `away` is the way the bullet flew and `left` the body's left, both over the floor. `hurt` 0 to 1. `wall` is the way
    /// to one they could lean on and how far it is.
    pub fn new(at: &Place, away: V3, left: V3, hurt: f64, wall: Option<(V3, f64)>, now: u64, h: f64, rng: &mut Rng) -> Self {
        // How far it drives them back, how far to the side it struck, for how long, how much the near knee gives, and the turn.
        let (back, aside, long, knee, turn): (f64, f64, f64, f64, f64) = match at.part {
            Part::Shoulder => (0.8, 1.8, 1.4, 1.5, 0.9),
            Part::Arm | Part::Hand => (0.6, 0.35, 0.6, 0.35, 0.5),
            Part::Chest => (0.9, 0.35, 0.9, 0.6, 0.25),
            Part::Belly => (0.7, 0.2, 0.6, 0.65, 0.1),
            Part::Neck | Part::Head => (0.6, 0.3, 0.7, 0.6, 0.2),
            Part::Hip => (0.2, 0.7, 0.6, 0.85, 0.1),
            Part::Thigh | Part::Shin | Part::Foot => (0.1, 0.6, 0.6, 0.8, 0.0),
        };
        // The arm hangs from the shoulder and drags on it, so that takes longest to come out of.
        let (sideways, drags) = if at.part == Part::Shoulder { (0.7, 1.6) } else { (0.35, 1.0) };
        let after = |s: f64| now + (s / h) as u64;
        let from = rng.range(0.07, 0.11);
        let feet = from + rng.range(0.06, 0.18);
        // The side that was struck gives way first, and only then do they get away from it.
        let (b, a) = (back * rng.range(0.7, 1.2), at.side * aside * rng.range(0.6, 1.3));
        let first = away * b * 0.5 + left * a * 1.3;
        let (then, long) = match wall { Some((d, far)) => (d * b.max(0.6), long.max(far / 0.9)), None => (away * b + left * a * 0.5, long) };
        let pace = 1.4 * (0.5 + 0.5 * hurt);
        let give = |k: f64| 1.0 - (k * hurt).min(0.92);
        let knees = [give(knee * rng.range(0.8, 1.3)), give(knee * rng.range(0.1, 0.5))];
        Stagger { weak: rng.range(0.18, 0.34) * drags, near: None, side: at.limb(), from: after(from), feet: after(feet), until: after(feet + long * rng.range(0.7, 1.3)), first: (first * pace).clamp_length_max(CLEAR), then: (then * pace).clamp_length_max(CLEAR), aside: sideways, knee: knees, turn: turn * at.side * at.front.signum() * rng.range(0.5, 1.2) }
    }

    /// How far the blow still has them, 1 to 0.
    pub fn shock(&self, tick: u64, h: f64) -> f64 { if tick < self.from { 0.0 } else { (1.3 - (tick - self.from) as f64 * h / 0.9).clamp(0.0, 1.0) } }

    pub fn until(&self) -> u64 { self.until }
    pub fn over(&self, tick: u64) -> bool { tick >= self.until }

    /// Share of their strength the legs give. The one that carries them then is the one that gives; standing on both, it is
    /// the one on the struck side. `load` is what each foot carries.
    pub fn legs(&mut self, load: [f64; 2], tick: u64, h: f64) -> [f64; 2] {
        if tick < self.from { return [1.0; 2]; }
        let far = (load[0] - load[1]) / (load[0] + load[1]).max(0.1);
        let near = *self.near.get_or_insert_with(|| if far.abs() > 0.3 { (far < 0.0) as usize } else {
            // Standing on both, the other one takes over what the first lets go of.
            self.knee[1] += 0.6 * (1.0 - self.knee[1]);
            self.side
        });
        let t = (tick - self.from) as f64 * h;
        let k = if t < 0.05 { t / 0.05 } else { (1.0 - (t - self.weak) / 0.25).clamp(0.0, 1.0) };
        std::array::from_fn(|i| 1.0 + (self.knee[(i != near) as usize] - 1.0) * k)
    }

    /// Where they want to be going, once the feet have caught on, and how much of the turn comes in `dt`.
    pub fn feet(&self, tick: u64, h: f64, dt: f64) -> Option<(V3, f64)> {
        if tick < self.feet || self.over(tick) { return None; }
        let k = (((tick - self.feet) as f64 * h - self.aside) / 0.35).clamp(0.0, 1.0);
        Some((self.first * (1.0 - k) + self.then * k, self.turn * dt / ((self.until - self.feet) as f64 * h)))
    }
}
