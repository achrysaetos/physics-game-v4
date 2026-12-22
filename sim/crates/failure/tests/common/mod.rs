#![allow(dead_code)]
use failure::*;
use glam::DVec3;

/// A board whose struck face is the plane x = 0, reaching `thick` along +x and `half` to the sides.
pub fn slab(thick: f64, half: f64) -> impl Fn(DVec3, DVec3) -> Option<Exit> {
    move |o, d| {
        let mut best = Exit { dist: f64::INFINITY, normal: DVec3::X };
        for (lo, hi, axis) in [(0.0, thick, DVec3::X), (-half, half, DVec3::Y), (-half, half, DVec3::Z)] {
            let (p, v) = (o.dot(axis), d.dot(axis));
            let (t, n) = if v > 1e-12 { ((hi - p) / v, axis) } else if v < -1e-12 { ((lo - p) / v, -axis) } else { continue };
            if t < best.dist {
                best = Exit { dist: t, normal: n };
            }
        }
        Some(best)
    }
}

/// Bullet coming in along +x, `beta` degrees between path and face, arriving at the origin.
pub fn incoming(kind: Kind, speed: f64, beta: f64, rng: &mut Rng) -> Bullet {
    let a = beta.to_radians();
    Bullet::fired(kind, DVec3::ZERO, DVec3::new(libm::sin(a), -libm::cos(a), 0.0) * speed, rng)
}

pub fn shoot(b: &Bullet, mat: Material, thick: f64, rng: &mut Rng) -> Response {
    let mut h = Hit::new(DVec3::ZERO, -DVec3::X, mat);
    h.grain = DVec3::Y;
    hit(b, &h, &slab(thick, 0.6), rng)
}

/// Through a stack of (material, thickness, air gap after it). Returns the exit speed, 0 if stopped.
pub fn stack(mut b: Bullet, layers: &[(Material, f64, f64)], rng: &mut Rng) -> (f64, usize) {
    for (i, &(mat, t, gap)) in layers.iter().enumerate() {
        if b.vel.x < 1.0 {
            return (0.0, i);
        }
        b.pos = DVec3::ZERO;
        let r = shoot(&b, mat, t, rng);
        match (r.outcome, r.bullet) {
            (Outcome::Through { .. }, Some(n)) => b = n,
            _ => return (0.0, i),
        }
        if gap > 0.0 {
            b.advance(gap / b.vel.length(), &Air::default());
        }
    }
    (b.vel.length(), layers.len())
}

pub fn mean(n: usize, mut f: impl FnMut(&mut Rng) -> f64) -> f64 {
    (0..n).map(|i| f(&mut Rng::new(1000 + i as u64))).sum::<f64>() / n as f64
}
