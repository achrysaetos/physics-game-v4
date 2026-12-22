//! Turns each simulation event into the sounds its physics makes.
//! Levels are peak pascal at one metre until `loud` maps them to the output.

mod action;
mod blast;
mod bullet;
mod glass;
mod people;
mod touch;

pub use action::{part_class, part_name, PARTS};
pub use people::People;

use crate::dsp::*;
use crate::engine::{Engine, Event};
use crate::materials::{Family, Mat};
use crate::room::*;
use crate::voices::*;

fn soft(m: &Mat) -> bool {
    m.family == Family::Soft
}

fn key(space: u64, id: i32) -> u64 {
    space << 32 | id as u32 as u64
}

const LOOSE: u64 = 1;
const FIXED: u64 = 2;
const GUN: u64 = 3;
const PERSON: u64 = 4;
const PAIR: u64 = 5;

impl Engine {
    pub fn on_event(&mut self, t: f64, ev: &Event, b: &Block) {
        // The same event replayed after a rewind plays the same, however the polls fell.
        let mut h = mix(self.seed ^ (ev[1] as f64 * 6000.0).round() as i64 as u64);
        for x in &ev[2..] {
            h = mix(h ^ x.to_bits() as u64);
        }
        h = mix(h ^ ev[0].to_bits() as u64);
        let mut rng = Rng::new(h);
        let at = [ev[6], ev[7], ev[8]];
        let dir = [ev[9], ev[10], ev[11]];
        let ids = (ev[2] as i32, ev[3] as i32);
        let mats = (self.mats.at(ev[4]), self.mats.at(ev[5]));
        let p = [ev[12], ev[13], ev[14], ev[15]];
        match ev[0] as i32 {
            1 => self.impact(t, ids, mats, at, p, &mut rng, b),
            2 if soft(&self.mats.list[mats.0]) || soft(&self.mats.list[mats.1]) => self.press(t, ids, mats, at, p, &mut rng),
            2 => self.rub(t, ids, mats, at, [p[0], p[1], p[3], 0.0], &mut rng),
            3 => self.rub(t, ids, mats, at, [p[0], p[1], p[3], p[2].max(1e-3)], &mut rng),
            4 => self.muzzle(t, at, dir, p, &mut rng),
            5 => self.part(t, ids.0, at, p, &mut rng),
            6 => self.bullet(t, mats, at, dir, p, &mut rng),
            7 => self.pass(t, at, p, &mut rng),
            8 => self.craze(t, ids.0, at, p[0], &mut rng),
            9 => self.collapse(t, ids.0, at, p[0], p[1], &mut rng),
            10 => {
                self.wound(t, at, p, &mut rng);
                self.hurt(t, ids.0, p, &mut rng);
            }
            11 => self.breath(ids.0, at, p, b),
            12 => self.cloth(t, ids.0, at, p, &mut rng),
            13 => self.crack(t, mats.0, at, p, &mut rng),
            _ => self.stats.dropped += 1,
        }
    }

    /// True when a source of `pa` at one metre would be lost under the room tone.
    pub(super) fn lost(&self, at: V3, pa: f32) -> bool {
        !self.raw && self.loud(pa) * pa / len(sub(at, self.me.pos)).max(0.3) < 4e-5
    }

    /// Debris thrown from a height, landing and bouncing on the floor below `at`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rain(&mut self, t: f64, at_e: usize, at: V3, up: f32, count: f32, f: (f32, f32), loss: f32, pa: f32, rng: Rng) {
        let mut r = rng;
        // The loudness a dropped case gets: a law per chip would make forty chips a hammer blow.
        let k = self.loud(100.0);
        let floor = [at[0], 0.02, at[2]];
        let mut e = [at_e; 3];
        for slot in e.iter_mut().skip(1) {
            let p = add(floor, [r.bi() * 0.6, 0.0, r.bi() * 0.6]);
            *slot = self.emitter(p, None);
        }
        let count = count * r.range(0.7, 1.4);
        self.add_shower(Shower { e, t0: t, rain: Rain::Fall { h0: up * 0.5, h1: up * 1.25 + 0.12, settle: 0.13 }, count, f, loss, amp: pa * k, spread: 0.95, rng: r });
    }

    /// Fibres or edges letting go one after another.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn split(&mut self, t: f64, e: usize, count: f32, amp: f32, tau: f32, f: (f32, f32), loss: f32, rng: Rng) {
        self.add_shower(Shower { e: [e; 3], t0: t, rain: Rain::Fade { tau }, count, f, loss, amp, spread: 0.7, rng });
    }
}

fn default_dims(m: &Mat) -> V3 {
    match m.family {
        Family::Metal => [2.0, 0.9, 0.0015],
        Family::Wood => [1.6, 0.6, 0.03],
        Family::Board => [2.4, 0.4, 0.0125],
        Family::Glass => [2.4, 2.0, 0.01],
        _ => [0.3, 0.2, 0.009],
    }
}

fn hash_place(p: V3) -> f32 {
    let q = p.map(|x| (x * 40.0).round() as i64 as u64);
    (mix(q[0] ^ mix(q[1] ^ mix(q[2]))) >> 40) as f32 / 16_777_216.0
}
