//! Where someone frightened goes: what floor can be walked on, which places the danger cannot see, and the way there.
use super::*;
use crate::body::Collider;
use crate::damage::stuff;

/// Half a body's width with an elbow out.
const GIRTH: f64 = 0.27;
/// A foot can take this much from one cell to the next of the ground outdoors.
const RISE: f64 = 0.07;

/// Floor cut into square cells, and which of them are free.
struct Plan { cell: f64, nx: usize, nz: usize, mid: V3, ok: Vec<bool>, /** Height of each cell's floor. */ y: Vec<f64> }

impl Plan {
    fn centre(&self, i: usize) -> V3 { v3(((i % self.nx) as f64 + 0.5 - self.nx as f64 * 0.5) * self.cell + self.mid.x, 0.0, ((i / self.nx) as f64 + 0.5 - self.nz as f64 * 0.5) * self.cell + self.mid.z) }
    fn cell(&self, p: V3) -> usize {
        let f = |x: f64, n: usize| ((x / self.cell + n as f64 * 0.5) as isize).clamp(0, n as isize - 1) as usize;
        f(p.x - self.mid.x, self.nx) + self.nx * f(p.z - self.mid.z, self.nz)
    }

    /// The shop, wherever in it one stands.
    fn shop(w: &World, floor: f64) -> Plan {
        let mut plan = Plan { cell: 0.2, nx: 62, nz: 40, mid: V3::ZERO, ok: vec![true; 62 * 40], y: vec![floor; 62 * 40] };
        plan.block(w, |_| true);
        plan
    }

    /// With an area open: the ground around someone, as far as they look for a way.
    fn around(w: &World, out: &crate::out::Out, at: V3, floor: f64) -> Plan {
        let n = 80;
        let mut plan = Plan { cell: crate::out::CELL, nx: n, nz: n, mid: out.middle(at) - v3(0.5, 0.0, 0.5) * crate::out::CELL, ok: vec![false; n * n], y: vec![floor; n * n] };
        for i in 0..n * n { let c = plan.centre(i); if let Some(g) = out.walk(c.x, c.z) { (plan.ok[i], plan.y[i]) = (true, g); } }
        // What is fixed is on the map already, all but the glass.
        plan.block(w, |c| c.body != 0 || stuff(c.mat).is_glass());
        plan
    }

    /// Close the cells that furniture, walls and the like stand on.
    fn block(&mut self, w: &World, counts: impl Fn(&Collider) -> bool) {
        for c in &w.colliders {
            let b = &w.bodies[c.body as usize];
            if !c.alive || c.ghost || matches!(b.tag, Tag::Segment { .. }) || (c.body != 0 && b.m < 2.5) || !counts(c) { continue; }
            let bb = c.shape.compute_aabb(&w.collider_pose(c));
            let floor = self.y[self.cell((bb.mins + bb.maxs) * 0.5)];
            if bb.mins.y > floor + 1.75 || bb.maxs.y < floor + 0.22 { continue; }
            let (lo, hi) = (self.cell(bb.mins - v3(GIRTH, 0.0, GIRTH)), self.cell(bb.maxs + v3(GIRTH, 0.0, GIRTH)));
            for z in lo / self.nx..=hi / self.nx { for x in lo % self.nx..=hi % self.nx {
                let p = self.centre(x + self.nx * z);
                let d = v3((bb.mins.x - p.x).max(p.x - bb.maxs.x).max(0.0), 0.0, (bb.mins.z - p.z).max(p.z - bb.maxs.z).max(0.0));
                if d.length() < GIRTH { self.ok[x + self.nx * z] = false; }
            } }
        }
    }
}

/// A way over the floor, from the next corner to the last one.
#[derive(Clone, Debug, Default)]
pub struct Way { pub turns: Vec<[f64; 2]> }

/// Can one see from `a` to `b`? Glass, people and small things do not hide anything.
pub fn seen(w: &World, a: V3, b: V3) -> bool {
    let d = b - a;
    let l = d.length();
    l < 0.05 || w.cast(a, d / l, l - 0.02, |c, _| {
        let c = &w.colliders[c as usize];
        !stuff(c.mat).is_glass() && !matches!(w.bodies[c.body as usize].tag, Tag::Segment { .. }) && (c.body == 0 || w.bodies[c.body as usize].m > 1.0)
    }).is_none()
}

