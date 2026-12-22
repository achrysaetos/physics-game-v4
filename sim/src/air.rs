//! The air in the room as a coarse grid: slow draughts, the shove of a muzzle blast, the wake of moving
//! bodies, and the haze of dust and smoke it carries. Fine detail rides on top as puffs.
use crate::body::Tag;
use crate::math::*;
use crate::out::Out;
use crate::world::*;
use std::sync::Arc;

pub const N: [usize; 3] = [50, 15, 32];
pub const CELL: f64 = 0.25;
pub const ORG: V3 = V3::new(-6.25, -0.25, -4.0);
const EVERY: f64 = 1.0 / 30.0;
const CELLS: usize = N[0] * N[1] * N[2];

/// Velocities sit on cell faces, haze and pressure in cell centres.
#[derive(Clone, Default)]
pub struct Air {
    /// Empty until the first gust.
    u: Vec<f32>,
    v: Vec<f32>,
    w: Vec<f32>,
    p: Vec<f32>,
    pub haze: Vec<f32>,
    /// 1 where air can be, 0 in walls.
    open: Arc<Vec<f32>>,
    /// Mean square speed, for falling asleep.
    stir: f64,
    asleep: bool,
    /// The open air past the walls, when there is any, and the time there.
    pub out: Option<Arc<Out>>,
    t: f64,
}

#[inline] fn at(x: usize, y: usize, z: usize) -> usize { x + N[0] * (z + N[2] * y) }

impl Air {
    pub fn at(&self, p: V3) -> V3 {
        if let Some(o) = self.outside(p) { return o.wind(p, self.t); }
        if self.u.is_empty() || self.asleep { return V3::ZERO; }
        self.sample_at((p - ORG) / CELL)
    }
    /// The open air, if that is where this is.
    pub fn outside(&self, p: V3) -> Option<&Out> { self.out.as_deref().filter(|_| !Out::inside(p)) }
    fn sample_at(&self, g: V3) -> V3 {
        let g = g.as_vec3();
        v3(pick(&self.u, [g.x, g.y - 0.5, g.z - 0.5]) as f64, pick(&self.v, [g.x - 0.5, g.y, g.z - 0.5]) as f64, pick(&self.w, [g.x - 0.5, g.y - 0.5, g.z]) as f64)
    }

    /// Hand dust or smoke of this much extinction area, m2, to the cells round a point.
    pub fn soak(&mut self, p: V3, area: f64, size: f64) {
        if self.haze.is_empty() { self.haze = vec![0.0; CELLS]; }
        let g = (p - ORG) / CELL - V3::splat(0.5);
        let r = (size / CELL).clamp(0.6, 2.0);
        let c = [g.x.round() as i64, g.y.round() as i64, g.z.round() as i64];
        let mut near = [(0usize, 0.0f64); 27];
        let (mut n, mut sum, mut closest) = (0, 0.0, (0, f64::MAX));
        for y in c[1] - 1..=c[1] + 1 { for z in c[2] - 1..=c[2] + 1 { for x in c[0] - 1..=c[0] + 1 {
            if x < 0 || y < 0 || z < 0 || x >= N[0] as i64 || y >= N[1] as i64 || z >= N[2] as i64 { continue; }
            let i = at(x as usize, y as usize, z as usize);
            if !self.open.is_empty() && self.open[i] == 0.0 { continue; }
            let d = (v3(x as f64, y as f64, z as f64) - g).length_squared();
            let k = (1.0 - d / (4.0 * r * r)).max(0.0);
            if d < closest.1 { closest = (i, d); }
            near[n] = (i, k * k * k);
            n += 1;
            sum += near[n - 1].1;
        } } }
        if n == 0 { return; }
        // Beside a wall every open cell can lie out of reach; then the nearest takes it all.
        if sum <= 1e-9 { (near[0], n, sum) = ((closest.0, 1.0), 1, 1.0); }
        for (i, k) in &near[..n] { self.haze[*i] += (area / (CELL * CELL * CELL) * k / sum) as f32; }
    }

    /// Haze inside the room, x fastest, then y, then z.
    pub fn room(&self, out: &mut Vec<f32>) {
        if self.haze.iter().all(|&h| h < 1e-4) { return; }
        for z in 1..N[2] - 1 { for y in 1..N[1] - 1 { for x in 1..N[0] - 1 { out.push(self.haze[at(x, y, z)]); } } }
    }

