//! What hands do to a gun besides holding it out: reload, rack, check, clear, let go, take up. Each drill is a row of
//! steps, and every step ends on what the hands and eyes find, not on a clock.
use crate::gun::gunmech::{AnyGun, Mechanism};
use super::hands::*;
use super::shooter::*;
use super::*;
use crate::gun::{self, Gun, Touch};
use parry3d_f64::query::Ray;

/// What a person can be asked to do with the gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Reload, Rack, PressCheck, Clear, Drop,
    /// Whatever it takes for the gun to shoot again: clear it when it has rounds but none ready, reload it otherwise.
    Ready,
    /// Pick up the gun that is this body, or the nearest for 0.
    Fetch(u32),
}

/// What a hand has hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On { Nothing, Gun, Mag(usize), Base, Slide }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Thumb out the old magazine while the other hand goes to the belt and takes a fresh one.
    Fetch,
    /// Bring it below the well.
    Bring,
    /// Push it in; it can miss the mouth and scrape.
    Seat,
    /// Press until the catch snaps.
    Latch,
    /// Strike the base of the magazine.
    Tap,
    /// Close a hand over the back of the slide.
    Reach,
    Pull,
    LetGo,
    /// Open the slide a finger's breadth and look.
    Peek,
    /// Both hands back on the gun.
    Regrip,
    Drop,
    /// Walk to a gun, get down to it, take it, come up with it, give it from the left hand to the right.
    Go,
    Down,
    Take,
    Rise,
    Pass,
}

#[derive(Clone, Debug)]
pub struct Hand {
    pub on: On,
    pub hold: Option<u32>,
    /// Where on the gun this hand belongs, gun axes.
    pub seat: Pose,
    /// Share of full strength asked for, and what the hand gives.
    pub grip: f64,
    pub squeeze: f64,
    pub bend: [Bend; 5],
    pub to: [Bend; 5],
    /// The same, with the pads staying where they press on what the hand holds while it moves in the grip.
    pub shown: [Bend; 5],
    /// Where a free hand is sent, and its planned motion there. Wrist frame, world axes.
    pub goal: Pose,
    pub at: Pose,
    pub vel: V3,
    spin: V3,
    /// Added to the goal until the thing in the hand is where the eyes want it.
    nudge: V3,
    lean: V3,
    /// Goal of the last tick, and how fast it is moving.
    was: V3,
    along: V3,
    anchor: V3,
    /// Force this hand puts on the gun through its slide or magazine, world axes: now, and as the arms feel it.
    pub push: V3,
    pub felt: V3,
}

impl Hand {
    pub fn new() -> Self {
        Hand { on: On::Nothing, hold: None, seat: Pose::IDENTITY, grip: 0.0, squeeze: 0.0, bend: LAX, to: LAX, shown: LAX, goal: Pose::IDENTITY, at: Pose::IDENTITY, vel: V3::ZERO, spin: V3::ZERO, nudge: V3::ZERO, lean: V3::ZERO, was: V3::ZERO, along: V3::ZERO, anchor: V3::ZERO, push: V3::ZERO, felt: V3::ZERO }
    }

    /// Move the planned hand toward its goal as fast as an arm can throw and stop it, going along with a goal that moves.
    /// `round` finds how far out from the trunk a place is, 1 at the skin with room for the hand, and which way is out.
    fn fly(&mut self, dt: f64, round: impl Fn(&Pose) -> (f64, V3)) {
        let went = (self.goal.translation - self.was) / dt;
        self.was = self.goal.translation;
        let went = if went.length() < 2.5 { went } else { V3::ZERO };
        self.along += (went - self.along) * (dt / 0.02);
        let e = self.goal.translation - self.at.translation;
        let l = e.length();
        let want = self.along + if l > 1e-6 { e / l * (16.0 * l).min((1.3 * 38.0 * l).sqrt()).min(2.8) } else { V3::ZERO };
        // Go round the belly, not through it.
        let (r, out) = round(&self.at);
        let short = (round(&self.goal).0 + 4.0 * (l - 0.03).max(0.0)).min(1.0) - r;
        let want = if short > 0.0 { want - out * want.dot(out).min(0.0) + out * (8.0 * short).min(2.0) } else { want };
        let a = (want - self.vel) * 34.0;
        self.vel += a * (60.0 / a.length().max(60.0)) * dt;
        self.at.translation += self.vel * dt;
        let r = qlog(self.goal.rotation * self.at.rotation.conjugate());
        let t = r.length();
        let want = if t > 1e-6 { r / t * (16.0 * t).min(16.0) } else { V3::ZERO };
        self.spin += (want - self.spin) * (30.0 * dt);
        self.at.rotation = (qexp(self.spin * dt) * self.at.rotation).normalize();
    }

    /// What the wrist is sent to: the plan, and what the eyes have found missing.
    pub fn sent(&self) -> Pose { Pose::from_parts(self.at.translation + self.nudge, (qexp(self.lean) * self.at.rotation).normalize()) }

    /// Work off the gap seen between where a thing is and where it should be. A hand in full flight is not corrected.
    pub(super) fn steer(&mut self, want: &Pose, is: &Pose, reach: f64, rate: f64, dt: f64) {
        let fast = ((self.vel - self.along).length() / 0.25).min(1.0);
        let k = rate * dt * (1.0 - fast);
        let e = want.translation - is.translation;
        if e.length() > reach { return; }
        self.nudge = (self.nudge + e * k).clamp_length_max(0.65 * reach);
        self.lean = (self.lean + qlog(want.rotation * is.rotation.conjugate()) * k).clamp_length_max(0.35);
    }

    pub(super) fn settle(&mut self) { self.nudge = V3::ZERO; self.lean = V3::ZERO; }
}

/// Hand poses on the things hands take, each in the axes of the thing, with the fingers closed on it.
#[derive(Clone, Debug)]
pub struct Grasps { pub gun: [(Pose, [Bend; 5]); 2], pub over: (Pose, [Bend; 5]), pub mag: (Pose, [Bend; 5]), pub slide: (Pose, [Bend; 5]), pub palm: (Pose, [Bend; 5]),
    /// The trigger finger with the pad of the trigger pressed back by whole steps of `CLICK`.
    press: [Bend; 5],
    trigger: V3,
    /// Frame and slide as the fingers find them.
    solid: Vec<Solid> }

