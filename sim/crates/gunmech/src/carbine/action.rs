//! Gas system, carrier group, buffer, fire control, charging handle, port cover and catches.

use super::{Carbine, D};
use crate::action::{latch, sweep, Face};
use crate::cart::{at_x, slip, turn, zy};
use crate::core::{bristle, Coord, Side};
use crate::events::{Hit, H};
use crate::shot::{prime, Shot, Striker};
use glam::DVec3;

/// Choked flow of a gas from stagnation pressure `p` against `back`, as a share of the choked rate.
fn choke(back: f64, p: f64) -> f64 {
    let r = ((back / p - 0.55) / 0.45).max(0.0);
    (1.0 - r * r).max(0.0).sqrt()
}

impl Carbine {
    /// Pressure over the piston and the volume it fills.
    pub(super) fn over_piston(&self) -> (f64, f64) {
        let g = &self.spec.gas;
        let volume = g.volume - g.area * self.k.q[D::Piston.at()].min(0.0);
        ((g.gamma - 1.0) * self.gas / volume, volume)
    }

    /// Gas from the bore through the port onto the piston, and out of the vent it uncovers.
    pub(super) fn gas_system(&mut self) {
        let s = self.spec.clone();
        let (g, ps) = (&s.gas, &s.piston);
        let (x, v) = self.k.get(D::Piston);
        let bore = match &self.shot {
            Some(shot) if shot.passed(&s.cartridge, g.port_z) => shot.pressure * g.spread,
            _ => 0.0,
        };
        let front = DVec3::new(0.0, g.y, g.port_z);
        if bore > 0.0 || self.gas > 0.0 {
            let (p, _) = self.over_piston();
            let heat = g.specific * g.temperature;
            let e = (g.gamma + 1.0) / (2.0 * (g.gamma - 1.0));
            // Enthalpy that a unit of pressure drives through a unit of area.
            let rate = g.flow * g.gamma.sqrt() * libm::pow(2.0 / (g.gamma + 1.0), e) * heat.sqrt() * g.gamma / (g.gamma - 1.0);
            let port = if bore > p { bore * choke(p, bore) } else { -p * choke(bore, p.max(1.0)) };
            let open = ((-x - g.vent) / 0.0012).clamp(0.0, 1.0);
            let vent = p * choke(1.0e5, p + 1.0e5) * open;
            self.k.add(D::Piston, -p * g.area);
            let flow = rate * (port * g.port_area - vent * g.vent_area) + p * g.area * v - g.loss * self.gas;
            self.gas = (self.gas + flow * H).max(0.0);
            if open > 0.0 && self.gas > 1.0e-3 {
                self.k.hits.emit(Hit::GasVent, self.gas, 0.0, front - DVec3::Z * g.vent);
            }
        }
        self.k.add(D::Piston, ps.spring0 - ps.rate * x - slip(v, 0.8, ps.mass));
        self.k.stop(Hit::PistonHome, x, (D::Piston, -1.0), front);
        self.k.stop(Hit::PistonRear, -ps.travel - x, (D::Piston, 1.0), front);
        let (c, _) = self.k.get(D::Carrier);
        self.k.between(Hit::PistonCarrier, c - x - ps.gap, (D::Piston, 1.0), (D::Carrier, -1.0), DVec3::new(0.0, g.y, ps.z_rear));
    }

