//! Spinal and brainstem part of balance: keeps the weight over the feet, decides when and where to step, and
//! turns that into joint targets plus the torque that carries gravity. Everything it reads is `delay` old. The
//! learned policy works on top, moving each target it hands out.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Stand, Shift(usize), Swing(usize) }

#[derive(Clone)]
pub struct Snap { com: V3, vel: V3, x: [V3; SEGS], o: [V3; SEGS], q: [Q; SEGS], w0: V3, load: [f64; 2] }

pub const TUNE: usize = 39;
/// Hand-set starting values; `tune` in the training code searches around them.
pub const DEFAULT: [f64; TUNE] = [
    1.517,   // 0 centre-of-pressure gain while standing
    1.783,   // 1 the same on one leg
    0.01839, // 2 extra look-ahead beyond the sensing delay, s
    0.3599,  // 3 swing time walking, s
    0.3226,  // 4 swing time catching a fall, s
    0.03898,  // 5 double support, s
    0.1624,  // 6 foot clearance, m
    0.08981,  // 7 swing tracking lead, s
    0.8891,   // 8 share of gravity carried feed-forward
    0.1971,  // 9 stance width, share of leg length
    0.01781, // 10 how far past the edge before a step
    -0.01068,   // 11 step placement margin beyond the capture point, m
    0.0133,  // 12 trunk lean per m/s
    0.3474,  // 13 arm swing gain
    1.104,   // 14 upright gain at the hips
    0.1004,  // 15 trunk rate damping, s
    17.42,   // 16 height stiffness 1/s²
    0.3784,  // 17 foot yaw per step, rad
    0.9906,   // 18 lateral foot placement gain
    0.9468,   // 19 forward foot placement gain
    0.9424,   // 20 emergency speed-up of swing with urgency
    0.2853,   // 21 toe-off pitch, rad
    0.1383,   // 22 toe-up at landing, rad
    0.1633,   // 23 spine shares the lean
    0.4044,   // 24 share of the swing after which contact counts as landing
    0.0978,  // 25 foot turns flat this fast, share of swing
    1.196,   // 26 leg stiffness while stepping
    1.35, // 27 standing height
    1.243,   // 28 swing damping made up for
    0.4137,   // 29 swing inertia made up for
    0.08649,  // 30 height kept per metre still to go
    1.428,  // 31 share of the swing in which the landing spot may still change
    0.4834, // 32 share of a swing after which the pelvis may drop to let the foot reach
    0.9884, // 33 how much quicker the pelvis drops than it rises
    0.6652, // 34 how far outside the fall line a catching step lands, share of stance width
    0.4948, // 35 trunk bends towards the fall, rad per leg length out of reach
    1.341, // 36 arms swing up in front with the same
    2.362, // 37 arms spread with the same
    1.055, // 38 standing height at ease, 27 is for stepping
];

#[derive(Clone)]
pub struct Balance {
    pub on: bool,
    pub k: [f64; TUNE],
    pub mode: Mode,
    pub t: f64,
    pub swing_t: f64,
    from: V3,
    from_yaw: f64,
    from_q: Q,
    pub to: V3,
    to_yaw: f64,
    start_xi: V3,
    hurry: bool,
    last: usize,
    vel: V3,
    past: Vec<Snap>,
    /// 1 in control of the fall line, 0 committed to going down.
    pub hope: f64,
    pub xi: V3,
    pub want: Vec<f64>,
    /// Leg stiffness asked for on top of the policy's.
    pub firm: f64,
    fall: V3,
    /// Height the pelvis is carried at, 1 with the legs straight.
    tall: f64,
    /// Fall line out of reach of the feet, share of leg length, quick to rise and slow to fade.
    alarm: V3,
    /// Slow error of the balance sense, what makes a standing person sway.
    drift: V3,
    /// Height of what the feet stand on.
    pub floor: f64,
    pub rng: Rng,
}

impl Default for Balance {
    fn default() -> Self {
        let z = V3::ZERO;
        Balance { on: true, k: DEFAULT, mode: Mode::Stand, t: 1.0, swing_t: 0.4, from: z, from_yaw: 0.0, from_q: Q::IDENTITY, to: z, to_yaw: 0.0, start_xi: z, hurry: false, last: 2, vel: z, past: vec![], hope: 1.0, xi: z, want: vec![], firm: 1.0, fall: z, tall: 0.985, alarm: z, drift: z, floor: 0.0, rng: Rng::new(1) }
    }
}

