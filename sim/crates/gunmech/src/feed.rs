//! Rounds on their way: under the lips, up the ramp, into the chamber, back out on the extractor.

use crate::cart::{at_x, p2, spot, Cart, Hook, Rail};
use crate::cart::slip;
use crate::events::{Hit, Hits};
use crate::flight::{Block, Mover, Tumble, Well};
use crate::magazine::{hull, pair, Tube};
use crate::core::{Inputs, Output};
use crate::pistol::{Pistol, D};
use crate::shot;
use crate::spec::{Cartridge, Chamber, Extractor, Spec};
use crate::walls::{throat, Ball, Clear, Line, Presses, Ride, Walls};
use glam::{DVec2, DVec3};

/// Travel left in a magazine spring when it holds all the rounds it is made for.
pub(crate) const SOLID: f64 = 0.0028;

/// Velocities and mobilities of what a round can touch, and the loads it returns.
pub(crate) struct Works<'a> {
    pub s: &'a Spec,
    pub walls: &'a Bore,
    pub slide: f64,
    pub slide_v: f64,
    pub slide_inv: f64,
    pub barrel: DVec2,
    pub bore: DVec2,
    pub barrel_v: f64,
    pub barrel_inv: f64,
    /// Plane velocity of the barrel's cam point and its turn, per unit of barrel travel.
    pub rise: f64,
    pub swing: f64,
    pub load_slide: f64,
    pub load_barrel: f64,
}

/// Feed ramp and chamber in the barrel's own axes.
#[derive(Clone, Debug)]
pub(crate) struct Bore {
    floor: Line<3>,
    roof: Line<1>,
    /// Upper corner at the breech.
    mouth: DVec2,
}

impl Bore {
    pub fn new(ch: &Chamber) -> Bore {
        // The walls run on past the ledge so a mouth pressed into it still meets them.
        let end = ch.depth_z + 0.0015;
        let mouth = p2(-0.0005, ch.r_mouth);
        Bore {
            floor: Line::new(&[p2(ch.ramp_z0, ch.ramp_y0 - 0.012), p2(ch.ramp_z0, ch.ramp_y0), p2(ch.ramp_z1, ch.ramp_y1), p2(end, -ch.r_front)]),
            roof: Line::new(&[p2(end, ch.r_front), mouth]),
            mouth,
        }
    }
}

