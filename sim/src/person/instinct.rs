//! What a person does of their own accord when hurt, startled or falling: flinch, press a hand on what bleeds,
//! put the arms out, tuck the head, look, and get away. Balance and walking stay with the legs' controller. This only
//! hands targets to the muscles, late as real nerves are, and the muscles do what their strength allows.
use super::balance::flat;
use super::escape::{Other, escape, seen, Way};
use super::hands::*;
use super::harm::Spot;
use super::catch::*;
use super::limb::*;
use super::plight::*;
use super::reflex::*;
use super::stagger::Stagger;
use super::*;

/// Control ticks per second.
const RATE: f64 = 125.0;
/// Speed of sound, m/s.
const SOUND: f64 = 343.0;
/// How long the balance organs take to report a fall, in control ticks.
const FEEL: usize = 9;

/// Arms hanging, elbows a little bent.
/// The elbow at the side and the forearm out in front.
const AHEAD: [V3; MAX] = [V3::new(0.02, 0.04, 0.0), V3::new(0.55, -0.42, -0.25), V3::new(1.5, 0.0, 0.0), V3::new(0.1, 0.0, 0.0)];
const HANG: [V3; MAX] = [V3::new(0.05, 0.05, 0.0), V3::new(0.25, -0.15, 0.0), V3::new(0.45, 0.0, 0.1), V3::ZERO];

/// Something that made a noise like a shot, kept by the world for a moment.
#[derive(Clone, Copy, Debug)]
pub struct Bang { pub tick: u64, pub at: V3 }

/// A quick, stereotyped bend of the whole body.
#[derive(Clone, Copy, Debug)]
struct Jolt { from: u64, size: f64, hold: f64, fade: f64, bend: [V3; JOINTS] }

impl Jolt {
    /// Share of the bend at joint `j`.
    fn now(&self, j: usize, tick: u64, h: f64) -> f64 {
        let t = (tick as f64 - self.from as f64) * h - LATE[j];
        if t < 0.0 { 0.0 } else if t < self.hold { self.size } else { self.size * exp(-(t - self.hold) / (self.fade * if j < 3 { 1.7 } else { 1.0 })) }
    }
    fn over(&self, tick: u64, h: f64) -> bool { (tick as f64 - self.from as f64) * h > self.hold + 8.0 * self.fade + 0.1 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    /// The learned body has it.
    Free,
    /// Hang by its own weight.
    Hang,
    /// Press on sore spot number `.0`.
    Guard(usize),
    /// Lay this hand on the other one, which presses on spot `.0`.
    Join(usize),
    /// Hold a hurt arm against the belly.
    Tuck,
    /// Prop the bent trunk with a hand on the thigh.
    Lean,
    /// Meet the ground first.
    Land,
    /// Keep the sitting body up with a hand on the floor.
    Post,
    /// Show an open hand to the danger.
    Ward,
    /// Lean on something solid, or hold on to it if fingers go round it.
    Brace,
    /// Cover the head.
    Cover,
    /// Drawn in before the body, about to go to where it hurts.
    Ready,
}

/// What fright has made of someone.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mood { Calm, Run,
    /// Small and low on the spot, eyes on the danger or a shoulder towards it.
    Hide,
    /// Back up against the wall and slide down it.
    Wall,
}

#[derive(Clone, Debug)]
struct Arm {
    task: Task,
    /// What it does while there is no task, and what it is doing now.
    rest: Task,
    doing: Task,
    /// When the present task may begin to act.
    from: u64,
    /// When the hand first stirs for a wound: the flinch comes before it.
    wakes: u64,
    share: f64,
    /// Where the palm is meant to be and how it moves, chest axes.
    at: V3,
    v: V3,
    was: Plan,
    bend: [Bend; 5],
    prop: Option<Catch>,
    /// Where on the floor it has been put down to hold the trunk up.
    plant: Option<V3>,
    /// For how long it still tries to come round from behind the back, s.
    round: f64,
    /// Whether the hand is laid open.
    open: bool,
    /// Until when it hangs dead: a bullet through or near its nerves takes the feeling and the strength at once.
    numb: u64,
}

#[derive(Clone)]
pub struct Instinct {
    chain: [Chain; 2],
    shape: [HandShape; 2],
    /// Each hand's outline at rest and laid open.
    forms: [[SharedShape; 2]; 2],
    /// How far the skin lies in front of each segment's joint.
    front: [f64; SEGS],
    arm: [Arm; 2],
    jolts: Vec<Jolt>,
    /// The wound that rules how the body is carried, how badly it hurts, how the trunk is held and how far the knees give for it.
    sore: Option<(Place, f64)>,
    fold: [V3; JOINTS],
    low: f64,
    giving: Option<Giving>,
    stagger: Option<Stagger>,
    /// A knee that sags and is caught again: until the next one and until it is over, s, which knee, and how much of its strength goes.
    sag: (f64, f64, usize, f64),
    /// The leg thrown out to catch the weight that goes over the other one, how far that has come, and for how long the weight
    /// has been beyond saving, s.
    throws: (usize, f64),
    lost: f64,
    /// For how long each foot has been off the floor, s.
    aloft: [f64; 2],
    /// Whether there is a wall they mean to get their back against.
    leans: bool,
    /// Whether they have got there, which settles how long the legs will still do.
    there: bool,
    /// Until when they do not reach for anything again, after something was out of reach.
    balk: u64,
    /// How long they have been too low on the feet to come up again, s.
    sunk: f64,
    posture: Posture,
    /// What the hand that does not press does.
    other: Task,
    /// How many wounds have been noticed, and how many bangs heard.
    wounds: usize,
    heard: u64,
    /// How used to shots, 0 to 1.
    used: f64,
    /// 0 calm to 1 terrified, and where the danger is.
    pub fear: f64,
    pub threat: Option<V3>,
    /// Where the eyes want to be, world, and until when.
    look: Option<(V3, u64)>,
    gaze: (f64, f64),
    turn: (f64, f64),
    looking: f64,
    /// How far the head is held aslant of the chest to keep it level.
    tip: f64,
    /// When they will look to see what has happened to them.
    heed: Option<u64>,
    /// Trunk's tilt and speed, and which way and how far the weight has left the feet, as felt, oldest first.
    felt: Vec<(V3, V3, V3)>,
    lean: V3,
    /// Tick of the last time the feet alone did not do.
    unsteady: u64,
    falling: f64,
    down: bool,
    /// Temper: 0 freezes and curls up, 1 runs.
    pub bold: f64,
    /// When the last loud thing reaches the face, and how loud it was.
    pub bang: (u64, f64),
    mood: Mood,
    /// Time to the next shuffle of a sore person, what is left of this one, and which way it goes.
    reel: (f64, f64, [f64; 2]),
    /// When fright turns into a decision.
    decide: Option<u64>,
    way: Way,
    /// Where they were and when, to notice being stuck.
    mark: (V3, u64),
    glance: u64,
    /// How fast this one runs, m/s.
    pace: f64,
    /// Other people, and a gun that points this way, as last seen. How long one has, s.
    others: Vec<Other>,
    aimed: Option<V3>,
    covered: f64,
    rng: Rng,
}

fn side(x: V3, left: bool) -> V3 { if left { x } else { v3(-x.x, x.y, x.z) } }

impl Instinct {
    /// Whether an arm is busy guarding, bracing, warding off or breaking a fall.
    pub fn at_work(&self, i: usize) -> bool { !matches!(self.arm[i].task, Task::Free | Task::Hang) }

    /// What a hand has caught hold of, if it has got there: the body, where on it, and how hard it holds, N.
    pub fn caught(&self, w: &World, i: usize) -> Option<(u32, V3, f64)> { self.arm[i].prop.filter(|x| x.met).map(|x| (x.body, x.spot(w).0, x.pull(w))) }

    /// How sure they are of falling, 0 to 1.
    pub fn falling(&self) -> f64 { self.falling }

    pub fn new(p: &Person, w: &World) -> Self {
        let mut rng = Rng::new(p.id as u64 * 15_485_863 + 11);
        let still = Arm { task: Task::Free, rest: Task::Free, doing: Task::Free, from: 0, wakes: 0, share: 0.0, at: V3::ZERO, v: V3::ZERO, was: Plan::still(HANG), bend: LAX, prop: None, plant: None, round: 0.0, open: false, numb: 0 };
        let forms = [0, 1].map(|i| {
            let s = [HAND_L, HAND_R][i];
            let c = w.bodies[p.seg[s] as usize].colliders[0];
            let rest: Vec<V3> = p.def.hulls[NAMES[s]].iter().map(|x| arr(*x) - p.def.joint(s)).collect();
            let shape = w.colliders[c as usize].shape.clone();
            [shape.clone(), SharedShape::convex_hull(&p.def.hand(i).open(&rest)).unwrap_or(shape)]
        });
        Instinct {
            forms,
            chain: [[5, 6, 7, 8], [9, 10, 11, 12]].map(|j| Chain::new(p, w, CHEST, &j)), shape: [p.def.hand(0), p.def.hand(1)],
            front: std::array::from_fn(|s| p.def.hulls[NAMES[s]].iter().map(|x| x[2]).fold(f64::NEG_INFINITY, f64::max) - p.def.joint(s).z), arm: [still.clone(), still],
            jolts: vec![], sore: None, fold: [V3::ZERO; JOINTS], low: 0.0, giving: None, stagger: None, sag: (0.6, 0.0, 0, 0.0), throws: (0, 0.0), lost: 0.0, aloft: [0.0; 2], leans: false, there: false, sunk: 0.0, balk: 0, posture: Posture::new(p, w, &mut rng), other: Task::Hang, wounds: 0, heard: 0, used: 0.0, fear: 0.0, threat: None, look: None, gaze: (0.0, 0.0), turn: (0.0, 0.0), looking: 0.0, tip: 0.0, heed: None, felt: vec![], lean: V3::ZERO, unsteady: 0, falling: 0.0, down: false,
            bold: rng.f(), bang: (0, 0.0), mood: Mood::Calm, reel: (0.8, 0.0, [0.0; 2]), decide: None, way: Way::default(), mark: (V3::ZERO, 0), glance: rng.range(0.0, 20000.0) as u64, pace: 0.0, others: vec![], aimed: None, covered: 0.0, rng,
        }
    }

    pub fn bends(&self) -> [[Bend; 5]; 2] { [self.arm[0].bend, self.arm[1].bend] }
    pub fn gaze(&self) -> (f64, f64) { self.gaze }

