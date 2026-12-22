//! A foot thrown out under a body that is going over, and what the legs do when that comes too late. Someone hurt does
//! not walk out of a fall: each step goes low and quick to where the weight will be, a little short or a little wrong,
//! and the next one makes up for it. What the feet carry then is up to the body.
use super::balance::flat;
use super::limb::*;
use super::*;

#[derive(Clone, Copy, Debug)]
struct Step {
    leg: usize,
    from: V3,
    /// For how long it has been under way and is meant to take, s.
    at: f64,
    long: f64,
    /// How much of the way it goes, and how far it lands beside the line.
    sure: f64,
    wide: f64,
    high: f64,
}

#[derive(Clone)]
pub struct Footing {
    chain: [Chain; 2],
    plan: [Plan; 2],
    /// How far each leg is taken over from the learned body.
    share: [f64; 2],
    step: Option<Step>,
    /// The leg that stepped last, and how long until the other one may follow.
    last: usize,
    rest: f64,
    /// Past saving: how far the knees have been let go, 0 to 1.
    pub gives_up: f64,
}

/// Height of the ankle over the floor under a flat foot, m.
const ANKLE: f64 = 0.075;
/// The learned body saves itself from a small lean by its own steps, and better. This far over it no longer does, m.
const CATCH: f64 = 0.25;
const LEGS: [[usize; 3]; 2] = [[13, 14, 15], [17, 18, 19]];

pub fn legs(p: &Person, w: &World) -> [Chain; 2] { LEGS.map(|j| Chain::new(p, w, PELVIS, &j)) }

/// The coordinates `goal` changed as little as it takes to have the foot on the floor. `warm` is what this gave before.
pub fn grounded(ch: &Chain, hips: &Pose, goal: &[V3; MAX], warm: &mut [V3; MAX], floor: f64) {
    let l = ch.lay(hips, goal);
    let to = v3(l.o[2].x, floor + 0.055, l.o[2].z);
    let g = Goal { point: V3::ZERO, at: to, q: l.q[2], w_at: 12.0, w_q: V3::ZERO, elbow: V3::ZERO, clear: V3::ZERO, short: 0.0 };
    ch.reach(hips, warm, goal, &[1.2, 0.8, 1.0, 0.0], &g, 2);
}

impl Footing {
    pub fn new(p: &Person, w: &World) -> Self { Footing { chain: legs(p, w), plan: [Plan::still([V3::ZERO; MAX]); 2], share: [0.0; 2], step: None, last: 0, rest: 0.0, gives_up: 0.0 } }

    /// The leg that has to carry alone while the other one is on its way.
    pub fn stands_on(&self) -> Option<usize> { self.step.map(|s| 1 - s.leg) }

    pub fn idle(&self) -> bool { self.step.is_none() && self.share == [0.0; 2] && self.gives_up == 0.0 }

