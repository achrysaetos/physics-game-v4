//! Taking a gun up from the floor or a bench: walk to it, get down, close a hand on it, bring it up, settle both hands.
use super::handle::*;
use super::shooter::*;
use super::stoop::Stoop;
use super::*;

/// A gun meant to be picked up, by which hand, and since when.
#[derive(Clone, Copy, Debug)]
pub struct Seek { pub gun: usize, pub hand: usize, tries: u32, vel: [f64; 2],
    /// Where to stand and which way to face, settled at a glance on setting out and again if the gun moves.
    from: V3, face: Option<f64>,
    /// Seconds since the last step was let run out.
    rest: Option<f64> }

/// How a hand held out before the body points of itself: inward.
const INWARD: f64 = 0.35;
/// How far beside a gun on the floor the feet pass it.
const CLEAR: f64 = 0.32;
/// How far a wrist bends back without strain.
const EXTENDS: f64 = 0.7;
/// Farthest off a person will walk to fetch a gun.
const FAR: f64 = 4.0;

impl Shooter {
    /// Where the hand can take a gun that lies there: its fingers point down as far as the wrist asks of an arm that comes
    /// from above, turned about the fist's own axis. Gun axes.
    fn from_above(&self, p: &Person, w: &World, i: usize, gun: &Pose, seat: &Pose) -> Pose {
        let s = &self.shape[i];
        let q = gun.rotation * seat.rotation;
        let grip = (gun * seat).transform_point(s.grip);
        let axis = (q * s.axis).normalize();
        let across = |v: V3| (v - axis * v.dot(axis)).normalize_or_zero();
        let hand = across(q * s.grip);
        let arm = across(grip - w.origin(p.seg[HANDS[i] - 2]));
        let bent = atan2(hand.cross(arm).dot(axis), hand.dot(arm));
        let turn = bent.signum() * (bent.abs() - EXTENDS).clamp(0.0, 1.2);
        let mut at = Pose::from_translation(V3::ZERO);
        at.rotation = (qexp(axis * turn) * q).normalize();
        // As deep as the floor lets the fingers go.
        let hull = &w.colliders[w.bodies[p.seg[HANDS[i]] as usize].colliders[0] as usize].shape;
        let low = hull.compute_aabb(&at).mins.y;
        at.translation = grip - at.rotation * s.grip;
        at.translation.y = at.translation.y.max(ground_at(p, w, grip) + 0.004 - low);
        gun.inv_mul(&at)
    }

    /// Fetch a gun that nobody holds: the one that is body `b`, or the nearest when `b` is 0.
    pub fn fetch(&mut self, p: &Person, w: &World, b: u32) {
        if self.gun.is_some() || self.seek.is_some() { return; }
        let at = flat(p.com(w).0);
        let held = |g: &crate::gun::Gun| w.people.iter().any(|q| q.shooter.as_ref().and_then(|s| s.gun).is_some_and(|h| w.guns[h].body == g.body));
        let far = |g: usize| (flat(w.origin(w.guns[g].body)) - at).length();
        let Some(gun) = (0..w.guns.len()).filter(|&g| (b == 0 || w.guns[g].body == b) && !held(&w.guns[g]) && far(g) < FAR).min_by(|&a, &b| far(a).total_cmp(&far(b))) else { return };
        // The hand whose palm comes down on the side that lies uppermost.
        let up = (w.kin[w.guns[gun].body as usize].q * V3::X).y;
        let can = p.harm.grip(w.tick, w.rates.h);
        let hand = if can[0] < 0.2 || (up < 0.3 && can[1] >= 0.2) { 1 } else { 0 };
        self.seek = Some(Seek { gun, hand, tries: 0, vel: p.cmd.vel, from: w.origin(w.guns[gun].body), face: None, rest: None });
        self.set_out(&if hand == 1 { [Step::Go, Step::Down, Step::Take, Step::Rise, Step::Regrip].to_vec() } else { [Step::Go, Step::Down, Step::Take, Step::Rise, Step::Pass, Step::Regrip].to_vec() });
    }

    fn give_up(&mut self, p: &mut Person, w: &mut World) {
        let Some(s) = self.seek.take() else { return };
        if self.gun.is_none() { let b = w.guns[s.gun].body; self.part(p, w, b); }
        self.jobs.clear();
        self.low = 0.0;
        p.cmd.vel = [0.0; 2];
    }

