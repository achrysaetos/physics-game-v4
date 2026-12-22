//! Aiming: where the bore should point now, how the gun is held out toward the target, what the eyes correct, and the
//! small errors a living body never loses.
use crate::gun::gunmech::Mechanism;
use super::handle::On;
use super::hands::*;
use super::shooter::*;
use super::*;

/// How far the chest turns away from the target toward the gun hand.
pub const BLADE: f64 = 0.10;
/// How far the finger goes when it pulls through, m.
const PULLED: f64 = 0.016;
/// The same when the trigger has to raise the hammer as well.
const PULLED_LONG: f64 = 0.024;
/// Delay of sight, in control ticks.
const SEE: usize = 10;

/// One quantity eased toward a goal with limited speed and effort.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ease { pub x: f64, pub v: f64, pub a: f64 }

impl Ease {
    pub fn at(x: f64) -> Self { Ease { x, v: 0.0, a: 0.0 } }

    /// `drift` is how fast the goal itself moves, so that following it leaves no lag.
    pub fn to(&mut self, goal: f64, drift: f64, w: f64, z: f64, amax: f64, dt: f64) {
        let e = goal - self.x;
        // Never faster than what can still be stopped in time.
        let vmax = (1.4 * amax * e.abs()).sqrt();
        let want = (w / (2.0 * z) * e).clamp(-vmax, vmax) + drift;
        self.a = ((want - self.v) * 2.0 * z * w).clamp(-amax, amax);
        self.v += self.a * dt;
        self.x += self.v * dt;
    }
}

pub fn turn(a: f64) -> f64 { let mut a = a % (2.0 * PI); if a > PI { a -= 2.0 * PI } if a < -PI { a += 2.0 * PI } a }
pub fn angles(d: V3) -> (f64, f64) { (atan2(d.x, d.z), atan2(d.y, (d.x * d.x + d.z * d.z).sqrt())) }
pub fn facing(yaw: f64, pitch: f64) -> Q { rot_y(yaw) * rot_x(-pitch) }

#[derive(Clone, Debug)]
pub struct Aim {
    pub yaw: Ease,
    pub pitch: Ease,
    /// 0 gun held low, 1 on the target.
    pub up: Ease,
    /// 1 when the gun is drawn in before the chest for the hands to work on.
    pub work: Ease,
    /// Direction to the target a moment ago and how fast it turns.
    pub(super) was: (f64, f64),
    chase: (f64, f64),
    /// The fine correction of the wrists that would have been right, and how far that can be trusted, oldest first.
    seen: Vec<Option<(f64, f64, f64)>>,
    /// The fine correction in yaw and pitch, then as far as the muscles are with it, and what the hands have done of it, oldest first.
    pub trim: (f64, f64),
    half: (f64, f64),
    done: Vec<(f64, f64)>,
    breath: f64,
    /// Slow error of the joint senses in yaw and pitch, and the tremor of each hand.
    pub drift: [[f64; 2]; 4],
}

impl Aim {
    pub fn new(heading: f64, raise: f64) -> Self {
        Aim { yaw: Ease::at(heading), pitch: Ease::default(), up: Ease::at(raise), work: Ease::default(), was: (0.0, 0.0), chase: (0.0, 0.0), seen: vec![None; SEE], trim: (0.0, 0.0), half: (0.0, 0.0), done: vec![(0.0, 0.0)], breath: 0.0, drift: [[0.0; 2]; 4] }
    }

    /// How much of the arms' effort goes into a deliberate swing, 0 to 1.
    pub fn eager(&self) -> f64 { ((self.yaw.v.abs() + self.pitch.v.abs() + self.up.v.abs() + self.work.v.abs()) / 0.8).min(1.0) }

    /// Yaw and pitch meant for the bore now.
    pub fn bore(&mut self, rng: &mut Rng, dt: f64) -> (f64, f64) {
        // Breathing lifts and tips the shoulders, slow error of the joint senses lets the aim wander.
        self.breath = (self.breath + dt * 0.24) % 1.0;
        let air = sin(2.0 * PI * self.breath);
        // Each is noise passed through two lags, so it moves smoothly.
        for (i, tau) in [0.35, 0.35, 0.016, 0.016].iter().enumerate() {
            let n = rng.normal() * (4.0 * dt / tau).sqrt();
            let d = &mut self.drift[i];
            d[0] += (n - d[0] * dt / tau).clamp(-3.0, 3.0);
            d[1] += (d[0] - d[1]) * dt / tau;
        }
        (self.yaw.x + 0.0022 * self.drift[0][1], self.pitch.x + 0.0022 * (self.drift[1][1] + air))
    }
}

