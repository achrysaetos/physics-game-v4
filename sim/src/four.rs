//! Four numbers worked on at once, with the same answers on every machine: plain adds and multiplies, never fused.
use std::ops::{Add, Mul, Sub};

#[cfg(target_arch = "x86_64")]
mod on {
    use std::arch::x86_64::*;
    pub type Four = __m128;
    // Every x86-64 processor has these.
    #[inline(always)] pub fn of(a: [f32; 4]) -> Four { unsafe { _mm_loadu_ps(a.as_ptr()) } }
    #[inline(always)] pub fn all(a: f32) -> Four { unsafe { _mm_set1_ps(a) } }
    #[inline(always)] pub fn list(a: Four) -> [f32; 4] { let mut o = [0.0; 4]; unsafe { _mm_storeu_ps(o.as_mut_ptr(), a) }; o }
    #[inline(always)] pub fn add(a: Four, b: Four) -> Four { unsafe { _mm_add_ps(a, b) } }
    #[inline(always)] pub fn sub(a: Four, b: Four) -> Four { unsafe { _mm_sub_ps(a, b) } }
    #[inline(always)] pub fn mul(a: Four, b: Four) -> Four { unsafe { _mm_mul_ps(a, b) } }
    #[inline(always)] pub fn div(a: Four, b: Four) -> Four { unsafe { _mm_div_ps(a, b) } }
    #[inline(always)] pub fn min(a: Four, b: Four) -> Four { unsafe { _mm_min_ps(a, b) } }
    #[inline(always)] pub fn max(a: Four, b: Four) -> Four { unsafe { _mm_max_ps(a, b) } }
    #[inline(always)] pub fn any(a: Four) -> bool { unsafe { _mm_movemask_ps(_mm_cmpgt_ps(a, _mm_setzero_ps())) != 0 } }
}
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod on {
    use std::arch::wasm32::*;
    pub type Four = v128;
    #[inline(always)] pub fn of(a: [f32; 4]) -> Four { f32x4(a[0], a[1], a[2], a[3]) }
    #[inline(always)] pub fn all(a: f32) -> Four { f32x4_splat(a) }
    #[inline(always)] pub fn list(a: Four) -> [f32; 4] { [f32x4_extract_lane::<0>(a), f32x4_extract_lane::<1>(a), f32x4_extract_lane::<2>(a), f32x4_extract_lane::<3>(a)] }
    #[inline(always)] pub fn add(a: Four, b: Four) -> Four { f32x4_add(a, b) }
    #[inline(always)] pub fn sub(a: Four, b: Four) -> Four { f32x4_sub(a, b) }
    #[inline(always)] pub fn mul(a: Four, b: Four) -> Four { f32x4_mul(a, b) }
    #[inline(always)] pub fn div(a: Four, b: Four) -> Four { f32x4_div(a, b) }
    #[inline(always)] pub fn min(a: Four, b: Four) -> Four { f32x4_pmin(a, b) }
    #[inline(always)] pub fn max(a: Four, b: Four) -> Four { f32x4_pmax(a, b) }
    #[inline(always)] pub fn any(a: Four) -> bool { v128_any_true(f32x4_gt(a, f32x4_splat(0.0))) }
}
#[cfg(not(any(target_arch = "x86_64", all(target_arch = "wasm32", target_feature = "simd128"))))]
mod on {
    pub type Four = [f32; 4];
    #[inline(always)] fn both(a: Four, b: Four, f: impl Fn(f32, f32) -> f32) -> Four { std::array::from_fn(|i| f(a[i], b[i])) }
    #[inline(always)] pub fn of(a: [f32; 4]) -> Four { a }
    #[inline(always)] pub fn all(a: f32) -> Four { [a; 4] }
    #[inline(always)] pub fn list(a: Four) -> [f32; 4] { a }
    #[inline(always)] pub fn add(a: Four, b: Four) -> Four { both(a, b, |a, b| a + b) }
    #[inline(always)] pub fn sub(a: Four, b: Four) -> Four { both(a, b, |a, b| a - b) }
    #[inline(always)] pub fn mul(a: Four, b: Four) -> Four { both(a, b, |a, b| a * b) }
    #[inline(always)] pub fn div(a: Four, b: Four) -> Four { both(a, b, |a, b| a / b) }
    #[inline(always)] pub fn min(a: Four, b: Four) -> Four { both(a, b, f32::min) }
    #[inline(always)] pub fn max(a: Four, b: Four) -> Four { both(a, b, f32::max) }
    #[inline(always)] pub fn any(a: Four) -> bool { a.iter().any(|v| *v > 0.0) }
}

#[derive(Clone, Copy, Debug)]
pub struct F4(on::Four);
impl F4 {
    #[inline(always)] pub fn of(a: [f32; 4]) -> F4 { F4(on::of(a)) }
    #[inline(always)] pub fn all(a: f32) -> F4 { F4(on::all(a)) }
    #[inline(always)] pub fn min(self, b: f32) -> F4 { F4(on::min(self.0, on::all(b))) }
    #[inline(always)] pub fn max(self, b: f32) -> F4 { F4(on::max(self.0, on::all(b))) }
    #[inline(always)] pub fn abs(self) -> F4 { F4(on::max(self.0, on::sub(on::all(0.0), self.0))) }
    #[inline(always)] pub fn over(self, b: F4) -> F4 { F4(on::div(self.0, b.0)) }
    #[inline(always)] pub fn list(self) -> [f32; 4] { on::list(self.0) }
    /// The lesser of each two.
    #[inline(always)] pub fn both(self, b: F4) -> F4 { F4(on::min(self.0, b.0)) }
    /// Whether any of them is above nothing.
    #[inline(always)] pub fn any(self) -> bool { on::any(self.0) }
    #[inline(always)] pub fn sum(self) -> f64 { let a = on::list(self.0); ((a[0] + a[1]) + (a[2] + a[3])) as f64 }
}
macro_rules! op { ($t:ident, $f:ident) => {
    impl $t for F4 { type Output = F4; #[inline(always)] fn $f(self, b: F4) -> F4 { F4(on::$f(self.0, b.0)) } }
    impl $t<f32> for F4 { type Output = F4; #[inline(always)] fn $f(self, b: f32) -> F4 { F4(on::$f(self.0, on::all(b))) } }
} }
op!(Add, add);
op!(Sub, sub);
op!(Mul, mul);
