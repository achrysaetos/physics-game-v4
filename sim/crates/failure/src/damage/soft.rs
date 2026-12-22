//! Things that stretch, part or close up again: polymer, rubber, cloth, aramid, skin, mineral wool.
use super::{ang, paper::{dimple, wipe}, Face, GrainKind, Job, N};
use crate::geom::{Layer, Mesh};
use crate::m;
use crate::material::Material;
use crate::rng::{RimNoise, Rng};
use glam::{DVec2, DVec3};

/// A hole with a raised or tucked rim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lip {
    pub radius: f64,
    /// Height of the rim. Negative tucks in.
    pub lip: f64,
    /// Radius of the stretched, whitened or bruised ring.
    pub stress: f64,
    /// Length of short star-shaped splits, as a share of the radius.
    pub slit: f64,
}

/// A hole in a weave, with loose ends of yarn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threads {
    pub radius: f64,
    pub count: u8,
    pub length: f64,
    /// Dent where the bullet was caught.
    pub dent: f64,
    /// Threads lie along the weave (true) or anyhow (false).
    pub woven: bool,
    /// What the bottom of a hole shows that does not go through.
    pub under: Layer,
}

fn close(ring: u32, floor: f64, layer: Layer, out: &mut Mesh) {
    let c = out.vert(DVec3::new(0.0, 0.0, floor), layer, 1.0);
    out.cap(ring, N as u32, c);
}

impl Lip {
    pub(super) fn build(&self, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        if self.radius <= 0.0 {
            return Vec::new();
        }
        let nz = RimNoise::new(rng, 0.6);
        let points = rng.int(3, 5);
        let turn = rng.int(0, N - 1);
        let split = |i: usize| (i + turn).is_multiple_of(N / points);
        // The rim rises from flat to its height and rolls into the hole.
        let rise = |k: f64| self.lip * m::smooth(1.75, 1.12, k) * (1.0 - 0.7 * m::smooth(1.12, 1.0, k));
        let ring = |k: f64| -> Vec<DVec3> {
            (0..N)
                .map(|i| {
                    // A split opens the rim there and lets it down flat.
                    let s = if split(i) && self.slit > 0.0 { self.slit * m::smooth(1.0 + 0.8 * self.slit, 1.0, k) } else { 0.0 };
                    let r = self.radius * (k + 0.05 * nz.at(m::TAU * i as f64 / N as f64) + s);
                    (ang(i) * r).extend(rise(k) * (1.0 - 0.8 * s.min(1.0)))
                })
                .collect()
        };
        let cut = ring(2.4);
        let mut prev = out.ring(&cut, Layer::Face, 1.0);
        for k in [1.75, 1.45, 1.28, 1.16, 1.07, 1.0] {
            let id = out.ring(&ring(k), Layer::Face, 1.0);
            out.band(prev, id, N as u32);
            prev = id;
        }
        let edge = ring(1.0);
        let top = out.ring(&edge, Layer::Broken, 1.0);
        match hole {
            Some(h) => {
                let id = out.ring(h, Layer::Broken, 1.0);
                out.band(top, id, N as u32);
            }
            None => {
                let id = out.ring(&edge.iter().map(|p| (p.truncate() * 0.9).extend(-4.0 * self.radius)).collect::<Vec<_>>(), Layer::Broken, 1.0);
                out.band(top, id, N as u32);
                close(id, -self.radius * 6.0, Layer::Broken, out);
            }
        }
        if self.stress > 0.0 {
            // Laid on the same rings as the rim, so it follows the surface exactly.
            let blot = RimNoise::new(rng, 0.8);
            let mut prev = None;
            for k in [2.4, 1.75, 1.45, 1.28, 1.16, 1.07, 1.0] {
                let first = out.pos.len() as u32;
                for (i, p) in ring(k).iter().enumerate() {
                    let edge = self.stress * (1.0 + 0.12 * blot.at(m::TAU * i as f64 / N as f64));
                    let a = 0.55 * m::smooth(edge, 0.9 * self.radius, p.truncate().length());
                    out.vert(*p + DVec3::Z * 6e-5, Layer::Stretched, a);
                }
                if let Some(q) = prev {
                    out.band(q, first, N as u32);
                }
                prev = Some(first);
            }
        }
        cut.iter().map(|p| p.truncate()).collect()
    }
}

