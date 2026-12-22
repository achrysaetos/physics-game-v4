use crate::body::*;
use crate::contact::*;
use crate::damage::Damage;
use crate::debris::Debris;
use crate::events::*;
use crate::grid::Grid;
use crate::gun::{self, Gun, LooseMag, LooseRound};
use crate::joint::*;
use crate::math::*;
use crate::out::Out;
use crate::person::Person;
use crate::specks::Specks;
use crate::gas::Gas;
use crate::air::Air;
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
        Rates { h: 1.0 / hz, collide: (hz / 400.0).round().max(1.0) as u64, joints: (hz / 1500.0).round().max(1.0) as u64, muscles: (hz / 1100.0).max(1.0) as u64, passes: 1 }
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
    /// The room the pairs of the search before last took up. It is megabytes, and new memory costs more than filling it.
    spare: Vec<Pair>,
    /// Contacts between sleepers, kept aside until something wakes. Saved worlds share them.
    parked: Arc<Vec<Pair>>,
    pub people: Vec<Person>,
    pub guns: Vec<Gun>,
    /// How far points are from the metal of each kind of gun, for skin that touches it.
    pub fields: Vec<Option<std::sync::Arc<crate::gun::field::Field>>>,
    pub rounds: Vec<LooseRound>,
    pub mags: Vec<LooseMag>,
    pub stands: Vec<gun::stand::Stand>,
    /// Bodies that pass through each other for now: a hand and what it is closed round, a magazine at its well.
    apart: Vec<(u32, u32)>,
    /// The last few shots, for ears.
    pub bangs: Vec<crate::person::instinct::Bang>,
    pub events: Vec<Event>,
    pub record_events: bool,
    pub rng: Rng,
    pub active: Vec<u32>,
    pub(crate) awake: Vec<u32>,
    /// What is solved together: guns and all that is tied to them at the base rate, then the rest with longer steps.
    lanes: [Lane; 2],
    awake_joints: Vec<u32>,
    statics: Arc<Grid>,
    sleepers: Arc<Grid>,
    /// Awake bodies, kept only while something small is about that may meet them.
    movers: Arc<Grid>,
    tracking: bool,
    grid_dirty: bool,
    sleep_dirty: bool,
    way: Vec<Way>,
    next_group: u32,
    pub damage: Damage,
    pub debris: Debris,
    pub specks: Specks,
    pub gas: Gas,
    pub air: Air,
    /// What lies past the shop's walls, when an area is open.
    pub out: Option<Arc<Out>>,
    /// The player's own hand, while it is at something.
    pub hand: Option<crate::hand::Hand>,
    /// Contacts that ended their first few milliseconds during this step.
    pub knocks: Vec<Knock>,
    pub rub: crate::rub::Rub,
    pub cartons: Vec<crate::carton::Carton>,
    pub pinched: Vec<crate::pinch::Pinch>,
}

/// How far a body has come, for knowing what cannot have met yet without looking.
#[derive(Clone, Copy)]
struct Way {
    /// How far its farthest point can have moved since it was made, m.
    come: f64,
    /// `come`, and what it will move before contacts are looked for again.
    soon: f64,
    /// The pairs of the last search hold until `come` passes this.
    good: f64,
    /// How far its solids reach from its centre of mass.
    reach: f64,
    at: (V3, Q),
}

#[derive(Clone, Default)]
struct Lane { bodies: Vec<u32>, joints: Vec<u32>, holds: Vec<u32>, pairs: Vec<u32> }

/// Base steps that everything but guns and what they touch is moved in one go. It divides `Rates::collide`, so that all is
/// in one moment whenever contacts are looked for.
const STRIDE: u64 = 5;
/// Up to what mass, kg, a loose thing counts as small: it trembles to rest sooner in a heap.
const SMALL: f64 = 0.25;

/// A hard landing: normal impulse, speed and the lighter mass.
#[derive(Clone, Copy, Debug)]
pub struct Knock { pub a: u32, pub b: u32, pub ca: u32, pub cb: u32, pub ma: u16, pub mb: u16, pub pos: V3, pub n: V3, pub j: f64, pub v: f64, pub m: f64 }

pub struct RayHit {
    pub t: f64,
    pub collider: u32,
    pub body: u32,
    pub normal: V3,
}

/// How far inside a face a flying thing still counts as arriving at it, m.
const SKIN: f64 = 0.004;

impl World {
    pub fn new(mats: Vec<Material>) -> Self {
        let mut w = World {
            tick: 0, rates: Rates::at(6000.0), gravity: v3(0.0, -G, 0.0), mats: Arc::new(mats),
            kin: vec![], bodies: vec![], colliders: vec![], joints: vec![], holds: vec![], pairs: vec![], spare: vec![], parked: Arc::new(vec![]), people: vec![],
            guns: vec![], fields: vec![], rounds: vec![], mags: vec![], stands: vec![], apart: vec![],
            bangs: vec![], events: vec![], record_events: true, rng: Rng::new(1), active: vec![], awake: vec![], lanes: Default::default(), awake_joints: vec![],
            statics: Arc::new(Grid::default()), sleepers: Arc::new(Grid::default()), movers: Arc::new(Grid::default()), tracking: false,
            grid_dirty: true, sleep_dirty: true, way: vec![], next_group: 1,
            damage: Damage::default(), debris: Debris::default(), specks: Specks::default(), gas: Gas::default(), air: Air::default(), knocks: vec![], rub: Default::default(), cartons: vec![], pinched: vec![], hand: None, out: None,
        };
        w.add_body(0.0, V3::ZERO, M3::ZERO, V3::ZERO, Q::IDENTITY, Tag::Static);
        w
    }

