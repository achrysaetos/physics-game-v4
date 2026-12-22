//! A cartridge tumbling free inside the action until it clears the gun.

use crate::cart::{at_x, radius, slip, spot, Cart, Flight, Hook};
use crate::events::{Hit, Hits, H};
use crate::spec::{Cartridge, Extractor};
use glam::{DMat3, DVec2, DVec3};

/// A part that moves along the bore, or the frame with nothing in it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Mover {
    pub z: f64,
    pub v: f64,
    pub inv: f64,
    /// Force along z that the cartridge has put on it.
    pub load: f64,
}

/// The tube a round can fall back into. Distances from the gun's origin, along the tube and across it.
pub(crate) struct Well {
    pub down: DVec2,
    pub across: DVec2,
    /// Where its rear and side walls begin, and its front one, how far down it is filled, half its width, its rear and front wall.
    pub top: f64,
    pub brim: f64,
    pub floor: f64,
    pub half: f64,
    pub rear: f64,
    pub front: f64,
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
    crowd: f64,
    pub on: [Mover; M],
    hits: &'a mut Hits,
    ext: &'a mut (DVec3, DVec3),
}

impl<'a, const M: usize> Tumble<'a, M> {
    pub fn new(c: Cart, on: [Mover; M], hits: &'a mut Hits, ext: &'a mut (DVec3, DVec3)) -> Self {
        let f = c.fly.unwrap();
        let rot = DMat3::from_quat(f.rot);
        let axis = rot.z_axis;
        Tumble { c, f, rot, axis, head: f.pos - axis * c.com, inv_i: f.inv_inertia(c.it, c.ia), force: DVec3::ZERO, torque: DVec3::ZERO, crowd: 0.0, on, hits, ext }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn press(&mut self, spot: u32, hit: Hit, on: usize, p: DVec3, n: DVec3, pen: f64, mu: f64) -> f64 {
        if pen <= 0.0 {
            return 0.0;
        }
        let f = &self.f;
        let r = p - f.pos;
        let m = &mut self.on[on];
        let v = f.vel + f.ang.cross(r) - DVec3::Z * m.v;
        let rn = r.cross(n);
        // A case lying against a wall touches it in many places, which share what one could carry.
        self.crowd += 1.0;
        let meff = 1.0 / (1.0 / self.c.m + rn.dot(self.inv_i * rn) + n.z * n.z * m.inv) * (4.0 / f.crowd.max(4.0));
        let vt = v - n * v.dot(n);
        let speed = vt.length();
        let fnorm = self.hits.press_shared(self.c.key(spot), hit, pen, -v.dot(n), speed, meff, p);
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
            self.press(spot::EJECTOR, Hit::CaseEjector, on, tip, self.axis, along, 0.12);
        }
    }

    /// Claw behind the rim, and its tip in the groove. Returns the force that opens the claw.
    /// `undercut` is the slope of the claw's face, which draws the rim toward it.
    pub fn claw(&mut self, ck: &Cartridge, e: &Extractor, open: f64, on: usize, undercut: f64) -> f64 {
        if self.c.hook != Hook::Under {
            return 0.0;
        }
        let claw_x = e.x_free - open;
        // A rim that leans rolls out of it.
        let undercut = undercut * ((self.axis.z - 0.8) / 0.2).clamp(0.0, 1.0);
        let mut held = false;
        let mut load = 0.0;
        for (i, y) in [(0, e.y - 0.7 * e.half_width), (1, e.y + 0.7 * e.half_width)] {
            let p = DVec3::new(claw_x, y, self.on[on].z + e.hook_z);
            let rel = p - self.head;
            let z = rel.dot(self.axis);
            let out = rel - self.axis * z;
            let rho = out.length();
            if rho < ck.rim_r - 5.0e-5 && z > -2.0e-4 && z < ck.rim_t + 6.0e-4 {
                held = true;
                let long = undercut.hypot(1.0);
                let n = (out * (undercut / rho.max(1.0e-6)) - self.axis) / long;
                self.press(spot::EDGES + i, Hit::RimPickup, on, p, n, (ck.rim_t - undercut * (ck.rim_r - rho) - z) / long, 0.15);
            }
            if rho < ck.groove_r && z >= ck.rim_t && z < ck.groove_z {
                let n = self.press(spot::EDGES + 2 + i, Hit::RoundRattle, on, p, -out / rho, ck.groove_r - rho, 0.15);
                load += n * (-out.x / rho).abs();
            }
            held |= rho < ck.rim_r + 3.0e-4 && z < ck.rim_t + 6.0e-4 && z > -5.0e-4;
        }
        if !held {
            self.c.hook = Hook::Free;
        }
        load
    }

