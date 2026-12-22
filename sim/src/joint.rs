use crate::body::Kin;
use crate::math::*;

/// Ball joint between a parent and a child with anatomical coordinates
/// `c = (swing x, swing y, twist)` about the joint frame, muscles and end stops.
///
/// Muscles and end stops act on the coordinates themselves, so a torque limit
/// means the same thing in every pose.
#[derive(Clone, Debug)]
pub struct Joint {
    pub a: u32,
    pub b: u32,
    pub la: V3,
    pub lb: V3,
    pub fa: Q,
    pub fb: Q,
    pub lo: V3,
    pub hi: V3,
    /// Tissue stiffness that starts `soft` radians before each end stop.
    pub soft: f64,
    pub k_soft: V3,
    pub damp: V3,
    pub target: V3,
    pub kp: V3,
    pub kd: V3,
    /// Largest muscle torque in the negative and positive direction of each coordinate.
    pub tneg: V3,
    pub tpos: V3,
    pub alive: bool,

    pub c: V3,
    pub cdot: V3,
    /// Muscle torque applied over the last base step.
    pub tau: V3,

    lp: V3,
    lm: V3,
    ls: V3,
    ra: V3,
    rb: V3,
    minv: M3,
    pg: f64,
    pb: f64,
    rows: [V3; 3],
    ia: [V3; 3],
    ib: [V3; 3],
    k: V3,
    err: V3,
    pace: f64,
}

pub struct JointRates {
    pub h: f64,
    pub point_hz: f64,
    pub stop_hz: f64,
}

pub fn swing_twist(q: Q) -> (V3, Q) {
    let q = if q.w < 0.0 { Q::from_xyzw(-q.x, -q.y, -q.z, -q.w) } else { q };
    let n = (q.z * q.z + q.w * q.w).sqrt();
    if n < 1e-9 {
        let s = qlog(Q::from_xyzw(q.x, q.y, 0.0, 0.0).normalize());
        return (v3(s.x, s.y, 0.0), Q::from_xyzw(q.x, q.y, 0.0, 0.0).normalize());
    }
    let t = Q::from_xyzw(0.0, 0.0, q.z / n, q.w / n);
    let s = q * t.conjugate();
    let sv = qlog(s);
    (v3(sv.x, sv.y, 2.0 * atan2(q.z, q.w)), s)
}

pub fn from_swing_twist(c: V3) -> Q {
    qexp(v3(c.x, c.y, 0.0)) * qexp(v3(0.0, 0.0, c.z))
}

impl Joint {
    pub fn new(a: u32, b: u32, la: V3, lb: V3, fa: Q, fb: Q) -> Self {
        let z = V3::ZERO;
        Joint {
            a, b, la, lb, fa, fb,
            lo: V3::splat(-PI), hi: V3::splat(PI), soft: 0.0, k_soft: z, damp: z,
            target: z, kp: z, kd: z, tneg: z, tpos: z, alive: true,
            c: z, cdot: z, tau: z, lp: z, lm: z, ls: z, ra: z, rb: z,
            minv: M3::IDENTITY, pg: 0.0, pb: 0.0, rows: [z; 3], ia: [z; 3], ib: [z; 3], k: V3::ONE, err: z, pace: 1.0,
        }
    }

    pub fn coords(&self, a: &Kin, b: &Kin) -> V3 {
        swing_twist((a.q * self.fa).conjugate() * (b.q * self.fb)).0
    }

    pub fn clear_impulses(&mut self) {
        self.lp = V3::ZERO;
        self.lm = V3::ZERO;
        self.ls = V3::ZERO;
    }

    /// The same impulses for steps of another length, given in base steps.
    pub fn pace(&mut self, steps: f64) {
        if steps == self.pace { return; }
        let k = steps / self.pace;
        self.lp *= k;
        self.lm *= k;
        self.ls *= k;
        self.pace = steps;
    }

