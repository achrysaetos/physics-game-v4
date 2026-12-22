//! What a bullet does inside a person, one body segment at a time: which tissue it crosses, what it
//! breaks, how fast that bleeds and which muscles stop working. Clinical on purpose. The mark on
//! the skin is an ordinary `Scar`.
//!
//! Coordinates inside a segment are the contract's: origin at its joint, axes aligned with the world
//! in the rest pose, +X to the person's left, +Y up, +Z ahead.
use crate::bullet::Bullet;
use crate::hit::{finish, ricochet, shed, Hit, Line, Outcome, Probe, Response};
use crate::m;
use crate::material::{Medium, MUSCLE};
use crate::penetrate::march;
use crate::rng::Rng;
use glam::{DQuat, DVec3};

/// Order of the 22 segments in the contract.
pub mod seg {
    pub const PELVIS: usize = 0;
    pub const ABDOMEN: usize = 1;
    pub const THORAX: usize = 2;
    pub const CHEST: usize = 3;
    pub const NECK: usize = 4;
    pub const HEAD: usize = 5;
    /// Left arm from the collar bone, then the right one.
    pub const ARM: [usize; 2] = [6, 10];
    /// Left leg from the thigh, then the right one.
    pub const LEG: [usize; 2] = [14, 18];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tissue {
    Skin, Fat, Muscle, Cortex, Marrow, Rib, Lung, Heart, Liver, Kidney, Gut, Brain, Air,
}

impl Tissue {
    /// Muscle matches 10 % gelatin. The rest scale from tabulated density and strength and are plausible, not fitted.
    pub const fn medium(self) -> Medium {
        const fn t(density: f64, strength: f64, inertia: f64, yaw: f64) -> Medium {
            Medium { density, strength, inertia, yaw }
        }
        match self {
            Tissue::Skin => t(1100.0, 9.0e6, 0.12, 1.0),
            Tissue::Fat => t(920.0, 1.8e6, 0.09, 1.0),
            Tissue::Muscle | Tissue::Heart => MUSCLE,
            Tissue::Cortex => t(1900.0, 110e6, 0.30, 0.6),
            Tissue::Marrow => t(1100.0, 12e6, 0.15, 0.8),
            Tissue::Rib => t(1400.0, 45e6, 0.25, 0.6),
            Tissue::Lung => t(300.0, 0.6e6, 0.09, 1.0),
            Tissue::Liver => t(1060.0, 1.7e6, 0.09, 1.0),
            Tissue::Kidney => t(1050.0, 1.9e6, 0.09, 1.0),
            Tissue::Gut => t(1000.0, 1.5e6, 0.09, 1.0),
            Tissue::Brain => t(1040.0, 0.8e6, 0.09, 1.0),
            Tissue::Air => t(1.2, 1.0e3, 0.2, 1.0),
        }
    }
    pub fn is_bone(self) -> bool {
        matches!(self, Tissue::Cortex | Tissue::Marrow | Tissue::Rib)
    }
}

/// Energy per area at which a blunt nose gets through skin, J/m^2. Gives 50 m/s for a 9 mm bullet.
const SKIN_GIVES: f64 = 157e3;
const SKIN: f64 = 2.0e-3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bone {
    Humerus, Radius, Ulna, HandBones, Femur, Tibia, Fibula, FootBones, Collar, Shoulderblade, Breastbone, Ribs, Spine, HipBone, Skull, Face,
}

impl Bone {
    /// Does the body stand or hold on this bone? A break then folds the segment.
    pub fn bears(self) -> bool {
        matches!(self, Bone::Humerus | Bone::Radius | Bone::Ulna | Bone::Femur | Bone::Tibia | Bone::HipBone | Bone::Spine)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vital {
    Airway,
    /// True for the left one.
    Lung(bool),
    Heart,
    Brain,
    /// Everything below goes limp. True when the arms go too.
    Cord { arms: bool },
}

/// Which of the joint's three coordinates a muscle drives. `Grip` closes the fingers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Flex,
    Side,
    Twist,
    Grip,
}

/// A muscle group that got weaker. Multiply its peak torque by `(1 - loss) * (1 - shock * e^(-t/30 s))`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    /// Segment whose joint to its parent the muscle moves.
    pub joint: usize,
    pub axis: Axis,
    /// +1 or -1, the direction of the anatomical coordinate it pulls toward.
    pub toward: f64,
    /// Cut fibre or nerve, permanent.
    pub loss: f64,
    /// Stunned for a while.
    pub shock: f64,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bleeding {
    #[default]
    None = 0,
    /// Oozes, under 30 ml/min.
    Slight = 1,
    /// Steady, up to 150 ml/min.
    Steady = 2,
    /// Up to 600 ml/min.
    Heavy = 3,
    /// A main vessel.
    Critical = 4,
}

/// One tissue along the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub tissue: Tissue,
    pub from: f64,
    pub to: f64,
    /// J left here.
    pub energy: f64,
    /// Mean width of the bullet across its path here.
    pub width: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub bone: Bone,
    pub broken: bool,
    /// Distance along the track.
    pub at: f64,
    pub energy: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wound {
    pub segment: usize,
    pub depth: f64,
    /// It left this segment. The bullet may still go on into the next one.
    pub left: bool,
    pub energy: f64,
    pub track: Vec<Span>,
    pub bones: Vec<Struck>,
    pub vitals: Vec<Vital>,
    pub effects: Vec<Effect>,
    pub bleeding: Bleeding,
    /// Total ml/min, and the part of it that shows at the skin.
    pub flow: f64,
    pub flow_out: f64,
    /// Radii of the holes in the skin, m. Zero where there is none.
    pub entry: f64,
    pub exit: f64,
    /// Fine spray for a few milliseconds, 0..1.
    pub spray: f64,
    /// Breath knocked out, 0..1.
    pub winded: f64,
    pub pain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Rod { a: DVec3, b: DVec3, r: f64 },
    Egg { c: DVec3, half: DVec3 },
}

impl Shape {
    /// Stretch of a ray inside.
    fn span(&self, o: DVec3, d: DVec3) -> Option<(f64, f64)> {
        let ball = |o: DVec3, d: DVec3, r: f64| {
            let (a, b, c) = (d.length_squared(), o.dot(d), o.length_squared() - r * r);
            let h = b * b - a * c;
            (h > 0.0).then(|| ((-b - m::sqrt(h)) / a, (-b + m::sqrt(h)) / a))
        };
        match *self {
            Shape::Egg { c, half } => ball((o - c) / half, d / half, 1.0),
            Shape::Rod { a, b, r } => {
                let axis = b - a;
                let l2 = axis.length_squared();
                let mut got: Option<(f64, f64)> = None;
                let mut add = |s: Option<(f64, f64)>| {
                    if let Some((x, y)) = s.filter(|s| s.0 < s.1) {
                        got = Some(got.map_or((x, y), |g| (g.0.min(x), g.1.max(y))));
                    }
                };
                add(ball(o - a, d, r));
                add(ball(o - b, d, r));
                if l2 > 1e-12 {
                    let (od, oo) = (axis.dot(d) / l2, axis.dot(o - a) / l2);
                    let (p, q) = (o - a - axis * oo, d - axis * od);
                    let slab = if od.abs() < 1e-9 {
                        if (0.0..=1.0).contains(&oo) { (f64::NEG_INFINITY, f64::INFINITY) } else { (1.0, 0.0) }
                    } else {
                        let (x, y) = (-oo / od, (1.0 - oo) / od);
                        (x.min(y), x.max(y))
                    };
                    let tube = if q.length_squared() < 1e-12 { (p.length() < r).then_some((-1e9, 1e9)) } else { ball(p, q, r) };
                    add(tube.map(|t| (t.0.max(slab.0), t.1.min(slab.1))));
                }
                got
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct BonePart {
    bone: Bone,
    shape: Shape,
    /// Wall thickness. The core inside is marrow, or brain in the skull.
    wall: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Duct {
    /// ml/min when opened.
    Vessel(f64),
    /// Muscles it feeds: joint, axis, direction, share lost.
    Nerve(&'static [(Joint, Axis, f64, f64)]),
    Airway,
    Cord { arms: bool },
}

/// Joints named relative to the segment, so left and right share one table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joint {
    Own,
    Next,
    Next2,
    /// Thigh or upper arm on the side of the track.
    Hip,
    Shoulder,
    Above,
}

#[derive(Clone, Debug, PartialEq)]
struct Cable {
    a: DVec3,
    b: DVec3,
    r: f64,
    what: Duct,
}

/// A belly of muscle on one side of the segment's middle line.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Belly {
    toward: DVec3,
    joint: Joint,
    axis: Axis,
    sign: f64,
    share: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Segment {
    axis: (DVec3, DVec3),
    /// Mean distance from the middle line to the skin.
    girth: f64,
    fat: f64,
    /// Fill of the trunk or skull inside its wall, and how thick the wall is.
    hollow: Option<(Tissue, f64)>,
    ribs: bool,
    organs: Vec<(Shape, Tissue)>,
    bones: Vec<BonePart>,
    cables: Vec<Cable>,
    bellies: Vec<Belly>,
}

/// The inside of one person. Build it once from the joints and hulls of `spec/people/<id>.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Anatomy {
    segments: Vec<Segment>,
}

/// Where in the body the bullet is, and how that segment sits in the world.
#[derive(Clone, Copy)]
pub struct Site<'a> {
    pub anatomy: &'a Anatomy,
    pub segment: usize,
    /// Segment frame to world.
    pub pos: DVec3,
    pub rot: DQuat,
    /// It came from the neighbouring segment, so there is no skin here.
    pub from_inside: bool,
    /// The far face borders another segment, so there is no skin there either.
    pub to_inside: bool,
}

impl Anatomy {
    /// `joint` and `tip` in rest-pose world coordinates in contract order. `box_of` is the lowest and
    /// highest corner of each segment's hull, relative to its joint.
    pub fn new(joint: &[DVec3; 22], tip: &[DVec3; 22], box_of: &[(DVec3, DVec3); 22]) -> Anatomy {
        let mut segments = vec![Segment::default(); 22];
        for (s, out) in segments.iter_mut().enumerate() {
            let t = tip[s] - joint[s];
            let (lo, hi) = box_of[s];
            *out = match s {
                0..=5 => trunk(s, t, lo, hi),
                _ => limb((s - 6) % 4, s >= 14, if (6..10).contains(&s) || (14..18).contains(&s) { 1.0 } else { -1.0 }, t, lo, hi),
            };
        }
        Anatomy { segments }
    }

    /// An 82 kg, 1.80 m adult, for tests and for bodies without art.
    pub fn standard() -> Anatomy {
        let v = DVec3::new;
        let mut joint = [DVec3::ZERO; 22];
        let mut tip = [DVec3::ZERO; 22];
        let mut boxes = [(DVec3::ZERO, DVec3::ZERO); 22];
        let mid = [
            (v(0.0, 0.94, 0.0), v(0.17, 0.10, 0.115)),
            (v(0.0, 1.035, -0.025), v(0.145, 0.08, 0.105)),
            (v(0.0, 1.175, -0.03), v(0.155, 0.08, 0.115)),
            (v(0.0, 1.325, -0.045), v(0.150, 0.10, 0.110)),
            (v(0.0, 1.508, -0.03), v(0.058, 0.06, 0.060)),
            (v(0.0, 1.625, 0.0), v(0.075, 0.12, 0.098)),
        ];
        for (i, (j, h)) in mid.into_iter().enumerate() {
            joint[i] = j;
            tip[i] = if i < 5 { mid[i + 1].0 } else { v(0.0, 1.80, 0.0) };
            let c = (tip[i] - j) * 0.5;
            boxes[i] = (v(-h.x, c.y - h.y, -j.z - h.z), v(h.x, c.y + h.y, -j.z + h.z));
        }
        for (base, x) in [(0, 1.0), (4, -1.0)] {
            let arm = [v(0.022 * x, 1.474, 0.03), v(0.178 * x, 1.462, -0.025), v(0.397 * x, 1.243, -0.025), v(0.584 * x, 1.056, -0.015), v(0.68 * x, 0.96, 0.0)];
            let leg = [v(0.086 * x, 0.94, 0.0), v(0.086 * x, 0.51, 0.0), v(0.086 * x, 0.077, -0.02), v(0.094 * x, 0.02, 0.115), v(0.094 * x, 0.02, 0.18)];
            for i in 0..4 {
                for (from, p, r) in [(6, arm, [0.045, 0.050, 0.040, 0.035]), (14, leg, [0.078, 0.055, 0.045, 0.03])] {
                    let s = from + base + i;
                    joint[s] = p[i];
                    tip[s] = p[i + 1];
                    let t = tip[s] - joint[s];
                    boxes[s] = (t.min(DVec3::ZERO) - DVec3::splat(r[i]), t.max(DVec3::ZERO) + DVec3::splat(r[i]));
                }
            }
        }
        Anatomy::new(&joint, &tip, &boxes)
    }
}

const F: Axis = Axis::Flex;
const S: Axis = Axis::Side;

fn limb(part: usize, leg: bool, side: f64, t: DVec3, lo: DVec3, hi: DVec3) -> Segment {
    let u = t.normalize_or(DVec3::NEG_Y);
    let ahead = (DVec3::Z - u * u.z).normalize_or(DVec3::Y);
    let across = u.cross(ahead);
    // Toward the middle of the body.
    let inner = if across.x * side < 0.0 { across } else { -across };
    let spread = (hi - lo) * 0.5;
    let girth = {
        let k = |e: DVec3| e.abs().dot(spread) - 0.5 * e.dot(t).abs();
        (0.5 * (k(ahead) + k(inner))).clamp(0.018, 0.12)
    };
    let rod = |from: f64, to: f64, off: DVec3, r: f64| Shape::Rod { a: t * from + off, b: t * to + off, r };
    let bone = |bone, shape, wall| BonePart { bone, shape, wall };
    let cable = |from: f64, to: f64, off: DVec3, r: f64, what| Cable { a: t * from + off, b: t * to + off, r, what };
    let belly = |toward: DVec3, joint, axis, sign, share| Belly { toward: toward.normalize(), joint, axis, sign, share };
    let mut g = Segment { axis: (DVec3::ZERO, t), girth, fat: 0.006, ..Default::default() };
    use Joint::*;
    match (leg, part) {
        (false, 0) => {
            g.bones = vec![
                bone(Bone::Collar, rod(0.05, 0.95, ahead * 0.012, 0.0065), 0.0025),
                bone(Bone::Shoulderblade, Shape::Egg { c: t * 0.72 - DVec3::Z * 0.035 - DVec3::Y * 0.06, half: DVec3::new(0.045, 0.075, 0.006) }, 0.002),
            ];
            g.cables = vec![
                cable(0.35, 1.0, -DVec3::Y * 0.022, 0.0045, Duct::Vessel(900.0)),
                cable(0.45, 1.0, -DVec3::Y * 0.030, 0.006, Duct::Nerve(&[(Next, S, 1.0, 0.8), (Next2, F, 1.0, 0.8), (Next2, F, -1.0, 0.8), (Next, F, 1.0, 0.6)])),
            ];
            g.bellies = vec![belly(DVec3::Y, Next, S, 1.0, 0.8), belly(DVec3::Z, Next, F, 1.0, 0.7), belly(DVec3::NEG_Z, Next, F, -1.0, 0.7), belly(DVec3::Y, Own, S, 1.0, 0.7)];
        }
        (false, 1) => {
            g.bones = vec![bone(Bone::Humerus, rod(0.0, 1.0, DVec3::ZERO, 0.0115), 0.0045)];
            g.cables = vec![
                cable(0.0, 1.0, inner * 0.55 * girth, 0.0025, Duct::Vessel(350.0)),
                cable(0.0, 1.0, inner * 0.60 * girth, 0.005, Duct::Nerve(&[(Next2, F, 1.0, 0.8), (Next2, Axis::Grip, 1.0, 0.8)])),
                cable(0.35, 0.8, -ahead * 0.35 * girth - inner * 0.2 * girth, 0.0035, Duct::Nerve(&[(Next2, F, -1.0, 0.9), (Next2, Axis::Grip, 1.0, 0.2)])),
            ];
            g.bellies = vec![belly(ahead, Next, F, 1.0, 1.0), belly(-ahead, Next, F, -1.0, 1.0), belly(-inner, Own, S, 1.0, 0.5)];
        }
        (false, 2) => {
            g.bones = vec![bone(Bone::Radius, rod(0.02, 0.98, ahead * 0.012, 0.0075), 0.003), bone(Bone::Ulna, rod(0.0, 0.96, -ahead * 0.012, 0.0070), 0.003)];
            g.cables = vec![
                cable(0.0, 1.0, inner * 0.4 * girth + ahead * 0.4 * girth, 0.0016, Duct::Vessel(120.0)),
                cable(0.0, 1.0, inner * 0.4 * girth - ahead * 0.4 * girth, 0.0016, Duct::Vessel(120.0)),
                cable(0.0, 1.0, inner * 0.35 * girth, 0.0035, Duct::Nerve(&[(Next, F, 1.0, 0.5), (Next, Axis::Grip, 1.0, 0.7)])),
            ];
            g.bellies = vec![belly(inner, Next, Axis::Grip, 1.0, 1.0), belly(inner, Next, F, 1.0, 0.9), belly(-inner, Next, F, -1.0, 1.0), belly(ahead, Own, F, 1.0, 0.3)];
        }
        (false, _) => {
            g.bones = (0..4).map(|i| bone(Bone::HandBones, rod(0.12, 0.62, ahead * ((i as f64 - 1.5) * 0.017), 0.0042), 0.0015)).collect();
            g.cables = vec![cable(0.2, 0.6, inner * 0.3 * girth, 0.001, Duct::Vessel(50.0))];
            g.bellies = vec![belly(inner, Own, Axis::Grip, 1.0, 1.0), belly(-inner, Own, Axis::Grip, 1.0, 0.4)];
            g.fat = 0.002;
        }
        (true, 0) => {
            g.fat = 0.009;
            g.bones = vec![bone(Bone::Femur, rod(0.03, 1.0, DVec3::ZERO, 0.0140), 0.0060)];
            let slant = |from: f64, to: f64, p: DVec3, q: DVec3, r, what| Cable { a: t * from + p, b: t * to + q, r, what };
            g.cables = vec![
                slant(0.0, 1.0, ahead * 0.55 * girth + inner * 0.25 * girth, -ahead * 0.30 * girth + inner * 0.15 * girth, 0.0042, Duct::Vessel(1000.0)),
                slant(0.0, 1.0, -ahead * 0.35 * girth, -ahead * 0.40 * girth, 0.0065, Duct::Nerve(&[(Next, F, 1.0, 0.8), (Next2, F, -1.0, 0.9), (Next2, F, 1.0, 0.9)])),
                slant(0.0, 0.25, ahead * 0.55 * girth, ahead * 0.5 * girth, 0.004, Duct::Nerve(&[(Next, F, -1.0, 0.85)])),
            ];
            g.bellies = vec![belly(ahead, Next, F, -1.0, 1.0), belly(-ahead, Next, F, 1.0, 1.0), belly(-ahead, Own, F, -1.0, 0.5), belly(inner, Own, S, -1.0, 1.0), belly(ahead, Own, F, 1.0, 0.25)];
        }
        (true, 1) => {
            let shin = ahead * 0.35 * girth + inner * 0.2 * girth;
            g.bones = vec![bone(Bone::Tibia, rod(0.0, 1.0, shin, 0.0120), 0.0050), bone(Bone::Fibula, rod(0.05, 1.0, -inner * 0.45 * girth - ahead * 0.05 * girth, 0.0058), 0.0025)];
            g.cables = vec![
                cable(0.0, 1.0, -ahead * 0.15 * girth, 0.0022, Duct::Vessel(250.0)),
                cable(0.0, 1.0, -ahead * 0.20 * girth, 0.0035, Duct::Nerve(&[(Next, F, -1.0, 0.8), (Next2, F, 1.0, 0.8)])),
                cable(0.02, 0.35, -inner * 0.62 * girth, 0.0030, Duct::Nerve(&[(Next, F, 1.0, 0.9)])),
            ];
            g.bellies = vec![belly(-ahead, Next, F, -1.0, 1.0), belly(ahead - inner, Next, F, 1.0, 1.0)];
        }
        (true, 2) => {
            g.fat = 0.003;
            let heel = DVec3::new(0.0, -0.03, -0.035);
            g.bones = vec![bone(Bone::FootBones, Shape::Rod { a: DVec3::ZERO, b: heel, r: 0.02 }, 0.002), bone(Bone::FootBones, rod(0.15, 0.95, DVec3::ZERO, 0.017), 0.002)];
            g.cables = vec![cable(0.0, 0.9, -DVec3::Y * 0.018, 0.0012, Duct::Vessel(60.0))];
            g.bellies = vec![belly(DVec3::NEG_Y, Next, F, 1.0, 0.8)];
        }
        (true, _) => {
            g.fat = 0.002;
            g.bones = vec![bone(Bone::FootBones, rod(0.0, 0.9, DVec3::ZERO, 0.010), 0.0015)];
            g.bellies = vec![belly(DVec3::NEG_Y, Own, F, 1.0, 1.0)];
        }
    }
    g
}

fn trunk(s: usize, t: DVec3, lo: DVec3, hi: DVec3) -> Segment {
    let v = DVec3::new;
    let c = (lo + hi) * 0.5;
    let h = (hi - lo) * 0.5;
    let up = |f: f64| m::mix(lo.y, hi.y, f);
    let ahead = |f: f64| c.z + h.z * f;
    let mut g = Segment { axis: (v(0.0, lo.y, c.z), v(0.0, hi.y, c.z)), girth: 0.5 * (h.x + h.z), fat: 0.012, ..Default::default() };
    // Bodies of the vertebrae with the cord running behind them.
    let spine = |g: &mut Segment, r: f64, arms: bool| {
        let z = ahead(-0.52);
        g.bones.push(BonePart { bone: Bone::Spine, shape: Shape::Rod { a: v(0.0, lo.y, z), b: v(0.0, hi.y, z), r }, wall: 0.0025 });
        g.cables.push(Cable { a: v(0.0, lo.y, z - r - 0.007), b: v(0.0, hi.y, z - r - 0.007), r: 0.0065, what: Duct::Cord { arms } });
    };
    let vessel = |a: DVec3, b: DVec3, r: f64, flow: f64| Cable { a, b, r, what: Duct::Vessel(flow) };
    let belly = |toward: DVec3, joint, axis, sign, share| Belly { toward, joint, axis, sign, share };
    use Joint::*;
    match s {
        seg::PELVIS => {
            g.fat = 0.018;
            g.hollow = Some((Tissue::Gut, 0.040));
            for x in [-1.0, 1.0] {
                let wing = |a: DVec3, b: DVec3, r| BonePart { bone: Bone::HipBone, shape: Shape::Rod { a, b, r }, wall: 0.0020 };
                g.bones.push(wing(v(x * 0.72 * h.x, up(0.95), ahead(0.25)), v(x * 0.55 * h.x, up(0.55), ahead(-0.35)), 0.009));
                g.bones.push(wing(v(x * 0.45 * h.x, up(0.55), ahead(-0.45)), v(x * 0.48 * h.x, up(0.30), 0.0), 0.014));
                g.cables.push(vessel(v(x * 0.02, up(1.0), ahead(-0.20)), v(x * 0.50 * h.x, up(0.15), ahead(0.45)), 0.0048, 1500.0));
            }
            g.bones.push(BonePart { bone: Bone::HipBone, shape: Shape::Rod { a: v(0.0, up(0.9), ahead(-0.6)), b: v(0.0, up(0.35), ahead(-0.7)), r: 0.022 }, wall: 0.002 });
            g.bellies = vec![belly(DVec3::NEG_Z, Hip, F, -1.0, 1.0), belly(DVec3::X, Hip, S, 1.0, 0.8), belly(DVec3::Z, Hip, F, 1.0, 0.6)];
        }
        seg::ABDOMEN => {
            g.fat = 0.020;
            g.hollow = Some((Tissue::Gut, 0.030));
            spine(&mut g, 0.021, false);
            g.organs = vec![
                (Shape::Egg { c: v(-0.45 * h.x, up(0.80), ahead(0.10)), half: v(0.45 * h.x, 0.40 * h.y, 0.60 * h.z) }, Tissue::Liver),
                (Shape::Egg { c: v(0.45 * h.x, up(0.60), ahead(-0.45)), half: v(0.028, 0.055, 0.022) }, Tissue::Kidney),
                (Shape::Egg { c: v(-0.45 * h.x, up(0.50), ahead(-0.45)), half: v(0.028, 0.055, 0.022) }, Tissue::Kidney),
            ];
            g.cables.push(vessel(v(0.008, lo.y, ahead(-0.18)), v(0.008, hi.y, ahead(-0.18)), 0.010, 5000.0));
            g.cables.push(vessel(v(-0.014, lo.y, ahead(-0.18)), v(-0.014, hi.y, ahead(-0.18)), 0.010, 2500.0));
            g.bellies = vec![belly(DVec3::Z, Own, F, 1.0, 1.0), belly(DVec3::NEG_Z, Own, F, -1.0, 1.0), belly(DVec3::X, Own, S, 1.0, 0.6), belly(DVec3::NEG_X, Own, S, -1.0, 0.6)];
        }
        seg::THORAX | seg::CHEST => {
            let low = s == seg::THORAX;
            g.hollow = Some((Tissue::Lung, if low { 0.024 } else { 0.030 }));
            g.ribs = true;
            spine(&mut g, 0.018, !low);
            g.bones.push(BonePart { bone: Bone::Breastbone, shape: Shape::Rod { a: v(-0.008, lo.y, ahead(0.86)), b: v(0.008, hi.y, ahead(if low { 0.86 } else { 0.70 })), r: 0.008 }, wall: 0.0015 });
            if low {
                g.organs = vec![
                    (Shape::Egg { c: v(0.12 * h.x, up(0.85), ahead(0.25)), half: v(0.048, 0.055, 0.038) }, Tissue::Heart),
                    (Shape::Egg { c: v(-0.35 * h.x, up(0.05), ahead(0.05)), half: v(0.55 * h.x, 0.45 * h.y, 0.65 * h.z) }, Tissue::Liver),
                ];
                g.cables.push(vessel(v(0.012, lo.y, ahead(-0.25)), v(0.012, hi.y, ahead(-0.25)), 0.011, 5000.0));
            } else {
                g.organs = vec![(Shape::Egg { c: v(0.10 * h.x, up(0.05), ahead(0.25)), half: v(0.045, 0.050, 0.038) }, Tissue::Heart)];
                g.cables.push(vessel(v(0.0, lo.y, ahead(-0.05)), v(0.0, up(0.85), ahead(0.05)), 0.013, 5000.0));
                g.cables.push(Cable { a: v(0.0, up(0.35), ahead(-0.18)), b: v(0.0, hi.y, ahead(-0.05)), r: 0.009, what: Duct::Airway });
            }
            g.bellies = vec![belly(DVec3::Z, Shoulder, F, 1.0, 0.6), belly(DVec3::Z, Shoulder, S, -1.0, 0.6), belly(DVec3::NEG_Z, Shoulder, F, -1.0, 0.7), belly(DVec3::NEG_Z, Own, F, -1.0, 0.7), belly(DVec3::Z, Own, F, 1.0, 0.3)];
        }
        seg::NECK => {
            g.fat = 0.004;
            let line = |x: f64, z: f64| (v(x, lo.y, ahead(z)), v(x, hi.y, ahead(z)));
            spine(&mut g, 0.0115, true);
            for x in [-1.0, 1.0] {
                let (a, b) = line(x * 0.42 * h.x, 0.20);
                g.cables.push(vessel(a, b, 0.0035, 900.0));
                g.cables.push(vessel(a + v(x * 0.008, 0.0, 0.0), b + v(x * 0.008, 0.0, 0.0), 0.0055, 600.0));
            }
            let (a, b) = line(0.0, 0.48);
            g.cables.push(Cable { a, b, r: 0.0100, what: Duct::Airway });
            g.bellies = vec![belly(DVec3::Z, Own, F, 1.0, 0.8), belly(DVec3::NEG_Z, Own, F, -1.0, 1.0), belly(DVec3::NEG_Z, Above, F, -1.0, 0.7), belly(DVec3::X, Own, S, 1.0, 0.7), belly(DVec3::NEG_X, Own, S, -1.0, 0.7)];
        }
        _ => {
            g.fat = 0.003;
            let brow = m::mix(lo.y, t.y.max(hi.y), 0.66);
            let half = v(0.94 * h.x, 0.36 * (hi.y - lo.y) - 0.004, 0.92 * h.z);
            g.bones.push(BonePart { bone: Bone::Skull, shape: Shape::Egg { c: v(0.0, brow, ahead(-0.04)), half }, wall: 0.0065 });
            g.bones.push(BonePart { bone: Bone::Face, shape: Shape::Egg { c: v(0.0, m::mix(lo.y, hi.y, 0.28), ahead(0.42)), half: v(0.62 * h.x, 0.055, 0.38 * h.z) }, wall: 0.0020 });
            let z = ahead(-0.35);
            g.cables.push(Cable { a: v(0.0, lo.y, z), b: v(0.0, m::mix(lo.y, hi.y, 0.32), z), r: 0.007, what: Duct::Cord { arms: true } });
            g.cables.push(Cable { a: v(0.0, lo.y, ahead(0.05)), b: v(0.0, m::mix(lo.y, hi.y, 0.25), ahead(0.10)), r: 0.011, what: Duct::Airway });
        }
    }
    g
}

/// Shortest distance between two segments, with how far along the first one it is, 0..1.
fn between(p: DVec3, q: DVec3, a: DVec3, b: DVec3) -> (f64, f64) {
    let (d1, d2, r) = (q - p, b - a, p - a);
    let (e1, e2, f) = (d1.length_squared().max(1e-18), d2.length_squared().max(1e-18), d2.dot(r));
    let (c, k) = (d1.dot(r), d1.dot(d2));
    let den = e1 * e2 - k * k;
    let mut s = if den > 1e-15 { ((k * f - c * e2) / den).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = (k * s + f) / e2;
    if !(0.0..=1.0).contains(&t) {
        t = t.clamp(0.0, 1.0);
        s = ((k * t - c) / e1).clamp(0.0, 1.0);
    }
    ((p + d1 * s - a - d2 * t).length(), s)
}

impl Segment {
    /// Tissue along the ray, as cut points and what lies between them.
    fn layers(&self, o: DVec3, d: DVec3, path: f64, skin: (bool, bool), slant: (f64, f64)) -> Vec<(f64, f64, Tissue, Option<Bone>)> {
        // Later entries win over earlier ones.
        let mut stack: Vec<(f64, f64, Tissue, Option<Bone>)> = vec![(0.0, path, Tissue::Muscle, None)];
        let from_skin = |x: f64| (x / slant.0, path - x / slant.1);
        if let Some((fill, wall)) = self.hollow {
            let (a, b) = from_skin(wall);
            let (a, b) = (if skin.0 { a } else { 0.0 }, if skin.1 { b } else { path });
            stack.push((a, b, fill, None));
            if self.ribs {
                // About half of the chest wall is rib. Which it is depends on height alone, so a
                // second shot at the same height meets the same rib.
                for (x0, on) in [(a, skin.0), (b - 0.008, skin.1)] {
                    let p = o + d * x0;
                    let slope = p.y + 0.35 * p.z.abs();
                    let ribs = slope / 0.0245;
                    if on && ribs - m::floor(ribs) < 0.47 {
                        stack.push((x0, x0 + 0.008, Tissue::Rib, Some(Bone::Ribs)));
                    }
                }
            }
        }
        if skin.0 {
            stack.push((0.0, from_skin(self.fat).0, Tissue::Fat, None));
        }
        if skin.1 {
            stack.push((from_skin(self.fat).1, path, Tissue::Fat, None));
        }
        for (shape, tissue) in &self.organs {
            if let Some((a, b)) = shape.span(o, d) {
                stack.push((a, b, *tissue, None));
            }
        }
        for c in &self.cables {
            if c.what == Duct::Airway {
                if let Some((a, b)) = (Shape::Rod { a: c.a, b: c.b, r: c.r }).span(o, d) {
                    stack.push((a, b, Tissue::Air, None));
                }
            }
        }
        for b in &self.bones {
            let Some((x, y)) = b.shape.span(o, d) else { continue };
            let core = if b.bone == Bone::Skull { Tissue::Brain } else { Tissue::Marrow };
            stack.push((x, y, Tissue::Cortex, Some(b.bone)));
            let inner = match b.shape {
                Shape::Rod { a, b: e, r } => Shape::Rod { a, b: e, r: r - b.wall },
                Shape::Egg { c, half } => Shape::Egg { c, half: (half - DVec3::splat(b.wall)).max(DVec3::splat(1e-4)) },
            };
            if let Some((x, y)) = inner.span(o, d) {
                stack.push((x, y, core, Some(b.bone)));
            }
        }
        if skin.0 {
            stack.push((0.0, from_skin(SKIN).0, Tissue::Skin, None));
        }
        if skin.1 {
            stack.push((from_skin(SKIN).1, path, Tissue::Skin, None));
        }
        let mut cuts: Vec<f64> = stack.iter().flat_map(|s| [s.0, s.1]).map(|x| x.clamp(0.0, path)).collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| *a - *b < 1e-5);
        let mut out: Vec<(f64, f64, Tissue, Option<Bone>)> = Vec::new();
        for w in cuts.windows(2) {
            let mid = 0.5 * (w[0] + w[1]);
            let top = stack.iter().rev().find(|s| s.0 <= mid && mid <= s.1).map_or((Tissue::Muscle, None), |s| (s.2, s.3));
            match out.last_mut() {
                Some(l) if (l.2, l.3) == top => l.1 = w[1],
                _ => out.push((w[0], w[1], top.0, top.1)),
            }
        }
        out
    }
}

fn joint_of(segment: usize, j: Joint, left: bool) -> Option<usize> {
    let side = !left as usize;
    let next = |n: usize| {
        let end = match segment {
            6..=9 => 9,
            10..=13 => 13,
            14..=17 => 17,
            18..=21 => 21,
            _ => 5,
        };
        (segment + n <= end).then_some(segment + n)
    };
    match j {
        Joint::Own => (segment > 0).then_some(segment),
        Joint::Next => next(1),
        Joint::Next2 => next(2),
        Joint::Hip => Some(seg::LEG[side]),
        Joint::Shoulder => Some(seg::ARM[side] + 1),
        Joint::Above => next(1),
    }
}

/// A bullet meets a person. `h` is the hit on the segment's hull with `Material::Skin`, `probe` runs
/// through that hull. The `Response` applies like any other, the `Wound` says what it did inside.
pub fn wound(bullet: &Bullet, h: &Hit, site: &Site, probe: Probe, rng: &mut Rng) -> (Response, Wound) {
    let mut h = *h;
    let line = Line::new(bullet, &mut h, probe);
    let s = &site.anatomy.segments[site.segment];
    let mut w = Wound { segment: site.segment, ..Default::default() };
    let mut b = bullet.clone();
    b.pos = h.point;
    let mut fragments = Vec::new();
    let r0 = 0.5 * b.calibre;

    if !site.from_inside {
        if line.skips(bullet, &h, rng) {
            // A graze: skin and a little fat, along a short furrow.
            let angle = ricochet(&mut b, line.dir, h.normal, m::asin(line.sin), &h, rng);
            let lost = bullet.energy() - b.energy();
            w.track.push(Span { tissue: Tissue::Skin, from: 0.0, to: 0.02, energy: lost, width: b.calibre });
            (w.energy, w.entry, w.pain, w.flow, w.flow_out, w.bleeding) = (lost, r0, 0.3, 12.0, 12.0, Bleeding::Slight);
            let r = finish(bullet, &h, &line, probe, Outcome::Ricochet { angle }, b, fragments, rng);
            return (r, w);
        }
        if bullet.energy() * line.sin < SKIN_GIVES * bullet.area() {
            let lost = bullet.energy();
            b.vel = h.normal * rng.range(0.5, 2.0);
            let r = finish(bullet, &h, &line, probe, Outcome::Dropped { depth: 0.0 }, b, fragments, rng);
            return (r, Wound { energy: lost, ..blunt(lost, site) });
        }
    }

    let back = site.rot.inverse();
    let (o, d) = (back * (h.point - site.pos), back * line.dir);
    let slant = (line.sin, line.far.normal.dot(line.dir).abs().max(0.25));
    let layers = s.layers(o, d, line.path, (!site.from_inside, !site.to_inside), slant);
    let mut depth = 0.0;
    let mut through = true;
    let last = layers.len() - 1;
    let mut shed_mass = 0.0;
    let mut shed_at = 0.0;
    for (i, &(from, to, tissue, bone)) in layers.iter().enumerate() {
        // Skin on the far side stretches and often holds a slow bullet just beneath it.
        if tissue == Tissue::Skin && i == last && i > 0 && b.energy() < SKIN_GIVES * b.area() {
            through = false;
            break;
        }
        let before = b.energy();
        let (mut wide, mut run) = (0.0, 0.0);
        let (cal, long) = (b.calibre, b.length);
        let r = march(&mut b, &tissue.medium(), to - from, None, |st| {
            wide += m::mix(cal, long.max(cal), m::sin(st.yaw).abs()) * st.dx;
            run += st.dx;
        });
        let energy = (before - b.energy()).max(0.0);
        depth = from + r.depth;
        if r.shed > 0.0 {
            shed_at = (shed_at * shed_mass + (from + r.shed_at) * r.shed) / (shed_mass + r.shed);
            shed_mass += r.shed;
        }
        w.track.push(Span { tissue, from, to: depth, energy, width: wide / run.max(1e-9) });
        if let Some(bone) = bone.filter(|_| tissue != Tissue::Brain) {
            match w.bones.iter_mut().find(|x| x.bone == bone && from - x.at < 0.06) {
                Some(x) => x.energy += energy,
                None => w.bones.push(Struck { bone, broken: false, at: from, energy }),
            }
        }
        if tissue.is_bone() {
            // Bone knocks a bullet off course and turns it over.
            b.yaw = (b.yaw + 0.25 * rng.f()).min(m::PI);
            b.yaw_rate += rng.gauss() * 900.0;
        }
        if !r.through {
            through = false;
            break;
        }
    }
    if shed_mass > 0.0 {
        shed(&b, shed_mass, h.point + line.dir * shed_at, &mut fragments, through, rng);
    }
    let outcome = if through {
        b.pos = line.out_at;
        Outcome::Through { path: line.path }
    } else {
        b.pos = h.point + line.dir * depth;
        b.vel = DVec3::ZERO;
        b.yaw_rate = 0.0;
        Outcome::Embedded { depth }
    };
    let far_width = w.track.last().map_or(0.0, |s| s.width);
    w.depth = depth;
    w.left = through;
    w.energy = w.track.iter().map(|s| s.energy).sum();
    if !site.from_inside {
        w.entry = 0.42 * bullet.calibre;
    }
    if through && !site.to_inside {
        w.exit = 0.5 * far_width * rng.range(0.8, 1.3);
    }
    s.consequences(&mut w, o, d, shed_mass, rng);
    let r = finish(bullet, &h, &line, probe, outcome, b, fragments, rng);
    (r, w)
}

/// A blow that does not break the skin, such as armour catching a bullet. `energy` is what got through to the body.
pub fn blunt(energy: f64, site: &Site) -> Wound {
    let trunk = matches!(site.segment, seg::ABDOMEN..=seg::CHEST);
    let hard = 1.0 - m::exp(-energy / 220.0);
    Wound {
        segment: site.segment,
        energy,
        winded: if trunk { hard } else { 0.0 },
        pain: (0.15 + 0.7 * hard).min(1.0),
        effects: site.anatomy.segments[site.segment]
            .bellies
            .iter()
            .filter_map(|x| Some(Effect { joint: joint_of(site.segment, x.joint, true)?, axis: x.axis, toward: x.sign, loss: 0.0, shock: 0.35 * hard * x.share }))
            .collect(),
        ..Default::default()
    }
}

impl Segment {
    fn consequences(&self, w: &mut Wound, o: DVec3, d: DVec3, shed: f64, rng: &mut Rng) {
        let end = o + d * w.depth;
        let mid = o + d * (0.5 * w.depth);
        let left = match w.segment {
            0..=5 => mid.x >= 0.0,
            _ => (6..10).contains(&w.segment) || (14..18).contains(&w.segment),
        };
        // Fragments cut far more than the bullet's own width.
        let burst = 1.0 + 750.0 * shed;
        for x in &mut w.bones {
            let (need, sure) = match x.bone {
                Bone::Femur | Bone::Tibia | Bone::HipBone | Bone::Spine => (12.0, 45.0),
                Bone::Humerus => (9.0, 32.0),
                Bone::Skull => (8.0, 25.0),
                _ => (3.0, 14.0),
            };
            x.broken = rng.chance(m::smooth(need, sure, x.energy));
        }

        // Muscle, weighed by which side of the limb the track runs through.
        let (a, e) = self.axis;
        let area = 0.35 * m::PI * self.girth * self.girth;
        let mut hurt = vec![(0.0f64, 0.0f64); self.bellies.len()];
        for s in w.track.iter().filter(|s| s.tissue == Tissue::Muscle) {
            let n = 1 + ((s.to - s.from) / 0.008) as usize;
            for i in 0..n {
                let p = o + d * m::mix(s.from, s.to, (i as f64 + 0.5) / n as f64);
                let along = ((p - a).dot(e - a) / (e - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                let side = (p - a.lerp(e, along)).normalize_or_zero();
                for (b, h) in self.bellies.iter().zip(&mut hurt) {
                    let mut toward = b.toward;
                    if toward.x.abs() > 0.9 && matches!(b.joint, Joint::Hip) && !left {
                        toward.x = -toward.x;
                    }
                    let k = side.dot(toward).max(0.0);
                    h.0 += k * k * s.width * burst * (s.to - s.from) / n as f64;
                    h.1 += k * k * s.energy / n as f64;
                }
            }
        }
        let mut add = |joint: Option<usize>, axis, toward, loss: f64, shock: f64| {
            let Some(joint) = joint.filter(|_| loss.max(shock) > 0.02) else { return };
            match w.effects.iter_mut().find(|x| x.joint == joint && x.axis == axis && x.toward == toward) {
                Some(x) => {
                    x.loss = 1.0 - (1.0 - x.loss) * (1.0 - loss);
                    x.shock = 1.0 - (1.0 - x.shock) * (1.0 - shock);
                }
                None => w.effects.push(Effect { joint, axis, toward, loss, shock }),
            }
        };
        for (b, h) in self.bellies.iter().zip(&hurt) {
            let loss = b.share * (1.0 - m::exp(-1.6 * h.0 / area));
            add(joint_of(w.segment, b.joint, left), b.axis, b.sign, loss, b.share * (1.0 - m::exp(-h.1 / 70.0)));
        }
        // A broken bone hurts too much to load, whichever way the joint is asked to go.
        for x in w.bones.iter().filter(|x| x.broken && x.bone.bears()) {
            let k = if x.bone == Bone::Ulna || x.bone == Bone::Radius { 0.5 } else { 0.8 };
            for (j, axis) in [(Joint::Own, F), (Joint::Own, S), (Joint::Next, F)] {
                for sign in [-1.0, 1.0] {
                    add(joint_of(w.segment, j, left), axis, sign, 0.6 * k, k);
                }
            }
        }

        // A hit hand opens: the withdrawal reflex lets go before anything is decided, and broken bones keep it open.
        if w.segment == seg::ARM[0] + 3 || w.segment == seg::ARM[1] + 3 {
            let split = w.bones.iter().any(|x| x.broken) as u32 as f64;
            add(Some(w.segment), Axis::Grip, 1.0, 0.45 * split, 1.0 - 0.3 * m::exp(-w.energy / 12.0) - 0.7 * m::exp(-w.energy / 3.0));
        }

        let mut flow = 0.0;
        let mut vitals = Vec::new();
        for c in &self.cables {
            let (gap, along) = between(o, end, c.a, c.b);
            let x = along * w.depth;
            let near = w.track.iter().find(|s| x <= s.to + 1e-9).or(w.track.last());
            let width = near.map_or(0.0, |s| s.width) * burst;
            let clear = gap - c.r - 0.5 * width;
            // Stretched but not cut.
            let bruise = near.map_or(0.0, |s| 0.5 * m::sqrt(s.energy / (s.to - s.from).max(2e-3)) * 1e-4);
            match c.what {
                Duct::Vessel(open) if clear < 0.0 => flow += open * m::smooth(0.0, -c.r, clear).max(0.25),
                Duct::Airway if clear < 0.0 => vitals.push(Vital::Airway),
                Duct::Cord { arms } if clear < 0.3 * bruise => vitals.push(Vital::Cord { arms }),
                Duct::Nerve(feeds) if clear < bruise => {
                    let cut = if clear < 0.0 { 1.0 } else { 0.0 };
                    for &(j, axis, sign, share) in feeds {
                        add(joint_of(w.segment, j, left), axis, sign, share * cut, share * 0.9);
                    }
                }
                _ => {}
            }
        }
        let trunk = w.segment <= seg::CHEST;
        for s in &w.track {
            let cm = (s.to - s.from) * 100.0;
            let k = burst * s.width / 9e-3;
            flow += k * cm
                * match s.tissue {
                    Tissue::Skin => 6.0,
                    Tissue::Muscle => 5.0,
                    Tissue::Fat => 1.5,
                    Tissue::Lung => 12.0,
                    Tissue::Liver => 45.0,
                    Tissue::Kidney => 60.0,
                    Tissue::Heart => 700.0,
                    Tissue::Gut => 6.0,
                    Tissue::Brain => 15.0,
                    Tissue::Marrow => 20.0,
                    Tissue::Cortex | Tissue::Rib => 8.0,
                    Tissue::Air => 0.0,
                };
            match s.tissue {
                Tissue::Lung => {
                    let at = o + d * (0.5 * (s.from + s.to));
                    vitals.push(Vital::Lung(at.x >= 0.0));
                }
                Tissue::Heart => vitals.push(Vital::Heart),
                Tissue::Brain => vitals.push(Vital::Brain),
                _ => {}
            }
        }
        for v in vitals {
            if !w.vitals.contains(&v) {
                w.vitals.push(v);
            }
        }
        w.flow = flow;
        w.flow_out = flow * if trunk { 0.18 } else { 0.6 } * if w.exit > 0.0 { 1.0 } else { 0.7 };
        w.bleeding = match flow {
            f if f < 1.0 => Bleeding::None,
            f if f < 30.0 => Bleeding::Slight,
            f if f < 150.0 => Bleeding::Steady,
            f if f < 600.0 => Bleeding::Heavy,
            _ => Bleeding::Critical,
        };
        w.spray = 0.25 + if w.exit > 0.0 { 0.55 * m::smooth(20.0, 250.0, w.energy) } else { 0.0 };
        let bone = w.bones.iter().any(|x| x.broken) as u32 as f64;
        w.pain = (0.35 + 0.35 * m::smooth(20.0, 250.0, w.energy) + 0.3 * bone).min(1.0);
        w.winded = if trunk && w.segment != seg::PELVIS { 0.4 + 0.5 * m::smooth(50.0, 300.0, w.energy) } else { 0.0 };
    }
}
