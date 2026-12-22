//! Broken pieces: glass, chips, slugs. Rigid, but light enough to be solved one at a time against the things
//! they touch, at a twelfth of the base rate, or half that while a whole pane is coming down. Settled glass raises the ground for what falls on it later.
use crate::body::{compound_mass, Tag};
use crate::events::*;
use crate::math::*;
use crate::world::*;
use arrayvec::ArrayVec;
use failure::glass::Shard;
use parry3d_f64::bounding_volume::Aabb;
use parry3d_f64::shape::SharedShape;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Base steps per piece step. Pieces take turns, so the work is even.
const EVERY: u64 = 12;
/// With more than this many on the move every piece goes only every other turn, twice as far. Nobody can follow one among so many.
const SWARM: usize = 400;
const MOST: usize = 7000;
/// Event ids of pieces start here, above any body's.
pub const PIECE_ID: u32 = 1_000_000;

#[derive(Clone, Debug)]
pub struct Chip {
    pub def: u32,
    pub mat: u16,
    pub glass: Option<Arc<Shard>>,
    /// Centre of mass, and the authoring origin in its frame.
    pub x: V3,
    pub q: Q,
    pub v: V3,
    pub w: V3,
    origin: V3,
    im: f64,
    ii: M3,
    verts: Arc<Vec<V3>>,
    pub reach: f64,
    /// Colliders close enough to matter, and until when that list is good.
    pub near: ArrayVec<u32, 8>,
    fresh: u64,
    /// The base step it has got to.
    at: u64,
    pub still: f64,
    /// For how long it has only crept along something, s.
    crept: f64,
    /// Lying still on this body, `x` and `q` then being in its space. None while moving.
    pub on: Option<u32>,
    pub alive: bool,
    since: u64,
}

impl Chip {
    pub fn mass(&self) -> f64 { 1.0 / self.im }
    /// Its lowest corner.
    pub fn low(&self, w: &World) -> V3 {
        let (x, q) = self.pose(w, 0.0);
        self.verts.iter().map(|v| x + q * (*v - self.origin)).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(x)
    }
    pub fn pose(&self, w: &World, age: f64) -> (V3, Q) {
        match self.on {
            None => { let q = if age > 0.0 { integrate_q(self.q, self.w, age) } else { self.q }; (self.x + self.v * age + q * self.origin, q) }
            Some(0) => (self.x + self.q * self.origin, self.q),
            Some(b) => { let r = w.kin[b as usize].q; let q = r * self.q; (w.origin(b) + r * self.x + q * self.origin, q) }
        }
    }
}

/// Height of settled rubble above the floor.
#[derive(Clone)]
pub struct Litter { top: Arc<Vec<f32>>, /** Out of doors, where nothing is level: how high it reaches in the world, by tiles, for only the few it lies on. */ out: BTreeMap<(i32, i32), Arc<[f32; TILE * TILE]>> }
const TILE: usize = 32;
const LC: f64 = 0.04;
const LN: [usize; 2] = [312, 200];
const LO: [f64; 2] = [-6.24, -4.0];
impl Default for Litter { fn default() -> Self { Litter { top: Arc::new(vec![]), out: BTreeMap::new() } } }
impl Litter {
    fn cell(x: f64, z: f64) -> Option<usize> {
        let (i, j) = ((x - LO[0]) / LC, (z - LO[1]) / LC);
        (i >= 0.0 && j >= 0.0 && (i as usize) < LN[0] && (j as usize) < LN[1]).then(|| i as usize + LN[0] * j as usize)
    }
    pub fn at(&self, x: f64, z: f64) -> f64 {
        if self.top.is_empty() { return 0.0; }
        Litter::cell(x, z).map_or(0.0, |i| self.top[i] as f64)
    }
    fn raise(&mut self, x: f64, z: f64, top: f64) {
        let Some(i) = Litter::cell(x, z) else { return };
        if self.top.is_empty() { self.top = Arc::new(vec![0.0; LN[0] * LN[1]]); }
        if self.top[i] < top as f32 { Arc::make_mut(&mut self.top)[i] = top.min(0.12) as f32; }
    }
    fn tile(x: f64, z: f64) -> ((i32, i32), usize) {
        let (i, j, n) = ((x / LC).floor() as i32, (z / LC).floor() as i32, TILE as i32);
        ((i.div_euclid(n), j.div_euclid(n)), i.rem_euclid(n) as usize + TILE * j.rem_euclid(n) as usize)
    }
    /// Height in the world of what lies there: in the shop the floor when nothing does, out of doors none.
    pub fn top(&self, w: &World, p: V3) -> Option<f64> {
        if w.outside(p).is_none() { return Some(self.at(p.x, p.z)); }
        let (k, i) = Litter::tile(p.x, p.z);
        self.out.get(&k).map(|t| t[i] as f64).filter(|t| t.is_finite())
    }
    fn raise_out(&mut self, x: f64, z: f64, top: f64) {
        let (k, i) = Litter::tile(x, z);
        let t = self.out.entry(k).or_insert_with(|| Arc::new([f32::NEG_INFINITY; TILE * TILE]));
        if t[i] < top as f32 { Arc::make_mut(t)[i] = top as f32; }
    }
}

