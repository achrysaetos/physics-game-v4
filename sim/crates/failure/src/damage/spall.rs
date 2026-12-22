//! Brittle solids: concrete, brick, plaster, glazed tile and the punched hole in glass.
use super::{ang, wander, Crack, Face, GrainKind, Job, Piece, N};
use crate::geom::{poly_area, Convex, Layer, Mesh};
use crate::material::Material;
use crate::rng::{noise2, RimNoise, Rng};
use crate::m;
use glam::{DVec2, DVec3};

/// A crater made of several flat chips that broke out side by side round a crushed pit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spall {
    pub radius: f64,
    pub depth: f64,
    /// Radius and extra depth of the crushed pit under the nose.
    pub pit: DVec2,
    /// Direction the crater is drawn out in, length is the stretch minus one.
    pub stretch: DVec2,
    pub facets: u8,
    /// Height of aggregate and grain standing out of the broken face.
    pub bumps: f64,
    /// A thinner top coat that came away round the crater: radius and thickness.
    pub skim: Option<DVec2>,
    /// What shows where the top coat was.
    pub under: Layer,
    /// Lead left in the middle, 0 to 1.
    pub smear: f64,
}

/// One chip bed: a tilted flat cut with straight edges, always containing the origin.
struct Facet {
    deep: f64,
    cuts: [(DVec2, f64); 6],
}

impl Facet {
    fn new(centre: DVec2, size: f64, deep: f64, least: f64, rng: &mut Rng) -> Facet {
        let turn = rng.f();
        let mut cuts = [(DVec2::ZERO, 0.0); 6];
        for (j, c) in cuts.iter_mut().enumerate() {
            let t = m::TAU * (j as f64 + turn + rng.range(-0.3, 0.3)) / 6.0;
            let n = DVec2::new(m::cos(t), m::sin(t));
            *c = (n, (size * rng.range(0.7, 1.15)).max(least - n.dot(centre)) + n.dot(centre));
        }
        Facet { deep, cuts }
    }
    /// 0 at the centre to 1 on the boundary.
    fn q(&self, p: DVec2) -> f64 {
        self.cuts.iter().map(|c| c.0.dot(p) / c.1).fold(0.0, f64::max)
    }
    fn reach(&self, e: DVec2) -> f64 {
        1.0 / self.q(e).max(1e-6)
    }
}

struct Bed {
    facets: Vec<Facet>,
    along: DVec2,
    stretch: f64,
}

impl Bed {
    fn new(s: &Spall, rng: &mut Rng) -> Bed {
        let k = s.facets as usize;
        let turn = rng.f();
        let mut facets = vec![Facet::new(DVec2::ZERO, s.radius * 0.6, s.depth, s.radius * 0.35, rng)];
        for i in 0..k {
            let t = m::TAU * (i as f64 + turn + rng.range(-0.35, 0.35)) / k as f64;
            let c = DVec2::new(m::cos(t), m::sin(t)) * s.radius * rng.range(0.22, 0.48);
            facets.push(Facet::new(c, s.radius * rng.range(0.42, 0.72), s.depth * rng.range(0.4, 0.8), s.radius * 0.2, rng));
        }
        let stretch = s.stretch.length();
        Bed { facets, along: s.stretch.normalize_or(DVec2::X), stretch }
    }
    fn relax(&self, p: DVec2) -> DVec2 {
        let x = self.along.dot(p);
        let k = if x > 0.0 { 1.2 } else { 0.35 };
        p + self.along * (x / (1.0 + k * self.stretch) - x)
    }
    fn rim(&self, e: DVec2) -> f64 {
        let e = self.relax(e);
        self.facets.iter().map(|f| f.reach(e)).fold(0.0, f64::max)
    }
    fn height(&self, p: DVec2) -> f64 {
        let p = self.relax(p);
        self.facets.iter().map(|f| -f.deep * m::pow((1.0 - f.q(p)).max(0.0), 0.7)).fold(0.0, f64::min)
    }
}

