//! Hands: what a person's palms and fingers can close round, and how hard.
use super::*;

pub const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];
pub const THUMB: usize = 0;
pub const INDEX: usize = 1;
/// Bend of each finger's three joints at curl 1, radians. The renderer uses the same table.
pub const CURL: [[f64; 3]; 5] = [[0.35, 0.65, 0.95], [1.25, 1.65, 1.05], [1.4, 1.7, 1.1], [1.45, 1.7, 1.1], [1.45, 1.65, 1.1]];
/// Half thickness of a finger at its three bones.
pub const PAD: [[f64; 3]; 5] = [[0.011, 0.0105, 0.009], [0.0095, 0.0085, 0.0075], [0.0095, 0.0088, 0.0078], [0.009, 0.0083, 0.0073], [0.0082, 0.0074, 0.0066]];

/// One hand in rest pose, everything relative to the wrist.
#[derive(Clone, Debug)]
pub struct HandShape {
    pub grip: V3,
    pub palm: V3,
    /// Along a gripped rod, from the little finger to the thumb.
    pub axis: V3,
    pub fingers: [[V3; 4]; 5],
    pub axes: [V3; 5],
}

impl PersonDef {
    /// 0 left, 1 right.
    pub fn hand(&self, side: usize) -> HandShape {
        let (seg, s) = ([HAND_L, HAND_R][side], ["l", "r"][side]);
        let j = self.joint(seg);
        let x = if side == 0 { 1.0 } else { -1.0 };
        let mirror = |v: V3| v3(v.x * x, v.y, v.z);
        let turn = |v: V3| if side == 0 { v } else { v3(v.x, -v.y, -v.z) };
        let k = self.height / 1.80;
        // Joints of a man 1.80 m tall for anyone whose file has none.
        let plain: [[[f64; 3]; 4]; 5] = [
            [[0.0178, -0.0245, 0.0406], [0.0027, -0.0430, 0.0659], [0.0001, -0.0699, 0.0970], [0.0012, -0.0965, 0.1128]],
            [[0.0620, -0.0765, 0.0680], [0.0721, -0.1004, 0.0817], [0.0765, -0.1242, 0.0922], [0.0779, -0.1516, 0.1032]],
            [[0.0719, -0.0806, 0.0404], [0.0852, -0.1158, 0.0482], [0.0925, -0.1444, 0.0559], [0.0965, -0.1735, 0.0623]],
            [[0.0725, -0.0815, 0.0175], [0.0855, -0.1127, 0.0187], [0.0935, -0.1392, 0.0219], [0.0986, -0.1685, 0.0230]],
            [[0.0659, -0.0837, -0.0057], [0.0738, -0.1063, -0.0074], [0.0770, -0.1235, -0.0077], [0.0806, -0.1454, -0.0088]],
        ];
        let axes = [[0.8255, 0.2927, 0.4826], [0.2833, -0.3573, -0.89], [0.1367, -0.1928, -0.9717], [0.0181, -0.0583, -0.9981], [-0.0636, 0.0351, -0.9974]];
        let pick = |own: Option<[f64; 3]>, std: V3| own.map_or(std, arr);
        let (g, p, a) = if side == 0 { (self.grip_l, self.palm_l, self.grip_axis_l) } else { (self.grip_r, self.palm_r, self.grip_axis_r) };
        let grip = g.map_or(mirror(v3(0.0292, -0.0778, 0.0298)) * k, |g| arr(g) - j);
        let palm = pick(p, mirror(v3(-0.7524, -0.6583, 0.0248))).normalize();
        let axis = pick(a, mirror(v3(-0.0523, 0.0972, 0.9939))).normalize();
        let mut fingers = [[V3::ZERO; 4]; 5];
        let mut ax = [V3::X; 5];
        for f in 0..5 {
            for n in 0..4 { fingers[f][n] = match self.fingers.get(s).and_then(|m| m.get(FINGERS[f])) { Some(q) => arr(q[n]) - j, None => mirror(arr(plain[f][n])) * k }; }
            ax[f] = match self.finger_axes.get(s).and_then(|m| m.get(FINGERS[f])) { Some(q) => arr(*q), None => turn(arr(axes[f])) }.normalize();
        }
        HandShape { grip, palm, axis, fingers, axes: ax }
    }
}

thread_local! { pub static NUM: std::cell::RefCell<std::collections::HashMap<String, f64>> = Default::default(); }
pub fn num(k: &str, d: f64) -> f64 { NUM.with(|n| { let mut n = n.borrow_mut(); if let Some(v) = n.get(k) { return *v; } let v = std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d); n.insert(k.into(), v); v }) }
/// Bend of a finger's three joints, radians.
pub type Bend = [f64; 3];
pub const LAX: [Bend; 5] = [[0.10, 0.15, 0.20], [0.30, 0.35, 0.20], [0.38, 0.42, 0.24], [0.42, 0.45, 0.25], [0.45, 0.45, 0.25]];

pub fn curled(f: usize, curl: f64) -> Bend { CURL[f].map(|c| c * curl) }

impl HandShape {
    /// Joints and tip of a bent finger, with the rotation of the bone that starts there, relative to the wrist.
    pub fn finger(&self, f: usize, bend: &Bend) -> [(V3, Q); 4] {
        let (j, ax) = (&self.fingers[f], self.axes[f]);
        let mut out = [(j[0], Q::IDENTITY); 4];
        let mut a = 0.0;
        let mut at = j[0];
        for k in 0..3 {
            a += bend[k];
            let q = qexp(ax * a);
            out[k] = (at, q);
            at += q * (j[k + 1] - j[k]);
        }
        out[3] = (at, qexp(ax * a));
        out
    }

