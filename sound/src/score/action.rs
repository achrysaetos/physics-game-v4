//! The mechanism of a gun: every contact between its parts.

use crate::dsp::*;
use crate::engine::Engine;
use crate::objects::*;
use crate::room::*;
use crate::voices::*;
use super::{key, GUN};

struct Part {
    name: &'static str,
    /// Contact length, s.
    len: f32,
    /// Centre and width (nepers) of the modes it wakes.
    f: f32,
    w: f32,
    gain: f32,
    /// Loose follow-up knocks.
    rattle: u32,
    /// Hiss of a sliding or spring part, relative to the knock.
    scrape: f32,
}

/// Words in a gun's contact names and the kind of sound each makes. The longest match wins.
pub const PARTS: [(&str, usize); 43] = [
    ("trigger", 0), ("sear", 1), ("hammer", 2), ("striker", 2), ("firing_pin", 2), ("disconnect", 1), ("reset", 1),
    ("rear", 3), ("buffer", 3), ("recoil", 3), ("lock", 4), ("battery", 4), ("forward", 4), ("close", 4), ("extractor", 5), ("eject", 5),
    ("catch", 6), ("slide_stop", 6), ("release", 6), ("mag_latch", 7), ("latch", 7), ("mag_seat", 7), ("mag_catch", 7), ("mag", 8),
    ("follower", 9), ("round", 9), ("feed", 9), ("strip", 9), ("chamber", 9), ("shell", 9), ("pump", 10), ("forend", 10), ("safety", 0), ("cam", 5),
    ("decock", 6), ("lug", 4), ("barrel_stop", 4), ("under_slide", 4), ("case_port", 5), ("magazine", 8), ("magazine_seat", 7), ("magazine_release", 7),
    ("magazine_latch", 7),
];

const SOUNDS: [Part; 11] = [
    Part { name: "trigger", len: 260e-6, f: 3200.0, w: 0.7, gain: 0.55, rattle: 0, scrape: 0.10 },
    Part { name: "sear", len: 90e-6, f: 5200.0, w: 0.7, gain: 0.8, rattle: 0, scrape: 0.0 },
    Part { name: "hammer", len: 70e-6, f: 4300.0, w: 0.9, gain: 1.0, rattle: 1, scrape: 0.0 },
    Part { name: "rear_stop", len: 230e-6, f: 1900.0, w: 1.0, gain: 1.0, rattle: 3, scrape: 0.12 },
    Part { name: "lock_up", len: 120e-6, f: 2900.0, w: 1.0, gain: 1.0, rattle: 2, scrape: 0.10 },
    Part { name: "extractor", len: 60e-6, f: 6500.0, w: 0.7, gain: 0.7, rattle: 0, scrape: 0.0 },
    Part { name: "slide_catch", len: 90e-6, f: 3600.0, w: 0.9, gain: 1.0, rattle: 1, scrape: 0.0 },
    Part { name: "mag_latch", len: 130e-6, f: 3100.0, w: 0.8, gain: 1.0, rattle: 1, scrape: 0.15 },
    Part { name: "mag_body", len: 300e-6, f: 1500.0, w: 0.9, gain: 0.8, rattle: 2, scrape: 0.35 },
    Part { name: "round", len: 150e-6, f: 3900.0, w: 0.8, gain: 0.7, rattle: 1, scrape: 0.30 },
    Part { name: "pump", len: 280e-6, f: 1250.0, w: 1.1, gain: 1.1, rattle: 3, scrape: 0.45 },
];

pub fn part_class(name: &str) -> usize {
    let n = name.to_lowercase();
    PARTS.iter().filter(|p| n.contains(p.0)).max_by_key(|p| p.0.len()).map(|p| p.1).unwrap_or(4)
}

pub fn part_name(class: usize) -> &'static str {
    SOUNDS[class.min(SOUNDS.len() - 1)].name
}

impl Engine {
    pub(super) fn part(&mut self, t: f64, gun: i32, at: V3, p: [f32; 4], rng: &mut Rng) {
        let (energy, speed) = (p[1].max(0.0), p[2].abs().max(0.02));
        let id = p[3] as i32;
        let class = self.gun_sounds.get(&(gun, id)).or_else(|| self.gun_sounds.get(&(-1, id))).copied().unwrap_or(id.rem_euclid(SOUNDS.len() as i32) as usize);
        let s = &SOUNDS[class.min(SOUNDS.len() - 1)];
        let j = (2.0 * energy / speed).min(4.0);
        if j < 1e-6 {
            return;
        }
        let long = self.known.get(&gun).map(|k| k.mass > 1.6).unwrap_or(class == 10);
        let i = self.thing(key(GUN, gun), at, |e, rng| {
            let steel = e.mats.list[e.mats.id("steel")];
            let mass = if long { 3.2 } else { 0.9 };
            What::new(Ring::Made(std::rc::Rc::new(made(Kind::Gun { long }, &steel, mass, rng))), 1e-4, rng)
        });
        // Harder knocks are shorter and brighter.
        let bright = (speed / 2.0).clamp(0.05, 6.0).powf(0.2);
        let len = s.len / bright;
        let body = &mut self.bodies[i];
        let pa = body.mode_sum() * j * 0.42 * s.gain;
        let k = if self.raw { 1.0 } else { self.loud(pa) } * s.gain;
        let body = &mut self.bodies[i];
        let e = body.e;
        body.strike(t, len, j * k, 0.9e-3, 0.0, rng.uni(), Some((s.f * bright, s.w)));
        let mut when = t;
        for n in 0..s.rattle {
            when += (rng.expo() * 0.0024 + 0.0004) as f64;
            let share = rng.range(0.06, 0.28) / (1.0 + 0.5 * n as f32);
            body.strike(when, len * rng.range(0.4, 0.9), j * k * share, 0.0, 0.0, rng.uni(), Some((s.f * 1.4, s.w)));
        }
        let peak = pa * k / s.gain;
        let r = Rng::new(rng.next() as u64);
        self.add_burst(Burst::new(e, t, len, 0.0012, s.f * 1.9, 0.7, peak * 0.16, r));
        if s.scrape > 0.0 {
            let r = Rng::new(rng.next() as u64);
            self.add_burst(Burst::new(e, t, 0.004, 0.018, rng.range(2400.0, 4200.0), 0.6, peak * 0.10 * s.scrape, r));
        }
    }
}