    pub(super) fn action(&mut self) {
        let s = self.spec.clone();
        let k = &mut self.k;
        let (c, cv) = k.get(D::Carrier);
        let (b, _) = k.get(D::Bolt);
        let (t, tv) = k.get(D::Turn);
        let (bolt, cam) = (&s.bolt, &s.cam);
        let head = DVec3::Z * b;

        // The cam pin sits in the bolt and runs in a slot of the carrier: straight, then helical, then its end.
        let back = b - c;
        let along = (back - cam.start) / (cam.end - cam.start);
        let want = bolt.turn * along.clamp(0.0, 1.0);
        let slope = if (0.0..1.0).contains(&along) { bolt.turn / (cam.end - cam.start) * cam.r } else { 0.0 };
        let pin = DVec3::new(0.0, cam.r, b - 0.045);
        let [i, j, l] = [D::Turn, D::Bolt, D::Carrier].map(Coord::at);
        let n = k.among(Hit::CamPin, (want - cam.slack - t) * cam.r, [(i, cam.r), (j, -slope), (l, slope)], pin)
            - k.among(Hit::CamPin, (t - want - cam.slack) * cam.r, [(i, -cam.r), (j, slope), (l, -slope)], pin);
        let rub = slip(cv - k.v[j], bolt.mu * n.abs(), 0.04);
        k.add(D::Carrier, -rub);
        k.add(D::Bolt, rub);
        k.between(Hit::CarrierBolt, back - cam.stop, (D::Bolt, -1.0), (D::Carrier, 1.0), pin);
        k.between(Hit::CarrierBolt, -back, (D::Bolt, 1.0), (D::Carrier, -1.0), DVec3::Z * (c - 0.066));

        // Lugs: turned in they hold the bolt, turned out they pass between those of the barrel.
        self.sides.lugs = match self.sides.lugs {
            Side::Behind if t > bolt.turn - bolt.bite => {
                k.hits.emit(Hit::BoltTurn, 0.5 * bolt.inertia * tv * tv, (tv * cam.r).abs(), head);
                Side::Past
            }
            Side::Past if t < bolt.turn - bolt.bite - 0.01 && b > -bolt.free => Side::Behind,
            side => side,
        };
        if self.sides.lugs == Side::Behind {
            let pen = -bolt.lug_gap - b;
            // Steel this short hardly gives, so once the lugs bear the breech force goes straight through them.
            self.through_lugs = (pen / 2.0e-5).clamp(0.0, 1.0);
            let n = k.stop(Hit::BoltLugs, pen, (D::Bolt, 1.0), head) + self.through_lugs * self.breech;
            let r = 0.008;
            let grip = bristle(&mut self.lug_grip, tv * r, bolt.mu * n, bolt.inertia / (r * r));
            k.add(D::Turn, -grip * r);
        } else {
            self.lug_grip = 0.0;
            self.through_lugs = 0.0;
            if b < -bolt.free {
                // Away from the barrel the cam pin's head runs in a groove of the receiver.
                let n = k.stop(Hit::BoltGuide, (bolt.turn - 0.02 - t) * cam.r, (D::Turn, cam.r), pin);
                k.add(D::Bolt, -slip(k.v[j], 0.1 * n, 0.05));
            }
        }
        k.stop(Hit::BoltTurn, -t * cam.r, (D::Turn, cam.r), pin);
        k.stop(Hit::BoltTurn, (t - bolt.turn - 0.012) * cam.r, (D::Turn, -cam.r), pin);
        k.stop(Hit::BoltHome, b - bolt.home, (D::Bolt, -1.0), head);
        k.stop(Hit::CarrierHome, c, (D::Carrier, -1.0), DVec3::new(0.0, 0.011, s.chamber.ext_z));

        // Buffer, its loose weights and the spring behind it.
        let bf = &s.buffer;
        let (x, xv) = k.get(D::Buffer);
        let (w, _) = k.get(D::Weights);
        let face = DVec3::Z * (bf.z_front + x);
        let sp = &s.buffer_spring;
        k.add(D::Buffer, sp.force0 - sp.rate * x - sp.damping * xv - slip(xv, 0.6, bf.mass));
        k.between(Hit::BufferCarrier, x - c, (D::Carrier, 1.0), (D::Buffer, -1.0), face);
        k.stop(Hit::BufferCarrier, x - 0.0015, (D::Buffer, -1.0), face);
        k.stop(Hit::BufferRear, -bf.travel - x, (D::Buffer, 1.0), DVec3::Z * (bf.z_front - bf.travel - bf.length));
        let rub = slip(k.v[D::Weights.at()] - xv, bf.rub, bf.weights);
        k.add(D::Weights, -rub);
        k.add(D::Buffer, rub);
        k.between(Hit::BufferWeight, x - w, (D::Weights, 1.0), (D::Buffer, -1.0), face);
        k.between(Hit::BufferWeight, w - x - bf.slack, (D::Weights, -1.0), (D::Buffer, 1.0), face);

        let hm = &s.hammer;
        let face = Face { pivot: hm.pivot, offset: hm.face_offset, length: hm.length, strike_r: hm.strike_r };
        let load = sweep(k, &face, turn(k.q[D::Hammer.at()]), D::Hammer, D::Carrier, s.carrier.z_hammer + c, s.carrier.belly);
        let held = bristle(&mut self.rail_grip, cv, s.carrier.friction + s.carrier.friction_mu * load, s.carrier.mass);
        k.add(D::Carrier, -held);

        self.firing_pin();
        self.bolt_catch();
        latch(&mut self.k, &s.mag_catch, &s.magazine, D::MagCatch, self.mag.then_some(D::Mag), &mut self.sides.mag);
    }