const STEPS: [f64; 14] = [1.0, 0.97, 0.92, 0.85, 0.77, 0.69, 0.61, 0.53, 0.45, 0.37, 0.29, 0.21, 0.14, 0.07];

impl Spall {
    pub(super) fn build(&self, seed: u32, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let bed = Bed::new(self, rng);
        let edge = RimNoise::new(rng, 0.7);
        let rim: Vec<DVec2> = (0..N)
            .map(|i| ang(i) * bed.rim(ang(i)) * (1.0 + 0.05 * edge.at(m::TAU * i as f64 / N as f64)))
            .collect();
        let mut cut = rim.clone();
        let mut floor = 0.0;
        if let Some(sk) = self.skim {
            let around = Spall { radius: sk.x, facets: 4, skim: None, ..*self };
            let b2 = Bed::new(&around, rng);
            cut = (0..N).map(|i| ang(i) * b2.rim(ang(i)).max(rim[i].length() * 1.06)).collect();
            floor = sk.y;
            let lip: Vec<DVec3> = cut.iter().map(|p| p.extend(0.0)).collect();
            let foot: Vec<DVec3> = cut.iter().map(|p| (*p * 0.985).extend(-floor * rng.range(0.85, 1.1))).collect();
            let (a, b) = (out.ring(&lip, Layer::Broken, 1.0), out.ring(&foot, Layer::Broken, 1.0));
            out.band(a, b, N as u32);
            let mid: Vec<DVec3> = (0..N)
                .map(|i| {
                    let p = cut[i].lerp(rim[i], 0.5);
                    p.extend(-floor + 0.25 * self.bumps * noise2(seed, p / 3e-3))
                })
                .collect();
            let near: Vec<DVec3> = rim.iter().map(|p| p.extend(-floor)).collect();
            let (a, b, c) = (out.ring(&foot, self.under, 1.0), out.ring(&mid, self.under, 1.0), out.ring(&near, self.under, 1.0));
            out.band(a, b, N as u32);
            out.band(b, c, N as u32);
        }
        let height = |p: DVec2, f: f64| -> f64 {
            let r = p.length();
            let grit = noise2(seed ^ 1, p / 4.5e-3) + 0.6 * noise2(seed ^ 2, p / 1.9e-3) + 0.35 * noise2(seed ^ 3, p / 0.8e-3);
            let pit = self.pit.y * (1.0 - (r / self.pit.x) * (r / self.pit.x)).max(0.0);
            (bed.height(p) - pit + self.bumps * grit * (1.0 - f * f)).min(0.0) - floor
        };
        let put = |f: f64| -> Vec<DVec3> {
            (0..N)
                .map(|i| {
                    if f >= 1.0 {
                        return rim[i].extend(-floor);
                    }
                    let inner = hole.map_or(DVec2::ZERO, |h| h[i].truncate());
                    let p = inner.lerp(rim[i], f);
                    let z = height(p, f);
                    // The wall must run into the mouth of the bore.
                    let z = hole.map_or(z, |h| m::mix(h[i].z.min(z), z, m::smooth(0.0, 0.3, f)));
                    p.extend(z)
                })
                .collect()
        };
        let mean = rim.iter().map(|p| p.length()).sum::<f64>() / N as f64;
        let crushed = (self.pit.x * 1.5 / mean).min(0.6);
        let mut prev = out.ring(&put(1.0), Layer::Broken, 1.0);
        let mut layer = Layer::Broken;
        for &f in &STEPS[1..] {
            let r = put(f);
            let id = out.ring(&r, layer, 1.0);
            out.band(prev, id, N as u32);
            prev = id;
            if layer == Layer::Broken && f < crushed {
                layer = Layer::Crushed;
                prev = out.ring(&r, layer, 1.0);
            }
        }
        match hole {
            Some(h) => {
                let id = out.ring(h, layer, 1.0);
                out.band(prev, id, N as u32);
            }
            None => {
                let c = out.vert(DVec3::new(0.0, 0.0, height(DVec2::ZERO, 0.0)), layer, 1.0);
                out.cap(prev, N as u32, c);
            }
        }
        if self.smear > 0.0 && hole.is_none() {
            let blot = RimNoise::new(rng, 0.8);
            let ring = |k: f64, a: f64, out: &mut Mesh| {
                let r: Vec<DVec3> = (0..N)
                    .map(|i| {
                        let p = ang(i) * self.pit.x * k * (1.0 + 0.55 * blot.at(m::TAU * i as f64 / N as f64)).clamp(0.25, 1.6);
                        p.extend(height(p, 0.3) + 1.2e-4)
                    })
                    .collect();
                out.ring(&r, Layer::LeadSmear, a)
            };
            let (a, b) = (ring(1.7, 0.0, out), ring(0.9, self.smear, out));
            out.band(a, b, N as u32);
            let c = out.vert(DVec3::new(0.0, 0.0, height(DVec2::ZERO, 0.0) + 1.5e-4), Layer::LeadSmear, self.smear);
            out.cap(b, N as u32, c);
        }
        cut
    }