    /// Learns how far points are from a kind of gun: the bytes of its `.field` file.
    pub fn know(&mut self, kind: usize, field: &[u8]) -> bool {
        let Some(f) = crate::gun::field::Field::read(field) else { return false };
        if self.fields.len() <= kind { self.fields.resize(kind + 1, None); }
        self.fields[kind] = Some(Arc::new(f));
        true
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
            m, inertia, inv_inertia: inv, com, tag, awake: dynamic, can_sleep: true, still: 0.0, slow: false, was: (V3::ZERO, Q::IDENTITY), group: 0, easy: false,
            colliders: vec![], alive: true, wrap: None, lin_damp: 0.0, ang_damp: 0.0,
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
        let planes = shape.as_convex_polyhedron().map(|c| Arc::new(c.faces().iter().map(|f| (f.normal, f.normal.dot(c.points()[c.vertices_adj_to_face()[f.first_vertex_or_edge as usize] as usize]))).collect::<Vec<_>>()));
        let bb = shape.compute_local_aabb();
        let thick = |v: &[V3], p: &[(V3, f64)]| p.iter().all(|(n, o)| v.iter().any(|v| n.dot(*v) < o - 0.1));
        let slab = body == 0 && planes.as_ref().is_some_and(|p| thick(verts.as_ref().unwrap(), p)) && !Out::inside(local * bb.center());
        self.colliders.push(Collider { body, shape, local, mat, layer, mask, round: None, half, verts, bc: bb.center(), bh: bb.half_extents(), fibre: V3::ZERO, planes, slab, firm: 1.0, rod: false, drag: 0.0, ghost: false, alive: true });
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
        self.list_active();
        for b in touched { self.wake(b); }
    }

    /// Take a body out of the world for good. Its number is not used again.
    pub fn remove_body(&mut self, b: u32) {
        for c in self.bodies[b as usize].colliders.clone() { self.remove_collider(c); }
        for t in self.holds.iter_mut().filter(|t| t.a == b || t.b == b) { t.alive = false; }
        self.apart.retain(|p| p.0 != b && p.1 != b);
        let bd = &mut self.bodies[b as usize];
        bd.alive = false;
        bd.awake = false;
        let k = &mut self.kin[b as usize];
        k.im = 0.0;
        k.ii = M3::ZERO;
        self.awake.retain(|&x| x != b);
        for l in &mut self.lanes { l.bodies.retain(|&x| x != b); }
        self.sleep_dirty = true;
    }

    /// Bodies that are awake.
    pub fn moving(&self) -> &[u32] { &self.awake }

    pub fn keep_apart(&mut self, a: u32, b: u32) {
        let p = (a.min(b), a.max(b));
        if !self.apart.contains(&p) {
            self.apart.push(p);
            self.pairs.retain(|q| (q.a.min(q.b), q.a.max(q.b)) != p);
            self.active.clear();
            self.sleep_dirty = true;
        }
    }

    pub fn parted(&self, a: u32, b: u32) -> bool { self.apart.contains(&(a.min(b), a.max(b))) }

