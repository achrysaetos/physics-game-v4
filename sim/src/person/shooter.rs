//! A person with a gun: the hold of the hands, where the arms, trunk, head and eyes should be to bring the bore
//! onto a point, and the finger on the trigger. It only hands targets and expected torques to the muscles.
use super::hands::*;
use super::limb::*;
use super::*;
use crate::gun::{gunmech::Mechanism, Touch};

/// Control ticks per second.
const RATE: f64 = 250.0;
/// Muscle activation lag that the nervous system allows for.
const LAG: f64 = 0.040;
/// Delay of the balance organs and joint senses, and of sight, in control ticks.
const FEEL: usize = 7;
const SEE: usize = 25;
/// How far the chest turns away from the target toward the gun hand.
const BLADE: f64 = 0.10;

/// What the person is asked to do. May change on any step.
#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub target: V3,
    /// 0 gun held low, 1 on the target.
    pub raise: f64,
    pub trigger: bool,
}

/// One quantity eased toward a goal with limited speed and effort.
#[derive(Clone, Copy, Debug, Default)]
struct Ease { x: f64, v: f64, a: f64 }

impl Ease {
    fn to(&mut self, goal: f64, w: f64, z: f64, amax: f64, dt: f64) {
        let e = goal - self.x;
        // Never faster than what can still be stopped in time.
        let vmax = (1.4 * amax * e.abs()).sqrt();
        let want = (w * w * e / (2.0 * z * w)).clamp(-vmax, vmax);
        let a = ((want - self.v) * 2.0 * z * w).clamp(-amax, amax);
        self.a = a;
        self.v += a * dt;
        self.x += self.v * dt;
    }
}

#[derive(Clone, Copy, Debug)]
struct Felt { q: Q, o: V3, v: V3, w: V3 }

#[derive(Clone, Copy, Debug)]
struct Arm { c: [V3; MAX], v: [V3; MAX], a: [V3; MAX] }

/// The trigger finger. `want` is how far it means to have the pad, metres.
#[derive(Clone, Copy, Debug, Default)]
pub struct Finger { pub on: bool, want: f64, pub force: f64, fired: u32 }

#[derive(Clone)]
pub struct Shooter {
    pub order: Order,
    pub gun: Option<usize>,
    pub holds: [Option<u32>; 2],
    /// Share of full grip strength each hand is asked for, and what it gives.
    pub grip: [f64; 2],
    pub squeeze: [f64; 2],
    pub finger: Finger,
    shape: [HandShape; 2],
    seat: [(Pose, [Bend; 5]); 2],
    bend: [[Bend; 5]; 2],
    chain: [Chain; 2],
    neck: Chain,
    arm: [Arm; 2],
    head: Arm,
    yaw: Ease,
    pitch: Ease,
    up: Ease,
    felt: Vec<Felt>,
    /// Aiming error as seen, oldest first, and the correction it has built up.
    seen: Vec<Option<(f64, f64)>>,
    pub trim: (f64, f64),
    eyes: (f64, f64),
    breath: f64,
    drift: [[f64; 2]; 4],
    since_shot: f64,
    /// Impulse of a shot, N·s, as learned from the ones before.
    kick: f64,
    /// Heading of the hips, as slowly felt.
    hips: f64,
    reach: f64,
    rng: Rng,
    /// Wanted gun pose, kept for tests and the overlay.
    pub goal: Pose,
}

pub fn num(k: &str, d: f64) -> f64 { std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d) }
fn turn(a: f64) -> f64 { let mut a = a % (2.0 * PI); if a > PI { a -= 2.0 * PI } if a < -PI { a += 2.0 * PI } a }
fn angles(d: V3) -> (f64, f64) { (atan2(d.x, d.z), atan2(d.y, (d.x * d.x + d.z * d.z).sqrt())) }
fn facing(yaw: f64, pitch: f64) -> Q { rot_y(yaw) * rot_x(-pitch) }

const ARM_REST: [V3; MAX] = [V3::new(0.15, 0.10, 0.0), V3::new(1.15, -0.25, -0.1), V3::new(0.55, 0.0, 0.2), V3::new(0.0, 0.0, 0.0)];