    pub fn volume(&self) -> f64 {
        let cone = 0.42 * m::PI * self.radius * self.radius * self.depth * (1.0 + 0.7 * self.stretch.length());
        let pit = 0.5 * m::PI * self.pit.x * self.pit.x * self.pit.y;
        cone + pit + self.skim.map_or(0.0, |s| 0.8 * m::PI * (s.x * s.x - self.radius * self.radius).max(0.0) * s.y)
    }
}

/// Glazed tile: a chip in the glaze, cracks to the edges, and whole wedges off the wall.
#[derive(Clone, Debug, PartialEq)]
pub struct TileBreak {
    pub spall: Spall,
    /// Corners of the tile in face coordinates, counter-clockwise.
    pub corners: [DVec2; 4],
    /// Crack directions, sorted angles.
    pub cracks: Vec<f64>,
    /// Bit i set: the wedge between crack i and crack i + 1 has fallen off.
    pub gone: u32,
    pub thick: f64,
}

fn dir(a: f64) -> DVec2 {
    DVec2::new(m::cos(a), m::sin(a))
}

impl TileBreak {
    fn edge(&self, e: DVec2) -> f64 {
        let mut best = f64::INFINITY;
        for i in 0..4 {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % 4]);
            let n = -(b - a).perp();
            let (nd, ne) = (n.dot(a), n.dot(e));
            if ne > 1e-12 {
                best = best.min(nd / ne);
            }
        }
        best.max(1e-4)
    }
    /// Outline of wedge `i` from the chip to the edge of the tile, counter-clockwise.
    pub fn wedge(&self, i: usize) -> Vec<DVec2> {
        let a = self.cracks[i];
        let b = self.cracks[(i + 1) % self.cracks.len()];
        let span = (b - a).rem_euclid(m::TAU);
        let inner = self.spall.radius * 0.75;
        let mut out = vec![dir(b) * inner.min(self.edge(dir(b))), dir(a) * inner.min(self.edge(dir(a))), dir(a) * self.edge(dir(a))];
        let mut mid: Vec<(f64, DVec2)> = self
            .corners
            .iter()
            .map(|c| ((m::atan2(c.y, c.x) - a).rem_euclid(m::TAU), *c))
            .filter(|c| c.0 > 1e-6 && c.0 < span - 1e-6)
            .collect();
        mid.sort_by(|x, y| x.0.total_cmp(&y.0));
        out.extend(mid.iter().map(|c| c.1));
        out.push(dir(b) * self.edge(dir(b)));
        out
    }

    pub(super) fn build(&self, seed: u32, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let chip = self.spall.build(seed, rng, hole, out);
        if self.gone == 0 {
            return chip;
        }
        let k = self.cracks.len();
        let bed = -self.thick + 0.5e-3;
        let mut cut: Vec<DVec2> = Vec::new();
        for i in 0..k {
            let (a, b) = (self.cracks[i], self.cracks[(i + 1) % k]);
            let span = (b - a).rem_euclid(m::TAU);
            if self.gone & (1 << i) == 0 {
                cut.extend(chip.iter().filter(|p| {
                    let t = (m::atan2(p.y, p.x) - a).rem_euclid(m::TAU);
                    t < span && p.length() < self.edge(p.normalize())
                }));
                continue;
            }
            let w = self.wedge(i);
            cut.extend(&w[2..]);
            // Mortar bed with the comb marks of the trowel.
            let c = DVec2::ZERO;
            let teeth = 44;
            for t in 0..teeth {
                let at = |j: usize| {
                    let e = dir(a + span * j as f64 / teeth as f64);
                    e * self.edge(e)
                };
                let (p, q) = (at(t), at(t + 1));
                let mut last: Option<(u32, u32)> = None;
                for s in 0..=32 {
                    let f = s as f64 / 32.0;
                    let z = |p: DVec2| bed + 0.45e-3 * m::smooth(-0.6, 0.8, m::sin(p.y * m::TAU / 12e-3)) + 0.2e-3 * noise2(seed ^ 9, p / 9e-3);
                    let (u, v) = (c.lerp(p, f), c.lerp(q, f));
                    let ids = (out.vert(u.extend(z(u)), Layer::Behind, 1.0), out.vert(v.extend(z(v)), Layer::Behind, 1.0));
                    if let Some(l) = last {
                        out.tri.push([l.0, ids.0, ids.1]);
                        out.tri.push([l.0, ids.1, l.1]);
                    }
                    last = Some(ids);
                }
            }
            for j in 1..w.len() {
                // No wall is left standing between two wedges that both fell.
                let beside = if j == 1 { Some((i + k - 1) % k) } else if j + 1 == w.len() { Some((i + 1) % k) } else { None };
                if beside.is_some_and(|b| self.gone & (1 << b) != 0) {
                    continue;
                }
                let (p, q) = (w[j], w[(j + 1) % w.len()]);
                let v = [p.extend(0.0), q.extend(0.0), q.extend(bed), p.extend(bed)].map(|x| out.vert(x, Layer::Broken, 1.0));
                out.tri.push([v[0], v[2], v[1]]);
                out.tri.push([v[0], v[3], v[2]]);
            }
        }
        cut.sort_by(|p, q| m::atan2(p.y, p.x).total_cmp(&m::atan2(q.y, q.x)));
        cut
    }
}

