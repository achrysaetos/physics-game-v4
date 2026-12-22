//! Everything too small to be a rigid body: crumbs, splinters, sparks, fibres, drops, and puffs of dust and
//! smoke. Solid specks fly in straight stretches between looked-up hits and lie still for ever after.
//! Puffs ride the air and thin out into the room's haze.
use crate::body::Tag;
use crate::damage::{Muzzle, PERSON_MARK};
use crate::math::*;
use crate::world::*;

pub const DUST: u32 = 0;
pub const CRUMB: u32 = 1;
pub const SPARK: u32 = 3;
pub const FIBRE: u32 = 4;
pub const BLOOD: u32 = 5;
pub const SMOKE: u32 = 6;
/// A bead of a smoke thread, see `wisps`.
pub const WISP: u32 = 7;
const MOST: usize = 24_000;

#[derive(Clone, Copy, Debug)]
pub struct Speck {
    pub kind: u32,
    pub mat: u16,
    pub pos: V3,
    pub vel: V3,
    pub size: f64,
    pub mass: f64,
    /// Optical depth through the middle of a puff.
    pub opacity: f64,
    pub heat: f64,
    pub seed: f64,
    /// Tick at which `pos` was true, and the next one at which something happens to it.
    born: u64,
    next: u64,
    /// Lying on this body, `pos` then being in its space. 0 is the room, u32::MAX is still flying.
    on: u32,
    hit: Option<(V3, u32)>,
}
const FLYING: u32 = u32::MAX;

impl Speck {
    pub fn new(kind: u32, mat: u16, pos: V3, vel: V3, size: f64, mass: f64, opacity: f64, heat: f64, seed: f64) -> Self {
        Speck { kind, mat, pos, vel, size, mass, opacity, heat, seed, born: 0, next: 0, on: FLYING, hit: None }
    }
    pub fn from_grain(g: &failure::Grain, rng: &mut failure::Rng) -> Self {
        Speck::new(g.kind as u32, g.material as u16, g.pos, g.vel, g.size, g.mass, g.opacity, g.heat, rng.f())
    }
    fn puff(&self) -> bool { self.kind == DUST || self.kind == SMOKE || (self.kind == BLOOD && self.size < 0.4e-3) }
    pub fn resting(&self) -> bool { self.on != FLYING }
    pub fn now(&self, w: &World) -> V3 {
        match self.on {
            FLYING => self.pos + self.vel * ((w.tick - self.born) as f64 * w.rates.h),
            0 => self.pos,
            b => w.origin(b) + w.kin[b as usize].q * self.pos,
        }
    }
}

#[derive(Clone, Default)]
pub struct Specks {
    pub all: Vec<Speck>,
    /// Indices of those still moving.
    moving: Vec<u32>,
    /// Places left by puffs that have thinned out.
    free: Vec<u32>,
}

impl Specks {
    pub fn add(&mut self, tick: u64, mut s: Speck) {
        s.born = tick;
        s.next = tick;
        let i = match self.free.pop() {
            Some(i) => { self.all[i as usize] = s; i }
            None if self.all.len() < MOST => { self.all.push(s); self.all.len() as u32 - 1 }
            None => return,
        };
        self.moving.push(i);
    }

    pub fn moving(&self) -> usize { self.moving.len() }

    pub fn live(&self) -> impl Iterator<Item = &Speck> { self.all.iter().filter(|s| s.size > 0.0) }

    pub fn step(&mut self, w: &mut World) {
        if self.moving.is_empty() { return; }
        let mut k = 0;
        while k < self.moving.len() {
            let i = self.moving[k] as usize;
            if self.all[i].next > w.tick { k += 1; continue; }
            let s = &mut self.all[i];
            let keep = if s.puff() { drift(s, w) } else { fall(s, w) };
            if keep { k += 1; continue; }
            if !s.resting() { s.size = 0.0; self.free.push(i as u32); }
            self.moving.swap_remove(k);
        }
    }
}

