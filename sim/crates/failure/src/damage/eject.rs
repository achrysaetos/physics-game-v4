use super::{Grain, GrainKind, Job, Made, Piece};
use crate::geom::{Convex, Frame};
use crate::m;
use crate::material::Material;
use glam::{DQuat, DVec2, DVec3};

/// Scale speeds so that what flies off never carries more than `budget` joules.
pub(super) fn limit(made: &mut Made, budget: f64) {
    let e: f64 = made.pieces.iter().map(Piece::energy).sum::<f64>() + made.grains.iter().map(Grain::energy).sum::<f64>();
    if e > budget && e > 0.0 {
        let k = m::sqrt(budget.max(0.0) / e);
        made.pieces.iter_mut().for_each(|p| {
            p.vel *= k;
            p.ang *= k;
        });
        made.grains.iter_mut().for_each(|g| g.vel *= k);
    }
}

/// A fan of debris leaving a face.
#[derive(Clone, Copy)]
pub(super) struct Fan {
    pub frame: Frame,
    /// Middle of the fan, unit, in face coordinates.
    pub axis: DVec3,
    /// Inner and outer angle from the axis, radians.
    pub open: (f64, f64),
    /// Speed of a 1 mm particle, m/s. Larger ones are slower.
    pub speed: f64,
    /// They start within this radius.
    pub radius: f64,
}

impl Fan {
    pub fn at(self, speed: f64) -> Fan {
        Fan { speed, ..self }
    }
    fn aim(&self, rng: &mut crate::rng::Rng) -> (DVec3, DVec3) {
        let c = rng.unit2();
        let r = self.radius * m::sqrt(rng.f());
        let a = m::mix(self.open.0, self.open.1, rng.f());
        let ax = self.axis;
        let u = (DVec3::X - ax * ax.x).normalize_or(DVec3::Y);
        let v = ax.cross(u);
        // Outer debris leaves outward, so the fan opens like a crown instead of crossing itself.
        let d = ax * m::cos(a) + (u * c.x + v * c.y) * m::sin(a);
        let start = DVec3::new(c.x * r, c.y * r, 1.5e-3);
        (self.frame.to_world(start), self.frame.dir_to_world(d))
    }
}

impl Job<'_, '_> {
    /// Flat angular chips filling up to half of `volume`, and never more than `max` of them. A chip off a struck face
    /// may keep a piece of that face, and starts lying in it.
    pub(super) fn chips(&mut self, fan: Fan, material: Material, volume: f64, max: usize, flat: f64, faced: f64) -> f64 {
        let density = material.props().density;
        let mut left = volume;
        let top = m::cbrt(volume * 0.30 / flat).min(fan.radius * 1.1);
        for i in 0..max {
            let a = top * m::pow((i + 1) as f64, -0.42) * self.rng.range(0.75, 1.15);
            if a < 1.2e-3 {
                break;
            }
            let size = DVec3::new(a, a * self.rng.range(0.55, 0.95), a * flat * self.rng.range(0.7, 1.4));
            let mut shape = Convex::lump(size, 7, self.rng);
            let top = self.rng.chance(faced).then(|| {
                shape.clip(DVec3::Z, 0.1 * size.z);
                0.1 * size.z - shape.recentre().1.z
            });
            self.throw(fan, material, shape, density, a, top, &mut left);
        }
        volume - left
    }

    fn throw(&mut self, fan: Fan, material: Material, shape: Convex, density: f64, a: f64, top: Option<f64>, left: &mut f64) {
        let (v, _) = shape.volume_and_centre();
        if v <= 0.0 || v > *left {
            return;
        }
        *left -= v;
        let (pos, dir) = fan.aim(self.rng);
        let speed = fan.speed * m::pow(1e-3 / a, 0.5) * self.rng.spread(0.45);
        let (pos, rot) = match top {
            Some(z) => {
                let at = fan.frame.to_local(pos);
                (fan.frame.to_world(DVec3::new(at.x, at.y, -z)), fan.frame.rot() * DQuat::from_rotation_z(self.rng.range(0.0, m::TAU)))
            }
            None => (pos + dir * a * 0.5, DQuat::from_axis_angle(self.rng.unit3(), self.rng.range(0.0, m::PI))),
        };
        self.made.pieces.push(Piece {
            material,
            shape,
            pos,
            rot,
            vel: dir * speed,
            ang: self.rng.unit3() * (speed / a * self.rng.range(0.05, 0.35)).min(600.0),
            mass: v * density,
        });
    }

