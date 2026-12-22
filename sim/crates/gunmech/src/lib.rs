//! Mechanisms of the three guns. Every part is a body with mass, springs, friction and
//! contact, stepped at 48 kHz inside the world's 1/6000 s base step.

mod action;
mod carbine;
mod cart;
mod core;
mod events;
mod feed;
mod flight;
mod guns;
mod json;
mod magazine;
mod pistol;
pub mod rig;
mod shot;
mod shotgun;
mod spec;
mod walls;

pub use carbine::{Carbine, CarbineMagazine, CarbineSpec, CARBINE_JSON};
pub use cart::Round;
pub use events::{Event, Hit, Part};
pub use guns::{AnyGun, AnyMagazine, Mechanism, JSON};
pub use json::Json;
pub use magazine::{Magazine, MassProps};
pub use core::{Inputs, Loose, Output, DT, SUBSTEPS};
pub use pistol::Pistol;
pub use shot::Muzzle;
pub use shotgun::{Shotgun, ShotgunSpec, SHOTGUN_JSON};
pub use spec::{Cartridge, FrameSpec, MagazineSpec, Spec, Trigger, PISTOL_JSON};
