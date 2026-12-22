//! Brittle solids: concrete, brick, plaster and the punched hole in glass.
use super::{ang, wander, Crack, Face, GrainKind, Job, Spall, ADHESIVE, BASE_COAT, N};
use crate::geom::{Layer, Mesh};
use crate::material::Material;
use crate::rng::{noise2, RimNoise, Rng};
use crate::m;
use glam::{DVec2, DVec3};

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
    pub(super) fn strata(&mut self, skim: Option<f64>) {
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
            Material::Concrete => (3.1e-3, 0.46, 1.2e-3, 10),
            Material::Brick => (3.1e-3, 0.46, 0.8e-3, 9),
            _ => (3.3e-3, 0.34, 0.5e-3, 7),
        };
        let s = self.stretch();
        let e = self.cx.lost * if self.cx.skipped { 0.6 } else { 1.0 };
        let cal = self.cx.before.calibre;
        // A corner has nothing beside it to hold it, and lets go of more, most of it along the edge.
        let h = self.cx.hit;
        let along = h.edges.iter().flatten().find(|e| e.dist < 0.02).map_or(h.arris, |e| e.normal.cross(h.normal));
        let corner = along != DVec3::ZERO && !self.cx.skipped;
        let radius = (reach * m::cbrt(e) * self.rng.spread(0.16) * if corner { 1.4 } else if self.cx.skipped { 0.65 } else { 1.0 }).max(cal * 0.7);
        let coat = self.cx.coat;
        let bonded = coat < self.cx.thick;
        let limit = self.cx.thick * if self.through() { 0.42 } else { 0.9 };
        // Now and then a patch of the coat lets go of the wall altogether.
        let bare = bonded && !self.cx.skipped && radius > 1.15 * coat && self.rng.chance(0.45);
        let depth = if bare { coat * self.rng.range(0.95, 1.1) } else { radius * deep * self.rng.spread(0.15) / if self.cx.skipped { 2.2 } else { 1.0 } };
        let depth = depth.min(limit);
        let pit_deep = if self.through() { 0.0 } else { (self.cx.depth - depth).max(0.3 * cal * m::smooth(20.0, 200.0, e)).min(limit - depth).max(0.0) };
        let skim = (mat == Material::Plaster && coat > 8e-3).then(|| {
            DVec2::new(radius * self.rng.range(1.08, 1.6), self.rng.range(1.6e-3, 3.0e-3))
        });
        let slope = self.tangent / self.cx.sin.max(0.35);
        let spall = Spall {
            radius,
            depth,
            pit: DVec2::new(cal * self.rng.range(0.55, 0.78), pit_deep),
            drift: slope,
            stretch: if corner { self.cx.frame.dir_to_local(along).truncate().normalize_or_zero() * self.rng.range(0.2, 0.39) } else { self.tangent.normalize_or_zero() * (s - 1.0) },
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
        core.ragged = 0.7e-3_f64.min(0.06 * radius);
        for (slot, e) in self.made.scar.edges.iter_mut().zip(self.cx.hit.edges) {
            *slot = e.filter(|e| e.dist < outer * 1.5);
        }
        if mat == Material::Plaster || (mat == Material::Brick && self.cx.lost > 700.0) {
            let count = (self.rng.range(0.0, 3.0) * m::smooth(20.0, 200.0, e)) as usize;
            for _ in 0..count {
                let a = self.rng.unit2();
                let len = outer * self.rng.range(0.7, 1.6);
                let path = wander(a * outer * 0.5, a, len, 0.36, self.rng);
                let width = self.rng.range(0.3e-3, 0.7e-3);
                self.made.scar.cracks.push(Crack { path, width, fade: 1.0 });
            }
        }
        let volume = spall.volume();
        self.front(Face::Spall(spall), outer * (1.6 * s));
        if let Some(b) = self.made.scar.bore.as_mut() {
            b.rough = 0.16;
        }

        let fan = self.back_fan(26.0, radius * 0.6, (0.45, 1.3));
        // Every coat the bowl reaches gives its share, and only the first has the face on it.
        let mut from = 0.0;
        let mut of = mat;
        for bond in self.cx.hit.bonds.into_iter().chain([None]) {
            let to = bond.map_or(depth, |b| b.depth.min(depth));
            let share = (1.0 - from / depth).powi(2) - (1.0 - to / depth).powi(2);
            if share > 0.02 {
                self.chips(fan, of, volume * share, 1 + (chips as f64 * share) as usize, 0.42, if from == 0.0 { 0.6 } else { 0.0 });
            }
            let Some(b) = bond else { break };
            (from, of) = (to, b.material);
        }
        let density = mat.props().density;
        self.crumbs(fan, GrainKind::Crumb, mat, 26, (0.4e-3, 2.2e-3), 0.0);
        self.grit(fan, mat, 0.15 * volume * density, 110);
        // Crushed stone squirts out along the walls of the crater first, in a hollow cone; the rest is pushed out slowly after it.
        let fines = volume * density * match mat { Material::Concrete => 0.04, Material::Brick => 0.05, _ => 0.032 };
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
                self.chips(fan, mat, v, chips + 3, 0.40, 0.0);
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
                skim: None,
                ..spall
            };
            self.back(Face::Spall(shallow), back_radius * 1.4);
        }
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
            self.chips(fan, mat, v, 6, 0.35, 0.0);
            self.crumbs(fan, GrainKind::Crumb, mat, 60, (0.2e-3, 1.8e-3), 0.0);
            self.dust(fan, mat, 0.25e-3, 16, 0.014, 0.45);
        }
    }
}