    /// Long wedges torn along `grain`.
    pub(super) fn slivers(&mut self, fan: Fan, material: Material, count: usize, len: (f64, f64)) {
        let density = material.props().density;
        for _ in 0..count {
            let l = self.rng.range(len.0, len.1) * m::sqrt(self.rng.f()).max(0.35);
            let w = self.rng.range(1.0e-3, 2.6e-3);
            let shape = sliver(l, w, w * self.rng.range(0.35, 0.8), self.rng);
            let (v, _) = shape.volume_and_centre();
            let (pos, dir) = fan.aim(self.rng);
            let speed = fan.speed * m::pow(1e-3 / m::cbrt(v), 0.5) * self.rng.spread(0.4);
            let face = fan.frame.rot();
            let wob = DQuat::from_axis_angle(self.rng.unit3(), 0.35 * self.rng.gauss());
            self.made.pieces.push(Piece {
                material,
                shape,
                pos: pos + fan.frame.n * w,
                rot: (wob * face).normalize(),
                vel: dir * speed,
                ang: self.rng.unit3() * (speed / l * self.rng.range(0.2, 1.0)).min(500.0),
                mass: v * density,
            });
        }
    }

    pub(super) fn dust(&mut self, fan: Fan, material: Material, mass: f64, count: usize, puff: f64, opacity: f64) {
        for _ in 0..count {
            let (pos, dir) = fan.aim(self.rng);
            let k = self.rng.f();
            self.made.grains.push(Grain {
                kind: GrainKind::Dust,
                material,
                pos,
                // The fast tip of the plume is thin, the slow foot hangs dense at the wall.
                vel: dir * fan.speed * (0.12 + 0.95 * k * k),
                size: puff * self.rng.range(0.5, 1.0) * (0.7 + 0.9 * k),
                mass: mass / count as f64,
                opacity: opacity * self.rng.range(0.6, 1.0) * (1.0 - 0.75 * k * k),
                heat: 0.0,
            });
        }
    }

    pub(super) fn crumbs(&mut self, fan: Fan, kind: GrainKind, material: Material, count: usize, size: (f64, f64), heat: f64) {
        let density = material.props().density;
        for _ in 0..count {
            let (pos, dir) = fan.aim(self.rng);
            let s = m::mix(size.0, size.1, self.rng.f() * self.rng.f());
            let long = if matches!(kind, GrainKind::Splinter | GrainKind::Fibre) { 0.02 } else { 0.5 };
            self.made.grains.push(Grain {
                kind,
                material,
                pos,
                vel: dir * fan.speed * m::pow(1e-3 / s, 0.35).min(2.5) * self.rng.spread(0.5),
                size: s,
                mass: density * long * s * s * s,
                opacity: 1.0,
                heat: heat * self.rng.range(0.4, 1.0),
            });
        }
    }

    /// The coarse part of what breaks out, 1 to 4.5 mm across, `mass` of it in at most `most` grains. Four times as many
    /// are half as big, as in any rubble.
    pub(super) fn grit(&mut self, fan: Fan, material: Material, mass: f64, most: usize) {
        let mut left = mass;
        for _ in 0..most {
            if left <= 0.0 {
                break;
            }
            let s = (1.0e-3 / m::sqrt(self.rng.f().max(1e-3))).min(4.5e-3);
            self.crumbs(fan, GrainKind::Crumb, material, 1, (s, s), 0.0);
            left -= self.made.grains.last().map_or(left, |g| g.mass);
        }
    }

    /// Back out of the entry, tilted away from the shooter's side on a slanting hit.
    pub(super) fn back_fan(&self, speed: f64, radius: f64, open: (f64, f64)) -> Fan {
        let t = self.tangent;
        let axis = DVec3::new(t.x * 0.8, t.y * 0.8, 1.0).normalize();
        Fan { frame: self.cx.frame, axis, open, speed, radius }
    }

    /// Out of the far side, following the bullet.
    pub(super) fn exit_fan(&self, speed: f64, radius: f64, open: (f64, f64)) -> Option<Fan> {
        let frame = self.cx.exit?;
        let axis = (frame.dir_to_local(self.cx.dir) + DVec3::Z * 0.4).normalize();
        Some(Fan { frame, axis, open, speed, radius })
    }
}

/// A long thin wedge along x with both ends drawn out.
pub(super) fn sliver(len: f64, wide: f64, thick: f64, rng: &mut crate::rng::Rng) -> Convex {
    let h = DVec3::new(len, wide, thick) * 0.5;
    let mut c = Convex::cuboid(h);
    for end in [-1.0, 1.0] {
        for side in [-1.0, 1.0] {
            let slope = DVec2::new(end * wide * rng.range(0.4, 1.4), side * len * rng.range(0.35, 0.8)).normalize();
            c.clip(slope.extend(0.0), slope.y.abs() * h.y * rng.range(0.3, 0.9) + slope.x.abs() * h.x * rng.range(0.55, 0.9));
        }
        let lift = DVec2::new(end * thick, (if rng.chance(0.5) { 1.0 } else { -1.0 }) * len * 0.6).normalize();
        c.clip(DVec3::new(lift.x, 0.0, lift.y), lift.x.abs() * h.x * 0.8 + lift.y.abs() * h.z * 0.3);
    }
    c.recentre();
    c
}
