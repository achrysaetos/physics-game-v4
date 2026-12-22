//! Sixteen people at once, one per lane, for training. The same joints, muscles, delays and contacts as
//! `World`, in f32, each person alone among up to `PLANES` flat surfaces. Needs AVX-512:
//! build with RUSTFLAGS="-C target-cpu=native". Knows nothing of rewards or observations.
pub mod clips;
pub mod dream;
pub mod follow;
pub mod nn;
pub mod tape;
pub mod show;
pub mod simd;

use crate::math::{self, V3};
use crate::person::{anatomy, self_collides, def::*, JOINTS};
use crate::world::World;
use simd::*;

pub const PLANES: usize = 3;
pub const POINTS: usize = 8;
pub const HULL: usize = 24;
const MARGIN: f32 = 0.004;
const REFLEX_S: f64 = 0.035;

#[derive(Clone, Copy, Debug)]
pub struct Rates { pub hz: f64, pub collide: u64, pub muscles: u64, pub passes: u64 }

impl Rates {
    pub fn at(hz: f64) -> Self {
        Rates { hz, collide: (hz / 250.0).round().max(1.0) as u64, muscles: (hz / 500.0).round().max(1.0) as u64, passes: 2 }
    }
}

/// Rounded stand-in for one segment, for contact between parts of the same body.
#[derive(Clone, Copy, Default, Debug)]
pub struct Rod { pub a: [f32; 3], pub b: [f32; 3], pub r: f32 }

/// Everything about one body that does not change while it moves. Read off a real `Person`.
#[derive(Clone)]
pub struct Shape {
    pub mass: f32,
    pub m: [f32; SEGS],
    pub inertia: [[f32; 6]; SEGS],
    /// Centre of mass from the segment's joint, in rest axes.
    pub com: [[f32; 3]; SEGS],
    /// Joint centre of each segment from its parent's, in rest axes.
    pub off: [[f32; 3]; SEGS],
    pub la: [[f32; 3]; JOINTS],
    pub lb: [[f32; 3]; JOINTS],
    pub f: [[f32; 4]; JOINTS],
    pub lo: [[f32; 3]; JOINTS],
    pub hi: [[f32; 3]; JOINTS],
    pub k_soft: [[f32; 3]; JOINTS],
    pub damp: [[f32; 3]; JOINTS],
    pub kp: [[f32; 3]; JOINTS],
    pub kd: [[f32; 3]; JOINTS],
    pub tneg: [[f32; 3]; JOINTS],
    pub tpos: [[f32; 3]; JOINTS],
    pub vmax: [f32; JOINTS],
    pub dry: [f32; JOINTS],
    pub hull: [[[f32; 3]; HULL]; SEGS],
    pub rod: [Rod; SEGS],
    pub leg: f32,
    pub height: f32,
    pub act: Vec<(usize, usize)>,
    pub rest_c: Vec<f32>,
    pub scale: Vec<f32>,
}

fn f3(v: V3) -> [f32; 3] { [v.x as f32, v.y as f32, v.z as f32] }
fn d3(v: [f32; 3]) -> V3 { math::v3(v[0] as f64, v[1] as f64, v[2] as f64) }

impl Shape {
    pub fn of(w: &World, person: usize) -> Self {
        let p = &w.people[person];
        let z = [[0f32; 3]; JOINTS];
        let mut s = Shape {
            mass: p.def.mass as f32, m: [0.0; SEGS], inertia: [[0.0; 6]; SEGS], com: [[0.0; 3]; SEGS], off: [[0.0; 3]; SEGS], la: z, lb: z, f: [[0.0; 4]; JOINTS],
            lo: z, hi: z, k_soft: z, damp: z, kp: z, kd: z, tneg: z, tpos: z, vmax: [0.0; JOINTS], dry: [0.0; JOINTS], hull: [[[0.0; 3]; HULL]; SEGS], rod: [Rod::default(); SEGS],
            leg: p.leg as f32, height: p.def.height as f32, act: p.act.clone(), rest_c: p.rest_c.iter().map(|x| *x as f32).collect(), scale: p.scale.iter().map(|x| *x as f32).collect(),
        };
        for i in 0..SEGS {
            let b = &w.bodies[p.seg[i] as usize];
            s.m[i] = b.m as f32;
            let m = b.inertia;
            s.inertia[i] = [m.x_axis.x, m.y_axis.y, m.z_axis.z, m.y_axis.x, m.z_axis.x, m.z_axis.y].map(|x| x as f32);
            s.com[i] = f3(b.com);
            if i > 0 { s.off[i] = f3(p.def.joint(i) - p.def.joint(PARENT[i])); }
            let c = &w.colliders[b.colliders[0] as usize];
            let v = c.verts.as_ref().expect("segment hull");
            for k in 0..HULL { s.hull[i][k] = f3(c.local.transform_point(v[k % v.len()])); }
            s.rod[i] = rod(i, &v.iter().map(|q| c.local.transform_point(*q)).collect::<Vec<_>>(), p.def.tip(i) - p.def.joint(i), b.com);
        }
        for j in 0..JOINTS {
            let q = &w.joints[p.joint[j] as usize];
            let m = &p.muscles[j];
            s.la[j] = f3(q.la);
            s.lb[j] = f3(q.lb);
            s.f[j] = [q.fa.x, q.fa.y, q.fa.z, q.fa.w].map(|x| x as f32);
            s.lo[j] = f3(q.lo);
            s.hi[j] = f3(q.hi);
            s.k_soft[j] = f3(q.k_soft);
            s.damp[j] = f3(q.damp);
            s.kp[j] = f3(m.kp);
            s.kd[j] = f3(m.kd);
            s.tneg[j] = f3(m.tneg);
            s.tpos[j] = f3(m.tpos);
            s.vmax[j] = m.vmax as f32;
            s.dry[j] = m.dry as f32;
        }
        s
    }
}

fn rod(s: usize, p: &[V3], along: V3, com: V3) -> Rod {
    let (mut lo, mut hi) = (V3::splat(1e9), V3::splat(-1e9));
    for q in p { lo = lo.min(*q); hi = hi.max(*q); }
    let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    match s {
        // Trunk parts are wider than deep: a rod lying side to side.
        0..=3 => { let r = half.z * 0.96; let e = math::v3((half.x - r).max(0.0), 0.0, 0.0); Rod { a: f3(mid - e), b: f3(mid + e), r: r as f32 } }
        5 => { let r = half.x; let e = math::v3(0.0, (half.y - r).max(0.0), 0.0); Rod { a: f3(mid - e), b: f3(mid + e), r: (r * 1.08) as f32 } }
        FOOT_L | FOOT_R | TOES_L | TOES_R => { let r = half.x.min(half.y * 1.2) * 0.9; let e = math::v3(0.0, 0.0, (half.z - r).max(0.0)); Rod { a: f3(mid - e), b: f3(mid + e), r: r as f32 } }
        _ => {
            let l = along.length().max(1e-6);
            let u = along / l;
            let from = -com;
            let n = p.len() as f64;
            let c = p.iter().fold(V3::ZERO, |a, q| { let d = *q - from; a + d - u * d.dot(u) }) / n;
            let r = p.iter().map(|q| { let d = *q - from; (d - u * d.dot(u) - c).length() }).sum::<f64>() / n * if s == HAND_L || s == HAND_R { 0.72 } else { 0.97 };
            let (a, b) = p.iter().map(|q| (*q - from).dot(u)).fold((1e9f64, -1e9f64), |x, t| (x.0.min(t), x.1.max(t)));
            let (a, b) = ((a + r).min((a + b) * 0.5), (b - r).max((a + b) * 0.5));
            Rod { a: f3(from + c + u * a), b: f3(from + c + u * b), r: r as f32 }
        }
    }
}

