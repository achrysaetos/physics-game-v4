//! Hands: what a person's palms and fingers can close round, and how hard.
use super::*;

pub const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];
pub const THUMB: usize = 0;
pub const INDEX: usize = 1;
/// Bend of each finger's three joints at curl 1, radians. The renderer uses the same table.
pub const CURL: [[f64; 3]; 5] = [[0.35, 0.65, 0.95], [1.25, 1.65, 1.05], [1.4, 1.7, 1.1], [1.45, 1.7, 1.1], [1.45, 1.65, 1.1]];
/// Flesh round the three bones of each finger, measured on the skin of a hand whose middle finger is 99 mm long:
/// how far its middle lies to the palm side of the joints, and its radius, m.
const FLESH: [[[f64; 2]; 3]; 5] = [
    [[0.0020, 0.0125], [0.0046, 0.0120], [0.0046, 0.0104]],
    [[0.0066, 0.0104], [0.0056, 0.0099], [0.0031, 0.0081]],
    [[0.0070, 0.0108], [0.0060, 0.0095], [0.0028, 0.0079]],
    [[0.0070, 0.0103], [0.0051, 0.0088], [0.0029, 0.0077]],
    [[0.0043, 0.0086], [0.0034, 0.0073], [0.0026, 0.0064]],
];
/// How far flesh flattens where a finger presses, m.
const GIVE: f64 = 0.0015;

/// One hand in rest pose, everything relative to the wrist.
#[derive(Clone, Debug)]
pub struct HandShape {
    pub grip: V3,
    pub palm: V3,
    /// Along a gripped rod, from the little finger to the thumb.
    pub axis: V3,
    pub fingers: [[V3; 4]; 5],
    pub axes: [V3; 5],
    /// Middle of the flesh seen from each bone, and its radius.
    pub flesh: [[(V3, f64); 3]; 5],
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
        let size = (0..3).map(|n| (fingers[2][n + 1] - fingers[2][n]).length()).sum::<f64>() / 0.0992;
        let flesh = std::array::from_fn(|f| std::array::from_fn(|n| { let [off, r] = FLESH[f][n]; (ax[f].cross(fingers[f][n + 1] - fingers[f][n]).normalize() * off * size, r * size) }));
        HandShape { grip, palm, axis, fingers, axes: ax, flesh }
    }
}

/// Bend of a finger's three joints, radians, and how far its root is swung sideways, along the axis it bends about.
pub type Bend = [f64; 4];
pub const LAX: [Bend; 5] = [[0.10, 0.15, 0.20, 0.0], [0.30, 0.35, 0.20, 0.0], [0.38, 0.42, 0.24, 0.0], [0.42, 0.45, 0.25, 0.0], [0.45, 0.45, 0.25, 0.0]];

/// A finger laid along something.
pub const STRAIGHT: Bend = [0.0; 4];

pub fn curled(f: usize, curl: f64) -> Bend { let c = CURL[f]; [c[0] * curl, c[1] * curl, c[2] * curl, 0.0] }

impl HandShape {
    /// Joints and tip of a bent finger, with the rotation of the bone that starts there, relative to the wrist.
    pub fn finger(&self, f: usize, bend: &Bend) -> [(V3, Q); 4] {
        let (j, ax) = (&self.fingers[f], self.axes[f]);
        let aside = qexp((j[1] - j[0]).cross(ax).normalize() * bend[3]);
        let mut out = [(j[0], Q::IDENTITY); 4];
        let mut a = 0.0;
        let mut at = j[0];
        for k in 0..3 {
            a += bend[k];
            let q = aside * qexp(ax * a);
            out[k] = (at, q);
            at += q * (j[k + 1] - j[k]);
        }
        out[3] = (at, aside * qexp(ax * a));
        out
    }

    /// Rotation that turns this hand's rod axis and palm to the given directions.
    pub fn facing(&self, axis: V3, palm: V3) -> Q {
        let frame = |a: V3, p: V3| { let p = (p - a * p.dot(a)).normalize(); M3::from_cols(a, p, a.cross(p)) };
        Q::from_mat3(&(frame(axis.normalize(), palm) * frame(self.axis, self.palm).transpose())).normalize()
    }

