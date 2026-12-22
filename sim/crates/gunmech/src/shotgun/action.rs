//! Fore-end, carrier, locking block, bolt, fire control, action lock, lifter and the two shell latches.

use super::{Shotgun, D};
use crate::action::{sweep, Face};
use crate::cart::{at_x, p2, slip, turn, zy, Cart};
use crate::core::{beside, bristle, Coord, Side};
use crate::events::Hit;
use crate::shot::{prime, Shot, Striker};
use glam::{DVec2, DVec3};

/// A cam's height and slope at `x`: 0 before `from`, `rise` past `to`.
fn cam(x: f64, from: f64, to: f64, rise: f64) -> (f64, f64) {
    let u = (x - from) / (to - from);
    (rise * u.clamp(0.0, 1.0), if (0.0..1.0).contains(&u) { rise / (to - from) } else { 0.0 })
}

impl Shotgun {
    pub(super) fn action(&mut self) {
        let s = self.spec.clone();
        let k = &mut self.k;
        let (f, fv) = k.get(D::Forend);
        let (c, cv) = k.get(D::Carrier);
        let (b, bv) = k.get(D::Bolt);
        let (l, lv) = k.get(D::Block);
        let (fe, lock) = (&s.forend, &s.lock);
        let bars = DVec3::new(0.0, s.carrier.com.y, s.carrier.z_front + f);

        let held = bristle(&mut self.tube_grip, fv, fe.friction, fe.mass);
        k.add(D::Forend, -held);
        k.stop(Hit::ForendFront, f, (D::Forend, -1.0), DVec3::new(0.0, s.tube.y, 0.012));
        k.stop(Hit::ForendRear, -fe.travel - f, (D::Forend, 1.0), DVec3::new(0.0, s.tube.y, 0.012));
        k.between(Hit::ForendCarrier, c - f - fe.slack, (D::Carrier, -1.0), (D::Forend, 1.0), bars);
        k.between(Hit::ForendCarrier, f - fe.slack - c, (D::Carrier, 1.0), (D::Forend, -1.0), bars);
        k.add(D::Carrier, -slip(cv, s.carrier.friction, s.carrier.mass));

        // The carrier's lug draws the block down and pushes it up again, then takes the bolt along.
        let back = b - c;
        let (down, slope) = cam(back, lock.start, lock.end, -lock.drop);
        let at = DVec3::new(0.0, l, lock.z + b);
        let [i, j, m] = [D::Block, D::Bolt, D::Carrier].map(Coord::at);
        let n = k.among(Hit::LockCam, l - down - lock.slack, [(i, -1.0), (j, slope), (m, -slope)], at)
            + k.among(Hit::LockCam, down - lock.slack - l, [(i, 1.0), (j, -slope), (m, slope)], at);
        let rub = slip(cv - bv, lock.mu * n, 0.05);
        k.add(D::Carrier, -rub);
        k.add(D::Bolt, rub);
        k.between(Hit::CarrierBolt, back - lock.stop, (D::Bolt, -1.0), (D::Carrier, 1.0), at);
        k.between(Hit::CarrierBolt, -back, (D::Bolt, 1.0), (D::Carrier, -1.0), at);

        // Up in the barrel's notch the block holds the bolt. Behind it the block runs under a rail.
        self.sides.lugs = match self.sides.lugs {
            Side::Behind if l < -lock.bite => Side::Past,
            Side::Past if l > 1.0e-4 - lock.bite && b > -lock.free => Side::Behind,
            side => side,
        };
        if self.sides.lugs == Side::Behind {
            let pen = -lock.gap - b;
            // Steel this short hardly gives, so once the block bears the breech force goes straight through it.
            self.through_lugs = (pen / 2.0e-5).clamp(0.0, 1.0);
            let n = k.stop(Hit::BoltLugs, pen, (D::Bolt, 1.0), at) + self.through_lugs * self.breech;
            let grip = bristle(&mut self.lock_grip, lv, lock.mu * n, lock.mass);
            k.add(D::Block, -grip);
        } else {
            self.lock_grip = 0.0;
            self.through_lugs = 0.0;
            if b < -lock.free {
                let n = k.stop(Hit::BoltGuide, l + lock.bite, (D::Block, -1.0), at);
                k.add(D::Bolt, -slip(bv, 0.1 * n, 0.05));
            }
        }
        k.stop(Hit::LockSeat, l - 1.0e-4, (D::Block, -1.0), at);
        k.stop(Hit::LockSeat, -lock.drop - 3.0e-4 - l, (D::Block, 1.0), at);
        k.stop(Hit::BoltHome, b - s.bolt.home, (D::Bolt, -1.0), DVec3::Z * b);

        let hm = &s.hammer;
        let face = Face { pivot: hm.pivot, offset: hm.face_offset, length: hm.length, strike_r: hm.strike_r };
        let on_bolt = sweep(k, &face, turn(k.q[D::Hammer.at()]), D::Hammer, D::Bolt, s.bolt.z_rear + b, s.bolt.belly);
        let on_carrier = sweep(k, &face, turn(k.q[D::Hammer.at()]), D::Hammer, D::Carrier, s.carrier.z_rear + c, s.carrier.belly);
        k.add(D::Bolt, -slip(bv, s.bolt.friction + s.bolt.friction_mu * on_bolt, s.bolt.mass));
        k.add(D::Carrier, -slip(cv, s.bolt.friction_mu * on_carrier, s.carrier.mass));

        self.firing_pin();
        self.latch_springs();
    }