    /// The inside of the magazine tube, or of the well it goes in, and whatever fills it from `floor` down.
    pub fn well(&mut self, ck: &Cartridge, rings: [f64; 4], well: &Well) {
        let far = 0.02;
        let (z0, z1, x) = (well.rear, well.front, well.half);
        let v = DVec3::new;
        let blocks: [Block; 5] = [
            (v(-far, -0.2, z0 - far), v(far, -well.top, z0), 0),
            (v(-far, -0.2, z1), v(far, -well.brim, z1 + far), 0),
            (v(-far, -0.2, z0), v(-x, -well.top, z1), 0),
            (v(x, -0.2, z0), v(far, -well.top, z1), 0),
            (v(-x, -well.floor - 0.02, z0), v(x, -well.floor, z1), 0),
        ];
        let turn = DMat3::from_cols(DVec3::X, at_x(0.0, -well.down), at_x(0.0, well.across));
        self.boxes(ck, spot::WELL, rings, &blocks, &turn, |p| p.y < -well.top.min(well.brim));
    }

    /// Rings of points along the case against solid blocks. `near` skips points that can touch none.
    pub fn blocks(&mut self, ck: &Cartridge, rings: [f64; 4], blocks: &[Block], near: impl Fn(DVec3) -> bool) {
        self.boxes(ck, spot::BLOCKS, rings, blocks, &DMat3::IDENTITY, near);
    }

    fn boxes(&mut self, ck: &Cartridge, spot: u32, rings: [f64; 4], blocks: &[Block], turn: &DMat3, near: impl Fn(DVec3) -> bool) {
        let len = self.c.len(ck);
        let back = turn.transpose();
        let (head, axis) = (back * self.head, back * self.axis);
        let reach = ck.body_r.max(ck.rim_r);
        for (l, (lo, hi, on)) in blocks.iter().enumerate() {
            // The place of the case nearest to the block, so that no edge slips between the rings.
            let mut t = 0.5 * len;
            for _ in 0..4 {
                t = ((head + axis * t).clamp(*lo, *hi) - head).dot(axis).clamp(0.0, len);
            }
            let p = head + axis * t;
            if (p - p.clamp(*lo, *hi)).length() > reach {
                continue;
            }
            for (i, t) in rings.into_iter().chain([t]).enumerate() {
                let r = radius(ck, self.c.round.spent, t.min(len - 1.0e-4)).max(0.0015);
                for (j, (x, y)) in SPOKES.into_iter().enumerate() {
                    let p = self.head + self.axis * t + (self.rot.x_axis * x + self.rot.y_axis * y) * r;
                    let q = back * p;
                    let (a, b) = (q - *lo, *hi - q);
                    if a.min_element() <= 0.0 || b.min_element() <= 0.0 || !near(q) {
                        continue;
                    }
                    let depths = [a.x, b.x, a.y, b.y, a.z, b.z];
                    let nearest = (0..6).min_by(|&i, &j| depths[i].total_cmp(&depths[j])).unwrap();
                    let id = spot + (l * 40 + i * 8 + j) as u32;
                    // A thin wall keeps out what came to it from outside, and in what came from inside.
                    let face = self.hits.face(self.c.key(id), nearest as u8) as usize;
                    if depths[face] < 0.0035 {
                        let n = DVec3::from_array(std::array::from_fn(|i| if i == face / 2 { [-1.0, 1.0][face % 2] } else { 0.0 }));
                        self.press(id, Hit::CasePort, *on, p, *turn * n, depths[face], 0.25);
                    }
                }
            }
        }
    }

    /// The rounded edge of a wall from `a` to `b` against the side of the case.
    #[allow(clippy::too_many_arguments)]
    pub fn edge(&mut self, ck: &Cartridge, spot: u32, hit: Hit, a: DVec3, b: DVec3, r: f64, mu: f64) {
        let len = self.c.len(ck);
        let along = b - a;
        let long = along.length();
        let e = along / long;
        // Nearest places on two lines, then on the stretch of each that is there.
        let w = self.head - a;
        let across = self.axis.dot(e);
        let square = 1.0 - across * across;
        let free = if square > 1.0e-6 { (across * e.dot(w) - self.axis.dot(w)) / square } else { 0.5 * len };
        let s = (w + self.axis * free.clamp(0.0, len)).dot(e).clamp(0.0, long);
        let t = (a + e * s - self.head).dot(self.axis);
        if t <= 0.0 || t >= len {
            return;
        }
        let p = a + e * s;
        let off = self.head + self.axis * t - p;
        let gap = off.length();
        let pen = radius(ck, self.c.round.spent, t) + r - gap;
        if pen > 0.0 && pen < 0.004 && gap > 1.0e-6 {
            let n = off / gap;
            self.press(spot, hit, 0, p + n * r, n, pen, mu);
        }
    }

    /// The cartridge with this step's contacts applied, and the parts with their loads.
    pub fn done(mut self) -> (Cart, [Mover; M]) {
        self.f.vel += self.force / self.c.m * H;
        self.f.ang += self.inv_i * self.torque * H;
        self.f.crowd = self.crowd;
        self.c.fly = Some(self.f);
        (self.c, self.on)
    }
}