    fn wake(&mut self) {
        if self.u.is_empty() {
            self.u = vec![0.0; CELLS];
            self.v = vec![0.0; CELLS];
            self.w = vec![0.0; CELLS];
            self.p = vec![0.0; CELLS];
            if self.haze.is_empty() { self.haze = vec![0.0; CELLS]; }
        }
        self.asleep = false;
        self.stir = 1.0;
    }

    /// Spread an impulse (N s) over the air within `r` of a point.
    pub fn push(&mut self, p: V3, j: V3, r: f64) {
        // Out of doors the breeze takes it.
        if self.outside(p).is_some() { return; }
        self.wake();
        let g = (p - ORG) / CELL;
        let reach = (r / CELL).max(1.0);
        let span = |c: f64, n: usize| ((c - reach).floor().max(0.0) as usize, ((c + reach).ceil() as usize).min(n - 1));
        let (xs, ys, zs) = (span(g.x, N[0]), span(g.y, N[1]), span(g.z, N[2]));
        let mut list = vec![];
        let mut sum = 0.0;
        for y in ys.0..=ys.1 { for z in zs.0..=zs.1 { for x in xs.0..=xs.1 {
            let d = v3(x as f64, y as f64, z as f64) + V3::splat(0.5) - g;
            let k = (1.0 - d.length_squared() / (reach * reach)).max(0.0);
            if k > 0.0 { sum += k; list.push((at(x, y, z), k)); }
        } } }
        if sum <= 0.0 { return; }
        let dv = j / (1.2 * CELL * CELL * CELL * sum);
        for (i, k) in list {
            self.u[i] = (self.u[i] as f64 + dv.x * k).clamp(-12.0, 12.0) as f32;
            self.v[i] = (self.v[i] as f64 + dv.y * k).clamp(-12.0, 12.0) as f32;
            self.w[i] = (self.w[i] as f64 + dv.z * k).clamp(-12.0, 12.0) as f32;
        }
    }

    fn map(&mut self, w: &World) {
        let mut open = vec![1.0f32; CELLS];
        for y in 0..N[1] { for z in 0..N[2] { for x in 0..N[0] {
            let edge = x == 0 || y == 0 || z == 0 || x == N[0] - 1 || y == N[1] - 1 || z == N[2] - 1;
            let c = ORG + (v3(x as f64, y as f64, z as f64) + V3::splat(0.5)) * CELL;
            if edge || w.filled(c, 0.4 * CELL) { open[at(x, y, z)] = 0.0; }
        } } }
        self.open = Arc::new(open);
    }

    pub fn step(&mut self, w: &World) {
        if self.out.is_some() { self.t = w.time(); }
        let every = (EVERY / w.rates.h).round() as u64;
        // In two halves, so that no picture has to wait for both.
        let (push, carry) = (w.tick % every == 0, w.tick % every == every / 2);
        if !(push || carry) || self.haze.is_empty() { return; }
        if self.open.is_empty() { self.map(w); }
        let dt = every as f64 * w.rates.h;
        if w.tick % (8 * every) == 0 { self.thin(8.0 * dt); }
        if self.u.is_empty() || self.asleep { return; }
        if push {
            self.bodies(w, dt);
            return self.project();
        }
        self.carry(dt);
        let mut e = 0.0f64;
        for i in 0..CELLS { e += (self.u[i] * self.u[i] + self.v[i] * self.v[i] + self.w[i] * self.w[i]) as f64; }
        self.stir = e / CELLS as f64;
        if self.stir < 2e-6 { self.asleep = true; }
    }

    /// Moving limbs and furniture drag the air along with them.
    fn bodies(&mut self, w: &World, dt: f64) {
        for &b in w.moving() {
            let bd = &w.bodies[b as usize];
            let k = &w.kin[b as usize];
            if bd.m < 0.5 || k.v.length_squared() < 0.09 { continue; }
            if let Tag::Gun(_) = bd.tag { continue; }
            let area = (bd.m / 900.0).powf(2.0 / 3.0);
            let rel = k.v - self.at(k.x);
            self.push(k.x, rel * (0.6 * area * rel.length() * dt), 0.3);
        }
    }

