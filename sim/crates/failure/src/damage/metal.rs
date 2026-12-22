//! Ductile metal: a dent, a clean punched hole, petals or a burr behind, bright smears of the bullet.
use super::paper::Flap;
use super::{ang, Face, GrainKind, Job, Piece, N};
use crate::bullet::Kind;
use crate::geom::{Convex, Layer, Mesh};
use crate::m;
use crate::material::Material;
use crate::rng::{RimNoise, Rng};
use glam::{DVec2, DVec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dish {
    /// Radius over which the plate is pulled in.
    pub radius: f64,
    pub depth: f64,
    /// Flat under the nose.
    pub contact: f64,
    /// Metal raised round the contact on thick plate.
    pub lip: f64,
    /// Radius out to which paint has flaked off.
    pub flake: f64,
    /// Radius of the splash of copper and lead, 0 for none.
    pub smear: f64,
    /// Along the skid, length is the stretch minus one.
    pub stretch: DVec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Petals {
    pub radius: f64,
    /// How far the sheet is pushed out round the hole.
    pub bulge: f64,
    /// 0 leaves a plain burr.
    pub count: u8,
    pub length: f64,
    pub thick: f64,
}

impl Dish {
    fn draw(&self, p: DVec2) -> DVec2 {
        let s = self.stretch.length();
        if s < 1e-6 {
            return p;
        }
        let a = self.stretch / s;
        let x = a.dot(p);
        p + a * (x * s * if x > 0.0 { 1.3 } else { 0.4 })
    }
    fn height(&self, r: f64) -> f64 {
        let w = self.radius;
        let x = (r - 0.55 * self.contact).max(0.0) / (0.42 * w);
        let edge = (1.0 - m::smooth(0.8 * w, w, r)).max(0.0);
        let l = (r - 1.25 * self.contact) / (0.28 * self.contact);
        (-self.depth / m::pow(1.0 + x * x, 1.6) + self.lip * m::exp(-l * l)) * edge
    }
    pub(super) fn build(&self, _seed: u32, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let flakes = RimNoise::new(rng, 1.0);
        let start = hole.map_or(0.0, |h| h.iter().map(|p| p.truncate().length()).fold(0.0, f64::max));
        let flake = |i: usize| (self.flake * (1.0 + 0.30 * flakes.at(m::TAU * i as f64 / N as f64))).min(self.radius * 0.97).max(start * 1.05);
        let point = |i: usize, r: f64| self.draw(ang(i) * r).extend(self.height(r));
        let circle = |k: f64| -> Vec<DVec3> { (0..N).map(|i| point(i, k)).collect() };
        let mut prev = out.ring(&circle(self.radius), Layer::Face, 1.0);
        for s in 1..=5 {
            let r: Vec<DVec3> = (0..N).map(|i| point(i, m::mix(self.radius, flake(i), s as f64 / 5.0))).collect();
            let id = out.ring(&r, Layer::Face, 1.0);
            out.band(prev, id, N as u32);
            prev = id;
            if s == 5 {
                prev = out.ring(&r, Layer::BareMetal, 1.0);
            }
        }
        for s in 1..=9 {
            let f = 1.0 - s as f64 / 9.0;
            let r: Vec<DVec3> = (0..N)
                .map(|i| match hole {
                    Some(h) if s == 9 => h[i],
                    Some(h) => {
                        let q = h[i].truncate().lerp(point(i, flake(i)).truncate(), f);
                        q.extend(self.height(q.length()).max(h[i].z))
                    }
                    None => point(i, flake(i) * f.max(0.02)),
                })
                .collect();
            let id = out.ring(&r, Layer::BareMetal, 1.0);
            out.band(prev, id, N as u32);
            prev = id;
        }
        if hole.is_none() {
            let c = out.vert(DVec3::new(0.0, 0.0, self.height(0.0)), Layer::BareMetal, 1.0);
            out.cap(prev, N as u32, c);
        }
        if self.smear > 0.0 {
            self.splash(rng, hole.is_some(), out);
        }
        (0..N).map(|i| self.draw(ang(i) * self.radius)).collect()
    }

    /// Lead thrown out in fine rays over a copper-coloured ring from the jacket.
    fn splash(&self, rng: &mut Rng, open: bool, out: &mut Mesh) {
        let mut rays = [0.0f64; N];
        for r in rays.iter_mut() {
            *r = 0.30 + 0.70 * m::pow(rng.f(), 2.2);
        }
        let from = self.contact * if open { 1.1 } else { 0.85 };
        let lead = |i: usize, f: f64| {
            let r = m::mix(from, self.smear * rays[i], f).max(from);
            self.draw(ang(i) * r).extend(self.height(r).max(self.height(r * 1.04)) + 6e-5)
        };
        let mut prev = None;
        for (f, a) in [(1.0, 0.0), (0.72, 0.35), (0.4, 0.62), (0.15, 0.8), (0.0, 0.85)] {
            let r: Vec<DVec3> = (0..N).map(|i| lead(i, f)).collect();
            let id = out.ring(&r, Layer::LeadSmear, a);
            if let Some(p) = prev {
                out.band(p, id, N as u32);
            }
            prev = Some(id);
        }
        let ragged = RimNoise::new(rng, 1.0);
        let copper = |k: f64, a: f64, out: &mut Mesh| {
            let r: Vec<DVec3> = (0..N)
                .map(|i| {
                    let r = self.contact * k * (1.0 + 0.06 * ragged.at(m::TAU * i as f64 / N as f64));
                    self.draw(ang(i) * r).extend(self.height(r).max(self.height(r * 1.03)) + 9e-5)
                })
                .collect();
            out.ring(&r, Layer::CopperSmear, a)
        };
        let (a, b, c) = (copper(1.18, 0.0, out), copper(1.0, 0.9, out), copper(if open { 0.98 } else { 0.62 }, 0.25, out));
        out.band(a, b, N as u32);
        out.band(b, c, N as u32);
        if !open {
            let r: Vec<DVec3> = (0..N).map(|i| self.draw(ang(i) * self.contact * 0.7).extend(self.height(self.contact * 0.7) + 7e-5)).collect();
            let ring = out.ring(&r, Layer::LeadSmear, 0.7);
            let c = out.vert(DVec3::new(0.0, 0.0, self.height(0.0) + 7e-5), Layer::LeadSmear, 0.45);
            out.cap(ring, N as u32, c);
        }
    }
}

impl Petals {
    pub(super) fn build(&self, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let nz = RimNoise::new(rng, 0.8);
        let wide = self.radius * 3.0;
        let base = |i: usize| hole.map_or(ang(i) * self.radius, |h| h[i].truncate());
        let burr = if self.count == 0 { self.length } else { 0.0 };
        let ring = |k: f64| -> Vec<DVec3> {
            (0..N)
                .map(|i| {
                    let p = (base(i) * 1.04).lerp(ang(i) * wide, k);
                    let jag = 1.0 + 0.4 * nz.at(m::TAU * i as f64 / N as f64);
                    p.extend(self.bulge * (1.0 - k) * (1.0 - k) + burr * jag * m::smooth(0.16, 0.0, k))
                })
                .collect()
        };
        let mut prev = out.ring(&ring(1.0), Layer::Face, 1.0);
        for k in [0.7, 0.45, 0.25, 0.12, 0.05, 0.0] {
            let r = ring(k);
            let id = out.ring(&r, if k < 0.2 { Layer::BareMetal } else { Layer::Face }, 1.0);
            out.band(prev, id, N as u32);
            prev = id;
        }
        if let Some(h) = hole {
            let top = out.ring(&ring(0.0), Layer::BareMetal, 1.0);
            let id = out.ring(h, Layer::BareMetal, 1.0);
            out.band(top, id, N as u32);
        }
        let k = self.count as usize;
        let turn = rng.int(0, N - 1);
        let mut stops: Vec<usize> = (0..k).map(|i| (turn + i * N / k + rng.int(0, 5)) % N).collect();
        stops.sort_unstable();
        for s in 0..k {
            let (i, j) = (stops[s], stops[(s + 1) % k]);
            let (a, b) = (base(i) * 1.02, base(j) * 1.02);
            let mid = (a + b) * 0.5;
            Flap {
                a,
                b,
                tip: mid - mid.normalize_or_zero() * self.length * rng.range(0.7, 1.15),
                blunt: rng.range(0.03, 0.22),
                curl: DVec2::new(rng.range(0.9, 1.3), rng.range(1.5, 2.6)),
                jag: 0.04 * self.radius,
                thick: self.thick * 0.7,
                outside: Layer::Face,
                inside: Layer::BareMetal,
                z: self.bulge,
            }
            .build(rng, out);
        }
        (0..N).map(|i| ang(i) * wide).collect()
    }
}

impl Job<'_, '_> {
    pub(super) fn metal(&mut self) {
        let mat = self.cx.hit.material;
        let cal = self.cx.before.calibre;
        let (r, t) = (0.5 * cal, self.cx.thick);
        let before = self.cx.before.energy();
        let through = self.through();
        // Share of the energy that would have carried it through.
        let need = self.cx.lost.max(1.0);
        let soft = if mat == Material::Lead { 3.0 } else { 1.0 };
        let share = if through { 1.0 } else { (before * self.cx.sin / plate_scale(self.cx, before)).min(1.0) };
        let depth = if through {
            (0.55 * cal).min(1.6 * t + 0.2 * cal) * self.rng.range(0.7, 1.0)
        } else {
            (0.85 * cal * m::pow(share, 1.2) * soft * self.rng.range(0.85, 1.15)).max(0.05e-3)
        };
        let thin = 1.0 - m::smooth(0.3, 1.2, t / cal);
        let radius = m::mix(1.7 * cal, 3.4 * cal, thin) * if depth < 0.4e-3 { 0.8 } else { 1.0 };
        let radius = self.made.scar.bore.map_or(radius, |b| radius.max(1.7 * b.entry.max_element()));
        let hard_nose = self.cx.before.kind == Kind::FiveFiveSix;
        let contact = if through { r * 1.05 } else { r * if hard_nose { 1.2 } else { 1.45 } };
        let s = if self.cx.skipped || self.cx.sin < 0.6 { self.stretch() - 1.0 } else { 0.0 };
        let dish = Dish {
            radius,
            depth: if self.cx.skipped { depth.min(0.25 * cal) } else { depth },
            contact,
            lip: (1.0 - thin) * depth.min(0.12 * cal) * 0.8,
            flake: (contact * self.rng.range(1.35, 1.9) + 0.3 * radius * share).min(radius * 0.9),
            smear: if through { contact * self.rng.range(1.5, 2.2) } else { cal * self.rng.range(1.9, 3.0) * (1.0 + 0.4 * (1.0 - thin)) },
            stretch: self.tangent.normalize_or_zero() * s,
        };
        self.front(Face::Dish(dish), radius * (1.0 + 1.3 * s));
        let metal_fan = self.back_fan(28.0, contact, (0.9, 1.45));
        let hot = if hard_nose { 1.0 } else { 0.35 };
        let count = if hard_nose { 26 } else { 6 };
        self.crumbs(metal_fan, GrainKind::Spark, mat, count, (0.10e-3, 0.35e-3), hot);
        self.dust(self.back_fan(9.0, contact, (0.3, 1.3)), Material::Lead, 0.02e-3, 8, 0.010, 0.35);
        if !through {
            if t < 0.9 * cal && depth > 0.3e-3 {
                let bump = Dish { depth: -depth * 0.95, lip: 0.0, contact: contact * 1.1, smear: 0.0, flake: radius * 0.18, radius: radius * 1.05, stretch: DVec2::ZERO };
                self.back(Face::Dish(bump), radius);
            }
            return;
        }
        if let Some(b) = self.made.scar.bore.as_mut() {
            b.rough = 0.03;
            b.layer = Layer::BareMetal;
        }
        let sheet = t < 0.45 * cal;
        let petals = Petals {
            radius: r,
            bulge: if sheet { depth * 0.8 } else { 0.25 * depth },
            count: if sheet { self.rng.int(3, 6) as u8 } else { 0 },
            length: if sheet { cal * self.rng.range(0.55, 0.9) } else { cal * self.rng.range(0.10, 0.2) },
            thick: t.min(1.5e-3),
        };
        self.back(Face::Petals(petals), r * 4.0);
        if !sheet {
            // Thick plate gives up a plug.
            let k = r * 0.92;
            let disc: Vec<DVec2> = (0..12).map(|i| DVec2::new(m::cos(m::TAU * i as f64 / 12.0), m::sin(m::TAU * i as f64 / 12.0)) * k).collect();
            let shape = Convex::prism(&disc, 0.42 * t);
            let (v, _) = shape.volume_and_centre();
            let mass = v * mat.props().density;
            if let Some(f) = self.cx.exit {
                let speed = self.cx.after.vel.length() * self.rng.range(0.5, 0.8);
                let e = 0.5 * mass * speed * speed;
                let speed = speed * m::sqrt((0.2 * need / e).min(1.0));
                self.made.pieces.push(Piece {
                    material: mat,
                    shape,
                    pos: f.o + f.n * 0.5 * t,
                    rot: f.rot(),
                    vel: crate::geom::cone(self.cx.dir, 0.12, self.rng) * speed,
                    ang: self.rng.unit3() * 400.0,
                    mass,
                });
            }
        }
        if let Some(fan) = self.exit_fan(30.0, r, (0.1, 0.6)) {
            self.crumbs(fan, GrainKind::Spark, mat, count, (0.10e-3, 0.4e-3), hot);
        }
    }
}

/// Energy that would have perforated, from the same law `hit` used.
fn plate_scale(cx: &crate::hit::Context, before: f64) -> f64 {
    match cx.hit.material.props().resist {
        crate::material::Resist::Plate { rel } => crate::hit::plate_energy(cx.before, cx.thick, rel),
        _ => before,
    }
}
