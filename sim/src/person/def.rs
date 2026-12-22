use crate::math::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SEGS: usize = 22;
pub const NAMES: [&str; SEGS] = [
    "pelvis", "abdomen", "thorax", "chest", "neck", "head", "clav_l", "uarm_l", "farm_l", "hand_l", "clav_r", "uarm_r", "farm_r", "hand_r",
    "thigh_l", "shank_l", "foot_l", "toes_l", "thigh_r", "shank_r", "foot_r", "toes_r",
];
pub const PARENT: [usize; SEGS] = [0, 0, 1, 2, 3, 4, 3, 6, 7, 8, 3, 10, 11, 12, 0, 14, 15, 16, 0, 18, 19, 20];

pub const PELVIS: usize = 0;
pub const CHEST: usize = 3;
pub const HEAD: usize = 5;
pub const HAND_L: usize = 9;
pub const HAND_R: usize = 13;
pub const FOOT_L: usize = 16;
pub const TOES_L: usize = 17;
pub const FOOT_R: usize = 20;
pub const TOES_R: usize = 21;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersonDef {
    pub id: String,
    pub sex: String,
    pub height: f64,
    pub mass: f64,
    pub joints: BTreeMap<String, [f64; 3]>,
    #[serde(default)]
    pub tips: BTreeMap<String, [f64; 3]>,
    pub hulls: BTreeMap<String, Vec<[f64; 3]>>,
    #[serde(default)]
    pub eyes: Vec<[f64; 3]>,
    /// Hands: centre of a gripped rod, the way the palm faces, the rod's axis toward the thumb, finger joints and curl axes.
    #[serde(default)]
    pub grip_l: Option<[f64; 3]>,
    #[serde(default)]
    pub grip_r: Option<[f64; 3]>,
    #[serde(default)]
    pub palm_l: Option<[f64; 3]>,
    #[serde(default)]
    pub palm_r: Option<[f64; 3]>,
    #[serde(default)]
    pub grip_axis_l: Option<[f64; 3]>,
    #[serde(default)]
    pub grip_axis_r: Option<[f64; 3]>,
    #[serde(default)]
    pub fingers: BTreeMap<String, BTreeMap<String, [[f64; 3]; 4]>>,
    #[serde(default)]
    pub finger_axes: BTreeMap<String, BTreeMap<String, [f64; 3]>>,
    /// Segments behind a ballistic vest.
    #[serde(default)]
    pub armor: Vec<String>,
}

impl PersonDef {
    pub fn joint(&self, s: usize) -> V3 { arr(self.joints[NAMES[s]]) }

    pub fn tip(&self, s: usize) -> V3 {
        if let Some(t) = self.tips.get(NAMES[s]) { return arr(*t); }
        match s {
            0 => self.joint(1),
            1..=4 => self.joint(s + 1),
            6..=8 | 10..=12 | 14..=16 | 18..=20 => self.joint(s + 1),
            _ => self.joint(s),
        }
    }

    /// Everything scaled about the floor centre, mass with it. Used to vary bodies in training.
    pub fn scaled(&self, len: f64, girth: f64, mass: f64) -> Self {
        let mut d = self.clone();
        d.height *= len;
        d.mass = mass;
        for v in d.joints.values_mut().chain(d.tips.values_mut()) { for x in v.iter_mut() { *x *= len; } }
        for (name, pts) in d.hulls.iter_mut() {
            let s = NAMES.iter().position(|n| n == name).unwrap();
            let (j, t) = (self.joint(s), self.tip(s));
            let ax = (t - j).normalize_or_zero();
            for p in pts.iter_mut() {
                let r = arr(*p) - j;
                let along = ax * r.dot(ax);
                let g = if s == FOOT_L || s == FOOT_R || s == TOES_L || s == TOES_R { 1.0 } else { girth };
                let q = (j + along + (r - along) * g) * len;
                *p = [q.x, q.y, q.z];
            }
        }
        d
    }