    /// What each hand is about and how far its palm is from where it should be, for looking at.
    pub fn tell(&self, p: &Person, w: &World) -> String {
        let k = &w.kin[p.seg[CHEST] as usize];
        let chest = Pose::from_parts(w.origin(p.seg[CHEST]), k.q);
        let hand = |i: usize| {
            let (a, s) = (&self.arm[i], &self.shape[i]);
            let h = p.seg[[HAND_L, HAND_R][i]];
            let is = w.origin(h) + w.kin[h as usize].q * (s.grip - s.palm * 0.016);
            let palm = chest.inverse_transform_point(is);
            format!("{:?} share {:.2} plan ({:.2} {:.2} {:.2}) palm ({:.2} {:.2} {:.2}){}", a.doing, a.share, a.at.x, a.at.y, a.at.z, palm.x, palm.y, palm.z, a.prop.map_or(String::new(), |x| x.tell(w, is)))
        };
        format!("L {} | R {} | falling {:.2} lean {:.2} fear {:.2} {:?}{}{}{}", hand(0), hand(1), self.falling, self.lean.length(), self.fear, self.mood, if self.giving.is_some() { " legs give" } else { "" }, if self.down { " down" } else { "" }, self.posture.tell())
    }

    /// Nothing has happened to this person yet and nothing is happening.
    fn idle(&self, p: &Person, w: &World) -> bool {
        self.fear < 0.01 && self.mood == Mood::Calm && self.decide.is_none() && self.lean == V3::ZERO && self.aimed.is_none() && self.covered == 0.0 && w.tick < self.glance && self.jolts.is_empty() && p.harm.record.len() == self.wounds && w.bangs.last().map_or(true, |b| b.tick <= self.heard) && self.arm.iter().all(|a| a.share < 0.01 && a.task == Task::Free) && self.looking < 0.01 && self.sore.is_none()
    }

    pub fn update(&mut self, p: &mut Person, w: &mut World) {
        let every = (1.0 / (RATE * w.rates.h)).round() as u64;
        if (w.tick + 7 * p.id as u64) % every != 0 { return; }
        let dt = every as f64 * w.rates.h;
        self.breathe(p);
        self.balance_organs(p, w);
        if self.falling < 0.05 && self.idle(p, w) { return; }
        self.notice(p, w);
        self.listen(p, w);
        self.watch(p, w, dt);
        let (h, tick) = (w.rates.h, w.tick);
        let awake = p.harm.awake * p.tone;
        let pain = p.harm.pain;
        self.fear = (self.fear - dt / 25.0).max(0.6 * pain).max(0.0);
        self.used = (self.used - dt / 30.0).max(0.0);

        // Flinches add up in the muscles' targets.
        let mut bend = [V3::ZERO; JOINTS];
        let mut tense = [0.0f64; JOINTS];
        for j in &self.jolts { for i in 0..JOINTS { let k = j.now(i, tick, h) * awake; bend[i] += j.bend[i] * k; tense[i] = tense[i].max(k.min(1.0)); } }
        self.jolts.retain(|j| !j.over(tick, h));
        // A hand that has something to do lets go of the flinch.
        for (a, c) in self.arm.iter().zip(&self.chain) { if a.doing != Task::Hang { for &j in &c.joints { bend[j] *= 1.0 - a.share; tense[j] *= 1.0 - a.share; } } }
        for (a, c) in self.arm.iter().zip(&self.chain) { if tick < a.numb { for &j in &c.joints[1..] { bend[j] *= 0.15; tense[j] *= 0.15; } } }
        for i in 0..JOINTS { p.muscles[i].jolt = bend[i]; }

        if p.shooter.is_none() {
            // Someone with a wall at the back leans on it instead of folding.
            let leans = self.mood == Mood::Wall && p.drives.wall[2] < 0.45;
            let pang = p.mien.pang(tick, h) * awake;
            let at = self.sore.map(|s| s.0);
            let k = if leans { -0.15 } else { 1.0 + if at.map_or(false, |a| a.on_leg()) { -0.4 } else { 0.45 } * self.failing(w) + 0.7 * pang };
            let cowers = at.is_none() && self.mood == Mood::Hide && self.fear > 0.2 && !self.down;
            let fold = if at.is_some() { Some(self.fold.map(|b| b * k)) } else if cowers { Some(cower(self.fear)) } else { None };
            // Near the floor there is nothing left to push up from, and legs that went on trying would leave it.
            let high = ((w.origin(p.seg[PELVIS]).y - p.balance.floor) / p.leg - 0.40) / 0.25;
            p.push = if self.mood == Mood::Wall && !self.down { 0.6 * high.clamp(0.0, 1.0) } else { 0.0 };
            let slides = leans && high > 0.2 && self.giving.map_or(false, |g| w.tick >= g.from);
            // The unhurt make themselves small on the floor and stir less.
            let at = at.or((self.down && self.fear > 0.1).then_some(Place { part: Part::Chest, side: 0.0, front: 1.0, deep: false })).filter(|_| !rises(p));
            self.posture.hold(p, w, at.as_ref(), fold, self.down, slides, self.stagger.map_or(0.0, |g| g.shock(w.tick, h)), pain.max(0.45 * self.fear), dt, &mut self.rng);
            self.flee(p, w, dt);
            for j in [3, 4] { p.muscles[j].stiff = V3::ONE; }
            // In a flinch both sides of every joint pull, which is what makes it so abrupt.
            for j in (0..5).chain(13..JOINTS) { p.muscles[j].stiff *= 1.0 + 2.2 * tense[j]; }
        }
        if self.heed.map_or(false, |t| w.tick >= t) {
            self.heed = None;
            self.look = Some((V3::ZERO, w.tick + (self.rng.range(1.2, 2.4) / h) as u64));
        }
        self.choose(p, w);
        let busy = p.shooter.as_ref().map_or([false; 2], |s| s.busy());
        for i in 0..2 { if !busy[i] { self.reach(i, p, w, awake, &tense, dt); } }
        if p.shooter.is_none() { self.head(p, w, awake, dt); }
    }

    /// Each breath lifts the shoulders and opens the chest, more so in someone who has to fight for it.
    fn breathe(&self, p: &mut Person) {
        p.harm.fright = self.fear;
        if p.shooter.is_some() { return; }
        let k = (p.harm.fill / 0.5).clamp(-0.6, 2.4) * (0.6 + 0.8 * p.harm.effort + 0.6 * p.harm.pain) * PI / 180.0;
        for (j, x) in [(0, 0.7), (1, -1.8), (2, -2.2), (3, 2.2), (5, 5.5), (9, 5.5)] { p.muscles[j].bias.x = x * k; }
    }

    /// Wounds take effect on behaviour in three waves: the spinal reflex, the hand, the eyes.
    fn notice(&mut self, p: &Person, w: &World) {
        let h = w.rates.h;
        let after = |s: f64| w.tick + (s / h) as u64;
        while self.wounds < p.harm.record.len() {
            let x = p.harm.record[self.wounds].1.clone();
            let mine = |s: &Spot| s.wound == self.wounds;
            // A wound without a hole of its own came from the segment next to it, through both.
            let (at, n) = p.harm.spots.iter().find(|s| mine(s)).map_or((V3::ZERO, V3::Z), |s| (s.at, s.n));
            let whole = x.entry == 0.0 && x.exit == 0.0;
            let reach = (0..p.harm.spots.len()).filter(|&k| mine(&p.harm.spots[k])).filter_map(|k| self.nearer_hand(p, w, k).map(|h| (h.1, h.0, k))).min_by(|a, b| a.0.total_cmp(&b.0));
            self.wounds += 1;
            // A hit a finger's width away is another hit.
            self.rng = Rng::new(self.rng.next() ^ at.x.to_bits().rotate_left(17) ^ at.y.to_bits().rotate_left(31) ^ at.z.to_bits());
            let place = Place::new(p, x.segment, at, n, x.bones.iter().any(|b| b.broken));
            let far = if place.on_leg() || place.part == Part::Hip { 0.025 } else { 0.0 };
            let hurt = (0.45 + 0.7 * x.pain).min(1.0);
            let from = after(self.rng.range(0.040, 0.070) + far);
            self.jolts.push(Jolt { from, size: hurt * self.rng.range(0.8, 1.2), hold: self.rng.range(0.09, 0.17), fade: self.rng.range(0.16, 0.32), bend: burst(&place, &mut self.rng) });
            self.fear = (self.fear + 0.5 + 0.3 * x.pain).min(1.0);
            // A wound says where it came from.
            let b = p.seg[x.segment];
            let from = flat(w.kin[b as usize].q * n).normalize_or_zero();
            self.threat = Some(w.origin(b) + from * 4.0);
            let wall = if place.on_arm() && place.part != Part::Shoulder || self.rng.f() > 0.85 { None } else { behind(w, w.origin(p.seg[PELVIS]), -from) };
            let g = Stagger::new(&place, -from, rot_y(yaw_of(w.kin[p.seg[PELVIS] as usize].q)) * V3::X, hurt, wall, w.tick, h, &mut self.rng);
            self.leans = wall.is_some();
            self.stagger = Some(g);
            self.decide = Some(g.until());
            // One more wound brings the end nearer.
            let next = Giving::new(&place, whole, self.bold, w.tick, h, &mut self.rng);
            self.giving = match (self.giving, next) {
                (Some(a), Some(b)) => Some(Giving { from: a.from.min(b.from).min(w.tick + (a.from.saturating_sub(w.tick)) / 2), over: a.over.min(b.over), left: [a.left[0].min(b.left[0]), a.left[1].min(b.left[1])] }),
                (a, b) => a.or(b),
            };
            if place.on_arm() {
                let i = place.limb();
                let long = if place.deep { self.rng.range(8.0, 60.0) } else if self.rng.f() < 0.55 { self.rng.range(1.2, 6.0) } else { self.rng.range(0.2, 0.9) };
                self.arm[i].numb = self.arm[i].numb.max(after(long));
            }
            // The other wounds of a volley change nothing until the hands are free again.
            // Through the hand and into the shoulder, it is the shoulder that is held.
            let worse = if place.part == Part::Hand { 0.5 } else { 1.0 } * x.pain;
            if self.sore.map_or(false, |s| s.1 > worse) { continue; }
            self.sore = Some((place, worse));
            (self.fold, self.low) = nurse(&place, &mut self.rng);
            self.other = self.second(&place);
            if let Some((_, i, k)) = reach {
                if matches!(self.arm[i].task, Task::Free | Task::Hang | Task::Cover | Task::Ward | Task::Guard(_)) {
                    self.arm[i].task = Task::Guard(k);
                    // The hand is there before they know why. Some take it for a blow, and theirs comes only when they look.
                    let late = place.on_arm() && self.rng.f() < 0.3;
                    self.arm[i].wakes = after(self.rng.range(0.09, 0.17));
                    self.arm[i].from = after(if late { self.rng.range(0.8, 1.8) } else { self.rng.range(0.22, 0.46) });
                    let then = if whole { Task::Hang } else { self.other_for(k) };
                    let b = &mut self.arm[1 - i];
                    if b.task == Task::Free { (b.task, b.from) = (then, after(self.rng.range(0.38, 0.95))); }
                }
            } else if self.other != Task::Hang { for a in &mut self.arm { if a.task == Task::Free { (a.task, a.from) = (Task::Lean, after(self.rng.range(0.35, 0.8))); } } }
            if !whole || reach.is_some() {
                let hand = self.arm.iter().find(|a| matches!(a.task, Task::Guard(_))).map(|a| a.from);
                self.heed = Some(if place.on_arm() { hand.unwrap_or(after(1.0)).saturating_sub((0.25 / h) as u64) } else { w.tick });
                self.look = None;
            }
        }
    }

