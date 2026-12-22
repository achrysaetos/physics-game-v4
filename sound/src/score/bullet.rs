//! What a bullet does to what it hits.
//!
//! Lengths, times and pressures of a crater all grow with the cube root of the energy spent on it,
//! so one set of numbers per material, for a 9 mm bullet stopped dead, serves every hit.

use super::glass::SHARDS;
use super::rubble::{Spill, Stuff, BRICK, CHINA, CONCRETE, GLASS, PLASTER};
use super::{key, FIXED, PUSH};
use crate::dsp::*;
use crate::engine::Engine;
use crate::materials::{Family, Mat};
use crate::plates::Plate;
use crate::room::*;
use crate::voices::*;

/// Energy of the 9 mm bullet the numbers below are for, J.
const WHOLE: f32 = 520.0;

/// The surface giving way under the bullet.
#[derive(Clone, Copy)]
struct Fracture {
    /// Peak at one metre and time constant of the push as the crater lifts, Pa and s.
    p: f32,
    w: f32,
    /// Time the bullet takes to spend itself, s.
    dig: f32,
    /// Smaller breaks while it digs, their time constants, and their share of the peak.
    chips: usize,
    fine: (f32, f32),
    share: f32,
    /// Breaks that follow as loosened pieces part: how many, how long they go on, their share.
    after: usize,
    tail: f32,
    late: f32,
    ring: Option<Ring>,
}

/// What shards do once they are free: pitches, times to fall by 60 dB, and share of the push.
/// In recordings of breaking glass and china the time does not depend on the pitch.
#[derive(Clone, Copy)]
pub(super) struct Ring {
    pub f: (f32, f32),
    pub t60: (f32, f32),
    pub share: f32,
}

/// Flakes of aggregate, bits of fired clay, and splinters still held at one end.
const FLAKE: Ring = Ring { f: (2400.0, 8000.0), t60: (0.006, 0.025), share: 0.35 };
const CLINKER: Ring = Ring { f: (1100.0, 4200.0), t60: (0.02, 0.09), share: 0.4 };
const FIBRE: Ring = Ring { f: (450.0, 3000.0), t60: (0.026, 0.12), share: 0.35 };

impl Ring {
    pub fn knock(&self, t: f32, w: f32, p: f32, rng: &mut Rng) -> Knock {
        let (f, t60) = (rng.log_range(self.f.0, self.f.1), rng.log_range(self.t60.0, self.t60.1));
        // A push longer than a period does not wake the ring.
        Knock { t, w, p, f, sigma: 6.9 / t60, ring: self.share * p / (1.0 + (3.0 * f * w).powi(2)), at: 0 }
    }
}

/// No sheet is quite even, so its bends come in pairs a few hertz apart. Struck where the two are
/// against each other, such a pair starts near silence, swells, and beats as it fades.
fn paired(mut leaves: Vec<Leaf>, rng: &mut Rng) -> Vec<Leaf> {
    for i in (0..leaves.len().saturating_sub(1)).step_by(2) {
        let one = Leaf { gain: 2.6 * leaves[i].gain, ..leaves[i] };
        leaves[i] = one;
        let apart = rng.log_range(4.0, 30.0).min(0.02 * one.f);
        leaves[i + 1] = Leaf { f: one.f + apart, sigma: one.sigma * rng.log_range(0.5, 1.6), gain: one.gain * rng.range(-1.0, 0.3), ..one };
    }
    leaves
}

pub(super) struct Hit {
    pub t: f64,
    pub e: usize,
    pub at: V3,
    pub n: V3,
    /// Cube root of the energy, one for `WHOLE`.
    pub size: f32,
    /// How long everything takes, one for that bullet at the speed of a pistol. A crater grows with
    /// the energy, a hole in a sheet does not, and a faster bullet is done sooner.
    pub pace: f32,
    pub lost: f32,
    /// Momentum given, N s, and speed inside, m/s.
    pub j: f32,
    pub v: f32,
    pub skipped: bool,
}

