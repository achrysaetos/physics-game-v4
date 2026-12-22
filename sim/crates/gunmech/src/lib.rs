//! Mechanism of the 9 mm pistol. Every part is a body with mass, springs, friction and
//! contact, stepped at 48 kHz inside the world's 1/6000 s base step.

mod action;
mod cart;
mod events;
mod feed;
mod flight;
mod json;
mod magazine;
mod pistol;
pub mod rig;
mod shot;
mod spec;

pub use cart::Round;
pub use events::{Event, Hit, Part};
pub use json::Json;
pub use magazine::{Magazine, MassProps};
pub use pistol::{Inputs, Loose, Output, Pistol, DT, SUBSTEPS};
pub use shot::Muzzle;
pub use spec::{Spec, PISTOL_JSON};
