//! Guns as things in the world. The mechanism in `crates/gunmech` is one rigid body to the solver: every base
//! step it is told how its frame moves and answers with the force its insides put on it. What leaves it becomes a
//! body of its own: cases, live rounds, magazines. The bullet goes to `World::fire`.
use crate::body::*;
use crate::damage;
use crate::events::*;
use crate::math::*;
use crate::world::*;
use gunmech::{AnyGun, AnyMagazine, Cartridge, Inputs, Loose, Mechanism, Muzzle, Output};
use parry3d_f64::shape::SharedShape;
use serde::Deserialize;
use std::sync::Arc;

pub use gunmech;

/// Time constant of a cartridge cooling in air, s.
const COOL: f64 = 45.0;
/// The mouth of the well as a collider lies this far below the spec's, where magazines start to be guided.
const MOUTH: f64 = 0.013;

#[derive(Clone, Debug, Deserialize)]
struct BoxDef { centre: [f64; 3], half: [f64; 3], pitch: f64 }

#[derive(Clone, Debug, Deserialize)]
struct Hulls { frame: Vec<BoxDef>, slide: Vec<BoxDef>, hammer: Vec<BoxDef>, magazine: Vec<BoxDef>, loose_magazine: Vec<BoxDef> }

/// Points on the gun where hands act, gun axes, named after the inputs they serve.
#[derive(Clone, Debug, Deserialize)]
pub struct Grips {
    pub web: [f64; 3],
    pub palm: [f64; 3],
    pub front_strap: [f64; 3],
    pub trigger_pad: [f64; 3],
    pub slide_grab: [[f64; 3]; 2],
    pub slide_stop_thumb: [f64; 3],
    pub mag_catch_thumb: [f64; 3],
    /// The pistol alone has a hammer that a thumb can reach.
    #[serde(default)]
    pub hammer_spur: [f64; 3],
    /// Under the fore-end, and the middle of the butt, where the gun has them.
    pub fore_end: Option<[f64; 3]>,
    pub butt: Option<[f64; 3]>,
    pub magazine_base: [f64; 3],
}

#[derive(Clone, Debug, Deserialize)]
struct Outline { grips: Grips, hulls: Hulls }

/// A box of the gun, in gun axes.
#[derive(Clone, Copy, Debug)]
pub struct Block { pub at: Pose, pub half: V3 }

#[derive(Clone, Debug)]
pub struct Shape { pub grips: Grips, pub frame: Vec<Block>, pub slide: Vec<Block>, pub hammer: Vec<Block>, pub magazine: Vec<Block>, pub loose_magazine: Vec<Block> }

impl Shape {
    pub fn pistol() -> Self { Shape::of(0) }

    /// `kind` as in `AnyGun::kind`.
    pub fn of(kind: usize) -> Self {
        let o: Outline = serde_json::from_str(gunmech::JSON[kind]).expect("spec of a gun");
        let blocks = |v: &[BoxDef]| v.iter().map(|b| Block { at: Pose::from_parts(arr(b.centre), rot_x(-b.pitch)), half: arr(b.half) }).collect();
        Shape { frame: blocks(&o.hulls.frame), slide: blocks(&o.hulls.slide), hammer: blocks(&o.hulls.hammer), magazine: blocks(&o.hulls.magazine), loose_magazine: blocks(&o.hulls.loose_magazine), grips: o.grips }
    }
}

/// What the hands do to the working parts, gun axes. Rewritten by whoever holds the gun.
#[derive(Clone, Copy, Debug, Default)]
pub struct Touch {
    pub finger: f64,
    /// Force on the slide and where.
    pub slide: Option<(V3, V3)>,
    pub slide_stop: f64,
    pub mag_catch: f64,
    pub hammer: f64,
    pub decocker: f64,
    pub magazine: V3,
}

