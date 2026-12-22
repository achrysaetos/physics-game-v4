//! Getting down to something low and up again with both feet planted. Legs and trunk are taken over from the balance
//! sense for that moment, which has them back at once when this goes wrong.
use super::balance::{below, flat, reach_leg, LEG};
use super::aim::{turn, Ease};
use super::limb::{Plan, MAX};
use super::*;

const SPINE: [usize; 3] = [0, 1, 2];

#[derive(Clone, Debug)]
pub struct Stoop {
    /// Where the ankles and the feet's headings were when it began.
    ankle: [V3; 2],
    yaw: [f64; 2],
    /// How the soles lie: level in the shop, as they stand on a slope or a kerb.
    sole: [Q; 2],
    face: f64,
    floor: f64,
    /// How far down: 0 upright, 1 as low as this body goes with its feet flat.
    pub deep: Ease,
    share: f64,
    /// Which shoulder rolls down with the reaching arm: 1 the right, -1 the left.
    side: f64,
    /// What the reaching shoulder should come to stand over, and how far the hips have turned to bring it there.
    pub over: Option<V3>,
    swing: f64,
    /// Share of the weight that the right leg has been failing to take.
    owed: f64,
    /// Up again and at rest over the feet.
    pub calm: bool,
    legs: [Plan; 2],
    spine: Plan,
}

impl Stoop {
    /// Only from both feet on the ground and nearly at rest.
    pub fn begin(p: &Person, w: &World, hand: usize) -> Option<Self> {
        let feet = [FOOT_L, FOOT_R];
        if feet.iter().any(|&s| p.load[s] + p.load[s + 1] < 0.15) || flat(p.com(w).1).length() > 0.25 { return None; }
        let ankle = feet.map(|s| w.origin(p.seg[s]));
        let yaw = feet.map(|s| yaw_of(w.kin[p.seg[s] as usize].q));
        let now = |j: [usize; 3]| Plan::still(std::array::from_fn(|n| if n < 3 { w.joints[p.joint[j[n]] as usize].c } else { V3::ZERO }));
        let floor = (ankle[0].y + ankle[1].y) * 0.5 - p.def.joint(FOOT_L).y;
        let sole = [0, 1].map(|i| if w.out.is_some() { w.kin[p.seg[feet[i]] as usize].q } else { rot_y(yaw[i]) });
        Some(Stoop { ankle, yaw, sole, face: yaw[0] + 0.5 * turn(yaw[1] - yaw[0]), floor, deep: Ease::default(), share: 0.0, side: if hand == 1 { 1.0 } else { -1.0 }, over: None, swing: 0.0, owed: 0.0, calm: false, legs: LEG.map(|s| now([s - 1, s, s + 1])), spine: now(SPINE) })
    }

    pub fn face(&self) -> f64 { self.face }
    pub fn middle(&self) -> V3 { (self.ankle[0] + self.ankle[1]) * 0.5 }

    /// How deep to go for shoulders this high above the floor, as a share of the body's height.
    pub fn depth(shoulders: f64) -> f64 { ((0.81 - shoulders) / 0.38).clamp(0.0, 1.0) }