    /// A pin through the bolt. The block's shoulder keeps it back until the bolt is locked.
    fn firing_pin(&mut self) {
        let s = self.spec.clone();
        let fp = &s.firing_pin;
        let k = &mut self.k;
        let (z, v) = k.get(D::Pin);
        let (b, _) = k.get(D::Bolt);
        let (l, _) = k.get(D::Block);
        let at = DVec3::Z * z;
        let out = z - b;
        let spring = fp.spring0 + fp.rate * (out + fp.rest);
        k.add(D::Pin, -spring);
        k.add(D::Bolt, spring);
        k.between(Hit::PinReturn, -fp.rest - out, (D::Pin, 1.0), (D::Bolt, -1.0), at);
        let (reach, slope) = cam(l, -0.0021, -0.0005, fp.travel + fp.blocked);
        k.among(Hit::PinReturn, out - reach + fp.blocked, [(D::Pin.at(), -1.0), (D::Bolt.at(), 1.0), (D::Block.at(), slope)], at);

        let hm = &s.hammer;
        let (h, _) = k.get(D::Hammer);
        let fwd = turn(h);
        let r = fwd.perp() * hm.strike_r - fwd * hm.face_offset;
        let p = zy(hm.pivot) + r;
        if p.y > s.bolt.belly {
            k.between(Hit::HammerPin, p.x - (z - fp.length), (D::Hammer, r.y), (D::Pin, 1.0), at_x(0.0, p));
        }
        let pin = Striker { tip: z, v, mass: fp.mass };
        for c in self.loose.iter_mut().flatten() {
            let head = c.head();
            if c.fly.is_some() || head.y.abs() > 0.002 || (head.x - b).abs() > 0.004 {
                continue;
            }
            let (f, lit) = prime(&s.ballistics, c, &mut self.k.hits, &pin);
            self.k.tau[D::Pin.at()] -= f;
            if lit && self.shot.is_none() {
                self.shot = Some(Shot::new(&s.ballistics, &s.cartridge, &mut self.k.rng));
            }
        }
    }

