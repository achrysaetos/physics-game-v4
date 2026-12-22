//! Chains of joints: where they put a hand or a head, which coordinates reach a goal, and the torque that
//! carries a planned movement.
use super::*;

pub const MAX: usize = 4;

/// Up to four joints in a row, by muscle index, starting from the segment `root`.
#[derive(Clone, Debug)]
pub struct Chain {
    pub root: usize,
    pub joints: Vec<usize>,
    frames: Vec<Q>,
    /// Joint centre in the frame of the segment before it.
    offs: Vec<V3>,
    pub dofs: Vec<(usize, usize)>,
    pub lo: Vec<V3>,
    pub hi: Vec<V3>,
}

/// A chain at given coordinates. `q`, `o` are rotation and joint centre of each segment, `ax` how it turns per unit of each coordinate.
#[derive(Clone, Copy, Debug)]
pub struct Laid { pub q: [Q; MAX], pub o: [V3; MAX], pub ax: [[V3; 3]; MAX] }

/// Where the last segment should be. Weights are one over the error that counts as one.
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    /// Point of the last segment, in its own frame, and where it should be.
    pub point: V3,
    pub at: V3,
    pub q: Q,
    pub w_at: f64,
    pub w_q: V3,
    /// Gentle pull on the second joint's far end, what keeps elbows down.
    pub elbow: V3,
    /// Direction the elbow has to go to clear the ribs, times how much that weighs, and how far.
    pub clear: V3,
    pub short: f64,
}

pub const DOFS: usize = 9;

/// Something the last segment carries: mass, centre in world axes, how much of its turning inertia is felt, and a force
/// it needs besides its weight.
#[derive(Clone, Copy, Debug, Default)]
pub struct Load { pub m: f64, pub at: V3, pub turn: f64, pub force: V3 }

/// Solve `a x = b` with some of the unknowns given.
fn solve(a: &[[f64; DOFS]; DOFS], b: &[f64; DOFS], given: &[Option<f64>; DOFS], n: usize) -> [f64; DOFS] {
    let mut l = [[0.0f64; DOFS]; DOFS];
    let mut x = [0.0f64; DOFS];
    for k in 0..n {
        if let Some(g) = given[k] { l[k][k] = 1.0; x[k] = g; continue; }
        x[k] = b[k];
        for m in 0..n { if let Some(g) = given[m] { x[k] -= a[k][m] * g; } }
        for m in 0..=k {
            if given[m].is_some() { continue; }
            let mut s = a[k][m];
            for t in 0..m { s -= l[k][t] * l[m][t]; }
            l[k][m] = if k == m { s.max(1e-12).sqrt() } else { s / l[m][m] };
        }
    }
    for k in 0..n { let mut s = x[k]; for t in 0..k { s -= l[k][t] * x[t]; } x[k] = s / l[k][k]; }
    for k in (0..n).rev() { let mut s = x[k]; for t in k + 1..n { s -= l[t][k] * x[t]; } x[k] = s / l[k][k]; }
    x
}

impl Chain {
    pub fn new(p: &Person, w: &World, root: usize, joints: &[usize]) -> Self {
        let j = |i: usize| &w.joints[p.joint[i] as usize];
        let mut dofs = vec![];
        for (n, &i) in joints.iter().enumerate() { for k in 0..3 { if p.act.contains(&(i, k)) { dofs.push((n, k)); } } }
        assert!(dofs.len() <= DOFS);
        let mut from = root;
        let offs = joints.iter().map(|&i| { let o = p.def.joint(i + 1) - p.def.joint(from); from = i + 1; o }).collect();
        Chain { root, frames: joints.iter().map(|&i| j(i).fa).collect(), offs, dofs, lo: joints.iter().map(|&i| j(i).lo).collect(), hi: joints.iter().map(|&i| j(i).hi).collect(), joints: joints.to_vec() }
    }

    pub fn len(&self) -> usize { self.joints.len() }