/// How much each joint of the arm minds being away from there.
const ARM_EASE: [f64; MAX] = [4.0, 0.3, 0.4, 2.5];

/// Put a gun into a person's hands, both standing at rest. The person must have been spawned and not yet moved.
pub fn arm(w: &mut World, person: usize, gun: usize, order: Order) {
    let mut p = w.people[person].clone();
    let s = Shooter::new(&p, w, order);
    p.shooter = Some(Box::new(s));
    let mut s = p.shooter.take().unwrap();
    s.take_up(&mut p, w, gun);
    p.shooter = Some(s);
    w.people[person] = p;
}

impl Shooter {
    pub fn new(p: &Person, w: &World, order: Order) -> Self {
        let still = |c| Arm { c, v: [V3::ZERO; MAX], a: [V3::ZERO; MAX] };
        let chain = [[5, 6, 7, 8], [9, 10, 11, 12]].map(|j| Chain::new(p, w, CHEST, &j));
        let shape = [p.def.hand(0), p.def.hand(1)];
        let long = |a: usize| (p.def.joint(a + 1) - p.def.joint(a)).length();
        Shooter {
            order, gun: None, holds: [None; 2], grip: [0.0; 2], squeeze: [0.0; 2], finger: Finger::default(),
            seat: [(Pose::IDENTITY, LAX); 2], bend: [LAX; 2], shape, chain, neck: Chain::new(p, w, CHEST, &[3, 4]),
            arm: [still(ARM_REST); 2], head: still([V3::ZERO; MAX]),
            yaw: Ease { x: p.cmd.heading, v: 0.0, a: 0.0 }, pitch: Ease::default(), up: Ease { x: order.raise, v: 0.0, a: 0.0 },
            felt: vec![], seen: vec![None; SEE], trim: (0.0, 0.0), eyes: (0.0, 0.0), breath: 0.0, drift: [[0.0; 2]; 4], since_shot: 9.0, hips: p.cmd.heading, kick: 4.0,
            reach: long(12) + long(11), rng: Rng::new(p.id as u64 * 104_729 + 5), goal: Pose::IDENTITY,
        }
    }

    pub fn bends(&self) -> [[Bend; 5]; 2] { self.bend }

    pub fn gaze(&self) -> (f64, f64) { self.eyes }

    fn chest(&self, p: &Person, w: &World) -> Felt {
        let b = p.seg[CHEST];
        let k = &w.kin[b as usize];
        let o = w.origin(b);
        Felt { q: k.q, o, v: w.point_vel(b, o), w: k.w }
    }

    /// Where the gun should be for an aim direction and a raise, with the shoulders on a given chest.
    fn stance(&self, p: &Person, chest: &Pose, yaw: f64, pitch: f64, up: f64) -> Pose {
        let d = &p.def;
        let mid = (d.joint(7) + d.joint(11)) * 0.5 - d.joint(CHEST);
        let s = chest.transform_point(mid);
        let eye = d.eyes.first().map_or(d.joint(HEAD).y + 0.04, |e| e[1]);
        let k = up * up * (3.0 - 2.0 * up);
        let mix = |a: f64, b: f64| a + (b - a) * k;
        // Sights at the height of the eyes once the head has come down to them.
        let h = mix(-0.17, eye - d.joint(7).y - 0.0185 - 0.055);
        let side = -0.012;
        let long = self.reach * mix(0.72, 0.94);
        let q = facing(yaw, pitch - mix(0.75, 0.0));
        let base = facing(yaw, pitch * mix(0.3, 1.0));
        // Neither arm quite straight: the hand with less to spare sets how far out the gun goes.
        let far = [0, 1].map(|i| {
            let hand = (base.conjugate() * q) * self.seat[i].0.translation;
            let sh = base.conjugate() * (chest.transform_point(d.joint([7, 11][i]) - d.joint(CHEST)) - s);
            let (across, high) = (sh.x - side - hand.x, h + hand.y - sh.y);
            sh.z + (long * long - across * across - high * high).max(0.01).sqrt() - hand.z
        });
        Pose::from_parts(s + base * v3(side, h, far[0].min(far[1])), q)
    }