impl Works<'_> {
    /// Breech face, the rail under it, and the recess above.
    fn breech(&mut self, hits: &mut Hits, c: &mut Cart) {
        let ck = &self.s.cartridge;
        let rail_y = self.s.slide.rail_y;
        let v = p2(self.slide_v, 0.0);
        let head = c.head();
        let top = c.at(0.0, ck.rim_r);
        let low = c.at(0.0, -ck.rim_r);
        match c.rail {
            Rail::Front => {
                if top.y < rail_y + 1.0e-5 && top.x < self.slide {
                    c.rail = Rail::Under;
                    c.hook = Hook::Free;
                    return;
                }
                let corner = p2(self.slide, rail_y);
                let lowest = if low.y > rail_y { (low, self.slide - low.x) } else { (corner, (corner - head).dot(c.a)) };
                for (i, (p, pen)) in [(0, (top, self.slide - top.x)), (1, lowest)] {
                    if p.y >= rail_y - 1.0e-6 {
                        let f = c.contact(hits, spot::FACE + i, Hit::RimPickup, p, DVec2::X, pen, v, self.slide_inv, 0.13);
                        self.load_slide -= f.x;
                    }
                }
                let near = head.x - self.slide;
                if near < 0.0016 {
                    c.contact(hits, spot::ROOF, Hit::RoundRattle, top, -DVec2::Y, top.y - self.s.breech.recess_r, v, 0.0, 0.13);
                }
            }
            Rail::Under => {
                if top.x > self.slide + 1.0e-5 {
                    c.rail = Rail::Front;
                    return;
                }
                // Rear corner of the rim, and the front edge of the rail on the case.
                let f = c.contact(hits, spot::RAIL, Hit::RoundRattle, top, -DVec2::Y, top.y - rail_y, v, 0.0, 0.13);
                self.load_slide -= f.x;
                let mouth = c.at(ck.case_length, ck.mouth_r);
                if mouth.x < self.slide {
                    let f = c.contact(hits, spot::RAIL + 1, Hit::RoundRattle, mouth, -DVec2::Y, mouth.y - rail_y, v, 0.0, 0.13);
                    self.load_slide -= f.x;
                }
                let corner = p2(self.slide, rail_y);
                let t = (corner - head).dot(c.a);
                if t < c.len(ck) {
                    let pen = hull(ck, c.round.spent, t) - (corner - head).dot(c.a.perp());
                    let f = c.contact(hits, spot::RAIL + 2, Hit::RoundRattle, corner, -DVec2::Y, pen, v, 0.0, 0.13);
                    self.load_slide -= f.x;
                } else {
                    let nose = c.at(ck.nose_z, 0.0);
                    let f = c.contact(hits, spot::RAIL + 3, Hit::RoundRattle, nose, -DVec2::Y, nose.y + ck.nose_r - rail_y, v, 0.0, 0.13);
                    self.load_slide -= f.x;
                }
            }
        }
    }

    /// Feed ramp, chamber and headspace ledge, in the barrel's own axes.
    fn chamber(&mut self, hits: &mut Hits, c: &mut Cart, clear: &mut Clear) {
        let ch = &self.s.chamber;
        let ck = &self.s.cartridge;
        let reach = c.at(c.len(ck), 0.0);
        if (reach - self.barrel).dot(self.bore) < ch.ramp_z0 - 0.003 {
            return;
        }
        let bore = self.walls;
        let walls = Walls {
            origin: self.barrel,
            axis: self.bore,
            lines: &[bore.floor.all(), bore.roof.all()],
            ride: Ride { v: self.barrel_v, inv: self.barrel_inv, along: p2(1.0, self.rise), turn: self.swing, about: self.barrel + self.bore * self.s.barrel.cam_z },
            mu: 0.12,
        };
        if clear.holds(c, &walls) {
            return;
        }
        let bullet: &[Ball] = if c.round.spent { &[] } else { &[(ck.nose_z, 0.0, ck.nose_r), (0.0232, 0.0, 0.00405), (0.0200, 0.0, 0.0045)] };
        let rim = [(ck.case_length, ck.mouth_r, 0.0), (ck.case_length, -ck.mouth_r, 0.0)];
        let mut all = Presses::new();
        walls.balls(c, bullet.iter().chain(&rim).copied(), &mut all);
        // The rim under the roof, which carries the case down with the barrel at unlocking.
        let p = walls.local(c.at(0.5 * ck.rim_t, ck.rim_r));
        if let Some((n, pen)) = bore.roof.wall(0).over(p) {
            all.add(60, p, n, pen);
        }
        let spent = c.round.spent;
        let side = |t: f64| hull(ck, spent, t);
        walls.edge(61, c, bore.floor.corner(2), -1.0, ck.case_length, side, &mut all);
        walls.edge(62, c, bore.mouth, 1.0, ck.case_length, side, &mut all);
        // Case mouth on the ledge.
        let mouth = walls.local(c.at(ck.case_length, 0.0));
        if mouth.y.abs() < 0.0015 {
            all.add(63, mouth, -DVec2::X, mouth.x - ch.depth_z);
        }
        if all.none() {
            // The rim's own place is as wide as the mouth's, and the ledge lies across the bore.
            let rim_top = (0.5 * ck.rim_t, ck.rim_r, 0.0);
            let room = walls.room(c, ck, bullet.iter().chain(&rim).chain(&[rim_top]).copied(), &[bore.floor.corner(2), bore.mouth], ck.case_length, side).min(ch.depth_z - mouth.x);
            *clear = Clear::new(c, &walls, room);
            return;
        }
        self.load_barrel += walls.press(hits, spot::BARREL, c, &all, |p| if p.x > ch.ramp_z1 { Hit::ChamberSeat } else { Hit::FeedRamp });
    }
}