const SWAY: f64 = 0.006;
pub const LEG: [usize; 2] = [14, 18];

pub fn flat(v: V3) -> V3 { v3(v.x, 0.0, v.z) }
fn turn(a: f64) -> f64 { let mut a = a % (2.0 * PI); if a > PI { a -= 2.0 * PI } if a < -PI { a += 2.0 * PI } a }
fn smooth(x: f64) -> f64 { let x = x.clamp(0.0, 1.0); x * x * x * (10.0 - 15.0 * x + 6.0 * x * x) }

pub fn below(s: usize) -> std::ops::Range<usize> {
    match s { 1 => 1..14, 2 => 2..14, 3 => 3..14, 4 => 4..6, 5 => 5..6, 6..=9 => s..10, 10..=13 => s..14, 14..=17 => s..18, _ => s..22 }
}

impl Balance {
    pub fn reset(&mut self) { *self = Balance { k: self.k, on: self.on, rng: self.rng.clone(), ..Default::default() }; }

    /// Height of the ground the loaded foot stands on, followed as steps go up or down.
    pub(super) fn feel_floor(&self, p: &Person, w: &World) -> f64 {
        // On a slope or over a kerb the ground just ahead is what counts, and the eyes know it before the feet do. A slope
        // that runs on evenly is met from further off: whoever sets off up it with only the next step in mind trips.
        if w.out.is_some() {
            let (c, v) = p.com(w);
            let at = |s: f64| ground_at(p, w, c + v * s);
            let far = 0.5f64.min(0.72 / v.length().max(1e-6));
            let (here, near, end) = (at(0.0), at(0.2), at(far));
            let ahead = if (here + (end - here) * 0.2 / far - near).abs() < 4e-3 { end } else { near };
            return self.floor + (ahead - self.floor).clamp(-0.02, 0.02);
        }
        let sole = p.def.joint(16).y;
        let h = [16, 20].map(|s| w.origin(p.seg[s]).y - sole);
        let l = [p.load[16] + p.load[17], p.load[20] + p.load[21]];
        if l[0] + l[1] < 0.2 { return self.floor; }
        let now = (h[0] * l[0] + h[1] * l[1]) / (l[0] + l[1]);
        if (now - self.floor).abs() < 0.03 { self.floor } else { self.floor + (now - self.floor) * 0.15 }
    }

    /// What the planner is doing, for the policy: swing left, swing right, shift left, shift right, phase, landing
    /// spot and fall line in the heading frame, hope.
    pub fn senses(&self, p: &Person, w: &World) -> [f64; 10] {
        let f = heading(p, w);
        let l = |v: V3| f.q * flat(v - f.o) / p.leg;
        let (mut s, mut to) = ([0.0; 4], V3::ZERO);
        match self.mode {
            Mode::Swing(i) => { s[i] = 1.0; to = l(self.to); }
            Mode::Shift(i) => s[2 + i] = 1.0,
            Mode::Stand => {}
        }
        let xi = l(self.xi);
        [s[0], s[1], s[2], s[3], if let Mode::Swing(_) = self.mode { (self.t / self.swing_t).min(1.5) } else { 0.0 }, to.x, to.z, xi.x.clamp(-1.0, 1.0), xi.z.clamp(-1.0, 1.0), self.hope]
    }