    /// Middle of the flesh a part of the way along a bone of a bent finger.
    pub fn inside(&self, f: usize, line: &[(V3, Q); 4], k: usize, t: f64) -> V3 { line[k].0.lerp(line[k + 1].0, t) + line[k].1 * self.flesh[f][k].0 }

    /// From the last bone of a finger to the face of its pad when it presses.
    pub fn pad(&self, f: usize) -> f64 { let (o, r) = self.flesh[f][2]; o.length() + r - GIVE }

    /// Space left between bone `k` and beyond of a finger and what it closes on, for a hand at `at` in the solids' frame.
    fn clearance(&self, f: usize, bend: &Bend, from: usize, at: &Pose, solids: &[Solid]) -> f64 {
        let line = self.finger(f, bend);
        let mut least = f64::INFINITY;
        // The near half of the first bone lies in the hand itself.
        for k in from..3 { for t in [0.25, 0.5, 0.75, 1.0] {
            if k == 0 && t < 0.5 { continue; }
            let p = at.transform_point(self.inside(f, &line, k, if k == 2 { t * 0.75 } else { t }));
            for s in solids { least = least.min(s.gap(p) - self.flesh[f][k].1 + GIVE); }
        } }
        least
    }

    /// Bends of a finger pulled shut by its tendon: each joint turns until the bones beyond it press on something.
    pub fn wrap(&self, f: usize, at: &Pose, solids: &[Solid]) -> Bend { self.wrap_aside(f, 0.0, at, solids) }

