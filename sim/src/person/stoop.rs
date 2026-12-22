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
    face: f64,
    floor: f64,
    /// How far down: 0 upright, 1 as low as this body goes with its feet flat.
    pub deep: Ease,
    share: f64,
    legs: [Plan; 2],
    spine: Plan,
}

impl Stoop {
    /// Only from both feet on the ground and nearly at rest.
    pub fn begin(p: &Person, w: &World) -> Option<Self> {
        let feet = [FOOT_L, FOOT_R];
        if feet.iter().any(|&s| p.load[s] + p.load[s + 1] < 0.15) || flat(p.com(w).1).length() > 0.25 { return None; }
        let ankle = feet.map(|s| w.origin(p.seg[s]));
        let yaw = feet.map(|s| yaw_of(w.kin[p.seg[s] as usize].q));
        let now = |j: [usize; 3]| Plan::still(std::array::from_fn(|n| if n < 3 { w.joints[p.joint[j[n]] as usize].c } else { V3::ZERO }));
        let floor = (ankle[0].y + ankle[1].y) * 0.5 - p.def.joint(FOOT_L).y;
        Some(Stoop { ankle, yaw, face: yaw[0] + 0.5 * turn(yaw[1] - yaw[0]), floor, deep: Ease::default(), share: 0.0, legs: LEG.map(|s| now([s - 1, s, s + 1])), spine: now(SPINE) })
    }

    /// How deep to go for shoulders this high above the floor, as a share of the body's height.
    pub fn depth(shoulders: f64) -> f64 { ((0.81 - shoulders) / 0.38).clamp(0.0, 1.0) }

    /// One control step toward depth `to`. False when the feet no longer hold it, and then it has let go.
    pub fn update(&mut self, p: &mut Person, w: &World, to: f64, dt: f64) -> bool {
        self.deep.to(to, 0.0, 5.0, 1.0, 9.0, dt);
        let u = self.deep.x.clamp(0.0, 1.0);
        self.share += (1.0 - self.share) * (dt / 0.08);

        // Where the weight will be when the muscles answer, and where the feet can bear it.
        let (com, vel) = p.com(w);
        let sole = [0, 1].map(|i| flat(self.ankle[i]) + rot_y(self.yaw[i]) * p.sole[i]);
        let mid = (sole[0] + sole[1]) * 0.5;
        let h = (com.y - self.floor).max(0.3);
        let om = (G / h).sqrt();
        let xi = flat(com) + flat(vel) * (1.0 / om + 0.04);
        let q = rot_y(self.face);
        let off = q.conjugate() * (xi - mid);
        let tilt = (w.kin[p.seg[0] as usize].q * V3::Y).y;
        if off.z.abs() > p.tread.z + 0.06 || off.x.abs() > 0.5 * (sole[0] - sole[1]).length() + 0.06 || tilt < 0.1 || p.tone < 0.6 { self.end(p); return false; }

        // Seat back and down, trunk forward over the feet.
        let pel = w.origin(p.seg[0]);
        let tall = p.def.joint(0).y;
        let high = self.floor + tall * (0.985 - 0.40 * u);
        let q_pel = q * rot_x(0.80 * u);
        let at = v3(pel.x, high, pel.z) + (mid - xi) * 0.8;
        let bend = [0.36, 0.30, 0.24].map(|b| b * u);

        // Both feet push so that the ground's force passes the weight on the side it leans to.
        let press = mid + (xi - mid) * 1.8;
        let d = sole[1] - sole[0];
        let right = ((press - sole[0]).dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.0);
        let share = [1.0 - right, right];
        let cop = [0, 1].map(|i| {
            let r = rot_y(self.yaw[i]);
            let l = r.conjugate() * (press - (sole[0] + d * right));
            sole[i] + r * v3(l.x.clamp(-p.tread.x, p.tread.x), 0.0, l.z.clamp(-p.tread.z, p.tread.z))
        });
        let up = p.weight * (1.0 + (14.0 * (high - pel.y).clamp(-0.1, 0.1) + 5.0 * (-tall * 0.40 * self.deep.v - vel.y)) / G).clamp(0.5, 1.6);

        let x = |s: usize| w.kin[p.seg[s] as usize].x;
        let mut push = [V3::ZERO; JOINTS];
        for j in SPINE.into_iter().chain([13, 14, 15, 17, 18, 19]) {
            let s = j + 1;
            let o = w.origin(p.seg[s]);
            let mut t = V3::ZERO;
            for b in below(s) { t += (x(b) - o).cross(v3(0.0, w.bodies[p.seg[b] as usize].m * G, 0.0)); }
            if s >= 14 {
                let i = usize::from(s >= 18);
                let to_com = flat(com) - cop[i];
                t -= (v3(cop[i].x, self.floor, cop[i].z) - o).cross(v3(to_com.x / h, 1.0, to_com.z / h) * (up * share[i]));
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
                m.stiff = V3::splat(1.0 + 0.5 * self.share);
                m.bias = V3::ZERO;
            }
        };
        for i in 0..2 {
            let hip = at + q_pel * (p.def.joint(LEG[i]) - p.def.joint(0));
            let r = reach_leg(p, w, LEG[i], q_pel, hip, self.ankle[i], rot_y(self.yaw[i]));
            set(p, &mut self.legs[i], [LEG[i] - 1, LEG[i], LEG[i] + 1], [r[0], r[1], r[2], V3::ZERO]);
        }
        set(p, &mut self.spine, SPINE, [v3(bend[0], 0.0, 0.0), v3(bend[1], 0.0, 0.0), v3(bend[2], 0.0, 0.0), V3::ZERO]);
        true
    }

    /// Hand the body back.
    pub fn end(&mut self, p: &mut Person) {
        for j in SPINE.into_iter().chain([13, 14, 15, 17, 18, 19]) { let m = &mut p.muscles[j]; (m.over_w, m.push, m.bias, m.stiff) = (V3::ZERO, V3::ZERO, V3::ZERO, V3::ONE); }
        p.balance.reset();
    }
}
