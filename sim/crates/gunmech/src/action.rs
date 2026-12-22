//! Fire control, slide, barrel, slide stop and catches: the parts with one coordinate each.

use crate::cart::{p2, slip, turn, zy, at_x};
use crate::events::{Hit, H};
use crate::pistol::{cam, Pistol, Side, D};
use glam::DVec3;

/// Friction that truly holds: a stiff bristle that slides once `limit` is reached.
pub(crate) fn bristle(z: &mut f64, v: f64, limit: f64, meff: f64) -> f64 {
    let k = 0.02 * meff / (H * H);
    let c = 0.5 * (k * meff).sqrt();
    *z += v * H;
    let f = k * *z + c * v;
    let held = f.clamp(-limit, limit);
    if held != f {
        *z = (held - c * v) / k;
    }
    held
}

impl Pistol {
    #[inline(always)]
    pub(crate) fn inv(&self, d: D) -> f64 {
        1.0 / self.mob.d[d as usize]
    }

    #[inline(always)]
    fn add(&mut self, d: D, f: f64) {
        self.tau[d as usize] += f;
    }

    #[inline(always)]
    fn get(&self, d: D) -> (f64, f64) {
        (self.q[d as usize], self.v[d as usize])
    }

    /// Contact between two coordinates. `ja`, `jb` say how the gap opens with each.
    #[inline]
    fn between(&mut self, hit: Hit, pen: f64, a: (D, f64), b: (D, f64), pos: DVec3) -> f64 {
        let open = self.v[a.0 as usize] * a.1 + self.v[b.0 as usize] * b.1;
        let meff = 1.0 / (a.1 * a.1 * self.inv(a.0) + b.1 * b.1 * self.inv(b.0));
        let n = self.hits.press(hit, pen, -open, meff, pos);
        self.add(a.0, n * a.1);
        self.add(b.0, n * b.1);
        n
    }

    /// Contact between a coordinate and the frame.
    #[inline]
    fn stop(&mut self, hit: Hit, pen: f64, a: (D, f64), pos: DVec3) -> f64 {
        let open = self.v[a.0 as usize] * a.1;
        let meff = self.mob.d[a.0 as usize] / (a.1 * a.1);
        let n = self.hits.press(hit, pen, -open, meff, pos);
        self.add(a.0, n * a.1);
        n
    }

