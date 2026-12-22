//! A record of plain arithmetic on sixteen samples at once, so that slopes can be taken back through it.
use super::follow::{DOT, DOTS};
use super::simd::*;
use super::{FOOT_L, FOOT_R, HAND_L, HAND_R, JOINTS, PARENT, SEGS};

/// `n` values in a row on the tape.
#[derive(Clone, Copy, Debug)]
pub struct X { pub i: usize, pub n: usize }
impl X { #[inline(always)] pub fn at(self, k: usize, n: usize) -> X { debug_assert!(k + n <= self.n); X { i: self.i + k, n } } }

#[derive(Clone, Copy)]
enum Op { Add, Sub, Mul, Each, Scale, Div, Sqrt, Clip, Soft, Abs, Len3, Sum, Turn, Exp, Rig }

#[derive(Clone, Copy)]
struct Rec { op: Op, n: u32, o: u32, a: u32, b: u32, k: f32 }

#[derive(Default)]
pub struct Tape { pub v: Vec<F>, pub d: Vec<F>, ops: Vec<Rec>, rigs: Vec<Rig> }

impl Tape {
    pub fn clear(&mut self) { self.v.clear(); self.ops.clear(); self.rigs.clear(); }
    pub fn mark(&self) -> usize { self.ops.len() }
    pub fn get(&self, x: X) -> &[F] { &self.v[x.i..x.i + x.n] }
    pub fn slope(&self, x: X) -> &[F] { &self.d[x.i..x.i + x.n] }

    /// Values that slopes stop at, or that a network fills in.
    pub fn put(&mut self, x: &[F]) -> X { let i = self.v.len(); self.v.extend_from_slice(x); X { i, n: x.len() } }
    pub fn all(&mut self, x: f32, n: usize) -> X { let i = self.v.len(); self.v.resize(i + n, F::of(x)); X { i, n } }
    pub fn vals(&mut self, x: &[f32]) -> X { let i = self.v.len(); self.v.extend(x.iter().map(|x| F::of(*x))); X { i, n: x.len() } }

