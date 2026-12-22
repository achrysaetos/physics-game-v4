//! Published numbers for bodies: segment masses (de Leva 1996), joint ranges, voluntary strength.
use super::def::*;
use crate::body::compound_mass;
use crate::math::*;
use parry3d_f64::shape::SharedShape;

pub struct SegMass { pub m: f64, pub com: V3, pub i: M3 }

/// Fraction of body mass per segment, male and female. Trunk parts follow de Leva's upper, middle and lower trunk.
fn fraction(s: usize, male: bool) -> f64 {
    let p = |m: f64, f: f64| if male { m / 100.0 } else { f / 100.0 };
    let (upt, mpt, lpt) = (p(15.96, 15.45), p(16.33, 14.65), p(11.17, 12.47));
    match NAMES[s].trim_end_matches("_l").trim_end_matches("_r") {
        "pelvis" => lpt,
        "abdomen" => 0.55 * mpt,
        "thorax" => 0.45 * mpt + 0.22 * upt,
        "chest" => 0.56 * upt,
        "clav" => 0.11 * upt,
        "neck" => p(1.45, 1.35),
        "head" => p(5.49, 5.33),
        "uarm" => p(2.71, 2.55),
        "farm" => p(1.62, 1.38),
        "hand" => p(0.61, 0.56),
        "thigh" => p(14.16, 14.78),
        "shank" => p(4.33, 4.81),
        "foot" => p(1.09, 1.03),
        "toes" => p(0.28, 0.26),
        _ => unreachable!(),
    }
}

/// Long-bone centre of mass (fraction from the proximal joint) and radii of gyration (across, along).
fn limb(s: usize, male: bool) -> Option<(f64, f64, f64)> {
    Some(match (NAMES[s].trim_end_matches("_l").trim_end_matches("_r"), male) {
        ("uarm", true) => (0.577, 0.277, 0.158),
        ("uarm", false) => (0.575, 0.269, 0.148),
        ("farm", true) => (0.457, 0.270, 0.121),
        ("farm", false) => (0.456, 0.259, 0.094),
        ("thigh", true) => (0.410, 0.329, 0.149),
        ("thigh", false) => (0.361, 0.366, 0.162),
        ("shank", true) => (0.446, 0.252, 0.103),
        ("shank", false) => (0.442, 0.267, 0.093),
        _ => return None,
    })
}

pub fn segment_mass(d: &PersonDef, s: usize, hull: &SharedShape) -> SegMass {
    let male = d.sex == "m";
    let m = fraction(s, male) * d.mass;
    if let Some((c, across, along)) = limb(s, male) {
        let ax = d.tip(s) - d.joint(s);
        let l = ax.length();
        let u = ax / l;
        let (ia, il) = (m * (across * l).powi(2), m * (along * l).powi(2).max((0.035f64).powi(2) * 0.6));
        return SegMass { m, com: ax * c, i: M3::from_diagonal(V3::splat(ia)) + crate::body::outer(u, u) * (il - ia) };
    }
    let (_, com, mut i) = compound_mass(&[(hull.clone(), Pose::IDENTITY)], m);
    // Shoulder girdle and neck move with the muscle wrapped round them, more than their own hull holds.
    let r = match NAMES[s].trim_end_matches("_l").trim_end_matches("_r") { "clav" => 0.07, "neck" => 0.055, _ => 0.0 };
    i += M3::from_diagonal(V3::splat(m * r * r));
    SegMass { m, com, i }
}

/// Anatomical coordinates are (flexion, side, twist). Values are for the left side; the right side mirrors.
pub struct JointSpec {
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    /// Voluntary peak torque N·m for an 82 kg, 1.80 m man, negative then positive direction.
    pub tneg: [f64; 3],
    pub tpos: [f64; 3],
    /// Muscle stiffness N·m/rad at ordinary tone, and its damping.
    pub kp: [f64; 3],
    pub kd: [f64; 3],
    /// Tissue stiffness at the end of range and passive damping.
    pub ks: [f64; 3],
    pub d: [f64; 3],
    /// Dry resistance N·m of tissue and cloth, what lets a limp body come to rest.
    pub dry: f64,
    /// Shortening speed at which the muscle can no longer pull, rad/s.
    pub vmax: f64,
    /// Which coordinates the nervous system drives.
    pub act: [bool; 3],
}

const DEG: f64 = PI / 180.0;