    pub(crate) fn fire_control(&mut self) {
        let s = self.spec.clone();
        let (h, hv) = self.get(D::Hammer);
        let (e, ev) = self.get(D::Sear);
        let (t, tv) = self.get(D::Trigger);
        let (d, _) = self.get(D::Bar);
        let (y, _) = self.get(D::Disc);
        let (sz, _) = self.get(D::Slide);
        let hm = &s.hammer;
        let sr = &s.sear;
        let hp = hm.pivot;

        // Mainspring through the strut.
        let (len, p) = self.strut_length(h);
        let ms = &s.mainspring;
        let lever = (p - zy(hp)).perp().dot(p - zy(ms.seat)) / len;
        self.add(D::Hammer, (ms.force0 + ms.rate * (self.strut0 - len)) * lever - slip(hv, hm.friction, hm.inertia));
        self.stop(Hit::HammerStop, (h - hm.max) * hm.length, (D::Hammer, -hm.length), hp);

        // Sear nose against the hammer's hooks.
        self.add(D::Sear, -sr.spring0 - sr.spring_rate * e);
        self.stop(Hit::SearTab, (e - sr.max) * sr.tab_r, (D::Sear, -sr.tab_r), sr.pivot);
        let nose = hm.hook_r + sr.nose_r * e;
        let at = hp + DVec3::new(0.0, -0.0057, 0.0057);
        let full_tip = hm.hook_r + hm.hook_depth;
        let half_tip = hm.hook_r + hm.half_depth;
        for (hook, tip, click) in [(hm.cock, full_tip, Hit::HammerCock), (hm.half, half_tip, Hit::HammerHalf)] {
            let full = click == Hit::HammerCock;
            let side = if full { self.sides.full } else { self.sides.half };
            let now = if h >= hook {
                Side::Behind
            } else if side == Side::Behind && nose >= tip {
                if full && e > 0.02 {
                    self.strike(Hit::SearBreak, 0.02, (sr.nose_r * ev).abs(), at);
                }
                Side::Past
            } else {
                side
            };
            if now == Side::Behind && h < hook {
                let r = hm.hook_r;
                let n = self.stop(click, (hook - h) * r, (D::Hammer, r), at);
                let grip = bristle(&mut self.sear_grip, ev * sr.nose_r, sr.mu * n, sr.inertia / (sr.nose_r * sr.nose_r));
                self.add(D::Sear, -grip * sr.nose_r);
            }
            if full {
                self.sides.full = now;
            } else {
                self.sides.half = now;
            }
        }
        // Surface the nose rides on between the hooks.
        let ramp = ((h - hm.half - 0.05) / 0.12).clamp(0.0, 1.0);
        let (floor, rise) = if self.sides.full == Side::Behind && h > hm.cock - 0.01 {
            (hm.hook_r, 0.0)
        } else if self.sides.half == Side::Behind {
            let slope = if ramp > 0.0 && ramp < 1.0 { hm.hook_depth / 0.12 } else { 0.0 };
            (hm.hook_r + hm.hook_depth * ramp, slope)
        } else {
            (half_tip, 0.0)
        };
        let n = self.between(Hit::HammerCock, floor - nose, (D::Sear, sr.nose_r), (D::Hammer, -rise), at);
        self.add(D::Hammer, -slip(hv, 0.12 * n * hm.hook_r, hm.inertia));

        // Trigger and its spring.
        let tr = &s.trigger;
        self.add(D::Trigger, -tr.spring0 - tr.spring_rate * t - slip(tv, tr.friction, self.mob.d[D::Trigger as usize]));
        self.stop(Hit::TriggerReturn, -t * tr.bar_r, (D::Trigger, tr.bar_r), tr.pivot);
        self.stop(Hit::TriggerStop, (t - tr.max) * tr.pad_r, (D::Trigger, -tr.pad_r), tr.pivot);

        // The cocked hammer holds the bar part way forward.
        let bar = &s.trigger_bar;
        let x = tr.bar_r * t;
        let u = ((h - 0.58) / 0.2).clamp(0.0, 1.0);
        let (hold, slope) = (hm.hold_travel * u * u * (3.0 - 2.0 * u), hm.hold_travel * 6.0 * u * (1.0 - u) / 0.2);
        self.between(Hit::BarHammer, hold - x, (D::Trigger, tr.bar_r), (D::Hammer, -slope), hp);

        // Trigger bar height: its spring, the disconnector above it.
        let rear = DVec3::new(bar.com.x, -0.022, -0.050);
        self.add(D::Bar, bar.spring);
        self.stop(Hit::TriggerReset, d, (D::Bar, -1.0), rear);
        self.stop(Hit::Disconnect, -bar.drop_max - d, (D::Bar, 1.0), rear);
        let dc = &s.disconnector;
        self.add(D::Disc, dc.spring);
        let run = dc.cam_end - dc.cam_start;
        let down = ((-sz - dc.cam_start) / run).clamp(0.0, 1.0);
        let slope = if down > 0.0 && down < 1.0 { dc.drop / run } else { 0.0 };
        let roof = -dc.drop * down;
        let top = DVec3::new(-0.0108, s.slide.y_bottom, dc.z);
        let n = self.between(Hit::Disconnect, y - roof, (D::Disc, -1.0), (D::Slide, slope), top);
        if n > 0.0 {
            let drag = slip(self.v[D::Slide as usize], 0.12 * n, 0.1);
            self.add(D::Slide, -drag);
        }
        self.between(Hit::SearTab, d - y, (D::Bar, -1.0), (D::Disc, 1.0), top);

        // Bar hook on the sear tab and on the hammer's double action lug.
        let ahead = x - bar.sear_gap - sr.tab_r * e;
        let over = bar.sear_overlap + d;
        self.sides.tab = beside(self.sides.tab, ahead, over, 1.0e-4);
        if self.sides.tab == Side::Behind {
            self.between(Hit::SearTab, ahead, (D::Trigger, -tr.bar_r), (D::Sear, sr.tab_r), rear);
        } else {
            self.stop(Hit::SearTab, over, (D::Bar, -1.0), rear);
        }
        let (sh, ch) = (libm::sin(h), libm::cos(h));
        let ahead = x - bar.hammer_gap - hm.lug_r * sh;
        let over = hm.lug_overlap - hm.lug_r * (1.0 - ch) + d;
        // The lug's flank turns with the hammer, so a falling hammer lands on the hook's slope.
        self.sides.lug = beside(self.sides.lug, ahead, over, 0.0020 * sh);
        if self.sides.lug == Side::Behind {
            self.between(Hit::BarHammer, ahead, (D::Trigger, -tr.bar_r), (D::Hammer, hm.lug_r * ch), rear);
        } else {
            self.between(Hit::BarHammer, over, (D::Bar, -1.0), (D::Hammer, hm.lug_r * sh), rear);
        }

        // Decocking lever lifts the sear past the full cock hook only.
        let dk = &s.decocker;
        let c = self.q[D::Decock as usize];
        self.add(D::Decock, -dk.spring0 - dk.spring_rate * c - slip(self.v[D::Decock as usize], 0.008, dk.inertia));
        self.stop(Hit::Decocker, -c * dk.thumb_r, (D::Decock, dk.thumb_r), dk.pivot);
        self.stop(Hit::Decocker, (c - dk.max) * dk.thumb_r, (D::Decock, -dk.thumb_r), dk.pivot);
        let gear = dk.lift / dk.max;
        self.between(Hit::SearTab, (gear * c - 0.004 - e) * sr.tab_r, (D::Sear, sr.tab_r), (D::Decock, -gear * sr.tab_r), sr.pivot);
    }