    #[inline(always)]
    fn rec(&mut self, op: Op, n: usize, a: X, b: usize, k: f32) -> X {
        let o = self.v.len();
        self.ops.push(Rec { op, n: n as u32, o: o as u32, a: a.i as u32, b: b as u32, k });
        X { i: o, n }
    }
    #[inline(always)]
    fn two(&mut self, op: Op, a: X, b: X, f: impl Fn(F, F) -> F) -> X {
        debug_assert_eq!(a.n, b.n);
        let r = self.rec(op, a.n, a, b.i, 0.0);
        for j in 0..a.n { let y = f(self.v[a.i + j], self.v[b.i + j]); self.v.push(y); }
        r
    }
    #[inline(always)]
    fn one(&mut self, op: Op, a: X, k: f32, f: impl Fn(F) -> F) -> X {
        let r = self.rec(op, a.n, a, 0, k);
        for j in 0..a.n { let y = f(self.v[a.i + j]); self.v.push(y); }
        r
    }
    pub fn add(&mut self, a: X, b: X) -> X { self.two(Op::Add, a, b, |a, b| a + b) }
    pub fn sub(&mut self, a: X, b: X) -> X { self.two(Op::Sub, a, b, |a, b| a - b) }
    pub fn mul(&mut self, a: X, b: X) -> X { self.two(Op::Mul, a, b, |a, b| a * b) }
    pub fn div(&mut self, a: X, b: X) -> X { self.two(Op::Div, a, b, |a, b| a / b) }
    /// Every value of `a` times the one value of `b`.
    pub fn each(&mut self, a: X, b: X) -> X {
        debug_assert_eq!(b.n, 1);
        let r = self.rec(Op::Each, a.n, a, b.i, 0.0);
        let k = self.v[b.i];
        for j in 0..a.n { let y = self.v[a.i + j] * k; self.v.push(y); }
        r
    }
    pub fn scale(&mut self, a: X, k: f32) -> X { self.one(Op::Scale, a, k, |a| a * k) }
    /// k a + c
    pub fn line(&mut self, a: X, k: f32, c: f32) -> X { self.one(Op::Scale, a, k, |a| a.mla(F::of(k), F::of(c))) }
    pub fn sqrt(&mut self, a: X) -> X { self.one(Op::Sqrt, a, 0.0, |a| a.sqrt()) }
    pub fn exp(&mut self, a: X) -> X { self.one(Op::Exp, a, 0.0, |a| a.exp()) }
    pub fn abs(&mut self, a: X) -> X { self.one(Op::Abs, a, 0.0, |a| a.abs()) }
    /// Rounded distance: square near zero, straight beyond 1/k.
    pub fn soft(&mut self, a: X, k: f32) -> X { self.one(Op::Soft, a, k, |a| { let x = a * k; x.mla(x, F::ONE).sqrt() - F::ONE }) }
    pub fn clip(&mut self, a: X, lo: &[f32], hi: &[f32]) -> X {
        let r = self.rec(Op::Clip, a.n, a, 0, 0.0);
        for j in 0..a.n { let y = self.v[a.i + j].clamp(F::of(lo[j % lo.len()]), F::of(hi[j % hi.len()])); self.v.push(y); }
        r
    }
    /// Lengths of consecutive 3-vectors.
    pub fn len3(&mut self, a: X) -> X {
        let n = a.n / 3;
        let r = self.rec(Op::Len3, n, a, 0, 0.0);
        for j in 0..n { let (x, y, z) = (self.v[a.i + 3 * j], self.v[a.i + 3 * j + 1], self.v[a.i + 3 * j + 2]); self.v.push((x * x + y * y + z * z + 1e-8).sqrt()); }
        r
    }
    pub fn sum(&mut self, a: X) -> X {
        let r = self.rec(Op::Sum, a.n, a, 0, 0.0);
        let mut s = F::ZERO;
        for j in 0..a.n { s += self.v[a.i + j]; }
        self.v.push(s);
        X { i: r.i, n: 1 }
    }
    pub fn mean(&mut self, a: X) -> X { let s = self.sum(a); self.scale(s, 1.0 / a.n as f32) }
    /// Turns a vector about the vertical by the angle whose sine and cosine are at `sc`; `k` = -1 turns it back.
    pub fn turn(&mut self, a: X, sc: X, k: f32) -> X {
        let r = self.rec(Op::Turn, 3, a, sc.i, k);
        let (s, c) = (self.v[sc.i] * k, self.v[sc.i + 1]);
        let (x, y, z) = (self.v[a.i], self.v[a.i + 1], self.v[a.i + 2]);
        self.v.push(c * x + s * z); self.v.push(y); self.v.push(c * z - s * x);
        r
    }
    /// Keeps one block's bones for `lay`.
    pub fn rig(&mut self, r: Rig) -> usize { self.rigs.push(r); self.rigs.len() - 1 }

    /// Places the bones of `rig` from the pelvis's turn and the joints' coordinates, about the pelvis's joint: `Rig::OUT` values.
    pub fn lay(&mut self, rig: usize, q: X, c: X) -> X {
        let r = self.rec(Op::Rig, Rig::OUT + Rig::MORE, q, c.i, rig as f32);
        let mut o = [F::ZERO; Rig::OUT + Rig::MORE];
        self.rigs[rig].lay(&self.v[q.i..q.i + 4], &self.v[c.i..c.i + c.n], &mut o);
        self.v.extend_from_slice(&o);
        X { i: r.i, n: Rig::OUT }
    }
    /// Copies scattered values into a row.
    pub fn row(&mut self, x: &[X]) -> X {
        let mut n = 0;
        let i = self.v.len();
        for a in x { let r = self.one(Op::Scale, *a, 1.0, |a| a); debug_assert_eq!(r.i, i + n); n += a.n; }
        X { i, n }
    }