    /// Off the feet or out of reach: stand up, step back into place and get down once more.
    fn again(&mut self, p: &mut Person, w: &mut World) {
        let Some(s) = self.seek.as_mut() else { return };
        if s.tries > 1 { self.give_up(p, w); return; }
        s.tries += 1;
        (s.face, s.rest) = (None, None);
        self.low = 0.0;
        self.job_t = 0.0;
        if self.jobs.front() == Some(&Step::Take) { self.jobs.push_front(Step::Down); }
        self.jobs.push_front(Step::Go);
    }

    /// An arm with nothing to do while the body is bent over hangs from its shoulder.
    pub(super) fn hang(&mut self, p: &Person, w: &World, i: usize) {
        if self.stoop.is_none() || self.hands[i].on != On::Nothing { return; }
        let q = rot_y(yaw_of(w.kin[p.seg[0] as usize].q));
        let side = if i == 0 { 1.0 } else { -1.0 };
        let s = &self.shape[i];
        let top = w.origin(p.seg[HANDS[i] - 2]);
        let long = (w.origin(p.seg[HANDS[i]]) - w.origin(p.seg[HANDS[i] - 1])).length() + (w.origin(p.seg[HANDS[i] - 1]) - top).length();
        self.hands[i].goal = Pose::from_parts(top + q * v3(0.10 * side, -0.90 * long, 0.06), s.facing(q * V3::Z, q * V3::X * -side));
        self.hands[i].to = super::hands::LAX;
    }

