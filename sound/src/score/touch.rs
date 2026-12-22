//! Hard things that knock, slide and roll.

use crate::dsp::*;
use crate::engine::Engine;
use crate::materials::{Family, Mat};
use crate::objects::*;
use crate::room::*;
use crate::voices::*;
use super::{default_dims, hash_place, key, soft, FIXED, LOOSE, PAIR};

impl Engine {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn impact(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, p: [f32; 4], rng: &mut Rng, b: &Block) {
        let [j, v, mass, along] = [p[0].abs(), p[1].abs(), p[2].max(1e-5), p[3].clamp(-1.0, 1.0)];
        if j <= 0.0 {
            return;
        }
        let (ma, mb) = (self.felt(mats.0, ids.0, at), self.felt(mats.1, ids.1, at));
        if soft(&ma) || soft(&mb) {
            let (soft_side, other, other_id, other_mat) = if soft(&ma) { (mats.0, mb, ids.1, mats.1) } else { (mats.1, ma, ids.0, mats.0) };
            self.thud(t, soft_side, other, other_id, other_mat, at, j, v, mass, rng);
            return;
        }
        let stiff = pair_stiffness(&ma, &mb);
        // Grit and paste crush before stone bites, so rough floors give longer, duller contacts than tile.
        let crush = |m: &Mat, id: usize| if m.family == Family::Stone && self.mats.name(id) != "tile" { 1.7 } else { 1.0 };
        let len = contact_time(mass, 5e-3, stiff, v) * rng.range(0.88, 1.15) * crush(&ma, mats.0) * crush(&mb, mats.1);

        let tiny = |m: &Mat, id: i32| id > 0 && (mass < 0.0022 || (matches!(m.family, Family::Glass | Family::Stone | Family::Board) && mass < 0.09));
        if tiny(&ma, ids.0) || tiny(&mb, ids.1) {
            self.crumb(t, if tiny(&ma, ids.0) { ma } else { mb }, mass, j, len, at, rng, b);
            return;
        }
        for (id, m, mat, other) in [(ids.0, ma, mats.0, ids.1), (ids.1, mb, mats.1, ids.0)] {
            if id > 0 {
                let lighter = other <= 0 || id == ids.0;
                let mm = if lighter { mass } else { mass * 4.0 };
                let place = if lighter { 0.5 + 0.5 * along } else { hash_place(at) };
                self.knock_loose(t, id, &m, mat, mm, j, len, at, place, rng);
            } else {
                self.knock_fixed(t, &m, mat, j, len, at, rng);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn knock_loose(&mut self, t: f64, id: i32, m: &Mat, mat: usize, mass: f32, j: f32, len: f32, at: V3, place: f32, rng: &mut Rng) {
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
        body.strike(t, len, j * g, 0.0, accel, place, None);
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

    pub(super) fn knock_fixed(&mut self, t: f64, m: &Mat, mat: usize, j: f32, len: f32, at: V3, rng: &mut Rng) {
        let (id, dims) = self.solid_at(at, mat).unwrap_or((1000 + mat as i32, default_dims(m)));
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

    pub(super) fn fixed_body(&mut self, id: i32, mat: usize, dims: V3, at: V3) -> usize {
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
    pub(super) fn crumb(&mut self, t: f64, m: Mat, mass: f32, j: f32, len: f32, at: V3, rng: &mut Rng, b: &Block) {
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

    pub(super) fn rub(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, p: [f32; 4], rng: &mut Rng) {
        let [force, speed, dur, radius] = p;
        let (ma, mb) = (self.felt(mats.0, ids.0, at), self.felt(mats.1, ids.1, at));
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
            let (pitch, level) = if sole { self.underfoot(at, ids.0.min(ids.1)).scuff } else { (1.0, 1.0) };
            let e = self.emitter(at, None);
            let k = key(PAIR, ids.0.wrapping_mul(7919) ^ ids.1);
            let i = self.scuff(k, e);
            let s = &mut self.scuffs[i];
            s.until = until;
            s.rms = pa * g * level;
            s.f = if sole { 900.0 + 1300.0 * speed.min(2.0) } else { 700.0 + 900.0 * speed.min(2.5) } * pitch;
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
                let (sid, dims) = self.solid_at(at, mat).unwrap_or((1000 + mat as i32, default_dims(&m)));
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
}
