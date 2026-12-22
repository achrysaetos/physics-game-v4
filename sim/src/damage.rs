//! Bullets in the shared world, and everything they and hard falls leave behind: scars, broken glass,
//! loose pieces and stains. All of it lives in the world and is cloned with it.
use crate::body::*;
use crate::events::*;
use crate::math::*;
use crate::person::harm;
use crate::specks::Speck;
pub use crate::specks::place;
use crate::world::*;
use failure::glass::{Pane, PaneSpec, Shard, Shed};
use failure::{Bond, Bullet, Edge, Exit, Frame, Hit, Kind, Material as Stuff, Outcome, Response, Scar};
use parry3d_f64::bounding_volume::Aabb;
use parry3d_f64::shape::SharedShape;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const PERSON_MARK: i32 = 100_000;
pub const MARK_BLOOD: u32 = 6;
pub const MARK_SMEAR: u32 = 7;
/// Powder heaped up under a hole in a sack. `depth` is its height, `t` points away from the sack.
pub const MARK_SPILL: u32 = 10;
/// How long a sack goes on running, s, and how many times in between the heap below it is made bigger.
const RUNS: f64 = 1.3;
const HEAPED: u32 = 24;
/// Grains seen falling out of a sack, a second.
const TRICKLE: f64 = 140.0;
/// Loose pieces smaller than this across stay particles.
const PIECE: f64 = 0.007;

/// What leaves a gun, in world coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Muzzle {
    pub kind: Kind,
    /// Row of the gun: 0 pistol, 1 carbine, 2 shotgun.
    pub gun: u32,
    /// Seconds after the start of the base step.
    pub dt: f64,
    pub pos: V3,
    pub dir: V3,
    /// Velocity of the bullet, or of the middle of the load, including the motion of the gun.
    pub vel: V3,
    pub gas_mass: f64,
    pub gas_pressure: f64,
    pub gas_temperature: f64,
}

#[derive(Clone, Debug)]
pub struct Flying {
    pub b: Bullet,
    /// Time still to spend inside what it is passing through.
    pub wait: f64,
    pub id: u32,
    /// The hole it came out of last: where, which way that face looks, and how wide.
    pub left: Option<(V3, V3, f64)>,
}

/// A permanent hole, crater or dent. `scar` is in the space of `body`, or in the world for -1.
#[derive(Debug)]
pub struct Mark3 { pub name: u64, pub scar: Scar, pub body: i32, pub prop: i32, pub mat: u16, pub geometry: failure::Geometry }

#[derive(Debug)]
pub enum Look { Mesh(failure::Mesh), Raft(Shard) }
/// Where a piece broke off: the frame of the hit, in the space of the prop or of the room, and the piece in that frame.
#[derive(Clone, Copy, Debug)]
pub struct Origin { pub prop: i32, pub face: Frame, pub lay: Frame }
/// The look of a loose piece. One with `from` still wears the face it had there, on its `Layer::Face`.
#[derive(Debug)]
pub struct Def { pub name: u64, pub mat: u16, pub look: Look, pub from: Option<Origin> }

#[derive(Clone, Debug)]
pub struct Sheet {
    pub pane: Arc<Pane>,
    pub collider: u32,
    /// `Damage::defs` of each shard in the pane.
    pub defs: Vec<u32>,
    /// Colliders of annealed shards still standing in the frame.
    pub standing: Vec<(usize, u32)>,
    pub crazed_at: f64,
    crazed: f64,
    told: bool,
}

/// A flat stain. `body` is -1 for the room, a body id, or a person's segment (`PERSON_MARK`).
#[derive(Clone, Copy, Debug)]
pub struct Mark { pub kind: u32, pub body: i32, pub pos: V3, pub n: V3, pub t: V3, pub size: f64, pub depth: f64, pub seed: f64 }

/// A sack running out by a hole onto the heap that is `marks[heap]`.
#[derive(Clone, Copy, Debug)]
pub struct Leak { at: V3, n: V3, heap: u32, since: f64, full: f64 }

#[derive(Clone, Default)]
pub struct Damage {
    leaks: Vec<Leak>,
    pub flying: Vec<Flying>,
    pub scars: Vec<Arc<Mark3>>,
    /// Scars by collider, so that a second bullet finds the first one's hole.
    holes: BTreeMap<u32, Vec<u32>>,
    pub panes: Vec<Sheet>,
    /// The panes that are cracking or shedding now.
    restless: BTreeSet<usize>,
    pub defs: Vec<Arc<Def>>,
    pub marks: Vec<Mark>,
    /// Paths of recent bullets for the physics overlay: bullet id, from, to.
    pub paths: Vec<(u32, V3, V3)>,
    pub rng: Option<failure::Rng>,
    shots: u32,
}

/// Coats thinner than this are stuck to what lies within `SEAM` behind them.
const COAT: f64 = 0.035;
const SEAM: f64 = 1.2e-3;
type Stack = arrayvec::ArrayVec<u32, 3>;
fn stony(mat: u16) -> bool { matches!(stuff(mat), Stuff::Concrete | Stuff::Brick | Stuff::Plaster | Stuff::Tile) }

/// What a bullet met.
enum Met { Solid(u32), Glass(usize) }
struct Meeting { t: f64, normal: V3, what: Met }

