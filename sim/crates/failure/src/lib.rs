#![doc = include_str!("../README.md")]
pub mod body;
pub mod bullet;
pub mod damage;
pub mod drag;
pub mod geom;
pub mod glass;
pub mod hit;
pub mod m;
pub mod material;
pub mod penetrate;
pub mod rng;

pub use bullet::{Air, Bullet, Kind, Segment};
pub use damage::{Edge, Face, Geometry, Grain, GrainKind, Piece, Scar};
pub use geom::{Convex, Frame, Layer, Mesh};
pub use hit::{hit, Bond, Cell, Exit, Hit, Ledger, Outcome, Response, Wrap};
pub use material::{Material, MATERIALS};
pub use rng::Rng;
