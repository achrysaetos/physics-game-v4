use crate::geom::{perp, tilt};
use crate::rng::Rng;
use crate::{drag, m};
use glam::DVec3;

pub const GRAVITY: DVec3 = DVec3::new(0.0, -9.81, 0.0);

/// How far pellets stray from the line of the bore, radians each way.
const SPREAD: f64 = 0.0045;
/// Drag area of a wad once its petals have opened to a disc of 42 mm, m^2.
const PETALS: f64 = 1.39e-3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 9 mm full metal jacket, 8.0 g.
    Nine,
    /// 5.56 mm, 4.0 g, steel tip over lead.
    FiveFiveSix,
    /// One 00 buckshot pellet, 3.5 g.
    Buck,
    /// Shotgun wad.
    Wad,
    LeadFragment,
    JacketFragment,
}

/// Constants of a kind of projectile as it leaves the muzzle.
#[derive(Clone, Copy, Debug)]
pub struct Load {
    pub mass: f64,
    pub calibre: f64,
    pub length: f64,
    /// Rifling pitch, metres per turn.
    pub twist: f64,
    pub muzzle: f64,
    /// Nose pressure at which it begins to flatten, Pa.
    pub yield_pa: f64,
    /// How much more energy thick plate costs it because it flattens first.
    pub plate_k: f64,
    /// Yaw growth in tissue, 1/m^2.
    pub overturn: f64,
    /// Share of the inertial pressure a round nose would feel.
    pub nose: f64,
}

impl Kind {
    pub const fn load(self) -> Load {
        match self {
            Kind::Nine => Load { mass: 8.0e-3, calibre: 9.01e-3, length: 15.2e-3, twist: 0.250, muzzle: 360.0, yield_pa: 120e6, plate_k: 4.4, overturn: 2100.0, nose: 1.0 },
            Kind::FiveFiveSix => Load { mass: 4.0e-3, calibre: 5.69e-3, length: 23.0e-3, twist: 0.178, muzzle: 900.0, yield_pa: 230e6, plate_k: 2.2, overturn: 1100.0, nose: 0.75 },
            Kind::Buck => Load { mass: 3.5e-3, calibre: 8.38e-3, length: 8.38e-3, twist: f64::INFINITY, muzzle: 400.0, yield_pa: 45e6, plate_k: 6.0, overturn: 0.0, nose: 1.60 },
            Kind::Wad => Load { mass: 2.6e-3, calibre: 18.5e-3, length: 40.0e-3, twist: f64::INFINITY, muzzle: 390.0, yield_pa: 4e6, plate_k: 40.0, overturn: 60.0, nose: 2.5 },
            Kind::LeadFragment => Load { mass: 1.0e-3, calibre: 5.5e-3, length: 6.0e-3, twist: f64::INFINITY, muzzle: 0.0, yield_pa: 40e6, plate_k: 6.0, overturn: 900.0, nose: 1.6 },
            Kind::JacketFragment => Load { mass: 0.4e-3, calibre: 6.0e-3, length: 7.0e-3, twist: f64::INFINITY, muzzle: 0.0, yield_pa: 90e6, plate_k: 5.0, overturn: 900.0, nose: 1.6 },
        }
    }
    fn is_fragment(self) -> bool {
        matches!(self, Kind::LeadFragment | Kind::JacketFragment)
    }
    /// `caliber` code used by the `bullets` view.
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Anything that flies and can hit: whole bullets, pellets, wads and fragments share one type.
#[derive(Clone, Debug, PartialEq)]
pub struct Bullet {
    pub kind: Kind,
    pub pos: DVec3,
    pub vel: DVec3,
    /// rad/s about the long axis.
    pub spin: f64,
    /// Angle from the direction of flight to the nose, radians, kept in [0, pi].
    pub yaw: f64,
    /// rad/s. Above the gyroscopic limit the bullet tumbles.
    pub yaw_rate: f64,
    /// Unit vector across the flight path toward which the nose leans.
    pub yaw_dir: DVec3,
    pub mass: f64,
    /// Current diameter, which grows as the nose flattens.
    pub calibre: f64,
    pub length: f64,
    /// 0 as fired to 1 fully flattened.
    pub deform: f64,
}

/// The straight piece of path covered by one step, for the core to sweep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub from: DVec3,
    pub to: DVec3,
    pub dt: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    pub density: f64,
    pub sound: f64,
    pub wind: DVec3,
}