    pub(crate) fn action(&mut self) {
        let s = self.spec.clone();
        let (sz, sv) = self.get(D::Slide);
        let (b, bv) = self.get(D::Barrel);
        let (h, _) = self.get(D::Hammer);
        let sl = &s.slide;
        let ba = &s.barrel;

        let rs = &s.recoil_spring;
        self.add(D::Slide, rs.force0 - rs.rate * sz - rs.damping * sv);
        self.stop(Hit::SlideRear, -sl.travel - sz, (D::Slide, 1.0), DVec3::new(0.0, rs.y, 0.060));

        // Locking lugs, hood and cam.
        let ((yb, _), _) = cam(&s, b);
        let bite = ba.lug_height + yb;
        let back = b - sz - ba.lug_clearance;
        let lugs = DVec3::new(0.0, 0.009, 0.0335);
        if bite > 0.0 && back < 8.0e-4 {
            let open = sv - bv;
            let meff = 1.0 / (self.inv(D::Slide) + self.inv(D::Barrel));
            let n = self.hits.press(Hit::Lugs, back, -open, meff, lugs) * (bite / 3.0e-4).min(1.0);
            self.add(D::Slide, n);
            self.add(D::Barrel, -n);
        } else if back > 8.0e-4 && b > -ba.drop_end {
            // Out of line with its recess the barrel rides under the slide's roof.
            let rise = self.mob.rise;
            let n = self.stop(Hit::Hood, bite + 1.0e-4, (D::Barrel, -rise.max(0.05)), lugs);
            self.add(D::Slide, -slip(sv, 0.12 * n, 0.1));
        }
        self.between(Hit::Battery, sz - b - ba.hood_clearance, (D::Slide, -1.0), (D::Barrel, 1.0), DVec3::new(0.0, 0.006, 0.0));
        let lug = DVec3::new(0.0, s.slide_stop.pivot.y, s.slide_stop.pivot.z);
        self.stop(Hit::BarrelStop, -ba.travel - b, (D::Barrel, 1.0), lug);
        self.stop(Hit::Battery, b, (D::Barrel, -1.0), lug);
        let m = self.mob.d[D::Barrel as usize];
        self.add(D::Barrel, -slip(bv, ba.friction, m));
        if self.shot.is_some() || bv < -0.5 {
            let gone = bite <= 0.0 && back < 1.5e-3 && back > 0.0;
            if gone {
                self.strike(Hit::Unlock, 0.5 * self.mob.d[D::Slide as usize] * sv * sv, sv.abs(), lugs);
            }
        }

        // Hammer against the back of the slide and its underside.
        let hm = &s.hammer;
        let hp = zy(hm.pivot);
        let fwd = turn(h);
        let up = fwd.perp();
        let face = |u: f64| hp + up * u - fwd * hm.face_offset;
        let rear = sl.z_rear + sz;
        let mut load = 0.0;
        for (u, hit) in [(hm.strike_r, Hit::HammerSlide), (hm.length, Hit::HammerSlide)] {
            let p = face(u);
            let j = (p - hp).perp();
            let (dz, dy) = (p.x - rear, p.y - sl.channel_y);
            if dz <= 0.0 || dy <= 0.0 {
                continue;
            }
            if dz < dy {
                self.between(hit, dz, (D::Hammer, -j.x), (D::Slide, 1.0), at_x(0.0, p));
            } else {
                let n = self.stop(hit, dy, (D::Hammer, -j.y), at_x(0.0, p));
                load += n;
            }
        }
        let corner = p2(rear, sl.channel_y) - hp;
        let along = corner.dot(up);
        let depth = -(corner.dot(fwd) + hm.face_offset);
        if along > 0.0 && along < hm.length && depth > 0.0 && depth < 0.004 {
            // The corner pushes along the hammer's face normal.
            let n = self.between(Hit::HammerSlide, depth, (D::Hammer, along), (D::Slide, fwd.x), at_x(0.0, corner + hp));
            load += n * fwd.y.abs();
        }
        let limit = sl.friction + sl.friction_mu * load;
        let held = bristle(&mut self.rail_grip, sv, limit, sl.mass);
        self.add(D::Slide, -held);

        self.firing_pin();
        self.slide_stop();
        self.magazine_catch();
    }

