//! Rounds of the carbine: up the tube, off the lips, up the ramps, into the chamber and out of the port.

use super::tube::column;
use super::{Carbine, D, PARTS};
use crate::cart::{at_x, p2, slip, spot, Cart, Hook};
use crate::core::{Coord, Inputs, Output};
use crate::events::Hit;
use crate::feed::{Claw, SOLID};
use crate::flight::{Block, Mover, Tumble, Well, SPOKES};
use crate::magazine::{hull, lips, pair, ribs, side};
use crate::shot;
use crate::walls::{throat, Ball, Clear, Line, Presses, Ride, Walls};
use glam::{DVec2, DVec3};

/// The walls a round meets on its way, each in the axes of the part that carries it.
pub(super) struct Shape {
    /// Bolt head from top to bottom: lip, recess with the face, lip, and the belly that runs over the magazine.
    face: Line<8>,
    /// Barrel extension with its ramp, chamber, shoulder and neck.
    floor: Line<5>,
    roof: Line<6>,
}

impl Shape {
    pub fn new(s: &super::CarbineSpec) -> Shape {
        let (bolt, ch) = (&s.bolt, &s.chamber);
        let (r, lip) = (bolt.recess_r, bolt.lip);
        let ease = 0.0009;
        Shape {
            face: Line::new(&[
                p2(lip, bolt.lug_r), p2(lip, r + ease), p2(lip - ease, r), p2(0.0, r), p2(0.0, -r), p2(lip - ease, -r), p2(lip, -r - ease),
                p2(lip, -bolt.lug_r), p2(-0.17, bolt.belly),
            ]),
            floor: Line::new(&[
                p2(ch.ramp_z0, ch.ramp_y0 - 0.014), p2(ch.ramp_z0, ch.ramp_y0), p2(ch.face_z, -ch.r_mouth), p2(ch.shoulder_z0, -ch.r_shoulder),
                p2(ch.shoulder_z1, -ch.r_neck), p2(ch.z_end, -ch.r_neck),
            ]),
            roof: Line::new(&[
                p2(ch.z_end, ch.r_neck), p2(ch.shoulder_z1, ch.r_neck), p2(ch.shoulder_z0, ch.r_shoulder), p2(ch.face_z, ch.r_mouth),
                p2(ch.face_z - 0.004, ch.cavity_r), p2(ch.ext_z, ch.cavity_r), p2(ch.ext_z, ch.cavity_r + 0.004),
            ]),
        }
    }
}

