//! The bowl a bullet leaves in brittle stuff: scoops that broke out side by side, a crushed pit
//! where the nose went in, and a rim that no two hits share.
use super::spoke;
use crate::geom::{Layer, Mesh};
use crate::m;
use crate::rng::{noise2, RimNoise, Rng};
use glam::{DVec2, DVec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spall {
    pub radius: f64,
    pub depth: f64,
    /// Radius and extra depth of the crushed pit under the nose.
    pub pit: DVec2,
    /// Sideways drift of the pit per metre of its depth.
    pub drift: DVec2,
    /// Direction the crater is drawn out in, length is the stretch minus one.
    pub stretch: DVec2,
    /// Large scoops round the middle one. As many thin flakes come off the rim.
    pub scoops: u8,
    /// Height of aggregate and grain standing out of the broken face.
    pub bumps: f64,
    /// Drop at the very edge: the skin of the face comes off square.
    pub lip: f64,
    /// A thinner top coat that came away round the crater: radius and thickness.
    pub skim: Option<DVec2>,
    /// What shows where the top coat was.
    pub under: Layer,
}

/// One flake: a shallow scar, round where the crack ran free and straight where it met another.
struct Scoop {
    c: DVec2,
    r: f64,
    deep: f64,
    lean: DVec2,
    /// Straight sides: which way each looks and how far out it lies, in radii.
    sides: [(DVec2, f64); 4],
}

impl Scoop {
    fn at(rng: &mut Rng, c: DVec2, r: f64, deep: f64) -> Scoop {
        let lean = rng.unit2() * rng.range(0.0, 0.7);
        let turn = rng.f();
        let sides = std::array::from_fn(|i| {
            let t = m::TAU * (i as f64 + turn + rng.range(-0.35, 0.35)) / 4.0;
            (DVec2::new(m::cos(t), m::sin(t)), rng.range(0.55, 1.05))
        });
        Scoop { c, r, deep, lean, sides }
    }
    fn z(&self, p: DVec2) -> f64 {
        let q = (p - self.c) / self.r;
        let s = self.sides.iter().map(|(n, k)| (n.dot(q) / k).max(0.0)).fold(0.0, f64::max);
        let s = (s * s).max(q.length_squared());
        if s >= 1.0 { 0.0 } else { -self.deep * (1.0 - s) * (1.0 + self.lean.dot(q)) }
    }
    /// How far along `e` from the origin the scoop reaches, in units of `e`. Zero when the ray misses it.
    fn rim(&self, e: DVec2) -> f64 {
        let (a, b) = (e.length_squared(), e.dot(self.c));
        let disc = b * b - a * (self.c.length_squared() - self.r * self.r);
        if disc <= 0.0 {
            return 0.0;
        }
        let (mut near, mut far) = ((b - m::sqrt(disc)) / a, (b + m::sqrt(disc)) / a);
        for (n, k) in &self.sides {
            let (speed, room) = (n.dot(e), k * self.r + n.dot(self.c));
            if speed > 1e-9 {
                far = far.min(room / speed);
            } else if speed < -1e-9 {
                near = near.max(room / speed);
            }
        }
        if far > near.max(0.0) { far } else { 0.0 }
    }
}

struct Bed {
    scoops: Vec<Scoop>,
    along: DVec2,
    stretch: f64,
}

impl Bed {
    fn new(s: &Spall, rng: &mut Rng) -> Bed {
        let (r, d) = (s.radius, s.depth);
        let mut scoops = vec![Scoop::at(rng, DVec2::ZERO, r * 0.62, d)];
        let mut round = |k: usize, off: (f64, f64), size: (f64, f64), deep: (f64, f64)| {
            let turn = rng.f();
            for i in 0..k {
                let t = m::TAU * (i as f64 + turn + rng.range(-0.38, 0.38)) / k as f64;
                let c = DVec2::new(m::cos(t), m::sin(t)) * r * rng.range(off.0, off.1);
                let (size, deep) = (r * rng.range(size.0, size.1), d * rng.range(deep.0, deep.1));
                scoops.push(Scoop::at(rng, c, size, deep));
            }
        };
        let k = s.scoops as usize;
        round(k, (0.20, 0.55), (0.40, 0.72), (0.35, 0.85));
        round(k, (0.55, 0.80), (0.20, 0.42), (0.08, 0.30));
        let (along, stretch) = (s.stretch.normalize_or(DVec2::X), s.stretch.length());
        if stretch < 0.4 {
            return Bed { scoops, along, stretch };
        }
        // A bullet that skids takes one flake after the other out of its way, each shallower than the last.
        let count = 4 + (3.0 * stretch) as usize;
        for i in 0..count {
            let t = (i as f64 + rng.range(0.2, 1.0)) / count as f64;
            let c = (along * 1.1 * stretch * t + along.perp() * rng.range(-0.45, 0.45) * (1.0 - 0.6 * t)) * r;
            let (size, deep) = (r * rng.range(0.42, 0.78) * (1.0 - 0.5 * t), d * rng.range(0.4, 0.95) * (1.0 - 0.75 * t));
            scoops.push(Scoop::at(rng, c, size, deep));
        }
        Bed { scoops, along, stretch: 0.0 }
    }
    fn relax(&self, p: DVec2) -> DVec2 {
        let x = self.along.dot(p);
        let k = if x > 0.0 { 1.2 } else { 0.35 };
        p + self.along * (x / (1.0 + k * self.stretch) - x)
    }
    fn rim(&self, e: DVec2) -> f64 {
        let e = self.relax(e);
        self.scoops.iter().map(|f| f.rim(e)).fold(0.0, f64::max)
    }
    fn height(&self, p: DVec2) -> f64 {
        let p = self.relax(p);
        self.scoops.iter().map(|f| f.z(p)).fold(0.0, f64::min)
    }
}

/// Metres between vertices of a crater. Anything finer is the renderer's to draw.
const STEP: f64 = 1.75e-3;

impl Spall {
    pub fn outer(&self) -> f64 {
        self.skim.map_or(self.radius, |s| s.x)
    }
    /// Vertices round it, so that an edge is never made of long straight cuts.
    pub(super) fn points(&self) -> usize {
        let round = m::TAU * self.outer() * (1.0 + 0.4 * self.stretch.length());
        ((round / STEP) as usize).clamp(18, if self.stretch.length() > 0.4 { 144 } else { 112 }) & !1
    }

    pub(super) fn build(&self, seed: u32, rng: &mut Rng, n: usize, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let bed = Bed::new(self, rng);
        let (edge, tip) = (RimNoise::new(rng, 0.7), RimNoise::new(rng, 0.9));
        let e: Vec<DVec2> = (0..n).map(|i| spoke(i, n)).collect();
        let turn = |i: usize| m::TAU * i as f64 / n as f64;
        let crumble = |p: DVec2, by: f64| by * (0.75 * noise2(seed ^ 21, p / 5.2e-3) + 0.5 * noise2(seed ^ 22, p / 2.1e-3));
        let ragged = 1.3e-3_f64.min(0.09 * self.radius);
        let rim: Vec<f64> = (0..n).map(|i| bed.rim(e[i]) * (1.0 + 0.045 * edge.at(turn(i)))).collect();
        // Between two flakes the edge does not run back in as deep as they would leave it.
        let span = (n / 9).max(1);
        let rim: Vec<f64> = (0..n)
            .map(|i| {
                let r = (0..=2 * span).map(|j| rim[(i + n + j - span) % n] * (1.0 - 0.34 * (j as f64 / span as f64 - 1.0).abs())).fold(0.0, f64::max);
                r + crumble(e[i] * r, ragged)
            })
            .collect();
        let mean = rim.iter().sum::<f64>() / n as f64;
        let k = n as u32;

        let mut cut: Vec<DVec2> = (0..n).map(|i| e[i] * rim[i]).collect();
        let mut floor = 0.0;
        if let Some(sk) = self.skim {
            let around = Spall { radius: sk.x, scoops: 7, skim: None, ..*self };
            let coat = Bed::new(&around, rng);
            let far: Vec<f64> = (0..n)
                .map(|i| {
                    let r = coat.rim(e[i]);
                    // Here and there the coat holds right up to the crater.
                    (r + crumble(e[i] * r, 1.1e-3)).max(rim[i] + 0.4e-3)
                })
                .collect();
            floor = sk.y;
            let ring = |f: f64, z: &dyn Fn(DVec2) -> f64| -> Vec<DVec3> {
                (0..n).map(|i| { let p = e[i] * m::mix(rim[i], far[i], f); p.extend(z(p)) }).collect()
            };
            let grit = |p: DVec2| -floor + 0.35 * self.bumps * noise2(seed, p / 3e-3);
            let top = out.ring(&ring(1.0, &|_| 0.0), Layer::Broken, 1.0);
            let foot: Vec<DVec3> = (0..n).map(|i| (e[i] * (far[i] - 0.45 * floor).max(rim[i] + 0.2e-3)).extend(-floor * rng.range(0.85, 1.05))).collect();
            let low = out.ring(&foot, Layer::Broken, 1.0);
            out.band(top, low, k);
            let mut prev = out.ring(&foot, self.under, 1.0);
            for f in [0.66, 0.33] {
                let id = out.ring(&ring(f, &grit), self.under, 1.0);
                out.band(prev, id, k);
                prev = id;
            }
            let id = out.ring(&ring(0.0, &|_| -floor), self.under, 1.0);
            out.band(prev, id, k);
            cut = (0..n).map(|i| e[i] * far[i]).collect();
        }

        let pit_r: Vec<f64> = (0..n).map(|i| (self.pit.x * (1.0 + 0.17 * tip.at(turn(i))).max(0.5)).min(0.8 * rim[i])).collect();
        let sunk = self.pit.y > 0.0 && hole.is_none();
        let height = |p: DVec2, f: f64, q: f64| -> f64 {
            let t = DVec2::new(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y);
            let bend = DVec2::new(noise2(seed ^ 4, t / 6.5e-3), noise2(seed ^ 5, t / 6.5e-3)) * 1.6e-3_f64.min(0.07 * self.radius);
            let grit = noise2(seed ^ 1, t / 4.5e-3) + 0.6 * noise2(seed ^ 2, p / 2.1e-3);
            let bowl = bed.height(p + bend).min(-0.35 * self.depth * (1.0 - f * f));
            let pit = if sunk { self.pit.y * (1.0 - m::smooth(0.45, 1.2, q)) } else { 0.0 };
            (bowl + self.bumps * grit * (6.0 * (1.0 - f)).min(1.0)).min(-self.lip) - pit - floor
        };
        // Rings from the rim down to the mouth of the pit, then down its wall.
        let mouth = |i: usize| if hole.is_some() { 0.0 } else { pit_r[i] * 1.25 };
        let span = mean - if hole.is_some() { hole.map_or(0.0, |h| h[0].truncate().length()) } else { 1.25 * self.pit.x };
        let steps = ((span / STEP) as usize).clamp(3, 12);
        let mut rings: Vec<Vec<DVec3>> = vec![(0..n).map(|i| (e[i] * rim[i]).extend(-floor)).collect()];
        for s in 0..steps {
            // The first ring sits just inside the edge and makes it a step.
            let f = if s == 0 { 1.0 - (0.35e-3 / mean).min(0.04) } else { 1.0 - s as f64 / steps as f64 };
            rings.push(
                (0..n)
                    .map(|i| {
                        let inner = hole.map_or(e[i] * mouth(i), |h| h[i].truncate());
                        let p = inner.lerp(e[i] * rim[i], f);
                        let z = height(p, p.length() / rim[i], p.length() / pit_r[i]);
                        // The wall must run into the mouth of the bore.
                        p.extend(hole.map_or(z, |h| m::mix(h[i].z.min(z), z, m::smooth(0.0, 0.3, f))))
                    })
                    .collect(),
            );
        }
        if hole.is_none() {
            let walls: &[f64] = if sunk { &[1.25, 1.02, 0.86, 0.70, 0.52, 0.28] } else { &[1.25, 0.6] };
            for &q in walls {
                rings.push(
                    (0..n)
                        .map(|i| {
                            let p = e[i] * pit_r[i] * q * (1.0 + 0.10 * (1.0 - (2.0 * q - 1.0).abs()) * noise2(seed ^ 6, e[i] * 3.0 + DVec2::splat(q * 5.0)));
                            let z = height(p, p.length() / rim[i], q);
                            (p + self.drift * self.pit.y * (1.0 - m::smooth(0.45, 1.2, q))).extend(z)
                        })
                        .collect(),
                );
            }
        }
        let mut prev = out.ring(&rings[0], Layer::Broken, 1.0);
        for r in &rings[1..] {
            let id = out.ring(r, Layer::Broken, 1.0);
            out.band(prev, id, k);
            prev = id;
        }
        match hole {
            Some(h) => {
                let id = out.ring(h, Layer::Broken, 1.0);
                out.band(prev, id, k);
            }
            None => {
                let p = self.drift * if sunk { self.pit.y } else { 0.0 };
                let c = out.vert(p.extend(height(DVec2::ZERO, 0.0, 0.0)), Layer::Broken, 1.0);
                out.cap(prev, k, c);
            }
        }
        cut
    }

    pub fn volume(&self) -> f64 {
        let bowl = 0.42 * m::PI * self.radius * self.radius * self.depth * (1.0 + 0.7 * self.stretch.length());
        let pit = 0.7 * m::PI * self.pit.x * self.pit.x * self.pit.y;
        bowl + pit + self.skim.map_or(0.0, |s| 0.8 * m::PI * (s.x * s.x - self.radius * self.radius).max(0.0) * s.y)
    }
}
