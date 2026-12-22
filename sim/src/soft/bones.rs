//! Where every bone the skin hangs on is now. The same rules as `Skeletons` in web/src/render/people.ts.
use super::cage::*;
use super::lanes::Frame;
use crate::math::*;
use crate::person::{Person, HAND_L, HAND_R, HEAD, SEGS};
use crate::world::World;

pub const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];
/// Parent, child, and the segment the roll axis points at, or none for a bend.
const HELPERS: [(usize, usize, Option<usize>); 8] = [
    (6, 7, Some(8)), (7, 8, Some(9)), (0, 14, Some(15)), (14, 15, None),
    (10, 11, Some(12)), (11, 12, Some(13)), (0, 18, Some(19)), (18, 19, None),
];

pub struct Skeleton { pub frames: Vec<Frame>, pub turns: [Q; SEGS] }

impl Skeleton {
    /// Without `fingers` those stay where the hand would take them.
    pub fn of(p: &Person, w: &World, fingers: bool) -> Skeleton {
        let d = &*p.def;
        let mut frames = Vec::with_capacity(BONES);
        let turns: [Q; SEGS] = std::array::from_fn(|s| w.kin[p.seg[s] as usize].q);
        let at: [V3; SEGS] = std::array::from_fn(|s| w.origin(p.seg[s]));
        let put = |q: Q, at: V3, rest: V3| Frame::new(q, at - q * rest);
        for s in 0..SEGS { frames.push(put(turns[s], at[s], d.joint(s))); }
        if !fingers { for hand in [HAND_L, HAND_R] { for _ in 0..15 { frames.push(frames[hand]); } } }
        let bends = if fingers { p.fingers() } else { Default::default() };
        for (side, hand) in [("l", HAND_L), ("r", HAND_R)].into_iter().filter(|_| fingers) {
            for (f, name) in FINGERS.iter().enumerate() {
                let (Some(j), axis) = (d.fingers.get(side).and_then(|h| h.get(*name)), d.finger_axes.get(side).and_then(|h| h.get(*name)).map_or(V3::Z, |a| arr(*a))) else {
                    for _ in 0..3 { frames.push(frames[hand]); }
                    continue;
                };
                let bend = &bends[(hand == HAND_R) as usize][f];
                let aside = qexp((arr(j[1]) - arr(j[0])).cross(axis).normalize() * bend[3]);
                let (mut q, mut o, mut from) = (turns[hand], at[hand], d.joint(hand));
                for k in 0..3 {
                    let joint = arr(j[k]);
                    o += q * (joint - from);
                    if k == 0 { q *= aside; }
                    q *= Q::from_axis_angle(axis, bend[k]);
                    frames.push(put(q, o, joint));
                    from = joint;
                }
            }
        }
        for _ in 0..2 { frames.push(frames[HEAD]); }
        for (parent, child, toward) in HELPERS {
            let rel = turns[parent].conjugate() * turns[child];
            let (mut base, mut roll) = (turns[parent], rel);
            if let Some(t) = toward {
                let a = (d.joint(t) - d.joint(child)).normalize();
                let along = a.dot(v3(rel.x, rel.y, rel.z));
                roll = Q::from_xyzw(a.x * along, a.y * along, a.z * along, rel.w).normalize();
                if roll.w < 0.0 { roll = -roll; }
                base = base * rel * roll.conjugate();
            }
            let half = if roll.w < 0.0 { -roll } else { roll };
            let half = Q::from_xyzw(half.x, half.y, half.z, half.w + 1.0).normalize();
            frames.push(put(base * half, at[child], d.joint(child)));
        }
        Skeleton { frames, turns }
    }
}

/// Weights of the targets on the left half of a garment, then on the right.
pub fn fold_weights(drive: &Hinges, turns: &[Q; SEGS]) -> [[f32; TARGETS]; 2] {
    let mut out = [[0.0; TARGETS]; 2];
    for half in 0..2 {
        let flip = if half == 1 { -1.0 } else { 1.0 };
        let relative = |pair: &[[usize; 2]; 2], rest: [f64; 3]| {
            let v = turns[pair[half][0]].conjugate() * (turns[pair[half][1]] * v3(rest[0] * flip, rest[1], rest[2]));
            v3(v.x * flip, v.y, v.z)
        };
        for (pair, h) in &drive.hinge {
            let d = relative(pair, h.rest);
            out[half][h.target] = (atan2(d.dot(arr(h.toward)), d.dot(arr(h.rest))) / h.full).clamp(0.0, 1.15) as f32;
        }
        let Some((pair, r)) = &drive.reach else { continue };
        let d = relative(pair, r.keys[0]);
        let near: Vec<f64> = r.keys.iter().map(|k| exp(r.sharp * (d.dot(arr(*k)) - 1.0))).collect();
        for (t, m) in r.targets.iter().zip(&r.mix) { out[half][*t] = m.iter().zip(&near).map(|(m, n)| m * n).sum::<f64>().clamp(0.0, 1.1) as f32; }
    }
    out
}
