//! Geometry and materials of the space: absorption, decay times, occlusion, reflections.

use crate::json::Json;
use crate::materials::{absorb_at, air_db_per_m, Mat, Materials};
use crate::objects::Known;

pub type V3 = [f32; 3];
pub const C: f32 = 344.0;

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub fn unit(a: V3, fallback: V3) -> V3 {
    let l = len(a);
    if l > 1e-6 { mul(a, 1.0 / l) } else { fallback }
}

/// Oriented box.
#[derive(Clone, Debug)]
pub struct Slab {
    pub c: V3,
    pub ax: [V3; 3],
    pub h: V3,
    pub mat: usize,
    /// Index into `panes`, for glass that can break.
    pub pane: Option<usize>,
}

impl Slab {
    pub(crate) fn local(&self, p: V3) -> V3 {
        let d = sub(p, self.c);
        [dot(d, self.ax[0]), dot(d, self.ax[1]), dot(d, self.ax[2])]
    }
    fn world(&self, l: V3) -> V3 {
        let mut p = self.c;
        for i in 0..3 {
            p = add(p, mul(self.ax[i], l[i]));
        }
        p
    }
    pub(crate) fn hit(&self, a: V3, b: V3) -> Option<(f32, f32)> {
        let (mut t0, mut t1) = (1e-4f32, 1.0f32 - 1e-4);
        for i in 0..3 {
            let d = b[i] - a[i];
            if d.abs() < 1e-7 {
                if a[i].abs() > self.h[i] {
                    return None;
                }
                continue;
            }
            let (mut u, mut v) = ((-self.h[i] - a[i]) / d, (self.h[i] - a[i]) / d);
            if u > v {
                std::mem::swap(&mut u, &mut v);
            }
            t0 = t0.max(u);
            t1 = t1.min(v);
            if t0 >= t1 {
                return None;
            }
        }
        Some((t0, t1))
    }
    fn contains(&self, p: V3, pad: f32) -> bool {
        let l = self.local(p);
        (0..3).all(|i| l[i].abs() <= self.h[i] + pad)
    }
    pub fn distance(&self, p: V3) -> f32 {
        let l = self.local(p);
        len([0, 1, 2].map(|i| (l[i].abs() - self.h[i]).max(0.0)))
    }
    pub fn dims(&self) -> V3 {
        let mut d = mul(self.h, 2.0);
        d.sort_by(|a, b| b.total_cmp(a));
        d
    }
    fn area(&self) -> f32 {
        let h = self.h;
        8.0 * (h[0] * h[1] + h[1] * h[2] + h[0] * h[2])
    }
    /// The world axis its thin side faces.
    pub(crate) fn thin_axis_world(&self) -> usize {
        let n = self.ax[self.thin_axis()];
        (0..3).max_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs())).unwrap()
    }
    pub(crate) fn thin_axis(&self) -> usize {
        (0..3).min_by(|&a, &b| self.h[a].total_cmp(&self.h[b])).unwrap()
    }
}

