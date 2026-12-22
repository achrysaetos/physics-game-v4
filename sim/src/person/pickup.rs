//! Taking a gun up from the floor or a bench: walk to it, get down, close a hand on it, bring it up, settle both hands.
use super::handle::*;
use super::shooter::*;
use super::stoop::Stoop;
use super::*;

/// A gun meant to be picked up, by which hand, and since when.
#[derive(Clone, Copy, Debug)]
pub struct Seek { pub gun: usize, pub hand: usize, tries: u32, vel: [f64; 2] }

/// How a hand held out before the body points of itself: inward.
const INWARD: f64 = 0.35;
/// Farthest off a person will walk to fetch a gun.
const FAR: f64 = 4.0;

impl Shooter {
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
        self.seek = Some(Seek { gun, hand, tries: 0, vel: p.cmd.vel });
        self.set_out(&if hand == 1 { [Step::Go, Step::Down, Step::Take, Step::Rise, Step::Regrip].to_vec() } else { [Step::Go, Step::Down, Step::Take, Step::Rise, Step::Pass, Step::Regrip].to_vec() });
    }

    fn give_up(&mut self, p: &mut Person, w: &mut World) {
        let Some(s) = self.seek.take() else { return };
        if self.gun.is_none() { let b = w.guns[s.gun].body; self.part(p, w, b); }
        self.jobs.clear();
        self.low = 0.0;
        p.cmd.vel = [0.0; 2];
    }

    /// The steps up to where the gun is in the hand.
    pub(super) fn seek(&mut self, p: &mut Person, w: &mut World, dt: f64) {
        let Some(s) = self.seek else { self.jobs.clear(); return };
        self.job_t += dt;
        let (t, i) = (self.job_t, s.hand);
        let b = w.guns[s.gun].body;
        let gun = w.guns[s.gun].pose(w);
        let (seat, bends) = if i == 1 { self.grasps.gun[1] } else { self.grasps.over };
        let grip = gun * seat;
        let at = grip.transform_point(self.shape[i].grip);
        self.gaze = Some(at);
        let com = p.com(w);
        // Someone else's wish to walk, or too weak a hand, ends it.
        if p.cmd.vel != s.vel || p.harm.grip(w.tick, w.rates.h)[i] * p.tone < 0.2 || (flat(at) - flat(com.0)).length() > FAR + 1.0 { let v = p.cmd.vel; self.give_up(p, w); if v != s.vel { p.cmd.vel = v; } return; }
        let hand = body_pose(w, p.seg[HANDS[i]]);
        match self.jobs.front().copied() {
            Some(Step::Go) => {
                let side = if i == 0 { 1.0 } else { -1.0 };
                // Stand so that the hand comes down on the grip without twisting far.
                let fingers = grip.rotation * self.shape[i].palm.cross(self.shape[i].axis) * -side;
                let straight = yaw_of_dir(flat(at) - flat(com.0));
                let best = yaw_of_dir(flat(fingers)) - INWARD * -side;
                let off = turn(best - straight);
                let face = straight + off - off.clamp(-0.7, 0.7);
                let q = rot_y(face);
                let spot = flat(at) - q * v3(0.13 * side, 0.0, 0.24);
                let d = spot - flat(com.0);
                let near = d.length();
                let mut go = if near > 0.30 { d / near * (1.6 * near).min(1.3) } else { V3::ZERO };
                // Round it, not over it.
                let from = flat(com.0) - flat(at);
                if go != V3::ZERO && from.length() < 0.42 { go += from.normalize_or_zero() * (3.0 * (0.42 - from.length())); }
                p.cmd.vel = [go.x, go.z];
                p.cmd.heading = if near > 1.0 { yaw_of_dir(d) } else { face };
                p.cmd.anchor = [spot.x, spot.z];
                let turned = turn(yaw_of(w.kin[p.seg[0] as usize].q) - face).abs();
                let there = near < 0.12 && turned < 0.35 && flat(com.1).length() < 0.15;
                if there || (t > 5.0 && near < 0.3) {
                    self.stoop = Stoop::begin(p, w);
                    if self.stoop.is_some() { p.cmd.vel = [0.0; 2]; self.job_t = 0.0; self.jobs.pop_front(); }
                } else if t > 9.0 { self.give_up(p, w); return; }
                if let Some(s) = self.seek.as_mut() { s.vel = p.cmd.vel; }
            }
            Some(Step::Down) => {
                if self.stoop.is_none() { self.give_up(p, w); return; }
                self.low = Stoop::depth((at.y - w.origin(p.seg[FOOT_L]).y + p.def.joint(FOOT_L).y + 0.50) / p.def.height);
                for s in [HAND_L, HAND_R] { for s in [s, s - 1] { w.keep_apart(p.seg[s], b); } }
                self.hands[i].goal = Pose::from_parts(at + V3::Y * 0.10 - grip.rotation * self.shape[i].grip, grip.rotation);
                self.hands[i].to = OPEN;
                let deep = self.stoop.as_ref().map_or(0.0, |s| s.deep.x);
                if deep > 0.75 * self.low { self.jobs.pop_front(); self.job_t = 0.0; }
            }
            Some(Step::Take) => {
                if self.stoop.is_none() { self.give_up(p, w); return; }
                let h = &mut self.hands[i];
                let (d, a) = off(&grip, &hand);
                h.goal = Pose::from_parts(grip.translation + V3::Y * (1.2 * (flat(grip.translation - hand.translation).length() - 0.03)).clamp(0.0, 0.10), grip.rotation);
                if d < 0.09 { h.steer(&grip, &hand, 6.0, dt); }
                // What the arm cannot reach the legs have to.
                self.low = (self.low + (2.0 * (hand.translation.y - grip.translation.y - 0.02)).clamp(-0.5, 0.5) * dt).clamp(0.0, 1.0);
                if d < 0.035 && a < 0.7 {
                    w.wake(b);
                    self.gun = Some(s.gun);
                    self.finger.fired = w.guns[s.gun].fired;
                    self.goal = gun;
                    self.gap = Pose::IDENTITY;
                    self.grasp(p, w, i, On::Gun);
                    self.hands[i].seat = seat;
                    self.hands[i].to = bends;
                    self.hands[i].settle();
                    self.lift = Some((gun, 0.0));
                    self.jobs.pop_front();
                    self.job_t = 0.0;
                } else if t > 2.5 {
                    if s.tries > 1 { self.give_up(p, w); return; }
                    if let Some(s) = self.seek.as_mut() { s.tries += 1; }
                    self.low = 0.0;
                    self.job_t = 0.0;
                    for j in [Step::Down, Step::Go] { if j == Step::Go || self.jobs.front() != Some(&j) { self.jobs.push_front(j); } }
                }
            }
            _ => self.give_up(p, w),
        }
    }
}

fn flat(v: V3) -> V3 { v3(v.x, 0.0, v.z) }
fn yaw_of_dir(d: V3) -> f64 { atan2(d.x, d.z) }
fn turn(a: f64) -> f64 { super::aim::turn(a) }
