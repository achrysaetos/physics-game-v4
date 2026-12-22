//! A piece of something brittle coming down: all its pitches at once, each fading at its own pace,
//! woken again by every corner that lands.

use crate::dsp::*;

pub const LINES: usize = 24;

/// One corner coming down: seconds after the voice begins, and what it gives each line, Pa.
pub struct Corner {
    pub t: f32,
    pub give: [f32; LINES],
}

pub struct Clink {
    pub e: usize,
    pub t0: f64,
    bank: Bank<LINES>,
    corners: Vec<Corner>,
    next: usize,
    /// Below this nobody misses it, Pa.
    floor: f32,
    pub level: f32,
}

impl Clink {
    /// `lines` are pitches and decays in 1/s. `corners` are in order of time.
    pub fn new(e: usize, t0: f64, lines: &[(f32, f32)], corners: Vec<Corner>, dt: f64) -> Self {
        let mut bank = Bank::new();
        bank.tune(dt, true);
        for (i, (f, sigma)) in lines.iter().enumerate().take(LINES) {
            bank.set_mode(i, *f, *sigma);
        }
        let most = corners.iter().map(|c| c.give.iter().map(|g| g * g).sum::<f32>().sqrt()).fold(0.0, f32::max);
        Clink { e, t0, bank, corners, next: 0, floor: 5e-3 * most, level: most }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        self.bank.tune(b.dt, false);
        let mut at = 0;
        while let Some(c) = self.corners.get(self.next) {
            let k = (self.t0 + c.t as f64 - b.t) / b.dt;
            if k >= b.n as f64 {
                break;
            }
            let k = (k.max(0.0) as usize).max(at);
            self.bank.free(&mut out[at..k]);
            at = k;
            self.bank.kick(1.0, &c.give);
            self.next += 1;
        }
        if self.next == 0 {
            return true;
        }
        self.bank.free(&mut out[at..b.n]);
        self.level = self.bank.level();
        self.level > self.floor || self.next < self.corners.len()
    }
}