impl Default for Air {
    fn default() -> Self {
        Air { density: 1.2, sound: 343.0, wind: DVec3::ZERO }
    }
}

impl Bullet {
    pub fn fired(kind: Kind, pos: DVec3, vel: DVec3, rng: &mut Rng) -> Bullet {
        let l = kind.load();
        let d = vel.normalize_or(DVec3::X);
        let turn = rng.unit2();
        let a = perp(d);
        Bullet {
            kind,
            pos,
            vel,
            spin: if l.twist.is_finite() { vel.length() / l.twist * m::TAU } else { 0.0 },
            yaw: (0.9 + 0.5 * rng.gauss().abs()) * m::PI / 180.0,
            yaw_rate: 0.0,
            yaw_dir: a * turn.x + d.cross(a) * turn.y,
            mass: l.mass,
            calibre: l.calibre,
            length: l.length,
            deform: 0.0,
        }
    }

    pub fn fragment(kind: Kind, mass: f64, pos: DVec3, vel: DVec3, rng: &mut Rng) -> Bullet {
        let d = m::cbrt(mass / kind.load().mass) * kind.load().calibre;
        let mut b = Bullet::fired(kind, pos, vel, rng);
        b.mass = mass;
        b.calibre = d;
        b.length = d * 1.15;
        b.yaw = rng.range(0.3, 2.6);
        b.yaw_rate = rng.range(4000.0, 20000.0);
        b.deform = 1.0;
        b
    }

    /// A 12 gauge load as the base of its wad leaves the muzzle: nine pellets, in front of the plug of the wad.
    pub fn buckshot(muzzle: DVec3, dir: DVec3, speed: f64, rng: &mut Rng) -> Vec<Bullet> {
        let a = perp(dir);
        let b = dir.cross(a);
        let turn = rng.f() * m::TAU;
        let mut out = Vec::with_capacity(10);
        for i in 0..9 {
            let layer = i / 3;
            let th = turn + m::TAU * (i as f64 / 3.0 + layer as f64 / 6.0);
            let off = (a * m::cos(th) + b * m::sin(th)) * 0.0049 + dir * (0.018 + 0.0085 * layer as f64);
            let d = (dir + (a * rng.gauss() + b * rng.gauss()) * SPREAD).normalize();
            out.push(Bullet::fired(Kind::Buck, muzzle + off, d * speed * (1.0 + 0.012 * rng.gauss()), rng));
        }
        out.push(Bullet::fired(Kind::Wad, muzzle + dir * 0.02, dir * speed * 0.97, rng));
        out
    }

    pub fn axis(&self) -> DVec3 {
        match self.vel.try_normalize() {
            Some(d) => tilt(d, self.yaw_dir, self.yaw),
            None => self.yaw_dir,
        }
    }
    pub fn momentum(&self) -> DVec3 {
        self.vel * self.mass
    }
    pub fn energy(&self) -> f64 {
        0.5 * self.mass * self.vel.length_squared()
    }
    /// Angular momentum about the bullet's own centre from its rifling spin.
    pub fn spin_momentum(&self) -> DVec3 {
        self.axis() * (self.spin * self.mass * self.calibre * self.calibre / 8.0)
    }
    /// Area seen along the path.
    pub fn area(&self) -> f64 {
        let s = m::sin(self.yaw);
        let nose = m::PI * 0.25 * self.calibre * self.calibre;
        nose * m::fabs(m::cos(self.yaw)) + 0.82 * self.calibre * self.length * s
    }