impl Threads {
    pub(super) fn build(&self, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let nz = RimNoise::new(rng, 1.0);
        // Yarns break where they cross, so the hole has short straight sides along the weave.
        let r = |i: usize| {
            let e = ang(i);
            let square = 1.0 / m::pow(m::pow(e.x.abs(), 3.0) + m::pow(e.y.abs(), 3.0), 1.0 / 3.0);
            self.radius * (if self.woven { 0.9 * square } else { 1.0 }) * (1.0 + 0.14 * nz.at(m::TAU * i as f64 / N as f64))
        };
        let pucker = 0.35 * self.radius + self.dent;
        let ring = |k: f64, z: f64| -> Vec<DVec3> { (0..N).map(|i| (ang(i) * (r(i) + (k - 1.0) * self.radius)).extend(z)).collect() };
        let cut = ring(3.4, 0.0);
        let edge = ring(1.0, -pucker);
        dimple(&cut, &edge, pucker, out);
        let prev = out.ring(&edge, Layer::Face, 1.0);
        match hole {
            Some(h) => {
                let (a, b) = (out.ring(&edge, Layer::Thread, 1.0), out.ring(h, Layer::Thread, 1.0));
                out.band(a, b, N as u32);
            }
            None => {
                let id = out.ring(&ring(0.7, -pucker - 0.3 * self.radius), self.under, 1.0);
                out.band(prev, id, N as u32);
                close(id, -pucker - 0.45 * self.radius, self.under, out);
            }
        }
        if hole.is_some() || self.under == Layer::Behind {
            wipe(&ring(1.35, -0.73 * pucker), &edge, 0.55, 1.0, out);
        }
        for _ in 0..self.count {
            let i = rng.int(0, N - 1);
            let e = ang(i);
            let axis = if !self.woven {
                (e + rng.unit2() * 0.8).normalize_or(e)
            } else if e.x.abs() > e.y.abs() {
                DVec2::new(e.x.signum(), 0.0)
            } else {
                DVec2::new(0.0, e.y.signum())
            };
            let inward = if rng.chance(0.72) { -1.0 } else { 0.6 };
            let len = self.length * rng.range(0.35, 1.0);
            let w = rng.range(0.10e-3, 0.24e-3);
            let mut p = edge[i] + DVec3::Z * 1e-4;
            let mut d = (axis * inward + rng.unit2() * 0.25).extend(rng.range(-0.3, 0.7)).normalize();
            let bend = rng.unit3() * rng.range(0.1, 0.5);
            let (mut l, mut q) = (Vec::with_capacity(6), Vec::with_capacity(6));
            for s in 0..6 {
                let side = d.cross(DVec3::Z).normalize_or(DVec3::X) * w * (1.0 - 0.12 * s as f64);
                l.push(out.vert(p + side, Layer::Thread, 1.0));
                q.push(out.vert(p - side, Layer::Thread, 1.0));
                p += d * (len / 5.0);
                d = (d + bend).normalize();
            }
            out.ribbon(&q, &l);
        }
        cut.iter().map(|p| p.truncate()).collect()
    }
}

impl Job<'_, '_> {
    fn hole(&mut self, scale: f64) -> f64 {
        if let Some(b) = self.made.scar.bore.as_mut() {
            b.entry *= scale;
            b.exit *= scale;
        }
        0.5 * self.cx.before.calibre * scale
    }

