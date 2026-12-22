//! Interior ballistics: a burning charge in a growing volume, then blowdown.

use crate::cart::{at_x, p2, Cart};
use crate::core::{Core, Inputs};
use crate::events::{Hit, Hits, H};
use crate::magazine::Rng;
use crate::spec::{Ballistics, Cartridge};
use glam::{DVec2, DVec3};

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

/// The barrel a shot goes down.
pub(crate) struct Tube<'a> {
    pub b: &'a Ballistics,
    pub ck: &'a Cartridge,
    pub length: f64,
    /// Barrel travel per full turn of the rifling, 0 for a smooth bore.
    pub twist: f64,
    pub origin: DVec2,
    pub axis: DVec2,
    pub z: f64,
    pub v: f64,
}

impl Tube<'_> {
    fn spin(&self, v: f64) -> f64 {
        if self.twist > 0.0 { std::f64::consts::TAU * v / self.twist } else { 0.0 }
    }

    /// Burn for one inner step and put bullet, gas and rifling on the frame. The loads
    /// for breech and barrel are returned, and the muzzle once the bullet is out.
    pub fn fire<const N: usize>(&self, shot: &mut Shot, k: &mut Core<N>, inp: &Inputs) -> (Push, Option<Muzzle>) {
        let was = shot.in_bore();
        let push = shot.step(self.b, self.ck, self.length, self.z, self.v);
        k.ext.0.z += push.barrel - push.breech;
        // Rifling turns the bullet clockwise seen from behind, and the gun the other way.
        let m = self.ck.bullet_mass;
        k.ext.1.z -= 0.5 * self.ck.bullet_r * self.ck.bullet_r * self.spin(push.bullet);
        if was {
            shot.v -= k.felt.0.z * H;
            // The bore carries the bullet along sideways.
            let p = DVec3::Z * (self.ck.bullet_base + shot.z);
            let w = k.ang;
            let a = k.felt.0 + k.felt.1.cross(p) + w.cross(w.cross(p)) + 2.0 * w.cross(DVec3::Z * shot.v);
            k.external(p, DVec3::new(a.x, a.y, 0.0) * -m);
        }
        let out = push.left.then(|| {
            let pos = at_x(0.0, self.origin + self.axis * self.length);
            let dir = at_x(0.0, self.axis);
            Muzzle {
                dt: k.hits.now,
                pos,
                dir,
                vel: inp.lin + inp.ang.cross(pos) + dir * shot.v,
                spin: self.spin(shot.v),
                bullet_mass: m,
                gas_mass: shot.charge,
                gas_pressure: shot.pressure,
                gas_temperature: self.b.gas_temperature,
                gas_momentum: shot.gas_momentum(self.b),
                peak_pressure: shot.peak,
                barrel_time: shot.time,
            }
        });
        (push, out)
    }
}

/// The firing pin's tip, its speed and its mass, in line with a chamber.
pub(crate) struct Striker {
    pub tip: f64,
    pub v: f64,
    pub mass: f64,
}

/// Primer under a firing pin: yields plastically, and fires once enough work has gone into
/// it. Returns the force on the pin and whether it lit.
pub(crate) fn prime(b: &Ballistics, c: &mut Cart, hits: &mut Hits, pin: &Striker) -> (f64, bool) {
    let head = c.head();
    let pen = pin.tip - head.x - 1.0e-4;
    if pen <= 0.0 {
        return (0.0, false);
    }
    let k = 2.0e6;
    let push = (k * (pen - c.round.dent)).clamp(0.0, b.primer_force);
    if c.round.dent == 0.0 && pin.v > 0.3 {
        hits.emit(Hit::PinPrimer, 0.5 * pin.mass * pin.v * pin.v, pin.v, at_x(0.0, p2(pin.tip, 0.0)));
    }
    c.round.dent = c.round.dent.max(pen - push / k).min(b.primer_depth);
    let bottomed = (k * (pen - b.primer_depth)).max(0.0);
    let f = push.max(bottomed.min(4.0e3));
    c.push(head, p2(f, 0.0));
    (f, !c.round.spent && c.round.dent * b.primer_force > b.primer_energy)
}

/// Pressure presses the light case back onto the breech face. Returns the part of the
/// breech force that reaches the breech through it.
pub(crate) fn blow(c: &mut Cart, ck: &Cartridge, breech: f64) -> f64 {
    if !c.round.spent && breech > 0.0 {
        c.round.spent = true;
        c.round.heat = 1.0;
        c.weigh(ck);
    }
    let hold = breech.min(300.0);
    c.push(c.head(), p2(-hold, 0.0));
    hold
}