    /// Clears the slopes and makes room for them.
    pub fn open(&mut self) { self.d.clear(); self.d.resize(self.v.len(), F::ZERO); }
    pub fn seed(&mut self, x: X, k: F) { for j in x.i..x.i + x.n { self.d[j] += k; } }

    /// Takes slopes back from operation `to` down to `from`.
    pub fn back(&mut self, from: usize, to: usize) {
        let (v, d) = (&self.v[..], &mut self.d[..]);
        for r in self.ops[from..to].iter().rev() {
            let (n, o, a, b, k) = (r.n as usize, r.o as usize, r.a as usize, r.b as usize, r.k);
            match r.op {
                Op::Add => for j in 0..n { let g = d[o + j]; d[a + j] += g; d[b + j] += g; },
                Op::Sub => for j in 0..n { let g = d[o + j]; d[a + j] += g; d[b + j] -= g; },
                Op::Mul => for j in 0..n { let g = d[o + j]; d[a + j] += g * v[b + j]; d[b + j] += g * v[a + j]; },
                Op::Each => { let q = v[b]; let mut s = F::ZERO; for j in 0..n { let g = d[o + j]; d[a + j] += g * q; s += g * v[a + j]; } d[b] += s; }
                Op::Div => for j in 0..n { let g = d[o + j] / v[b + j]; d[a + j] += g; d[b + j] -= g * v[o + j]; },
                Op::Scale => for j in 0..n { let g = d[o + j]; d[a + j] += g * k; },
                Op::Sqrt => for j in 0..n { let g = d[o + j]; d[a + j] += g * 0.5 / v[o + j]; },
                Op::Exp => for j in 0..n { let g = d[o + j]; d[a + j] += g * v[o + j]; },
                Op::Abs => for j in 0..n { let g = d[o + j]; d[a + j] += v[a + j].lt(F::ZERO).pick(-g, g); },
                Op::Soft => for j in 0..n { let g = d[o + j]; d[a + j] += g * v[a + j] * (k * k) / (v[o + j] + F::ONE); },
                Op::Clip => for j in 0..n { let g = d[o + j]; let same = v[a + j].lt(v[o + j]).or(v[a + j].gt(v[o + j])).not(); d[a + j] += same.keep(g); },
                Op::Len3 => for j in 0..n { let g = d[o + j] / v[o + j]; for q in 0..3 { d[a + 3 * j + q] += g * v[a + 3 * j + q]; } },
                Op::Sum => { let g = d[o]; for j in 0..n { d[a + j] += g; } }
                Op::Rig => self.rigs[k as usize].back(v, d, a, b, o),
                Op::Turn => {
                    let (s, c) = (v[b] * k, v[b + 1]);
                    let (gx, gy, gz) = (d[o], d[o + 1], d[o + 2]);
                    let (x, z) = (v[a], v[a + 2]);
                    d[a] += c * gx - s * gz; d[a + 1] += gy; d[a + 2] += s * gx + c * gz;
                    d[b] += (gx * z - gz * x) * k; d[b + 1] += gx * x + gz * z;
                }
            }
        }
    }
}

#[inline(always)] fn quat(v: &[F], i: usize) -> Q { Q { x: v[i], y: v[i + 1], z: v[i + 2], w: v[i + 3] } }
#[inline(always)] fn vec3(v: &[F], i: usize) -> V { V { x: v[i], y: v[i + 1], z: v[i + 2] } }

/// Half-angle terms of a joint rotation: `sn` is sin(r/2)/r of the bend r, `dsn` its slope in r squared, `c` cos(r/2), `s` and `k` sine and cosine of half the twist.
struct Swing { ax: F, ay: F, c: F, sn: F, dsn: F, s: F, k: F }
impl Swing {
    #[inline(always)]
    fn of(cx: F, cy: F, cz: F) -> Self {
        let poly = |u: F, k: &[f32]| { let mut a = F::of(k[k.len() - 1]); for q in k[..k.len() - 1].iter().rev() { a = a.mla(u, F::of(*q)); } a };
        const SI: [f32; 6] = [1.0, -1.0 / 6.0, 1.0 / 120.0, -1.0 / 5040.0, 1.0 / 362880.0, -1.0 / 39916800.0];
        const DS: [f32; 5] = [-1.0 / 6.0, 1.0 / 60.0, -1.0 / 1680.0, 1.0 / 90720.0, -1.0 / 7983360.0];
        const CO: [f32; 7] = [1.0, -0.5, 1.0 / 24.0, -1.0 / 720.0, 1.0 / 40320.0, -1.0 / 3628800.0, 1.0 / 479001600.0];
        let u = (cx * cx + cy * cy) * 0.25;
        let sn = poly(u, &SI) * 0.5;
        let h = cz * 0.5;
        let w = h * h;
        Swing { ax: cx * sn, ay: cy * sn, c: poly(u, &CO), sn, dsn: poly(u, &DS) * 0.125, s: h * poly(w, &SI), k: poly(w, &CO) }
    }
}

/// The bones of sixteen bodies.
pub struct Rig { pub off: [V; SEGS], pub com: [V; SEGS], pub m: [F; SEGS], pub dot: [V; DOTS], pub f: [Q; JOINTS], pub place: [[Option<usize>; 3]; JOINTS] }

#[inline(always)] fn put3(o: &mut [F], i: usize, v: V) { o[i] = v.x; o[i + 1] = v.y; o[i + 2] = v.z; }
#[inline(always)] fn rot(q: Q, v: V) -> V { let u = V { x: q.x, y: q.y, z: q.z }; let c = u.cross(v) * F::of(2.0); v + c * q.w + u.cross(c) }
#[inline(always)] fn addq(d: &mut Q, g: Q) { d.x += g.x; d.y += g.y; d.z += g.z; d.w += g.w; }
/// Slope at q of g . (v turned by q).
#[inline(always)]
fn rot_back(q: Q, v: V, g: V) -> Q {
    let u = V { x: q.x, y: q.y, z: q.z };
    let c = u.cross(v) * F::of(2.0);
    let d = (v.cross(g) * q.w + v.cross(g.cross(u))) * F::of(2.0) + c.cross(g);
    Q { x: d.x, y: d.y, z: d.z, w: c.dot(g) }
}

impl Rig {
    pub const COM: usize = 0;
    /// Points of the skin.
    pub const DOTS: usize = 3;
    /// Feet and hands.
    pub const ENDS: usize = Rig::DOTS + 3 * DOTS;
    /// Chest up, chest forward, head up.
    pub const GEO: usize = Rig::ENDS + 12;
    pub const OUT: usize = Rig::GEO + 9;
    const MORE: usize = 4 * JOINTS + 4 * SEGS;

