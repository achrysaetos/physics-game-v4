//! Single-precision vectors held in one SIMD register. Soft bodies are many and need no more.
use crate::math::{Q, V3};
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[cfg(target_arch = "x86_64")]
mod reg {
    pub use std::arch::x86_64::__m128 as R;
    use std::arch::x86_64::*;
    #[inline(always)] pub fn load(a: [f32; 4]) -> R { unsafe { _mm_loadu_ps(a.as_ptr()) } }
    #[inline(always)] pub fn store(r: R) -> [f32; 4] { let mut a = [0.0; 4]; unsafe { _mm_storeu_ps(a.as_mut_ptr(), r) }; a }
    #[inline(always)] pub fn splat(x: f32) -> R { unsafe { _mm_set1_ps(x) } }
    #[inline(always)] pub fn add(a: R, b: R) -> R { unsafe { _mm_add_ps(a, b) } }
    #[inline(always)] pub fn sub(a: R, b: R) -> R { unsafe { _mm_sub_ps(a, b) } }
    #[inline(always)] pub fn mul(a: R, b: R) -> R { unsafe { _mm_mul_ps(a, b) } }
    #[inline(always)] pub fn first(a: R) -> f32 { unsafe { _mm_cvtss_f32(a) } }
    #[inline(always)] pub fn yzx(a: R) -> R { unsafe { _mm_shuffle_ps::<0b11_00_10_01>(a, a) } }
    #[inline(always)] pub fn zxy(a: R) -> R { unsafe { _mm_shuffle_ps::<0b11_01_00_10>(a, a) } }
    #[inline(always)] pub fn lane<const I: i32>(a: R) -> R { unsafe { match I { 0 => _mm_shuffle_ps::<0x00>(a, a), 1 => _mm_shuffle_ps::<0x55>(a, a), _ => _mm_shuffle_ps::<0xaa>(a, a) } } }
}
#[cfg(target_arch = "wasm32")]
mod reg {
    pub use std::arch::wasm32::v128 as R;
    use std::arch::wasm32::*;
    #[inline(always)] pub fn load(a: [f32; 4]) -> R { f32x4(a[0], a[1], a[2], a[3]) }
    #[inline(always)] pub fn store(r: R) -> [f32; 4] { [f32x4_extract_lane::<0>(r), f32x4_extract_lane::<1>(r), f32x4_extract_lane::<2>(r), f32x4_extract_lane::<3>(r)] }
    #[inline(always)] pub fn splat(x: f32) -> R { f32x4_splat(x) }
    #[inline(always)] pub fn add(a: R, b: R) -> R { f32x4_add(a, b) }
    #[inline(always)] pub fn sub(a: R, b: R) -> R { f32x4_sub(a, b) }
    #[inline(always)] pub fn mul(a: R, b: R) -> R { f32x4_mul(a, b) }
    #[inline(always)] pub fn first(a: R) -> f32 { f32x4_extract_lane::<0>(a) }
    #[inline(always)] pub fn yzx(a: R) -> R { i32x4_shuffle::<1, 2, 0, 3>(a, a) }
    #[inline(always)] pub fn zxy(a: R) -> R { i32x4_shuffle::<2, 0, 1, 3>(a, a) }
    #[inline(always)] pub fn lane<const I: i32>(a: R) -> R { match I { 0 => i32x4_shuffle::<0, 0, 0, 0>(a, a), 1 => i32x4_shuffle::<1, 1, 1, 1>(a, a), _ => i32x4_shuffle::<2, 2, 2, 2>(a, a) } }
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "wasm32")))]
mod reg {
    pub type R = [f32; 4];
    #[inline(always)] pub fn load(a: [f32; 4]) -> R { a }
    #[inline(always)] pub fn store(r: R) -> [f32; 4] { r }
    #[inline(always)] pub fn splat(x: f32) -> R { [x; 4] }
    #[inline(always)] pub fn add(a: R, b: R) -> R { [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]] }
    #[inline(always)] pub fn sub(a: R, b: R) -> R { [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]] }
    #[inline(always)] pub fn mul(a: R, b: R) -> R { [a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]] }
    #[inline(always)] pub fn first(a: R) -> f32 { a[0] }
    #[inline(always)] pub fn yzx(a: R) -> R { [a[1], a[2], a[0], a[3]] }
    #[inline(always)] pub fn zxy(a: R) -> R { [a[2], a[0], a[1], a[3]] }
    #[inline(always)] pub fn lane<const I: i32>(a: R) -> R { [a[I as usize]; 4] }
}

#[derive(Clone, Copy)]
pub struct F3(reg::R);