impl Carbine {
    /// The column of rounds between follower and lips.
    pub(super) fn magazine(&mut self) {
        if !self.mag {
            return;
        }
        let s = self.spec.clone();
        let (ck, g) = (&s.cartridge, &s.magazine);
        let (f, m) = (D::Follower.at(), D::Mag.at());
        let k = &mut self.k;
        let deep = k.q[m];
        let gap = s.pitch();
        let wedge = 2.0 * g.half_width / gap;
        let last = PARTS + self.n;
        let centre = DVec3::new(0.0, g.top_y - 0.06, g.head_z + 0.03);

        // Neighbours press on each other across the tube, so each bears on its wall and rubs there.
        let mut lean = [0.0; super::tube::MAX + 1];
        for i in PARTS + 1..last {
            let n = k.between(Hit::RoundRattle, gap - (k.q[i] - k.q[i - 1]), (i, 1.0), (i - 1, -1.0), centre);
            lean[i - PARTS] += n * wedge;
            lean[i - PARTS - 1] += n * wedge;
        }
        let squeeze = k.q[f] - k.q[m] + g.follower_empty_rise;
        let spring = g.spring0 + g.rate * squeeze + 0.25 * (k.v[f] - k.v[m]);
        let rub = slip(k.v[f] - k.v[m], 0.5, k.d[f]);
        k.add(f, -spring - rub);
        k.add(m, spring + rub);
        k.between(Hit::Follower, -squeeze, (D::Follower, 1.0), (D::Mag, -1.0), centre);
        k.between(Hit::Follower, squeeze - g.spring_travel - SOLID, (D::Follower, -1.0), (D::Mag, 1.0), centre);
        if self.n > 0 {
            k.between(Hit::RoundRattle, k.q[last - 1] - k.q[f], (D::Follower, 1.0), (last - 1, -1.0), centre);
        }

        if let Some(top) = &mut self.top {
            let home = self.col.lip - DVec2::Y * deep;
            let vm = -DVec2::Y * k.v[m];
            let inv = 1.0 / k.d[m];
            let mut on_mag = 0.0;
            if self.n > 0 {
                let i = PARTS;
                let mut lo = below(&s, &self.below[0], k.q[i], k.v[i], deep, column(&s, -top.side, 0));
                pair(ck, &mut k.hits, &mut lo, top, -DVec2::Y, (0.0, 0.0));
                let at = s.place(k.q[i] - deep);
                k.tau[i] += lo.f.dot(at.down) * (1.0 - lo.com * at.bend) + lo.t * at.bend;
                lean[0] += lo.lat;
            } else {
                // The follower's top under the last round.
                let line = s.place(k.q[f] - deep).head - DVec2::Y * (deep + ck.body_r);
                for (i, t) in [(0, 0.0008), (1, 0.034)] {
                    let p = top.at(t, -side(ck, top, t));
                    let push = top.contact(&mut k.hits, spot::FOLLOWER + i, Hit::RoundRattle, p, DVec2::Y, line.y - p.y, -DVec2::Y * k.v[f], 1.0 / k.d[f], 0.14);
                    k.tau[f] += push.y;
                }
            }
            // Lips above it, walls behind, before and beside it.
            on_mag += lips(ck, g.lip_front, &self.col, &mut k.hits, top, home, vm, inv);
            let heel = top.at(0.0, ck.rim_r - 0.001);
            let push = top.contact(&mut k.hits, spot::REAR, Hit::RoundRattle, heel, DVec2::X, self.col.rear - heel.x, vm, 0.0, 0.14);
            on_mag -= push.dot(-DVec2::Y);
            ribs(&mut k.hits, top, DVec2::X, home.y - top.head().y, g.front_wall_drop);
            throat(&mut k.hits, top, ck, &self.col, deep, &mut Clear::default());
            let wall = slip((top.v - vm).dot(-DVec2::Y), 0.015 * top.lat, top.m);
            top.f += DVec2::Y * wall;
            k.tau[m] += on_mag + wall;
        }
        for i in 0..self.n {
            let wall = slip(k.v[PARTS + i] - k.v[m], 0.015 * lean[i], k.d[PARTS + i]);
            k.tau[PARTS + i] -= wall;
            k.tau[m] += wall;
        }
    }

    /// The top round has left the lips: it is on its own now, and the next one takes its place.
    fn strip(&mut self) {
        let s = &*self.spec;
        let Some(c) = &self.top else { return };
        let deep = self.k.q[D::Mag.at()];
        if c.head().x - self.col.lip.x <= s.magazine.lip_front || deep > 0.02 {
            return;
        }
        let Some(slot) = self.loose.iter_mut().find(|c| c.is_none()) else { return };
        let speed = c.v.length();
        self.k.hits.emit(Hit::RoundStripped, 0.5 * c.m * speed * speed, speed, at_x(c.x, c.c));
        *slot = Some(*c);
        let other = -c.side;
        self.top = (self.n > 0).then(|| {
            let mut next = below(s, &self.below[0], self.k.q[PARTS], self.k.v[PARTS], deep, other * s.magazine.half_width);
            next.side = other;
            self.k.welcome(&mut next);
            next
        });
        if self.n > 0 {
            self.n -= 1;
            for i in 0..self.n {
                self.below[i] = self.below[i + 1];
                self.k.q[PARTS + i] = self.k.q[PARTS + i + 1];
                self.k.v[PARTS + i] = self.k.v[PARTS + i + 1];
                self.k.tau[PARTS + i] = self.k.tau[PARTS + i + 1];
            }
        }
    }