    /// A free pin through the carrier and the bolt. Only its own mass takes it to the primer.
    fn firing_pin(&mut self) {
        let s = self.spec.clone();
        let fp = &s.firing_pin;
        let (z, v) = self.k.get(D::Pin);
        let (b, _) = self.k.get(D::Bolt);
        let (c, cv) = self.k.get(D::Carrier);
        let at = DVec3::Z * z;
        self.k.between(Hit::PinReturn, z - b - fp.travel, (D::Pin, -1.0), (D::Bolt, 1.0), at);
        self.k.between(Hit::PinReturn, c - fp.rest - z, (D::Pin, 1.0), (D::Carrier, -1.0), at);
        let drag = slip(v - cv, fp.drag, fp.mass);
        self.k.add(D::Pin, -drag);
        self.k.add(D::Carrier, drag);
        let hm = &s.hammer;
        let (h, _) = self.k.get(D::Hammer);
        let fwd = turn(h);
        let r = fwd.perp() * hm.strike_r - fwd * hm.face_offset;
        let p = zy(hm.pivot) + r;
        if p.y > s.carrier.belly {
            self.k.between(Hit::HammerPin, p.x - (z - fp.length), (D::Hammer, r.y), (D::Pin, 1.0), at_x(0.0, p));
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

    fn bolt_catch(&mut self) {
        let s = self.spec.clone();
        let bc = &s.bolt_catch;
        let k = &mut self.k;
        let (a, av) = k.get(D::Catch);
        let (b, bv) = k.get(D::Bolt);
        let at = DVec3::new(bc.x, bc.low + a, bc.z);
        k.add(D::Catch, -bc.spring - slip(av, 0.3, bc.mass));
        k.stop(Hit::CatchDown, -a, (D::Catch, 1.0), at);
        k.stop(Hit::CatchUp, a - bc.lift, (D::Catch, -1.0), at);
        // An empty follower comes up under its arm.
        if self.mag {
            let (f, _) = k.get(D::Follower);
            k.between(Hit::FollowerCatch, -bc.reach - f - a, (D::Catch, 1.0), (D::Follower, 1.0), at);
        }
        let front = b + s.bolt.lip;
        let (c, _) = k.get(D::Carrier);
        // The carrier runs lower over it than the bolt does.
        let under = if c + s.carrier.z_front > bc.z { s.carrier.belly } else { -s.bolt.lug_r };
        let over = bc.low + a - under;
        let behind = front < bc.z;
        self.sides.catch = match self.sides.catch {
            Side::Past if behind && over > 6.0e-4 => Side::Behind,
            Side::Behind if over <= 0.0 => Side::Past,
            side => side,
        };
        if self.sides.catch == Side::Behind {
            let n = k.between(Hit::BoltCatch, front - bc.z, (D::Bolt, -1.0), (D::Catch, 0.0), at);
            let grip = bristle(&mut self.catch_grip, av, bc.mu * n, bc.mass);
            k.add(D::Catch, -grip);
        } else {
            self.catch_grip = 0.0;
            if !behind {
                let n = k.stop(Hit::CatchUp, over, (D::Catch, -1.0), at);
                k.add(D::Bolt, -slip(bv, 0.12 * n, 0.05));
            }
        }
    }

    pub(super) fn fire_control(&mut self) {
        let s = self.spec.clone();
        let k = &mut self.k;
        let (h, hv) = k.get(D::Hammer);
        let (t, tv) = k.get(D::Trigger);
        let (d, dv) = k.get(D::Disc);
        let (hm, tr, dc) = (&s.hammer, &s.trigger, &s.disconnector);
        let nose_at = hm.pivot + DVec3::new(0.0, -0.93 * hm.hook_r, -0.37 * hm.hook_r);
        let hook_at = hm.pivot + DVec3::new(0.0, 0.012, -0.012);

        k.add(D::Hammer, -hm.torque0 - hm.rate * h - slip(hv, hm.friction, hm.inertia));
        k.stop(Hit::HammerStop, (h - hm.max) * hm.length, (D::Hammer, -hm.length), hm.pivot);

        // The trigger's own nose holds the hammer.
        let nose = tr.bar_r * t;
        self.sides.full = match self.sides.full {
            Side::Past if h >= hm.cock && nose < hm.hook_depth => Side::Behind,
            Side::Behind if nose >= hm.hook_depth => {
                if h < hm.cock + 0.01 {
                    k.hits.emit(Hit::SearBreak, 0.02, (tr.bar_r * tv).abs(), nose_at);
                }
                Side::Past
            }
            side => side,
        };
        if self.sides.full == Side::Behind {
            let n = k.stop(Hit::HammerCock, (hm.cock - h) * hm.hook_r, (D::Hammer, hm.hook_r), nose_at);
            let grip = bristle(&mut self.sear_grip, tv * tr.bar_r, s.sear.mu * n, tr.inertia / (tr.bar_r * tr.bar_r));
            k.add(D::Trigger, -grip * tr.bar_r);
        } else {
            self.sear_grip = 0.0;
            if h < hm.cock {
                // The round of the hammer keeps the nose out until its notch comes by.
                let n = k.stop(Hit::HammerCock, hm.hook_depth + s.sear.clear - nose, (D::Trigger, tr.bar_r), nose_at);
                k.add(D::Hammer, -slip(hv, 0.12 * n * hm.hook_r, hm.inertia));
            }
        }

        // Disconnector: rides on the trigger, its hook reaching for the second notch while that is pulled.
        let spring = dc.spring0 + dc.spring_rate * (t - d);
        k.add(D::Disc, spring - slip(dv - tv, 0.002, dc.inertia));
        k.add(D::Trigger, -spring + slip(dv - tv, 0.002, dc.inertia));
        k.between(Hit::DiscRest, (d - t) * dc.hook_r, (D::Trigger, dc.hook_r), (D::Disc, -dc.hook_r), tr.pivot);
        let reach = dc.hook_r * d - dc.gap;
        self.sides.disc = match self.sides.disc {
            Side::Past if h >= dc.catch => Side::Behind,
            Side::Behind if h < dc.catch && reach <= 0.0 => Side::Past,
            side => side,
        };
        if self.sides.disc == Side::Behind {
            if reach > 0.0 {
                let n = k.stop(Hit::HammerDisc, (dc.catch - h) * dc.hook_r, (D::Hammer, dc.hook_r), hook_at);
                k.add(D::Disc, -slip(dv, 0.12 * n * dc.hook_r, dc.inertia));
            }
        } else {
            let left = (dc.catch - h) / dc.bevel_turn;
            let (room, slope) = if left < 1.0 { (dc.bevel * left, -dc.bevel / dc.bevel_turn) } else { (dc.bevel, 0.0) };
            k.between(Hit::HammerDisc, reach - room, (D::Disc, -dc.hook_r), (D::Hammer, slope), hook_at);
        }

        k.add(D::Trigger, -tr.spring0 - tr.spring_rate * t - slip(tv, tr.friction, tr.inertia));
        k.stop(Hit::TriggerReturn, -t * tr.pad_r, (D::Trigger, tr.pad_r), tr.pivot);
        k.stop(Hit::TriggerStop, (t - tr.max) * tr.pad_r, (D::Trigger, -tr.pad_r), tr.pivot);

        // Safety drum: a detent with two rests, and its flat over the tail of the trigger.
        let sf = &s.safety;
        let (a, av) = k.get(D::Safety);
        k.add(D::Safety, -sf.detent * libm::sin(4.0 * a) - slip(av, 0.012, sf.inertia));
        k.stop(Hit::Safety, -a * sf.thumb_r, (D::Safety, sf.thumb_r), sf.pivot);
        k.stop(Hit::Safety, (a - sf.fire) * sf.thumb_r, (D::Safety, -sf.thumb_r), sf.pivot);
        if a < sf.free {
            if t < 2.0 * sf.play {
                k.stop(Hit::Safety, (t - sf.play) * tr.pad_r, (D::Trigger, -tr.pad_r), sf.pivot);
            } else {
                k.stop(Hit::Safety, (sf.free - a) * sf.thumb_r, (D::Safety, sf.thumb_r), sf.pivot);
            }
        }
    }

    pub(super) fn handle_and_cover(&mut self) {
        let s = self.spec.clone();
        let k = &mut self.k;
        let (c, _) = k.get(D::Carrier);
        let (z, v) = k.get(D::Handle);
        let (l, lv) = k.get(D::Latch);
        let h = &s.handle;
        let at = DVec3::new(0.0, h.y, h.z_grab + z);
        k.add(D::Handle, -slip(v, h.friction, h.mass));
        k.stop(Hit::HandleFront, z, (D::Handle, -1.0), at);
        k.stop(Hit::HandleRear, -h.travel - z, (D::Handle, 1.0), at);
        k.between(Hit::HandleCarrier, c - z - h.gap, (D::Handle, 1.0), (D::Carrier, -1.0), DVec3::new(0.0, h.y, -0.02 + z));
        let r = h.latch_arm;
        k.add(D::Latch, -h.latch_spring0 - h.latch_rate * l - slip(lv, 0.003, h.latch_inertia));
        k.stop(Hit::HandleLatch, -l * r, (D::Latch, r), at);
        k.stop(Hit::HandleLatch, (l - h.latch_max) * r, (D::Latch, -r), at);
        // Its hook over a tooth of the receiver. Coming home the bevel lifts it over.
        self.sides.handle = match self.sides.handle {
            Side::Behind if l > h.latch_free && z < 0.0 => Side::Past,
            Side::Past if z > -3.0e-4 && l < h.latch_free => Side::Behind,
            side => side,
        };
        if self.sides.handle == Side::Behind {
            k.stop(Hit::HandleLatch, -4.0e-4 - z, (D::Handle, 1.0), at);
        } else if z > -0.004 {
            let up = (z + 0.004) / 0.0012;
            let slope = if up < 1.0 { h.latch_free * r / 0.0012 } else { 0.0 };
            k.between(Hit::HandleLatch, (h.latch_free * up.min(1.0) - l) * r, (D::Latch, r), (D::Handle, -slope), at);
        }

        let cv = &s.cover;
        let (a, av) = k.get(D::Cover);
        let shut = a < cv.detent_turn;
        let hold = if shut { cv.detent * (a / 0.004).clamp(0.0, 1.0) } else { 0.0 };
        k.add(D::Cover, cv.torque0 + cv.rate * (cv.open - a) - hold - slip(av, 0.002, cv.inertia));
        k.stop(Hit::CoverLatch, -a * cv.height, (D::Cover, cv.height), cv.pivot);
        k.stop(Hit::CoverOpen, (a - cv.open) * cv.height, (D::Cover, -cv.height), cv.pivot);
        // The carrier's flank rides over the end of its latch.
        let run = cv.nudge_z1 - cv.nudge_z0;
        let u = (-c - cv.nudge_z0) / run;
        if u > 0.0 && a < cv.nudge {
            let slope = if u < 1.0 { cv.nudge / run * cv.height } else { 0.0 };
            k.between(Hit::CoverLatch, (cv.nudge * u.min(1.0) - a) * cv.height, (D::Cover, cv.height), (D::Carrier, slope), cv.pivot);
        }
    }
}