    /// What the hand does that is not the one to press.
    fn second(&mut self, at: &Place) -> Task {
        let r = self.rng.f();
        let of = |join: f64, lean: f64| if r < join { Task::Join(0) } else if r < join + lean { Task::Lean } else { Task::Hang };
        match at.part {
            Part::Belly if at.front > 0.0 => of(0.7, 0.2),
            Part::Belly => of(0.0, 0.4),
            Part::Chest if at.front > 0.0 => of(0.4, 0.15),
            Part::Chest => of(0.0, 0.35),
            Part::Hip => of(0.3, 0.4),
            Part::Thigh => of(0.5, 0.35),
            Part::Shin | Part::Foot => of(0.3, 0.6),
            Part::Neck | Part::Head => of(0.6, 0.0),
            // Half of them carry the arm. The other half let it hang.
            Part::Shoulder => if r < 0.5 { Task::Tuck } else { Task::Hang },
            Part::Arm | Part::Hand => Task::Tuck,
        }
    }

    fn other_for(&self, o: usize) -> Task { if let Task::Join(_) = self.other { Task::Join(o) } else { self.other } }

    /// A shot that is not one's own makes anyone start, less so the tenth time.
    fn listen(&mut self, p: &Person, w: &World) {
        let own = p.shooter.as_ref().and_then(|s| s.gun).map(|g| w.origin(w.guns[g].body));
        let head = w.origin(p.seg[HEAD]);
        for b in &w.bangs {
            if b.tick <= self.heard || own.map_or(false, |g| (g - b.at).length() < 0.6) { continue; }
            let away = (b.at - head).length();
            let late = away / SOUND;
            if (w.tick - b.tick) as f64 * w.rates.h < late { continue; }
            self.heard = b.tick;
            let loud = (1.3 - 0.06 * away).clamp(0.3, 1.2) * (1.0 - 0.8 * self.used);
            self.used += 0.4 * (1.0 - self.used);
            let from = |s: f64| b.tick + ((late + s) / w.rates.h) as u64;
            self.bang = (from(0.035), loud.min(1.0));
            let start = from(self.rng.range(0.055, 0.085));
            let bend = startle(&mut self.rng);
            // Whoever was struck by it bends for that and hardly for the noise.
            let hit = p.harm.record.last().map_or(false, |r| (r.0 as f64 - b.tick as f64).abs() * w.rates.h < 0.15);
            self.jolts.push(Jolt { from: start, size: loud * self.rng.range(0.7, 1.1) * if hit { 0.3 } else { 1.0 }, hold: self.rng.range(0.06, 0.12), fade: self.rng.range(0.14, 0.28), bend });
            // Nobody takes two frights the same way.
            self.rng = Rng::new(self.rng.next() ^ b.at.x.to_bits().rotate_left(23) ^ b.at.z.to_bits().rotate_left(41) ^ b.tick);
            self.threat = Some(b.at);
            self.fear = (self.fear + if hit { 0.45 } else { 0.6 } * loud).min(1.0);
            // Nobody unhurt straightens up again after the start: they stay low, and think next.
            if self.decide.is_none() { self.decide = Some(from(if self.sore.is_some() { self.rng.range(0.30, 0.75) } else { self.rng.range(0.14, 0.22) })); }
            if self.look.is_none() { self.look = Some((b.at, from(self.rng.range(1.5, 3.0)))); }
        }
    }

    /// A gun that points this way holds the eyes. With nothing to fear they go to other people, or wander.
    fn watch(&mut self, p: &Person, w: &World, dt: f64) {
        let after = |s: f64| w.tick + (s / w.rates.h) as u64;
        if let Some(g) = self.aimed {
            self.covered = (self.covered + dt).min(1.5);
            if self.covered > 0.45 {
                self.threat = Some(g);
                self.fear = self.fear.max(((self.covered - 0.45) * 0.6).min(0.33));
                if self.sore.is_none() && self.look.map_or(true, |l| l.0 != V3::ZERO) { self.look = Some((g, after(1.2))); }
            }
        } else { self.covered = (self.covered - 0.7 * dt).max(0.0); }
        if w.tick < self.glance { return; }
        self.glance = after(self.rng.range(2.5, 8.0));
        // The hurt look from the danger to the wound and back, and between whiles at nothing. Lying down it is an effort.
        if let (Some(t), true) = (self.threat, self.sore.is_some() || self.fear > 0.3) {
            let lies = self.down && self.posture.rests().is_none();
            self.glance = after(self.rng.range(0.8, 2.6) * if lies { 2.5 } else { 1.0 });
            if self.look.is_none() && p.harm.awake > 0.5 {
                let r = self.rng.f();
                if r < 0.45 { self.look = Some((t, after(self.rng.range(0.6, if self.sore.is_some() { 1.3 } else { 2.4 })))); }
                else if r < 0.75 && self.sore.is_some() { self.look = Some((V3::ZERO, after(self.rng.range(0.6, 1.8)))); }
            }
            return;
        }
        if self.look.is_some() || self.fear > 0.15 || self.down { return; }
        let k = &w.kin[p.seg[CHEST] as usize];
        let head = w.origin(p.seg[HEAD]);
        let ahead = k.q * V3::Z;
        let face = self.others.iter().map(|o| o.head).filter(|&f| flat(f - head).normalize_or_zero().dot(ahead) > 0.1).min_by(|a, b| (*a - head).length().total_cmp(&(*b - head).length()));
        let at = match face {
            Some(f) if self.rng.f() < 0.55 => f,
            _ => { let a = yaw_of(k.q) + self.rng.range(-0.9, 0.9); head + v3(sin(a), self.rng.range(-0.35, 0.05), cos(a)) * 3.0 }
        };
        self.look = Some((at, after(self.rng.range(0.9, 3.5))));
    }

    /// What the inner ear and the skin say about falling, a tenth of a second late.
    fn balance_organs(&mut self, p: &Person, w: &World) {
        let k = &w.kin[p.seg[CHEST] as usize];
        self.felt.push((k.q * V3::Y, k.v, astray(p, w)));
        while self.felt.len() > FEEL { self.felt.remove(0); }
        let (up, v, lean) = self.felt[0];
        self.lean = lean;
        if lean.length() > 0.02 { self.unsteady = w.tick; }
        let high = w.origin(p.seg[CHEST]).y - p.balance.floor;
        let seat = w.origin(p.seg[PELVIS]).y - p.balance.floor;
        self.down = high < 0.27 * p.def.height || seat < 0.11 * p.def.height;
        // Tilt counts for more the faster it goes further.
        let tilt = (1.0 - up.y).max(0.0);
        let sure = ((-v.y - 0.45) / 0.8).clamp(0.0, 1.0) * ((tilt - 0.03) / 0.12).clamp(0.0, 1.0);
        // Staggering with the weight a long way outside the feet, the hands do not wait for the drop.
        let far = ((lean.length() - 0.55) / 0.35).clamp(0.0, 1.0) * ((tilt - 0.05) / 0.08).clamp(0.0, 1.0);
        let sure = sure.max(far);
        self.falling = if self.down && v.length() < 0.5 { 0.0 } else { (self.falling * 0.93).max(sure) };
    }

    /// Which hand gets to a sore spot, if one does, and how hard that is.
    fn nearer_hand(&self, p: &Person, w: &World, k: usize) -> Option<(usize, f64)> {
        let o = &p.harm.spots[k];
        let b = p.seg[o.seg];
        let at = w.origin(b) + w.kin[b as usize].q * o.at;
        let grip = p.harm.grip(w.tick, w.rates.h);
        let cost = |i: usize| {
            let own = [6..=9, 10..=13][i].contains(&o.seg);
            let shoulder = w.origin(p.seg[[7, 11][i]]);
            let m = &p.muscles;
            let able = grip[i].min((m[[6, 10][i]].cap_pos.x + m[[7, 11][i]].cap_pos.x) * 0.5);
            // A hand cannot get at what lies right under its own shoulder, and one at the back it can hardly find.
            let far = (at - shoulder).length();
            let to = w.kin[p.seg[CHEST] as usize].q.conjugate() * (at - shoulder);
            let behind = to.z.min(0.0);
            // Nobody reaches between the shoulder blades.
            let back = (w.kin[b as usize].q * o.n).dot(w.kin[p.seg[CHEST] as usize].q * V3::Z) < -0.3 && (matches!(o.seg, 1..=3) && to.y > -0.30 || matches!(o.seg, 6 | 7 | 10 | 11));
            // What faces the ribs or the back is out of the palm's way.
            let turned = 0.35 * (0.5 - (w.kin[b as usize].q * o.n).dot(w.kin[p.seg[CHEST] as usize].q * V3::Z)).max(0.0);
            if own || back || able < 0.25 { f64::INFINITY } else { turned + far + 3.0 * (0.30 - far).max(0.0) - 1.5 * behind + 0.5 * (1.0 - able) }
        };
        let (l, r) = (cost(0), cost(1));
        if l.min(r).is_infinite() { None } else { Some(((r < l) as usize, l.min(r))) }
    }