    pub(super) fn feeding(&mut self) {
        let s = self.spec.clone();
        let ck = &s.cartridge;
        let (bolt, ch) = (&s.bolt, &s.chamber);
        let (b, bv) = self.k.get(D::Bolt);
        let inv = self.k.inv(D::Bolt);

        let shape = &*self.shape;
        let head = Walls { origin: p2(b, 0.0), axis: DVec2::X, lines: &[shape.face.all()], ride: Ride::slides(bv, inv), mu: 0.12 };
        let barrel = Walls { origin: DVec2::ZERO, axis: DVec2::X, lines: &[shape.floor.all(), shape.roof.all()], ride: Ride::FIXED, mu: 0.1 };

        let mut on_bolt = 0.0;
        let hits = &mut self.k.hits;
        for c in self.top.iter_mut().chain(self.loose.iter_mut().flatten().filter(|c| c.fly.is_none())) {
            let spent = c.round.spent;
            let side = |t: f64| hull(ck, spent, t);
            let long = c.len(ck);
            const EDGE: f64 = 3.0e-4;
            let rims: [Ball; 2] = [(EDGE, ck.rim_r - EDGE, EDGE), (EDGE, EDGE - ck.rim_r, EDGE)];
            let backs: [Ball; 2] = [(ck.shoulder_z, ck.shoulder_r - EDGE, EDGE), (ck.case_length - EDGE, ck.mouth_r - EDGE, EDGE)];
            let bullet: [Ball; 4] = [(ck.nose_z, 0.0, ck.nose_r), (0.0525, 0.0, 0.0018), (0.0485, 0.0, 0.0025), (0.0455, 0.0, 0.00283)];
            let mut all = Presses::new();
            let tip: &[Ball] = if spent { &[] } else { &bullet[..1] };
            // The lugs push on the head wherever they reach over it.
            let lugs = [-0.5, 0.5].map(|h| (EDGE, h * (bolt.lug_r + bolt.recess_r) - c.head().y, EDGE)).into_iter().filter(|l| l.1.abs() < ck.rim_r - 2.0 * EDGE);
            head.balls(c, rims.iter().chain(&backs).chain(tip).copied().chain(lugs), &mut all);
            if c.head().x < b + bolt.lip {
                head.edge(60, c, shape.face.corner(7), 1.0, long, side, &mut all);
            }
            on_bolt += head.press(hits, spot::BOLT, c, &all, |_| Hit::RimPickup);

            if c.at(long, 0.0).x > ch.ramp_z0 - 0.002 {
                let mut all = Presses::new();
                let ogive: &[Ball] = if spent { &[] } else { &bullet };
                let case: [Ball; 4] = [
                    (ck.case_length, ck.mouth_r, 0.0), (ck.case_length, -ck.mouth_r, 0.0), (ck.shoulder_z, ck.shoulder_r, 0.0), (ck.shoulder_z, -ck.shoulder_r, 0.0),
                ];
                barrel.balls(c, ogive.iter().chain(&case).copied(), &mut all);
                barrel.edge(61, c, shape.floor.corner(2), -1.0, ck.shoulder_z, side, &mut all);
                barrel.edge(62, c, shape.roof.corner(3), 1.0, ck.shoulder_z, side, &mut all);
                let shoulder = c.at(ck.shoulder_z, 0.0);
                if shoulder.y.abs() < 0.0012 {
                    all.add(63, shoulder, -DVec2::X, shoulder.x - ck.shoulder_z - ch.seat);
                }
                barrel.press(hits, spot::BARREL, c, &all, |p| if p.x > ch.face_z { Hit::ChamberSeat } else { Hit::FeedRamp });
                // While there is pressure the case is blown out against the chamber wall.
                if let (Some(shot), true) = (&self.shot, shoulder.x > ch.face_z) {
                    let p = shoulder - DVec2::X * 0.018;
                    c.push(p, p2(-slip(c.v.x, shot.pressure * ch.grip, c.m), 0.0));
                }
            }
        }

        let mut claw = Claw {
            e: &s.extractor,
            ck,
            face: b,
            face_v: bv,
            face_inv: inv,
            open: self.k.q[D::Extractor.at()],
            open_v: self.k.v[D::Extractor.at()],
            load_face: 0.0,
            load_claw: 0.0,
        };
        let (e, ev) = self.k.get(D::Ejector);
        let e_inv = self.k.inv(D::Ejector);
        let hits = &mut self.k.hits;
        let mut on_plunger = 0.0;
        let sunk = if self.mag { self.k.q[D::Mag.at()] } else { 0.0 };
        for c in self.loose.iter_mut().flatten().filter(|c| c.fly.is_none()) {
            claw.press(hits, c);
            throat(hits, c, ck, &self.col, sunk, &mut Clear::default());
            let h = c.head();
            if (h.y - s.ejector.y).abs() < 0.8 * ck.rim_r && h.x > b - 0.001 {
                let f = c.contact(hits, spot::EJECTOR, Hit::CaseEjector, p2(h.x, s.ejector.y), DVec2::X, e - h.x, p2(ev, 0.0), e_inv, 0.1);
                on_plunger -= f.x;
            }
            // It rides over the next round, or over the bare follower.
            if let Some(next) = &mut self.top {
                pair(ck, hits, next, c, -DVec2::Y, (0.0, 0.0));
            } else if self.mag && h.x < ch.ext_z {
                let (f, m) = (D::Follower.at(), D::Mag.at());
                let line = s.magazine.top_y - self.k.q[f];
                for (i, t) in [(0, 0.0008), (1, 0.034)] {
                    let p = c.at(t, -side(ck, c, t));
                    if p.x < s.magazine.head_z + 0.05 && self.k.q[m] < 0.02 {
                        let push = c.contact(hits, spot::FOLLOWER + i, Hit::RoundRattle, p, DVec2::Y, line - ck.body_r - p.y, -DVec2::Y * self.k.v[f], 1.0 / self.k.d[f], 0.14);
                        self.k.tau[f] += push.y;
                    }
                }
            }
            // Sideways it follows the ramps to the bore's line, nose first, and stays there.
            if h.x > -0.001 {
                c.side = 0.0;
            }
            let off = c.side * s.magazine.half_width;
            let ease = |u: f64| { let u = u.clamp(0.0, 1.0); 1.0 - u * u * (3.0 - 2.0 * u) };
            let from = s.magazine.head_z + s.magazine.lip_front;
            let nose = off * ease((h.x + ck.length - from - ck.length) / (ch.ext_z - ck.length + 0.02 - from));
            let tail = off * ease((h.x - from) / (-0.006 - from));
            c.yaw = (nose - tail) / ck.length;
            c.x = tail + c.yaw * c.com;
        }
        let (lf, lc) = claw.done(hits);
        self.k.add(D::Bolt, on_bolt + lf);
        self.k.add(D::Extractor, lc);
        let ej = &s.ejector;
        let out = e - b;
        let spring = ej.spring0 + ej.rate * (ej.proud - out);
        self.k.add(D::Ejector, on_plunger + spring);
        self.k.add(D::Bolt, -spring);
        let at = DVec3::new(ej.x, ej.y, e);
        self.k.between(Hit::EjectorStop, out - ej.proud, (D::Ejector, -1.0), (D::Bolt, 1.0), at);
        self.k.between(Hit::EjectorStop, ej.proud - ej.travel - out, (D::Ejector, 1.0), (D::Bolt, -1.0), at);

        self.strip();

        // Out of the chamber a case on the claw is free to swing.
        for c in self.loose.iter_mut().flatten().filter(|c| c.fly.is_none()) {
            let front = c.at(c.len(ck), 0.0).x;
            let swings = c.hook == Hook::Under && front < ch.face_z;
            let adrift = c.hook == Hook::Free && (!self.mag && c.head().y < -0.016 || c.strays(s.magazine.top_y - 0.012));
            if swings || adrift {
                c.take_off();
            }
        }
    }