    /// A plain adult from body-proportion tables (Drillis and Contini, Winter), used until scanned art is loaded.
    pub fn standard(id: &str, male: bool, h: f64, mass: f64) -> Self {
        let k = h / 1.80;
        let bulk = (mass / (22.5 * h * h)).sqrt();
        let hip_w = if male { 0.086 } else { 0.092 } * k;
        let sho_w = if male { 0.178 } else { 0.158 } * k;
        let mut j: BTreeMap<String, [f64; 3]> = BTreeMap::new();
        let hip_y = 0.522 * h;
        let mut set = |n: &str, x: f64, y: f64, z: f64| { j.insert(n.into(), [x, y, z]); };
        set("pelvis", 0.0, hip_y, 0.0);
        set("abdomen", 0.0, hip_y + 0.095 * k, -0.025 * k);
        set("thorax", 0.0, hip_y + 0.235 * k, -0.030 * k);
        set("chest", 0.0, hip_y + 0.385 * k, -0.045 * k);
        set("neck", 0.0, 0.838 * h, -0.030 * k);
        set("head", 0.0, 0.903 * h, 0.0);
        let sy = 0.812 * h;
        let (ua, fa) = (0.172 * h, 0.147 * h);
        let s = std::f64::consts::FRAC_1_SQRT_2;
        for (sd, x) in [("l", 1.0), ("r", -1.0)] {
            let mut p = |n: &str, a: f64, b: f64, c: f64| { j.insert(format!("{n}_{sd}"), [a * x, b, c]); };
            p("clav", 0.022 * k, sy + 0.012 * k, 0.030 * k);
            p("uarm", sho_w, sy, -0.025 * k);
            p("farm", sho_w + ua * s, sy - ua * s, -0.025 * k);
            p("hand", sho_w + (ua + fa) * s, sy - (ua + fa) * s, -0.015 * k);
            p("thigh", hip_w, hip_y, 0.0);
            p("shank", hip_w, 0.283 * h, 0.0);
            p("foot", hip_w, 0.043 * h, -0.020 * k);
            p("toes", hip_w + 0.008 * k, 0.012 * h, 0.115 * k);
        }
        let g = |n: &str| arr(j[n]);
        let mut hulls: BTreeMap<String, Vec<[f64; 3]>> = BTreeMap::new();
        let ring = |out: &mut Vec<[f64; 3]>, c: V3, u: V3, a: f64, w: V3, b: f64, n: usize| {
            for i in 0..n {
                let t = 2.0 * PI * (i as f64 + 0.5) / n as f64;
                let p = c + u * (a * cos(t)) + w * (b * sin(t));
                out.push([p.x, p.y, p.z]);
            }
        };
        let trunk = |n: &str, rows: &[(f64, f64, f64, f64)]| {
            let mut o = vec![];
            for &(y, zc, a, b) in rows { ring(&mut o, v3(0.0, y, zc * k), V3::X, a * k * bulk, V3::Z, b * k * bulk, 8); }
            (n.to_string(), o)
        };
        let (cw, hw) = if male { (0.155, 0.165) } else { (0.140, 0.180) };
        for (n, o) in [
            trunk("pelvis", &[(hip_y - 0.09 * k, 0.0, 0.10, 0.085), (hip_y + 0.01 * k, -0.01, hw, 0.115), (hip_y + 0.10 * k, 0.0, hw * 0.92, 0.10)]),
            trunk("abdomen", &[(hip_y + 0.09 * k, 0.0, 0.145, 0.100), (hip_y + 0.17 * k, 0.005, 0.138, 0.102), (hip_y + 0.24 * k, 0.005, 0.140, 0.105)]),
            trunk("thorax", &[(hip_y + 0.23 * k, 0.005, 0.142, 0.107), (hip_y + 0.31 * k, 0.005, cw, 0.115), (hip_y + 0.39 * k, 0.005, cw, 0.115)]),
            trunk("chest", &[(hip_y + 0.38 * k, 0.005, cw, 0.115), (hip_y + 0.47 * k, 0.0, cw * 0.95, 0.105), (0.833 * h, -0.02, 0.085, 0.060)]),
            trunk("neck", &[(0.835 * h, -0.015, 0.060, 0.060), (0.885 * h, 0.0, 0.055, 0.058)]),
        ] { hulls.insert(n, o); }
        let mut o = vec![];
        for (y, a, b, zc) in [(0.872, 0.045, 0.055, 0.035), (0.925, 0.075, 0.098, 0.012), (0.965, 0.074, 0.095, 0.005), (0.995, 0.035, 0.050, 0.0)] {
            ring(&mut o, v3(0.0, y * h, zc * k), V3::X, a * k, V3::Z, b * k, 6);
        }
        hulls.insert("head".into(), o);
        let limb = |a: V3, b: V3, r: &[(f64, f64)]| {
            let d = (b - a).normalize();
            let u = d.cross(V3::Z).normalize();
            let w = u.cross(d);
            let mut o = vec![];
            for &(t, rad) in r { ring(&mut o, a + (b - a) * t, u, rad * k * bulk, w, rad * k * bulk, 6); }
            o
        };
        for sd in ["l", "r"] {
            let n = |s: &str| format!("{s}_{sd}");
            let x = if sd == "l" { 1.0 } else { -1.0 };
            let (cl, sh, el, wr) = (g(&n("clav")), g(&n("uarm")), g(&n("farm")), g(&n("hand")));
            hulls.insert(n("clav"), limb(cl + v3(0.03 * x * k, -0.01 * k, -0.04 * k), sh + v3(-0.01 * x * k, 0.01 * k, 0.0), &[(0.0, 0.045), (1.0, 0.055)]));
            hulls.insert(n("uarm"), limb(sh, el, &[(-0.02, 0.050), (0.35, 0.050), (1.0, 0.038)]));
            hulls.insert(n("farm"), limb(el, wr, &[(0.0, 0.040), (0.3, 0.043), (1.0, 0.027)]));
            let d = (wr - el).normalize();
            let palm = d.cross(V3::Z).normalize();
            let mut o = vec![];
            for (t, w, th) in [(0.0, 0.028, 0.016), (0.085, 0.043, 0.015), (0.185, 0.030, 0.010)] {
                for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let p = wr + d * (t * k) + V3::Z * (a * w * k) + palm * (b * th * k);
                    o.push([p.x, p.y, p.z]);
                }
            }
            hulls.insert(n("hand"), o);
            let (hp, kn, an, ball) = (g(&n("thigh")), g(&n("shank")), g(&n("foot")), g(&n("toes")));
            hulls.insert(n("thigh"), limb(hp, kn, &[(0.02, 0.083), (0.4, 0.075), (1.0, 0.053)]));
            hulls.insert(n("shank"), limb(kn, an, &[(0.0, 0.054), (0.3, 0.056), (1.0, 0.037)]));
            let mut o = vec![];
            let hz = an.z - 0.068 * k;
            for (z, w, top) in [(hz, 0.030, 0.055), (hz + 0.02 * k, 0.034, 0.085), (an.z + 0.03 * k, 0.036, 0.092), (ball.z, 0.046, 0.045)] {
                for s in [-1.0, 1.0] {
                    o.push([ball.x - 0.006 * x + s * w * k, 0.0, z]);
                    o.push([ball.x - 0.006 * x + s * w * 0.8 * k, top * k, z]);
                }
            }
            hulls.insert(n("foot"), o);
            let mut o = vec![];
            for (z, w, top) in [(ball.z - 0.004 * k, 0.047, 0.040), (ball.z + 0.045 * k, 0.042, 0.032), (ball.z + 0.075 * k, 0.024, 0.024)] {
                for s in [-1.0, 1.0] {
                    o.push([ball.x + s * w * k, 0.0, z]);
                    o.push([ball.x + s * w * 0.85 * k, top * k, z]);
                }
            }
            hulls.insert(n("toes"), o);
        }
        let mut tips = BTreeMap::new();
        tips.insert("head".to_string(), [0.0, h, 0.0]);
        for (sd, x) in [("l", 1.0), ("r", -1.0)] {
            let wr = g(&format!("hand_{sd}"));
            tips.insert(format!("hand_{sd}"), [wr.x + x * s * 0.185 * k, wr.y - s * 0.185 * k, wr.z]);
            let b = g(&format!("toes_{sd}"));
            tips.insert(format!("toes_{sd}"), [b.x, b.y, b.z + 0.075 * k]);
        }
        PersonDef { id: id.into(), sex: if male { "m" } else { "f" }.into(), height: h, mass, joints: j, tips, hulls, eyes: vec![[0.031 * k, 0.936 * h, 0.092 * k], [-0.031 * k, 0.936 * h, 0.092 * k]], grip_l: None, grip_r: None, palm_l: None, palm_r: None, grip_axis_l: None, grip_axis_r: None, fingers: BTreeMap::new(), finger_axes: BTreeMap::new(), armor: vec![] }
    }
}
