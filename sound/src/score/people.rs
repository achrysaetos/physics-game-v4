//! Soles, cloth and flesh against the world, and breath.
//!
//! The simulation reports each soft contact 240 times a second: the load, how much it changed,
//! and how fast it slips. What is heard follows the change of load and the slip, never the
//! load itself: a man standing still on both feet makes no sound.

use crate::dsp::*;
use crate::engine::Engine;
use crate::ground::Ground;
use crate::materials::{Family, Mat};
use crate::room::*;
use crate::voices::*;
use super::rubble::Spill;
use super::{hash_place, key, soft, PAIR, PERSON};
use std::collections::BTreeMap;

/// Levels in dB of the classes of `WIDTHS`, 64 Hz and up, 2.2 times apart.
type Tilt = [f32; WIDTHS];

/// A heel coming down on a hard floor, and how each class grows with the speed of loading.
/// Read off seven pairs of shoes walking on concrete.
const SOLE_LOAD: Tilt = [-26.0, -8.0, -3.0, -16.0, -28.0, -32.0, -32.0, -37.0, -44.0, -53.0, -61.0, -69.0, -79.0];
const SOLE_GROWS: Tilt = [1.0, 0.95, 0.85, 0.6, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
const SOLE_SLIP: Tilt = [-40.0, -30.0, -21.0, -12.0, -4.0, 0.0, -3.0, -16.0, -28.0, -38.0, -48.0, -57.0, -66.0];
/// Weight arriving through flesh, and the slap of its surface and the cloth on it. Between
/// the two lies the dip that falls on hard floors have at 250 to 500 Hz.
const FLESH_LOAD: Tilt = [-2.0, 0.0, -9.0, -20.0, -32.0, -42.0, -50.0, -58.0, -66.0, -74.0, -82.0, -90.0, -99.0];
const FLESH_SLAP: Tilt = [-40.0, -26.0, -14.0, -5.0, 0.0, -6.0, -13.0, -22.0, -30.0, -39.0, -48.0, -58.0, -70.0];
const CLOTH_SLIP: Tilt = [-46.0, -36.0, -25.0, -14.0, -4.0, 0.0, -3.0, -15.0, -27.0, -37.0, -47.0, -57.0, -66.0];

const MAX_PRESSES: usize = 16;
/// A blow at 1 m/s with 0.4 N s behind a heel, or 2 N s behind a limb, in pascal.
const HEEL: f32 = 0.020;
const FALL: f32 = 0.042;
/// Share of a blow's impulse that a board takes at once.
const BOARD: f32 = 0.032;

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

/// What a contact remembers from one report to the next.
#[derive(Clone, Copy, Default)]
struct Touch {
    /// The loudest it has been of late, and when: this sets how all of it is drawn.
    height: f32,
    t: f64,
    /// How sharp an edge it last came down on, no two landings being the same.
    edge: f32,
    /// The patch of floor it is slipping over, in dB.
    patch: f32,
    /// How far it has been dragged of late, m: rubber and cloth give that much before they slide.
    shear: f32,
    /// Lowest and highest load of late, and when it was last pressed.
    span: (f32, f32),
    seen: f64,
    /// Crumbs rubbed off and not yet fallen, kg.
    loose: f32,
}

impl Touch {
    /// The share of a change of load that is news. What has been pressed flat once is silent
    /// until it is pressed harder, so a foot that only trembles in place makes no noise.
    fn news(&mut self, t: f64, dur: f32, load: f32, more: f32, slip: f32) -> f32 {
        let away = (t - self.seen - dur as f64).max(0.0) as f32;
        self.seen = t;
        let (lo, hi) = (self.span.0, self.span.1 * (-away / 0.06).exp());
        let fresh = if more > 0.0 { (load - hi).clamp(0.0, more) } else { (load - lo).clamp(more, 0.0) };
        // Old marks fade with time, and at once where the contact moves on to new floor.
        let k = 1.0 - (-dur / 0.08 - slip * dur / 0.01).exp();
        self.span = ((lo + k * (load - lo)).min(load), (hi + k * (load - hi)).max(load));
        fresh + 0.12 * (more - fresh)
    }
}

/// Who is where, and which body in the events belongs to whom.
#[derive(Default)]
pub struct People {
    pub presses: Vec<Press>,
    pub breaths: Vec<Breath>,
    heads: BTreeMap<i32, V3>,
    owner: BTreeMap<i32, i32>,
    touches: BTreeMap<u64, Touch>,
    /// The lowest body with a sole, by person: the left foot, from which the trunk is counted.
    foot: BTreeMap<i32, i32>,
    /// The last blow anyone landed: when, and how loud.
    blows: BTreeMap<i32, (f64, f32)>,
    /// How hard the trunk is being squeezed: when, newtons gained of late, and the last gasp.
    squeeze: BTreeMap<i32, (f64, f32, f64)>,
}

/// Bodies of a person come in one run: pelvis, belly, chest and shoulders first.
const TRUNK: i32 = 4;
const HEAD: i32 = 5;
const LEFT_FOOT: i32 = 16;

impl People {
    /// How much a part of a foot gives to a blow: a heel comes down with the leg behind it, the
    /// front of the foot is a flap.
    fn part(&self, who: i32, body: i32) -> f32 {
        match self.foot.get(&who) {
            Some(first) if (body - first) % 4 == 1 => 0.35,
            _ => 1.0,
        }
    }
    pub fn clear(&mut self) {
        self.presses.clear();
        self.breaths.clear();
        self.touches.clear();
        self.squeeze.clear();
        self.blows.clear();
    }
    /// The person a limb belongs to: whoever's head was nearest when it first touched something,
    /// until that head is too far off to be on the same body.
    fn owner(&mut self, body: i32, at: V3) -> i32 {
        let far = |h: &V3| (h[0] - at[0]).powi(2) + (h[2] - at[2]).powi(2);
        if let Some(p) = self.owner.get(&body) {
            if self.heads.get(p).is_some_and(|h| far(h) < 9.0) {
                return *p;
            }
            self.foot.remove(p);
        }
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

fn tone(f: f32, sigma: f32, press: f32, blow: f32) -> Tone {
    Tone { f, sigma, press, blow }
}

/// What a floor or wall gives back where it is struck: short dull resonances of the spot and of
/// what lies on it. Shares and decays are read off boots walking and running on concrete, tile and
/// boards. No two spots have the same.
fn ground(name: &str, foot: bool, rng: &mut Rng) -> Vec<Tone> {
    // Shares at 0.7, 1.35, 1.9, 2.7, 3.9, 5.6 and 8 kHz.
    const AT: [f32; 7] = [690.0, 1350.0, 1900.0, 2700.0, 3900.0, 5600.0, 8000.0];
    const STONE: [f32; 7] = [0.73, 0.55, 0.48, 0.41, 0.36, 0.30, 0.22];
    const TILE: [f32; 7] = [0.70, 0.62, 0.62, 0.56, 0.48, 0.35, 0.20];
    const WOOD: [f32; 7] = [0.45, 0.24, 0.17, 0.11, 0.06, 0.04, 0.02];
    const CLOTH: [f32; 7] = [0.30, 0.12, 0.06, 0.03, 0.0, 0.0, 0.0];
    // Skin and cloth on the floor slap: little at 700 Hz, most at 1.3 to 1.6 kHz.
    const SLAP: [f32; 7] = [0.55, 1.3, 0.95, 0.6, 0.5, 0.45, 0.4];
    let (shares, wood) = match name {
        "tile" | "glass_tempered" | "glass_annealed" | "steel" | "aluminium" => (TILE, false),
        "pine" | "plywood" | "drywall" | "cardboard" => (WOOD, true),
        "cloth" | "skin" | "kevlar" | "mineral_wool" | "sole" | "rubber" => (CLOTH, false),
        _ => (STONE, false),
    };
    let mut all: Vec<Tone> = (0..7)
        .map(|i| {
            let f = AT[i] * rng.spread(0.07);
            tone(f, (0.5 * f).clamp(300.0, 1000.0).min(260.0 + 0.16 * f) * rng.spread(0.2), 0.9 * shares[i], shares[i] * if foot { 1.0 } else { SLAP[i] })
        })
        .collect();
    if wood {
        all.push(tone(rng.range(190.0, 235.0), 38.0, 0.25, 0.8));
        all.push(tone(rng.range(290.0, 350.0), 50.0, 0.2, 0.5));
    }
    all
}

fn from_db(x: f32) -> f32 {
    10f32.powf(0.05 * x)
}

/// Adds `level` in pascal over `tilt`, arriving as `rate(f)` pulses a second but for the
/// `fine` share of its power, which is steady.
fn add_work(w: &mut Work, tilt: &Tilt, level: f32, fine: f32, rate: impl Fn(f32) -> f32) {
    for j in 0..WIDTHS {
        let a = level * from_db(tilt[j]);
        let (old, new) = (w.level[j] * w.level[j], a * a);
        if new > 0.0 {
            // Two showers of pulses in one: as many as would give the same share of peaks.
            w.rate[j] = (old + new) / (old / w.rate[j] + new / rate(width(j)).max(1.0));
            w.fine[j] = (old * w.fine[j] + new * fine) / (old + new);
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

/// How a contact is pressed and dragged during one report.
struct How {
    t: f64,
    /// Seconds the report covers.
    dur: f32,
    at: V3,
    load: f32,
    /// Newtons gained, or lost, that it has not carried of late.
    more: f32,
    slip: f32,
    /// Against something hard, rather than cloth or skin.
    bare: bool,
    edge: f32,
    patch: f32,
    rough: f32,
    grit: f32,
    /// What lies out of doors, or the shop's plain floor.
    on: &'static Ground,
}

impl How {
    /// How fast weight arrives, N/s. Weight taken off is far quieter.
    fn speed(&self) -> f32 {
        self.more.abs() / self.dur * if self.more > 0.0 { 1.0 } else { 0.2 }
    }
}

/// What that sounds like, in pascal at a metre: knocks are a frequency and a level.
struct Heard {
    work: Work,
    knocks: Vec<(f32, f32)>,
    squeak: Option<Squeak>,
}

fn step(how: &How, shoe: &Shoe, rng: &mut Rng) -> Heard {
    let How { t, dur, at, load, more, slip, bare, edge, patch, rough, grit, on } = *how;
    let speed = how.speed();
    let mut heard = Heard { work: Work::none(), knocks: Vec::new(), squeak: None };
    let r = speed / 65_000.0;
    let hard = if bare { shoe.hard } else { 0.1 };
    let heel = 0.0065 * if bare { 1.0 } else { 0.35 };
    // Fine crackle hardly grows with the blow, but the slightest pressing makes none.
    let faint = 20.0 * (r / (r + 0.025)).max(1e-4).log10();
    let mut tilt = SOLE_LOAD;
    for (j, d) in tilt.iter_mut().enumerate() {
        let bright = ((hard - 0.5) * 3.0 + 4.0 * edge) * ((j as f32 - 3.0) / 2.0).clamp(-1.0, 1.5);
        *d += bright + shoe.tilt[j % 3] + 20.0 * SOLE_GROWS[j] * r.max(1e-6).log10() + faint;
        *d += 20.0 * on.answer(width(j)).log10();
    }
    add_work(&mut heard.work, &tilt, heel, 0.7, |f| speed / (45_000.0 / f).clamp(4.0, 500.0) + 0.08 * (f - 1000.0).max(0.0));
    if more > 0.0 {
        for _ in 0..poisson(more / 420.0, rng) {
            let f = rng.spread(0.4) * (190.0 + 200.0 * hard);
            heard.knocks.push((f, heel * 1.3 * r.powf(0.85) * pareto(rng)));
        }
    }
    if slip > 0.0 {
        let rub = on.scuff.1 * 0.0065 * patch * (load.min(600.0) / 300.0).powf(0.6) * slip.powf(0.9) / 0.55 * rough;
        add_work(&mut heard.work, &SOLE_SLIP, rub, (1.0 - 0.4 * grit).min(0.95), |f| 0.35 * f * (load / 100.0).clamp(0.1, 1.0));
    }
    heard.work.creep = (0.2, 0.03);
    // Rubber grips a clean smooth floor and lets go hundreds of times a second.
    if grit < 0.5 && bare && shoe.hard < 0.6 && load > 120.0 && slip > 0.08 && rng.uni() < 1.6 * dur {
        let f = rng.log_range(700.0, 2200.0);
        let (end, len) = (rng.range(0.62, 1.03), rng.log_range(0.02, 0.18));
        heard.squeak = Some(Squeak { t0: t, f, end, len, pa: 0.012 * (load / 300.0).sqrt() * rng.spread(0.5) });
    }
    // Grit lies in patches.
    let grit = grit * (0.3 + 1.4 * hash_place([at[0] * 0.12, 0.0, at[2] * 0.12]));
    for _ in 0..poisson(grit * (more.abs() / 40.0 + load * slip * dur / 2.1).min(5.0), rng) {
        heard.knocks.push((rng.log_range(700.0, 13_000.0), 0.002 * (load / 300.0).clamp(0.02, 2.0).powf(0.4) * pareto(rng)));
    }
    heard
}

fn flesh(how: &How, skin: bool, rng: &mut Rng) -> Heard {
    let How { load, more, slip, bare, edge, patch, rough, grit, .. } = *how;
    let speed = how.speed();
    let mut heard = Heard { work: Work::none(), knocks: Vec::new(), squeak: None };
    let r = speed / 1.0e6;
    let grown = |tilt: &Tilt, grows: f32| tilt.map(|d| d + 20.0 * grows * r.max(1e-6).log10());
    // A back lands dull, an open hand or a flat forearm smacks.
    let smack = from_db(if skin { 5.0 } else { 0.0 } - 9.0 + 5.0 * edge);
    let given = if bare { 1.0 } else { 0.1 };
    add_work(&mut heard.work, &grown(&FLESH_LOAD, 0.9), 0.3 * given, 0.0, |f| speed / (250_000.0 / f).clamp(10.0, 2500.0));
    add_work(&mut heard.work, &grown(&FLESH_SLAP, 0.8), 0.5 * smack * given, 0.0, |f| speed / (400_000.0 / f).clamp(20.0, 2500.0));
    heard.work.creep = (0.03, 0.05);
    if more > 0.0 && bare {
        for _ in 0..poisson(more / 2500.0, rng) {
            heard.knocks.push((rng.spread(0.45) * 130.0, 0.2 * r.powf(0.9) * pareto(rng)));
        }
    }
    if slip > 0.0 {
        let rub = 0.006 * patch * (load / 100.0).powf(0.5) * slip.powf(0.9) * if bare { rough } else { 0.4 };
        add_work(&mut heard.work, &CLOTH_SLIP, rub, 0.97 - 0.2 * grit, |f| 0.1 * f);
    }
    heard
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
    #[allow(clippy::too_many_arguments)]
    pub(super) fn press(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, n: V3, p: [f32; 4], rng: &mut Rng) {
        let Contact { mine, foot, bare, body, other, other_mat, other_id } = self.contact(ids, mats);
        let load = p[0].abs().min(12_000.0);
        let more = p[2].clamp(-12_000.0, load);
        // The solver lets a planted foot creep, and a real one does not: slow slip counts for little.
        let dur = if p[3] > 0.0 { p[3].clamp(5e-4, 0.05) } else { WINDOW as f32 };
        let slip = p[1].abs().min(8.0);
        let slip = slip * slip / (slip + 0.6);
        let who = self.people.owner(body, at);
        let k = key(PAIR, ids.0.wrapping_mul(7919) ^ ids.1);
        let touch = self.people.touches.entry(k).or_default();
        if load - more < 1.0 {
            touch.edge = rng.gauss().clamp(-2.0, 2.0);
        }
        touch.shear = touch.shear * (-dur / 0.12).exp() + slip * dur;
        let slip = slip * (touch.shear / 0.015).min(1.0).powi(2);
        // Floors and walls are smoother here and rougher there, a finger's breadth apart.
        if rng.uni() < p[1].abs() * dur / 0.012 {
            touch.patch = if foot { 6.0 } else { 3.0 } * rng.gauss().clamp(-2.0, 1.5);
        }
        let more = touch.news(t, dur, load, more, slip);
        let name = self.mats.name(other_mat);
        let (edge, patch) = (touch.edge, from_db(touch.patch));
        let (rough, grit) = (rough(name), grit(name));
        let on = self.underfoot(at, other_id);
        let how = How { t, dur, at, load, more, slip, bare, edge, patch, rough: rough * on.rough, grit: grit * on.grit, on };
        let shoe = foot.then(|| Shoe::of(self.seed ^ who as u64));
        let Heard { mut work, knocks, squeak } = match &shoe {
            Some(shoe) => {
                let first = self.people.foot.entry(who).or_insert(body);
                *first = (*first).min(body);
                step(&how, shoe, rng)
            }
            None => {
                if more > 0.0 && bare {
                    self.winded(t, who, body, more, rng);
                }
                flesh(&how, self.mats.name(mine) == "skin", rng)
            }
        };
        let peak = 3.0 * work.level.iter().fold(0.0f32, |a, b| a.max(*b)) + knocks.iter().fold(0.0f32, |a, k| a.max(k.1));
        if self.lost(at, peak) {
            return;
        }
        let g = self.drawn(k, t, peak);
        let e = self.emitter(at, None);
        let i = self.press_voice(k, e, shoe.as_ref(), other_mat, rng);
        work.level.iter_mut().for_each(|l| *l *= g);
        let v = &mut self.people.presses[i];
        v.report(t, work, Some(dur), *rng);
        if let Some(q) = squeak {
            v.squeak(Squeak { pa: q.pa * g, ..q });
        }
        for (f, pa) in &knocks {
            v.land(Bump { t: t + (rng.uni() * dur) as f64, f: *f, pa: pa * g, whole: false });
        }
        if bare && other.family != Family::Stone && more > 0.0 && other_id <= 0 {
            self.lean(t, dur, other_mat, more, &knocks, g, at, rng);
        }
        // Plaster and brick give up crumbs to whatever slides down them.
        if !foot && at[1] - self.floor_under(at) > 0.15 && matches!(self.mats.name(other_mat), "plaster" | "brick") {
            let touch = self.people.touches.entry(k).or_default();
            touch.loose += 2e-6 * load * slip * dur;
            if touch.loose > 6e-5 * (0.4 + rng.expo()) {
                let crumbs = Spill { rho: other.rho, mass: touch.loose, most: 2.8e-3, speed: 0.4, open: (0.3, 1.4), touch: 160e-6, stuff: super::rubble::PLASTER, fine: 0.4, clings: 0.6 };
                touch.loose = 0.0;
                self.shed(t, at, n, &crumbs, 1.0, rng);
            }
        }
    }

    /// A board takes the change of load and answers with its own modes: to the weight as a
    /// whole, and to each patch that lands.
    #[allow(clippy::too_many_arguments)]
    fn lean(&mut self, t: f64, dur: f32, mat: usize, more: f32, knocks: &[(f32, f32)], g: f32, at: V3, rng: &mut Rng) {
        let Some(i) = self.planks(mat, at) else { return };
        let place = hash_place(at);
        let body = &mut self.bodies[i];
        body.strike(t, 2.0 * dur, 0.02 * more * dur * g, 0.0, 0.0, place, through_air);
        for (f, _) in knocks.iter().filter(|k| k.0 < 1500.0) {
            let len = 1.5 / f;
            body.strike(t + (rng.uni() * dur) as f64, len, 0.03 * more * len * pareto(rng) * g, 0.0, 0.0, place, through_air);
        }
    }

    fn planks(&mut self, mat: usize, at: V3) -> Option<usize> {
        let (id, dims) = self.solid_at(at, mat)?;
        let voice = self.fixed_body(id, mat, dims);
        Some(self.wake(&voice, at))
    }

    /// Gain for a contact whose loudest moment of late was `peak`. A whole step is drawn with
    /// one gain, so the hiss of the roll keeps its distance from the heel.
    fn drawn(&mut self, k: u64, t: f64, peak: f32) -> f32 {
        let touch = self.people.touches.entry(k).or_default();
        touch.height = (touch.height * (-(t - touch.t).max(0.0) as f32 / 1.2).exp()).max(peak).max(0.012);
        touch.t = t;
        let h = touch.height;
        self.loud(h)
    }

    fn press_voice(&mut self, k: u64, e: usize, shoe: Option<&Shoe>, other: usize, rng: &mut Rng) -> usize {
        let list = &mut self.people.presses;
        if let Some(i) = list.iter().position(|v| v.key == k) {
            list[i].e = e;
            return i;
        }
        if list.len() >= MAX_PRESSES {
            let i = (0..list.len()).min_by(|a, b| list[*a].level().total_cmp(&list[*b].level())).unwrap();
            list.swap_remove(i);
        }
        let (floor, shell) = match shoe {
            Some(s) => (130.0, vec![tone(s.f[0], 90.0, 0.9, 0.66), tone(s.f[1], 130.0, 0.8, 1.0), tone(s.f[2], 260.0, 0.6, 1.0), tone(s.f[3], 500.0, 0.5, 0.55)]),
            None => (40.0, vec![tone(rng.range(60.0, 85.0), 60.0, 0.4, 0.2), tone(rng.range(105.0, 150.0), 90.0, 0.25, 0.2)]),
        };
        let mut v = Press::new(k, e, floor, &shell, *rng);
        if other != usize::MAX {
            v.on(&ground(self.mats.name(other), shoe.is_some(), rng));
        }
        list.push(v);
        list.len() - 1
    }

    /// The first touch of a limb: the edge of a heel, the flat of a back.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn thud(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, j: f32, v: f32, rng: &mut Rng) {
        let Contact { foot, bare, body, other, other_mat, other_id, .. } = self.contact(ids, mats);
        let who = self.people.owner(body, at);
        let shoe = foot.then(|| Shoe::of(self.seed ^ who as u64));
        let (pa, f) = match &shoe {
            Some(s) => (HEEL * self.people.part(who, body) * (v * j / 0.4).powf(0.5), 500.0 + 1300.0 * s.hard),
            None => (FALL * v.powf(1.2) * (j / 2.0).powf(0.4), 900.0),
        };
        let pa = pa * if bare { 1.0 } else { 0.3 };
        if self.lost(at, pa) {
            return;
        }
        // A limb that lands beside another that has just landed harder is not heard by itself.
        let last = self.people.blows.entry(who).or_insert((-10.0, 0.0));
        let under = last.1 * (-(t - last.0).max(0.0) as f32 / 0.03).exp();
        if pa < 0.5 * under {
            return;
        }
        *last = (t, pa.max(under));
        let k = key(PAIR, ids.0.wrapping_mul(7919) ^ ids.1);
        let g = self.drawn(k, t, pa * 2.0);
        let e = self.emitter(at, None);
        let i = self.press_voice(k, e, shoe.as_ref(), other_mat, rng);
        if bare && other.family != Family::Stone && other_id <= 0 {
            if let Some(i) = self.planks(other_mat, at) {
                let part = if foot { self.people.part(who, body) } else { 1.0 };
                self.bodies[i].strike(t, 0.0016, BOARD * j * part * g, 0.0, 0.0, hash_place(at), through_air);
            }
        }
        let floor = ground(self.mats.name(other_mat), foot, rng);
        let v = &mut self.people.presses[i];
        v.on(&floor);
        v.land(Bump { t, f: f * rng.spread(0.3), pa: pa * g * rng.spread(0.25), whole: true });
        // The rest of the edge follows it down.
        if rng.uni() < 0.6 {
            let (late, less) = (0.002 + 0.006 * rng.uni(), rng.log_range(0.2, 0.6));
            v.land(Bump { t: t + late as f64, f: f * rng.spread(0.45), pa: pa * g * less, whole: true });
        }
    }

    pub(super) fn breath(&mut self, id: i32, at: V3, p: [f32; 4], b: &Block, rng: &Rng) {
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
        if v.turns() {
            v.rng = *rng;
        }
    }

    /// A bullet in a person, heard from the person.
    pub(super) fn hurt(&mut self, t: f64, id: i32, p: [f32; 4], rng: &mut Rng) {
        let (seg, energy) = (p[0] as i32, p[1].max(0.0));
        let Some(v) = self.people.breaths.iter_mut().find(|v| v.key == key(PERSON, id)) else { return };
        v.gone |= seg == HEAD;
        if v.gone || t - v.heard > 0.5 {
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

    /// Landing on the trunk drives the air out, and through closing folds if there is anyone
    /// to close them.
    fn winded(&mut self, t: f64, who: i32, body: i32, more: f32, rng: &mut Rng) {
        let Some(foot) = self.people.foot.get(&who) else { return };
        if !(0..TRUNK).contains(&(body - foot + LEFT_FOOT)) {
            return;
        }
        let (t0, was, gasp) = self.people.squeeze.get(&who).copied().unwrap_or((t, 0.0, -10.0));
        let now = was * (-(t - t0).max(0.0) as f32 / 0.03).exp() + more;
        let hit = now > 2500.0 && t - gasp > 0.45;
        self.people.squeeze.insert(who, (t, now, if hit { t } else { gasp }));
        let Some(v) = self.people.breaths.iter_mut().find(|v| v.key == key(PERSON, who)) else { return };
        if !hit {
            return;
        }
        let force = (now / 4000.0).powf(0.5).min(1.6);
        let cry = (t - v.heard < 1.0 && rng.uni() < 0.85).then(|| Cry {
            t0: t + rng.range(0.01, 0.05) as f64,
            len: rng.log_range(0.13, 0.32),
            lead: rng.range(0.03, 0.2),
            top: rng.log_range(1.05, 1.6),
            end: rng.range(0.7, 0.95),
            hard: rng.range(0.3, 0.6),
            open: rng.range(0.1, 0.6),
            pa: 0.045 * force * rng.spread(0.4),
        });
        v.struck(t + 0.005, 3.5 * force, 0.05, cry);
    }

    /// Sleeves and trouser legs rubbing as limbs bend.
    pub(super) fn cloth(&mut self, t: f64, id: i32, at: V3, p: [f32; 4], rng: &mut Rng) {
        let (v, area, pull) = (p[0].abs().min(6.0), p[1].clamp(0.0, 2.0), p[2].clamp(0.0, 1.0));
        // Slow folding is all but silent; it is the swing of an arm or a shank that one hears.
        let x = v / 0.2;
        let pa = 0.9e-4 * x.powf(2.2) / (1.0 + x / 1.5).powf(0.9) * (area / 0.1).powf(0.4) * (0.7 + 0.6 * pull);
        if self.lost(at, pa * 2.0) {
            return;
        }
        let k = key(PERSON, id) ^ (0x5500 + p[3].clamp(0.0, 7.0) as u64);
        let g = self.drawn(k, t, pa * 3.0);
        let e = self.emitter(at, None);
        let i = self.press_voice(k, e, None, usize::MAX, rng);
        let mut w = Work::none();
        add_work(&mut w, &CLOTH_SLIP, pa * g, 1.0, |f| f);
        self.people.presses[i].report(t, w, None, *rng);
    }
}

/// Air slips round the edges of a board that moves slowly, so its lowest modes hardly sound.
fn through_air(f: f32) -> f32 {
    1.0 - 1.0 / (1.0 + (f / 160.0).powi(2))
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
