//! A person with a gun. Aim says where the gun should be, the drills say where each hand should be, and here that
//! becomes targets and expected torques for the arms, neck and trunk. Everything else is left to the muscles.
pub use super::aim::*;
pub use super::handle::*;
use crate::gun::gunmech::Mechanism;
use super::hands::*;
use super::limb::*;
use super::pickup::Seek;
use super::stoop::Stoop;
use super::*;
use std::collections::VecDeque;

/// Control ticks per second.
const RATE: f64 = 250.0;
/// Muscle activation lag that the nervous system allows for.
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

/// The trigger finger. `want` is how far it means to have the pad, metres. `tap`: the button is up again, so it lets go as soon as this pull is through.
#[derive(Clone, Copy, Debug, Default)]
pub struct Finger { pub on: bool, pub want: f64, pub force: f64, pub fired: u32, pub tap: bool }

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
    /// How many more things the hands will put right by themselves until the gun they are loading is loaded.
    pub(super) mends: u8,
    /// A gun being fetched, how low the body should be for it, and what gets it there.
    pub seek: Option<Seek>,
    pub low: f64,
    pub stoop: Option<Stoop>,
    /// After fetching a gun: how long the body has stood well, until it is fit to aim. The gun stays close till then.
    pub gather: Option<f64>,
    /// Off balance on the way up, and not yet caught.
    pub stumbles: bool,
    /// Falling, on the floor or getting up: the arms answer to the body, and the gun stays in the right hand.
    pub sprawls: bool,
    /// An arm is not yet in the posture that suits where the hand is, and for how long to look out for that.
    wound: [bool; 2],
    wary: f64,
    /// For how long he has stood well since.
    stood: f64,
    /// Where the gun was when it was taken, and how long ago: it comes to where it belongs from there.
    pub lift: Option<(Pose, f64)>,
    /// How far the magazine in the hand should be from home, along the well.
    pub deep: f64,
    pub pouch: Vec<Spare>,
    /// Loose rounds on the belt, by their places in `World::rounds`, and the holds that keep them there.
    pub loops: Vec<(usize, u32)>,
    /// Force the right thumb means to put on the magazine catch and the slide stop, and what it puts on them.
    pub thumb: [f64; 2],
    pub pressed: [f64; 2],
    /// What the eyes are on when it is not the target.
    pub gaze: Option<V3>,
    pub shape: [HandShape; 2],
    pub(super) girth: Girth,
    pub grasps: Grasps,
    pub(super) chain: [Chain; 2],
    neck: Chain,
    arm: [Plan; 2],
    head: Plan,
    /// How far short of its planned place each hand must stay, the arm being as long as it is.
    pub miss: [f64; 2],
    /// How far the arms are taken over from the balance sense, and how far the neck is.
    taken: [f64; 2],
    nods: f64,
    felt: Vec<Felt>,
    eyes: (f64, f64),
    pub since_shot: f64,
    /// Seconds times two that the arms may still sway after a shot or a swing.
    stir: f64,
    /// What differs from one shot to the next: strength and length of the push against it, and the grip of each hand.
    pub(super) chance: [f64; 4],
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
/// The same for a hand at the belt: elbow out behind it, forearm across.
const BELT_REST: [V3; MAX] = [V3::new(0.35, -0.05, 0.0), V3::new(0.2, -0.3, -1.1), V3::new(1.45, 0.0, -0.5), V3::new(0.2, -0.5, 0.0)];
const ARM_EASE: [f64; MAX] = [4.0, 0.3, 0.4, 2.5];
/// Stiffening of collar bone, shoulder, elbow and wrist in a full grip.
const BRACED: [f64; MAX] = [2.3, 2.55, 2.95, 1.65];