    /// Rotation that turns this hand's rod axis and palm to the given directions.
    pub fn facing(&self, axis: V3, palm: V3) -> Q {
        let frame = |a: V3, p: V3| { let p = (p - a * p.dot(a)).normalize(); M3::from_cols(a, p, a.cross(p)) };
        Q::from_mat3(&(frame(axis.normalize(), palm) * frame(self.axis, self.palm).transpose())).normalize()
    }

    /// Space left between bone `k` and beyond of a finger and what it closes on, for a hand at `at` in the solids' frame.
    fn clearance(&self, f: usize, bend: &Bend, from: usize, at: &Pose, solids: &[Solid]) -> f64 {
        let line = self.finger(f, bend);
        let mut least = f64::INFINITY;
        for k in from..3 { for t in [0.35, 0.7, 1.0] {
            let p = at.transform_point(line[k].0.lerp(line[k + 1].0, if k == 2 { t * 0.85 } else { t }));
            for s in solids { least = least.min(s.gap(p) - PAD[f][k]); }
        } }
        least
    }

    /// Bends of a finger pulled shut by its tendon: each joint turns until the bones beyond it press on something.
    pub fn wrap(&self, f: usize, at: &Pose, solids: &[Solid]) -> Bend {
        let mut b = [0.0; 3];
        let free = |b: &Bend, k: usize| self.clearance(f, b, k, at, solids) > 0.0;
        for _ in 0..160 {
            let mut moved = false;
            for k in 0..3 {
                let mut c = b;
                c[k] += 0.02;
                // The far joints share one tendon and lead while the near bone is held.
                if c[k] < 1.2 * CURL[f][k] && free(&c, k) { b = c; moved = true; }
            }
            if !moved { break; }
        }
        b
    }
}

/// Something fingers close on: a box with rounded edges.
#[derive(Clone, Copy, Debug)]
pub struct Solid { pub at: Pose, pub half: V3, pub round: f64 }

impl Solid {
    pub fn gap(&self, p: V3) -> f64 {
        let q = self.at.inverse_transform_point(p).abs() - self.half + V3::splat(self.round);
        q.max(V3::ZERO).length() + q.max_element().min(0.0) - self.round
    }
}

impl HandShape {
    /// Bends that lay the last pad of a finger on a point given relative to the wrist, starting from `b`.
    pub fn point_at(&self, f: usize, mut b: Bend, at: V3) -> Bend {
        let pad = |b: &Bend| { let l = self.finger(f, b); l[2].0.lerp(l[3].0, 0.55) };
        for _ in 0..4 {
            let p = pad(&b);
            let e = at - p;
            let h = 1e-3;
            let col = |k: usize| { let mut c = b; c[k] += h; if k == 1 { c[2] += 0.55 * h; } (pad(&c) - p) / h };
            let (u, v) = (col(0), col(1));
            let (a, c, d) = (u.dot(u) + 1e-6, u.dot(v), v.dot(v) + 1e-6);
            let (x, y) = (u.dot(e), v.dot(e));
            let det = a * d - c * c;
            b[0] = (b[0] + ((d * x - c * y) / det).clamp(-0.3, 0.3)).clamp(-0.1, 1.5);
            b[1] = (b[1] + ((a * y - c * x) / det).clamp(-0.3, 0.3)).clamp(0.02, 1.8);
            b[2] = 0.55 * b[1];
        }
        b
    }
}

/// Both hands on the pistol: pose of each hand's own frame in gun axes, and how its fingers close.
pub fn grip_pair(hands: &[HandShape; 2], shape: &crate::gun::Shape) -> [(Pose, [Bend; 5]); 2] {
    let g = v3(0.0, 0.95106, 0.30902);
    let grip = shape.frame[1];
    let mut solids: Vec<Solid> = shape.frame.iter().enumerate().map(|(i, b)| Solid { at: b.at, half: b.half, round: if i == 1 { 0.012 } else { 0.002 } }).collect();
    let mut out = [(Pose::IDENTITY, LAX); 2];
    for side in [1, 0] {
        let h = &hands[side];
        // Yaw about the grip, then cant in the plane of the gun; the support hand points further down.
        let (yaw, cant, off, palm) = if side == 1 { (0.25, -0.08, v3(0.0, 0.0, -0.008), V3::X) } else { (0.2, 0.3, v3(0.016, -0.006, 0.005), -V3::X) };
        let turn = qexp(V3::X * cant) * qexp(g * -yaw);
        let q = h.facing(turn * g, turn * palm);
        let pose = Pose::from_parts(grip.at.translation + off - q * h.grip, q);
        let mut bends = LAX;
        for f in 1..5 { bends[f] = h.wrap(f, &pose, &solids); }
        bends[THUMB] = [0.1, 0.08, 0.05];
        if side == 1 {
            // The other hand closes over these fingers.
            for f in 2..5 {
                let l = h.finger(f, &bends[f]);
                for k in 0..3 { for t in [0.25, 0.75] { solids.push(Solid { at: Pose::from_parts(pose.transform_point(l[k].0.lerp(l[k + 1].0, t)), Q::IDENTITY), half: V3::splat(PAD[f][k]), round: PAD[f][k] }); } }
            }
        }
        out[side] = (pose, bends);
    }
    out
}
