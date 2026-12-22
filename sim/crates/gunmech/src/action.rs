//! Fire control, slide, barrel, slide stop and catches: the parts with one coordinate each.

use crate::cart::{at_x, p2, slip, zy};
use crate::core::{beside, bristle, Coord, Core, Side};
use crate::events::Hit;
use crate::pistol::{strut, Pistol, D};
use crate::shot::{prime, Shot, Striker};
use crate::spec::{MagCatch, MagazineSpec};
use glam::{DVec2, DVec3};

impl Pistol {
    pub(crate) fn fire_control(&mut self) {
        let Pistol { spec, fix, k, now, sides, sear_grip, .. } = self;
        let s = &**spec;
        let (h, hv) = k.get(D::Hammer);
        let (e, ev) = k.get(D::Sear);
        let (t, tv) = k.get(D::Trigger);
        let (d, _) = k.get(D::Bar);
        let (y, _) = k.get(D::Disc);
        let (sz, _) = k.get(D::Slide);
        let hm = &s.hammer;
        let sr = &s.sear;
        let hp = hm.pivot;

        // Mainspring through the strut.
        let (len, p) = strut(s, fix, now.hammer);
        let ms = &s.mainspring;
        let lever = (p - zy(hp)).perp().dot(p - zy(ms.seat)) / len;
        k.add(D::Hammer, (ms.force0 + ms.rate * (fix.strut0 - len)) * lever - slip(hv, hm.friction, hm.inertia));
        k.stop(Hit::HammerStop, (h - hm.max) * hm.length, (D::Hammer, -hm.length), hp);

        // Sear nose against the hammer's hooks.
        k.add(D::Sear, -sr.spring0 - sr.spring_rate * e);
        k.stop(Hit::SearTab, (e - sr.max) * sr.tab_r, (D::Sear, -sr.tab_r), sr.pivot);
        let nose = hm.hook_r + sr.nose_r * e;
        let at = hp + DVec3::new(0.0, -0.0057, 0.0057);
        let full_tip = hm.hook_r + hm.hook_depth;
        let half_tip = hm.hook_r + hm.half_depth;
        for (hook, tip, click) in [(hm.cock, full_tip, Hit::HammerCock), (hm.half, half_tip, Hit::HammerHalf)] {
            let full = click == Hit::HammerCock;
            let side = if full { sides.full } else { sides.half };
            let now = if h >= hook {
                Side::Behind
            } else if side == Side::Behind && nose >= tip {
                if full && e > 0.02 {
                    k.hits.emit(Hit::SearBreak, 0.02, (sr.nose_r * ev).abs(), at);
                }
                Side::Past
            } else {
                side
            };
            if now == Side::Behind && h < hook {
                let r = hm.hook_r;
                let n = k.stop(click, (hook - h) * r, (D::Hammer, r), at);
                let grip = bristle(sear_grip, ev * sr.nose_r, sr.mu * n, sr.inertia / (sr.nose_r * sr.nose_r));
                k.add(D::Sear, -grip * sr.nose_r);
            }
            if full {
                sides.full = now;
            } else {
                sides.half = now;
            }
        }
        // Surface the nose rides on between the hooks.
        let ramp = ((h - hm.half - 0.05) / 0.12).clamp(0.0, 1.0);
        let (floor, rise) = if sides.full == Side::Behind && h > hm.cock - 0.01 {
            (hm.hook_r, 0.0)
        } else if sides.half == Side::Behind {
            let slope = if ramp > 0.0 && ramp < 1.0 { hm.hook_depth / 0.12 } else { 0.0 };
            (hm.hook_r + hm.hook_depth * ramp, slope)
        } else {
            (half_tip, 0.0)
        };
        let n = k.between(Hit::HammerCock, floor - nose, (D::Sear, sr.nose_r), (D::Hammer, -rise), at);
        k.add(D::Hammer, -slip(hv, 0.12 * n * hm.hook_r, hm.inertia));

        // Trigger and its spring.
        let tr = &s.trigger;
        k.add(D::Trigger, -tr.spring0 - tr.spring_rate * t - slip(tv, tr.friction, k.d[D::Trigger as usize]));
        k.stop(Hit::TriggerReturn, -t * tr.bar_r, (D::Trigger, tr.bar_r), tr.pivot);
        k.stop(Hit::TriggerStop, (t - tr.max) * tr.pad_r, (D::Trigger, -tr.pad_r), tr.pivot);

        // The cocked hammer holds the bar part way forward.
        let bar = &s.trigger_bar;
        let x = tr.bar_r * t;
        let u = ((h - 0.58) / 0.2).clamp(0.0, 1.0);
        let (hold, slope) = (hm.hold_travel * u * u * (3.0 - 2.0 * u), hm.hold_travel * 6.0 * u * (1.0 - u) / 0.2);
        k.between(Hit::BarHammer, hold - x, (D::Trigger, tr.bar_r), (D::Hammer, -slope), hp);

        // Trigger bar height: its spring, the disconnector above it.
        let rear = DVec3::new(bar.com.x, -0.022, -0.050);
        k.add(D::Bar, bar.spring);
        k.stop(Hit::TriggerReset, d, (D::Bar, -1.0), rear);
        k.stop(Hit::Disconnect, -bar.drop_max - d, (D::Bar, 1.0), rear);
        let dc = &s.disconnector;
        k.add(D::Disc, dc.spring);
        let run = dc.cam_end - dc.cam_start;
        let down = ((-sz - dc.cam_start) / run).clamp(0.0, 1.0);
        let slope = if down > 0.0 && down < 1.0 { dc.drop / run } else { 0.0 };
        let roof = -dc.drop * down;
        let top = DVec3::new(-0.0108, s.slide.y_bottom, dc.z);
        let n = k.between(Hit::Disconnect, y - roof, (D::Disc, -1.0), (D::Slide, slope), top);
        if n > 0.0 {
            let drag = slip(k.v[D::Slide as usize], 0.12 * n, 0.1);
            k.add(D::Slide, -drag);
        }
        k.between(Hit::SearTab, d - y, (D::Bar, -1.0), (D::Disc, 1.0), top);

        // Bar hook on the sear tab and on the hammer's double action lug.
        let ahead = x - bar.sear_gap - sr.tab_r * e;
        let over = bar.sear_overlap + d;
        sides.tab = beside(sides.tab, ahead, over, 1.0e-4);
        if sides.tab == Side::Behind {
            k.between(Hit::SearTab, ahead, (D::Trigger, -tr.bar_r), (D::Sear, sr.tab_r), rear);
        } else {
            k.stop(Hit::SearTab, over, (D::Bar, -1.0), rear);
        }
        let (ch, sh) = now.hammer.into();
        let ahead = x - bar.hammer_gap - hm.lug_r * sh;
        let over = hm.lug_overlap - hm.lug_r * (1.0 - ch) + d;
        // The lug's flank turns with the hammer, so a falling hammer lands on the hook's slope.
        sides.lug = beside(sides.lug, ahead, over, 0.0020 * sh);
        if sides.lug == Side::Behind {
            k.between(Hit::BarHammer, ahead, (D::Trigger, -tr.bar_r), (D::Hammer, hm.lug_r * ch), rear);
        } else {
            k.between(Hit::BarHammer, over, (D::Bar, -1.0), (D::Hammer, hm.lug_r * sh), rear);
        }

        // Decocking lever lifts the sear past the full cock hook only.
        let dk = &s.decocker;
        if k.idle(D::Decock) {
            return;
        }
        let c = k.q[D::Decock as usize];
        k.add(D::Decock, -dk.spring0 - dk.spring_rate * c - slip(k.v[D::Decock as usize], 0.008, dk.inertia));
        k.stop(Hit::Decocker, -c * dk.thumb_r, (D::Decock, dk.thumb_r), dk.pivot);
        k.stop(Hit::Decocker, (c - dk.max) * dk.thumb_r, (D::Decock, -dk.thumb_r), dk.pivot);
        let gear = dk.lift / dk.max;
        k.between(Hit::SearTab, (gear * c - 0.004 - e) * sr.tab_r, (D::Sear, sr.tab_r), (D::Decock, -gear * sr.tab_r), sr.pivot);
    }