/// Put a gun into a person's hands, both standing at rest. The person must have been spawned and not yet moved.
/// With a gun that takes no magazine they get a handful of loose rounds.
pub fn arm(w: &mut World, person: usize, gun: usize, spares: &[usize], order: Order) {
    let mut p = w.people[person].clone();
    let mut s = Shooter::new(&p, w, order);
    s.take_up(&mut p, w, gun);
    s.stock(&p, w, spares);
    if w.guns[gun].mech.well().is_none() { s.stock_loops(&p, w, gun, 6); }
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
            jobs: VecDeque::new(), job_t: 0.0, mends: 0, seek: None, low: 0.0, stoop: None, gather: None, stumbles: false, sprawls: false, wound: [false; 2], wary: 0.0, stood: 0.0, lift: None, deep: 0.0, pouch: vec![], loops: vec![], thumb: [0.0; 2], pressed: [0.0; 2], gaze: None,
            grasps: Grasps::new(&shape, &gun), shape, girth: Trunk::girth(p), chain, neck: Chain::new(p, w, CHEST, &[3, 4]),
            arm: [Plan::still(ARM_REST); 2], head: Plan::still([V3::ZERO; MAX]), taken: [0.0; 2], nods: 1.0, miss: [0.0; 2],
            felt: vec![], eyes: (0.0, 0.0), since_shot: 9.0, stir: 0.0, chance: [0.0; 4], kick: 4.0, square: p.cmd.heading, hips: p.cmd.heading,
            reach: long(12) + long(11), rng: Rng::new(p.id as u64 * 104_729 + 5), goal: Pose::IDENTITY, gap: Pose::IDENTITY,
        }
    }

    pub fn bends(&self) -> [[Bend; 5]; 2] { [self.hands[0].shown, self.hands[1].shown] }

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
            self.arm[i] = Plan::still(c);
            drive(p, w, &self.chain[i], &self.arm[i], &l, &Load { m: 0.45, at: goal.translation, ..Load::default() }, Drive { eager: 0.0, lead: 0.5, taken: 1.0 });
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

    /// Kilograms of the gun in each hand.
    pub fn carried(&self, w: &World) -> [f64; 2] {
        let on = [0, 1].map(|i| (self.hands[i].on == On::Gun) as u8 as f64);
        let m = self.gun.map_or(0.0, |g| w.bodies[w.guns[g].body as usize].m);
        on.map(|x| m * x / (on[0] + on[1]).max(1.0))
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
        self.square += turn(yaw_of(chest.rotation) - self.square) * dt / 1.5;
        if let Some(gun) = self.gun.map(|g| &w.guns[g]) {
            if gun.fired != self.finger.fired {
                self.finger.fired = gun.fired;
                self.since_shot = 0.0;
                self.chance = std::array::from_fn(|_| self.rng.normal().clamp(-2.0, 2.0));
                if let Some(s) = gun.last { self.kick += 0.3 * (s.at.vel.length() * s.at.bullet_mass + s.at.gas_momentum - self.kick); }
            }
        }

        self.sprawl(p, w);
        self.aim_at(p, &chest, dt);
        self.correct(w, dt);
        let (yaw, pitch) = self.aim.bore(&mut self.rng, dt);
        let mut goal = self.trimmed(self.stance(p, &chest, yaw, pitch, self.aim.up.x, self.aim.work.x));
        if let Some((from, t)) = self.lift.as_mut() {
            *t += dt;
            let u = (*t / 0.8).min(1.0);
            let u = u * u * (3.0 - 2.0 * u);
            goal = Pose::from_parts(from.translation.lerp(goal.translation, u), mix(from.rotation, goal.rotation, u));
            if u >= 1.0 { self.lift = None; }
        }
        self.goal = goal;
        self.work(p, w, &chest, dt);
        self.trigger(w, dt);
        self.hold_on(p, w, dt);
        self.send_hands(p, w, &goal, dt);
        let load = self.gun.map(|g| { let b = w.guns[g].body as usize; (w.bodies[b].m, goal.translation + goal.rotation * w.bodies[b].com) });
        if let Some(mut s) = self.stoop.take() {
            let holds = s.update(p, w, self.low, dt);
            if self.low == 0.0 && s.calm { s.end(p); } else if holds { self.stoop = Some(s); }
        } else { self.feet_and_trunk(p, w, load, dt); }
        self.collect(p, w, dt);
        self.arms(p, w, &chest, &goal, load, dt);
        self.head_up(p, w, &chest, &goal, dt);
    }

    fn arms(&mut self, p: &mut Person, w: &World, chest: &Pose, goal: &Pose, load: Option<(f64, V3)>, dt: f64) {
        let both = self.hands.iter().filter(|h| h.on == On::Gun).count().max(1) as f64;
        // A practised hand meets the recoil it knows is coming: a push forward just after each shot.
        // No two pushes are quite as hard or as well timed.
        let long = 0.10 * (1.0 + 0.12 * self.chance[1]);
        let t = self.since_shot / long;
        let brace = if t < 1.0 { goal.rotation * V3::Z * (self.kick * (1.0 + 0.22 * self.chance[0]) * (1.0 - cos(2.0 * PI * t)) / long) } else { V3::ZERO };
        // For a second after a shot or a swing the arms are held against swaying on. Then they only hold still.
        self.stir = (self.stir - dt / 0.5).max(3.0 * self.aim.eager());
        if self.since_shot < dt { self.stir = 2.0; }
        let stirred = self.stir.min(1.0);
        let other = self.hands[0].felt;
        let trunk = Trunk::of(p, w, self.girth);
        for i in 0..2 {
            let h = &self.hands[i];
            let busy = !self.sprawls && (h.on != On::Nothing || self.sent(i));
            let mut c = self.arm[i].c;
            let ends = self.chain[i].len();
            if !busy {
                if self.taken[i] == 0.0 { continue; }
                // An arm with nothing left to do comes down beside the body, then goes back to whoever else moves it.
                let j = &self.chain[i].joints;
                let high = (c[1].x - 0.3).clamp(0.0, 1.0);
                let mut far = 0.0f64;
                if self.sprawls { self.taken[i] -= self.taken[i] * dt / 0.04; }
                for n in 0..MAX {
                    let to = p.muscles[j[n]].want + if n == 1 { V3::Y * (0.6 * high) } else { V3::ZERO };
                    let e = (to - c[n]).clamp_length_max(0.8);
                    far = far.max(e.length());
                    c[n] += e * (dt / 0.13);
                }
                if far < 0.12 { self.taken[i] -= self.taken[i] * dt / 0.12; }
                if self.taken[i] < 0.01 {
                    for &n in j { let m = &mut p.muscles[n]; (m.over_w, m.push, m.stiff, m.quick) = (V3::ZERO, V3::ZERO, V3::ONE, 1.0); }
                    self.taken[i] = 0.0;
                    continue;
                }
                let l = self.chain[i].lay(chest, &c);
                self.arm[i] = self.arm[i].next(&c, ends, dt);
                drive(p, w, &self.chain[i], &self.arm[i], &l, &Load::default(), Drive { eager: 0.5, lead: 0.75, taken: self.taken[i] });
                for &n in j { let m = &mut p.muscles[n]; (m.stiff, m.quick) = (V3::ONE, 1.0); }
                continue;
            }
            if self.taken[i] == 0.0 { c = std::array::from_fn(|n| w.joints[p.joint[self.chain[i].joints[n]] as usize].c); self.arm[i] = Plan::still(c); }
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
            let way = if h.on == On::Nothing && matches!(self.jobs.front(), Some(Step::Regrip | Step::Fetch | Step::Pass | Step::Reach)) { ((h.goal.translation - h.at.translation).length() / 0.10).min(1.0) } else if matches!(self.jobs.front(), Some(Step::Rise | Step::Pass)) { 1.0 } else { 0.0 };
            let way = if self.wound[i] { 1.0 } else { way };
            let tight = self.aim.work.x.max(way);
            let mut to = hand_goal(i, &sent, goal, if h.on == On::Gun { 30.0 } else { 14.0 * (1.0 - 0.95 * way) }, tight);
            // An elbow that would sink into the ribs is brought out beside them.
            (to.clear, to.short) = trunk.clear(&self.chain[i].lay(chest, &c), i, tight);
            let mut ease = [ARM_EASE[0] + 10.0 * self.aim.work.x, ARM_EASE[1], ARM_EASE[2], ARM_EASE[3]];
            let mut rest = ARM_REST;
            if way > 0.0 || self.wary > 0.0 {
                // The arm heads for the posture it will end in, so it does not wind itself up on the way.
                let easy = if self.jobs.front() == Some(&Step::Fetch) { BELT_REST } else { ARM_REST };
                let mut e = easy;
                let mut end = hand_goal(i, &h.goal, goal, 14.0, tight);
                for _ in 0..12 {
                    (end.clear, end.short) = trunk.clear(&self.chain[i].lay(chest, &e), i, tight);
                    self.chain[i].reach(chest, &mut e, &easy, &ease, &end, 1);
                }
                // Whoever got to the gun with the elbow the wrong way round goes on until it is right.
                let far = (0..MAX).map(|n| (e[n] - c[n]).length()).fold(0.0, f64::max);
                self.wound[i] = far > if self.wound[i] { 0.25 } else { 0.5 };
                rest = e;
                for e in &mut ease { *e += 60.0 * way; }
            }
            let l = self.chain[i].reach(chest, &mut c, &rest, &ease, &to, 2);
            self.arm[i] = self.arm[i].next(&c, ends, dt);
            drive(p, w, &self.chain[i], &self.arm[i], &l, &share, Drive { eager: if h.on == On::Gun { 0.25 } else { 0.8 } * eager, lead: 0.5 + 0.5 * eager, taken: self.taken[i] });
            // Shoulders that swing past their plan are slowed, or the gun would dip and rise for a second after each shot.
            if h.on == On::Gun && self.jobs.is_empty() {
                for n in 0..2 {
                    let k = self.chain[i].joints[n];
                    let past = w.joints[p.joint[k] as usize].cdot - self.arm[i].v[n];
                    p.muscles[k].over -= past.clamp_length_max(1.0) * 0.25 * stirred * self.taken[i];
                }
            }
            self.miss[i] = (l.o[3] - sent.translation).length();
            let firm = h.squeeze.max(if busy { 1.2 } else { 0.0 });
            for (n, k) in BRACED.iter().enumerate() {
                let m = &mut p.muscles[self.chain[i].joints[n]];
                let hard = 1.0 + (k - 1.0) * firm * (1.0 + 3.0 * self.aim.work.x);
                // A slack hand goes with a slack wrist and elbow.
                let hard = if h.on == On::Gun && n > 1 { hard * (h.squeeze / 0.4).clamp(0.12, 1.0) } else { hard };
                m.stiff = V3::splat(hard);
                // The stretch reflex adds its own share, however hard the muscles are set against each other.
                m.quick = if self.jobs.is_empty() { 3.0 + 1.5 * stirred } else { 6.0 } / hard.max(1.0);
            }
            // Physiological tremor, strongest where the levers are small.
            p.muscles[self.chain[i].joints[3]].push.y += 0.10 * self.aim.drift[2 + i][1];
        }
    }

    /// Whoever falls or lies there has other uses for the arms than aiming.
    fn sprawl(&mut self, p: &mut Person, w: &mut World) {
        let floor = p.life.as_ref().is_some_and(|l| l.on_floor());
        let falls = p.instinct.as_ref().is_some_and(|d| d.falling() > if self.sprawls { 0.1 } else { 0.7 });
        // The arms come back once he stands: from hanging beside him they find their way, from the floor they do not.
        let pel = w.kin[p.seg[0] as usize].v.length();
        let stands = (w.kin[p.seg[CHEST] as usize].q * V3::Y).y > 0.93 && pel < 0.45 && w.origin(p.seg[0]).y - p.balance.floor > 0.85 * p.leg;
        // Until he faces roughly where the gun is wanted it hangs from his hand.
        let faces = turn(yaw_of(w.kin[p.seg[0] as usize].q) - p.cmd.heading).abs() < 0.8;
        self.stood = if stands && faces && !floor && !falls { self.stood + 1.0 / RATE } else { 0.0 };
        let now = self.gun.is_some() && self.seek.is_none() && self.stoop.is_none() && p.life.is_some() && (floor || falls || self.sprawls && self.stood < 0.2);
        if now {
            if !self.sprawls {
                self.let_go(w, 0);
                self.jobs.clear();
                for m in &mut p.muscles[..3] { (m.stiff, m.push, m.bias) = (V3::ONE, V3::ZERO, V3::ZERO); }
            }
            (self.gather, self.stumbles) = (Some(0.0), true);
        } else if self.sprawls { self.lift = self.gun.map(|g| (w.guns[g].pose(w), 0.0)); }
        self.wary = if now { 3.0 } else { (self.wary - 1.0 / RATE).max(0.0) };
        self.sprawls = now;
        // Rolling about and then turning round to the target, the gun goes with the body and does not lag behind it.
        if self.stumbles && self.gather.is_some() && self.stoop.is_none() {
            let yaw = |s: usize| yaw_of(w.kin[p.seg[s] as usize].q);
            (self.hips, self.square) = (yaw(0), yaw(CHEST));
            if now { self.aim.yaw = Ease::at(self.hips); self.aim.was.0 = self.hips; }
        }
    }

    /// Up from the floor with a gun: stand, turn to where it is wanted, and only then hold it out.
    fn collect(&mut self, p: &mut Person, w: &World, dt: f64) {
        let Some(t) = self.gather else { return };
        if self.seek.is_some() || self.stoop.is_some() { self.gather = Some(0.0); let o = w.origin(p.seg[0]); p.cmd.anchor = [o.x, o.z]; return; }
        if self.gun.is_none() { self.gather = None; return; }
        let to = self.order.target - p.com(w).0;
        p.cmd.heading = atan2(to.x, to.z) - BLADE;
        let pel = &w.kin[p.seg[0] as usize];
        let upright = (w.kin[p.seg[CHEST] as usize].q * V3::Y).y > 0.9 && [FOOT_L, FOOT_R].iter().all(|&s| p.load[s] + p.load[s + 1] > 0.2);
        let well = upright && turn(yaw_of(pel.q) - p.cmd.heading).abs() < 1.0 && p.com(w).1.length() < 0.25 && pel.w.length() < 1.2;
        let t = if well { t + dt } else { 0.0 };
        self.gather = (t < 0.1).then_some(t);
    }

    /// Turn the feet when the arms and spine would have to twist too far, twist the spine for the rest.
    fn feet_and_trunk(&mut self, p: &mut Person, w: &World, load: Option<(f64, V3)>, dt: f64) {
        let up = self.aim.up.x;
        let want = self.aim.yaw.x - BLADE * up;
        // The feet set off for where the target is, not for where the swing has come to.
        let off = turn(self.aim.was.0 - BLADE * up - p.cmd.heading);
        let moving = p.cmd.vel[0].abs() + p.cmd.vel[1].abs() > 0.05;
        if self.seek.is_none() && self.gather.is_none() && self.gun.is_some() && off.abs() > if moving { 0.15 } else { 0.55 } { p.cmd.heading += off; }
        // Raised arms more than double the body's turning inertia. The hips hold it still, and drive a planned swing.
        let turning = |spin: f64| (1.6 * self.aim.yaw.a - 40.0 * (spin - 0.7 * self.aim.yaw.v)) * up;
        let (hips, chest) = (turning(self.felt[0].hips), turning(self.felt[0].w.y));
        // Only a foot that bears weight can turn the body.
        let on = [FOOT_L, FOOT_R].map(|s| p.load[s] + p.load[s + 1]);
        let left = if on[0] + on[1] > 0.05 { on[0] / (on[0] + on[1]) } else { 0.5 };
        // A learned body knows raised arms and their load, and moves its own hips.
        let learned = p.life.is_some();
        if !learned {
            p.muscles[13].push.z = -left * hips;
            p.muscles[17].push.z = (1.0 - left) * hips;
        }
        let pel = yaw_of(w.kin[p.seg[0] as usize].q);
        // Only a real turn of the hips changes the twist asked of the spine, not their sway.
        let gone = turn(pel - self.hips);
        self.hips += (gone - gone.clamp(-0.12, 0.12)) * dt / 0.1;
        let twist = if self.gun.is_some() { turn(want - self.hips).clamp(-0.65, 0.65) } else { 0.0 };
        for (j, z) in [(0, 0.16), (1, 0.24), (2, 0.34)] {
            // The balance sense knows the weight of the body's own parts, not of what the hands hold.
            let push = load.map_or(V3::ZERO, |(m, at)| {
                let jt = &w.joints[p.joint[j] as usize];
                let ax = w.kin[p.seg[PARENT[j + 1]] as usize].q * jt.fa;
                ax.conjugate() * (at - w.origin(p.seg[j + 1])).cross(v3(0.0, m * G, 0.0))
            });
            let m = &mut p.muscles[j];
            // Bracing stiffens the trunk about its own posture and leaves what balance asks for as it was.
            // Under a learned body a spine that twists softly keeps the turning of the hips from the arms.
            let hard = if learned { v3(0.0, 0.0, 1.0 - 0.5 * self.aim.work.x) } else { v3(1.5, 1.5, 3.0) } * up;
            m.stiff = V3::ONE + hard;
            m.push = if learned { V3::ZERO } else { push } + V3::Z * (chest * if learned { 1.0 - 0.5 * self.aim.work.x } else { 1.0 }) - hard * m.kp * m.want;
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
        let mut c = self.head.c;
        let l = self.neck.reach(chest, &mut c, &[V3::ZERO; MAX], &[1.0; MAX], &g, 2);
        for i in 0..2 { let from = self.head.c[i]; let s = 6.0 * dt; c[i] = from + (c[i] - from).clamp(V3::splat(-s), V3::splat(s)); }
        self.head = self.head.next(&c, 2, dt);
        self.nods += (!self.sprawls as u8 as f64 - self.nods) * dt / 0.12;
        drive(p, w, &self.neck, &self.head, &l, &Load::default(), Drive { eager: 0.0, lead: 0.5, taken: self.nods });
    }
}

