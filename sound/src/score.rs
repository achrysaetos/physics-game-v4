//! Turns each simulation event into the sounds its physics makes.
//! Levels are peak pascal at one metre until `loud` maps them to the output.

use crate::dsp::*;
use crate::engine::{Engine, Event};
use crate::materials::{Family, Mat};
use crate::objects::*;
use crate::room::*;
use crate::voices::*;

struct Gun {
    bore: f32,
    barrel: f32,
    calibre: f32,
    bullet_len: f32,
    /// Peak of the escaping gas noise, Hz.
    jet: f32,
    /// Level of that noise against the shock.
    hiss: f32,
    /// Centre of the rumble from gas burning outside the muzzle, Hz, and its level.
    boom: f32,
    flash: f32,
}

const GUNS: [Gun; 3] = [
    Gun { bore: 6.36e-5, barrel: 0.102, calibre: 9.0e-3, bullet_len: 0.0155, jet: 1900.0, hiss: 0.13, boom: 520.0, flash: 0.24 },
    Gun { bore: 2.55e-5, barrel: 0.368, calibre: 5.7e-3, bullet_len: 0.0230, jet: 3900.0, hiss: 0.40, boom: 430.0, flash: 0.26 },
    Gun { bore: 2.69e-4, barrel: 0.470, calibre: 18.5e-3, bullet_len: 0.0250, jet: 950.0, hiss: 0.15, boom: 215.0, flash: 0.30 },
];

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
            2 => self.rub(t, ids, mats, at, [p[0], p[1], p[3], 0.0], &mut rng),
            3 => self.rub(t, ids, mats, at, [p[0], p[1], p[3], p[2].max(1e-3)], &mut rng),
            4 => self.muzzle(t, at, dir, p, &mut rng),
            5 => self.part(t, ids.0, at, p, &mut rng),
            6 => self.bullet(t, mats, at, dir, p, &mut rng),
            7 => self.pass(t, at, p, &mut rng),
            8 => self.craze(t, ids.0, at, p[0], &mut rng),
            9 => self.collapse(t, ids.0, at, p[0], p[1], &mut rng),
            10 => self.wound(t, at, p, &mut rng),
            11 => self.breath(ids.0, at, p, b),
            12 => self.cloth(ids.0, at, p, b),
            13 => self.crack(t, mats.0, at, p, &mut rng),
            _ => self.stats.dropped += 1,
        }
    }

    /// True when a source of `pa` at one metre would be lost under the room tone.
    fn lost(&self, at: V3, pa: f32) -> bool {
        !self.raw && self.loud(pa) * pa / len(sub(at, self.me.pos)).max(0.3) < 4e-5
    }

    #[allow(clippy::too_many_arguments)]
    fn impact(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, p: [f32; 4], rng: &mut Rng, b: &Block) {
        let [j, v, mass, radius] = [p[0].abs(), p[1].abs(), p[2].max(1e-5), p[3]];
        if j <= 0.0 {
            return;
        }
        let (ma, mb) = (self.mats.list[mats.0], self.mats.list[mats.1]);
        if soft(&ma) || soft(&mb) {
            let (soft_side, other, other_id, other_mat) = if soft(&ma) { (mats.0, mb, ids.1, mats.1) } else { (mats.1, ma, ids.0, mats.0) };
            self.thud(t, soft_side, other, other_id, other_mat, at, j, v, mass, rng);
            return;
        }
        let stiff = pair_stiffness(&ma, &mb);
        let tip = if radius > 1e-4 { radius.min(0.05) } else { 1.5e-3 };
        // Grit and paste crush before stone bites, so rough floors give longer, duller contacts than tile.
        let crush = |m: &Mat, id: usize| if m.family == Family::Stone && self.mats.name(id) != "tile" { 1.7 } else { 1.0 };
        let len = contact_time(mass, tip, stiff, v) * rng.range(0.88, 1.15) * crush(&ma, mats.0) * crush(&mb, mats.1);

        let tiny = |m: &Mat, id: i32| id > 0 && (mass < 0.0022 || (matches!(m.family, Family::Glass | Family::Stone | Family::Board) && mass < 0.09));
        if tiny(&ma, ids.0) || tiny(&mb, ids.1) {
            self.crumb(t, if tiny(&ma, ids.0) { ma } else { mb }, mass, j, len, at, rng, b);
            return;
        }
        for (id, m, mat, other) in [(ids.0, ma, mats.0, ids.1), (ids.1, mb, mats.1, ids.0)] {
            if id > 0 {
                let lighter = other <= 0 || id == ids.0;
                let mm = if lighter { mass } else { mass * 4.0 };
                self.knock_loose(t, id, &m, mat, mm, j, len, at, rng);
            } else {
                self.knock_fixed(t, &m, mat, j, len, at, rng);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn knock_loose(&mut self, t: f64, id: i32, m: &Mat, mat: usize, mass: f32, j: f32, len: f32, at: V3, rng: &mut Rng) {
        let known = self.known.get(&id).copied();
        let mass = known.map(|k| k.mass).unwrap_or(mass);
        let kind = kind_of(m, self.mats.name(mat), mass, known.as_ref());
        let volume = mass / m.rho * if matches!(kind, Kind::Case { .. } | Kind::Tin { .. }) { 4.0 } else { 1.0 };
        let accel = 1.2 * volume / (4.0 * std::f32::consts::PI * 344.0 * mass) * 0.12;
        let click = accel * 2.0 * j / len * 3.0 / len;
        let i = self.body(key(LOOSE, id), at, |e, rng| {
            let m = &e.mats.list[mat];
            let hold = match kind {
                Kind::Case { .. } => 75.0,
                Kind::Hull { .. } => 60.0,
                Kind::Tin { .. } => 50.0,
                Kind::Gun { .. } => 60.0,
                _ => 110.0,
            };
            (modes(kind, m, mass, rng), hold)
        });
        let pa = self.bodies[i].mode_sum() * j * 0.6 + click;
        if self.lost(at, pa) {
            return;
        }
        let g = self.loud(pa);
        let body = &mut self.bodies[i];
        body.strike(t, len, j * g, 0.0, accel, rng.uni(), None);
        let chatter = match kind {
            Kind::Gun { .. } => 4,
            Kind::Tin { .. } => 2,
            Kind::Case { full: false, .. } => 1,
            _ => 0,
        };
        let mut when = t;
        for k in 0..chatter {
            when += rng.expo() as f64 * if matches!(kind, Kind::Case { .. }) { 0.0009 } else { 0.0022 };
            let share = rng.range(0.08, 0.35) / (1.0 + 0.4 * k as f32);
            body.strike(when, len * rng.range(0.5, 1.0), j * g * share, 0.0, accel, rng.uni(), None);
        }
        // Too slow to leave the floor again: the object is resting and its ring is choked.
        if j / mass < 0.12 {
            body.held_until = t + 0.4;
        }
    }

    fn knock_fixed(&mut self, t: f64, m: &Mat, mat: usize, j: f32, len: f32, at: V3, rng: &mut Rng) {
        let (id, dims) = match self.room.solid_at(at, mat) {
            Some((i, s)) => (i as i32, s.dims()),
            None => (1000 + mat as i32, default_dims(m)),
        };
        let direct = 1.2 / (2.0 * std::f32::consts::PI * backing(m, dims[2])) * 0.5;
        let push = direct * 2.0 * j / len;
        if m.family == Family::Stone && self.mats.name(mat) != "tile" {
            if self.lost(at, push) {
                return;
            }
            let g = self.loud(push);
            let e = self.emitter(at, None);
            self.add_shock(Shock { e, t0: t, p: push * g, wave: Wave::Push { t: len } });
            // Grains crushed under the contact, which is what makes concrete sound dry.
            let grit = Burst::new(e, t, len * 0.4, len * 2.0 + 0.0006, rng.range(2600.0, 5200.0), 0.5, push * g * 0.55, *rng);
            self.add_burst(grit);
            return;
        }
        let i = self.fixed_body(id, mat, dims, at);
        let pa = self.bodies[i].mode_sum() * j * 0.6 + push;
        if self.lost(at, pa) {
            return;
        }
        let g = self.loud(pa);
        let slow = if matches!(m.family, Family::Wood | Family::Board) { 1.5 } else { 1.0 };
        self.bodies[i].strike(t, len * slow, j * g, direct * 0.5, 0.0, hash_place(at), None);
    }

    fn fixed_body(&mut self, id: i32, mat: usize, dims: V3, at: V3) -> usize {
        self.body(key(FIXED, id), at, |e, rng| {
            let m = e.mats.list[mat];
            let (kind, mass) = match m.family {
                Family::Metal => {
                    let (a, b, h) = (dims[0].max(0.2), dims[1].max(0.03), dims[2].min(0.006).max(0.0012));
                    (Kind::Sheet { a, b, h }, m.rho * a * b * h * 1.6)
                }
                Family::Stone => (Kind::Sheet { a: 0.17, b: 0.11, h: 0.009 }, 0.12),
                _ => {
                    let (a, b, h) = (dims[0].clamp(0.2, 2.4), dims[1].clamp(0.04, 0.8), dims[2].clamp(0.004, 0.05));
                    (Kind::Sheet { a, b, h }, m.rho * a * b * h)
                }
            };
            let mut list = modes(kind, &m, mass, rng);
            // Fixings, neighbours and the wall behind take energy out of anything built in.
            let extra = match m.family {
                Family::Metal => 1.6,
                Family::Glass => 45.0,
                Family::Stone => 420.0,
                Family::Board => 60.0,
                _ => 38.0,
            };
            for m in &mut list {
                m.sigma += extra;
            }
            (list, 30.0)
        })
    }

    /// Dice of glass, chips, crumbs of plaster: a click and a partial or two.
    #[allow(clippy::too_many_arguments)]
    fn crumb(&mut self, t: f64, m: Mat, mass: f32, j: f32, len: f32, at: V3, rng: &mut Rng, b: &Block) {
        let size = (mass / m.rho).cbrt();
        let c = (m.e / m.rho).sqrt();
        let flat = if m.family == Family::Glass { 0.16 } else { 0.24 };
        let f = (flat * c / size * rng.range(0.6, 1.5)).min(60_000.0);
        let pa = 34.0 * j * (0.4 / (f * len)).clamp(0.15, 1.0);
        if self.lost(at, pa) {
            return;
        }
        let a = pa * self.loud(pa);
        let e = self.emitter(at, None);
        let click = (0.32 / len).min(b.top() * 0.9);
        let out = &mut self.emitters[e].inp[..b.n];
        let pool = &mut self.pools[e];
        pool.strike(b, t, click, click * 2.2, a, out);
        for k in 0..2 {
            let f = f * [1.0, 1.7][k] * rng.range(0.9, 1.1);
            pool.strike(b, t, f, std::f32::consts::PI * f * (m.eta * 2.5 + 0.004), a * [0.7, 0.4][k], out);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn thud(&mut self, t: f64, mat: usize, other: Mat, other_id: i32, other_mat: usize, at: V3, j: f32, v: f32, mass: f32, rng: &mut Rng) {
        let name = self.mats.name(mat);
        let foot = matches!(name, "sole" | "rubber" | "leather") && mass < 6.0;
        let flesh = matches!(name, "cloth" | "skin" | "kevlar");
        let hard = !soft(&other);
        let heavy = (mass / 10.0).clamp(0.03, 6.0);
        let pa = 0.030 * (j / 2.0).powf(0.8) * if foot { 1.3 } else { 1.0 } * if hard { 1.0 } else { 0.5 };
        if self.lost(at, pa) {
            return;
        }
        let g = self.loud(pa);
        let e = self.emitter(at, None);
        let len = if foot { rng.range(0.0035, 0.0055) } else { (0.010 * heavy.powf(0.25) / v.max(0.3).powf(0.3)).clamp(0.004, 0.03) };
        let set: &[(f32, f32, f32)] = if foot {
            &[(92.0, 60.0, 0.55), (175.0, 75.0, 0.8), (300.0, 100.0, 1.0), (560.0, 170.0, 1.1), (1050.0, 320.0, 0.9), (1900.0, 600.0, 0.7)]
        } else {
            &[(62.0, 36.0, 0.55), (98.0, 44.0, 0.75), (152.0, 60.0, 1.0), (235.0, 85.0, 1.0), (380.0, 130.0, 0.9), (640.0, 230.0, 0.6)]
        };
        let low = if foot { 1.0 } else { heavy.powf(-0.16) };
        let list: Vec<Mode> = set
            .iter()
            .map(|(f, s, a)| Mode { f: f * low * rng.range(0.92, 1.08), sigma: s * rng.range(0.85, 1.2), gain: *a })
            .collect();
        let dt = self.dt();
        let k = key(PAIR, (rng.next() >> 1) as i32) ^ t.to_bits();
        let mut body = Body::new(k, e, at, &list, 0.0, dt, rng.next() as u64, t);
        let edge = if foot { len * 0.22 } else { len * 0.45 };
        body.strike(t, edge, pa * g * 0.75, 0.0, 0.0, rng.uni(), None);
        self.bodies.push(body);

        let slap = pa * g * (v / 3.0).clamp(0.1, 1.6);
        if flesh {
            self.add_burst(Burst::new(e, t, 0.0012, 0.011 * heavy.powf(0.2), rng.range(420.0, 800.0), 0.6, slap * 0.80, *rng).low());
            let r = Rng::new(rng.next() as u64);
            self.add_burst(Burst::new(e, t, 0.004, rng.range(0.04, 0.09), rng.range(1900.0, 3000.0), 0.5, slap * 0.09, r));
        } else if foot {
            let bright = if hard { 1.0 } else { 0.3 };
            self.add_burst(Burst::new(e, t, 0.0004, 0.0035, rng.range(900.0, 1700.0), 0.6, pa * g * 0.50 * bright, *rng));
            if other.family == Family::Stone {
                let r = Rng::new(rng.next() as u64);
                let n = (4.0 + 9.0 * j).min(38.0) * rng.range(0.6, 1.4);
                self.add_shower(Shower { e: [e; 3], t0: t, rain: Rain::Fade { tau: rng.range(0.025, 0.06) }, count: n, f: (2200.0, 9500.0), loss: 0.16, amp: pa * g * 0.10, spread: 0.7, rng: r });
            }
        }
        if hard {
            let lent = contact_time(mass.min(3.0), 0.02, 4e6, v).max(len * 0.5);
            if other_id > 0 {
                self.knock_loose(t, other_id, &other, other_mat, mass, j * 0.3, lent, at, rng);
            } else if other.family != Family::Stone {
                self.knock_fixed(t, &other, other_mat, j * 0.6, lent, at, rng);
            }
        }
    }

    fn rub(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, p: [f32; 4], rng: &mut Rng) {
        let [force, speed, dur, radius] = p;
        let (ma, mb) = (self.mats.list[mats.0], self.mats.list[mats.1]);
        let (force, speed) = (force.abs().min(3000.0), speed.abs());
        if speed < 0.004 || force <= 0.0 {
            return;
        }
        let until = t + (dur.clamp(0.0, 0.1) as f64 * 1.6).max(0.006);
        if soft(&ma) || soft(&mb) {
            let sole = [mats.0, mats.1].iter().any(|m| matches!(self.mats.name(*m), "sole" | "rubber"));
            let pa = if sole { 0.0022 } else { 0.0011 } * (force / 50.0).powf(0.4) * speed.min(4.0).powf(0.9);
            if self.lost(at, pa * 2.0) {
                return;
            }
            let g = self.loud(pa * 3.0);
            let e = self.emitter(at, None);
            let k = key(PAIR, ids.0.wrapping_mul(7919) ^ ids.1);
            let i = self.scuff(k, e);
            let s = &mut self.scuffs[i];
            s.until = until;
            s.rms = pa * g;
            s.f = if sole { 900.0 + 1300.0 * speed.min(2.0) } else { 700.0 + 900.0 * speed.min(2.5) };
            s.q = 0.45;
            s.crackle = if sole { 0.8 } else { 0.6 };
            return;
        }
        let mass = force / 9.81;
        let grain = (ma.grain + mb.grain) * if radius > 0.0 { 3.2 } else { 1.3 };
        let len = contact_time(mass.max(2e-4), 1.0e-3, pair_stiffness(&ma, &mb), (0.12 * speed).max(0.02));
        let rough = (speed / 0.6).powf(1.1).min(1.0) * if radius > 0.0 { 0.85 } else { 0.42 };
        for (id, m, mat) in [(ids.0, ma, mats.0), (ids.1, mb, mats.1)] {
            let i = if id > 0 {
                let known = self.known.get(&id).copied();
                let mass = known.map(|k| k.mass).unwrap_or(mass);
                let kind = kind_of(&m, self.mats.name(mat), mass, known.as_ref());
                self.body(key(LOOSE, id), at, |_, rng| (modes(kind, &m, mass, rng), 75.0))
            } else if m.family == Family::Stone {
                continue;
            } else {
                let (sid, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                self.fixed_body(sid, mat, dims, at)
            };
            let rate = (speed / grain).min(9000.0);
            let pa = self.bodies[i].mode_sum() * rough * force / rate.max(1.0);
            if self.lost(at, pa * 3.0) {
                continue;
            }
            let loud = self.loud(pa);
            let direct = if id <= 0 { 1.2 / (6.28 * backing(&m, 0.03)) * 0.5 } else { 0.0 };
            let body = &mut self.bodies[i];
            if rng.uni() < 0.06 || body.bank.gain[0] == 0.0 {
                body.strike(t, len, 0.0, 0.0, 0.0, rng.uni(), None);
            }
            body.rub = Rubbing { until, force, speed, grain, rough, radius, contact: len, direct, loud };
            // Spinning up on its rim, a case touches at a point and keeps singing.
            let on_rim = radius > 0.0 && speed / radius > 60.0;
            body.held_until = if on_rim { 0.0 } else { until + 0.02 };
        }
    }

    fn scuff(&mut self, key: u64, e: usize) -> usize {
        if let Some(i) = self.scuffs.iter().position(|s| s.key == key) {
            self.scuffs[i].e = e;
            return i;
        }
        if self.scuffs.len() >= 12 {
            let i = (0..self.scuffs.len()).min_by(|a, b| self.scuffs[*a].level().total_cmp(&self.scuffs[*b].level())).unwrap();
            self.scuffs.swap_remove(i);
        }
        self.scuffs.push(Scuff::new(key, e, mix(self.seed ^ key)));
        self.scuffs.len() - 1
    }

    fn muzzle(&mut self, t: f64, at: V3, dir: V3, p: [f32; 4], rng: &mut Rng) {
        let g = &GUNS[(p[0].max(0.0) as usize).min(2)];
        let (pe, gas, v) = (p[1].max(1e5), p[2].max(1e-5), p[3].max(30.0));
        let axis = unit(dir, [1.0, 0.0, 0.0]);
        // Blast scaling after Fansler: the length set by how fast energy leaves the bore.
        let power = 1.25 / 0.25 * pe * v * g.bore * (1.0 + 0.125 * (v / 1000.0).powi(2));
        let reach = (power / (101_325.0 * 344.0)).sqrt();
        let side = 0.626 * reach;
        let ps = 2.05e4 * side.powf(1.25) * rng.range(0.93, 1.07);
        let r0 = (gas * 2.0e6 / 101_325.0).cbrt();
        let slow = g.barrel / (pe / 7.0e7).powf(0.25).clamp(0.4, 1.2) / 1000.0;
        let plus = (0.32 * r0 / 344.0 + 0.35 * slow) * rng.range(0.92, 1.08);
        let empty = gas * 0.4 / (pe / 330_000.0 * 0.6 * g.bore * 900.0);
        let e = self.emitter(at, Some(axis));
        let k = self.loud(ps);
        let ps = ps * k;
        let lead = (g.barrel / 344.0 - g.barrel / (0.5 * v).max(344.0)).max(0.0) * 0.35;
        for i in 0..2 {
            let w = rng.range(0.04, 0.10) / (1.0 + i as f32);
            self.add_shock(Shock { e, t0: t, p: ps * w, wave: Wave::Blast { t: plus * 0.35, b: 1.6 } });
        }
        let t0 = t + (lead * rng.range(0.8, 1.2)) as f64;
        self.add_shock(Shock { e, t0, p: ps, wave: Wave::Blast { t: plus, b: rng.range(1.0, 1.35) } });
        // Gas leaves in lumps: later, weaker shocks no two shots share.
        let mut when = t0;
        for i in 0..3 {
            when += (plus * rng.range(0.7, 2.6)) as f64;
            let w = rng.range(0.05, 0.22) / (1.0 + 0.5 * i as f32);
            self.add_shock(Shock { e, t0: when, p: ps * w, wave: Wave::Blast { t: plus * rng.range(0.3, 0.8), b: 1.4 } });
        }
        let mut child = |s: u64| Rng::new(mix(rng.next() as u64 ^ s));
        let (r1, r2, r3, r4) = (child(1), child(2), child(3), child(4));
        self.add_burst(Burst::new(e, t0, 0.00012, 0.0009 + 1.5 * empty, g.jet * rng.range(0.85, 1.2), 0.42, ps * g.hiss, r1));
        self.add_burst(Burst::new(e, t0, 0.0006, 0.0035 + 3.0 * empty, g.jet * 0.42 * rng.range(0.85, 1.2), 0.5, ps * g.hiss * 0.4, r2));
        // The gas mixes with air and burns again a millisecond later: a swell that repeats, with a
        // rumble that does not.
        let flash = g.flash * rng.spread(0.14);
        let swell = 1.2 / g.boom * rng.range(0.92, 1.09);
        self.add_shock(Shock { e, t0: t0 + 3.5 * plus as f64, p: ps * flash, wave: Wave::Swell { t: swell } });
        self.add_burst(Burst::new(e, t0, 0.0011, 0.0065 + 6.0 * plus, g.boom * rng.range(0.85, 1.2), 0.8, ps * 0.26 * flash, r3).low());
        self.add_burst(Burst::new(e, t0, 0.004, 0.030, 700.0, 0.4, ps * 0.0035, r4));

        let m = v / 344.0;
        if m > 1.02 {
            let me = self.me.pos;
            let to = sub(me, at);
            let along = dot(to, axis);
            let off = len(sub(to, mul(axis, along))).max(0.25);
            let src = along - off / (m * m - 1.0).sqrt();
            let far = self.room.flight(at, axis);
            if src > 0.05 && src < far {
                let from = add(at, mul(axis, src));
                let when = t + (src / v) as f64;
                self.crack_from_muzzle.retain(|c| c.0 > self.now - 0.1);
                self.crack_from_muzzle.push((when + (len(sub(me, from)) / 344.0) as f64, from));
                self.snap(when, from, off, v, g, rng);
            }
        }
    }

    /// Ballistic shock (Whitham): short N-wave from the point on the path the listener hears.
    fn snap(&mut self, t: f64, from: V3, off: f32, v: f32, g: &Gun, rng: &mut Rng) {
        let m = v / 344.0;
        let b = m * m - 1.0;
        if b <= 0.02 {
            return;
        }
        let lq = g.bullet_len.powf(0.25);
        let p = 0.53 * 101_325.0 * b.powf(0.125) * g.calibre / (off.powf(0.75) * lq);
        let dur = 1.82 * m * off.powf(0.25) * g.calibre / (344.0 * b.powf(0.375) * lq);
        let r = len(sub(self.me.pos, from)).max(0.2);
        let pa = p * r * 0.8;
        let k = self.loud(pa);
        let e = self.emitter(from, None);
        self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Crack { t: dur * rng.range(0.94, 1.06) } });
        let r = Rng::new(rng.next() as u64);
        self.add_burst(Burst::new(e, t, 0.0001, 0.0016, 5200.0, 0.5, pa * k * 0.06, r));
    }

    fn pass(&mut self, t: f64, at: V3, p: [f32; 4], rng: &mut Rng) {
        let (off, v) = (p[0].max(0.15), p[1]);
        if v > 344.0 * 1.02 {
            let near = |c: &(f64, V3)| (c.0 - t).abs() < 0.03 && len(sub(c.1, at)) < 3.0;
            if self.crack_from_muzzle.iter().any(near) {
                return;
            }
            let g = if v > 550.0 { &GUNS[1] } else { &GUNS[0] };
            self.snap(t, at, off, v, g, rng);
        } else if v > 30.0 {
            let pa = 1.2 * (v / 300.0).powi(3) / off;
            let k = self.loud(pa);
            let e = self.emitter(at, None);
            self.add_burst(Burst::new(e, t, off / v, off / v * 1.6, (0.8 * v / off).clamp(900.0, 6500.0), 0.8, pa * k, *rng));
        }
    }

    fn part(&mut self, t: f64, gun: i32, at: V3, p: [f32; 4], rng: &mut Rng) {
        let (energy, speed) = (p[1].max(0.0), p[2].abs().max(0.02));
        let id = p[3] as i32;
        let class = self.gun_sounds.get(&(gun, id)).or_else(|| self.gun_sounds.get(&(-1, id))).copied().unwrap_or(id.rem_euclid(SOUNDS.len() as i32) as usize);
        let s = &SOUNDS[class.min(SOUNDS.len() - 1)];
        let j = (2.0 * energy / speed).min(4.0);
        if j < 1e-6 {
            return;
        }
        let long = self.known.get(&gun).map(|k| k.mass > 1.6).unwrap_or(class == 10);
        let i = self.body(key(GUN, gun), at, |e, rng| {
            let steel = e.mats.list[e.mats.id("steel")];
            let mass = if long { 3.2 } else { 0.9 };
            (modes(Kind::Gun { long }, &steel, mass, rng), 0.0)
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

    fn bullet(&mut self, t: f64, mats: (usize, usize), at: V3, n: V3, p: [f32; 4], rng: &mut Rng) {
        let mat = if self.mats.name(mats.0) == "lead" || self.mats.name(mats.0) == "copper" { mats.1 } else { mats.0 };
        let m = self.mats.list[mat];
        let (lost, vin, vout, how) = (p[0].max(0.0), p[1].max(1.0), p[2], p[3] as i32);
        let hit = (lost / 450.0).clamp(0.02, 6.0).sqrt();
        let mass = (2.0 * lost / (vin * vin - vout * vout).max(vin * vin * 0.05)).clamp(0.002, 0.04);
        let e = self.emitter(at, None);
        let j = mass * (vin - vout * if how == 2 { 0.7 } else { 1.0 }).max(0.0);
        let mut kid = |s: u64| Rng::new(mix(rng.next() as u64 ^ s));
        let (r1, r2, r3, r4) = (kid(1), kid(2), kid(3), kid(4));
        let up = at[1].max(0.05);
        let name = self.mats.name(mat).to_string();
        match (m.family, name.as_str()) {
            (Family::Stone, _) => {
                let hard = match name.as_str() {
                    "plaster" => 0.5,
                    "brick" => 0.8,
                    "tile" => 1.25,
                    _ => 1.0,
                };
                let pa = 60.0 * hit * hard;
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Blast { t: 45e-6 / hard, b: 1.2 } });
                self.add_burst(Burst::new(e, t, 0.00004, 0.0011, 3600.0 * hard * rng.range(0.85, 1.2), 0.5, pa * k * 0.62, r1));
                self.add_burst(Burst::new(e, t, 0.0003, 0.006, 900.0 * hard * rng.range(0.85, 1.2), 0.6, pa * k * 0.10, r2));
                self.add_burst(Burst::new(e, t, 0.0005, 0.005, 260.0, 0.9, pa * k * 0.045, r3).low());
                self.rain(t + 0.02, e, at, up, 46.0 * hit * hard, (2400.0 * hard, 10_500.0), 0.05 / hard, 0.16, r4);
                if name == "tile" {
                    let i = self.fixed_body(1000 + mat as i32, mat, default_dims(&m), at);
                    let g = self.bodies[i].mode_sum() * j * 0.25;
                    let k = self.loud(g);
                    self.bodies[i].strike(t, 40e-6, j * k * 0.25, 0.0, 0.0, rng.uni(), None);
                }
            }
            (Family::Board | Family::Paper, _) => {
                let pa = 16.0 * hit.powf(0.7);
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Push { t: 0.0011 * rng.range(0.85, 1.2) } });
                self.add_burst(Burst::new(e, t, 0.00025, 0.0038, rng.range(620.0, 860.0), 0.7, pa * k * 0.50, r1));
                self.add_burst(Burst::new(e, t, 0.0002, 0.0016, rng.range(2100.0, 3000.0), 0.6, pa * k * 0.16, r2));
                let (id, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                let i = self.fixed_body(id, mat, dims, at);
                let g = self.bodies[i].mode_sum() * j * 0.6;
                let k = self.loud(g.max(1.0));
                self.bodies[i].strike(t, 0.0011, j * k, 0.0, 0.0, rng.uni(), None);
                self.rain(t + 0.01, e, at, up, 70.0 * hit, (650.0, 3600.0), 0.35, 0.05, r3);
            }
            (Family::Metal, _) => {
                let (id, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                let i = self.fixed_body(id, mat, dims, at);
                let pa = 70.0 * hit;
                let g = self.bodies[i].mode_sum() * j * 0.5 + pa;
                let k = self.loud(g);
                self.bodies[i].strike(t, 85e-6 * rng.range(0.85, 1.2), j * k, 0.0, 0.0, rng.uni(), None);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Blast { t: 38e-6, b: 1.2 } });
                self.add_burst(Burst::new(e, t, 0.00003, 0.0009, 5200.0 * rng.range(0.85, 1.2), 0.6, pa * k * 0.4, r1));
                self.rain(t + 0.01, e, at, up, 9.0 * hit, (5200.0, 14_000.0), 0.006, 0.02, r2);
            }
            (Family::Wood, _) => {
                let pa = 30.0 * hit;
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Push { t: 0.00055 * rng.range(0.85, 1.2) } });
                self.add_burst(Burst::new(e, t, 0.0001, 0.0024, rng.range(900.0, 1500.0), 0.7, pa * k * 0.35, r1));
                let (id, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                let i = self.fixed_body(id, mat, dims, at);
                let g = self.bodies[i].mode_sum() * j * 0.6;
                let k2 = self.loud(g);
                self.bodies[i].strike(t, 0.00055, j * k2, 0.0, 0.0, rng.uni(), None);
                self.split(t, e, 5.0 * hit, pa * k * 0.30, 0.009, (900.0, 4200.0), 0.10, r2);
                self.rain(t + 0.02, e, at, up, 12.0 * hit, (1400.0, 5000.0), 0.10, 0.05, r3);
            }
            (Family::Glass, _) => {
                let pa = 18.0 * hit.max(0.4);
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Blast { t: 35e-6, b: 1.2 } });
                self.add_burst(Burst::new(e, t, 0.00003, 0.0012, 7200.0 * rng.range(0.85, 1.2), 0.4, pa * k * 0.75, r1));
                let (id, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                let i = self.fixed_body(id, mat, dims, at);
                let g = self.bodies[i].mode_sum() * j * 0.6;
                let k2 = self.loud(g.max(1.0));
                self.bodies[i].strike(t, 0.0003, j * k2, 0.0, 0.0, rng.uni(), None);
                if name == "glass_annealed" {
                    self.split(t, e, 60.0 * hit, pa * k * 0.30, 0.010, (2600.0, 15_000.0), 0.05, r2);
                    self.rain(t + 0.01, e, at, up, 45.0 * hit, (3200.0, 14_000.0), 0.03, 0.12, r3);
                }
            }
            (Family::Plastic, _) => {
                let pa = 9.0 * hit;
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Push { t: 0.0004 } });
                self.add_burst(Burst::new(e, t, 0.0001, 0.0022, rng.range(1300.0, 2200.0), 0.8, pa * k * 0.4, r1));
            }
            (Family::Soft, _) => {
                let armour = name == "kevlar";
                let pa = if armour { 7.0 } else { 3.4 } * hit.powf(0.6);
                let k = self.loud(pa);
                let len = if armour { 0.0016 } else { 0.0010 };
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Push { t: len } });
                self.add_burst(Burst::new(e, t, 0.0004, if armour { 0.009 } else { 0.006 }, rng.range(230.0, 380.0), 0.8, pa * k * 0.45, r1).low());
                self.add_burst(Burst::new(e, t, 0.0002, 0.0022, rng.range(1000.0, 1700.0), 0.6, pa * k * 0.16, r2));
            }
        }
        if how == 2 && vout > 60.0 {
            let d = unit(n, [0.0, 1.0, 0.0]);
            let life = (self.room.flight(add(at, mul(d, 0.05)), d) / vout).clamp(0.02, 0.45);
            let pa = 1.6 * (vout / 250.0);
            let k = self.loud(pa);
            let seed = Rng::new(rng.next() as u64);
            let f = rng.range(2300.0, 5200.0) * (vout / 300.0).powf(0.5);
            self.whines.push(Whine { e, t0: t + 0.0004, life: life * 1.4, f, drop: rng.range(0.25, 0.5), p: pa * k, tumble: rng.range(160.0, 420.0), phase: [0.0; 2], rng: seed, svf: Svf::default() });
        }
    }

    /// Debris thrown from a height, landing and bouncing on the floor below `at`.
    #[allow(clippy::too_many_arguments)]
    fn rain(&mut self, t: f64, at_e: usize, at: V3, up: f32, count: f32, f: (f32, f32), loss: f32, pa: f32, rng: Rng) {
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
    fn split(&mut self, t: f64, e: usize, count: f32, amp: f32, tau: f32, f: (f32, f32), loss: f32, rng: Rng) {
        self.add_shower(Shower { e: [e; 3], t0: t, rain: Rain::Fade { tau }, count, f, loss, amp, spread: 0.7, rng });
    }

    fn craze(&mut self, t: f64, pane: i32, at: V3, area: f32, rng: &mut Rng) {
        let area = area.clamp(0.02, 12.0);
        let e = self.emitter(at, None);
        // Cracks run through toughened glass at about 1500 m/s and branch every centimetre.
        let run = (0.75 * area.sqrt() / 1500.0).max(0.0004);
        let pa = 5.0 * area.sqrt();
        let k = self.loud(pa) * 0.55;
        let r = Rng::new(rng.next() as u64);
        self.add_burst(Burst::new(e, t, run * 0.8, run * 1.6, 8200.0, 0.5, pa * k * 0.5, r));
        let r = Rng::new(rng.next() as u64);
        self.add_shower(Shower { e: [e; 3], t0: t, rain: Rain::Front { t: run * 3.0, after: 0.045 }, count: 90.0 * area, f: (3800.0, 17_000.0), loss: 0.09, amp: pa * k * 0.22, spread: 1.0, rng: r });
        let mat = self.mats.id("glass_tempered");
        let dims = self.room.panes.get(pane.max(0) as usize).map(|s| s.dims()).unwrap_or([area.sqrt(), area.sqrt(), 0.01]);
        let i = self.fixed_body(900 + pane.max(0), mat, dims, at);
        let g = self.bodies[i].mode_sum() * 0.4;
        let k = self.loud(g.max(0.1));
        self.bodies[i].strike(t, 0.0008, 0.4 * k, 0.0, 0.0, rng.uni(), None);
    }

    fn collapse(&mut self, t: f64, pane: i32, at: V3, area: f32, pieces: f32, rng: &mut Rng) {
        let area = area.clamp(0.02, 12.0);
        self.set_pane(pane.max(0) as usize, true);
        let slab = self.room.panes.get(pane.max(0) as usize).cloned();
        let (mid, across, half) = match &slab {
            Some(s) => {
                let wide = (0..3).filter(|k| s.ax[*k][1].abs() < 0.7).max_by(|a, b| s.h[*a].total_cmp(&s.h[*b])).unwrap_or(0);
                let top = (0..3).max_by(|a, b| s.ax[*a][1].abs().total_cmp(&s.ax[*b][1].abs())).unwrap();
                (s.c, mul(s.ax[wide], s.h[wide]), s.h[top])
            }
            None => (at, [0.0, 0.0, 0.5 * area.sqrt()], 0.5 * area.sqrt()),
        };
        let mut e = [0; 3];
        for (i, slot) in e.iter_mut().enumerate() {
            let p = add(mid, mul(across, (i as f32 - 1.0) * 0.62));
            *slot = self.emitter([p[0], 0.05, p[2]], None);
        }
        let dice = (pieces.max(area * 700.0)).min(9000.0);
        let (h0, h1) = ((mid[1] - half).max(0.02), mid[1] + half);
        let pa = 0.9 * area.sqrt();
        let k = self.loud(pa) * 0.5;
        let mut kid = || Rng::new(mix(rng.next() as u64));
        let (r1, r2, r3, r4, r5) = (kid(), kid(), kid(), kid(), kid());
        // Dice, then the lumps still holding together, which ring lower and hit harder.
        self.add_shower(Shower { e, t0: t, rain: Rain::Fall { h0, h1, settle: 0.22 }, count: dice, f: (4200.0, 19_000.0), loss: 0.045, amp: pa * k * 0.17, spread: 0.9, rng: r1 });
        self.add_shower(Shower { e, t0: t, rain: Rain::Fall { h0, h1, settle: 0.16 }, count: 80.0 * area, f: (1900.0, 8000.0), loss: 0.032, amp: pa * k * 0.36, spread: 0.6, rng: r2 });
        self.add_shower(Shower { e, t0: t, rain: Rain::Fade { tau: 0.55 }, count: 26.0 * area, f: (5000.0, 16_000.0), loss: 0.02, amp: pa * k * 0.07, spread: 1.0, rng: r5 });
        let fall = (2.0 * h1 / 9.81f32).sqrt();
        self.add_burst(Burst::new(e[1], t, 0.010, 0.05, 6500.0, 0.4, pa * k * 0.22, r3));
        self.add_burst(Burst::new(e[1], t, fall * 0.8, 0.10, 330.0, 0.6, pa * k * 0.16, r4).low());
    }

    fn wound(&mut self, t: f64, at: V3, p: [f32; 4], rng: &mut Rng) {
        let hit = (p[1].max(0.0) / 300.0).clamp(0.05, 4.0).sqrt();
        let pa = 1.6 * hit;
        let k = self.loud(pa);
        let e = self.emitter(at, None);
        self.add_burst(Burst::new(e, t, 0.0009, 0.0045, rng.range(420.0, 720.0), 0.8, pa * k * 0.5, *rng));
    }

    fn breath(&mut self, id: i32, at: V3, p: [f32; 4], b: &Block) {
        let k = key(PERSON, id);
        let e = self.emitter(at, None);
        let i = match self.breaths.iter().position(|v| v.key == k) {
            Some(i) => i,
            None => {
                if self.breaths.len() >= 8 {
                    self.breaths.remove(0);
                }
                let (height, _, female) = self.persons.get(&id).copied().unwrap_or_else(|| (Rng::new(mix(k)).range(1.66, 1.88), 80.0, false));
                self.breaths.push(Breath::new(k, e, height, female, mix(self.seed ^ k)));
                self.breaths.len() - 1
            }
        };
        let raw = self.raw;
        let v = &mut self.breaths[i];
        v.e = e;
        v.goal = [p[0].clamp(-12.0, 12.0), p[1].clamp(0.0, 1.0), p[2].clamp(0.0, 1.0), p[3].clamp(0.0, 1.0)];
        v.heard = b.t;
        v.raw = raw;
    }

    fn cloth(&mut self, id: i32, at: V3, p: [f32; 4], b: &Block) {
        let (v, area, pull) = (p[0].abs().min(6.0), p[1].clamp(0.0, 2.0), p[2].clamp(0.0, 1.0));
        let pa = 0.0007 * v.powf(1.1) * (area / 0.1).max(0.0).powf(0.4);
        if self.lost(at, pa * 2.0) {
            return;
        }
        let g = self.loud(pa * 3.0);
        let e = self.emitter(at, None);
        let i = self.scuff(key(PERSON, id) ^ (0x55 + p[3].clamp(0.0, 7.0) as u64), e);
        let s = &mut self.scuffs[i];
        s.until = b.end() + 0.03;
        s.rms = pa * g;
        s.f = 1700.0 + 900.0 * v.min(2.0) + 900.0 * pull;
        s.q = 0.5 + 0.3 * pull;
        s.crackle = 0.9;
    }

    fn crack(&mut self, t: f64, mat: usize, at: V3, p: [f32; 4], rng: &mut Rng) {
        let m = self.mats.list[mat];
        let (energy, long) = (p[0].max(1e-4), p[1].max(0.005));
        let pa = (2.6 * energy.powf(0.5)).min(40.0);
        if self.lost(at, pa) {
            return;
        }
        let k = self.loud(pa);
        let e = self.emitter(at, None);
        let (f, loss, tau, snap) = match m.family {
            Family::Wood => ((500.0, 3600.0), 0.09, 0.012, 0.00030),
            Family::Glass => ((3200.0, 15_000.0), 0.012, 0.006, 0.00004),
            Family::Board | Family::Paper => ((400.0, 2400.0), 0.3, 0.010, 0.00060),
            _ => ((1200.0, 7000.0), 0.08, 0.006, 0.00010),
        };
        self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Blast { t: snap * rng.range(0.8, 1.25), b: 1.3 } });
        let count = (3.0 + 40.0 * long).min(60.0);
        let r = Rng::new(rng.next() as u64);
        self.split(t, e, count, pa * k * 0.4, tau * (1.0 + 2.0 * long.min(2.0)), f, loss, r);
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