fn axes(q: &[f32]) -> [V3; 3] {
    if q.len() != 4 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

pub struct Room {
    pub open: bool,
    pub lo: V3,
    pub hi: V3,
    pub volume: f32,
    pub surface: f32,
    walls: [[f32; 7]; 6],
    whole: [[f32; 7]; 6],
    loose_area: [f32; 7],
    pub blockers: Vec<Slab>,
    pub solids: Vec<Slab>,
    pub panes: Vec<Slab>,
    pub broken: Vec<bool>,
    /// The loose things, in file order.
    pub props: Vec<Known>,
    pub people: f32,
}

/// Losses a half-finished shop has that the listed solids do not show: gaps, open joists,
/// stacked stock, rough edges. Set so the bare unit lands between 0.8 and 1.2 s.
const CLUTTER: [f32; 7] = [0.015, 0.030, 0.042, 0.050, 0.055, 0.062, 0.070];
/// Share of sound each bounce scatters out of the mirror direction.
const SCATTER: [f32; 7] = [0.03, 0.05, 0.08, 0.12, 0.17, 0.22, 0.28];
const PERSON: [f32; 7] = [0.15, 0.25, 0.50, 0.90, 1.10, 1.10, 1.05];

impl Room {
    pub fn default_json() -> &'static str {
        include_str!("default_room.json")
    }

    pub fn from_json(text: &str, m: &Materials) -> Result<Room, String> {
        Room::read(&Json::parse(text)?, None, m)
    }

    /// `air` is the box of a place beside the shop, whose faces are read elsewhere. The shop is centred on the origin.
    pub fn read(j: &Json, air: Option<(V3, V3)>, m: &Materials) -> Result<Room, String> {
        let open = j.get("open").is_true();
        let size = air.map(|(lo, hi)| sub(hi, lo)).or(j.get("size").vec3()).unwrap_or([12.0, 3.2, 7.5]);
        if size.iter().any(|s| !(*s > 0.5)) {
            return Err("room size must be positive metres".into());
        }
        let (lo, hi) = air.unwrap_or(([-size[0] / 2.0, 0.0, -size[2] / 2.0], [size[0] / 2.0, size[1], size[2] / 2.0]));
        let mut solids = Vec::new();
        for s in j.get("solids").arr() {
            if let Some(b) = read_solid(s, m) {
                solids.push(b);
            }
        }
        let mut panes = Vec::new();
        for p in j.get("panes").arr() {
            let s = p.get("size").floats();
            if let (Some(c), 3) = (p.get("pos").vec3(), s.len()) {
                let mut h = [s[0] / 2.0, s[1] / 2.0, s[2] / 2.0];
                let mut ax = axes(&p.get("quat").floats());
                if p.get("quat").floats().len() != 4 && c[0].abs() < hi[0] - 0.3 {
                    ax = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
                }
                h.iter_mut().for_each(|x| *x = x.max(0.002));
                panes.push(Slab { c, ax, h, mat: m.id(p.get("mat").str()), pane: Some(panes.len()) });
            }
        }
        let defaults: Vec<String> = {
            let w = j.get("walls").arr();
            let d = ["glass_annealed", "plaster", "concrete", "drywall", "brick", "plaster"];
            (0..6).map(|i| w.get(i).map(|v| v.str().to_string()).filter(|s| !s.is_empty()).unwrap_or(d[i].into())).collect()
        };
        let mut walls = [[0.0; 7]; 6];
        for (i, wall) in walls.iter_mut().enumerate().filter(|_| air.is_none()) {
            *wall = wall_absorption(i, lo, hi, &solids, &panes, m, m.id(&defaults[i]));
        }
        let inside = |s: &Slab| (0..3).all(|k| s.c[k] > lo[k] + 0.15 && s.c[k] < hi[k] - 0.15);
        let mut loose_area = [0.0; 7];
        for s in solids.iter().chain(&panes).filter(|s| inside(s)) {
            for k in 0..7 {
                loose_area[k] += s.area() * 0.7 * m.list[s.mat].absorb[k];
            }
        }
        let mut props = Vec::new();
        for p in j.get("props").arr() {
            let id = m.id(p.get("mat").str());
            let mat = &m.list[id];
            props.push(read_prop(p, id, mat));
            for s in p.get("shapes").arr() {
                let b = s.get("box").floats();
                if b.len() == 3 {
                    let a = 8.0 * (b[0] * b[1] + b[1] * b[2] + b[0] * b[2]);
                    for k in 0..7 {
                        loose_area[k] += a * 0.6 * mat.absorb[k];
                    }
                }
            }
        }
        let mut blockers: Vec<Slab> = solids
            .iter()
            .filter(|s| {
                let d = s.dims();
                d[1] >= 0.3 && inside(s) && m.name(s.mat) != "mineral_wool"
            })
            .cloned()
            .collect();
        blockers.extend(panes.iter().filter(|s| inside(s)).cloned());
        // Channels and skim coats close the slits that the drawings leave beside panels.
        for b in &mut blockers {
            let thin = b.thin_axis();
            (0..3).filter(|&k| k != thin).for_each(|k| b.h[k] += 0.03);
        }
        let broken = vec![false; panes.len()];
        let s = [size[0], size[1], size[2]];
        Ok(Room {
            open,
            lo,
            hi,
            volume: s[0] * s[1] * s[2],
            surface: 2.0 * (s[0] * s[1] + s[1] * s[2] + s[0] * s[2]),
            walls,
            whole: walls,
            loose_area,
            blockers,
            solids,
            panes,
            broken,
            props,
            people: 2.0,
        })
    }

    fn wall_areas(&self) -> [f32; 6] {
        let s = sub(self.hi, self.lo);
        let a = [s[1] * s[2], s[0] * s[2], s[0] * s[1]];
        [a[0], a[0], a[1], a[1], a[2], a[2]]
    }

    /// Time for the diffuse field to fall 60 dB at frequency `f`.
    pub fn rt60(&self, f: f32) -> f32 {
        if self.open {
            return 0.01;
        }
        let areas = self.wall_areas();
        let mut a = absorb_at(&self.loose_area, f) + self.people * absorb_at(&PERSON, f);
        if f > 8000.0 {
            a = self.loose_area[6] + self.people * PERSON[6];
        }
        for i in 0..6 {
            a += areas[i] * absorb_at(&self.walls[i], f);
        }
        a += self.surface * absorb_at(&CLUTTER, f);
        let mean = (a / self.surface).min(0.95);
        let eyring = -self.surface * (1.0 - mean).ln();
        0.161 * self.volume / (eyring + 4.0 * air_db_per_m(f) / 4.343 * self.volume)
    }

    /// What goes out through a broken pane in an outer wall does not come back. Only asked for when there is an outside.
    pub fn vent(&mut self, m: &Materials) {
        self.walls = self.whole;
        let areas = self.wall_areas();
        for (p, _) in self.panes.iter().zip(&self.broken).filter(|t| *t.1) {
            let i = 2 * p.thin_axis_world();
            let Some(w) = [i, i + 1].into_iter().find(|w| (p.c[w / 2] - if w % 2 == 0 { self.lo } else { self.hi }[w / 2]).abs() < 0.4) else { continue };
            let d = p.dims();
            for (a, shut) in self.walls[w].iter_mut().zip(&m.list[p.mat].absorb) {
                *a += d[0] * d[1] / areas[w] * (1.0 - shut);
            }
        }
    }

    pub fn mean_free_path(&self) -> f32 {
        4.0 * self.volume / self.surface
    }

    /// Mirror reflection gain of wall `i` (x lo, x hi, floor, ceiling, z lo, z hi).
    pub fn mirror(&self, i: usize, f: f32) -> f32 {
        (1.0 - absorb_at(&self.walls[i], f) - 0.4 * absorb_at(&CLUTTER, f) - absorb_at(&SCATTER, f)).max(0.02).sqrt()
    }

    pub fn standing(&self, s: &Slab) -> bool {
        s.pane.is_none_or(|p| !self.broken[p])
    }

    /// Pressure gain past everything between two points, per frequency.
    pub fn obstruct(&self, a: V3, b: V3, f: &[f32; 4], m: &Materials, skip: Option<usize>) -> [f32; 4] {
        let mut g = [1.0f32; 4];
        for (i, s) in self.blockers.iter().enumerate() {
            if Some(i) == skip || !self.standing(s) {
                continue;
            }
            let (la, lb) = (s.local(a), s.local(b));
            let Some((t0, t1)) = s.hit(la, lb) else { continue };
            let mid = [0, 1, 2].map(|k| la[k] + (lb[k] - la[k]) * 0.5 * (t0 + t1));
            let straight = len(sub(b, a));
            let mut detour = f32::MAX;
            let face = |t: f32, k: usize| (la[k] + (lb[k] - la[k]) * t).abs() > s.h[k] - 1e-4;
            for k in (0..3).filter(|&k| !(face(t0, k) && face(t1, k))) {
                for sg in [-1.0f32, 1.0] {
                    let mut e = mid;
                    e[k] = sg * (s.h[k] + 0.02);
                    let w = s.world(e);
                    let free = (0..3).all(|q| w[q] > self.lo[q] + 0.02 && w[q] < self.hi[q] - 0.02)
                        && !self.blockers.iter().enumerate().any(|(j, o)| j != i && self.standing(o) && o.contains(w, 0.01));
                    if free {
                        detour = detour.min(len(sub(w, a)) + len(sub(b, w)) - straight);
                    }
                }
            }
            let mat = &m.list[s.mat];
            let thick = 2.0 * s.h[s.thin_axis()];
            for k in 0..4 {
                let mass = (mat.rho * thick * f[k]).max(1.0);
                let through = (224.0 / mass).min(1.0);
                let around = if detour < 1e3 {
                    let n = 2.0 * detour * f[k] / C;
                    (1.0 / (3.0 + 20.0 * n).sqrt()).max(0.03)
                } else {
                    0.0
                };
                g[k] *= (through * through + around * around).sqrt().min(1.0);
            }
        }
        g
    }

    /// Length of free flight from `p` along `d` before a wall or standing blocker.
    pub fn flight(&self, p: V3, d: V3) -> f32 {
        let mut best = 40.0f32;
        if !self.open {
            for k in 0..3 {
                if d[k] > 1e-5 {
                    best = best.min((self.hi[k] - p[k]) / d[k]);
                } else if d[k] < -1e-5 {
                    best = best.min((self.lo[k] - p[k]) / d[k]);
                }
            }
        }
        let far = add(p, mul(d, best.max(0.1)));
        for s in self.blockers.iter().filter(|s| self.standing(s)) {
            if let Some((t, _)) = s.hit(s.local(p), s.local(far)) {
                best = best.min(t * best.max(0.1));
            }
        }
        best.max(0.0)
    }

    pub fn clamp_inside(&self, p: V3, pad: f32) -> V3 {
        if self.open {
            return [p[0], p[1].max(0.05), p[2]];
        }
        [0, 1, 2].map(|k| p[k].clamp(self.lo[k] + pad, self.hi[k] - pad))
    }

    /// The fixed thing of material `mat` nearest to a contact point.
    pub fn solid_at(&self, p: V3, mat: usize) -> Option<(usize, &Slab)> {
        self.solids
            .iter()
            .chain(&self.panes)
            .enumerate()
            .filter(|(_, s)| s.mat == mat)
            .map(|(i, s)| (i, s, s.distance(p)))
            .filter(|t| t.2 < 0.12)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|t| (t.0, t.1))
    }
}