    /// How near the end of standing is, from 0 two and a half seconds before it to 1.
    fn failing(&self, w: &World) -> f64 { self.giving.map_or(0.0, |g| (1.0 - (g.from as f64 - w.tick as f64) * w.rates.h / 2.5).clamp(0.0, 1.0)) }

    /// Run, hide, or make oneself small.
    fn flee(&mut self, p: &mut Person, w: &World, dt: f64) {
        let at = p.com(w).0;
        let sore = self.sore.map_or(0.0, |_| p.harm.pain);
        p.stand = self.giving.map_or([1.0; 2], |g| self.posture.legs(g.now(w.tick, w.rates.h)));
        self.sunk = if sore > 0.0 && !self.down && w.origin(p.seg[PELVIS]).y - p.balance.floor < 0.55 * p.leg { self.sunk + dt } else { 0.0 };
        if self.sunk > 0.3 && self.giving.map_or(true, |g| w.tick < g.from) { self.giving = Some(Giving { from: w.tick, over: 0.7, left: self.giving.map_or([0.35; 2], |g| g.left) }); }
        if sore > 0.0 && self.down && self.giving.is_none() { self.giving = Some(Giving { from: w.tick, over: 0.8, left: [0.25; 2] }); }
        if sore > 0.15 && !self.down { self.knees(p, w, sore, dt); }
        p.cmd.thrown = self.stagger.is_some();
        if let Some(g) = &mut self.stagger {
            let load = [16, 20].map(|s| p.load[s] + p.load[s + 1]);
            let k = g.legs(load, w.tick, w.rates.h);
            // Once it is off the floor there is nothing for it to give under.
            let k: [f64; 2] = std::array::from_fn(|i| 1.0 + (k[i] - 1.0) * (load[i] / 0.12).min(1.0));
            let g = *g;
            // A straight knee holds without strength. It gives because what bends it still pulls.
            for i in 0..2 { p.stand[i] = p.stand[i].min(k[i]); p.muscles[[14, 18][i]].jolt.x += 0.6 * (1.0 - k[i]); }
            if let Some((v, turn)) = g.feet(w.tick, w.rates.h, dt).filter(|_| !self.down) {
                p.cmd.vel = [v.x, v.z];
                p.cmd.heading += turn;
                return;
            }
            if g.over(w.tick) || self.down {
                self.stagger = None;
                if self.leans && !self.down { self.mood = Mood::Wall; self.decide = None; self.mark = (at, w.tick); }
                else { p.cmd.vel = [0.0; 2]; p.cmd.anchor = [at.x, at.z]; }
            }
        }
        if self.giving.map_or(false, |g| w.tick >= g.from) {
            if self.mood != Mood::Wall { self.mood = Mood::Hide; }
            self.decide = None;
            // Whoever went down of their own accord may get up again once it has been quiet.
            if self.sore.is_none() && self.fear < 0.15 { self.giving = None; }
            p.cmd.vel = p.cmd.vel.map(|v| v * exp(-dt / 0.25));
            if p.cmd.vel[0].hypot(p.cmd.vel[1]) < 0.1 && p.cmd.vel != [0.0; 2] { p.cmd.vel = [0.0; 2]; p.cmd.anchor = [at.x, at.z]; }
            p.cmd.crouch = (p.cmd.crouch + 0.8 * dt).min(1.0);
            return;
        }
        // The knees go soft before they give.
        let pang = p.mien.pang(w.tick, w.rates.h);
        let low = if self.sore.is_some() { 0.35 * self.low + 0.10 * self.failing(w) + 0.12 * pang } else { 0.0 };
        let legs = [13, 14, 17, 18].iter().map(|&j| p.muscles[j].cap_neg.x.min(p.muscles[j].cap_pos.x)).fold(1.0, f64::min) * p.vigor.min(1.0);
        if self.decide.map_or(false, |t| w.tick >= t) {
            self.decide = None;
            let threat = self.threat.unwrap_or(at + w.kin[p.seg[CHEST] as usize].q * V3::Z * 3.0);
            let open = seen(w, v3(threat.x, p.balance.floor + 1.5, threat.z), at);
            // Doubled up over a wound in the trunk or a leg few get far: they back off a step and turn it away.
            if let Some((place, _)) = self.sore.filter(|s| !s.0.on_arm() && self.rng.f() > 0.55 * self.bold) {
                let off = flat(at - threat).normalize_or_zero() * self.rng.range(0.15, 0.6);
                p.cmd.anchor = [at.x + off.x, at.z + off.z];
                p.cmd.heading += self.rng.range(0.1, 0.8) * if place.side.abs() < 0.2 { if self.rng.f() < 0.5 { 1.0 } else { -1.0 } } else { place.side.signum() };
                self.mood = Mood::Hide;
            } else if self.fear > 0.35 && (self.mood != Mood::Hide || open) && !(self.mood == Mood::Run && !self.down) {
                let able = !self.down && legs > 0.5 && p.harm.awake > 0.7;
                let after = |s: f64| w.tick + (s / w.rates.h) as u64;
                let timid = 1.0 - self.bold;
                // Some are rooted to the spot at first, some for good.
                let (freeze, stay) = (if self.sore.is_some() { 0.04 + 0.20 * timid } else { 0.0 }, 0.08 + 0.16 * timid);
                let r = self.rng.f();
                self.mark = (at, w.tick);
                p.cmd.anchor = [at.x, at.z];
                if able && self.sore.is_none() && self.mood == Mood::Calm {
                    self.mood = Mood::Hide;
                    self.decide = Some(after(self.rng.range(0.1, 0.45)));
                } else if able && r < freeze {
                    self.mood = Mood::Hide;
                    self.decide = Some(after(self.rng.range(0.5, 2.0)));
                } else if able && r < freeze + stay {
                    // Right there. Nobody unhurt lets the knees go for it: that looks like being hit.
                    self.mood = Mood::Hide;
                } else {
                    let way = if able { escape(w, at, threat, p.balance.floor, self.bold, &self.others, &mut self.rng) } else { None };
                    self.mood = if way.as_ref().map_or(false, |x| !x.turns.is_empty()) { Mood::Run } else { Mood::Hide };
                    self.way = way.unwrap_or_default();
                    self.pace = self.rng.range(1.8, 3.0);
                }
            }
        }
        let ease = |x: f64, to: f64, r: f64| x + (to - x).clamp(-r * dt, r * dt);
        match self.mood {
            Mood::Calm => if self.sore.is_some() || p.cmd.crouch > 0.0 { p.cmd.crouch = ease(p.cmd.crouch, low, 0.8); }
            Mood::Run => {
                let mut stop = self.down || legs < 0.35;
                if let Some((d, left)) = self.way.next(at) {
                    let d = self.round(at, d, left);
                    let v = self.pace * (0.6 + 0.4 * self.fear) * legs * (1.0 - 0.5 * sore);
                    // Slow enough to stop where it ends and to get round the next corner.
                    let v = v.min(0.3 + (3.2 * left).sqrt()).min(self.way.corner(at));
                    let turn = yaw_near(atan2(d.x, d.z), p.cmd.heading);
                    p.cmd.heading = ease(p.cmd.heading, turn, 4.0);
                    // Nobody gets up speed before facing about.
                    let facing = yaw_of(w.kin[p.seg[PELVIS] as usize].q);
                    let v = v * (0.25 + 0.75 * (0.5 + 0.5 * cos(turn - facing)));
                    p.cmd.vel = [ease(p.cmd.vel[0], d.x * v, 3.0), ease(p.cmd.vel[1], d.z * v, 3.0)];
                    p.cmd.crouch = ease(p.cmd.crouch, if sore > 0.0 { low } else { 0.04 + 0.20 * (1.0 - self.bold) }, 1.5);
                } else { stop = true; }
                if (at - self.mark.0).length() > 0.25 { self.mark = (at, w.tick); }
                if (w.tick - self.mark.1) as f64 * w.rates.h > 1.6 { stop = true; }
                if stop { self.mood = Mood::Hide; p.cmd.vel = [0.0; 2]; p.cmd.anchor = [at.x, at.z]; }
            }
            Mood::Wall => {
                let [x, z, gap] = p.drives.wall;
                let turn = yaw_near(atan2(-x, -z), p.cmd.heading);
                p.cmd.heading = ease(p.cmd.heading, turn, 2.5);
                p.cmd.crouch = ease(p.cmd.crouch, if sore > 0.0 { low } else { 0.2 + 0.3 * self.fear }, 0.8);
                let back = -(w.kin[p.seg[PELVIS] as usize].q * V3::Z);
                let turned = back.x * x + back.z * z;
                let late = (w.tick - self.mark.1) as f64 * w.rates.h;
                // The legs hold just long enough to get there, and then for a while.
                if let Some(g) = &mut self.giving {
                    let soon = |s: f64| w.tick + (s / w.rates.h) as u64;
                    if gap > 0.28 && late < if sore > 0.0 { 2.5 } else { 1.3 } { g.from = g.from.max(soon(0.2)); } else if !self.there { self.there = true; g.from = g.from.min(soon(self.rng.range(0.4, 2.8))); }
                }
                if gap < 0.19 || late > 3.5 || turned < 0.5 {
                    p.cmd.vel = p.cmd.vel.map(|v| ease(v, 0.0, 2.0));
                    // Against the wall the weight goes from one leg to the other, and the knees sag and are pushed straight again.
                    self.reel.0 -= dt;
                    if self.reel.0 < 0.0 { self.reel = (self.rng.range(0.8, 2.8), self.rng.range(0.0, 0.32) * sore, [self.rng.range(-0.09, 0.09), 0.0]); }
                    p.cmd.crouch = ease(p.cmd.crouch, low + self.reel.1, 0.6);
                    let s = self.reel.2[0] * sore.min(0.7) / 0.7;
                    if gap < 0.35 { p.cmd.anchor = [at.x + 0.3 * x - s * z, at.z + 0.3 * z + s * x]; }
                } else {
                    // To where there is room to sit down.
                    let along = v3(-z, 0.0, x);
                    let room = |s: f64| w.cast(at - v3(0.0, 0.35, 0.0), along * s, 0.75, |c, _| w.colliders[c as usize].body == 0).map_or(0.75, |h| h.t);
                    let off = along * (room(1.0) - room(-1.0)).clamp(-0.5, 0.5) * 1.3;
                    p.cmd.vel = [ease(p.cmd.vel[0], 0.95 * x + off.x, 3.0), ease(p.cmd.vel[1], 0.95 * z + off.z, 3.0)];
                }
            }
            Mood::Hide => {
                // Pain does not let anyone stand still: every so often a foot is moved.
                if sore > 0.15 && !self.down {
                    self.reel.0 -= dt;
                    if self.reel.0 < 0.0 {
                        let (a, v) = (self.rng.range(-PI, PI), self.rng.range(0.22, 0.42));
                        self.reel = (self.rng.range(0.9, 2.6), self.rng.range(0.35, 0.7), [v * sin(a), v * cos(a)]);
                        p.cmd.heading += self.rng.range(-0.28, 0.28);
                    }
                    self.reel.1 -= dt;
                }
                // Nor does fear: one sinks a little, comes up to see, turns a shoulder.
                let stirs = sore == 0.0 && self.fear > 0.2;
                if stirs {
                    self.reel.0 -= dt;
                    if self.reel.0 < 0.0 { self.reel = (self.rng.range(0.5, 2.2), self.rng.range(-0.14, 0.12), [self.rng.range(-0.35, 0.35), 0.0]); }
                }
                let (deeper, aside) = if stirs { (self.reel.1, self.reel.2[0]) } else { (0.0, 0.0) };
                let goes = if sore > 0.15 && !self.down && self.reel.1 > 0.0 { self.reel.2 } else { [0.0; 2] };
                if goes == [0.0; 2] && p.cmd.vel != goes { p.cmd.anchor = [at.x, at.z]; }
                p.cmd.vel = goes;
                p.cmd.crouch = ease(p.cmd.crouch, if sore > 0.0 { low } else if self.fear > 0.2 { 0.25 + 0.3 * self.fear + deeper } else { 0.0 }, if deeper == 0.0 { 1.5 } else { 0.9 });
                // The bold keep an eye on the danger, the others turn from it.
                if let Some(t) = self.threat.filter(|_| sore == 0.0) {
                    let d = t - at;
                    let turn = yaw_near(atan2(d.x, d.z), p.cmd.heading);
                    // A shoulder towards it is enough: whoever turns about in a crouch does not see what lies behind.
                    let turn = if self.bold > 0.45 { turn } else { turn + if p.cmd.heading < turn { -1.7 } else { 1.7 } };
                    p.cmd.heading = ease(p.cmd.heading, turn + aside, 2.5);
                }
                if self.fear < 0.12 && p.cmd.crouch < 0.02 + low { self.mood = Mood::Calm; }
            }
        }
        if self.mood != Mood::Wall { self.there = false; }
    }