    pub(super) fn shoot(&mut self, inp: &Inputs, out: &mut Output) {
        let Some(mut shot) = self.shot else { return };
        let s = self.spec.clone();
        let tube = shot::Tube { b: &s.ballistics, ck: &s.cartridge, length: s.barrel.length, twist: s.barrel.twist, origin: DVec2::ZERO, axis: DVec2::X, z: 0.0, v: 0.0 };
        let (push, muzzle) = tube.fire(&mut shot, &mut self.k, inp);
        let b = self.k.q[D::Bolt.at()];
        let case = self.loose.iter_mut().flatten().find(|c| c.fly.is_none() && c.head().x > b - 0.001);
        let hold = case.map_or(0.0, |c| shot::blow(c, &s.cartridge, push.breech));
        self.breech = push.breech;
        self.k.add(D::Bolt, hold - push.breech * (1.0 - self.through_lugs));
        out.muzzle = muzzle.or(out.muzzle);
        self.shot = if shot.done(&s.ballistics) { None } else { Some(shot) };
    }

    /// Cases and rounds that swing on the claw or tumble in the port.
    pub(super) fn flying(&mut self) {
        for i in 0..self.loose.len() {
            if self.loose[i].is_some_and(|c| c.fly.is_some()) {
                self.fly(i);
            }
        }
    }

