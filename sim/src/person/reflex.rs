//! Where a bullet struck, as the body sees it, and how the body bends round that place: at once and unasked, then to
//! spare it. The numbers come from `docs/hits-evidence.md`.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part { Head, Neck, Chest, Belly, Hip, Shoulder, Arm, Hand, Thigh, Shin, Foot }

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub part: Part,
    /// From 1, the left edge of the trunk or a left limb, to -1, the right.
    pub side: f64,
    /// 1 where the front was struck, -1 the back.
    pub front: f64,
    /// Struck where bone or bowel is, so that the leg or the trunk will not bear weight.
    pub deep: bool,
}

impl Place {
    /// `at` and `n` are the hole and its outward normal in the segment's own axes.
    pub fn new(p: &Person, seg: usize, at: V3, n: V3, deep: bool) -> Self {
        let along = |s: usize| { let a = p.def.tip(s) - p.def.joint(s); (at.dot(a) / a.length_squared()).clamp(0.0, 1.0) };
        let part = match seg {
            PELVIS => if at.y > 0.09 { Part::Belly } else { Part::Hip },
            1 => Part::Belly,
            // Under the collarbone, beside the joint, it is the arm that suffers.
            CHEST if [7, 11].iter().any(|&s| { let d = at - (p.def.joint(s) - p.def.joint(CHEST)); d.x.hypot(d.y) < 0.115 }) => Part::Shoulder,
            2 | CHEST => Part::Chest,
            4 => Part::Neck,
            HEAD => Part::Head,
            6 | 10 => Part::Shoulder,
            7 | 11 => if along(seg) < 0.25 { Part::Shoulder } else { Part::Arm },
            8 | 12 => Part::Arm,
            HAND_L | HAND_R => Part::Hand,
            14 | 18 => if along(seg) < 0.15 { Part::Hip } else { Part::Thigh },
            15 | 19 => Part::Shin,
            _ => Part::Foot,
        };
        let side = match seg { 0..=5 => (at.x / 0.12).clamp(-1.0, 1.0), 6..=9 | 14..=17 => 1.0, _ => -1.0 };
        Place { part, side, front: if n.z < -0.25 { -1.0 } else if n.z > 0.25 { 1.0 } else { n.z * 4.0 }, deep }
    }

    /// 0 for the left limb, 1 for the right.
    pub fn limb(&self) -> usize { (self.side < 0.0) as usize }
    pub fn on_arm(&self) -> bool { matches!(self.part, Part::Arm | Part::Hand | Part::Shoulder) }
    pub fn on_leg(&self) -> bool { matches!(self.part, Part::Thigh | Part::Shin | Part::Foot) }
}

/// Joint offsets, put in as degrees.
#[derive(Clone, Copy, Debug)]
pub struct Bow(pub [V3; JOINTS]);

impl Bow {
    pub fn trunk(&mut self, flex: [f64; 3], side: f64, turn: f64) -> &mut Self {
        for (j, (f, k)) in flex.iter().zip([0.4, 0.35, 0.25]).enumerate() { self.0[j] += v3(*f, side * k, turn * k) * RAD; }
        self
    }
    pub fn neck(&mut self, flex: f64, side: f64, turn: f64) -> &mut Self {
        for (j, k) in [(3, 0.6), (4, 0.4)] { self.0[j] += v3(flex, side, turn) * k * RAD; }
        self
    }
    /// Shoulder up and forward, upper arm forward and out, elbow.
    pub fn arm(&mut self, i: usize, girdle: [f64; 2], upper: [f64; 2], elbow: f64) -> &mut Self {
        let j = 5 + 4 * i;
        self.0[j] += v3(girdle[0], girdle[1], 0.0) * RAD;
        self.0[j + 1] += v3(upper[0], upper[1], 0.0) * RAD;
        self.0[j + 2].x += elbow * RAD;
        self.0[j + 3].x += 0.25 * elbow * RAD;
        self
    }
    /// The same as `leg` for hip and knee, in place of what was there.
    pub fn leg_to(&mut self, i: usize, hip: f64, knee: f64) -> &mut Self {
        for (j, x) in [(13, hip), (14, knee)] { self.0[j + 4 * i].x = x * RAD; }
        self
    }
    pub fn leg(&mut self, i: usize, hip: f64, knee: f64, ankle: f64) -> &mut Self {
        let j = 13 + 4 * i;
        self.0[j].x += hip * RAD;
        self.0[j + 1].x += knee * RAD;
        self.0[j + 2].x += ankle * RAD;
        self
    }
    /// Hips and ankles that push the weight off the feet, `left` and `back` in degrees.
    fn topple(&mut self, left: f64, back: f64) -> &mut Self {
        for (j, s) in [(13, -1.0), (17, 1.0)] { self.0[j].y += s * left * RAD; self.0[j + 2].x -= back * RAD; }
        self
    }
    /// How deep the trunk bends, how far it goes to the side and how far it turns have little to do with one another.
    fn vary(&mut self, rng: &mut Rng, flex: [f64; 2], side: [f64; 2], turn: [f64; 2]) -> &mut Self {
        let k = v3(rng.range(flex[0], flex[1]), rng.range(side[0], side[1]), rng.range(turn[0], turn[1]));
        for b in &mut self.0[..5] { *b *= k; }
        self
    }
    /// No two arms are caught in the same place by a fright: one flies up, the other hardly stirs or goes out for balance.
    fn uneven(&mut self, rng: &mut Rng, out: [f64; 2]) -> &mut Self {
        for i in 0..2 {
            let k = rng.range(0.0, 1.2);
            for j in 5 + 4 * i..9 + 4 * i { self.0[j] *= k; }
            self.arm(i, [0.0; 2], [rng.range(-20.0, 18.0), rng.range(out[0], out[1])], rng.range(-8.0, 12.0));
        }
        self
    }
    fn scale(&mut self, rng: &mut Rng, by: f64) -> Self { for b in &mut self.0 { *b *= v3(rng.range(1.0 - by, 1.0 + by), rng.range(1.0 - by, 1.0 + by), rng.range(1.0 - by, 1.0 + by)); } *self }
}

