//! The shop, with or without places beside it, and people in it, set up from the files of the repo. For tests and examples.
use crate::math::*;
use crate::person::{self, Brain, PersonDef};
use crate::play;
use crate::scene::{self, Room};
use crate::world::*;
use std::sync::Arc;

/// Someone on the stage. `file` is one of spec/people.
#[derive(Clone, Debug)]
pub struct Part { pub file: String, pub at: V3, pub yaw: f64, /** Moved by the learned body. */ pub taught: bool, pub soft: bool, /** Rounds, and which gun. */ pub armed: Option<(usize, usize)>, /** The hidden help with balance that only the player gets. */ pub steady: bool }

impl Part {
    pub fn new(file: &str, at: V3, yaw: f64) -> Part { Part { file: file.into(), at, yaw, taught: true, soft: false, armed: None, steady: false } }
    /// The player's own shooter with a full pistol.
    pub fn player(at: V3, yaw: f64) -> Part { Part { armed: Some((15, 0)), steady: true, ..Part::new("shooter", at, yaw) } }
}

pub fn read(p: &str) -> Vec<u8> { std::fs::read(format!("{}/../{p}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("{p}: {e}")) }

/// An empty world with everything `areas` hold. No area is the shop alone.
pub fn place(areas: &[&str]) -> World { build(&Room::with(areas)) }

pub fn build(room: &Room) -> World {
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    scene::load(&mut w, room);
    w
}

/// The game's own cast: the shooter armed, and four others.
pub fn cast(room: &Room) -> Vec<Part> {
    let s = room.spawns.as_ref().expect("a room with spawns");
    let at = |s: &scene::Spawn| v3(s.pos[0], s.pos[1], s.pos[2]);
    std::iter::once(Part { soft: true, ..Part::player(at(&s.shooter), s.shooter.yaw) }).chain(s.people.iter().take(4).enumerate().map(|(i, s)| Part { soft: true, ..Part::new(&format!("p0{}", i + 1), at(s), s.yaw) })).collect()
}

pub fn enter(w: &mut World, parts: &[Part]) -> Vec<usize> {
    let brain = Brain::read(&read("web/public/assets/brain.bin")).expect("brain.bin");
    parts.iter().map(|p| {
        let d: PersonDef = serde_json::from_slice(&read(&format!("spec/people/{}.json", p.file))).unwrap();
        let i = person::spawn(w, Arc::new(d), p.at, p.yaw);
        if p.taught { w.people[i].set_brain(Some(brain.clone())); }
        if p.soft { crate::soft::dress(w, i, &read(&format!("web/public/assets/people/soft/{}.cage", p.file))); }
        if let Some((n, kind)) = p.armed { play::arm(w, i, n, kind); }
        if p.steady { w.people[i].steady = Some(Default::default()); }
        i
    }).collect()
}

/// Lay gun `g` down on whatever is under `at`, on its left side (1) or its right (-1).
pub fn lay(w: &mut World, g: usize, at: V3, yaw: f64, side: f64) {
    let (b, y) = (w.guns[g].body, w.under(at + V3::Y, 2.0).unwrap_or(at.y));
    let q = rot_y(yaw) * qexp(V3::Z * (0.5 * PI * side));
    let com = w.bodies[b as usize].com;
    w.wake(b);
    let k = &mut w.kin[b as usize];
    (k.q, k.rot, k.x, k.v, k.w) = (q, M3::from_quat(q), v3(at.x, y + 0.03, at.z) + q * com, V3::ZERO, V3::ZERO);
}

pub fn run(w: &mut World, secs: f64) { for _ in 0..(secs / w.rates.h).round() as u64 { w.step(); } }

/// How a walk went: where and when they fell if they did, whether they got there, and how long it took.
#[derive(Clone, Copy, Debug)]
pub struct Trip { pub fell: Option<(f64, V3)>, pub there: bool, pub secs: f64 }

/// Somebody walks from point to point at `speed`, looking `aside` radians from the way they go, for no longer than `secs`.
pub fn walk(w: &mut World, who: usize, path: &[[f64; 2]], speed: f64, aside: f64, secs: f64) -> Trip {
    let (n, mut k, mut t) = ((0.05 / w.rates.h).round() as u64, 0, 0.0);
    while t < secs {
        let p = &w.people[who];
        let (c, hips) = (p.com(w).0, w.origin(p.seg[person::PELVIS]));
        if w.under(hips, 3.0).is_none_or(|g| hips.y - g < 0.32 * p.leg) { return Trip { fell: Some((t, c)), there: false, secs: t }; }
        while k < path.len() && (path[k][0] - c.x).hypot(path[k][1] - c.z) < 0.25 + 0.25 * speed { k += 1; }
        let Some(to) = path.get(k) else { return Trip { fell: None, there: true, secs: t } };
        let (x, z) = (to[0] - c.x, to[1] - c.z);
        let l = x.hypot(z);
        let heading = libm::atan2(x, z) + aside;
        w.people[who].cmd = person::Command { vel: [x / l * speed, z / l * speed], heading, ..w.people[who].cmd };
        // The player faces what he points at.
        if let Some(s) = &mut w.people[who].shooter { s.order.target = c + v3(sin(heading), 0.05, cos(heading)) * 6.0; }
        for _ in 0..n { w.step(); }
        t += 0.05;
    }
    Trip { fell: None, there: false, secs }
}

/// How people came to lie: metres and seconds.
#[derive(Clone, Debug, Default)]
pub struct Rest { /** Deepest overlap with anything on the way, and with what. */ pub deep: f64, pub into: String, /** The same at the end. */ pub lies: f64, /** When the last part last moved. */ pub still: f64, /** How far anything crept in the second after. */ pub creep: f64, /** Highest any part ever got, and its greatest speed. */ pub high: f64, pub fast: f64, /** A part with its middle inside something fixed, when that first was. */ pub inside: Option<(usize, f64)> }

/// Let it happen for `secs` and a second more, and look.
pub fn settle(w: &mut World, people: &[usize], secs: f64) -> Rest {
    let (mut r, ms) = (Rest { high: f64::NEG_INFINITY, ..Rest::default() }, (1e-3 / w.rates.h).round() as u64);
    let segs: Vec<u32> = people.iter().flat_map(|&p| w.people[p].seg.to_vec()).collect();
    let part = |w: &World, b: u32| matches!(w.bodies[b as usize].tag, crate::body::Tag::Segment { .. });
    for t in 0..(secs * 1e3) as u64 {
        for _ in 0..ms { w.step(); }
        r.lies = 0.0;
        for p in w.pairs.iter().filter(|p| part(w, p.a) || part(w, p.b)) { for q in &p.pts {
            r.lies = r.lies.max(-q.sep);
            // Arms that hang straight down at the start first have to find their way off the ribs.
            if t > 200 && -q.sep > r.deep { (r.deep, r.into) = (-q.sep, format!("{:?} {:?} at {t} ms", w.bodies[p.a as usize].tag, w.bodies[p.b as usize].tag)); }
        } }
        for (k, &b) in segs.iter().enumerate() {
            let k3 = &w.kin[b as usize];
            let v = k3.v.length();
            if v > 0.03 { r.still = t as f64 * 1e-3; }
            if t > 200 { r.fast = r.fast.max(v); }
            r.high = r.high.max(k3.x.y);
            if t > 200 && t % 20 == 0 && r.inside.is_none() && w.filled(k3.x, 0.012) { r.inside = Some((k % person::SEGS, t as f64 * 1e-3)); }
        }
    }
    let was: Vec<V3> = segs.iter().map(|&b| w.kin[b as usize].x).collect();
    run(w, 1.0);
    r.creep = segs.iter().zip(&was).map(|(&b, x)| (w.kin[b as usize].x - *x).length()).fold(0.0, f64::max);
    r
}