    pub(super) fn fire_control(&mut self) {
        let s = self.spec.clone();
        let k = &mut self.k;
        let (h, hv) = k.get(D::Hammer);
        let (e, ev) = k.get(D::Sear);
        let (t, tv) = k.get(D::Trigger);
        let (d, dv) = k.get(D::Disc);
        let (a, av) = k.get(D::ActionLock);
        let (f, fv) = k.get(D::Forend);
        let (hm, sr, tr, dc, al) = (&s.hammer, &s.sear, &s.trigger, &s.disconnector, &s.action_lock);

        k.add(D::Hammer, -hm.torque0 - hm.rate * h - slip(hv, hm.friction, hm.inertia));
        k.stop(Hit::HammerStop, (h - hm.max) * hm.length, (D::Hammer, -hm.length), hm.pivot);

        // Sear nose in the hammer's notch, or riding on its rim.
        k.add(D::Sear, -sr.spring0 - sr.spring_rate * e);
        k.stop(Hit::SearTab, (e - sr.max) * sr.tab_r, (D::Sear, -sr.tab_r), sr.pivot);
        let nose = sr.nose_r * e;
        let notch = hm.pivot + DVec3::new(0.0, -0.7 * hm.hook_r, -0.7 * hm.hook_r);
        self.sides.full = match self.sides.full {
            Side::Past if h >= hm.cock && nose < hm.hook_depth => Side::Behind,
            Side::Behind if nose >= hm.hook_depth => {
                if h < hm.cock + 0.01 {
                    k.hits.emit(Hit::SearBreak, 0.02, (sr.nose_r * ev).abs(), notch);
                }
                Side::Past
            }
            side => side,
        };
        let floor = if self.sides.full == Side::Behind {
            let n = k.stop(Hit::HammerCock, (hm.cock - h) * hm.hook_r, (D::Hammer, hm.hook_r), notch);
            let grip = bristle(&mut self.sear_grip, ev * sr.nose_r, sr.mu * n, sr.inertia / (sr.nose_r * sr.nose_r));
            k.add(D::Sear, -grip * sr.nose_r);
            0.0
        } else {
            self.sear_grip = 0.0;
            if h < hm.cock { hm.hook_depth + 5.0e-5 } else { 0.0 }
        };
        let n = k.stop(Hit::HammerCock, floor - nose, (D::Sear, sr.nose_r), notch);
        k.add(D::Hammer, -slip(hv, 0.12 * n * hm.hook_r, hm.inertia));

        k.add(D::Trigger, -tr.spring0 - tr.spring_rate * t - slip(tv, tr.friction, tr.inertia));
        k.stop(Hit::TriggerReturn, -t * tr.pad_r, (D::Trigger, tr.pad_r), tr.pivot);
        k.stop(Hit::TriggerStop, (t - tr.max) * tr.pad_r, (D::Trigger, -tr.pad_r), tr.pivot);

        // The link pushes the sear's tab, unless the lowered action lock holds it aside.
        let link = tr.pivot + DVec3::new(0.0, tr.bar_r, 0.02);
        k.add(D::Disc, -dc.spring - slip(dv, 0.1, dc.mass));
        k.stop(Hit::Disconnect, -d, (D::Disc, 1.0), link);
        k.stop(Hit::Disconnect, d - dc.max, (D::Disc, -1.0), link);
        let ahead = tr.bar_r * t - dc.gap - sr.tab_r * e;
        let over = dc.overlap - d;
        self.sides.tab = beside(self.sides.tab, ahead, over, 1.0e-4);
        if self.sides.tab == Side::Behind {
            k.between(Hit::SearTab, ahead, (D::Trigger, -tr.bar_r), (D::Sear, sr.tab_r), link);
        } else {
            k.stop(Hit::SearTab, over, (D::Disc, 1.0), link);
        }

        // Action lock: up behind the left bar by its spring, down by the hammer's last quarter or by the button.
        let front = DVec3::new(al.x, al.pivot.y + a, al.z);
        k.add(D::ActionLock, al.spring - slip(av, 0.3, al.mass));
        k.stop(Hit::ActionLock, a, (D::ActionLock, -1.0), front);
        k.stop(Hit::ActionFree, -al.lift - 6.0e-4 - a, (D::ActionLock, 1.0), front);
        let (low, slope) = cam(-h, -al.free, -al.down, al.lift);
        k.between(Hit::ActionFree, a + low, (D::ActionLock, -1.0), (D::Hammer, slope), front);
        let (aside, slope) = cam(-a, 6.0e-4, al.over - 2.0e-4, dc.off);
        k.between(Hit::Disconnect, aside - d, (D::Disc, 1.0), (D::ActionLock, slope), link);
        self.sides.bar = match self.sides.bar {
            Side::Behind if a <= -al.over => Side::Past,
            Side::Past if a > -al.over && f > -0.5 * al.play => Side::Behind,
            side => side,
        };
        if self.sides.bar == Side::Behind {
            let n = k.stop(Hit::ActionLock, -al.play - f, (D::Forend, 1.0), front);
            k.add(D::ActionLock, -slip(av, al.mu * n, al.mass));
        } else {
            let n = k.stop(Hit::ActionLock, a + al.over, (D::ActionLock, -1.0), front);
            k.add(D::Forend, -slip(fv, 0.12 * n, 0.1));
        }

        // Safety: a button across the guard with a detent at each end, over the tail of the trigger.
        let sf = &s.safety;
        let (x, xv) = k.get(D::Safety);
        k.add(D::Safety, -sf.detent * libm::sin(std::f64::consts::TAU * x / sf.travel) - slip(xv, 1.0, sf.mass));
        k.stop(Hit::Safety, -x, (D::Safety, 1.0), sf.at);
        k.stop(Hit::Safety, x - sf.travel, (D::Safety, -1.0), sf.at);
        if x < sf.free {
            if t < 2.0 * sf.play {
                k.stop(Hit::Safety, (t - sf.play) * tr.pad_r, (D::Trigger, -tr.pad_r), sf.at);
            } else {
                k.stop(Hit::Safety, sf.free - x, (D::Safety, 1.0), sf.at);
            }
        }
    }