impl World {
    /// A shot leaves the barrel. The gun must already have taken the opposite momentum.
    pub fn fire(&mut self, m: &Muzzle) {
        let d = &mut self.damage;
        let rng = d.rng.get_or_insert_with(|| failure::Rng::new(0x51ab));
        let load = if m.kind == Kind::Buck { Bullet::buckshot(m.pos, m.vel.normalize(), m.vel.length(), rng) } else { vec![Bullet::fired(m.kind, m.pos, m.vel, rng)] };
        d.shots += 1;
        for b in load { d.flying.push(Flying { b, wait: m.dt, id: d.shots, left: None }); }
        // Muzzle flash differs from shot to shot: how much of the leftover powder gas relights is close to chance.
        let relight = rng.f();
        let joules = 3200.0 * m.gas_mass * (0.25 + 5.0 * relight.powi(5)) * exp(0.35 * rng.gauss());
        let light = crate::gas::Light { joules, kelvin: rng.range(1950.0, 2300.0), relight };
        self.gas.shot(self.tick, d.shots, m, light);
        self.events.push(Event::new(MUZZLE, self.tick, m.gun, 0, 0, 0, m.pos, m.dir, [m.gun as f64, m.gas_pressure, m.gas_mass, m.vel.length()]));
        if self.bangs.len() > 7 { self.bangs.remove(0); }
        self.bangs.push(crate::person::instinct::Bang { tick: self.tick, at: m.pos });
        crate::gas::sweep(self, m);
    }

    /// Finds what a thin coat is stuck to and returns those colliders, nearest first.
    fn bonds(&self, c: u32, at: V3, n: V3, h: &mut Hit) -> Stack {
        let mut stack = Stack::new();
        if !matches!(h.material, Stuff::Plaster | Stuff::Tile) { return stack; }
        let body = self.colliders[c as usize].body;
        let mut depth = 0.0;
        let mut top = c;
        while !stack.is_full() {
            let Some(e) = self.ray_out(top, at - n * (depth + SEAM), -n) else { break };
            depth += SEAM + e.0;
            if depth > COAT { break; }
            let p = at - n * (depth + SEAM);
            let mut under = None;
            self.around(&Aabb::new(p, p), |k| {
                let col = &self.colliders[k as usize];
                if under.is_none() && k != top && col.alive && !col.ghost && col.body == body && stony(col.mat) && col.shape.contains_point(&self.collider_pose(col), p) { under = Some(k); }
            });
            let Some(k) = under else { break };
            h.bonds[stack.len()] = Some(Bond { depth, material: stuff(self.colliders[k as usize].mat) });
            stack.push(k);
            top = k;
        }
        stack
    }

    /// Finds where the struck face ends in open air within a hand's width.
    fn edges(&self, c: u32, at: V3, h: &mut Hit) {
        if !stony(self.colliders[c as usize].mat) || h.material == Stuff::Tile { return; }
        let f = Frame::on(at, h.normal, V3::Y.cross(h.normal));
        let mut n = 0;
        for d in [f.u, -f.u, f.v, -f.v] {
            // Past a bevel, if the edge was given one.
            let Some((t, normal)) = [2e-3, 0.02].into_iter().filter_map(|deep| self.ray_out(c, at - h.normal * deep, d)).find(|(_, n)| n.dot(h.normal).abs() < 0.1) else { continue };
            let slant = normal.dot(d);
            if n < 2 && t * slant < 0.08 && slant > 0.5 && !self.filled(at - h.normal * 6e-3 + d * (t + 3e-3), 1e-3) {
                h.edges[n] = Some(Edge { normal, dist: t * slant });
                n += 1;
            }
        }
    }

    /// Where a ray that starts inside a collider leaves it and everything it is bonded to.
    fn exit_all(&self, c: u32, stack: &[u32], o: V3, d: V3) -> Option<Exit> {
        let mut e = self.exit(c, o, d)?;
        for &k in stack {
            let p = o + d * (e.dist + SEAM);
            let col = &self.colliders[k as usize];
            if !col.shape.contains_point(&self.collider_pose(col), p) { break; }
            let x = self.exit(k, p, d)?;
            e = Exit { dist: e.dist + SEAM + x.dist, normal: x.normal };
        }
        Some(e)
    }

    /// Where a ray that starts inside a collider leaves it.
    pub fn exit(&self, c: u32, o: V3, d: V3) -> Option<Exit> {
        let (dist, normal) = self.ray_out(c, o, d)?;
        Some(Exit { dist, normal })
    }
}

pub fn stuff(mat: u16) -> Stuff { Stuff::from_index(mat as u32).expect("material row") }
pub fn frame_in(f: &Frame, x: V3, q: Q) -> Frame { let r = q.inverse(); Frame { o: r * (f.o - x), u: r * f.u, v: r * f.v, n: r * f.n } }

impl Damage {
    pub fn idle(&self) -> bool { self.flying.is_empty() && self.leaks.is_empty() && self.restless.is_empty() }

    pub fn add_pane(&mut self, w: &World, id: usize, collider: u32, p: &crate::scene::Pane) {
        let c = &w.colliders[collider as usize];
        let q = c.local.rotation;
        let frame = Frame { o: c.local.translation, u: q * V3::X, v: q * V3::Y, n: q * V3::Z };
        let size = crate::math::arr(p.size);
        let spec = PaneSpec { corners: p.corners.map(|c| c.map(|c| c.into())), film: p.film, ..PaneSpec::new(frame, size.truncate(), size.z, stuff(c.mat)) };
        self.panes.push(Sheet { pane: Arc::new(Pane::new(spec, 7919 * (id as u32 + 1))), collider, defs: vec![], standing: vec![], crazed_at: 0.0, crazed: 0.0, told: false });
    }

