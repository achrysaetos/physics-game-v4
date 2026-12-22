//! What a person does of their own accord when hurt, startled or falling: flinch, press a hand on what bleeds,
//! put the arms out, tuck the head, look, and get away. Balance and walking stay with the legs' controller. This only
//! hands targets to the muscles, late as real nerves are, and the muscles do what their strength allows.
use super::balance::flat;
use super::escape::{escape, seen, Way};
use super::hands::*;
use super::harm::Opening;
use super::limb::*;
use super::*;

/// Control ticks per second.
const RATE: f64 = 125.0;
/// Speed of sound, m/s.
const SOUND: f64 = 343.0;
/// How long the balance organs take to report a fall, in control ticks.
const FEEL: usize = 9;

/// Arms hanging, elbows a little bent.
const HANG: [V3; MAX] = [V3::new(0.05, 0.05, 0.0), V3::new(0.25, -0.15, 0.0), V3::new(0.45, 0.0, 0.1), V3::ZERO];

/// Something that made a noise like a shot, kept by the world for a moment.
#[derive(Clone, Copy, Debug)]
pub struct Bang { pub tick: u64, pub at: V3 }

/// A quick, stereotyped bend of the whole body, and the smaller one it leaves behind.
#[derive(Clone, Copy, Debug)]
struct Jolt { from: u64, size: f64, hold: f64, fade: f64, rest: f64, bend: [V3; JOINTS] }

impl Jolt {
    fn now(&self, tick: u64, h: f64, pain: f64) -> f64 {
        if tick < self.from { return 0.0; }
        let t = (tick - self.from) as f64 * h;
        let burst = if t < self.hold { 1.0 } else { exp(-(t - self.hold) / self.fade) };
        self.size * burst.max(self.rest * pain)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    Free,
    /// Press on opening number `.0`.
    Guard(usize),
    /// Meet the ground first.
    Land,
    /// Show an open hand to the danger.
    Ward,
    /// Lean on something solid, or hold on to it if fingers go round it.
    Brace,
    /// Cover the head.
    Cover,
}

/// Something solid within reach: a point of its surface and the way that faces, in the axes of its body.
#[derive(Clone, Copy, Debug)]
struct Prop { body: u32, at: V3, n: V3, slim: bool, hold: Option<u32> }

/// What fright has made of someone.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mood { Calm, Run, Hide }

#[derive(Clone, Debug)]
struct Arm {
    task: Task,
    /// When the present task may begin to act.
    from: u64,
    share: f64,
    /// Where the palm is meant to be and how it moves, chest axes.
    at: V3,
    v: V3,
    was: Plan,
    bend: [Bend; 5],
    prop: Option<Prop>,
}

#[derive(Clone)]
pub struct Instinct {
    chain: [Chain; 2],
    shape: [HandShape; 2],
    arm: [Arm; 2],
    jolts: Vec<Jolt>,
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
    /// Trunk's tilt and speed, and which way and how far the weight has left the feet, as felt, oldest first.
    felt: Vec<(V3, V3, V3)>,
    lean: V3,
    /// Tick of the last time the feet alone did not do.
    unsteady: u64,
    falling: f64,
    down: bool,
    /// Temper: 0 freezes and curls up, 1 runs.
    pub bold: f64,
    blink: u64,
    mood: Mood,
    /// When fright turns into a decision.
    decide: Option<u64>,
    way: Way,
    /// Where they were and when, to notice being stuck.
    mark: (V3, u64),
    glance: u64,
    /// Other people's heads, and a gun that points this way, as last seen. How long one has, s.
    faces: Vec<V3>,
    aimed: Option<V3>,
    covered: f64,
    rng: Rng,
}

fn side(x: V3, left: bool) -> V3 { if left { x } else { v3(-x.x, x.y, x.z) } }

impl Instinct {
    /// Whether an arm is busy guarding, bracing, warding off or breaking a fall.
    pub fn at_work(&self, i: usize) -> bool { self.arm[i].task != Task::Free }