/// The breech end of an extractor: where its face is, how the claw stands, and what a round puts on both.
pub(crate) struct Claw<'a> {
    pub e: &'a Extractor,
    pub ck: &'a Cartridge,
    pub face: f64,
    pub face_v: f64,
    pub face_inv: f64,
    pub open: f64,
    pub open_v: f64,
    pub load_face: f64,
    pub load_claw: f64,
}

impl Claw<'_> {
    /// Extractor claw on the rim or in the groove. Lateral force is taken by the breech recess.
    pub fn press(&mut self, hits: &mut Hits, c: &mut Cart) {
        let (e, ck) = (self.e, self.ck);
        let head = c.head();
        let near = head.x - self.face;
        if !(-0.004..=0.006).contains(&near) || c.rail == Rail::Under {
            c.hook = Hook::Free;
            return;
        }
        let claw_x = -(e.x_free - self.open);
        let axis = c.at(e.hook_z, 0.0).y;
        let y = axis.clamp(e.y - e.half_width, e.y + e.half_width);
        let dy = y - axis;
        let dist = (claw_x * claw_x + dy * dy).sqrt();
        let out = claw_x / dist;
        let pos = DVec3::new(-claw_x, y, self.face + e.hook_z);
        if c.hook == Hook::Free {
            let need = (ck.rim_r * ck.rim_r - dy * dy).max(0.0).sqrt() - claw_x;
            if near < e.hook_z - ck.rim_t + 5.0e-5 {
                c.hook = Hook::Under;
            } else if need > 0.0 && dy.abs() < ck.rim_r {
                // The rim is ahead: the bevel rides up over it as the breech closes.
                let ride = self.face + e.hook_z + e.hook_len - head.x;
                let pen = ride.min(need + self.open) - self.open;
                let rate = -self.open_v + if ride < need + self.open { self.face_v - c.v.x } else { 0.0 };
                let n = hits.press(Hit::ExtractorSnap, if ride > 0.0 { pen } else { -1.0 }, rate, e.eff_mass, pos);
                self.load_claw += n;
                let drag = if ride < need + self.open { n } else { 0.12 * n };
                self.load_face -= drag;
                c.push(p2(head.x, y), p2(drag, 0.0));
            }
            return;
        }
        let n = hits.press(Hit::ExtractorSnap, ck.groove_r - dist, -(self.open_v * out), e.eff_mass, pos);
        if n > 0.0 {
            self.load_claw += n * out;
            let grip = 0.2 * (n + 1.0);
            let p = c.at(e.hook_z, 0.0);
            let vy = c.vel_at(p).y;
            c.push(p, p2(0.0, -n * dy / dist - slip(vy, grip, c.m)));
        }
        let bite = ck.rim_r - dist;
        if bite > 1.0e-4 {
            let p = p2(self.face + e.hook_z, y);
            let front = head.x + ck.rim_t + (y - head.y) * -c.a.y;
            let f = c.contact(hits, spot::CLAW, Hit::RimPickup, p, -DVec2::X, front - p.x, p2(self.face_v, 0.0), self.face_inv, 0.15);
            self.load_face -= f.x;
        } else if near > 0.0025 {
            c.hook = Hook::Free;
        }
    }

    /// Its spring and its stops. Returns the force on the breech and on the claw.
    pub fn done(self, hits: &mut Hits) -> (f64, f64) {
        let e = self.e;
        let (x, v) = (self.open, self.open_v);
        let at = DVec3::new(e.x_free, e.y, self.face);
        let rest = hits.press(Hit::ExtractorRest, -x, -v, e.eff_mass, at) - hits.press(Hit::ExtractorRest, x - e.max, v, e.eff_mass, at);
        (self.load_face, self.load_claw - e.spring0 - e.rate * x - slip(v, 1.0, e.eff_mass) + rest)
    }
}