const CLICK: f64 = 0.0034;

const FLAT: [Bend; 5] = [[0.0, 0.05, 0.05, 0.0], [0.08, 0.08, 0.05, 0.0], [0.10, 0.08, 0.05, 0.0], [0.12, 0.08, 0.05, 0.0], [0.14, 0.10, 0.05, 0.0]];
pub(super) const OPEN: [Bend; 5] = [[0.0, 0.1, 0.1, 0.0], [0.25, 0.25, 0.15, 0.0], [0.3, 0.3, 0.15, 0.0], [0.32, 0.3, 0.15, 0.0], [0.35, 0.3, 0.15, 0.0]];
/// Up along the well and forward across it, gun axes.
const UP: V3 = V3::new(0.0, 0.95106, 0.30902);
const FORE: V3 = V3::new(0.0, -0.30902, 0.95106);

impl Grasps {
    pub fn new(hands: &[HandShape; 2], shape: &crate::gun::Shape) -> Self {
        let l = &hands[0];
        let seat = |q: Q, at: V3| Pose::from_parts(at - q * l.grip, q);
        // Base in the heel of the palm, first finger up the front edge.
        let tilt = rot_x(atan2(UP.z, UP.y));
        let body = Solid { at: Pose::from_parts(UP * -0.062 + FORE * 0.0125, tilt), half: v3(0.0112, 0.0622, 0.0165), round: 0.004 };
        // Turns of the hand about the well and up along it that keep the wrist easy from belt to gun.
        let (a, b) = (-0.514, 0.510);
        let across = V3::X * cos(a) - FORE * sin(a);
        let palm = -(FORE * cos(a) + V3::X * sin(a)) * cos(b) + UP * sin(b);
        let mag = seat(l.facing(across, palm), UP * -0.106 + FORE * 0.012 - across * 0.010);
        let mut mb = LAX;
        for f in 2..5 { mb[f] = l.wrap(f, &mag, &[body]); }
        mb[INDEX] = [0.12, 0.10, 0.05, 0.0];
        mb[THUMB] = [0.25, 0.2, 0.2, 0.0];
        // Over the top from the left, thumb toward the shooter.
        let skew = 1.076;
        let slide = seat(l.facing(-V3::Z * cos(skew) - V3::X * sin(skew), -V3::Y), v3(0.004, -0.004, -0.040));
        let blocks: Vec<Solid> = shape.slide.iter().map(|b| Solid { at: b.at, half: b.half, round: 0.002 }).collect();
        let mut sb = LAX;
        for f in 0..5 { sb[f] = l.wrap(f, &slide, &blocks); }
        // Round the front of the gun from its left, fingers over the top, so that the grip stays free for the other hand.
        let over = seat(l.facing(-V3::Z, -V3::X), v3(0.004, -0.008, 0.092));
        let all: Vec<Solid> = shape.frame.iter().chain(&shape.slide).map(|b| Solid { at: b.at, half: b.half, round: 0.002 }).collect();
        let mut ob = LAX;
        for f in 1..5 { ob[f] = l.wrap(f, &over, &all); }
        // The thumb under the front of the frame, well clear of the trigger.
        ob[THUMB] = l.lay(THUMB, &over, v3(-0.004, -0.0257 - l.flesh[THUMB][2].1, 0.068), &STRAIGHT, &all);
        // Heel of the palm under the base plate.
        let base = UP * -0.1245 + FORE * 0.0125;
        let q = l.facing((V3::X * cos(0.139) + FORE * sin(0.139) + UP * 0.6).normalize(), UP);
        let palm = Pose::from_parts(base - UP * 0.018 - q * l.grip, q);
        let gun = grip_pair(hands, shape);
        let (r, trigger) = (&hands[1], arr(shape.grips.trigger_pad));
        // Beside the trigger's middle, flesh against its face.
        let to = trigger + v3(-0.003, 0.0, r.pad(INDEX) - r.flesh[INDEX][2].0.length());
        let press = std::array::from_fn(|n| r.lay(INDEX, &gun[1].0, to - V3::Z * CLICK * n as f64, &[0.05, 0.8, 0.3, 0.0], &all));
        Grasps { gun, over: (over, ob), mag: (mag, mb), slide: (slide, sb), palm: (palm, FLAT), press, trigger, solid: all }
    }
}

impl Grasps {
    /// The index finger on the trigger, for where the trigger's pad is.
    pub fn press(&self, pad: V3) -> Bend {
        let s = ((self.trigger.z - pad.z) / CLICK).clamp(0.0, 3.999);
        let (n, t) = (s as usize, s % 1.0);
        std::array::from_fn(|k| self.press[n][k] + (self.press[n + 1][k] - self.press[n][k]) * t)
    }
}

/// A magazine on the belt and the friction that keeps it there.
#[derive(Clone, Copy, Debug)]
pub struct Spare { pub mag: usize, pub hold: u32 }

pub(super) const HANDS: [usize; 2] = [HAND_L, HAND_R];

pub fn body_pose(w: &World, b: u32) -> Pose { Pose::from_parts(w.origin(b), w.kin[b as usize].q) }

/// Fingers on their way to closing on something.
/// A live round is in the chamber and the slide is home.
fn ready(m: &AnyGun) -> bool { m.in_battery() && m.chambered().is_some_and(|r| !r.spent) }
fn half(b: &[Bend; 5]) -> [Bend; 5] { std::array::from_fn(|f| std::array::from_fn(|k| 0.5 * (OPEN[f][k] + b[f][k]))) }

pub(super) fn off(want: &Pose, is: &Pose) -> (f64, f64) { ((want.translation - is.translation).length(), qlog(want.rotation * is.rotation.conjugate()).length()) }

