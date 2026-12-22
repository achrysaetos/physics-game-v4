//! A cartridge loose in the action after the ejector has hit it, until it clears the gun.

use crate::cart::{radius, slip, Hook};
use crate::events::{Hit, H};
use crate::pistol::{Pistol, D};
use glam::{DMat3, DVec3};

#[derive(Clone, Copy, PartialEq)]
enum On {
    Frame,
    Slide,
    Barrel,
}

/// A solid block of the gun: lowest and highest corner.
type Block = (DVec3, DVec3, On);

const SPOKES: [(f64, f64); 8] = [
    (1.0, 0.0),
    (0.707_106_781, 0.707_106_781),
    (0.0, 1.0),
    (-0.707_106_781, 0.707_106_781),
    (-1.0, 0.0),
    (-0.707_106_781, -0.707_106_781),
    (0.0, -1.0),
    (0.707_106_781, -0.707_106_781),
];

impl Pistol {
    pub(crate) fn flying(&mut self) {
        for i in 0..self.loose.len() {
            if self.loose[i].is_some_and(|c| c.fly.is_some()) {
                self.fly(i);
            }
        }
    }

    fn fly(&mut self, i: usize) {
        let spec = self.spec.clone();
        let s = &*spec;
        let ck = &s.cartridge;
        let mut c = self.loose[i].unwrap();
        let mut f = c.fly.unwrap();
        let sz = self.q[D::Slide as usize];
        let sv = self.v[D::Slide as usize];
        let (bo, _) = self.barrel_pose();
        let bv = self.v[D::Barrel as usize];
        let rot = DMat3::from_quat(f.rot);
        let axis = rot.z_axis;
        let head = f.pos - axis * c.com;
        let inv_i = f.inv_inertia(c.it, c.ia);
        let len = c.len(ck);

        let mut force = DVec3::ZERO;
        let mut torque = DVec3::ZERO;
        let mut slide = 0.0;
        let mut barrel = 0.0;
        let (slide_inv, barrel_inv) = (self.inv(D::Slide), self.inv(D::Barrel));
        let hits = &mut self.hits;
        let ext = &mut self.ext;
        let mut press = |hit: Hit, on: On, p: DVec3, n: DVec3, pen: f64, mu: f64| {
            if pen <= 0.0 {
                return 0.0;
            }
            let r = p - f.pos;
            let (vo, wo) = match on {
                On::Frame => (0.0, 0.0),
                On::Slide => (sv, slide_inv),
                On::Barrel => (bv, barrel_inv),
            };
            let v = f.vel + f.ang.cross(r) - DVec3::Z * vo;
            let rn = r.cross(n);
            let meff = 1.0 / (1.0 / c.m + rn.dot(inv_i * rn) + n.z * n.z * wo);
            let fnorm = hits.press_shared(hit, pen, -v.dot(n), meff, p);
            let vt = v - n * v.dot(n);
            let speed = vt.length();
            let mut push = n * fnorm;
            if speed > 1.0e-6 {
                push -= vt * (slip(speed, mu * fnorm, 0.5 * meff) / speed);
            }
            force += push;
            torque += r.cross(push);
            ext.0 -= push;
            ext.1 -= p.cross(push);
            match on {
                On::Frame => {}
                On::Slide => slide -= push.z,
                On::Barrel => barrel -= push.z,
            }
            fnorm
        };

        // Ejector tip on the flat of the head.
        let tip = s.ejector.tip;
        let rel = tip - head;
        let along = rel.dot(axis);
        let off = (rel - axis * along).length();
        if off < ck.rim_r && along > 0.0 && along < 0.003 {
            press(Hit::CaseEjector, On::Frame, tip, axis, along, 0.12);
        }

        // Claw behind the rim, and its tip in the groove.
        let e = &s.extractor;
        let claw_x = e.x_free - self.q[D::Extractor as usize];
        let mut claw_load = 0.0;
        if c.hook == Hook::Under {
            let mut held = false;
            for y in [e.y - 0.7 * e.half_width, e.y + 0.7 * e.half_width] {
                let p = DVec3::new(claw_x, y, sz + e.hook_z);
                let rel = p - head;
                let z = rel.dot(axis);
                let out = rel - axis * z;
                let rho = out.length();
                if rho < ck.rim_r - 5.0e-5 && z > -2.0e-4 && z < ck.rim_t + 6.0e-4 {
                    held = true;
                    press(Hit::RimPickup, On::Slide, p, -axis, ck.rim_t - z, 0.15);
                }
                if rho < ck.groove_r && z >= ck.rim_t && z < ck.groove_z {
                    let n = press(Hit::RoundRattle, On::Slide, p, -out / rho, ck.groove_r - rho, 0.15);
                    claw_load += n * (-out.x / rho).abs();
                }
                held |= rho < ck.rim_r + 3.0e-4 && z < ck.rim_t + 6.0e-4 && z > -5.0e-4;
            }
            if !held {
                c.hook = Hook::Free;
            }
        }
        self.tau[D::Extractor as usize] += claw_load;

        // Breech block, sill, left wall, front of the port, chamber and hood, and what
        // lies under the port.
        let half = 0.5 * s.slide.width;
        let sill = -half + 0.0075;
        let v = DVec3::new;
        let hood_y = bo.y + s.breech.recess_r;
        let floor_y = match &self.mag {
            Some(m) if m.n > 0 => {
                let top = &m.rounds[m.n - 1];
                top.at(0.010, ck.body_r).y
            }
            Some(_) => (self.col.lip - self.col.n * ck.rim_r + self.col.down * self.q[D::Follower as usize]).y,
            None => -0.2,
        };
        let blocks: [Block; 7] = [
            (v(-half + 0.0006, s.slide.rail_y, s.slide.z_rear + sz), v(half, s.slide.y_top, sz), On::Slide),
            (v(-half, s.slide.y_bottom, sz), v(sill, s.port.y_low, sz + s.port.z_front), On::Slide),
            (v(0.0058, s.slide.y_bottom, sz), v(half, s.slide.y_top, sz + s.port.z_front), On::Slide),
            (v(-half, s.port.y_low, sz + s.port.z_front), v(half, s.slide.y_top, sz + s.port.z_front + 0.02), On::Slide),
            (v(-0.0085, -0.02, bo.x + s.chamber.face_z), v(0.0085, bo.y + 0.0092, bo.x + 0.034), On::Barrel),
            (v(-0.0040, hood_y, bo.x), v(0.0040, bo.y + 0.0092, bo.x + 0.034), On::Barrel),
            (v(-0.0045, floor_y - 0.01, -0.044), v(0.0045, floor_y, -0.012), On::Frame),
        ];
        let rings = if c.round.spent { [0.0003, 0.007, 0.013, len] } else { [0.0003, 0.010, ck.case_length, len - 0.002] };
        for t in rings {
            let r = radius(ck, c.round.spent, t.min(len - 1.0e-4)).max(0.0015);
            for (x, y) in SPOKES {
                let p = head + axis * t + (rot.x_axis * x + rot.y_axis * y) * r;
                if p.x.abs() > 0.0135 || p.y > 0.0125 || p.z < sz - 0.004 && p.y > s.slide.rail_y {
                    continue;
                }
                for (lo, hi, on) in &blocks {
                    let a = p - *lo;
                    let b = *hi - p;
                    if a.min_element() <= 0.0 || b.min_element() <= 0.0 {
                        continue;
                    }
                    let mut best = (f64::MAX, DVec3::ZERO);
                    for (d, n) in [(a.x, DVec3::NEG_X), (b.x, DVec3::X), (b.y, DVec3::Y), (a.z, DVec3::NEG_Z), (b.z, DVec3::Z)] {
                        if d < best.0 {
                            best = (d, n);
                        }
                    }
                    if best.0 < 0.0025 {
                        press(Hit::CasePort, *on, p, best.1, best.0, 0.25);
                    }
                }
            }
        }
        self.tau[D::Slide as usize] += slide;
        self.tau[D::Barrel as usize] += barrel;
        f.vel += force / c.m * H;
        f.ang += inv_i * torque * H;
        c.fly = Some(f);
        self.loose[i] = Some(c);
    }
}