    pub(crate) fn action(&mut self) {
        let Pistol { spec, k, now, rail_grip, shot, .. } = self;
        let s = &**spec;
        let (sz, sv) = k.get(D::Slide);
        let (b, bv) = k.get(D::Barrel);
        let sl = &s.slide;
        let ba = &s.barrel;

        let rs = &s.recoil_spring;
        k.add(D::Slide, rs.force0 - rs.rate * sz - rs.damping * sv);
        k.stop(Hit::SlideRear, -sl.travel - sz, (D::Slide, 1.0), DVec3::new(0.0, rs.y, 0.060));

        // Locking lugs, hood and cam.
        let bite = ba.lug_height + now.drop;
        let back = b - sz - ba.lug_clearance;
        let lugs = DVec3::new(0.0, 0.009, 0.0335);
        if bite > 0.0 && back < 8.0e-4 {
            let open = sv - bv;
            let meff = 1.0 / (k.inv(D::Slide) + k.inv(D::Barrel));
            let n = k.hits.press(Hit::Lugs, back, -open, meff, lugs) * (bite / 3.0e-4).min(1.0);
            k.add(D::Slide, n);
            k.add(D::Barrel, -n);
        } else if back > 8.0e-4 && b > -ba.drop_end {
            // Out of line with its recess the barrel rides under the slide's roof.
            let rise = now.rise;
            let n = k.stop(Hit::Hood, bite + 1.0e-4, (D::Barrel, -rise.max(0.05)), lugs);
            k.add(D::Slide, -slip(sv, 0.12 * n, 0.1));
        }
        k.between(Hit::Battery, sz - b - ba.hood_clearance, (D::Slide, -1.0), (D::Barrel, 1.0), DVec3::new(0.0, 0.006, 0.0));
        let lug = DVec3::new(0.0, s.slide_stop.pivot.y, s.slide_stop.pivot.z);
        k.stop(Hit::BarrelStop, -ba.travel - b, (D::Barrel, 1.0), lug);
        k.stop(Hit::Battery, b, (D::Barrel, -1.0), lug);
        let m = k.d[D::Barrel as usize];
        k.add(D::Barrel, -slip(bv, ba.friction, m));
        if shot.is_some() || bv < -0.5 {
            let gone = bite <= 0.0 && back < 1.5e-3 && back > 0.0;
            if gone {
                k.hits.emit(Hit::Unlock, 0.5 * k.d[D::Slide as usize] * sv * sv, sv.abs(), lugs);
            }
        }

        let hm = &s.hammer;
        let face = Face { pivot: hm.pivot, offset: hm.face_offset, length: hm.length, strike_r: hm.strike_r };
        let load = sweep(k, &face, now.hammer, D::Hammer, D::Slide, sl.z_rear + sz, sl.channel_y);
        let limit = sl.friction + sl.friction_mu * load;
        let held = bristle(rail_grip, sv, limit, sl.mass);
        k.add(D::Slide, -held);

        self.firing_pin();
        self.slide_stop();
        self.magazine_catch();
    }