    pub fn update(&mut self, p: &Person, w: &World) {
        let dt = 0.02;
        let (com, vel) = p.com(w);
        let mut now = Snap { com, vel, x: [V3::ZERO; SEGS], o: [V3::ZERO; SEGS], q: [Q::IDENTITY; SEGS], w0: w.kin[p.seg[0] as usize].w, load: [p.load[16] + p.load[17], p.load[20] + p.load[21]] };
        for s in 0..SEGS { let k = &w.kin[p.seg[s] as usize]; now.x[s] = k.x; now.o[s] = w.origin(p.seg[s]); now.q[s] = k.q; }
        self.past.push(now);
        while self.past.len() > p.delay + 1 { self.past.remove(0); }
        let s = self.past[0].clone();
        let k = self.k;
        let leg = p.leg;
        let floor = self.feel_floor(p, w);
        self.floor = floor;
        let ahead = p.delay as f64 * dt + k[2];

        // Where the body will be when the muscles answer, falling as a pendulum over its present support.
        let h = (s.com.y - floor).max(0.35);
        let om = (G / h).sqrt();
        let sum = s.load[0] + s.load[1];
        let yaw_f = [s.q[16], s.q[20]].map(yaw_of);
        let ankle = [s.o[16], s.o[20]];
        let sole = [0, 1].map(|i| flat(ankle[i]) + rot_y(yaw_f[i]) * p.sole[i]);
        let cop0 = if sum > 0.1 { (sole[0] * s.load[0] + sole[1] * s.load[1]) / sum } else { flat(s.com) };
        let v = flat(s.vel) + (flat(s.com) - cop0) * (om * om * ahead * if sum > 0.1 { 1.0 } else { 0.0 });
        let c = flat(s.com) + (flat(s.vel) + v) * (0.5 * ahead);
        let n = v3(self.rng.normal(), 0.0, self.rng.normal());
        self.drift += self.drift * (-dt / 0.6) + n * (SWAY * (2.0 * dt / 0.6f64).sqrt());
        let xi = c + v / om + self.drift;
        self.xi = xi;
        let pel_yaw = yaw_of(s.q[0]) + s.w0.y * ahead;
        let lead = turn(p.cmd.heading - pel_yaw);
        let face = pel_yaw + lead.clamp(-0.5, 0.5);
        let q_face = rot_y(face);

        // Speed is asked for gradually, as people pick it up.
        let goal = v3(p.cmd.vel[0], 0.0, p.cmd.vel[1]);
        let dv = goal - self.vel;
        self.vel += if dv.length() > 1.8 * dt { dv * (1.8 * dt / dv.length()) } else { dv };
        let moving = goal.length() > 0.05 || self.vel.length() > 0.1;

        let clip = |i: usize, at: V3| {
            let q = rot_y(yaw_f[i]);
            let l = q.conjugate() * (at - sole[i]);
            sole[i] + q * v3(l.x.clamp(-p.tread.x, p.tread.x), 0.0, l.z.clamp(-p.tread.z, p.tread.z))
        };
        // Pressure the two feet can make together, closest to what is asked.
        let both = |at: V3| {
            let d = sole[1] - sole[0];
            let a = ((at - sole[0]).dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.0);
            let off = at - (sole[0] + d * a);
            let (l, r) = (clip(0, sole[0] + off), clip(1, sole[1] + off));
            (l, r, a, l * (1.0 - a) + r * a)
        };

        self.t += dt;
        let upright = (s.q[0] * V3::Y).y.min((s.q[3] * V3::Y).y);
        let tall = (s.o[0].y - floor) / p.def.joint(0).y;
        let ease = self.mode == Mode::Stand && !moving && self.alarm.length() < 0.01;
        let aim = if ease { k[38] } else { k[27].min(k[38]) };
        self.tall += (aim - self.tall) * (dt / if aim < self.tall { 0.08 } else { 0.35 });
        let want_tall = self.tall - 0.36 * p.cmd.crouch;
        let near = (xi - sole[0]).length().min((xi - sole[1]).length()) / leg;
        let lost = upright < 0.62 || tall < want_tall - 0.3 || near > 0.95;
        let safe = upright > 0.8 && tall > want_tall - 0.22 && near < 0.6;
        if lost { self.hope = (self.hope - dt / 0.12).max(0.0); } else if safe { self.hope = (self.hope + dt / 0.3).min(1.0); }
        if near > 0.2 { self.fall = (xi - (sole[0] + sole[1]) * 0.5).normalize_or_zero(); }

        let width = k[9] * leg;
        let side = |i: usize| if i == 0 { 1.0 } else { -1.0 };
        let t_step = k[3];
        let grow = exp(om * (t_step + k[5]));
        let stride = self.vel * (t_step + k[5]);
        let b_fwd = stride / (grow - 1.0);
        let b_lat = width / (grow + 1.0);

        // What to do with the feet.
        let mid = (sole[0] + sole[1]) * 0.5;
        let (_, _, _, reach) = both(xi);
        let out = (xi - reach).length();
        let far = (xi - reach) / leg;
        self.alarm = if far.length() > self.alarm.length() { self.alarm + (far - self.alarm) * 0.5 } else { self.alarm + (far - self.alarm) * (dt / 0.35) };
        let alarm = self.alarm * (0.45 / self.alarm.length().max(0.45));
        let mut begin = None;
        match self.mode {
            Mode::Stand => {
                let urgent = out > k[10] * leg;
                if urgent && !(moving && self.t < k[5]) {
                    let d = q_face.conjugate() * (xi - mid);
                    let light = if self.last < 2 && self.t < 0.4 { 1 - self.last } else if (s.load[0] - s.load[1]).abs() > 0.35 * sum.max(0.2) { if s.load[0] < s.load[1] { 0 } else { 1 } }
                        else if d.x.abs() > 0.6 * d.z.abs() { if d.x > 0.0 { 0 } else { 1 } }
                        else { let g = q_face.conjugate() * (sole[0] - sole[1]); if g.z * d.z.signum() < 0.0 { 0 } else { 1 } };
                    begin = Some((light, true));
                } else if moving && self.t > k[5] {
                    let g = q_face.conjugate() * (sole[0] - sole[1]);
                    let along = (q_face.conjugate() * self.vel).z.signum();
                    let i = if g.z.abs() > 0.08 * leg { if g.z * along < 0.0 { 0 } else { 1 } } else if s.load[0] < s.load[1] { 0 } else { 1 };
                    self.mode = Mode::Shift(i);
                    self.t = 0.0;
                } else if self.t > 0.5 && (xi - mid).length() < 0.05 * leg {
                    // Gather the feet under the body, or turn them to the heading, one at a time.
                    let r = rot_y(-(yaw_f[1] + turn(yaw_f[0] - yaw_f[1]) * 0.5));
                    let g = r * (sole[0] - sole[1]);
                    let twist = [0, 1].map(|i| turn(face - yaw_f[i]).abs());
                    if (g.x - width).abs() > 0.085 * leg || g.z.abs() > 0.13 * leg || twist[0].max(twist[1]) > 0.32 {
                        self.mode = Mode::Shift(if twist[0].max(twist[1]) > 0.32 { if lead > 0.0 { 0 } else { 1 } } else if s.load[0] < s.load[1] { 0 } else { 1 });
                        self.t = 0.0;
                    }
                }
            }
            Mode::Shift(i) => {
                let st = 1 - i;
                let l = (rot_y(yaw_f[st]).conjugate() * (xi - sole[st])).x * side(st);
                if out > k[10] * leg && self.t > 0.02 { begin = Some((i, !moving || out > 0.3 * leg)); }
                else if l > -0.055 * leg || self.t > 0.6 { begin = Some((i, false)); }
            }
            Mode::Swing(i) => {
                if (self.t > k[24] * self.swing_t && s.load[i] > 0.05) || self.t > self.swing_t + 0.3 {
                    self.mode = Mode::Stand;
                    self.t = 0.0;
                    if moving && out < 0.3 * leg { self.mode = Mode::Shift(1 - i); }
                }
            }
        }
        if let Some((i, hurry)) = begin {
            self.mode = Mode::Swing(i);
            self.t = 0.0;
            self.hurry = hurry;
            self.last = i;
            self.swing_t = if hurry { (k[4] - k[20] * 0.25 * (out / leg - 0.1).max(0.0)).max(0.2) } else { t_step };
            self.from = ankle[i];
            self.from_yaw = yaw_f[i];
            self.from_q = s.q[[16, 20][i]];
            self.start_xi = xi;
        }

        // Pressure under each foot.
        let mut leg_cop = sole;
        let mut share = [0.5, 0.5];
        match self.mode {
            Mode::Stand | Mode::Shift(_) => {
                let aim = if let Mode::Shift(i) = self.mode {
                    let st = 1 - i;
                    sole[st] - rot_y(yaw_f[st]) * v3(side(st) * 0.02 * leg, 0.0, 0.0) + b_fwd * 0.6
                } else { mid };
                let at = xi + (xi - aim) * k[0];
                let (l, r, a, _) = both(at);
                leg_cop = [l, r];
                share = [1.0 - a, a];
            }
            Mode::Swing(i) => {
                let st = 1 - i;
                share[i] = 0.0;
                share[st] = 1.0;
                let left = (self.swing_t - self.t).max(0.0) + k[5] * 0.5;
                let q_st = rot_y(yaw_f[st]);
                let out_dir = q_face * v3(side(i), 0.0, 0.0);
                let track = if self.hurry { xi } else {
                    let r = sole[st] + (b_fwd + out_dir * b_lat) * exp(om * self.t);
                    sole[st] + (xi - r) * (1.0 + k[1]) + q_st * v3(0.0, 0.0, 0.05 * leg * (self.t / self.swing_t - 0.5))
                };
                leg_cop[st] = clip(st, track);
                let end = leg_cop[st] + (xi - leg_cop[st]) * exp(om * left).min(4.0);
                let e = q_face.conjugate() * (end - sole[st]);
                let bf = q_face.conjugate() * b_fwd;
                let quiet = !moving;
                let lat = (e.x * side(i) * k[18] + if self.hurry { k[34] * width } else if quiet { 0.5 * width } else { b_lat }).clamp(0.85 * width, 0.62 * leg);
                let fwd = (e.z * k[19] - bf.z + k[11] * e.z.signum() * if self.hurry { 1.0 } else { 0.0 }).clamp(-0.62 * leg, 0.8 * leg);
                let d_yaw = turn(face - yaw_f[st]).clamp(-k[17], k[17]);
                self.to_yaw = yaw_f[st] + d_yaw;
                let spot = sole[st] + q_face * v3(lat * side(i), 0.0, fwd) + flat(q_face * v3(bf.x * -1.0 + if moving { (q_face.conjugate() * stride).x * 0.5 } else { 0.0 }, 0.0, 0.0));
                let spot = spot - rot_y(self.to_yaw) * p.sole[i];
                // The last part of a step is committed.
                if self.t < k[31] * self.swing_t { self.to = v3(spot.x, floor + p.def.joint(16).y, spot.z); }
            }
        }

        // Joint targets that put the feet there with the trunk upright.
        let lean = (k[12] * (q_face.conjugate() * self.vel).z + 0.55 * p.cmd.crouch).clamp(-0.1, 0.7);
        let bend = v3(alarm.z, 0.0, -alarm.x) * k[35];
        let q_up = qexp(bend) * q_face * rot_x(lean * (1.0 - k[23]));
        let spin = s.w0;
        let q_now = (qexp(spin * ahead) * s.q[0]).normalize();
        let damp = qexp(-v3(spin.x, 0.0, spin.z) * k[15]);
        let pel = s.o[0] + v3(v.x, s.vel.y, v.z) * ahead;
        // Never ask for more height than the planted legs can reach.
        let mut high = p.def.joint(0).y * want_tall;
        for i in 0..2 {
            let u = self.t / self.swing_t;
            if self.mode == Mode::Swing(i) && u < k[32] { continue; }
            let d = &p.def;
            let long = (d.joint(LEG[i] + 1) - d.joint(LEG[i])).length() + (d.joint(LEG[i] + 2) - d.joint(LEG[i] + 1)).length();
            let hip = pel + q_up * (d.joint(LEG[i]) - d.joint(0));
            let away = if self.mode == Mode::Swing(i) { flat(hip + flat(v) * ((1.0 - u) * self.swing_t).max(0.0) - self.to).length() } else { flat(hip - ankle[i]).length() };
            let up = ((0.992 * long).powi(2) - away * away).max(0.25 * long * long).sqrt();
            high = high.min(up + d.joint(16).y + d.joint(0).y - d.joint(LEG[i]).y).max(p.def.joint(0).y * (want_tall - 0.16));
        }
        let mut want = vec![V3::ZERO; JOINTS];
        for (i, &(j, a)) in p.act.iter().enumerate() { want[j][a] = p.rest_c[i]; }
        let mut thigh_x = [0.0; 2];
        for i in 0..2 {
            let hip_of = |q: Q, at: V3| at + q * (p.def.joint(LEG[i]) - p.def.joint(0));
            let r = if self.mode == Mode::Swing(i) {
                // The leg has weight and its muscles lag, so ask for where it should be plus what gets it there.
                let old = &self.past[self.past.len().min(2) - 1];
                let foot_v = (old.o[[16, 20][i]] - ankle[i]) / dt;
                let to_go = flat(self.to - ankle[i] - foot_v * ahead).length();
                let hold = (k[30] * to_go).min(1.2 * k[6]) * smooth(self.t / 0.12);
                let plan = |later: f64| {
                    let u = ((self.t + k[7] + later) / self.swing_t).clamp(0.0, 1.0);
                    let m = smooth((u - 0.06) / 0.88);
                    let lift = k[6] * leg / 0.92 * pow(4.0 * u * (1.0 - u), 0.8);
                    let lift = lift.max(hold);
                    let g = self.from.lerp(self.to, m);
                    let walk = if self.hurry { 0.3 } else { (self.vel.length() / 1.2).min(1.0) };
                    let yaw = self.from_yaw + turn(self.to_yaw - self.from_yaw) * m;
                    let air = rot_y(yaw) * rot_x(walk * (k[21] * (1.0 - u * 2.2).max(0.0) - k[22] * smooth(u)));
                    let q_foot = mix(self.from_q, air, smooth((self.t + later) / (self.swing_t * k[25].max(0.02))));
                    // Late to land: feel for the floor.
                    let probe = (self.t + k[7] + later - self.swing_t).clamp(0.0, 0.15) * 0.8;
                    reach_leg(p, w, LEG[i], q_now, hip_of(q_now, pel + flat(v) * later), v3(g.x, g.y + lift - probe, g.z), q_foot)
                };
                let e = 0.02;
                let (a, b, c) = (plan(-e), plan(0.0), plan(e));
                let mut r = b;
                let heavy = p.weight / G * leg * leg;
                for (n, inertia) in [(0, 0.026), (1, 0.0065)] {
                    let m = &p.muscles[LEG[i] - 1 + n];
                    for x in 0..3 { if m.kp[x] > 0.0 {
                        let rate = ((c[n][x] - a[n][x]) / (2.0 * e)).clamp(-12.0, 12.0);
                        let acc = ((c[n][x] + a[n][x] - 2.0 * b[n][x]) / (e * e)).clamp(-150.0, 150.0);
                        r[n][x] += k[28] * m.kd[x] / m.kp[x] * rate + k[29] * inertia * heavy / m.kp[x] * acc * if x == 2 { 0.15 } else { 1.0 };
                    } }
                }
                r
            } else {
                let q_p = mix(s.q[0], (damp * q_up).normalize(), k[14].min(1.0));
                reach_leg(p, w, LEG[i], q_p, hip_of(q_p, v3(pel.x, floor + high, pel.z)), v3(ankle[i].x, floor + p.def.joint(16).y, ankle[i].z), rot_y(yaw_f[i]))
            };
            for n in 0..3 { want[LEG[i] - 1 + n] = r[n]; }
            thigh_x[i] = r[0].x;
        }
        for (j, part) in [(0, 0.4), (1, 0.35), (2, 0.25)] { want[j].x += lean * k[23] * part; }
        let walk = (self.vel.length() / 0.8).min(1.0);
        for i in 0..2 {
            let a = (thigh_x[1 - i] - 0.1) * k[13] * walk;
            want[[6, 10][i]].x += a.clamp(-0.45, 0.6);
            want[[7, 11][i]].x += 0.25 * walk + 0.4 * a.max(0.0);
            let d = q_face.conjugate() * alarm;
            want[[6, 10][i]].x += k[36] * d.z.abs();
            want[[6, 10][i]].y += k[37] * (d.x.abs() + 0.4 * d.z.abs());
            want[[7, 11][i]].x += 0.8 * k[36] * d.length();
        }

        // Torque that holds the limbs up and passes the ground force through the body.
        let (c0, over) = (s.com, (floor + high - s.o[0].y).clamp(-0.1, 0.1));
        let up_force = p.weight * (1.0 + (k[16] * over * if over < 0.0 { k[33] } else { 1.0 } - 0.35 * s.vel.y * k[16].sqrt()) / G).clamp(0.5, 1.6);
        for j in 0..JOINTS {
            let sg = j + 1;
            let at = s.o[sg];
            let mut t = V3::ZERO;
            for b in below(sg) { t += (s.x[b] - at).cross(v3(0.0, w.bodies[p.seg[b] as usize].m * G, 0.0)); }
            if sg >= 14 {
                let i = if sg < 18 { 0 } else { 1 };
                if sg != 17 && sg != 21 && share[i] > 0.0 && s.load[i] > 0.02 {
                    let d = c0 - leg_cop[i];
                    let f = v3(d.x / h, 1.0, d.z / h) * (up_force * share[i]);
                    t -= (v3(leg_cop[i].x, floor, leg_cop[i].z) - at).cross(f);
                }
            }
            let jt = &w.joints[p.joint[j] as usize];
            let ax = M3::from_quat(s.q[PARENT[sg]] * jt.fa);
            let l = ax.transpose() * t * k[8];
            let m = &p.muscles[j];
            for a in 0..3 { if m.kp[a] > 0.0 {
                let lim = if l[a] > 0.0 { m.tpos[a] } else { m.tneg[a] };
                want[j][a] += l[a].clamp(-lim, lim) / m.kp[a];
            } }
        }

        // Going down: let the legs fold, get the hands between the body and the floor, tuck the chin.
        if self.hope < 1.0 {
            let d = rot_y(-yaw_of(s.q[0])) * self.fall;
            let mut g = vec![V3::ZERO; JOINTS];
            let (f, b) = (d.z.max(0.0), (-d.z).max(0.0));
            for (j, v) in [(0, 0.12), (1, 0.12), (2, 0.1), (3, 0.35), (4, 0.25)] { g[j].x = v * (b + 0.3 * d.x.abs()) - if j > 2 { 0.5 * v * f } else { 0.0 }; }
            for i in 0..2 {
                let near = (d.x * side(i)).max(0.0);
                g[[6, 10][i]] = v3(1.25 * f - 0.75 * b + 0.3 * near, -0.35 - 0.5 * near, 0.0);
                if let Some(n) = p.act.iter().position(|&a| a == ([6, 10][i], 1)) { g[[6, 10][i]].y = p.rest_c[n] * (1.0 - 1.4 * near); }
                g[[7, 11][i]].x = 0.45;
                g[[8, 12][i]].x = -0.6;
                g[LEG[i] - 1].x = 0.55 + 0.4 * b;
                g[LEG[i]].x = 0.8;
            }
            for j in 0..JOINTS { want[j] = want[j] * self.hope + g[j] * (1.0 - self.hope); }
        }
        self.firm = if self.mode == Mode::Stand && !moving { 1.0 } else { k[26] };
        self.want.clear();
        for &(j, a) in &p.act { self.want.push(want[j][a]); }
    }
}