    pub(super) fn polymer(&mut self) {
        let r = self.hole(0.94);
        let mat = self.cx.hit.material;
        let rim = Lip { radius: r, lip: r * self.rng.range(0.16, 0.26), stress: r * self.rng.range(1.35, 1.75), slit: 0.0 };
        self.front(Face::Lip(rim), r * 4.0);
        if self.through() {
            let k = self.rng.range(1.15, 1.5);
            let rim = Lip { radius: r * k, lip: r * self.rng.range(0.35, 0.8), stress: r * self.rng.range(2.0, 2.9), slit: self.rng.range(0.0, 0.7) };
            self.back(Face::Lip(rim), r * 4.0);
            if let Some(fan) = self.exit_fan(16.0, r, (0.0, 0.5)) {
                self.crumbs(fan, GrainKind::Crumb, mat, 14, (0.4e-3, 1.8e-3), 0.0);
                self.chips(fan, mat, 0.25e-6, 3, 0.4, 0.0);
            }
        }
    }

    pub(super) fn rubber(&mut self) {
        // It stretches round the bullet and shuts behind it.
        let r = self.hole(0.34);
        self.front(Face::Lip(Lip { radius: r, lip: -r * 0.6, stress: r * 2.6, slit: 1.1 }), r * 6.0);
        if self.through() {
            self.back(Face::Lip(Lip { radius: r, lip: r * 0.7, stress: 0.0, slit: 1.6 }), r * 6.0);
        }
    }

    pub(super) fn weave(&mut self) {
        let mat = self.cx.hit.material;
        let caught = !self.through() && mat == Material::Kevlar;
        let r = self.hole(if caught { 1.1 } else { 0.72 });
        let long = if caught { 7.0e-3 } else { 3.2e-3 };
        let threads = Threads {
            radius: r,
            count: self.rng.int(14, 26) as u8 + if caught { 14 } else { 0 },
            length: long * self.rng.range(0.7, 1.2),
            // The pocket must not poke out of the back.
            dent: if caught { (r * 0.7).min(0.85 * self.cx.thick - 0.8 * r).max(0.0) } else { 0.0 },
            woven: mat != Material::Leather,
            under: if caught { Layer::Broken } else { Layer::Behind },
        };
        self.front(Face::Threads(threads), r * 5.0);
        let fan = self.back_fan(5.0, r, (0.0, 1.0));
        self.crumbs(fan, GrainKind::Fibre, mat, 6, (0.4e-3, 1.8e-3), 0.0);
        if self.through() {
            self.back(Face::Threads(Threads { length: threads.length * 1.3, radius: r * 1.15, ..threads }), r * 5.0);
            if let Some(fan) = self.exit_fan(8.0, r, (0.0, 0.7)) {
                self.crumbs(fan, GrainKind::Fibre, mat, 10, (0.4e-3, 2.2e-3), 0.0);
            }
        }
    }

    pub(super) fn skin(&mut self) {
        let r = self.hole(0.78);
        let rim = Lip { radius: r, lip: -r * 0.25, stress: r * self.rng.range(1.5, 1.9), slit: 0.0 };
        self.front(Face::Lip(rim), r * 3.0);
        if self.through() {
            let k = self.rng.range(1.1, 1.6);
            let rim = Lip { radius: r * k, lip: r * 0.2, stress: 0.0, slit: self.rng.range(0.4, 1.4) };
            self.back(Face::Lip(rim), r * 4.0);
        }
    }

    pub(super) fn wool(&mut self) {
        let r = self.hole(0.55);
        let threads = Threads { radius: r, count: 40, length: 9.0e-3, dent: 0.0, woven: false, under: Layer::Broken };
        self.front(Face::Threads(threads), r * 6.0);
        if self.through() {
            self.back(Face::Threads(Threads { count: 60, length: 14.0e-3, ..threads }), r * 7.0);
            if let Some(fan) = self.exit_fan(12.0, r * 2.0, (0.0, 0.8)) {
                self.crumbs(fan, GrainKind::Fibre, Material::MineralWool, 40, (0.8e-3, 4.0e-3), 0.0);
            }
        }
    }
}
