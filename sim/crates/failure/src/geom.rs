use crate::m;
use crate::rng::Rng;
use glam::{DMat3, DQuat, DVec2, DVec3};

/// Orthonormal frame on a surface. `n` points out of the material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub o: DVec3,
    pub u: DVec3,
    pub v: DVec3,
    pub n: DVec3,
}

impl Frame {
    /// `along` is projected onto the surface to give `u`.
    pub fn on(o: DVec3, n: DVec3, along: DVec3) -> Frame {
        let mut u = along - n * along.dot(n);
        if u.length_squared() < 1e-6 {
            u = if n.y.abs() < 0.9 { DVec3::Y.cross(n) } else { DVec3::X - n * n.x };
        }
        let u = u.normalize();
        Frame { o, u, v: n.cross(u), n }
    }
    pub fn to_world(&self, p: DVec3) -> DVec3 {
        self.o + self.dir_to_world(p)
    }
    pub fn dir_to_world(&self, d: DVec3) -> DVec3 {
        self.u * d.x + self.v * d.y + self.n * d.z
    }
    pub fn dir_to_local(&self, d: DVec3) -> DVec3 {
        DVec3::new(d.dot(self.u), d.dot(self.v), d.dot(self.n))
    }
    pub fn to_local(&self, p: DVec3) -> DVec3 {
        self.dir_to_local(p - self.o)
    }
    pub fn rot(&self) -> DQuat {
        DQuat::from_mat3(&DMat3::from_cols(self.u, self.v, self.n)).normalize()
    }
}

pub fn perp(d: DVec3) -> DVec3 {
    let a = if d.x.abs() < 0.6 { DVec3::X } else { DVec3::Y };
    d.cross(a).normalize()
}

/// Turn unit vector `d` by `angle` toward unit perpendicular `side`.
pub fn tilt(d: DVec3, side: DVec3, angle: f64) -> DVec3 {
    (d * m::cos(angle) + side * m::sin(angle)).normalize()
}

pub fn cone(d: DVec3, half_angle: f64, rng: &mut Rng) -> DVec3 {
    let a = perp(d);
    let b = d.cross(a);
    let c = rng.unit2();
    tilt(d, a * c.x + b * c.y, half_angle * m::sqrt(rng.f()))
}

pub fn poly_area(p: &[DVec2]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        a += p[i].perp_dot(p[(i + 1) % p.len()]);
    }
    0.5 * a
}

pub fn poly_centroid(p: &[DVec2]) -> DVec2 {
    let (mut a, mut c) = (0.0, DVec2::ZERO);
    for i in 1..p.len().saturating_sub(1) {
        let w = (p[i] - p[0]).perp_dot(p[i + 1] - p[0]);
        a += w;
        c += (p[0] + p[i] + p[i + 1]) * (w / 3.0);
    }
    if a.abs() < 1e-18 {
        return p.iter().copied().sum::<DVec2>() / p.len().max(1) as f64;
    }
    c / a
}

pub fn poly_contains(p: &[DVec2], q: DVec2) -> bool {
    let mut inside = false;
    let mut j = p.len().wrapping_sub(1);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[j]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Keep the part of a convex polygon where `n.dot(p) <= d`.
pub fn poly_clip(p: &[DVec2], n: DVec2, d: f64) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(p.len() + 1);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (n.dot(a) - d, n.dot(b) - d);
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out
}

/// Convex hull, counter-clockwise.
pub fn hull2(pts: &[DVec2]) -> Vec<DVec2> {
    let mut p = pts.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let mut h: Vec<DVec2> = Vec::with_capacity(p.len() + 1);
    for pass in 0..2 {
        let base = h.len();
        let mut add = |q: DVec2| {
            while h.len() >= base + 2 && (h[h.len() - 1] - h[h.len() - 2]).perp_dot(q - h[h.len() - 1]) <= 0.0 {
                h.pop();
            }
            h.push(q);
        };
        if pass == 0 {
            p.iter().for_each(|&q| add(q));
        } else {
            p.iter().rev().for_each(|&q| add(q));
        }
        h.pop();
    }
    h
}

/// Convex polyhedron with outward, counter-clockwise faces, centred on its centre of mass.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Convex {
    pub verts: Vec<DVec3>,
    pub faces: Vec<Vec<u16>>,
}

