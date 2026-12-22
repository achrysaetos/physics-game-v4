//! The guns behind one interface.

use crate::carbine::{Carbine, CarbineMagazine, CarbineSpec, CARBINE_JSON};
use crate::cart::Round;
use crate::core::{Inputs, Output};
use crate::events::{Event, Part};
use crate::magazine::{Magazine, MassProps};
use crate::pistol::Pistol;
use crate::spec::{Cartridge, FrameSpec, MagazineSpec, Spec, Trigger, PISTOL_JSON};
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
    /// That part, or the bolt, is held back by its catch.
    fn locked_open(&self) -> bool;
    fn in_battery(&self) -> bool;
    /// The hammer is held back.
    fn is_cocked(&self) -> bool;
    /// The round in line with the chamber, if any.
    fn chambered(&self) -> Option<Round>;
    /// Shape of the magazine this gun takes, if it takes any.
    fn well(&self) -> Option<&MagazineSpec>;
    fn has_magazine(&self) -> bool;
    /// Rounds in the magazine.
    fn magazine_count(&self) -> usize;
    /// How far the magazine stands below its seat, its speed out, and whether the catch holds it.
    fn magazine_travel(&self) -> Option<(f64, f64, bool)>;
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
            fn locked_open(&self) -> bool {
                self.locked_open()
            }
            fn in_battery(&self) -> bool {
                self.in_battery()
            }
            fn is_cocked(&self) -> bool {
                self.is_cocked()
            }
            fn chambered(&self) -> Option<Round> {
                self.chambered()
            }
            fn well(&self) -> Option<&MagazineSpec> {
                Some(&self.spec.magazine)
            }
            fn has_magazine(&self) -> bool {
                self.has_magazine()
            }
            fn magazine_count(&self) -> usize {
                self.magazine_count()
            }
            fn magazine_travel(&self) -> Option<(f64, f64, bool)> {
                self.magazine_travel()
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
    /// Place of this gun among the kinds: 0 pistol, 1 carbine.
    pub fn kind(&self) -> usize {
        match self {
            AnyGun::Pistol(_) => 0,
            AnyGun::Carbine(_) => 1,
        }
    }

    /// Parts of a kind of gun in the order of its spec.
    pub fn parts_of(kind: usize) -> &'static [Part] {
        [Pistol::PARTS, Carbine::PARTS][kind]
    }

    pub fn json(&self) -> &'static str {
        JSON[self.kind()]
    }

    /// Loaded, cocked, a round in the chamber if there is one to spare.
    pub fn loaded(kind: usize, rounds: usize, seed: u64) -> AnyGun {
        let live = Round::live(0.7);
        match kind {
            0 => {
                let s = Arc::new(Spec::pistol());
                let g = Pistol::new(s.clone(), seed).with_magazine(Magazine::loaded(&s, rounds, seed)).with_hammer_cocked();
                if rounds > 0 { g.with_chambered(live) } else { g }.into()
            }
            _ => {
                let s = Arc::new(CarbineSpec::new());
                let g = Carbine::new(s.clone(), seed).with_magazine(CarbineMagazine::loaded(&s, rounds, seed)).with_hammer_cocked();
                if rounds > 0 { g.with_chambered(live) } else { g }.into()
            }
        }
    }
}

/// Specs of the guns in the order of their kinds.
pub const JSON: [&str; 2] = [PISTOL_JSON, CARBINE_JSON];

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
    fn locked_open(&self) -> bool {
        each!(self, g => Mechanism::locked_open(g))
    }
    fn in_battery(&self) -> bool {
        each!(self, g => g.in_battery())
    }
    fn is_cocked(&self) -> bool {
        each!(self, g => g.is_cocked())
    }
    fn chambered(&self) -> Option<Round> {
        each!(self, g => g.chambered())
    }
    fn well(&self) -> Option<&MagazineSpec> {
        each!(self, g => g.well())
    }
    fn has_magazine(&self) -> bool {
        each!(self, g => Mechanism::has_magazine(g))
    }
    fn magazine_count(&self) -> usize {
        each!(self, g => g.magazine_count())
    }
    fn magazine_travel(&self) -> Option<(f64, f64, bool)> {
        each!(self, g => g.magazine_travel())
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
    /// Kind of the gun it belongs to.
    pub fn kind(&self) -> usize {
        match self {
            AnyMagazine::Pistol(..) => 0,
            AnyMagazine::Carbine(..) => 1,
        }
    }

    /// `rounds` in a magazine for a gun of this kind.
    pub fn loaded(kind: usize, rounds: usize, seed: u64) -> AnyMagazine {
        match kind {
            0 => {
                let s = Arc::new(Spec::pistol());
                AnyMagazine::Pistol(Magazine::loaded(&s, rounds, seed), s)
            }
            _ => {
                let s = Arc::new(CarbineSpec::new());
                AnyMagazine::Carbine(CarbineMagazine::loaded(&s, rounds, seed), s)
            }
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

    /// Seat of its spring.
    pub fn spring_pose(&self) -> (DVec3, DQuat) {
        let m = self.design();
        (m.axis * m.spring_seat, DQuat::IDENTITY)
    }

    /// Compression 0 to 1 of its spring.
    pub fn spring(&self) -> f64 {
        every!(self, m, s => m.spring(s))
    }
}
