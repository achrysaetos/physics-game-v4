pub use parry3d_f64::glamx::{DMat3 as M3, DQuat as Q, DVec3 as V3};
pub use parry3d_f64::math::Pose;

pub const PI: f64 = std::f64::consts::PI;

// libm rather than std so native and wasm give identical bits.
#[inline] pub fn sin(x: f64) -> f64 { libm::sin(x) }
#[inline] pub fn cos(x: f64) -> f64 { libm::cos(x) }
#[inline] pub fn atan2(y: f64, x: f64) -> f64 { libm::atan2(y, x) }
#[inline] pub fn acos(x: f64) -> f64 { libm::acos(x.clamp(-1.0, 1.0)) }
#[inline] pub fn exp(x: f64) -> f64 { libm::exp(x) }
#[inline] pub fn pow(x: f64, y: f64) -> f64 { libm::pow(x, y) }
#[inline] pub fn tanh(x: f64) -> f64 { libm::tanh(x) }

#[inline] pub fn v3(x: f64, y: f64, z: f64) -> V3 { V3::new(x, y, z) }
#[inline] pub fn arr(a: [f64; 3]) -> V3 { V3::new(a[0], a[1], a[2]) }

/// Rotation vector to quaternion.
#[inline]
pub fn qexp(r: V3) -> Q {
    let t2 = r.length_squared();
    if t2 < 1e-10 {
        let s = 0.5 - t2 / 48.0;
        return Q::from_xyzw(r.x * s, r.y * s, r.z * s, 1.0 - t2 / 8.0).normalize();
    }
    let t = t2.sqrt();
    let s = sin(0.5 * t) / t;
    Q::from_xyzw(r.x * s, r.y * s, r.z * s, cos(0.5 * t))
}

/// Shortest rotation vector of a unit quaternion.
#[inline]
pub fn qlog(q: Q) -> V3 {
    let (v, w) = if q.w < 0.0 { (v3(-q.x, -q.y, -q.z), -q.w) } else { (v3(q.x, q.y, q.z), q.w) };
    let n = v.length();
    if n < 1e-7 { return v * 2.0; }
    v * (2.0 * atan2(n, w) / n)
}

#[inline]
pub fn integrate_q(q: Q, w: V3, h: f64) -> Q {
    let d = Q::from_xyzw(w.x * h * 0.5, w.y * h * 0.5, w.z * h * 0.5, 0.0) * q;
    Q::from_xyzw(q.x + d.x, q.y + d.y, q.z + d.z, q.w + d.w).normalize()
}

pub fn skew(v: V3) -> M3 {
    M3::from_cols(v3(0.0, v.z, -v.y), v3(-v.z, 0.0, v.x), v3(v.y, -v.x, 0.0))
}

/// Two unit vectors perpendicular to `n`.
#[inline]
pub fn tangents(n: V3) -> (V3, V3) {
    let a = if n.x.abs() < 0.57 { V3::X } else { V3::Y };
    let t1 = n.cross(a).normalize();
    (t1, n.cross(t1))
}

/// Yaw of a rotation about +Y, taken from where it sends +Z.
pub fn yaw_of(q: Q) -> f64 {
    let f = q * V3::Z;
    let u = q * V3::Y;
    // When the body lies down, its forward axis is useless for heading; its head-to-foot axis is not.
    let g = if f.y > 0.0 { f - u * (f.y / u.y.abs().max(0.2)) * u.y.signum() } else { f + u * (-f.y / u.y.abs().max(0.2)) * u.y.signum() };
    let h = if u.y.abs() > 0.2 { g } else { f };
    atan2(h.x, h.z)
}

/// Rotation about the vertical, and about the sideways axis. glam's own use the platform's sine, which differs
/// between native and WebAssembly.
pub fn rot_y(a: f64) -> Q { Q::from_xyzw(0.0, sin(0.5 * a), 0.0, cos(0.5 * a)) }
pub fn rot_x(a: f64) -> Q { Q::from_xyzw(sin(0.5 * a), 0.0, 0.0, cos(0.5 * a)) }
/// Blend of two rotations the short way round.
pub fn mix(a: Q, b: Q, t: f64) -> Q {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    (a * (1.0 - t) + b * t).normalize()
}

/// Small counter-based generator so `World` stays cloneable and replayable.
#[derive(Clone, Copy, Debug)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self { Rng(seed ^ 0x9E37_79B9_7F4A_7C15) }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn f(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn range(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.f() }
    pub fn normal(&mut self) -> f64 {
        let u = self.f().max(1e-300);
        let v = self.f();
        (-2.0 * libm::log(u)).sqrt() * cos(2.0 * PI * v)
    }
}