impl Shot {
    pub fn new(b: &Ballistics, ck: &Cartridge, rng: &mut Rng) -> Shot {
        let var = |r: &mut Rng, k: f64| 1.0 + k * b.variation * r.bell();
        Shot {
            phase: Phase::Delay(b.ignition_delay * var(rng, 12.0)),
            burnt: 0.0,
            charge: ck.powder_mass * var(rng, 1.0),
            rate: var(rng, 3.0) / b.burn_time,
            drag: var(rng, 6.0),
            z: 0.0,
            v: 0.0,
            pressure: 0.0,
            peak: 0.0,
            time: 0.0,
        }
    }

    /// The bullet's base has gone by a point `z` ahead of the breech.
    pub fn passed(&self, ck: &Cartridge, z: f64) -> bool {
        !self.in_bore() || self.z + ck.bullet_base > z
    }

    pub fn in_bore(&self) -> bool {
        !matches!(self.phase, Phase::Blowdown(_))
    }

    pub fn done(&self, b: &Ballistics) -> bool {
        !self.in_bore() && self.pressure * b.area < 2.0
    }

    pub fn gas_momentum(&self, b: &Ballistics) -> f64 {
        self.charge * b.gas_exit_speed
    }

    /// One inner step in a barrel `length` long that stands at `barrel_z`.
    pub fn step(&mut self, b: &Ballistics, ck: &Cartridge, length: f64, barrel_z: f64, barrel_v: f64) -> Push {
        match self.phase {
            Phase::Delay(t) => {
                self.phase = if t > H { Phase::Delay(t - H) } else { Phase::Bore };
                Push::default()
            }
            Phase::Bore => self.bore(b, ck, length, barrel_z, barrel_v),
            Phase::Blowdown(tau) => {
                let keep = libm::exp(-H / tau);
                let mean = self.pressure * tau * (1.0 - keep) / H;
                self.pressure *= keep;
                Push { breech: mean * b.area, ..Push::default() }
            }
        }
    }

    fn bore(&mut self, b: &Ballistics, ck: &Cartridge, length: f64, barrel_z: f64, barrel_v: f64) -> Push {
        const N: usize = 4;
        let m = ck.bullet_mass;
        let c = self.charge;
        let h = H / N as f64;
        let mut sum = Push::default();
        self.time += H;
        for _ in 0..N {
            let x = (self.z - barrel_z).max(0.0);
            let v = self.v - barrel_v;
            let burn = libm::pow((self.pressure.max(6.0e6)) / b.burn_ref, b.burn_exp) * self.rate;
            let left = 1.0 - self.burnt;
            self.burnt = (self.burnt + burn * libm::cbrt(left * left) * (1.0 + b.progress * self.burnt) * h).min(1.0);
            let work = 0.5 * (m + c / 3.0) * v * v * (1.0 + b.heat_loss);
            let volume = b.chamber_volume + b.area * x - c * ((1.0 - self.burnt) / 1600.0 + self.burnt * b.covolume);
            self.pressure = ((c * self.burnt * b.force - (b.gamma - 1.0) * work) / volume).max(1.0e5);
            self.peak = self.peak.max(self.pressure);
            let base = self.pressure / (1.0 + c / (3.0 * m));
            let push = base * b.area;
            let most = if x <= 0.0 && self.pressure <= b.start_pressure {
                b.start_pressure * b.area
            } else if x < 0.0015 {
                b.engrave_force * self.drag
            } else {
                b.bore_friction * self.drag
            };
            // Case neck and bore only hold the bullet back, they never drive it.
            let grip = (push + m * v / h).clamp(-most, most);
            let force = push - grip;
            self.v += force / m * h;
            self.z += self.v * h;
            // Half of the charge follows the bullet, whatever part of the push the bore takes.
            sum.breech += (push + 0.5 * c * force / m).max(0.0) / N as f64;
            sum.bullet += force / N as f64;
            sum.barrel += grip / N as f64;
        }
        if self.z - barrel_z >= length - ck.bullet_base {
            let given = 0.5 * c * self.v;
            self.phase = Phase::Blowdown((self.gas_momentum(b) - given) / (self.pressure * b.area));
            sum.left = true;
        }
        sum
    }
}
