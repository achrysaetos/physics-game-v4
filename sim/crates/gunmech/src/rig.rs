//! A gun held by a simple hand, for tests, strips and tuning without the full world.
//! `Rig::step` is also the reference for how a rigid-body world drives a gun.

use crate::cart::Round;
use crate::core::{Inputs, Loose, Output, DT};
use crate::guns::Mechanism;
use crate::shotgun::ShotgunSpec;
use glam::{DMat3, DQuat, DVec3};
use std::sync::Arc;

/// Hand flesh between grip and hand, and an arm behind the hand.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub mass: f64,
    pub flesh: (f64, f64),
    pub twist: (f64, f64),
    pub arm: (f64, f64),
}

impl Hold {
    pub const FIRM: Hold = Hold { mass: 1.8, flesh: (30.0e3, 150.0), twist: (55.0, 0.85), arm: (2600.0, 95.0) };
    pub const RELAXED: Hold = Hold { mass: 0.9, flesh: (9.0e3, 50.0), twist: (16.0, 0.25), arm: (500.0, 25.0) };
    pub const LIMP: Hold = Hold { mass: 0.25, flesh: (1200.0, 5.0), twist: (1.2, 0.02), arm: (40.0, 3.0) };
    pub const FREE: Hold = Hold { mass: 0.25, flesh: (0.0, 0.0), twist: (0.0, 0.0), arm: (0.0, 0.0) };

    /// Two hands and a shoulder behind the butt.
    pub const SHOULDER: Hold = Hold { mass: 4.0, flesh: (45.0e3, 320.0), twist: (420.0, 9.0), arm: (5000.0, 240.0) };
    pub const HIP: Hold = Hold { mass: 1.6, flesh: (14.0e3, 90.0), twist: (60.0, 1.4), arm: (500.0, 40.0) };

    /// Geometric blend, so each step loosens the hold by the same factor.
    pub fn blend(a: Hold, b: Hold, t: f64) -> Hold {
        let m = |x: f64, y: f64| libm::exp(libm::log(x) * (1.0 - t) + libm::log(y) * t);
        let p = |x: (f64, f64), y: (f64, f64)| (m(x.0, y.0), m(x.1, y.1));
        Hold { mass: m(a.mass, b.mass), flesh: p(a.flesh, b.flesh), twist: p(a.twist, b.twist), arm: p(a.arm, b.arm) }
    }
}

/// Finger that follows a wanted pad travel with limited force.
#[derive(Clone, Copy, Debug, Default)]
pub struct Finger {
    pub want: f64,
    pub force: f64,
}

#[derive(Clone)]
pub struct Rig<G> {
    pub gun: G,
    pub hold: Hold,
    pub pos: DVec3,
    pub rot: DQuat,
    pub lin: DVec3,
    pub ang: DVec3,
    pub gravity: DVec3,
    pub finger: Finger,
    /// Everything else pressed or pulled, gun axes. Motion, gravity and finger are filled in.
    pub touch: Inputs,
    hand: (DVec3, DVec3),
    anchor: DVec3,
    /// Impulse the hand and gravity gave the gun so far, world axes.
    pub given: DVec3,
}

impl<G: Mechanism> Rig<G> {
    pub fn new(gun: G, hold: Hold) -> Rig<G> {
        let gravity = DVec3::new(0.0, -9.81, 0.0);
        let grip = Self::grip(&gun);
        Rig {
            gun,
            hold,
            pos: DVec3::ZERO,
            rot: DQuat::IDENTITY,
            lin: DVec3::ZERO,
            ang: DVec3::ZERO,
            gravity,
            finger: Finger::default(),
            touch: Inputs::at_rest(gravity),
            hand: (grip, DVec3::ZERO),
            anchor: grip,
            given: DVec3::ZERO,
        }
    }

    fn grip(gun: &G) -> DVec3 {
        gun.frame().web + gun.frame().grip_axis * 0.035
    }

    /// Trigger pad travel from rest, metres.
    pub fn pad_travel(&self) -> f64 {
        let t = self.gun.trigger();
        t.pivot.z + t.pad_r * libm::sin(t.pad_phase) - self.gun.trigger_pad().0.z
    }

