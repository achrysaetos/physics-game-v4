//! Single-precision vectors held in one SIMD register. Soft bodies are many and need no more.
use crate::math::{Q, V3};
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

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
    #[inline(always)] pub fn div(a: R, b: R) -> R { unsafe { _mm_div_ps(a, b) } }
    #[inline(always)] pub fn shorts(a: &[i16; 4]) -> R { unsafe { let x = _mm_loadl_epi64(a.as_ptr() as *const __m128i); _mm_cvtepi32_ps(_mm_srai_epi32::<16>(_mm_unpacklo_epi16(x, x))) } }
    #[inline(always)] pub fn root(a: R) -> R { unsafe { _mm_sqrt_ps(a) } }
    /// Eight numbers from -1 to 1 as 32767ths, two in a word.
    #[inline(always)] pub fn halved(a: R, b: R) -> R { unsafe { let k = _mm_set1_ps(32767.0); _mm_castsi128_ps(_mm_packs_epi32(_mm_cvtps_epi32(_mm_mul_ps(a, k)), _mm_cvtps_epi32(_mm_mul_ps(b, k)))) } }
    #[inline(always)] pub fn min(a: R, b: R) -> R { unsafe { _mm_min_ps(a, b) } }
    #[inline(always)] pub fn max(a: R, b: R) -> R { unsafe { _mm_max_ps(a, b) } }
    #[inline(always)] pub fn less(a: R, b: R) -> R { unsafe { _mm_cmplt_ps(a, b) } }
    #[inline(always)] pub fn and(a: R, b: R) -> R { unsafe { _mm_and_ps(a, b) } }
    #[inline(always)] pub fn or(a: R, b: R) -> R { unsafe { _mm_or_ps(a, b) } }
    /// Those bits of `b` that are not in `a`.
    #[inline(always)] pub fn but(a: R, b: R) -> R { unsafe { _mm_andnot_ps(a, b) } }
    #[inline(always)] pub fn bits(a: R) -> u32 { unsafe { _mm_movemask_ps(a) as u32 } }
    #[inline(always)] pub fn pairs(a: R, b: R) -> (R, R) { unsafe { (_mm_unpacklo_ps(a, b), _mm_unpackhi_ps(a, b)) } }
    #[inline(always)] pub fn halves(a: R, b: R) -> (R, R) { unsafe { (_mm_movelh_ps(a, b), _mm_movehl_ps(b, a)) } }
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
    #[inline(always)] pub fn div(a: R, b: R) -> R { f32x4_div(a, b) }
    #[inline(always)] pub fn shorts(a: &[i16; 4]) -> R { f32x4_convert_i32x4(unsafe { i32x4_load_extend_i16x4(a.as_ptr()) }) }
    #[inline(always)] pub fn root(a: R) -> R { f32x4_sqrt(a) }
    #[inline(always)] pub fn halved(a: R, b: R) -> R { let k = f32x4_splat(32767.0); i16x8_narrow_i32x4(i32x4_trunc_sat_f32x4(f32x4_nearest(f32x4_mul(a, k))), i32x4_trunc_sat_f32x4(f32x4_nearest(f32x4_mul(b, k)))) }
    #[inline(always)] pub fn min(a: R, b: R) -> R { f32x4_pmin(a, b) }
    #[inline(always)] pub fn max(a: R, b: R) -> R { f32x4_pmax(a, b) }
    #[inline(always)] pub fn less(a: R, b: R) -> R { f32x4_lt(a, b) }
    #[inline(always)] pub fn and(a: R, b: R) -> R { v128_and(a, b) }
    #[inline(always)] pub fn or(a: R, b: R) -> R { v128_or(a, b) }
    #[inline(always)] pub fn but(a: R, b: R) -> R { v128_andnot(b, a) }
    #[inline(always)] pub fn bits(a: R) -> u32 { i32x4_bitmask(a) as u32 }
    #[inline(always)] pub fn pairs(a: R, b: R) -> (R, R) { (i32x4_shuffle::<0, 4, 1, 5>(a, b), i32x4_shuffle::<2, 6, 3, 7>(a, b)) }
    #[inline(always)] pub fn halves(a: R, b: R) -> (R, R) { (i32x4_shuffle::<0, 1, 4, 5>(a, b), i32x4_shuffle::<2, 3, 6, 7>(a, b)) }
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
    #[inline(always)] fn each(a: R, b: R, f: impl Fn(f32, f32) -> f32) -> R { [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), f(a[3], b[3])] }
    #[inline(always)] fn bitwise(a: R, b: R, f: impl Fn(u32, u32) -> u32) -> R { each(a, b, |a, b| f32::from_bits(f(a.to_bits(), b.to_bits()))) }
    #[inline(always)] pub fn div(a: R, b: R) -> R { each(a, b, |a, b| a / b) }
    #[inline(always)] pub fn shorts(a: &[i16; 4]) -> R { a.map(|x| x as f32) }
    #[inline(always)] pub fn root(a: R) -> R { a.map(f32::sqrt) }
    #[inline(always)] pub fn halved(a: R, b: R) -> R { let w = |x: f32, y: f32| { let q = [x, y].map(|x| (x.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32); f32::from_bits(q[0] | q[1] << 16) }; [w(a[0], a[1]), w(a[2], a[3]), w(b[0], b[1]), w(b[2], b[3])] }
    #[inline(always)] pub fn min(a: R, b: R) -> R { each(a, b, f32::min) }
    #[inline(always)] pub fn max(a: R, b: R) -> R { each(a, b, f32::max) }
    #[inline(always)] pub fn less(a: R, b: R) -> R { each(a, b, |a, b| f32::from_bits(if a < b { !0 } else { 0 })) }
    #[inline(always)] pub fn and(a: R, b: R) -> R { bitwise(a, b, |a, b| a & b) }
    #[inline(always)] pub fn or(a: R, b: R) -> R { bitwise(a, b, |a, b| a | b) }
    #[inline(always)] pub fn but(a: R, b: R) -> R { bitwise(a, b, |a, b| !a & b) }
    #[inline(always)] pub fn bits(a: R) -> u32 { (0..4).map(|k| (a[k].to_bits() >> 31) << k).sum() }
    #[inline(always)] pub fn pairs(a: R, b: R) -> (R, R) { ([a[0], b[0], a[1], b[1]], [a[2], b[2], a[3], b[3]]) }
    #[inline(always)] pub fn halves(a: R, b: R) -> (R, R) { ([a[0], a[1], b[0], b[1]], [a[2], a[3], b[2], b[3]]) }
    #[inline(always)] pub fn yzx(a: R) -> R { [a[1], a[2], a[0], a[3]] }
    #[inline(always)] pub fn zxy(a: R) -> R { [a[2], a[0], a[1], a[3]] }
    #[inline(always)] pub fn lane<const I: i32>(a: R) -> R { [a[I as usize]; 4] }
}