    fn firing_pin(&mut self) {
        let Pistol { spec, k, now, pin_past, loose, shot, .. } = self;
        let s = &**spec;
        let fp = &s.firing_pin;
        let (sz, _) = k.get(D::Slide);
        let (z, _) = k.get(D::Pin);
        let tip = z - sz;
        let out = tip + fp.rest_gap;
        let at = at_x(0.0, p2(z, 0.0));
        let f = fp.spring0 + fp.rate * out.max(0.0);
        k.add(D::Pin, -f);
        k.add(D::Slide, f);
        k.between(Hit::PinReturn, -out, (D::Pin, 1.0), (D::Slide, -1.0), at);
        let freed = k.q[D::Trigger as usize] * s.trigger.bar_r > fp.block_travel && k.q[D::Bar as usize] > -0.0030;
        // Once let past the block, the pin comes back before the block can catch it again. A blow alone cannot get it past.
        *pin_past = out > fp.block_gap && (freed || *pin_past);
        let reach = if freed || *pin_past { fp.travel } else { fp.block_gap };
        k.between(Hit::PinReturn, out - reach, (D::Pin, -1.0), (D::Slide, 1.0), at);

        let hm = &s.hammer;
        let fwd = now.hammer;
        let r = fwd.perp() * hm.strike_r - fwd * hm.face_offset;
        let p = zy(hm.pivot) + r;
        let j = r.perp();
        if p.y > -0.006 {
            k.between(Hit::HammerPin, p.x - (z - fp.length), (D::Hammer, -j.x), (D::Pin, 1.0), at_x(0.0, p));
        }

        let pin = Striker { tip: z, v: k.v[D::Pin as usize], mass: fp.mass };
        for c in loose.iter_mut().flatten() {
            let head = c.head();
            if c.fly.is_some() || head.y.abs() > 0.002 || (head.x - sz).abs() > 0.004 {
                continue;
            }
            let (f, lit) = prime(&s.ballistics, c, &mut k.hits, &pin);
            k.tau[D::Pin as usize] -= f;
            if lit && shot.is_none() {
                *shot = Some(Shot::new(&s.ballistics, &s.cartridge, &mut k.rng));
            }
        }
    }