    pub fn prepare(&mut self, a: &Kin, b: &Kin, r: &JointRates) {
        let h = r.h;
        self.ra = a.rot * self.la;
        self.rb = b.rot * self.lb;
        let sa = skew(self.ra);
        let sb = skew(self.rb);
        let mut k = M3::from_diagonal(V3::splat(a.im + b.im));
        k -= sa * a.ii * sa;
        k -= sb * b.ii * sb;
        let tr = (k.x_axis.x + k.y_axis.y + k.z_axis.z) / 3.0;
        if tr <= 0.0 { return; }
        let w = 2.0 * PI * r.point_hz;
        let (kp, kd) = (w * w / tr, 2.0 * w / tr);
        self.pg = 1.0 / (h * (kd + h * kp));
        self.pb = kp / (kd + h * kp);
        self.minv = (k + M3::from_diagonal(V3::splat(self.pg))).inverse();

        let qp = a.q * self.fa;
        let (c, s) = swing_twist(qp.conjugate() * (b.q * self.fb));
        self.c = c;
        let sv = v3(c.x, c.y, 0.0);
        let t2 = sv.length_squared();
        let t = t2.sqrt();
        let (k1, k2) = if t < 1e-3 { (0.5 - t2 / 24.0, 1.0 / 6.0 - t2 / 120.0) } else { ((1.0 - cos(t)) / t2, (t - sin(t)) / (t2 * t)) };
        let jl = |e: V3| { let x = sv.cross(e); e + x * k1 + sv.cross(x) * k2 };
        let (a1, a2, a3) = (jl(V3::X), jl(V3::Y), s * V3::Z);
        let c23 = a2.cross(a3);
        let mut det = a1.dot(c23);
        if det.abs() < 0.05 { det = 0.05 * if det < 0.0 { -1.0 } else { 1.0 }; }
        let rq = M3::from_quat(qp);
        self.rows = [rq * (c23 / det), rq * (a3.cross(a1) / det), rq * (a1.cross(a2) / det)];
        for i in 0..3 {
            self.ia[i] = a.ii * self.rows[i];
            self.ib[i] = b.ii * self.rows[i];
            self.k[i] = self.rows[i].dot(self.ia[i] + self.ib[i]).max(1e-9);
        }
    }

    #[inline]
    pub fn warm(&mut self, a: &mut Kin, b: &mut Kin) {
        self.ra = a.rot * self.la;
        self.rb = b.rot * self.lb;
        self.err = b.x + self.rb - a.x - self.ra;
        let p = self.lp;
        a.v -= p * a.im;
        b.v += p * b.im;
        let l = self.lm + self.ls;
        a.w -= a.ii * self.ra.cross(p) + self.ia[0] * l.x + self.ia[1] * l.y + self.ia[2] * l.z;
        b.w += b.ii * self.rb.cross(p) + self.ib[0] * l.x + self.ib[1] * l.y + self.ib[2] * l.z;
    }

    #[inline]
    pub fn solve(&mut self, a: &mut Kin, b: &mut Kin, r: &JointRates) {
        let h = r.h;
        for i in 0..3 {
            let row = self.rows[i];
            let k = self.k[i];
            let mut rel = row.dot(b.w - a.w);
            let mut dl = 0.0;
            // End stop and passive tissue.
            {
                let c = self.c[i];
                let (lo, hi) = (self.lo[i], self.hi[i]);
                let mut kd = self.damp[i];
                let mut kp = 0.0;
                let mut e = 0.0;
                if hi - lo < 1e-6 {
                    let w = 2.0 * PI * r.stop_hz;
                    kp = w * w / k;
                    kd += 2.0 * w / k;
                    e = c - lo;
                } else {
                    let (over, sgn) = if c > hi - self.soft { (c - (hi - self.soft), 1.0) } else if c < lo + self.soft { (lo + self.soft - c, -1.0) } else { (0.0, 0.0) };
                    if over > 0.0 {
                        let x = (over / self.soft.max(1e-6)).min(2.0);
                        kp = self.k_soft[i] * x;
                        kd += 0.05 * kp;
                        e = sgn * over;
                        if over > self.soft {
                            let w = 2.0 * PI * r.stop_hz;
                            let kh = w * w / k;
                            let q = ((over - self.soft) / 0.05).min(1.0);
                            kp += kh * q;
                            kd += 2.0 * 0.7 * w / k * q;
                        }
                    }
                }
                if kd > 0.0 || kp > 0.0 {
                    let d = kd + h * kp;
                    let g = 1.0 / (h * d);
                    let x = -(rel + kp / d * e + g * self.ls[i]) / (k + g);
                    self.ls[i] += x;
                    dl += x;
                    rel += k * x;
                } else if self.ls[i] != 0.0 {
                    dl -= self.ls[i];
                    rel -= k * self.ls[i];
                    self.ls[i] = 0.0;
                }
            }
            let (kp, kd) = (self.kp[i], self.kd[i]);
            if kp > 0.0 || kd > 0.0 {
                let d = kd + h * kp;
                let g = 1.0 / (h * d);
                let old = self.lm[i];
                let x = old - (rel + kp / d * (self.c[i] - self.target[i]) + g * old) / (k + g);
                self.lm[i] = x.clamp(-self.tneg[i] * h, self.tpos[i] * h);
                dl += self.lm[i] - old;
            } else if self.lm[i] != 0.0 {
                dl -= self.lm[i];
                self.lm[i] = 0.0;
            }
            a.w -= self.ia[i] * dl;
            b.w += self.ib[i] * dl;
        }
        let vrel = b.v + b.w.cross(self.rb) - a.v - a.w.cross(self.ra);
        let p = self.minv * -(vrel + self.err * self.pb + self.lp * self.pg);
        self.lp += p;
        a.v -= p * a.im;
        b.v += p * b.im;
        a.w -= a.ii * self.ra.cross(p);
        b.w += b.ii * self.rb.cross(p);
    }