    /// One control step toward depth `to`. False when the feet no longer hold it, and then it has let go.
    pub fn update(&mut self, p: &mut Person, w: &World, to: f64, dt: f64) -> bool {
        self.deep.to(to, 0.0, 5.0, 1.0, 5.0, dt);
        let u = self.deep.x.clamp(0.0, 1.0);
        self.share += (1.0 - self.share) * (dt / 0.08);

        // Where the weight will be when the muscles answer, and where the feet can bear it.
        let (com, vel) = p.com(w);
        let sole = [0, 1].map(|i| flat(self.ankle[i]) + rot_y(self.yaw[i]) * p.sole[i]);
        let mid = (sole[0] + sole[1]) * 0.5 + rot_y(self.face) * v3(0.0, 0.0, 0.03);
        let h = (com.y - self.floor).max(0.3);
        let om = (G / h).sqrt();
        let xi = flat(com) + flat(vel) * (1.0 / om + 0.04);
        let q = rot_y(self.face);
        let d = sole[1] - sole[0];
        // Pressure the two feet can make together, closest to what is asked, and the right one's share of it.
        let bear = |at: V3| {
            let right = ((at - sole[0]).dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.0);
            let cop = [0, 1].map(|i| {
                let r = rot_y(self.yaw[i]);
                let l = r.conjugate() * (at - (sole[0] + d * right));
                sole[i] + r * v3(l.x.clamp(-p.tread.x, p.tread.x), 0.0, l.z.clamp(-p.tread.z, p.tread.z))
            });
            (cop, right)
        };
        let (cop, right) = bear(xi);
        let out = (xi - (cop[0] * (1.0 - right) + cop[1] * right)).length();
        self.calm = self.deep.x < 0.02 && self.deep.v.abs() < 0.1 && (xi - mid).length() < 0.04 && flat(vel).length() < 0.12;
        let tilt = (w.kin[p.seg[0] as usize].q * V3::Y).y;
        if out > 0.07 || tilt < 0.1 || p.tone < 0.6 { self.end(p); return false; }

        // Bent forward, a small turn of the hips carries the shoulder far sideways.
        let shoulder = w.origin(p.seg[if self.side > 0.0 { HAND_R } else { HAND_L } - 2]);
        let far = self.over.map_or(0.0, |o| (q.conjugate() * (o - shoulder)).x);
        let turn_to = if self.over.is_some() { (self.swing + 1.6 * far).clamp(-0.5, 0.5) } else { 0.0 };
        self.swing += (turn_to - self.swing) * (dt / 0.25);
        let mid = mid + q * V3::X * (0.1 * self.swing);

        // Seat back and down, trunk forward over the feet.
        let pel = w.origin(p.seg[0]);
        let tall = p.def.joint(0).y;
        let high = self.floor + tall * (0.985 - 0.4 * u);
        let q_pel = q * rot_y(self.swing * u) * rot_x(0.8 * u);
        let at = v3(pel.x, high, pel.z) + (mid - xi) * 1.4;
        let bend = [0.36, 0.30, 0.24].map(|b| b * u);
        let roll = [0.4, 0.8, 1.0].map(|b| b * u * u * self.side * 0.25);

        // One push of the ground carries the weight, brings it back over the feet and turns the trunk. Its place under the
        // soles settles all three, so the trunk gets what turning the feet have left.
        let k = &w.kin[p.seg[0] as usize];
        let want_w = q * v3(0.80 * self.deep.v, 0.0, 0.0);
        let tilted = qlog(q_pel * k.q.conjugate());
        let twist = (tilted * 380.0 + (want_w - k.w) * 80.0).clamp_length_max(120.0);
        let lead = flat(com) - xi - (xi - mid) * 0.8;
        let up = p.weight * (1.0 + (14.0 * (high - pel.y).clamp(-0.1, 0.1) * 2.0 + 5.0 * (-tall * 0.40 * self.deep.v - vel.y)) / G).clamp(0.5, 1.6);
        let bears = |at: V3| { let (cop, right) = bear(at); (cop, right, cop[0] * (1.0 - right) + cop[1] * right) };
        let weight = bears(flat(com) - lead);
        let (mut cop, mut right, _) = weight;
        for part in [1.0, 0.75, 0.5, 0.25] {
            let to = weight.2 + v3(twist.z, 0.0, -twist.x) * (part / p.weight);
            let b = bears(to);
            if (b.2 - to).length() < 0.002 { (cop, right, _) = b; break; }
        }
        // It points past the centre of mass by what is to turn the trunk.
        let side = (flat(com) - weight.2) / h;
        // The legs do not press quite as asked, so what is missing is asked for again.
        let bears_now = [p.load[FOOT_L] + p.load[TOES_L], p.load[FOOT_R] + p.load[TOES_R]];
        let real = bears_now[1] / (bears_now[0] + bears_now[1]).max(0.2);
        self.owed = (self.owed + (right - real) * dt * 3.0).clamp(-0.5, 0.5);
        let right = right + self.owed;
        let share = [1.0 - right, right];

        let x = |s: usize| w.kin[p.seg[s] as usize].x;
        let mut push = [V3::ZERO; JOINTS];
        for j in SPINE.into_iter().chain([13, 14, 15, 17, 18, 19]) {
            let s = j + 1;
            let o = w.origin(p.seg[s]);
            let mut t = V3::ZERO;
            for b in below(s) { t += (x(b) - o).cross(v3(0.0, w.bodies[p.seg[b] as usize].m * G, 0.0)); }
            if s >= 14 {
                let i = usize::from(s >= 18);
                t -= (v3(cop[i].x, self.floor, cop[i].z) - o).cross(v3(side.x, 1.0, side.z) * (up * share[i]));
            }
            let ax = w.kin[p.seg[PARENT[s]] as usize].q * w.joints[p.joint[j] as usize].fa;
            push[j] = ax.conjugate() * t;
        }
        let set = |p: &mut Person, plan: &mut Plan, joints: [usize; 3], c: [V3; MAX]| {
            *plan = plan.next(&c, 3, dt);
            for (n, j) in joints.into_iter().enumerate() {
                let jt = &w.joints[p.joint[j] as usize];
                let m = &mut p.muscles[j];
                m.over = plan.c[n] + plan.v[n] * 0.040;
                m.over_w = V3::splat(self.share);
                m.push = (push[j] + (jt.kd + jt.damp) * plan.v[n]) * self.share;
                m.stiff = V3::splat(if j < 3 { 1.0 + 0.5 * self.share } else { 1.0 + (0.4 - 1.0) * self.share });
                m.bias = V3::ZERO;
            }
        };
        for i in 0..2 {
            let hip = at + q_pel * (p.def.joint(LEG[i]) - p.def.joint(0));
            let r = reach_leg(p, w, LEG[i], q_pel, hip, self.ankle[i], self.sole[i]);
            set(p, &mut self.legs[i], [LEG[i] - 1, LEG[i], LEG[i] + 1], [r[0], r[1], r[2], V3::ZERO]);
        }
        set(p, &mut self.spine, SPINE, [v3(bend[0], 0.0, roll[0]), v3(bend[1], 0.0, roll[1]), v3(bend[2], 0.0, roll[2]), V3::ZERO]);
        true
    }

    /// Hand the body back.
    pub fn end(&mut self, p: &mut Person) {
        for j in SPINE.into_iter().chain([13, 14, 15, 17, 18, 19]) { let m = &mut p.muscles[j]; (m.over_w, m.push, m.bias, m.stiff) = (V3::ZERO, V3::ZERO, V3::ZERO, V3::ONE); }
        p.balance.reset();
    }
}