impl Touch {
    fn any(&self) -> bool { self.slide.is_some() || self.magazine != V3::ZERO || self.finger + self.slide_stop.abs() + self.mag_catch + self.hammer.abs() + self.decocker > 0.0 }
}

#[derive(Clone)]
pub struct Gun {
    pub body: u32,
    pub mech: AnyGun,
    pub touch: Touch,
    pub shape: Arc<Shape>,
    slide: Vec<u32>,
    base: Vec<u32>,
    slide_at: f64,
    /// Shots so far and the last of them.
    pub fired: u32,
    pub last: Option<Shot>,
    /// Muzzle in gun axes when the last bullet left it, and how many recent shots' heat the barrel still holds.
    pub nose: V3,
    /// Head of the round in the chamber when it last fired, in the frame, and whether the breech has opened since.
    pub breech: V3,
    pub vented: bool,
    pub warm: f64,
}

/// A cartridge or case out in the world.
#[derive(Clone, Copy, Debug)]
pub struct LooseRound { pub body: u32, pub kind: u8, pub spent: bool, pub dent: f64, heat: f64, pub born: f64, roll: f64 }

impl LooseRound {
    /// Head centre and the way it points, +Z to the mouth.
    pub fn head(&self, w: &World) -> (V3, Q) {
        let (o, q) = (w.origin(self.body), w.kin[self.body as usize].q);
        let c = w.bodies[self.body as usize].colliders[0];
        (o - q * v3(0.0, w.colliders[c as usize].bh.y, 0.0), (q * rot_x(-0.5 * PI) * qexp(v3(0.0, 0.0, self.roll))).normalize())
    }

    pub fn heat(&self, now: f64) -> f64 { self.heat * exp((self.born - now) / COOL) }
}

/// A magazine outside a gun. Its body's authoring frame is the magazine's own.
#[derive(Clone)]
pub struct LooseMag { pub body: u32, pub mag: AnyMagazine }

/// A bullet and its gas at the muzzle, world axes.
#[derive(Clone, Copy, Debug)]
pub struct Shot { pub tick: u64, pub at: Muzzle }

pub fn add(w: &mut World, mech: impl Into<AnyGun>, pos: V3, q: Q) -> usize {
    let mech: AnyGun = mech.into();
    let kind = mech.kind();
    let shape = match w.guns.iter().find(|g| g.mech.kind() == kind) { Some(g) => g.shape.clone(), None => Arc::new(Shape::of(kind)) };
    let (steel, polymer) = (w.mat("steel"), w.mat("polymer"));
    let p = mech.mass_props();
    let body = w.add_body(p.mass, p.com, p.inertia, pos, q, Tag::Gun(w.guns.len() as u32));
    let mut put = |blocks: &[Block], mat: u16, dz: f64| -> Vec<u32> {
        blocks.iter().map(|b| w.add_collider(body, SharedShape::cuboid(b.half.x, b.half.y, b.half.z), Pose::from_parts(b.at.translation + V3::Z * dz, b.at.rotation), mat, L_GUN, u32::MAX)).collect()
    };
    let slide_at = mech.worked().0;
    let frame = put(&shape.frame, steel, 0.0);
    let slide = put(&shape.slide, steel, slide_at);
    put(&shape.hammer, steel, 0.0);
    let base = put(&shape.magazine, polymer, 0.0);
    w.colliders[frame[1] as usize].mat = polymer;
    if !mech.has_magazine() { for &c in &base { w.colliders[c as usize].alive = false; } }
    w.guns.push(Gun { body, mech, touch: Touch::default(), shape, slide, base, slide_at, fired: 0, last: None, nose: V3::ZERO, breech: V3::ZERO, vented: true, warm: 0.0 });
    w.guns.len() - 1
}