    fn slide_stop(&mut self) {
        let Pistol { spec, k, sides, stop_grip, .. } = self;
        let s = &**spec;
        let st = &s.slide_stop;
        let (a, av) = k.get(D::Stop);
        let (sz, _) = k.get(D::Slide);
        let arm = st.pivot.z - st.catch_z;
        let at = DVec3::new(0.011, st.catch_y, st.catch_z);
        k.add(D::Stop, -st.spring * arm - slip(av, 0.004, st.inertia));
        k.stop(Hit::StopDown, -a * arm, (D::Stop, arm), at);
        let top = st.catch_y + arm * a;
        let zc = st.catch_z - sz;
        let over = top - (s.slide.y_bottom + 1.0e-4);
        let ahead = st.notch_z - zc;
        let in_notch = ahead < 0.0 && zc < st.notch_z + st.notch_len;
        sides.notch = match sides.notch {
            Side::Past if in_notch && over > 1.5e-4 => Side::Behind,
            Side::Behind if over <= 0.0 => Side::Past,
            side => side,
        };
        if sides.notch == Side::Behind {
            let n = k.between(Hit::SlideLock, ahead, (D::Slide, -1.0), (D::Stop, 0.0), at);
            // The catch hangs above and behind its pivot, so the slide's push lifts it a little.
            let lift = (top - 0.0004) - st.pivot.y;
            let meff = st.inertia / (arm * arm);
            let grip = bristle(stop_grip, av * arm, st.mu * n, meff);
            k.add(D::Stop, n * lift * 0.5 - grip * arm);
            k.stop(Hit::StopUp, top - (st.catch_y + st.lift + 0.0012), (D::Stop, -arm), at);
        } else {
            *stop_grip = 0.0;
            let n = if in_notch { 0.0 } else { k.stop(Hit::StopUp, over, (D::Stop, -arm), at) };
            k.add(D::Slide, -slip(k.v[D::Slide as usize], 0.12 * n, 0.1));
        }
    }

    fn magazine_catch(&mut self) {
        let Pistol { spec, k, sides, mag, .. } = self;
        let s = &**spec;
        latch(k, &s.mag_catch, &s.magazine, D::Catch, mag.is_some().then_some(D::Mag), &mut sides.latch);
    }
}

