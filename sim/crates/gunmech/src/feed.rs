//! Rounds on their way: under the lips, up the ramp, into the chamber, back out on the extractor.

use crate::cart::{at_x, p2, Cart, Hook, Rail};
use crate::cart::slip;
use crate::events::{Hit, Hits};
use crate::magazine::{hull, pair, Tube, NOSE};
use crate::core::{Inputs, Output};
use crate::pistol::{Pistol, D};
use crate::shot::Muzzle;
use crate::spec::Spec;
use glam::{DVec2, DVec3};

/// Velocities and mobilities of what a round can touch, and the loads it returns.
pub(crate) struct Works<'a> {
    pub s: &'a Spec,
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
    pub claw: f64,
    pub claw_v: f64,
    pub load_slide: f64,
    pub load_barrel: f64,
    pub load_claw: f64,
}

impl Works<'_> {
    fn barrel_jac(&self, p: DVec2) -> DVec2 {
        let cam = self.barrel + self.bore * self.s.barrel.cam_z;
        p2(1.0, self.rise) + (p - cam).perp() * self.swing
    }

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
                for (p, pen) in [(top, self.slide - top.x), lowest] {
                    if p.y >= rail_y - 1.0e-6 {
                        let f = c.contact(hits, Hit::RimPickup, p, DVec2::X, pen.min(8.0e-4), v, self.slide_inv, 0.13);
                        self.load_slide -= f.x;
                    }
                }
                let near = head.x - self.slide;
                if near < 0.0016 {
                    c.contact(hits, Hit::RoundRattle, top, -DVec2::Y, top.y - self.s.breech.recess_r, v, 0.0, 0.13);
                }
            }
            Rail::Under => {
                if top.x > self.slide + 1.0e-5 {
                    c.rail = Rail::Front;
                    return;
                }
                // Rear corner of the rim, and the front edge of the rail on the case.
                let f = c.contact(hits, Hit::RoundRattle, top, -DVec2::Y, top.y - rail_y, v, 0.0, 0.13);
                self.load_slide -= f.x;
                let mouth = c.at(ck.case_length, ck.mouth_r);
                if mouth.x < self.slide {
                    let f = c.contact(hits, Hit::RoundRattle, mouth, -DVec2::Y, mouth.y - rail_y, v, 0.0, 0.13);
                    self.load_slide -= f.x;
                }
                let corner = p2(self.slide, rail_y);
                let t = (corner - head).dot(c.a);
                if t < c.len(ck) {
                    let pen = hull(ck, c.round.spent, t) - (corner - head).dot(c.a.perp());
                    let f = c.contact(hits, Hit::RoundRattle, corner, -DVec2::Y, pen, v, 0.0, 0.13);
                    self.load_slide -= f.x;
                } else {
                    let nose = c.at(NOSE.0, 0.0);
                    let f = c.contact(hits, Hit::RoundRattle, nose, -DVec2::Y, nose.y + NOSE.1 - rail_y, v, 0.0, 0.13);
                    self.load_slide -= f.x;
                }
            }
        }
    }

    /// Feed ramp, chamber and headspace ledge, in the barrel's own axes.
    fn chamber(&mut self, hits: &mut Hits, c: &mut Cart) {
        let ch = &self.s.chamber;
        let ck = &self.s.cartridge;
        let reach = c.at(c.len(ck), 0.0);
        if (reach - self.barrel).dot(self.bore) < ch.ramp_z0 - 0.003 {
            return;
        }
        let (ax, up) = (self.bore, self.bore.perp());
        let local = |p: DVec2| p2((p - self.barrel).dot(ax), (p - self.barrel).dot(up));
        let world = |p: DVec2| self.barrel + ax * p.x + up * p.y;
        // The walls run on past the ledge so a mouth pressed into it still meets them.
        let past = 0.0015;
        let floor = [
            (p2(ch.ramp_z0, ch.ramp_y0 - 0.012), p2(ch.ramp_z0, ch.ramp_y0)),
            (p2(ch.ramp_z0, ch.ramp_y0), p2(ch.ramp_z1, ch.ramp_y1)),
            (p2(ch.ramp_z1, ch.ramp_y1), p2(ch.depth_z + past, -ch.r_front)),
        ];
        let roof = [(p2(ch.depth_z + past, ch.r_front), p2(-0.0005, ch.r_mouth))];
        let mut presses: [(DVec2, DVec2, f64); 12] = [(DVec2::ZERO, DVec2::X, 0.0); 12];
        let mut n = 0;
        let mut add = |p: DVec2, nl: DVec2, pen: f64| {
            if pen > 0.0 && pen < 0.0035 && n < 12 {
                presses[n] = (p, nl, pen);
                n += 1;
            }
        };
        // Round features against the walls. A wall runs so that its open side is on the left.
        let balls: &[(f64, f64, f64)] = if c.round.spent {
            &[]
        } else {
            &[(NOSE.0, 0.0, NOSE.1), (0.0232, 0.0, 0.00405), (0.0200, 0.0, 0.0045)]
        };
        let rim = [(ck.case_length, ck.mouth_r, 0.0), (ck.case_length, -ck.mouth_r, 0.0)];
        for &(t, u, r) in balls.iter().chain(&rim) {
            let p = local(c.at(t, u));
            for (a, b) in floor.iter().chain(&roof) {
                let d = *b - *a;
                let len = d.length();
                let e = d / len;
                let nl = e.perp();
                let s = (p - *a).dot(e);
                if s < 0.0 || s > len {
                    continue;
                }
                let pen = r - (p - *a).dot(nl);
                add(p - nl * r, nl, pen);
            }
            for (k, next) in [(floor[0].1, floor[1].1 - floor[0].1), (floor[1].1, floor[2].1 - floor[1].1)] {
                let before = if k == floor[0].1 { DVec2::Y } else { floor[1].1 - floor[0].1 };
                let d = p - k;
                let dist = d.length();
                if dist < r && dist > 1.0e-6 && d.dot(before) > 0.0 && d.dot(next) < 0.0 {
                    add(k, d / dist, r - dist);
                }
            }
        }
        // The rim under the roof, which carries the case down with the barrel at unlocking.
        let p = local(c.at(0.5 * ck.rim_t, ck.rim_r));
        let (a, b) = roof[0];
        let e = (b - a).normalize();
        if (0.0..=(b - a).length()).contains(&(p - a).dot(e)) {
            add(p, e.perp(), -(p - a).dot(e.perp()));
        }
        // Edges of the chamber against the side of the case.
        for (k, sign) in [(floor[1].1, -1.0), (roof[0].1, 1.0)] {
            let w = world(k);
            let rel = w - c.head();
            let t = rel.dot(c.a);
            if t > 0.0 && t < ck.case_length {
                let pen = hull(ck, c.round.spent, t) - rel.dot(c.a.perp()) * sign;
                let nw = c.a.perp() * -sign;
                add(k, p2(nw.dot(ax), nw.dot(up)), pen);
            }
        }
        // Case mouth on the ledge.
        let mouth = local(c.at(ck.case_length, 0.0));
        if mouth.y.abs() < 0.0015 {
            add(mouth, -DVec2::X, mouth.x - ch.depth_z);
        }
        for &(p, nl, pen) in &presses[..n] {
            let pw = world(p);
            let nw = ax * nl.x + up * nl.y;
            let j = self.barrel_jac(pw);
            let jn = j.dot(nw);
            let hit = if p.x > ch.ramp_z1 { Hit::ChamberSeat } else { Hit::FeedRamp };
            let f = c.contact(hits, hit, pw, nw, pen, j * self.barrel_v, jn * jn * self.barrel_inv, 0.12);
            self.load_barrel -= f.dot(j);
        }
    }

    /// Extractor claw on the rim or in the groove. Lateral force is taken by the breech recess.
    fn extractor(&mut self, hits: &mut Hits, c: &mut Cart) {
        let e = &self.s.extractor;
        let ck = &self.s.cartridge;
        let head = c.head();
        let near = head.x - self.slide;
        if !(-0.004..=0.006).contains(&near) || c.rail == Rail::Under {
            c.hook = Hook::Free;
            return;
        }
        let claw_x = -(e.x_free - self.claw);
        let axis = c.at(e.hook_z, 0.0).y;
        let y = axis.clamp(e.y - e.half_width, e.y + e.half_width);
        let dy = y - axis;
        let dist = (claw_x * claw_x + dy * dy).sqrt();
        let out = claw_x / dist;
        let press = |hits: &mut Hits, hit: Hit, pen: f64, me: &Works, pos: DVec3| hits.press(hit, pen, -(me.claw_v * out), e.eff_mass, pos);
        let pos = DVec3::new(-claw_x, y, self.slide + e.hook_z);
        if c.hook == Hook::Free {
            let need = (ck.rim_r * ck.rim_r - dy * dy).max(0.0).sqrt() - claw_x;
            if near < e.hook_z - ck.rim_t + 5.0e-5 {
                c.hook = Hook::Under;
            } else if need > 0.0 && dy.abs() < ck.rim_r {
                // The rim is ahead: the bevel rides up over it as the slide closes.
                let ride = self.slide + e.hook_z + e.hook_len - head.x;
                let pen = ride.min(need + self.claw) - self.claw;
                let rate = -(self.claw_v) + if ride < need + self.claw { self.slide_v - c.v.x } else { 0.0 };
                let n = hits.press(Hit::ExtractorSnap, if ride > 0.0 { pen } else { -1.0 }, rate, e.eff_mass, pos);
                self.load_claw += n;
                let drag = if ride < need + self.claw { n } else { 0.12 * n };
                self.load_slide -= drag;
                c.push(p2(head.x, y), p2(drag, 0.0));
            }
            return;
        }
        let n = press(hits, Hit::ExtractorSnap, ck.groove_r - dist, self, pos);
        if n > 0.0 {
            self.load_claw += n * out;
            let grip = 0.2 * (n + 1.0);
            let p = c.at(e.hook_z, 0.0);
            let vy = c.vel_at(p).y;
            c.push(p, p2(0.0, -n * dy / dist - slip(vy, grip, c.m)));
        }
        let bite = ck.rim_r - dist;
        if bite > 1.0e-4 {
            let p = p2(self.slide + e.hook_z, y);
            let front = head.x + ck.rim_t + (y - head.y) * -c.a.y;
            let v = p2(self.slide_v, 0.0);
            let f = c.contact(hits, Hit::RimPickup, p, -DVec2::X, front - p.x, v, self.slide_inv, 0.15);
            self.load_slide -= f.x;
        } else if near > 0.0025 {
            c.hook = Hook::Free;
        }
    }
}