    fn lay(&self, q: &[F], c: &[F], out: &mut [F; Rig::OUT + Rig::MORE]) {
        let mut o = [V::ZERO; SEGS];
        let mut r = [quat(q, 0); SEGS];
        for s in 1..SEGS {
            let (a, j) = (PARENT[s], s - 1);
            let [x, y, z] = self.place[j].map(|p| p.map_or(F::ZERO, |i| c[i]));
            let w = Swing::of(x, y, z);
            let w = Q { x: w.k * w.ax + w.ay * w.s, y: w.k * w.ay - w.ax * w.s, z: w.c * w.s, w: w.c * w.k };
            let w = self.f[j].mul(w).mul(self.f[j].conj());
            r[s] = r[a].mul(w);
            o[s] = o[a] + rot(r[a], self.off[s]);
            let k = Rig::OUT + 4 * j;
            out[k] = w.x; out[k + 1] = w.y; out[k + 2] = w.z; out[k + 3] = w.w;
        }
        for s in 0..SEGS { let k = Rig::OUT + 4 * JOINTS + 4 * s; out[k] = r[s].x; out[k + 1] = r[s].y; out[k + 2] = r[s].z; out[k + 3] = r[s].w; }
        let mut com = V::ZERO;
        for s in 0..SEGS { com += (o[s] + rot(r[s], self.com[s])) * self.m[s]; }
        put3(out, Rig::COM, com);
        for (i, &(g, _)) in DOT.iter().enumerate() { put3(out, Rig::DOTS + 3 * i, o[g] + rot(r[g], self.dot[i])); }
        for (i, g) in [FOOT_L, FOOT_R, HAND_L, HAND_R].into_iter().enumerate() { put3(out, Rig::ENDS + 3 * i, o[g]); }
        let (y, z) = (V::of(0.0, 1.0, 0.0), V::of(0.0, 0.0, 1.0));
        put3(out, Rig::GEO, rot(r[3], y)); put3(out, Rig::GEO + 3, rot(r[3], z)); put3(out, Rig::GEO + 6, rot(r[5], y));
    }

