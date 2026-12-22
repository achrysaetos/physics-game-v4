//! What things are, and how each rings: from its real mesh where that has been solved
//! (`things.rs`), else from formulas for bars, plates and shells of its size and mass.

use crate::dsp::{mix, Rng};
use crate::materials::{Family, Mat};
use crate::things::{named, Point, Tail, Thing};
use crate::voices::{Hum, Mode, Thrown, MODES};
use std::f32::consts::PI;
use std::ops::Deref;
use std::rc::Rc;

const AIR: f32 = 1.2;
const SOUND: f32 = 344.0;

/// Extra facts about a body the app may register; without them mass and material decide.
#[derive(Clone, Copy)]
pub struct Known {
    pub mat: usize,
    pub mass: f32,
    pub half: [f32; 3],
    pub inside: Inside,
    /// Its solved modes, for a thing that has them.
    pub thing: Option<&'static Thing>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inside {
    Solid,
    /// Thin walls round air: rings.
    Empty,
    /// Thin walls round paint, powder or paste: thuds.
    Filled,
}

impl Known {
    /// Tells what is inside from the mass its outline would have if it were solid. Light round
    /// metal is a tin. Light metal of any other shape is a tool or a frame, which rings as a bar.
    pub fn weighed(m: &Mat, mat: usize, mass: f32, half: [f32; 3], volume: f32, round: bool) -> Known {
        let area = 8.0 * (half[0] * half[1] + half[1] * half[2] + half[0] * half[2]);
        let thickest = match m.family {
            Family::Metal => 1.5e-3,
            Family::Plastic => 4e-3,
            _ => return Known { mat, mass, half, inside: Inside::Solid, thing: None },
        };
        let inside = if mass > 0.5 * m.rho * volume {
            Inside::Solid
        } else if m.family == Family::Metal && !round {
            let long = half.iter().fold(0.0f32, |a, b| a.max(*b));
            let r = (mass / (m.rho * PI * 2.0 * long)).sqrt();
            return Known { mat, mass, half: [long, r, r], inside: Inside::Solid, thing: None };
        } else if mass > thickest * m.rho * area {
            Inside::Filled
        } else {
            Inside::Empty
        };
        Known { mat, mass, half, inside, thing: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Case { r: f32, len: f32, wall: f32, full: bool },
    Hull { full: bool },
    Bar { len: f32, r: f32 },
    /// Folded sheet: magazines, tins, buckets.
    Tin { a: f32, b: f32, wall: f32, full: bool },
    Gun { long: bool },
    Lump { len: f32, thick: f32 },
    Sheet { a: f32, b: f32, h: f32 },
}

pub fn kind_of(m: &Mat, name: &str, mass: f32, known: Option<&Known>) -> Kind {
    if let Some(k) = known {
        let mut d = k.half.map(|h| 2.0 * h);
        d.sort_by(|a, b| b.total_cmp(a));
        let guessed = kind_of(m, name, mass, None);
        if matches!(guessed, Kind::Case { .. } | Kind::Hull { .. }) {
            return guessed;
        }
        if k.inside != Inside::Solid {
            let area = 2.0 * (d[0] * d[1] + d[1] * d[2] + d[0] * d[2]);
            let full = k.inside == Inside::Filled;
            let most = if !full { 5e-3 } else if m.family == Family::Metal { 0.4e-3 } else { 2.5e-3 };
            return Kind::Tin { a: d[0], b: d[1], wall: (mass / (m.rho * area)).clamp(0.2e-3, most), full };
        }
        if d[2] < 0.25 * d[1] {
            return Kind::Sheet { a: d[0], b: d[1], h: d[2] };
        }
        if d[1] < 0.35 * d[0] {
            return Kind::Bar { len: d[0], r: 0.25 * (d[1] + d[2]) };
        }
        return Kind::Lump { len: d[0], thick: d[2] };
    }
    let cube = (mass / m.rho).cbrt();
    match (m.family, name) {
        (Family::Metal, "brass") => match mass {
            x if x < 0.0052 => Kind::Case { r: 4.8e-3, len: 0.019, wall: 0.36e-3, full: false },
            x if x < 0.0085 => Kind::Case { r: 4.6e-3, len: 0.0447, wall: 0.42e-3, full: false },
            // A live 5.56 is half a gram lighter than a live 9 mm.
            x if (0.0112..0.0121).contains(&x) => Kind::Case { r: 4.6e-3, len: 0.057, wall: 0.42e-3, full: true },
            x if x < 0.030 => Kind::Case { r: 4.8e-3, len: 0.030, wall: 0.40e-3, full: true },
            _ => Kind::Hull { full: true },
        },
        (Family::Plastic, _) if (0.005..0.016).contains(&mass) => Kind::Hull { full: false },
        (Family::Plastic, _) if (0.030..0.060).contains(&mass) => Kind::Hull { full: true },
        (Family::Metal, _) => match mass {
            x if x < 0.020 => Kind::Bar { len: (x / m.rho / (PI * 4e-6)).clamp(0.006, 0.06), r: 2e-3 },
            x if x < 0.055 => Kind::Lump { len: cube * 2.6, thick: cube * 0.5 },
            x if x < 0.36 => Kind::Tin { a: 0.125, b: 0.034, wall: 0.75e-3, full: false },
            x if x < 0.62 => Kind::Bar { len: 0.24, r: 0.009 },
            x if x < 1.6 => Kind::Gun { long: false },
            x if x < 5.5 => Kind::Gun { long: true },
            _ => Kind::Lump { len: cube * 2.2, thick: cube * 0.5 },
        },
        (Family::Wood, _) => Kind::Bar { len: cube * 4.0, r: cube * 0.28 },
        (Family::Board | Family::Glass, _) => {
            let h = if m.family == Family::Glass { 0.008 } else { 0.0125 };
            let a = (mass / m.rho / h).sqrt();
            Kind::Sheet { a: a * 1.2, b: a / 1.2, h }
        }
        (Family::Paper, _) => Kind::Tin { a: cube * 2.5, b: cube * 1.8, wall: 3e-3, full: false },
        _ => Kind::Lump { len: cube * 1.5, thick: cube * 0.7 },
    }
}

/// Solved in advance or made up on the spot.
#[derive(Clone)]
pub enum Ring {
    Solved(&'static Thing),
    Made(Rc<Thing>),
}

impl Deref for Ring {
    type Target = Thing;
    fn deref(&self) -> &Thing {
        match self {
            Ring::Solved(t) => t,
            Ring::Made(t) => t,
        }
    }
}

/// The air in a thing closed at one end and open at the other: a quarter wave long and its odd multiples.
/// Knocking the thing along its axis leaves the air behind, which is most of what a case says in the
/// first 3 ms (`/tmp/ref/action/facts.md`: 9 mm 4917 Hz with Q 13, 5.56 mm 1736 and 5865 Hz, 12 gauge 1356 and 4533 Hz).
#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub hz: [f32; 2],
    pub q: [f32; 2],
    /// Area of the open end, m2.
    pub mouth: f32,
}

impl Air {
    /// From the depth and radius of a straight pot. It loses what its mouth radiates and what rubs off on the walls.
    pub fn pot(deep: f32, r: f32) -> Air {
        let f = SOUND / (4.0 * (deep + 0.61 * r));
        let q = |f: f32| {
            let ka = 2.0 * PI * f / SOUND * r;
            PI * f / (0.5 * ka * ka * 2.0 * f.min(3.0 * f) + 3e-5 * f.sqrt() / r * SOUND)
        };
        Air { hz: [f, 3.0 * f], q: [q(f), q(3.0 * f)], mouth: PI * r * r }
    }
    /// Pressure at one metre per newton second along the axis of a thing of mass `m`: the column's end speed
    /// after a step of speed is 4/pi of the step, and what leaves the mouth radiates as a point source.
    fn gain(&self, m: f32) -> f32 {
        AIR * self.mouth * (4.0 / PI) * 2.0 * PI * self.hz[0] / (4.0 * PI * m)
    }
}

/// Everything about a thing that decides its sound when it is knocked.
pub struct What {
    pub ring: Ring,
    /// This piece's pitch against the solved one's: no two are cut, filled or dented alike.
    pub tune: f32,
    pub air: Option<Air>,
    /// A case or hull, struck now on its flank and now on its end.
    pub tube: bool,
    /// Room its outline takes up, m3: what it pushes aside when it is thrown back as a whole.
    pub bulk: f32,
    /// Radius of the spots that touch: at its ends and edges, and along its side, m.
    pub edge: f32,
    pub side: f32,
    /// Impulse of one slip of its joints, N s, if it is put together from pieces that rub.
    pub joint: f32,
    /// Extra decay while it lies on something, 1/s, and what a short touch leaves of a ring.
    pub rest: f32,
    pub spares: f32,
    /// Modes carried on above the solved ones.
    above: Vec<Mode>,
    hums: Vec<Hum>,
    /// Rms pressure at one metre per newton second of a short tap on a middling spot.
    pub loudness: f32,
}

impl What {
    pub fn new(ring: Ring, bulk: f32, rng: &mut Rng) -> What {
        let t: &Thing = &ring;
        let tune = 1.0 + 0.012 * rng.bi();
        let (mut above, mut hums) = (Vec::new(), Vec::new());
        let own = t.modes.len().min(MODES - 2);
        let tail = &t.tail;
        let density = |f: f32| tail.per_hz * (f / tail.from_hz).powf(tail.grow);
        let mut f = tail.from_hz;
        while own + above.len() < MODES - 2 {
            f += rng.range(0.4, 1.6) / density(f).max(1e-9);
            if density(f) * tail.eta * f > 1.0 || f > 1.2e6 {
                break;
            }
            above.push(Mode { f: f * tune, sigma: PI * f * tail.eta, gain: tail.gain });
        }
        while hums.len() < 6 && f < 60e3 && density(f) * tail.eta * f > 0.25 {
            let count = density(1.41 * f) * f;
            hums.push(Hum { f: 1.41 * f, sigma: PI * 1.41 * f * tail.eta, gain: (0.5 * count).sqrt() * tail.shape * tail.gain });
            f *= 2.0;
        }
        let n = t.points.len() as f32;
        let mean = |i: usize| t.points.iter().map(|p| p.shape[i] * p.shape[i]).sum::<f32>() / n;
        let rings: f32 = t.modes.iter().enumerate().filter(|m| m.1.hz < 20e3).map(|(i, m)| m.gain * m.gain * mean(i)).sum();
        let hum: f32 = hums.iter().filter(|h| h.f < 20e3).map(|h| h.gain * h.gain).sum();
        What { loudness: (rings + hum).sqrt(), tune, air: None, tube: false, bulk, edge: 1e-3, side: 5e-3, joint: 0.0, rest: 90.0, spares: 0.8, above, hums, ring }
    }

    pub fn modes(&self) -> Vec<Mode> {
        let own = self.ring.modes.iter().take(MODES - 2 - self.above.len());
        let mut out: Vec<Mode> = own.map(|m| Mode { f: m.hz * self.tune, sigma: PI * m.hz * m.eta, gain: m.gain }).collect();
        out.extend(&self.above);
        if let Some(a) = self.air {
            out.extend((0..2).map(|k| Mode { f: a.hz[k], sigma: PI * a.hz[k] / a.q[k], gain: a.gain(self.ring.mass) }));
        }
        out
    }
    pub fn hums(&self) -> &[Hum] {
        &self.hums
    }
    /// Speed of each of `modes()` per newton second at point `p`, for a blow of which the share `flank` goes
    /// square into the wall and `axial` along the thing.
    pub fn weights(&self, p: &Point, flank: f32, axial: f32) -> Vec<f32> {
        // A tube bends sideways. Pushed along its axis its lip is still dragged sideways by friction, a third of the push.
        let square = if self.tube { (flank * flank + 0.12 * axial * axial).sqrt() } else { 1.0 };
        let mut out: Vec<f32> = p.shape.iter().take(MODES - 2 - self.above.len()).map(|s| s * square).collect();
        let mut rng = Rng::new(mix(p.at.iter().fold(7, |h, x| mix(h ^ x.to_bits() as u64))));
        out.extend(self.above.iter().map(|_| self.ring.tail.shape * rng.gauss() * square));
        if self.air.is_some() {
            out.extend([axial, -axial]);
        }
        out
    }
    /// What it does to the air when it is thrown back whole, as a ball that takes up as much room. Over all
    /// directions a figure of eight has 0.58 of its loudest, and half of that is lost to its reflection in the
    /// surface it leaps from, which moves the other way. Without that half, screws and cases click 6 dB too
    /// loud for their ring (`/tmp/ref/impacts/facts.md`, screws).
    pub fn thrown(&self) -> Thrown {
        let tau = (3.0 * self.bulk / (4.0 * PI)).cbrt() / SOUND;
        Thrown { gain: AIR * 1.5 * self.bulk * 0.29 / (4.0 * PI * SOUND * self.ring.mass), tau }
    }
    /// Speed per newton at which waves carry energy off through a thing that is wide against the blow.
    pub fn drain(&self) -> f32 {
        let t = &self.ring.tail;
        if t.from_hz < 6e3 { 0.25 * t.per_hz * t.shape * t.shape } else { 0.0 }
    }
    /// A solved or made point at a place along the thing. Which way round the thing lies nobody says, so
    /// any of those about as far along will do.
    pub fn point(&self, along: f32, rng: &mut Rng) -> &Point {
        let all = &self.ring.points;
        let off = |p: &Point| (p.along - along).abs();
        let best = all.iter().map(off).fold(f32::MAX, f32::min) + 0.12;
        let of = all.iter().filter(|p| off(p) <= best).count();
        let pick = (rng.uni() * of as f32) as usize;
        all.iter().filter(|p| off(p) <= best).nth(pick.min(of - 1)).unwrap_or(&all[0])
    }
}

/// How a body sounds, from what is known of it.
pub fn what_is(m: &Mat, name: &str, mass: f32, known: Option<&Known>, rng: &mut Rng) -> What {
    let kind = kind_of(m, name, mass, known);
    let solved = match kind {
        Kind::Case { full, len, .. } => named(match (full, if full { len > 0.05 } else { len > 0.025 }) {
            (false, false) => "case9",
            (true, false) => "round9",
            (false, true) => "case556",
            (true, true) => "round556",
        }),
        _ => known.and_then(|k| k.thing),
    };
    let bulk = known.map_or(mass / m.rho, |k| 8.0 * k.half[0] * k.half[1] * k.half[2] * 0.7);
    let ring = solved.map_or_else(|| Ring::Made(Rc::new(made(kind, m, mass, rng))), Ring::Solved);
    let mut w = What::new(ring, bulk, rng);
    w.edge = 1e-3 * match m.family {
        Family::Metal => 0.8,
        Family::Glass => 0.5,
        Family::Stone => 1.0,
        _ => 2.0,
    };
    // A carton has something in it or lies on something: either takes the ring out of its walls.
    if m.family == Family::Paper {
        w.rest = 400.0;
    }
    w.side = 12.0 * w.edge;
    w.tube = matches!(kind, Kind::Case { .. } | Kind::Hull { .. });
    if matches!(w.ring.name.as_str(), "bench" | "sawhorse" | "stepladder") {
        w.joint = 1e-3;
    }
    match kind {
        Kind::Case { full, len, .. } => {
            let long = len > 0.025 && !full;
            // Pitch of the lowest pair in recordings of fired cases: 10.2 to 11.4 kHz for 9 mm.
            if !long && !full {
                w.tune = rng.range(10.2e3, 11.4e3) / w.ring.modes[0].hz;
            }
            w.bulk = if long { 3.0e-6 } else { 1.45e-6 };
            w.air = match (full, long) {
                (true, _) => None,
                (_, true) => Some(Air { hz: [1736.0, 5865.0], q: [43.0, 58.0], mouth: 2.55e-5 }),
                _ => Some(Air { hz: [4917.0, 14_750.0], q: [13.0, 5.5], mouth: 6.5e-5 }),
            };
            // The lip and the rim are thin edges bent round 5 mm: between two curvatures the root counts.
            w.edge = 0.9e-3;
            w.side = 9e-3;
            w.rest = 75.0;
            w.spares = if long { 0.45 } else { 0.8 };
        }
        Kind::Hull { full } => {
            w.bulk = 2.6e-5;
            w.air = (!full).then_some(Air { hz: [1356.0, 4533.0], q: [13.0, 25.0], mouth: 2.7e-4 });
            w.edge = 1.5e-3;
        }
        Kind::Bar { r, .. } => w.side = 4.0 * r,
        Kind::Tin { a, b, full: false, .. } => {
            w.air = Some(Air::pot(a.max(b), 0.45 * b.min(a)));
            w.rest = 50.0;
        }
        _ => {}
    }
    w
}

struct Maker<'a> {
    out: Vec<crate::things::Mode>,
    /// How strongly each mode moves against its fellows.
    pull: Vec<f32>,
    rng: &'a mut Rng,
    area: f32,
    mass: f32,
    size: f32,
    eta: f32,
    chi: f32,
}

impl Maker<'_> {
    /// Radiation of one mode: a plate-like source of area S whose efficiency
    /// falls once the object is smaller than the wave it makes.
    fn put(&mut self, f: f32, weight: f32) {
        let f = f * (1.0 + 0.02 * self.rng.bi());
        let ka = 2.0 * PI * f / SOUND * self.size;
        let chi = self.chi * ka / (1.0 + ka * ka).sqrt();
        let gain = AIR * 2.0 * PI * f * self.area * chi / (4.0 * PI) * 2.0 / self.mass.sqrt() * self.rng.range(0.6, 1.3);
        self.add(f, weight, gain);
    }
    fn add(&mut self, f: f32, weight: f32, gain: f32) {
        if !(20.0..600e3).contains(&f) || self.out.len() >= 40 {
            return;
        }
        self.out.push(crate::things::Mode { hz: f, eta: self.eta * self.rng.range(0.75, 1.35), gain });
        self.pull.push(weight);
    }
}