fn read_prop(p: &Json, id: usize, mat: &Mat) -> Known {
    let (mut lo, mut hi, mut volume, mut round) = ([f32::MAX; 3], [f32::MIN; 3], 0.0, false);
    for s in p.get("shapes").arr() {
        let (b, c) = (s.get("box").floats(), s.get("cyl").floats());
        let points: Vec<V3> = s.get("hull").arr().iter().filter_map(|v| v.vec3()).collect();
        let (mid, h, filled) = match (b.len(), c.len()) {
            (3, _) => ([0.0; 3], [b[0], b[1], b[2]], 1.0),
            (_, 2) => ([0.0; 3], [c[0], c[1], c[0]], std::f32::consts::FRAC_PI_4),
            _ if !points.is_empty() => {
                let least = [0, 1, 2].map(|k| points.iter().fold(f32::MAX, |m, q| m.min(q[k])));
                let most = [0, 1, 2].map(|k| points.iter().fold(f32::MIN, |m, q| m.max(q[k])));
                (mul(add(least, most), 0.5), mul(sub(most, least), 0.5), 0.6)
            }
            _ => continue,
        };
        let ax = axes(&s.get("quat").floats());
        let mut at = s.get("pos").vec3().unwrap_or([0.0; 3]);
        for i in 0..3 {
            at = add(at, mul(ax[i], mid[i]));
        }
        for k in 0..3 {
            let reach = (0..3).map(|i| ax[i][k].abs() * h[i]).sum::<f32>();
            lo[k] = lo[k].min(at[k] - reach);
            hi[k] = hi[k].max(at[k] + reach);
        }
        round |= c.len() == 2 && c[0] > 0.015;
        volume += 8.0 * h[0] * h[1] * h[2] * filled;
    }
    let mass = p.get("mass").f32_or(0.1);
    let half = if volume > 0.0 { mul(sub(hi, lo), 0.5) } else { [0.5 * (mass / mat.rho).cbrt(); 3] };
    Known::weighed(mat, id, mass, half, volume, round)
}

