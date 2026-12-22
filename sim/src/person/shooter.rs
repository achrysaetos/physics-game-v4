//! A person with a gun. Aim says where the gun should be, the drills say where each hand should be, and here that
//! becomes targets and expected torques for the arms, neck and trunk. Everything else is left to the muscles.
pub use super::aim::*;
pub use super::handle::*;
use super::hands::*;
use super::limb::*;
use super::*;
use std::collections::VecDeque;

/// Control ticks per second.
const RATE: f64 = 250.0;
/// Muscle activation lag that the nervous system allows for.
const LAG: f64 = 0.040;
/// Delay of the balance organs and joint senses, in control ticks.
const FEEL: usize = 7;

/// What the person is asked to do. May change on any step.
#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub target: V3,
    /// 0 gun held low, 1 on the target.
    pub raise: f64,
    pub trigger: bool,
    /// Grip as a share of what the hands can give: 1 firm, 0.2 limp.
    pub firm: f64,
}

impl Order { pub fn at(target: V3, raise: f64) -> Self { Order { target, raise, trigger: false, firm: 1.0 } } }

#[derive(Clone, Copy, Debug)]
struct Felt { q: Q, o: V3, v: V3, w: V3, hips: f64 }

/// Planned coordinates of a chain with their speeds and accelerations.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plan { pub c: [V3; MAX], v: [V3; MAX], a: [V3; MAX] }

impl Plan { fn still(c: [V3; MAX]) -> Self { Plan { c, v: [V3::ZERO; MAX], a: [V3::ZERO; MAX] } } }

/// The trigger finger. `want` is how far it means to have the pad, metres.
#[derive(Clone, Copy, Debug, Default)]
pub struct Finger { pub on: bool, pub want: f64, pub force: f64, pub fired: u32 }

#[derive(Clone)]
pub struct Shooter {
    pub order: Order,
    pub gun: Option<usize>,
    /// Bodies the hands have just let go or let fall, still too close to knock against, and loose magazines known of.
    pub lost: Vec<u32>,
    pub known: usize,
    pub hands: [Hand; 2],
    pub finger: Finger,
    pub aim: Aim,
    pub jobs: VecDeque<Step>,
    pub job_t: f64,
    /// How far the magazine in the hand should be from home, along the well.
    pub deep: f64,
    pub pouch: Vec<Spare>,
    /// Force the right thumb means to put on the magazine catch and the slide stop, and what it puts on them.
    pub thumb: [f64; 2],
    pub pressed: [f64; 2],
    /// What the eyes are on when it is not the target.
    pub gaze: Option<V3>,
    pub shape: [HandShape; 2],
    pub grasps: Grasps,
    chain: [Chain; 2],
    neck: Chain,
    pub(super) arm: [Plan; 2],
    head: Plan,
    /// The left arm's posture at the end of its way, and what that was worked out for.
    ends: ([V3; MAX], Pose),
    /// How far short of its planned place each hand must stay, the arm being as long as it is.
    pub miss: [f64; 2],
    /// How far the arms are taken over from the balance sense.
    taken: [f64; 2],
    felt: Vec<Felt>,
    eyes: (f64, f64),
    pub since_shot: f64,
    /// Impulse of a shot, N·s, as learned from the ones before.
    kick: f64,
    /// Way the chest faces, averaged over half a second.
    pub(super) square: f64,
    /// Heading of the hips, as slowly felt.
    pub(super) hips: f64,
    pub reach: f64,
    rng: Rng,
    /// Wanted gun pose, kept for tests and the overlay, and where the gun is from there, averaged over a moment.
    pub goal: Pose,
    pub gap: Pose,
}

const ARM_REST: [V3; MAX] = [V3::new(0.15, 0.10, 0.0), V3::new(1.15, -0.25, -0.1), V3::new(0.55, 0.0, 0.2), V3::new(0.0, 0.0, 0.0)];
/// How much each joint of the arm minds being away from there.
const ARM_EASE: [f64; MAX] = [4.0, 0.3, 0.4, 2.5];
/// Stiffening of collar bone, shoulder, elbow and wrist in a full grip.
const BRACED: [f64; MAX] = [2.0, 2.2, 2.5, 3.0];

