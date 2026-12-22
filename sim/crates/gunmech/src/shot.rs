//! Interior ballistics: a burning charge in a growing volume, then blowdown.

use crate::events::H;
use crate::magazine::Rng;
use crate::spec::Spec;
use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Primer has fired, powder has not caught yet.
    Delay(f64),
    Bore,
    /// Time constant that makes the remaining thrust close the gas momentum.
    Blowdown(f64),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Shot {
    phase: Phase,
    burnt: f64,
    charge: f64,
    rate: f64,
    drag: f64,
    /// Bullet base from its seat, and speed, in frame axes along the bore.
    pub z: f64,
    pub v: f64,
    pub pressure: f64,
    pub peak: f64,
    pub time: f64,
}

/// Average forces over one inner step.
#[derive(Default, Clone, Copy)]
pub(crate) struct Push {
    pub breech: f64,
    pub bullet: f64,
    pub barrel: f64,
    pub left: bool,
}

/// The bullet and the gas as they leave the muzzle, in gun axes.
#[derive(Clone, Copy, Debug)]
pub struct Muzzle {
    /// Seconds after the start of the base step.
    pub dt: f64,
    /// Bullet base centre.
    pub pos: DVec3,
    /// Bore direction at that instant.
    pub dir: DVec3,
    /// Velocity including the motion of the gun.
    pub vel: DVec3,
    /// Spin about `dir`, rad/s.
    pub spin: f64,
    pub bullet_mass: f64,
    pub gas_mass: f64,
    pub gas_pressure: f64,
    pub gas_temperature: f64,
    /// Momentum the gas carries forward in the end, N s.
    pub gas_momentum: f64,
    pub peak_pressure: f64,
    pub barrel_time: f64,
}

impl Shot {
    pub fn new(s: &Spec, rng: &mut Rng) -> Shot {
        let b = &s.ballistics;
        let var = |r: &mut Rng, k: f64| 1.0 + k * b.variation * r.bell();
        Shot {
            phase: Phase::Delay(b.ignition_delay * var(rng, 12.0)),
            burnt: 0.0,
            charge: s.cartridge.powder_mass * var(rng, 1.0),
            rate: var(rng, 3.0) / b.burn_time,
            drag: var(rng, 6.0),
            z: 0.0,
            v: 0.0,
            pressure: 0.0,
            peak: 0.0,
            time: 0.0,
        }
    }

    pub fn in_bore(&self) -> bool {
        !matches!(self.phase, Phase::Blowdown(_))
    }

    pub fn done(&self, s: &Spec) -> bool {
        !self.in_bore() && self.pressure * s.ballistics.area < 2.0
    }

    pub fn gas_momentum(&self, s: &Spec) -> f64 {
        self.charge * s.ballistics.gas_exit_speed
    }

    pub fn charge(&self) -> f64 {
        self.charge
    }

    pub fn step(&mut self, s: &Spec, barrel_z: f64, barrel_v: f64) -> Push {
        let b = &s.ballistics;
        match self.phase {
            Phase::Delay(t) => {
                self.phase = if t > H { Phase::Delay(t - H) } else { Phase::Bore };
                Push::default()
            }
            Phase::Bore => self.bore(s, barrel_z, barrel_v),
            Phase::Blowdown(tau) => {
                let keep = libm::exp(-H / tau);
                let mean = self.pressure * tau * (1.0 - keep) / H;
                self.pressure *= keep;
                Push { breech: mean * b.area, ..Push::default() }
            }
        }
    }

    fn bore(&mut self, s: &Spec, barrel_z: f64, barrel_v: f64) -> Push {
        const N: usize = 4;
        let b = &s.ballistics;
        let m = s.cartridge.bullet_mass;
        let c = self.charge;
        let h = H / N as f64;
        let mut sum = Push::default();
        self.time += H;
        for _ in 0..N {
            let x = (self.z - barrel_z).max(0.0);
            let v = self.v - barrel_v;
            let burn = libm::pow((self.pressure.max(6.0e6)) / b.burn_ref, b.burn_exp) * self.rate;
            let left = 1.0 - self.burnt;
            self.burnt = (self.burnt + burn * libm::cbrt(left * left) * h).min(1.0);
            let work = 0.5 * (m + c / 3.0) * v * v * (1.0 + b.heat_loss);
            let volume = b.chamber_volume + b.area * x - c * ((1.0 - self.burnt) / 1600.0 + self.burnt * b.covolume);
            self.pressure = ((c * self.burnt * b.force - (b.gamma - 1.0) * work) / volume).max(1.0e5);
            self.peak = self.peak.max(self.pressure);
            let base = self.pressure / (1.0 + c / (3.0 * m));
            let drag = if x < 0.0015 { b.engrave_force } else { b.bore_friction } * self.drag;
            let push = base * b.area;
            let moving = x > 0.0 || self.pressure > b.start_pressure;
            let (force, grip) = if moving { (push - drag, drag) } else { (0.0, push) };
            self.v += force / m * h;
            self.z += self.v * h;
            sum.breech += push * (1.0 + 0.5 * c / m) / N as f64;
            sum.bullet += force / N as f64;
            sum.barrel += grip / N as f64;
        }
        if self.z - barrel_z >= s.barrel.length - s.cartridge.bullet_base {
            let given = 0.5 * c * self.v;
            self.phase = Phase::Blowdown((self.gas_momentum(s) - given) / (self.pressure * b.area));
            sum.left = true;
        }
        sum
    }
}
