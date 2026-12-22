//! Dense networks trained on the CPU's AMX unit in bfloat16. Data comes in blocks of sixteen samples, one register per feature.
use super::simd::*;
use std::arch::asm;
use std::arch::x86_64::*;
use std::io::{Read, Write};

/// One AMX tile: sixteen rows of 32 bfloat16.
#[derive(Clone, Copy)]
#[repr(C, align(64))]
pub struct Tile([u16; 512]);
const BLANK: Tile = Tile([0; 512]);

#[repr(C, align(64))]
struct Config { palette: u8, start: u8, rest: [u8; 14], colsb: [u16; 16], rows: [u8; 16] }

/// Asks the kernel for the tile registers and shapes them; once per thread that multiplies.
pub fn ready() {
    unsafe {
        let mut r: i64 = 158;
        asm!("syscall", inlateout("rax") r, in("rdi") 0x1023, in("rsi") 18, out("rcx") _, out("r11") _);
        assert!(r == 0, "no AMX tiles on this machine");
        let mut c = Config { palette: 1, start: 0, rest: [0; 14], colsb: [0; 16], rows: [0; 16] };
        for i in 0..8 { c.colsb[i] = 64; c.rows[i] = 16; }
        asm!("ldtilecfg [{0}]", in(reg) &c);
        // Denormals to zero.
        let mut s = 0u32;
        asm!("stmxcsr [{0}]", in(reg) &mut s);
        s |= 0x8040;
        asm!("ldmxcsr [{0}]", in(reg) &s);
    }
}

/// c[r][q] = sum over k of a[r][k] b[q][k], all in tiles; nr and nq even. `c` gives each result tile's place.
/// With `more`, on top of what is there.
#[inline(always)]
unsafe fn mult(nr: usize, nq: usize, nk: usize, a: *const Tile, b: *const Tile, c: impl Fn(usize, usize) -> *mut f32, stride: usize, more: bool) {
    for r in (0..nr).step_by(2) {
        for q in (0..nq).step_by(2) {
            if more {
                asm!(
                    "tileloadd tmm0, [{c0} + {s}]", "tileloadd tmm1, [{c1} + {s}]", "tileloadd tmm2, [{c2} + {s}]", "tileloadd tmm3, [{c3} + {s}]",
                    c0 = in(reg) c(r, q), c1 = in(reg) c(r, q + 1), c2 = in(reg) c(r + 1, q), c3 = in(reg) c(r + 1, q + 1), s = in(reg) stride,
                    out("tmm0") _, out("tmm1") _, out("tmm2") _, out("tmm3") _,
                );
            } else { asm!("tilezero tmm0", "tilezero tmm1", "tilezero tmm2", "tilezero tmm3", out("tmm0") _, out("tmm1") _, out("tmm2") _, out("tmm3") _); }
            asm!(
                "2:",
                "tileloadd tmm4, [{a0} + {s}]", "tileloadd tmm6, [{b0} + {s}]", "tdpbf16ps tmm0, tmm4, tmm6",
                "tileloadd tmm7, [{b1} + {s}]", "tdpbf16ps tmm1, tmm4, tmm7",
                "tileloadd tmm5, [{a1} + {s}]", "tdpbf16ps tmm2, tmm5, tmm6", "tdpbf16ps tmm3, tmm5, tmm7",
                "add {a0}, 1024", "add {a1}, 1024", "add {b0}, 1024", "add {b1}, 1024",
                "dec {k}", "jnz 2b",
                a0 = inout(reg) a.add(r * nk) => _, a1 = inout(reg) a.add((r + 1) * nk) => _,
                b0 = inout(reg) b.add(q * nk) => _, b1 = inout(reg) b.add((q + 1) * nk) => _,
                k = inout(reg) nk => _, s = in(reg) 64usize,
                out("tmm0") _, out("tmm1") _, out("tmm2") _, out("tmm3") _, out("tmm4") _, out("tmm5") _, out("tmm6") _, out("tmm7") _,
            );
            asm!(
                "tilestored [{c0} + {s}], tmm0", "tilestored [{c1} + {s}], tmm1", "tilestored [{c2} + {s}], tmm2", "tilestored [{c3} + {s}], tmm3",
                c0 = in(reg) c(r, q), c1 = in(reg) c(r, q + 1), c2 = in(reg) c(r + 1, q), c3 = in(reg) c(r + 1, q + 1), s = in(reg) stride,
            );
        }
    }
}