    /// Close both hands round a gun that is brought to them, with the arms already where they belong.
    fn take_up(&mut self, p: &mut Person, w: &mut World, gun: usize) {
        self.gun = Some(gun);
        self.seat = grip_pair(&self.shape, &w.guns[gun].shape);
        self.grip = [1.0; 2];
        self.squeeze = [1.0; 2];
        for i in 0..2 { self.bend[i] = self.seat[i].1; }
        let f = self.chest(p, w);
        self.felt = vec![f; FEEL + 1];
        let chest = Pose::from_parts(f.o, f.q);
        self.aim_at(p, &chest, 1.0);
        let goal = self.stance(p, &chest, self.yaw.x, self.pitch.x, self.up.x);
        self.goal = goal;
        for i in 0..2 {
            let g = self.hand_goal(i, &goal);
            let mut c = ARM_REST;
            let l = self.chain[i].reach(&chest, &mut c, &ARM_REST, &ARM_EASE, &g, 60);
            self.arm[i].c = c;
            for n in 0..MAX {
                let s = self.chain[i].joints[n] + 1;
                let b = p.seg[s] as usize;
                let com = w.bodies[b].com;
                let k = &mut w.kin[b];
                k.q = l.q[n];
                k.rot = M3::from_quat(l.q[n]);
                k.x = l.o[n] + l.q[n] * com;
                k.v = V3::ZERO;
                k.w = V3::ZERO;
            }
            let now = self.arm[i];
            let mut a = now;
            drive(p, w, &self.chain[i], &mut a, &now, &l, &Load { m: 0.45, at: goal.translation, ..Load::default() }, 0.0, 0.004);
            for &n in &self.chain[i].joints { p.muscles[n].settle(); }
        }
        // The gun sits where the firing hand has it.
        let b = w.guns[gun].body as usize;
        let h = p.seg[HAND_R];
        let at = Pose::from_parts(w.origin(h), w.kin[h as usize].q) * self.seat[1].0.inverse();
        let com = w.bodies[b].com;
        let k = &mut w.kin[b];
        k.q = at.rotation.normalize();
        k.rot = M3::from_quat(k.q);
        k.x = at.translation + k.q * com;
        k.v = V3::ZERO;
        k.w = V3::ZERO;
        for i in [1, 0] { self.grasp(p, w, i); }
        w.sleep_now_dirty();
    }

    /// Where the arms would go for a given chest, for looking at the stance.
    pub fn try_stance(&mut self, p: &Person, chest: &Pose) {
        let goal = self.stance(p, chest, 0.0, 0.0, 1.0);
        for i in 0..2 {
            let g = self.hand_goal(i, &goal);
            let mut c = ARM_REST;
            let l = self.chain[i].reach(chest, &mut c, &ARM_REST, &ARM_EASE, &g, 200);
            println!("{} off {:5.1} mm, turned {:4.1} deg; clav {:5.2} uarm {:5.2} farm {:5.2} hand {:5.2}", ["left ", "right"][i], (l.o[3] - g.at).length() * 1e3, qlog(g.q * l.q[3].conjugate()).length().to_degrees(), c[0], c[1], c[2], c[3]);
        }
    }

    /// Start holding the gun with a hand where that hand is now.
    fn grasp(&mut self, p: &Person, w: &mut World, i: usize) {
        let gun = w.guns[self.gun.unwrap()].body;
        let hand = p.seg[[HAND_L, HAND_R][i]];
        let seat = self.seat[i].0;
        let on = seat.transform_point(self.shape[i].grip);
        let t = Hold::new(hand, gun, self.shape[i].grip - w.bodies[hand as usize].com, on - w.bodies[gun as usize].com, seat.rotation.conjugate());
        w.holds.push(t);
        self.holds[i] = Some(w.holds.len() as u32 - 1);
        w.keep_apart(hand, gun);
        w.keep_apart(p.seg[HAND_L], p.seg[HAND_R]);
    }