/// Put a gun into a person's hands, both standing at rest. The person must have been spawned and not yet moved.
pub fn arm(w: &mut World, person: usize, gun: usize, spares: &[usize], order: Order) {
    let mut p = w.people[person].clone();
    let mut s = Shooter::new(&p, w, order);
    s.take_up(&mut p, w, gun);
    s.stock(&p, w, spares);
    p.shooter = Some(Box::new(s));
    w.people[person] = p;
}

impl Shooter {
    pub fn new(p: &Person, w: &World, order: Order) -> Self {
        let chain = [[5, 6, 7, 8], [9, 10, 11, 12]].map(|j| Chain::new(p, w, CHEST, &j));
        let shape = [p.def.hand(0), p.def.hand(1)];
        let long = |a: usize| (p.def.joint(a + 1) - p.def.joint(a)).length();
        let gun = w.guns.first().map_or_else(|| std::sync::Arc::new(crate::gun::Shape::pistol()), |g| g.shape.clone());
        Shooter {
            order, gun: None, lost: vec![], known: w.mags.len(), hands: [Hand::new(), Hand::new()], finger: Finger::default(), aim: Aim::new(p.cmd.heading, order.raise),
            jobs: VecDeque::new(), job_t: 0.0, deep: 0.0, pouch: vec![], thumb: [0.0; 2], pressed: [0.0; 2], gaze: None,
            grasps: Grasps::new(&shape, &gun), shape, chain, neck: Chain::new(p, w, CHEST, &[3, 4]),
            arm: [Plan::still(ARM_REST); 2], ends: (ARM_REST, Pose::IDENTITY), head: Plan::still([V3::ZERO; MAX]), taken: [0.0; 2], miss: [0.0; 2],
            felt: vec![], eyes: (0.0, 0.0), since_shot: 9.0, kick: 4.0, square: p.cmd.heading, hips: p.cmd.heading,
            reach: long(12) + long(11), rng: Rng::new(p.id as u64 * 104_729 + 5), goal: Pose::IDENTITY, gap: Pose::IDENTITY,
        }
    }

