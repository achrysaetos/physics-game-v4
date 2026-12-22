//! Where someone frightened goes: what floor can be walked on, which places the danger cannot see, and the way there.
use super::*;
use crate::damage::stuff;

const CELL: f64 = 0.2;
const NX: usize = 62;
const NZ: usize = 40;
/// Half a body's width with an elbow out.
const GIRTH: f64 = 0.27;

/// A way over the floor, from the next corner to the last one.
#[derive(Clone, Debug, Default)]
pub struct Way { pub turns: Vec<[f64; 2]> }

fn centre(i: usize) -> V3 { v3(((i % NX) as f64 + 0.5 - NX as f64 * 0.5) * CELL, 0.0, ((i / NX) as f64 + 0.5 - NZ as f64 * 0.5) * CELL) }
fn cell(p: V3) -> usize {
    let f = |x: f64, n: usize| ((x / CELL + n as f64 * 0.5) as isize).clamp(0, n as isize - 1) as usize;
    f(p.x, NX) + NX * f(p.z, NZ)
}

/// Can one see from `a` to `b`? Glass, people and small things do not hide anything.
pub fn seen(w: &World, a: V3, b: V3) -> bool {
    let d = b - a;
    let l = d.length();
    l < 0.05 || w.cast(a, d / l, l - 0.02, |c, _| {
        let c = &w.colliders[c as usize];
        !stuff(c.mat).is_glass() && !matches!(w.bodies[c.body as usize].tag, Tag::Segment { .. }) && (c.body == 0 || w.bodies[c.body as usize].m > 1.0)
    }).is_none()
}

/// Somebody else, as one has them in the corner of the eye.
#[derive(Clone, Copy, Debug)]
pub struct Other {
    pub head: V3,
    pub at: V3,
    pub feet: V3,
    pub v: V3,
    pub lies: bool,
    /// Where they are running to.
    pub goal: Option<V3>,
}