    pub fn step(&mut self) -> Output {
        let back = self.rot.inverse();
        let pad_v = self.gun.trigger_pad().1.z;
        self.finger.force = if self.finger.want > 0.0 {
            (9.0e3 * (self.finger.want - self.pad_travel()) + 9.0 * pad_v).clamp(0.0, 90.0)
        } else {
            0.0
        };
        let inp = Inputs { lin: back * self.lin, ang: back * self.ang, gravity: back * self.gravity, finger: self.finger.force, ..self.touch };
        let out = self.gun.step(&inp);

        let props = self.gun.mass_props();
        let m = props.mass;
        let arm = self.rot * Self::grip(&self.gun);
        let h = self.hold;
        let stretch = self.hand.0 - (self.pos + arm);
        let rate = self.hand.1 - (self.lin + self.ang.cross(arm));
        let pull = stretch * h.flesh.0 + rate * h.flesh.1;
        // The palm carries the weight, so the hold starts in balance.
        let weight = if h.flesh.0 > 0.0 { DVec3::ZERO } else { self.gravity * m };
        let twist = -self.rot.to_scaled_axis() * h.twist.0 - self.ang * h.twist.1;

        let com = self.rot * props.com;
        let force = self.rot * out.force + pull + weight;
        let torque = self.rot * out.torque + arm.cross(pull) + twist + com.cross(weight);
        let r = DMat3::from_quat(self.rot);
        let inertia = r * props.inertia * r.transpose();
        let spin = inertia.inverse() * (torque - com.cross(force) - self.ang.cross(inertia * self.ang));
        let acc = force / m - spin.cross(com) - self.ang.cross(self.ang.cross(com));
        self.given += (pull + weight) * DT;

        self.lin += acc * DT;
        self.ang += spin * DT;
        self.pos += self.lin * DT;
        self.rot = (DQuat::from_scaled_axis(self.ang * DT) * self.rot).normalize();
        let push = -pull + (self.anchor - self.hand.0) * h.arm.0 - self.hand.1 * h.arm.1;
        self.hand.1 += push / h.mass * DT;
        self.hand.0 += self.hand.1 * DT;
        out
    }

    pub fn run(&mut self, seconds: f64, mut see: impl FnMut(&mut Rig<G>, &Output, f64)) {
        let n = (seconds / DT).round() as usize;
        for i in 0..n {
            let out = self.step();
            see(self, &out, i as f64 * DT);
        }
    }
}

/// The hand on a fore-end, and the arm that drives it toward a wanted place on the gun with limited force.
#[derive(Clone, Copy, Debug)]
pub struct Pump {
    /// Hand and the part of the forearm that goes with it, kg.
    pub mass: f64,
    /// Most the arm pushes or pulls, N.
    pub most: f64,
    /// Where on the gun's `worked` part the hand sits, gun axes with that part forward.
    pub grab: DVec3,
    /// Wanted place of the part: 0 forward, negative rearward. `None` lets the arm hang loose.
    pub want: Option<f64>,
    /// Hand along the bore in the world, and its speed.
    hand: Option<(f64, f64)>,
}

impl Pump {
    pub fn new(grab: DVec3, most: f64) -> Pump {
        Pump { mass: 1.3, most, grab, want: Some(0.0), hand: None }
    }

    /// Move for one base step, and set the hand's pull on the gun for the next.
    pub fn step<G: Mechanism>(&mut self, rig: &mut Rig<G>) {
        let (q, v) = rig.gun.worked();
        let fwd = rig.rot * DVec3::Z;
        let (at, speed) = ((rig.pos + rig.rot * self.grab).dot(fwd), (rig.lin + rig.ang.cross(rig.rot * self.grab)).dot(fwd));
        let (z, vz) = self.hand.get_or_insert((at + q, speed + v));
        // The palm gives a little before the fore-end follows.
        let pull = (*z - at - q) * 4.0e4 + (*vz - speed - v) * 120.0;
        let arm = self.want.map_or(-20.0 * (*vz - speed), |w| (3000.0 * (at + w - *z) - 45.0 * (*vz - speed)).clamp(-self.most, self.most));
        *vz += (arm - pull) / self.mass * DT;
        *z += *vz * DT;
        rig.touch.slide = Some((DVec3::Z * pull, self.grab + DVec3::Z * q));
    }
}