impl Pistol {
    pub(crate) fn magazine_forces(&mut self) {
        let Some(mag) = &mut self.mag else { return };
        let (f, m) = (D::Follower as usize, D::Mag as usize);
        let s = &*self.spec;
        let g = &s.magazine;
        let tube = Tube {
            at: self.k.q[m],
            v: self.k.v[m],
            inv: 1.0 / self.k.d[m],
            follower: self.k.q[f],
            follower_v: self.k.v[f],
            follower_inv: 1.0 / self.k.d[f],
        };
        let load = mag.stack(s, &self.col, &mut self.k.hits, &tube);
        let squeeze = self.k.q[f] - self.k.q[m] + g.follower_empty_rise;
        let spring = g.spring0 + g.rate * squeeze + 0.25 * (self.k.v[f] - self.k.v[m]);
        let rub = slip(self.k.v[f] - self.k.v[m], 0.5, self.k.d[f]);
        self.k.tau[f] += load.follower - spring - rub;
        self.k.tau[m] += load.mag + spring + rub;

        // Follower against the lips, and its shelf under the slide stop.
        let meff = 1.0 / (1.0 / self.k.d[f] + 1.0 / self.k.d[m]);
        let top = at_x(0.0, self.col.lip + self.col.down * self.k.q[f]);
        let n = self.k.hits.press(Hit::Follower, -squeeze, self.k.v[m] - self.k.v[f], meff, top);
        self.k.tau[f] += n;
        self.k.tau[m] -= n;
        let st = &s.slide_stop;
        let shelf0 = self.col.lip - self.col.n * s.cartridge.rim_r;
        let slope = self.col.a.y / self.col.a.x;
        let y = shelf0.y + (st.tab_z - shelf0.x) * slope + g.stop_shelf + (self.col.down.y - self.col.down.x * slope) * self.k.q[f];
        let gear = self.col.down.y - self.col.down.x * slope;
        let arm = st.pivot.z - st.tab_z;
        let stop = D::Stop as usize;
        let tab = st.tab_y + arm * self.k.q[stop];
        if self.k.q[m] < 0.004 {
            let rate = gear * self.k.v[f] - arm * self.k.v[stop];
            let meff = 1.0 / (gear * gear / self.k.d[f] + arm * arm / self.k.d[stop]);
            let n = self.k.hits.press(Hit::FollowerStop, y - tab, rate, meff, DVec3::new(st.tab_x, tab, st.tab_z));
            self.k.tau[stop] += n * arm;
            self.k.tau[f] -= n * gear;
        }
    }