    /// `lean` is how far outside the feet the weight is headed, as felt. `thrown` while a blow has them.
    pub fn update(&mut self, p: &mut Person, w: &World, lean: V3, thrown: bool, falling: f64, down: bool, dt: f64, rng: &mut Rng) {
        if down || p.tone * p.harm.awake < 0.4 { self.step = None; self.let_go(p, 0.0); self.gives_up = 0.0; return; }
        let floor = p.balance.floor;
        let (c, v) = p.com(w);
        let hips = Pose::from_parts(w.origin(p.seg[PELVIS]), w.kin[p.seg[PELVIS] as usize].q);
        let yaw = yaw_of(hips.rotation);
        let left = rot_y(yaw) * V3::X;
        let load = [16, 20].map(|s| p.load[s] + p.load[s + 1]);
        let ankle = [16, 20].map(|s| w.origin(p.seg[s]));
        let tau = ((c.y - floor).max(0.3) / G).sqrt();
        let xi = flat(c) + flat(v) * tau;
        self.rest -= dt;

        // Too far gone for any step: the knees are let go and the seat goes down first.
        let lost = falling > 0.35 || lean.length() > 0.62;
        self.gives_up = (self.gives_up + if lost { dt / 0.10 } else { -dt / 0.25 }).clamp(0.0, 1.0);
        if self.gives_up > 0.0 && lost { self.step = None; }

        if self.step.is_none() && thrown && !lost && self.rest <= 0.0 && lean.length() > CATCH {
            let d = lean.normalize();
            let out = |i: usize| d.dot(left) * if i == 0 { 1.0 } else { -1.0 };
            // A foot in the air already is the one that goes. Otherwise the one that carries less, and rather on the side they fall to.
            let cost = |i: usize| if load[i] < 0.04 { -9.0 } else { load[i] - 0.45 * out(i) + if i == self.last { 0.35 } else { 0.0 } };
            let leg = (cost(1) < cost(0)) as usize;
            if load[1 - leg] > 0.04 {
                let mut cs = [V3::ZERO; MAX];
                for (n, &j) in self.chain[leg].joints.iter().enumerate() { cs[n] = w.joints[p.joint[j] as usize].c; }
                self.plan[leg] = Plan::still(cs);
                self.step = Some(Step { leg, from: ankle[leg], at: 0.0, long: rng.range(0.17, 0.27), sure: rng.range(0.72, 1.10), wide: rng.range(-0.03, 0.09), high: rng.range(0.025, 0.06) });
            }
        }
        if let Some(s) = &mut self.step {
            s.at += dt;
            let s = *s;
            let (i, k) = (s.leg, (s.at / s.long).min(1.0));
            let under = flat(ankle[1 - i]);
            let ahead = (s.long - s.at).max(0.0);
            // Where the weight will have got to when it lands, seen from the foot that carries it.
            let to = under + (xi - under) * exp(ahead / tau).min(2.2) * s.sure;
            let out = left * if i == 0 { 1.0 } else { -1.0 };
            let apart = (to - under).dot(out);
            let to = to + out * ((0.13 + s.wide - apart).max(0.0) + 0.3 * s.wide);
            let hip = flat(w.origin(p.seg[[14, 18][i]])) + flat(v) * ahead;
            let to = hip + (to - hip).clamp_length_max(0.58 * p.leg);
            let e = k * k * k * (10.0 - 15.0 * k + 6.0 * k * k);
            // However high it was, it comes down at once and goes low.
            let down = (1.7 * k).min(1.0);
            let down = down * down * (3.0 - 2.0 * down);
            let y = s.from.y + (floor + ANKLE - s.from.y) * down + s.high * sin(PI * k) - 0.03 * (s.at / s.long - 0.85).clamp(0.0, 1.0);
            let at = flat(s.from) + (to - flat(s.from)) * e + V3::Y * y;
            // Going backward the toes touch first.
            let toe = (0.45 * flat(v).dot(rot_y(yaw) * -V3::Z)).clamp(-0.15, 0.45);
            let q = rot_y(yaw) * qexp(V3::X * toe);
            let g = Goal { point: V3::ZERO, at, q, w_at: 40.0, w_q: v3(2.5, 1.2, 1.2), elbow: V3::ZERO, clear: V3::ZERO, short: 0.0 };
            let mut c = self.plan[i].c;
            let rest = [v3(0.1, 0.02, 0.0), v3(0.35, 0.0, 0.0), V3::ZERO, V3::ZERO];
            let l = self.chain[i].reach(&hips, &mut c, &rest, &[0.3, 0.1, 0.4, 0.0], &g, 2);
            let next = self.plan[i].next(&c, 3, dt);
            self.share[i] = (self.share[i] + dt / 0.04).min(1.0);
            drive(p, w, &self.chain[i], &next, &l, &Load::default(), Drive { eager: 0.7, lead: 1.0, taken: self.share[i] });
            for &j in &self.chain[i].joints { p.muscles[j].stiff = V3::splat(1.6); }
            self.plan[i] = next;
            if k > 0.75 && load[i] > 0.20 || s.at > s.long + 0.15 {
                self.step = None;
                self.last = i;
                self.rest = rng.range(0.03, 0.12);
            }
        }
        let on = self.step.map(|s| s.leg);
        for i in 0..2 {
            if on == Some(i) { continue; }
            let was = self.share[i];
            self.share[i] = (was - dt / 0.10).max(0.0);
            if was > 0.0 { for &j in &self.chain[i].joints { let m = &mut p.muscles[j]; m.over_w = V3::splat(self.share[i]); m.push = V3::ZERO; } }
        }
        if self.gives_up > 0.0 {
            // Backward they sit, forward they go to their knees, sideways the near knee folds first.
            let way = rot_y(-yaw) * flat(v).normalize_or_zero();
            let back = (0.5 - way.z).clamp(0.0, 1.0);
            for i in 0..2 {
                let near = 0.5 + 0.5 * way.x * if i == 0 { 1.0 } else { -1.0 };
                let to = [0.45 + 1.15 * back + 0.15 * near, 1.45 + 0.35 * near, 0.25];
                for (&j, x) in self.chain[i].joints.iter().zip(to) {
                    let c = w.joints[p.joint[j] as usize].c;
                    let m = &mut p.muscles[j];
                    let k = self.gives_up.max(self.share[i]);
                    m.over = v3(c.x + (x - c.x).clamp(-0.6, 0.6), c.y, c.z);
                    m.over_w = V3::splat(k);
                    m.push = V3::ZERO;
                    m.stiff = V3::splat(1.0 - 0.4 * self.gives_up);
                }
            }
        }
    }

    fn let_go(&mut self, p: &mut Person, to: f64) {
        for i in 0..2 {
            if self.share[i] > 0.0 || self.gives_up > 0.0 { for &j in &self.chain[i].joints { p.muscles[j].push = V3::ZERO; } }
            self.share[i] = to;
        }
    }
}