impl Hit {
    /// How long the bullet pushes on what it goes into. Wood holds on to it for longer than a sheet
    /// does, and for longer still the more it has to give.
    fn stays(&self, family: Family, rng: &mut Rng) -> f32 {
        let deep = match family {
            // Grain and knots differ more from spot to spot than a rolled sheet does.
            Family::Wood => 0.045 * self.size.max(0.4) * rng.spread(0.45),
            // Gypsum goes on crumbling round the hole, and the paper tears.
            Family::Board | Family::Paper => 0.09 * rng.spread(0.3),
            _ => 0.035 * rng.spread(0.25),
        };
        (deep / self.v).clamp(60e-6, 1e-3)
    }
}

impl Engine {
    pub(super) fn push_of(&self, push: f32) -> f32 {
        if self.raw { 1.0 } else { push }
    }

    fn fracture(&mut self, h: &Hit, f: &Fracture, rng: &mut Rng) {
        let p = f.p * h.size * (h.v / 180.0).clamp(0.2, 3.0).sqrt() * rng.range(0.85, 1.18);
        if self.lost(h.at, p) {
            return;
        }
        let mut list = Vec::with_capacity(f.chips + f.after + 4);
        let knock = |t: f32, w: f32, p: f32, rng: &mut Rng| match f.ring {
            // Every other break only parts something, and frees nothing that could ring.
            Some(ring) if rng.next() & 1 == 0 => ring.knock(t, w, p, rng),
            _ => Knock { t, w, p, ..Default::default() },
        };
        // Stone or paste, nail or knot: no two spots give way at the same pace.
        let s = h.pace * rng.spread(0.28);
        let lift = f.dig * s * rng.range(0.7, 1.2);
        list.push(Knock { t: lift, w: f.w * s, p: 1.0, ..Default::default() });
        // The crater does not lift in one piece.
        for i in 1..4 {
            let g = rng.range(0.2, 0.55) / i as f32;
            list.push(Knock { t: lift * rng.range(0.6, 3.0), w: f.w * s * rng.range(0.4, 1.3), p: g, ..Default::default() });
        }
        for _ in 0..f.chips {
            let w = rng.log_range(f.fine.0, f.fine.1);
            let g = f.share * (w / f.fine.1).powf(0.6) * rng.spread(0.5) * if rng.next() & 3 == 0 { -1.0 } else { 1.0 };
            list.push(knock(lift * 1.6 * rng.uni(), w * s, g, rng));
        }
        // All of these together reach the peak; one that comes later is held against it alone.
        let whole = summit(&list);
        list.iter_mut().for_each(|x| (x.p, x.ring) = (x.p / whole, x.ring / whole));
        for _ in 0..f.after {
            // Most follow at once, a few much later.
            let u = rng.expo().powf(1.7);
            let w = rng.log_range(f.fine.0 * 1.5, f.fine.1 * 2.0);
            let g = f.late / (1.0 + u).powf(1.3) * rng.spread(0.7) * if rng.next() & 1 == 0 { -1.0 } else { 1.0 };
            list.push(knock(lift + f.tail * s.sqrt() * u, w * s, g, rng));
        }
        let k = p * self.loud(p) * self.push_of(PUSH);
        list.iter_mut().for_each(|x| (x.p, x.ring) = (x.p * k, x.ring * k));
        self.add_knocks(Knocks::new([h.e; 3], h.t, list));
    }

    /// A tile or a coat of plaster is part of the wall behind it. Left standing a finger before that wall,
    /// the hit would meet its own echo and lose what lies round 4 kHz.
    fn seated(&self, at: V3, n: V3) -> V3 {
        let mut q = at;
        for k in 0..3 {
            let face = if n[k] > 0.0 { self.room.lo[k] } else { self.room.hi[k] };
            if n[k].abs() > 0.7 && (at[k] - face).abs() < 0.04 {
                q[k] = face;
            }
        }
        q
    }

