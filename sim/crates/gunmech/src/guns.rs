//! The guns behind one interface.

use crate::carbine::{Carbine, CarbineMagazine, CarbineSpec};
use crate::cart::Round;
use crate::core::{Inputs, Output};
use crate::events::{Event, Part};
use crate::magazine::{Magazine, MassProps};
use crate::pistol::Pistol;
use crate::spec::{Cartridge, FrameSpec, MagazineSpec, Spec, Trigger};
use glam::{DQuat, DVec3};
use std::sync::Arc;

/// What a world and a pair of hands need from any gun. Gun axes throughout.
pub trait Mechanism: Clone {
    /// Parts in the order of `parts` in the gun's spec.
    fn parts(&self) -> &'static [Part];
    /// Advance one base step of 1/6000 s.
    fn step(&mut self, inp: &Inputs) -> Output;
    /// Mass, centre of mass and inertia of the whole gun with everything in it.
    fn mass_props(&self) -> MassProps;
    fn events(&self) -> &[Event];
    /// True while nothing inside moves and the step is almost free.
    fn is_asleep(&self) -> bool;
    fn trigger(&self) -> &Trigger;
    /// Trigger pad position, and its velocity relative to the frame.
    fn trigger_pad(&self) -> (DVec3, DVec3);
    fn frame(&self) -> &FrameSpec;
    fn cartridge(&self) -> &Cartridge;
    fn part_pose(&self, part: Part) -> Option<(DVec3, DQuat)>;
    /// Every cartridge in the gun with its head centre and rotation.
    fn cartridges(&self) -> Vec<(Round, DVec3, DQuat)>;
    /// Compression 0 to 1 of the springs under `springs` in the spec, in that order.
    fn springs(&self) -> Vec<f64>;
    fn hammer(&self) -> (f64, f64);
    /// Pressure in the bore, Pa, and the bullet while it is there.
    fn pressure(&self) -> f64;
    fn bullet(&self) -> Option<DVec3>;
    /// Where the bore ends, and its direction.
    fn muzzle(&self) -> (DVec3, DVec3);
    /// How far along z the part that `Inputs::slide` works stands from its rest, and its speed.
    fn worked(&self) -> (f64, f64);
    /// Shape of the magazine this gun takes, if it takes any.
    fn well(&self) -> Option<&MagazineSpec>;
    fn has_magazine(&self) -> bool;
    /// Offer a magazine to the well, by the pose and velocity of its reference point. It is taken when it is
    /// lined up in the mouth, handed back otherwise.
    #[allow(clippy::result_large_err)]
    fn offer(&mut self, mag: AnyMagazine, pos: DVec3, rot: DQuat, vel: DVec3) -> Result<(), AnyMagazine>;
}

macro_rules! mechanism {
    ($gun:ident, $worked:ident) => {
        impl Mechanism for $gun {
            fn parts(&self) -> &'static [Part] {
                $gun::PARTS
            }
            fn step(&mut self, inp: &Inputs) -> Output {
                self.step(inp)
            }
            fn mass_props(&self) -> MassProps {
                self.mass_props()
            }
            fn events(&self) -> &[Event] {
                self.events()
            }
            fn is_asleep(&self) -> bool {
                self.is_asleep()
            }
            fn trigger(&self) -> &Trigger {
                &self.spec.trigger
            }
            fn trigger_pad(&self) -> (DVec3, DVec3) {
                self.trigger_pad()
            }
            fn frame(&self) -> &FrameSpec {
                &self.spec.frame
            }
            fn cartridge(&self) -> &Cartridge {
                &self.spec.cartridge
            }
            fn part_pose(&self, part: Part) -> Option<(DVec3, DQuat)> {
                self.part_pose(part)
            }
            fn cartridges(&self) -> Vec<(Round, DVec3, DQuat)> {
                self.rounds().collect()
            }
            fn springs(&self) -> Vec<f64> {
                self.springs().into()
            }
            fn hammer(&self) -> (f64, f64) {
                self.hammer()
            }
            fn pressure(&self) -> f64 {
                self.pressure()
            }
            fn bullet(&self) -> Option<DVec3> {
                self.bullet()
            }
            fn muzzle(&self) -> (DVec3, DVec3) {
                let (at, q) = self.part_pose(Part::Barrel).expect("every gun has a barrel");
                (at + q * DVec3::Z * self.spec.barrel.length, q * DVec3::Z)
            }
            fn worked(&self) -> (f64, f64) {
                self.$worked()
            }
            fn well(&self) -> Option<&MagazineSpec> {
                Some(&self.spec.magazine)
            }
            fn has_magazine(&self) -> bool {
                self.has_magazine()
            }
            fn offer(&mut self, mag: AnyMagazine, pos: DVec3, rot: DQuat, vel: DVec3) -> Result<(), AnyMagazine> {
                match mag {
                    AnyMagazine::$gun(m, s) => self.insert_magazine(m, pos, rot, vel).map_err(|m| AnyMagazine::$gun(m, s)),
                    #[allow(unreachable_patterns)]
                    other => Err(other),
                }
            }
        }
    };
}