    /// TEMP: how well the arms reach each place of the drills.
    pub fn probe(&mut self, p: &Person, w: &World, say: bool) -> f64 {
        self.grasps = Grasps::new(&self.shape, &w.guns[0].shape);
        let f = self.chest(p, w);
        let chest = Pose::from_parts(f.o, f.q);
        let trunk = Trunk::of(p, w);
        let gun = self.stance(p, &chest, 0.0, 0.0, 1.0, 1.0);
        let spec = &w.guns[0].mech.spec;
        let m = &spec.magazine;
        let well = |d: f64| Pose::from_parts(m.origin + m.axis * d, Q::IDENTITY);
        let mut total = 0.0;
        let mut right: Option<Laid> = None;
        let mut places = vec![("right", 1, gun * self.grasps.gun[1].0, true)];
        places.push(("belt", 0, body_pose(w, w.mags[self.pouch[0].mag].body) * self.grasps.mag.0, false));
        places.push(("belt2", 0, body_pose(w, w.mags[self.pouch[1].mag].body) * self.grasps.mag.0, false));
        places.push(("below", 0, gun * well(m.well_length + 0.05) * self.grasps.mag.0, false));
        places.push(("mouth", 0, gun * well(m.well_length + 0.01) * self.grasps.mag.0, false));
        places.push(("home", 0, gun * well(-0.004) * self.grasps.mag.0, false));
        places.push(("palm", 0, gun * well(0.0) * self.grasps.palm.0, false));
        places.push(("slide", 0, gun * self.grasps.slide.0, false));
        places.push(("back", 0, gun * Pose::from_translation(V3::Z * -0.045) * self.grasps.slide.0, false));
        let mut c = ARM_REST;
        for (name, i, at, on) in places {
            let ch = &self.chain[i];
            let mut l = ch.lay(&chest, &c);
            if i == 1 || name == "belt" { c = ARM_REST; }
            for _ in 0..25 {
                let mut g = hand_goal(i, &at, &gun, if on { 30.0 } else { 14.0 }, 1.0);
                (g.clear, g.short) = trunk.clear(ch.lay(&chest, &c).o[2], i, 1.0);
                l = ch.reach(&chest, &mut c, &ARM_REST, &[ARM_EASE[0] + num("CE", 10.0), ARM_EASE[1], ARM_EASE[2], ARM_EASE[3]], &g, 2);
            }
            let miss = (l.o[3] - at.translation).length();
            let ang = qlog(l.q[3] * at.rotation.conjugate()).length();
            let rho = trunk.out(l.o[2]).0;
            // Room between the forearms, each a line from elbow to wrist.
            let room = if let (0, Some(r)) = (i, &right) { let mut d = 9.0f64; for a in 0..=6 { for b in 0..=6 { let (x, y) = (l.o[2].lerp(l.o[3], a as f64 / 6.0), r.o[2].lerp(r.o[3], b as f64 / 6.0)); d = d.min((x - y).length()); } } d } else { 9.0 };
            let edge: f64 = ch.dofs.iter().map(|&(n, k)| { let (lo, hi) = (ch.lo[n][k], ch.hi[n][k]); let f = ((c[n][k] - 0.5 * (lo + hi)) / (0.5 * (hi - lo))).abs(); ((f - 0.75).max(0.0) / 0.1).powi(2) * if n == 0 { 0.2 } else { 1.0 } }).sum();
            let mut deep = 0.0f64;
            let mut worst = String::new();
            let pose = |b: u32, q: Q, o: V3| Pose::from_parts(o + q * w.bodies[b as usize].com, q);
            for n in 1..4 {
                let a = p.seg[ch.joints[n] + 1];
                let pa = pose(a, l.q[n], l.o[n]);
                let mut against: Vec<(u32, Pose, f64, String)> = (0..4).map(|t| { let b = p.seg[t]; (b, Pose::from_parts(w.kin[b as usize].x, w.kin[b as usize].q), if self_collides(t as u8, ch.joints[n] as u8 + 1) { flesh_give(t as u8, ch.joints[n] as u8 + 1) } else { 9.0 }, NAMES[t].to_string()) }).collect();
                if let (0, Some(r)) = (i, &right) { for m in 1..4 { let b = p.seg[self.chain[1].joints[m] + 1]; if n == 3 && m == 3 { continue; } against.push((b, pose(b, r.q[m], r.o[m]), if self_collides(ch.joints[n] as u8 + 1, self.chain[1].joints[m] as u8 + 1) { 0.012 } else { 9.0 }, NAMES[self.chain[1].joints[m] + 1].to_string())); } }
                for (b, pb, give, tag) in against {
                    for &ca in &w.bodies[a as usize].colliders { for &cb in &w.bodies[b as usize].colliders {
                        let (x, y) = (&w.colliders[ca as usize], &w.colliders[cb as usize]);
                        if let Ok(Some(k)) = parry3d_f64::query::contact(&(pa * x.local), &*x.shape, &(pb * y.local), &*y.shape, 0.0) { let d = -k.dist - give; if d > deep { deep = d; worst = format!("{} in {tag}", NAMES[ch.joints[n] + 1]); } }
                    } }
                }
            }
            let up = if name.starts_with("belt") { 0.0 } else { (l.o[2].y - l.o[1].y + 0.12).max(0.0) };
            let cost = (miss / 0.004).powi(2) + (ang / 0.06).powi(2) + ((0.92 - rho).max(0.0) / 0.05).powi(2) + ((0.085 - room).max(0.0) / 0.01).powi(2) + (up / 0.06).powi(2) + (deep / 0.008).powi(2) + edge * if i == 1 { 3.0 } else { 1.0 };
            if say { println!("{name:6} edge {edge:.1} deep {:.0} mm {worst} miss {:.0} mm {:.2} rad, elbow at {:.2} of the trunk, forearms {:.0} mm apart, elbow {:.0} mm below shoulder, cost {cost:.1}; c {:.2?}", deep * 1e3, miss * 1e3, ang, rho, room * 1e3, (l.o[1].y - l.o[2].y) * 1e3, c.map(|c| [c.x, c.y, c.z])); }
            total += cost.min(400.0);
            if i == 1 { right = Some(l); }
        }
        total
    }