/// Spawn a round or case with its head centre at `pos`, pointing along +Z of `q`.
fn add_round(w: &mut World, kind: usize, c: &Cartridge, l: &Loose<gunmech::Round>, pos: V3, q: Q, vel: V3, ang: V3) -> u32 {
    let r = l.what;
    let (m, com, across, along, long, mouth) = if r.spent { (c.case_mass, c.com_case, c.it_case, c.ia_case, c.case_length, c.mouth_r) } else { (c.bullet_mass + c.case_mass + c.powder_mass, c.com_live, c.it_live, c.ia_live, c.length, 0.8 * c.bullet_r) };
    let h = 0.5 * long;
    let q = (q * rot_x(0.5 * PI)).normalize();
    let mat = w.mat("brass");
    let id = w.rounds.len() as u32;
    let b = w.add_body(m, v3(0.0, com - h, 0.0), M3::from_diagonal(v3(across, along, across)), pos + q * v3(0.0, h, 0.0), q, Tag::Round(id));
    let k = w.add_collider(b, SharedShape::cylinder(h, c.body_r), Pose::IDENTITY, mat, L_SMALL, u32::MAX);
    w.colliders[k as usize].round = Some(Round { r0: c.rim_r, r1: mouth, h });
    let kin = &mut w.kin[b as usize];
    kin.v = vel;
    kin.w = ang;
    let born = w.time();
    w.rounds.push(LooseRound { body: b, kind: kind as u8, spent: r.spent, dent: r.dent, heat: r.heat, born, roll: r.roll });
    b
}

/// Put a magazine into the world. `pos`, `q` place its reference point.
pub fn add_magazine(w: &mut World, mag: AnyMagazine, pos: V3, q: Q) -> u32 {
    let p = mag.mass_props();
    let steel = w.mat("steel");
    let b = w.add_body(p.mass, p.com, p.inertia, pos, q, Tag::Magazine(w.mags.len() as u32));
    let blocks = match w.guns.iter().find(|g| g.mech.kind() == mag.kind()) { Some(g) => g.shape.loose_magazine.clone(), None => Shape::of(mag.kind()).loose_magazine };
    for k in blocks { w.add_collider(b, SharedShape::cuboid(k.half.x, k.half.y, k.half.z), k.at, steel, L_GUN, u32::MAX); }
    w.mags.push(LooseMag { body: b, mag });
    b
}

/// One base step of every mechanism.
pub fn step(w: &mut World) {
    if w.guns.is_empty() { return; }
    let mut guns = std::mem::take(&mut w.guns);
    for g in guns.iter_mut() { g.step(w); }
    w.guns = guns;
}

impl Gun {
    /// Position and rotation of the gun's own axes.
    pub fn pose(&self, w: &World) -> Pose { Pose::from_parts(w.origin(self.body), w.kin[self.body as usize].q) }

    /// Where the bore points: a point on its axis at the muzzle, and the direction.
    pub fn bore(&self, w: &World) -> (V3, V3) {
        let p = self.pose(w);
        let (at, dir) = self.mech.muzzle();
        (p.transform_point(at), p.rotation * dir)
    }