#[derive(Clone, Copy)]
pub struct F3(reg::R);

impl F3 {
    pub const ZERO: F3 = F3(unsafe { std::mem::transmute::<[f32; 4], reg::R>([0.0; 4]) });
    #[inline(always)] pub fn new(x: f32, y: f32, z: f32) -> F3 { F3(reg::load([x, y, z, 0.0])) }
    /// The first three of four; the last must be an ordinary number.
    #[inline(always)] pub fn first(a: [f32; 4]) -> F3 { F3(reg::load(a)) }
    /// Every one of the three in all places, and a product place by place.
    #[inline(always)] pub fn lanes(self) -> [F3; 3] { [F3(reg::lane::<0>(self.0)), F3(reg::lane::<1>(self.0)), F3(reg::lane::<2>(self.0))] }
    #[inline(always)] pub fn by(self, o: F3) -> F3 { F3(reg::mul(self.0, o.0)) }
    /// Eight numbers from -1 to 1, the fourths of both given apart, as pairs of 16-bit fractions.
    #[inline(always)] pub fn packed(self, x: f32, o: F3, y: f32) -> [f32; 4] {
        let (mut a, mut b) = (self.array(), o.array());
        (a[3], b[3]) = (x, y);
        reg::store(reg::halved(reg::load(a), reg::load(b)))
    }
    /// From three small whole numbers and a nought.
    #[inline(always)] pub fn shorts(a: &[i16; 4]) -> F3 { F3(reg::shorts(a)) }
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
    #[inline(always)] pub fn min(self, o: F3) -> F3 { F3(reg::min(self.0, o.0)) }
    #[inline(always)] pub fn max(self, o: F3) -> F3 { F3(reg::max(self.0, o.0)) }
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

/// Four numbers of four different things.
#[derive(Clone, Copy)]
pub struct Four(reg::R);
/// Which of four.
#[derive(Clone, Copy)]
pub struct Which(reg::R);