    pub fn new(p: &Person, w: &World) -> Self {
        let mut rng = Rng::new(p.id as u64 * 15_485_863 + 11);
        let still = Arm { task: Task::Free, from: 0, share: 0.0, at: V3::ZERO, v: V3::ZERO, was: Plan::still(HANG), bend: LAX, prop: None };
        Instinct {
            chain: [[5, 6, 7, 8], [9, 10, 11, 12]].map(|j| Chain::new(p, w, CHEST, &j)), shape: [p.def.hand(0), p.def.hand(1)], arm: [still.clone(), still],
            jolts: vec![], wounds: 0, heard: 0, used: 0.0, fear: 0.0, threat: None, look: None, gaze: (0.0, 0.0), turn: (0.0, 0.0), looking: 0.0, felt: vec![], lean: V3::ZERO, unsteady: 0, falling: 0.0, down: false,
            bold: rng.f(), blink: 0, mood: Mood::Calm, decide: None, way: Way::default(), mark: (V3::ZERO, 0), glance: rng.range(0.0, 20000.0) as u64, faces: vec![], aimed: None, covered: 0.0, rng,
        }
    }

    pub fn bends(&self) -> [[Bend; 5]; 2] { [self.arm[0].bend, self.arm[1].bend] }
    pub fn gaze(&self) -> (f64, f64) { self.gaze }
    pub fn blinks(&self, tick: u64, h: f64) -> f64 { let t = (tick.saturating_sub(self.blink)) as f64 * h; if self.blink > 0 && tick >= self.blink && t < 0.22 { 1.0 - (t / 0.22).powi(3) } else { 0.0 } }

    /// What each hand is about and how far its palm is from where it should be, for looking at.
    pub fn tell(&self, p: &Person, w: &World) -> String {
        let k = &w.kin[p.seg[CHEST] as usize];
        let chest = Pose::from_parts(w.origin(p.seg[CHEST]), k.q);
        let hand = |i: usize| {
            let (a, s) = (&self.arm[i], &self.shape[i]);
            let h = p.seg[[HAND_L, HAND_R][i]];
            let palm = chest.inverse_transform_point(w.origin(h) + w.kin[h as usize].q * (s.grip - s.palm * 0.016));
            format!("{:?} share {:.2} plan ({:.2} {:.2} {:.2}) palm ({:.2} {:.2} {:.2})", a.task, a.share, a.at.x, a.at.y, a.at.z, palm.x, palm.y, palm.z)
        };
        format!("L {} | R {} | falling {:.2} lean {:.2} fear {:.2} {:?}", hand(0), hand(1), self.falling, self.lean.length(), self.fear, self.mood)
    }

    /// Nothing has happened to this person yet and nothing is happening.
    fn idle(&self, p: &Person, w: &World) -> bool {
        self.fear < 0.01 && self.mood == Mood::Calm && self.decide.is_none() && self.lean == V3::ZERO && self.aimed.is_none() && self.covered == 0.0 && w.tick < self.glance && self.jolts.is_empty() && p.harm.record.len() == self.wounds && w.bangs.last().map_or(true, |b| b.tick <= self.heard) && self.arm.iter().all(|a| a.share < 0.01 && a.task == Task::Free) && self.looking < 0.01
    }

    pub fn update(&mut self, p: &mut Person, w: &mut World) {
        let every = (1.0 / (RATE * w.rates.h)).round() as u64;
        if (w.tick + 7 * p.id as u64) % every != 0 { return; }
        let dt = every as f64 * w.rates.h;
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
        for j in &self.jolts { let k = j.now(tick, h, pain) * awake; for i in 0..JOINTS { bend[i] += j.bend[i] * k; } }
        self.jolts.retain(|j| tick < j.from || j.now(tick, h, pain) > 0.004);
        // A hand that has something to do lets go of the flinch.
        for (a, c) in self.arm.iter().zip(&self.chain) { for &j in &c.joints { bend[j] *= 1.0 - a.share; } }
        for i in 0..JOINTS { p.muscles[i].jolt = bend[i]; }

        if p.shooter.is_none() { self.flee(p, w, dt); }
        self.choose(p, w);
        let busy = p.shooter.as_ref().map_or([false; 2], |s| s.busy());
        for i in 0..2 { if !busy[i] { self.reach(i, p, w, awake, dt); } }
        if p.shooter.is_none() { self.head(p, w, awake, dt); }
    }