/// Punched hole in glass: small on the struck side, a polished flared shell on the far side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub radius: f64,
    pub depth: f64,
    pub ripple: f64,
}

impl Cone {
    pub(super) fn build(&self, seed: u32, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let nz = RimNoise::new(rng, 0.9);
        let chips = RimNoise::new(rng, 1.1);
        let cut: Vec<DVec2> = (0..N)
            .map(|i| {
                let t = m::TAU * i as f64 / N as f64;
                ang(i) * self.radius * (1.0 + 0.10 * nz.at(t) + 0.06 * chips.at(t).abs())
            })
            .collect();
        let mut prev = out.ring(&cut.iter().map(|p| p.extend(0.0)).collect::<Vec<_>>(), Layer::GlassEdge, 1.0);
        for s in 1..=8 {
            let f = 1.0 - s as f64 / 8.0;
            let r: Vec<DVec3> = (0..N)
                .map(|i| {
                    let (inner, zi) = hole.map_or((cut[i] * 0.02, -self.depth), |h| (h[i].truncate(), h[i].z));
                    let p = inner.lerp(cut[i], f);
                    let shell = m::pow(1.0 - f, 1.7);
                    let wave = self.ripple * m::sin(f * 21.0 + 1.5 * nz.at(m::TAU * i as f64 / N as f64)) * f * (1.0 - f) * 4.0;
                    p.extend(zi * shell + wave + 0.15 * self.ripple * noise2(seed, p / 1e-3) * (1.0 - shell))
                })
                .collect();
            let id = out.ring(&r, Layer::GlassEdge, 1.0);
            out.band(prev, id, N as u32);
            prev = id;
        }
        cut
    }
}