    /// The rail on the right bar passes under the lifter's dog on the way back, and on the way forward it lifts it.
    pub(super) fn lifter_works(&mut self) {
        let s = self.spec.clone();
        let (lf, dg, rail) = (&s.lifter, &s.dog, &s.rail);
        let (th, thv) = self.k.get(D::Lifter);
        let (fold, foldv) = self.k.get(D::Dog);
        let (f, fv) = self.k.get(D::Forend);
        let q = self.dog_pivot(th);
        let k = &mut self.k;
        let arm = lf.front - lf.pivot.z;
        let tip = DVec3::new(0.0, lf.trough, lf.front);
        k.add(D::Lifter, -lf.torque0 - lf.rate * th - slip(thv, lf.friction, lf.inertia));
        k.stop(Hit::LifterDown, -th * arm, (D::Lifter, arm), tip);
        k.stop(Hit::LifterUp, (th - lf.max) * arm, (D::Lifter, -arm), tip);
        let spring = dg.torque0 + dg.rate * fold;
        k.add(D::Dog, -spring - slip(foldv, dg.friction, dg.inertia));
        k.stop(Hit::LifterDog, -fold * dg.length, (D::Dog, dg.length), at_x(rail.x, q));
        k.stop(Hit::LifterDog, (fold - dg.max) * dg.length, (D::Dog, -dg.length), at_x(rail.x, q));

        let hang = turn(th - fold + dg.lean).rotate(-DVec2::Y) * dg.length;
        let p = q + hang;
        // The rail's outline over the foot of its ramp, from front to rear.
        let line = [p2(rail.foot, rail.low - 0.006), p2(rail.foot, rail.low), p2(rail.top, rail.high), p2(rail.tail, rail.high), p2(rail.end, rail.low), p2(rail.end, rail.low - 0.006)];
        let mut best = (f64::MAX, DVec2::Y);
        for w in line.windows(2) {
            let (a, b) = (w[0] + DVec2::X * f, w[1] + DVec2::X * f);
            let e = (b - a).normalize();
            let u = (p - a).dot(e).clamp(0.0, (b - a).length());
            let off = p - (a + e * u);
            let out = -e.perp();
            let far = off.length();
            let (gap, n) = if off.dot(out) < 0.0 || far < 1.0e-9 { (off.dot(out).min(0.0) - if u > 0.0 && u < (b - a).length() { 0.0 } else { far }, out) } else { (far, off / far) };
            // Inside, the nearest side counts; outside, the nearest point.
            if gap.abs() < best.0.abs() {
                best = (gap, n);
            }
        }
        let (gap, n) = best;
        let pen = dg.tip_r - gap;
        if pen > 0.0 && pen < 0.004 {
            let on_lifter = (p - zy(lf.pivot)).perp_dot(n);
            let on_dog = -hang.perp_dot(n);
            let press = k.among(Hit::LifterDog, pen, [(D::Lifter.at(), on_lifter), (D::Dog.at(), on_dog), (D::Forend.at(), -n.x)], at_x(rail.x, p));
            let t = -n.perp();
            let slide = (hang.perp() * (thv - foldv) + (q - zy(lf.pivot)).perp() * thv - DVec2::X * fv).dot(t);
            let rub = -slip(slide, dg.mu * press, 0.004);
            k.add(D::Lifter, rub * (p - zy(lf.pivot)).perp_dot(t));
            k.add(D::Dog, -rub * hang.perp_dot(t));
            k.add(D::Forend, -rub * t.x);
        }
    }