    pub fn finish(&mut self, a: &Kin, b: &Kin, h: f64) {
        let w = b.w - a.w;
        self.cdot = v3(self.rows[0].dot(w), self.rows[1].dot(w), self.rows[2].dot(w));
        self.tau = self.lm / h;
        // Between Jacobian refreshes the coordinates follow their rates.
        self.c += self.cdot * h;
    }
}

/// Six-axis hold with a force and a torque budget: a hand round a grip, a hand on a railing,
/// or the player's drag tool. Beyond the budget it slips and stays slipped.
#[derive(Clone, Debug)]
pub struct Hold {
    pub a: u32,
    pub b: u32,
    pub la: V3,
    pub lb: V3,
    /// Orientation of b relative to a when at rest.
    pub q_ab: Q,
    pub k: f64,
    pub c: f64,
    pub ka: f64,
    pub ca: f64,
    pub f_max: f64,
    pub t_max: f64,
    pub alive: bool,
    /// Velocity of the place on `a`, on top of that of `a` itself: a hand on its way.
    pub run: V3,
    /// How far past its budget it was pulled in the last step, 0 when holding.
    pub slip: f64,
    lp: V3,
    lw: V3,
    ra: V3,
    rb: V3,
    pace: f64,
}

impl Hold {
    pub fn new(a: u32, b: u32, la: V3, lb: V3, q_ab: Q) -> Self {
        Hold { a, b, la, lb, q_ab, k: 4.0e4, c: 120.0, ka: 60.0, ca: 0.6, f_max: 300.0, t_max: 12.0, alive: true, run: V3::ZERO, slip: 0.0, lp: V3::ZERO, lw: V3::ZERO, ra: V3::ZERO, rb: V3::ZERO, pace: 1.0 }
    }

    /// Force and torque it holds with, `h` being the base step.
    pub fn force(&self, h: f64) -> V3 { self.lp / (h * self.pace) }
    pub fn torque(&self, h: f64) -> V3 { self.lw / (h * self.pace) }

    pub fn pace(&mut self, steps: f64) {
        if steps == self.pace { return; }
        let k = steps / self.pace;
        self.lp *= k;
        self.lw *= k;
        self.pace = steps;
    }

    pub fn warm(&mut self, a: &mut Kin, b: &mut Kin) {
        self.ra = a.rot * self.la;
        self.rb = b.rot * self.lb;
        a.v -= self.lp * a.im;
        b.v += self.lp * b.im;
        a.w -= a.ii * (self.ra.cross(self.lp) + self.lw);
        b.w += b.ii * (self.rb.cross(self.lp) + self.lw);
    }

    pub fn solve(&mut self, a: &mut Kin, b: &mut Kin, h: f64) {
        self.slip = 0.0;
        if self.t_max > 0.0 {
            let err = qlog(b.q * (a.q * self.q_ab).conjugate());
            let d = self.ca + h * self.ka;
            let g = 1.0 / (h * d);
            let k = a.ii + b.ii + M3::from_diagonal(V3::splat(g));
            let x = k.inverse() * -((b.w - a.w) + err * (self.ka / d) + self.lw * g);
            let old = self.lw;
            let mut n = old + x;
            let lim = self.t_max * h;
            let l = n.length();
            if l > lim {
                n *= lim / l;
                self.slip = l / lim - 1.0;
                // Rotate the rest pose toward where the object has been dragged.
                let keep = self.t_max / self.ka;
                if err.length() > keep {
                    let e2 = err * (1.0 - keep / err.length());
                    self.q_ab = (a.q.conjugate() * qexp(e2) * a.q * self.q_ab).normalize();
                }
            }
            self.lw = n;
            let d = n - old;
            a.w -= a.ii * d;
            b.w += b.ii * d;
        }
        let err = b.x + self.rb - a.x - self.ra;
        let d = self.c + h * self.k;
        let g = 1.0 / (h * d);
        let sa = skew(self.ra);
        let sb = skew(self.rb);
        let k = M3::from_diagonal(V3::splat(a.im + b.im + g)) - sa * a.ii * sa - sb * b.ii * sb;
        let vrel = b.v + b.w.cross(self.rb) - a.v - a.w.cross(self.ra) - self.run;
        let x = k.inverse() * -(vrel + err * (self.k / d) + self.lp * g);
        let old = self.lp;
        let mut n = old + x;
        let lim = self.f_max * h;
        let l = n.length();
        if l > lim {
            n *= lim / l;
            self.slip = self.slip.max(l / lim - 1.0);
            let keep = self.f_max / self.k;
            if err.length() > keep {
                self.la += a.rot.transpose() * (err * (1.0 - keep / err.length()));
            }
        }
        self.lp = n;
        let p = n - old;
        a.v -= p * a.im;
        b.v += p * b.im;
        a.w -= a.ii * self.ra.cross(p);
        b.w += b.ii * self.rb.cross(p);
    }
}