/// The body between hips and shoulders as an oval round its own axis, for arms to go round.
pub struct Trunk { low: V3, high: V3, face: Q, girth: Girth, ribs: Pose }

/// Half the width of the ribs, how far the front stands out from the spine, and half an upper arm's thickness, then the
/// box round the ribs in their own axes, m.
#[derive(Clone, Copy, Debug)]
pub struct Girth { pub wide: f64, pub deep: f64, pub arm: f64, ribs: (V3, V3) }

impl Trunk {
    pub fn girth(p: &Person) -> Girth {
        let far = |s: usize, axis: usize| p.def.hulls[NAMES[s]].iter().map(|h| h[axis]).fold([f64::MAX, f64::MIN], |[lo, hi], x| [lo.min(x), hi.max(x)]);
        let arm = far(HAND_L - 2, 2);
        let (lo, hi) = (V3::from_array([0, 1, 2].map(|a| far(2, a)[0])), V3::from_array([0, 1, 2].map(|a| far(2, a)[1])));
        Girth { wide: far(3, 0)[1].max(far(2, 0)[1]), deep: far(3, 2)[1].max(far(2, 2)[1]), arm: (arm[1] - arm[0]) * 0.5, ribs: ((lo + hi) * 0.5 - p.def.joint(2), (hi - lo) * 0.5) }
    }