const RAD: f64 = PI / 180.0;

/// How much later than the neck each joint's muscles fire in a startle: the signal runs down the body.
pub const LATE: [f64; JOINTS] = [0.018, 0.014, 0.010, 0.0, 0.0, 0.010, 0.014, 0.022, 0.040, 0.010, 0.014, 0.022, 0.040, 0.038, 0.044, 0.050, 0.055, 0.038, 0.044, 0.050, 0.055];

/// What a loud bang does to anyone.
pub fn startle(rng: &mut Rng) -> [V3; JOINTS] {
    let mut b = Bow([V3::ZERO; JOINTS]);
    b.trunk([6.0, 6.0, 6.0], 0.0, 0.0).neck(22.0, 0.0, 0.0);
    // Not everyone's knees give.
    let legs = if rng.f() < 0.45 { 1.0 } else { 0.25 };
    for i in 0..2 { b.arm(i, [26.0, 8.0], [0.0, 8.0], 44.0).leg(i, 12.0 * legs, 22.0 * legs, 9.0 * legs); }
    b.uneven(rng, [-6.0, 26.0]).scale(rng, 0.25).0
}

/// How the body snatches the struck place away and closes round it before its owner knows of it.
pub fn burst(at: &Place, rng: &mut Rng) -> [V3; JOINTS] {
    let mut b = Bow([V3::ZERO; JOINTS]);
    let (s, f, i) = (at.side, at.front, at.limb());
    let back = f < 0.0;
    match at.part {
        Part::Head => {
            b.neck(-16.0 * f, -6.0 * s, -12.0 * s).trunk([2.0, 2.0, 2.0], 0.0, 0.0);
            for i in 0..2 { b.arm(i, [22.0, 6.0], [42.0, 6.0], 80.0).leg(i, 8.0, 16.0, 6.0); }
        }
        Part::Neck => {
            b.neck(if back { -14.0 } else { 14.0 }, 14.0 * s, 0.0).trunk([3.0, 3.0, 4.0], 4.0 * s, 0.0);
            for i in 0..2 { b.arm(i, [28.0, 6.0], [38.0, 0.0], 85.0).leg(i, 8.0, 16.0, 6.0); }
        }
        Part::Chest if back => {
            b.trunk([-6.0, -6.0, -6.0], 5.0 * s, 0.0).neck(-16.0, 0.0, 0.0);
            for i in 0..2 { b.arm(i, [12.0, -16.0], [-32.0, 14.0], 60.0).leg(i, -5.0, 14.0, 2.0); }
        }
        Part::Chest => {
            b.trunk([7.0, 8.0, 8.0], 13.0 * s, 4.0 * s).neck(16.0, 5.0 * s, 0.0);
            for i in 0..2 { let k = if (i == 0) == (s > 0.0) { 1.0 } else { 0.7 }; b.arm(i, [18.0 * k, 14.0 * k], [4.0 * k, -8.0], 66.0 * k).leg(i, 10.0, 16.0, 6.0); }
        }
        Part::Belly if back => {
            b.trunk([-9.0, -6.0, -3.0], 11.0 * s, 0.0).neck(-14.0, 0.0, 0.0);
            for i in 0..2 { b.arm(i, [10.0, -10.0], [-28.0, 8.0], 52.0).leg(i, -9.0, 12.0, 2.0); }
        }
        Part::Belly => {
            b.trunk([16.0, 11.0, 6.0], 7.0 * s, 0.0).neck(10.0, 0.0, 0.0);
            for i in 0..2 { b.arm(i, [8.0, 10.0], [-4.0, -6.0], 36.0).leg(i, 24.0, 22.0, 6.0); }
        }
        Part::Hip => {
            b.trunk([9.0 * f.max(-0.5), 6.0 * f.max(-0.5), 4.0], 14.0 * s, 0.0).neck(8.0, 0.0, 0.0).leg(i, 26.0, 38.0, 10.0).leg(1 - i, 4.0, 10.0, 4.0);
            for i in 0..2 { b.arm(i, [10.0, 4.0], [-4.0, 14.0], 26.0); }
        }
        Part::Shoulder | Part::Arm | Part::Hand => {
            let hand = if at.part == Part::Hand { 1.0 } else { 0.0 };
            // The struck shoulder goes back and takes the chest round with it, before anything bends.
            b.trunk([8.0, 9.0, 8.0], 18.0 * s, 26.0 * s * if back { -1.0 } else { 1.0 }).neck(14.0, 10.0 * s, -8.0 * s)
                .arm(i, [18.0, -12.0 * f], [-22.0 - 10.0 * hand, -10.0], 62.0 + 25.0 * hand).arm(1 - i, [10.0, 6.0], [4.0, -4.0], 52.0);
            for i in 0..2 { b.leg(i, 6.0, 12.0, 0.0); }
            if at.part == Part::Shoulder { b.topple(27.0 * s, 9.0 * f); }
        }
        Part::Thigh | Part::Shin | Part::Foot => {
            let low = if at.part == Part::Thigh { 0.0 } else { 1.0 };
            b.trunk([9.0, 7.0, 4.0], 7.0 * s, 0.0).neck(9.0, 0.0, 0.0).leg(i, 32.0, 50.0 + 12.0 * low, 12.0 + 6.0 * low).leg(1 - i, 3.0, 6.0, 2.0);
            for i in 0..2 { b.arm(i, [10.0, 4.0], [-4.0, 20.0], 22.0); }
        }
    }
    if at.on_arm() { b.vary(rng, [0.5, 1.6], [0.3, 1.4], [0.7, 1.7]).uneven(rng, [-16.0, 8.0]); } else { b.vary(rng, [0.6, 1.3], [0.5, 1.4], [0.4, 1.4]).uneven(rng, [-6.0, 26.0]); }
    b.scale(rng, 0.25).0
}