    fn step(&mut self, w: &mut World) {
        let b = self.body as usize;
        if !w.bodies[b].awake {
            if self.mech.is_asleep() && !self.touch.any() { return; }
            w.wake(self.body);
        }
        let k = w.kin[b];
        let back = k.rot.transpose();
        let com = w.bodies[b].com;
        let lin = k.v - k.w.cross(k.rot * com);
        let h = w.rates.h;
        debug_assert!((h - gunmech::DT).abs() < 1e-12, "the mechanism runs at the 6000 Hz base step");

        // What presses on the slide from outside reaches the body through its contact already; the mechanism is
        // told so that a muzzle pushed into a wall drives the slide back.
        let mut push = V3::ZERO;
        for &i in &w.active {
            let p = &w.pairs[i as usize];
            if !p.touching { continue; }
            let sign = if p.a == self.body && self.slide.contains(&p.ca) { -1.0 } else if p.b == self.body && self.slide.contains(&p.cb) { 1.0 } else { continue };
            push += (p.n * p.load() + p.lt) * (sign / h);
        }
        let push = back * push;
        let t = self.touch;
        let hand = t.slide.unwrap_or_default();
        let on_slide = if push.length_squared() > 0.0 || t.slide.is_some() { Some((hand.0 + push, hand.1)) } else { None };
        let inp = Inputs {
            lin: back * lin, ang: back * k.w, gravity: back * w.gravity, finger: t.finger, slide: on_slide, slide_stop: t.slide_stop, mag_catch: t.mag_catch,
            hammer: t.hammer, decocker: t.decocker, magazine: t.magazine,
        };
        let out = self.mech.step(&inp);
        let force = k.rot * (out.force - push);
        let torque = k.rot * (out.torque - hand.1.cross(push));
        self.reweigh(w, lin);
        let kin = &mut w.kin[b];
        kin.f = force;
        kin.t = torque - (k.rot * w.bodies[b].com).cross(force);
        w.bodies[b].can_sleep = self.mech.is_asleep() && !t.any();
        if w.record_events {
            let steel = w.colliders[self.slide[0] as usize].mat;
            let o = w.origin(self.body);
            // `p0` is the part's place in the `parts` of this gun's spec.
            let parts = self.mech.parts();
            for e in self.mech.events() {
                let part = parts.iter().position(|p| *p == e.hit.part()).unwrap_or(0);
                w.events.push(Event::new(GUN_PART, w.tick, self.body, 0, steel, steel, o + k.rot * e.pos, V3::Y, [part as f64, e.energy, e.speed, e.hit as u8 as f64]));
            }
        }
        self.leave(w, out);
    }

    /// The slide, the rounds and the magazine move the centre of mass about in the frame. The frame's own motion
    /// carries on, and everything fixed to the body keeps its place on it.
    fn reweigh(&mut self, w: &mut World, lin: V3) {
        let b = self.body as usize;
        let p = self.mech.mass_props();
        let dz = self.mech.worked().0 - self.slide_at;
        let bd = &mut w.bodies[b];
        let by = p.com - bd.com;
        if by == V3::ZERO && dz == 0.0 && p.mass == bd.m { return; }
        self.slide_at += dz;
        bd.m = p.mass;
        bd.com = p.com;
        bd.inertia = p.inertia;
        bd.inv_inertia = p.inertia.inverse();
        let k = &mut w.kin[b];
        k.x += k.rot * by;
        k.v = lin + k.w.cross(k.rot * p.com);
        k.im = 1.0 / p.mass;
        for &c in &w.bodies[b].colliders {
            let l = &mut w.colliders[c as usize].local;
            l.translation -= by;
            if self.slide.contains(&c) { l.translation.z += dz; }
        }
        for t in w.holds.iter_mut().filter(|t| t.alive) {
            if t.a == self.body { t.la -= by; }
            if t.b == self.body { t.lb -= by; }
        }
        for &i in &w.active {
            let p = &mut w.pairs[i as usize];
            if p.a != self.body && p.b != self.body { continue; }
            let c = if p.a == self.body { p.ca } else { p.cb };
            let d = if self.slide.contains(&c) { V3::Z * dz - by } else { -by };
            for q in p.pts.iter_mut() { if p.a == self.body { q.ra_l += d; } else { q.rb_l += d; } }
        }
    }