    pub fn step(&mut self, w: &mut World) {
        let h = w.rates.h;
        self.knocks(w);
        if self.idle() { return; }
        let now = std::mem::take(&mut self.flying);
        for f in now { self.fly(w, f, h); }
        self.pour(w, h);
        let mut from = 0;
        while let Some(&i) = self.restless.range(from..).next() {
            if !self.panes[i].pane.settled() { self.relax(w, i, h); }
            if self.panes[i].pane.settled() { self.restless.remove(&i); }
            from = i + 1;
        }
    }

    fn fly(&mut self, w: &mut World, mut f: Flying, dt: f64) {
        let mut left = dt;
        for _ in 0..40 {
            if f.wait > 0.0 {
                let u = f.wait.min(left);
                f.wait -= u;
                left -= u;
            }
            if left <= 1e-12 { break; }
            let air = failure::Air { wind: w.air.at(f.b.pos), ..Default::default() };
            let mut next = f.b.clone();
            let seg = next.advance(left, &air);
            let d = seg.to - seg.from;
            let len = d.length();
            if len < 1e-9 { return; }
            let Some(m) = self.meet(w, seg.from, d / len, len, if f.b.kind == Kind::Wad { 0.5 * f.b.calibre } else { 0.0 }) else {
                self.path(f.id, seg.from, seg.to);
                f.b = next;
                break;
            };
            let part = left * (m.t / len);
            if part > 1e-12 { f.b.advance(part, &air); }
            f.b.pos = seg.from + d * (m.t / len);
            self.path(f.id, seg.from, f.b.pos);
            left -= part;
            match self.strike(w, f, m) { Some(g) => f = g, None => return }
        }
        let p = f.b.pos;
        if f.b.vel.length() < 25.0 { self.slug(w, &f.b); return; }
        if p.length() < 60.0 { self.flying.push(f); }
    }

    fn path(&mut self, id: u32, a: V3, b: V3) {
        match self.paths.last_mut() {
            Some(l) if l.0 == id && (l.2 - a).length_squared() < 1e-10 && (l.2 - l.1).normalize_or_zero().dot((b - a).normalize_or_zero()) > 1.0 - 1e-9 => l.2 = b,
            _ => self.paths.push((id, a, b)),
        }
        if self.paths.len() > 600 { self.paths.drain(..300); }
    }

    /// First thing on a straight path that is really there: holes and gaps in glass let it through.
    /// `wide` is the radius of something too fat for the holes that pellets make.
    fn meet(&self, w: &World, o: V3, d: V3, len: f64, wide: f64) -> Option<Meeting> {
        let hit = w.cast(o, d, len, |c, t| {
            let Some(list) = self.holes.get(&c) else { return true };
            let col = &w.colliders[c as usize];
            let (x, q) = if col.body == 0 { (V3::ZERO, Q::IDENTITY) } else { (w.origin(col.body), w.kin[col.body as usize].q) };
            // Only what stays inside the hole all the way passes; the rest meets its edge.
            let through = w.ray_out(c, o + d * (t + 1e-6), d).map_or(0.0, |e| e.0);
            let clear = |o: V3| list.iter().any(|&i| {
                let s = &self.scars[i as usize];
                let g = s.scar.frame.dir_to_local(s.scar.dir);
                let skew = g.truncate() / (-g.z).max(0.15);
                (0..=4).all(|k| {
                    let l = s.scar.frame.to_local(q.inverse() * (o + d * (t + through * k as f64 / 4.0) - x));
                    failure::geom::poly_contains(&s.geometry.open, l.truncate() - skew * -l.z)
                })
            });
            let (a, b) = tangents(d);
            !(clear(o) && (wide == 0.0 || (0..8).all(|i| { let t = 0.25 * PI * i as f64; clear(o + (a * cos(t) + b * sin(t)) * wide) })))
        });
        let mut best = hit.map(|r| Meeting { t: r.t, normal: r.normal, what: match self.panes.iter().position(|p| p.collider == r.collider) { Some(i) => Met::Glass(i), None => Met::Solid(r.collider) } });
        for (i, s) in self.panes.iter().enumerate() {
            if s.pane.whole() || s.pane.shards.is_empty() { continue; }
            let f = &s.pane.spec.frame;
            let along = d.dot(f.n);
            if along.abs() < 1e-6 { continue; }
            let t = (f.o - o).dot(f.n) / along;
            if t > 1e-6 && t < best.as_ref().map_or(len, |b| b.t) && s.pane.solid_at(s.pane.to_pane(o + d * t)) {
                best = Some(Meeting { t, normal: f.n, what: Met::Glass(i) });
            }
        }
        best
    }