    fn firing_pin(&mut self) {
        let s = self.spec.clone();
        let fp = &s.firing_pin;
        let (sz, _) = self.get(D::Slide);
        let (z, _) = self.get(D::Pin);
        let tip = z - sz;
        let out = tip + fp.rest_gap;
        let at = at_x(0.0, p2(z, 0.0));
        let f = fp.spring0 + fp.rate * out.max(0.0);
        self.add(D::Pin, -f);
        self.add(D::Slide, f);
        self.between(Hit::PinReturn, -out, (D::Pin, 1.0), (D::Slide, -1.0), at);
        let freed = self.q[D::Trigger as usize] * s.trigger.bar_r > fp.block_travel && self.q[D::Bar as usize] > -0.0030;
        // Once let past the block, the pin comes back before the block can catch it again. A blow alone cannot get it past.
        self.pin_past = out > fp.block_gap && (freed || self.pin_past);
        let reach = if freed || self.pin_past { fp.travel } else { fp.block_gap };
        self.between(Hit::PinReturn, out - reach, (D::Pin, -1.0), (D::Slide, 1.0), at);

        let h = self.q[D::Hammer as usize];
        let hm = &s.hammer;
        let fwd = turn(h);
        let r = fwd.perp() * hm.strike_r - fwd * hm.face_offset;
        let p = zy(hm.pivot) + r;
        let j = r.perp();
        if p.y > -0.006 {
            self.between(Hit::HammerPin, p.x - (z - fp.length), (D::Hammer, -j.x), (D::Pin, 1.0), at_x(0.0, p));
        }

        // Primer: yields plastically, and fires once enough work has gone into it.
        let b = &s.ballistics;
        let v = self.v[D::Pin as usize];
        for i in 0..self.loose.len() {
            let Some(c) = &mut self.loose[i] else { continue };
            let head = c.head();
            if c.fly.is_some() || (head.y).abs() > 0.002 || (head.x - sz).abs() > 0.004 {
                continue;
            }
            let pen = z - head.x - 1.0e-4;
            if pen <= 0.0 {
                continue;
            }
            let k = 2.0e6;
            let push = (k * (pen - c.round.dent)).clamp(0.0, b.primer_force);
            let fresh = pen - push / k;
            if c.round.dent == 0.0 && v > 0.3 {
                self.hits.emit(Hit::PinPrimer, 0.5 * fp.mass * v * v, v, at);
            }
            c.round.dent = c.round.dent.max(fresh).min(b.primer_depth);
            let bottomed = (k * (pen - b.primer_depth)).max(0.0);
            let f = push.max(bottomed.min(4.0e3));
            c.push(head, p2(f, 0.0));
            let lit = !c.round.spent && self.shot.is_none() && c.round.dent * b.primer_force > b.primer_energy;
            self.tau[D::Pin as usize] -= f;
            if lit {
                self.shot = Some(crate::shot::Shot::new(&s, &mut self.rng));
            }
        }
    }