impl Four {
    pub const ZERO: Four = Four(F3::ZERO.0);
    #[inline(always)] pub fn of(a: [f32; 4]) -> Four { Four(reg::load(a)) }
    #[inline(always)] pub fn all(x: f32) -> Four { Four(reg::splat(x)) }
    #[inline(always)] pub fn array(self) -> [f32; 4] { reg::store(self.0) }
    #[inline(always)] pub fn root(self) -> Four { Four(reg::root(self.0)) }
    #[inline(always)] pub fn min(self, o: Four) -> Four { Four(reg::min(self.0, o.0)) }
    #[inline(always)] pub fn max(self, o: Four) -> Four { Four(reg::max(self.0, o.0)) }
    #[inline(always)] pub fn abs(self) -> Four { self.max(Four::ZERO - self) }
    #[inline(always)] pub fn less(self, o: Four) -> Which { Which(reg::less(self.0, o.0)) }
}
impl Which {
    #[inline(always)] pub fn pick(self, yes: Four, no: Four) -> Four { Four(reg::or(reg::and(self.0, yes.0), reg::but(self.0, no.0))) }
    /// The number, or nothing.
    #[inline(always)] pub fn keep(self, yes: Four) -> Four { Four(reg::and(self.0, yes.0)) }
    #[inline(always)] pub fn and(self, o: Which) -> Which { Which(reg::and(self.0, o.0)) }
    #[inline(always)] pub fn or(self, o: Which) -> Which { Which(reg::or(self.0, o.0)) }
    #[inline(always)] pub fn not(self, o: Which) -> Which { Which(reg::but(o.0, self.0)) }
    #[inline(always)] pub fn bits(self) -> u32 { reg::bits(self.0) }
}
impl Default for Four { fn default() -> Four { Four::ZERO } }
impl Add for Four { type Output = Four; #[inline(always)] fn add(self, o: Four) -> Four { Four(reg::add(self.0, o.0)) } }
impl Sub for Four { type Output = Four; #[inline(always)] fn sub(self, o: Four) -> Four { Four(reg::sub(self.0, o.0)) } }
impl Mul for Four { type Output = Four; #[inline(always)] fn mul(self, o: Four) -> Four { Four(reg::mul(self.0, o.0)) } }
impl Mul<f32> for Four { type Output = Four; #[inline(always)] fn mul(self, k: f32) -> Four { self * Four::all(k) } }
impl Div for Four { type Output = Four; #[inline(always)] fn div(self, o: Four) -> Four { Four(reg::div(self.0, o.0)) } }

/// Four points or arrows.
#[derive(Clone, Copy, Default)]
pub struct Flock { pub x: Four, pub y: Four, pub z: Four }

impl Flock {
    #[inline(always)] pub fn of(p: [F3; 4]) -> Flock {
        let ((a, b), (c, d)) = (reg::pairs(p[0].0, p[1].0), reg::pairs(p[2].0, p[3].0));
        let ((x, y), (z, _)) = (reg::halves(a, c), reg::halves(b, d));
        Flock { x: Four(x), y: Four(y), z: Four(z) }
    }
    #[inline(always)] pub fn each(self) -> [F3; 4] {
        let ((a, b), (c, d)) = (reg::pairs(self.x.0, self.y.0), reg::pairs(self.z.0, F3::ZERO.0));
        let ((p, q), (r, s)) = (reg::halves(a, c), reg::halves(b, d));
        [F3(p), F3(q), F3(r), F3(s)]
    }
    #[inline(always)] pub fn all(p: F3) -> Flock { Flock { x: Four(reg::lane::<0>(p.0)), y: Four(reg::lane::<1>(p.0)), z: Four(reg::lane::<2>(p.0)) } }
    #[inline(always)] pub fn dot(self, o: Flock) -> Four { self.x * o.x + self.y * o.y + self.z * o.z }
    #[inline(always)] pub fn square(self) -> Four { self.dot(self) }
    #[inline(always)] pub fn cross(self, o: Flock) -> Flock { Flock { x: self.y * o.z - self.z * o.y, y: self.z * o.x - self.x * o.z, z: self.x * o.y - self.y * o.x } }
    /// The turn of a frame undone.
    #[inline(always)] pub fn back(self, f: &Frame) -> Flock { Flock { x: self.dot(Flock::all(f.m[0])), y: self.dot(Flock::all(f.m[1])), z: self.dot(Flock::all(f.m[2])) } }
}
impl Add for Flock { type Output = Flock; #[inline(always)] fn add(self, o: Flock) -> Flock { Flock { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z } } }
impl Sub for Flock { type Output = Flock; #[inline(always)] fn sub(self, o: Flock) -> Flock { Flock { x: self.x - o.x, y: self.y - o.y, z: self.z - o.z } } }
impl Mul<Four> for Flock { type Output = Flock; #[inline(always)] fn mul(self, k: Four) -> Flock { Flock { x: self.x * k, y: self.y * k, z: self.z * k } } }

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
