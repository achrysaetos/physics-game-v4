//! Soles, cloth and flesh against the world, and breath.
//!
//! The simulation reports each soft contact 240 times a second: the load, how much it changed,
//! and how fast it slips. What is heard follows the change of load and the slip, never the
//! load itself: a man standing still on both feet makes no sound.

use crate::dsp::*;
use crate::engine::Engine;
use crate::materials::{Family, Mat};
use crate::room::*;
use crate::voices::*;
use super::{hash_place, key, soft, PAIR, PERSON};
use std::collections::BTreeMap;

/// Levels in dB of the classes of `WIDTHS`, 64 Hz and up, 2.2 times apart.
type Tilt = [f32; WIDTHS];

/// A heel coming down on a hard floor, and how each class grows with the speed of loading.
/// Read off seven pairs of shoes walking on concrete.
const SOLE_LOAD: Tilt = [-26.0, -8.0, -3.0, -13.0, -27.0, -35.0, -36.0, -40.0, -45.0, -51.0, -58.0, -66.0, -76.0];
const SOLE_GROWS: Tilt = [1.0, 0.95, 0.85, 0.7, 0.4, 0.2, 0.15, 0.15, 0.15, 0.15, 0.15, 0.15, 0.15];
const SOLE_SLIP: Tilt = [-40.0, -30.0, -19.0, -11.0, -4.0, 0.0, 0.0, -3.0, -6.0, -11.0, -18.0, -26.0, -36.0];
/// Weight arriving through flesh, and the slap of its surface and the cloth on it. Between
/// the two lies the dip that falls on hard floors have at 250 to 500 Hz.
const FLESH_LOAD: Tilt = [-2.0, 0.0, -9.0, -20.0, -32.0, -42.0, -50.0, -58.0, -66.0, -74.0, -82.0, -90.0, -99.0];
const FLESH_SLAP: Tilt = [-40.0, -26.0, -14.0, -5.0, 0.0, -6.0, -13.0, -22.0, -30.0, -39.0, -48.0, -58.0, -70.0];
const CLOTH_SLIP: Tilt = [-46.0, -36.0, -25.0, -14.0, -4.0, 0.0, -2.0, -9.0, -17.0, -25.0, -33.0, -42.0, -52.0];

const MAX_PRESSES: usize = 16;

#[derive(Clone, Copy)]
struct Shoe {
    /// 0 a soft trainer, 1 a hard street shoe.
    hard: f32,
    tilt: [f32; 3],
    f: [f32; 4],
}

impl Shoe {
    fn of(person: u64) -> Shoe {
        let mut r = Rng::new(mix(person ^ 0x50e5));
        let hard = r.range(0.25, 0.85);
        Shoe {
            hard,
            tilt: [r.range(-2.0, 2.0), r.range(-2.0, 2.0), r.range(-3.0, 3.0)],
            f: [r.range(120.0, 170.0), r.range(210.0, 300.0), r.range(390.0, 560.0), r.range(800.0, 1200.0)],
        }
    }
}

/// Who is where, and which body in the events belongs to whom.
#[derive(Default)]
pub struct People {
    pub presses: Vec<Press>,
    pub breaths: Vec<Breath>,
    heads: BTreeMap<i32, V3>,
    owner: BTreeMap<i32, i32>,
    /// The loudest each contact has been of late, which sets how all of it is drawn.
    height: BTreeMap<u64, (f64, f32)>,
    /// How sharp an edge each contact last came down on, no two landings being the same.
    landings: BTreeMap<u64, f32>,
}

impl People {
    pub fn clear(&mut self) {
        self.presses.clear();
        self.breaths.clear();
        self.height.clear();
        self.landings.clear();
    }
    fn landing(&self, k: u64) -> f32 {
        self.landings.get(&k).copied().unwrap_or(0.0)
    }
    /// The person a limb belongs to: whoever's head was nearest when it first touched something.
    fn owner(&mut self, body: i32, at: V3) -> i32 {
        if let Some(p) = self.owner.get(&body) {
            return *p;
        }
        let far = |h: &V3| (h[0] - at[0]).powi(2) + (h[2] - at[2]).powi(2);
        let near = self.heads.iter().map(|(p, h)| (*p, far(h))).min_by(|a, b| a.1.total_cmp(&b.1));
        match near {
            Some((p, d)) if d < 2.5 => {
                self.owner.insert(body, p);
                p
            }
            _ => 0,
        }
    }
}

