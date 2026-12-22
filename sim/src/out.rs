//! What lies past the shop's walls when an area is open beside it: how high the ground is and where there is room to walk on it,
//! how the breeze goes round the houses, and how deep is too deep. Worked out once from what stands there, and shared by every
//! copy of the world. With no area open none of this exists, and the shop behaves as it always has.
use crate::body::Collider;
use crate::damage::stuff;
use crate::math::*;
use crate::world::World;
use parry3d_f64::bounding_volume::Aabb;

/// The ground the shop has of its own: half its length out to the west, and to each side.
const OWN: [f64; 2] = [-20.5, 12.5];
/// The inside of the shop, where its own air and its own plans hold.
const INSIDE: [V3; 2] = [V3::new(-6.2, -0.2, -3.95), V3::new(6.2, 3.45, 3.95)];
pub const CELL: f64 = 0.25;
/// Half a body's width with an elbow out.
const GIRTH: f64 = 0.27;
/// Lower than this one steps over things, and under this height there is no walking.
const STEP: f64 = 0.22;
const HEAD: f64 = 1.75;
/// The breeze is worked out in coarser cells, at the height of a chest.
const WIDE: f64 = 0.5;
/// Its mean speed down the middle of the street, m/s, and how much comes in by the side street, on the west.
const BREEZE: f64 = 0.6;
const ASIDE: f64 = 0.15;

pub struct Out {
    /// Corner and number of cells of the map of the ground.
    lo: [f64; 2],
    n: [usize; 2],
    ground: Vec<f32>,
    room: Vec<bool>,
    /// The same for the breeze, x and z speeds in m/s at two metres up.
    wlo: [f64; 2],
    wn: [usize; 2],
    wind: Vec<[f32; 2]>,
    /// Whatever sinks below this has left the world.
    pub pit: f64,
}

/// Where an upright line through (x, z) enters and leaves a convex solid.
fn column(c: &Collider, at: &Pose, x: f64, z: f64) -> Option<(f64, f64)> {
    let back = at.rotation.inverse();
    let (o, d) = (back * (v3(x, 0.0, z) - at.translation), back * V3::Y);
    let (mut a, mut b) = (f64::NEG_INFINITY, f64::INFINITY);
    let mut clip = |n: f64, off: f64| if n.abs() < 1e-9 { if off > 0.0 { a = 1.0; b = 0.0; } } else if n > 0.0 { b = b.min(-off / n) } else { a = a.max(-off / n) };
    if let Some(h) = c.half { for k in 0..3 { clip(d[k], o[k] - h[k]); clip(-d[k], -o[k] - h[k]); } }
    else if let Some(p) = &c.planes { for (n, off) in p.iter() { clip(n.dot(d), n.dot(o) - off); } }
    else { return None; }
    (a < b).then_some((a, b))
}

impl Out {
    /// None when `w` holds no more than the shop.
    pub fn of(w: &World) -> Option<Out> {
        let fixed: Vec<(&Collider, Pose, Aabb)> = w.bodies[0].colliders.iter().map(|&c| { let c = &w.colliders[c as usize]; let at = w.collider_pose(c); (c, at, c.shape.compute_aabb(&at)) }).collect();
        let (lo, hi) = fixed.iter().fold((V3::splat(1e9), V3::splat(-1e9)), |(a, b), (_, _, bb)| (a.min(bb.mins), b.max(bb.maxs)));
        if lo.x > OWN[0] && lo.z > -OWN[1] && hi.z < OWN[1] { return None; }
        // Glass is left to whoever asks, for it may be gone by then.
        let solid = || fixed.iter().filter(|(c, _, bb)| !stuff(c.mat).is_glass() && bb.mins.y < 3.0);
        // Past what stands on it the bare ground is of no interest.
        let (mut near, mut far) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for (_, _, bb) in solid().filter(|x| x.2.maxs.y > -0.3) { for (k, a) in [0, 2].into_iter().enumerate() { near[k] = near[k].min(bb.mins[a]); far[k] = far[k].max(bb.maxs[a]); } }
        let n = [0, 1].map(|k| ((far[k] - near[k]) / CELL).ceil() as usize + 1);
        let mut o = Out { lo: near, n, ground: vec![f32::NAN; n[0] * n[1]], room: vec![true; n[0] * n[1]], wlo: [0.0; 2], wn: [0; 2], wind: vec![], pit: lo.y - 2.0 };
        // Everything solid over each cell, lowest first.
        let mut spans: Vec<(u32, f32, f32)> = vec![];
        for (c, at, bb) in solid() { o.each(bb, 0.0, |i, x, z| if let Some((a, b)) = column(c, at, x, z) { spans.push((i as u32, a as f32, b as f32)); }); }
        spans.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for s in spans.chunk_by(|a, b| a.0 == b.0) {
            let mut top = s[0].2;
            // Nobody gets into a gap this low.
            for x in &s[1..] { if x.1 <= top + 0.4 { top = top.max(x.2); } }
            o.ground[s[0].0 as usize] = top;
        }
        // Whatever comes within half a body's width between shin and crown is in the way.
        for (c, at, bb) in solid() {
            let back = at.rotation.inverse();
            let mut shut = vec![];
            o.each(bb, GIRTH, |i, x, z| {
                let g = o.ground[i] as f64;
                if g.is_nan() || bb.mins.y > g + HEAD || bb.maxs.y < g + STEP { return; }
                if [STEP + GIRTH, 0.85, 1.2, HEAD - GIRTH].iter().any(|h| c.surface(back * (v3(x, g + h, z) - at.translation)).0 < GIRTH) { shut.push(i); }
            });
            for i in shut { o.room[i] = false; }
        }
        for i in 0..o.room.len() { if o.ground[i].is_nan() || o.ground[i] > 1.4 { o.room[i] = false; } }
        o.blow(&fixed);
        Some(o)
    }