    pub fn of(p: &Person, w: &World, girth: Girth) -> Self { Trunk { girth, ribs: Pose::from_parts(w.origin(p.seg[2]), w.kin[p.seg[2] as usize].q), low: w.origin(p.seg[0]), high: w.origin(p.seg[CHEST]), face: rot_y(yaw_of(w.kin[p.seg[2] as usize].q)) } }

    /// How far out a point is, 1 where a hand or an arm just clears the skin, and which way is out.
    pub fn out(&self, x: V3) -> (f64, V3) {
        let up = (self.high - self.low).normalize();
        let side = (self.face * V3::X - up * up.dot(self.face * V3::X)).normalize();
        let front = side.cross(up);
        let d = x - self.low;
        let along = d.dot(up);
        let past = along - along.clamp(0.0, (self.high - self.low).length());
        let d = v3(d.dot(side) / (self.girth.wide + 0.06), past / 0.27, d.dot(front) / (self.girth.deep + 0.10));
        (d.length(), (side * d.x + up * d.y + front * d.z).normalize_or_zero())
    }

    /// Which way the elbow of a planned arm has to go for the arm to lie clear of the trunk, times how much that
    /// weighs, and how far.
    fn clear(&self, arm: &Laid, i: usize, work: f64) -> (V3, f64) {
        let (a, b) = (self.beside(arm.o[2], i, work), self.off_ribs(arm.o[1], arm.o[2], i));
        if a.0.length() * a.1 > b.0.length() * b.1 { a } else { b }
    }