/// Weight, drag and bounces of a solid speck. False once it lies still.
fn fall(s: &mut Speck, w: &mut World) -> bool {
    let h = w.rates.h;
    let dt = (w.tick - s.born) as f64 * h;
    s.pos += s.vel * dt;
    s.born = w.tick;
    if s.kind == SPARK {
        s.heat *= exp(-dt / 0.16);
        if s.heat < 0.03 { return false; }
    }
    // Quadratic drag on a tumbling grain, solved implicitly so that light ones cannot overshoot.
    let wind = w.air.at(s.pos);
    let rel = s.vel - wind;
    let area = PI * s.size * s.size;
    let k = 0.6 * 1.1 * area / s.mass.max(1e-10) * if s.kind == FIBRE { 3.0 } else { 1.0 };
    s.vel = wind + rel / (1.0 + k * rel.length() * dt) + w.gravity * dt;
    if let Some((n, body)) = s.hit.take() {
        s.pos += n * s.size.min(0.5e-3);
        if s.kind == BLOOD { return splash(s, w, n, body); }
        let under = if body == 0 { V3::ZERO } else { w.point_vel(body, s.pos) };
        let v = s.vel - under;
        let vn = v.dot(n);
        let t = v - n * vn;
        let lively = match s.kind { SPARK => 0.45, CRUMB => 0.28, _ => 0.12 };
        let r = s.seed * 7.31 + s.pos.x * 911.0;
        let kick = tangents(n).0 * (0.25 * vn.abs() * sin(r * 40.0)) + tangents(n).1 * (0.25 * vn.abs() * sin(r * 71.0));
        s.vel = under + t * 0.62 + kick + n * (-vn * lively).max(0.0);
        s.seed = (s.seed * 1.618 + 0.137).fract();
        if n.y > 0.45 && vn.abs() < 0.45 && (s.vel - under).length() < 0.35 {
            s.on = body;
            if body == 0 && s.pos.y < 0.05 { s.pos.y += w.debris.litter.at(s.pos.x, s.pos.z); }
            if body != 0 { s.pos = w.kin[body as usize].q.inverse() * (s.pos - w.origin(body)); }
            s.vel = V3::ZERO;
            return false;
        }
    }
    plan(s, w);
    true
}

/// Look ahead along the next straight stretch.
fn plan(s: &mut Speck, w: &World) {
    let h = w.rates.h;
    let v = s.vel.length();
    let ticks = ((0.06 / v.max(0.1)).clamp(h, 0.016) / h).round().max(1.0);
    let d = s.vel * (ticks * h);
    let len = d.length();
    let mut n = ticks;
    if len > 1e-9 {
        if let Some(r) = w.cast(s.pos, d / len, len, |_, _| true) {
            if r.normal.length_squared() < 0.5 { s.pos += v3(0.0, 0.002, 0.0); } else {
                s.hit = Some((r.normal, r.body));
                n = (ticks * r.t / len).floor();
            }
        }
    }
    s.next = w.tick + (n as u64).max(1);
}

fn splash(s: &mut Speck, w: &mut World, n: V3, body: u32) -> bool {
    let ml = s.mass / 1.06e-3 * 1.0;
    let (code, pos, n) = place(w, body, s.pos - n * 0.5e-3, n);
    if let Some(code) = code { w.damage.stain(code, pos, n, ml, s.seed); }
    false
}

/// Name of the surface a stain lies on, and the point and normal in its space.
pub fn place(w: &World, body: u32, p: V3, n: V3) -> (Option<i32>, V3, V3) {
    if body == 0 { return (Some(-1), p, n); }
    let r = w.kin[body as usize].q.inverse();
    let l = (r * (p - w.origin(body)), r * n);
    match w.bodies[body as usize].tag {
        Tag::Prop(d) => (Some(d as i32), l.0, l.1),
        Tag::Segment { person, seg } => (Some(PERSON_MARK + person as i32 * 32 + seg as i32), l.0, l.1),
        _ => (None, p, n),
    }
}