impl Shooter {
    pub fn ask(&mut self, p: &Person, w: &World, act: Act) {
        use Step::*;
        if let Act::Fetch(b) = act { self.fetch(p, w, b); return; }
        let Some(g) = self.gun else { return };
        if self.jobs.iter().any(|j| *j != Regrip) && act != Act::Drop { return; }
        let gun = &w.guns[g].mech;
        // A full gun is left alone, however often it is asked for.
        let full = gun.well().is_some_and(|m| gun.magazine_count() >= m.capacity as usize) && (gun.locked_open() || ready(gun));
        if act == Act::Ready && full { return; }
        let stuck = !gun.locked_open() && !ready(gun) && gun.magazine_count() > 0;
        let act = if act == Act::Ready { if stuck { Act::Clear } else { Act::Reload } } else { act };
        // The drills are for guns that take a magazine.
        if act != Act::Drop && gun.well().is_none() || act == Act::Reload && self.pouch.is_empty() { return; }
        let row: &[Step] = match act {
            Act::Reload => &[Fetch, Bring, Seat, Latch, Regrip],
            Act::Rack => &[Reach, Pull, LetGo, Regrip],
            Act::PressCheck => &[Reach, Peek, LetGo, Regrip],
            Act::Clear => &[Tap, Reach, Pull, LetGo, Regrip],
            Act::Drop => &[Drop],
            Act::Ready | Act::Fetch(_) => unreachable!(),
        };
        self.set_out(row);
        self.mends = if act == Act::Drop { 0 } else { 6 };
    }