/// One segment against one plane.
#[derive(Clone, Copy)]
struct Patch {
    n_pts: usize,
    id: [[u8; L]; POINTS],
    p: [V; POINTS],
    r: [V; POINTS],
    sep: [F; POINTS],
    ln: [F; POINTS],
    kn: [F; POINTS],
    hit: [M; POINTS],
    c: V,
    lt: V,
    d: V,
    ls: F,
    da: F,
    kt: F,
    ks: F,
    patch: F,
    touching: M,
}

const EMPTY: Patch = Patch {
    n_pts: 0, id: [[255; L]; POINTS], p: [V::ZERO; POINTS], r: [V::ZERO; POINTS], sep: [F::ONE; POINTS], ln: [F::ZERO; POINTS], kn: [F::ONE; POINTS], hit: [M::NONE; POINTS],
    c: V::ZERO, lt: V::ZERO, d: V::ZERO, ls: F::ZERO, da: F::ZERO, kt: F::ONE, ks: F::ONE, patch: F::ZERO, touching: M::NONE,
};

#[derive(Clone, Copy)]
struct Touch { a: u8, b: u8, give: f32, on: M, n: V, ra: V, rb: V, sep: F, ln: F, kn: F }

#[derive(Clone, Copy)]
struct Link {
    lp: V, lm: V, ls: V, ra: V, rb: V, err: V, minv: S, pg: F, pb: F, rows: [V; 3], ia: [V; 3], ib: [V; 3], k: [F; 3], ki: [F; 3],
}
const LINK: Link = Link { lp: V::ZERO, lm: V::ZERO, ls: V::ZERO, ra: V::ZERO, rb: V::ZERO, err: V::ZERO, minv: S::ZERO, pg: F::ZERO, pb: F::ZERO, rows: [V::ZERO; 3], ia: [V::ZERO; 3], ib: [V::ZERO; 3], k: [F::ONE; 3], ki: [F::ONE; 3] };

/// Sums since the last `clear_sums`, for rewards and senses.
#[derive(Clone)]
pub struct Sums {
    pub steps: f32,
    /// Outside force on each segment as a share of body weight, mean when divided by `steps`.
    pub load: [F; SEGS],
    pub peak: [F; SEGS],
    /// The part of `load` that the first plane, the floor, carries.
    pub floor: [F; SEGS],
    /// Sliding speed of each segment's contact, weighted by its load share.
    pub slip: [F; SEGS],
    /// Squared share of available muscle torque in use, summed over joints, and power given out over weight.
    pub effort: F,
    pub power: F,
    /// Horizontal push of the ground on the body as a share of weight, world axes.
    pub push: V,
}

pub struct Batch {
    pub rates: Rates,
    pub tick: u64,
    // Body constants.
    im: [F; SEGS], inertia: [S; SEGS], inv_i: [S; SEGS], hull: [[V; HULL]; SEGS],
    la: [V; JOINTS], lb: [V; JOINTS], fr: [Q; JOINTS], lo: [V; JOINTS], hi: [V; JOINTS], k_soft: [V; JOINTS], damp: [V; JOINTS],
    pub kp0: [V; JOINTS], pub kd0: [V; JOINTS], tneg0: [V; JOINTS], tpos0: [V; JOINTS], vmax: [F; JOINTS], dry: [F; JOINTS],
    rod_a: [V; SEGS], rod_b: [V; SEGS], rod_r: [F; SEGS],
    /// Distance of the furthest hull point from the centre of mass.
    bound: [F; SEGS],
    weight: F,
    /// Material pairs: sliding friction and stiffness of soles, skin and cloth on the planes.
    pub mu: [F; SEGS],
    hz: [F; SEGS],
    plane_n: [V; PLANES], plane_d: [F; PLANES], planes: usize,
    // Motion.
    pub x: [V; SEGS], pub q: [Q; SEGS], pub v: [V; SEGS], pub w: [V; SEGS],
    pub rot: [R; SEGS],
    ii: [S; SEGS],
    /// Outside force and torque on each segment, held until changed.
    pub force: [V; SEGS], pub torque: [V; SEGS],
    pushed: bool,
    // Joints and muscles.
    pub c: [V; JOINTS], pub cdot: [V; JOINTS], pub tau: [V; JOINTS],
    /// Where the nervous system wants each joint, and the same after activation lag.
    pub want: [V; JOINTS], pub lag: [V; JOINTS],
    /// Left leg, trunk, arms, right leg.
    pub brace: [F; 4], pub brace_lag: [F; 4],
    /// Share of the stretch reflex in each joint.
    pub quick: [F; JOINTS],
    pub cap: [F; JOINTS],
    pub tired_neg: [V; JOINTS], pub tired_pos: [V; JOINTS],
    pub tone: F, pub vigor: F, pub reflex_gain: f32,
    target: [V; JOINTS], kp: [V; JOINTS], kd: [V; JOINTS], tneg: [V; JOINTS], tpos: [V; JOINTS],
    past: Vec<[V; JOINTS]>, past_i: usize,
    link: [Link; JOINTS],
    patch: Vec<Patch>, active: Vec<u16>,
    touch: Vec<Touch>, touching: Vec<u16>,
    stale: bool,
    pub sums: Sums,
}

const SUMS: Sums = Sums { steps: 0.0, load: [F::ZERO; SEGS], peak: [F::ZERO; SEGS], floor: [F::ZERO; SEGS], slip: [F::ZERO; SEGS], effort: F::ZERO, power: F::ZERO, push: V::ZERO };