    /// Point the nose along `axis` after the flight direction has changed.
    pub fn set_axis(&mut self, axis: DVec3) {
        let d = self.vel.normalize();
        let side = axis - d * axis.dot(d);
        self.yaw = m::atan2(side.length(), axis.dot(d));
        self.yaw_dir = side.try_normalize().unwrap_or_else(|| perp(d));
    }

    /// Fly for `dt`. The nose swings, precesses or tumbles, and drag follows it.
    pub fn advance(&mut self, dt: f64, air: &Air) -> Segment {
        let from = self.pos;
        let rel = self.vel - air.wind;
        let v = rel.length();
        let mach = v / air.sound;
        let nose = m::PI * 0.25 * self.calibre * self.calibre;
        let cd0 = match self.kind {
            Kind::Nine => 0.937 * drag::cd(&drag::G1, mach),
            Kind::FiveFiveSix => 1.17 * drag::cd(&drag::G7, mach),
            Kind::Buck => drag::cd(&drag::SPHERE, mach),
            Kind::Wad => PETALS / nose,
            _ => 1.0,
        };
        let s = m::sin(self.yaw);
        let side = 0.82 * self.calibre * self.length * s * s * (0.9 + 0.5 * m::smooth(0.7, 1.3, mach));
        let cda = cd0 * nose * m::fabs(m::cos(self.yaw)) * (1.0 + 0.8 * self.deform) + side;
        let k = 0.5 * air.density * cda / self.mass;
        // Implicit in speed, so a light wad cannot be thrown backward by a long step.
        let v1 = (self.vel - air.wind) / (1.0 + k * v * dt) + air.wind + GRAVITY * dt;
        self.pos += (self.vel + v1) * (0.5 * dt);

        if self.kind != Kind::Buck {
            let (len, dia) = (self.length, self.calibre);
            let it = self.mass * (len * len / 12.0 + dia * dia / 16.0);
            let ix = self.mass * dia * dia / 8.0;
            let gyro = 0.5 * ix * self.spin / it;
            let over = 0.5 * air.density * v * v * nose * dia * 2.6 / it;
            // The open petals of a wad trail like the feathers of a shuttlecock.
            let stiff = if self.kind == Kind::Wad { over } else { gyro * gyro - over };
            let damp = 0.5 * air.density * v * nose * len * len * 6.0 / it;
            // Two substeps keep the nutation of a fast-spinning bullet inside the stable range.
            for _ in 0..2 {
                let h = 0.5 * dt;
                self.yaw_rate -= stiff * m::sin(self.yaw) * h;
                self.yaw_rate *= 1.0 / (1.0 + damp * h);
                self.yaw += self.yaw_rate * h;
            }
            self.fold_yaw();
            if self.spin > 0.0 && self.yaw > 1e-9 {
                let d = self.vel.normalize();
                self.yaw_dir = tilt(self.yaw_dir, d.cross(self.yaw_dir), gyro * dt);
            }
        }
        self.vel = v1;
        let d = v1.normalize();
        self.yaw_dir = (self.yaw_dir - d * self.yaw_dir.dot(d)).try_normalize().unwrap_or_else(|| perp(d));
        Segment { from, to: self.pos, dt }
    }

    /// Yaw lives in [0, pi]; swinging through either end flips the side it leans to.
    pub fn fold_yaw(&mut self) {
        let t = self.yaw - m::TAU * m::floor(self.yaw / m::TAU);
        if t > m::PI {
            self.yaw = m::TAU - t;
            self.yaw_rate = -self.yaw_rate;
            self.yaw_dir = -self.yaw_dir;
        } else {
            self.yaw = t;
        }
    }

    pub(crate) fn flatten(&mut self, amount: f64) {
        // Plastic springs back.
        if self.kind.is_fragment() || self.kind == Kind::Wad {
            return;
        }
        let l = self.kind.load();
        self.deform = (self.deform + amount).min(1.0);
        let grow = 1.0 + 0.75 * self.deform;
        self.calibre = self.calibre.max(l.calibre * m::cbrt(self.mass / l.mass) * grow);
        self.length = self.length.min(l.length * (1.0 - 0.62 * self.deform)).max(0.3 * self.calibre);
    }
}