    pub fn let_meet(&mut self, a: u32, b: u32) {
        let n = self.apart.len();
        self.apart.retain(|p| *p != (a.min(b), a.max(b)));
        self.sleep_dirty |= self.apart.len() < n;
    }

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
        self.hurry(b);
        let k = &mut self.kin[b as usize];
        k.v += j * k.im;
        k.w += k.ii * (p - k.x).cross(j);
    }

    pub fn twist(&mut self, b: u32, j: V3) {
        if b == 0 { return; }
        self.wake(b);
        self.hurry(b);
        let k = &mut self.kin[b as usize];
        k.w += k.ii * j;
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
            b.easy = false;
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

    pub fn collider_pose(&self, c: &Collider) -> Pose { body_pose(&self.kin[c.body as usize]) * c.local }

    fn refresh_lists(&mut self) {
        if self.grid_dirty {
            let items: Vec<(u32, Aabb)> = self.bodies[0].colliders.iter().filter(|&&c| self.colliders[c as usize].alive)
                .map(|&c| { let col = &self.colliders[c as usize]; (c, col.shape.compute_aabb(&self.collider_pose(col))) }).collect();
            self.statics = Arc::new(Grid::build(&items, self.out.is_some()));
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
            self.sleepers = Arc::new(Grid::build(&items, self.out.is_some()));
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
        let changed = self.sleep_dirty || self.grid_dirty;
        self.refresh_lists();
        let span = self.rates.h * self.rates.collide as f64;
        let early = self.early();
        self.go_on(span, early, changed);
        let busy = self.busy();
        if changed || busy != self.tracking || self.awake.iter().any(|&b| { let w = &self.way[b as usize]; w.soon > w.good }) {
            self.tracking = busy;
            self.pair_up(changed, early);
        }
        let mut pairs = std::mem::take(&mut self.pairs);
        for p in pairs.iter_mut() {
            let (a, b) = (p.a as usize, p.b as usize);
            if p.clear > self.way[a].soon + self.way[b].soon + MARGIN || !(self.bodies[a].awake || self.bodies[b].awake) { continue; }
            let (ka, kb) = (self.kin_at(p.a, early), self.kin_at(p.b, early));
            let m = MARGIN + (kb.v - ka.v).length() * span * 1.5;
            let (ca, cb) = (&self.colliders[p.ca as usize], &self.colliders[p.cb as usize]);
            p.collide(ca, cb, &ka, &kb, m);
            p.met(self.tick, self.rates.h);
            // Parts of a gun run in it, so how far the gun has come says little about them.
            let runs = |b: usize| matches!(self.bodies[b].tag, Tag::Gun(_));
            p.clear = if p.pts.is_empty() && !runs(a) && !runs(b) { p.gap(ca, cb, &ka, &kb) + self.way[a].come + self.way[b].come } else { 0.0 };
        }
        self.pairs = pairs;
        self.list_active();
    }

    /// Keeps the account of how far every waking body has come.
    fn go_on(&mut self, span: f64, early: f64, changed: bool) {
        let new = Way { come: 0.0, soon: 0.0, good: 0.0, reach: 0.0, at: (V3::ZERO, Q::IDENTITY) };
        self.way.resize(self.bodies.len(), new);
        for &b in &self.awake {
            let k = if early > 0.0 { self.kin_at(b, early) } else { self.kin[b as usize] };
            let w = &mut self.way[b as usize];
            if changed {
                w.reach = self.bodies[b as usize].colliders.iter().map(|&c| { let c = &self.colliders[c as usize]; (c.local.translation + c.local.rotation * c.bc).length() + c.bh.length() }).fold(0.0, f64::max);
            }
            let turn = Q::from_xyzw(k.q.x - w.at.1.x, k.q.y - w.at.1.y, k.q.z - w.at.1.z, k.q.w - w.at.1.w).length();
            w.come += (k.x - w.at.0).length() + 2.0 * turn.min(2.0) * w.reach;
            w.at = (k.x, k.q);
            w.soon = w.come + 1.5 * span * (k.v.length() + k.w.length() * w.reach);
        }
    }

    /// Some of the solids of `b` have moved in it by up to `shift`.
    pub(crate) fn reshaped(&mut self, b: u32, shift: f64) {
        let Some(w) = self.way.get_mut(b as usize) else { return };
        w.come += shift;
        w.reach += shift;
    }

    /// Lists what may meet before anything has moved further than is allowed for here.
    fn pair_up(&mut self, changed: bool, early: f64) {
        if changed && !self.parked.is_empty() {
            let mut all = std::mem::take(&mut self.pairs);
            all.append(&mut Arc::unwrap_or_clone(std::mem::take(&mut self.parked)));
            all.sort_by_key(|p| p.key);
            self.pairs = all;
        }
        let mut boxes: Vec<(f64, f64, u32, Aabb)> = Vec::with_capacity(self.awake.len());
        for &b in &self.awake {
            let k = self.kin_at(b, early);
            let w = &mut self.way[b as usize];
            // Small things lie in heaps, where a wide search finds everything in the heap.
            let (least, times) = if w.reach < 0.06 { (0.001, 1.0) } else { (0.006, 3.0) };
            let room = least + times * (w.soon - w.come);
            w.good = w.come + room;
            let m = 0.5 * MARGIN + room;
            for &c in &self.bodies[b as usize].colliders {
                let col = &self.colliders[c as usize];
                if !col.alive { continue; }
                let r = k.rot * M3::from_quat(col.local.rotation);
                let c0 = k.x + k.rot * col.local.translation + r * col.bc;
                let e = r.x_axis.abs() * col.bh.x + r.y_axis.abs() * col.bh.y + r.z_axis.abs() * col.bh.z + V3::splat(m);
                boxes.push((c0.x - e.x, c0.x + e.x, c, Aabb::new(c0 - e, c0 + e)));
            }
        }
        boxes.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.2.cmp(&q.2)));
        if self.tracking { self.movers = Arc::new(Grid::build(&boxes.iter().map(|b| (b.2, b.3)).collect::<Vec<_>>(), self.out.is_some())); }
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

        let mut old = std::mem::take(&mut self.pairs);
        let mut out = std::mem::take(&mut self.spare);
        out.reserve(keys.len() + 16);
        // A pair is a kilobyte or two. Cloned, it is copied once, straight to its place, and only as many points as it has.
        let mut oi = old.iter().peekable();
        let resting = |w: &World, p: &Pair| !w.bodies[p.a as usize].awake && !w.bodies[p.b as usize].awake;
        for (key, lo, hi) in keys {
            while let Some(p) = oi.next_if(|p| p.key < key) { if resting(self, p) { out.push(p.clone()); } }
            if let Some(p) = oi.next_if(|p| p.key == key) { out.push(p.clone()); continue; }
            let (ca, cb) = (&self.colliders[lo as usize], &self.colliders[hi as usize]);
            let mut p = Pair::new(key, lo, hi, ca, cb, &self.mats);
            if let (Tag::Segment { person: x, seg: s }, Tag::Segment { person: y, seg: t }) = (self.bodies[ca.body as usize].tag, self.bodies[cb.body as usize].tag) { if x == y { p.give = crate::person::flesh_give(s, t); } }
            out.push(p);
        }
        for p in oi { if resting(self, p) { out.push(p.clone()); } }
        if changed {
            let (mut parked, live): (Vec<Pair>, Vec<Pair>) = out.into_iter().partition(|p| resting(self, p));
            parked.retain(|p| !p.pts.is_empty());
            self.parked = Arc::new(parked);
            out = live;
        }
        self.pairs = out;
        old.clear();
        self.spare = old;
    }

    fn list_active(&mut self) {
        self.active.clear();
        let mut lanes = std::mem::take(&mut self.lanes);
        for l in &mut lanes { for v in [&mut l.bodies, &mut l.joints, &mut l.holds, &mut l.pairs] { v.clear(); } }
        self.mark_easy();
        for &b in &self.awake { lanes[self.bodies[b as usize].easy as usize].bodies.push(b); }
        let bodies = &self.bodies;
        let easy = |a: u32, b: u32| [a, b].iter().any(|&b| bodies[b as usize].easy && bodies[b as usize].awake);
        let steps = |easy: bool| if easy { STRIDE as f64 } else { 1.0 };
        for &i in &self.awake_joints {
            let j = &mut self.joints[i as usize];
            let e = easy(j.a, j.b);
            j.pace(steps(e));
            lanes[e as usize].joints.push(i);
        }
        for (i, t) in self.holds.iter_mut().enumerate().filter(|(_, t)| t.alive) {
            let e = easy(t.a, t.b);
            t.pace(steps(e));
            lanes[e as usize].holds.push(i as u32);
        }
        for (i, p) in self.pairs.iter_mut().enumerate() {
            if p.pts.is_empty() || !(bodies[p.a as usize].awake || bodies[p.b as usize].awake) { continue; }
            let e = easy(p.a, p.b);
            p.pace(steps(e));
            self.active.push(i as u32);
            lanes[e as usize].pairs.push(i as u32);
        }
        self.lanes = lanes;
    }

    /// Everything is moved in longer steps but guns, magazines, rounds, what the player's own hand is at, and all that is tied to those or touches them.
    /// Only a round against somebody's body goes along with that: it is soft there, and he is much more work than it is.
    /// One that comes near takes the other, and all that hangs together with it, back to full rate at once.
    fn mark_easy(&mut self) {
        let start = self.tick % self.stride() == 0;
        let (long, early) = (self.stride() > 1, self.early());
        let was: Vec<u32> = if early > 0.0 { self.awake.iter().copied().filter(|&b| self.bodies[b as usize].easy).collect() } else { vec![] };
        for &b in &self.awake {
            let bd = &mut self.bodies[b as usize];
            bd.easy = long && (start || bd.easy) && !matches!(bd.tag, Tag::Gun(_) | Tag::Magazine(_) | Tag::Round(_));
        }
        if let Some(b) = self.hand.as_ref().map(|h| h.on(self)) { self.bodies[b as usize].easy = false; }
        let near: Vec<(u32, u32)> = self.pairs.iter().filter(|p| !p.pts.is_empty()).map(|p| (p.a, p.b))
            .chain(self.holds.iter().filter(|t| t.alive).map(|t| (t.a, t.b)))
            .chain(self.awake_joints.iter().map(|&j| { let j = &self.joints[j as usize]; (j.a, j.b) }))
            .filter(|&(a, b)| self.bodies[a as usize].awake && self.bodies[b as usize].awake && a != 0 && b != 0).collect();
        if long && start {
            let limb = |b: u32| matches!(self.bodies[b as usize].tag, Tag::Segment { .. });
            let brass = |b: u32| matches!(self.bodies[b as usize].tag, Tag::Round(_));
            let with: Vec<u32> = near.iter().filter_map(|&(a, b)| if limb(a) && brass(b) { Some(b) } else if limb(b) && brass(a) { Some(a) } else { None }).collect();
            for b in with { self.bodies[b as usize].easy = true; }
        }
        let mut spread = true;
        while std::mem::take(&mut spread) {
            for &(a, b) in &near {
                let (x, y) = (self.bodies[a as usize].easy, self.bodies[b as usize].easy);
                if x != y { self.bodies[if x { a } else { b } as usize].easy = false; spread = true; }
            }
        }
        for b in was { if !self.bodies[b as usize].easy { self.turn_back(b, early); } }
    }

    /// Puts a thing that has been moved ahead back to where it is now.
    fn turn_back(&mut self, b: u32, early: f64) {
        self.bodies[b as usize].easy = true;
        self.kin[b as usize] = self.kin_at(b, early);
        self.bodies[b as usize].easy = false;
        self.kin[b as usize].v -= self.gravity * (early * self.rates.h);
    }

    /// Something struck it: full rate from this step on. For a limb, which shares a blow with the whole body, half a millisecond makes no difference.
    fn hurry(&mut self, b: u32) {
        let bd = &self.bodies[b as usize];
        if !bd.easy || matches!(bd.tag, Tag::Segment { .. }) { return; }
        let early = self.early();
        self.turn_back(b, early);
        self.sleep_dirty = true;
    }

    fn stride(&self) -> u64 { if self.rates.collide % STRIDE == 0 { STRIDE } else { 1 } }

    /// Base steps until what takes long steps is moved again: how far it is ahead of the world.
    fn early(&self) -> f64 { let s = self.stride(); ((s - self.tick % s) % s) as f64 }

    /// A body now, taken back along its way if it has already been moved further.
    fn kin_at(&self, b: u32, early: f64) -> Kin {
        let mut k = self.kin[b as usize];
        if early > 0.0 && self.bodies[b as usize].easy && self.bodies[b as usize].awake {
            let t = early * self.rates.h;
            k.x -= k.v * t;
            k.q = integrate_q(k.q, k.w, -t);
            k.rot = M3::from_quat(k.q);
        }
        k
    }

    /// A body as it is now, though it may have been moved further already.
    pub fn now(&self, b: u32) -> Kin { self.kin_at(b, self.early()) }

    /// Where the authoring frame of a body is now, for eyes.
    pub fn shown(&self, b: u32) -> (V3, Q) {
        let k = self.now(b);
        (k.x - k.q * self.bodies[b as usize].com, k.q)
    }

    /// Bullets, pieces or specks are in the air.
    fn busy(&self) -> bool { !self.damage.idle() || self.debris.moving() > 0 || self.specks.moving() > 0 }

    pub fn step(&mut self) {
        let h = self.rates.h;
        crate::person::instinct::look_about(self);
        let mut people = std::mem::take(&mut self.people);
        for p in people.iter_mut() { p.update(self); }
        self.people = people;
        gun::stand::step(self);
        gun::step(self);
        crate::hand::step(self);
        if self.tick % self.rates.collide == 0 { crate::pinch::step(self); crate::carton::step(self); }
        if self.tick % self.rates.collide == 0 || self.sleep_dirty || self.grid_dirty { self.collide(); }
        self.solve(h);
        self.tick += 1;
        crate::soft::step(self);
        if self.tick % ((0.02 / h) as u64).max(1) == 0 { self.rest(0.02); }
        if self.record_events && self.tick % ((h.recip() / 240.0) as u64).max(1) == 0 { self.slides(); }
        if !self.tracking && self.busy() { self.collide(); }
        crate::rub::step(self);
        let mut d = std::mem::take(&mut self.damage);
        d.step(self);
        self.damage = d;
        let mut c = std::mem::take(&mut self.debris);
        c.step(self);
        self.debris = c;
        let mut s = std::mem::take(&mut self.specks);
        s.step(self);
        // Anything thrown up while they were being moved joins them now.
        for x in std::mem::take(&mut self.specks).all { s.add(self.tick, x); }
        self.specks = s;
        crate::gas::step(self);
        let mut a = std::mem::take(&mut self.air);
        a.step(self);
        self.air = a;
        if self.tracking && !self.busy() { self.movers = Arc::new(Grid::default()); self.tracking = false; }
    }

    fn solve(&mut self, h: f64) {
        let stride = self.stride();
        let mut waking: Vec<u32> = vec![];
        let lanes = std::mem::take(&mut self.lanes);
        if self.tick % stride == 0 && !lanes[1].bodies.is_empty() { self.solve_lane(&lanes[1], h * stride as f64, true, &mut waking); }
        self.solve_lane(&lanes[0], h, false, &mut waking);
        self.lanes = lanes;
        for b in waking { self.wake(b); }
    }

    fn solve_lane(&mut self, lane: &Lane, h: f64, long: bool, waking: &mut Vec<u32>) {
        for &b in &lane.bodies {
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
        // In long steps a second sweep over the joints keeps a chain of limbs calm though each is held tighter for the length of its step.
        let (fresh, sweeps, every, tight) = if long { (true, 2, false, 0.2) } else { (self.tick % self.rates.joints == 0, self.rates.passes, true, 0.12) };
        let jr = JointRates { h, point_hz: (tight / h).min(600.0), stop_hz: (0.04 / h).min(60.0) };
        let kin = &mut self.kin;
        for &j in &lane.joints {
            let j = &mut self.joints[j as usize];
            let (a, b) = two(kin, j.a, j.b);
            if fresh { j.prepare(a, b, &jr); }
            j.warm(a, b);
        }
        for &t in &lane.holds {
            let t = &mut self.holds[t as usize];
            if !t.alive { continue; }
            let (a, b) = two(kin, t.a, t.b);
            t.warm(a, b);
        }
        for &i in &lane.pairs {
            let p = &mut self.pairs[i as usize];
            let (a, b) = two(kin, p.a, p.b);
            p.warm(a, b, &self.colliders[p.ca as usize], &self.colliders[p.cb as usize]);
        }
        for &t in &lane.holds {
            let t = &mut self.holds[t as usize];
            if !t.alive { continue; }
            let (a, b) = two(kin, t.a, t.b);
            t.solve(a, b, h);
        }
        let joints = &lane.joints;
        let n = joints.len();
        for pass in 0..sweeps {
            for i in 0..n {
                // Alternate sweep direction so error does not pile up at one end of a chain.
                let i = if (self.tick + pass) & 1 == 0 { n - 1 - i } else { i };
                let j = &mut self.joints[joints[i] as usize];
                let (a, b) = two(kin, j.a, j.b);
                j.solve(a, b, &jr);
            }
            if pass + 1 < sweeps && !every { continue; }
            for &i in &lane.pairs {
                let p = &mut self.pairs[i as usize];
                let (a, b) = two(kin, p.a, p.b);
                p.solve(a, b, h);
            }
        }
        for &i in &lane.pairs {
            let p = &mut self.pairs[i as usize];
            let (a, b) = (&kin[p.a as usize], &kin[p.b as usize]);
            p.finish(a, b, h);
            if p.hit_t > 0.003 {
                if p.hit_v > 0.08 {
                    let (ma, mb) = (self.bodies[p.a as usize].m, self.bodies[p.b as usize].m);
                    let m = if ma == 0.0 { mb } else if mb == 0.0 { ma } else { ma.min(mb) };
                    let at = p.pts.iter().find(|q| q.touching).unwrap_or(&p.pts[0]);
                    let pos = kin[p.a as usize].x + at.ra;
                    if p.hit_v > 0.6 { self.knocks.push(Knock { a: p.a, b: p.b, ca: p.ca, cb: p.cb, ma: p.ma, mb: p.mb, pos, n: p.n, j: p.hit_j, v: p.hit_v, m }); }
                    if self.record_events {
                        let s = if ma != 0.0 && (mb == 0.0 || ma <= mb) { p.a } else { p.b } as usize;
                        let along = self.bodies[s].along(kin[s].rot.transpose() * (pos - kin[s].x));
                        self.events.push(Event::new(IMPACT, self.tick, p.a, p.b, p.ma, p.mb, pos, p.n, [p.hit_j, p.hit_v, m, along]));
                    }
                }
                p.hit_t = -1.0;
                p.hit_v = 0.0;
            }
            // Disturb a sleeper only when something really pushes it.
            for (s, o) in [(p.a, p.b), (p.b, p.a)] {
                let sb = &self.bodies[s as usize];
                if s != 0 && !sb.awake && p.touching {
                    let push = p.load() / self.rates.h;
                    let speed = kin_speed(kin, o);
                    if speed > 0.12 || (push * kin[o as usize].im > 0.0 && push > 0.25 * sb.m * G && speed > 0.03) { waking.push(s); }
                }
            }
        }
        for &b in &lane.bodies {
            let k = &mut self.kin[b as usize];
            k.x += k.v * h;
            k.q = integrate_q(k.q, k.w, h);
            k.rot = M3::from_quat(k.q);
        }
        for &j in &lane.joints {
            let j = &mut self.joints[j as usize];
            let (a, b) = (&self.kin[j.a as usize], &self.kin[j.b as usize]);
            j.finish(a, b, h);
        }
    }

    fn slides(&mut self) {
        let win = 1.0 / 240.0;
        for &i in &self.active {
            let p = &mut self.pairs[i as usize];
            let f = p.slide_n / win;
            if p.slide_n > 0.0 && p.touching {
                let v = p.slide_v / p.slide_n;
                let more = f - p.slide_f;
                // Soles, cloth and flesh are heard for as long as they take up weight, not only when they slip.
                let presses = p.hz <= 140.0 && more.abs() > 4.0 + 0.1 * f;
                let pos = self.kin[p.a as usize].x + p.pts[0].ra;
                // Of a hundred screws that shift in a heap, the few that really scrape are heard.
                let crumb = |b: u32| b != 0 && self.bodies[b as usize].m < 0.01 && matches!(self.bodies[b as usize].tag, Tag::Prop(_));
                let faint = if crumb(p.a) || crumb(p.b) { 0.02 } else { 0.0 };
                if (v > 0.03 && f > 0.01 && f * v >= faint) || presses {
                    self.events.push(Event::new(SLIDE, self.tick, p.a, p.b, p.ma, p.mb, pos, p.n, [f, v, more, win]));
                } else if p.crr > 0.0 && p.flat.is_some() {
                    let w = (self.kin[p.b as usize].w - self.kin[p.a as usize].w).length();
                    let r = self.colliders[p.ca as usize].round.or(self.colliders[p.cb as usize].round).map_or(0.005, |r| r.r0);
                    if w * r > 0.01 && f * w * r >= faint * 0.05 { self.events.push(Event::new(ROLL, self.tick, p.a, p.b, p.ma, p.mb, pos, p.n, [f, w * r, r, win])); }
                }
            }
            p.slide_f = f;
            p.slide_n = 0.0;
            p.slide_v = 0.0;
        }
    }

    /// Take away what has fallen off the edge of the world. Someone who has lies still there, out of sight.
    fn lose(&mut self) {
        let Some(pit) = self.out.as_ref().map(|o| o.pit) else { return };
        let gone: Vec<u32> = self.awake.iter().copied().filter(|&b| self.kin[b as usize].x.y < pit).collect();
        for b in gone {
            if !self.bodies[b as usize].alive { continue; }
            let whole = match self.bodies[b as usize].tag {
                Tag::Segment { person, .. } => {
                    let mut p = self.people[person as usize].clone();
                    p.set_tone(self, 0.0);
                    p.set_brain(None);
                    (p.shooter, p.instinct) = (None, None);
                    let all = p.seg.to_vec();
                    self.people[person as usize] = p;
                    all
                }
                _ => vec![b],
            };
            for b in whole { self.remove_body(b); let k = &mut self.kin[b as usize]; k.v = V3::ZERO; k.w = V3::ZERO; }
        }
    }

    /// Nobody walks off the edge of the world, or down anything deeper than a step, of their own accord.
    fn stop_short(&mut self) {
        let Some(o) = &self.out else { return };
        for i in 0..self.people.len() {
            let (p, v) = (&self.people[i], self.people[i].cmd.vel);
            let speed = v[0].hypot(v[1]);
            if speed < 0.05 { continue; }
            let c = p.com(self).0;
            let k = (0.45 + 0.35 * speed) / speed;
            let to = v3(c.x + v[0] * k, c.y, c.z + v[1] * k);
            if Out::inside(c) || Out::inside(to) || o.ground(to.x, to.z).is_some_and(|g| g > p.balance.floor - 0.35) { continue; }
            self.people[i].cmd.vel = [0.0; 2];
            self.people[i].cmd.anchor = [c.x, c.z];
        }
    }

    /// Put quiet islands to sleep.
    fn rest(&mut self, dt: f64) {
        self.lose();
        self.stop_short();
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
        let mut borne = vec![false; n];
        for &i in &self.active { let p = &self.pairs[i as usize]; if p.touching { borne[p.a as usize] = true; borne[p.b as usize] = true; } }
        let mut least = vec![f64::INFINITY; n];
        for &b in &self.awake {
            let k = &self.kin[b as usize];
            let bd = &mut self.bodies[b as usize];
            let turned = 1.0 - k.q.dot(bd.was.1).abs();
            // Flesh creeps and small limbs tremble a little on their joint limits; metal must be stiller.
            let (far, twist) = if let Tag::Segment { .. } = bd.tag { (0.002f64, 2.0e-4) } else { (0.0012, 3.0e-5) };
            let quiet = bd.can_sleep && (k.x - bd.was.0).length_squared() < far * far && turned < twist;
            if quiet { bd.still += dt } else { bd.slow = bd.still >= 0.5; bd.still = 0.0; bd.was = (k.x, k.q); }
            // Slack flesh swallows a small tremble instead of handing it on from joint to joint.
            if let Tag::Segment { .. } = bd.tag { let d = if quiet && bd.still > 0.1 { 8.0 } else { 0.0 }; bd.lin_damp = d; bd.ang_damp = d; }
            // So do screws in a heap, each of which leans on several others.
            if let (Tag::Prop(_), true) = (bd.tag, bd.m < SMALL) {
                let d = if borne[b as usize] && k.v.length() < 0.03 && k.w.length() < 4.0 { 15.0 } else { 0.0 };
                bd.lin_damp = d; bd.ang_damp = d;
            }
            let r = find(&mut root, b) as usize;
            if !heavy[r] || bd.m > 0.05 { least[r] = least[r].min(bd.still + if bd.slow { 0.5 } else { 0.0 }); }
        }
        let mut done: Vec<u32> = vec![];
        for r in 0..n { if least[r].is_finite() && least[r] > 0.5 { done.push(r as u32); } }
        for r in done {
            let list: Vec<u32> = self.awake.iter().copied().filter(|&b| find(&mut root, b) == r).collect();
            self.put_to_sleep(&list);
        }
    }

    /// First collider a ray meets that `real(collider, distance)` accepts. `normal` is zero when it starts inside one.
    /// Uses the lists of the last collision pass, so it is only for use between steps of a running world.
    pub fn cast(&self, o: V3, d: V3, max: f64, real: impl Fn(u32, f64) -> bool) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        let mut seen: arrayvec::ArrayVec<u32, 64> = arrayvec::ArrayVec::new();
        let test = |c: u32, best: &mut Option<RayHit>| {
            let col = &self.colliders[c as usize];
            if !col.alive || col.ghost { return; }
            let pose = self.collider_pose(col);
            let lim = best.as_ref().map_or(max, |b| b.t);
            let ray = Ray::new(o, d);
            let Some(h) = col.shape.cast_ray_and_get_normal(&pose, &ray, lim, true) else { return };
            let t = h.time_of_impact;
            if t > lim || (best.is_some() && t >= lim) { return; }
            let normal = if t > 1e-9 { h.normal } else {
                // Leaving one solid must not count as entering it again.
                if self.ray_out(c, o, d).map_or(true, |x| x.0 < 1e-3) { return; }
                // Layers of a wall lie face to face, so what comes out of one starts a hair inside the next.
                let (deep, n) = col.surface(pose.rotation.inverse() * (o - pose.translation));
                let n = pose.rotation * n;
                if deep > -SKIN && n.dot(d) < 0.0 { n } else { V3::ZERO }
            };
            if real(c, t) { *best = Some(RayHit { t, collider: c, body: col.body, normal }); }
        };
        // Long rays are looked up in short stretches, so that the grid stays useful.
        let n = (max / 0.5).ceil().max(1.0) as usize;
        for i in 0..n {
            let (s, e) = (max * i as f64 / n as f64, max * (i + 1) as f64 / n as f64);
            if best.as_ref().map_or(false, |b| b.t < s) { break; }
            let (p, q) = (o + d * s, o + d * e);
            let bb = Aabb::new(p.min(q) - V3::splat(1e-6), p.max(q) + V3::splat(1e-6));
            for g in [&self.statics, &self.sleepers, &self.movers] {
                g.query(&bb, |c| if !seen.contains(&c) { let _ = seen.try_push(c); test(c, &mut best); });
            }
        }
        best
    }

    /// Colliders whose boxes meet this one, some of them more than once.
    pub fn around(&self, bb: &Aabb, mut f: impl FnMut(u32)) {
        for g in [&self.statics, &self.sleepers, &self.movers] { g.query(bb, &mut f); }
    }

    /// Distance to the far side of a collider and its outward normal, for a ray that starts inside it.
    pub fn ray_out(&self, c: u32, o: V3, d: V3) -> Option<(f64, V3)> {
        let col = &self.colliders[c as usize];
        let pose = self.collider_pose(col);
        if let Some(e) = col.half {
            let r = pose.rotation.inverse();
            let (p, v) = (r * (o - pose.translation), r * d);
            let mut best = (f64::INFINITY, V3::ZERO);
            for k in 0..3 {
                if v[k].abs() < 1e-12 { continue; }
                let t = (e[k] * v[k].signum() - p[k]) / v[k];
                if t < best.0 { let mut n = V3::ZERO; n[k] = v[k].signum(); best = (t, n); }
            }
            return (best.0 >= 0.0 && best.0.is_finite()).then(|| (best.0, pose.rotation * best.1));
        }
        let h = col.shape.cast_ray_and_get_normal(&pose, &Ray::new(o, d), 100.0, false)?;
        let n = if h.normal.dot(d) < 0.0 { -h.normal } else { h.normal };
        Some((h.time_of_impact, n))
    }

    /// The open air and ground, if that is where a point is.
    pub fn outside(&self, p: V3) -> Option<&Out> { self.out.as_deref().filter(|_| !Out::inside(p)) }

    /// Has this fallen off the edge of the world? The shop alone has none.
    pub fn lost(&self, p: V3) -> bool { self.out.as_ref().is_some_and(|o| p.y < o.pit) }

    /// Height of what is under a point, no more than `down` below it, that will not move: ground, floors, steps, walls. Glass does not count.
    pub fn under(&self, p: V3, down: f64) -> Option<f64> {
        self.cast(p, -V3::Y, down, |c, _| { let c = &self.colliders[c as usize]; c.body == 0 && !crate::damage::stuff(c.mat).is_glass() }).map(|h| p.y - h.t)
    }

    /// Is a small ball of the room's fabric at this point?
    pub fn filled(&self, p: V3, r: f64) -> bool {
        let mut any = false;
        let bb = Aabb::new(p - V3::splat(r), p + V3::splat(r));
        self.statics.query(&bb, |c| {
            if any { return; }
            let col = &self.colliders[c as usize];
            any = col.shape.distance_to_point(&self.collider_pose(col), p, true) < r * 0.5;
        });
        any
    }

    /// Asks every collider, so it needs no lists and may be used at any time.
    pub fn ray(&self, o: V3, d: V3, max: f64, skip: impl Fn(&World, u32) -> bool) -> Option<RayHit> {
        let ray = Ray::new(o, d);
        let mut best: Option<RayHit> = None;
        let end = o + d * max;
        let bb = Aabb::new(o.min(end) - V3::splat(1e-6), o.max(end) + V3::splat(1e-6));
        let mut near: Vec<u32> = vec![];
        for g in [&self.statics, &self.sleepers] { g.query(&bb, |c| near.push(c)); }
        for &b in &self.awake { near.extend(&self.bodies[b as usize].colliders); }
        // The first of two that are equally far wins, so they are asked in order.
        near.sort_unstable();
        near.dedup();
        for i in near {
            let c = &self.colliders[i as usize];
            if !c.alive || skip(self, i) { continue; }
            let pose = self.collider_pose(c);
            let lim = best.as_ref().map_or(max, |b| b.t);
            if let Some(h) = c.shape.cast_ray_and_get_normal(&pose, &ray, lim, true) {
                if best.as_ref().map_or(true, |b| h.time_of_impact < b.t) {
                    best = Some(RayHit { t: h.time_of_impact, collider: i, body: c.body, normal: h.normal });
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
        for s in self.people.iter().filter_map(|p| p.soft.as_ref()) { s.eat(&mut eat); }
        for f in self.people.iter().filter_map(|p| p.flesh.as_ref()) { f.eat(&mut eat); }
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
