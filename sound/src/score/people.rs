//! Bodies, feet, cloth and breath.

use crate::dsp::*;
use crate::engine::Engine;
use crate::ground::PLAIN;
use crate::materials::{Family, Mat};
use crate::objects::*;
use crate::room::*;
use crate::voices::*;
use super::{hash_place, key, soft, PAIR, PERSON};

impl Engine {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn thud(&mut self, t: f64, mat: usize, other: Mat, other_id: i32, other_mat: usize, at: V3, j: f32, v: f32, mass: f32, rng: &mut Rng) {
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
        let under = if foot { self.underfoot(at, other_id) } else { &PLAIN };
        let list: Vec<Mode> = set
            .iter()
            .zip(under.body)
            .map(|((f, s, a), on)| Mode { f: f * low * rng.range(0.92, 1.08), sigma: s * rng.range(0.85, 1.2), gain: a * on })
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
            let bright = if hard { under.bright } else { 0.3 };
            self.add_burst(Burst::new(e, t, 0.0004, 0.0035, rng.range(900.0, 1700.0), 0.6, pa * g * 0.50 * bright, *rng));
            if other.family == Family::Stone {
                let r = Rng::new(rng.next() as u64);
                let n = (4.0 + 9.0 * j).min(38.0) * rng.range(0.6, 1.4) * under.grit;
                self.add_shower(Shower { e: [e; 3], t0: t, rain: Rain::Fade { tau: rng.range(0.025, 0.06) }, count: n, f: under.band, loss: 0.16, amp: pa * g * 0.10 * under.rough, spread: 0.7, rng: r });
            }
        }
        if hard {
            let lent = contact_time(mass.min(3.0), 0.02, 4e6, v).max(len * 0.5);
            if other_id > 0 {
                self.knock_loose(t, other_id, &other, other_mat, mass, j * 0.3, lent, at, hash_place(at), rng);
            } else if other.family != Family::Stone {
                self.knock_fixed(t, &other, other_mat, j * 0.6, lent, at, rng);
            }
        }
    }

    pub(super) fn scuff(&mut self, key: u64, e: usize) -> usize {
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

    pub(super) fn breath(&mut self, id: i32, at: V3, p: [f32; 4], b: &Block) {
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

    pub(super) fn cloth(&mut self, id: i32, at: V3, p: [f32; 4], b: &Block) {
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
}
