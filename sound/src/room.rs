//! Geometry and materials of the space: absorption, decay times, occlusion, reflections.

use crate::dsp::Rng;
use crate::json::Json;
use crate::materials::{absorb_at, air_db_per_m, Mat, Materials};
use crate::objects::Known;
use crate::things::named;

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
    /// Half its extent along a world axis.
    fn reach(&self, axis: usize) -> f32 {
        (0..3).map(|i| self.ax[i][axis].abs() * self.h[i]).sum()
    }
    pub fn thin_axis(&self) -> usize {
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
    pub faces: [Face; 6],
    loose_area: [f32; 7],
    /// Surface and size of every loose thing too small to mirror or to throw a shadow of its own.
    clutter: Vec<(f32, f32)>,
    pub blockers: Vec<Slab>,
    pub solids: Vec<Slab>,
    pub panes: Vec<Slab>,
    pub broken: Vec<bool>,
    /// The loose things, in file order.
    pub props: Vec<Known>,
    pub people: f32,
}

/// What no drawing shows: slits, cables, sockets, edges, dust. The barest real rooms at hand (145 to 250 m3,
/// 1.9 to 2.5 s) take 0.06 of what falls on them, where the tables give their stone, plaster and glass 0.04.
const CLUTTER: [f32; 7] = [0.010, 0.015, 0.020, 0.022, 0.022, 0.025, 0.030];
/// Share of sound each bounce scatters out of the mirror direction for what no drawing shows:
/// edges, frames, fixings, skirting. Relief that the solids do show comes on top.
const SCATTER: [f32; 7] = [0.03, 0.04, 0.05, 0.07, 0.10, 0.14, 0.18];
/// Surface of lamps, pipes, fittings and other loose things that no drawing shows, against that of the walls.
/// Even bare rooms, measured, sit in a wash of scattered sound from 2 or 3 ms after the straight sound on.
const UNDRAWN: f32 = 0.1;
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
        // Each side is a material, or the absorption itself from 125 Hz to 8 kHz; all ones is open sky.
        let bare = |i: usize| {
            let w = j.get("walls").arr().get(i);
            let own = w.and_then(|v| <[f32; 7]>::try_from(v.floats()).ok());
            let name = w.map(|v| v.str()).filter(|s| !s.is_empty());
            own.unwrap_or(m.list[m.id(name.unwrap_or(["glass_annealed", "plaster", "concrete", "drywall", "brick", "plaster"][i]))].absorb)
        };
        let faces = [0, 1, 2, 3, 4, 5].map(|i| match air {
            None => Face::look(i, lo, hi, &solids, &panes, m, bare(i)),
            Some(_) => Face { soft: bare(i), panes: Vec::new(), depth: Vec::new() },
        });
        let inside = |s: &Slab| (0..3).all(|k| s.c[k] > lo[k] + 0.15 && s.c[k] < hi[k] - 0.15);
        let mut loose_area = [0.0; 7];
        let mut clutter = Vec::new();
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
                    clutter.push((a, (a / 6.0).sqrt()));
                }
            }
        }
        let blocks = |s: &&Slab| s.dims()[1] >= 0.3 && inside(s) && m.name(s.mat) != "mineral_wool";
        let mut blockers: Vec<Slab> = solids.iter().filter(blocks).cloned().collect();
        clutter.extend(solids.iter().filter(|s| inside(s) && !blocks(s)).map(|s| (s.area(), (s.area() / 6.0).sqrt())));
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
            faces,
            loose_area,
            clutter,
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
            a += areas[i] * self.absorption(i, f);
        }
        a += self.surface * absorb_at(&CLUTTER, f);
        let mean = (a / self.surface).min(0.95);
        let eyring = -self.surface * (1.0 - mean).ln();
        0.161 * self.volume / (eyring + 4.0 * air_db_per_m(f) / 4.343 * self.volume)
    }

    pub fn mean_free_path(&self) -> f32 {
        4.0 * self.volume / self.surface
    }

    /// Share of sound that face `i` (x lo, x hi, floor, ceiling, z lo, z hi) keeps. A broken pane keeps it all.
    pub fn absorption(&self, i: usize, f: f32) -> f32 {
        let w = &self.faces[i];
        let glass = w.panes.iter().map(|p| p.1 * if self.broken[p.0] { 1.0 } else { absorb_at(&p.2, f) });
        absorb_at(&w.soft, f) + glass.sum::<f32>()
    }

    /// Share of what face `i` returns that leaves in all directions instead of the mirror one.
    pub fn scattering(&self, i: usize, f: f32) -> f32 {
        1.0 - (1.0 - absorb_at(&SCATTER, f)) * self.faces[i].smooth(f)
    }

    /// Share of sound that loose things knock off a straight path, per metre.
    pub fn thicket(&self, f: f32) -> f32 {
        // A thing scatters once it is about as large as a wavelength over two pi.
        let hit = |area: f32, size: f32| {
            let x = 2.0 * std::f32::consts::PI * f * size / C;
            0.25 * area * x * x / (1.0 + x * x)
        };
        let small: f32 = self.clutter.iter().map(|c| hit(c.0, c.1)).sum();
        (small + hit(UNDRAWN * self.surface, 0.15) + self.people * hit(1.8, 0.3)) / self.volume
    }

    pub fn standing(&self, s: &Slab) -> bool {
        s.pane.is_none_or(|p| !self.broken[p])
    }

    /// Pressure gain past everything between two points, per frequency.
    pub fn obstruct(&self, a: V3, b: V3, f: &[f32; 4], m: &Materials, skip: Option<usize>) -> [f32; 4] {
        let mut g = [1.0f32; 4];
        let (ab, mid) = (sub(b, a), mul(add(a, b), 0.5));
        let half = 0.5 * len(ab);
        for (i, s) in self.blockers.iter().enumerate() {
            let near = len(sub(s.c, mid)) < half + s.h[0] + s.h[1] + s.h[2];
            if !near || Some(i) == skip || !self.standing(s) {
                continue;
            }
            let (la, lb) = (s.local(a), s.local(b));
            let Some((t0, t1)) = s.hit(la, lb) else { continue };
            let mid = [0, 1, 2].map(|k| la[k] + (lb[k] - la[k]) * 0.5 * (t0 + t1));
            let straight = 2.0 * half;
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
            return [p[0], p[1].max(pad), p[2]];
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
    Known { thing: named(p.get("mesh").str()), ..Known::weighed(mat, id, mass, half, volume, round) }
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

/// One side of the box that sound lives in.
pub struct Face {
    /// Mean absorption of all that cannot break.
    soft: [f32; 7],
    /// Pane, its share of the face, what it absorbs.
    panes: Vec<(usize, f32, [f32; 7])>,
    /// How far the surface lies behind the nominal plane, m, with the share that does.
    depth: Vec<(f32, f32)>,
}

/// Roughness within one material, m rms. It matters only to the ultrasound that slow motion lets us hear.
const TEXTURE: f32 = 0.0004;

impl Face {
    fn look(i: usize, lo: V3, hi: V3, solids: &[Slab], panes: &[Slab], m: &Materials, bare: [f32; 7]) -> Face {
        const N: usize = 20;
        let axis = i / 2;
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let out = if i % 2 == 0 { -1.0 } else { 1.0 };
        let plane = if i % 2 == 0 { lo[axis] } else { hi[axis] };
        let near: Vec<&Slab> = solids.iter().chain(panes).filter(|s| ((s.c[axis] - plane) * out - 0.2).abs() < 0.4 + s.reach(axis)).collect();
        // The slabs that a line along the axis through `p` can meet.
        let column = |p: V3| near.iter().filter(move |s| (s.c[u] - p[u]).abs() <= s.reach(u) && (s.c[v] - p[v]).abs() <= s.reach(v));
        let mut face = Face { soft: [0.0; 7], panes: Vec::new(), depth: Vec::new() };
        let part = 1.0 / (N * N) as f32;
        let mut rng = Rng::new(i as u64 + 11);
        for a in 0..N * N {
            let mut p = [0.0; 3];
            p[u] = lo[u] + (hi[u] - lo[u]) * ((a % N) as f32 + rng.uni()) / N as f32;
            p[v] = lo[v] + (hi[v] - lo[v]) * ((a / N) as f32 + rng.uni()) / N as f32;
            // From just inside, where boards lean and pipes run, to half a metre into the wall.
            let (from, to) = (-0.12f32, 0.5f32);
            let (mut q, mut w) = (p, p);
            q[axis] = plane + out * from;
            w[axis] = plane + out * to;
            let first = column(p).filter_map(|s| s.hit(s.local(q), s.local(w)).map(|t| (from + (to - from) * t.0, *s))).min_by(|x, y| x.0.total_cmp(&y.0));
            let (deep, absorb) = first.map_or((0.0, &bare), |h| (h.0, &m.list[h.1.mat].absorb));
            let glass = first.and_then(|h| h.1.pane);
            match glass.map(|k| (k, face.panes.iter_mut().find(|x| x.0 == k))) {
                Some((_, Some(x))) => x.1 += part,
                Some((k, None)) => face.panes.push((k, part, *absorb)),
                None => (0..7).for_each(|k| face.soft[k] += absorb[k] * part),
            }
            match face.depth.iter_mut().find(|d| (d.0 - deep).abs() < 0.004) {
                Some(d) => d.1 += part,
                None => face.depth.push((deep, part)),
            }
        }
        // Between open joists and studs sound also meets their sides, which are too stout to
        // give way to the lows as a board does.
        let mut sides = [0.0f32; 7];
        for s in &near {
            let rise = (0..3).max_by(|&a, &b| s.ax[a][axis].abs().total_cmp(&s.ax[b][axis].abs())).unwrap();
            let deep = (s.c[axis] - plane) * out;
            if s.pane.is_some() || s.h[rise] < 0.015 || !(0.0..0.5).contains(&deep) {
                continue;
            }
            for k in (0..3).filter(|k| *k != rise) {
                let along = 3 - rise - k;
                for (sg, at) in [-1.0f32, 1.0].into_iter().flat_map(|sg| [-0.75f32, -0.25, 0.25, 0.75].map(|at| (sg, at))) {
                    let mut l = [0.0; 3];
                    l[k] = sg * (s.h[k] + 0.02);
                    l[along] = at * s.h[along];
                    let p = s.world(l);
                    let mut q = p;
                    q[axis] = plane - out * 0.12;
                    let within = [u, v].iter().all(|&w| p[w] > lo[w] && p[w] < hi[w]);
                    if within && !column(p).any(|o| o.contains(p, 0.0) || o.hit(o.local(q), o.local(p)).is_some()) {
                        let absorb = &m.list[s.mat].absorb;
                        (0..7).for_each(|f| sides[f] += s.h[rise] * s.h[along] * if f < 3 { absorb[f].min(absorb[3]) } else { absorb[f] });
                    }
                }
            }
        }
        let area = (hi[u] - lo[u]) * (hi[v] - lo[v]);
        (0..7).for_each(|f| face.soft[f] += sides[f] / (area + sides[f]));
        face
    }

    /// Share of a mirror reflection that relief leaves in step.
    fn smooth(&self, f: f32) -> f32 {
        let mut sum = 0.0;
        for slant in [0.35f32, 0.65, 0.92] {
            let k = 4.0 * std::f32::consts::PI * f * slant / C;
            let (mut re, mut im) = (0.0, 0.0);
            for d in &self.depth {
                let (s, c) = (k * d.0).sin_cos();
                re += d.1 * c;
                im += d.1 * s;
            }
            sum += (re * re + im * im) * (-(k * TEXTURE).powi(2)).exp() / 3.0;
        }
        sum
    }
}

/// A rectangle of wall that takes in sound and gives it back in all directions.
#[derive(Clone, Copy)]
pub struct Patch {
    pub c: V3,
    /// Into the room.
    pub n: V3,
    /// Half sides.
    pub u: V3,
    pub v: V3,
    pub area: f32,
    pub face: usize,
}

impl Patch {
    /// Solid angle the patch fills as seen from `p`.
    pub fn seen_from(&self, p: V3) -> f32 {
        let d = sub(p, self.c);
        let z = dot(d, self.n).max(0.02);
        let (hu, hv) = (len(self.u), len(self.v));
        let (x, y) = (dot(d, self.u) / hu, dot(d, self.v) / hv);
        let corner = |a: f32, b: f32| (a * b / (z * (a * a + b * b + z * z).sqrt())).atan();
        (corner(hu - x, hv - y) + corner(hu + x, hv - y) + corner(hu - x, hv + y) + corner(hu + x, hv + y)).max(0.0)
    }
}

impl Room {
    /// The box in thirty-two pieces: eight groups of four neighbours, member `m` of group `g` at `8 m + g`.
    pub fn patches(&self) -> [Patch; 32] {
        let size = sub(self.hi, self.lo);
        let areas = self.wall_areas();
        let mut shares = [1usize; 6];
        for _ in 0..2 {
            let i = (0..6).filter(|&k| shares[k] < 2).max_by(|&a, &b| (areas[a] / shares[a] as f32).total_cmp(&(areas[b] / shares[b] as f32))).unwrap();
            shares[i] += 1;
        }
        let blank = Patch { c: [0.0; 3], n: [0.0, 1.0, 0.0], u: [1.0, 0.0, 0.0], v: [0.0, 0.0, 1.0], area: 1.0, face: 0 };
        let mut out = [blank; 32];
        let mut group = 0;
        for i in 0..6 {
            let axis = i / 2;
            let (mut n, mut c) = ([0.0; 3], mul(add(self.lo, self.hi), 0.5));
            n[axis] = if i % 2 == 0 { 1.0 } else { -1.0 };
            c[axis] = if i % 2 == 0 { self.lo[axis] } else { self.hi[axis] };
            let half = |a: usize| {
                let mut h = [0.0; 3];
                h[a] = 0.5 * size[a];
                h
            };
            let whole = Patch { c, n, u: half((axis + 1) % 3), v: half((axis + 2) % 3), area: areas[i], face: i };
            let halves = |p: Patch| {
                let (u, v) = if len(p.u) >= len(p.v) { (mul(p.u, 0.5), p.v) } else { (mul(p.v, 0.5), p.u) };
                [-1.0, 1.0].map(|s| Patch { c: add(p.c, mul(u, s)), u, v, area: 0.5 * p.area, ..p })
            };
            let mut parts = vec![whole];
            while parts.len() < shares[i] {
                parts = parts.into_iter().flat_map(halves).collect();
            }
            for p in parts.into_iter().take(shares[i]) {
                for (m, q) in halves(p).into_iter().flat_map(halves).enumerate() {
                    out[8 * m + group] = q;
                }
                group += 1;
            }
        }
        out
    }
}