/// The best place to get away to from `at` while the danger is at `threat`, and the way there. `nerve` 0 to 1 weighs
/// distance from the danger against time in the open.
pub fn escape(w: &World, at: V3, threat: V3, floor: f64, nerve: f64, rng: &mut Rng) -> Option<Way> {
    let (plan, far) = match &w.out { Some(out) => (Plan::around(w, out, at, floor), 13.0), None => (Plan::shop(w, floor), 9.0) };
    let (nx, nz, n) = (plan.nx, plan.nz, plan.ok.len());
    let ok = &plan.ok;
    let start = (0..n).filter(|&i| ok[i]).min_by(|&a, &b| flat(plan.centre(a) - at).length_squared().total_cmp(&flat(plan.centre(b) - at).length_squared()))?;
    if flat(plan.centre(start) - at).length() > 0.8 { return None; }
    // Shortest ways from here, with the ground near the danger counting for more.
    let mut cost = vec![f64::INFINITY; n];
    let mut from = vec![usize::MAX; n];
    let mut heap = std::collections::BinaryHeap::new();
    let key = |c: f64| std::cmp::Reverse((c * 1e6) as u64);
    cost[start] = 0.0;
    heap.push((key(0.0), start));
    while let Some((k, i)) = heap.pop() {
        if k < key(cost[i]) { continue; }
        let (x, z) = ((i % nx) as isize, (i / nx) as isize);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (u, v) = (x + dx, z + dz);
            if u < 0 || v < 0 || u >= nx as isize || v >= nz as isize { continue; }
            let j = u as usize + nx * v as usize;
            if !ok[j] || !ok[(x + dx) as usize + nx * z as usize] || !ok[x as usize + nx * v as usize] || (plan.y[j] - plan.y[i]).abs() > RISE { continue; }
            let near = flat(plan.centre(j) - threat).length();
            let c = cost[i] + plan.cell * ((dx * dx + dz * dz) as f64).sqrt() * (1.0 + 6.0 * (1.0 - near / 3.0).max(0.0));
            if c < cost[j] { cost[j] = c; from[j] = i; heap.push((key(c), j)); }
        }
    }
    let eye = v3(threat.x, w.out.as_ref().and_then(|o| o.walk(threat.x, threat.z)).unwrap_or(floor) + 1.5, threat.z);
    let mut spots = vec![];
    for i in (0..n).filter(|i| (i % nx + i / nx * 2) % if w.out.is_some() { 5 } else { 3 } == 0) {
        if !cost[i].is_finite() { continue; }
        let x = [(0.38 + 0.2 * nerve) * flat(plan.centre(i) - threat).length().min(far), 0.28 * cost[i], rng.f() * 0.25];
        spots.push((x[0] - x[1] + x[2], i, x));
    }
    // The most promising first, until none that is left could be better for being out of sight.
    spots.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut best = (f64::NEG_INFINITY, start);
    for &(most, i, x) in &spots {
        if most + 3.9 < best.0 { break; }
        let to = plan.centre(i) + v3(0.0, plan.y[i], 0.0);
        // From twenty paces off low things hide only who lies down, and posts nobody: there it takes something as wide as a body.
        let hid = if w.out.is_none() { [0.55, 1.05].map(|h| !seen(w, eye, to + v3(0.0, h, 0.0)) as u8 as f64) } else {
            let side = flat(to - threat).cross(V3::Y).normalize_or_zero() * 0.2;
            [0.75, 1.3].map(|h| [side, -side].iter().all(|s| !seen(w, eye, to + *s + v3(0.0, h, 0.0))) as u8 as f64)
        };
        let score = if w.out.is_none() { 2.2 } else { 1.6 } * hid[0] + if w.out.is_none() { 1.3 } else { 2.2 } * hid[1] + x[0] - x[1] + x[2];
        if score > best.0 { best = (score, i); }
    }
    let mut cells = vec![best.1];
    while cells[cells.len() - 1] != start { cells.push(from[cells[cells.len() - 1]]); }
    cells.reverse();
    // Straight lines wherever nothing is in the way.
    let clear = |a: usize, b: usize| {
        let (p, q) = (plan.centre(a), plan.centre(b));
        let n = ((q - p).length() / 0.08).ceil().max(1.0) as usize;
        let mut y = plan.y[a];
        (0..=n).all(|k| { let c = plan.cell(p + (q - p) * (k as f64 / n as f64)); let level = (plan.y[c] - y).abs() <= RISE; y = plan.y[c]; ok[c] && level })
    };
    let (mut turns, mut k) = (vec![], 0);
    while k + 1 < cells.len() {
        let mut j = cells.len() - 1;
        while j > k + 1 && !clear(cells[k], cells[j]) { j -= 1; }
        let p = plan.centre(cells[j]);
        turns.push([p.x, p.z]);
        k = j;
    }
    Some(Way { turns })
}

impl Way {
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