impl Batch {
    pub fn new(rates: Rates) -> Box<Self> {
        let h = 1.0 / rates.hz;
        let ring = ((REFLEX_S / (h * rates.muscles as f64)).round() as usize).max(1);
        let mut touch = vec![];
        for a in 0..SEGS { for b in a + 1..SEGS { if self_collides(a as u8, b as u8) {
            touch.push(Touch { a: a as u8, b: b as u8, give: anatomy::flesh_give(a as u8, b as u8) as f32, on: M::NONE, n: V::ZERO, ra: V::ZERO, rb: V::ZERO, sep: F::ONE, ln: F::ZERO, kn: F::ONE });
        } } }
        let zj = [V::ZERO; JOINTS];
        let mut plane_n = [V::ZERO; PLANES];
        plane_n[0] = V::of(0.0, 1.0, 0.0);
        let r1 = Q::ONE.mat();
        Box::new(Batch {
            rates, tick: 0, im: [F::ONE; SEGS], inertia: [S::ZERO; SEGS], inv_i: [S::ZERO; SEGS], hull: [[V::ZERO; HULL]; SEGS], la: zj, lb: zj, fr: [Q::ONE; JOINTS], lo: zj, hi: zj, k_soft: zj, damp: zj,
            kp0: zj, kd0: zj, tneg0: zj, tpos0: zj, vmax: [F::ONE; JOINTS], dry: [F::ZERO; JOINTS], rod_a: [V::ZERO; SEGS], rod_b: [V::ZERO; SEGS], rod_r: [F::ZERO; SEGS], bound: [F::ZERO; SEGS], weight: F::ONE,
            mu: [F::ONE; SEGS], hz: [F::of(45.0); SEGS], plane_n, plane_d: [F::ZERO; PLANES], planes: 1,
            x: [V::ZERO; SEGS], q: [Q::ONE; SEGS], v: [V::ZERO; SEGS], w: [V::ZERO; SEGS], rot: [r1; SEGS], ii: [S::ZERO; SEGS], force: [V::ZERO; SEGS], torque: [V::ZERO; SEGS], pushed: false,
            c: zj, cdot: zj, tau: zj, want: zj, lag: zj, brace: [F::ONE; 4], brace_lag: [F::ONE; 4], quick: [F::ONE; JOINTS], cap: [F::ONE; JOINTS], tired_neg: zj, tired_pos: zj, tone: F::ONE, vigor: F::ONE, reflex_gain: 0.03,
            target: zj, kp: zj, kd: zj, tneg: zj, tpos: zj, past: vec![zj; ring], past_i: 0, link: [LINK; JOINTS], patch: vec![EMPTY; SEGS * PLANES], active: vec![], touch, touching: vec![], stale: true, sums: SUMS,
        })
    }

    pub fn h(&self) -> f32 { (1.0 / self.rates.hz) as f32 }

    /// Put a body in a lane. `mats_mu` is the friction of soles, skin and cloth against the floor.
    pub fn load(&mut self, l: usize, s: &Shape, mats_mu: [f32; 3]) {
        for i in 0..SEGS {
            self.im[i].set(l, 1.0 / s.m[i]);
            let m = s.inertia[i];
            let t = S { xx: F::of(m[0]), yy: F::of(m[1]), zz: F::of(m[2]), xy: F::of(m[3]), xz: F::of(m[4]), yz: F::of(m[5]) };
            let v = t.inverse();
            for (d, s) in [(&mut self.inertia[i], t), (&mut self.inv_i[i], v)] {
                d.xx.set(l, s.xx.get(0)); d.yy.set(l, s.yy.get(0)); d.zz.set(l, s.zz.get(0)); d.xy.set(l, s.xy.get(0)); d.xz.set(l, s.xz.get(0)); d.yz.set(l, s.yz.get(0));
            }
            let mut far = 0f32;
            for k in 0..HULL {
                let p = s.hull[i][k];
                self.hull[i][k].set(l, p);
                far = far.max(p.iter().map(|x| x * x).sum::<f32>().sqrt());
            }
            self.bound[i].set(l, far);
            self.rod_a[i].set(l, s.rod[i].a);
            self.rod_b[i].set(l, s.rod[i].b);
            self.rod_r[i].set(l, s.rod[i].r);
            let kind = match i { FOOT_L | FOOT_R | TOES_L | TOES_R => 0, HEAD | HAND_L | HAND_R => 1, _ => 2 };
            self.mu[i].set(l, mats_mu[kind]);
            self.hz[i].set(l, if kind == 0 { 90.0 } else { 45.0 });
        }
        for j in 0..JOINTS {
            self.la[j].set(l, s.la[j]); self.lb[j].set(l, s.lb[j]); self.fr[j].set(l, s.f[j]); self.lo[j].set(l, s.lo[j]); self.hi[j].set(l, s.hi[j]);
            self.k_soft[j].set(l, s.k_soft[j]); self.damp[j].set(l, s.damp[j]); self.kp0[j].set(l, s.kp[j]); self.kd0[j].set(l, s.kd[j]); self.quick[j].set(l, 1.0);
            self.tneg0[j].set(l, s.tneg[j]); self.tpos0[j].set(l, s.tpos[j]); self.vmax[j].set(l, s.vmax[j]); self.dry[j].set(l, s.dry[j]);
            self.cap[j].set(l, 1.0);
        }
        self.weight.set(l, s.mass * 9.81);
        self.tone.set(l, 1.0);
        self.vigor.set(l, 1.0);
        for p in 1..PLANES { self.set_plane(l, p, [0.0, 1.0, 0.0], -1e3); }
        self.set_plane(l, 0, [0.0, 1.0, 0.0], 0.0);
    }

    /// Something held: extra mass on one segment, at its centre.
    pub fn add_mass(&mut self, l: usize, s: usize, extra: f32) { let m = 1.0 / self.im[s].get(l) + extra; self.im[s].set(l, 1.0 / m); }

    /// Points `p` with `n . p >= d` are free space.
    pub fn set_plane(&mut self, l: usize, i: usize, n: [f32; 3], d: f32) {
        self.plane_n[i].set(l, n);
        self.plane_d[i].set(l, d);
        self.planes = (1..PLANES).filter(|&i| self.plane_d[i].gt(F::of(-1e2)).any()).max().unwrap_or(0) + 1;
    }

