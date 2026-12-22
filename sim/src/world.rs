use crate::body::*;
use crate::contact::*;
use crate::events::*;
use crate::grid::Grid;
use crate::gun::{self, Gun, LooseMag, LooseRound, Shot};
use crate::joint::*;
use crate::math::*;
use crate::person::Person;
use parry3d_f64::bounding_volume::{Aabb, BoundingVolume};
use parry3d_f64::query::{Ray, ShapeCastOptions};
use parry3d_f64::shape::SharedShape;
use std::sync::Arc;

pub const DT: f64 = 1.0 / 6000.0;
pub const G: f64 = 9.81;

#[derive(Clone, Copy, Debug)]
pub struct Rates {
    pub h: f64,
    /// Base steps between collision passes.
    pub collide: u64,
    /// Base steps between joint Jacobian refreshes.
    pub joints: u64,
    /// Base steps between updates of muscle activation and reflexes.
    pub muscles: u64,
    /// Solver sweeps per base step.
    pub passes: u64,
}

impl Rates {
    pub fn at(hz: f64) -> Self {
        Rates { h: 1.0 / hz, collide: (hz / 600.0).round().max(1.0) as u64, joints: (hz / 1500.0).round().max(1.0) as u64, muscles: (hz / 1000.0).round().max(1.0) as u64, passes: 1 }
    }
}

#[derive(Clone)]
pub struct World {
    pub tick: u64,
    pub rates: Rates,
    pub gravity: V3,
    pub mats: Arc<Vec<Material>>,
    pub kin: Vec<Kin>,
    pub bodies: Vec<Body>,
    pub colliders: Vec<Collider>,
    pub joints: Vec<Joint>,
    pub holds: Vec<Hold>,
    pub pairs: Vec<Pair>,
    /// Contacts between sleepers, kept aside until something wakes.
    parked: Vec<Pair>,
    pub people: Vec<Person>,
    pub guns: Vec<Gun>,
    pub rounds: Vec<LooseRound>,
    pub mags: Vec<LooseMag>,
    /// Shots so far, oldest first.
    pub shots: Vec<Shot>,
    /// Bodies that pass through each other for now: a hand and what it is closed round, a magazine at its well.
    apart: Vec<(u32, u32)>,
    pub events: Vec<Event>,
    pub record_events: bool,
    pub rng: Rng,
    pub active: Vec<u32>,
    awake: Vec<u32>,
    awake_joints: Vec<u32>,
    statics: Arc<Grid>,
    sleepers: Arc<Grid>,
    grid_dirty: bool,
    sleep_dirty: bool,
    next_group: u32,
}

pub struct RayHit {
    pub t: f64,
    pub collider: u32,
    pub body: u32,
    pub normal: V3,
}

impl World {
    pub fn new(mats: Vec<Material>) -> Self {
        let mut w = World {
            tick: 0, rates: Rates::at(6000.0), gravity: v3(0.0, -G, 0.0), mats: Arc::new(mats),
            kin: vec![], bodies: vec![], colliders: vec![], joints: vec![], holds: vec![], pairs: vec![], parked: vec![], people: vec![],
            guns: vec![], rounds: vec![], mags: vec![], shots: vec![], apart: vec![],
            events: vec![], record_events: true, rng: Rng::new(1), active: vec![], awake: vec![], awake_joints: vec![],
            statics: Arc::new(Grid::default()), sleepers: Arc::new(Grid::default()),
            grid_dirty: true, sleep_dirty: true, next_group: 1,
        };
        w.add_body(0.0, V3::ZERO, M3::ZERO, V3::ZERO, Q::IDENTITY, Tag::Static);
        w
    }

    pub fn time(&self) -> f64 { self.tick as f64 * self.rates.h }

