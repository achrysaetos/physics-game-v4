//! Where every bone the skin hangs on is now. The same rules as `Skeletons` in web/src/render/people.ts.
use super::cage::*;
use super::lanes::Frame;
use crate::math::*;
use crate::person::{Person, PersonDef, HAND_L, HAND_R, HEAD, SEGS};
use crate::world::World;

pub const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];
/// Parent, child, and the segment the roll axis points at, or none for a bend.
const HELPERS: [(usize, usize, Option<usize>); 8] = [
    (6, 7, Some(8)), (7, 8, Some(9)), (0, 14, Some(15)), (14, 15, None),
    (10, 11, Some(12)), (11, 12, Some(13)), (0, 18, Some(19)), (18, 19, None),
];

/// What `Skeleton::of` has to know of a person at rest, looked up once.
pub struct Joints {
    at: [V3; SEGS],
    /// Of each finger that is there, from the left thumb to the right little one: its joints, the axis it bends about and the one it is swung aside about.
    fingers: [Option<([V3; 3], V3, V3)>; 10],
    /// The axes the helpers roll about.
    roll: [Option<V3>; 8],
}

impl Joints {
    pub fn of(d: &PersonDef) -> Joints {
        Joints {
            at: std::array::from_fn(|s| d.joint(s)),
            fingers: std::array::from_fn(|k| {
                let (side, name) = (["l", "r"][k / 5], FINGERS[k % 5]);
                let j = d.fingers.get(side)?.get(name)?.map(arr);
                let axis = d.finger_axes.get(side).and_then(|h| h.get(name)).map_or(V3::Z, |a| arr(*a));
                Some(([j[0], j[1], j[2]], axis, (j[1] - j[0]).cross(axis).normalize()))
            }),
            roll: HELPERS.map(|(_, child, toward)| toward.map(|t| (d.joint(t) - d.joint(child)).normalize())),
        }
    }
}

pub struct Skeleton { pub frames: Vec<Frame>, pub turns: [Q; SEGS] }

impl Skeleton {
    /// Without `fingers` those stay where the hand would take them.
    pub fn of(d: &Joints, p: &Person, w: &World, fingers: bool) -> Skeleton {
        let mut frames = Vec::with_capacity(BONES);
        let now = p.seg.map(|b| w.shown(b));
        let (at, turns) = (now.map(|x| x.0), now.map(|x| x.1));
        let put = |q: Q, at: V3, rest: V3| Frame::new(q, at - q * rest);
        for s in 0..SEGS { frames.push(put(turns[s], at[s], d.at[s])); }
        if !fingers { for hand in [HAND_L, HAND_R] { for _ in 0..15 { frames.push(frames[hand]); } } }
        let bends = if fingers { p.fingers() } else { Default::default() };
        for (side, hand) in [HAND_L, HAND_R].into_iter().enumerate().filter(|_| fingers) {
            for f in 0..5 {
                let Some((joints, axis, aside)) = d.fingers[5 * side + f] else {
                    for _ in 0..3 { frames.push(frames[hand]); }
                    continue;
                };
                let bend = &bends[side][f];
                let aside = qexp(aside * bend[3]);
                let (mut q, mut o, mut from) = (turns[hand], at[hand], d.at[hand]);
                for (k, joint) in joints.into_iter().enumerate() {
                    o += q * (joint - from);
                    if k == 0 { q *= aside; }
                    q *= Q::from_axis_angle(axis, bend[k]);
                    frames.push(put(q, o, joint));
                    from = joint;
                }
            }
        }
        for _ in 0..2 { frames.push(frames[HEAD]); }
        for ((parent, child, _), roll_axis) in HELPERS.into_iter().zip(d.roll) {
            let rel = turns[parent].conjugate() * turns[child];
            let (mut base, mut roll) = (turns[parent], rel);
            if let Some(a) = roll_axis {
                let along = a.dot(v3(rel.x, rel.y, rel.z));
                roll = Q::from_xyzw(a.x * along, a.y * along, a.z * along, rel.w).normalize();
                if roll.w < 0.0 { roll = -roll; }
                base = base * rel * roll.conjugate();
            }
            let half = if roll.w < 0.0 { -roll } else { roll };
            let half = Q::from_xyzw(half.x, half.y, half.z, half.w + 1.0).normalize();
            frames.push(put(base * half, at[child], d.at[child]));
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