impl Other {
    /// How far a place on the floor is from the nearest of head, body and feet.
    fn near(&self, p: V3) -> f64 {
        let line = |a: V3, b: V3| { let d = flat(b - a); let t = (flat(p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0); flat(p - a - d * t).length() };
        if self.lies { line(self.head, self.at).min(line(self.at, self.feet)) } else { flat(p - self.at).length() }
    }
}

/// How hard each cell of the floor is to cross: 1 where it is bare, more where feet catch or elbows brush, infinite in
/// furniture and walls.
fn ground(w: &World, floor: f64, others: &[Other]) -> Vec<f64> {
    let mut ok = vec![1.0f64; NX * NZ];
    // Up on a landing there is only what it is made of to stand on.
    let mut held = vec![floor < 0.1; NX * NZ];
    for c in &w.colliders {
        let b = &w.bodies[c.body as usize];
        if !c.alive || c.ghost || matches!(b.tag, Tag::Segment { .. }) || (c.body != 0 && b.m < 2.5) { continue; }
        let bb = c.shape.compute_aabb(&w.collider_pose(c));
        if (bb.maxs.y - floor).abs() < 0.04 { for (i, k) in held.iter_mut().enumerate() { let p = centre(i); *k |= p.x > bb.mins.x && p.x < bb.maxs.x && p.z > bb.mins.z && p.z < bb.maxs.z; } }
        if bb.mins.y > floor + 1.75 || bb.maxs.y < floor + 0.05 { continue; }
        // What lies about is stepped over if need be, a stack of boards hardly ever.
        let low = bb.maxs.y < floor + 0.22;
        let wide = if low { 0.18 } else { GIRTH + 0.16 };
        let (lo, hi) = (cell(bb.mins - v3(wide, 0.0, wide)), cell(bb.maxs + v3(wide, 0.0, wide)));
        for z in lo / NX..=hi / NX { for x in lo % NX..=hi % NX {
            let p = centre(x + NX * z);
            let d = v3((bb.mins.x - p.x).max(p.x - bb.maxs.x).max(0.0), 0.0, (bb.mins.z - p.z).max(p.z - bb.maxs.z).max(0.0));
            let k = &mut ok[x + NX * z];
            if low { if d.length() < wide { *k = k.max(if b.m > 15.0 { 15.0 } else { 3.0 }); } }
            else if d.length() < GIRTH { *k = f64::INFINITY; }
            else if d.length() < wide { *k = k.max(1.8); }
        } }
    }
    for (i, k) in ok.iter_mut().enumerate() { if ![0, 1, -1, NX as isize, -(NX as isize)].iter().all(|d| held.get((i as isize + d) as usize) == Some(&true)) { *k = f64::INFINITY; } }
    for o in others {
        for (i, k) in ok.iter_mut().enumerate() {
            let d = o.near(centre(i));
            if d < 0.34 && o.lies { *k = f64::INFINITY; } else if d < 0.55 { *k = k.max(3.0); }
        }
    }
    ok
}

/// The best place to get away to from `at` while the danger is at `threat`, and the way there. `nerve` 0 to 1 weighs
/// distance from the danger against time in the open. `others` are in the way and take the good places.
pub fn escape(w: &World, at: V3, threat: V3, floor: f64, nerve: f64, others: &[Other], rng: &mut Rng) -> Option<Way> {
    let ok = ground(w, floor, others);
    let start = (0..NX * NZ).filter(|&i| ok[i].is_finite()).min_by(|&a, &b| flat(centre(a) - at).length_squared().total_cmp(&flat(centre(b) - at).length_squared()))?;
    if flat(centre(start) - at).length() > 0.8 { return None; }
    // Shortest ways from here, with the ground near the danger counting for more.
    let mut cost = vec![f64::INFINITY; NX * NZ];
    let mut from = vec![usize::MAX; NX * NZ];
    let mut heap = std::collections::BinaryHeap::new();
    let key = |c: f64| std::cmp::Reverse((c * 1e6) as u64);
    cost[start] = 0.0;
    heap.push((key(0.0), start));
    while let Some((k, i)) = heap.pop() {
        if k < key(cost[i]) { continue; }
        let (x, z) = ((i % NX) as isize, (i / NX) as isize);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (u, v) = (x + dx, z + dz);
            if u < 0 || v < 0 || u >= NX as isize || v >= NZ as isize { continue; }
            let j = u as usize + NX * v as usize;
            if [j, (x + dx) as usize + NX * z as usize, x as usize + NX * v as usize].iter().any(|&k| !ok[k].is_finite()) { continue; }
            let near = flat(centre(j) - threat).length();
            let c = cost[i] + CELL * ((dx * dx + dz * dz) as f64).sqrt() * (ok[j] + 6.0 * (1.0 - near / 3.0).max(0.0));
            if c < cost[j] { cost[j] = c; from[j] = i; heap.push((key(c), j)); }
        }
    }
    let eye = v3(threat.x, floor + 1.5, threat.z);
    let mut best = (f64::NEG_INFINITY, start);
    for i in (0..NX * NZ).filter(|i| (i % NX + i / NX * 2) % 3 == 0) {
        if !cost[i].is_finite() { continue; }
        // Nobody cowers with a stack of boards at the heels.
        let (x, z) = ((i % NX) as isize, (i / NX) as isize);
        if (-2..=2).any(|a| (-2..=2).any(|b| { let (u, v) = (x + a, z + b); u >= 0 && v >= 0 && u < NX as isize && v < NZ as isize && { let k = ok[u as usize + NX * v as usize]; k >= 3.0 && k.is_finite() } })) { continue; }
        let p = centre(i);
        let far = flat(p - threat).length();
        let hid = [0.55, 1.05].map(|h| !seen(w, eye, p + v3(0.0, floor + h, 0.0)) as u8 as f64);
        // A place that somebody has, or is making for, is taken.
        let crowd: f64 = others.iter().map(|o| 3.5 * (1.0 - o.goal.map_or(o.near(p), |g| flat(g - p).length()) / 1.7).max(0.0)).sum();
        let score = 2.2 * hid[0] + 1.3 * hid[1] + (0.38 + 0.2 * nerve) * far.min(9.0) - 0.28 * cost[i] - crowd - 0.4 * (ok[i] - 1.0) + rng.f() * 0.5;
        if score > best.0 { best = (score, i); }
    }
    let mut cells = vec![best.1];
    while cells[cells.len() - 1] != start { cells.push(from[cells[cells.len() - 1]]); }
    cells.reverse();
    // Straight lines wherever nothing is in the way, over nothing worse than the way itself crosses.
    let clear = |a: usize, b: usize, rough: f64| {
        let (p, q) = (centre(a), centre(b));
        let n = ((q - p).length() / 0.08).ceil().max(1.0) as usize;
        (0..=n).all(|k| ok[cell(p + (q - p) * (k as f64 / n as f64))] <= rough)
    };
    let (mut turns, mut k) = (vec![], 0);
    while k + 1 < cells.len() {
        let mut j = cells.len() - 1;
        while j > k + 1 && !clear(cells[k], cells[j], cells[k..=j].iter().map(|&c| ok[c]).fold(1.0, f64::max)) { j -= 1; }
        let p = centre(cells[j]);
        turns.push([p.x, p.z]);
        k = j;
    }
    Some(Way { turns })
}

impl Way {
    pub fn goal(&self) -> Option<V3> { self.turns.last().map(|t| v3(t[0], 0.0, t[1])) }

    /// How fast one may still be here to get round the next corner.
    pub fn corner(&self, at: V3) -> f64 {
        let [a, b, ..] = self.turns[..] else { return f64::INFINITY };
        let (a, b) = (v3(a[0], 0.0, a[1]), v3(b[0], 0.0, b[1]));
        let to = flat(a - at);
        let turn = 1.0 - to.normalize_or_zero().dot((b - a).normalize_or_zero());
        (1.0 + 1.5 * (1.0 - turn).max(0.0) + 1.8 * to.length()).max(0.8)
    }

    /// Which way to go from `at` and how far there is left. Corners already reached are dropped.
    pub fn next(&mut self, at: V3) -> Option<(V3, f64)> {
        while let Some(&[x, z]) = self.turns.first() {
            let near = flat(v3(x, 0.0, z) - at).length();
            if near > if self.turns.len() > 1 { 0.35 } else { 0.2 } { break; }
            self.turns.remove(0);
        }
        let to = |t: &[f64; 2]| v3(t[0], 0.0, t[1]);
        let first = to(self.turns.first()?);
        let mut left = flat(first - at).length();
        for k in 1..self.turns.len() { left += (to(&self.turns[k]) - to(&self.turns[k - 1])).length(); }
        Some((flat(first - at).normalize_or_zero(), left))
    }
}