    /// The way `d` bent aside for whoever is in it, on the side they leave free.
    fn round(&self, at: V3, d: V3, left: f64) -> V3 {
        let mut o = d;
        for q in &self.others {
            let to = flat(q.at + q.v * 0.25 - at);
            let (ahead, l) = (to.dot(d), to.length());
            if ahead < 0.05 || l > 1.3 || ahead > left + 0.4 { continue; }
            let aside = d.cross(V3::Y);
            let k = to.dot(aside);
            o -= aside * if k < 0.0 { -1.0 } else { 1.0 } * (1.0 - k.abs() / 0.7).max(0.0) * ((1.3 - l) / 0.6).min(1.0) * 1.1;
        }
        o.normalize_or_zero()
    }

    fn choose(&mut self, p: &Person, w: &World) {
        let soon = w.tick + (0.02 / w.rates.h) as u64;
        let since = (w.tick - self.unsteady) as f64 * w.rates.h;
        // Someone hurt, or startled on the spot, lets the arms hang; walking, they swing as the learned body has them.
        let still = p.cmd.vel == [0.0; 2] || self.giving.map_or(false, |g| w.tick >= g.from);
        let rest = if self.sore.is_some() && still || self.fear > 0.05 && still && !self.down { Task::Hang } else { Task::Free };
        for a in &mut self.arm { a.rest = rest; }
        // A blow that left no hole is rubbed for a while and then let be.
        if self.sore.is_some() && p.harm.pain < 0.2 {
            self.sore = None;
            for a in &mut self.arm { if matches!(a.task, Task::Guard(_) | Task::Join(_) | Task::Lean | Task::Tuck) { a.task = Task::Free; } }
        }
        if p.harm.awake * p.tone < 0.4 || self.posture.limp() > 0.5 { for a in &mut self.arm { a.task = Task::Free; } return; }
        // The wall behind holds up whoever leans on it. That needs no hand, and there is a wound to hold.
        let backed = p.drives.wall[2] < if self.mood == Mood::Wall { 0.45 } else { 0.24 } && self.falling < 0.3 && self.sore.is_some();
        // Looking for a hold takes turns, or it would cost as much as all the rest.
        let looks = (w.tick as f64 * w.rates.h * RATE) as u64 % 3;
        for i in 0..2 {
            // An arm that has lost its strength lets go of whatever it was on.
            if w.tick < self.arm[i].numb && matches!(self.arm[i].task, Task::Brace | Task::Land | Task::Ward | Task::Cover) { self.arm[i].task = Task::Free; self.arm[i].from = soon; }
            // A hand on something solid is worth more than one held out, for as long as it reaches.
            if self.arm[i].task == Task::Brace {
                let x = self.arm[i].prop.unwrap();
                let k = &w.kin[x.body as usize];
                let gone = (k.x + k.q * x.at - w.origin(p.seg[[7, 11][i]])).length() > 0.42 * p.def.height;
                let held = w.tick.saturating_sub(self.arm[i].from) as f64 * w.rates.h;
                if gone || x.short > 0.2 || x.over() || backed && held > 0.5 || since > 0.7 + 0.5 * i as f64 || self.down || self.posture.lowers() == Some(i) {
                    self.arm[i].task = Task::Free;
                    self.arm[i].from = soon;
                    // After one try it is a while before the next.
                    self.balk = w.tick + (0.7 / w.rates.h) as u64;
                }
                continue;
            }
            // Sitting, one arm holds up what sinks to its side, until it slips.
            // Lying, a sound one lifts the chest off the floor for a while.
            let sound = self.sore.map_or(true, |s| !(s.0.on_arm() && s.0.limb() == i));
            let heaves = self.down && sound && self.posture.heaves() > 0.0;
            let post = self.posture.prop() == Some(i) || heaves;
            if self.arm[i].task == Task::Post {
                if !post { (self.arm[i].task, self.arm[i].from) = (Task::Free, soon); }
                continue;
            }
            if post { (self.arm[i].task, self.arm[i].from) = (Task::Post, soon); continue; }
            // A hurt arm is not held out to anything.
            if w.tick < self.arm[i].numb || self.sore.map_or(false, |s| s.0.on_arm() && s.0.limb() == i) { continue; }
            // The hand on a wound stays there unless the fall is a hard one.
            let busy = matches!(self.arm[i].task, Task::Guard(_) | Task::Tuck) && self.arm[i].from <= w.tick;
            if !(busy && self.mood == Mood::Wall) && !backed && w.tick >= self.balk && looks == i as u64 && self.lean.length() > if busy { 0.34 } else if self.arm[i].task != Task::Land { 0.05 } else { 0.10 } && !self.down && !rises(p) {
                if let Some(x) = (Reach { i, chain: &self.chain[i], shape: &self.shape[i], p }).find(self.lean, w) {
                    let a = &mut self.arm[i];
                    if a.prop.is_none() { a.task = Task::Brace; a.from = soon; a.prop = Some(x); continue; }
                }
            }
            let a = &mut self.arm[i];
            // Someone who sits down hard is still falling for as long as the trunk goes over.
            let over = !self.down || self.falling > 0.6 && w.origin(p.seg[CHEST]).y - p.balance.floor > 0.18 * p.def.height;
            if self.falling > if busy { 0.7 } else { 0.35 } && over && !rises(p) {
                if a.task != Task::Land { a.task = Task::Land; a.from = soon; }
            } else if a.task == Task::Land && (self.falling < 0.1 || rises(p)) {
                a.task = Task::Free;
                a.from = w.tick + (self.rng.range(0.25, 0.6) / w.rates.h) as u64;
            }
        }
        // Face down there is no getting at the front of oneself.
        let prone = self.down && (w.kin[p.seg[CHEST] as usize].q * V3::Z).y < -0.55;
        if prone { for a in &mut self.arm { if matches!(a.task, Task::Guard(_) | Task::Join(_) | Task::Tuck) { (a.task, a.from) = (Task::Free, soon); } } }
        // Once down, or steady again, free hands go back to what bleeds most.
        let idle = |a: &Arm| a.task == Task::Free && a.from < w.tick;
        if !prone && self.falling < 0.1 && self.sore.map_or(false, |_| p.harm.pain > 0.25) {
            let held = self.arm.iter().find_map(|a| if let Task::Guard(k) = a.task { Some(k) } else { None });
            let worst = held.or_else(|| (0..p.harm.spots.len()).filter(|&k| self.nearer_hand(p, w, k).is_some()).max_by(|&a, &b| { let bleeds = |k: usize| { let o = &p.harm.spots[k]; o.flow * (0.6 + (w.kin[p.seg[o.seg] as usize].q * o.n).dot(w.kin[p.seg[CHEST] as usize].q * V3::Z)).max(0.05) }; bleeds(a).total_cmp(&bleeds(b)) }));
            let press = if held.is_some() { None } else { worst.and_then(|k| self.nearer_hand(p, w, k)).map(|h| h.0).filter(|&i| idle(&self.arm[i])) };
            if let Some(i) = press { self.arm[i].task = Task::Guard(worst.unwrap()); self.arm[i].from = soon; }
            for i in 0..2 {
                if Some(i) == press || !idle(&self.arm[i]) || self.other == Task::Hang { continue; }
                let task = worst.map_or(self.other, |k| self.other_for(k));
                if matches!(task, Task::Join(_)) && held.is_none() && press.is_none() || task == Task::Lean && self.down { continue; }
                (self.arm[i].task, self.arm[i].from) = (task, soon);
            }
        }
        // Crouched and afraid, the timid put their arms over the head.
        let hidden = matches!(self.mood, Mood::Hide | Mood::Wall) && self.fear > 0.6 && self.bold < 0.65 && p.harm.record.is_empty() && (self.down || p.cmd.crouch > 0.3);
        for a in &mut self.arm {
            if a.task == Task::Free && hidden { a.task = Task::Cover; a.from = soon; }
            if a.task == Task::Lean && self.down { a.task = Task::Free; a.from = soon; }
            let ward = self.mood == Mood::Calm && p.harm.record.is_empty() && self.covered > if a.task == Task::Ward { 0.2 } else { 0.8 } && !self.down;
            if a.task == Task::Free && ward { a.task = Task::Ward; a.from = w.tick + (self.rng.range(0.0, 0.25) / w.rates.h) as u64; }
            if a.task == Task::Ward && !ward { a.task = Task::Free; a.from = w.tick + (self.rng.range(0.1, 0.5) / w.rates.h) as u64; }
            if a.task == Task::Cover && (self.mood != Mood::Hide || self.fear < 0.45) { a.task = Task::Free; }
        }
    }