fn from_db(x: f32) -> f32 {
    10f32.powf(0.05 * x)
}

/// Adds `level` in pascal over `tilt`, arriving as `rate(f)` pulses a second.
fn add_work(w: &mut Work, tilt: &Tilt, level: f32, rate: impl Fn(f32) -> f32) {
    for j in 0..WIDTHS {
        let a = level * from_db(tilt[j]);
        let (old, new) = (w.level[j] * w.level[j], a * a);
        if new > 0.0 {
            // Two showers of pulses in one: as many as would give the same share of peaks.
            w.rate[j] = (old + new) / (old / w.rate[j] + new / rate(width(j)).max(1.0));
            w.level[j] = (old + new).sqrt();
        }
    }
}

/// Which side of a contact is the person, and what the person touches.
struct Contact {
    mine: usize,
    foot: bool,
    bare: bool,
    body: i32,
    other: Mat,
    other_mat: usize,
    other_id: i32,
}

impl Engine {
    fn contact(&self, ids: (i32, i32), mats: (usize, usize)) -> Contact {
        let (ma, mb) = (self.mats.list[mats.0], self.mats.list[mats.1]);
        let sole = |m: usize| matches!(self.mats.name(m), "sole" | "rubber" | "leather");
        // A sole on cloth is still a step.
        let first = if soft(&ma) && soft(&mb) { sole(mats.0) || !sole(mats.1) } else { soft(&ma) };
        let (mine, other, other_mat, body, other_id) = if first { (mats.0, mb, mats.1, ids.0, ids.1) } else { (mats.1, ma, mats.0, ids.1, ids.0) };
        Contact { mine, foot: sole(mine), bare: !soft(&other), body, other, other_mat, other_id }
    }