    /// Places every segment: rotation from rest and joint centre now and `dt` later, which gives the speeds. Clears all memory of contact and effort.
    pub fn place(&mut self, l: usize, s: &Shape, now: &Pose, next: &Pose, dt: f32) {
        for i in 0..SEGS {
            let (a, b) = (com_of(now, s, i), com_of(next, s, i));
            self.x[i].set(l, f3(a));
            self.v[i].set(l, f3((b - a) / dt as f64));
            let q = now.q[i];
            self.q[i].set(l, [q.x, q.y, q.z, q.w].map(|x| x as f32));
            self.rot[i] = self.q[i].mat();
            self.w[i].set(l, f3(math::qlog(next.q[i] * q.conjugate()) / dt as f64));
            self.force[i].set(l, [0.0; 3]);
            self.torque[i].set(l, [0.0; 3]);
        }
        for j in 0..JOINTS {
            let c = now.c[j];
            let cd = [0, 1, 2].map(|k| (next.c[j][k] - c[k]) / dt);
            self.c[j].set(l, c);
            self.cdot[j].set(l, cd);
            self.want[j].set(l, c);
            self.lag[j].set(l, c);
            self.tau[j].set(l, [0.0; 3]);
            self.tired_neg[j].set(l, [0.0; 3]);
            self.tired_pos[j].set(l, [0.0; 3]);
            for p in self.past.iter_mut() { p[j].set(l, cd); }
            let k = &mut self.link[j];
            k.lp.set(l, [0.0; 3]); k.lm.set(l, [0.0; 3]); k.ls.set(l, [0.0; 3]);
        }
        for b in self.brace.iter_mut().chain(self.brace_lag.iter_mut()) { b.set(l, 1.0); }
        let off = M(!(1 << l));
        for p in self.patch.iter_mut() {
            for k in 0..POINTS { p.ln[k] = off.keep(p.ln[k]); p.hit[k] = p.hit[k].and(off); p.id[k][l] = 255; }
            p.lt = off.keep3(p.lt); p.d = off.keep3(p.d); p.ls = off.keep(p.ls); p.da = off.keep(p.da); p.touching = p.touching.and(off);
        }
        for t in self.touch.iter_mut() { t.ln = off.keep(t.ln); t.on = t.on.and(off); }
        for x in self.sums.load.iter_mut().chain(self.sums.slip.iter_mut()).chain(self.sums.peak.iter_mut()).chain(self.sums.floor.iter_mut()) { *x = off.keep(*x); }
        self.sums.effort = off.keep(self.sums.effort);
        self.sums.power = off.keep(self.sums.power);
        self.sums.push = off.keep3(self.sums.push);
        // The new pose needs its contacts before the next impulse pass.
        self.stale = true;
    }

    pub fn clear_sums(&mut self) { self.sums = SUMS; }

    /// Tell the solver that some outside force is set.
    pub fn push(&mut self, on: bool) { self.pushed = on; }

    pub fn step(&mut self) {
        if self.tick % self.rates.muscles == 0 { self.activate((self.rates.muscles as f64 / self.rates.hz) as f32); }
        if self.tick % self.rates.collide == 0 || self.stale { self.collide(); self.stale = false; }
        self.solve();
        self.tick += 1;
    }

    fn activate(&mut self, dt: f32) {
        let k_lag = F::of(dt / 0.040);
        for i in 0..4 { self.brace_lag[i] = (self.brace[i] - self.brace_lag[i]).mla(k_lag, self.brace_lag[i]); }
        let root = self.brace_lag.map(|b| b.sqrt());
        let live = self.tone * self.vigor;
        let rg = self.tone * self.reflex_gain;
        let slot = self.past_i;
        let (one, zero) = (F::ONE, F::ZERO);
        for i in 0..JOINTS {
            let s = i + 1;
            let g = if s >= 18 { 3 } else if s >= 14 { 0 } else if s <= 5 { 1 } else { 2 };
            let (b, br) = (self.brace_lag[g], root[g]);
            let iv = self.vmax[i].inv();
            for k in 0..3 {
                let cd = self.cdot[i].at(k);
                let old = self.past[slot][i].at(k);
                *self.past[slot][i].at_mut(k) = cd;
                let lag = self.lag[i].at_mut(k);
                *lag = (self.want[i].at(k) - *lag).mla(k_lag, *lag);
                *self.target[i].at_mut(k) = *lag - (old * rg * self.quick[i]).clamp(F::of(-0.2), F::of(0.2));
                let v = cd * iv;
                let hill = |v: F| {
                    let short = ((one - v) / v.mla(F::of(1.3), one)).max(zero);
                    let long = (v * -6.0).min(one).mla(F::of(0.3), one);
                    v.gt(zero).pick(short, long)
                };
                let (tn, tp) = (self.tired_neg[i].at(k), self.tired_pos[i].at(k));
                let cap = self.cap[i];
                let (cn, cp) = (cap * tn.nmla(F::of(0.6), one), cap * tp.nmla(F::of(0.6), one));
                let (t0n, t0p) = (self.tneg0[i].at(k), self.tpos0[i].at(k));
                *self.tpos[i].at_mut(k) = (t0p * live * cp * hill(v)).max(self.dry[i]);
                *self.tneg[i].at_mut(k) = (t0n * live * cn * hill(-v)).max(self.dry[i]);
                let share = (cn + cp) * 0.5 * self.tone;
                let rubs = (one - live * (t0p * cp).max(t0n * cn) * (self.dry[i] * 8.0).max(F::of(1e-6)).inv()).max(zero);
                *self.kp[i].at_mut(k) = self.kp0[i].at(k) * b * share;
                *self.kd[i].at_mut(k) = self.kd0[i].at(k) * br * share + self.dry[i] * 400.0 * rubs;
                let t = self.tau[i].at(k);
                let un = (-t).max(zero) / t0n.max(F::of(1e-3));
                let up = t.max(zero) / t0p.max(F::of(1e-3));
                let d = F::of(dt);
                *self.tired_neg[i].at_mut(k) = d.mla(un * un * (1.0 / 40.0) - tn * (1.0 / 90.0), tn).clamp(zero, one);
                *self.tired_pos[i].at_mut(k) = d.mla(up * up * (1.0 / 40.0) - tp * (1.0 / 90.0), tp).clamp(zero, one);
            }
        }
        self.past_i = (self.past_i + 1) % self.past.len();
    }