    /// Pain and weakness on the feet: every so often a knee gives a little and is caught, more and deeper as the end comes
    /// nearer. And whoever tips over one foot with the other in the air has lost: both knees go at once.
    fn knees(&mut self, p: &mut Person, w: &World, sore: f64, dt: f64) {
        let load = [16, 20].map(|s| p.load[s] + p.load[s + 1]);
        let near = self.failing(w);
        self.sag.0 -= dt;
        self.sag.1 -= dt;
        if self.sag.0 < 0.0 && self.stagger.is_none() {
            let long = self.rng.range(0.10, 0.20);
            self.sag = (self.rng.range(0.5, 2.4) * (1.0 - 0.5 * near), long, if self.rng.f() < 0.5 { 0 } else { 1 }, (self.rng.range(0.35, 0.6) * (0.5 + 0.7 * sore) + 0.3 * near).min(0.9));
        }
        if self.sag.1 > 0.0 {
            let (i, k) = (self.sag.2, self.sag.3);
            p.stand[i] = p.stand[i].min(1.0 - k);
            p.stand[1 - i] = p.stand[1 - i].min(1.0 - 0.5 * k);
            p.muscles[[14, 18][i]].jolt.x += 0.6 * k;
            p.muscles[[13, 17][i]].jolt.x += 0.25 * k;
        }
        // Doubled over they come up slowly, against the pull of what hurts.
        let hips = w.kin[p.seg[PELVIS] as usize].q;
        let (up, turns) = (w.kin[p.seg[CHEST] as usize].q * V3::Y, w.kin[p.seg[CHEST] as usize].w);
        let (bent, rises) = (atan2(up.dot(flat(hips * V3::Z).normalize_or_zero()), up.y.max(0.05)), -turns.dot(hips * V3::X));
        if bent > 0.2 && rises > 1.0 {
            let k = (rises - 1.0) * ((bent - 0.2) / 0.3).min(1.0);
            for (j, x) in [(0, 0.12), (1, 0.12), (2, 0.12), (13, 0.30), (17, 0.30)] { p.muscles[j].jolt.x += (x * k).min(0.8); }
        }
        // The weight is going over one foot, and the other is in the air and not on its way there.
        let feet = [16, 20].map(|s| w.origin(p.seg[s]));
        let (at, v) = p.com(w);
        let free = (0..2).find(|&i| load[i] < 0.03 && load[1 - i] > 0.05);
        let to = free.map_or(V3::ZERO, |i| flat(at + v * (p.leg / 9.81).sqrt() - feet[1 - i]));
        let far = to.length();
        let astray = free.map_or(false, |i| far > 0.20 && flat(feet[i] - feet[1 - i]).dot(to / far) < 0.6 * far);
        if let Some(i) = free.filter(|_| astray) { self.throws = (i, if self.throws.0 == i { self.throws.1 } else { 0.0 } + dt / 0.10); } else { self.throws.1 -= dt / 0.08; }
        self.throws.1 = self.throws.1.clamp(0.0, 1.0);
        for i in 0..2 { self.aloft[i] = if free == Some(i) { self.aloft[i] + dt } else { 0.0 }; }
        if let Some(i) = free {
            // A step takes about a third of a second. A foot that is up for longer comes down where it is.
            let late = ((self.aloft[i] - 0.15) / 0.10).clamp(0.0, 1.0);
            let throws = if i == self.throws.0 { self.throws.1 } else { 0.0 };
            let at = if throws > 0.0 { feet[1 - i] + to * 1.05 } else { feet[i] };
            if throws.max(late) > 0.0 { self.posture.step(p, w, i, at, 0.9 * throws.max(late), dt); }
            // On a straight leg the hips are too high for the other foot to get down.
            p.muscles[[18, 14][i]].jolt.x += 0.6 * late;
            p.muscles[[17, 13][i]].jolt.x += 0.3 * late;
        }
        // No step gets under it any more: both knees go at once.
        self.lost = if astray && far > 0.45 { self.lost + dt } else { (self.lost - dt).max(0.0) };
        if self.lost > 0.10 {
            self.lost = self.lost.max(0.4);
            for i in 0..2 { p.stand[i] = p.stand[i].min(0.25); p.muscles[[14, 18][i]].jolt.x += 0.5; }
        }
    }

    /// Middle of the front of a thigh at share `t` of its length, and the way it faces.
    fn thigh(&self, i: usize, t: f64, p: &Person, w: &World) -> (V3, V3) {
        let s = [14, 18][i];
        let (o, q) = (w.origin(p.seg[s]), w.kin[p.seg[s] as usize].q);
        let along = p.def.tip(s) - p.def.joint(s);
        (o + q * (along * t + V3::Z * self.front[s]), q * V3::Z)
    }

    /// Where a hand goes for sore spot `k` and what it presses on: the hole itself, or as near as the arm gets to it down the same thigh.
    fn spot(&self, i: usize, k: usize, p: &Person, w: &World) -> (V3, V3) {
        let o = &p.harm.spots[k];
        let b = p.seg[o.seg];
        let (x, q) = (w.origin(b), w.kin[b as usize].q);
        let (at, n) = (x + q * o.at, q * o.n);
        let s = w.origin(p.seg[[7, 11][i]]);
        let long = 0.355 * p.def.height;
        if o.seg < 14 || (at - s).length() < long { return (at, n); }
        let l = (o.seg >= 18) as usize;
        [0.95, 0.8, 0.65, 0.5].into_iter().map(|t| self.thigh(l, t, p, w)).find(|g| (g.0 - s).length() < long).unwrap_or_else(|| self.thigh(l, 0.4, p, w))
    }

    /// The skin over a sore spot that a palm can lie on. Whatever faces the arm or the armpit is held from the front.
    fn cover(&self, i: usize, k: usize, p: &Person, w: &World) -> (V3, V3) {
        let (at, n) = self.spot(i, k, p, w);
        if p.harm.spots[k].seg >= 14 { return (at, n); }
        let ck = w.kin[p.seg[CHEST] as usize].q;
        // Up there it is the shoulder that is held, not the collar bone.
        let is = ck.conjugate() * (at - w.origin(p.seg[CHEST]));
        let at = if is.y > -0.08 && is.x.abs() > 0.07 { at + ck * V3::X * is.x.signum() * (0.17 - is.x.abs()).max(0.0) } else { at };
        let ahead = ck * V3::Z;
        let n = (n + ahead * (1.6 * (0.7 - n.dot(ahead))).max(0.0)).normalize();
        let mine = |b: u32| matches!(w.bodies[b as usize].tag, Tag::Segment { person, seg } if person == p.id && !([HAND_L, HAND_R].contains(&(seg as usize)) || [6..=9, 10..=13][i].contains(&(seg as usize)) || [8, 12].contains(&(seg as usize))));
        w.cast(at + n * 0.22, -n, 0.30, |c, _| mine(w.colliders[c as usize].body)).filter(|h| h.normal != V3::ZERO).map_or((at, n), |h| (at + n * (0.22 - h.t), (h.normal + n).normalize()))
    }