    pub fn bends(&self) -> [[Bend; 5]; 2] { [self.hands[0].bend, self.hands[1].bend] }

    pub fn gaze(&self) -> (f64, f64) { self.eyes }

    /// Which arms the gun has claimed. The others are free to flinch, guard a wound or break a fall.
    pub fn busy(&self) -> [bool; 2] { self.taken.map(|t| t > 0.01) }

    fn chest(&self, p: &Person, w: &World) -> Felt {
        let b = p.seg[CHEST];
        let k = &w.kin[b as usize];
        let o = w.origin(b);
        Felt { q: k.q, o, v: w.point_vel(b, o), w: k.w, hips: w.kin[p.seg[0] as usize].w.y }
    }

    /// Close both hands round a gun that is brought to them, with the arms already where they belong.
    fn take_up(&mut self, p: &mut Person, w: &mut World, gun: usize) {
        self.gun = Some(gun);
        let f = self.chest(p, w);
        self.felt = vec![f; FEEL + 1];
        let chest = Pose::from_parts(f.o, f.q);
        self.aim_at(p, &chest, 1.0);
        let goal = self.stance(p, &chest, self.aim.yaw.x, self.aim.pitch.x, self.aim.up.x, 0.0);
        self.goal = goal;
        for i in 0..2 {
            let seat = goal * self.grasps.gun[i].0;
            let mut c = ARM_REST;
            let l = self.chain[i].reach(&chest, &mut c, &ARM_REST, &ARM_EASE, &hand_goal(i, &seat, &goal, 30.0, 0.0), 60);
            for n in 0..MAX {
                let b = p.seg[self.chain[i].joints[n] + 1] as usize;
                let com = w.bodies[b].com;
                let k = &mut w.kin[b];
                k.q = l.q[n];
                k.rot = M3::from_quat(l.q[n]);
                k.x = l.o[n] + l.q[n] * com;
                k.v = V3::ZERO;
                k.w = V3::ZERO;
            }
            let now = Plan::still(c);
            let mut a = now;
            drive(p, w, &self.chain[i], &mut a, &now, &l, &Load { m: 0.45, at: goal.translation, ..Load::default() }, 0.0, 1.0, 0.004);
            self.arm[i] = now;
            self.taken[i] = 1.0;
            for &n in &self.chain[i].joints { p.muscles[n].settle(); }
            self.hands[i].bend = self.grasps.gun[i].1;
        }
        // The gun sits where the firing hand has it.
        let b = w.guns[gun].body as usize;
        let at = body_pose(w, p.seg[HAND_R]) * self.grasps.gun[1].0.inverse();
        let com = w.bodies[b].com;
        let k = &mut w.kin[b];
        k.q = at.rotation.normalize();
        k.rot = M3::from_quat(k.q);
        k.x = at.translation + k.q * com;
        k.v = V3::ZERO;
        k.w = V3::ZERO;
        for i in [1, 0] { self.grasp(p, w, i, On::Gun); self.hands[i].squeeze = 1.0; }
        self.hold_on(p, w, 0.0);
        w.sleep_now_dirty();
    }

    pub fn update(&mut self, p: &mut Person, w: &mut World) {
        let h = w.rates.h;
        let every = (1.0 / (RATE * h)).round() as u64;
        if w.tick % every == 0 { self.plan(p, w, every as f64 * h); }
        self.press(p, w, h);
    }