    pub fn lay(&self, root: &Pose, c: &[V3; MAX]) -> Laid {
        let mut l = Laid { q: [Q::IDENTITY; MAX], o: [V3::ZERO; MAX], ax: [[V3::ZERO; 3]; MAX] };
        let (mut q, mut o) = (root.rotation, root.translation);
        for i in 0..self.len() {
            o += q * self.offs[i];
            let rq = q * self.frames[i];
            let sv = v3(c[i].x, c[i].y, 0.0);
            let t2 = sv.length_squared();
            let t = t2.sqrt();
            let (k1, k2) = if t < 1e-3 { (0.5 - t2 / 24.0, 1.0 / 6.0 - t2 / 120.0) } else { ((1.0 - cos(t)) / t2, (t - sin(t)) / (t2 * t)) };
            let jl = |e: V3| { let x = sv.cross(e); e + x * k1 + sv.cross(x) * k2 };
            let s = qexp(sv);
            l.ax[i] = [rq * jl(V3::X), rq * jl(V3::Y), rq * (s * V3::Z)];
            q = (rq * s * qexp(v3(0.0, 0.0, c[i].z)) * self.frames[i].conjugate()).normalize();
            l.q[i] = q;
            l.o[i] = o;
        }
        l
    }

    /// Move `c` toward the goal: damped least squares, starting from where it is. `rest` settles what the goal leaves open.
    pub fn reach(&self, root: &Pose, c: &mut [V3; MAX], rest: &[V3; MAX], ease: &[f64; MAX], g: &Goal, rounds: usize) -> Laid {
        let n = self.dofs.len();
        let end = self.len() - 1;
        for _ in 0..rounds {
            let l = self.lay(root, c);
            let p = l.o[end] + l.q[end] * g.point;
            let ep = (g.at - p) * g.w_at;
            let ep = ep * (1.0 / (ep.length() / 12.0).max(1.0));
            let er = qlog(g.q * l.q[end].conjugate());
            let er = er * (0.8 / er.length().max(0.8));
            // Rotation errors are weighed in the goal's own axes.
            let gq = M3::from_quat(g.q);
            let er = gq.transpose() * er * g.w_q;
            let mut a = [[0.0f64; DOFS]; DOFS];
            let mut b = [0.0f64; DOFS];
            let mut jv = [(V3::ZERO, V3::ZERO); DOFS];
            let mut je = [0.0f64; DOFS];
            for (k, &(i, d)) in self.dofs.iter().enumerate() {
                let ax = l.ax[i][d];
                jv[k] = (ax.cross(p - l.o[i]) * g.w_at, gq.transpose() * ax * g.w_q);
                b[k] = jv[k].0.dot(ep) + jv[k].1.dot(er);
                if g.elbow != V3::ZERO && i == 1 { b[k] += ax.cross(l.o[2] - l.o[i]).dot(g.elbow); }
                if i == 1 && g.clear != V3::ZERO { je[k] = ax.cross(l.o[2] - l.o[i]).dot(g.clear); b[k] += je[k] * g.clear.length() * g.short; }
            }
            for (k, &(i, d)) in self.dofs.iter().enumerate() {
                for m in 0..=k { a[k][m] = jv[k].0.dot(jv[m].0) + jv[k].1.dot(jv[m].1) + je[k] * je[m]; a[m][k] = a[k][m]; }
                a[k][k] += ease[i] + 1.5;
                b[k] += ease[i] * (rest[i][d] - c[i][d]);
            }
            // A joint that the step would take past its stop goes to the stop, and the others make up for it.
            let mut stop = [None; DOFS];
            for round in 0..5 {
                let x = solve(&a, &b, &stop, n);
                let mut again = false;
                for (k, &(i, d)) in self.dofs.iter().enumerate() {
                    let (lo, hi) = (self.lo[i][d] + 0.06 - c[i][d], self.hi[i][d] - 0.06 - c[i][d]);
                    if stop[k].is_none() && (x[k] > hi || x[k] < lo) { stop[k] = Some(x[k].clamp(lo, hi)); again = true; }
                }
                if !again || round == 4 {
                    for (k, &(i, d)) in self.dofs.iter().enumerate() { c[i][d] = (c[i][d] + x[k].clamp(-0.5, 0.5)).clamp(self.lo[i][d] + 0.06, self.hi[i][d] - 0.06); }
                    break;
                }
            }
        }
        self.lay(root, c)
    }