    /// Wounds take effect on behaviour in three waves: the spinal reflex, the hand, the eyes.
    fn notice(&mut self, p: &Person, w: &World) {
        let after = |s: f64| w.tick + (s / w.rates.h) as u64;
        while self.wounds < p.harm.record.len() {
            let x = p.harm.record[self.wounds].1.clone();
            let born = p.harm.record[self.wounds].0;
            self.wounds += 1;
            let hurt = (0.35 + 0.75 * x.pain).min(1.0);
            let far = match x.segment { 14..=21 => 0.035, 7..=9 | 11..=13 => 0.02, _ => 0.0 };
            // Where it went in, if it broke the skin.
            let at = p.harm.openings.iter().position(|o| o.seg == x.segment && o.born == born);
            let j = withdraw(x.segment, at.map(|o| &p.harm.openings[o]), &mut self.rng);
            let from = after(self.rng.range(0.055, 0.080) + far);
            self.jolts.push(Jolt { from, size: hurt * self.rng.range(0.85, 1.15), hold: self.rng.range(0.10, 0.18), fade: self.rng.range(0.25, 0.45), rest: 0.55, bend: j });
            self.fear = (self.fear + 0.5 + 0.3 * x.pain).min(1.0);
            // A wound says where it came from.
            if let Some(o) = at {
                let o = &p.harm.openings[o];
                let b = p.seg[o.seg];
                self.threat = Some(w.origin(b) + flat(w.kin[b as usize].q * o.n).normalize_or_zero() * 4.0);
            }
            self.decide = Some(after(self.rng.range(0.7, 1.6)));
            self.blink = after(0.045);
            // The other wounds of a volley change nothing until the hands are free again.
            if let Some(o) = at {
                if let Some(i) = self.nearer_hand(p, w, o) {
                    if matches!(self.arm[i].task, Task::Free | Task::Cover | Task::Ward) {
                        self.arm[i].task = Task::Guard(o);
                        self.arm[i].from = after(self.rng.range(0.22, 0.42));
                    }
                }
                self.look = Some((V3::ZERO, after(self.rng.range(1.2, 2.4))));
            }
        }
    }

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
            self.blink = from(0.035);
            let mut bend = [V3::ZERO; JOINTS];
            for (i, x) in [(0, 0.05), (1, 0.05), (2, 0.05), (3, 0.24), (4, -0.10), (13, 0.10), (17, 0.10), (14, 0.20), (18, 0.20), (15, 0.10), (19, 0.10)] { bend[i].x = x; }
            for a in [5, 9] { bend[a] = v3(0.38, 0.10, 0.0); bend[a + 1] = v3(0.30, -0.10, 0.0); bend[a + 2] = v3(0.75, 0.0, 0.0); }
            let start = from(self.rng.range(0.075, 0.100));
            self.jolts.push(Jolt { from: start, size: loud * self.rng.range(0.7, 1.1), hold: 0.07, fade: self.rng.range(0.18, 0.32), rest: 0.0, bend });
            self.threat = Some(b.at);
            self.fear = (self.fear + 0.45 * loud).min(1.0);
            if self.decide.is_none() { self.decide = Some(from(self.rng.range(0.30, 0.75))); }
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
                if self.look.map_or(true, |l| l.0 != V3::ZERO) { self.look = Some((g, after(1.2))); }
            }
        } else { self.covered = (self.covered - 0.7 * dt).max(0.0); }
        if w.tick < self.glance { return; }
        self.glance = after(self.rng.range(2.5, 8.0));
        if self.look.is_some() || self.fear > 0.15 || self.down { return; }
        let k = &w.kin[p.seg[CHEST] as usize];
        let head = w.origin(p.seg[HEAD]);
        let ahead = k.q * V3::Z;
        let face = self.faces.iter().filter(|&&f| flat(f - head).normalize_or_zero().dot(ahead) > 0.1).min_by(|a, b| (**a - head).length().total_cmp(&(**b - head).length()));
        let at = match face {
            Some(&f) if self.rng.f() < 0.55 => f,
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
        self.down = high < 0.27 * p.def.height;
        // Tilt counts for more the faster it goes further.
        let tilt = (1.0 - up.y).max(0.0);
        let sure = ((-v.y - 0.45) / 0.8).clamp(0.0, 1.0) * ((tilt - 0.03) / 0.12).clamp(0.0, 1.0);
        // Staggering with the weight a long way outside the feet, the hands do not wait for the drop.
        let far = ((lean.length() - 0.55) / 0.35).clamp(0.0, 1.0) * ((tilt - 0.05) / 0.08).clamp(0.0, 1.0);
        let sure = sure.max(far);
        self.falling = if self.down && v.length() < 0.5 { 0.0 } else { (self.falling * 0.93).max(sure) };
    }

    fn nearer_hand(&self, p: &Person, w: &World, o: usize) -> Option<usize> {
        let o = &p.harm.openings[o];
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
            let behind = (w.kin[p.seg[CHEST] as usize].q.conjugate() * (at - shoulder)).z.min(0.0);
            if own || able < 0.25 { f64::INFINITY } else { far + 3.0 * (0.30 - far).max(0.0) - 1.5 * behind + 0.5 * (1.0 - able) }
        };
        let (l, r) = (cost(0), cost(1));
        if l.min(r).is_infinite() { None } else { Some((r < l) as usize) }
    }

    /// Run, hide, or make oneself small.
    fn flee(&mut self, p: &mut Person, w: &World, dt: f64) {
        let at = p.com(w).0;
        let legs = [13, 14, 17, 18].iter().map(|&j| p.muscles[j].cap_neg.x.min(p.muscles[j].cap_pos.x)).fold(1.0, f64::min) * p.vigor.min(1.0);
        if self.decide.map_or(false, |t| w.tick >= t) {
            self.decide = None;
            let threat = self.threat.unwrap_or(at + w.kin[p.seg[CHEST] as usize].q * V3::Z * 3.0);
            let open = seen(w, v3(threat.x, p.balance.floor + 1.5, threat.z), at);
            if self.fear > 0.35 && (self.mood != Mood::Hide || open) {
                let able = !self.down && legs > 0.5 && p.harm.awake > 0.7;
                let way = if able && self.bold > 0.22 { escape(w, at, threat, p.balance.floor, self.bold, &mut self.rng) } else { None };
                self.mood = if way.as_ref().map_or(false, |x| !x.turns.is_empty()) { Mood::Run } else { Mood::Hide };
                self.way = way.unwrap_or_default();
                self.mark = (at, w.tick);
                p.cmd.anchor = [at.x, at.z];
            }
        }
        let ease = |x: f64, to: f64, r: f64| x + (to - x).clamp(-r * dt, r * dt);
        match self.mood {
            Mood::Calm => {}
            Mood::Run => {
                let mut stop = self.down || legs < 0.35;
                if let Some((d, left)) = self.way.next(at) {
                    let v = ((1.1 + 0.5 * self.fear) * legs).min(0.5 + 1.3 * left);
                    p.cmd.vel = [ease(p.cmd.vel[0], d.x * v, 2.5), ease(p.cmd.vel[1], d.z * v, 2.5)];
                    let turn = yaw_near(atan2(d.x, d.z), p.cmd.heading);
                    p.cmd.heading = ease(p.cmd.heading, turn, 6.0);
                    p.cmd.crouch = ease(p.cmd.crouch, 0.12 + 0.25 * (1.0 - self.bold), 1.5);
                } else { stop = true; }
                if (at - self.mark.0).length() > 0.25 { self.mark = (at, w.tick); }
                if (w.tick - self.mark.1) as f64 * w.rates.h > 1.6 { stop = true; }
                if stop { self.mood = Mood::Hide; p.cmd.vel = [0.0; 2]; p.cmd.anchor = [at.x, at.z]; }
            }
            Mood::Hide => {
                p.cmd.vel = [0.0; 2];
                p.cmd.crouch = ease(p.cmd.crouch, if self.fear > 0.2 { (0.3 + 0.5 * self.fear).min(0.7) } else { 0.0 }, 1.5);
                // The bold keep an eye on the danger, the others turn from it.
                if let Some(t) = self.threat {
                    let d = (t - at) * if self.bold > 0.45 { 1.0 } else { -1.0 };
                    let turn = yaw_near(atan2(d.x, d.z), p.cmd.heading);
                    p.cmd.heading = ease(p.cmd.heading, turn, 2.5);
                }
                if self.fear < 0.12 && p.cmd.crouch < 0.02 { self.mood = Mood::Calm; }
            }
        }
    }

    /// Something solid within an arm's reach on the side the body is going down to.
    fn support(&self, i: usize, p: &Person, w: &World) -> Option<Prop> {
        let left = i == 0;
        let ck = w.kin[p.seg[CHEST] as usize].q;
        let s = w.origin(p.seg[[7, 11][i]]);
        let far = 0.36 * p.def.height;
        let ahead = atan2(self.lean.x, self.lean.z);
        let mut best: Option<(f64, Prop)> = None;
        for turn in [0.0, 0.45, -0.45, 0.9, -0.9] { for dip in [0.1f64, -0.3, -0.7, -1.05] {
            let d = v3(sin(ahead + turn) * cos(dip), sin(dip), cos(ahead + turn) * cos(dip));
            let l = side(ck.conjugate() * d, left);
            if l.z < -0.35 || l.x < -0.45 { continue; }
            let Some(hit) = w.cast(s, d, far, |c, _| {
                let b = w.colliders[c as usize].body;
                b == 0 || match w.bodies[b as usize].tag { Tag::Segment { person, .. } => person != p.id, _ => w.bodies[b as usize].m > 8.0 }
            }) else { continue };
            if hit.normal.dot(d) > -0.2 || hit.t < 0.12 { continue; }
            let cost = hit.t + 0.25 * turn.abs() + 0.2 * (dip + 0.3).abs() + 0.2 * (1.0 + hit.normal.dot(d));
            if best.map_or(true, |b| cost < b.0) {
                let k = &w.kin[hit.body as usize];
                let half = w.colliders[hit.collider as usize].shape.compute_local_aabb().half_extents();
                let slim = [half.x, half.y, half.z].iter().filter(|&&x| x < 0.045).count() >= 2;
                best = Some((cost, Prop { body: hit.body, at: k.q.conjugate() * (s + d * hit.t - k.x), n: k.q.conjugate() * hit.normal, slim, hold: None }));
            }
        } }
        best.map(|b| b.1)
    }

    /// Catch hold where a hand has got to something it can close on, and let go when it is done.
    fn grasp(&mut self, i: usize, p: &Person, w: &mut World, palm: V3) {
        let hand = p.seg[[HAND_L, HAND_R][i]];
        let a = &mut self.arm[i];
        let Some(x) = &mut a.prop else { return };
        let wanted = a.task == Task::Brace;
        match x.hold {
            Some(h) if !wanted || w.holds[h as usize].slip > 0.0 => { w.holds[h as usize].alive = false; x.hold = None; if !wanted { a.prop = None; } }
            None if !wanted => a.prop = None,
            None if x.slim => {
                let (k, m) = (&w.kin[x.body as usize], &w.kin[hand as usize]);
                let at = k.x + k.q * x.at;
                if (m.x + m.q * palm - at).length() < 0.045 {
                    let able = p.muscles[[7, 11][i]].cap_pos.x;
                    let mut h = Hold::new(x.body, hand, x.at, palm, Q::IDENTITY);
                    (h.k, h.c, h.f_max, h.t_max) = (2.0e4, 100.0, 320.0 * able * p.vigor, 0.0);
                    w.holds.push(h);
                    x.hold = Some(w.holds.len() as u32 - 1);
                }
            }
            _ => {}
        }
    }

    fn choose(&mut self, p: &Person, w: &World) {
        let soon = w.tick + (0.02 / w.rates.h) as u64;
        let since = (w.tick - self.unsteady) as f64 * w.rates.h;
        if p.harm.awake * p.tone < 0.4 { for a in &mut self.arm { a.task = Task::Free; } return; }
        for i in 0..2 {
            // A hand on something solid is worth more than one held out, for as long as it reaches.
            if self.arm[i].task == Task::Brace {
                let x = self.arm[i].prop.unwrap();
                let k = &w.kin[x.body as usize];
                let gone = (k.x + k.q * x.at - w.origin(p.seg[[7, 11][i]])).length() > 0.42 * p.def.height;
                if gone || since > 0.7 + 0.5 * i as f64 || self.down { self.arm[i].task = Task::Free; self.arm[i].from = soon; }
                continue;
            }
            if self.lean.length() > if self.arm[i].task == Task::Free { 0.05 } else { 0.10 } && !self.down {
                if let Some(x) = self.support(i, p, w) {
                    let a = &mut self.arm[i];
                    if a.prop.is_none() { a.task = Task::Brace; a.from = soon; a.prop = Some(x); continue; }
                }
            }
            let a = &mut self.arm[i];
            if self.falling > 0.35 && !self.down {
                if a.task != Task::Land { a.task = Task::Land; a.from = soon; }
            } else if a.task == Task::Land && self.falling < 0.1 {
                a.task = Task::Free;
                a.from = w.tick + (self.rng.range(0.25, 0.6) / w.rates.h) as u64;
            }
        }
        // Once down, or steady again, a free hand goes back to what bleeds most.
        if self.falling < 0.1 && !p.harm.openings.is_empty() && self.arm.iter().all(|a| a.task == Task::Free && a.from < w.tick) {
            let worst = (0..p.harm.openings.len()).max_by(|&a, &b| p.harm.openings[a].flow.total_cmp(&p.harm.openings[b].flow)).unwrap();
            if let Some(i) = self.nearer_hand(p, w, worst) { self.arm[i].task = Task::Guard(worst); self.arm[i].from = soon; }
        }
        // Crouched and afraid, the timid put their arms over the head.
        let hidden = self.mood == Mood::Hide && self.fear > 0.6 && self.bold < 0.65 && (self.down || p.cmd.crouch > 0.5);
        for a in &mut self.arm {
            if a.task == Task::Free && hidden { a.task = Task::Cover; a.from = soon; }
            let ward = self.mood == Mood::Calm && self.covered > if a.task == Task::Ward { 0.2 } else { 0.8 } && !self.down;
            if a.task == Task::Free && ward { a.task = Task::Ward; a.from = w.tick + (self.rng.range(0.0, 0.25) / w.rates.h) as u64; }
            if a.task == Task::Ward && !ward { a.task = Task::Free; a.from = w.tick + (self.rng.range(0.1, 0.5) / w.rates.h) as u64; }
            if a.task == Task::Cover && (self.mood != Mood::Hide || self.fear < 0.45) { a.task = Task::Free; }
        }
    }

    fn reach(&mut self, i: usize, p: &mut Person, w: &mut World, awake: f64, dt: f64) {
        let left = i == 0;
        let k = &w.kin[p.seg[CHEST] as usize];
        let chest = Pose::from_parts(w.origin(p.seg[CHEST]), k.q);
        let hand = p.seg[[HAND_L, HAND_R][i]];
        let (hq, ho) = (w.kin[hand as usize].q, w.origin(hand));
        let shape = &self.shape[i];
        // Middle of the palm's skin.
        let palm = shape.grip - shape.palm * 0.016;
        self.grasp(i, p, w, palm - w.bodies[hand as usize].com);
        let shape = &self.shape[i];
        let k = &w.kin[p.seg[CHEST] as usize];
        let a = &mut self.arm[i];
        let task = if w.tick >= a.from { a.task } else { Task::Free };
        // Where the palm goes, what it faces, how hard, which way the fingers point if it matters, and how much the elbow hangs.
        let (goal, face, firm, along, drop) = match task {
            Task::Free => (V3::ZERO, V3::ZERO, 0.0, V3::ZERO, 0.6),
            Task::Guard(o) => {
                let o = &p.harm.openings[o];
                let b = p.seg[o.seg];
                let (x, q) = (w.origin(b), w.kin[b as usize].q);
                (x + q * o.at - q * o.n * 0.012, -(q * o.n), 1.5, V3::ZERO, 0.9)
            }
            Task::Land => {
                let v = v3(k.v.x, 0.0, k.v.z);
                let lean = k.q * V3::Y;
                let d = (v * 0.5 + v3(lean.x, 0.0, lean.z)).normalize_or_zero();
                let across = k.q * V3::X * if left { 1.0 } else { -1.0 };
                let s = w.origin(p.seg[[7, 11][i]]);
                let to = s + v * 0.12 + d * 0.32 + v3(across.x, 0.0, across.z) * 0.10;
                (v3(to.x, p.balance.floor + 0.02, to.z), -V3::Y, 1.6, V3::ZERO, 0.3)
            }
            Task::Brace => {
                let x = a.prop.as_mut().unwrap();
                let b = &w.kin[x.body as usize];
                let (mut at, n) = (b.x + b.q * x.at, b.q * x.n);
                // What is out of a bent arm's reach slides nearer along the surface: that is how a hand drags down a wall.
                let s = w.origin(p.seg[[7, 11][i]]);
                let r = 0.30 * p.def.height;
                if (at - s).length() > r && x.hold.is_none() {
                    let near = s + (at - s).normalize() * r;
                    at = near - n * (near - at).dot(n);
                    x.at = b.q.conjugate() * (at - b.x);
                }
                (at - n * if x.slim { 0.0 } else { 0.03 }, -n, 1.8, if n.y.abs() < 0.5 && !x.slim { V3::Y } else { V3::ZERO }, 0.9)
            }
            Task::Ward => {
                let s = w.origin(p.seg[[7, 11][i]]);
                let d = flat(self.threat.unwrap_or(s + k.q * V3::Z) - s).normalize_or_zero();
                let out = d.cross(V3::Y) * if left { -1.0 } else { 1.0 };
                (s + d * 0.36 + out * 0.07 + v3(0.0, -0.02, 0.0), (d - v3(0.0, 0.2, 0.0)).normalize(), 1.0, V3::Y + d * 0.25 + out * 0.2, 2.5)
            }
            Task::Cover => (w.origin(p.seg[HEAD]) + w.kin[p.seg[HEAD] as usize].q * side(v3(0.10, 0.16, -0.02), left), w.kin[p.seg[HEAD] as usize].q * side(v3(-0.8, -0.6, 0.0), left), 1.2, w.kin[p.seg[HEAD] as usize].q * side(v3(-0.4, 0.6, -0.7), left), 0.3),
        };
        let want = (task != Task::Free) as u32 as f64 * awake;
        if a.share < 0.02 && want > 0.0 {
            // Start from where the arm is.
            let mut c = [V3::ZERO; MAX];
            for (n, &j) in self.chain[i].joints.iter().enumerate() { c[n] = w.joints[p.joint[j] as usize].c; }
            a.was = Plan::still(c);
            a.at = chest.inverse_transform_point(ho + hq * palm);
            a.v = V3::ZERO;
        }
        a.share += (want - a.share) * (dt / 0.05).min(1.0);
        if a.share < 0.02 {
            for &j in &self.chain[i].joints { let m = &mut p.muscles[j]; m.over_w = V3::ZERO; m.push = V3::ZERO; m.stiff = V3::ONE; }
            a.bend = ease_bends(&a.bend, &LAX, dt);
            return;
        }
        if want > 0.0 {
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
            let q = if along == V3::ZERO { (Q::from_rotation_arc((hq * shape.palm).normalize(), face.normalize()) * hq).normalize() } else {
                let frame = |n: V3, f: V3| { let n = n.normalize(); let f = (f - n * n.dot(f)).normalize(); M3::from_cols(n, f, n.cross(f)) };
                Q::from_mat3(&(frame(face, along) * frame(shape.palm, shape.fingers[2][1] - shape.fingers[2][0]).transpose()))
            };
            let near = (1.0 - (a.at - g).length() / 0.35).clamp(0.15, 1.0);
            let s = if left { 1.0 } else { -1.0 };
            let goal = Goal { point: palm, at, q, w_at: 40.0, w_q: V3::splat(3.5 * near), elbow: (k.q * v3(0.5 * s, -0.7, -0.3)) * drop, clear: V3::ZERO, short: 0.0 };
            let mut c = a.was.c;
            let l = self.chain[i].reach(&chest, &mut c, &HANG, &[0.5, 0.12, 0.10, 0.6], &goal, 2);
            let next = a.was.next(&c, self.chain[i].len(), dt);
            drive(p, w, &self.chain[i], &next, &l, &Load::default(), Drive { eager: 0.6, lead: 1.0, taken: 1.0 });
            a.was = next;
        }
        for (n, &j) in self.chain[i].joints.iter().enumerate() {
            let m = &mut p.muscles[j];
            m.over_w = V3::splat(a.share);
            m.push *= a.share;
            m.stiff = V3::splat(1.0 + (firm - 1.0f64).max(0.0) * a.share * if n == 0 { 0.5 } else { 1.0 });
        }
        let shut = match task { Task::Guard(_) => 0.24, Task::Land => 0.05, Task::Brace => if a.prop.map_or(false, |x| x.hold.is_some()) { 0.9 } else { 0.08 }, Task::Cover => 0.35, Task::Ward => 0.12, Task::Free => 0.25 };
        a.bend = ease_bends(&a.bend, &std::array::from_fn(|f| curled(f, if f == THUMB { 0.4 * shut } else { shut })), dt);
    }

    /// Eyes first, then the head: to the wound, then to where the danger is. In a fall the head keeps off the floor.
    fn head(&mut self, p: &mut Person, w: &World, awake: f64, dt: f64) {
        if self.look.map_or(false, |l| w.tick > l.1) { self.look = if self.look.unwrap().0 == V3::ZERO { self.threat.map(|t| (t, w.tick + (3.0 / w.rates.h) as u64)) } else { None }; }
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
            let at = if at != V3::ZERO { at } else { p.harm.openings.last().map_or(head + ck.q * V3::Z, |o| { let b = p.seg[o.seg]; w.origin(b) + w.kin[b as usize].q * o.at }) };
            let d = ck.q.conjugate() * (at - head);
            want = (atan2(d.x, d.z.abs().max(0.12)), atan2(-d.y, (d.x * d.x + d.z * d.z).sqrt()));
            on = 1.0;
        }
        self.looking += (on * awake - self.looking) * (dt / 0.12).min(1.0);
        let ease = |x: f64, g: f64, r: f64| x + (g - x).clamp(-r * dt, r * dt);
        let quick = if self.falling > 0.35 { 7.0 } else { 1.5 + 2.0 * self.fear.min(0.9) };
        self.turn = (ease(self.turn.0, want.0.clamp(-1.1, 1.1), quick), ease(self.turn.1, want.1.clamp(-0.75, 0.9), quick));
        for (j, part) in [(3, 0.45), (4, 0.55)] {
            let m = &mut p.muscles[j];
            m.over = v3(self.turn.1 * part, 0.0, self.turn.0 * part);
            m.over_w = V3::splat(0.85 * self.looking);
        }
        let hq = w.kin[p.seg[HEAD] as usize].q;
        let face = hq.conjugate() * (ck.q * v3(sin(want.0) * cos(want.1), -sin(want.1), cos(want.0) * cos(want.1)));
        let (gy, gp) = (atan2(face.x, face.z.max(0.05)), atan2(face.y, (face.x * face.x + face.z * face.z).sqrt()));
        let k = on * awake;
        self.gaze = (ease(self.gaze.0, (gy * k).clamp(-0.6, 0.6), 9.0), ease(self.gaze.1, (gp * k).clamp(-0.5, 0.4), 9.0));
    }
}