    /// One report of a soft contact: `p` is load N, slip m/s, change of load N, duration s.
    pub(super) fn press(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, p: [f32; 4], rng: &mut Rng) {
        let Contact { mine, foot, bare, body, other, other_mat, other_id } = self.contact(ids, mats);
        let load = p[0].abs().min(12_000.0);
        let more = p[2].clamp(-12_000.0, load);
        let speed = more.abs() * 240.0 * if more > 0.0 { 1.0 } else { 0.2 };
        // The solver lets a planted foot creep, and a real one does not: slow slip counts for little.
        let slip = p[1].abs().min(8.0);
        let slip = slip * slip / (slip + 0.6);
        let who = self.people.owner(body, at);
        let shoe = Shoe::of(self.seed ^ who as u64);
        let k = key(PAIR, ids.0.wrapping_mul(7919) ^ ids.1);
        if load - more < 1.0 {
            self.people.landings.insert(k, rng.gauss().clamp(-2.0, 2.0));
        }
        let name = self.mats.name(other_mat);

        let mut w = Work::none();
        let mut knocks: Vec<(f32, f32)> = Vec::new();
        if foot {
            let r = speed / 65_000.0;
            let hard = if bare { shoe.hard } else { 0.1 };
            let heel = 0.020 * if bare { 1.0 } else { 0.35 };
            let mut tilt = SOLE_LOAD;
            for (j, d) in tilt.iter_mut().enumerate() {
                let bright = ((hard - 0.5) * 3.0 + 4.0 * self.people.landing(k)) * ((j as f32 - 3.0) / 2.0).clamp(-1.0, 1.5);
                *d += bright + shoe.tilt[j % 3] + 20.0 * SOLE_GROWS[j] * r.max(1e-6).log10();
            }
            add_work(&mut w, &tilt, heel, |f| speed / (45_000.0 / f).clamp(4.0, 500.0) + 0.08 * (f - 1000.0).max(0.0));
            if more > 0.0 {
                let n = poisson(more / 420.0, rng);
                for _ in 0..n {
                    let f = rng.spread(0.5) * (230.0 + 260.0 * hard);
                    knocks.push((f, heel * 1.3 * r.powf(0.85) * pareto(rng)));
                }
            }
            if slip > 0.0 {
                let rub = 0.005 * (load.min(600.0) / 300.0).powf(0.6) * slip.powf(0.9) / 0.55 * rough(name);
                add_work(&mut w, &SOLE_SLIP, rub, |f| 0.35 * f * (load / 100.0).clamp(0.1, 1.0));
            }
            w.creep = (0.9, 0.22);
            // Grit lies in patches.
            let grit = grit(name) * (0.3 + 1.4 * hash_place([at[0] * 0.12, 0.0, at[2] * 0.12]));
            let n = poisson(grit * (more.abs() / 60.0 + load * slip / 500.0).min(6.0), rng);
            for _ in 0..n {
                knocks.push((rng.log_range(2200.0, 15_000.0), 0.0008 * (load / 300.0).clamp(0.02, 2.0).powf(0.4) * pareto(rng)));
            }
        } else {
            let r = speed / 1.0e6;
            let press = |tilt: &Tilt, grows: f32| {
                let mut t = *tilt;
                t.iter_mut().for_each(|d| *d += 20.0 * grows * r.max(1e-6).log10());
                t
            };
            let bare_skin = if self.mats.name(mine) == "skin" { 5.0 } else { 0.0 };
            // A back lands dull, an open hand or a flat forearm smacks.
            let smack = from_db(bare_skin - 9.0 + 5.0 * self.people.landing(k));
            let given = if bare { 1.0 } else { 0.1 };
            add_work(&mut w, &press(&FLESH_LOAD, 0.9), 0.5 * given, |f| speed / (250_000.0 / f).clamp(10.0, 2500.0));
            add_work(&mut w, &press(&FLESH_SLAP, 0.8), 0.5 * smack * given, |f| speed / (400_000.0 / f).clamp(20.0, 2500.0));
            w.creep = (0.03, 0.05);
            if more > 0.0 && bare {
                for _ in 0..poisson(more / 2500.0, rng) {
                    knocks.push((rng.spread(0.45) * 130.0, 0.5 * r.powf(0.9) * pareto(rng)));
                }
            }
            if slip > 0.0 {
                let rub = 0.006 * (load / 100.0).powf(0.5) * slip.powf(0.9) * if bare { rough(name) } else { 0.4 };
                add_work(&mut w, &CLOTH_SLIP, rub, |f| 0.25 * f);
            }
        }
        let peak = 3.0 * w.level.iter().fold(0.0f32, |a, b| a.max(*b)) + knocks.iter().fold(0.0f32, |a, k| a.max(k.1));
        if self.lost(at, peak) {
            return;
        }
        let g = self.drawn(k, t, peak);
        let e = self.emitter(at, None);
        let i = self.press_voice(k, e, foot, &shoe, rng);
        w.level.iter_mut().for_each(|l| *l *= g);
        let v = &mut self.people.presses[i];
        v.report(t, w, *rng);
        for (f, pa) in &knocks {
            v.knock(Knock { t: t + rng.uni() as f64 * WINDOW, f: *f, pa: pa * g });
        }
        if bare && other.family != Family::Stone && more > 0.0 && other_id <= 0 {
            self.lean(t, other_mat, more, &knocks, g, at, rng);
        }
    }