    fn project(&mut self) {
        let o = self.open.clone();
        let (u, v, w, p) = (&mut self.u[..CELLS], &mut self.v[..CELLS], &mut self.w[..CELLS], &mut self.p[..CELLS]);
        let o = &o[..CELLS];
        // Nothing blows through walls.
        for i in N[0] * N[2]..CELLS {
            u[i] *= o[i] * o[i - 1];
            v[i] *= o[i] * o[i - DY];
            w[i] *= o[i] * o[i - DZ];
        }
        for q in p.iter_mut() { *q *= 0.5; }
        for round in 0..14 {
            for y in 1..N[1] - 1 { for z in 1..N[2] - 1 {
                let from = 1 + ((y + z + round) & 1);
                for x in (from..N[0] - 1).step_by(2) {
                    let i = at(x, y, z);
                    let c = o[i - 1] + o[i + 1] + o[i - DY] + o[i + DY] + o[i - DZ] + o[i + DZ];
                    if o[i] * c == 0.0 { continue; }
                    // Pressure is zero in closed cells, so they drop out of the sum by themselves.
                    let s = p[i - 1] + p[i + 1] + p[i - DY] + p[i + DY] + p[i - DZ] + p[i + DZ];
                    let div = u[i + 1] - u[i] + v[i + DY] - v[i] + w[i + DZ] - w[i];
                    p[i] += 1.6 * ((s - div) / c - p[i]);
                }
            } }
        }
        for i in N[0] * N[2]..CELLS {
            u[i] -= (p[i] - p[i - 1]) * o[i] * o[i - 1];
            v[i] -= (p[i] - p[i - DY]) * o[i] * o[i - DY];
            w[i] -= (p[i] - p[i - DZ]) * o[i] * o[i - DZ];
        }
    }

    /// The draughts of a closed room are too slow to follow, but in time they spread the haze through it.
    fn thin(&mut self, dt: f64) {
        let k = (0.008 * dt / (CELL * CELL)) as f32;
        let (o, h) = (&self.open, &self.haze);
        let mut to = h.clone();
        for y in 1..N[1] - 1 { for z in 1..N[2] - 1 { for x in 1..N[0] - 1 {
            let i = at(x, y, z);
            if o[i] == 0.0 { continue; }
            for j in [i - 1, i + 1, i - DY, i + DY, i - DZ, i + DZ] { to[i] += k * o[j] * (h[j] - h[i]); }
        } } }
        self.haze = to;
    }

    /// Everything moves along with the wind at the middle of its cell.
    fn carry(&mut self, dt: f64) {
        let k = (dt / CELL) as f32 * 0.5;
        let fade = exp(-dt / 6.0) as f32;
        let sink = 0.004 * 2.0 * k;
        let mut to = [vec![0.0f32; CELLS], vec![0.0f32; CELLS], vec![0.0f32; CELLS], vec![0.0f32; CELLS]];
        let (u, v, w) = (&self.u[..CELLS], &self.v[..CELLS], &self.w[..CELLS]);
        for y in 1..N[1] - 1 { for z in 1..N[2] - 1 { for x in 1..N[0] - 1 {
            let i = at(x, y, z);
            if self.open[i] == 0.0 { continue; }
            let d = [(u[i] + u[i + 1]) * k, (v[i] + v[i + DY]) * k, (w[i] + w[i + DZ]) * k];
            if d[0].abs() + d[1].abs() + d[2].abs() < 1e-3 {
                for (t, f) in to.iter_mut().zip([u, v, w, &self.haze[..]]) { t[i] = f[i]; }
                continue;
            }
            let g = [x as f32 - d[0], y as f32 - d[1], z as f32 - d[2]];
            to[0][i] = fade * pick(u, g);
            to[1][i] = fade * pick(v, g);
            to[2][i] = fade * pick(w, g);
            to[3][i] = pick(&self.haze, [g[0], g[1] + sink, g[2]]) * (1.0 - 0.006 * dt as f32);
        } } }
        let [u, v, w, c] = to;
        self.u = u;
        self.v = v;
        self.w = w;
        self.haze = c;
    }
}

const DY: usize = N[0] * N[2];
const DZ: usize = N[0];

fn pick(f: &[f32], p: [f32; 3]) -> f32 {
    let (x, y, z) = (p[0].clamp(0.0, N[0] as f32 - 1.01), p[1].clamp(0.0, N[1] as f32 - 1.01), p[2].clamp(0.0, N[2] as f32 - 1.01));
    let (i, j, k) = (x as usize, y as usize, z as usize);
    let (a, b, c) = (x - i as f32, y - j as f32, z - k as f32);
    let n = at(i, j, k);
    let f = &f[n..n + DY + DZ + 2];
    let row = |o: usize| f[o] + (f[o + 1] - f[o]) * a;
    let (p, q) = (row(0) + (row(DZ) - row(0)) * c, row(DY) + (row(DY + DZ) - row(DY)) * c);
    p + (q - p) * b
}