    pub(crate) fn feeding(&mut self) {
        let spec = self.spec.clone();
        let s = &*spec;
        let col = self.col.clone();
        let (barrel, bore) = self.barrel_pose();
        let i = |d: D| d as usize;
        let mut w = Works {
            s,
            slide: self.k.q[i(D::Slide)],
            slide_v: self.k.v[i(D::Slide)],
            slide_inv: self.k.inv(D::Slide),
            barrel,
            bore,
            barrel_v: self.k.v[i(D::Barrel)],
            barrel_inv: self.k.inv(D::Barrel),
            rise: self.rise,
            swing: self.swing,
            claw: self.k.q[i(D::Extractor)],
            claw_v: self.k.v[i(D::Extractor)],
            load_slide: 0.0,
            load_barrel: 0.0,
            load_claw: 0.0,
        };
        let hits = &mut self.k.hits;
        if let Some(m) = &mut self.mag {
            let at = self.k.q[i(D::Mag)];
            if m.n > 0 && at < 0.02 {
                let top = &mut m.rounds[m.n - 1];
                w.breech(hits, top);
                w.chamber(hits, top);
                if m.top_free(s, &col, at) {
                    if let Some(slot) = self.loose.iter_mut().find(|c| c.is_none()) {
                        let mut c = m.rounds[m.n - 1];
                        m.n -= 1;
                        c.x = 0.0;
                        let v = c.v.length();
                        hits.emit(Hit::RoundStripped, 0.5 * c.m * v * v, v, at_x(0.0, c.c));
                        *slot = Some(c);
                    }
                }
            }
        }
        for c in self.loose.iter_mut().flatten().filter(|c| c.fly.is_none()) {
            w.breech(hits, c);
            w.chamber(hits, c);
            w.extractor(hits, c);
            let Some(m) = &mut self.mag else { continue };
            if c.head().x > -0.004 {
                continue;
            }
            if m.n > 0 {
                pair(s, hits, &mut m.rounds[m.n - 1], c, col.down, (0.0, 0.0));
            } else {
                // Riding over the bare follower.
                let line = col.lip + col.down * self.k.q[i(D::Follower)] - col.n * s.cartridge.rim_r;
                let vf = col.down * self.k.v[i(D::Follower)];
                let inv = 1.0 / self.k.d[i(D::Follower)];
                for t in [0.0008, 0.0172] {
                    let p = c.at(t, -hull(&s.cartridge, c.round.spent, t));
                    let along = (p - line).dot(col.a);
                    if along > -0.002 && along < 0.028 {
                        let f = c.contact(hits, Hit::RoundRattle, p, col.n, (line - p).dot(col.n), vf, inv, 0.14);
                        self.k.tau[i(D::Follower)] -= f.dot(col.down);
                    }
                }
            }
        }
        let (ls, lb, lc) = (w.load_slide, w.load_barrel, w.load_claw);
        self.k.tau[i(D::Slide)] += ls;
        self.k.tau[i(D::Barrel)] += lb;
        let e = &s.extractor;
        let (x, v) = (self.k.q[i(D::Extractor)], self.k.v[i(D::Extractor)]);
        let at = DVec3::new(e.x_free, e.y, self.k.q[i(D::Slide)]);
        let rest = self.k.hits.press(Hit::ExtractorRest, -x, -v, e.eff_mass, at) - self.k.hits.press(Hit::ExtractorRest, x - e.max, v, e.eff_mass, at);
        self.k.tau[i(D::Extractor)] += lc - e.spring0 - e.rate * x - slip(v, 1.0, e.eff_mass) + rest;

        // The fixed ejector ends the plane part of a round's life.
        let tip = s.ejector.tip;
        let bolt = self.k.q[i(D::Slide)];
        for c in self.loose.iter_mut().flatten().filter(|c| c.fly.is_none()) {
            let h = c.head();
            let face = h.x + (tip.y - h.y) * -c.a.y;
            let leaving = c.hook == Hook::Under && face < tip.z && (h.x - bolt).abs() < 0.003;
            let adrift = c.hook == Hook::Free && self.mag.is_none() && h.y < -0.012;
            if leaving || adrift {
                c.take_off();
            }
        }
    }