pub fn spec(s: usize) -> JointSpec {
    let n = NAMES[s].trim_end_matches("_l").trim_end_matches("_r");
    let j = |lo: [f64; 3], hi: [f64; 3], tneg, tpos, kp, kd, ks, d, vmax, act| JointSpec {
        lo: lo.map(|x| x * DEG), hi: hi.map(|x| x * DEG), tneg, tpos, kp, kd, ks, d, dry: d[0] * 0.8, vmax, act,
    };
    let all = [true; 3];
    match n {
        "abdomen" => j([-15., -16., -8.], [42., 16., 8.], [230., 130., 80.], [150., 130., 80.], [420., 380., 220.], [32., 28., 15.], [260., 260., 200.], [5., 5., 4.], 15., all),
        "thorax" => j([-12., -13., -13.], [30., 13., 13.], [205., 115., 75.], [135., 115., 75.], [360., 330., 200.], [26., 24., 13.], [240., 240., 180.], [4., 4., 3.], 15., all),
        "chest" => j([-10., -12., -22.], [24., 12., 22.], [170., 95., 65.], [110., 95., 65.], [300., 270., 160.], [20., 18., 10.], [200., 200., 120.], [3., 3., 2.5], 15., all),
        "neck" => j([-38., -26., -36.], [38., 26., 36.], [48., 32., 14.], [32., 32., 14.], [60., 55., 24.], [4.0, 3.6, 1.4], [40., 40., 20.], [0.7, 0.7, 0.4], 20., all),
        "head" => j([-26., -16., -42.], [26., 16., 42.], [28., 16., 10.], [18., 16., 10.], [36., 30., 16.], [2.0, 1.7, 0.8], [30., 30., 14.], [0.4, 0.4, 0.25], 20., all),
        // Whatever the shoulder lifts, the shoulder blade has to carry.
        "clav" => j([-9., -20., -20.], [36., 26., 20.], [55., 60., 70.], [80., 60., 70.], [160., 160., 60.], [9., 9., 3.], [120., 120., 60.], [2.5, 2.5, 1.0], 18., [true, true, false]),
        "uarm" => j([-52., -52., -88.], [122., 126., 62.], [80., 85., 48.], [85., 70., 34.], [62., 62., 26.], [5.0, 5.0, 1.8], [45., 45., 25.], [0.9, 0.9, 0.45], 28., all),
        "farm" => j([0., 0., -82.], [146., 0., 82.], [62., 0., 9.], [72., 0., 9.], [48., 0., 9.], [3.2, 0., 0.5], [40., 0., 8.], [0.5, 0., 0.12], 30., [true, false, true]),
        "hand" => j([-72., -40., -4.], [76., 22., 4.], [8., 11., 0.], [13., 11., 0.], [13., 13., 0.], [0.6, 0.6, 0.], [10., 12., 8.], [0.08, 0.08, 0.05], 30., [true, true, false]),
        "thigh" => j([-21., -26., -40.], [122., 46., 46.], [235., 125., 60.], [160., 120., 60.], [320., 300., 110.], [24., 22., 7.], [150., 150., 70.], [3.2, 3.2, 1.6], 22., all),
        "shank" => j([-1., 0., -5.], [146., 0., 5.], [245., 0., 0.], [120., 0., 0.], [260., 0., 0.], [17., 0., 0.], [130., 0., 60.], [1.8, 0., 0.8], 24., [true, false, false]),
        "foot" => j([-52., -22., -9.], [27., 20., 9.], [165., 38., 0.], [44., 34., 0.], [230., 75., 0.], [11., 4.0, 0.], [60., 40., 60.], [0.9, 0.7, 0.8], 19., [true, true, false]),
        "toes" => j([-22., 0., 0.], [66., 0., 0.], [16., 0., 0.], [6., 0., 0.], [22., 0., 0.], [0.7, 0., 0.], [14., 0., 0.], [0.15, 0., 0.], 22., [true, false, false]),
        _ => unreachable!(),
    }
}

/// Joint frame at rest: columns are the flexion axis, the side axis and the twist axis.
pub fn frame(d: &PersonDef, s: usize) -> Q {
    let right = NAMES[s].ends_with("_r");
    let n = NAMES[s].trim_end_matches("_l").trim_end_matches("_r");
    let dir = |s: usize| {
        let mut v = (d.tip(s) - d.joint(s)).normalize();
        if right { v.x = -v.x; }
        v
    };
    let (x, y) = match n {
        "abdomen" | "thorax" | "chest" | "neck" | "head" | "shank" => (V3::X, -V3::Z),
        "thigh" | "foot" | "toes" => (-V3::X, V3::Z),
        "clav" => (V3::Z, -V3::Y),
        "uarm" | "farm" => {
            let z = -dir(s);
            let x = (-z).cross(V3::Z).normalize();
            (x, z.cross(x))
        }
        "hand" => {
            let z = -dir(s - 1);
            let y = (-z).cross(V3::Z).normalize();
            (y.cross(z), y)
        }
        _ => unreachable!(),
    };
    let m = |v: V3| if right { v3(v.x, -v.y, -v.z) } else { v };
    // Mirroring in x maps a rotation axis (x, y, z) to (x, -y, -z).
    let (x, y) = (m(x), m(y));
    let z = x.cross(y);
    Q::from_mat3(&M3::from_cols(x, y, z)).normalize()
}

/// Segment pairs that can meet in real poses. Neighbours are held apart by their joint.
pub fn self_collides(a: u8, b: u8) -> bool {
    let (a, b) = (a.min(b) as usize, a.max(b) as usize);
    if a == b || PARENT[b] == a || (a != 0 && PARENT[a] == PARENT[b]) { return false; }
    let kind = |s: usize| match s { 0..=3 => 0, 4 => 1, 5 => 2, 6 | 10 => 3, 7 | 11 => 4, 8 | 12 => 5, 9 | 13 => 6, 14 | 18 => 7, 15 | 19 => 8, _ => 9 };
    match (kind(a), kind(b)) {
        (0, 0) | (0, 1) | (0, 2) | (0, 3) | (1, _) if kind(b) <= 4 => false,
        (0, 4) => a == 1 || a == 2 || a == 0,
        (0, 7) => a == 1 || a == 2,
        (2, 3) | (3, 3) | (3, 4) | (3, 5) | (3, 6) | (2, 4) => false,
        (4, 6) | (5, 6) => (a < 10) != (b < 10),
        (7, 9) | (8, 9) => (a < 18) != (b < 18),
        (9, 9) => (a < 18) != (b < 18),
        _ => true,
    }
}

/// How far two parts of one body sink into each other before they push back: hulls bridge the hollows real flesh has.
pub fn flesh_give(a: u8, b: u8) -> f64 {
    let (a, b) = (a.min(b), a.max(b));
    if a <= 3 && matches!(b, 7 | 11) { 0.045 } else if a <= 3 && matches!(b, 8 | 9 | 12 | 13) { 0.035 } else { 0.012 }
}