/// How far the gun is rolled toward the other hand when it is drawn in this far. It is upright again well before it is out.
pub(super) fn cant(work: f64) -> f64 { 0.980 * smooth(work).powf(3.0) }

fn smooth(x: f64) -> f64 { x * x * (3.0 - 2.0 * x) }

impl Shooter {
    /// Where the gun should be for an aim direction, with the shoulders on a given chest.
    pub(super) fn stance(&self, p: &Person, chest: &Pose, yaw: f64, pitch: f64, up: f64, work: f64) -> Pose {
        let d = &p.def;
        let mid = (d.joint(7) + d.joint(11)) * 0.5 - d.joint(CHEST);
        let s = chest.transform_point(mid);
        let eye = d.eyes.first().map_or(d.joint(HEAD).y + 0.04, |e| e[1]);
        let k = up * up * (3.0 - 2.0 * up);
        let mix_ = |a: f64, b: f64| a + (b - a) * k;
        // Sights at the height of the eyes once the head has come down to them.
        let h = mix_(-0.17, eye - d.joint(7).y - 0.0185 - 0.055);
        let side = -0.012;
        let long = self.reach * mix_(0.72, 0.94);
        let q = facing(yaw, pitch - mix_(0.75, 0.0));
        let base = facing(yaw, pitch * mix_(0.3, 1.0));
        // Neither arm quite straight: the hand with less to spare sets how far out the gun goes.
        let far = [0, 1].map(|i| {
            let hand = (base.conjugate() * q) * self.grasps.gun[i].0.translation;
            let sh = base.conjugate() * (chest.transform_point(d.joint([7, 11][i]) - d.joint(CHEST)) - s);
            let (across, high) = (sh.x - side - hand.x, h + hand.y - sh.y);
            sh.z + (long * long - across * across - high * high).max(0.01).sqrt() - hand.z
        });
        let out = Pose::from_parts(s + base * v3(side, h, far[0].min(far[1])), q);
        if work <= 0.0 { return out; }
        // Drawn in before the chin, muzzle up and the well turned toward the other hand.
        // Close to the body the gun goes along with every quick turn of the shoulders, as the other hand does.
        let yaw = yaw + turn(yaw_of(chest.rotation) - self.square);
        let level = facing(yaw, 0.25 * pitch);
        // Over a stout front the arms have to come higher and further out.
        let stout = self.girth.deep - 0.17;
        let near = Pose::from_parts(s + level * v3(-0.097, 0.082 + stout, 0.703 * self.reach + 0.6 * stout), facing(yaw + 0.115, 0.25 * pitch + 0.543));
        let u = smooth(work);
        Pose::from_parts(out.translation.lerp(near.translation, u), mix(out.rotation, near.rotation, u) * qexp(V3::Z * cant(work)))
    }

    /// The same pose with the fine correction in it. The wrists turn the gun where it is: swinging both arms for it would
    /// take half a second to settle.
    pub(super) fn trimmed(&self, at: Pose) -> Pose {
        let a = &self.aim;
        let k = 1.0 - smooth(a.work.x);
        let (yaw, pitch) = angles(at.rotation * V3::Z);
        let to = facing(yaw + a.trim.0 * k, pitch + a.trim.1 * k) * facing(yaw, pitch).conjugate();
        let pivot = at.rotation * v3(0.0, -0.05, -0.05);
        Pose::from_parts(at.translation + pivot - to * pivot, to * at.rotation)
    }

    /// Let the wanted direction run toward the ordered point. `dt` 1 or more puts it there at once.
    pub(super) fn aim_at(&mut self, p: &Person, chest: &Pose, dt: f64) {
        let mut goal = (self.aim.yaw.x, self.aim.pitch.x);
        for _ in 0..if dt >= 1.0 { 6 } else { 1 } {
            let at = self.stance(p, chest, goal.0, goal.1, 1.0, 0.0).translation;
            let d = self.order.target - at;
            if d.length() > 0.5 { goal = angles(d); }
        }
        // Bent over, or on the way to a gun, nobody aims: the gun stays close and the body faces where it stands.
        let low = self.stoop.is_some() || self.seek.is_some() || self.gather.is_some();
        if low { goal = (self.hips, 0.0); }
        let work = if self.at_work() || (low && self.gun.is_some()) { 1.0 } else { 0.0 };
        let a = &mut self.aim;
        let near = a.yaw.x + turn(goal.0 - a.yaw.x);
        if dt >= 1.0 { a.yaw = Ease::at(near); a.pitch = Ease::at(goal.1); a.was = (near, goal.1); return; }
        // A jump of the target is a new target. Only steady motion is followed ahead of time.
        let rate = |now: f64, was: f64| { let r = (now - was) / dt; if r.abs() < 4.0 { r } else { 0.0 } };
        let k = dt / 0.05;
        a.chase.0 += (rate(near, a.was.0) - a.chase.0) * k;
        a.chase.1 += (rate(goal.1, a.was.1) - a.chase.1) * k;
        a.was = (near, goal.1);
        // Past what spine and arms can twist, the gun waits for the hips to come round.
        let near = self.hips + (near - self.hips).clamp(-0.8, 0.8);
        a.yaw.to(near, a.chase.0, 14.0, 0.9, 30.0, dt);
        a.pitch.to(goal.1.clamp(-1.35, 1.1), a.chase.1, 14.0, 0.9, 30.0, dt);
        a.up.to(if self.gun.is_some() && !low { self.order.raise } else { 0.0 }, 0.0, 13.0, 0.9, 45.0, dt);
        a.up.x = a.up.x.clamp(0.0, 1.0);
        let (w, most) = if work > 0.0 { (6.0, 20.0) } else { (7.0, 14.0) };
        a.work.to(work, 0.0, w, 0.95, most, dt);
        a.work.x = a.work.x.clamp(0.0, 1.0);
    }