#[derive(Clone, Default)]
pub struct Debris {
    pub chips: Vec<Chip>,
    /// Indices of the moving ones, by turn.
    moving: [Vec<u32>; EVERY as usize],
    pub litter: Litter,
    /// Sleeping pieces by column of floor, for waking them when something passes.
    asleep: Vec<(u32, u32)>,
    sorted: bool,
    /// Hard landings for whoever breaks glass: piece and energy.
    pub landed: Vec<(u32, f64)>,
}

/// Which strip of the ground a piece lies in. With the shop alone all that is far from it counts as one.
fn column(w: &World, p: V3) -> u32 {
    let (lo, hi) = if w.out.is_some() { (0.0, 511.0) } else { (120.0, 375.0) };
    let f = |x: f64| ((x + 40.0) / 0.25).clamp(lo, hi) as u32;
    f(p.x) * 512 + f(p.z)
}

impl Debris {
    pub fn moving(&self) -> usize { self.moving.iter().map(|m| m.len()).sum() }

    /// `at` and `v` are of the shape's own origin.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, tick: u64, def: u32, hull: &[V3], mass: f64, mat: u16, at: (V3, Q), v: (V3, V3), glass: Option<Arc<Shard>>) {
        if self.chips.len() >= MOST { return; }
        let Some(shape) = SharedShape::convex_hull(hull) else { return };
        let (m, com, i) = compound_mass(&[(shape, Pose::IDENTITY)], mass.max(1e-6));
        let mut verts: Vec<V3> = hull.iter().map(|p| *p - com).collect();
        // Enough corners to lie flat on and to roll over, no more.
        while verts.len() > 14 {
            let mut worst = (f64::INFINITY, 0);
            for a in 0..verts.len() { for b in a + 1..verts.len() { let d = (verts[a] - verts[b]).length_squared(); if d < worst.0 { worst = (d, b); } } }
            verts.swap_remove(worst.1);
        }
        let reach = verts.iter().map(|p| p.length()).fold(0.0, f64::max);
        // A big shard of heavy plate would drop over a sill or a kerb that passes between its corners.
        if let Some(g) = glass.as_ref().filter(|g| g.thick > 0.0065 && g.material == failure::Material::GlassAnnealed && reach > 0.06) {
            let n = g.poly.len();
            let middle = (0..n).map(|i| (g.poly[i] - g.centre) * 0.985).collect::<Vec<_>>();
            for i in 0..n {
                let (a, b) = (middle[i], middle[(i + 1) % n]);
                let k = ((b - a).length() / 0.06).ceil() as usize;
                for t in (1..k).map(|j| j as f64 / k as f64) { for z in [-0.5, 0.5] { verts.push(a.lerp(b, t).extend(z * g.thick) - com); } }
                for t in [0.35, 0.7] { if a.length() * t > 0.05 { for z in [-0.5, 0.5] { verts.push((a * t).extend(z * g.thick) - com); } } }
            }
        }
        // Slivers would need a far smaller step than their looks deserve.
        let least = 0.02 * m * reach * reach;
        let i = i + M3::from_diagonal(V3::splat(least));
        let id = self.chips.len() as u32;
        self.chips.push(Chip {
            def, mat, glass, x: at.0 + at.1 * com, q: at.1, v: v.0 + v.1.cross(at.1 * com), w: v.1, origin: -com, im: 1.0 / m, ii: i.inverse(), verts: Arc::new(verts), reach,
            near: ArrayVec::new(), fresh: 0, at: tick, still: 0.0, crept: 0.0, on: None, alive: true, since: tick,
        });
        self.moving[(id as u64 % EVERY) as usize].push(id);
    }

    pub fn remove(&mut self, id: u32) {
        let c = &mut self.chips[id as usize];
        c.alive = false;
        for m in &mut self.moving { m.retain(|&i| i != id); }
        self.asleep.retain(|x| x.1 != id);
    }

    /// Wake what lies on the room within `r` of a point, for something there has given way.
    pub fn rouse(&mut self, at: V3, r: f64) {
        let mut up = vec![];
        self.asleep.retain(|x| { let c = &self.chips[x.1 as usize]; let stays = c.on != Some(0) || (c.x - at).length() > r + c.reach; if !stays { up.push(x.1); } stays });
        for id in up {
            let c = &mut self.chips[id as usize];
            (c.on, c.still, c.fresh) = (None, 0.0, 0);
            self.moving[(id as u64 % EVERY) as usize].push(id);
        }
    }

    /// Seconds of motion a piece is behind the world.
    pub fn lag(&self, w: &World, id: u32) -> f64 { w.tick.saturating_sub(self.chips[id as usize].at) as f64 * w.rates.h }

    pub fn step(&mut self, w: &mut World) {
        let turn = (w.tick % EVERY) as usize;
        if w.tick % 100 == 0 && !self.asleep.is_empty() { self.disturb(w); }
        if self.moving[turn].is_empty() { return; }
        let (swarm, round) = (self.moving() > SWARM, w.tick / EVERY);
        let list = std::mem::take(&mut self.moving[turn]);
        let mut keep = Vec::with_capacity(list.len());
        for id in list {
            if swarm && (round + id as u64 / EVERY) % 2 == 1 { keep.push(id); continue; }
            let mut c = std::mem::replace(&mut self.chips[id as usize], Chip::hollow());
            let h = (w.tick + 1 - c.at) as f64 * w.rates.h;
            c.at = w.tick + 1;
            if self.advance(&mut c, id, w, h) { keep.push(id); }
            self.chips[id as usize] = c;
        }
        keep.append(&mut self.moving[turn]);
        self.moving[turn] = keep;
    }

    fn advance(&mut self, c: &mut Chip, id: u32, w: &mut World, h: f64) -> bool {
        let speed = c.v.length();
        if w.tick + (h / w.rates.h).round() as u64 >= c.fresh + EVERY {
            // The list covers how far it can get before the next look.
            let ahead = (0.10 / (speed + 1.0)).min(0.033);
            let r = c.reach + 0.006 + (speed + 5.0 * ahead) * ahead;
            c.near.clear();
            let bb = Aabb::new(c.x - V3::splat(r), c.x + V3::splat(r));
            w.around(&bb, |k| if !c.near.contains(&k) && c.near.try_push(k).is_err() { });
            c.fresh = w.tick + ((ahead / w.rates.h) as u64).max(1);
        }
        let area = 1.8 * c.reach * c.reach;
        c.v += w.gravity * h;
        c.v /= 1.0 + 0.5 * 1.2 * area * speed * c.im * h;
        c.w /= 1.0 + 0.35 * h;
        let low = c.x.y - c.reach;
        let heap = if w.outside(c.x).is_some() { self.litter.top(w, c.x) } else if low < 0.13 { Some(self.litter.at(c.x.x, c.x.z)).filter(|h| *h > 0.0) } else { None };
        let heaped = heap.is_some_and(|h| low < h + 0.01);
        let held = (!c.near.is_empty() || heaped) && self.touch(c, id, w, h, heap.is_some());
        c.x += c.v * h;
        c.q = integrate_q(c.q, c.w, h);
        if c.x.y < -3.0 || c.x.length_squared() > 2500.0 { c.alive = false; return false; }
        if c.v.length_squared() < 0.0036 && c.w.length_squared() * c.reach * c.reach < 0.006 { c.still += h } else { c.still = 0.0 }
        // Wedged between two faces, as in the hollow of a wall, it would creep for ever.
        c.crept = if held && c.v.length_squared() < 0.05 { c.crept + h } else { (c.crept - 4.0 * h).max(0.0) };
        if c.still < 0.08 && c.crept < 0.8 { return true; }
        self.settle(c, id, w);
        false
    }

    /// Whether anything held it up.
    fn touch(&mut self, c: &mut Chip, id: u32, w: &mut World, h: f64, heap: bool) -> bool {
        struct Point { r: V3, n: V3, d: f64, body: u32, mu: f64, k: f64, jn: f64, vn0: f64 }
        let rot = M3::from_quat(c.q);
        let ii = rot * c.ii * rot.transpose();
        let slack = 0.0015 + c.v.length() * h + c.w.length() * c.reach * h;
        let mut pts: ArrayVec<Point, 72> = ArrayVec::new();
        let most = if c.verts.len() > 14 { 72 } else { 24 };
        let mut add = |r: V3, n: V3, d: f64, body: u32, mu: f64, c: &Chip| {
            if pts.len() == most { return; }
            let a = r.cross(n);
            // A large piece can weigh more than the foot it lies against, so what it touches gives way too.
            let other = if body != 0 && w.bodies[body as usize].awake { let k = &w.kin[body as usize]; let a = (c.x + r - k.x).cross(n); k.im + a.dot(k.ii * a) } else { 0.0 };
            pts.push(Point { r, n, d, body, mu, k: 1.0 / (c.im + a.dot(ii * a) + other), jn: 0.0, vn0: 0.0 });
        };
        for &k in &c.near {
            let col = &w.colliders[k as usize];
            if !col.alive { continue; }
            let b = &w.kin[col.body as usize];
            let pose = crate::contact::body_pose(b) * col.local;
            let mu = (w.mats[c.mat as usize].mu * w.mats[col.mat as usize].mu).sqrt();
            let back = pose.rotation.inverse();
            let centre = back * (c.x - pose.translation);
            if col.surface(centre).0 > c.reach + slack { continue; }
            for v in c.verts.iter() {
                let r = rot * *v;
                let (d, n) = col.surface(centre + back * r);
                if d >= slack || d <= -0.03 { continue; }
                // A piece starts inside the thin thing it broke off. The far side of that must not hold it in.
                let n = pose.rotation * n;
                if n.dot(r) < 0.0 { add(r, n, d, col.body, mu, c); }
            }
        }
        if heap {
            for v in c.verts.iter() {
                let r = rot * *v;
                let p = c.x + r;
                let Some(top) = self.litter.top(w, p) else { continue };
                let d = p.y - top;
                if d < slack && d > -0.05 { add(r, V3::Y, d, 0, 0.7, c); }
            }
        }
        if pts.is_empty() { return false; }
        let under = |w: &World, p: &Point, x: V3| if p.body == 0 { V3::ZERO } else { w.point_vel(p.body, x + p.r) };
        for p in pts.iter_mut() { p.vn0 = (c.v + c.w.cross(p.r) - under(w, p, c.x)).dot(p.n); }
        let e = match w.mats[c.mat as usize].hz { x if x > 250.0 => 0.24, _ => 0.1 };
        for _ in 0..4 {
            for i in 0..pts.len() {
                let p = &mut pts[i];
                let rel = c.v + c.w.cross(p.r) - under(w, p, c.x);
                let vn = rel.dot(p.n);
                let goal = if p.d > 0.0 { -p.d / h } else { (-p.d * 0.15 / h).min(0.4) };
                let goal = if p.vn0 < -0.35 && p.vn0 < -p.d / h { goal.max(-e * p.vn0) } else { goal };
                let j = (p.jn + (goal - vn) * p.k).max(0.0);
                let dj = j - p.jn;
                p.jn = j;
                let mut push = p.n * dj;
                let t = rel - p.n * vn;
                let s = t.length();
                if s > 1e-6 && p.jn > 0.0 { push -= t * ((p.mu * p.jn).min(s * p.k * 0.7) * 0.5 / s); }
                c.v += push * c.im;
                c.w += ii * p.r.cross(push);
                if p.body != 0 && w.bodies[p.body as usize].awake {
                    let at = c.x + p.r;
                    let k = &mut w.kin[p.body as usize];
                    k.v -= push * k.im;
                    k.w -= k.ii * (at - k.x).cross(push);
                }
            }
        }
        // Small rubble loses its last motion to the grit it lies on.
        let grit = pts.iter().map(|p| p.jn).sum::<f64>() * c.im;
        c.w *= (1.0 - 0.25 * grit / (c.w.length() * c.reach + 0.02)).max(0.0);
        c.w = c.w.clamp_length_max(400.0);
        let hit = pts.iter().filter(|p| p.jn > 0.0 && p.vn0 < -0.35).max_by(|a, b| a.jn.total_cmp(&b.jn));
        if let Some(p) = hit {
            let m = 1.0 / c.im;
            let other = c.near.iter().map(|&k| &w.colliders[k as usize]).find(|k| k.body == p.body).map_or(c.mat, |k| k.mat);
            if m * p.vn0 * p.vn0 > 2e-5 { w.events.push(Event::new(IMPACT, w.tick, PIECE_ID + id, p.body, c.mat, other, c.x + p.r, p.n, [p.jn, -p.vn0, m, 0.0])); }
            self.landed.push((id, 0.5 * m * p.vn0 * p.vn0));
        }
        grit > 0.0
    }

    fn settle(&mut self, c: &mut Chip, id: u32, w: &World) {
        let under = c.near.iter().map(|&k| w.colliders[k as usize].body).find(|&b| b != 0 && {
            w.bodies[b as usize].colliders.iter().any(|&k| c.near.contains(&k) && { let col = &w.colliders[k as usize]; let p = crate::contact::body_pose(&w.kin[b as usize]) * col.local; c.verts.iter().any(|v| col.surface(p.rotation.inverse() * (c.x + c.q * *v - p.translation)).0 < 0.003) })
        }).unwrap_or(0);
        c.v = V3::ZERO;
        c.w = V3::ZERO;
        let out = w.outside(c.x).is_some();
        let floor = if out { w.under(c.x + V3::Y * 0.02, 0.25).unwrap_or(f64::NEG_INFINITY) } else { 0.0 };
        let low = c.x.y - c.reach - floor;
        if under == 0 && low < 0.1 && c.glass.is_some() {
            let n = c.q * V3::Z;
            if n.y.abs() > 0.8 {
                let half = c.glass.as_ref().map_or(0.0, |g| 0.5 * g.thick);
                let reach = (c.reach * 0.75).min(0.12);
                let k = (reach / LC).ceil() as i32;
                for i in -k..=k { for j in -k..=k {
                    let d = v3(i as f64 * LC, 0.0, j as f64 * LC);
                    if d.length() >= reach { continue; }
                    if out { self.litter.raise_out(c.x.x + d.x, c.x.z + d.z, (c.x.y - (n.x * d.x + n.z * d.z) / n.y).min(floor + 0.12) + half * 0.8); }
                    else { self.litter.raise(c.x.x + d.x, c.x.z + d.z, c.x.y + half * 0.8); }
                } }
            }
        }
        self.asleep.push((column(w, c.x), id));
        self.sorted = false;
        if under != 0 {
            let r = w.kin[under as usize].q.inverse();
            c.x = r * (c.x - w.origin(under));
            c.q = r * c.q;
        }
        c.on = Some(under);
    }

    /// Feet and sliding things wake the pieces in their way, and so does whatever a piece lies on.
    fn disturb(&mut self, w: &World) {
        if !self.sorted { self.asleep.sort_unstable(); self.sorted = true; }
        let mut wake: Vec<u32> = vec![];
        let top = if w.out.is_some() { 2.6 } else { 1.5 };
        for &b in w.moving() {
            let bd = &w.bodies[b as usize];
            let k = &w.kin[b as usize];
            let speed = k.v.length() + k.w.length() * 0.1;
            if speed < 0.12 || bd.m < 0.003 || matches!(bd.tag, Tag::Static) { continue; }
            for &c in &bd.colliders {
                let col = &w.colliders[c as usize];
                let pose = crate::contact::body_pose(k) * col.local;
                let m = pose.transform_point(col.bc);
                let r = col.bh.length() + 0.05;
                if m.y - r > top { continue; }
                for cx in 0..=((2.0 * r / 0.25) as i32 + 1) {
                    let x = m.x - r + cx as f64 * 0.25;
                    let (a, z) = (column(w, v3(x, 0.0, m.z - r)), column(w, v3(x, 0.0, m.z + r)));
                    let from = self.asleep.partition_point(|s| s.0 < a);
                    for &(_, id) in self.asleep[from..].iter().take_while(|s| s.0 <= z) {
                        let ch = &self.chips[id as usize];
                        if ch.on != Some(0) { continue; }
                        let (d, _) = col.surface(pose.rotation.inverse() * (ch.x - pose.translation));
                        if d < ch.reach * 0.8 + speed * 0.02 { wake.push(id); }
                    }
                }
            }
        }
        for &(_, id) in &self.asleep {
            if let Some(b) = self.chips[id as usize].on { if b != 0 && w.bodies[b as usize].awake { let k = &w.kin[b as usize]; if k.v.length() + 0.1 * k.w.length() > 0.25 { wake.push(id); } } }
        }
        if wake.is_empty() { return; }
        wake.sort_unstable();
        wake.dedup();
        self.asleep.retain(|x| wake.binary_search(&x.1).is_err());
        for id in wake {
            let c = &mut self.chips[id as usize];
            if let Some(b) = c.on.take() {
                if b != 0 {
                    let k = &w.kin[b as usize];
                    c.x = w.origin(b) + k.q * c.x;
                    c.q = k.q * c.q;
                    c.v = w.point_vel(b, c.x);
                    c.w = k.w;
                }
            }
            c.still = 0.0;
            c.crept = 0.0;
            c.fresh = 0;
            c.at = w.tick;
            self.moving[(id as u64 % EVERY) as usize].push(id);
        }
    }
}

impl Chip {
    fn hollow() -> Chip {
        Chip { def: 0, mat: 0, glass: None, x: V3::ZERO, q: Q::IDENTITY, v: V3::ZERO, w: V3::ZERO, origin: V3::ZERO, im: 0.0, ii: M3::ZERO, verts: Arc::new(vec![]), reach: 0.0, near: ArrayVec::new(), fresh: 0, at: 0, still: 0.0, crept: 0.0, on: None, alive: false, since: 0 }
    }
    pub fn born(&self) -> u64 { self.since }
}