    /// Every cell with its middle in a box, or within `by` of it.
    fn each(&self, bb: &Aabb, by: f64, mut f: impl FnMut(usize, f64, f64)) {
        let span = |k: usize, a: usize| (((bb.mins[a] - by - self.lo[k]) / CELL - 0.5).ceil().max(0.0) as usize, ((bb.maxs[a] + by - self.lo[k]) / CELL - 0.5).floor().min(self.n[k] as f64 - 1.0));
        let ((x0, x1), (z0, z1)) = (span(0, 0), span(1, 2));
        if x1 < 0.0 || z1 < 0.0 { return; }
        for z in z0..=z1 as usize { for x in x0..=x1 as usize { f(x + self.n[0] * z, self.lo[0] + (x as f64 + 0.5) * CELL, self.lo[1] + (z as f64 + 0.5) * CELL); } }
    }

    fn cell(&self, x: f64, z: f64) -> Option<usize> {
        let (i, j) = ((x - self.lo[0]) / CELL, (z - self.lo[1]) / CELL);
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.n[0] && (j as usize) < self.n[1]).then(|| i as usize + self.n[0] * j as usize)
    }

    /// Middle of the cell that a point is in, whether it is on the map or not.
    pub fn middle(&self, p: V3) -> V3 {
        let f = |x: f64, k: usize| self.lo[k] + (((x - self.lo[k]) / CELL).floor() + 0.5) * CELL;
        v3(f(p.x, 0), 0.0, f(p.z, 1))
    }

    /// Height of the ground there, whatever stands on it included. None off the edge.
    pub fn ground(&self, x: f64, z: f64) -> Option<f64> { self.cell(x, z).map(|i| self.ground[i] as f64).filter(|g| !g.is_nan()) }

    /// The ground where someone could stand and walk, glass and loose things aside.
    pub fn walk(&self, x: f64, z: f64) -> Option<f64> { self.cell(x, z).filter(|&i| self.room[i]).map(|i| self.ground[i] as f64) }

    pub fn inside(p: V3) -> bool { p.cmpgt(INSIDE[0]).all() && p.cmplt(INSIDE[1]).all() }

    /// How a breeze from the north finds its way between the houses: what blows in at one end of the street and a little by the
    /// side street goes out at the other end, round whatever is in the way, and stands still in blind alleys.
    fn blow(&mut self, fixed: &[(&Collider, Pose, Aabb)]) {
        const CHEST: f64 = 1.4;
        let hi = [0, 1].map(|k| self.lo[k] + self.n[k] as f64 * CELL);
        // Only as far as the houses go; past their ends it blows on as it does there.
        let built = fixed.iter().filter(|x| x.2.mins.y < CHEST && x.2.maxs.y > 3.0).fold((f64::INFINITY, f64::NEG_INFINITY), |a, x| (a.0.min(x.2.mins.z), a.1.max(x.2.maxs.z)));
        self.wlo = [self.lo[0], built.0.max(self.lo[1])];
        let n = [((hi[0] - self.wlo[0]) / WIDE).ceil() as usize + 2, ((built.1.min(hi[1]) - self.wlo[1]) / WIDE).ceil() as usize + 2];
        self.wlo[0] -= WIDE;
        self.wlo[1] -= WIDE;
        self.wn = n;
        let mut open = vec![true; n[0] * n[1]];
        for i in 0..open.len() { if i % n[0] == 0 || i % n[0] == n[0] - 1 || i / n[0] == 0 || i / n[0] == n[1] - 1 { open[i] = false; } }
        for (c, at, bb) in fixed.iter().filter(|x| x.2.mins.y < CHEST + 0.2 && x.2.maxs.y > CHEST - 0.2) {
            let back = at.rotation.inverse();
            let span = |k: usize, a: usize| (((bb.mins[a] - self.wlo[k]) / WIDE - 1.0).max(0.0) as usize, (((bb.maxs[a] - self.wlo[k]) / WIDE + 1.0).max(0.0) as usize).min(n[k] - 1));
            let ((x0, x1), (z0, z1)) = (span(0, 0), span(1, 2));
            // Slim posts do not count.
            if (bb.maxs.x - bb.mins.x).max(bb.maxs.z - bb.mins.z) < 0.4 { continue; }
            for z in z0..=z1 { for x in x0..=x1 {
                let p = v3(self.wlo[0] + (x as f64 + 0.5) * WIDE, CHEST, self.wlo[1] + (z as f64 + 0.5) * WIDE);
                if c.surface(back * (p - at.translation)).0 < 0.5 * WIDE { open[x + n[0] * z] = false; }
            } }
        }
        // Speeds sit on the faces between cells, from the lower side.
        let (mut u, mut v) = (vec![0.0f64; open.len()], vec![0.0f64; open.len()]);
        let street = |i: usize| { let x = self.wlo[0] + (i as f64 + 0.5) * WIDE; x > -18.2 && x < -6.4 };
        let (first, last): (Vec<usize>, Vec<usize>) = (0..n[0]).filter(|&x| street(x)).map(|x| (x + n[0], x + n[0] * (n[1] - 2))).filter(|&(a, b)| open[a] && open[b]).unzip();
        let west: Vec<usize> = (0..n[1]).map(|z| 1 + n[0] * z).filter(|&i| open[i]).filter(|&i| self.ground(self.wlo[0] + 1.6 * WIDE, self.wlo[1] + ((i / n[0]) as f64 + 0.5) * WIDE).is_some_and(|g| g.abs() < 0.1)).collect();
        for &i in &first { v[i] = BREEZE; }
        for &i in &west { u[i] = ASIDE; }
        for &i in &last { v[i + n[0]] = (BREEZE * first.len() as f64 + ASIDE * west.len() as f64) / last.len().max(1) as f64; }
        let mut p = vec![0.0f64; open.len()];
        let shut = |i: usize, j: usize| !(open[i] && open[j]);
        for round in 0..600 {
            for z in 1..n[1] - 1 { for x in (1 + (z + round) % 2..n[0] - 1).step_by(2) {
                let i = x + n[0] * z;
                if !open[i] { continue; }
                let (mut sum, mut k) = (0.0, 0.0);
                for j in [i - 1, i + 1, i - n[0], i + n[0]] { if open[j] { sum += p[j]; k += 1.0; } }
                if k == 0.0 { continue; }
                let div = u[i + 1] - u[i] + v[i + n[0]] - v[i];
                p[i] += 1.85 * ((sum - div) / k - p[i]);
            } }
        }
        for i in n[0]..open.len() {
            if !shut(i, i - 1) { u[i] -= p[i] - p[i - 1]; }
            if !shut(i, i - n[0]) { v[i] -= p[i] - p[i - n[0]]; }
        }
        self.wind = (0..open.len()).map(|i| {
            if !open[i] { return [0.0; 2]; }
            let q = [0.5 * (u[i] + u[i + 1]), 0.5 * (v[i] + v[i + n[0]])];
            // Air that has to squeeze past something does not get much faster than this.
            let k = (1.5 * BREEZE / q[0].hypot(q[1]).max(1e-9)).min(1.0);
            [(q[0] * k) as f32, (q[1] * k) as f32]
        }).collect();
    }

    /// The breeze at a point. It comes in lulls and gusts that travel along with it, swings a little from side to side, and drags on the ground.
    pub fn wind(&self, p: V3, t: f64) -> V3 {
        if self.wind.is_empty() { return V3::ZERO; }
        let f = |x: f64, k: usize| { let x = ((x - self.wlo[k]) / WIDE - 0.5).clamp(1.0, self.wn[k] as f64 - 2.001); (x as usize, x.fract()) };
        let ((i, a), (j, b)) = (f(p.x, 0), f(p.z, 1));
        let g = |i: usize, j: usize| { let v = self.wind[i + self.wn[0] * j]; v3(v[0] as f64, 0.0, v[1] as f64) };
        let v = (g(i, j) * (1.0 - a) + g(i + 1, j) * a) * (1.0 - b) + (g(i, j + 1) * (1.0 - a) + g(i + 1, j + 1) * a) * b;
        let up = (p.y - self.ground(p.x, p.z).filter(|g| *g < p.y + 0.3).unwrap_or(-0.03)).max(0.0);
        let s = t - 1.6 * p.z;
        let (gust, swing) = (1.0 + 0.30 * sin(0.41 * s) + 0.18 * sin(1.13 * s + 0.7 * p.x), 0.22 * sin(0.29 * s + 1.0) + 0.14 * sin(0.83 * s + 0.4 * p.x));
        (v + v3(v.z, 0.0, -v.x) * swing) * (gust * 1.07 * up / (up + 0.15))
    }

    /// A picture of the map as text, north at the left and the west at the top, for looking at.
    pub fn draw(&self, by: usize) -> String {
        let mut o = String::new();
        for x in (0..self.n[0]).step_by(by) {
            for z in (0..self.n[1]).step_by(by) {
                let i = x + self.n[0] * z;
                o.push(if self.ground[i].is_nan() { ' ' } else if !self.room[i] { '#' } else { match (self.ground[i] * 10.0).round() as i32 { ..=-2 => '_', -1 | 0 => '.', k => char::from_digit(k.min(9) as u32, 10).unwrap() } });
            }
            o.push('\n');
        }
        o
    }
}
