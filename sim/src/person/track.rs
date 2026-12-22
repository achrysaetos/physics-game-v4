//! Senses of the controller learned from tracked motion, and how its output becomes muscle targets.
//! Shared by the game and the sixteen-lane trainer so both feel exactly the same thing.
use super::def::*;
use crate::math::*;

pub const ACTS: usize = 47;
/// Muscle targets, then co-contraction of legs, trunk and arms.
pub const OUT: usize = ACTS + 3;
/// Felt with the nerve delay.
pub const FELT: usize = 1 + 6 * 3 + 6 + 2 * ACTS + 9 + 12;
/// Known without delay: what the muscles were last told, where activation has got to, strength left, build.
pub const KNOWN: usize = 2 * ACTS + JOINTS + 4;
pub const SELF: usize = FELT + KNOWN;
const JOINTS: usize = SEGS - 1;

/// One body at one instant, in world axes.
#[derive(Clone)]
pub struct Snap {
    pub o: [V3; SEGS],
    pub pelvis: Q,
    pub chest: Q,
    pub head: Q,
    pub v: V3,
    pub w: V3,
    pub com: V3,
    pub com_v: V3,
    pub c: [f32; ACTS],
    pub cdot: [f32; ACTS],
    /// Outside force on each segment over body weight.
    pub load: [f32; SEGS],
    pub floor: f64,
    pub leg: f64,
}

fn put(o: &mut [f32], n: &mut usize, v: V3, s: f64) { for x in [v.x, v.y, v.z] { o[*n] = (x * s) as f32; *n += 1; } }

/// Fills `o[..FELT]` in the body's own heading frame and returns that heading.
pub fn feel(s: &Snap, o: &mut [f32]) -> f64 {
    let yaw = yaw_of(s.pelvis);
    let r = rot_y(-yaw);
    let mut n = 0;
    o[n] = (((s.o[0].y - s.floor) / s.leg - 1.0) * 4.0) as f32;
    n += 1;
    put(o, &mut n, r * (s.pelvis * V3::Y), 1.0);
    put(o, &mut n, r * s.v, 0.7);
    put(o, &mut n, r * s.w, 0.3);
    put(o, &mut n, r * (s.chest * V3::Y), 1.0);
    put(o, &mut n, r * (s.chest * V3::Z), 1.0);
    put(o, &mut n, r * (s.head * V3::Y), 1.0);
    put(o, &mut n, r * (s.com - s.o[0]), 3.0);
    put(o, &mut n, r * s.com_v, 0.7);
    for x in s.c { o[n] = x; n += 1; }
    for x in s.cdot { o[n] = x * 0.1; n += 1; }
    for g in [FOOT_L, TOES_L, FOOT_R, TOES_R, HAND_L, HAND_R, 15, 19] { o[n] = s.load[g].min(3.0); n += 1; }
    o[n] = [0, 1, 2, 3, 4, 5].iter().map(|&g| s.load[g]).sum::<f32>().min(3.0);
    n += 1;
    for g in [FOOT_L, FOOT_R, HAND_L, HAND_R] { put(o, &mut n, r * (s.o[g] - s.o[0]), 1.0 / s.leg); }
    debug_assert_eq!(n, FELT);
    yaw
}

/// Fills `o[..KNOWN]`. `want` and `lag` are joint coordinates of the active axes.
pub fn known(want: &[f32], lag: &[f32], rest: &[f32], scale: &[f32], strength: &[f32], height: f32, mass: f32, vigor: f32, tone: f32, o: &mut [f32]) {
    for i in 0..ACTS {
        o[i] = (want[i] - rest[i]) / scale[i];
        o[ACTS + i] = (lag[i] - rest[i]) / scale[i];
    }
    let n = 2 * ACTS;
    o[n..n + JOINTS].copy_from_slice(&strength[..JOINTS]);
    let n = n + JOINTS;
    o[n] = (height - 1.72) * 5.0;
    o[n + 1] = (mass / (height * height) - 24.0) * 0.15;
    o[n + 2] = vigor;
    o[n + 3] = tone;
}

/// Co-contraction from the last three outputs.
pub fn brace(a: f32) -> f32 { (1.0 + 0.5 * a).clamp(0.35, 1.8) }