/// One pump of the arm, in seconds and metres.
#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    /// When the arm starts to pull.
    pub start: f64,
    pub back: f64,
    pub dwell: f64,
    pub forward: f64,
    /// How far back the hand aims. Past the end of the travel it bears on the stop.
    pub depth: f64,
}

impl Stroke {
    /// A shooter who has done it before.
    pub const PRACTISED: Stroke = Stroke { start: 0.11, back: 0.12, dwell: 0.03, forward: 0.13, depth: 0.106 };

    pub fn seconds(&self) -> f64 {
        self.start + self.back + self.dwell + self.forward
    }

    /// Where the hand wants the fore-end at `t`.
    pub fn want(&self, t: f64) -> f64 {
        let ease = |u: f64| {
            let u = u.clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        };
        let home = 0.012;
        let t = t - self.start;
        if t < self.back + self.dwell {
            home - (home + self.depth) * ease(t / self.back)
        } else {
            -self.depth + (home + self.depth) * ease((t - self.back - self.dwell) / self.forward)
        }
    }
}

/// A hand that feeds a shell through the loading port: nose up under the lifter, level into the tube, home.
#[derive(Clone, Debug)]
pub struct Thumb {
    /// How fast it pushes, m/s, and the most force, N.
    pub speed: f64,
    pub most: f64,
    spec: Arc<ShotgunSpec>,
}

impl Thumb {
    const STEEP: f64 = 0.32;

    pub fn new(spec: Arc<ShotgunSpec>, speed: f64, most: f64) -> Thumb {
        Thumb { speed, most, spec }
    }

    /// Where the nose of the shell goes when it is this far along the gun, and how steep the shell stands.
    fn path(&self, z: f64) -> (f64, f64) {
        let (t, ck) = (&self.spec.tube, &self.spec.cartridge);
        let inside = z - t.mouth_z;
        let play = 0.8 * 2.0 * (t.r - ck.body_r);
        let steep = if inside > 0.0 { (play / inside).min(Thumb::STEEP) } else { Thumb::STEEP };
        let entry = t.y - t.r + ck.body_r / libm::cos(steep) + 0.0004;
        let rise = ((z + 0.020) / 0.004).clamp(0.0, 1.0);
        let level = entry + inside.max(0.0) * libm::tan(steep);
        (level - (1.0 - rise) * 0.0215, steep)
    }

    /// Head and rotation of a shell at the mouth of the port.
    pub fn start(&self) -> (DVec3, DQuat) {
        let (y, steep) = self.path(-0.020);
        let rot = DQuat::from_rotation_x(-steep);
        (DVec3::new(0.0, y, -0.020) - rot * DVec3::Z * self.spec.cartridge.length, rot)
    }

    /// Force and nose-up torque on the shell in the port.
    pub fn push(&self, c: &Loose<Round>) -> (DVec3, f64) {
        let ck = &self.spec.cartridge;
        let fwd = c.rot * DVec3::Z;
        let nose = c.pos + fwd * ck.length;
        let (y, steep) = self.path(nose.z);
        let low = (y - (ck.length - ck.com_live) * libm::sin(steep)) - (c.pos.y + fwd.y * ck.com_live);
        let tilt = 8.0 * (steep - libm::asin(fwd.y)) + 0.02 * c.ang.x;
        let up = 4000.0 * low - 12.0 * c.vel.y;
        // It waits for the nose to rise in front of the tube.
        let ahead = if nose.z > -0.016 && nose.y < y - 0.0015 { 0.0 } else { self.speed };
        let push = 400.0 * (ahead - c.vel.z);
        (DVec3::new(0.0, up.clamp(-30.0, 30.0), push.clamp(-10.0, self.most)), tilt.clamp(-0.6, 0.6))
    }
}