impl Pistol {
    pub(crate) fn magazine_forces(&mut self) {
        let Pistol { spec, fix, k, mag: Some(mag), .. } = self else { return };
        let (f, m) = (D::Follower as usize, D::Mag as usize);
        let (s, col) = (&**spec, &fix.col);
        let g = &s.magazine;
        let tube = Tube {
            at: k.q[m],
            v: k.v[m],
            inv: 1.0 / k.d[m],
            follower: k.q[f],
            follower_v: k.v[f],
            follower_inv: 1.0 / k.d[f],
        };
        let load = mag.stack(s, col, &mut k.hits, &tube);
        let squeeze = k.q[f] - k.q[m] + g.follower_empty_rise;
        let spring = g.spring0 + g.rate * squeeze + 0.25 * (k.v[f] - k.v[m]);
        let rub = slip(k.v[f] - k.v[m], 0.5, k.d[f]);
        k.tau[f] += load.follower - spring - rub;
        k.tau[m] += load.mag + spring + rub;

        // Follower against the lips, and its shelf under the slide stop.
        let meff = 1.0 / (1.0 / k.d[f] + 1.0 / k.d[m]);
        let top = at_x(0.0, col.lip + col.down * k.q[f]);
        let n = k.hits.press(Hit::Follower, -squeeze, k.v[m] - k.v[f], meff, top);
        k.tau[f] += n;
        k.tau[m] -= n;
        // The coils lie solid.
        let n = k.hits.press(Hit::Follower, squeeze - g.spring_travel - SOLID, k.v[f] - k.v[m], meff, top);
        k.tau[f] -= n;
        k.tau[m] += n;
        let st = &s.slide_stop;
        let shelf0 = col.lip - col.n * s.cartridge.rim_r;
        let slope = col.a.y / col.a.x;
        let y = shelf0.y + (st.tab_z - shelf0.x) * slope + g.stop_shelf + (col.down.y - col.down.x * slope) * k.q[f];
        let gear = col.down.y - col.down.x * slope;
        let arm = st.pivot.z - st.tab_z;
        let stop = D::Stop as usize;
        let tab = st.tab_y + arm * k.q[stop];
        if k.q[m] < 0.004 {
            let rate = gear * k.v[f] - arm * k.v[stop];
            let meff = 1.0 / (gear * gear / k.d[f] + arm * arm / k.d[stop]);
            let n = k.hits.press(Hit::FollowerStop, y - tab, rate, meff, DVec3::new(st.tab_x, tab, st.tab_z));
            k.tau[stop] += n * arm;
            k.tau[f] -= n * gear;
        }
    }