    fn fly(&mut self, i: usize) {
        let s = self.spec.clone();
        let (ck, port, bolt, ch) = (&s.cartridge, &s.port, &s.bolt, &s.chamber);
        const BOLT: usize = 1;
        const PLUNGER: usize = 2;
        let mover = |k: &crate::core::Core<{ super::N }>, d: D| Mover { z: k.q[d.at()], v: k.v[d.at()], inv: k.inv(d), load: 0.0 };
        let on = [Mover::default(), mover(&self.k, D::Bolt), mover(&self.k, D::Ejector)];
        let b = on[BOLT].z;
        let c = self.loose[i].unwrap();
        let v = DVec3::new;
        let (inside, outside, wide) = (port.x_in, port.x_out, -port.x_in);
        let floor = match &self.top {
            Some(t) => t.at(0.02, ck.body_r).y,
            None if self.mag => s.place(self.k.q[D::Follower.at()] - self.k.q[D::Mag.at()]).head.y + ck.body_r,
            None => -0.2,
        };
        let ext = ch.cavity_r;
        let blocks: [Block; 14] = [
            // Receiver: left wall, roof, right wall under, over, before and behind the port, deflector.
            (v(wide, -0.03, -0.2), v(0.02, 0.02, 0.01), 0),
            (v(-0.02, wide, -0.2), v(0.02, 0.02, 0.01), 0),
            (v(outside, -0.03, -0.2), v(inside, port.y_low, 0.01), 0),
            (v(outside, port.y_high, -0.2), v(inside, 0.02, 0.01), 0),
            (v(outside, -0.03, port.z_front), v(inside, 0.02, 0.02), 0),
            (v(outside, -0.03, -0.2), v(inside, 0.02, port.z_rear), 0),
            (v(port.deflector_x, -0.012, port.deflector_z - 0.014), v(outside, 0.012, port.deflector_z), 0),
            // End of the barrel, shut to a round that tumbles, and its extension round the opening.
            (v(-0.02, -0.03, ch.face_z), v(0.02, 0.02, 0.1), 0),
            (v(-0.02, -0.03, ch.ext_z), v(-ext, 0.02, 0.05), 0),
            (v(ext, -0.03, ch.ext_z), v(0.02, 0.02, 0.05), 0),
            (v(-0.02, ext, ch.ext_z), v(0.02, 0.02, 0.05), 0),
            (v(-0.02, -0.03, ch.ext_z), v(0.02, ch.ramp_y0, 0.05), 0),
            // Bolt and carrier behind it, and what lies under the port.
            (v(-0.0095, bolt.belly, b - 0.15), v(0.0095, 0.0095, b), BOLT),
            (v(-0.009, floor - 0.01, s.magazine.head_z), v(0.009, floor, ch.ramp_z0), 0),
        ];
        let len = c.len(ck);
        let rings = if c.round.spent { [0.0003, 0.018, ck.shoulder_z, len] } else { [0.0003, 0.02, ck.shoulder_z, len - 0.002] };
        let mut t = Tumble::new(c, on, &mut self.k.hits, &mut self.k.ext);
        t.ejector(ck, v(s.ejector.x, s.ejector.y, on[PLUNGER].z), PLUNGER, 0.0035);
        let claw = t.claw(ck, &s.extractor, self.k.q[D::Extractor.at()], BOLT, 0.0);
        // Face, recess and lip of the bolt, which is cut away where the extractor sits.
        for (i, (x, y)) in SPOKES.into_iter().enumerate() {
            for at in [0.0, len] {
                let id = spot::RECESS + 2 * i as u32 + (at > 0.0) as u32;
                let p = t.head + t.axis * at + (t.rot.x_axis * x + t.rot.y_axis * y) * if at == 0.0 { ck.rim_r } else { ck.mouth_r };
                let z = p.z - b;
                let rho = p.x.hypot(p.y);
                if !(-0.002..bolt.lip).contains(&z) || rho > bolt.lug_r {
                    continue;
                }
                let (side, front) = (rho - bolt.recess_r, bolt.lip - z);
                let cut = p.x < 0.0 && (p.y - s.extractor.y).abs() < 1.3 * s.extractor.half_width;
                if side <= 0.0 || cut {
                    t.press(id, Hit::RimPickup, BOLT, p, DVec3::Z, -z, 0.12);
                } else if side < front {
                    t.press(id + 16, Hit::RoundRattle, BOLT, p, -DVec3::new(p.x, p.y, 0.0) / rho, side, 0.12);
                } else {
                    t.press(id, Hit::RimPickup, BOLT, p, DVec3::Z, front, 0.12);
                }
            }
        }
        t.blocks(ck, rings, &blocks, |p| p.x > port.deflector_x && p.x < wide + 0.003 && p.y < wide + 0.003 && !(p.z < b + bolt.lip && p.x.hypot(p.y) < bolt.lug_r));
        // Past the lips it falls into the magazine, or through the empty well.
        let g = &s.magazine;
        let sunk = if self.mag { self.k.q[D::Mag.at()] } else { 0.0 };
        t.well(ck, rings, &Well {
            down: -DVec2::Y,
            across: DVec2::X,
            top: g.front_wall_drop + sunk - g.top_y,
            brim: g.front_wall_drop + sunk - g.top_y,
            floor: if self.mag { -floor } else { 0.3 },
            half: g.half_width + ck.body_r + 0.0004,
            rear: self.col.rear,
            front: self.col.front,
        });
        let (c, on) = t.done();
        self.loose[i] = Some(c);
        self.k.add(D::Extractor, claw);
        self.k.add(D::Bolt, on[BOLT].load);
        self.k.add(D::Ejector, on[PLUNGER].load);
    }
}

/// A round of the column as a body of its own.
fn below(s: &super::CarbineSpec, r: &crate::cart::Round, q: f64, v: f64, deep: f64, x: f64) -> Cart {
    let at = s.place(q - deep);
    let mut c = Cart::new(&s.cartridge, *r, 1.0, at.head - DVec2::Y * deep, at.a);
    c.x = x;
    c.v = at.down * (1.0 - c.com * at.bend) * v;
    c.w = v * at.bend;
    c
}