    fn collide(&mut self) {
        let span = (self.rates.collide as f64 / self.rates.hz) as f32;
        self.active.clear();
        for s in 0..SEGS {
            let r = &self.rot[s];
            let speed = self.v[s].len();
            let m = speed.mla(F::of(span * 1.5), F::of(MARGIN));
            for pl in 0..self.planes {
                let n = self.plane_n[pl];
                let base = self.x[s].dot(n) - self.plane_d[pl];
                let nl = r.tmul(n);
                let p = &mut self.patch[pl * SEGS + s];
                // Nothing of this segment within reach in any lane.
                if !(base - self.bound[s]).lt(m).any() {
                    if p.n_pts > 0 { *p = EMPTY; }
                    continue;
                }
                let mut sep = [F::ONE; HULL];
                let mut near = [M::NONE; HULL];
                let mut any = 0u16;
                for k in 0..HULL { sep[k] = base + self.hull[s][k].dot(nl); near[k] = sep[k].lt(m); any |= near[k].0; }
                if any == 0 { if p.n_pts > 0 { *p = EMPTY; } continue; }
                let old = *p;
                p.n_pts = 0;
                for k in 0..POINTS { p.sep[k] = F::of(1.0); p.ln[k] = F::ZERO; p.hit[k] = M::NONE; p.id[k] = [255; L]; }
                for l in 0..L {
                    if any >> l & 1 == 0 { continue; }
                    let mut n = 0;
                    let mut pick = [0u8; HULL];
                    for k in 0..HULL { if near[k].lane(l) { pick[n] = k as u8; n += 1; } }
                    if n > POINTS {
                        pick[..n].sort_unstable_by(|a, b| sep[*a as usize].get(l).total_cmp(&sep[*b as usize].get(l)).then(a.cmp(b)));
                        n = POINTS;
                    }
                    for (i, &k) in pick[..n].iter().enumerate() {
                        p.id[i][l] = k;
                        p.p[i].set(l, self.hull[s][k as usize].get(l));
                        p.sep[i].set(l, sep[k as usize].get(l));
                        if let Some(o) = (0..old.n_pts).find(|&o| old.id[o][l] == k) {
                            p.ln[i].set(l, old.ln[o].get(l));
                            if old.hit[o].lane(l) { p.hit[i].0 |= 1 << l; }
                        }
                    }
                    let first = p.p[0].get(l);
                    for i in n..POINTS { p.p[i].set(l, first); }
                    p.n_pts = p.n_pts.max(n);
                }
                let gone = M(!any);
                if gone.any() { let k = gone.not(); p.lt = k.keep3(p.lt); p.d = k.keep3(p.d); p.ls = k.keep(p.ls); p.da = k.keep(p.da); p.touching = p.touching.and(k); }
                let (im, ii) = (self.im[s], &self.ii[s]);
                for k in 0..p.n_pts {
                    p.r[k] = r.mul(p.p[k]);
                    let c = p.r[k].cross(n);
                    p.kn[k] = im + c.dot(ii.mul(c));
                }
                centre(p);
                // Mean over the two directions in the plane, from the trace of the full matrix less the normal part.
                let mut kk = S::ZERO;
                kk.add_diag(im);
                kk.arm(ii, p.c);
                p.kt = (kk.xx + kk.yy + kk.zz - n.dot(kk.mul(n))) * 0.5;
                p.ks = n.dot(ii.mul(n)).max(F::of(1e-12));
                self.active.push((pl * SEGS + s) as u16);
            }
        }
        self.collide_self(span);
    }

    fn collide_self(&mut self, span: f32) {
        let mut a = [V::ZERO; SEGS];
        let mut d = [V::ZERO; SEGS];
        let mut half = [F::ZERO; SEGS];
        for s in 0..SEGS {
            a[s] = self.rot[s].mul(self.rod_a[s]) + self.x[s];
            d[s] = self.rot[s].mul(self.rod_b[s] - self.rod_a[s]);
            half[s] = d[s].len() * 0.5 + self.rod_r[s];
        }
        let hh = F::of(0.5);
        self.touching.clear();
        for (i, t) in self.touch.iter_mut().enumerate() {
            let (sa, sb) = (t.a as usize, t.b as usize);
            let gap = (a[sb].plus(d[sb], hh) - a[sa].plus(d[sa], hh)).len2();
            let reach = half[sa] + half[sb] + 0.02;
            if !gap.lt(reach * reach).any() { t.ln = F::ZERO; t.on = M::NONE; continue; }
            // Closest points of two line segments.
            let (d1, d2, r) = (d[sa], d[sb], a[sa] - a[sb]);
            let (aa, e, f) = (d1.len2() + 1e-9, d2.len2() + 1e-9, d2.dot(r));
            let (b, c) = (d1.dot(d2), d1.dot(r));
            let den = (aa * e - b * b).max(F::of(1e-9));
            let s0 = ((b * f - c * e) / den).clamp(F::ZERO, F::ONE);
            let u = ((b * s0 + f) / e).clamp(F::ZERO, F::ONE);
            let s0 = ((b * u - c) / aa).clamp(F::ZERO, F::ONE);
            let (pa, pb) = (a[sa].plus(d1, s0), a[sb].plus(d2, u));
            let v = pb - pa;
            let len = v.len().max(F::of(1e-6));
            let n = v * len.inv();
            let sep = len - self.rod_r[sa] - self.rod_r[sb] + t.give;
            let rel = (self.v[sb] - self.v[sa]).len();
            let on = sep.lt(rel.mla(F::of(span * 1.5), F::of(MARGIN)));
            if !on.any() { t.ln = F::ZERO; t.on = M::NONE; continue; }
            t.ln = on.and(t.on).keep(t.ln);
            t.on = on;
            t.n = n;
            t.ra = (pa + n * self.rod_r[sa]) - self.x[sa];
            t.rb = (pb - n * self.rod_r[sb]) - self.x[sb];
            t.sep = on.pick(sep, F::ONE);
            let (ca, cb) = (t.ra.cross(n), t.rb.cross(n));
            t.kn = self.im[sa] + self.im[sb] + ca.dot(self.ii[sa].mul(ca)) + cb.dot(self.ii[sb].mul(cb));
            self.touching.push(i as u16);
        }
    }