    fn hand_goal(&self, i: usize, gun: &Pose) -> Goal {
        let at = *gun * self.seat[i].0;
        let s = if i == 0 { 1.0 } else { -1.0 };
        let out = gun.rotation * V3::X * s;
        Goal { point: V3::ZERO, at: at.translation, q: at.rotation, w_at: 100.0, w_q: V3::splat(30.0), elbow: out * 0.6 - V3::Y * 0.3 }
    }

    /// Let the wanted direction run toward the ordered point. `dt` 1 or more puts it there at once.
    fn aim_at(&mut self, p: &Person, chest: &Pose, dt: f64) {
        let mut goal = (self.yaw.x, self.pitch.x);
        for _ in 0..if dt >= 1.0 { 6 } else { 1 } {
            let at = self.stance(p, chest, goal.0, goal.1, 1.0).translation;
            let d = self.order.target - at;
            if d.length() > 0.5 { goal = angles(d); }
        }
        let near = self.yaw.x + turn(goal.0 - self.yaw.x);
        if dt >= 1.0 { self.yaw = Ease { x: near, v: 0.0, a: 0.0 }; self.pitch = Ease { x: goal.1, v: 0.0, a: 0.0 }; return; }
        self.yaw.to(near, 17.0, 0.9, 55.0, dt);
        self.pitch.to(goal.1.clamp(-1.35, 1.1), 17.0, 0.9, 55.0, dt);
        self.up.to(self.order.raise, 13.0, 0.9, 60.0, dt);
        self.up.x = self.up.x.clamp(0.0, 1.0);
    }

    pub fn update(&mut self, p: &mut Person, w: &mut World) {
        let every = (1.0 / (RATE * w.rates.h)).round() as u64;
        if w.tick % every == 0 { self.plan(p, w, every as f64 * w.rates.h); }
        self.press(p, w);
    }

    /// Finger on the trigger, every base step: a spring with limited force toward where the finger means to be.
    fn press(&mut self, _p: &Person, w: &mut World) {
        let Some(g) = self.gun else { return };
        let gun = &mut w.guns[g];
        gun.touch = Touch::default();
        let f = &mut self.finger;
        f.force = 0.0;
        if !f.on { return; }
        let t = gun.mech.trigger();
        let (pad, v) = gun.mech.trigger_pad();
        let gone = t.pivot.z + t.pad_r * sin(t.pad_phase) - pad.z;
        let strong = self.squeeze[1];
        f.force = (9.0e3 * (f.want - gone) + 9.0 * v.z).clamp(0.0, 70.0 * strong);
        gun.touch.finger = f.force;
    }