    fn plan(&mut self, p: &mut Person, w: &mut World, dt: f64) {
        let now = self.chest(p, w);
        self.felt.push(now);
        while self.felt.len() > FEEL + 1 { self.felt.remove(0); }
        let f = self.felt[0];
        let ahead = FEEL as f64 * dt;
        let chest = Pose::from_parts(f.o + f.v * ahead, (qexp(f.w * ahead) * f.q).normalize());
        self.since_shot += dt;
        self.square += turn(yaw_of(chest.rotation) - self.square) * dt / num("ST", 1.5);
        if let Some(gun) = self.gun.map(|g| &w.guns[g]) {
            if gun.fired != self.finger.fired {
                self.finger.fired = gun.fired;
                self.since_shot = 0.0;
                if let Some(s) = gun.last { self.kick += 0.3 * (s.at.vel.length() * s.at.bullet_mass + s.at.gas_momentum - self.kick); }
            }
        }

        self.aim_at(p, &chest, dt);
        self.correct(w, dt);
        let (yaw, pitch) = self.aim.bore(&mut self.rng, dt);
        let goal = self.stance(p, &chest, yaw, pitch, self.aim.up.x, self.aim.work.x);
        self.goal = goal;
        self.work(p, w, dt);
        self.trigger(w, dt);
        self.hold_on(p, w, dt);
        self.send_hands(p, w, &goal, dt);
        let load = self.gun.map(|g| { let b = w.guns[g].body as usize; (w.bodies[b].m, goal.translation + goal.rotation * w.bodies[b].com) });
        self.feet_and_trunk(p, w, load, dt);
        self.arms(p, w, &chest, &goal, load, dt);
        self.head_up(p, w, &chest, &goal, dt);
    }