#[inline(always)]
unsafe fn half(x: F) -> __m512i { _mm512_add_epi32(_mm512_castps_si512(x.0), _mm512_set1_epi32(0x8000)) }

/// Two registers side by side as 32 bfloat16.
#[inline(always)]
unsafe fn join(a: F, b: F) -> __m512i {
    let (a, b) = (_mm512_cvtepi32_epi16(_mm512_srli_epi32::<16>(half(a))), _mm512_cvtepi32_epi16(_mm512_srli_epi32::<16>(half(b))));
    _mm512_inserti64x4::<1>(_mm512_castsi256_si512(a), b)
}

/// Pairs of features interleaved by sample, as the right-hand side of a product wants them.
unsafe fn pairs(x: &[F], out: &mut [Tile]) {
    for (t, o) in out.iter_mut().enumerate() {
        for r in 0..16 {
            let lo = _mm512_srli_epi32::<16>(half(x[t * 32 + 2 * r]));
            let hi = _mm512_and_si512(half(x[t * 32 + 2 * r + 1]), _mm512_set1_epi32(0xffff0000u32 as i32));
            _mm512_store_si512(o.0.as_mut_ptr().add(r * 32) as *mut __m512i, _mm512_or_si512(lo, hi));
        }
    }
}

pub unsafe fn flip(r: &mut [__m512i; 16]) {
    let mut t = [_mm512_setzero_si512(); 16];
    for i in 0..8 { t[2 * i] = _mm512_unpacklo_epi32(r[2 * i], r[2 * i + 1]); t[2 * i + 1] = _mm512_unpackhi_epi32(r[2 * i], r[2 * i + 1]); }
    for i in 0..4 {
        let (a, b, c, d) = (t[4 * i], t[4 * i + 1], t[4 * i + 2], t[4 * i + 3]);
        r[4 * i] = _mm512_unpacklo_epi64(a, c); r[4 * i + 1] = _mm512_unpackhi_epi64(a, c); r[4 * i + 2] = _mm512_unpacklo_epi64(b, d); r[4 * i + 3] = _mm512_unpackhi_epi64(b, d);
    }
    for i in 0..4 {
        let (a, b, c, d) = (r[i], r[i + 4], r[i + 8], r[i + 12]);
        let (e, f, g, h) = (_mm512_shuffle_i32x4::<0x88>(a, b), _mm512_shuffle_i32x4::<0x88>(c, d), _mm512_shuffle_i32x4::<0xdd>(a, b), _mm512_shuffle_i32x4::<0xdd>(c, d));
        t[i] = _mm512_shuffle_i32x4::<0x88>(e, f); t[i + 8] = _mm512_shuffle_i32x4::<0xdd>(e, f); t[i + 4] = _mm512_shuffle_i32x4::<0x88>(g, h); t[i + 12] = _mm512_shuffle_i32x4::<0xdd>(g, h);
    }
    *r = t;
}

/// Sixteen rows of samples turned into one register per feature.
pub fn turn_in(rows: [&[f32]; L], out: &mut [F]) {
    let n = out.len();
    let mut j = 0;
    while j + 16 <= n {
        unsafe {
            let mut r = [_mm512_setzero_si512(); 16];
            for l in 0..16 { r[l] = _mm512_loadu_si512(rows[l][j..].as_ptr() as *const __m512i); }
            flip(&mut r);
            for k in 0..16 { out[j + k] = F(_mm512_castsi512_ps(r[k])); }
        }
        j += 16;
    }
    while j < n { for l in 0..16 { out[j].set(l, rows[l][j]); } j += 1; }
}

#[inline(always)]
fn elu(x: F) -> F { x.gt(F::ZERO).pick(x, x.exp() - F::ONE) }