/// A thing nobody solved, from the formula for its kind.
pub fn made(kind: Kind, m: &Mat, mass: f32, rng: &mut Rng) -> Thing {
    let c = (m.e / m.rho).sqrt();
    let mass = mass.max(2e-4);
    let mut k = Maker { out: Vec::with_capacity(40), pull: Vec::with_capacity(40), rng, area: 1e-3, mass, size: 0.01, eta: m.eta, chi: 0.03 };
    let mut per_hz = 0.0;
    let mut long = 0.05;
    match kind {
        Kind::Case { r, len, wall, full } => {
            k.area = 2.0 * PI * r * len;
            k.size = r;
            k.chi = 0.110;
            k.eta = if full { 0.02 } else { 0.0021 };
            let drop = if full { 0.72 } else { 1.0 };
            let ring = |n: f32, w: f32| {
                w * c / (2.0 * PI * (12.0f32 * (1.0 - m.nu * m.nu)).sqrt() * r * r) * n * (n * n - 1.0) / (n * n + 1.0).sqrt()
            };
            // Mouth, waist and web flex at different heights along the shell; each pair splits
            // a little because no fired case is round, and the split beats.
            for (w, a) in [(0.62, 0.45), (0.80, 0.9), (1.0, 1.0), (1.24, 0.75), (1.55, 0.6), (1.95, 0.5)] {
                let f = ring(2.0, wall * w) * drop;
                k.put(f, a);
                let split = k.rng.range(1.006, 1.02);
                k.put(f * split, 0.8 * a);
            }
            for (w, a) in [(0.66, 0.5), (0.85, 0.5), (1.1, 0.4)] {
                k.put(ring(3.0, wall * w) * drop, a);
            }
            k.put(3.56 / (len * len) * c * r * 0.707 * drop, 0.6);
        }
        Kind::Hull { full } => {
            k.area = 4e-3;
            k.size = 0.012;
            k.eta = if full { 0.12 } else { 0.055 };
            for f in [905.0, 1290.0, 2060.0, 2560.0, 3700.0, 4900.0] {
                k.put(f * if full { 0.7 } else { 1.0 }, 1.0);
            }
            k.eta = 0.02;
            for f in [5200.0, 7400.0, 11_800.0] {
                k.put(f, 0.35);
            }
        }
        Kind::Bar { len, r } => {
            long = 0.5 * len;
            k.area = 2.0 * PI * r * len;
            k.size = r.max(0.25 * len);
            k.eta = m.eta.max(if len < 0.08 { 0.008 } else { 0.004 });
            let f1 = 3.56 / (len * len) * c * r * 0.5;
            for (i, a) in [1.0, 2.757, 5.404, 8.933, 13.34, 18.64].iter().enumerate() {
                k.put(f1 * a, 1.0 / (1.0 + 0.35 * i as f32));
                k.put(f1 * a * 1.09, 0.7 / (1.0 + 0.35 * i as f32));
            }
        }
        Kind::Tin { a, b, wall, full } => {
            long = 0.5 * a.max(b);
            k.area = 2.0 * a * b * 1.6;
            k.size = 0.5 * b;
            k.chi = 0.012;
            // What is inside loads the wall and drinks its ring.
            k.eta = m.eta * 3.0 + if full { 0.16 } else { 0.006 };
            let d = wall * c / 3.35 * if full { 0.6 } else { 1.0 };
            for (i, (u, v)) in [(1.0, 1.0), (2.0, 1.0), (3.0, 1.0), (4.0, 1.0), (1.0, 2.0), (5.0, 1.0), (3.0, 2.0), (6.0, 1.0), (1.0, 3.0), (4.0, 3.0), (2.0, 4.0)].iter().enumerate() {
                let f = 1.9 * PI / 2.0 * d * ((u / a) * (u / a) + (v / b) * (v / b));
                k.put(f, 1.0 / (1.0 + 0.12 * i as f32));
            }
        }
        Kind::Gun { long } => {
            k.area = if long { 0.10 } else { 0.03 };
            k.size = if long { 0.12 } else { 0.06 };
            k.chi = 0.013;
            k.eta = 0.013;
            let set: &[f32] = if long {
                &[310.0, 540.0, 905.0, 1340.0, 1980.0, 2670.0, 3480.0, 4600.0, 5900.0, 7600.0, 9900.0, 12_900.0, 16_800.0]
            } else {
                &[880.0, 1460.0, 2230.0, 2990.0, 3870.0, 5040.0, 6420.0, 8350.0, 10_700.0, 13_800.0, 18_100.0]
            };
            for f in set {
                k.put(*f, 1.0);
            }
        }
        Kind::Lump { len, thick } => {
            long = 0.5 * len;
            k.area = 4.0 * len * thick;
            k.size = 0.5 * thick;
            k.eta = m.eta.max(0.004);
            let f1 = 1.03 * c * thick / (len * len);
            for (i, a) in [1.0, 1.52, 1.94, 2.71, 3.3, 4.4, 5.9, 7.7].iter().enumerate() {
                k.put(f1 * a, 1.0 / (1.0 + 0.2 * i as f32));
            }
        }
        Kind::Sheet { a, b, h } => {
            long = 0.5 * a.max(b);
            // Across the grain a board is a tenth as stiff, a crossed ply a third; the mean of both ways counts.
            let c = c * if m.family != Family::Wood { 1.0 } else if h < 0.02 { 0.8 } else { 0.55 };
            // Modes per hertz of a plate.
            per_hz = 1.73 * a * b / (c * h);
            k.area = a * b;
            k.size = 0.5 * b;
            let d = PI / 2.0 * h * c / (12.0f32 * (1.0 - m.nu * m.nu)).sqrt();
            let mut all: Vec<f32> = Vec::new();
            for u in 1..18 {
                for v in 1..14 {
                    all.push(d * ((u as f32 / a).powi(2) + (v as f32 / b).powi(2)));
                }
            }
            all.sort_by(f32::total_cmp);
            // Bending waves faster than sound radiate as a piston does, slower ones only from the edges
            // (Cremer, Heckl and Petersson, Structure-Borne Sound, 6.7).
            let fast = SOUND * SOUND * 12f32.sqrt() / (2.0 * PI * c * h);
            for f in all.into_iter().take(36) {
                let edges = (4.0 * (a + b) * SOUND / fast / (PI * PI * k.area) * (f / fast).sqrt()).min(1.0);
                let sigma = if f < fast { edges.max((f / fast).powi(8)) } else { (1.0 / (1.0 - 0.8 * fast / f)).sqrt() };
                let gain = AIR * SOUND * (sigma * k.area / (4.0 * PI * mass)).sqrt() * k.rng.range(0.7, 1.35);
                k.add(f, 1.0, gain);
            }
        }
    }
    let mut order: Vec<usize> = (0..k.out.len()).collect();
    order.sort_by(|a, b| k.out[*a].hz.total_cmp(&k.out[*b].hz));
    let bends = matches!(kind, Kind::Bar { .. } | Kind::Lump { .. });
    let unit = 1.0 / mass.sqrt();
    let points = (0..13)
        .map(|i| {
            let along = i as f32 / 6.0 - 1.0;
            let shape = order
                .iter()
                .map(|o| {
                    let bend = (*o / 2 + 2) as f32 * 0.5 * PI * (along + 1.0);
                    let s = if bends { 2.0 * bend.cos() * (0.7 + 0.3 * along * along) } else { k.rng.gauss() * (0.7 + 0.6 * along * along) };
                    s * unit * k.pull[*o]
                })
                .collect();
            Point { contact: None, at: [along * long, 0.0, 0.0], along, shape }
        })
        .collect();
    let mut modes: Vec<crate::things::Mode> = Vec::with_capacity(order.len());
    for o in &order {
        modes.push(crate::things::Mode { ..k.out[*o] });
    }
    let last = modes.last().map_or(1000.0, |m| m.hz);
    let first = modes.first().map_or(500.0, |m| m.hz);
    let mean = modes.iter().rev().take(6).map(|m| m.gain).sum::<f32>() / modes.len().clamp(1, 6) as f32;
    let per_hz = if per_hz > 0.0 { per_hz } else { modes.len() as f32 / (last - first).max(500.0) * 0.5 };
    let tail = Tail { from_hz: last, per_hz, grow: 0.0, shape: unit, gain: mean, eta: k.eta };
    Thing { name: String::new(), mass, half: long, com: [0.0; 3], axis: 0, modes, points, tail }
}

/// Effective plane-strain stiffness of a contact pair.
pub fn pair_stiffness(a: &Mat, b: &Mat) -> f32 {
    let one = |m: &Mat| {
        let e = if m.family == Family::Wood { m.e * 0.09 } else { m.e };
        (1.0 - m.nu * m.nu) / e
    };
    1.0 / (one(a) + one(b))
}

/// Hertz contact time for mass `m`, tip radius `r`, closing speed `v`.
pub fn contact_time(m: f32, r: f32, stiff: f32, v: f32) -> f32 {
    (2.87 * (m * m / (r.max(3e-4) * stiff * stiff * v.max(0.01))).powf(0.2)).clamp(12e-6, 0.03)
}

/// Mass per square metre that a wall or top shows to a sudden push.
pub fn backing(m: &Mat, thick: f32) -> f32 {
    match m.family {
        Family::Stone => 1600.0,
        Family::Metal => 90.0,
        _ => (m.rho * thick).clamp(4.0, 480.0),
    }
}