    fn back(&self, v: &[F], d: &mut [F], q: usize, c: usize, out: usize) {
        let w = |j: usize| quat(v, out + Rig::OUT + 4 * j);
        let r = |s: usize| quat(v, out + Rig::OUT + 4 * JOINTS + 4 * s);
        let g3 = |d: &[F], i: usize| vec3(d, out + i);
        let mut go = [V::ZERO; SEGS];
        let mut gr = [Q { x: F::ZERO, y: F::ZERO, z: F::ZERO, w: F::ZERO }; SEGS];
        let com = g3(d, Rig::COM);
        for s in 0..SEGS { let g = com * self.m[s]; go[s] += g; addq(&mut gr[s], rot_back(r(s), self.com[s], g)); }
        for (i, &(s, _)) in DOT.iter().enumerate() { let g = g3(d, Rig::DOTS + 3 * i); go[s] += g; addq(&mut gr[s], rot_back(r(s), self.dot[i], g)); }
        for (i, s) in [FOOT_L, FOOT_R, HAND_L, HAND_R].into_iter().enumerate() { go[s] += g3(d, Rig::ENDS + 3 * i); }
        let (y, z) = (V::of(0.0, 1.0, 0.0), V::of(0.0, 0.0, 1.0));
        for (i, s, a) in [(0, 3, y), (3, 3, z), (6, 5, y)] { let g = g3(d, Rig::GEO + i); addq(&mut gr[s], rot_back(r(s), a, g)); }
        for s in (1..SEGS).rev() {
            let (a, j) = (PARENT[s], s - 1);
            let g = go[s];
            go[a] += g;
            let ra = r(a);
            let e = rot_back(ra, self.off[s], g);
            addq(&mut gr[a], e);
            let g = gr[s];
            addq(&mut gr[a], g.mul(w(j).conj()));
            let g = self.f[j].conj().mul(ra.conj().mul(g)).mul(self.f[j]);
            let p = self.place[j];
            let [cx, cy, cz] = p.map(|p| p.map_or(F::ZERO, |i| v[c + i]));
            let w = Swing::of(cx, cy, cz);
            let (gx, gy, gc) = (g.x * w.k - g.y * w.s, g.x * w.s + g.y * w.k, g.z * w.s + g.w * w.k);
            let (gs, gk) = (g.x * w.ay - g.y * w.ax + g.z * w.c, g.x * w.ax + g.y * w.ay + g.w * w.c);
            let gt = (gx * cx + gy * cy) * w.dsn - gc * w.sn * 0.25;
            if let Some(i) = p[0] { d[c + i] += gx * w.sn + cx * gt * 2.0; }
            if let Some(i) = p[1] { d[c + i] += gy * w.sn + cy * gt * 2.0; }
            if let Some(i) = p[2] { d[c + i] += (gs * w.k - gk * w.s) * 0.5; }
        }
        let g = gr[0];
        d[q] += g.x; d[q + 1] += g.y; d[q + 2] += g.z; d[q + 3] += g.w;
    }
}