    fn solve(&mut self) {
        let hs = (1.0 / self.rates.hz) as f32;
        let h = F::of(hs);
        let grav = F::of(-9.81 * hs);
        for s in 0..SEGS {
            self.ii[s] = self.inv_i[s].turned(&self.rot[s]);
            self.v[s].y += grav;
            if self.pushed {
                self.v[s] = self.v[s].plus(self.force[s], self.im[s] * h);
                self.w[s] += self.ii[s].mul(self.torque[s]) * h;
            }
            let fast = self.w[s].len2().gt(F::of(9.0));
            if fast.any() {
                // One Newton step of the gyroscopic torque in body axes.
                let r = &self.rot[s];
                let i = &self.inertia[s];
                let w = r.tmul(self.w[s]);
                let iw = i.mul(w);
                let f = w.cross(iw) * h;
                let col = |e: V| e_col(i, e) + (w.cross(e_col(i, e)) - iw.cross(e)) * h;
                let (a, b, c) = (col(V { x: F::ONE, y: F::ZERO, z: F::ZERO }), col(V { x: F::ZERO, y: F::ONE, z: F::ZERO }), col(V { x: F::ZERO, y: F::ZERO, z: F::ONE }));
                let (bc, ca, ab) = (b.cross(c), c.cross(a), a.cross(b));
                let id = a.dot(bc).inv();
                let d = V { x: bc.dot(f) * id, y: ca.dot(f) * id, z: ab.dot(f) * id };
                self.w[s] = fast.pick3(r.mul(w - d), self.w[s]);
            }
        }
        for j in 0..JOINTS { self.prepare(j, hs); }
        for i in 0..self.active.len() { self.warm_patch(self.active[i] as usize); }
        for i in 0..self.touching.len() {
            let t = &mut self.touch[self.touching[i] as usize];
            let (a, b) = (t.a as usize, t.b as usize);
            // Follow the gap between collision passes.
            let rel = self.v[b] + self.w[b].cross(t.rb) - self.v[a] - self.w[a].cross(t.ra);
            t.sep = rel.dot(t.n).mla(h, t.sep);
            let j = t.n * t.ln;
            self.v[a] = self.v[a].less(j, self.im[a]);
            self.v[b] = self.v[b].plus(j, self.im[b]);
            self.w[a] -= self.ii[a].mul(t.ra.cross(j));
            self.w[b] += self.ii[b].mul(t.rb.cross(j));
        }
        for pass in 0..self.rates.passes {
            let back = (self.tick + pass) & 1 == 0;
            for i in 0..JOINTS { self.solve_joint(if back { JOINTS - 1 - i } else { i }, hs); }
            for i in 0..self.active.len() { self.solve_patch(self.active[i] as usize, hs); }
            let w = 2.0 * std::f32::consts::PI * 45f32.min(0.16 / hs);
            let (g0, b0) = (1.0 / (hs * w * (2.0 + hs * w)), w / (2.0 + hs * w));
            for i in 0..self.touching.len() {
                let t = &mut self.touch[self.touching[i] as usize];
                let (a, b) = (t.a as usize, t.b as usize);
                let vn = (self.v[b] + self.w[b].cross(t.rb) - self.v[a] - self.w[a].cross(t.ra)).dot(t.n);
                let old = t.ln;
                let far = (vn + t.sep * (1.0 / hs)) / t.kn;
                let near = (vn + (t.sep * b0).max(F::of(-3.0)) + t.kn * old * g0) / (t.kn * (1.0 + g0));
                t.ln = t.on.keep((old - t.sep.gt(F::ZERO).pick(far, near)).max(F::ZERO));
                let j = t.n * (t.ln - old);
                self.v[a] = self.v[a].less(j, self.im[a]);
                self.v[b] = self.v[b].plus(j, self.im[b]);
                self.w[a] -= self.ii[a].mul(t.ra.cross(j));
                self.w[b] += self.ii[b].mul(t.rb.cross(j));
            }
        }
        for i in 0..self.active.len() { self.finish_patch(self.active[i] as usize, hs); }
        let half = F::of(0.5 * hs);
        for s in 0..SEGS {
            self.x[s] = self.x[s].plus(self.v[s], h);
            let q = self.q[s];
            let w = self.w[s] * half;
            let d = Q { x: w.x, y: w.y, z: w.z, w: F::ZERO }.mul(q);
            let (x, y, z, w) = (q.x + d.x, q.y + d.y, q.z + d.z, q.w + d.w);
            let i = F::ONE / x.mla(x, y.mla(y, z.mla(z, w * w))).sqrt();
            self.q[s] = Q { x: x * i, y: y * i, z: z * i, w: w * i };
            self.rot[s] = self.q[s].mat();
        }
        let ih = F::of(1.0 / hs);
        let mut power = F::ZERO;
        let mut effort = F::ZERO;
        for j in 0..JOINTS {
            let k = &self.link[j];
            let w = self.w[j + 1] - self.w[PARENT[j + 1]];
            let cd = V { x: k.rows[0].dot(w), y: k.rows[1].dot(w), z: k.rows[2].dot(w) };
            self.cdot[j] = cd;
            self.tau[j] = k.lm * ih;
            self.c[j] = self.c[j].plus(cd, h);
            for i in 0..3 {
                let t = self.tau[j].at(i);
                let lim = t.gt(F::ZERO).pick(self.tpos0[j].at(i), self.tneg0[j].at(i)).max(F::of(1.0));
                let u = t / lim;
                effort = u.mla(u, effort);
                power += (t * cd.at(i)).max(F::ZERO);
            }
        }
        self.sums.steps += 1.0;
        self.sums.effort += effort;
        self.sums.power += power / self.weight;
    }

    #[inline(always)]
    fn prepare(&mut self, j: usize, hs: f32) {
        let s = j + 1;
        let p = PARENT[s];
        let (ra, rb) = (self.rot[p].mul(self.la[j]), self.rot[s].mul(self.lb[j]));
        let link = &mut self.link[j];
        let mut k = S::ZERO;
        k.add_diag(self.im[p] + self.im[s]);
        k.arm(&self.ii[p], ra);
        k.arm(&self.ii[s], rb);
        let itr = F::of(3.0) * (k.xx + k.yy + k.zz).inv();
        let w = 2.0 * std::f32::consts::PI * (0.12 / hs).min(600.0);
        // kp = w^2 / tr, kd = 2 w / tr.
        let d = w * (2.0 + hs * w);
        link.pg = (itr * (hs * d)).inv();
        link.pb = F::of(w * w / d);
        k.add_diag(link.pg);
        link.minv = k.inverse();

        let qp = self.q[p].mul(self.fr[j]);
        let q = qp.conj().mul(self.q[s].mul(self.fr[j]));
        let flip = q.w.lt(F::ZERO);
        let q = Q { x: flip.pick(-q.x, q.x), y: flip.pick(-q.y, q.y), z: flip.pick(-q.z, q.z), w: flip.pick(-q.w, q.w) };
        let n = q.z.mla(q.z, q.w * q.w).sqrt().max(F::of(1e-6));
        let i = n.inv();
        let (tz, tw) = (q.z * i, q.w * i);
        // Swing = q * conj(twist): its z part vanishes.
        let sx = q.y.nmla(tz, q.x * tw);
        let sy = q.x.mla(tz, q.y * tw);
        let sn = sx.mla(sx, sy.mla(sy, F::of(1e-20))).sqrt();
        let ang = F::atan2(sn, n) * 2.0 / sn;
        let c = V { x: sx * ang, y: sy * ang, z: F::atan2(q.z, q.w) * 2.0 };
        self.c[j] = c;
        let t2 = c.x.mla(c.x, c.y * c.y);
        // (1 - cos t) / t^2 and (t - sin t) / t^3 as series in t^2, exact to f32 up to 150 degrees.
        let poly = |k: [f32; 9]| { let mut a = F::of(k[8]); for i in (0..8).rev() { a = a.mla(t2, F::of(k[i])); } a };
        let k1 = poly([0.5, -4.166_666_7e-2, 1.388_888_9e-3, -2.480_158_7e-5, 2.755_731_9e-7, -2.087_675_7e-9, 1.147_074_6e-11, -4.779_477_3e-14, 1.561_920_7e-16]);
        let k2 = poly([1.666_666_7e-1, -8.333_333_3e-3, 1.984_127e-4, -2.755_731_9e-6, 2.505_210_8e-8, -1.605_904_4e-10, 7.647_163_7e-13, -2.811_457_3e-15, 8.220_635_2e-18]);
        // Left Jacobian of the swing times X and Y, with v = (c.x, c.y, 0).
        let (vx, vy) = (c.x, c.y);
        let a1 = V { x: (vy * vy).nmla(k2, F::ONE), y: vx * vy * k2, z: -(vy * k1) };
        let a2 = V { x: vx * vy * k2, y: (vx * vx).nmla(k2, F::ONE), z: vx * k1 };
        // Swing quaternion (sx, sy, 0, n) turning Z.
        let a3 = V { x: sy * n * 2.0, y: -(sx * n * 2.0), z: F::ONE - (sx * sx + sy * sy) * 2.0 };
        let c23 = a2.cross(a3);
        let det = a1.dot(c23);
        let det = det.abs().lt(F::of(0.05)).pick(det.lt(F::ZERO).pick(F::of(-0.05), F::of(0.05)), det);
        let id = det.inv();
        let rq = qp.mat();
        link.rows = [rq.mul(c23 * id), rq.mul(a3.cross(a1) * id), rq.mul(a1.cross(a2) * id)];
        for i in 0..3 {
            link.ia[i] = self.ii[p].mul(link.rows[i]);
            link.ib[i] = self.ii[s].mul(link.rows[i]);
            link.k[i] = link.rows[i].dot(link.ia[i] + link.ib[i]).max(F::of(1e-6));
            link.ki[i] = link.k[i].inv();
        }
        link.ra = ra;
        link.rb = rb;
        link.err = self.x[s] + rb - self.x[p] - ra;
        let l = link.lm + link.ls;
        let lp = link.lp;
        self.v[p] = self.v[p].less(lp, self.im[p]);
        self.v[s] = self.v[s].plus(lp, self.im[s]);
        self.w[p] -= self.ii[p].mul(ra.cross(lp)).plus(link.ia[0], l.x).plus(link.ia[1], l.y).plus(link.ia[2], l.z);
        self.w[s] += self.ii[s].mul(rb.cross(lp)).plus(link.ib[0], l.x).plus(link.ib[1], l.y).plus(link.ib[2], l.z);
    }

