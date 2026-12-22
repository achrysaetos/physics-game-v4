//! What things are, from material and mass, and the modes that follow from their shape.

use crate::dsp::Rng;
use crate::materials::{Family, Mat};
use crate::voices::{Mode, MODES};
use std::f32::consts::PI;

const AIR: f32 = 1.2;

/// Extra facts about a body the app may register; without them mass and material decide.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub mat: usize,
    pub mass: f32,
    pub half: [f32; 3],
    pub inside: Inside,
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
            _ => return Known { mat, mass, half, inside: Inside::Solid },
        };
        let inside = if mass > 0.5 * m.rho * volume {
            Inside::Solid
        } else if m.family == Family::Metal && !round {
            let long = half.iter().fold(0.0f32, |a, b| a.max(*b));
            let r = (mass / (m.rho * PI * 2.0 * long)).sqrt();
            return Known { mat, mass, half: [long, r, r], inside: Inside::Solid };
        } else if mass > thickest * m.rho * area {
            Inside::Filled
        } else {
            Inside::Empty
        };
        Known { mat, mass, half, inside }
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

struct Maker<'a> {
    out: Vec<Mode>,
    rng: &'a mut Rng,
    area: f32,
    mass: f32,
    size: f32,
    eta: f32,
    chi: f32,
}

impl Maker<'_> {
    /// Radiation of one mode per unit push: a plate-like source of area S whose efficiency
    /// falls once the object is smaller than the wave it makes.
    fn put(&mut self, f: f32, weight: f32) {
        let f = f * (1.0 + 0.02 * self.rng.bi());
        if !(20.0..600e3).contains(&f) || self.out.len() >= MODES {
            return;
        }
        let ka = 2.0 * PI * f / 344.0 * self.size;
        let chi = self.chi * ka / (1.0 + ka * ka).sqrt();
        let gain = AIR * 2.0 * PI * f * self.area * chi / (4.0 * PI * self.mass * 0.25) * weight * self.rng.range(0.6, 1.3);
        let sigma = PI * f * self.eta * self.rng.range(0.75, 1.35);
        self.out.push(Mode { f, sigma, gain });
    }
    /// Ultrasonic partials, silent at full speed, that slow motion brings down into hearing.
    fn above(&mut self) {
        let mut f = self.out.iter().map(|m| m.f).fold(500.0, f32::max);
        while self.out.len() < MODES && f < 420e3 {
            f *= self.rng.range(1.16, 1.42);
            self.put(f, 0.55);
        }
    }
}

pub fn modes(kind: Kind, m: &Mat, mass: f32, rng: &mut Rng) -> Vec<Mode> {
    let c = (m.e / m.rho).sqrt();
    let mass = mass.max(2e-4);
    let mut k = Maker { out: Vec::with_capacity(MODES), rng, area: 1e-3, mass, size: 0.01, eta: m.eta, chi: 0.03 };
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
            k.area = 4.0 * len * thick;
            k.size = 0.5 * thick;
            k.eta = m.eta.max(0.004);
            let f1 = 1.03 * c * thick / (len * len);
            for (i, a) in [1.0, 1.52, 1.94, 2.71, 3.3, 4.4, 5.9, 7.7].iter().enumerate() {
                k.put(f1 * a, 1.0 / (1.0 + 0.2 * i as f32));
            }
        }
        Kind::Sheet { a, b, h } => {
            k.area = a * b;
            k.size = 0.5 * b;
            k.chi = 0.02;
            let d = PI / 2.0 * h * c / (12.0f32 * (1.0 - m.nu * m.nu)).sqrt();
            let mut all: Vec<f32> = Vec::new();
            for u in 1..18 {
                for v in 1..14 {
                    all.push(d * ((u as f32 / a).powi(2) + (v as f32 / b).powi(2)));
                }
            }
            all.sort_by(f32::total_cmp);
            let top = all[0] * 160.0;
            let pick = MODES - 4;
            let mut last = 0.0;
            for i in 0..pick {
                let want = all[0] * (top / all[0]).powf(i as f32 / (pick - 1) as f32);
                if let Some(f) = all.iter().copied().find(|f| *f >= want && *f > last) {
                    last = f;
                    k.put(f, 1.0);
                }
            }
        }
    }
    k.above();
    k.out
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