    fn reach(&mut self, i: usize, p: &mut Person, w: &mut World, awake: f64, tense: &[f64; JOINTS], dt: f64) {
        let left = i == 0;
        let s = if left { 1.0 } else { -1.0 };
        let ck = w.kin[p.seg[CHEST] as usize];
        let chest = Pose::from_parts(w.origin(p.seg[CHEST]), ck.q);
        let hand = p.seg[[HAND_L, HAND_R][i]];
        let (hq, ho) = (w.kin[hand as usize].q, w.origin(hand));
        let shape = &self.shape[i];
        // Middle of the palm's skin.
        let palm = shape.grip - shape.palm * 0.016;
        let a = &mut self.arm[i];
        if let Some(x) = &mut a.prop { if !x.grip(&Reach { i, chain: &self.chain[i], shape, p }, w, &a.bend, a.task == Task::Brace, dt) { x.drop(w); a.prop = None; } }
        let task = if w.tick >= self.arm[i].from { self.arm[i].task } else if matches!(self.arm[i].task, Task::Guard(_)) { if w.tick >= self.arm[i].wakes || self.arm[i].doing != Task::Ward { Task::Ready } else { Task::Ward } } else { Task::Free };
        let numb = w.tick < self.arm[i].numb;
        let shot = self.sore.map_or(false, |s| s.0.on_arm() && s.0.limb() == i);
        let task = if numb || shot && self.down { Task::Hang } else if task == Task::Free { self.arm[i].rest } else { task };
        let sh = w.origin(p.seg[[7, 11][i]]);
        // Where the arm comes from when it hangs bent at the side: fingers point on from there, and the elbow stays down.
        let elbow = sh + ck.q * v3(0.09 * s, -0.27, 0.02);
        let press = 0.4 + 0.6 * p.harm.pain;
        let palm_at = ho + hq * palm;
        if task != Task::Post { self.arm[i].plant = None; }
        // Where the palm goes, what it faces, how stiff the arm is, which way the fingers point if it matters, how much the elbow hangs, and with how many newtons the hand presses.
        let (goal, face, firm, along, drop, force) = match task {
            Task::Free | Task::Hang | Task::Ready => (V3::ZERO, V3::ZERO, 0.0, V3::ZERO, 0.6, 0.0),
            Task::Guard(o) => {
                let (at, n) = self.cover(i, o, p, w);
                (at - n * 0.008, -n, 1.35, at - elbow, 2.0, 45.0 * press)
            }
            Task::Join(o) => {
                let (at, n) = self.cover(i, o, p, w);
                // Beside the other hand and half over its fingers.
                let mine = (elbow - at).normalize_or_zero();
                (at + n * 0.026 + (mine - n * mine.dot(n)) * 0.045, -n, 1.2, at - elbow, 2.0, 25.0 * press)
            }
            Task::Tuck => {
                let k = &w.kin[p.seg[1] as usize];
                let n = k.q * V3::Z;
                (w.origin(p.seg[1]) + k.q * v3(0.03 * s, 0.03, self.front[1] + 0.02), -n, 0.8, k.q * v3(-s, 0.05, 0.0), 2.0, 8.0)
            }
            Task::Lean => {
                let (at, n) = self.thigh(i, 0.72, p, w);
                (at, -n, 1.4, at - elbow, 1.0, 60.0 * press)
            }
            Task::Land => {
                let v = v3(ck.v.x, 0.0, ck.v.z);
                let lean = ck.q * V3::Y;
                let d = (v * 0.5 + v3(lean.x, 0.0, lean.z)).normalize_or_zero();
                let across = ck.q * V3::X * s;
                let to = sh + v * 0.12 + d * 0.32 + v3(across.x, 0.0, across.z) * 0.10;
                (v3(to.x, p.balance.floor + 0.02, to.z), -V3::Y, 1.6, V3::ZERO, 0.3, 0.0)
            }
            Task::Post => {
                let heave = self.posture.heaves();
                let across = ck.q * V3::X * s;
                let slip = self.posture.slipped();
                let out = v3(across.x, 0.0, across.z).normalize_or_zero();
                if heave > 0.0 {
                    let to = sh + flat(ck.q * V3::Z).clamp_length_max(0.8) * 0.28 + v3(across.x, 0.0, across.z) * 0.10;
                    (v3(to.x, p.balance.floor + 0.01, to.z), -V3::Y, 1.6, V3::ZERO, 0.6, 260.0 * heave)
                } else {
                    // It goes down where the trunk is headed and stays there while that comes over it.
                    let plant = &mut self.arm[i].plant;
                    if plant.map_or(false, |x| flat(x - sh).length() > 0.62) { *plant = None; }
                    if palm_at.y - p.balance.floor < 0.05 { plant.get_or_insert(palm_at); }
                    let to = plant.map_or_else(|| sh + out * 0.26 - flat(ck.q * V3::Z) * 0.08 + flat(ck.v) * 0.12, |x| x) + out * slip;
                    (v3(to.x, p.balance.floor + 0.015, to.z), -V3::Y, 1.3, V3::ZERO, 0.2, if slip > 0.0 { 0.0 } else { (80.0 + 240.0 * self.posture.carries() + 260.0 * (-ck.v.y).max(0.0)).min(420.0) })
                }
            }
            Task::Brace => {
                let a = &mut self.arm[i];
                let l = self.chain[i].lay(&chest, &a.was.c);
                let way = a.prop.as_mut().unwrap().way(&Reach { i, chain: &self.chain[i], shape, p }, w, chest.transform_point(a.at), l.o[3] + l.q[3] * palm, self.lean.length(), dt);
                (way.at, -way.n, 1.8, way.along, 0.9, way.push)
            }
            Task::Ward => {
                let d = flat(self.threat.unwrap_or(sh + ck.q * V3::Z) - sh).normalize_or_zero();
                let out = d.cross(V3::Y) * -s;
                (sh + d * 0.36 + out * 0.07 + v3(0.0, -0.02, 0.0), (d - v3(0.0, 0.2, 0.0)).normalize(), 1.0, V3::Y + d * 0.25 + out * 0.2, 2.5, 0.0)
            }
            Task::Cover => {
                let (o, q) = (w.origin(p.seg[HEAD]), w.kin[p.seg[HEAD] as usize].q);
                (o + q * side(v3(0.10, 0.16, -0.02), left), q * side(v3(-0.8, -0.6, 0.0), left), 1.2, q * side(v3(-0.4, 0.6, -0.7), left), 0.3, 0.0)
            }
        };
        let a = &mut self.arm[i];
        let want = (task != Task::Free) as u32 as f64 * awake;
        if want > 0.0 && (a.share < 0.02 || a.doing != task && matches!(a.doing, Task::Free | Task::Hang)) {
            // Start from where the arm is.
            let mut c = [V3::ZERO; MAX];
            for (n, &j) in self.chain[i].joints.iter().enumerate() { c[n] = w.joints[p.joint[j] as usize].c; }
            a.was = Plan::still(c);
            a.at = chest.inverse_transform_point(ho + hq * palm);
            a.v = V3::ZERO;
        }
        // An arm that is behind the back or caught on the ribs comes round the side first, not through them.
        let is = chest.inverse_transform_point(ho + hq * palm);
        if matches!(task, Task::Guard(_) | Task::Join(_) | Task::Tuck) {
            let caught = (is - a.at).length() > 0.20;
            if (a.doing != task || caught) && a.round <= 0.0 && is.z < 0.14 && is.x * s < 0.30 { a.round = 0.8; (a.at, a.v) = (is, V3::ZERO); }
        } else { a.round = 0.0; }
        a.doing = task;
        let open = matches!(task, Task::Brace | Task::Land | Task::Post);
        if open != a.open { a.open = open; w.reform(w.bodies[hand as usize].colliders[0], self.forms[i][open as usize].clone()); }
        a.share += (want - a.share) * (dt / if task == Task::Hang { 0.12 } else { 0.05 }).min(1.0);
        if a.share < 0.02 {
            for &j in &self.chain[i].joints { let m = &mut p.muscles[j]; m.over_w = V3::ZERO; m.push = V3::ZERO; m.stiff = V3::ONE; }
            a.bend = ease_bends(&a.bend, &LAX, dt);
            return;
        }
        let hangs = task == Task::Hang;
        if hangs {
            // Down as the trunk feels it, so a bent body's arms do not stay beside it.
            let d = ck.q.conjugate() * -V3::Y;
            let lying = self.down as u8 as f64;
            let c = [v3(0.02, 0.04, 0.0), v3(0.06 + atan2(d.z, (-d.y).max(0.2)).clamp(-0.5, 1.2) * (1.0 - lying), -0.52, -0.10), v3(0.42 + 0.35 * p.harm.pain, 0.0, 0.0), v3(0.12, 0.0, 0.0)];
            let goal: [V3; MAX] = std::array::from_fn(|n| {
                let c = c[n] + (w.joints[p.joint[self.chain[i].joints[n]] as usize].c - c[n]) * lying;
                a.was.c[n] + (c - a.was.c[n]).clamp(V3::splat(-4.0 * dt), V3::splat(4.0 * dt))
            });
            a.was = Plan::still(goal);
            for (n, &j) in self.chain[i].joints.iter().enumerate() { let m = &mut p.muscles[j]; m.over = goal[n]; m.push *= exp(-dt / 0.06); }
        } else if want > 0.0 && (a.round > 0.0 || task == Task::Ready) {
            let c: [V3; MAX] = std::array::from_fn(|n| a.was.c[n] + (AHEAD[n] - a.was.c[n]).clamp(V3::splat(-7.0 * dt), V3::splat(7.0 * dt)));
            let next = a.was.next(&c, self.chain[i].len(), dt);
            let l = self.chain[i].lay(&chest, &c);
            drive(p, w, &self.chain[i], &next, &l, &Load::default(), Drive { eager: 0.6, lead: 1.0, taken: 1.0 });
            a.was = next;
            // Folded up on the floor the thighs are in the way, and it goes for the wound from where it has got to.
            a.round = (a.round - dt).max(0.0);
            if is.z > 0.18 || a.round <= 0.0 { (a.round, a.at, a.v) = (0.0, is, V3::ZERO); }
        } else if want > 0.0 {
            // The hand heads for its goal the way hands do: fast off the mark, slowing as it arrives.
            // Held up in the air no hand is still: it wanders, and it shakes with fear.
            let t = w.tick as f64 * w.rates.h + 40.0 * (2 * p.id as usize + i) as f64;
            let loose = if task == Task::Ward { 1.0 } else { 0.15 };
            let stir = |k: f64| 0.011 * loose * (sin(1.7 * t * k + k) + sin(2.9 * t + 4.0 * k)) + 0.0011 * self.fear * sin(2.0 * PI * (7.5 + k) * t);
            let g = chest.inverse_transform_point(goal) + v3(stir(1.0), stir(1.3), stir(0.8));
            let hurry = matches!(task, Task::Land | Task::Brace);
            let swift = if hurry { 26.0 } else { 15.0 };
            let e = g - a.at;
            let acc = (e * swift * swift - a.v * 1.9 * swift).clamp_length_max(if hurry { 130.0 } else { 55.0 });
            a.v += acc * dt;
            a.at += a.v * dt;
            let at = chest.transform_point(a.at);
            let shape = &self.shape[i];
            let q = shape.laid(hq, face, along);
            let off = (a.at - g).length();
            let near = (1.0 - off / 0.35f64).clamp(0.15, 1.0);
            let turn = if drop > 1.4 { 2.2 } else { 3.5 };
            let goal = Goal { point: palm, at, q, w_at: 40.0, w_q: V3::splat(turn * near), elbow: (ck.q * v3(0.5 * s, -0.7, -0.3)) * drop, clear: V3::ZERO, short: 0.0 };
            let mut c = a.was.c;
            // The ribs stop an elbow that hangs at the side; only in front of them does it swing across.
            let ahead = ((c[1].x - 0.45) / 0.7).clamp(0.0, 1.0);
            self.chain[i].lo[1].y = -0.50 - 0.36 * ahead;
            let l = self.chain[i].reach(&chest, &mut c, &HANG, &[0.5, 0.12, 0.10, 0.6], &goal, 2);
            let next = a.was.next(&c, self.chain[i].len(), dt);
            let load = Load { m: 1e-6, at, turn: 0.0, force: face.normalize_or_zero() * force * (1.0 - off / 0.06).clamp(0.0, 1.0) };
            drive(p, w, &self.chain[i], &next, &l, &load, Drive { eager: 0.6, lead: 1.0, taken: 1.0 });
            a.was = next;
        }
        for (n, &j) in self.chain[i].joints.iter().enumerate() {
            let m = &mut p.muscles[j];
            m.over_w = V3::splat(a.share);
            if !hangs { m.push *= a.share; }
            let firm: f64 = if numb || shot && self.down || self.posture.limp() > 0.5 { 0.02 } else if hangs { if self.down { 0.1 } else { 0.4 } } else { 1.0 + (firm - 1.0f64).max(0.0) * if n == 0 { 0.5 } else { 1.0 } };
            m.stiff = V3::splat((1.0 + (firm - 1.0) * a.share) * (1.0 + 1.6 * tense[j]));
        }
        let shut: f64 = match task { Task::Guard(_) => 0.20, Task::Join(_) => 0.26, Task::Tuck | Task::Hang => 0.34, Task::Lean => 0.16, Task::Land | Task::Post => 0.05, Task::Brace => a.prop.map_or(0.08, |x| x.shut()), Task::Cover => 0.35, Task::Ward => 0.12, Task::Free => 0.25, Task::Ready => 0.45 };
        // Fright closes the hands.
        let shut = shut.max(0.85 * tense[self.chain[i].joints[3]]);
        let want = std::array::from_fn(|f| curled(f, if f == THUMB { 0.4 * shut } else { shut }));
        a.bend = if matches!(task, Task::Brace | Task::Land | Task::Post) { self.shape[i].close_on(w, &a.bend, &want, &near(w, p.id, hand), dt) } else { ease_bends(&a.bend, &want, dt) };
    }