mechanism!(Pistol, slide);
mechanism!(Carbine, handle);

/// Any one of the guns.
#[derive(Clone)]
#[allow(clippy::large_enum_variant)]
pub enum AnyGun {
    Pistol(Pistol),
    Carbine(Carbine),
}

macro_rules! each {
    ($me:expr, $g:ident => $e:expr) => {
        match $me {
            AnyGun::Pistol($g) => $e,
            AnyGun::Carbine($g) => $e,
        }
    };
}

impl AnyGun {
    /// Name of its spec, model and pictures.
    pub fn id(&self) -> &'static str {
        match self {
            AnyGun::Pistol(_) => "pistol",
            AnyGun::Carbine(_) => "carbine",
        }
    }

    pub fn round_count(&self) -> usize {
        each!(self, g => g.rounds().filter(|(r, ..)| !r.spent).count())
    }
}

impl From<Pistol> for AnyGun {
    fn from(g: Pistol) -> Self {
        AnyGun::Pistol(g)
    }
}

impl From<Carbine> for AnyGun {
    fn from(g: Carbine) -> Self {
        AnyGun::Carbine(g)
    }
}

impl Mechanism for AnyGun {
    fn parts(&self) -> &'static [Part] {
        each!(self, g => Mechanism::parts(g))
    }
    fn step(&mut self, inp: &Inputs) -> Output {
        each!(self, g => g.step(inp))
    }
    fn mass_props(&self) -> MassProps {
        each!(self, g => g.mass_props())
    }
    fn events(&self) -> &[Event] {
        each!(self, g => g.events())
    }
    fn is_asleep(&self) -> bool {
        each!(self, g => g.is_asleep())
    }
    fn trigger(&self) -> &Trigger {
        each!(self, g => g.trigger())
    }
    fn trigger_pad(&self) -> (DVec3, DVec3) {
        each!(self, g => g.trigger_pad())
    }
    fn frame(&self) -> &FrameSpec {
        each!(self, g => g.frame())
    }
    fn cartridge(&self) -> &Cartridge {
        each!(self, g => g.cartridge())
    }
    fn part_pose(&self, part: Part) -> Option<(DVec3, DQuat)> {
        each!(self, g => g.part_pose(part))
    }
    fn cartridges(&self) -> Vec<(Round, DVec3, DQuat)> {
        each!(self, g => g.cartridges())
    }
    fn springs(&self) -> Vec<f64> {
        each!(self, g => Mechanism::springs(g))
    }
    fn hammer(&self) -> (f64, f64) {
        each!(self, g => g.hammer())
    }
    fn pressure(&self) -> f64 {
        each!(self, g => g.pressure())
    }
    fn bullet(&self) -> Option<DVec3> {
        each!(self, g => g.bullet())
    }
    fn muzzle(&self) -> (DVec3, DVec3) {
        each!(self, g => g.muzzle())
    }
    fn worked(&self) -> (f64, f64) {
        each!(self, g => g.worked())
    }
    fn well(&self) -> Option<&MagazineSpec> {
        each!(self, g => g.well())
    }
    fn has_magazine(&self) -> bool {
        each!(self, g => Mechanism::has_magazine(g))
    }
    fn offer(&mut self, mag: AnyMagazine, pos: DVec3, rot: DQuat, vel: DVec3) -> Result<(), AnyMagazine> {
        each!(self, g => g.offer(mag, pos, rot, vel))
    }
}

/// A detachable magazine of any gun, with the design it was made to.
#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum AnyMagazine {
    Pistol(Magazine, Arc<Spec>),
    Carbine(CarbineMagazine, Arc<CarbineSpec>),
}

macro_rules! every {
    ($me:expr, $m:ident, $s:ident => $e:expr) => {
        match $me {
            AnyMagazine::Pistol($m, $s) => $e,
            AnyMagazine::Carbine($m, $s) => $e,
        }
    };
}

/// Its own axes have their origin at `magazine.origin` of the spec.
impl AnyMagazine {
    /// Name of the gun it belongs to.
    pub fn id(&self) -> &'static str {
        match self {
            AnyMagazine::Pistol(..) => "pistol",
            AnyMagazine::Carbine(..) => "carbine",
        }
    }

    pub fn count(&self) -> usize {
        every!(self, m, _s => m.count())
    }

    pub fn design(&self) -> &MagazineSpec {
        every!(self, _m, s => &s.magazine)
    }

    pub fn cartridge(&self) -> &Cartridge {
        every!(self, _m, s => &s.cartridge)
    }

    pub fn mass_props(&self) -> MassProps {
        every!(self, m, s => m.mass_props(s))
    }

    pub fn rounds(&self) -> Vec<(Round, DVec3, DQuat)> {
        every!(self, m, s => m.rounds(s).collect())
    }

    pub fn follower_pose(&self) -> (DVec3, DQuat) {
        every!(self, m, s => m.follower_pose(s))
    }

    /// Compression 0 to 1 of its spring.
    pub fn spring(&self) -> f64 {
        every!(self, m, s => m.spring(s))
    }
}