    /// Hand over what came out of the gun.
    fn leave(&mut self, w: &mut World, out: Output) {
        let at = self.pose(w);
        let q = at.rotation;
        if let Some(m) = out.muzzle {
            self.nose = m.pos;
            let off = |p: &V3| (p.y - m.pos.y).abs();
            if let Some(c) = self.mech.cartridges().iter().map(|c| c.1).min_by(|a, b| off(a).total_cmp(&off(b))) { self.breech = c; }
            self.vented = false;
            self.warm += 1.0;
            let m = Muzzle { pos: at.transform_point(m.pos), dir: q * m.dir, vel: q * m.vel, ..m };
            self.fired += 1;
            self.last = Some(Shot { tick: w.tick, at: m });
            let kind = [failure::Kind::Nine, failure::Kind::FiveFiveSix][self.mech.kind()];
            w.fire(&damage::Muzzle { kind, gun: self.mech.kind() as u32, dt: m.dt, pos: m.pos, dir: m.dir, vel: m.vel, gas_mass: m.gas_mass, gas_pressure: m.gas_pressure, gas_temperature: m.gas_temperature });
        }
        if !self.vented && self.mech.worked().0 < -0.005 {
            self.vented = true;
            let side = [v3(-0.35, 0.93, 0.0), v3(-0.95, 0.3, -0.1)][self.mech.kind()];
            let from = at.transform_point(self.breech + side * 0.009 + V3::Z * 0.004);
            crate::gas::vent(w, from, q * side, w.point_vel(self.body, from), self.mech.kind() as u32);
        }
        for l in &out.rounds {
            add_round(w, self.mech.kind(), self.mech.cartridge(), l, at.transform_point(l.pos), (q * l.rot).normalize(), q * l.vel, q * l.ang);
        }
        if let Some(l) = out.magazine {
            let b = add_magazine(w, l.what, at.transform_point(l.pos), (q * l.rot).normalize());
            let k = &mut w.kin[b as usize];
            k.v = q * l.vel;
            k.w = q * l.ang;
            for &c in &self.base { w.colliders[c as usize].alive = false; }
            w.keep_apart(self.body, b);
        }
    }

    /// How a loose magazine stands to the well: metres still to go to its seat along the well, metres off its
    /// line, and radians of tilt.
    pub fn line_up(&self, w: &World, mag: u32) -> (f64, f64, f64) {
        let rel = self.pose(w).inv_mul(&Pose::from_parts(w.origin(mag), w.kin[mag as usize].q));
        let Some(m) = self.mech.well() else { return (f64::MAX, 0.0, 0.0) };
        let off = rel.translation - m.origin;
        let deep = off.dot(m.axis);
        (deep, (off - m.axis * deep).length(), qlog(rel.rotation).length())
    }

    /// The well guides a magazine whose top has found the mouth, and takes it in. True once it is in the gun.
    /// The flare of the mouth turns a magazine that comes in a little off toward the middle.
    fn funnel(&self, w: &mut World, mag: u32, deep: f64) {
        let Some(m) = self.mech.well() else { return };
        let at = self.pose(w);
        let rel = at.inv_mul(&Pose::from_parts(w.origin(mag), w.kin[mag as usize].q));
        let off = rel.translation - m.origin;
        let side = off - m.axis * off.dot(m.axis);
        let room = 0.0006 + (m.mouth_tolerance - 0.0006) * ((deep - m.well_length) / MOUTH).clamp(0.0, 1.0);
        let x = w.origin(mag);
        let slip = at.rotation.conjugate() * (w.point_vel(mag, x) - w.point_vel(self.body, x));
        let h = w.rates.h;
        let d = side.length();
        if d > room {
            let n = side / d;
            let push = (3.0e4 * (d - room) + 25.0 * slip.dot(n)).clamp(0.0, 220.0);
            // The wall slopes, so part of the push sends it back out, and it rubs.
            let f = n * -push + m.axis * (push * 0.25 - 0.2 * push * (slip.dot(m.axis) / 0.02).clamp(-1.0, 1.0));
            let j = at.rotation * f * h;
            w.impulse_at(mag, x, j);
            w.impulse_at(self.body, x, -j);
        }
        let tilt = qlog(rel.rotation);
        let a = tilt.length();
        let slack = m.angle_tolerance * 0.6;
        if a > slack {
            let spin = at.rotation.conjugate() * (w.kin[mag as usize].w - w.kin[self.body as usize].w);
            let n = tilt / a;
            let j = at.rotation * n * -((40.0 * (a - slack) + 0.05 * spin.dot(n)).clamp(0.0, 4.0) * h);
            w.twist(mag, j);
            w.twist(self.body, -j);
        }
    }

