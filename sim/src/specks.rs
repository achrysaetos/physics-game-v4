//! Everything too small to be a rigid body: crumbs, splinters, sparks, fibres and drops. They fly in straight
//! stretches between looked-up hits and lie still for ever after.
use crate::body::Tag;
use crate::damage::PERSON_MARK;
use crate::math::*;
use crate::world::*;
use std::{cmp::Reverse, collections::BinaryHeap};

pub const CRUMB: u32 = 1;
pub const SPARK: u32 = 3;
pub const FIBRE: u32 = 4;
pub const BLOOD: u32 = 5;
const MOST: usize = 24_000;
const LOOKS: usize = 12;

#[derive(Clone, Copy, Debug)]
pub struct Speck {
    pub kind: u32,
    pub mat: u16,
    pub pos: V3,
    pub vel: V3,
    pub size: f64,
    pub mass: f64,
    pub opacity: f64,
    pub heat: f64,
    pub seed: f64,
    /// Tick at which `pos` was true, and the next one at which something happens to it.
    born: u64,
    pub next: u64,
    /// Lying on this body, `pos` then being in its space. 0 is the room, u32::MAX is still flying.
    pub on: u32,
    pub hit: Option<(V3, u32)>,
}
const FLYING: u32 = u32::MAX;

impl Speck {
    pub fn new(kind: u32, mat: u16, pos: V3, vel: V3, size: f64, mass: f64, opacity: f64, heat: f64, seed: f64) -> Self {
        Speck { kind, mat, pos, vel, size, mass, opacity, heat, seed, born: 0, next: 0, on: FLYING, hit: None }
    }
    pub fn from_grain(g: &failure::Grain, rng: &mut failure::Rng) -> Self {
        Speck::new(g.kind as u32, g.material as u16, g.pos, g.vel, g.size, g.mass, g.opacity, g.heat, rng.f())
    }
    fn mist(&self) -> bool { self.kind == BLOOD && self.size < 0.4e-3 }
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
    /// Those still moving, by index, the one with something to do soonest on top.
    moving: BinaryHeap<Reverse<(u64, u32)>>,
    /// Places left by drops that have landed.
    free: Vec<u32>,
    /// Where to look next for grit that can make way.
    turn: usize,
}

impl Specks {
    pub fn add(&mut self, tick: u64, mut s: Speck) {
        s.born = tick;
        s.next = tick;
        let i = match self.free.pop() {
            Some(i) => { self.all[i as usize] = s; i }
            None if self.all.len() < MOST => { self.all.push(s); self.all.len() as u32 - 1 }
            // With no room left a grain of grit that has long lain still makes way, if one is found at once. A shot throws thousands.
            None => {
                let from = self.turn;
                self.turn = (from + LOOKS) % MOST;
                let Some(k) = (0..LOOKS).map(|k| (from + k) % MOST).find(|&k| { let o = &self.all[k]; o.resting() && o.kind != BLOOD && o.size < 2e-3 }) else { return };
                self.turn = (k + 1) % MOST;
                self.all[k] = s;
                k as u32
            }
        };
        self.moving.push(Reverse((tick, i)));
    }

    pub fn moving(&self) -> usize { self.moving.len() }

    pub fn live(&self) -> impl Iterator<Item = &Speck> { self.all.iter().filter(|s| s.size > 0.0) }

    pub fn step(&mut self, w: &mut World) {
        while let Some(&Reverse((next, i))) = self.moving.peek() {
            if next > w.tick { return; }
            self.moving.pop();
            let s = &mut self.all[i as usize];
            if if s.mist() { drift(s, w) } else { fall(s, w) } { self.moving.push(Reverse((s.next, i))); }
            else if !s.resting() { s.size = 0.0; self.free.push(i); }
        }
    }
}

/// Weight, drag and bounces of a solid speck. False once it lies still.
fn fall(s: &mut Speck, w: &mut World) -> bool {
    let h = w.rates.h;
    let dt = (w.tick - s.born) as f64 * h;
    s.pos += s.vel * dt;
    s.born = w.tick;
    if w.lost(s.pos) || (w.out.is_none() && s.pos.y < -0.5) { return false; }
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
        // On a wall it only stays where another face pens it in, so that it hardly moves any more.
        let slow = (s.vel - under).length();
        if (n.y > 0.45 && vn.abs() < 0.45 && slow < 0.35) || (vn.abs() < 0.05 && slow < 0.15) {
            s.on = body;
            if body == 0 && w.outside(s.pos).is_some() { if let Some(t) = w.debris.litter.top(w, s.pos).filter(|t| (s.pos.y..s.pos.y + 0.13).contains(t)) { s.pos.y = t; } }
            else if body == 0 && s.pos.y < 0.05 { s.pos.y += w.debris.litter.at(s.pos.x, s.pos.z); }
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
    let ticks = ((0.09 / v.max(0.1)).clamp(h, 0.016) / h).round().max(1.0);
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

/// Fine droplets stop within a hand's width, then sink. False once they land.
fn drift(s: &mut Speck, w: &mut World) -> bool {
    let dt = (w.tick - s.born) as f64 * w.rates.h;
    s.pos += s.vel * dt;
    s.born = w.tick;
    if w.lost(s.pos) { return false; }
    let wind = w.air.at(s.pos);
    let k = 18e-6 * 9.0 / (2.0 * 1060.0 * s.size * s.size);
    s.vel = wind + (s.vel - wind) * exp(-k * dt) + w.gravity * ((1.0 - exp(-k * dt)) / k);
    if let Some((n, body)) = s.hit.take() { return splash(s, w, n, body); }
    plan(s, w);
    s.next = s.next.min(w.tick + 48);
    true
}