    /// The steps up to where the gun is in the hand.
    pub(super) fn seek(&mut self, p: &mut Person, w: &mut World, dt: f64) {
        let Some(s) = self.seek else { self.jobs.clear(); return };
        self.job_t += dt;
        let (t, i) = (self.job_t, s.hand);
        let b = w.guns[s.gun].body;
        let gun = w.guns[s.gun].pose(w);
        let flat_on = if i == 1 { self.grasps.gun[1].0 } else { self.grasps.over.0 };
        let seat = if self.jobs.front() == Some(&Step::Go) { flat_on } else { self.from_above(p, w, i, &gun, &flat_on) };
        let grip = gun * seat;
        let at = grip.transform_point(self.shape[i].grip);
        self.gaze = Some(at);
        let com = p.com(w);
        // Someone else's wish to walk, or too weak a hand, ends it.
        if p.cmd.vel != s.vel || p.harm.grip(w.tick, w.rates.h)[i] * p.tone < 0.2 || (flat(at) - flat(com.0)).length() > FAR + 1.0 { let v = p.cmd.vel; self.give_up(p, w); if v != s.vel { p.cmd.vel = v; } return; }
        let hand = body_pose(w, p.seg[HANDS[i]]);
        self.hang(p, w, 1 - i);
        if let Some(s) = self.stoop.as_mut() { s.over = Some(at); }
        match self.jobs.front().copied() {
            Some(Step::Go) if self.stoop.is_some() => { self.low = 0.0; self.job_t = 0.0; }
            Some(Step::Go) => {
                let side = if i == 0 { 1.0 } else { -1.0 };
                // Stand so that the hand comes down on the grip without twisting far.
                let fingers = grip.rotation * self.shape[i].palm.cross(self.shape[i].axis) * -side;
                let straight = yaw_of_dir(flat(at) - flat(com.0));
                let best = yaw_of_dir(flat(fingers)) - INWARD * -side;
                let off = turn(best - straight);
                let face = s.face.filter(|_| (gun.translation - s.from).length() < 0.05).unwrap_or(straight + off - off.clamp(-0.7, 0.7));
                let q = rot_y(face);
                // At arm's length from a bench, right over what lies on the floor.
                let ahead = 0.20 + 0.27 * ((at.y - p.balance.floor - 0.3) / 0.4).clamp(0.0, 1.0);
                let spot = flat(at) - q * v3(0.30 * side, 0.0, ahead);
                let d = spot - flat(com.0);
                let near = d.length();
                // A walk runs out over a third of a second: it is let go where that ends on the spot.
                let ends = d - flat(com.1) * 0.25;
                let mut rest = s.rest.map(|t| t + dt);
                if rest.is_none() && (ends.length() < 0.07 || (near < 0.3 && ends.dot(d) < 0.0)) { rest = Some(0.0); p.cmd.anchor = [w.origin(p.seg[0]).x + com.1.x * 0.2, w.origin(p.seg[0]).z + com.1.z * 0.2]; }
                if rest.is_some_and(|t| t > 0.7) || (rest.is_some() && near > 0.45) { rest = None; }
                // Turn first, then walk.
                let turned = turn(yaw_of(w.kin[p.seg[0] as usize].q) - face).abs();
                let mut go = if rest.is_some() || (turned > 0.9 && near < 1.0) { V3::ZERO } else { d / near.max(1e-3) * (1.6 * near).clamp(0.35, 1.3) };
                // Round it, not over it: past the side on which the spot lies.
                let (from, u) = (flat(at) - flat(com.0), d.normalize_or_zero());
                let (on, off) = (from.dot(u), from - u * from.dot(u));
                if on > 0.0 && on < near && off.length() < CLEAR {
                    let away = if off.length() > 0.02 { -off.normalize() } else { u.cross(V3::Y) };
                    go = (from + away * CLEAR).normalize_or_zero() * go.length();
                }
                p.cmd.vel = [go.x, go.z];
                p.cmd.heading = if near > 1.0 { yaw_of_dir(d) } else { face };
                // In reach of an arm that hangs beside the knee.
                let l = rot_y(-yaw_of(w.kin[p.seg[0] as usize].q)) * (flat(at) - flat(com.0));
                let there = (l.x * side - 0.31).abs() < 0.10 && (l.z - ahead + 0.03).abs() < 0.12 && turned < 0.5 && flat(com.1).length() < 0.12;
                if there || (t > 5.0 && near < 0.3) {
                    self.stoop = Stoop::begin(p, w, i);
                    if self.stoop.is_some() { self.low = 0.05; p.cmd.vel = [0.0; 2]; self.job_t = 0.0; self.jobs.pop_front(); }
                } else if t > 9.0 { self.give_up(p, w); return; }
                if let Some(s) = self.seek.as_mut() { s.vel = p.cmd.vel; s.face = Some(face); s.from = gun.translation; s.rest = rest; }
            }
            Some(Step::Down) => {
                if self.stoop.is_none() { self.again(p, w); return; }
                self.low = Stoop::depth((at.y - w.origin(p.seg[FOOT_L]).y + p.def.joint(FOOT_L).y + 0.50) / p.def.height);
                for s in [HAND_L, HAND_R] { for s in [s, s - 1] { w.keep_apart(p.seg[s], b); } }
                self.hands[i].goal = Pose::from_parts(at + V3::Y * 0.10 - grip.rotation * self.shape[i].grip, grip.rotation);
                self.hands[i].to = OPEN;
                let deep = self.stoop.as_ref().map_or(0.0, |s| s.deep.x);
                if deep > 0.75 * self.low { self.jobs.pop_front(); self.job_t = 0.0; }
            }
            Some(Step::Take) => {
                if self.stoop.is_none() { self.again(p, w); return; }
                let h = &mut self.hands[i];
                let (d, a) = off(&grip, &hand);
                h.goal = Pose::from_parts(grip.translation + V3::Y * (1.2 * (flat(grip.translation - h.at.translation).length() - 0.03)).clamp(0.0, 0.10), grip.rotation);
                h.steer(&grip, &hand, 0.15, 6.0, dt);
                // What the arm cannot reach the legs have to.
                self.low = (self.low + (2.0 * (hand.translation.y - grip.translation.y - 0.02)).clamp(-0.5, 0.5) * dt).clamp(0.0, 1.0);
                // Fingers spread this wide rake in what the palm has not reached.
                if d < 0.055 && a < 0.7 {
                    w.wake(b);
                    self.gun = Some(s.gun);
                    self.gather = Some(0.0);
                    self.finger.fired = w.guns[s.gun].fired;
                    self.goal = gun;
                    self.gap = Pose::IDENTITY;
                    self.grasp(p, w, i, On::Gun);
                    self.hands[i].seat = seat;
                    self.hands[i].to = self.close_on(i, &seat);
                    self.hands[i].settle();
                    self.lift = Some((gun, 0.0));
                    self.jobs.pop_front();
                    self.job_t = 0.0;
                } else if t > 2.5 {
                    self.again(p, w);
                }
            }
            _ => self.give_up(p, w),
        }
    }
}

fn flat(v: V3) -> V3 { v3(v.x, 0.0, v.z) }
fn yaw_of_dir(d: V3) -> f64 { atan2(d.x, d.z) }
fn turn(a: f64) -> f64 { super::aim::turn(a) }