impl F3 {
    pub const ZERO: F3 = F3(unsafe { std::mem::transmute::<[f32; 4], reg::R>([0.0; 4]) });
    #[inline(always)] pub fn new(x: f32, y: f32, z: f32) -> F3 { F3(reg::load([x, y, z, 0.0])) }
    #[inline(always)] pub fn array(self) -> [f32; 4] { reg::store(self.0) }
    #[inline(always)] pub fn x(self) -> f32 { reg::first(self.0) }
    #[inline(always)] pub fn dot(self, o: F3) -> f32 {
        let m = reg::mul(self.0, o.0);
        reg::first(reg::add(reg::add(m, reg::yzx(m)), reg::zxy(m)))
    }
    #[inline(always)] pub fn square(self) -> f32 { self.dot(self) }
    #[inline(always)] pub fn len(self) -> f32 { self.square().sqrt() }
    #[inline(always)] pub fn unit(self) -> F3 { self * (1.0 / self.square().max(1e-24).sqrt()) }
    #[inline(always)] pub fn cross(self, o: F3) -> F3 {
        use reg::*;
        F3(sub(mul(yzx(self.0), zxy(o.0)), mul(zxy(self.0), yzx(o.0))))
    }
    #[inline(always)] pub fn finite(self) -> bool { self.square().is_finite() }
}
impl Default for F3 { fn default() -> F3 { F3::ZERO } }
impl From<V3> for F3 { #[inline(always)] fn from(v: V3) -> F3 { F3::new(v.x as f32, v.y as f32, v.z as f32) } }
impl From<F3> for V3 { #[inline(always)] fn from(v: F3) -> V3 { let a = v.array(); V3::new(a[0] as f64, a[1] as f64, a[2] as f64) } }
impl Add for F3 { type Output = F3; #[inline(always)] fn add(self, o: F3) -> F3 { F3(reg::add(self.0, o.0)) } }
impl Sub for F3 { type Output = F3; #[inline(always)] fn sub(self, o: F3) -> F3 { F3(reg::sub(self.0, o.0)) } }
impl Mul<f32> for F3 { type Output = F3; #[inline(always)] fn mul(self, k: f32) -> F3 { F3(reg::mul(self.0, reg::splat(k))) } }
impl Neg for F3 { type Output = F3; #[inline(always)] fn neg(self) -> F3 { F3::ZERO - self } }
impl AddAssign for F3 { #[inline(always)] fn add_assign(&mut self, o: F3) { *self = *self + o; } }
impl SubAssign for F3 { #[inline(always)] fn sub_assign(&mut self, o: F3) { *self = *self - o; } }

/// A rotation (or a blend of several) and an offset.
#[derive(Clone, Copy, Default)]
pub struct Frame { pub m: [F3; 3], pub o: F3 }

impl Frame {
    pub fn new(q: Q, o: V3) -> Frame { Frame { m: [V3::X, V3::Y, V3::Z].map(|e| F3::from(q * e)), o: o.into() } }
    #[inline(always)] pub fn turn(&self, v: F3) -> F3 {
        use reg::*;
        F3(add(add(mul(self.m[0].0, lane::<0>(v.0)), mul(self.m[1].0, lane::<1>(v.0))), mul(self.m[2].0, lane::<2>(v.0))))
    }
    #[inline(always)] pub fn point(&self, v: F3) -> F3 { self.turn(v) + self.o }
    /// The turn undone, for pure rotations.
    #[inline(always)] pub fn back(&self, v: F3) -> F3 { F3::new(self.m[0].dot(v), self.m[1].dot(v), self.m[2].dot(v)) }
    #[inline(always)] pub fn blend(of: &[Frame], i: &[u32; 4], w: &[f32; 4]) -> Frame {
        let b = &of[i[0] as usize];
        let mut f = Frame { m: b.m.map(|m| m * w[0]), o: b.o * w[0] };
        for k in 1..4 {
            // The builder sorts them.
            if w[k] == 0.0 { break; }
            let b = &of[i[k] as usize];
            for c in 0..3 { f.m[c] += b.m[c] * w[k]; }
            f.o += b.o * w[k];
        }
        f
    }
    /// Solves `turn(v) = d`. A blend of rotations is never flat enough at a joint for this to fail.
    #[inline(always)] pub fn undo(&self, d: F3) -> F3 {
        let [a, b, c] = self.m;
        let (x, y, z) = (b.cross(c), c.cross(a), a.cross(b));
        F3::new(x.dot(d), y.dot(d), z.dot(d)) * (1.0 / a.dot(x).max(0.05))
    }
}