    fn slide_stop(&mut self) {
        let s = self.spec.clone();
        let st = &s.slide_stop;
        let (a, av) = self.get(D::Stop);
        let (sz, _) = self.get(D::Slide);
        let arm = st.pivot.z - st.catch_z;
        let at = DVec3::new(0.011, st.catch_y, st.catch_z);
        self.add(D::Stop, -st.spring * arm - slip(av, 0.004, st.inertia));
        self.stop(Hit::StopDown, -a * arm, (D::Stop, arm), at);
        let top = st.catch_y + arm * a;
        let zc = st.catch_z - sz;
        let over = top - (s.slide.y_bottom + 1.0e-4);
        let ahead = st.notch_z - zc;
        let in_notch = ahead < 0.0 && zc < st.notch_z + st.notch_len;
        self.sides.notch = match self.sides.notch {
            Side::Past if in_notch && over > 1.5e-4 => Side::Behind,
            Side::Behind if over <= 0.0 => Side::Past,
            side => side,
        };
        if self.sides.notch == Side::Behind {
            let n = self.between(Hit::SlideLock, ahead, (D::Slide, -1.0), (D::Stop, 0.0), at);
            // The catch hangs above and behind its pivot, so the slide's push lifts it a little.
            let lift = (top - 0.0004) - st.pivot.y;
            let meff = st.inertia / (arm * arm);
            let grip = bristle(&mut self.stop_grip, av * arm, st.mu * n, meff);
            self.add(D::Stop, n * lift * 0.5 - grip * arm);
            self.stop(Hit::StopUp, top - (st.catch_y + st.lift + 0.0012), (D::Stop, -arm), at);
        } else {
            self.stop_grip = 0.0;
            let n = if in_notch { 0.0 } else { self.stop(Hit::StopUp, over, (D::Stop, -arm), at) };
            self.add(D::Slide, -slip(self.v[D::Slide as usize], 0.12 * n, 0.1));
        }
    }

    fn magazine_catch(&mut self) {
        let s = self.spec.clone();
        let mc = &s.mag_catch;
        let (c, cv) = self.get(D::Catch);
        let at = DVec3::new(0.0, mc.y, mc.z);
        self.add(D::Catch, -mc.spring0 - mc.rate * c - slip(cv, 0.6, mc.mass));
        self.stop(Hit::MagLatch, -c, (D::Catch, 1.0), at);
        self.stop(Hit::MagRelease, c - mc.travel, (D::Catch, -1.0), at);
        if self.mag.is_none() {
            return;
        }
        let (m, mv) = self.get(D::Mag);
        let free = c >= mc.overlap;
        self.sides.latch = match self.sides.latch {
            Side::Behind if free => Side::Past,
            Side::Past if m <= 0.0 && c < mc.overlap - 2.0e-4 => {
                self.strike(Hit::MagLatch, 0.5 * mc.mass * cv * cv, cv.abs().max(0.05), at);
                Side::Behind
            }
            side => side,
        };
        if self.sides.latch == Side::Behind {
            self.stop(Hit::MagRelease, m, (D::Mag, -1.0), at);
        } else {
            // The body of the magazine holds the catch aside until its window comes level.
            let mg = &s.magazine;
            let reach = (mc.y - mg.origin.y) / mg.axis.y;
            let ramp = ((reach - m) / 0.0025).clamp(0.0, 1.0);
            if m > 0.0 && ramp > 0.0 {
                let slope = if ramp < 1.0 { mc.overlap / 0.0025 } else { 0.0 };
                let n = self.between(Hit::MagRelease, mc.overlap * ramp - c, (D::Catch, 1.0), (D::Mag, slope), at);
                self.add(D::Mag, -slip(mv, 0.15 * n, 0.08));
            }
        }
        let mg = &s.magazine;
        self.stop(Hit::MagSeat, -mg.insert_over - m, (D::Mag, 1.0), DVec3::new(0.0, -0.03, -0.02));
        self.add(D::Mag, -slip(mv, mg.friction, 0.09));
    }

}

/// Follow a hook relative to the edge it catches on. `ahead` is how far it has pushed
/// into the edge, `over` how much height they share, `slope` the length of its bevel.
fn beside(side: Side, ahead: f64, over: f64, slope: f64) -> Side {
    match side {
        Side::Behind if over <= 0.0 && ahead > -slope => Side::Past,
        Side::Past if ahead <= -slope => Side::Behind,
        s => s,
    }
}