impl Job<'_, '_> {
    pub(super) fn masonry(&mut self) {
        let mat = self.cx.hit.material;
        // Crater radius per cube root of joule, crater depth to radius, grit height.
        let (reach, deep, bumps, chips) = match mat {
            Material::Concrete => (2.55e-3, 0.36, 1.15e-3, 9),
            Material::Brick => (3.1e-3, 0.42, 0.8e-3, 9),
            _ => (3.3e-3, 0.30, 0.45e-3, 7),
        };
        let s = self.stretch();
        let e = self.cx.lost * if self.cx.skipped { 0.6 } else { 1.0 };
        let cal = self.cx.before.calibre;
        let radius = (reach * m::cbrt(e) * self.rng.spread(0.16)).max(cal * 0.7);
        let limit = self.cx.thick * if self.through() { 0.42 } else { 0.9 };
        let depth = (radius * deep * self.rng.spread(0.15) / if self.cx.skipped { 2.2 } else { 1.0 }).min(limit);
        let pit_deep = if self.through() { 0.0 } else { (self.cx.depth - depth).clamp(0.0, limit - depth) };
        let skim = (mat == Material::Plaster && self.rng.chance(0.8)).then(|| {
            DVec2::new(radius * self.rng.range(1.35, 2.3), self.rng.range(1.6e-3, 3.0e-3).min(self.cx.thick * 0.3))
        });
        let spall = Spall {
            radius,
            depth,
            pit: DVec2::new(cal * self.rng.range(0.62, 0.85), pit_deep),
            stretch: self.tangent.normalize_or_zero() * (s - 1.0),
            facets: self.rng.int(4, 7) as u8,
            bumps,
            skim,
            under: Layer::Behind,
            smear: if self.through() || self.cx.skipped { 0.0 } else { self.rng.range(0.15, 0.4) },
        };
        let outer = skim.map_or(radius, |s| s.x);
        if mat == Material::Plaster || (mat == Material::Brick && self.cx.lost > 700.0) {
            let count = self.rng.int(2, 5);
            for _ in 0..count {
                let a = self.rng.unit2();
                let len = outer * self.rng.range(1.0, 3.2);
                let path = wander(a * outer * 0.5, a, len, 0.22, self.rng);
                let width = self.rng.range(0.25e-3, 0.7e-3);
                self.made.scar.cracks.push(Crack { path, width, fade: 1.0 });
            }
        }
        let volume = spall.volume();
        self.front(Face::Spall(spall), outer * (1.6 * s));
        if let Some(b) = self.made.scar.bore.as_mut() {
            b.rough = 0.16;
        }

        let fan = self.back_fan(26.0, radius * 0.6, (0.45, 1.3));
        self.chips(fan, mat, volume, chips, 0.42);
        let density = mat.props().density;
        self.crumbs(fan, GrainKind::Crumb, mat, 26, (0.4e-3, 2.2e-3), 0.0);
        self.grit(fan, mat, 0.15 * volume * density, 110);
        // Crushed stone squirts out along the walls of the crater first, in a hollow cone; the rest is pushed out slowly after it.
        let fines = volume * density * match mat { Material::Concrete => 0.065, Material::Brick => 0.05, _ => 0.032 };
        self.dust(self.back_fan(95.0, radius * 0.4, (0.7, 1.2)), mat, fines * 0.55, 18, 0.012, 0.55);
        self.dust(self.back_fan(17.0, radius * 0.4, (0.0, 0.9)), mat, fines * 0.45, 14, 0.014, 0.55);

        // The shock comes back off the far face as tension and scabs it.
        let need = 3.0 * self.cx.depth.max(0.4 * radius);
        let back_radius = radius * self.rng.range(1.2, 1.7);
        if self.through() {
            let back = Spall {
                radius: back_radius,
                depth: (self.cx.thick * self.rng.range(0.42, 0.55)).min(back_radius * 0.45),
                pit: DVec2::new(cal, 0.0),
                stretch: DVec2::ZERO,
                smear: 0.0,
                skim: None,
                ..spall
            };
            let v = back.volume();
            self.back(Face::Spall(back), back_radius * 1.5);
            if let Some(fan) = self.exit_fan(38.0, back_radius * 0.6, (0.0, 0.6)) {
                self.chips(fan, mat, v, chips + 3, 0.40);
                self.crumbs(fan, GrainKind::Crumb, mat, 30, (0.4e-3, 2.6e-3), 0.0);
                self.grit(fan, mat, 0.15 * v * density, 110);
                self.dust(fan.at(24.0), mat, v * density * 0.05, 26, 0.018, 0.6);
            }
        } else if self.cx.thick < need && self.cx.thick < 0.06 {
            let shallow = Spall {
                radius: back_radius,
                depth: self.cx.thick * 0.12,
                pit: DVec2::new(cal, 0.0),
                stretch: DVec2::ZERO,
                smear: 0.0,
                skim: None,
                ..spall
            };
            self.back(Face::Spall(shallow), back_radius * 1.4);
        }
    }