/// Hip, knee and ankle coordinates that bring the ankle to `target` with the foot turned to `q_foot`.
pub fn reach_leg(p: &Person, w: &World, s: usize, q_p: Q, hip: V3, target: V3, q_foot: Q) -> [V3; 3] {
    let d = &p.def;
    let a = d.joint(s + 1) - d.joint(s);
    let b = d.joint(s + 2) - d.joint(s + 1);
    let fk = w.joints[p.joint[s] as usize].fa;
    let ax = fk * V3::X;
    let to = target - hip;
    // |a + R(θ) b|² as a function of knee flexion.
    let along = ax * b.dot(ax);
    let (b1, b2) = (b - along, ax.cross(b));
    let (e, f) = (a.dot(b1), a.dot(b2));
    let c = (to.length_squared() - a.length_squared() - b.length_squared()) * 0.5 - a.dot(along);
    let r = (e * e + f * f).sqrt();
    let knee = (atan2(f, e) + acos((c / r).clamp(-1.0, 1.0))).clamp(0.03, 2.3);
    let rk = qexp(ax * knee);
    let u = (a + rk * b).normalize();
    let g = to.normalize_or(-V3::Y);
    // Knee points where the foot points.
    let fwd = q_foot * V3::Z;
    let basis = |x: V3, z: V3| { let s = x.cross(z).normalize(); M3::from_cols(x, s, x.cross(s)) };
    let q_t = Q::from_mat3(&(basis(g, fwd) * basis(u, V3::Z).transpose())).normalize();
    let at = |n: usize, rel: Q| { let f = w.joints[p.joint[n - 1] as usize].fa; swing_twist((f.conjugate() * rel * f).normalize()).0 };
    let q_s = q_t * rk;
    [at(s, q_p.conjugate() * q_t), at(s + 1, rk), at(s + 2, q_s.conjugate() * q_foot)]
}