    /// The wrists bring the muzzle to where it is meant to point, from what the hands felt and the eyes saw a moment ago.
    pub(super) fn correct(&mut self, w: &World, dt: f64) {
        let mut now = None;
        if let Some(g) = self.gun {
            let (_, d) = w.guns[g].bore(w);
            let a = &self.aim;
            // Until the gun has come back from a shot, the plan for the recoil has it.
            let calm = ((self.since_shot - 0.22) / 0.15).clamp(0.0, 1.0);
            if a.up.x > 0.95 && a.work.x < 0.05 && calm > 0.0 {
                // What the wrists have been told and not yet done is no error, so it goes in again.
                let (yaw, pitch) = angles(d);
                let off = (turn(a.yaw.x - yaw).clamp(-0.1, 0.1), (a.pitch.x - pitch).clamp(-0.1, 0.1));
                now = Some((a.done[0].0 + off.0, a.done[0].1 + off.1, calm));
            }
        }
        let a = &mut self.aim;
        a.seen.push(now);
        while a.seen.len() > SEE { a.seen.remove(0); }
        if let Some((yaw, pitch, calm)) = a.seen[0] {
            let k = 15.0 * calm * dt;
            a.trim.0 = (a.trim.0 + k * (yaw - a.trim.0)).clamp(-0.12, 0.12);
            a.trim.1 = (a.trim.1 + k * (pitch - a.trim.1)).clamp(-0.12, 0.12);
        }
        // Muscle and hand follow through two short lags and a delay.
        let toward = |x: (f64, f64), y: (f64, f64)| (x.0 + (y.0 - x.0) * dt / 0.03, x.1 + (y.1 - x.1) * dt / 0.03);
        a.half = toward(a.half, a.trim);
        a.done.push(toward(a.done[a.done.len() - 1], a.half));
        while a.done.len() > 5 { a.done.remove(0); }
    }

    /// Take up the slack while coming onto the target, press through when told, let go past the reset.
    pub(super) fn trigger(&mut self, w: &World, dt: f64) {
        let Some(g) = self.gun else { return };
        let gun = &w.guns[g];
        let f = &mut self.finger;
        f.on = self.aim.up.x > 0.6 && self.aim.work.x < 0.15 && self.hands[1].squeeze > 0.1 && self.jobs.is_empty();
        // The trigger of the shotgun breaks after 3 mm.
        let wall = if gun.mech.kind() == 2 { 0.0015 } else { 0.0072 };
        // The hammer fell and the round did not go off, as when the muzzle is up against something and the slide not quite
        // home. The pistol can be fired all the same: let the trigger go all the way, and pull it long and hard.
        let long = gun.mech.kind() == 0 && !gun.mech.is_cocked();
        let (wall, pulled) = if long { (0.0, PULLED_LONG) } else { (wall, PULLED) };
        let goal = if !f.on { 0.0 } else if self.order.trigger { pulled } else { wall };
        // A click is a whole pull, however short it was and however slow the world runs.
        if f.tap && (!f.on || f.want >= pulled) { f.tap = false; self.order.trigger = false; }
        let speed = if goal > f.want { if self.order.trigger { 0.24 } else { 0.10 } } else { 0.30 };
        f.want += (goal - f.want).clamp(-speed * dt, speed * dt);
        // The index finger lies along the frame until it goes to the trigger, then rides on the pad.
        if self.hands[1].on == On::Gun { self.hands[1].to[INDEX] = if f.on { self.grasps.press(gun.mech.trigger_pad().0) } else { self.grasps.gun[1].1[INDEX] }; }
    }
}