    fn wrap_aside(&self, f: usize, aside: f64, at: &Pose, solids: &[Solid]) -> Bend {
        let mut b = [0.0, 0.0, 0.0, aside];
        let free = |b: &Bend, k: usize| self.clearance(f, b, k, at, solids) > 0.0;
        // A finger that lies in the way even when straight is held off by its own knuckle.
        while b[0] > -0.4 && !free(&b, 0) { b[0] -= 0.02; }
        for _ in 0..160 {
            let mut moved = false;
            for k in 0..3 {
                let mut c = b;
                c[k] += 0.02;
                // The far joints share one tendon and lead while the near bone is held, the last never far ahead.
                if c[k] < 1.2 * CURL[f][k] && c[2] < c[1] + 0.3 && free(&c, k) { b = c; moved = true; }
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
    /// Lay a finger with the flesh of its pad round a point of the thing the hand holds, on top of the solids and not in them.
    /// `easy` is how it bends if nothing decides otherwise.
    pub fn lay(&self, f: usize, at: &Pose, to: V3, easy: &Bend, solids: &[Solid]) -> Bend {
        let near: Vec<Solid> = solids.iter().filter(|s| s.gap(to) < 0.08).copied().collect();
        let cost = |b: &Bend| {
            let l = self.finger(f, b);
            // It rests there without pressing.
            let sunk = (GIVE - self.clearance(f, b, 0, at, &near)).max(0.0) / 0.001;
            let miss = (at.transform_point(self.inside(f, &l, 2, 0.6)) - to).length() / 0.006;
            sunk * sunk + miss * miss + (0..3).map(|k| (b[k] - easy[k]).powi(2)).sum::<f64>() + 2.0 * (b[3] - easy[3]).powi(2)
        };
        let mut best = ([0.1, 0.1, 0.07, 0.0], f64::INFINITY);
        let try_ = |b: Bend, best: &mut (Bend, f64)| { let c = cost(&b); if c < best.1 { *best = (b, c); true } else { false } };
        for i in -5..=5 { for j in -7..=7 { for k in -1..=3 {
            let m = 0.2 * k as f64;
            try_([easy[0] + 0.12 * i as f64, easy[1] + m, easy[2] + 0.7 * m, 0.12 * j as f64], &mut best);
        } } }
        let mut step = 0.06;
        while step > 0.004 {
            let b = best.0;
            let mut better = false;
            for (n, s) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0), (3, 1.0), (3, -1.0)] {
                let mut c = b;
                c[n] = (c[n] + s * step).clamp([-0.6, -0.3, -0.35, -0.9][n], [0.9, 1.4, 0.9, 0.9][n]);
                better |= try_(c, &mut best);
            }
            if !better { step *= 0.5; }
        }
        best.0
    }

    /// Bends that take the pad of a finger along by `e`, relative to the wrist, a little in every joint.
    pub fn along(&self, f: usize, b: &Bend, e: V3) -> Bend {
        let pad = |b: &Bend| self.inside(f, &self.finger(f, b), 2, 0.55);
        let (p, h) = (pad(b), 1e-4);
        let cols: [V3; 4] = std::array::from_fn(|k| { let mut c = *b; c[k] += h; (pad(&c) - p) / h });
        let mut m = M3::IDENTITY * 6e-5;
        for c in cols { m += M3::from_cols(c * c.x, c * c.y, c * c.z); }
        let y = m.inverse() * e;
        std::array::from_fn(|k| b[k] + cols[k].dot(y).clamp(-0.4, 0.4))
    }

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

/// Which part of the frame is the tang.
const TANG: usize = 4;

/// Both hands on the pistol: pose of each hand's own frame in gun axes, and how its fingers close.
pub fn grip_pair(hands: &[HandShape; 2], shape: &crate::gun::Shape) -> [(Pose, [Bend; 5]); 2] {
    let g = v3(0.0, 0.95106, 0.30902);
    let grip = &shape.frame[1];
    let mut solids: Vec<Solid> = shape.frame.iter().enumerate().map(|(i, b)| Solid { at: b.at, half: b.half, round: if i == 1 { 0.012 } else { 0.002 } }).collect();
    solids.extend(shape.magazine.iter().map(|b| Solid { at: b.at, half: b.half, round: 0.002 }));
    let mut out = [(Pose::IDENTITY, LAX); 2];
    for side in [1, 0] {
        let h = &hands[side];
        // Yaw about the grip, then cant in the plane of the gun; the support hand points further down.
        let (yaw, cant, off, palm) = if side == 1 { (0.28, -0.121, v3(-0.0047, -0.0026, -0.0105), V3::X) } else { (0.2, 0.3, v3(0.016, -0.006, 0.005), -V3::X) };
        let turn = qexp(V3::X * cant) * qexp(g * -yaw);
        let q = h.facing(turn * g, turn * palm);
        let pose = Pose::from_parts(grip.at.translation + off - q * h.grip, q);
        let mut bends = LAX;
        for f in 1..5 { bends[f] = h.wrap(f, &pose, &solids); }
        // The first finger of the support hand spreads as far as it must to pass below the guard and still close.
        if side == 0 {
            let shut = |b: &Bend| b[0] + b[1] + b[2] - 2.0 * b[3].abs();
            for n in -8..=8 { let b = h.wrap_aside(INDEX, 0.05 * n as f64, &pose, &solids); if shut(&b) > shut(&bends[INDEX]) + 1e-9 { bends[INDEX] = b; } }
        }
        // As far forward as the finger reaches without lying quite straight.
        let ahead = |f: usize| pose.transform_point(h.fingers[f][0]).z + 0.80 * (0..3).map(|k| (h.fingers[f][k + 1] - h.fingers[f][k]).length()).sum::<f64>();
        let wide = shape.frame[0].half.x;
        // The web of the hand folds round the tang. The thumb comes to lie along the frame, clear of the slide.
        let mut beside: Vec<Solid> = solids.iter().enumerate().filter(|s| s.0 != TANG).map(|s| *s.1).collect();
        beside.extend(shape.slide.iter().map(|b| Solid { at: b.at, half: b.half + v3(0.003, 0.002, 0.05), round: 0.002 }));
        bends[THUMB] = h.lay(THUMB, &pose, if side == 1 { v3(wide + h.flesh[THUMB][2].1 + 0.004, -0.016, ahead(THUMB)) } else { v3(wide + h.flesh[THUMB][2].1, -0.028, ahead(THUMB)) }, &STRAIGHT, &beside);
        if side == 1 {
            // Off the trigger the index finger lies straight along the frame.
            bends[INDEX] = h.lay(INDEX, &pose, v3(-wide - h.flesh[INDEX][2].1, -0.022, ahead(INDEX)), &STRAIGHT, &beside);
            // The other hand closes over these fingers.
            for f in [THUMB, 2, 3, 4] {
                let l = h.finger(f, &bends[f]);
                for k in 0..3 { for t in [0.25, 0.75] { let r = h.flesh[f][k].1 - GIVE; solids.push(Solid { at: Pose::from_parts(pose.transform_point(h.inside(f, &l, k, t)), Q::IDENTITY), half: V3::splat(r), round: r }); } }
            }
        }
        out[side] = (pose, bends);
    }
    out
}