    fn arms(&mut self, p: &mut Person, w: &World, chest: &Pose, goal: &Pose, load: Option<(f64, V3)>, dt: f64) {
        let both = self.hands.iter().filter(|h| h.on == On::Gun).count().max(1) as f64;
        // A practised hand meets the recoil it knows is coming: a push forward just after each shot.
        let t = self.since_shot / 0.10;
        let brace = if t < 1.0 { goal.rotation * V3::Z * (self.kick * (1.0 - cos(2.0 * PI * t)) / 0.10) } else { V3::ZERO };
        let other = self.hands[0].felt;
        let trunk = Trunk::of(p, w);
        for i in 0..2 {
            let h = &self.hands[i];
            let busy = h.on != On::Nothing || (i == 0 && !self.jobs.is_empty());
            let mut arm = self.arm[i];
            if !busy {
                if self.taken[i] == 0.0 { continue; }
                // An arm with nothing left to do comes down beside the body, then goes back to whoever else moves it.
                let j = &self.chain[i].joints;
                let high = (arm.c[1].x - 0.3).clamp(0.0, 1.0);
                let mut far = 0.0f64;
                for n in 0..MAX {
                    let to = p.muscles[j[n]].want + if n == 1 { V3::Y * (0.6 * high) } else { V3::ZERO };
                    let e = (to - arm.c[n]).clamp_length_max(0.8);
                    far = far.max(e.length());
                    arm.c[n] += e * (dt / 0.13);
                }
                if far < 0.12 { self.taken[i] -= self.taken[i] * dt / 0.12; }
                if self.taken[i] < 0.01 {
                    for &n in j { let m = &mut p.muscles[n]; (m.over_w, m.push, m.stiff, m.quick) = (V3::ZERO, V3::ZERO, V3::ONE, 1.0); }
                    self.taken[i] = 0.0;
                    continue;
                }
                let l = self.chain[i].lay(chest, &arm.c);
                drive(p, w, &self.chain[i], &mut arm, &self.arm[i], &l, &Load::default(), 0.5, self.taken[i], dt);
                for &n in j { let m = &mut p.muscles[n]; (m.stiff, m.quick) = (V3::ONE, 1.0); }
                self.arm[i] = arm;
                continue;
            }
            if self.taken[i] == 0.0 { arm = Plan::still(std::array::from_fn(|n| w.joints[p.joint[self.chain[i].joints[n]] as usize].c)); self.arm[i] = arm; }
            self.taken[i] += (1.0 - self.taken[i]) * (dt / 0.12);
            let share = match (h.on, load) {
                (On::Gun, Some((m, at))) => Load { m: m / both, at, turn: 0.004 / both, force: brace / both - if i == 1 { other } else { V3::ZERO } },
                (On::Mag(n), _) => { let b = w.mags[n].body as usize; Load { m: w.bodies[b].m, at: w.kin[b].x, ..Load::default() } }
                (On::Slide | On::Base, _) => Load { m: 1.0e-6, at: h.at.transform_point(self.shape[i].grip), force: other, ..Load::default() },
                _ => Load::default(),
            };
            let eager = if h.on == On::Gun { self.aim.eager() } else { (h.vel.length() / 0.4).min(1.0) };
            let sent = h.sent();
            // On its way a free hand turns as it comes easiest, and its elbow keeps clear of the ribs.
            let way = if h.on == On::Nothing && self.jobs.front() == Some(&Step::Regrip) { ((h.goal.translation - h.at.translation).length() / 0.10).min(1.0) } else { 0.0 };
            let tight = self.aim.work.x.max(way * num("WE", 1.0));
            let mut to = hand_goal(i, &sent, goal, if h.on == On::Gun { 30.0 } else { 14.0 * (1.0 - num("WQ", 0.95) * way) }, tight);
            // An elbow that would sink into the ribs is brought out beside them.
            (to.clear, to.short) = trunk.clear(self.chain[i].lay(chest, &arm.c).o[2], i, tight);
            let mut ease = [ARM_EASE[0] + num("CE", 10.0) * self.aim.work.x, ARM_EASE[1], ARM_EASE[2], ARM_EASE[3]];
            let mut rest = ARM_REST;
            if way > 0.0 {
                // The arm heads for the posture it will end in, so it does not wind itself up on the way.
                let (mut c, was) = self.ends;
                let new = (was.translation - h.goal.translation).length() > 0.05 || (was.rotation * h.goal.rotation.conjugate()).w.abs() < 0.97;
                if new { c = ARM_REST; }
                let mut end = hand_goal(i, &h.goal, goal, 14.0, tight);
                for _ in 0..if new { 12 } else { 1 } {
                    (end.clear, end.short) = trunk.clear(self.chain[i].lay(chest, &c).o[2], i, tight);
                    self.chain[i].reach(chest, &mut c, &ARM_REST, &ease, &end, 1);
                }
                self.ends = (c, h.goal);
                rest = c;
                for e in &mut ease { *e += num("PE", 60.0) * way; }
            }
            let l = self.chain[i].reach(chest, &mut arm.c, &rest, &ease, &to, 2);
            drive(p, w, &self.chain[i], &mut arm, &self.arm[i], &l, &share, eager, self.taken[i], dt);
            self.arm[i] = arm;
            self.miss[i] = (l.o[3] - sent.translation).length();
            let firm = h.squeeze.max(if busy { 0.6 } else { 0.0 });
            for (n, k) in BRACED.iter().enumerate() {
                let m = &mut p.muscles[self.chain[i].joints[n]];
                let hard = 1.0 + (k - 1.0) * firm * (1.0 + (num("BR", 2.0) - 1.0) * self.aim.work.x);
                // A slack hand goes with a slack wrist and elbow.
                let hard = if h.on == On::Gun && n > 1 { hard * (h.squeeze / num("LX", 0.4)).clamp(0.12, 1.0) } else { hard };
                m.stiff = V3::splat(hard);
                // The stretch reflex adds its own share, however hard the muscles are set against each other.
                m.quick = 1.0 / hard.max(1.0);
            }
            // Physiological tremor, strongest where the levers are small.
            p.muscles[self.chain[i].joints[3]].push.y += 0.10 * self.aim.drift[2 + i][1];
        }
    }