/// Mean and spread of each input, kept while practising.
#[derive(Clone)]
pub struct Norm { pub mean: Vec<f64>, pub var: Vec<f64>, pub count: f64, pub cap: f64, m: Vec<f32>, k: Vec<f32> }

impl Norm {
    pub fn new(n: usize, cap: f64) -> Self { Norm { mean: vec![0.0; n], var: vec![1.0; n], count: 0.01, cap, m: vec![0.0; n], k: vec![1.0; n] } }
    pub fn settle(&mut self) { for i in 0..self.mean.len() { self.m[i] = self.mean[i] as f32; self.k[i] = (1.0 / (self.var[i] + 1e-3).sqrt()) as f32; } }
    /// Takes in blocks of raw inputs.
    pub fn learn(&mut self, x: &[Vec<F>]) {
        let n = (x.len() * L) as f64;
        for i in 0..self.mean.len() {
            let (mut s, mut q) = (0.0, 0.0);
            for b in x { for v in b[i].arr() { s += *v as f64; q += (*v as f64) * (*v as f64); } }
            let (m, v) = (s / n, (q / n - (s / n) * (s / n)).max(0.0));
            let (d, t) = (m - self.mean[i], self.count + n);
            self.var[i] = (self.var[i] * self.count + v * n + d * d * self.count * n / t) / t;
            self.mean[i] += d * n / t;
        }
        self.count = (self.count + n).min(self.cap);
        self.settle();
    }
}

struct Layer { ni: usize, no: usize, pi: usize, po: usize, w: Vec<f32>, b: Vec<f32>, m: Vec<f32>, v: Vec<f32>, mb: Vec<f32>, vb: Vec<f32>, fwd: Vec<Tile>, bwd: Vec<Tile> }

pub struct Net { pub norm: Norm, l: Vec<Layer>, t: i32 }

/// One thread's record of a rollout through a network, so the way back can be taken.
pub struct Memo { nb: usize, x: Vec<Vec<F>>, dy: Vec<Vec<F>>, dx: Vec<F>, tiles: Vec<Tile>, a: Vec<Tile>, b: Vec<Tile> }

#[derive(Default)]
pub struct Grad { w: Vec<Vec<f32>>, b: Vec<Vec<f32>> }

const EDGE: f32 = 5.0;
/// Pairs of blocks whose slopes are summed in one go.
const PART: usize = 16;

impl Net {
    pub fn new(dims: &[usize], gain: f32, cap: f64, r: &mut crate::math::Rng) -> Self {
        let n = dims.len() - 1;
        let l = (0..n).map(|i| {
            let (ni, no) = (dims[i], dims[i + 1]);
            let (pi, po) = (ni.next_multiple_of(32), no.next_multiple_of(32));
            let mut w = vec![0f32; pi * po];
            let g = if i == n - 1 { gain } else { 2f32.sqrt() } / (ni as f32).sqrt();
            for o in 0..no { for k in 0..ni { w[o * pi + k] = g * r.normal() as f32; } }
            Layer { ni, no, pi, po, m: vec![0.0; pi * po], v: vec![0.0; pi * po], w, b: vec![0.0; po], mb: vec![0.0; po], vb: vec![0.0; po], fwd: vec![BLANK; pi * po / 512], bwd: vec![BLANK; pi * po / 512] }
        }).collect();
        let mut s = Net { norm: Norm::new(dims[0], cap), l, t: 0 };
        s.pack();
        s
    }

    pub fn dims(&self) -> Vec<usize> { let mut d = vec![self.l[0].ni]; d.extend(self.l.iter().map(|l| l.no)); d }

    /// The same network with inputs added at the end, which count for nothing yet.
    pub fn grow(&mut self, ni: usize) {
        let l = &mut self.l[0];
        if ni <= l.ni { return; }
        let pi = ni.next_multiple_of(32);
        for a in [&mut l.w, &mut l.m, &mut l.v] { let mut n = vec![0f32; pi * l.po]; for r in 0..l.no { n[r * pi..][..l.ni].copy_from_slice(&a[r * l.pi..][..l.ni]); } *a = n; }
        (l.fwd, l.bwd) = (vec![BLANK; pi * l.po / 512], vec![BLANK; pi * l.po / 512]);
        (l.ni, l.pi) = (ni, pi);
        let n = &mut self.norm;
        for (a, x) in [(&mut n.mean, 0.0), (&mut n.var, 1.0)] { a.resize(ni, x); }
        n.m.resize(ni, 0.0); n.k.resize(ni, 1.0);
        n.settle();
        self.pack();
    }