    /// Joint torques for coordinates moving at `v`, `a` against gravity, with `load` carried by the last segment.
    pub fn torque(&self, p: &Person, w: &World, l: &Laid, v: &[V3; MAX], a: &[V3; MAX], load: &Load) -> [V3; MAX] {
        let n = self.len();
        let (mut om, mut al, mut acc) = (V3::ZERO, V3::ZERO, v3(0.0, G, 0.0));
        let mut fs = [(V3::ZERO, V3::ZERO, V3::ZERO); MAX];
        let turn = |i: usize, x: &V3| l.ax[i][0] * x.x + l.ax[i][1] * x.y + l.ax[i][2] * x.z;
        for i in 0..n {
            if i > 0 { let r = l.o[i] - l.o[i - 1]; acc += al.cross(r) + om.cross(om.cross(r)); }
            let vi = turn(i, &v[i]);
            al += turn(i, &a[i]) + om.cross(vi);
            om += vi;
            let b = &w.bodies[p.seg[self.joints[i] + 1] as usize];
            let r = l.q[i] * b.com;
            let f = (acc + al.cross(r) + om.cross(om.cross(r))) * b.m;
            let rot = M3::from_quat(l.q[i]);
            let ib = rot * b.inertia * rot.transpose();
            fs[i] = (f, ib * al + om.cross(ib * om), l.o[i] + r);
        }
        let mut out = [V3::ZERO; MAX];
        let (mut f, mut t, mut at) = (V3::ZERO, V3::ZERO, V3::ZERO);
        if load.m > 0.0 {
            let r = load.at - l.o[n - 1];
            f = (acc + al.cross(r) + om.cross(om.cross(r))) * load.m + load.force;
            t = al * load.turn;
            at = load.at;
        }
        for i in (0..n).rev() {
            let (fi, ti, ci) = fs[i];
            t += (at - l.o[i]).cross(f) + (ci - l.o[i]).cross(fi) + ti;
            f += fi;
            at = l.o[i];
            out[i] = v3(l.ax[i][0].dot(t), l.ax[i][1].dot(t), l.ax[i][2].dot(t));
        }
        out
    }
}

/// Coordinates a chain is meant to have, with their speed and acceleration.
#[derive(Clone, Copy, Debug)]
pub struct Plan { pub c: [V3; MAX], pub v: [V3; MAX], pub a: [V3; MAX] }

impl Plan {
    pub fn still(c: [V3; MAX]) -> Self { Plan { c, v: [V3::ZERO; MAX], a: [V3::ZERO; MAX] } }

    /// The plan one control step later, when the coordinates should be `c`.
    pub fn next(&self, c: &[V3; MAX], n: usize, dt: f64) -> Self {
        let k = (dt / 0.016).min(1.0);
        let mut p = Plan { c: *c, ..*self };
        for i in 0..n {
            p.v[i] += ((c[i] - self.c[i]) / dt - self.v[i]) * k;
            p.a[i] += (((p.v[i] - self.v[i]) / dt).clamp(V3::splat(-120.0), V3::splat(120.0)) - self.a[i]) * k;
        }
        p
    }
}

/// Give a chain's muscles their targets and the torque the planned motion needs, ahead of the lag of activation.
/// `eager` is the share of the planned acceleration that is paid for in advance, all of it on a deliberate throw. A
/// chain that rides on a swaying body only leads its own speed by `lead`, or it would drive the sway on. `taken` is how
/// far the chain is taken over from whoever else moves it.
#[derive(Clone, Copy, Debug)]
pub struct Drive { pub eager: f64, pub lead: f64, pub taken: f64 }

pub fn drive(p: &mut Person, w: &World, ch: &Chain, plan: &Plan, l: &Laid, load: &Load, d: Drive) {
    const LAG: f64 = 0.040;
    /// The torque comes through the same lag and cannot be led without noise, so the arm follows its plan this much
    /// late, or it would brake after it has arrived.
    const LATE: f64 = 0.028;
    let tau = ch.torque(p, w, l, &plan.v, &plan.a.map(|a| a * d.eager), load);
    for i in 0..ch.len() {
        let n = ch.joints[i];
        let j = &w.joints[p.joint[n] as usize];
        let v = plan.v[i] * d.lead;
        let m = &mut p.muscles[n];
        let slow = j.kd + j.damp + j.kp * p.reflex_gain * m.quick;
        m.over = plan.c[i] + v * (LAG - LATE);
        m.over_w = V3::splat(d.taken);
        m.push = (tau[i] + slow * v) * d.taken;
    }
}