    #[inline(always)]
    fn solve_joint(&mut self, j: usize, hs: f32) {
        let s = j + 1;
        let p = PARENT[s];
        let link = &mut self.link[j];
        let h = F::of(hs);
        let (mut wa, mut wb) = (self.w[p], self.w[s]);
        let stop = 2.0 * std::f32::consts::PI * (0.04 / hs).min(60.0);
        let (zero, one) = (F::ZERO, F::ONE);
        for i in 0..3 {
            let row = link.rows[i];
            let k = link.k[i];
            let mut rel = row.dot(wb - wa);
            let c = self.c[j].at(i);
            let (lo, hi) = (self.lo[j].at(i), self.hi[j].at(i));
            let soft = F::of(0.14);
            // Passive tissue and end stops. A range of nearly zero is a hinge locked on this axis.
            let locked = (hi - lo).lt(F::of(1e-6));
            let (oh, ol) = (c - (hi - soft), lo + soft - c);
            let up = oh.gt(zero);
            let dn = ol.gt(zero).and(up.not());
            let over = up.pick(oh, dn.pick(ol, zero));
            let e = up.pick(oh, dn.pick(-ol, zero));
            let x = (over * (1.0 / 0.14)).min(F::of(2.0));
            let ks = self.k_soft[j].at(i) * x;
            let q = ((over - soft) * 20.0).clamp(zero, one);
            let ki = link.ki[i];
            let mut kp = ks + ki * q * (stop * stop);
            let mut kd = self.damp[j].at(i) + ks * 0.05 + ki * q * (1.4 * stop);
            let mut e = e;
            if locked.any() {
                kp = locked.pick(ki * (stop * stop), kp);
                kd = locked.pick(self.damp[j].at(i) + ki * (2.0 * stop), kd);
                e = locked.pick(c - lo, e);
            }
            let d = kp.mla(h, kd).max(F::of(1e-9));
            let id = d.inv();
            let g = id * (1.0 / hs);
            let old = link.ls.at(i);
            let dx = -(rel + kp * id * e + g * old) / (k + g);
            *link.ls.at_mut(i) = old + dx;
            let mut dl = dx;
            rel += k * dx;
            // Muscle.
            let (kp, kd) = (self.kp[j].at(i), self.kd[j].at(i));
            let has = kp.gt(zero).or(kd.gt(zero));
            let old = link.lm.at(i);
            if has.any() {
                let d = kp.mla(h, kd).max(F::of(1e-9));
                let id = d.inv();
                let g = id * (1.0 / hs);
                let x = old - (rel + kp * id * (c - self.target[j].at(i)) + g * old) / (k + g);
                let x = has.keep(x.max(-(self.tneg[j].at(i) * h)).min(self.tpos[j].at(i) * h));
                *link.lm.at_mut(i) = x;
                dl += x - old;
            }
            wa = wa.less(link.ia[i], dl);
            wb = wb.plus(link.ib[i], dl);
        }
        let (ra, rb) = (link.ra, link.rb);
        let vrel = self.v[s] + wb.cross(rb) - self.v[p] - wa.cross(ra);
        let x = link.minv.mul(-(vrel.plus(link.err, link.pb).plus(link.lp, link.pg)));
        link.lp += x;
        self.v[p] = self.v[p].less(x, self.im[p]);
        self.v[s] = self.v[s].plus(x, self.im[s]);
        self.w[p] = wa - self.ii[p].mul(ra.cross(x));
        self.w[s] = wb + self.ii[s].mul(rb.cross(x));
    }

    #[inline(always)]
    fn warm_patch(&mut self, i: usize) {
        let (s, pl) = (i % SEGS, i / SEGS);
        let p = &mut self.patch[i];
        let n = self.plane_n[pl];
        let base = self.x[s].dot(n) - self.plane_d[pl];
        for k in 0..p.n_pts {
            p.r[k] = self.rot[s].mul(p.p[k]);
            p.sep[k] = base + p.r[k].dot(n);
        }
        // Slots a lane does not use stay far away.
        if !p.touching.any() { return; }
        centre(p);
        let mut j = V::ZERO;
        let mut t = n * p.ls;
        for k in 0..p.n_pts { let q = n * p.ln[k]; j += q; t += p.r[k].cross(q); }
        j += p.lt;
        t += p.c.cross(p.lt);
        self.v[s] = self.v[s].plus(j, self.im[s]);
        self.w[s] += self.ii[s].mul(t);
    }

