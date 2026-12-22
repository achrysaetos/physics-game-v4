//! A cartridge tumbling free inside the action until it clears the gun.

use crate::cart::{radius, slip, Cart, Flight, Hook};
use crate::events::{Hit, Hits, H};
use crate::spec::{Cartridge, Extractor};
use glam::{DMat3, DVec3};

/// A part that moves along the bore, or the frame with nothing in it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Mover {
    pub z: f64,
    pub v: f64,
    pub inv: f64,
    /// Force along z that the cartridge has put on it.
    pub load: f64,
}

/// A solid block of the gun: lowest corner, highest corner, index of its mover.
pub(crate) type Block = (DVec3, DVec3, usize);

const D: f64 = std::f64::consts::FRAC_1_SQRT_2;
pub(crate) const SPOKES: [(f64, f64); 8] = [(1.0, 0.0), (D, D), (0.0, 1.0), (-D, D), (-1.0, 0.0), (-D, -D), (0.0, -1.0), (D, -D)];

pub(crate) struct Tumble<'a, const M: usize> {
    pub c: Cart,
    f: Flight,
    pub rot: DMat3,
    pub axis: DVec3,
    pub head: DVec3,
    inv_i: DMat3,
    force: DVec3,
    torque: DVec3,
    pub on: [Mover; M],
    hits: &'a mut Hits,
    ext: &'a mut (DVec3, DVec3),
}

impl<'a, const M: usize> Tumble<'a, M> {
    pub fn new(c: Cart, on: [Mover; M], hits: &'a mut Hits, ext: &'a mut (DVec3, DVec3)) -> Self {
        let f = c.fly.unwrap();
        let rot = DMat3::from_quat(f.rot);
        let axis = rot.z_axis;
        Tumble { c, f, rot, axis, head: f.pos - axis * c.com, inv_i: f.inv_inertia(c.it, c.ia), force: DVec3::ZERO, torque: DVec3::ZERO, on, hits, ext }
    }

    pub fn press(&mut self, hit: Hit, on: usize, p: DVec3, n: DVec3, pen: f64, mu: f64) -> f64 {
        if pen <= 0.0 {
            return 0.0;
        }
        let f = &self.f;
        let r = p - f.pos;
        let m = &mut self.on[on];
        let v = f.vel + f.ang.cross(r) - DVec3::Z * m.v;
        let rn = r.cross(n);
        let meff = 1.0 / (1.0 / self.c.m + rn.dot(self.inv_i * rn) + n.z * n.z * m.inv);
        let fnorm = self.hits.press_shared(hit, pen, -v.dot(n), meff, p);
        let vt = v - n * v.dot(n);
        let speed = vt.length();
        let mut push = n * fnorm;
        if speed > 1.0e-6 {
            push -= vt * (slip(speed, mu * fnorm, 0.5 * meff) / speed);
        }
        self.force += push;
        self.torque += r.cross(push);
        self.ext.0 -= push;
        self.ext.1 -= p.cross(push);
        m.load -= push.z;
        fnorm
    }

    /// The tip of an ejector on the flat of the head. `reach` is how deep it may stand behind that plane.
    pub fn ejector(&mut self, ck: &Cartridge, tip: DVec3, on: usize, reach: f64) {
        let rel = tip - self.head;
        let along = rel.dot(self.axis);
        let off = (rel - self.axis * along).length();
        if off < ck.rim_r && along > 0.0 && along < reach {
            self.press(Hit::CaseEjector, on, tip, self.axis, along, 0.12);
        }
    }

    /// Claw behind the rim, and its tip in the groove. Returns the force that opens the claw.
    pub fn claw(&mut self, ck: &Cartridge, e: &Extractor, open: f64, on: usize) -> f64 {
        if self.c.hook != Hook::Under {
            return 0.0;
        }
        let claw_x = e.x_free - open;
        let mut held = false;
        let mut load = 0.0;
        for y in [e.y - 0.7 * e.half_width, e.y + 0.7 * e.half_width] {
            let p = DVec3::new(claw_x, y, self.on[on].z + e.hook_z);
            let rel = p - self.head;
            let z = rel.dot(self.axis);
            let out = rel - self.axis * z;
            let rho = out.length();
            if rho < ck.rim_r - 5.0e-5 && z > -2.0e-4 && z < ck.rim_t + 6.0e-4 {
                held = true;
                self.press(Hit::RimPickup, on, p, -self.axis, ck.rim_t - z, 0.15);
            }
            if rho < ck.groove_r && z >= ck.rim_t && z < ck.groove_z {
                let n = self.press(Hit::RoundRattle, on, p, -out / rho, ck.groove_r - rho, 0.15);
                load += n * (-out.x / rho).abs();
            }
            held |= rho < ck.rim_r + 3.0e-4 && z < ck.rim_t + 6.0e-4 && z > -5.0e-4;
        }
        if !held {
            self.c.hook = Hook::Free;
        }
        load
    }

    /// Rings of points along the case against solid blocks. `near` skips points that can touch none.
    pub fn blocks(&mut self, ck: &Cartridge, rings: [f64; 4], blocks: &[Block], near: impl Fn(DVec3) -> bool) {
        let len = self.c.len(ck);
        for t in rings {
            let r = radius(ck, self.c.round.spent, t.min(len - 1.0e-4)).max(0.0015);
            for (x, y) in SPOKES {
                let p = self.head + self.axis * t + (self.rot.x_axis * x + self.rot.y_axis * y) * r;
                if !near(p) {
                    continue;
                }
                for (lo, hi, on) in blocks {
                    let a = p - *lo;
                    let b = *hi - p;
                    if a.min_element() <= 0.0 || b.min_element() <= 0.0 {
                        continue;
                    }
                    let mut best = (f64::MAX, DVec3::ZERO);
                    for (d, n) in [(a.x, DVec3::NEG_X), (b.x, DVec3::X), (a.y, DVec3::NEG_Y), (b.y, DVec3::Y), (a.z, DVec3::NEG_Z), (b.z, DVec3::Z)] {
                        if d < best.0 {
                            best = (d, n);
                        }
                    }
                    if best.0 < 0.0025 {
                        self.press(Hit::CasePort, *on, p, best.1, best.0, 0.25);
                    }
                }
            }
        }
    }

    /// The cartridge with this step's contacts applied, and the parts with their loads.
    pub fn done(mut self) -> (Cart, [Mover; M]) {
        self.f.vel += self.force / self.c.m * H;
        self.f.ang += self.inv_i * self.torque * H;
        self.c.fly = Some(self.f);
        (self.c, self.on)
    }
}