    /// Which way the elbow has to go for the upper arm to swing down past the ribs and not into them, and how far.
    fn off_ribs(&self, shoulder: V3, elbow: V3, i: usize) -> (V3, f64) {
        let side = if i == 0 { 1.0 } else { -1.0 };
        let (mid, half) = self.girth.ribs;
        let (mut far, mut hard) = (0.0f64, 0.0);
        for part in [0.4, 0.6, 0.8] {
            let d = self.ribs.inverse_transform_point(shoulder.lerp(elbow, part)) - mid;
            let over = (d.y.abs() - half.y) / self.girth.arm;
            let u = d.z / (half.z + self.girth.arm);
            if over >= 1.0 || u.abs() >= 1.0 { continue; }
            let short = ((half.x + self.girth.arm) * (1.0 - u * u).sqrt() - d.x * side) / part;
            if short > far { (far, hard) = (short, 1.0 - over.max(0.0)); }
        }
        (self.ribs.rotation * V3::X * (side * 40.0 * hard), far.min(0.006))
    }

    /// Which way an elbow that would end up on the belly has to go to be beside it, and how far.
    fn beside(&self, x: V3, i: usize, work: f64) -> (V3, f64) {
        let side = if i == 0 { 1.0 } else { -1.0 };
        let d = self.face.conjugate() * (x - self.low);
        let near = ((0.55 - d.z) / 0.15).clamp(0.0, 1.0);
        let short = (self.girth.wide + 0.5 * self.girth.arm) * (work * 4.0).min(1.0) - d.x * side;
        // The rule fades out over a few centimetres past the ribs, so the elbow comes to rest and does not hop.
        let hold = (1.0 + short / 0.06).clamp(0.0, 1.0);
        (self.face * V3::X * (side * near * hold * 40.0 * work.sqrt()), short.min(0.006))
    }
}

/// Wrist pose for the arm solver, elbow down and a little out.
fn hand_goal(i: usize, at: &Pose, gun: &Pose, w_q: f64, work: f64) -> Goal {
    let out = gun.rotation * V3::X * if i == 0 { 1.0 } else { -1.0 };
    Goal { point: V3::ZERO, at: at.translation, q: at.rotation, w_at: 100.0, w_q: V3::splat(w_q), elbow: out * (0.6 - 0.3 * work) - V3::Y * 0.3 - gun.rotation * V3::Z * (0.11 * work), clear: V3::ZERO, short: 0.0 }
}
