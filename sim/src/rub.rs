//! What bodies leave where they land and slide: dust wiped off the floor, scuffs on plaster, and the dust they throw up.
//! It only reads the contacts the solver found. How much dust lies where, and how much of it rises, are from
//! docs/room-evidence.md.
use crate::body::*;
use crate::damage::Mark;
use crate::math::*;
use crate::person::{FOOT_L, FOOT_R, TOES_L, TOES_R};
use crate::specks::place;
use crate::world::*;

pub const MARK_RUB: u32 = 8;
/// Base steps between two looks at what slides.
const EVERY: u64 = 30;
const MOST: usize = 1400;

/// What is rubbed, which decides how the mark looks: the number before the point of `Mark::seed`, and 4 more where something was only pressed on.
#[derive(Clone, Copy, PartialEq)]
enum Face { Dusty = 0, Plaster = 1, Wood = 2 }

#[derive(Clone, Default)]
pub struct Rub { ways: Vec<Way>, seed: u64 }

/// How one body slides over one thing.
#[derive(Clone, Copy)]
struct Way { body: u32, on: u32, last: V3, seen: u64 }

/// The face, and how much loose dust on it hides, m2 per m2.
fn face(w: &World, mat: u16, n: V3) -> Option<(Face, f64)> {
    let flat = n.y > 0.7;
    match w.mats[mat as usize].id.as_str() {
        "concrete" => Some((Face::Dusty, if flat { 1.0 } else { 0.1 })),
        "plaster" | "drywall" => Some((Face::Plaster, 0.15)),
        "brick" => Some((Face::Plaster, 0.3)),
        "pine" | "plywood" => Some((Face::Wood, if flat { 0.35 } else { 0.05 })),
        _ => None,
    }
}

pub fn step(w: &mut World) {
    let slide = w.tick % EVERY == 0;
    if w.knocks.is_empty() && !slide { return; }
    let mut r = std::mem::take(&mut w.rub);
    let mut rng = Rng::new(r.seed);
    for k in std::mem::take(&mut w.knocks) {
        r.land(w, &k, &mut rng);
        w.knocks.push(k);
    }
    if slide { r.slide(w, &mut rng); }
    r.seed = rng.next();
    w.rub = r;
}

/// Which of two touching bodies rubs on the other: the one that moves, on the room or on something heavy.
fn pick(w: &World, a: u32, b: u32) -> Option<(bool, u32, u32)> {
    let holds = |b: u32| b == 0 || matches!(w.bodies[b as usize].tag, Tag::Prop(_)) && w.bodies[b as usize].m > 20.0;
    let rubs = |b: u32| b != 0 && w.bodies[b as usize].m > 0.03 && !holds(b);
    if holds(a) && rubs(b) { Some((true, b, a)) } else if holds(b) && rubs(a) { Some((false, a, b)) } else { None }
}

/// Half the width of the place where a body part presses on something flat: flesh gives way the more the harder it is pressed.
fn broad(w: &World, body: u32, load: f64) -> f64 {
    let b = &w.bodies[body as usize];
    let soft = if let Tag::Segment { .. } = b.tag { 1.0 } else { 0.45 };
    soft * (0.045 * libm::cbrt(b.m)).min(0.13) * libm::cbrt(load / 120.0).clamp(0.35, 1.2)
}

impl Rub {
    fn land(&mut self, w: &mut World, k: &Knock, rng: &mut Rng) {
        let Some((first, body, on)) = pick(w, k.a, k.b) else { return };
        let (n, mat) = if first { (k.n, k.ma) } else { (-k.n, k.mb) };
        let Some((what, dust)) = face(w, mat, n) else { return };
        let wide = broad(w, body, 90.0 * k.v * k.v);
        let area = 0.18 * dust * PI * wide * wide * (k.v / 1.5).powi(2).min(3.0);
        if area > 3e-5 {
            // The air under it is squeezed out on all sides and takes the dust along.
            let (x, y) = tangents(n);
            let turn = rng.range(0.0, 2.0 * PI);
            for i in 0..5 {
                let (s, c) = libm::sincos(turn + i as f64 * 2.0 * PI / 5.0);
                let out = x * c + y * s;
                w.gas.lift(w.tick, k.pos + out * wide * 0.8 + n * 0.004, n, out * (1.3 * k.v).min(4.0) * rng.range(0.5, 1.1), 0.7 * wide, area / 5.0, mat, 2);
            }
        }
        if k.j > 2.0 { self.mark(w, what, true, on, k.pos, n, tangents(n).0, wide, (0.2 * k.v).min(0.6), rng); }
    }