    pub fn mat(&self, id: &str) -> u16 {
        self.mats.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("unknown material {id}")) as u16
    }

    /// `pos`, `q` place the authoring frame; `com` is the centre of mass in it. Mass 0 is static.
    pub fn add_body(&mut self, m: f64, com: V3, inertia: M3, pos: V3, q: Q, tag: Tag) -> u32 {
        let dynamic = m > 0.0;
        let inv = if dynamic { inertia.inverse() } else { M3::ZERO };
        let rot = M3::from_quat(q);
        self.kin.push(Kin {
            x: pos + q * com, q, v: V3::ZERO, w: V3::ZERO,
            im: if dynamic { 1.0 / m } else { 0.0 },
            ii: rot * inv * rot.transpose(), rot, f: V3::ZERO, t: V3::ZERO,
        });
        self.bodies.push(Body {
            m, inertia, inv_inertia: inv, com, tag, awake: dynamic, can_sleep: true, still: 0.0, was: (V3::ZERO, Q::IDENTITY), group: 0,
            colliders: vec![], alive: true, lin_damp: 0.0, ang_damp: 0.0,
        });
        self.sleep_dirty = true;
        (self.kin.len() - 1) as u32
    }

    /// `local` is in the body's authoring frame.
    pub fn add_collider(&mut self, body: u32, shape: SharedShape, local: Pose, mat: u16, layer: u32, mask: u32) -> u32 {
        let com = self.bodies[body as usize].com;
        let half = shape.as_cuboid().map(|c| c.half_extents);
        let local = Pose::from_parts(local.translation - com, local.rotation);
        let verts = shape.as_convex_polyhedron().map(|c| Arc::new(c.points().to_vec()));
        let bb = shape.compute_local_aabb();
        self.colliders.push(Collider { body, shape, local, mat, layer, mask, round: None, half, verts, bc: bb.center(), bh: bb.half_extents(), alive: true });
        let id = (self.colliders.len() - 1) as u32;
        self.bodies[body as usize].colliders.push(id);
        if body == 0 { self.grid_dirty = true } else { self.sleep_dirty = true }
        id
    }

    pub fn add_static_box(&mut self, half: V3, pos: V3, q: Q, mat: u16) -> u32 {
        self.add_collider(0, SharedShape::cuboid(half.x, half.y, half.z), Pose::from_parts(pos, q), mat, L_WORLD, u32::MAX)
    }

    /// A loose rigid thing made of shapes, with its mass spread evenly over them.
    pub fn add_prop(&mut self, shapes: &[(SharedShape, Pose)], mass: f64, mat: u16, pos: V3, q: Q, tag: Tag) -> u32 {
        let (m, com, i) = compound_mass(shapes, mass);
        let b = self.add_body(m, com, i, pos, q, tag);
        for (s, p) in shapes {
            let c = self.add_collider(b, s.clone(), *p, mat, L_PROP, u32::MAX);
            if let Some(cy) = s.as_cylinder() {
                self.colliders[c as usize].round = Some(Round { r0: cy.radius, r1: cy.radius, h: cy.half_height });
            }
        }
        b
    }

    /// A cartridge or case: tapered tube along +Y, head at -Y.
    pub fn add_round(&mut self, r: Round, mass: f64, hollow: bool, mat: u16, pos: V3, q: Q, tag: Tag) -> u32 {
        let rm = 0.5 * (r.r0 + r.r1);
        let l = 2.0 * r.h;
        let s = if hollow { 1.0 } else { 0.5 };
        let axial = mass * rm * rm * s;
        let trans = mass * (rm * rm * s * 0.5 + l * l / 12.0);
        let com = if hollow { v3(0.0, -0.12 * l, 0.0) } else { V3::ZERO };
        let b = self.add_body(mass, com, M3::from_diagonal(v3(trans, axial, trans)), pos, q, tag);
        let c = self.add_collider(b, SharedShape::cylinder(r.h, rm), Pose::IDENTITY, mat, L_SMALL, u32::MAX);
        self.colliders[c as usize].round = Some(r);
        b
    }

    pub fn remove_collider(&mut self, c: u32) {
        let col = &mut self.colliders[c as usize];
        if !col.alive { return; }
        col.alive = false;
        let body = col.body;
        if body == 0 { self.grid_dirty = true } else { self.sleep_dirty = true }
        let touched: Vec<u32> = self.pairs.iter().filter(|p| p.ca == c || p.cb == c).map(|p| if p.ca == c { p.b } else { p.a }).collect();
        self.pairs.retain(|p| p.ca != c && p.cb != c);
        for b in touched { self.wake(b); }
    }

    /// Take a body out of the world for good.
    pub fn remove_body(&mut self, b: u32) {
        for c in self.bodies[b as usize].colliders.clone() { self.remove_collider(c); }
        for t in self.holds.iter_mut().filter(|t| t.a == b || t.b == b) { t.alive = false; }
        self.apart.retain(|p| p.0 != b && p.1 != b);
        self.bodies[b as usize].alive = false;
        self.bodies[b as usize].awake = false;
        self.sleep_dirty = true;
    }

    pub fn keep_apart(&mut self, a: u32, b: u32) {
        let p = (a.min(b), a.max(b));
        if !self.apart.contains(&p) {
            self.apart.push(p);
            self.pairs.retain(|q| (q.a.min(q.b), q.a.max(q.b)) != p);
            self.active.clear();
            self.sleep_dirty = true;
        }
    }

    pub fn let_meet(&mut self, a: u32, b: u32) { self.apart.retain(|p| *p != (a.min(b), a.max(b))); }

    /// A bullet leaves a muzzle.
    pub fn fire(&mut self, s: Shot) { self.shots.push(s); }

    pub fn sleep_now_dirty(&mut self) { self.sleep_dirty = true; }

    pub fn origin(&self, b: u32) -> V3 {
        let k = &self.kin[b as usize];
        k.x - k.q * self.bodies[b as usize].com
    }

    pub fn point_vel(&self, b: u32, p: V3) -> V3 {
        let k = &self.kin[b as usize];
        k.v + k.w.cross(p - k.x)
    }

    pub fn impulse_at(&mut self, b: u32, p: V3, j: V3) {
        if b == 0 { return; }
        self.wake(b);
        let k = &mut self.kin[b as usize];
        k.v += j * k.im;
        k.w += k.ii * (p - k.x).cross(j);
    }

    pub fn wake(&mut self, b: u32) {
        let bi = b as usize;
        if b == 0 { return; }
        self.bodies[bi].still = 0.0;
        if self.bodies[bi].awake || !self.bodies[bi].alive { return; }
        let g = self.bodies[bi].group;
        let rouse = |w: &World, i: usize| i == bi || (g != 0 && w.bodies[i].group == g && !w.bodies[i].awake);
        let mut pairs = std::mem::take(&mut self.pairs);
        for p in pairs.iter_mut() {
            let (a, b) = (p.a as usize, p.b as usize);
            if (rouse(self, a) && self.bodies[b].awake && b != 0) || (rouse(self, b) && self.bodies[a].awake && a != 0) { p.drop_impulses(); }
        }
        self.pairs = pairs;
        for i in 1..self.bodies.len() {
            if i == bi || (g != 0 && self.bodies[i].group == g && !self.bodies[i].awake) {
                let bd = &mut self.bodies[i];
                bd.awake = true;
                bd.still = 0.0;
                bd.group = 0;
                let k = &mut self.kin[i];
                k.im = 1.0 / bd.m;
                k.ii = k.rot * bd.inv_inertia * k.rot.transpose();
            }
        }
        self.sleep_dirty = true;
    }

    fn put_to_sleep(&mut self, list: &[u32]) {
        let g = self.next_group;
        self.next_group += 1;
        for &i in list {
            let b = &mut self.bodies[i as usize];
            b.awake = false;
            b.group = g;
            let k = &mut self.kin[i as usize];
            k.im = 0.0;
            k.ii = M3::ZERO;
            k.v = V3::ZERO;
            k.w = V3::ZERO;
        }
        self.sleep_dirty = true;
    }

    fn collider_pose(&self, c: &Collider) -> Pose { body_pose(&self.kin[c.body as usize]) * c.local }

    fn refresh_lists(&mut self) {
        if self.grid_dirty {
            let items: Vec<(u32, Aabb)> = self.bodies[0].colliders.iter().filter(|&&c| self.colliders[c as usize].alive)
                .map(|&c| { let col = &self.colliders[c as usize]; (c, col.shape.compute_aabb(&self.collider_pose(col))) }).collect();
            self.statics = Arc::new(Grid::build(&items));
            self.grid_dirty = false;
        }
        if self.sleep_dirty {
            let mut items = vec![];
            self.awake.clear();
            for i in 1..self.bodies.len() {
                let b = &self.bodies[i];
                if !b.alive { continue; }
                if b.awake { self.awake.push(i as u32); continue; }
                for &c in &b.colliders {
                    let col = &self.colliders[c as usize];
                    if col.alive { items.push((c, col.shape.compute_aabb(&self.collider_pose(col)))); }
                }
            }
            self.sleepers = Arc::new(Grid::build(&items));
            self.awake_joints.clear();
            for (i, j) in self.joints.iter().enumerate() {
                if j.alive && (self.bodies[j.a as usize].awake || self.bodies[j.b as usize].awake) { self.awake_joints.push(i as u32); }
            }
            self.sleep_dirty = false;
        }
    }

    fn may_touch(&self, a: &Collider, b: &Collider) -> bool {
        if a.body == b.body || a.layer & b.mask == 0 || b.layer & a.mask == 0 { return false; }
        if !self.apart.is_empty() && self.apart.contains(&(a.body.min(b.body), a.body.max(b.body))) { return false; }
        if let (Tag::Segment { person: p, seg: s }, Tag::Segment { person: q, seg: t }) = (self.bodies[a.body as usize].tag, self.bodies[b.body as usize].tag) {
            if p == q { return crate::person::self_collides(s, t); }
        }
        true
    }

    pub fn collide(&mut self) {
        let changed = self.sleep_dirty;
        self.refresh_lists();
        if changed && !self.parked.is_empty() {
            let mut all = std::mem::take(&mut self.pairs);
            all.append(&mut self.parked);
            all.sort_by_key(|p| p.key);
            self.pairs = all;
        }
        let span = self.rates.h * self.rates.collide as f64;
        let mut boxes: Vec<(f64, f64, u32, Aabb)> = Vec::with_capacity(self.awake.len());
        for &b in &self.awake {
            let k = &self.kin[b as usize];
            let v = k.v * span;
            for &c in &self.bodies[b as usize].colliders {
                let col = &self.colliders[c as usize];
                if !col.alive { continue; }
                let r = k.rot * M3::from_quat(col.local.rotation);
                let c0 = k.x + k.rot * col.local.translation + r * col.bc;
                let e = r.x_axis.abs() * col.bh.x + r.y_axis.abs() * col.bh.y + r.z_axis.abs() * col.bh.z;
                let mut bb = Aabb::new(c0 - e, c0 + e);
                let m = MARGIN + k.w.length() * span * 0.05;
                bb.mins += v.min(V3::ZERO) - V3::splat(m);
                bb.maxs += v.max(V3::ZERO) + V3::splat(m);
                boxes.push((bb.mins.x, bb.maxs.x, c, bb));
            }
        }
        boxes.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.2.cmp(&q.2)));
        let mut keys: Vec<(u64, u32, u32)> = Vec::with_capacity(boxes.len() * 4);
        let mut add = |w: &World, c: u32, d: u32| {
            let (lo, hi) = if c < d { (c, d) } else { (d, c) };
            if w.may_touch(&w.colliders[lo as usize], &w.colliders[hi as usize]) {
                keys.push((((lo as u64) << 32) | hi as u64, lo, hi));
            }
        };
        for i in 0..boxes.len() {
            let (_, hi, c, bb) = &boxes[i];
            for (lo2, _, d, bb2) in &boxes[i + 1..] {
                if lo2 > hi { break; }
                if bb.intersects(bb2) { add(self, *c, *d); }
            }
            self.statics.query(bb, |d| add(self, *c, d));
            self.sleepers.query(bb, |d| add(self, *c, d));
        }
        keys.sort_unstable();
        keys.dedup();

        let old = std::mem::take(&mut self.pairs);
        let mut out: Vec<Pair> = Vec::with_capacity(keys.len() + 16);
        let mut oi = old.into_iter().peekable();
        let resting = |w: &World, p: &Pair| !w.bodies[p.a as usize].awake && !w.bodies[p.b as usize].awake;
        for (key, lo, hi) in keys {
            while oi.peek().map_or(false, |p| p.key < key) {
                let p = oi.next().unwrap();
                if resting(self, &p) { out.push(p); }
            }
            let (ca, cb) = (&self.colliders[lo as usize], &self.colliders[hi as usize]);
            let mut p = if oi.peek().map_or(false, |p| p.key == key) { oi.next().unwrap() } else { {
                let mut p = Pair::new(key, lo, hi, ca, cb, &self.mats);
                if let (Tag::Segment { person: x, seg: s }, Tag::Segment { person: y, seg: t }) = (self.bodies[ca.body as usize].tag, self.bodies[cb.body as usize].tag) { if x == y { p.give = crate::person::flesh_give(s, t); } }
                p
            } };
            let (ka, kb) = (&self.kin[p.a as usize], &self.kin[p.b as usize]);
            let m = MARGIN + (kb.v - ka.v).length() * span * 1.5;
            p.collide(ca, cb, ka, kb, m);
            out.push(p);
        }
        for p in oi { if resting(self, &p) { out.push(p); } }
        if changed {
            let (parked, live) = out.into_iter().partition(|p| resting(self, p));
            self.parked = parked;
            out = live;
        }
        self.pairs = out;
        self.active.clear();
        for (i, p) in self.pairs.iter().enumerate() {
            if !p.pts.is_empty() && (self.bodies[p.a as usize].awake || self.bodies[p.b as usize].awake) { self.active.push(i as u32); }
        }
    }

    pub fn step(&mut self) {
        let h = self.rates.h;
        let mut people = std::mem::take(&mut self.people);
        for p in people.iter_mut() { p.update(self); }
        self.people = people;
        gun::step(self);
        if self.tick % self.rates.collide == 0 || self.sleep_dirty || self.grid_dirty { self.collide(); }
        self.solve(h);
        self.tick += 1;
        if self.tick % ((0.02 / h) as u64).max(1) == 0 { self.rest(0.02); }
        if self.record_events && self.tick % ((h.recip() / 240.0) as u64).max(1) == 0 { self.slides(); }
    }

    fn solve(&mut self, h: f64) {
        for &b in &self.awake {
            let bd = &self.bodies[b as usize];
            let k = &mut self.kin[b as usize];
            k.ii = k.rot * bd.inv_inertia * k.rot.transpose();
            k.v += (self.gravity + k.f * k.im) * h;
            k.w += k.ii * k.t * h;
            if k.w.length_squared() > 9.0 {
                // Implicit gyroscopic torque: one Newton step in body axes, stable for fast spinning cases.
                let mut w = k.rot.transpose() * k.w;
                let i = bd.inertia;
                let f = w.cross(i * w) * h;
                let j = i + (skew(w) * i - skew(i * w)) * h;
                w -= j.inverse() * f;
                k.w = k.rot * w;
            }
            if bd.lin_damp > 0.0 { k.v /= 1.0 + bd.lin_damp * h; }
            if bd.ang_damp > 0.0 { k.w /= 1.0 + bd.ang_damp * h; }
        }
        let jr = JointRates { h, point_hz: (0.12 / h).min(600.0), stop_hz: (0.04 / h).min(60.0) };
        let fresh = self.tick % self.rates.joints == 0;
        let kin = &mut self.kin;
        for &j in &self.awake_joints {
            let j = &mut self.joints[j as usize];
            let (a, b) = two(kin, j.a, j.b);
            if fresh { j.prepare(a, b, &jr); }
            j.warm(a, b);
        }
        for t in self.holds.iter_mut().filter(|t| t.alive) {
            let (a, b) = two(kin, t.a, t.b);
            t.warm(a, b);
        }
        for &i in &self.active {
            let p = &mut self.pairs[i as usize];
            let (a, b) = two(kin, p.a, p.b);
            p.warm(a, b, &self.colliders[p.ca as usize], &self.colliders[p.cb as usize]);
        }
        for t in self.holds.iter_mut().filter(|t| t.alive) {
            let (a, b) = two(kin, t.a, t.b);
            t.solve(a, b, h);
        }
        let n = self.awake_joints.len();
        for pass in 0..self.rates.passes {
            for i in 0..n {
                // Alternate sweep direction so error does not pile up at one end of a chain.
                let i = if (self.tick + pass) & 1 == 0 { n - 1 - i } else { i };
                let j = &mut self.joints[self.awake_joints[i] as usize];
                let (a, b) = two(kin, j.a, j.b);
                j.solve(a, b, &jr);
            }
            for &i in &self.active {
                let p = &mut self.pairs[i as usize];
                let (a, b) = two(kin, p.a, p.b);
                p.solve(a, b, h);
            }
        }
        let mut waking: Vec<u32> = vec![];
        for &i in &self.active {
            let p = &mut self.pairs[i as usize];
            let (a, b) = (&kin[p.a as usize], &kin[p.b as usize]);
            p.finish(a, b, h);
            if p.hit_t > 0.003 {
                if p.hit_v > 0.08 && self.record_events {
                    let (ma, mb) = (self.bodies[p.a as usize].m, self.bodies[p.b as usize].m);
                    let m = if ma == 0.0 { mb } else if mb == 0.0 { ma } else { ma.min(mb) };
                    let at = p.pts.iter().find(|q| q.touching).unwrap_or(&p.pts[0]);
                    let pos = kin[p.a as usize].x + at.ra;
                    self.events.push(Event::new(IMPACT, self.tick, p.a, p.b, p.ma, p.mb, pos, p.n, [p.hit_j, p.hit_v, m, 0.005]));
                }
                p.hit_t = -1.0;
                p.hit_v = 0.0;
            }
            // Disturb a sleeper only when something really pushes it.
            for (s, o) in [(p.a, p.b), (p.b, p.a)] {
                let sb = &self.bodies[s as usize];
                if s != 0 && !sb.awake && p.touching {
                    let shove = p.load() / h * kin[o as usize].im;
                    let speed = kin_speed(kin, o);
                    if speed > 0.12 || (shove > 0.0 && p.load() / h > 0.25 * sb.m * G && speed > 0.03) { waking.push(s); }
                }
            }
        }
        for &b in &self.awake {
            let k = &mut self.kin[b as usize];
            k.x += k.v * h;
            k.q = integrate_q(k.q, k.w, h);
            k.rot = M3::from_quat(k.q);
        }
        for &j in &self.awake_joints {
            let j = &mut self.joints[j as usize];
            let (a, b) = (&self.kin[j.a as usize], &self.kin[j.b as usize]);
            j.finish(a, b, h);
        }
        for b in waking { self.wake(b); }
    }

    fn slides(&mut self) {
        let win = 1.0 / 240.0;
        let h = self.rates.h;
        for &i in &self.active {
            let p = &mut self.pairs[i as usize];
            if p.slide_n > 0.0 && p.touching {
                let f = p.slide_n / win;
                let v = p.slide_v / p.slide_n;
                let at = &p.pts[0];
                let pos = self.kin[p.a as usize].x + at.ra;
                if v > 0.03 && f > 0.01 {
                    self.events.push(Event::new(SLIDE, self.tick, p.a, p.b, p.ma, p.mb, pos, p.n, [f, v, 1e-4 * p.pts.len() as f64, win]));
                } else if p.crr > 0.0 && p.flat.is_some() {
                    let w = (self.kin[p.b as usize].w - self.kin[p.a as usize].w).length();
                    let r = self.colliders[p.ca as usize].round.or(self.colliders[p.cb as usize].round).map_or(0.005, |r| r.r0);
                    if w * r > 0.01 { self.events.push(Event::new(ROLL, self.tick, p.a, p.b, p.ma, p.mb, pos, p.n, [f, w * r, r, win])); }
                }
            }
            p.slide_n = 0.0;
            p.slide_v = 0.0;
        }
        let _ = h;
    }

    /// Put quiet islands to sleep.
    fn rest(&mut self, dt: f64) {
        let n = self.bodies.len();
        let mut root: Vec<u32> = (0..n as u32).collect();
        fn find(r: &mut [u32], mut i: u32) -> u32 {
            while r[i as usize] != i { r[i as usize] = r[r[i as usize] as usize]; i = r[i as usize]; }
            i
        }
        let join = |r: &mut Vec<u32>, a: u32, b: u32| {
            if a == 0 || b == 0 { return; }
            let (x, y) = (find(r, a), find(r, b));
            if x != y { let (lo, hi) = (x.min(y), x.max(y)); r[hi as usize] = lo; }
        };
        for &j in &self.awake_joints { let j = &self.joints[j as usize]; join(&mut root, j.a, j.b); }
        for t in &self.holds { if t.alive { join(&mut root, t.a, t.b); } }
        for &i in &self.active {
            let p = &self.pairs[i as usize];
            if p.touching && self.bodies[p.a as usize].awake && self.bodies[p.b as usize].awake { join(&mut root, p.a, p.b); }
        }
        // A case caught in clothing may tremble for ever; it does not get to keep the body awake.
        let mut heavy = vec![false; n];
        for &b in &self.awake { if self.bodies[b as usize].m > 0.05 { let r = find(&mut root, b) as usize; heavy[r] = true; } }
        let mut least = vec![f64::INFINITY; n];
        for &b in &self.awake {
            let k = &self.kin[b as usize];
            let bd = &mut self.bodies[b as usize];
            let turned = 1.0 - k.q.dot(bd.was.1).abs();
            // Flesh creeps and small limbs tremble a little on their joint limits; metal must be stiller.
            let (far, twist) = if let Tag::Segment { .. } = bd.tag { (0.002f64, 2.0e-4) } else { (0.0012, 3.0e-5) };
            let quiet = bd.can_sleep && (k.x - bd.was.0).length_squared() < far * far && turned < twist;
            if quiet { bd.still += dt } else { bd.still = 0.0; bd.was = (k.x, k.q); }
            let r = find(&mut root, b) as usize;
            if !heavy[r] || bd.m > 0.05 { least[r] = least[r].min(bd.still); }
        }
        let mut done: Vec<u32> = vec![];
        for r in 0..n { if least[r].is_finite() && least[r] > 0.5 { done.push(r as u32); } }
        for r in done {
            let list: Vec<u32> = self.awake.iter().copied().filter(|&b| find(&mut root, b) == r).collect();
            self.put_to_sleep(&list);
        }
    }

    pub fn ray(&mut self, o: V3, d: V3, max: f64, skip: impl Fn(&World, u32) -> bool) -> Option<RayHit> {
        self.refresh_lists();
        let ray = Ray::new(o, d);
        let mut best: Option<RayHit> = None;
        for (i, c) in self.colliders.iter().enumerate() {
            if !c.alive || skip(self, i as u32) { continue; }
            let pose = self.collider_pose(c);
            let lim = best.as_ref().map_or(max, |b| b.t);
            if let Some(h) = c.shape.cast_ray_and_get_normal(&pose, &ray, lim, true) {
                if best.as_ref().map_or(true, |b| h.time_of_impact < b.t) {
                    best = Some(RayHit { t: h.time_of_impact, collider: i as u32, body: c.body, normal: h.normal });
                }
            }
        }
        best
    }

    pub fn sweep(&self, shape: &SharedShape, from: Pose, vel: V3, max: f64, skip: impl Fn(&World, u32) -> bool) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        for (i, c) in self.colliders.iter().enumerate() {
            if !c.alive || skip(self, i as u32) { continue; }
            let pose = self.collider_pose(c);
            let opt = ShapeCastOptions { max_time_of_impact: best.as_ref().map_or(max, |b| b.t), ..Default::default() };
            if let Ok(Some(h)) = parry3d_f64::query::cast_shapes(&from, vel, &**shape, &pose, V3::ZERO, &*c.shape, opt) {
                if best.as_ref().map_or(true, |b| h.time_of_impact < b.t) {
                    best = Some(RayHit { t: h.time_of_impact, collider: i as u32, body: c.body, normal: pose.rotation * h.normal2 });
                }
            }
        }
        best
    }

    /// Order-independent fingerprint of all motion state, for determinism tests.
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |x: f64| { h ^= x.to_bits(); h = h.wrapping_mul(0x1000_0000_01b3); };
        for k in &self.kin {
            for x in [k.x.x, k.x.y, k.x.z, k.q.x, k.q.y, k.q.z, k.q.w, k.v.x, k.v.y, k.v.z, k.w.x, k.w.y, k.w.z] { eat(x); }
        }
        h
    }
}

pub const MARGIN: f64 = 0.004;
pub const L_WORLD: u32 = 1;
pub const L_PROP: u32 = 2;
pub const L_BODY: u32 = 4;
pub const L_SMALL: u32 = 8;
pub const L_GUN: u32 = 16;

fn kin_speed(kin: &[Kin], b: u32) -> f64 {
    let k = &kin[b as usize];
    k.v.length() + k.w.length() * 0.02
}

#[inline]
fn two(kin: &mut [Kin], a: u32, b: u32) -> (&mut Kin, &mut Kin) {
    let [x, y] = kin.get_disjoint_mut([a as usize, b as usize]).expect("a constraint needs two different bodies");
    (x, y)
}