impl Convex {
    pub fn cuboid(h: DVec3) -> Convex {
        let mut verts = Vec::with_capacity(16);
        for i in 0..8 {
            let s = |b: usize| if i & b != 0 { 1.0 } else { -1.0 };
            verts.push(DVec3::new(h.x * s(1), h.y * s(2), h.z * s(4)));
        }
        let faces = vec![vec![1, 3, 7, 5], vec![0, 4, 6, 2], vec![2, 6, 7, 3], vec![0, 1, 5, 4], vec![4, 5, 7, 6], vec![0, 2, 3, 1]];
        Convex { verts, faces }
    }
    /// Extrude a counter-clockwise polygon from z = -h to z = +h.
    pub fn prism(p: &[DVec2], h: f64) -> Convex {
        let k = p.len() as u16;
        let verts = p.iter().map(|q| q.extend(-h)).chain(p.iter().map(|q| q.extend(h))).collect();
        let mut faces: Vec<Vec<u16>> = vec![(0..k).rev().collect(), (k..2 * k).collect()];
        for i in 0..k {
            let j = (i + 1) % k;
            faces.push(vec![i, j, j + k, i + k]);
        }
        Convex { verts, faces }
    }
    /// Remove everything where `n.dot(p) > d`, closing the cut with a new face.
    pub fn clip(&mut self, n: DVec3, d: f64) {
        let dist: Vec<f64> = self.verts.iter().map(|p| n.dot(*p) - d).collect();
        if dist.iter().all(|&x| x <= 1e-9) || dist.iter().all(|&x| x >= -1e-9) {
            return;
        }
        let mut cut: Vec<(u16, u16, u16)> = Vec::with_capacity(8);
        let mut next: Vec<(u16, u16)> = Vec::with_capacity(8);
        let mut faces = Vec::with_capacity(self.faces.len() + 1);
        for f in &self.faces {
            let mut g = Vec::with_capacity(f.len() + 1);
            let (mut enter, mut leave) = (None, None);
            for i in 0..f.len() {
                let (a, b) = (f[i], f[(i + 1) % f.len()]);
                let (ia, ib) = (dist[a as usize] <= 0.0, dist[b as usize] <= 0.0);
                if ia {
                    g.push(a);
                }
                if ia != ib {
                    let key = (a.min(b), a.max(b));
                    let id = match cut.iter().find(|c| (c.0, c.1) == key) {
                        Some(c) => c.2,
                        None => {
                            let (da, db) = (dist[key.0 as usize], dist[key.1 as usize]);
                            let (pa, pb) = (self.verts[key.0 as usize], self.verts[key.1 as usize]);
                            self.verts.push(pa + (pb - pa) * (da / (da - db)));
                            cut.push((key.0, key.1, self.verts.len() as u16 - 1));
                            self.verts.len() as u16 - 1
                        }
                    };
                    g.push(id);
                    if ia {
                        leave = Some(id)
                    } else {
                        enter = Some(id)
                    }
                }
            }
            if let (Some(l), Some(e)) = (leave, enter) {
                next.push((e, l));
            }
            if g.len() >= 3 {
                faces.push(g);
            }
        }
        if next.len() >= 3 {
            let mut cap = vec![next[0].0];
            let mut at = next[0].1;
            while at != cap[0] && cap.len() <= next.len() {
                cap.push(at);
                match next.iter().find(|e| e.0 == at) {
                    Some(e) => at = e.1,
                    None => break,
                }
            }
            if cap.len() >= 3 {
                faces.push(cap);
            }
        }
        self.faces = faces;
        self.compact();
    }
    fn compact(&mut self) {
        let mut map = vec![u16::MAX; self.verts.len()];
        let mut verts = Vec::with_capacity(self.verts.len());
        for f in &mut self.faces {
            for i in f.iter_mut() {
                let s = &mut map[*i as usize];
                if *s == u16::MAX {
                    *s = verts.len() as u16;
                    verts.push(self.verts[*i as usize]);
                }
                *i = *s;
            }
        }
        self.verts = verts;
    }
    pub fn volume_and_centre(&self) -> (f64, DVec3) {
        let (mut v, mut c) = (0.0, DVec3::ZERO);
        for f in &self.faces {
            let a = self.verts[f[0] as usize];
            for i in 1..f.len() - 1 {
                let (b, d) = (self.verts[f[i] as usize], self.verts[f[i + 1] as usize]);
                let t = a.dot(b.cross(d)) / 6.0;
                v += t;
                c += (a + b + d) * (t / 4.0);
            }
        }
        (v, if v.abs() > 1e-18 { c / v } else { DVec3::ZERO })
    }
    /// Moves the solid so its centre of mass is the origin. Returns volume and the shift applied.
    pub fn recentre(&mut self) -> (f64, DVec3) {
        let (v, c) = self.volume_and_centre();
        self.verts.iter_mut().for_each(|p| *p -= c);
        (v, c)
    }
    /// A broken lump of the given full extents: a box with corners and edges knocked off.
    pub fn lump(size: DVec3, cuts: usize, rng: &mut Rng) -> Convex {
        let h = size * 0.5;
        let mut c = Convex::cuboid(h);
        for _ in 0..cuts {
            let d = rng.unit3();
            let n = (d / h).normalize();
            let reach = (n * h).length();
            c.clip(n, reach * rng.range(0.55, 0.9));
        }
        c.recentre();
        c
    }
}