fn read_solid(s: &Json, m: &Materials) -> Option<Slab> {
    let mat = m.id(s.get("mat").str());
    let ax = axes(&s.get("quat").floats());
    let pos = s.get("pos").vec3().unwrap_or([0.0; 3]);
    let size = s.get("size").floats();
    if s.get("points").arr().is_empty() && size.len() == 3 {
        let h = [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0];
        return Some(Slab { c: pos, ax, h, mat, pane: None });
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in s.get("points").arr() {
        let p = p.vec3()?;
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    let mut b = Slab { c: pos, ax, h: mul(sub(hi, lo), 0.5), mat, pane: None };
    b.c = b.world(mul(add(lo, hi), 0.5));
    Some(b)
}

fn wall_absorption(i: usize, lo: V3, hi: V3, solids: &[Slab], panes: &[Slab], m: &Materials, fallback: usize) -> [f32; 7] {
    let axis = i / 2;
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut sum = [0.0; 7];
    const N: usize = 14;
    for a in 0..N {
        for b in 0..N {
            let mut p = [0.0; 3];
            p[axis] = if i % 2 == 0 { lo[axis] } else { hi[axis] };
            p[u] = lo[u] + (hi[u] - lo[u]) * (a as f32 + 0.5) / N as f32;
            p[v] = lo[v] + (hi[v] - lo[v]) * (b as f32 + 0.5) / N as f32;
            let near = solids
                .iter()
                .chain(panes)
                .map(|s| (s.distance(p), s))
                .filter(|t| t.0 < 0.15)
                .min_by(|x, y| x.0.total_cmp(&y.0));
            let mat = near.map(|t| t.1.mat).unwrap_or(fallback);
            for k in 0..7 {
                sum[k] += m.list[mat].absorb[k] / (N * N) as f32;
            }
        }
    }
    sum
}