/// Puffs lose their own motion to the air, spread, and thin. False once too thin to see.
fn drift(s: &mut Speck, w: &mut World) -> bool {
    let h = w.rates.h;
    let dt = (w.tick - s.born) as f64 * h;
    s.pos += s.vel * dt;
    s.born = w.tick;
    if s.kind == BLOOD {
        // Fine droplets stop within a hand's width, then sink.
        let wind = w.air.at(s.pos);
        let k = 18e-6 * 9.0 / (2.0 * 1060.0 * s.size * s.size);
        s.vel = wind + (s.vel - wind) * exp(-k * dt) + w.gravity * ((1.0 - exp(-k * dt)) / k);
        if let Some((n, body)) = s.hit.take() { return splash(s, w, n, body); }
        plan(s, w);
        s.next = s.next.min(w.tick + 48);
        return true;
    }
    let v = (s.vel - w.air.at(s.pos)).length();
    // A jet widens by a fifth of the way it travels, a hot one faster; still air spreads it slowly.
    let was = s.size;
    let slow = if s.kind == SMOKE { 0.0011 } else { 0.0016 };
    s.size = (s.size * s.size + 4.0 * slow * dt).sqrt() + if s.kind == SMOKE { 0.3 } else { 0.2 } * v * dt;
    s.opacity *= (was / s.size).powi(2);
    s.heat *= exp(-dt / 0.5);
    let lift = if s.kind == SMOKE { 0.05 + 0.9 * s.heat } else { -0.012 };
    let wind = w.air.at(s.pos) + v3(0.0, lift, 0.0);
    // Entrained air slows the puff in proportion to how far it has swept.
    let slow = 1.0 / (1.0 + v * dt * 0.9 / was.max(0.004));
    s.vel = wind + (s.vel - wind) * slow;
    // Once wider than a hand it goes over, little by little, to the haze that the air itself carries.
    let area = 0.9 * s.opacity * s.size * s.size;
    if s.opacity < 0.003 || s.size > 0.3 {
        w.air.soak(s.pos, area, s.size);
        return false;
    }
    if s.size > 0.08 {
        let part = 1.0 - exp(-dt * 3.0);
        w.air.soak(s.pos, area * part, s.size);
        s.opacity *= 1.0 - part;
    }
    let step = ((0.02 / (s.vel.length() + 0.05)).clamp(h, 1.0 / 90.0) / h).round().max(1.0);
    let d = s.vel * (step * h);
    let len = d.length();
    if len > 1e-6 {
        if let Some(r) = w.cast(s.pos, d / len, len + 0.3 * s.size, |_, _| true) {
            let vn = s.vel.dot(r.normal);
            if vn < 0.0 { s.vel -= r.normal * vn; }
        }
    }
    s.next = w.tick + step as u64;
    true
}

/// Smoke from a muzzle, and the dust its blast lifts from surfaces nearby.
pub fn muzzle(w: &mut World, m: &Muzzle) {
    let tick = w.tick;
    let gas = m.gas_mass / 0.35e-3;
    let mut rng = Rng::new(w.rng.next());
    let (a, b) = tangents(m.dir);
    let puffs = (72.0 * gas.powf(0.5)).round().min(130.0) as usize;
    for i in 0..puffs {
        let u = (i as f64 + rng.f()) / puffs as f64;
        // The fast core goes ahead, the middle rolls up into a ragged cloud, and the last of it only seeps out.
        let side = (a * rng.normal() + b * rng.normal()) * (0.22 + 0.45 * u);
        let v = (m.dir + side) * (110.0 * (1.0 - u).powi(2) + 1.5 + 9.0 * rng.f()) * rng.range(0.4, 1.2) * gas.powf(0.25);
        let size = rng.range(0.006, 0.014);
        // Extinction area of one puff, m2: some milligrams of soot and metal vapour shared by them all.
        let area = 0.38e-4 * rng.range(0.2, 1.8);
        let s = Speck::new(SMOKE, 0, m.pos + m.dir * (0.005 + 0.06 * rng.f() * (1.0 - u)), v, size, 1e-6, area / (0.9 * size * size), rng.range(0.2, 0.6), rng.f());
        w.specks.add(tick, s);
    }
    // Overpressure falls off as one over distance; what counts for dust is the brief wind behind the front.
    let reach = 2.2 * gas.powf(0.4);
    let mut lifted = vec![];
    for _ in 0..(90.0 * gas.powf(0.5)).min(220.0) as usize {
        let d = v3(rng.normal(), rng.normal(), rng.normal()).normalize_or_zero() + m.dir * 0.4;
        let d = d.normalize_or_zero();
        let Some(r) = w.cast(m.pos, d, reach, |_, _| true) else { continue };
        if matches!(w.bodies[r.body as usize].tag, Tag::Segment { .. } | Tag::Gun(_)) || r.normal.length_squared() < 0.5 { continue; }
        let gust = (0.35 / r.t.max(0.12)).powi(2) * gas;
        if gust < 0.02 { continue; }
        let p = m.pos + d * r.t;
        let along = (d - r.normal * d.dot(r.normal)).normalize_or_zero();
        let up = r.normal.y.max(0.15);
        lifted.push(Speck::new(DUST, w.colliders[r.collider as usize].mat, p + r.normal * 0.004, along * (2.6 * gust.sqrt() * rng.range(0.4, 1.3)) + r.normal * (0.9 * gust.sqrt() * rng.f()), rng.range(0.012, 0.03), 1e-6, (0.22 * up * gust.sqrt() * rng.range(0.4, 1.0)).min(0.35), 0.0, rng.f()));
    }
    for s in lifted { w.specks.add(tick, s); }
}