    /// Springs of the shell latch and the shell stop, and the cams on the bars that push them aside.
    fn latch_springs(&mut self) {
        let s = self.spec.clone();
        let k = &mut self.k;
        let (f, fv) = k.get(D::Forend);
        for (l, d) in [(&s.latch, D::Latch), (&s.stop, D::Stop)] {
            let (x, v) = k.get(d);
            let at = DVec3::new(l.x_free, s.tube.y, l.z);
            k.add(d, -l.spring0 - l.rate * x - slip(v, 0.4, l.mass));
            k.stop(Hit::LatchSnap, -x, (d, 1.0), at);
            k.stop(Hit::LatchSnap, x - l.max, (d, -1.0), at);
            let (want, slope) = cam(-f, l.shut_at, l.open_at, l.open);
            let n = k.between(Hit::LatchSnap, want - x, (d, 1.0), (D::Forend, slope), at);
            k.add(D::Forend, -slip(fv, 0.12 * n, 0.1));
        }
    }

    /// Both latches against the rim or the side of a shell in the mouth of the tube.
    pub(super) fn hold_shell(&mut self, c: &mut Cart) {
        let s = self.spec.clone();
        let ck = &s.cartridge;
        for (i, (l, d)) in [(&s.latch, D::Latch), (&s.stop, D::Stop)].into_iter().enumerate() {
            let (x, v) = self.k.get(d);
            let front = l.z;
            let head = c.head();
            let ahead = head.x - front;
            let long = c.len(ck);
            if ahead > 0.004 || ahead < -long - 0.003 {
                if self.sides.held[i] == Some(c.tag) {
                    self.sides.held[i] = None;
                }
                continue;
            }
            // How far aside the shell pushes the hook, where its axis passes it.
            let axis = c.at(((front - head.x) / c.a.x).max(0.0), 0.0).y;
            let dy = (axis - s.tube.y).abs() - l.half_width;
            let reach = |r: f64| (r * r - dy.max(0.0).powi(2)).max(0.0).sqrt() - l.x_free.abs();
            let (rim, body) = (reach(ck.rim_r), reach(ck.body_r).max(0.0));
            let at = DVec3::new(l.x_free, axis.clamp(s.tube.y - l.half_width, s.tube.y + l.half_width), front);
            let spot = super::feed::LATCH + 4 * i as u32;
            let mine = self.sides.held[i] == Some(c.tag);
            if mine && x >= rim {
                self.sides.held[i] = None;
            } else if !mine && ahead >= 0.0 && x < rim {
                self.sides.held[i] = Some(c.tag);
            }
            if self.sides.held[i] == Some(c.tag) {
                let p = zy(at) - DVec2::Y * c.leading_edge(l.half_width);
                c.contact(&mut self.k.hits, spot, Hit::ShellLatch, p, DVec2::X, front - c.at(0.0, -c.leading_edge(l.half_width)).x, DVec2::ZERO, 0.0, 0.15);
                continue;
            }
            if ahead >= 0.0 || rim <= 0.0 {
                continue;
            }
            // Over the rim, up the bevel behind the hook, or along the side.
            let edge = -(l.thick + ck.rim_t);
            let u = ((ahead - edge) / l.bevel + 1.0).clamp(0.0, 1.0);
            if ahead < -long {
                continue;
            }
            let want = body + (rim - body) * u;
            let slope = if u > 0.0 && u < 1.0 { (rim - body) / l.bevel } else { 0.0 };
            let inv = self.k.inv(d) + slope * slope / c.m;
            let rate = slope * c.v.x - v;
            let n = self.k.hits.press_shared(c.key(spot + 1), Hit::ShellLatch, want - x, rate, c.v.x, 1.0 / inv, at);
            self.k.add(d, n);
            c.push(zy(at), p2(-n * slope - slip(c.v.x, 0.15 * n, c.m), 0.0));
        }
    }
}