    fn pack(&mut self) {
        for l in &mut self.l {
            let (pi, po) = (l.pi, l.po);
            unsafe {
                for o in 0..po / 16 { for i in 0..pi / 32 { let t = &mut l.fwd[o * (pi / 32) + i]; for r in 0..16 {
                    let p = l.w.as_ptr().add((o * 16 + r) * pi + i * 32);
                    _mm512_store_si512(t.0.as_mut_ptr().add(r * 32) as *mut __m512i, join(F(_mm512_loadu_ps(p)), F(_mm512_loadu_ps(p.add(16)))));
                } } }
                for i in 0..pi / 16 { for o in 0..po / 32 {
                    let t = &mut l.bwd[i * (po / 32) + o];
                    let mut h = [[_mm512_setzero_si512(); 16]; 2];
                    for s in 0..2 { for r in 0..16 { h[s][r] = _mm512_loadu_si512(l.w.as_ptr().add((o * 32 + s * 16 + r) * pi + i * 16) as *const __m512i); } flip(&mut h[s]); }
                    for r in 0..16 { _mm512_store_si512(t.0.as_mut_ptr().add(r * 32) as *mut __m512i, join(F(_mm512_castsi512_ps(h[0][r])), F(_mm512_castsi512_ps(h[1][r])))); }
                } }
            }
        }
    }

    pub fn memo(&self, nb: usize, steps: usize) -> Memo {
        assert!(nb % 2 == 0);
        let z = |n: usize| vec![F::ZERO; n];
        let mut x = vec![z(steps * nb * self.l[0].pi)];
        for l in &self.l { x.push(z(steps * nb * l.po)); }
        let big = self.l.iter().map(|l| l.pi.max(l.po)).max().unwrap();
        let pairs = steps * nb / 2;
        Memo { nb, x, dy: self.l.iter().map(|l| z(steps * nb * l.po)).collect(), dx: z(nb * big), tiles: vec![BLANK; nb * big / 32], a: vec![BLANK; pairs * big / 16], b: vec![BLANK; pairs * big / 16] }
    }

    pub fn grads(&self) -> Grad { Grad { w: self.l.iter().map(|l| vec![0.0; l.w.len()]).collect(), b: self.l.iter().map(|l| vec![0.0; l.po]).collect() } }