    /// What the gun still wants before it can fire, as the hands feel it. `late`: the slide has had the time to go by itself.
    fn lacks(&self, w: &World, late: bool) -> Option<&'static [Step]> {
        use Step::*;
        let m = &w.guns[self.gun?].mech;
        if !m.has_magazine() { return (!self.pouch.is_empty()).then_some(&[Fetch, Bring, Seat, Latch, Regrip]); }
        if m.magazine_travel().is_some_and(|x| !x.2) { return Some(&[Tap, Regrip]); }
        let waits = !late && (m.locked_open() || !m.in_battery());
        (m.magazine_count() > 0 && !ready(m) && !waits).then_some(&[Reach, Pull, LetGo, Regrip])
    }

    /// The step is through. Whoever loads a gun does not stop before it is loaded, though not for ever.
    fn done(&mut self, w: &World, late: bool) {
        match self.lacks(w, late) {
            Some(row) if self.mends > 0 => { self.mends -= 1; self.instead(row); }
            _ => self.next(),
        }
    }

    pub(super) fn at_work(&self) -> bool { self.gun.is_some() && !matches!(self.jobs.front(), None | Some(Step::Regrip | Step::Drop)) }

    /// Whether the step under way sends this hand somewhere.
    pub(super) fn sent(&self, i: usize) -> bool {
        match self.jobs.front() {
            None | Some(Step::Go) => false,
            Some(Step::Down | Step::Take | Step::Rise) => self.stoop.is_some() || self.seek.is_some_and(|s| s.hand == i),
            Some(Step::Pass) => i == 1,
            _ => i == 0,
        }
    }

    pub(super) fn set_out(&mut self, row: &[Step]) { self.jobs = row.iter().copied().collect(); self.job_t = 0.0; }


    fn next(&mut self) { self.jobs.pop_front(); self.job_t = 0.0; self.hands[0].settle(); }

    fn instead(&mut self, row: &[Step]) { self.set_out(row); self.hands[0].settle(); }

    /// The belt that far round from the buckle, in the axes of the pelvis: its upper edge, the way out, and how far out the hip is.
    fn belt(&self, p: &Person, w: &World, round: f64) -> (f64, V3, f64) {
        let hull = &w.colliders[w.bodies[p.seg[0] as usize].colliders[0] as usize].shape;
        let top = p.def.hulls[NAMES[0]].iter().map(|h| h[1]).fold(f64::MIN, f64::max) - p.def.joint(0).y;
        let dir = rot_y(round) * V3::Z;
        let from = v3(0.0, top - 0.07, 0.0) + dir * 0.5;
        (top, dir, hull.cast_local_ray(&Ray::new(from, -dir), 0.5, true).map_or(0.14, |t| 0.5 - t))
    }

    /// Put live rounds for a gun without a magazine in loops on the belt, where magazines would be.
    pub fn stock_loops(&mut self, p: &Person, w: &mut World, gun: usize, count: usize) {
        let pel = p.seg[0];
        for n in 0..count {
            let (top, dir, skin) = self.belt(p, w, 0.45 + 0.17 * n as f64);
            // Heads up, clear of the hip and of each other.
            let q = Q::from_mat3(&M3::from_cols(dir.cross(V3::Y), dir, -V3::Y)).normalize();
            let local = Pose::from_parts(v3(0.0, top + 0.012, 0.0) + dir * (skin + 0.018), q);
            let there = body_pose(w, pel) * local;
            let i = gun::add_loose(w, gun, gun::gunmech::Round::live(0.0), there.translation, there.rotation);
            let b = w.rounds[i].body;
            let rel = body_pose(w, pel).inv_mul(&Pose::from_parts(w.kin[b as usize].x, w.kin[b as usize].q));
            let mut t = Hold::new(pel, b, rel.translation - w.bodies[pel as usize].com, V3::ZERO, rel.rotation);
            (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (4.0e3, 6.0, 1.0, 0.002, 12.0, 0.2);
            w.holds.push(t);
            for s in [0, 1, 14, 18] { w.keep_apart(p.seg[s], b); }
            self.loops.push((i, w.holds.len() as u32 - 1));
        }
        w.sleep_now_dirty();
    }

    /// Put loaded magazines on the belt over the hip of the support hand.
    pub fn stock(&mut self, p: &Person, w: &mut World, mags: &[usize]) {
        let pel = p.seg[0];
        let at = body_pose(w, pel);
        for (n, &mag) in mags.iter().enumerate() {
            let (top, dir, skin) = self.belt(p, w, 0.75 + 0.36 * n as f64);
            // Bullets forward, base up, a finger's breadth of cloth and leather between it and the hip.
            let (u, x) = (-V3::Y, -dir);
            let f = x.cross(u);
            let q = Q::from_mat3(&(M3::from_cols(x, u, f) * M3::from_cols(V3::X, UP, FORE).transpose())).normalize();
            let base = v3(0.0, top - 0.005, 0.0) + dir * (skin + 0.026);
            let local = Pose::from_parts(base - q * (UP * -0.1245 + FORE * 0.0125), q);
            let there = at * local;
            let b = w.mags[mag].body;
            let com = w.bodies[b as usize].com;
            let k = &mut w.kin[b as usize];
            k.q = there.rotation;
            k.rot = M3::from_quat(k.q);
            k.x = there.transform_point(com);
            k.v = V3::ZERO;
            k.w = V3::ZERO;
            let mut t = Hold::new(pel, b, local.transform_point(com) - w.bodies[pel as usize].com, V3::ZERO, q);
            (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (2.0e4, 30.0, 12.0, 0.03, 45.0, 3.0);
            w.holds.push(t);
            for s in [0, 1, 14, 18] { w.keep_apart(p.seg[s], b); }
            for &m in &mags[..n] { let o = w.mags[m].body; w.keep_apart(o, b); }
            self.pouch.push(Spare { mag, hold: w.holds.len() as u32 - 1 });
        }
        w.sleep_now_dirty();
    }

    /// Close a hand on the gun or a magazine where the hand is now. The grip then works itself into place.
    pub(super) fn grasp(&mut self, p: &Person, w: &mut World, i: usize, on: On) {
        let (b, seat) = match on { On::Gun => (w.guns[self.gun.unwrap()].body, self.grasps.gun[i].0), On::Mag(m) => (w.mags[m].body, self.grasps.mag.0), _ => { self.hands[i].on = on; return; } };
        self.lost.retain(|l| *l != b);
        let hand = p.seg[HANDS[i]];
        let rel = body_pose(w, b).inv_mul(&body_pose(w, hand));
        let at = rel.transform_point(self.shape[i].grip);
        let mut t = Hold::new(hand, b, self.shape[i].grip - w.bodies[hand as usize].com, at - w.bodies[b as usize].com, rel.rotation.conjugate());
        (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (500.0, 10.0, 0.5, 0.01, 1.0, 0.1);
        w.holds.push(t);
        let h = &mut self.hands[i];
        h.hold = Some(w.holds.len() as u32 - 1);
        h.on = on;
        h.seat = seat;
        h.grip = 1.0;
        h.to = match on { On::Gun => self.grasps.gun[i].1, _ => self.grasps.mag.1 };
        w.keep_apart(hand, b);
        // Hands that lie round each other touch the other's wrist all along.
        for (a, b) in [(HAND_L, HAND_R), (HAND_L, HAND_R - 1), (HAND_L - 1, HAND_R)] { w.keep_apart(p.seg[a], p.seg[b]); }
        if let On::Mag(_) = on { w.keep_apart(p.seg[HAND_R], b); w.keep_apart(p.seg[HAND_L - 1], b); w.keep_apart(p.seg[HAND_R - 1], b); }
    }

    /// Fingers of hand `i` closed on the gun from `seat`, the thumb across from them.
    pub(super) fn close_on(&self, i: usize, seat: &Pose) -> [Bend; 5] {
        let mut b = [[0.3, 0.35, 0.3, 0.0]; 5];
        for f in 1..5 { b[f] = self.shape[i].wrap(f, seat, &self.grasps.solid); }
        b
    }

    pub(super) fn let_go(&mut self, w: &mut World, i: usize) {
        let h = &mut self.hands[i];
        if let Some(t) = h.hold.take() { w.holds[t as usize].alive = false; }
        h.on = On::Nothing;
        h.squeeze = 0.0;
        h.grip = 0.0;
        h.push = V3::ZERO;
    }

    /// Grip strength follows the order within a twentieth of a second, and sets how firmly each hand has what it holds.
    pub(super) fn hold_on(&mut self, p: &mut Person, w: &mut World, dt: f64) {
        let left = p.harm.grip(w.tick, w.rates.h);
        // The jolt makes both hands clench a moment later.
        let clench = 0.10 * sin(PI * ((self.since_shot - 0.05) / 0.25).clamp(0.0, 1.0));
        for i in 0..2 {
            let j = [8, 12][i];
            let whole = |m: &Muscle| (m.cap_neg.x + m.cap_pos.x) * 0.5;
            let can = p.tone * p.vigor * left[i] * whole(&p.muscles[j]).min(whole(&p.muscles[j - 1]).max(0.2)) * (1.0 + 0.06 * self.chance[2 + i] + clench) * if self.hands[i].on == On::Gun { self.order.firm } else { 1.0 };
            let h = &mut self.hands[i];
            h.squeeze += (h.grip * can - h.squeeze) * (dt / 0.045).min(1.0);
            for f in 0..5 { for k in 0..4 { let e = h.to[f][k] - h.bend[f][k]; h.bend[f][k] += e.clamp(-14.0 * dt, 14.0 * dt); } }
            let s = h.squeeze;
            h.shown = h.bend;
            let Some(t) = h.hold else { continue };
            let seat = h.seat;
            let body = match h.on { On::Mag(m) => w.mags[m].body, _ => w.guns[self.gun.unwrap()].body };
            let (hand, com) = (p.seg[HANDS[i]] as usize, w.bodies[body as usize].com);
            let hc = w.bodies[hand].com;
            let is = body_pose(w, hand as u32).inv_mul(&body_pose(w, body));
            for f in 0..5 {
                let pad = self.shape[i].inside(f, &self.shape[i].finger(f, &h.bend[f]), 2, 0.55);
                let e = is.transform_point(seat.transform_point(pad)) - pad;
                h.shown[f] = self.shape[i].along(f, &h.bend[f], e.clamp_length_max(0.015) * (s * 2.0).min(1.0));
            }
            let t = &mut w.holds[t as usize];
            let (k, c, ka, ca, f, m) = match (h.on, i) { (On::Mag(_), _) => (2.0e4, 90.0, 60.0, 0.4, 140.0, 6.0), (_, 1) => (7.5e4, 230.0, 105.0, 1.2, 570.0, 24.0), _ => (4.2e4, 145.0, 60.0, 0.72, 390.0, 14.0) };
            // Flesh and tendons are the stiffer the harder they are pressed.
            let soft = s.max(0.0).powi(2);
            t.k = k * (0.01 + 0.99 * soft);
            t.c = c * (0.03 + 0.97 * soft);
            t.ka = ka * (0.01 + 0.99 * soft);
            t.ca = ca * (0.02 + 0.98 * soft);
            t.f_max = f * s;
            t.t_max = m * s;
            // A grip that has shifted is worked back to where it belongs.
            let g = self.shape[i].grip;
            let step = 0.25 * dt * s;
            t.la += (g - hc - t.la).clamp_length_max(step);
            t.lb += (seat.transform_point(g) - com - t.lb).clamp_length_max(step);
            let e = qlog(seat.rotation.conjugate() * t.q_ab.conjugate());
            t.q_ab = (qexp(e.clamp_length_max(4.0 * dt * s)) * t.q_ab).normalize();
        }
        // A hand without strength does not have the gun any more.
        for i in 0..2 { if self.hands[i].hold.is_some() && self.hands[i].squeeze < 0.06 { self.let_go(w, i); } }
        if let Some(g) = self.gun {
            if self.hands.iter().all(|h| h.on != On::Gun) { w.guns[g].touch = Touch::default(); let b = w.guns[g].body; self.part(p, w, b); self.gun = None; self.jobs.clear(); self.finger.on = false; }
        }
        // A magazine that slides out of the grip leaves from between the hands.
        while self.known < w.mags.len() {
            let b = w.mags[self.known].body;
            if self.gun.is_some_and(|g| (w.kin[b as usize].x - w.kin[w.guns[g].body as usize].x).length() < 0.3) { self.part(p, w, b); }
            self.known += 1;
        }
        // Once apart, a hand meets the other forearm again.
        for (a, b) in [(HAND_L, HAND_R - 1), (HAND_R, HAND_L - 1)] {
            let (x, y) = (w.kin[p.seg[a] as usize].x, w.kin[p.seg[b] as usize].x);
            if (x - y).length() > 0.36 { w.let_meet(p.seg[a], p.seg[b]); }
        }
        // What has left the hands can be bumped into again once it is clear of them.
        self.lost.retain(|&b| {
            let x = w.kin[b as usize].x;
            let clear = [HAND_L, HAND_R].iter().all(|&s| (w.kin[p.seg[s] as usize].x - x).length() > 0.19);
            if clear { for s in HANDS { for s in [s, s - 1] { w.let_meet(p.seg[s], b); } } }
            !clear
        });
    }

    /// Let something go from the hands without its being knocked away by them.
    pub(super) fn part(&mut self, p: &Person, w: &mut World, b: u32) {
        for s in HANDS { for s in [s, s - 1] { w.keep_apart(p.seg[s], b); } }
        self.lost.push(b);
    }

    /// One control tick of the drill under way. `gun` is where the gun really is.
    pub(super) fn work(&mut self, p: &mut Person, w: &mut World, chest: &Pose, dt: f64) {
        self.gaze = None;
        self.thumb = [0.0; 2];
        let Some(g) = self.gun else { self.seek(p, w, dt); return };
        let gun = w.guns[g].pose(w);
        // Hands are sent to where the gun is meant to be, and to how far it usually is from there, not after its shaking.
        let gap = self.goal.inv_mul(&gun);
        let k = dt / 0.12;
        self.gap = Pose::from_parts(self.gap.translation.lerp(gap.translation, k), mix(self.gap.rotation, gap.rotation, k));
        let calm = self.goal * self.gap;
        // Without a left hand that can hold there is only shooting to be done, and it comes back when it can.
        let able = p.tone * p.harm.grip(w.tick, w.rates.h)[0];
        if able < 0.2 { self.jobs.retain(|j| matches!(j, Step::Drop | Step::Rise)); }
        if self.jobs.is_empty() && !self.sprawls && self.hands[1].on == On::Gun && self.hands[0].on == On::Nothing && able > 0.4 && !p.instinct.as_ref().is_some_and(|d| d.at_work(0)) { self.jobs.push_back(Step::Regrip); self.job_t = 0.0; }
        let well = w.guns[g].mech.well().map_or((V3::ZERO, -V3::Y, 0.0), |m| (m.origin, m.axis, m.well_length));
        let mouth = well.2 + 0.013;
        if self.hands[1].on == On::Gun && self.jobs.front() != Some(&Step::Rise) { self.hands[1].to = self.grasps.gun[1].1; }
        self.job_t += dt;
        let t = self.job_t;
        let hand = body_pose(w, p.seg[HAND_L]);
        let in_well = |deep: f64| Pose::from_parts(well.0 + well.1 * deep, Q::IDENTITY);
        let well = gun.transform_point(well.0 + well.1 * mouth);
        match self.jobs.front().copied() {
            None => {}
            Some(Step::Fetch) => {
                let held = matches!(self.hands[0].on, On::Mag(_));
                if self.hands[0].on == On::Gun { self.hands[0].grip = 0.0; }
                let gone = !w.guns[g].mech.has_magazine();
                if !gone && self.aim.work.x > 0.2 { self.thumb[0] = 32.0; }
                if held {
                    // Draw it clear of the pouch.
                    if self.hands[0].squeeze > 0.55 && gone { self.next(); }
                } else if self.hands[0].on == On::Nothing {
                    let Some(&spare) = self.pouch.first() else { self.instead(&[Step::Regrip]); return };
                    for s in &self.pouch { let b = w.mags[s.mag].body; w.keep_apart(p.seg[HAND_L], b); w.keep_apart(p.seg[HAND_L - 1], b); }
                    let b = w.mags[spare.mag].body;
                    let at = body_pose(w, b) * self.grasps.mag.0;
                    let far = at.translation - hand.translation;
                    let flat_ = v3(far.x, 0.0, far.z).length();
                    self.hands[0].goal = Pose::from_parts(at.translation + V3::Y * (1.2 * (flat_ - 0.02)).clamp(0.0, 0.10), at.rotation);
                    self.hands[0].to = OPEN;
                    let (d, a) = off(&at, &hand);
                    if d < 0.05 { let h = self.hands[0].goal; self.hands[0].steer(&h, &hand, 0.09, 6.0, dt); }
                    if d < 0.034 && a < 0.6 {
                        self.grasp(p, w, 0, On::Mag(spare.mag));
                        w.holds[spare.hold as usize].alive = false;
                        self.pouch.remove(0);
                        self.hands[0].settle();
                    }
                }
            }
            Some(Step::Bring) => {
                let On::Mag(i) = self.hands[0].on else { self.instead(&[Step::Fetch, Step::Bring, Step::Seat, Step::Latch, Step::Regrip]); return };
                self.gaze = Some(well);
                let b = w.mags[i].body;
                let (deep, aside, tilt) = w.guns[g].line_up(w, b);
                // Come at it from below, not through the side of the grip.
                let plan = (self.hands[0].goal.translation - self.hands[0].at.translation).length();
                let near = if t < 0.02 || plan > 0.10 { mouth + 0.09 } else { mouth + 0.025 };
                self.deep = if t < 0.02 { near } else { self.deep + (near - self.deep).clamp(-0.8 * dt, 2.0 * dt) };
                let wait = self.deep;
                self.hands[0].goal = calm * in_well(wait) * self.grasps.mag.0;
                self.hands[0].steer(&(gun * in_well(wait)), &body_pose(w, b), 0.09, 5.0, dt);
                let slip = w.point_vel(b, w.origin(b)) - w.point_vel(w.guns[g].body, w.origin(b));
                if aside < 0.014 && tilt < 0.25 && (deep - mouth - 0.025).abs() < 0.03 && slip.length() < 0.5 { self.jobs.pop_front(); self.job_t = 0.0; self.deep = deep; }
            }
            Some(Step::Seat) => {
                self.gaze = Some(well);
                match self.hands[0].on {
                    On::Mag(i) => {
                        let b = w.mags[i].body;
                        let (is, aside, tilt) = w.guns[g].line_up(w, b);
                        // Wait at the mouth until it will go in, and back off when it catches on the lip.
                        // Stood on the lip without going in, it is taken off again and brought closer to the middle.
                        let (near, straight) = if t > 0.25 { (0.004, 0.11) } else { (0.007, 0.2) };
                        let stop = if is > mouth - 0.008 && (aside > near || tilt > straight) { mouth + 0.006 } else { is - 0.05 };
                        self.deep = (self.deep - 0.8 * dt).max(stop);
                        let deep = self.deep;
                        self.hands[0].goal = calm * in_well(deep) * self.grasps.mag.0;
                        // Too deep while still off line it presses on the lip and stays there, so it is taken back.
                        self.hands[0].steer(&(gun * in_well(if stop > mouth { is.max(deep) } else { is })), &body_pose(w, b), 0.09, 6.0, dt);
                        if t > 1.0 || aside > 0.03 { self.instead(&[Step::Bring, Step::Seat, Step::Latch, Step::Regrip]); }
                    }
                    On::Base => { self.jobs.pop_front(); self.job_t = 0.0; }
                    _ => self.instead(&[Step::Fetch, Step::Bring, Step::Seat, Step::Latch, Step::Regrip]),
                }
            }
            Some(Step::Latch) => {
                // A full magazine under a closed slide wants a good push, and more of it the longer it does not catch.
                self.hands[0].goal = calm * in_well(-0.012 - (0.2 * (t - 0.08)).clamp(0.0, 0.06)) * self.grasps.mag.0;
                let home = w.guns[g].mech.magazine_travel().is_some_and(|m| m.2);
                let mech = &w.guns[g].mech;
                // A knock can let the slide go by itself. See where it ends up first.
                let still = mech.locked_open() || mech.in_battery() || t > 0.25;
                if home && still || t > 0.7 {
                    self.hands[0].on = On::Nothing;
                    self.hands[0].grip = 0.0;
                    self.done(w, false);
                }
            }
            Some(Step::Tap) => {
                if self.hands[0].on == On::Gun { self.hands[0].grip = 0.0; return; }
                if let On::Mag(_) = self.hands[0].on { self.let_go(w, 0); }
                self.hands[0].to = FLAT;
                let under = |by: f64| calm * in_well(by) * self.grasps.palm.0;
                if self.hands[0].on == On::Nothing {
                    let ready = under(0.075);
                    self.hands[0].goal = ready;
                    let (d, a) = off(&ready, &hand);
                    if d < 0.025 && a < 0.5 { self.hands[0].on = On::Base; self.hands[0].grip = 1.0; self.job_t = 0.0; }
                } else {
                    self.hands[0].goal = under(-0.03);
                    if self.hands[0].push.length() > 70.0 || t > 0.35 {
                        self.hands[0].on = On::Nothing;
                        if self.jobs.get(1) == Some(&Step::Reach) && w.guns[g].mech.magazine_travel().is_some_and(|x| x.2) { self.next(); } else { self.done(w, false); }
                    }
                }
            }
            Some(Step::Reach) => {
                if matches!(self.hands[0].on, On::Gun | On::Mag(_)) { self.hands[0].grip = 0.0; return; }
                let slide = Pose::from_parts(V3::Z * w.guns[g].mech.worked().0, Q::IDENTITY);
                let at = calm * slide * self.grasps.slide.0;
                self.gaze = Some(gun.transform_point(v3(0.0, 0.0, 0.0)));
                if self.hands[0].on == On::Nothing {
                    // Come down on it from above and behind.
                    let far = off(&at, &hand).0;
                    // From below it goes round the outside, not through the other hand.
                    let low = (((at.translation - hand.translation).dot(gun.rotation * V3::Y) - 0.07) / 0.05).clamp(0.0, 1.0);
                    self.hands[0].goal = Pose::from_parts(at.translation + gun.rotation * (v3(0.02, 1.0, 0.0) * (0.8 * (far - 0.03)).clamp(0.0, 0.05) + V3::X * (0.12 * low)), at.rotation);
                    self.hands[0].to = OPEN;
                    if far < 0.05 { self.hands[0].steer(&at, &hand, 0.09, 7.0, dt); }
                    if far < 0.014 && off(&at, &hand).1 < 0.4 {
                        self.hands[0].on = On::Slide;
                        self.hands[0].grip = 1.0;
                        self.hands[0].to = self.grasps.slide.1;
                        self.hands[0].anchor = gun.inverse_transform_point(hand.transform_point(self.shape[0].grip)) - V3::Z * w.guns[g].mech.worked().0;
                    }
                } else {
                    self.hands[0].goal = at;
                    if self.hands[0].squeeze > 0.7 { self.jobs.pop_front(); self.job_t = 0.0; }
                }
            }
            Some(Step::Pull | Step::Peek) => {
                if t < 1.5 * dt { self.deep = 0.0; }
                let back = -w.guns[g].mech.worked().0;
                let peek = self.jobs.front() == Some(&Step::Peek);
                // All the way back for a round, or a finger's breadth to look, held there against the spring by feel.
                if peek {
                    self.gaze = Some(gun.transform_point(v3(-0.01, 0.005, 0.02)));
                    let open = if t < 0.75 { 0.014 } else { 0.0 };
                    self.deep = (self.deep + (12.0 * (open - back)).clamp(-0.5, 0.25) * dt).clamp(0.0, 0.09);
                } else { self.deep = (self.deep + 1.6 * dt).min(0.13); }
                let held = self.hands[0].anchor - self.grasps.slide.0.transform_point(self.shape[0].grip);
                self.hands[0].goal = calm * Pose::from_translation(held - V3::Z * self.deep) * self.grasps.slide.0;
                if if peek { t > 0.8 && w.guns[g].mech.in_battery() || t > 1.4 } else { back > 0.0440 || t > 0.7 } { self.jobs.pop_front(); self.job_t = 0.0; }
            }
            Some(Step::LetGo) => {
                self.hands[0].grip = 0.0;
                self.hands[0].to = OPEN;
                self.hands[0].goal = calm * Pose::from_parts(v3(0.02, 0.03, -0.09), Q::IDENTITY) * self.grasps.slide.0;
                if self.hands[0].squeeze < 0.25 { self.hands[0].on = On::Nothing; }
                if t > 0.14 { self.hands[0].on = On::Nothing; self.next(); }
            }
            Some(Step::Regrip) => {
                let gun = &w.guns[g];
                if gun.mech.locked_open() && gun.mech.magazine_count() > 0 { self.thumb[1] = 45.0; }
                match self.hands[0].on {
                    On::Gun => if self.hands[0].squeeze > 0.6 || t > 1.0 {
                        if self.mends == 0 || self.lacks(w, true).is_none() { self.next(); } else if t > 0.8 { self.done(w, true); }
                    },
                    On::Nothing => {
                        // The hand goes along beside the gun on its way out, a little ahead of it, and closes in as the
                        // gun comes upright. It never gets before the muzzle.
                        let soon = (self.aim.work.x + self.aim.work.v * 0.12).clamp(0.0, 1.0);
                        let (there, roll) = (self.stance(p, chest, self.aim.yaw.x, self.aim.pitch.x, self.aim.up.x, soon), cant(soon));
                        let aside = v3(0.06, -0.04, 0.0) * (roll / cant(1.0));
                        // Once the gun is upright it is met where it is, not where one hand was meant to bring it.
                        let real = gun.pose(w);
                        let at = real * self.grasps.gun[0].0;
                        let (d, a) = off(&at, &hand);
                        let near = (1.0 - (roll / 0.3).min(1.0)) * ((0.16 - d) / 0.04).clamp(0.0, 1.0);
                        let there = Pose::from_parts(there.translation.lerp(real.translation, near), mix(there.rotation, real.rotation, near));
                        self.hands[0].goal = there * Pose::from_parts(V3::ZERO, qexp(V3::Z * -roll)) * Pose::from_parts(aside, Q::IDENTITY) * self.grasps.gun[0].0;
                        self.hands[0].to = half(&self.grasps.gun[0].1);
                        if d < 0.05 { let h = self.hands[0].goal; self.hands[0].steer(&h, &hand, 0.09, 5.0, dt); }
                        if d < 0.03 && a < 0.35 { self.grasp(p, w, 0, On::Gun); self.hands[0].settle(); }
                    }
                    _ => self.let_go(w, 0),
                }
            }
            Some(Step::Rise) => {
                self.low = 0.0;
                if let Some(s) = self.stoop.as_mut() { s.over = None; }
                self.gaze = Some(gun.translation);
                for i in 0..2 { self.hang(p, w, i); }
                // Clear of the floor it is worked into the palm.
                if gun.translation.y > p.balance.floor + 0.22 { for i in 0..2 { if self.hands[i].on == On::Gun { let (seat, to) = if i == 1 { self.grasps.gun[1] } else { self.grasps.over }; self.hands[i].seat = seat; self.hands[i].to = to; } } }
                if self.hands.iter().any(|h| h.on == On::Gun && h.squeeze > 0.5) && self.stoop.as_ref().map_or(true, |s| s.deep.x < 0.4) { self.seek = None; self.next(); }
            }
            Some(Step::Pass) => {
                self.gaze = Some(gun.translation);
                let at = calm * self.grasps.gun[1].0;
                let hand = body_pose(w, p.seg[HAND_R]);
                if self.hands[1].on == On::Gun {
                    if self.hands[1].squeeze > 0.6 { self.hands[0].grip = 0.0; self.hands[0].to = OPEN; }
                    if self.hands[0].on != On::Gun { self.next(); }
                } else {
                    self.hands[1].goal = at;
                    self.hands[1].to = OPEN;
                    let (d, a) = off(&at, &hand);
                    if d < 0.05 { self.hands[1].steer(&at, &hand, 0.09, 5.0, dt); }
                    if d < 0.018 && a < 0.35 { self.grasp(p, w, 1, On::Gun); self.hands[1].settle(); }
                }
            }
            Some(Step::Go | Step::Down | Step::Take) => { self.jobs.pop_front(); }
            Some(Step::Drop) => { for h in &mut self.hands { h.grip = 0.0; h.to = OPEN; } }
        }
        // The thumb goes where it has to press.
        let gr = &self.grasps.gun[1].0;
        let grips = &w.guns[g].shape.grips;
        let press = if self.thumb[0] > 0.0 { Some(grips.mag_catch_thumb) } else if self.thumb[1] > 0.0 { Some(grips.slide_stop_thumb) } else { None };
        if let Some(at) = press { self.hands[1].to[THUMB] = self.shape[1].point_at(THUMB, self.hands[1].bend[THUMB], gr.inverse_transform_point(arr(at) + V3::X * 0.004)); }
    }

    /// Planned wrist poses for this tick.
    pub(super) fn send_hands(&mut self, p: &Person, w: &World, goal: &Pose, dt: f64) {
        let trunk = Trunk::of(p, w, self.girth);
        for i in 0..2 {
            let on_gun = self.hands[i].on == On::Gun;
            let seat = *goal * self.hands[i].seat;
            let hand = body_pose(w, p.seg[HANDS[i]]);
            let free = !self.busy()[i];
            let h = &mut self.hands[i];
            // An arm just claimed sets off from where it is.
            if free { h.at = hand; h.vel = V3::ZERO; h.spin = V3::ZERO; }
            h.felt += (h.push - h.felt) * (dt / 0.03);
            if on_gun { h.at = seat; h.vel = V3::ZERO; h.spin = V3::ZERO; h.along = V3::ZERO; h.goal = seat; h.was = seat.translation; } else {
                let grip = self.shape[i].grip;
                h.fly(dt, |at| trunk.out(at.transform_point(grip)));
            }
        }
    }

    /// Every base step: thumbs, trigger finger, and a hand on the slide or under the magazine press on the mechanism.
    pub(super) fn press(&mut self, p: &Person, w: &mut World, h: f64) {
        let k = &mut w.kin[p.seg[HAND_R] as usize];
        (k.f, k.t) = (V3::ZERO, V3::ZERO);
        let Some(g) = self.gun else { return };
        if let (Some(Step::Bring | Step::Seat), On::Mag(i)) = (self.jobs.front(), self.hands[0].on) {
            let guns = std::mem::take(&mut w.guns);
            guns[g].feel(w, i);
            w.guns = guns;
        }
        if self.jobs.front() == Some(&Step::Seat) {
            if let On::Mag(i) = self.hands[0].on {
                let mut guns = std::mem::take(&mut w.guns);
                let went = guns[g].guide(w, i);
                w.guns = guns;
                if went { self.hands[0].hold = None; self.hands[0].on = On::Base; }
            }
        }
        let at = self.gun_pose(w);
        let gun: &mut Gun = &mut w.guns[g];
        gun.touch = Touch::default();
        let strong = self.hands[1].squeeze;
        let f = &mut self.finger;
        f.force = 0.0;
        if f.on {
            let t = gun.mech.trigger();
            let (pad, v) = gun.mech.trigger_pad();
            let gone = t.pivot.z + t.pad_r * sin(t.pad_phase) - pad.z;
            f.force = (9.0e3 * (f.want - gone) + 9.0 * v.z).clamp(0.0, 70.0 * strong / self.order.firm.max(0.05));
            gun.touch.finger = f.force;
        }
        for k in 0..2 { self.pressed[k] += (self.thumb[k] * strong - self.pressed[k]) * (h / 0.03); }
        if self.pressed[0] > 0.5 { gun.touch.mag_catch = self.pressed[0]; }
        if self.pressed[1] > 0.5 { gun.touch.slide_stop = self.pressed[1]; }
        // What the fingers press with, the same hand feels in return: a grip does not push itself along.
        let grips = &gun.shape.grips;
        let (catch, stop) = (arr(grips.mag_catch_thumb), arr(grips.slide_stop_thumb));
        let down = if gun.mech.kind() == 0 { V3::Y } else { V3::X };
        let pushes = [
            (gun.mech.trigger_pad().0, V3::Z * gun.touch.finger),
            (catch, V3::X * (gun.touch.mag_catch * catch.x.signum())),
            (stop, down * gun.touch.slide_stop),
        ];
        let k = &mut w.kin[p.seg[HAND_R] as usize];
        (k.f, k.t) = pushes.iter().fold((V3::ZERO, V3::ZERO), |(f, t), &(x, push)| {
            let push = at.rotation * push;
            (f + push, t + (at.transform_point(x) - k.x).cross(push))
        });

        let hb = p.seg[HAND_L] as usize;
        if !matches!(self.hands[0].on, On::Slide | On::Base) {
            if self.hands[0].push != V3::ZERO { w.kin[hb].f = V3::ZERO; w.kin[hb].t = V3::ZERO; self.hands[0].push = V3::ZERO; }
            return;
        }
        let (gb, gq) = (self.gun_body(w), self.gun_pose(w));
        let hand = body_pose(w, hb as u32);
        let grip = hand.transform_point(self.shape[0].grip);
        let rel = gq.rotation.conjugate() * (w.point_vel(hb as u32, grip) - w.point_vel(gb, grip));
        let at = gq.inverse_transform_point(grip);
        let gun = &mut w.guns[g];
        let s = self.hands[0].squeeze;
        let force = if self.hands[0].on == On::Slide {
            let (z, v) = gun.mech.worked();
            let e = at - V3::Z * z - self.hands[0].anchor;
            let f = v3(6.0e3 * e.x + 40.0 * rel.x, 6.0e3 * e.y + 40.0 * rel.y, 2.4e4 * e.z + 60.0 * (rel.z - v));
            let lim = 210.0 * s;
            let l = f.length();
            // Fingers slip on the serrations past what they can hold.
            if l > lim { self.hands[0].anchor += e * (1.0 - lim / l); }
            let f = f.clamp_length_max(lim);
            gun.touch.slide = Some((f, at));
            f
        } else {
            let m = gun.mech.well().expect("a gun with a magazine");
            let tap = self.jobs.front() == Some(&Step::Tap);
            let seat = if tap { self.grasps.palm.0 } else { self.grasps.mag.0 };
            let deep = (gq.inv_mul(&(hand * seat.inverse())).translation - m.origin).dot(m.axis);
            let (is, v, _) = gun.mech.magazine_travel().unwrap_or((0.0, 0.0, true));
            let up = 2.2e4 * (is - deep) + 70.0 * (v - rel.dot(m.axis));
            let f = m.axis * -up.clamp(if tap { 0.0 } else { -12.0 * s }, if tap { 260.0 } else { 150.0 });
            gun.touch.magazine = f;
            f
        };
        let f = gq.rotation * force;
        self.hands[0].push = f;
        let k = &mut w.kin[hb];
        k.f = -f;
        k.t = (grip - k.x).cross(-f);
    }

    fn gun_body(&self, w: &World) -> u32 { w.guns[self.gun.unwrap()].body }
    fn gun_pose(&self, w: &World) -> Pose { w.guns[self.gun.unwrap()].pose(w) }
}
