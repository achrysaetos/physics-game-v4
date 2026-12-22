//! What a person's nervous system knows: delayed body senses plus undelayed intent and self-knowledge.
use super::*;

const DELAYED_FIXED: usize = 16 + 8 + 18;
const INNER_FIXED: usize = 7 + JOINTS + 4 + 10;

pub fn obs_len(acts: usize) -> usize { DELAYED_FIXED + 2 * acts + INNER_FIXED + acts }

pub struct Frame { pub q: Q, pub yaw: f64, pub o: V3 }

pub fn heading(p: &Person, w: &World) -> Frame {
    let yaw = yaw_of(w.kin[p.seg[PELVIS] as usize].q);
    Frame { q: Q::from_rotation_y(-yaw), yaw, o: w.origin(p.seg[PELVIS]) }
}

/// Floor height under the body; flat for now, stairs and landings come from a ray when the room is loaded.
pub fn ground(_p: &Person, _w: &World) -> f64 { 0.0 }

fn put(o: &mut Vec<f32>, v: V3, s: f64) { for x in [v.x, v.y, v.z] { o.push((x * s) as f32); } }

pub fn body_senses(p: &Person, w: &World) -> Vec<f32> {
    let f = heading(p, w);
    let mut o = Vec::with_capacity(256);
    let k = |s: usize| &w.kin[p.seg[s] as usize];
    let pel = k(PELVIS);
    o.push((((f.o.y - ground(p, w)) / p.leg - 1.0) * 2.0) as f32);
    put(&mut o, f.q * (pel.q * V3::Y), 1.0);
    put(&mut o, f.q * w.point_vel(p.seg[PELVIS], f.o), 0.5);
    put(&mut o, f.q * pel.w, 0.25);
    put(&mut o, f.q * (k(CHEST).q * V3::Y), 1.0);
    put(&mut o, f.q * (k(HEAD).q * V3::Y), 1.0);
    for &(j, a) in &p.act { o.push(w.joints[p.joint[j] as usize].c[a] as f32); }
    for &(j, a) in &p.act { o.push((w.joints[p.joint[j] as usize].cdot[a] * 0.1) as f32); }
    for s in [FOOT_L, TOES_L, FOOT_R, TOES_R, HAND_L, HAND_R, 15, 19] { o.push(p.load[s].min(3.0) as f32); }
    for s in [FOOT_L, TOES_L, FOOT_R, TOES_R, HAND_L, HAND_R] {
        put(&mut o, f.q * (w.origin(p.seg[s]) - f.o), 1.0 / p.leg);
    }
    o
}

pub fn inner_senses(p: &Person, w: &World, o: &mut Vec<f32>) {
    let f = heading(p, w);
    let v = f.q * v3(p.cmd.vel[0], 0.0, p.cmd.vel[1]);
    o.push(v.x as f32);
    o.push(v.z as f32);
    let e = p.cmd.heading - f.yaw;
    o.push(sin(e) as f32);
    o.push(cos(e) as f32);
    o.push(p.cmd.crouch as f32);
    let moving = p.cmd.vel[0].abs() + p.cmd.vel[1].abs() > 0.05;
    let d = if moving { V3::ZERO } else { f.q * v3(p.cmd.anchor[0] - f.o.x, 0.0, p.cmd.anchor[1] - f.o.z) };
    let d = if d.length() > 0.6 { d * (0.6 / d.length()) } else { d };
    o.push(d.x as f32 * 2.0);
    o.push(d.z as f32 * 2.0);
    for m in &p.muscles { o.push(((m.cap_neg + m.cap_pos).element_sum() / 6.0) as f32); }
    o.push(((p.def.height - 1.72) * 5.0) as f32);
    o.push(((p.def.mass / (p.def.height * p.def.height) - 24.0) * 0.15) as f32);
    o.push(p.vigor as f32);
    o.push(p.tone as f32);
    for x in p.balance.senses(p, w) { o.push(x as f32); }
    for (i, &(j, k)) in p.act.iter().enumerate() { o.push(((p.muscles[j].lag[k] - p.rest_c[i]) / p.scale[i]) as f32); }
}
