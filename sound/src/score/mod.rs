//! Turns each simulation event into the sounds its physics makes.
//! Levels are peak pascal at one metre until `loud` maps them to the output.

mod action;
mod blast;
mod bullet;
mod glass;
mod people;
mod rubble;
mod touch;

pub use action::{contact_named, Contact, CONTACTS};
pub use people::People;

use crate::dsp::*;
use crate::engine::{Engine, Event};
use crate::materials::{Family, Mat};
use crate::room::*;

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

/// How much louder than the loudness law has it the work of a bullet is drawn: 1.9 dB. By the law a
/// hit leaves its wall 16 to 24 dB under the shot that made it, where the room's answer to the shot
/// covers most of it.
const PUSH: f32 = 1.25;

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
            1 if self.piece(t, ids, mats, at, p, &mut rng) => {}
            1 => self.impact(t, ids, mats, at, p, &mut rng, b),
            2 if soft(&self.mats.list[mats.0]) || soft(&self.mats.list[mats.1]) => self.press(t, ids, mats, at, dir, p, &mut rng),
            2 => self.rub(t, ids, mats, at, p, 0.0, &mut rng),
            3 => self.rub(t, ids, mats, at, [p[0], p[1], 0.0, p[3]], p[2].max(1e-3), &mut rng),
            4 => self.muzzle(t, at, dir, p, &mut rng),
            5 => self.part(t, ids.0, at, p, &mut rng),
            6 => self.bullet(t, ids, mats, at, dir, p, &mut rng),
            7 => self.pass(t, at, p, &mut rng),
            8 => self.craze(t, ids.0, at, p[0], &mut rng),
            9 => self.collapse(t, ids.0, at, p[0], p[1], &mut rng),
            10 => {
                self.wound(t, at, p, &mut rng);
                self.hurt(t, ids.0, p, &mut rng);
            }
            11 => self.breath(ids.0, at, p, b, &rng),
            12 => self.cloth(t, ids.0, at, p, &mut rng),
            13 => self.crack(t, mats.0, at, p, &mut rng),
            _ => self.stats.dropped += 1,
        }
    }

    /// True when a source of `pa` at one metre would be lost under the room tone.
    pub(super) fn lost(&self, at: V3, pa: f32) -> bool {
        !self.raw && self.loud(pa) * pa / len(sub(at, self.me.pos)).max(0.3) < 4e-5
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