    pub(crate) fn feeding(&mut self) {
        let Pistol { spec, fix, k, now, mag, loose, clear, .. } = self;
        let (s, col) = (&**spec, &fix.col);
        let (top_clear, clear) = clear.split_first_mut().unwrap();
        let (barrel, bore) = now.barrel;
        let i = |d: D| d as usize;
        let mut w = Works {
            s,
            walls: &fix.bore,
            slide: k.q[i(D::Slide)],
            slide_v: k.v[i(D::Slide)],
            slide_inv: k.inv(D::Slide),
            barrel,
            bore,
            barrel_v: k.v[i(D::Barrel)],
            barrel_inv: k.inv(D::Barrel),
            rise: now.rise,
            swing: now.swing,
            load_slide: 0.0,
            load_barrel: 0.0,
        };
        let mut claw = Claw {
            e: &s.extractor,
            ck: &s.cartridge,
            face: w.slide,
            face_v: w.slide_v,
            face_inv: w.slide_inv,
            open: k.q[i(D::Extractor)],
            open_v: k.v[i(D::Extractor)],
            load_face: 0.0,
            load_claw: 0.0,
        };
        let hits = &mut k.hits;
        if let Some(m) = mag {
            let at = k.q[i(D::Mag)];
            if m.n > 0 && at < 0.02 {
                let top = &mut m.rounds[m.n - 1];
                throat(hits, top, &s.cartridge, col, at, &mut top_clear[1]);
                w.breech(hits, top);
                w.chamber(hits, top, &mut top_clear[0]);
                if m.top_free(s, col, at) {
                    if let Some(slot) = loose.iter_mut().find(|c| c.is_none()) {
                        let mut c = m.pop(hits);
                        c.x = 0.0;
                        let v = c.v.length();
                        hits.emit(Hit::RoundStripped, 0.5 * c.m * v * v, v, at_x(0.0, c.c));
                        *slot = Some(c);
                    }
                }
            }
        }
        let sunk = if mag.is_some() { k.q[i(D::Mag)] } else { 0.0 };
        for (c, clear) in loose.iter_mut().zip(clear) {
            let Some(c) = c.as_mut().filter(|c| c.fly.is_none()) else { continue };
            w.breech(hits, c);
            w.chamber(hits, c, &mut clear[0]);
            claw.press(hits, c);
            throat(hits, c, &s.cartridge, col, sunk, &mut clear[1]);
            let Some(m) = mag else { continue };
            if c.head().x > -0.004 {
                continue;
            }
            if m.n > 0 {
                pair(&s.cartridge, hits, &mut m.rounds[m.n - 1], c, col.down, (0.0, 0.0));
            } else {
                // Riding over the bare follower.
                let line = col.lip + col.down * k.q[i(D::Follower)] - col.n * s.cartridge.rim_r;
                let vf = col.down * k.v[i(D::Follower)];
                let inv = 1.0 / k.d[i(D::Follower)];
                for (j, t) in [(0, 0.0008), (1, 0.0172)] {
                    let p = c.at(t, -hull(&s.cartridge, c.round.spent, t));
                    let along = (p - line).dot(col.a);
                    if along > -0.002 && along < 0.028 {
                        let f = c.contact(hits, spot::FOLLOWER + j, Hit::RoundRattle, p, col.n, (line - p).dot(col.n), vf, inv, 0.14);
                        k.tau[i(D::Follower)] -= f.dot(col.down);
                    }
                }
            }
        }
        let (ls, lb) = (w.load_slide, w.load_barrel);
        let (lf, lc) = claw.done(&mut k.hits);
        k.tau[i(D::Slide)] += ls + lf;
        k.tau[i(D::Barrel)] += lb;
        k.tau[i(D::Extractor)] += lc;

        // The fixed ejector ends the plane part of a round's life.
        let tip = s.ejector.tip;
        let bolt = k.q[i(D::Slide)];
        for c in loose.iter_mut().flatten().filter(|c| c.fly.is_none()) {
            let h = c.head();
            let face = h.x + (tip.y - h.y) * -c.a.y;
            let leaving = c.hook == Hook::Under && face < tip.z && (h.x - bolt).abs() < 0.003;
            let adrift = c.hook == Hook::Free && (mag.is_none() && h.y < -0.012 || c.strays(col.lip.y - 0.012));
            if leaving || adrift {
                c.take_off();
            }
        }
    }

    /// Rounds that tumble in the port after the ejector has hit them.
    pub(crate) fn flying(&mut self) {
        for i in 0..self.loose.len() {
            if self.loose[i].as_ref().is_some_and(|c| c.fly.is_some()) {
                self.fly(i);
            }
        }
    }