    /// The forefinger along the front of a held magazine finds the foot of the grip and leads the top to the mouth. Hand
    /// and gun push on each other, never more than a finger can.
    pub fn feel(&self, w: &mut World, i: usize) {
        let mag = w.mags[i].body;
        let Some(m) = self.mech.well().filter(|_| !self.mech.has_magazine()) else { return };
        let at = self.pose(w);
        let rel = at.inv_mul(&Pose::from_parts(w.origin(mag), w.kin[mag as usize].q));
        let off = rel.translation - m.origin;
        let deep = off.dot(m.axis) - m.well_length;
        let side = off - m.axis * off.dot(m.axis);
        let near = ((0.05 - side.length()) / 0.02).clamp(0.0, 1.0) * ((0.07 - deep) / 0.02).clamp(0.0, 1.0);
        if near <= 0.0 || deep < -0.03 { return; }
        let x = w.origin(mag);
        let back = at.rotation.conjugate();
        let slip = back * (w.point_vel(mag, x) - w.point_vel(self.body, x));
        let slip = slip - m.axis * slip.dot(m.axis);
        let push = (side * -1500.0 - slip * 60.0).clamp_length_max(25.0) * near;
        let spin = back * (w.kin[mag as usize].w - w.kin[self.body as usize].w);
        let turn = (qlog(rel.rotation) * -10.0 - spin * 0.4).clamp_length_max(1.2) * near;
        let h = w.rates.h;
        let (j, l) = (at.rotation * push * h, at.rotation * turn * h);
        w.impulse_at(mag, x, j);
        w.impulse_at(self.body, x, -j);
        w.twist(mag, l);
        w.twist(self.body, -l);
    }

    pub fn guide(&mut self, w: &mut World, i: usize) -> bool {
        let body = w.mags[i].body;
        let Some(m) = self.mech.well().filter(|_| self.mech.kind() == w.mags[i].mag.kind()).cloned() else { return false };
        let (deep, aside, tilt) = self.line_up(w, body);
        if deep > m.well_length + MOUTH + 0.004 || deep < 0.0 { w.let_meet(self.body, body); return false; }
        if self.mech.has_magazine() { return false; }
        if !w.parted(self.body, body) {
            // Its lips are inside the flare of the mouth, or it knocks against the grip like any two things.
            if deep < m.well_length || aside > m.mouth_tolerance * 1.3 || tilt > m.angle_tolerance * 1.3 { return false; }
            w.keep_apart(self.body, body);
        }
        self.funnel(w, body, deep);
        if deep > m.well_length - 2.0e-4 { return false; }
        let at = self.pose(w);
        let rel = at.inv_mul(&Pose::from_parts(w.origin(body), w.kin[body as usize].q));
        let kb = &w.kin[self.body as usize];
        let vel = at.rotation.conjugate() * (w.point_vel(body, w.origin(body)) - (kb.v + kb.w.cross(w.origin(body) - kb.x)));
        let keep = w.mags[i].mag.clone();
        if self.mech.offer(keep, rel.translation, rel.rotation, vel).is_err() { return false; }
        // Both now move as one; what the magazine carried goes into the gun.
        let (mv, mm) = (w.kin[body as usize].v, w.bodies[body as usize].m);
        let c = w.kin[body as usize].x;
        let lin = { let k = &w.kin[self.body as usize]; k.v - k.w.cross(k.rot * w.bodies[self.body as usize].com) };
        let slip = mv - w.point_vel(self.body, c);
        self.reweigh(w, lin);
        let axis = at.rotation * m.axis;
        w.impulse_at(self.body, c, (slip - axis * slip.dot(axis)) * mm);
        w.remove_body(body);
        for &c in &self.base { w.colliders[c as usize].alive = true; }
        w.sleep_now_dirty();
        true
    }
}
