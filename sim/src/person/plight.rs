//! Someone badly hurt with a body that will not carry them any longer: the legs give, they go down, close round the
//! wound, shift about, and tire. All of it is targets for slow, weak muscles; how the body lands is up to its weight.
use super::reflex::*;
use super::*;

/// The legs giving way: from when, how long that takes, and what each still does at the end.
#[derive(Clone, Copy, Debug)]
pub struct Giving { pub from: u64, pub over: f64, pub left: [f64; 2] }

impl Giving {
    /// When someone struck at `at` no longer stands, if it comes to that. `bold` 0 to 1 holds out longer.
    pub fn new(at: &Place, stopped: bool, bold: f64, now: u64, h: f64, rng: &mut Rng) -> Option<Self> {
        let (odds, when) = match at.part {
            _ if stopped => (0.25, 1.2),
            Part::Head => (0.6, 1.5),
            Part::Neck => (0.9, 3.0),
            Part::Chest => (0.92, 3.6),
            Part::Belly => (0.96, 2.2),
            Part::Hip => (0.96, if at.deep { 0.5 } else { 2.4 }),
            Part::Shoulder => (0.30, 5.0),
            Part::Arm | Part::Hand => (0.12, 6.0),
            Part::Thigh => if at.deep { (0.98, 0.35) } else { (0.75, 4.0) },
            Part::Shin => if at.deep { (0.92, 0.5) } else { (0.5, 4.0) },
            Part::Foot => (0.5, 3.5),
        };
        if rng.f() > odds { return None; }
        let when = when * exp(0.4 * rng.normal()) * (0.65 + 0.7 * bold);
        let i = at.limb();
        let mut left = [rng.range(0.05, 0.18), rng.range(0.05, 0.18)];
        let mut over = rng.range(0.5, 1.5);
        if at.on_leg() || at.part == Part::Hip {
            left[i] = 0.05;
            left[1 - i] = rng.range(0.16, 0.34);
            if at.deep { over = rng.range(0.25, 0.6); }
        }
        Some(Giving { from: now + (when / h) as u64, over, left })
    }

    /// Share of their strength the legs put in.
    pub fn now(&self, tick: u64, h: f64) -> [f64; 2] {
        let t = ((tick.saturating_sub(self.from)) as f64 * h / self.over).min(1.0);
        let t = t * t * (3.0 - 2.0 * t);
        self.left.map(|l| 1.0 + (l - 1.0) * t)
    }
}

const TRUNK: [usize; 3] = [0, 1, 2];
const LEGS: [usize; 6] = [13, 14, 15, 17, 18, 19];

/// How trunk and legs are held against or along with the learned body.
#[derive(Clone, Debug)]
pub struct Posture {
    c: [V3; JOINTS],
    share: [f64; JOINTS],
    firm: f64,
    /// How long they have lain, s, and where the slow shifting about has got to.
    lain: f64,
    turn: [f64; 3],
    /// Someone lying hurt moves in efforts with rests between.
    effort: Option<Effort>,
    rest: f64,
}

#[derive(Clone, Copy, Debug)]
struct Effort {
    /// How far through it is, and how long it takes, s.
    at: f64,
    long: f64,
    /// Which leg does more.
    leg: usize,
    /// How tightly it curls the body; below 0 the back arches and the legs push out.
    curl: f64,
    twist: f64,
}

/// Which way up a body lies: 1 on its back, -1 on its face, and 1 with its left side up.
fn lies(p: &Person, w: &World) -> (f64, f64) { let up = w.kin[p.seg[PELVIS] as usize].q.conjugate() * V3::Y; (up.z, up.x) }

/// Whether someone who is down sits rather than lies.
fn sits(p: &Person, w: &World) -> bool { (w.kin[p.seg[1] as usize].q * V3::Y).y > 0.72 && (w.kin[p.seg[CHEST] as usize].q * V3::Y).y > 0.6 }