    fn fly(&mut self, i: usize) {
        let spec = self.spec.clone();
        let s = &*spec;
        let ck = &s.cartridge;
        let (sz, sv) = self.k.get(D::Slide);
        let (bo, _) = self.now.barrel;
        const SLIDE: usize = 1;
        const BARREL: usize = 2;
        let on = [
            Mover::default(),
            Mover { z: sz, v: sv, inv: self.k.inv(D::Slide), load: 0.0 },
            Mover { z: bo.x, v: self.k.v[D::Barrel as usize], inv: self.k.inv(D::Barrel), load: 0.0 },
        ];
        let half = 0.5 * s.slide.width;
        let sill = -half + 0.0075;
        let v = DVec3::new;
        let hood_y = bo.y + s.breech.recess_r;
        let floor_y = match &self.mag {
            Some(m) if m.n > 0 => m.rounds[m.n - 1].at(0.010, ck.body_r).y,
            Some(_) => (self.fix.col.lip - self.fix.col.n * ck.rim_r + self.fix.col.down * self.k.q[D::Follower as usize]).y,
            None => -0.2,
        };
        // Breech block, sill, left wall, front of the port, chamber and hood, and what lies under the port.
        let blocks: [Block; 7] = [
            (v(-half + 0.0006, s.slide.rail_y, s.slide.z_rear + sz), v(half, s.slide.y_top, sz), SLIDE),
            (v(-half, s.slide.y_bottom, sz), v(sill, s.port.y_low, sz + s.port.z_front), SLIDE),
            (v(0.0058, s.slide.y_bottom, sz), v(half, s.slide.y_top, sz + s.port.z_front), SLIDE),
            (v(-half, s.port.y_low, sz + s.port.z_front), v(half, s.slide.y_top, sz + s.port.z_front + 0.02), SLIDE),
            (v(-0.0085, -0.02, bo.x + s.chamber.face_z), v(0.0085, bo.y + 0.0092, bo.x + 0.034), BARREL),
            (v(-0.0040, hood_y, bo.x), v(0.0040, bo.y + 0.0092, bo.x + 0.034), BARREL),
            (v(-0.0045, floor_y - 0.01, -0.044), v(0.0045, floor_y, -0.012), 0),
        ];
        let c = self.loose[i].unwrap();
        let len = c.len(ck);
        let rings = if c.round.spent { [0.0003, 0.007, 0.013, len] } else { [0.0003, 0.010, ck.case_length, len - 0.002] };
        let mut t = Tumble::new(c, on, &mut self.k.hits, &mut self.k.ext);
        t.ejector(ck, s.ejector.tip, 0, 0.003);
        let claw = t.claw(ck, &s.extractor, self.k.q[D::Extractor as usize], SLIDE, 0.0);
        t.blocks(ck, rings, &blocks, |p| p.x.abs() <= 0.0135 && p.y <= 0.0125 && (p.z >= sz - 0.004 || p.y <= s.slide.rail_y));
        // Past the lips it falls into the magazine, or through the empty well.
        let (g, col) = (&s.magazine, &self.fix.col);
        let filled = match &self.mag {
            Some(m) if m.n > 0 => {
                let r = &m.rounds[m.n - 1];
                (r.at(0.010, ck.body_r)).dot(col.down)
            }
            Some(_) => (self.fix.col.lip - self.fix.col.n * ck.rim_r).dot(col.down) + self.k.q[D::Follower as usize],
            None => 0.3,
        };
        let sunk = self.mag.as_ref().map_or(0.0, |_| self.k.q[D::Mag as usize]);
        t.well(ck, rings, &Well {
            down: col.down,
            across: col.across,
            top: col.lip.dot(col.down) + g.front_wall_drop + sunk,
            brim: col.brim.dot(col.down) + sunk,
            floor: filled,
            half: g.half_width + ck.body_r + 0.0004,
            rear: col.rear,
            front: col.front,
        });
        let (c, on) = t.done();
        self.loose[i] = Some(c);
        self.k.add(D::Extractor, claw);
        self.k.add(D::Slide, on[SLIDE].load);
        self.k.add(D::Barrel, on[BARREL].load);
    }

    pub(crate) fn shoot(&mut self, inp: &Inputs, out: &mut Output) {
        let Some(mut shot) = self.shot else { return };
        let s = self.spec.clone();
        let (origin, axis) = self.now.barrel;
        let (z, v) = self.k.get(D::Barrel);
        let tube = shot::Tube { b: &s.ballistics, ck: &s.cartridge, length: s.barrel.length, twist: s.barrel.twist, origin, axis, z, v };
        let (push, muzzle) = tube.fire(&mut shot, &mut self.k, inp);
        let sz = self.k.q[D::Slide as usize];
        let case = self.loose.iter_mut().flatten().find(|c| c.fly.is_none() && c.head().x > sz - 0.001);
        let hold = case.map_or(0.0, |c| shot::blow(c, &s.cartridge, push.breech));
        self.k.add(D::Slide, hold - push.breech);
        self.k.add(D::Barrel, push.barrel);
        out.muzzle = muzzle.or(out.muzzle);
        self.shot = if shot.done(&s.ballistics) { None } else { Some(shot) };
    }

    /// The slide holds a round's rim behind its claw.
    pub fn extractor_holds(&self) -> bool {
        self.loose.iter().flatten().any(|c| c.hook == Hook::Under)
    }
}