    pub(super) fn tile(&mut self) {
        let cell = self.cell();
        let f = self.cx.frame;
        let h = cell.size * 0.5;
        let corner = |x: f64, y: f64| f.to_local(cell.centre + cell.u * x + cell.v * y).truncate();
        let mut corners = [corner(-h.x, -h.y), corner(h.x, -h.y), corner(h.x, h.y), corner(-h.x, h.y)];
        if poly_area(&corners) < 0.0 {
            corners.reverse();
        }
        let e = self.cx.lost * if self.cx.skipped { 0.5 } else { 1.0 };
        let cal = self.cx.before.calibre;
        let radius = (2.9e-3 * m::cbrt(e) * self.rng.spread(0.22)).max(cal * 0.9);
        let depth = self.cx.thick * if self.through() { 0.45 } else { self.rng.range(0.55, 0.95) };
        let spall = Spall {
            radius,
            depth,
            pit: DVec2::new(cal * 0.7, 0.0),
            stretch: self.tangent.normalize_or_zero() * (self.stretch() - 1.0),
            facets: self.rng.int(5, 8) as u8,
            bumps: 0.12e-3,
            skim: None,
            under: Layer::Behind,
            smear: if self.through() { 0.0 } else { 0.5 },
        };
        let force = m::smooth(40.0, 900.0, e);
        let count = (3.0 + 5.0 * force + self.rng.range(-0.5, 1.5)) as usize;
        let turn = self.rng.f() * m::TAU;
        let mut cracks: Vec<f64> = (0..count)
            .map(|i| (turn + m::TAU * (i as f64 + self.rng.range(-0.28, 0.28)) / count as f64).rem_euclid(m::TAU))
            .collect();
        cracks.sort_by(f64::total_cmp);
        let mut tile = TileBreak { spall, corners, cracks, gone: 0, thick: self.cx.thick };
        for i in 0..count {
            let w = tile.wedge(i);
            let area = poly_area(&w);
            let span = (tile.cracks[(i + 1) % count] - tile.cracks[i]).rem_euclid(m::TAU);
            // Small wedges hold on to little adhesive.
            let p = (0.12 + 0.62 * force) * (1.0 - m::smooth(0.12, 0.5, area / (cell.size.x * cell.size.y)) * 0.7);
            if span < 2.6 && area > 1e-4 && self.rng.chance(p) {
                tile.gone |= 1 << i;
                let c = w.iter().copied().sum::<DVec2>() / w.len() as f64;
                let mut shape = Convex::prism(&w.iter().map(|p| *p - c).collect::<Vec<_>>(), 0.5 * self.cx.thick);
                let (v, shift) = shape.recentre();
                let out = self.rng.range(0.4, 2.2);
                let density = Material::Tile.props().density;
                self.made.pieces.push(Piece {
                    material: Material::Tile,
                    shape,
                    pos: f.to_world((c + shift.truncate()).extend(0.5e-3 - 0.5 * self.cx.thick + shift.z)),
                    rot: f.rot(),
                    vel: f.dir_to_world((c.normalize_or_zero() * out * 0.35).extend(out)),
                    ang: self.rng.unit3() * self.rng.range(0.5, 5.0),
                    mass: v * density,
                });
            }
        }
        for (i, &a) in tile.cracks.iter().enumerate() {
            let far = tile.edge(dir(a));
            let from = radius * 0.7;
            if far <= from {
                continue;
            }
            let steps = 9;
            let bow = self.rng.range(-1.0, 1.0) * 1.5e-3;
            let path = (0..=steps)
                .map(|s| {
                    let t = s as f64 / steps as f64;
                    let side = bow * m::sin(t * m::PI) + 0.35e-3 * self.rng.gauss() * (s > 0 && s < steps) as u32 as f64;
                    dir(a) * m::mix(from, far, t) + dir(a).perp() * side
                })
                .collect();
            let prev = (i + count - 1) % count;
            let open = tile.gone & (1 << i | 1 << prev) != 0;
            if !open {
                let width = self.rng.range(0.25e-3, 0.55e-3);
                self.made.scar.cracks.push(Crack { path, width, fade: 0.25 });
            }
        }
        let volume = spall.volume();
        self.front(Face::Tile(tile), cell.size.length());
        if self.through() {
            let br = radius * self.rng.range(1.1, 1.5);
            self.back(Face::Spall(Spall { radius: br, stretch: DVec2::ZERO, smear: 0.0, ..spall }), br * 1.4);
        }
        let fan = self.back_fan(24.0, radius * 0.6, (0.1, 1.2));
        self.chips(fan, Material::Tile, volume, 9, 0.30);
        self.crumbs(fan, GrainKind::Crumb, Material::Tile, 34, (0.3e-3, 1.8e-3), 0.0);
        self.grit(fan, Material::Tile, 0.2 * volume * 2300.0, 60);
        self.dust(self.back_fan(70.0, radius * 0.4, (0.5, 1.2)), Material::Tile, volume * 2300.0 * 0.1, 18, 0.010, 0.4);
    }