    /// Turn the feet when the arms and spine would have to twist too far, twist the spine for the rest.
    fn feet_and_trunk(&mut self, p: &mut Person, w: &World, load: Option<(f64, V3)>, dt: f64) {
        let up = self.aim.up.x;
        let want = self.aim.yaw.x - BLADE * up;
        // The feet set off for where the target is, not for where the swing has come to.
        let off = turn(self.aim.was.0 - BLADE * up - p.cmd.heading);
        let moving = p.cmd.vel[0].abs() + p.cmd.vel[1].abs() > 0.05;
        if off.abs() > if moving { 0.15 } else { 0.55 } { p.cmd.heading += off; }
        // Raised arms more than double the body's turning inertia. The hips hold it still, and drive a planned swing.
        let turning = |spin: f64| (1.6 * self.aim.yaw.a - 40.0 * (spin - 0.7 * self.aim.yaw.v)) * up;
        let (hips, chest) = (turning(self.felt[0].hips), turning(self.felt[0].w.y));
        // Only a foot that bears weight can turn the body.
        let on = [FOOT_L, FOOT_R].map(|s| p.load[s] + p.load[s + 1]);
        let left = if on[0] + on[1] > 0.05 { on[0] / (on[0] + on[1]) } else { 0.5 };
        p.muscles[13].push.z = -left * hips;
        p.muscles[17].push.z = (1.0 - left) * hips;
        let pel = yaw_of(w.kin[p.seg[0] as usize].q);
        // Only a real turn of the hips changes the twist asked of the spine, not their sway.
        let gone = turn(pel - self.hips);
        self.hips += (gone - gone.clamp(-0.12, 0.12)) * dt / 0.1;
        let twist = turn(want - self.hips).clamp(-0.65, 0.65);
        for (j, z) in [(0, 0.16), (1, 0.24), (2, 0.34)] {
            // The balance sense knows the weight of the body's own parts, not of what the hands hold.
            let push = load.map_or(V3::ZERO, |(m, at)| {
                let jt = &w.joints[p.joint[j] as usize];
                let ax = w.kin[p.seg[PARENT[j + 1]] as usize].q * jt.fa;
                ax.conjugate() * (at - w.origin(p.seg[j + 1])).cross(v3(0.0, m * G, 0.0))
            });
            let m = &mut p.muscles[j];
            m.stiff = V3::ONE + v3(1.5, 1.5, 3.0) * up;
            // Bracing stiffens the trunk about its own posture and leaves what balance asks for as it was.
            m.push = push + V3::Z * chest - (m.stiff - V3::ONE) * m.kp * m.want;
            m.bias = v3(up * (0.03 - 0.10 * self.aim.pitch.x), 0.0, twist * z);
        }
    }

    /// Bring the eye down to the sights and turn the face to the target; the eyes themselves do the rest.
    fn head_up(&mut self, p: &mut Person, w: &World, chest: &Pose, gun: &Pose, dt: f64) {
        let d = &p.def;
        let head = p.seg[HEAD];
        let hq = w.kin[head as usize].q;
        let eye_l = d.eyes.last().map_or(V3::ZERO, |e| arr(*e) - d.joint(HEAD));
        let eye = w.origin(head) + hq * eye_l;
        let to = self.gaze.unwrap_or(self.order.target) - eye;
        let (ty, tp) = angles(hq.conjugate() * to);
        let step = 9.0 * dt;
        self.eyes.0 = (self.eyes.0 + (ty - self.eyes.0).clamp(-step, step)).clamp(-0.65, 0.65);
        self.eyes.1 = (self.eyes.1 + (tp - self.eyes.1).clamp(-step, step)).clamp(-0.5, 0.45);
        let k = self.aim.up.x * (1.0 - self.aim.work.x);
        let (y, q) = angles(to);
        // The head follows the plan of the gun when aiming and leads it a little on a big turn.
        let yaw = self.aim.yaw.x;
        let look = facing(yaw + 0.5 * turn(y - yaw), self.aim.pitch.x * k + if self.gaze.is_some() { 0.6 } else { 1.0 } * q * (1.0 - k));
        let u = gun.rotation * V3::Z;
        let sight = gun.translation + gun.rotation * v3(0.0, 0.0185, 0.0);
        let on = sight - u * (sight - eye).dot(u);
        let g = Goal { point: eye_l, at: on, q: look, w_at: 25.0 * k, w_q: v3(12.0, 12.0, 5.0), elbow: V3::ZERO, clear: V3::ZERO, short: 0.0 };
        let mut h = self.head;
        let l = self.neck.reach(chest, &mut h.c, &[V3::ZERO; MAX], &[1.0; MAX], &g, 2);
        for i in 0..2 { let from = self.head.c[i]; let s = 6.0 * dt; h.c[i] = from + (h.c[i] - from).clamp(V3::splat(-s), V3::splat(s)); }
        drive(p, w, &self.neck, &mut h, &self.head, &l, &Load::default(), 0.0, 1.0, dt);
        self.head = h;
    }
}