/// Slumped on the floor, one knee up, chin sinking.
fn seated(at: &Place, knee: usize) -> [V3; JOINTS] {
    let mut b = Bow([V3::ZERO; JOINTS]);
    b.trunk([8.0, 10.0, 9.0], 7.0 * at.side, 0.0).leg(knee, 92.0, 78.0, -5.0).leg(1 - knee, 66.0, 22.0, -12.0);
    b.0
}

/// The pose an effort goes for. `heel` is a leg and how far it is drawn up.
fn curled_up(at: &Place, back: f64, left: f64, tight: f64, heel: (usize, f64)) -> [V3; JOINTS] {
    let mut b = Bow([V3::ZERO; JOINTS]);
    let i = at.limb();
    // How tightly each wound folds the body.
    let k = match at.part { Part::Belly => 1.0, Part::Hip => 0.7, Part::Chest => 0.6, Part::Thigh | Part::Shin | Part::Foot => 0.75, Part::Neck | Part::Head => 0.55, _ => 0.45 } * if at.front < 0.0 { 0.45 } else { 1.0 } * tight;
    if back.abs() < 0.6 {
        let top = (left < 0.0) as usize;
        b.trunk([18.0 * k, 12.0 * k, 9.0 * k], 0.0, 0.0).leg(top, 28.0 + 46.0 * k, 42.0 + 44.0 * k, 0.0).leg(1 - top, 14.0 + 48.0 * k, 30.0 + 50.0 * k, 0.0);
    } else if back > 0.0 {
        let near = if at.on_leg() || at.part == Part::Hip { i } else { heel.0 };
        b.trunk([9.0 * k, 7.0 * k, 5.0 * k], 0.0, 0.0).leg(near, 26.0 + 34.0 * k, 52.0 + 44.0 * k, -8.0).leg(1 - near, 6.0 + 26.0 * k, 12.0 + 42.0 * k, -12.0);
        b.0[13 + 4 * near].y += 0.12;
    } else {
        // Face down a knee is drawn up along the floor, out to the side.
        b.trunk([4.0 * k, 3.0 * k, 0.0], 0.0, 0.0).leg(heel.0, 38.0 * heel.1, 12.0 + 40.0 * heel.1, -20.0).leg(1 - heel.0, 2.0, 6.0, -25.0);
        b.0[13 + 4 * heel.0] += v3(0.0, 0.55, 0.55) * heel.1;
        return b.0;
    }
    b.leg(heel.0, 14.0 * heel.1, 30.0 * heel.1, 6.0 * heel.1);
    // On the back the soles stay on the floor: the knee bends twice as far as the hip.
    let flat = ((back - 0.15) / 0.4).clamp(0.0, 1.0);
    for j in [13, 17] {
        let hip = b.0[j].x.min(1.05);
        b.0[j].x += (hip - b.0[j].x) * flat;
        b.0[j + 1].x += ((2.0 * hip).min(2.15) - b.0[j + 1].x).max(0.0) * flat;
    }
    b.0
}

impl Posture {
    pub fn new(rng: &mut Rng) -> Self { Posture { c: [V3::ZERO; JOINTS], share: [0.0; JOINTS], firm: 1.0, lain: 0.0, turn: [rng.f() * 6.0, rng.f() * 6.0, rng.f() * 6.0], effort: None, rest: 0.0 } }

