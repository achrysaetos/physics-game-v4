//! Things that make sound. Every voice writes pressure at one metre into its emitter.

mod body;
mod breath;
mod burst;
mod clink;
mod crackle;
mod grains;
mod ground;
mod knocks;
mod panel;
mod press;
mod shock;
mod whine;

pub use body::*;
pub use breath::*;
pub use burst::*;
pub use clink::*;
pub use crackle::*;
pub use grains::*;
pub use ground::*;
pub use knocks::*;
pub use panel::*;
pub use press::*;
pub use shock::*;
pub use whine::*;

pub const GAMMA: f32 = 0.435;
/// Loudness law: a source of `pa` pascal at one metre is drawn at K pa^GAMMA of full scale, so
/// a breath and a rifle fit one output while each waveform stays linear.
pub fn law(pa: f32) -> f32 {
    const K: f32 = 0.25;
    K * pa.max(1e-5).powf(GAMMA - 1.0)
}
