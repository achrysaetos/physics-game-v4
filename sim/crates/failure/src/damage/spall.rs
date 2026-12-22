//! Brittle solids: concrete, brick, plaster, glazed tile and the punched hole in glass.
use super::{ADHESIVE, ang, BASE_COAT, wander, Crack, Face, GrainKind, Job, Piece, Spall, N};
use crate::geom::{poly_area, Convex, Layer, Mesh};
use crate::material::Material;
use crate::rng::{noise2, RimNoise, Rng};
use crate::m;
use glam::{DVec2, DVec3};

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
        let chip = self.spall.build(seed, rng, N, hole, out);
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
    /// What shows inside, from the face down. Plaster is a fine coat over a coarse one.
    fn strata(&mut self, skim: Option<f64>) {
        let h = self.cx.hit;
        let below = |m: Material| if m == Material::Plaster { if h.material == Material::Tile { ADHESIVE } else { BASE_COAT } } else { m as u8 };
        let mut out: Vec<(u8, f64)> = Vec::with_capacity(4);
        if let Some(t) = skim {
            out.push((Material::Plaster as u8, t));
            out.push((BASE_COAT, f64::INFINITY));
        } else {
            out.push((h.material as u8, f64::INFINITY));
        }
        for b in h.bonds.iter().flatten() {
            if out.len() == 4 {
                break;
            }
            out.last_mut().unwrap().1 = b.depth;
            // Under the adhesive of a tile comes the wall's own plaster.
            let shows = if out.iter().any(|s| s.0 == ADHESIVE) && b.material == Material::Plaster { BASE_COAT } else { below(b.material) };
            out.push((shows, f64::INFINITY));
        }
        self.made.scar.core.strata = out;
    }

    pub(super) fn masonry(&mut self) {
        let mat = self.cx.hit.material;
        // Crater radius per cube root of joule, crater depth to radius, grit height.
        let (reach, deep, bumps, chips) = match mat {
            Material::Concrete => (2.75e-3, 0.40, 1.0e-3, 9),
            Material::Brick => (3.1e-3, 0.46, 0.8e-3, 9),
            _ => (3.3e-3, 0.34, 0.5e-3, 7),
        };
        let s = self.stretch();
        let e = self.cx.lost * if self.cx.skipped { 0.6 } else { 1.0 };
        let cal = self.cx.before.calibre;
        let radius = (reach * m::cbrt(e) * self.rng.spread(0.16)).max(cal * 0.7);
        let coat = self.cx.coat;
        let bonded = coat < self.cx.thick;
        let limit = self.cx.thick * if self.through() { 0.42 } else { 0.9 };
        // Now and then a patch of the coat lets go of the wall altogether.
        let bare = bonded && !self.cx.skipped && radius > 1.15 * coat && self.rng.chance(0.45);
        let depth = if bare { coat * self.rng.range(0.95, 1.1) } else { radius * deep * self.rng.spread(0.15) / if self.cx.skipped { 2.2 } else { 1.0 } };
        let depth = depth.min(limit);
        let pit_deep = if self.through() { 0.0 } else { (self.cx.depth - depth).clamp(0.0, limit - depth) };
        let skim = (mat == Material::Plaster && coat > 8e-3).then(|| {
            DVec2::new(radius * self.rng.range(1.12, 1.9), self.rng.range(1.6e-3, 3.0e-3))
        });
        let slope = self.tangent / self.cx.sin.max(0.35);
        let spall = Spall {
            radius,
            depth,
            pit: DVec2::new(cal * self.rng.range(0.55, 0.78), pit_deep),
            drift: slope,
            stretch: self.tangent.normalize_or_zero() * (s - 1.0),
            scoops: self.rng.int(5, 9) as u8,
            bumps: bumps * m::smooth(0.0, 0.02, radius).max(0.25),
            lip: f64::min(if skim.is_some() { 0.3e-3 } else { 0.5e-3 }, 0.3 * depth),
            skim,
            under: Layer::Broken,
        };
        let outer = spall.outer();
        self.strata(skim.map(|s| s.y));
        let force = m::smooth(8.0, 350.0, e);
        let lead = if self.through() { 0.25 } else if self.cx.skipped { 0.5 } else { self.rng.range(0.6, 1.0) };
        let core = &mut self.made.scar.core;
        core.lead = lead;
        core.radius = radius;
        core.pit = spall.pit.x;
        core.powder = force * match mat { Material::Concrete => 0.8, Material::Brick => 0.75, _ => 0.95 };
        core.ragged = 0.5e-3_f64.min(0.06 * radius);
        for (slot, e) in self.made.scar.edges.iter_mut().zip(self.cx.hit.edges) {
            *slot = e.filter(|e| e.dist < outer * 1.5);
        }
        if mat == Material::Plaster || (mat == Material::Brick && self.cx.lost > 700.0) {
            let count = (self.rng.range(1.0, 5.0) * m::smooth(20.0, 200.0, e)) as usize;
            for _ in 0..count {
                let a = self.rng.unit2();
                let len = outer * self.rng.range(1.0, 3.2);
                let path = wander(a * outer * 0.5, a, len, 0.22, self.rng);
                let width = self.rng.range(0.25e-3, 0.6e-3);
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
                skim: None,
                ..spall
            };
            let v = back.volume();
            self.back(Face::Spall(back), back_radius * 1.5);
            if let Some(fan) = self.exit_fan(38.0, back_radius * 0.6, (0.0, 0.6)) {
                self.chips(fan, mat, v, chips + 3, 0.40);
                self.crumbs(fan, GrainKind::Crumb, mat, 30, (0.4e-3, 2.6e-3), 0.0);
                self.dust(fan.at(24.0), mat, v * density * 0.05, 26, 0.018, 0.6);
            }
        } else if self.cx.thick < need && self.cx.thick < 0.06 {
            let shallow = Spall {
                radius: back_radius,
                depth: self.cx.thick * 0.12,
                pit: DVec2::new(cal, 0.0),
                stretch: DVec2::ZERO,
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
            drift: DVec2::ZERO,
            stretch: self.tangent.normalize_or_zero() * (self.stretch() - 1.0),
            scoops: self.rng.int(5, 8) as u8,
            bumps: 0.12e-3,
            lip: 0.2e-3,
            skim: None,
            under: Layer::Broken,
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
            self.back(Face::Spall(Spall { radius: br, stretch: DVec2::ZERO, ..spall }), br * 1.4);
        }
        let fan = self.back_fan(24.0, radius * 0.6, (0.1, 1.2));
        self.chips(fan, Material::Tile, volume, 9, 0.30);
        self.crumbs(fan, GrainKind::Crumb, Material::Tile, 34, (0.3e-3, 1.8e-3), 0.0);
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