    /// Slot for one block's scaled inputs.
    pub fn slot<'a>(&self, m: &'a mut Memo, h: usize, b: usize) -> &'a mut [F] { let p = self.l[0].pi; &mut m.x[0][(h * m.nb + b) * p..][..p] }
    #[inline(always)] pub fn scaled(&self, i: usize, x: F) -> F { ((x - F::of(self.norm.m[i])) * self.norm.k[i]).clamp(F::of(-EDGE), F::of(EDGE)) }
    /// Slope of input i with respect to its raw value where it was not clipped.
    #[inline(always)] pub fn slope(&self, i: usize, scaled: F, d: F) -> F { scaled.abs().lt(F::of(EDGE)).keep(d) * self.norm.k[i] }
    pub fn out<'a>(&self, m: &'a Memo, h: usize, b: usize) -> &'a [F] { let l = self.l.last().unwrap(); &m.x[self.l.len()][(h * m.nb + b) * l.po..][..l.no] }
    pub fn out_slope<'a>(&self, m: &'a mut Memo, h: usize, b: usize) -> &'a mut [F] { let l = self.l.last().unwrap(); &mut m.dy[self.l.len() - 1][(h * m.nb + b) * l.po..][..l.no] }
    pub fn in_slope<'a>(&self, m: &'a Memo, b: usize) -> &'a [F] { let p = self.l[0].pi; &m.dx[b * p..][..p] }

    pub fn forward(&self, m: &mut Memo, h: usize) {
        let nb = m.nb;
        for (i, l) in self.l.iter().enumerate() {
            let (pi, po) = (l.pi, l.po);
            let k = pi / 32;
            let (a, b) = m.x.split_at_mut(i + 1);
            let (x, y) = (&a[i][h * nb * pi..][..nb * pi], &mut b[0][h * nb * po..][..nb * po]);
            unsafe {
                for q in 0..nb { pairs(&x[q * pi..][..pi], &mut m.tiles[q * k..][..k]); }
                let p = y.as_mut_ptr() as *mut f32;
                mult(po / 16, nb, k, l.fwd.as_ptr(), m.tiles.as_ptr(), |r, q| p.add((q * po + r * 16) * 16), 64, false);
            }
            let last = i + 1 == self.l.len();
            for q in 0..nb { for o in 0..po { let v = &mut y[q * po + o]; let s = *v + F::of(l.b[o]); *v = if last { s } else { elu(s) }; } }
        }
    }

    /// From the slopes at the outputs of step `h` to those at every layer, and at the inputs.
    pub fn backward(&self, m: &mut Memo, h: usize) {
        let nb = m.nb;
        for i in (0..self.l.len()).rev() {
            let l = &self.l[i];
            let (pi, po) = (l.pi, l.po);
            let k = po / 32;
            unsafe {
                let d = &m.dy[i][h * nb * po..][..nb * po];
                for q in 0..nb { pairs(&d[q * po..][..po], &mut m.tiles[q * k..][..k]); }
                let p = m.dx.as_mut_ptr() as *mut f32;
                mult(pi / 16, nb, k, l.bwd.as_ptr(), m.tiles.as_ptr(), |r, q| p.add((q * pi + r * 16) * 16), 64, false);
            }
            if i > 0 {
                let x = &m.x[i][h * nb * pi..][..nb * pi];
                let d = &mut m.dy[i - 1][h * nb * pi..][..nb * pi];
                for j in 0..nb * pi { d[j] = m.dx[j] * x[j].gt(F::ZERO).pick(F::ONE, x[j] + F::ONE); }
            }
        }
    }

    /// Slopes of the weights over the first `steps` steps, written over `g`.
    pub fn slopes(&self, m: &mut Memo, steps: usize, g: &mut Grad) {
        let nb = m.nb;
        let all = steps * nb / 2;
        for (i, l) in self.l.iter().enumerate() {
            let (pi, po) = (l.pi, l.po);
            let (x, d) = (&m.x[i], &m.dy[i]);
            // A stretch at a time, so that all of it stays in the core's own cache.
            for from in (0..all).step_by(PART) {
                let n = PART.min(all - from);
                unsafe {
                    for s in 0..n {
                        let at = from + s;
                        let (d0, d1) = (&d[2 * at * po..][..po], &d[(2 * at + 1) * po..][..po]);
                        for t in 0..po / 16 { let o = &mut m.a[t * n + s]; for r in 0..16 { _mm512_store_si512(o.0.as_mut_ptr().add(r * 32) as *mut __m512i, join(d0[t * 16 + r], d1[t * 16 + r])); } }
                        let (x0, x1) = (&x[2 * at * pi..][..pi], &x[(2 * at + 1) * pi..][..pi]);
                        for t in 0..pi / 16 {
                            let mut r = [_mm512_setzero_si512(); 16];
                            for j in 0..16 { r[j] = join(x0[t * 16 + j], x1[t * 16 + j]); }
                            flip(&mut r);
                            let o = &mut m.b[t * n + s];
                            for j in 0..16 { _mm512_store_si512(o.0.as_mut_ptr().add(j * 32) as *mut __m512i, r[j]); }
                        }
                    }
                    let p = g.w[i].as_mut_ptr();
                    mult(po / 16, pi / 16, n, m.a.as_ptr(), m.b.as_ptr(), |r, q| p.add(r * 16 * pi + q * 16), pi * 4, from > 0);
                }
            }
            for o in 0..po { let mut s = F::ZERO; for k in 0..2 * all { s += d[k * po + o]; } g.b[i][o] = s.sum(); }
        }
    }

    /// Inputs that never moved have weights nobody trained. Silences those, for a lesson in which they start to move.
    pub fn revive(&mut self, name: &str) {
        let l = &mut self.l[0];
        let mut n = 0;
        for i in 0..l.ni { if self.norm.var[i] < 1e-9 { n += 1; self.norm.mean[i] = 0.0; self.norm.var[i] = 1.0; for o in 0..l.no { for a in [&mut l.w, &mut l.m, &mut l.v] { a[o * l.pi + i] = 0.0; } } } }
        if n > 0 { println!("{name}: {n} inputs start from nothing"); }
        self.norm.settle();
        self.pack();
    }

    pub fn nudge(&mut self, j: usize, d: f32) { self.l.last_mut().unwrap().b[j] += d; }

    /// Moves the weights a share `k` of the way to another's. Only for a net that is exported: its packed copy stays behind.
    pub fn near(&mut self, o: &Net, k: f32) {
        for (a, b) in self.l.iter_mut().zip(&o.l) { for (x, y) in a.w.iter_mut().zip(&b.w).chain(a.b.iter_mut().zip(&b.b)) { *x += k * (y - *x); } }
    }

    pub fn size(g: &[&Grad]) -> f32 {
        let mut s = 0f64;
        for i in 0..g[0].w.len() {
            for j in (0..g[0].w[i].len()).step_by(16) { let mut x = F::ZERO; for k in g { x += load(&k.w[i][j..]); } s += (x * x).sum() as f64; }
            for j in (0..g[0].b[i].len()).step_by(16) { let mut x = F::ZERO; for k in g { x += load(&k.b[i][j..]); } s += (x * x).sum() as f64; }
        }
        s.sqrt() as f32
    }

    /// One Adam step on the sum of the threads' slopes, shortened to `most`. Returns their size before that.
    pub fn learn(&mut self, g: &[&Grad], lr: f32, most: f32) -> f32 {
        let n = Net::size(g);
        if !n.is_finite() { return n; }
        let k = (most / n.max(1e-12)).min(1.0);
        self.t += 1;
        let (b1, b2) = (0.9f32, 0.999f32);
        let (c1, c2) = (1.0 / (1.0 - b1.powi(self.t)), 1.0 / (1.0 - b2.powi(self.t)));
        let go = |w: &mut [f32], m: &mut [f32], v: &mut [f32], g: &dyn Fn(usize) -> F| {
            for j in (0..w.len()).step_by(16) {
                let x = g(j) * k;
                let a = x.mla(F::of(1.0 - b1), load(&m[j..]) * b1);
                let b = (x * x).mla(F::of(1.0 - b2), load(&v[j..]) * b2);
                store(a, &mut m[j..]); store(b, &mut v[j..]);
                store(load(&w[j..]) - a * (lr * c1) / ((b * c2).sqrt() + 1e-6), &mut w[j..]);
            }
        };
        for (i, l) in self.l.iter_mut().enumerate() {
            go(&mut l.w, &mut l.m, &mut l.v, &|j| { let mut x = F::ZERO; for q in g { x += load(&q.w[i][j..]); } x });
            go(&mut l.b, &mut l.mb, &mut l.vb, &|j| { let mut x = F::ZERO; for q in g { x += load(&q.b[i][j..]); } x });
        }
        self.pack();
        n
    }

    pub fn save(&self, f: &mut impl Write) {
        let d = self.dims();
        let mut o: Vec<u8> = (d.len() as u32).to_le_bytes().to_vec();
        for x in &d { o.extend((*x as u32).to_le_bytes()); }
        let mut p = |v: f32| o.extend(v.to_le_bytes());
        p(self.norm.count as f32); p(self.t as f32);
        for x in self.norm.mean.iter().chain(&self.norm.var) { p(*x as f32); }
        for l in &self.l { for a in [&l.w, &l.m, &l.v] { for r in 0..l.no { for c in 0..l.ni { p(a[r * l.pi + c]); } } } for a in [&l.b, &l.mb, &l.vb] { for r in 0..l.no { p(a[r]); } } }
        f.write_all(&o).unwrap();
    }

    /// As the game's `Policy` reads it.
    pub fn export(&self) -> Vec<u8> {
        let d = self.dims();
        let mut o = b"PGP1".to_vec();
        for x in [d[0], self.l.len()] { o.extend((x as u32).to_le_bytes()); }
        for x in self.norm.m[..d[0]].iter().chain(&self.norm.k[..d[0]]) { o.extend(x.to_le_bytes()); }
        for l in &self.l {
            for x in [l.no, l.ni] { o.extend((x as u32).to_le_bytes()); }
            for r in 0..l.no { for c in 0..l.ni { o.extend(l.w[r * l.pi + c].to_le_bytes()); } }
            for r in 0..l.no { o.extend(l.b[r].to_le_bytes()); }
        }
        o
    }

    /// Reads what `export` wrote; the memory of past slopes starts empty.
    pub fn import(b: &[u8], cap: f64) -> Self {
        assert!(b.starts_with(b"PGP1"), "not a network file");
        let mut at = 4;
        let mut n = || { at += 4; <[u8; 4]>::try_from(&b[at - 4..at]).expect("network file cut short") };
        let mut d = vec![u32::from_le_bytes(n()) as usize];
        let k = u32::from_le_bytes(n()) as usize;
        let norm: Vec<f32> = (0..2 * d[0]).map(|_| f32::from_le_bytes(n())).collect();
        let mut w = vec![];
        for _ in 0..k {
            let (no, ni) = (u32::from_le_bytes(n()) as usize, u32::from_le_bytes(n()) as usize);
            d.push(no);
            w.push((0..no * (ni + 1)).map(|_| f32::from_le_bytes(n())).collect::<Vec<f32>>());
        }
        let mut s = Net::new(&d, 0.0, cap, &mut crate::math::Rng::new(0));
        for i in 0..d[0] { s.norm.mean[i] = norm[i] as f64; s.norm.var[i] = (1.0 / (norm[d[0] + i] as f64).powi(2) - 1e-3).max(0.0); }
        s.norm.count = cap;
        for (l, w) in s.l.iter_mut().zip(&w) { for r in 0..l.no { l.w[r * l.pi..][..l.ni].copy_from_slice(&w[r * l.ni..][..l.ni]); l.b[r] = w[l.no * l.ni + r]; } }
        s.norm.settle();
        s.pack();
        s
    }

    pub fn load(f: &mut impl Read, cap: f64) -> Self {
        let mut w = [0u8; 4];
        let mut n = || { f.read_exact(&mut w).expect("network file cut short"); w };
        let k = u32::from_le_bytes(n()) as usize;
        let d: Vec<usize> = (0..k).map(|_| u32::from_le_bytes(n()) as usize).collect();
        let mut s = Net::new(&d, 0.0, cap, &mut crate::math::Rng::new(0));
        let mut g = || f32::from_le_bytes(n());
        s.norm.count = g() as f64; s.t = g() as i32;
        for x in s.norm.mean.iter_mut() { *x = g() as f64; }
        for x in s.norm.var.iter_mut() { *x = g() as f64; }
        for l in &mut s.l { let (no, ni, pi) = (l.no, l.ni, l.pi); for a in [&mut l.w, &mut l.m, &mut l.v] { for r in 0..no { for c in 0..ni { a[r * pi + c] = g(); } } } for a in [&mut l.b, &mut l.mb, &mut l.vb] { for r in 0..no { a[r] = g(); } } }
        s.norm.settle();
        s.pack();
        s
    }
}

impl Grad { pub fn offset(&self, j: usize) -> f32 { self.b.last().unwrap()[j] } }

#[inline(always)] pub fn load(x: &[f32]) -> F { unsafe { F(_mm512_loadu_ps(x[..16].as_ptr())) } }
#[inline(always)] pub fn store(v: F, x: &mut [f32]) { unsafe { _mm512_storeu_ps(x[..16].as_mut_ptr(), v.0) } }