    fn plan(&mut self, p: &mut Person, w: &mut World, dt: f64) {
        let now = self.chest(p, w);
        self.felt.push(now);
        while self.felt.len() > FEEL + 1 { self.felt.remove(0); }
        let f = self.felt[0];
        let ahead = FEEL as f64 * dt;
        let chest = Pose::from_parts(f.o + f.v * ahead, (qexp(f.w * ahead) * f.q).normalize());
        self.since_shot += dt;
        if let Some(g) = self.gun { if w.guns[g].fired != self.finger.fired { self.finger.fired = w.guns[g].fired; self.since_shot = 0.0; if let Some(s) = w.guns[g].last { self.kick += 0.3 * (s.at.vel.length() * s.at.bullet_mass + s.at.gas_momentum - self.kick); } } }

        self.aim_at(p, &chest, dt);
        self.look_and_correct(p, w, dt);
        // Breathing lifts and tips the shoulders, slow error of the joint senses lets the aim wander.
        self.breath = (self.breath + dt * 0.24) % 1.0;
        let air = sin(2.0 * PI * self.breath);
        // Each is noise passed through two lags, so it moves smoothly.
        for (i, tau) in [0.35, 0.35, 0.016, 0.016].iter().enumerate() {
            let n = self.rng.normal() * (4.0 * dt / tau).sqrt();
            let d = &mut self.drift[i];
            d[0] += (n - d[0] * dt / tau).clamp(-3.0, 3.0);
            d[1] += (d[0] - d[1]) * dt / tau;
        }
        let sway = (0.0022 * self.drift[0][1], 0.0022 * self.drift[1][1] + 0.0022 * air);
        let (yaw, pitch) = (self.yaw.x + self.trim.0 + sway.0, self.pitch.x + self.trim.1 + sway.1);
        let goal = self.stance(p, &chest, yaw, pitch, self.up.x);
        self.goal = goal;

        self.hold_on(p, w, dt);
        let load = self.gun.map(|g| { let b = w.guns[g].body as usize; (w.bodies[b].m, goal.translation + goal.rotation * w.bodies[b].com) });
        self.feet_and_trunk(p, w, load, dt);
        let eager = ((self.yaw.v.abs() + self.pitch.v.abs()) / 0.8 + self.up.v.abs() / 0.8).min(1.0);
        let both = self.holds.iter().filter(|h| h.is_some()).count().max(1) as f64;
        // A practised hand meets the recoil it knows is coming: a push forward just after each shot.
        let t = self.since_shot / 0.10;
        let brace = if t < 1.0 { goal.rotation * V3::Z * (self.kick * (1.0 - cos(2.0 * PI * t)) / 0.10) } else { V3::ZERO };
        for i in 0..2 {
            let g = self.hand_goal(i, &goal);
            let share = match (load, self.holds[i]) { (Some((m, at)), Some(_)) => Load { m: m / both, at, turn: 0.004 / both, force: brace / both }, _ => Load::default() };
            let mut arm = self.arm[i];
            let l = self.chain[i].reach(&chest, &mut arm.c, &ARM_REST, &ARM_EASE, &g, 2);
            drive(p, w, &self.chain[i], &mut arm, &self.arm[i], &l, &share, eager, dt);
            self.arm[i] = arm;
            for (n, k, r) in [(0, num("K0", 2.0), num("R0", 1.0)), (1, num("K1", 2.2), num("R1", 1.0)), (2, num("K2", 2.5), num("R2", 1.0)), (3, num("K3", 3.0), num("R3", 1.0))] {
                let m = &mut p.muscles[self.chain[i].joints[n]];
                m.stiff = V3::splat(1.0 + (k - 1.0) * self.squeeze[i]);
                m.quick = 1.0 + (r - 1.0) * self.squeeze[i];
            }
            // Physiological tremor, strongest where the levers are small.
            let shake = 0.10 * self.drift[2 + i][1];
            p.muscles[self.chain[i].joints[3]].push.y += shake;
        }
        self.head_up(p, w, &chest, &goal, dt);
        self.trigger(w, dt);
    }

    /// The eyes find the target first, then steer the muzzle onto it with what they saw a tenth of a second ago.
    fn look_and_correct(&mut self, p: &Person, w: &World, dt: f64) {
        let mut now = None;
        if let Some(g) = self.gun {
            let (at, d) = w.guns[g].bore(w);
            let to = self.order.target - at;
            if to.length() > 0.5 && self.up.x > 0.95 {
                let ((y, q), (by, bq)) = (angles(to), angles(d));
                // What still has to come from the planned swing is no error.
                let e = (turn(y - by) - turn(y - self.yaw.x), (q - bq) - (q - self.pitch.x));
                let calm = self.yaw.v.abs() + self.pitch.v.abs() < 0.6 && self.since_shot > 0.16;
                if calm { now = Some(e); }
            }
        }
        self.seen.push(now);
        while self.seen.len() > SEE { self.seen.remove(0); }
        if let Some((y, q)) = self.seen[0] {
            let k = num("TR", 1.2) * dt;
            self.trim.0 = (self.trim.0 + k * y.clamp(-0.1, 0.1)).clamp(-0.12, 0.12);
            self.trim.1 = (self.trim.1 + k * q.clamp(-0.1, 0.1)).clamp(-0.12, 0.12);
        }
        let _ = p;
    }

