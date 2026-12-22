//! Sixteen f32 lanes and the small vector algebra the batch solver needs.
use std::arch::x86_64::*;
use std::ops::*;

pub const L: usize = 16;

#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(pub __m512);

#[derive(Clone, Copy)]
pub struct M(pub __mmask16);

macro_rules! op {
    ($t:ident, $f:ident, $i:ident) => { impl $t for F { type Output = F; #[inline(always)] fn $f(self, o: F) -> F { unsafe { F($i(self.0, o.0)) } } } };
}
op!(Add, add, _mm512_add_ps);
op!(Sub, sub, _mm512_sub_ps);
op!(Mul, mul, _mm512_mul_ps);
op!(Div, div, _mm512_div_ps);
impl Mul<f32> for F { type Output = F; #[inline(always)] fn mul(self, o: f32) -> F { self * F::of(o) } }
impl Add<f32> for F { type Output = F; #[inline(always)] fn add(self, o: f32) -> F { self + F::of(o) } }
impl Sub<f32> for F { type Output = F; #[inline(always)] fn sub(self, o: f32) -> F { self - F::of(o) } }
impl Neg for F { type Output = F; #[inline(always)] fn neg(self) -> F { F::ZERO - self } }
impl AddAssign for F { #[inline(always)] fn add_assign(&mut self, o: F) { *self = *self + o; } }
impl SubAssign for F { #[inline(always)] fn sub_assign(&mut self, o: F) { *self = *self - o; } }
impl MulAssign for F { #[inline(always)] fn mul_assign(&mut self, o: F) { *self = *self * o; } }

impl F {
    pub const ZERO: F = F(unsafe { std::mem::transmute::<[f32; 16], __m512>([0.0; 16]) });
    pub const ONE: F = F(unsafe { std::mem::transmute::<[f32; 16], __m512>([1.0; 16]) });
    #[inline(always)] pub fn of(x: f32) -> F { unsafe { F(_mm512_set1_ps(x)) } }
    #[inline(always)] pub fn arr(&self) -> &[f32; L] { unsafe { &*(self as *const F as *const [f32; L]) } }
    #[inline(always)] pub fn arr_mut(&mut self) -> &mut [f32; L] { unsafe { &mut *(self as *mut F as *mut [f32; L]) } }
    #[inline(always)] pub fn get(&self, l: usize) -> f32 { self.arr()[l] }
    #[inline(always)] pub fn set(&mut self, l: usize, x: f32) { self.arr_mut()[l] = x; }
    /// self * a + b
    #[inline(always)] pub fn mla(self, a: F, b: F) -> F { unsafe { F(_mm512_fmadd_ps(self.0, a.0, b.0)) } }
    /// b - self * a
    #[inline(always)] pub fn nmla(self, a: F, b: F) -> F { unsafe { F(_mm512_fnmadd_ps(self.0, a.0, b.0)) } }
    #[inline(always)] pub fn min(self, o: F) -> F { unsafe { F(_mm512_min_ps(self.0, o.0)) } }
    #[inline(always)] pub fn max(self, o: F) -> F { unsafe { F(_mm512_max_ps(self.0, o.0)) } }
    #[inline(always)] pub fn clamp(self, lo: F, hi: F) -> F { self.max(lo).min(hi) }
    #[inline(always)] pub fn sqrt(self) -> F { unsafe { F(_mm512_sqrt_ps(self.0)) } }
    #[inline(always)] pub fn abs(self) -> F { unsafe { F(_mm512_abs_ps(self.0)) } }
    /// Reciprocal to about 23 bits.
    #[inline(always)] pub fn inv(self) -> F { unsafe { let e = F(_mm512_rcp14_ps(self.0)); e * self.nmla(e, F::of(2.0)) } }
    #[inline(always)] pub fn gt(self, o: F) -> M { unsafe { M(_mm512_cmp_ps_mask::<_CMP_GT_OQ>(self.0, o.0)) } }
    #[inline(always)] pub fn lt(self, o: F) -> M { unsafe { M(_mm512_cmp_ps_mask::<_CMP_LT_OQ>(self.0, o.0)) } }
    /// e^x to about 22 bits.
    #[inline(always)] pub fn exp(self) -> F {
        unsafe {
            let x = self.clamp(F::of(-87.0), F::of(87.0)) * std::f32::consts::LOG2_E;
            let n = F(_mm512_roundscale_ps::<0>(x.0));
            let f = (x - n) * std::f32::consts::LN_2;
            let p = F::of(1.0 / 720.0).mla(f, F::of(1.0 / 120.0)).mla(f, F::of(1.0 / 24.0)).mla(f, F::of(1.0 / 6.0)).mla(f, F::of(0.5)).mla(f, F::ONE).mla(f, F::ONE);
            F(_mm512_scalef_ps(p.0, n.0))
        }
    }
    #[inline(always)] pub fn sum(self) -> f32 { unsafe { _mm512_reduce_add_ps(self.0) } }

    /// Angle in 0..pi of (x, y) with y >= 0, or signed when y is negative.
    #[inline]
    pub fn atan2(y: F, x: F) -> F {
        let (ay, ax) = (y.abs(), x.abs());
        let hi = ay.max(ax).max(F::of(1e-30));
        let lo = ay.min(ax);
        let r = lo * hi.inv();
        // tan(pi/8) splits the range so a short odd polynomial is exact to f32.
        let big = r.gt(F::of(0.414_213_56));
        let r = big.pick((r - F::ONE) * (r + F::ONE).inv(), r);
        let z = r * r;
        let p = F::of(8.053_744_5e-2).mla(z, F::of(-1.387_768_6e-1)).mla(z, F::of(1.997_771_1e-1)).mla(z, F::of(-3.333_294_9e-1));
        let a = (p * z).mla(r, r) + big.pick(F::of(std::f32::consts::FRAC_PI_4), F::ZERO);
        let a = ay.gt(ax).pick(F::of(std::f32::consts::FRAC_PI_2) - a, a);
        let a = x.lt(F::ZERO).pick(F::of(std::f32::consts::PI) - a, a);
        y.lt(F::ZERO).pick(-a, a)
    }
}

impl M {
    pub const NONE: M = M(0);
    pub const ALL: M = M(0xffff);
    #[inline(always)] pub fn pick(self, yes: F, no: F) -> F { unsafe { F(_mm512_mask_blend_ps(self.0, no.0, yes.0)) } }
    #[inline(always)] pub fn keep(self, x: F) -> F { unsafe { F(_mm512_maskz_mov_ps(self.0, x.0)) } }
    #[inline(always)] pub fn any(self) -> bool { self.0 != 0 }
    #[inline(always)] pub fn and(self, o: M) -> M { M(self.0 & o.0) }
    #[inline(always)] pub fn or(self, o: M) -> M { M(self.0 | o.0) }
    #[inline(always)] pub fn not(self) -> M { M(!self.0) }
    #[inline(always)] pub fn lane(self, l: usize) -> bool { self.0 >> l & 1 == 1 }
    #[inline(always)] pub fn keep3(self, v: V) -> V { V { x: self.keep(v.x), y: self.keep(v.y), z: self.keep(v.z) } }
    #[inline(always)] pub fn pick3(self, a: V, b: V) -> V { V { x: self.pick(a.x, b.x), y: self.pick(a.y, b.y), z: self.pick(a.z, b.z) } }
}

#[derive(Clone, Copy)]
pub struct V { pub x: F, pub y: F, pub z: F }

impl Add for V { type Output = V; #[inline(always)] fn add(self, o: V) -> V { V { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z } } }
impl Sub for V { type Output = V; #[inline(always)] fn sub(self, o: V) -> V { V { x: self.x - o.x, y: self.y - o.y, z: self.z - o.z } } }
impl Neg for V { type Output = V; #[inline(always)] fn neg(self) -> V { V { x: -self.x, y: -self.y, z: -self.z } } }
impl Mul<F> for V { type Output = V; #[inline(always)] fn mul(self, o: F) -> V { V { x: self.x * o, y: self.y * o, z: self.z * o } } }
impl AddAssign for V { #[inline(always)] fn add_assign(&mut self, o: V) { *self = *self + o; } }
impl SubAssign for V { #[inline(always)] fn sub_assign(&mut self, o: V) { *self = *self - o; } }

impl V {
    pub const ZERO: V = V { x: F::ZERO, y: F::ZERO, z: F::ZERO };
    #[inline(always)] pub fn of(x: f32, y: f32, z: f32) -> V { V { x: F::of(x), y: F::of(y), z: F::of(z) } }
    #[inline(always)] pub fn dot(self, o: V) -> F { self.x.mla(o.x, self.y.mla(o.y, self.z * o.z)) }
    #[inline(always)] pub fn cross(self, o: V) -> V {
        V { x: self.z.nmla(o.y, self.y * o.z), y: self.x.nmla(o.z, self.z * o.x), z: self.y.nmla(o.x, self.x * o.y) }
    }
    /// self + a * s
    #[inline(always)] pub fn plus(self, a: V, s: F) -> V { V { x: a.x.mla(s, self.x), y: a.y.mla(s, self.y), z: a.z.mla(s, self.z) } }
    #[inline(always)] pub fn less(self, a: V, s: F) -> V { V { x: a.x.nmla(s, self.x), y: a.y.nmla(s, self.y), z: a.z.nmla(s, self.z) } }
    #[inline(always)] pub fn len2(self) -> F { self.dot(self) }
    #[inline(always)] pub fn len(self) -> F { self.len2().sqrt() }
    #[inline(always)] pub fn get(&self, l: usize) -> [f32; 3] { [self.x.get(l), self.y.get(l), self.z.get(l)] }
    #[inline(always)] pub fn set(&mut self, l: usize, v: [f32; 3]) { self.x.set(l, v[0]); self.y.set(l, v[1]); self.z.set(l, v[2]); }
    #[inline(always)] pub fn at(&self, i: usize) -> F { match i { 0 => self.x, 1 => self.y, _ => self.z } }
    #[inline(always)] pub fn at_mut(&mut self, i: usize) -> &mut F { match i { 0 => &mut self.x, 1 => &mut self.y, _ => &mut self.z } }
}

/// Symmetric matrix.
#[derive(Clone, Copy)]
pub struct S { pub xx: F, pub yy: F, pub zz: F, pub xy: F, pub xz: F, pub yz: F }

impl S {
    pub const ZERO: S = S { xx: F::ZERO, yy: F::ZERO, zz: F::ZERO, xy: F::ZERO, xz: F::ZERO, yz: F::ZERO };
    #[inline(always)] pub fn mul(&self, v: V) -> V {
        V { x: self.xx.mla(v.x, self.xy.mla(v.y, self.xz * v.z)), y: self.xy.mla(v.x, self.yy.mla(v.y, self.yz * v.z)), z: self.xz.mla(v.x, self.yz.mla(v.y, self.zz * v.z)) }
    }
    /// R * self * R^T
    #[inline(always)] pub fn turned(&self, r: &R) -> S {
        let (a, b, c) = (self.mul(V { x: r.x.x, y: r.y.x, z: r.z.x }), self.mul(V { x: r.x.y, y: r.y.y, z: r.z.y }), self.mul(V { x: r.x.z, y: r.y.z, z: r.z.z }));
        // Rows of R times the columns just made.
        let (r0, r1, r2) = (V { x: r.x.x, y: r.y.x, z: r.z.x }, V { x: r.x.y, y: r.y.y, z: r.z.y }, V { x: r.x.z, y: r.y.z, z: r.z.z });
        S { xx: r0.dot(a), yy: r1.dot(b), zz: r2.dot(c), xy: r0.dot(b), xz: r0.dot(c), yz: r1.dot(c) }
    }
    #[inline(always)] pub fn inverse(&self) -> S {
        let (a, b, c, d, e, f) = (self.xx, self.xy, self.xz, self.yy, self.yz, self.zz);
        let c00 = e.nmla(e, d * f);
        let c01 = b.nmla(f, c * e);
        let c02 = c.nmla(d, b * e);
        let i = a.mla(c00, b.mla(c01, c * c02)).inv();
        S { xx: c00 * i, xy: c01 * i, xz: c02 * i, yy: c.nmla(c, a * f) * i, yz: a.nmla(e, b * c) * i, zz: b.nmla(b, a * d) * i }
    }
    /// Adds -[r]x I [r]x, the effect of an arm r on the inverse mass seen at its end.
    #[inline(always)] pub fn arm(&mut self, i: &S, r: V) {
        // Columns of I [r]x.
        let c0 = i.mul(V { x: F::ZERO, y: r.z, z: -r.y });
        let c1 = i.mul(V { x: -r.z, y: F::ZERO, z: r.x });
        let c2 = i.mul(V { x: r.y, y: -r.x, z: F::ZERO });
        // -[r]x c = c x r
        self.xx += r.y.nmla(c0.z, c0.y * r.z);
        self.xy += r.y.nmla(c1.z, c1.y * r.z);
        self.xz += r.y.nmla(c2.z, c2.y * r.z);
        self.yy += r.z.nmla(c1.x, c1.z * r.x);
        self.yz += r.z.nmla(c2.x, c2.z * r.x);
        self.zz += r.x.nmla(c2.y, c2.x * r.y);
    }
    #[inline(always)] pub fn add_diag(&mut self, d: F) { self.xx += d; self.yy += d; self.zz += d; }
}

/// Rotation matrix by columns.
#[derive(Clone, Copy)]
pub struct R { pub x: V, pub y: V, pub z: V }
impl R {
    #[inline(always)] pub fn mul(&self, v: V) -> V { (self.x * v.x).plus(self.y, v.y).plus(self.z, v.z) }
    #[inline(always)] pub fn tmul(&self, v: V) -> V { V { x: self.x.dot(v), y: self.y.dot(v), z: self.z.dot(v) } }
}

#[derive(Clone, Copy)]
pub struct Q { pub x: F, pub y: F, pub z: F, pub w: F }
impl Q {
    pub const ONE: Q = Q { x: F::ZERO, y: F::ZERO, z: F::ZERO, w: F::ONE };
    #[inline(always)] pub fn mul(self, o: Q) -> Q {
        Q {
            x: self.w.mla(o.x, self.x.mla(o.w, self.z.nmla(o.y, self.y * o.z))),
            y: self.w.mla(o.y, self.y.mla(o.w, self.x.nmla(o.z, self.z * o.x))),
            z: self.w.mla(o.z, self.z.mla(o.w, self.y.nmla(o.x, self.x * o.y))),
            w: self.x.nmla(o.x, self.y.nmla(o.y, self.z.nmla(o.z, self.w * o.w))),
        }
    }
    #[inline(always)] pub fn conj(self) -> Q { Q { x: -self.x, y: -self.y, z: -self.z, w: self.w } }
    #[inline(always)] pub fn mat(self) -> R {
        let (x2, y2, z2) = (self.x + self.x, self.y + self.y, self.z + self.z);
        let (xx, xy, xz) = (self.x * x2, self.x * y2, self.x * z2);
        let (yy, yz, zz) = (self.y * y2, self.y * z2, self.z * z2);
        let (wx, wy, wz) = (self.w * x2, self.w * y2, self.w * z2);
        R { x: V { x: F::ONE - (yy + zz), y: xy + wz, z: xz - wy }, y: V { x: xy - wz, y: F::ONE - (xx + zz), z: yz + wx }, z: V { x: xz + wy, y: yz - wx, z: F::ONE - (xx + yy) } }
    }
    #[inline(always)] pub fn get(&self, l: usize) -> [f32; 4] { [self.x.get(l), self.y.get(l), self.z.get(l), self.w.get(l)] }
    #[inline(always)] pub fn set(&mut self, l: usize, q: [f32; 4]) { self.x.set(l, q[0]); self.y.set(l, q[1]); self.z.set(l, q[2]); self.w.set(l, q[3]); }
}