    /// A board takes the change of load and answers with its own modes: to the weight as a
    /// whole, and to each patch that lands.
    #[allow(clippy::too_many_arguments)]
    fn lean(&mut self, t: f64, mat: usize, more: f32, knocks: &[(f32, f32)], g: f32, at: V3, rng: &mut Rng) {
        let Some((id, dims)) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())) else { return };
        let i = self.fixed_body(id, mat, dims, at);
        let place = hash_place(at);
        let body = &mut self.bodies[i];
        body.strike(t, 2.0 * WINDOW as f32, more * WINDOW as f32 * 0.02 * g, 0.0, 0.0, place, None);
        for (f, _) in knocks.iter().filter(|k| k.0 < 1500.0) {
            let len = 1.5 / f;
            body.strike(t + rng.uni() as f64 * WINDOW, len, 0.07 * more * len * pareto(rng) * g, 0.0, 0.0, place, None);
        }
    }

    /// Gain for a contact whose loudest moment of late was `peak`. A whole step is drawn with
    /// one gain, so the hiss of the roll keeps its distance from the heel.
    fn drawn(&mut self, k: u64, t: f64, peak: f32) -> f32 {
        let (t0, h) = self.people.height.get(&k).copied().unwrap_or((t, 0.0));
        let h = (h * (-(t - t0).max(0.0) as f32 / 1.2).exp()).max(peak).max(2e-3);
        self.people.height.insert(k, (t, h));
        self.loud(h)
    }

    fn press_voice(&mut self, k: u64, e: usize, foot: bool, shoe: &Shoe, rng: &mut Rng) -> usize {
        let list = &mut self.people.presses;
        if let Some(i) = list.iter().position(|v| v.key == k) {
            list[i].e = e;
            return i;
        }
        if list.len() >= MAX_PRESSES {
            let i = (0..list.len()).min_by(|a, b| list[*a].level().total_cmp(&list[*b].level())).unwrap();
            list.swap_remove(i);
        }
        let shell: Vec<(f32, f32, f32)> = if foot {
            [(90.0, 0.9), (130.0, 0.8), (260.0, 0.6), (500.0, 0.5)].iter().zip(shoe.f).map(|((s, g), f)| (f, *s, *g)).collect()
        } else {
            vec![(rng.range(60.0, 85.0), 60.0, 0.6), (rng.range(105.0, 150.0), 90.0, 0.5)]
        };
        list.push(Press::new(k, e, if foot { 130.0 } else { 40.0 }, &shell, *rng));
        list.len() - 1
    }

    /// The first touch of a limb: the edge of a heel, the flat of a back.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn thud(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, j: f32, v: f32, _mass: f32, rng: &mut Rng) {
        let c = self.contact(ids, mats);
        let (foot, bare) = (c.foot, c.bare);
        let who = self.people.owner(c.body, at);
        let shoe = Shoe::of(self.seed ^ who as u64);
        let (pa, f) = if foot { (0.007 * v.powf(0.9) * (j / 0.4).powf(0.35), 700.0 + 1500.0 * shoe.hard) } else { (0.10 * v.powf(1.2) * (j / 2.0).powf(0.4), 900.0) };
        let pa = pa * if bare { 1.0 } else { 0.3 };
        if self.lost(at, pa) {
            return;
        }
        let k = key(PAIR, ids.0.wrapping_mul(7919) ^ ids.1);
        let g = self.drawn(k, t, pa * 2.0);
        let e = self.emitter(at, None);
        let i = self.press_voice(k, e, foot, &shoe, rng);
        let n = 1 + poisson(1.5, rng);
        let mut when = t;
        for i2 in 0..n {
            let f = f * rng.spread(0.45);
            self.people.presses[i].knock(Knock { t: when, f, pa: pa * g * rng.spread(0.6) / (1.0 + 0.5 * i2 as f32) });
            when += rng.expo() as f64 * 0.004;
        }
    }

    pub(super) fn breath(&mut self, id: i32, at: V3, p: [f32; 4], b: &Block) {
        let k = key(PERSON, id);
        self.people.heads.insert(id, at);
        let e = self.emitter(at, None);
        let i = match self.people.breaths.iter().position(|v| v.key == k) {
            Some(i) => i,
            None => {
                if self.people.breaths.len() >= 8 {
                    self.people.breaths.remove(0);
                }
                let (height, _, female) = self.persons.get(&id).copied().unwrap_or_else(|| (Rng::new(mix(k)).range(1.66, 1.88), 80.0, false));
                self.people.breaths.push(Breath::new(k, e, height, female, mix(self.seed ^ k)));
                self.people.breaths.len() - 1
            }
        };
        let raw = self.raw;
        let v = &mut self.people.breaths[i];
        v.e = e;
        v.goal = [p[0].clamp(-12.0, 12.0), p[1].clamp(0.0, 1.0), p[2].clamp(0.0, 1.0), p[3].clamp(0.0, 1.0)];
        v.heard = b.t;
        v.raw = raw;
    }

    /// A bullet in a person, heard from the person.
    pub(super) fn hurt(&mut self, t: f64, id: i32, p: [f32; 4], rng: &mut Rng) {
        let (seg, energy) = (p[0] as i32, p[1].max(0.0));
        let Some(v) = self.people.breaths.iter_mut().find(|v| v.key == key(PERSON, id)) else { return };
        // Nothing is felt with the head gone.
        if seg == 5 || t - v.heard > 0.5 {
            return;
        }
        let force = (energy / 250.0).powf(0.35).clamp(0.3, 1.4);
        let trunk = matches!(seg, 0..=3);
        let when = t + rng.range(0.07, 0.17) as f64;
        let cry = Cry {
            t0: when,
            len: rng.log_range(0.25, 0.8),
            lead: rng.range(0.1, 0.3),
            top: rng.log_range(1.9, 3.4) * force.sqrt(),
            end: rng.range(0.8, 1.3),
            hard: rng.range(0.45, 0.75),
            open: if trunk { rng.range(0.25, 0.7) } else { rng.range(0.4, 0.95) },
            pa: 0.07 * force * rng.spread(0.35),
        };
        v.struck(when - 0.05, if trunk { 3.4 } else { 2.2 } * force, 0.07, Some(cry));
    }

    /// Sleeves and trouser legs rubbing as limbs bend.
    pub(super) fn cloth(&mut self, t: f64, id: i32, at: V3, p: [f32; 4], rng: &mut Rng) {
        let (v, area, pull) = (p[0].abs().min(6.0), p[1].clamp(0.0, 2.0), p[2].clamp(0.0, 1.0));
        let pa = 0.0012 * v.powf(1.1) * (area / 0.1).powf(0.4) * (0.7 + 0.6 * pull);
        if self.lost(at, pa * 2.0) {
            return;
        }
        let k = key(PERSON, id) ^ (0x5500 + p[3].clamp(0.0, 7.0) as u64);
        let g = self.drawn(k, t, pa * 3.0);
        let e = self.emitter(at, None);
        let shoe = Shoe::of(0);
        let i = self.press_voice(k, e, false, &shoe, rng);
        let mut w = Work::none();
        add_work(&mut w, &CLOTH_SLIP, pa * g, |f| 0.1 * f * v.min(1.0));
        self.people.presses[i].report(t, w, *rng);
    }
}

fn poisson(mean: f32, rng: &mut Rng) -> usize {
    let mut n = 0;
    let mut left = mean - rng.expo();
    while left > 0.0 && n < 8 {
        n += 1;
        left -= rng.expo();
    }
    n
}

fn pareto(rng: &mut Rng) -> f32 {
    0.55 * rng.uni().max(1e-3).powf(-1.0 / 2.4)
}

/// How much louder rubbing is on this surface than on troweled concrete.
fn rough(name: &str) -> f32 {
    match name {
        "brick" => 1.6,
        "plaster" => 1.2,
        "pine" | "plywood" | "drywall" | "cardboard" => 0.7,
        "tile" | "glass_tempered" | "glass_annealed" | "polymer" | "steel" | "aluminium" => 0.45,
        "cloth" | "skin" | "kevlar" | "mineral_wool" => 0.5,
        _ => 1.0,
    }
}

fn grit(name: &str) -> f32 {
    match name {
        "concrete" | "brick" => 1.0,
        "plaster" | "tile" => 0.6,
        "pine" | "plywood" => 0.35,
        _ => 0.0,
    }
}