    pub(crate) fn shoot(&mut self, inp: &Inputs, out: &mut Output) {
        let Some(mut shot) = self.shot else { return };
        let s = self.spec.clone();
        let (b, bv) = (self.k.q[D::Barrel as usize], self.k.v[D::Barrel as usize]);
        let was = shot.in_bore();
        let push = shot.step(&s, b, bv);
        let slot = self.loose.iter_mut().flatten().find(|c| c.fly.is_none() && c.head().x > self.k.q[D::Slide as usize] - 0.001);
        let mut hold = 0.0;
        if let Some(c) = slot {
            if !c.round.spent && push.breech > 0.0 {
                c.round.spent = true;
                c.round.heat = 1.0;
                c.weigh(&s.cartridge);
            }
            // Pressure keeps the light case seated on the breech face.
            hold = push.breech.min(300.0);
            c.push(c.head(), p2(-hold, 0.0));
        }
        self.k.tau[D::Slide as usize] -= push.breech - hold;
        self.k.tau[D::Barrel as usize] += push.barrel;
        self.k.ext.0.z += push.barrel - push.breech;
        // Rifling turns the bullet clockwise seen from behind, and the gun the other way.
        self.k.ext.1.z -= 8.1e-8 * std::f64::consts::TAU / 0.25 * push.bullet / s.cartridge.bullet_mass;
        if was {
            shot.v -= self.k.felt.0.z * crate::events::H;
            // The bore carries the bullet along sideways.
            let p = DVec3::Z * (s.cartridge.bullet_base + shot.z);
            let w = self.k.ang;
            let a = self.k.felt.0 + self.k.felt.1.cross(p) + w.cross(w.cross(p)) + 2.0 * w.cross(DVec3::Z * shot.v);
            self.k.external(p, DVec3::new(a.x, a.y, 0.0) * -s.cartridge.bullet_mass);
        }
        if push.left {
            let (o, a) = self.barrel_pose();
            let pos = at_x(0.0, o + a * s.barrel.length);
            let dir = at_x(0.0, a);
            out.muzzle = Some(Muzzle {
                dt: self.k.hits.now,
                pos,
                dir,
                vel: inp.lin + inp.ang.cross(pos) + dir * shot.v,
                spin: std::f64::consts::TAU * shot.v / 0.25,
                bullet_mass: s.cartridge.bullet_mass,
                gas_mass: shot.charge(),
                gas_pressure: shot.pressure,
                gas_temperature: s.ballistics.gas_temperature,
                gas_momentum: shot.gas_momentum(&s),
                peak_pressure: shot.peak,
                barrel_time: shot.time,
            });
        }
        self.shot = if shot.done(&s) { None } else { Some(shot) };
    }

    /// The slide holds a round's rim behind its claw.
    pub fn extractor_holds(&self) -> bool {
        self.loose.iter().flatten().any(|c| c.hook == Hook::Under)
    }
}
