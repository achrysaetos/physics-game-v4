//! A record of plain arithmetic on sixteen samples at once, so that slopes can be taken back through it.
use super::simd::*;

/// `n` values in a row on the tape.
#[derive(Clone, Copy, Debug)]
pub struct X { pub i: usize, pub n: usize }
impl X { #[inline(always)] pub fn at(self, k: usize, n: usize) -> X { debug_assert!(k + n <= self.n); X { i: self.i + k, n } } }

#[derive(Clone, Copy)]
enum Op { Add, Sub, Mul, Each, Scale, Div, Sqrt, Clip, Soft, Abs, Len3, Sum, Turn, Exp }

#[derive(Clone, Copy)]
struct Rec { op: Op, n: u32, o: u32, a: u32, b: u32, k: f32 }

#[derive(Default)]
pub struct Tape { pub v: Vec<F>, pub d: Vec<F>, ops: Vec<Rec> }

impl Tape {
    pub fn clear(&mut self) { self.v.clear(); self.ops.clear(); }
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
