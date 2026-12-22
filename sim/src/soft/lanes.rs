//! Single-precision vectors four lanes wide, so that they compile to one SIMD register. Soft bodies are many and need no more.
use crate::math::{Q, V3};
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(align(16))]
pub struct F3(pub [f32; 4]);

impl F3 {
    pub const ZERO: F3 = F3([0.0; 4]);
    #[inline(always)] pub fn new(x: f32, y: f32, z: f32) -> F3 { F3([x, y, z, 0.0]) }
    #[inline(always)] pub fn splat(x: f32) -> F3 { F3([x; 4]) }
    #[inline(always)] pub fn dot(self, o: F3) -> f32 { let m = self.times(o).0; m[0] + m[1] + m[2] }
    #[inline(always)] pub fn times(self, o: F3) -> F3 { F3(std::array::from_fn(|i| self.0[i] * o.0[i])) }
    #[inline(always)] pub fn square(self) -> f32 { self.dot(self) }
    #[inline(always)] pub fn len(self) -> f32 { self.square().sqrt() }
    #[inline(always)] pub fn unit(self) -> F3 { self * (1.0 / self.square().max(1e-24).sqrt()) }
    #[inline(always)] pub fn cross(self, o: F3) -> F3 {
        let (a, b) = (self.0, o.0);
        F3::new(a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
    }
    #[inline(always)] pub fn finite(self) -> bool { self.square().is_finite() }
}
impl From<V3> for F3 { #[inline(always)] fn from(v: V3) -> F3 { F3::new(v.x as f32, v.y as f32, v.z as f32) } }
impl From<F3> for V3 { #[inline(always)] fn from(v: F3) -> V3 { V3::new(v.0[0] as f64, v.0[1] as f64, v.0[2] as f64) } }
impl Add for F3 { type Output = F3; #[inline(always)] fn add(self, o: F3) -> F3 { F3(std::array::from_fn(|i| self.0[i] + o.0[i])) } }
impl Sub for F3 { type Output = F3; #[inline(always)] fn sub(self, o: F3) -> F3 { F3(std::array::from_fn(|i| self.0[i] - o.0[i])) } }
impl Mul<f32> for F3 { type Output = F3; #[inline(always)] fn mul(self, k: f32) -> F3 { F3(std::array::from_fn(|i| self.0[i] * k)) } }
impl Neg for F3 { type Output = F3; #[inline(always)] fn neg(self) -> F3 { self * -1.0 } }
impl AddAssign for F3 { #[inline(always)] fn add_assign(&mut self, o: F3) { *self = *self + o; } }
impl SubAssign for F3 { #[inline(always)] fn sub_assign(&mut self, o: F3) { *self = *self - o; } }

/// A rotation (or a blend of several) and an offset.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame { pub m: [F3; 3], pub o: F3 }

impl Frame {
    pub fn new(q: Q, o: V3) -> Frame { Frame { m: [V3::X, V3::Y, V3::Z].map(|e| F3::from(q * e)), o: o.into() } }
    #[inline(always)] pub fn turn(&self, v: F3) -> F3 { self.m[0] * v.0[0] + self.m[1] * v.0[1] + self.m[2] * v.0[2] }
    #[inline(always)] pub fn point(&self, v: F3) -> F3 { self.turn(v) + self.o }
    /// The turn undone, for pure rotations.
    #[inline(always)] pub fn back(&self, v: F3) -> F3 { F3::new(self.m[0].dot(v), self.m[1].dot(v), self.m[2].dot(v)) }
    #[inline(always)] pub fn blend(of: &[Frame], i: &[u32; 4], w: &[f32; 4]) -> Frame {
        let mut f = Frame::default();
        for (&i, &w) in i.iter().zip(w) {
            if w == 0.0 { continue; }
            let b = &of[i as usize];
            for k in 0..3 { f.m[k] += b.m[k] * w; }
            f.o += b.o * w;
        }
        f
    }
    /// Solves `turn(v) = d`. A blend of rotations is never flat enough at a joint for this to fail.
    #[inline(always)] pub fn undo(&self, d: F3) -> F3 {
        let [a, b, c] = self.m;
        let (x, y, z) = (b.cross(c), c.cross(a), a.cross(b));
        let k = 1.0 / a.dot(x).max(0.05);
        F3::new(x.dot(d) * k, y.dot(d) * k, z.dot(d) * k)
    }
}