    pub(super) fn glass(&mut self) {
        let mat = self.cx.hit.material;
        let r = 0.5 * self.cx.before.calibre;
        let hole = r * self.rng.range(1.05, 1.35);
        let lip = Cone { radius: hole * self.rng.range(1.25, 1.7), depth: self.cx.thick * 0.12, ripple: 0.05e-3 };
        self.front(Face::Cone(lip), hole * 3.0);
        let fan = self.back_fan(18.0, hole, (0.1, 1.1));
        self.crumbs(fan, GrainKind::Crumb, mat, 40, (0.2e-3, 1.4e-3), 0.0);
        self.dust(fan, mat, 0.08e-3, 10, 0.010, 0.35);
        if !self.through() {
            return;
        }
        if let Some(b) = self.made.scar.bore.as_mut() {
            b.entry = b.entry.max(DVec2::splat(hole));
            b.exit = b.exit.max(DVec2::splat(hole * 1.1));
            b.rough = 0.05;
            b.layer = Layer::GlassEdge;
        }
        let wide = hole + self.cx.thick * self.rng.range(0.9, 1.5);
        self.back(Face::Cone(Cone { radius: wide, depth: self.cx.thick * 0.80, ripple: 0.12e-3 }), wide);
        if let Some(fan) = self.exit_fan(45.0, wide * 0.7, (0.0, 0.55)) {
            let v = m::PI * self.cx.thick * 0.35 * (wide * wide - hole * hole);
            self.chips(fan, mat, v, 6, 0.35);
            self.crumbs(fan, GrainKind::Crumb, mat, 60, (0.2e-3, 1.8e-3), 0.0);
            self.dust(fan, mat, 0.25e-3, 16, 0.014, 0.45);
        }
    }
}