    /// One bullet meets one thing. What it does afterwards comes back.
    fn strike(&mut self, w: &mut World, f: Flying, m: Meeting) -> Option<Flying> {
        let mut rng = self.rng.take().unwrap_or_else(|| failure::Rng::new(0x51ab));
        let b = &f.b;
        let speed = b.vel.length();
        let dir = b.vel / speed;
        let inside = m.normal.length_squared() < 0.5;
        let normal = if inside { -dir } else { m.normal };
        let (r, body, mat, collider) = match m.what {
            Met::Glass(i) => {
                let s = &self.panes[i];
                let (n, thick) = (s.pane.spec.frame.n, s.pane.spec.thick);
                let mat = w.colliders[s.collider as usize].mat;
                let mut h = Hit::new(b.pos, normal, stuff(mat));
                h.sound = s.pane.soundness();
                let r = failure::hit(b, &h, &|_, d: V3| { let c = d.dot(n); Some(Exit { dist: thick / c.abs().max(0.02), normal: n * c.signum() }) }, &mut rng);
                let lost = r.energy.before - r.energy.bullet;
                self.crack(w, i, b.pos, r.impulse, 0.75 * b.calibre, lost, &mut rng);
                (r, 0, mat, None)
            }
            Met::Solid(c) => {
                let col = &w.colliders[c as usize];
                let (body, mat) = (col.body, col.mat);
                if let Tag::Segment { person, seg } = w.bodies[body as usize].tag {
                    let r = harm::shot(w, person as usize, seg as usize, c, b, normal, inside, &mut rng);
                    (r, body, mat, None)
                } else {
                    let q = w.kin[body as usize].q * col.local.rotation;
                    let mut h = Hit::new(b.pos, normal, stuff(mat));
                    h.grain = if col.fibre != V3::ZERO { q * col.fibre } else { col.half.map_or(V3::ZERO, |e| q * if e.x >= e.y && e.x >= e.z { V3::X } else if e.y >= e.z { V3::Y } else { V3::Z }) };
                    if h.material == Stuff::Tile {
                        if let Some(e) = col.half {
                            let at = w.kin[body as usize].x + w.kin[body as usize].q * col.local.translation;
                            // The two broad edges of the tile, whichever way it was laid.
                            let mut ax = [(e.x, V3::X), (e.y, V3::Y), (e.z, V3::Z)];
                            ax.sort_by(|a, b| b.0.total_cmp(&a.0));
                            let (u, v) = (q * ax[0].1, q * ax[1].1);
                            // A sheet too wide for one tile is a wall of them, about 150 mm square, a whole number each way.
                            let of = |e: f64, x: f64| { if e < 0.2 { return (0.0, 2.0 * e); } let n = (2.0 * e / 0.15).round(); let t = 2.0 * e / n; ((((x + e) / t).floor().clamp(0.0, n - 1.0) + 0.5) * t - e, t) };
                            let ((a, l), (b, m)) = if ax[0].0 < 0.2 { ((0.0, 2.0 * ax[0].0), (0.0, 2.0 * ax[1].0)) } else { (of(ax[0].0, (b.pos - at).dot(u)), of(ax[1].0, (b.pos - at).dot(v))) };
                            h.cell = Some(failure::Cell { centre: if ax[0].0 < 0.2 { at } else { at + u * a + v * b }, u, v, size: glam2(l, m) });
                        }
                    }
                    h.wrap = w.bodies[body as usize].wrap;
                    let loose = inside || h.wrap.is_some();
                    let r = {
                        let w = &*w;
                        let stack = if loose { Stack::new() } else { w.bonds(c, b.pos, normal, &mut h) };
                        if !loose { w.edges(c, b.pos, &mut h); }
                        failure::hit(b, &h, &|o, d| w.exit_all(c, &stack, o, d), &mut rng)
                    };
                    (r, body, mat, Some(c))
                }
            }
        };
        self.apply(w, &f, &r, body, mat, normal, speed);
        if let Some(c) = collider { if !inside { self.scar(w, &r.scar, body, c, mat, f.left); } }
        if w.bodies[body as usize].wrap == Some(failure::Wrap::Paper) { self.leak(w, body, b.pos, normal, &mut rng); }
        // Out of doors a broken tile starts clear of its bed, or it would hang there held by what is behind it.
        let bed = if stuff(mat) == Stuff::Tile && w.outside(b.pos).is_some() { collider.and_then(|c| w.colliders[c as usize].half).map_or(V3::ZERO, |e| normal * (2.0 * e.min_element() + 0.002)) } else { V3::ZERO };
        for p in &r.pieces { if bed != V3::ZERO && p.material == Stuff::Tile { self.piece(w, &failure::Piece { pos: p.pos + bed, vel: p.vel + normal * (0.4 - p.vel.dot(normal)).max(0.0), ..p.clone() }, r.scar.frame, body, &mut rng); } else { self.piece(w, p, r.scar.frame, body, &mut rng); } }
        crate::gas::settle(w, &r.grains, normal, &mut rng);
        for x in &r.fragments { if x.vel.length() > 25.0 && x.mass > 3e-5 { self.flying.push(Flying { b: x.clone(), wait: 0.0, id: f.id | 0x8000_0000, left: None }); } }
        self.rng = Some(rng);
        let out = r.bullet.clone()?;
        match r.outcome {
            Outcome::Through { path } => {
                let left = r.scar.back.as_ref().map(|(k, _)| k).zip(r.scar.bore).map(|(k, b)| (k.o, k.n, 0.5 * (b.exit.x + b.exit.y)));
                Some(Flying { wait: path / (0.5 * (speed + out.vel.length())).max(1.0), b: out, id: f.id, left })
            }
            Outcome::Ricochet { .. } => Some(Flying { b: out, wait: 0.0, id: f.id, left: None }),
            Outcome::Dropped { .. } => {
                // A wad is long enough to end up in the wall if its middle fell from the face.
                let off = if out.kind == Kind::Wad { normal * (0.5 * out.length) } else { V3::ZERO };
                self.slug(w, &Bullet { pos: out.pos + off, ..out });
                None
            }
            Outcome::Embedded { .. } | Outcome::Splashed => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply(&mut self, w: &mut World, f: &Flying, r: &Response, body: u32, mat: u16, normal: V3, speed: f64) {
        if body != 0 {
            w.impulse_at(body, r.at, r.impulse);
            let k = &mut w.kin[body as usize];
            k.w += k.ii * r.twist;
        }
        let out = match r.outcome { Outcome::Through { .. } | Outcome::Ricochet { .. } => r.bullet.as_ref().map_or(0.0, |b| b.vel.length()), _ => 0.0 };
        let lead = Stuff::Lead as u32;
        w.events.push(Event::new(BULLET_HIT, w.tick, f.id & 0x7fff_ffff, body, lead as u16, mat, f.b.pos, normal, [r.energy.before - r.energy.bullet, speed, out, r.outcome.code() as f64]));
    }

    fn define(&mut self, tick: u64, mat: u16, look: Look, from: Option<Origin>) {
        let at = match &look { Look::Mesh(m) => m.pos.first().map_or(V3::ZERO, |p| v3(p[0] as f64, p[1] as f64, p[2] as f64)), Look::Raft(s) => s.centre.extend(s.area) };
        self.defs.push(Arc::new(Def { name: name(tick, self.defs.len(), at, mat as u64), mat, look, from }));
    }

    /// The look of a piece of a pane. `hole` is the frame of the pane, moved to where the first bullet went through.
    fn glazing(&mut self, tick: u64, s: &Shard, hole: Option<Frame>) {
        let look = if s.material == Stuff::GlassTempered { Look::Raft(s.clone()) } else { Look::Mesh(s.mesh()) };
        let from = hole.map(|face| Origin { prop: -1, face, lay: Frame { o: (s.centre - s.dice.origin).extend(0.0), u: V3::X, v: V3::Y, n: V3::Z } });
        self.define(tick, s.material as u16, look, from);
    }

    fn scar(&mut self, w: &World, s: &Scar, body: u32, c: u32, mat: u16, left: Option<(V3, V3, f64)>) {
        let mut s = s.clone();
        let mut geometry = s.geometry();
        if geometry.mesh.tri.is_empty() && geometry.open.is_empty() { return; }
        // Close behind a sheet, light only comes in by the hole the bullet made in it.
        if let Some((o, _, wide)) = left.filter(|l| (l.0 - s.frame.o).dot(s.frame.n).abs() < 0.02 && l.1.dot(s.frame.n) < -0.7) {
            let o = s.frame.to_local(o);
            geometry.mesh.shade((o.x, o.y, o.z), wide);
        }
        let mut prop = -1;
        if body != 0 {
            let (x, q) = (w.origin(body), w.kin[body as usize].q);
            s.frame = frame_in(&s.frame, x, q);
            s.dir = q.inverse() * s.dir;
            if let Some(b) = &mut s.back { b.0 = frame_in(&b.0, x, q); }
            for k in &mut geometry.cuts { k.frame = frame_in(&k.frame, x, q); }
            if let Tag::Prop(d) = w.bodies[body as usize].tag { prop = d as i32; }
        }
        self.holes.entry(c).or_default().push(self.scars.len() as u32);
        let name = name(w.tick, self.scars.len(), s.frame.o, s.seed as u64);
        self.scars.push(Arc::new(Mark3 { name, scar: s, body: if body == 0 { -1 } else { body as i32 }, prop, mat, geometry }));
    }

    fn piece(&mut self, w: &mut World, p: &failure::Piece, face: Frame, body: u32, rng: &mut failure::Rng) {
        let span = p.shape.verts.iter().map(|v| v.length()).fold(0.0, f64::max) * 2.0;
        if span < PIECE {
            let g = failure::Grain { kind: failure::GrainKind::Crumb, material: p.material, pos: p.pos, vel: p.vel, size: 0.35 * span, mass: p.mass, opacity: 1.0, heat: 0.0 };
            w.specks.add(w.tick, Speck::from_grain(&g, rng));
            return;
        }
        let mut mesh = failure::Mesh::default();
        mesh.add_convex(&p.shape, V3::ZERO, Q::IDENTITY, failure::Layer::Broken);
        let mut mesh = mesh.finish();
        // What lay in the struck face still shows it.
        let lay = |v: V3| face.dir_to_local(p.rot * v);
        let lay = Frame { o: face.to_local(p.pos), u: lay(V3::X), v: lay(V3::Y), n: lay(V3::Z) };
        let mut faced = false;
        for (i, l) in mesh.layer.iter_mut().enumerate() {
            let [at, n] = [mesh.pos[i], mesh.nrm[i]].map(|a| v3(a[0] as f64, a[1] as f64, a[2] as f64));
            if lay.dir_to_world(n).z > 0.95 && lay.to_world(at).z.abs() < 0.7e-3 { *l = failure::Layer::Face as u8; faced = true; }
        }
        let from = faced.then(|| {
            let (prop, face) = if body == 0 { (-1, face) } else { (if let Tag::Prop(d) = w.bodies[body as usize].tag { d as i32 } else { -1 }, frame_in(&face, w.origin(body), w.kin[body as usize].q)) };
            Origin { prop, face, lay }
        });
        self.define(w.tick, p.material as u16, Look::Mesh(mesh), from);
        let def = self.defs.len() as u32 - 1;
        w.debris.add(w.tick, def, &p.shape.verts, p.mass, p.material as u16, (p.pos, p.rot), (p.vel, p.ang), None);
    }

    /// The wad of a shotgun shell on its way down: a plastic plug in front, four petals open behind it.
    fn wad(&mut self, w: &mut World, b: &Bullet) {
        let ring = |r: f64, n: usize| (0..n).map(move |i| { let a = 2.0 * PI * i as f64 / n as f64; glam2(r * cos(a), r * sin(a)) }).collect::<Vec<_>>();
        let plug = failure::Convex::prism(&ring(0.0092, 12), 0.007);
        let petal = failure::Convex::cuboid(v3(0.0058, 0.0004, 0.0135));
        let mut mesh = failure::Mesh::default();
        let mut pts: Vec<V3> = ring(0.0092, 5).iter().map(|p| p.extend(0.0195)).collect();
        mesh.add_convex(&plug, v3(0.0, 0.0, 0.0125), Q::IDENTITY, failure::Layer::Broken);
        for i in 0..4 {
            let q = Q::from_rotation_z(0.5 * PI * i as f64);
            let (at, lean) = (q * v3(0.0, 0.0143, -0.0065), q * rot_x(0.45));
            mesh.add_convex(&petal, at, lean, failure::Layer::Broken);
            pts.extend([-1.0, 1.0].map(|s| at + lean * v3(0.0058 * s, 0.0, -0.0135)));
        }
        let mat = Stuff::Shell as u16;
        self.define(w.tick, mat, Look::Mesh(mesh.finish()), None);
        let def = self.defs.len() as u32 - 1;
        w.debris.add(w.tick, def, &pts, b.mass, mat, (b.pos, Q::from_rotation_arc(V3::Z, b.axis())), (b.vel, b.yaw_dir.cross(b.axis()) * b.yaw_rate.clamp(-300.0, 300.0)), None);
    }

    /// A bullet that has lost its speed becomes a lump of metal that falls and rolls.
    fn slug(&mut self, w: &mut World, b: &Bullet) {
        if b.kind == Kind::Wad { return self.wad(w, b); }
        if b.mass < 2.5e-4 { return; }
        let (r, l) = (0.5 * b.calibre, 0.5 * b.length.max(0.25 * b.calibre));
        let ring = |z: f64, k: f64| (0..10).map(move |i| { let a = 2.0 * PI * i as f64 / 10.0; v3(r * k * cos(a), r * k * sin(a), z) });
        let nose = 0.45 + 0.55 * b.deform;
        let pts: Vec<V3> = ring(-l, 0.8).chain(ring(0.15 * l, 0.8 + 0.2 * b.deform)).chain(ring(l * 0.8, nose)).collect();
        let Some(hull) = SharedShape::convex_hull(&pts) else { return };
        let copper = Stuff::Copper as u16;
        let mut mesh = failure::Mesh::default();
        if let Some(p) = hull.as_convex_polyhedron() {
            let (v, t) = p.to_trimesh();
            for t in t { let i = t.map(|i| mesh.vert(v[i as usize], failure::Layer::CopperSmear, 1.0)); mesh.tri.push(i); }
        }
        self.define(w.tick, copper, Look::Mesh(mesh.finish()), None);
        let def = self.defs.len() as u32 - 1;
        let q = Q::from_rotation_arc(V3::Z, b.axis());
        w.debris.add(w.tick, def, &pts, b.mass, copper, (b.pos, q), (b.vel, b.yaw_dir.cross(b.axis()) * b.yaw_rate.clamp(-300.0, 300.0)), None);
    }

    /// Break a pane, or break it further.
    #[allow(clippy::too_many_arguments)]
    fn crack(&mut self, w: &mut World, i: usize, at: V3, push: V3, hole: f64, energy: f64, rng: &mut failure::Rng) {
        let first = self.panes[i].pane.whole();
        self.restless.insert(i);
        let shed = Arc::make_mut(&mut self.panes[i].pane).strike(at, push, hole, energy, rng);
        let s = &mut self.panes[i];
        if first {
            s.crazed_at = w.tick as f64 * w.rates.h;
            w.remove_collider(s.collider);
            if s.pane.spec.material == Stuff::GlassAnnealed {
                let area = s.pane.spec.size.x * s.pane.spec.size.y;
                w.events.push(Event::new(SHATTER, w.tick, i as u32, 0, 0, 0, at, s.pane.spec.frame.n, [area, s.pane.shards.len() as f64, 0.0, 0.0]));
            }
        }
        self.shed(w, i, shed, rng);
        self.sort_shards(w.tick, i);
        let s = &self.panes[i];
        if s.pane.spec.material == Stuff::GlassAnnealed { self.stand(w, i); }
    }

    /// Every shard of a pane needs a look, including ones that a second hit has just made.
    fn sort_shards(&mut self, tick: u64, i: usize) {
        for k in self.panes[i].defs.len()..self.panes[i].pane.shards.len() {
            let (sh, f) = (self.panes[i].pane.shards[k].clone(), self.panes[i].pane.spec.frame);
            self.glazing(tick, &sh, Some(Frame { o: f.to_world(sh.dice.origin.extend(0.0)), ..f }));
            self.panes[i].defs.push(self.defs.len() as u32 - 1);
        }
    }

    /// Give shards that still stand in the frame something to be bumped into.
    fn stand(&mut self, w: &mut World, i: usize) {
        let s = &mut self.panes[i];
        let gone: Vec<u32> = s.standing.iter().filter(|(k, _)| !s.pane.is_standing(*k)).map(|x| x.1).collect();
        s.standing.retain(|(k, _)| s.pane.is_standing(*k));
        if w.out.is_some() && !gone.is_empty() { let f = &s.pane.spec; w.debris.rouse(f.frame.o, 0.5 * f.size.length()); }
        for c in gone { w.remove_collider(c); }
        for k in 0..s.pane.shards.len() {
            if !s.pane.is_standing(k) || s.pane.shards[k].area < 4e-4 || s.standing.iter().any(|x| x.0 == k) { continue; }
            let (x, q) = s.pane.pose(k);
            if let Some(hull) = SharedShape::convex_hull(&s.pane.shards[k].hull().verts) {
                let c = w.add_collider(0, hull, Pose::from_parts(x, q), s.pane.spec.material as u16, L_WORLD, L_PROP | L_BODY | L_GUN);
                w.colliders[c as usize].ghost = true;
                s.standing.push((k, c));
            }
        }
    }

    fn relax(&mut self, w: &mut World, i: usize, h: f64) {
        let mut rng = self.rng.take().unwrap_or_else(|| failure::Rng::new(0x51ab));
        let shed = Arc::make_mut(&mut self.panes[i].pane).step(h, &mut rng);
        let any = !shed.freed.is_empty();
        self.shed(w, i, shed, &mut rng);
        if any && !self.panes[i].standing.is_empty() { self.stand(w, i); }
        self.rng = Some(rng);
    }

    fn shed(&mut self, w: &mut World, i: usize, shed: Shed, rng: &mut failure::Rng) {
        let s = &mut self.panes[i];
        s.crazed += shed.crazed;
        let f = s.pane.spec.frame;
        if s.crazed > 0.03 || (s.crazed > 0.0 && shed.crazed == 0.0) {
            w.events.push(Event::new(CRAZE, w.tick, i as u32, 0, 0, 0, f.o, f.n, [s.crazed, 0.0, 0.0, 0.0]));
            s.crazed = 0.0;
        }
        if !s.told && s.pane.spec.material == Stuff::GlassTempered && s.pane.shards.len() > 20 && s.pane.shards.iter().enumerate().filter(|(k, _)| !s.pane.is_standing(*k)).count() * 12 > s.pane.shards.len() {
            s.told = true;
            w.events.push(Event::new(SHATTER, w.tick, i as u32, 0, 0, 0, f.o - f.v * (0.25 * s.pane.spec.size.y), f.n, [s.pane.spec.size.x * s.pane.spec.size.y, s.pane.shards.len() as f64, 0.0, 0.0]));
        }
        self.sort_shards(w.tick, i);
        for x in shed.freed {
            w.debris.add(w.tick, self.panes[i].defs[x.id], &x.shard.hull().verts, x.shard.mass(), x.shard.material as u16, (x.pos, x.rot), (x.vel, x.ang), Some(Arc::new(x.shard)));
        }
        crate::gas::settle(w, &shed.grains, f.n, rng);
    }

    /// Hard contacts: glass that lands breaks again, and windows give way to heavy or hard things.
    fn knocks(&mut self, w: &mut World) {
        let landed = std::mem::take(&mut w.debris.landed);
        if !landed.is_empty() {
            let mut rng = self.rng.take().unwrap_or_else(|| failure::Rng::new(0x51ab));
            for (id, e) in landed { self.smash(w, id, e, &mut rng); }
            self.rng = Some(rng);
        }
        let list = std::mem::take(&mut w.knocks);
        if !list.is_empty() {
            let mut rng = self.rng.take().unwrap_or_else(|| failure::Rng::new(0x51ab));
            for k in &list {
                let mats = w.mats.clone();
                let hard = |m: u16| mats[m as usize].hz > 250.0;
                for (c, other) in [(k.ca, k.mb), (k.cb, k.ma)] {
                    let Some(i) = self.panes.iter().position(|p| p.collider == c && p.pane.whole()) else { continue };
                    let e = 0.5 * k.m * k.v * k.v;
                    let need = if self.panes[i].pane.spec.material == Stuff::GlassTempered { 45.0 } else { 2.6 };
                    if hard(other) && e > need { self.crack(w, i, k.pos, k.n * k.j, if self.panes[i].pane.spec.film { 0.0 } else { 0.01 }, e, &mut rng); }
                }
            }
            self.rng = Some(rng);
        }
        if w.tick % w.rates.collide != 0 || self.panes.is_empty() { return; }
        let mut pressed: Vec<(usize, V3, V3)> = vec![];
        for &i in &w.active {
            let p = &w.pairs[i as usize];
            if !p.touching || (p.a != 0 && p.b != 0) { continue; }
            let (c, sign) = if p.a == 0 { (p.ca, -1.0) } else { (p.cb, 1.0) };
            if !stuff(w.colliders[c as usize].mat).is_glass() { continue; }
            let f = p.load() / w.rates.h;
            let Some(s) = self.panes.iter().position(|s| s.collider == c || s.standing.iter().any(|x| x.1 == c)) else { continue };
            let spec = &self.panes[s].pane.spec;
            let t = spec.thick / 0.006;
            let need = if !self.panes[s].pane.whole() && !spec.film { 90.0 } else { 1500.0 * t * t * if spec.material == Stuff::GlassTempered { 5.0 } else { 1.0 } };
            if f > need { pressed.push((s, w.kin[p.a as usize].x + p.ca_r, p.n * (sign * f * 0.002))); }
        }
        for (s, at, push) in pressed {
            let mut rng = self.rng.take().unwrap_or_else(|| failure::Rng::new(0x51ab));
            self.crack(w, s, at, push, if self.panes[s].pane.spec.film { 0.0 } else { 0.03 }, 30.0, &mut rng);
            self.rng = Some(rng);
        }
    }

    fn smash(&mut self, w: &mut World, id: u32, energy: f64, rng: &mut failure::Rng) {
        let c = &w.debris.chips[id as usize];
        let Some(g) = c.glass.clone().filter(|_| c.alive) else { return };
        let Some(broken) = g.shatter(energy, rng) else { return };
        let (at, q) = c.pose(w, 0.0);
        let (x, v, spin) = (c.x, c.v, c.w);
        let hole = self.defs[c.def as usize].from.map(|o| o.face);
        w.debris.remove(id);
        let vel = |p: V3| v + spin.cross(p - x);
        for s in broken.shards {
            let pos = at + q * (s.centre - g.centre).extend(0.0);
            self.glazing(w.tick, &s, hole);
            let def = self.defs.len() as u32 - 1;
            let turn = rng.unit3() * 2.5;
            w.debris.add(w.tick, def, &s.hull().verts, s.mass(), s.material as u16, (pos, q), (vel(pos) + rng.unit3() * 0.25, spin + turn), Some(Arc::new(s)));
        }
        let mut grains = broken.grains;
        for x in &mut grains {
            x.pos = at + q * x.pos;
            x.vel = vel(x.pos) + q * x.vel;
        }
        crate::gas::settle(w, &grains, V3::Y, rng);
    }

    fn leak(&mut self, w: &World, sack: u32, at: V3, n: V3, rng: &mut failure::Rng) {
        let out = v3(n.x, 0.0, n.z).normalize_or_zero();
        if out == V3::ZERO { return; }
        let o = at + out * 0.03;
        let Some(hit) = w.cast(o, -V3::Y, 1.5, |c, _| w.colliders[c as usize].body != sack).filter(|h| h.normal.y > 0.7) else { return };
        let (q, x) = (w.kin[hit.body as usize].q.inverse(), w.origin(hit.body));
        let full = rng.range(0.046, 0.062);
        self.leaks.push(Leak { at: at + n * 2e-3, n, heap: self.marks.len() as u32, since: 0.0, full });
        self.marks.push(Mark { kind: MARK_SPILL, body: if hit.body == 0 { -1 } else { hit.body as i32 }, pos: q * (o - V3::Y * hit.t - x), n: q * hit.normal, t: q * out, size: 0.0, depth: 0.0, seed: rng.f() });
    }

    fn pour(&mut self, w: &mut World, dt: f64) {
        let mut rng = self.rng.take();
        for l in &mut self.leaks {
            let step = |t: f64| (t / RUNS * HEAPED as f64) as u32;
            let was = step(l.since);
            l.since += dt;
            if step(l.since) != was {
                let m = &mut self.marks[l.heap as usize];
                m.size = l.full * (l.since / RUNS).min(1.0).cbrt();
                m.depth = 0.3 * m.size;
            }
            let Some(rng) = &mut rng else { continue };
            if rng.chance(TRICKLE * dt) {
                let g = failure::Grain { kind: failure::GrainKind::Crumb, material: Stuff::Concrete, pos: l.at, vel: l.n * rng.range(0.1, 0.35) + rng.unit3() * 0.06, size: rng.range(0.25e-3, 0.7e-3), mass: 1e-6, opacity: 1.0, heat: 0.0 };
                w.specks.add(w.tick, Speck::from_grain(&g, rng));
            }
        }
        self.rng = rng;
        self.leaks.retain(|l| l.since < RUNS);
    }

    /// Wet a surface with some blood, mL. Drops that fall on a wet spot widen it.
    pub fn stain(&mut self, body: i32, pos: V3, n: V3, ml: f64, seed: f64) {
        let film = 0.0009;
        let near = self.marks.iter_mut().rev().take(400).find(|m| m.kind == MARK_BLOOD && m.body == body && (m.pos - pos).length() < m.size * 0.8 + 0.002 && m.n.dot(n) > 0.8);
        if let Some(m) = near {
            let v = PI * m.size * m.size * m.depth * 1e6 + ml;
            m.depth = (m.depth + ml * 1e-6 / (PI * m.size * m.size) * 0.4).min(0.0022);
            m.size = (v * 1e-6 / (PI * m.depth)).sqrt().max(m.size);
        } else {
            let r = (ml * 1e-6 / (PI * film * 0.5)).sqrt();
            self.marks.push(Mark { kind: MARK_BLOOD, body, pos, n, t: tangents(n).0, size: r, depth: film * 0.5, seed });
        }
    }
}

/// The same thing made at the same moment in a replay gets the same name; anything else gets another.
fn name(tick: u64, i: usize, at: V3, seed: u64) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for x in [tick, i as u64, at.x.to_bits(), at.y.to_bits(), at.z.to_bits(), seed] { h = failure::rng::mix64(h ^ x); }
    h
}

fn glam2(x: f64, y: f64) -> parry3d_f64::glamx::DVec2 { parry3d_f64::glamx::DVec2::new(x, y) }
