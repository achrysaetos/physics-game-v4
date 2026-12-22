//! A light thing caught between a body and the floor. In one step a contact can hand on no more push than the thing's own mass takes
//! up, so 80 kg would sink straight through a mug or a cardboard box. While it is caught, and only then, it counts as heavy as the push
//! needs. It stands still between the two, so nobody sees the borrowed weight move.
use crate::body::Tag;
use crate::math::*;
use crate::world::World;

/// Borrowed mass for each newton of pinch, and the most, kg.
const PER_NEWTON: f64 = 0.012;
const MOST: f64 = 5.0;
/// Things lighter than this are too small to hold anybody up: flesh closes round a screw.
const LEAST: f64 = 0.03;

#[derive(Clone, Copy, Debug)]
pub struct Pinch { pub body: u32, pub mass: f64 }

/// Runs before contacts are looked for, on the loads of the last step.
pub fn step(w: &mut World) {
    let h = w.rates.h;
    let light = |w: &World, b: u32| b != 0 && w.bodies[b as usize].m > LEAST && w.bodies[b as usize].m < 0.5 * MOST && matches!(w.bodies[b as usize].tag, Tag::Prop(_));
    // What presses on each light thing that something heavy leans on, along the way it leans.
    let mut held: Vec<(u32, V3, f64)> = vec![];
    for p in &w.pairs {
        let load = p.load() / h;
        if load < 20.0 { continue; }
        for (me, other, n) in [(p.a, p.b, -p.n), (p.b, p.a, p.n)] {
            if other == 0 || !light(w, me) { continue; }
            let m = &w.bodies[me as usize];
            if w.bodies[other as usize].m < 5.0 * m.m || load < 3.0 * m.m * -w.gravity.y { continue; }
            match held.iter_mut().find(|x| x.0 == me) { Some(x) => x.1 += n * load, None => held.push((me, n * load, 0.0)) }
        }
    }
    if held.is_empty() && w.pinched.is_empty() { return; }
    for p in &w.pairs {
        let load = p.load() / h;
        if load <= 0.0 { continue; }
        for (me, n) in [(p.a, -p.n), (p.b, p.n)] {
            if let Some(x) = held.iter_mut().find(|x| x.0 == me) { x.2 += (-n.dot(x.1.normalize_or_zero())).max(0.0) * load; }
        }
    }
    let mut now = std::mem::take(&mut w.pinched);
    for (b, push, back) in &held { if push.length().min(*back) > 10.0 && !now.iter().any(|p| p.body == *b) { now.push(Pinch { body: *b, mass: w.bodies[*b as usize].m }); } }
    now.sort_by_key(|p| p.body);
    now.retain_mut(|p| {
        let bd = &w.bodies[p.body as usize];
        // Asleep it stands like a rock anyway, and wakes with its own weight.
        if !bd.awake { w.bodies[p.body as usize].inv_inertia = bd.inertia.inverse(); return false; }
        let push = held.iter().find(|x| x.0 == p.body).map_or(0.0, |x| x.1.length().min(x.2));
        let to = (push * PER_NEWTON).clamp(bd.m, MOST);
        p.mass = if to > p.mass { to } else { (p.mass * 0.96).max(to) };
        let more = p.mass / bd.m;
        let inv = bd.inertia.inverse() * (1.0 / more);
        w.bodies[p.body as usize].inv_inertia = inv;
        let k = &mut w.kin[p.body as usize];
        k.im = 1.0 / p.mass;
        k.ii = k.rot * inv * k.rot.transpose();
        more > 1.0 || push > 0.0
    });
    w.pinched = now;
}