/// The body between hips and shoulders as an upright oval, for arms to go round.
pub struct Trunk { low: V3, high: V3, face: Q }

impl Trunk {
    pub fn of(p: &Person, w: &World) -> Self { Trunk { low: w.origin(p.seg[0]), high: w.origin(p.seg[CHEST]), face: rot_y(yaw_of(w.kin[p.seg[2] as usize].q)) } }

    /// How far out a point is, 1 where a hand or an arm just clears the skin, and which way is out.
    pub fn out(&self, x: V3) -> (f64, V3) {
        let mid = self.low.lerp(self.high, ((x.y - self.low.y) / (self.high.y - self.low.y)).clamp(0.0, 1.0));
        let d = self.face.conjugate() * (x - mid);
        let d = v3(d.x / 0.26, 0.0, d.z / 0.27);
        (d.length(), self.face * d.normalize_or_zero())
    }

    /// Which way an elbow that would end up on the belly has to go to be beside it, and how far.
    fn clear(&self, x: V3, i: usize, work: f64) -> (V3, f64) {
        let side = if i == 0 { 1.0 } else { -1.0 };
        let d = self.face.conjugate() * (x - self.low);
        let near = ((num("EZ", 0.55) - d.z) / 0.15).clamp(0.0, 1.0);
        let short = num("ER", 0.246) * (work * num("EL", 4.0)).min(1.0) - d.x * side;
        // The rule fades out over a few centimetres past the ribs, so the elbow comes to rest and does not hop.
        let hold = (1.0 + short / 0.06).clamp(0.0, 1.0);
        (self.face * V3::X * (side * near * hold * num("EK", 40.0) * work.sqrt()), short.min(num("ES", 0.012)))
    }
}

/// Wrist pose for the arm solver, elbow down and a little out.
fn hand_goal(i: usize, at: &Pose, gun: &Pose, w_q: f64, work: f64) -> Goal {
    let out = gun.rotation * V3::X * if i == 0 { 1.0 } else { -1.0 };
    Goal { point: V3::ZERO, at: at.translation, q: at.rotation, w_at: 100.0, w_q: V3::splat(w_q), elbow: out * (0.6 - 0.3 * work) - V3::Y * 0.3 - gun.rotation * V3::Z * (0.11 * work), clear: V3::ZERO, short: 0.0 }
}

/// Give a chain's muscles their targets and the torque the planned motion needs. `eager` is how much of the planned
/// acceleration is paid for in advance: all of it on a deliberate swing, none when only following the chest. `taken`
/// is how far the chain is taken over from whoever else moves it.
#[allow(clippy::too_many_arguments)]
fn drive(p: &mut Person, w: &World, ch: &Chain, arm: &mut Plan, was: &Plan, l: &Laid, load: &Load, eager: f64, taken: f64, dt: f64) {
    let k = dt / 0.016;
    for i in 0..ch.len() {
        let v = (arm.c[i] - was.c[i]) / dt;
        arm.v[i] = was.v[i] + (v - was.v[i]) * k;
        arm.a[i] = was.a[i] + (((arm.v[i] - was.v[i]) / dt).clamp(V3::splat(-120.0), V3::splat(120.0)) - was.a[i]) * k;
    }
    // Answering every sway of the chest in full would drive the sway on.
    let lead = 0.5 + 0.5 * eager;
    let tau = ch.torque(p, w, l, &arm.v, &arm.a.map(|a| a * eager), load);
    for i in 0..ch.len() {
        let n = ch.joints[i];
        let j = &w.joints[p.joint[n] as usize];
        let v = arm.v[i];
        let m = &mut p.muscles[n];
        let slow = j.kd + j.damp + j.kp * p.reflex_gain * m.quick;
        m.over = arm.c[i] + v * LAG * lead;
        m.over_w = V3::splat(taken);
        m.push = (tau[i] + slow * v * lead) * taken;
    }
}