/// Striking face of a hammer: `offset` behind the line through its pivot, `length` high.
pub(crate) struct Face {
    pub pivot: DVec3,
    pub offset: f64,
    pub length: f64,
    pub strike_r: f64,
}

/// Hammer against the back of the breech part that sweeps it down, and against its underside.
/// `fwd` is the way the hammer looks. Returns how hard it presses up on that part.
pub(crate) fn sweep<const N: usize>(k: &mut Core<N>, hm: &Face, fwd: DVec2, hammer: impl Coord, part: impl Coord, rear: f64, belly: f64) -> f64 {
    let hp = zy(hm.pivot);
    let up = fwd.perp();
    let mut load = 0.0;
    for u in [hm.strike_r, hm.length] {
        let p = hp + up * u - fwd * hm.offset;
        let j = (p - hp).perp();
        let (dz, dy) = (p.x - rear, p.y - belly);
        if dz <= 0.0 || dy <= 0.0 {
            continue;
        }
        if dz < dy {
            k.between(Hit::HammerSlide, dz, (hammer, -j.x), (part, 1.0), at_x(0.0, p));
        } else {
            load += k.stop(Hit::HammerSlide, dy, (hammer, -j.y), at_x(0.0, p));
        }
    }
    let corner = p2(rear, belly) - hp;
    let along = corner.dot(up);
    let depth = -(corner.dot(fwd) + hm.offset);
    if along > 0.0 && along < hm.length && depth > 0.0 && depth < 0.004 {
        // The corner pushes along the hammer's face normal.
        let n = k.between(Hit::HammerSlide, depth, (hammer, along), (part, fwd.x), at_x(0.0, corner + hp));
        load += n * fwd.y.abs();
    }
    load
}

/// Magazine catch: its spring and stops, its hold on a magazine in the well, and the seat.
pub(crate) fn latch<const N: usize>(k: &mut Core<N>, mc: &MagCatch, mg: &MagazineSpec, catch: impl Coord, mag: Option<impl Coord>, side: &mut Side) {
    let (c, cv) = k.get(catch);
    let at = DVec3::new(0.0, mc.y, mc.z);
    if (mag.is_some() && *side == Side::Past) || !k.idle(catch) {
        k.on[catch.at()] = true;
        k.add(catch, -mc.spring0 - mc.rate * c - slip(cv, 0.6, mc.mass));
        k.stop(Hit::MagLatch, -c, (catch, 1.0), at);
        k.stop(Hit::MagRelease, c - mc.travel, (catch, -1.0), at);
    }
    let Some(mag) = mag else { return };
    let (m, mv) = k.get(mag);
    *side = match *side {
        Side::Behind if c >= mc.overlap => Side::Past,
        Side::Past if m <= 0.0 && c < mc.overlap - 2.0e-4 => {
            k.hits.emit(Hit::MagLatch, 0.5 * mc.mass * cv * cv, cv.abs().max(0.05), at);
            Side::Behind
        }
        side => side,
    };
    if *side == Side::Behind {
        k.stop(Hit::MagRelease, m, (mag, -1.0), at);
    } else {
        // The body of the magazine holds the catch aside until its window comes level.
        let reach = (mc.y - mg.origin.y) / mg.axis.y;
        let ramp = ((reach - m) / 0.0025).clamp(0.0, 1.0);
        if m > 0.0 && ramp > 0.0 {
            let slope = if ramp < 1.0 { mc.overlap / 0.0025 } else { 0.0 };
            let n = k.between(Hit::MagRelease, mc.overlap * ramp - c, (catch, 1.0), (mag, slope), at);
            k.add(mag, -slip(mv, 0.15 * n, 0.08));
        }
    }
    k.stop(Hit::MagSeat, -mg.insert_over - m, (mag, 1.0), DVec3::new(0.0, -0.03, -0.02));
    k.add(mag, -slip(mv, mg.friction, 0.09));
}