    /// Eyes first, then the head: to the wound, then to where the danger is. In a fall the head keeps off the floor.
    fn head(&mut self, p: &mut Person, w: &World, awake: f64, dt: f64) {
        if self.look.map_or(false, |l| w.tick > l.1) { self.look = if self.look.unwrap().0 == V3::ZERO { self.threat.map(|t| (t, w.tick + (1.2 / w.rates.h) as u64)) } else { None }; }
        let ck = &w.kin[p.seg[CHEST] as usize];
        let head = w.origin(p.seg[HEAD]);
        let mut want = (0.0, 0.0);
        let mut on = 0.0;
        if self.falling > 0.35 {
            // Chin in when going over backward, face up when going forward, away from the floor to the side.
            let d = ck.q.conjugate() * v3(ck.v.x, 0.0, ck.v.z);
            want = (0.0, if d.z < 0.0 { 0.75 } else { -0.55 });
            on = 1.0;
        } else if let Some((at, _)) = self.look {
            let at = if at != V3::ZERO { at } else { p.harm.spots.last().map_or(head + ck.q * V3::Z, |o| { let b = p.seg[o.seg]; w.origin(b) + w.kin[b as usize].q * o.at }) };
            let d = ck.q.conjugate() * (at - head);
            want = (atan2(d.x, d.z.abs().max(0.12)), atan2(-d.y, (d.x * d.x + d.z * d.z).sqrt()));
            on = 1.0;
        }
        // On the feet pain bows the head, and it comes up only to look.
        if self.sore.is_some() && !self.down && self.falling <= 0.35 {
            let bows = 0.50 + 0.35 * p.mien.pang(w.tick, w.rates.h) + 0.07 * sin(0.9 * w.tick as f64 * w.rates.h);
            want.1 = if on > 0.0 { 0.75 * want.1 + 0.25 * bows } else { bows };
            on = 1.0;
        }
        // With nothing to look at the head goes back against the wall, comes forward with each pang and in the end hangs.
        if let Some(t) = self.posture.rests().filter(|_| self.look.is_none()) {
            want = (0.12 * sin(0.7 * w.tick as f64 * w.rates.h), -0.45 + 0.9 * p.mien.pang(w.tick, w.rates.h) + 0.6 * t * t);
            on = 1.0;
        }
        // Half lying they hold the head up against its weight, for as long as they have the strength.
        let up = ck.q.conjugate() * V3::Y;
        let props = if self.down && self.falling < 0.35 { ((up.y - 0.05) / 0.3).clamp(0.0, 1.0) * p.vigor.min(1.0) } else { 0.0 };
        let right = V3::Y * 0.6 + up * 0.4;
        let (nod, tip) = (atan2(right.z, right.y.max(0.1)), atan2(right.x, right.y.max(0.1)));
        if props > 0.0 { want.1 = want.1 * 0.5 + nod.max(-0.3); }
        self.tip += (tip * props - self.tip) * (dt / 0.15).min(1.0);
        self.looking += ((on * awake).max(props * awake) - self.looking) * (dt / 0.12).min(1.0);
        let ease = |x: f64, g: f64, r: f64| x + (g - x).clamp(-r * dt, r * dt);
        let quick = if self.falling > 0.35 { 7.0 } else { 1.5 + 2.0 * self.fear.min(0.9) };
        self.turn = (ease(self.turn.0, want.0.clamp(-1.1, 1.1), quick), ease(self.turn.1, want.1.clamp(-0.75, 0.9), quick));
        let sits = self.posture.rests().is_some();
        for (j, part) in [(3, 0.45), (4, 0.55)] {
            let m = &mut p.muscles[j];
            m.over = v3(self.turn.1 * part, self.tip * part, self.turn.0 * part);
            // On the floor a head is heavy: it lies or hangs, and only now and then lifts to look.
            m.over_w = V3::splat(self.looking * (1.0 - self.posture.limp()) * if self.down && !sits { 0.35 + 0.5 * props } else { 0.85 });
        }
        let hq = w.kin[p.seg[HEAD] as usize].q;
        let face = hq.conjugate() * (ck.q * v3(sin(want.0) * cos(want.1), -sin(want.1), cos(want.0) * cos(want.1)));
        let (gy, gp) = (atan2(face.x, face.z.max(0.05)), atan2(face.y, (face.x * face.x + face.z * face.z).sqrt()));
        let k = on * awake;
        // Eyes nobody moves any more stay where they came to rest.
        if awake > 0.35 { self.gaze = (ease(self.gaze.0, (gy * k).clamp(-0.6, 0.6), 9.0), ease(self.gaze.1, (gp * k).clamp(-0.5, 0.4), 9.0)); }
    }
}

/// What everyone can see of the others, a few times a second.
pub fn look_about(w: &mut World) {
    let every = (0.08 / w.rates.h).round() as u64;
    if w.tick % every != 0 || w.people.len() < 2 { return; }
    let heads: Vec<V3> = w.people.iter().map(|p| w.origin(p.seg[HEAD])).collect();
    let guns: Vec<(usize, V3, V3)> = w.people.iter().filter_map(|q| q.shooter.as_ref()?.gun.map(|g| { let b = w.guns[g].body; (q.id as usize, w.origin(b), w.kin[b as usize].q * V3::Z) })).collect();
    let others: Vec<Other> = w.people.iter().map(|p| {
        let (at, v) = p.com(w);
        let feet = (w.origin(p.seg[FOOT_L]) + w.origin(p.seg[FOOT_R])) * 0.5;
        let d = p.instinct.as_ref();
        Other { head: heads[p.id as usize], at, feet, v, lies: d.map_or(false, |d| d.down), goal: d.filter(|d| d.mood == Mood::Run).and_then(|d| d.way.goal()) }
    }).collect();
    let mut all = vec![];
    for p in &w.people {
        let aimed = if p.shooter.is_some() || p.harm.awake < 0.5 { None } else {
            let (me, chest) = (heads[p.id as usize], w.kin[p.seg[CHEST] as usize].x);
            guns.iter().find(|&&(who, at, d)| {
                let to = chest - at;
                let l = to.length();
                who != p.id as usize && to.dot(d) > 0.0 && l < 9.0 && d.cross(to / l).length() < 0.10 + 0.25 / l && seen(w, at + d * 0.3, me)
            }).map(|g| g.1)
        };
        all.push((others.iter().enumerate().filter(|(i, _)| *i != p.id as usize).map(|o| *o.1).collect::<Vec<_>>(), aimed));
    }
    for (p, (others, aimed)) in w.people.iter_mut().zip(all) { if let Some(d) = &mut p.instinct { d.others = others; d.aimed = aimed; } }
}

fn yaw_near(a: f64, by: f64) -> f64 { by + sin(a - by).atan2(cos(a - by)) }

/// Whether they are on their way up from the floor, with hands and trunk busy at that.
fn rises(p: &Person) -> bool { p.life.as_ref().is_some_and(|l| l.rises()) }

/// How far, and which way, the falling weight lies outside the feet. Zero while they can still hold it.
fn astray(p: &Person, w: &World) -> V3 {
    let load = [p.load[FOOT_L] + p.load[TOES_L], p.load[FOOT_R] + p.load[TOES_R]];
    if load[0] + load[1] < 0.15 { return V3::ZERO; }
    let (c, v) = p.com(w);
    let xi = flat(c) + flat(v) / (G / (c.y - p.balance.floor).max(0.35)).sqrt();
    let feet = [FOOT_L, FOOT_R].map(|s| { let b = p.seg[s]; (rot_y(yaw_of(w.kin[b as usize].q)), flat(w.origin(b))) });
    let sole = [0, 1].map(|i| feet[i].1 + feet[i].0 * p.sole[i]);
    let inside = |i: usize, at: V3| { let l = feet[i].0.conjugate() * (at - sole[i]); sole[i] + feet[i].0 * v3(l.x.clamp(-p.tread.x, p.tread.x), 0.0, l.z.clamp(-p.tread.z, p.tread.z)) };
    let near = if load[0] < 0.05 { inside(1, xi) } else if load[1] < 0.05 { inside(0, xi) } else {
        let d = sole[1] - sole[0];
        let a = ((xi - sole[0]).dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.0);
        let off = xi - (sole[0] + d * a);
        inside(0, sole[0] + off) * (1.0 - a) + inside(1, sole[1] + off) * a
    };
    let out = xi - near;
    if out.length() < 0.005 { V3::ZERO } else { out }
}

fn ease_bends(a: &[Bend; 5], to: &[Bend; 5], dt: f64) -> [Bend; 5] { std::array::from_fn(|f| std::array::from_fn(|k| a[f][k] + (to[f][k] - a[f][k]).clamp(-9.0 * dt, 9.0 * dt))) }

/// The way to a wall within a few steps on the side away from the danger, `away`, and how far it is.
fn behind(w: &World, at: V3, away: V3) -> Option<(V3, f64)> {
    [0.0, 0.5, -0.5].into_iter().filter_map(|a| {
        let hit = w.cast(at + v3(0.0, 0.1, 0.0), rot_y(a) * away, 2.3, |c, _| w.colliders[c as usize].body == 0)?;
        let n = flat(hit.normal);
        (n.length() > 0.9 && n.dot(away) < -0.6).then(|| (-n.normalize(), hit.t))
    }).min_by(|a, b| a.1.total_cmp(&b.1))
}