    #[inline(always)]
    fn solve_patch(&mut self, i: usize, hs: f32) {
        let (s, pl) = (i % SEGS, i / SEGS);
        let p = &mut self.patch[i];
        let n = self.plane_n[pl];
        let (im, ii) = (self.im[s], self.ii[s]);
        let (mut v, mut w) = (self.v[s], self.w[s]);
        let om = self.hz[s].min(F::of(0.16 / hs)) * (2.0 * std::f32::consts::PI);
        let dd = om.mla(F::of(hs), F::of(2.0));
        let g0 = (om * dd * hs).inv();
        let b0 = om * dd.inv();
        let zero = F::ZERO;
        let mut total = zero;
        for k in 0..p.n_pts {
            let r = p.r[k];
            let vn = (v + w.cross(r)).dot(n);
            let old = p.ln[k];
            let used = id_mask(&p.id[k]);
            let far = vn + p.sep[k] * (1.0 / hs);
            let kn = p.kn[k];
            let near = ((p.sep[k] * b0).max(F::of(-3.0)) + vn + g0 * kn * old) / (g0 + F::ONE);
            let ln = used.keep((old - p.sep[k].gt(zero).pick(far, near) / kn).max(zero));
            p.ln[k] = ln;
            let j = n * (ln - old);
            v = v.plus(j, im);
            w += ii.mul(r.cross(j));
            total += ln;
        }
        if total.gt(zero).or(p.touching).any() {
            let e = (v + w.cross(p.c)).plus(p.d, b0).plus(p.lt, p.kt * g0);
            let e = e.less(n, e.dot(n));
            let old = p.lt;
            let l = old.less(e, (p.kt * (g0 + F::ONE)).inv());
            let lim = self.mu[s] * total;
            let m = l.len();
            let l = l * m.gt(lim).pick(lim / m.max(F::of(1e-12)), F::ONE);
            p.lt = l;
            let j = l - old;
            v = v.plus(j, im);
            w += ii.mul(p.c.cross(j));
            let e = w.dot(n) + p.da * b0 + p.ls * p.ks * g0;
            let lim = lim * (p.patch + 0.012);
            let old = p.ls;
            p.ls = (old - e / (p.ks * (g0 + F::ONE))).max(-lim).min(lim);
            w += ii.mul(n * (p.ls - old));
        }
        self.v[s] = v;
        self.w[s] = w;
    }

    #[inline(always)]
    fn finish_patch(&mut self, i: usize, hs: f32) {
        let (s, pl) = (i % SEGS, i / SEGS);
        let p = &mut self.patch[i];
        let n = self.plane_n[pl];
        let zero = F::ZERO;
        let h = F::of(hs);
        let mut j = zero;
        for k in 0..p.n_pts { p.hit[k] = p.ln[k].gt(zero); j += p.ln[k]; }
        let on = j.gt(zero);
        p.touching = on;
        if !on.any() { p.lt = V::ZERO; p.d = V::ZERO; p.ls = zero; p.da = zero; return; }
        let v = self.v[s] + self.w[s].cross(p.c);
        let vt = v.less(n, v.dot(n));
        let om = self.hz[s].min(F::of(0.16 / hs)) * (2.0 * std::f32::consts::PI);
        let iw2 = (om * om).inv();
        let f = self.mu[s] * j * (1.0 / hs) * iw2;
        let d = p.d.plus(vt, h);
        let m = d.len();
        let lim = f * p.kt;
        p.d = on.keep3(d * m.gt(lim).pick(lim / m.max(F::of(1e-12)), F::ONE));
        let lim = f * (p.patch + 0.012) * p.ks;
        p.da = on.keep(self.w[s].dot(n).mla(h, p.da).max(-lim).min(lim));
        p.lt = on.keep3(p.lt);
        p.ls = on.keep(p.ls);
        let share = j * (1.0 / hs) / self.weight;
        self.sums.load[s] += share;
        if pl == 0 { self.sums.floor[s] += share; }
        self.sums.peak[s] = self.sums.peak[s].max(share);
        self.sums.slip[s] += share.min(F::of(1.5)) * vt.len().min(F::of(3.0));
        let k = F::of(1.0 / hs) / self.weight;
        self.sums.push = self.sums.push.plus(p.lt, k);
    }

    // Reading one lane.
    pub fn origin(&self, l: usize, s: usize, com: [f32; 3]) -> [f32; 3] {
        let (x, r) = (self.x[s].get(l), &self.rot[s]);
        let (a, b, c) = (r.x.get(l), r.y.get(l), r.z.get(l));
        [0, 1, 2].map(|k| x[k] - a[k] * com[0] - b[k] * com[1] - c[k] * com[2])
    }

    /// True when any number of the lane has run away.
    pub fn broken(&self, l: usize) -> bool {
        (0..SEGS).any(|s| { let (x, v) = (self.x[s].get(l), self.v[s].get(l)); !x[1].is_finite() || !v.iter().all(|a| a.is_finite() && a.abs() < 60.0) })
    }
}

#[inline(always)]
fn e_col(i: &S, e: V) -> V { i.mul(e) }

#[inline(always)]
fn id_mask(id: &[u8; L]) -> M { let mut m = 0u16; for l in 0..L { m |= ((id[l] != 255) as u16) << l; } M(m) }

#[inline(always)]
fn centre(p: &mut Patch) {
    let mut total = F::ZERO;
    let mut a = V::ZERO;
    let mut low = p.sep[0];
    let mut at = p.r[0];
    for k in 0..p.n_pts {
        total += p.ln[k];
        a = a.plus(p.r[k], p.ln[k]);
        let m = p.sep[k].lt(low);
        low = m.pick(p.sep[k], low);
        at = m.pick3(p.r[k], at);
    }
    let on = total.gt(F::ZERO);
    let it = F::ONE / total.max(F::of(1e-20));
    let c = on.pick3(a * it, at);
    let mut far = F::ZERO;
    for k in 0..p.n_pts { far += p.ln[k] * (p.r[k] - c).len(); }
    p.c = c;
    p.patch = on.keep(far * it);
}

/// Every joint centre and rotation from rest, worked out from the pelvis and the joint coordinates.
#[derive(Clone)]
pub struct Pose { pub o: [V3; SEGS], pub q: [math::Q; SEGS], pub c: [[f32; 3]; JOINTS] }

fn com_of(p: &Pose, s: &Shape, i: usize) -> V3 { p.o[i] + p.q[i] * d3(s.com[i]) }

impl Pose {
    pub fn of(s: &Shape, root: V3, q0: math::Q, c: &[[f32; 3]; JOINTS]) -> Self {
        let mut p = Pose { o: [root; SEGS], q: [q0; SEGS], c: *c };
        for i in 1..SEGS {
            let a = PARENT[i];
            let f = s.f[i - 1].map(|x| x as f64);
            let f = math::Q::from_xyzw(f[0], f[1], f[2], f[3]).normalize();
            p.q[i] = (p.q[a] * f * crate::joint::from_swing_twist(d3(c[i - 1])) * f.conjugate()).normalize();
            p.o[i] = p.o[a] + p.q[a] * d3(s.off[i]);
        }
        p
    }

    /// Height of the lowest point of the feet.
    pub fn sole(&self, s: &Shape) -> f64 {
        let mut low = f64::INFINITY;
        for i in [FOOT_L, TOES_L, FOOT_R, TOES_R] { let c = com_of(self, s, i); for h in &s.hull[i] { low = low.min((c + self.q[i] * d3(*h)).y); } }
        low
    }

    /// Lowest point of the whole body.
    pub fn lowest(&self, s: &Shape) -> f64 {
        (0..SEGS).fold(f64::INFINITY, |low, i| { let c = com_of(self, s, i); s.hull[i].iter().fold(low, |a, h| a.min((c + self.q[i] * d3(*h)).y)) })
    }

    pub fn lift(&mut self, dy: f64) { for o in self.o.iter_mut() { o.y += dy; } }
}
