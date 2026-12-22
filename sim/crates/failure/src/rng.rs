use crate::m;
use glam::{DVec2, DVec3};

/// SplitMix64. Lives inside the caller's world state and clones with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng(pub u64);

pub fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(mix64(seed ^ 0x9e37_79b9_7f4a_7c15))
    }
    pub fn u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix64(self.0)
    }
    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f64 {
        (self.u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
    pub fn int(&mut self, a: usize, b_inclusive: usize) -> usize {
        a + (self.f() * (b_inclusive - a + 1) as f64) as usize
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
    pub fn gauss(&mut self) -> f64 {
        let r = m::sqrt(-2.0 * m::ln(1.0 - self.f()));
        r * m::cos(m::TAU * self.f())
    }
    /// Log-normal with median 1 and the given log standard deviation.
    pub fn spread(&mut self, s: f64) -> f64 {
        m::exp(s * self.gauss().clamp(-2.5, 2.5))
    }
    pub fn unit2(&mut self) -> DVec2 {
        let a = m::TAU * self.f();
        DVec2::new(m::cos(a), m::sin(a))
    }
    pub fn unit3(&mut self) -> DVec3 {
        let z = self.range(-1.0, 1.0);
        let r = m::sqrt(1.0 - z * z);
        let c = self.unit2();
        DVec3::new(r * c.x, r * c.y, z)
    }
}

/// Smooth periodic noise round a circle: the source of every irregular outline.
#[derive(Clone, Debug)]
pub struct RimNoise {
    a: [(f64, f64); 9],
}

impl RimNoise {
    /// `rough` moves energy to the high harmonics.
    pub fn new(rng: &mut Rng, rough: f64) -> Self {
        let mut a = [(0.0, 0.0); 9];
        for (k, h) in a.iter_mut().enumerate() {
            let n = (k + 1) as f64;
            let amp = m::pow(n, -(1.6 - rough));
            *h = (amp * rng.gauss().clamp(-2.0, 2.0) * 0.6, rng.f() * m::TAU);
        }
        a[0].0 *= 0.5;
        RimNoise { a }
    }
    pub fn at(&self, th: f64) -> f64 {
        self.a.iter().enumerate().map(|(k, h)| h.0 * m::sin((k + 1) as f64 * th + h.1)).sum()
    }
}

fn lattice(seed: u32, x: i64, y: i64) -> f64 {
    let h = mix64(seed as u64 ^ (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f));
    (h >> 11) as f64 * (2.0 / (1u64 << 53) as f64) - 1.0
}

/// Value noise on the plane in [-1, 1].
pub fn noise2(seed: u32, p: DVec2) -> f64 {
    let (fx, fy) = (m::floor(p.x), m::floor(p.y));
    let (ix, iy) = (fx as i64, fy as i64);
    let (tx, ty) = (m::smooth(0.0, 1.0, p.x - fx), m::smooth(0.0, 1.0, p.y - fy));
    m::mix(
        m::mix(lattice(seed, ix, iy), lattice(seed, ix + 1, iy), tx),
        m::mix(lattice(seed, ix, iy + 1), lattice(seed, ix + 1, iy + 1), tx),
        ty,
    )
}
