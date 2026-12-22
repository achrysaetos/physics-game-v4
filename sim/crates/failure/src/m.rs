//! Every transcendental goes through `libm`, so native and wasm agree to the last bit.
pub use libm::{acos, asin, atan2, cbrt, cos, exp, fabs, floor, hypot, log as ln, pow, sin, sqrt, tan};
pub const TAU: f64 = core::f64::consts::TAU;
pub const PI: f64 = core::f64::consts::PI;

pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