    fn slide(&mut self, w: &mut World, rng: &mut Rng) {
        let h = w.rates.h;
        let mut found = vec![];
        for &i in &w.active {
            let p = &w.pairs[i as usize];
            if !p.touching { continue; }
            let Some((first, body, on)) = pick(w, p.a, p.b) else { continue };
            let load = p.load() / h;
            if load < 2.0 { continue; }
            let c = w.kin[p.a as usize].x + p.ca_r;
            let n = if first { p.n } else { -p.n };
            let v = w.point_vel(body, c) - w.point_vel(on, c);
            let v = v - n * v.dot(n);
            // Shoes that carry someone creep and twist all the time without rubbing.
            let walks = matches!(w.bodies[body as usize].tag, Tag::Segment { seg, .. } if [FOOT_L, FOOT_R, TOES_L, TOES_R].contains(&(seg as usize)));
            let flesh = matches!(w.bodies[body as usize].tag, Tag::Segment { .. });
            if v.length() < if walks { 0.3 } else if flesh { 0.06 } else { 0.15 } { continue; }
            found.push((body, on, if first { p.ma } else { p.mb }, c, n, v, load, (p.patch + 0.01).max(broad(w, body, load)).min(0.13)));
        }
        for (body, on, mat, c, n, v, load, wide) in found {
            let Some((what, dust)) = face(w, mat, n) else { continue };
            let i = self.ways.iter().position(|x| x.body == body && x.on == on).unwrap_or_else(|| { self.ways.push(Way { body, on, last: c + n, seen: 0 }); self.ways.len() - 1 });
            let q = &mut self.ways[i];
            q.seen = w.tick;
            let step = 0.55 * wide;
            if (c - q.last).length() < step { continue; }
            q.last = c;
            let hard = (load / (900.0 * wide)).clamp(0.15, 1.0);
            self.mark(w, what, false, on, c, n, v.normalize(), wide, hard, rng);
            let area = 0.05 * dust * step * 2.0 * wide * hard * (v.length() / 1.0).clamp(0.2, 2.5);
            if area > 1e-5 { w.gas.lift(w.tick, c + n * 0.004, n, v * 0.6, wide, area, mat, 1); }
        }
        let now = w.tick;
        self.ways.retain(|x| now - x.seen < 3000);
    }

    fn mark(&mut self, w: &mut World, what: Face, pressed: bool, on: u32, at: V3, n: V3, dir: V3, size: f64, depth: f64, rng: &mut Rng) {
        let (Some(body), pos, ln) = place(w, on, at, n) else { return };
        let t = if on == 0 { dir } else { w.kin[on as usize].q.inverse() * dir };
        let all = &mut w.damage.marks;
        // The same place rubbed again the same way only gets clearer.
        if let Some(m) = all.iter_mut().rev().filter(|m| m.kind == MARK_RUB && m.body == body && (m.seed >= 4.0) == pressed).take(300).find(|m| (m.pos - pos).length() < 0.35 * m.size && m.size > 0.7 * size && m.n.dot(ln) > 0.9 && m.t.dot(t).abs() > 0.8) {
            m.depth = 1.0 - (1.0 - m.depth) * (1.0 - 0.5 * depth);
            return;
        }
        if all.iter().filter(|m| m.kind == MARK_RUB).count() >= MOST { return; }
        all.push(Mark { kind: MARK_RUB, body, pos, n: ln, t, size, depth, seed: what as u32 as f64 + if pressed { 4.0 } else { 0.0 } + rng.range(0.0, 0.98) });
    }
}