/// How the trunk is carried afterwards to spare the wound, and how far the knees give, 0 to 1.
pub fn nurse(at: &Place, rng: &mut Rng) -> ([V3; JOINTS], f64) {
    let mut b = Bow([V3::ZERO; JOINTS]);
    let (s, back) = (at.side, at.front < 0.0);
    let low = match at.part {
        Part::Head => { b.trunk([5.0, 5.0, 5.0], 0.0, 0.0).neck(18.0, 0.0, 0.0); 0.10 }
        Part::Neck => { b.trunk([5.0, 5.0, 6.0], 5.0 * s, 0.0).neck(10.0, 10.0 * s, 0.0); 0.12 }
        Part::Chest if back => { b.trunk([-3.0, -2.0, 2.0], 8.0 * s, 0.0).neck(6.0, 0.0, 0.0); 0.12 }
        Part::Chest => { b.trunk([8.0, 8.0, 8.0], 13.0 * s, 0.0).neck(12.0, 0.0, 0.0); 0.12 }
        Part::Belly if back => { b.trunk([-3.0, 1.0, 3.0], 14.0 * s, 0.0).neck(4.0, 0.0, 0.0); 0.15 }
        Part::Belly => { b.trunk([20.0, 13.0, 8.0], 6.0 * s, 0.0).neck(8.0, 0.0, 0.0); 0.28 }
        Part::Hip => { b.trunk([14.0, 8.0, 5.0], 10.0 * s, 0.0).neck(6.0, 0.0, 0.0); 0.18 }
        Part::Shoulder => { b.trunk([15.0, 14.0, 12.0], 20.0 * s, 14.0 * s).neck(14.0, 10.0 * s, 0.0); 0.16 }
        Part::Arm => { b.trunk([5.0, 5.0, 6.0], 9.0 * s, 6.0 * s).neck(10.0, 6.0 * s, 0.0); 0.08 }
        Part::Hand => { b.trunk([8.0, 8.0, 8.0], 4.0 * s, 0.0).neck(14.0, 0.0, 0.0); 0.12 }
        Part::Thigh => { b.trunk([18.0, 10.0, 6.0], 8.0 * s, 0.0).neck(6.0, 0.0, 0.0); 0.20 }
        Part::Shin | Part::Foot => { b.trunk([20.0, 11.0, 6.0], 6.0 * s, 0.0).neck(6.0, 0.0, 0.0); 0.24 }
    };
    // Some double up over it, some hardly bend.
    let flex = if at.on_arm() { [0.55, 1.3] } else { [0.6, 1.3] };
    (b.vary(rng, flex, [0.5, 1.4], [0.2, 1.6]).scale(rng, 0.2).0, low * rng.range(0.7, 1.3))
}

/// The trunk of someone who makes themselves small.
pub fn cower(fear: f64) -> [V3; JOINTS] {
    let mut b = Bow([V3::ZERO; JOINTS]);
    let k = 0.35 + 0.65 * fear;
    b.trunk([27.0 * k, 20.0 * k, 14.0 * k], 0.0, 0.0);
    b.0
}