    /// Turn the feet when the arms and spine would have to twist too far, twist the spine for the rest.
    fn feet_and_trunk(&mut self, p: &mut Person, w: &World, load: Option<(f64, V3)>, dt: f64) {
        let want = self.yaw.x - BLADE * self.up.x;
        let off = turn(want - p.cmd.heading);
        let moving = p.cmd.vel[0].abs() + p.cmd.vel[1].abs() > 0.05;
        if off.abs() > if moving { 0.15 } else { 0.55 } { p.cmd.heading += off; }
        // Raised arms more than double the body's turning inertia. The hips hold it still, and drive a planned swing.
        let spin = self.felt[0].w.y - self.yaw.v;
        let t = (num("CY", 40.0) * -spin + 1.6 * self.yaw.a) * self.up.x;
        p.muscles[13].push.z = -0.5 * t;
        p.muscles[17].push.z = 0.5 * t;
        let pel = yaw_of(w.kin[p.seg[0] as usize].q);
        // Only a real turn of the hips changes the twist asked of the spine, not their sway.
        let gone = turn(pel - self.hips);
        self.hips += (gone - gone.clamp(-0.12, 0.12)) * dt / 0.1;
        let twist = turn(want - self.hips).clamp(-0.65, 0.65);
        for (j, z, x) in [(0, 0.16, num("LX", 0.03)), (1, 0.24, num("LX", 0.03)), (2, 0.34, num("LX", 0.03))] {
            // The balance sense knows the weight of the body's own parts, not of what the hands hold.
            let push = load.map_or(V3::ZERO, |(m, at)| {
                let jt = &w.joints[p.joint[j] as usize];
                let ax = w.kin[p.seg[PARENT[j + 1]] as usize].q * jt.fa;
                ax.conjugate() * (at - w.origin(p.seg[j + 1])).cross(v3(0.0, m * G, 0.0))
            });
            let m = &mut p.muscles[j];
            m.stiff = V3::ONE + v3(num("KX", 2.5) - 1.0, num("KX", 2.5) - 1.0, num("KT", 4.0) - 1.0) * self.up.x;
            // Bracing stiffens the trunk about its own posture and leaves what balance asks for as it was.
            m.push = push + v3(0.0, 0.0, num("CT", 1.0) * t) - (m.stiff - V3::ONE) * m.kp * m.want;
            m.bias = v3(self.up.x * x - 0.10 * self.pitch.x * self.up.x, 0.0, twist * z);
        }
    }

    /// Grip strength follows the order within a twentieth of a second, and sets how firmly each hand has the gun.
    fn hold_on(&mut self, p: &mut Person, w: &mut World, dt: f64) {
        for i in 0..2 {
            let Some(h) = self.holds[i] else { continue };
            let j = [8, 12][i];
            let left = |m: &Muscle| (m.cap_neg.x + m.cap_pos.x) * 0.5;
            let can = p.tone * p.vigor * left(&p.muscles[j]).min(left(&p.muscles[j - 1]).max(0.2));
            self.squeeze[i] += (self.grip[i] * can - self.squeeze[i]) * (dt / 0.05).min(1.0);
            let s = self.squeeze[i];
            let t = &mut w.holds[h as usize];
            let (k, c, ka, ca, f, m) = if i == 1 { (3.0e4, 140.0, 42.0, 0.75, 380.0, 15.0) } else { (1.7e4, 90.0, 24.0, 0.45, 260.0, 9.0) };
            let soft = s.max(0.0).powf(1.5);
            t.k = k * (0.03 + 0.97 * soft);
            t.c = c * (0.05 + 0.95 * soft);
            t.ka = ka * (0.02 + 0.98 * soft);
            t.ca = ca * (0.03 + 0.97 * soft);
            t.f_max = f * s;
            t.t_max = m * s;
        }
    }