    /// Sets a built-in part ringing. `band` is the span of pitches worth having at full speed.
    fn sound_out(&mut self, h: &Hit, id: i32, place: [f32; 2], plate: &Plate, band: (f32, f32), len: f32) {
        // Metal only: whatever else a wall is made of has died away before a beat could be heard.
        let twins = plate.eta < 0.008;
        // Slowed down, the part needs modes higher up. It gets a second set, keyed by the speed.
        let slow = (self.dt() * 48_000.0) as f32;
        let gear = (-slow.log2() / 1.7).round().max(0.0);
        let lift = 2f32.powf(gear * 1.7);
        let (lo, hi) = ((band.0 * lift.sqrt()).min(0.3 * band.1 * lift), (band.1 * lift).min(400e3));
        let key = key(FIXED, id) ^ (gear as u64) << 40;
        let i = self.panel(key, h.at, |rng| if twins { paired(plate.leaves(lo, hi, rng), rng) } else { plate.leaves(lo, hi, rng) });
        let pa = self.panels[i].answer(place, h.j, len);
        if !self.lost(h.at, pa) {
            let k = self.loud(pa) * self.push_of(PUSH);
            self.panels[i].strike(h.t, len, h.j * k, place);
        }
    }

    /// The built-in part at a point: its number, its size along, across and through, and where on it.
    fn part_at(&self, h: &Hit, mat: usize, m: &Mat) -> (i32, V3, [f32; 2]) {
        let Some((i, s)) = self.room.solid_at(h.at, mat) else {
            if let Some((id, mut d)) = self.solid_at(h.at, mat) {
                d.sort_by(|a, b| b.total_cmp(a));
                return (id, d, [0.31, 0.43]);
            }
            // Nothing there in the room's list: outer walls and ground are thick.
            let d = if m.family == Family::Stone { [3.0, 2.6, 0.2] } else { super::default_dims(m) };
            return (1000 + mat as i32, d, [0.31, 0.43]);
        };
        let d = sub(h.at, s.c);
        let through = (0..3).max_by(|a, b| dot(s.ax[*a], h.n).abs().total_cmp(&dot(s.ax[*b], h.n).abs())).unwrap();
        let (mut a, mut b) = ((through + 1) % 3, (through + 2) % 3);
        if s.h[a] < s.h[b] {
            std::mem::swap(&mut a, &mut b);
        }
        let place = [a, b].map(|k| (0.5 + 0.5 * dot(d, s.ax[k]) / s.h[k]).clamp(0.01, 0.99));
        (i as i32, [2.0 * s.h[a], 2.0 * s.h[b], 2.0 * s.h[through]], place)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn bullet(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, n: V3, p: [f32; 4], rng: &mut Rng) {
        let body = ids.1;
        // Whatever it was doing in the air ends here.
        self.whines.iter_mut().filter(|w| w.id == ids.0 && w.t0 < t).for_each(|w| w.end = w.end.min(t + w.fade as f64));
        let mat = if self.mats.name(mats.0) == "lead" || self.mats.name(mats.0) == "copper" { mats.1 } else { mats.0 };
        let m = self.mats.list[mat];
        let (lost, vin, vout, how) = (p[0].max(0.0), p[1].max(1.0), p[2].clamp(0.0, 3000.0), p[3] as i32);
        let mass = (2.0 * lost / (vin * vin - vout * vout).max(vin * vin * 0.05)).clamp(1e-6, 0.04);
        let skipped = how == 2;
        let size = (lost / WHOLE).min(12.0).cbrt();
        let quick = (vin / 360.0).clamp(0.15, 4.0).sqrt();
        let thin = matches!(m.family, Family::Board | Family::Paper | Family::Metal | Family::Glass);
        let h = Hit {
            t,
            e: self.emitter(self.seated(at, n), None),
            at,
            n,
            size,
            pace: if thin { 1.0 } else { size } / quick,
            lost,
            j: mass * (vin - vout * if skipped { 0.7 } else { 1.0 }).max(0.0),
            v: (0.5 * (vin + vout)).max(20.0),
            skipped,
        };
        // Fragments with less than this only tick, and there can be forty of them.
        if lost < 0.02 || self.lost(at, 90.0 * h.size) {
            return;
        }
        if body > 0 && lost > 2.0 && m.family != Family::Soft {
            let len = h.stays(m.family, rng);
            self.knock_loose(t, body, &m, mat, 1.0, h.j, len, at, rng.uni(), rng);
        }
        let name = self.inside(body, mat);
        match (m.family, name.as_str()) {
            (_, "powder") => self.fracture(&h, &Fracture { p: 24.0, w: 260e-6, dig: 250e-6, chips: 24, fine: (30e-6, 220e-6), share: 0.35, after: 90, tail: 14e-3, late: 0.16, ring: None }, rng),
            (_, "furniture") => self.wood(&h, mat, &m, body, rng),
            (_, "tile") => self.tile(&h, &m, rng),
            (Family::Stone, _) => self.masonry(&h, &name, mat, &m, body, rng),
            (Family::Board | Family::Paper, _) => self.board(&h, mat, &m, body, rng),
            (Family::Metal, _) => self.metal(&h, mat, &m, body, rng),
            (Family::Wood, _) => self.wood(&h, mat, &m, body, rng),
            (Family::Glass, _) => self.pane_hit(&h, mat, name == "glass_annealed", rng),
            (Family::Plastic, _) => self.fracture(&h, &Fracture { p: 22.0, w: 70e-6, dig: 90e-6, chips: 24, fine: (6e-6, 40e-6), share: 0.35, after: 10, tail: 3e-3, late: 0.12, ring: None }, rng),
            (Family::Soft, _) => self.soft_hit(&h, &name, rng),
        }
        if skipped && vout > 60.0 {
            self.whine(&h, ids.0, vin, vout, mass, rng);
        }
    }

    /// What a bullet finds in a loose thing. The simulation knows the outside; the weight tells the rest.
    fn inside(&self, body: i32, mat: usize) -> String {
        let name = self.mats.name(mat);
        let Some(k) = self.known.get(&body).filter(|_| body > 0) else { return name.into() };
        let packed = k.mass / (8.0 * k.half[0] * k.half[1] * k.half[2]);
        match name {
            // Rubble and mix in bags; loose chunks weigh far less.
            "plaster" if k.mass > 12.0 => "powder",
            "cardboard" if packed > 1200.0 => "tile",
            "cloth" if k.mass > 30.0 => "furniture",
            _ => name,
        }
        .into()
    }

    fn masonry(&mut self, h: &Hit, name: &str, mat: usize, m: &Mat, body: i32, rng: &mut Rng) {
        let less = if h.skipped { 0.6 } else { 1.0 };
        let f = match name {
            // Soft paste over a wall: it gives slowly, then crumbles for some time.
            "plaster" => Fracture { p: 90.0, w: 210e-6, dig: 240e-6, chips: 44, fine: (50e-6, 300e-6), share: 0.36, after: 130, tail: 24e-3, late: 0.24, ring: None },
            "brick" => Fracture { p: 150.0, w: 50e-6, dig: 75e-6, chips: 60, fine: (9e-6, 60e-6), share: 0.40, after: 100, tail: 9e-3, late: 0.22, ring: Some(CLINKER) },
            _ => Fracture { p: 170.0, w: 35e-6, dig: 60e-6, chips: 70, fine: (3e-6, 28e-6), share: 0.5, after: 90, tail: 6e-3, late: 0.2, ring: Some(FLAKE) },
        };
        let less = if name == "concrete" { less * self.underfoot(h.at, 0).hard } else { less };
        // Brick under plaster breaks behind what is still coming off in front of it: duller, and with less of its clink.
        let covered = name != "plaster" && (h.t - self.skim.0).abs() < 2e-3 && len(sub(h.at, self.skim.1)) < 0.06;
        let f = if covered { Fracture { p: 0.75 * f.p, w: 1.8 * f.w, fine: (2.5 * f.fine.0, 1.8 * f.fine.1), ring: None, ..f } } else { f };
        if name == "plaster" {
            self.skim = (h.t, h.at);
        }
        self.fracture(h, &Fracture { p: f.p * less, ..f }, rng);
        if body <= 0 && h.lost > 20.0 {
            let (id, d, place) = self.part_at(h, mat, m);
            let wall = Plate { a: d[0].min(3.4), b: d[1].min(2.8), h: d[2], rho: m.rho, e: [m.e; 2], held: [true, d[1] > 0.6], eta: 0.016, leak: 14.0, baffled: d[1] > 0.6 };
            // A skim coat moves with the wall behind it, and ground does not move at all.
            let wall = if d[2] < 0.03 { Plate { h: 0.215, rho: 1900.0, e: [12e9; 2], ..wall } } else { wall };
            if h.n[1] < 0.8 {
                let bite = match name {
                    _ if covered => 260e-6,
                    "concrete" => 85e-6,
                    "brick" => 130e-6,
                    _ => 260e-6,
                };
                let id = if d[2] < 0.03 { 800 + (h.n[0].abs() > 0.5) as i32 } else { id };
                self.sound_out(h, id, place, &wall, (40.0, 13_000.0), bite * h.size.max(0.5) * rng.spread(0.2));
            }
        }
        // Crater radius per cube root of joule and depth to radius, as the simulation carves it.
        let (reach, deep, touch, fine, stuff) = match name {
            "concrete" => (2.55e-3, 0.36, 60e-6, 0.55, CONCRETE),
            "brick" => (3.1e-3, 0.42, 110e-6, 0.36, BRICK),
            _ => (3.3e-3, 0.30, 170e-6, 0.42, PLASTER),
        };
        let r = reach * (h.lost * less).cbrt();
        let mass = m.rho * 0.55 * 3.14 * r * r * r * deep * 0.55;
        let s = Spill { rho: m.rho, mass, most: 0.55 * r, speed: 26.0, open: (0.45, 1.3), touch, stuff, fine, clings: if name == "plaster" { 0.45 } else { 0.25 } };
        self.spill(h.t, h.at, h.n, &s, rng);
    }

    fn tile(&mut self, h: &Hit, m: &Mat, rng: &mut Rng) {
        let f = Fracture { p: 150.0, w: 19e-6, dig: 30e-6, chips: 60, fine: (3e-6, 22e-6), share: 0.4, after: 80, tail: 8e-3, late: 0.1, ring: Some(Ring { f: (2200.0, 11_000.0), t60: (0.03, 0.25), share: 0.45 }) };
        self.fracture(h, &f, rng);
        let r = 2.9e-3 * h.lost.cbrt();
        let s = Spill { rho: m.rho, mass: m.rho * 3.14 * r * r * 0.005, most: 0.6 * r, speed: 26.0, open: (0.3, 1.35), touch: 45e-6, stuff: CHINA, fine: 0.4, clings: 0.2 };
        self.spill(h.t, h.at, h.n, &s, rng);
    }

    fn board(&mut self, h: &Hit, mat: usize, m: &Mat, body: i32, rng: &mut Rng) {
        // Paper tears and gypsum crumbles: longer, duller breaks, few of them sharp.
        let f = Fracture { p: 45.0, w: 180e-6, dig: 120e-6, chips: 30, fine: (30e-6, 260e-6), share: 0.35, after: 70, tail: 20e-3, late: 0.15, ring: None };
        self.fracture(h, &f, rng);
        if body <= 0 {
            let (id, d, place) = self.part_at(h, mat, m);
            // Screwed to studs 400 mm apart: each bay is a drum of its own.
            let bays = (d[1] / 0.4).round().max(1.0);
            let bay = place[1] * bays;
            let id = id * 8 + bay.min(7.0) as i32 + 2000;
            let p = Plate { a: d[0].min(2.4), b: d[1] / bays, h: d[2], rho: m.rho, e: [2.6e9, 2.1e9], held: [true; 2], eta: 0.045, leak: 20.0, baffled: true };
            self.sound_out(h, id, [place[0], bay.fract().clamp(0.05, 0.95)], &p, (60.0, 16_000.0), h.stays(m.family, rng));
        }
        let r = 0.0045 + 2.4e-3 * h.lost.cbrt();
        let s = Spill { rho: m.rho, mass: m.rho * 3.14 * r * r * 0.007, most: 0.5 * r, speed: 14.0, open: (0.0, 0.9), touch: 190e-6, stuff: PLASTER, fine: 0.4, clings: 0.4 };
        self.spill(h.t, h.at, h.n, &s, rng);
    }

    fn metal(&mut self, h: &Hit, mat: usize, m: &Mat, body: i32, rng: &mut Rng) {
        // Metal parts without shattering: one hard edge, then the ring.
        let f = Fracture { p: 80.0, w: 26e-6, dig: 40e-6, chips: 26, fine: (7e-6, 34e-6), share: 0.35, after: 12, tail: 1.5e-3, late: 0.08, ring: None };
        self.fracture(h, &f, rng);
        if body > 0 {
            return;
        }
        let (id, d, place) = self.part_at(h, mat, m);
        // The bullet is through sooner, but the dent around the hole goes on forming.
        let len = ((0.06 + 2.0 * d[2].min(0.004)) / h.v).clamp(120e-6, 500e-6) * rng.spread(0.15);
        let held = [true, true];
        if d[2] < 0.0035 && d[0] * d[1] > 0.3 {
            // A sheet that size built in is the skin of a door: two of them on a light core, which
            // stiffens the whole and soaks up part of what the skin does by itself.
            let skin = Plate { a: d[0], b: d[1], h: d[2], rho: m.rho, e: [m.e; 2], held, eta: 0.0014, leak: 5.5, baffled: true };
            self.sound_out(h, id, place, &skin, (330.0, 22_000.0), len);
            let door = Plate { h: 0.048, rho: 460.0, e: [1.0e10; 2], eta: 0.012, leak: 9.0, ..skin };
            self.sound_out(h, 700, place, &door, (40.0, 2500.0), 3.0 * len);
        } else if d[0] > 5.0 * d[1] && d[2] > 0.012 {
            // Posts and rails are tubes: they bend as bars and their walls ring above that.
            let wall = 0.0025;
            let bar = Plate { a: d[0].min(1.6), b: d[1], h: d[2], rho: m.rho * 4.0 * wall / d[1].max(d[2]), e: [m.e * 7.0 * wall / d[1].max(d[2]); 2], held: [false, false], eta: 0.004, leak: 14.0, baffled: false };
            self.sound_out(h, id, place, &bar, (60.0, 9000.0), len);
        } else {
            let p = Plate { a: d[0].min(1.5), b: d[1], h: d[2].min(0.02), rho: m.rho, e: [m.e; 2], held: [false, false], eta: 0.006, leak: 30.0, baffled: false };
            self.sound_out(h, id, place, &p, (60.0, 22_000.0), len);
        }
    }

    fn wood(&mut self, h: &Hit, mat: usize, m: &Mat, body: i32, rng: &mut Rng) {
        let ply = self.mats.name(mat) == "plywood";
        // Fibres are pushed aside and tear one bundle after another.
        let f = Fracture { p: 114.0, w: 90e-6, dig: 170e-6, chips: 40, fine: (28e-6, 150e-6), share: 0.4, after: 60, tail: 9e-3, late: 0.22, ring: Some(FIBRE) };
        self.fracture(h, &f, rng);
        if body <= 0 {
            let (id, d, place) = self.part_at(h, mat, m);
            // Nailed down every metre or so.
            let long = d[0].min(1.1);
            let place = [(place[0] * d[0] / long).fract().clamp(0.04, 0.96), place[1]];
            let e = if ply { [6.5e9, 4.0e9] } else { [10.5e9, 0.55e9] };
            let p = Plate { a: long, b: d[1].min(0.6), h: d[2], rho: m.rho, e, held: [true, d[1] > 0.5], eta: 0.014, leak: 20.0, baffled: d[1] > 0.5 };
            self.sound_out(h, id, place, &p, (60.0, 16_000.0), h.stays(m.family, rng));
        }
        let s = Spill { rho: m.rho, mass: 0.35e-3 * h.size.powi(2), most: 0.006 * h.size, speed: 9.0, open: (0.2, 1.2), touch: 130e-6, stuff: Stuff { t60: 0.03, ..PLASTER }, fine: 0.4, clings: 0.15 };
        self.spill(h.t, h.at, h.n, &s, rng);
    }

    fn soft_hit(&mut self, h: &Hit, name: &str, rng: &mut Rng) {
        let armour = name == "kevlar";
        let f = Fracture { p: if armour { 22.0 } else { 11.0 }, w: if armour { 260e-6 } else { 330e-6 }, dig: 300e-6, chips: 26, fine: (14e-6, 260e-6), share: 0.4, after: 30, tail: 7e-3, late: 0.14, ring: None };
        self.fracture(h, &f, rng);
    }

    fn whine(&mut self, h: &Hit, id: i32, vin: f32, vout: f32, mass: f32, rng: &mut Rng) {
        // What it lost at one end set it turning.
        let long = 0.0155 * (mass / 0.008).cbrt();
        let turn = (vin - vout).max(0.1 * vin) / long / 6.28 * rng.log_range(0.2, 0.65);
        // Broadside it drags far more than end on, and a force that swings is what radiates.
        let drag = 0.2 * vout * vout * long * 0.6 * long;
        let pa = drag * 2.0 * turn * 6.28 / (4.0 * 3.14 * 344.0) * rng.range(0.6, 1.2);
        if self.lost(h.at, pa) || self.whines.len() > 5 {
            return;
        }
        // It skims off mostly along the surface, whichever way that is.
        let side = unit(cross(h.n, [rng.bi(), rng.bi(), rng.bi()]), [1.0, 0.0, 0.0]);
        let go = unit(add(side, mul(h.n, 0.35)), h.n);
        let see = sub(h.at, self.me.pos);
        let r = len(see).max(0.3);
        let k = pa * self.loud(pa) * self.push_of(PUSH);
        let mut parts = [0.45, 1.0, 0.16, 0.40, 0.09, 0.18, 0.07];
        parts.iter_mut().for_each(|a| *a *= rng.spread(0.6));
        self.whines.push(Whine {
            e: h.e,
            id,
            t0: h.t,
            // Until it meets something. Its next hit may come sooner and ends it then.
            end: h.t + (self.flight(add(h.at, mul(h.n, 0.03)), go) / vout).clamp(0.004, 0.9) as f64,
            turn,
            tau: rng.log_range(0.06, 0.19),
            last: rng.range(0.5, 0.8),
            fade: 3e-4,
            p: k,
            away: [vout * dot(go, see) / r / 344.0, vout / 344.0],
            swing: 2.0 * r / vout,
            far: r.max(1.0) / vout * 1.4,
            parts,
            phase: 0.0,
            rng: Rng::new(rng.next() as u64),
            svf: Svf::default(),
        });
    }

    pub(super) fn wound(&mut self, t: f64, at: V3, p: [f32; 4], rng: &mut Rng) {
        let hit = (p[1].max(0.0) / 300.0).clamp(0.05, 4.0).sqrt();
        let pa = 1.6 * hit;
        let k = self.loud(pa);
        let e = self.emitter(at, None);
        self.add_burst(Burst::new(e, t, 0.0009, 0.0045, rng.range(420.0, 720.0), 0.8, pa * k * 0.5, *rng));
    }

    fn pane_hit(&mut self, h: &Hit, mat: usize, annealed: bool, rng: &mut Rng) {
        let f = Fracture { p: 90.0, w: 24e-6, dig: 35e-6, chips: 40, fine: (3e-6, 24e-6), share: 0.4, after: if annealed { 50 } else { 10 }, tail: 5e-3, late: 0.1, ring: Some(SHARDS) };
        self.fracture(h, &f, rng);
        if let Some(i) = self.pane_at(h.at, mat) {
            self.shake_pane(h.t, i as i32, h.at, h.j, 0.03 / h.v, 0.0);
        }
        let s = Spill { rho: 2500.0, mass: 1.2e-3 * h.size, most: 0.004, speed: 24.0, open: (0.1, 1.1), touch: 32e-6, stuff: GLASS, fine: 0.4, clings: 0.1 };
        self.spill(h.t, h.at, h.n, &s, rng);
    }
}