    /// `fold` is the trunk's pose while on the feet, if it has one. Someone who `slides` pushes the back against the wall behind while the knees give.
    #[allow(clippy::too_many_arguments)]
    pub fn hold(&mut self, p: &mut Person, w: &World, at: Option<&Place>, fold: Option<[V3; JOINTS]>, down: bool, slides: bool, pain: f64, breath: f64, dt: f64, rng: &mut Rng) {
        self.lain = if down { self.lain + dt } else { 0.0 };
        // There is less and less strength to answer the pain with.
        let life = pain * p.harm.awake * p.vigor.min(1.0) * exp(-self.lain / 20.0);
        for (t, r) in self.turn.iter_mut().zip([1.0, 0.63, 1.7]) { *t += dt * r * (0.9 + 0.9 * pain); }
        let wave = |k: usize, a: f64| a * sin(self.turn[k % 3] * (1.0 + 0.13 * k as f64) + 2.1 * k as f64);
        let (goal, on, firm, pace) = match at {
            Some(at) if down => {
                let mut try_again = |first: bool| Effort { at: 0.0, long: if first { rng.range(2.0, 3.4) } else { rng.range(1.2, 3.0) }, leg: rng.next() as usize % 2,
                    curl: if first { 1.0 } else if rng.f() < 0.25 { -0.35 } else { rng.range(0.3, 1.4) }, twist: if first { 0.0 } else { rng.range(-0.22, 0.22) } };
                if self.lain <= dt { (self.effort, self.rest) = (Some(try_again(true)), 0.0); }
                match &mut self.effort {
                    Some(e) => { e.at += dt / e.long; if e.at > 1.0 { self.effort = None; self.rest = rng.range(0.3, 1.8) / life.max(0.12); } }
                    None => { self.rest -= dt; if self.rest < 0.0 && life > 0.06 { self.effort = Some(try_again(false)); } }
                }
                let e = self.effort.unwrap_or(Effort { at: 0.0, long: 1.0, leg: 0, curl: 0.0, twist: 0.0 });
                let hard = sin(PI * e.at.powf(0.7)).max(0.0);
                let up = sits(p, w);
                let (back, left) = lies(p, w);
                let mut g = if up { seated(at, 1 - at.limb()) } else { curled_up(at, back, left, e.curl, (e.leg, hard * e.curl.max(0.0))) };
                for j in TRUNK { g[j] += v3(wave(j, 0.06), wave(j + 1, 0.07), wave(j + 2, 0.06) + e.twist * 0.5) * hard; }
                // Sitting up takes work all the time, lying only in the efforts.
                let hard = if up { hard.max(0.5) } else { hard };
                (g, hard.sqrt() * (life * 4.0).min(1.0), 0.14 + 0.36 * hard * life, 1.1)
            }
            _ => {
                let mut g = fold.unwrap_or([V3::ZERO; JOINTS]);
                for j in TRUNK { g[j] *= 1.0 + wave(j, 0.16); g[j].x += 0.03 * breath; }
                (g, if fold.is_some() && !down { 0.62 } else { 0.0 }, 1.0, 3.0)
            }
        };
        self.firm += (firm - self.firm) * (dt / 0.12).min(1.0);
        for j in TRUNK.into_iter().chain(LEGS) {
            let to = if j >= 13 && !down { if slides { 0.85 } else { 0.0 } } else { on };
            if self.share[j] < 0.01 && to > 0.0 { self.c[j] = w.joints[p.joint[j] as usize].c; }
            self.share[j] += (to - self.share[j]) * (dt / if down { 0.25 } else { 0.18 }).min(1.0);
            let m = &mut p.muscles[j];
            m.stiff = V3::splat(1.0 + (self.firm - 1.0) * self.share[j]);
            if self.share[j] < 0.01 { m.over_w = V3::ZERO; self.share[j] = 0.0; continue; }
            if slides && !down && j >= 13 {
                let c = w.joints[p.joint[j] as usize].c;
                self.c[j] = c + v3(match j { 13 | 17 => -0.30, 14 | 18 => 0.0, _ => -0.18 }, 0.0, 0.0);
                m.over = self.c[j];
                m.over_w = V3::splat(self.share[j]);
                continue;
            }
            self.c[j] += (goal[j] - self.c[j]).clamp(V3::splat(-pace * dt), V3::splat(pace * dt));
            m.over = self.c[j];
            m.over_w = V3::splat(self.share[j]);
        }
    }
}