/// What a surface of a scar shows, so the renderer can pick a shader.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// The material's own face, bent, raised or dished but unbroken.
    Face = 0,
    /// Fresh broken body of the material.
    Broken = 1,
    /// Crushed, whitened powder at the bottom of a hit.
    Crushed = 2,
    /// Torn paper core, fuzzy and pale.
    PaperTorn = 3,
    /// Bright bare metal where paint or oxide has gone.
    BareMetal = 4,
    CopperSmear = 5,
    LeadSmear = 6,
    /// Fresh split wood.
    SplitWood = 7,
    /// Broken edge or crack wall in glass.
    GlassEdge = 8,
    /// Loose threads.
    Thread = 9,
    /// Something behind the material seen in the hole: mortar bed, lath, board.
    Behind = 10,
    /// A crack drawn as a thin dark sliver.
    Crack = 11,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Entry-frame coordinates: x along `u`, y along `v`, z out of the surface. Metres.
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub layer: Vec<u8>,
    /// 0 to 1. Coverage for smears and cracks, otherwise 1.
    pub amount: Vec<f32>,
    pub tri: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn vert(&mut self, p: DVec3, layer: Layer, amount: f64) -> u32 {
        self.pos.push([p.x as f32, p.y as f32, p.z as f32]);
        self.layer.push(layer as u8);
        self.amount.push(amount as f32);
        self.pos.len() as u32 - 1
    }
    pub fn ring(&mut self, r: &[DVec3], layer: Layer, amount: f64) -> u32 {
        let s = self.pos.len() as u32;
        r.iter().for_each(|&p| {
            self.vert(p, layer, amount);
        });
        s
    }
    /// Join two closed rings of `n` vertices. Faces up when `outer` lies outside `inner`.
    pub fn band(&mut self, outer: u32, inner: u32, n: u32) {
        for i in 0..n {
            let j = (i + 1) % n;
            self.tri.push([outer + i, outer + j, inner + j]);
            self.tri.push([outer + i, inner + j, inner + i]);
        }
    }
    pub fn cap(&mut self, ring: u32, n: u32, centre: u32) {
        for i in 0..n {
            self.tri.push([ring + i, ring + (i + 1) % n, centre]);
        }
    }
    /// Open strip through pairs of vertices.
    pub fn ribbon(&mut self, left: &[u32], right: &[u32]) {
        for i in 1..left.len() {
            self.tri.push([left[i - 1], right[i - 1], right[i]]);
            self.tri.push([left[i - 1], right[i], left[i]]);
        }
    }
    /// Area-weighted normals over shared vertices. Call once when done.
    pub fn finish(mut self) -> Mesh {
        let mut n = vec![DVec3::ZERO; self.pos.len()];
        let p = |i: u32| -> DVec3 {
            let q = self.pos[i as usize];
            DVec3::new(q[0] as f64, q[1] as f64, q[2] as f64)
        };
        for t in &self.tri {
            let f = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
            t.iter().for_each(|&i| n[i as usize] += f);
        }
        self.nrm = n
            .iter()
            .map(|v| {
                let u = v.try_normalize().unwrap_or(DVec3::Z);
                [u.x as f32, u.y as f32, u.z as f32]
            })
            .collect();
        self
    }
    /// Appends a convex solid, flat shaded, at a pose.
    pub fn add_convex(&mut self, c: &Convex, pos: DVec3, rot: DQuat, layer: Layer) {
        for f in &c.faces {
            let ids: Vec<u32> = f.iter().map(|&i| self.vert(pos + rot * c.verts[i as usize], layer, 1.0)).collect();
            for i in 1..ids.len() - 1 {
                self.tri.push([ids[0], ids[i], ids[i + 1]]);
            }
        }
    }
}