/// What everyone can see of the others, a few times a second.
pub fn look_about(w: &mut World) {
    let every = (0.08 / w.rates.h).round() as u64;
    if w.tick % every != 0 || w.people.len() < 2 { return; }
    let heads: Vec<V3> = w.people.iter().map(|p| w.origin(p.seg[HEAD])).collect();
    let guns: Vec<(usize, V3, V3)> = w.people.iter().filter_map(|q| q.shooter.as_ref()?.gun.map(|g| { let b = w.guns[g].body; (q.id as usize, w.origin(b), w.kin[b as usize].q * V3::Z) })).collect();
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
        all.push((heads.iter().enumerate().filter(|(i, _)| *i != p.id as usize).map(|h| *h.1).collect::<Vec<_>>(), aimed));
    }
    for (p, (faces, aimed)) in w.people.iter_mut().zip(all) { if let Some(d) = &mut p.instinct { d.faces = faces; d.aimed = aimed; } }
}

fn yaw_near(a: f64, by: f64) -> f64 { by + sin(a - by).atan2(cos(a - by)) }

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

/// How the body bends away from a wound before its owner knows of it.
fn withdraw(seg: usize, at: Option<&Opening>, rng: &mut Rng) -> [V3; JOINTS] {
    let mut b = [V3::ZERO; JOINTS];
    let (p, n) = at.map_or((V3::ZERO, V3::Z), |o| (o.at, o.n));
    let mut vary = |x: f64| x * rng.range(0.75, 1.25);
    // Fold the trunk round a point at `x` to the left, hit from the front (1) or behind (-1).
    let mut fold = |b: &mut [V3; JOINTS], x: f64, front: f64, k: f64| for (i, s) in [(0, 0.9), (1, 1.0), (2, 0.8)] {
        b[i] += v3(vary(0.26 * front.max(-0.35)), vary(0.13 * x), vary(0.15 * x * front)) * (s * k);
    };
    let (front, x) = (if n.z >= -0.2 { 1.0 } else { -1.0 }, (p.x / 0.10).clamp(-1.0, 1.0));
    match seg {
        0..=3 => {
            fold(&mut b, x, front, 1.0);
            b[13].x += 0.18; b[17].x += 0.18; b[14].x += 0.28; b[18].x += 0.28;
            for (a, s) in [(5, 1.0), (9, -1.0)] {
                let near = (0.6 + 0.4 * s * x).max(0.2);
                b[a] += v3(0.30 * near, 0.22, 0.0);
                b[a + 1] += v3(0.25, -0.25, 0.0) * near;
                b[a + 2].x += 0.9 * near;
            }
        }
        4 | 5 => { b[3].x += 0.35; b[2].x += 0.15; for a in [5, 9] { b[a].x += 0.45; b[a + 1].x += 0.7; b[a + 2].x += 1.4; } }
        6..=13 => {
            let (a, s) = if seg <= 9 { (5, 1.0) } else { (9, -1.0) };
            fold(&mut b, s, 1.0, 0.75);
            b[a] += v3(0.32, 0.15, 0.0);
            b[a + 1] += v3(if seg == a + 2 { -0.2 } else { 0.15 }, -0.45, 0.35);
            b[a + 2].x += 1.1;
            b[a + 3].x += 0.4;
        }
        _ => {
            let (l, s) = if seg <= 17 { (13, 1.0) } else { (17, -1.0) };
            b[l].x += 0.50;
            b[l + 1].x += 0.95;
            b[l + 2].x += 0.25;
            fold(&mut b, s * 0.5, 1.0, 0.8);
            for a in [5, 9] { b[a + 1].x += 0.2; b[a + 2].x += 0.6; }
        }
    }
    b
}