    /// Bring the eye down to the sights and turn the face to the target; the eyes themselves do the rest.
    fn head_up(&mut self, p: &mut Person, w: &World, chest: &Pose, gun: &Pose, dt: f64) {
        let d = &p.def;
        let head = p.seg[HEAD];
        let hq = w.kin[head as usize].q;
        let eye_l = d.eyes.last().map_or(V3::ZERO, |e| arr(*e) - d.joint(HEAD));
        let eye = w.origin(head) + hq * eye_l;
        let to = self.order.target - eye;
        let (ty, tp) = angles(hq.conjugate() * to);
        let step = 9.0 * dt;
        self.eyes.0 = (self.eyes.0 + (ty - self.eyes.0).clamp(-step, step)).clamp(-0.65, 0.65);
        self.eyes.1 = (self.eyes.1 + (tp - self.eyes.1).clamp(-step, step)).clamp(-0.5, 0.45);
        let k = self.up.x;
        let (y, q) = angles(to);
        // The head follows the plan of the gun when aiming and leads it a little on a big turn.
        let lead = 0.5 * turn(y - self.yaw.x);
        let look = facing(self.yaw.x + lead, self.pitch.x * k + q * (1.0 - k));
        let u = gun.rotation * V3::Z;
        let sight = gun.translation + gun.rotation * v3(0.0, 0.0185, 0.0);
        let on = sight - u * (sight - eye).dot(u);
        let g = Goal { point: eye_l, at: on, q: look, w_at: 25.0 * k, w_q: v3(12.0, 12.0, 5.0), elbow: V3::ZERO };
        let mut h = self.head;
        let l = self.neck.reach(chest, &mut h.c, &[V3::ZERO; MAX], &[1.0; MAX], &g, 2);
        for i in 0..2 { let from = self.head.c[i]; let s = 6.0 * dt; h.c[i] = from + (h.c[i] - from).clamp(V3::splat(-s), V3::splat(s)); }
        drive(p, w, &self.neck, &mut h, &self.head, &l, &Load::default(), 0.0, dt);
        self.head = h;
    }

    /// Take up the slack while coming onto the target, press through when told, let go past the reset.
    fn trigger(&mut self, w: &World, dt: f64) {
        let Some(g) = self.gun else { return };
        let gun = &w.guns[g];
        let f = &mut self.finger;
        f.on = self.up.x > 0.6 && self.squeeze[1] > 0.1;
        let wall = 0.0072;
        let f_goal = if !f.on { 0.0 } else if self.order.trigger { 0.016 } else { wall };
        let speed = if f_goal > f.want { if self.order.trigger { 0.24 } else { 0.10 } } else { 0.30 };
        f.want += (f_goal - f.want).clamp(-speed * dt, speed * dt);
        // The index finger lies along the frame until it goes to the trigger, then rides on the pad.
        let h = &self.shape[1];
        let seat = &self.seat[1].0;
        let goal = if f.on {
            let pad = gun.mech.trigger_pad().0 + v3(-0.002, 0.0, PAD[INDEX][2]);
            h.point_at(INDEX, self.bend[1][INDEX], seat.inverse_transform_point(pad))
        } else { [0.10, 0.10, 0.06] };
        for k in 0..3 { let e = goal[k] - self.bend[1][INDEX][k]; self.bend[1][INDEX][k] += e.clamp(-14.0 * dt, 14.0 * dt); }
    }
}

/// Give a chain's muscles their targets and the torque the planned motion needs. `eager` is how much of the planned
/// acceleration is paid for in advance: all of it on a deliberate swing, none when only following the chest.
fn drive(p: &mut Person, w: &World, ch: &Chain, arm: &mut Arm, was: &Arm, l: &Laid, load: &Load, eager: f64, dt: f64) {
    let k = dt / 0.016;
    for i in 0..ch.len() {
        let v = (arm.c[i] - was.c[i]) / dt;
        arm.v[i] = was.v[i] + (v - was.v[i]) * k;
        arm.a[i] = was.a[i] + (((arm.v[i] - was.v[i]) / dt).clamp(V3::splat(-120.0), V3::splat(120.0)) - was.a[i]) * k;
    }
    let tau = ch.torque(p, w, l, &arm.v, &arm.a.map(|a| a * eager), load);
    for i in 0..ch.len() {
        let n = ch.joints[i];
        let j = &w.joints[p.joint[n] as usize];
        let v = arm.v[i];
        let slow = j.kd + j.damp + j.kp * p.reflex_gain * p.muscles[n].quick;
        let m = &mut p.muscles[n];
        m.over = arm.c[i] + v * (LAG * (num("LD", 1.0) + (1.0 - num("LD", 1.0)) * eager));
        m.over_w = V3::ONE;
        m.push = tau[i] + slow * v * (num("SL", 0.8) + (1.0 - num("SL", 0.8)) * eager);
    }
}
