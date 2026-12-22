//! A small ray tracer, only good enough to judge shapes: one sun, sky light with occlusion, flat colours per layer.
use failure::rng::{mix64, noise2};
use failure::{Convex, Frame, Layer, Material, Mesh, Rng};
use glam::{DQuat, DVec2, DVec3};

pub struct Tri {
    a: DVec3,
    e1: DVec3,
    e2: DVec3,
    n: [DVec3; 3],
    mat: Material,
    layer: Layer,
    amount: [f64; 3],
}
/// Flat face with a hole cut in it.
pub struct Wall {
    pub frame: Frame,
    pub cut: Vec<DVec2>,
    pub mat: Material,
    pub half: f64,
    /// Grid the texture is laid on, so the face lines up with the scar.
    pub tex: Frame,
}
pub struct Puff {
    pub c: DVec3,
    pub r: f64,
    pub colour: DVec3,
    pub alpha: f64,
}
struct Node {
    lo: DVec3,
    hi: DVec3,
    /// Leaf: first triangle and count. Inner: left child, 0 (right is left + 1).
    at: u32,
    count: u32,
}
#[derive(Default)]
pub struct Scene {
    pub tris: Vec<Tri>,
    pub walls: Vec<Wall>,
    pub puffs: Vec<Puff>,
    nodes: Vec<Node>,
    pub sun: DVec3,
    pub sun_power: f64,
    pub back_light: DVec3,
    /// A street behind the scene instead of a plain light, for looking through glass.
    pub street: bool,
}

pub const LAYERS: [Layer; 12] = [
    Layer::Face, Layer::Broken, Layer::Crushed, Layer::PaperTorn, Layer::BareMetal, Layer::CopperSmear, Layer::LeadSmear,
    Layer::SplitWood, Layer::GlassEdge, Layer::Thread, Layer::Behind, Layer::Crack,
];

impl Scene {
    pub fn new() -> Scene {
        Scene { sun: DVec3::new(-0.62, 0.55, 0.42).normalize(), sun_power: 1.35, back_light: DVec3::new(1.0, 0.93, 0.8) * 2.2, ..Default::default() }
    }
    pub fn add_mesh(&mut self, m: &Mesh, f: &Frame, mat: Material) {
        let v = |i: u32| {
            let p = m.pos[i as usize];
            f.to_world(DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64))
        };
        let n = |i: u32| {
            let p = m.nrm[i as usize];
            f.dir_to_world(DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64))
        };
        for t in &m.tri {
            let a = v(t[0]);
            self.tris.push(Tri {
                a,
                e1: v(t[1]) - a,
                e2: v(t[2]) - a,
                n: t.map(n),
                mat,
                layer: LAYERS[m.layer[t[0] as usize] as usize],
                amount: t.map(|i| m.amount[i as usize] as f64),
            });
        }
    }
    pub fn add_convex(&mut self, c: &Convex, pos: DVec3, rot: DQuat, mat: Material, layer: Layer, top: Option<Layer>) {
        for f in &c.faces {
            let p: Vec<DVec3> = f.iter().map(|&i| pos + rot * c.verts[i as usize]).collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            let l = match top {
                Some(t) if (rot.inverse() * n).z.abs() > 0.9 => t,
                _ => layer,
            };
            for i in 1..p.len() - 1 {
                self.tris.push(Tri { a: p[0], e1: p[i] - p[0], e2: p[i + 1] - p[0], n: [n; 3], mat, layer: l, amount: [1.0; 3] });
            }
        }
    }
    pub fn build(&mut self) {
        let mut idx: Vec<u32> = (0..self.tris.len() as u32).collect();
        self.nodes = vec![Node { lo: DVec3::ZERO, hi: DVec3::ZERO, at: 0, count: 0 }];
        if idx.is_empty() {
            return;
        }
        let boxes: Vec<(DVec3, DVec3)> = self.tris.iter().map(|t| {
            let (b, c) = (t.a + t.e1, t.a + t.e2);
            (t.a.min(b).min(c), t.a.max(b).max(c))
        }).collect();
        let mut todo = vec![(0usize, 0usize, idx.len())];
        while let Some((node, lo, hi)) = todo.pop() {
            let (mut a, mut b) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
            for &i in &idx[lo..hi] {
                a = a.min(boxes[i as usize].0);
                b = b.max(boxes[i as usize].1);
            }
            let split = hi - lo > 4;
            let left = self.nodes.len();
            self.nodes[node] = Node { lo: a, hi: b, at: if split { left as u32 } else { lo as u32 }, count: if split { 0 } else { (hi - lo) as u32 } };
            if split {
                let e = b - a;
                let ax = if e.x > e.y && e.x > e.z { 0 } else if e.y > e.z { 1 } else { 2 };
                let mid = (lo + hi) / 2;
                idx[lo..hi].select_nth_unstable_by(mid - lo, |&i, &j| (boxes[i as usize].0 + boxes[i as usize].1)[ax].total_cmp(&(boxes[j as usize].0 + boxes[j as usize].1)[ax]));
                for _ in 0..2 {
                    self.nodes.push(Node { lo: DVec3::ZERO, hi: DVec3::ZERO, at: 0, count: 0 });
                }
                todo.push((left, lo, mid));
                todo.push((left + 1, mid, hi));
            }
        }
        let mut old: Vec<Option<Tri>> = std::mem::take(&mut self.tris).into_iter().map(Some).collect();
        self.tris = idx.iter().map(|&i| old[i as usize].take().unwrap()).collect();
    }
    fn mesh_hit(&self, o: DVec3, d: DVec3, max: f64, any: bool, coin: f64) -> Option<(f64, usize, f64, f64)> {
        let inv = d.recip();
        let mut best = max;
        let mut got = None;
        let mut stack = [0u32; 64];
        let mut n = 1;
        if self.tris.is_empty() {
            return None;
        }
        while n > 0 {
            n -= 1;
            let k = &self.nodes[stack[n] as usize];
            let (t0, t1) = ((k.lo - o) * inv, (k.hi - o) * inv);
            if t0.min(t1).max_element().max(0.0) > t0.max(t1).min_element().min(best) {
                continue;
            }
            if k.count == 0 {
                stack[n] = k.at;
                stack[n + 1] = k.at + 1;
                n += 2;
                continue;
            }
            for i in k.at as usize..(k.at + k.count) as usize {
                let t = &self.tris[i];
                let p = d.cross(t.e2);
                let det = t.e1.dot(p);
                if det.abs() < 1e-18 {
                    continue;
                }
                let s = o - t.a;
                let u = s.dot(p) / det;
                let q = s.cross(t.e1);
                let v = d.dot(q) / det;
                let r = t.e2.dot(q) / det;
                if u < 0.0 || v < 0.0 || u + v > 1.0 || r < 1e-7 || r >= best {
                    continue;
                }
                let amount = t.amount[0] * (1.0 - u - v) + t.amount[1] * u + t.amount[2] * v;
                if amount < 0.999 && (any || coin * 0.999 > amount) || any && clear(t.mat) && t.layer == Layer::Face {
                    continue;
                }
                best = r;
                got = Some((r, i, u, v));
                if any {
                    return got;
                }
            }
        }
        got
    }
    fn wall_hit(&self, o: DVec3, d: DVec3, max: f64) -> Option<(f64, usize)> {
        let mut best = None;
        let mut near = max;
        for (i, w) in self.walls.iter().enumerate() {
            let dn = d.dot(w.frame.n);
            if dn.abs() < 1e-9 {
                continue;
            }
            let t = (w.frame.o - o).dot(w.frame.n) / dn;
            if t < 1e-7 || t >= near {
                continue;
            }
            let p = w.frame.to_local(o + d * t).truncate();
            if p.abs().max_element() > w.half || failure::geom::poly_contains(&w.cut, p) {
                continue;
            }
            near = t;
            best = Some((t, i));
        }
        best
    }
    fn blocked(&self, o: DVec3, d: DVec3, max: f64) -> bool {
        self.wall_hit(o, d, max).is_some() || self.mesh_hit(o, d, max, true, 0.0).is_some()
    }
    fn sky(&self, d: DVec3) -> DVec3 {
        let up = 0.5 + 0.5 * d.y;
        DVec3::new(0.42, 0.50, 0.62) * up + DVec3::new(0.34, 0.30, 0.26) * (1.0 - up)
    }
    /// Reflections in metal need something with contrast to mirror.
    fn studio(&self, d: DVec3) -> DVec3 {
        let bar = if (d.y - 0.45).abs() < 0.22 { 1.5 } else { 0.0 };
        self.sky(d) * 0.7 + DVec3::splat(bar) + DVec3::new(2.0, 1.8, 1.5) * d.dot(self.sun).max(0.0).powi(24)
    }
    fn outside(&self, d: DVec3) -> DVec3 {
        if !self.street {
            return self.back_light;
        }
        let a = d.x.atan2(-d.z.abs().max(0.05));
        let block = (a * 5.0).floor();
        let roof = 0.10 + 0.16 * (block * 12.9898).sin().abs();
        if d.y < -0.03 {
            DVec3::new(0.16, 0.15, 0.14) * (1.0 + 0.5 * (-d.y))
        } else if d.y < roof {
            let shade = 0.10 + 0.12 * (block * 78.233).sin().abs();
            let pane = (a * 40.0).fract().abs() > 0.45 && (d.y * 36.0).fract() > 0.5;
            DVec3::new(1.0, 0.92, 0.85) * (shade * if pane { 0.45 } else { 1.0 })
        } else {
            DVec3::new(0.62, 0.74, 0.92) * 0.95
        }
    }
    /// Follows a ray through clear glass. Crack faces are glass against air, so they mirror or glint.
    pub fn colour(&self, mut o: DVec3, mut d: DVec3, rng: &mut Rng) -> DVec3 {
        let (mut thru, mut got) = (DVec3::ONE, DVec3::ZERO);
        for _ in 0..40 {
            let Some((t, i, u, v)) = self.mesh_hit(o, d, 1e9, false, 0.5).filter(|h| clear(self.tris[h.1].mat)) else { break };
            if self.wall_hit(o, d, t).is_some() {
                break;
            }
            let k = &self.tris[i];
            let p = o + d * t;
            let mut n = (k.n[0] * (1.0 - u - v) + k.n[1] * u + k.n[2] * v).normalize_or(DVec3::Z);
            if n.dot(d) > 0.0 {
                n = -n;
            }
            let r = (d - n * (2.0 * d.dot(n))).normalize();
            if k.layer == Layer::Face {
                let f = 0.04 + 0.96 * (1.0 + d.dot(n)).clamp(0.0, 1.0).powi(5);
                got += thru * f * self.outside(r);
                thru *= DVec3::new(0.975, 0.99, 0.985) * (1.0 - f);
            } else if rng.chance(0.30) {
                let sun = if self.blocked(p + n * 2e-6, self.sun, 0.5) { 0.0 } else { n.dot(self.sun).abs() };
                return got + thru * DVec3::new(0.80, 0.95, 0.90) * (0.45 * self.sky(n) + DVec3::splat(0.9 * sun));
            } else if rng.chance(0.75) {
                d = (r + rng.unit3() * 0.05).normalize();
            }
            o = p + d * 1e-6;
        }
        got + thru * self.solid(o, d, rng)
    }
    fn solid(&self, o: DVec3, d: DVec3, rng: &mut Rng) -> DVec3 {
        let coin = rng.f();
        let mesh = self.mesh_hit(o, d, 1e9, false, coin);
        let wall = self.wall_hit(o, d, mesh.map_or(1e9, |m| m.0));
        let far = wall.map(|w| w.0).or(mesh.map(|m| m.0)).unwrap_or(1e9);
        let mut veil = 1.0;
        let mut fog = DVec3::ZERO;
        for p in &self.puffs {
            let t = (p.c - o).dot(d);
            if t > 0.0 && t < far {
                let r2 = (o + d * t - p.c).length_squared() / (p.r * p.r);
                if r2 < 1.0 {
                    let a = p.alpha * (1.0 - r2) * (1.0 - r2);
                    fog += p.colour * (veil * a);
                    veil *= 1.0 - a;
                }
            }
        }
        let base = if wall.is_none() && mesh.is_none() {
            self.outside(d)
        } else {
            let (p, n, look) = match wall {
                Some((t, i)) => {
                    let w = &self.walls[i];
                    let p = o + d * t;
                    let n = if d.dot(w.frame.n) < 0.0 { w.frame.n } else { -w.frame.n };
                    (p, n, look(w.mat, Layer::Face, w.tex.to_local(p)))
                }
                None => {
                    let (t, i, u, v) = mesh.unwrap();
                    let k = &self.tris[i];
                    let p = o + d * t;
                    let g = k.e1.cross(k.e2).normalize();
                    let mut n = (k.n[0] * (1.0 - u - v) + k.n[1] * u + k.n[2] * v).normalize_or(g);
                    if g.dot(d) > 0.0 {
                        n = -n;
                    }
                    if n.dot(d) > 0.0 {
                        n = if g.dot(d) > 0.0 { -g } else { g };
                    }
                    let tex = self.walls.first().map_or(p, |w| w.tex.to_local(p));
                    (p, n, look(k.mat, k.layer, tex))
                }
            };
            let q = p + n * 2e-6;
            let mut light = DVec3::ZERO;
            let j = (self.sun + rng.unit3() * 0.02).normalize();
            let c = n.dot(j).max(0.0);
            let lit = c > 0.0 && !self.blocked(q, j, 0.5);
            if lit {
                light += DVec3::new(1.0, 0.92, 0.80) * (self.sun_power * c);
            }
            let mut amb = DVec3::ZERO;
            for _ in 0..2 {
                let h = (n + rng.unit3() * 0.999).normalize();
                if !self.blocked(q, h, 0.08) {
                    amb += self.sky(h) * 0.5;
                } else {
                    amb += look.albedo * 0.09;
                }
            }
            light += amb;
            let mut col = look.albedo * light * (1.0 - look.metal);
            let r = d - n * (2.0 * d.dot(n));
            let r = (r + rng.unit3() * look.rough).normalize();
            let f = look.metal + (1.0 - look.metal) * look.gloss * (0.04 + 0.96 * (1.0 + d.dot(n)).clamp(0.0, 1.0).powi(5));
            if f > 0.0 {
                let e = if self.blocked(q, r, 0.08) { look.albedo * 0.15 } else { self.studio(r) };
                let tint = if look.metal > 0.0 { look.albedo } else { DVec3::ONE };
                col += e * tint * f;
            }
            col
        };
        base * veil + fog
    }
}

fn clear(m: Material) -> bool {
    matches!(m, Material::GlassTempered | Material::GlassAnnealed)
}

struct Look {
    albedo: DVec3,
    metal: f64,
    gloss: f64,
    rough: f64,
}

fn grit(p: DVec3, s: f64, seed: u32) -> f64 {
    noise2(seed, DVec2::new(p.x, p.y) / s)
}

fn look(mat: Material, layer: Layer, p: DVec3) -> Look {
    use Material::*;
    let c = |r: f64, g: f64, b: f64| DVec3::new(r, g, b);
    let matt = |a: DVec3| Look { albedo: a, metal: 0.0, gloss: 0.0, rough: 0.6 };
    let grain = |p: DVec3| {
        let y = p.y + 0.0012 * noise2(3, DVec2::new(p.x * 9.0, p.y * 60.0));
        0.5 + 0.5 * (y * 900.0 + 2.5 * noise2(4, DVec2::new(p.x * 5.0, y * 90.0))).sin()
    };
    match layer {
        Layer::Face => match mat {
            Concrete => matt(c(0.40, 0.39, 0.37) * (1.0 + 0.10 * grit(p, 0.011, 1) + 0.06 * grit(p, 0.0012, 2))),
            Brick => {
                let (row, y) = ((p.y / 0.075).floor(), (p.y / 0.075).rem_euclid(1.0));
                let x = (p.x / 0.225 + if row.rem_euclid(2.0) < 1.0 { 0.5 } else { 0.0 } + 0.45).rem_euclid(1.0);
                if (0.40..0.53).contains(&y) && false || !(0.05..0.955).contains(&x) || !(0.07..0.93).contains(&((y + 0.5) % 1.0)) {
                    matt(c(0.52, 0.49, 0.43) * (1.0 + 0.1 * grit(p, 0.002, 7)))
                } else {
                    matt(c(0.40, 0.15, 0.09) * (1.0 + 0.16 * grit(p, 0.013, 5) + 0.1 * grit(p, 0.0016, 6)))
                }
            }
            Plaster => matt(c(0.66, 0.60, 0.47) * (1.0 + 0.05 * grit(p, 0.02, 8) + 0.03 * grit(p, 0.002, 9))),
            Drywall => matt(c(0.70, 0.70, 0.67) * (1.0 + 0.015 * grit(p, 0.0015, 10))),
            Pine => matt(c(0.66, 0.47, 0.27).lerp(c(0.50, 0.30, 0.14), grain(p) * 0.6)),
            Plywood => matt(c(0.62, 0.45, 0.28).lerp(c(0.52, 0.35, 0.20), grain(p * 0.45))),
            Steel => Look { albedo: c(0.17, 0.25, 0.24) * (1.0 + 0.04 * grit(p, 0.002, 11)), metal: 0.0, gloss: 0.7, rough: 0.12 },
            Aluminium => Look { albedo: c(0.72, 0.73, 0.75), metal: 0.85, gloss: 1.0, rough: 0.35 },
            Brass => Look { albedo: c(0.78, 0.58, 0.28), metal: 0.95, gloss: 1.0, rough: 0.2 },
            Copper => Look { albedo: c(0.80, 0.45, 0.32), metal: 0.95, gloss: 1.0, rough: 0.25 },
            Lead => Look { albedo: c(0.30, 0.31, 0.34), metal: 0.5, gloss: 0.6, rough: 0.5 },
            Tile => Look { albedo: c(0.74, 0.76, 0.75), metal: 0.0, gloss: 1.0, rough: 0.02 },
            GlassTempered | GlassAnnealed => Look { albedo: c(0.10, 0.17, 0.16), metal: 0.0, gloss: 1.0, rough: 0.01 },
            Polymer | Shell => Look { albedo: c(0.55, 0.13, 0.07), metal: 0.0, gloss: 0.8, rough: 0.15 },
            Rubber | Sole => matt(c(0.045, 0.045, 0.05) * (1.0 + 0.2 * grit(p, 0.0008, 12))),
            Cardboard => matt(c(0.52, 0.37, 0.22) * (1.0 + 0.05 * (p.x * 900.0).sin() + 0.04 * grit(p, 0.004, 13))),
            Cloth => {
                let w = ((p.x * 5200.0).sin() * (p.y * 5200.0).sin()).signum();
                matt(c(0.10, 0.14, 0.27) * (1.0 + 0.22 * w))
            }
            Kevlar => {
                let w = ((p.x * 2400.0).sin() * (p.y * 2400.0).sin()).signum();
                matt(c(0.66, 0.55, 0.20) * (1.0 + 0.10 * w))
            }
            Skin => matt(c(0.62, 0.40, 0.30) * (1.0 + 0.04 * grit(p, 0.003, 14))),
            Leather => matt(c(0.20, 0.11, 0.06) * (1.0 + 0.2 * grit(p, 0.0015, 15))),
            MineralWool => matt(c(0.60, 0.50, 0.26) * (1.0 + 0.25 * noise2(16, DVec2::new(p.x * 300.0, p.y * 1800.0)))),
        },
        Layer::Broken => match mat {
            Concrete => {
                let stone = grit(p, 0.0045, 1 ^ 77);
                let a = c(0.52, 0.51, 0.48) * (1.0 + 0.12 * grit(p, 0.0011, 21));
                matt(if stone > 0.38 { a * c(0.68, 0.64, 0.60) } else { a })
            }
            Brick => matt(c(0.58, 0.25, 0.14) * (1.0 + 0.18 * grit(p, 0.0016, 22))),
            Plaster => matt(c(0.80, 0.78, 0.73) * (1.0 + 0.06 * grit(p, 0.001, 23))),
            Drywall => matt(c(0.84, 0.83, 0.80) * (1.0 + 0.05 * grit(p, 0.0007, 24))),
            Tile => matt(c(0.72, 0.52, 0.40) * (1.0 + 0.05 * grit(p, 0.001, 25))),
            Polymer => matt(c(0.62, 0.24, 0.16)),
            Rubber | Sole => matt(c(0.07, 0.07, 0.075)),
            Skin => matt(c(0.28, 0.05, 0.04)),
            Cardboard => matt(c(0.60, 0.46, 0.30)),
            Kevlar => matt(c(0.50, 0.41, 0.15)),
            Lead => Look { albedo: c(0.55, 0.56, 0.60), metal: 0.7, gloss: 1.0, rough: 0.3 },
            _ => matt(c(0.6, 0.6, 0.6)),
        },
        Layer::Crushed | Layer::Stretched => match mat {
            Concrete => matt(c(0.70, 0.69, 0.66)),
            Brick => matt(c(0.70, 0.36, 0.22)),
            Polymer => matt(c(0.80, 0.52, 0.45)),
            Skin => matt(c(0.36, 0.12, 0.10)),
            Rubber | Sole => matt(c(0.11, 0.11, 0.115)),
            Tile => matt(c(0.80, 0.68, 0.58)),
            _ => matt(c(0.85, 0.84, 0.81)),
        },
        Layer::PaperTorn => matt(if mat == Cardboard { c(0.62, 0.47, 0.30) } else { c(0.60, 0.54, 0.45) } * (1.0 + 0.14 * grit(p, 0.0005, 31))),
        Layer::BareMetal | Layer::Dent => {
            let a = match mat {
                Aluminium => c(0.86, 0.87, 0.89),
                Brass => c(0.90, 0.70, 0.35),
                Copper => c(0.92, 0.55, 0.40),
                Lead => c(0.62, 0.64, 0.68),
                _ => c(0.62, 0.62, 0.62),
            };
            Look { albedo: a * (1.0 + 0.08 * grit(p, 0.0006, 32)), metal: 0.9, gloss: 1.0, rough: 0.30 }
        }
        Layer::CopperSmear => Look { albedo: c(0.80, 0.43, 0.27), metal: 0.85, gloss: 1.0, rough: 0.35 },
        Layer::LeadSmear => {
            if matches!(mat, Steel | Aluminium | Brass | Copper) {
                Look { albedo: c(0.52, 0.53, 0.56), metal: 0.6, gloss: 0.8, rough: 0.5 }
            } else {
                matt(c(0.09, 0.09, 0.095))
            }
        }
        Layer::SplitWood => {
            let f = 0.5 + 0.5 * (p.y * 5200.0 + 3.0 * noise2(41, DVec2::new(p.x * 40.0, p.y * 900.0))).sin();
            let a = if mat == Plywood { c(0.66, 0.47, 0.29) } else { c(0.80, 0.62, 0.38) };
            matt(a * (0.74 + 0.30 * f))
        }
        Layer::GlassEdge => Look { albedo: c(0.42, 0.62, 0.58), metal: 0.25, gloss: 1.0, rough: 0.15 },
        Layer::Thread => match mat {
            Kevlar => matt(c(0.78, 0.66, 0.28)),
            MineralWool => matt(c(0.72, 0.62, 0.36)),
            _ => matt(c(0.17, 0.22, 0.38)),
        },
        Layer::Behind => {
            if mat == Tile {
                matt(c(0.50, 0.49, 0.46) * (1.0 + 0.08 * grit(p, 0.002, 51)))
            } else {
                matt(c(0.56, 0.50, 0.42) * (1.0 + 0.12 * grit(p, 0.003, 52)))
            }
        }
        Layer::Crack => matt(c(0.03, 0.03, 0.03)),
    }
}

pub struct View {
    pub eye: DVec3,
    pub at: DVec3,
    pub up: DVec3,
    /// Width seen at the target, metres.
    pub wide: f64,
}

pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Image {
    pub fn new(w: usize, h: usize) -> Image {
        Image { w, h, px: vec![24; w * h * 3] }
    }
    pub fn paste(&mut self, o: &Image, x: usize, y: usize) {
        for r in 0..o.h {
            let (a, b) = (((y + r) * self.w + x) * 3, r * o.w * 3);
            self.px[a..a + o.w * 3].copy_from_slice(&o.px[b..b + o.w * 3]);
        }
    }
    pub fn save(&self, path: &str) {
        let f = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&self.px).unwrap();
        println!("{path}");
    }
}

pub fn tone(c: DVec3) -> [u8; 3] {
    let f = |x: f64| {
        let x = x.max(0.0) * 0.62;
        let y = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
        (y.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8
    };
    [f(c.x), f(c.y), f(c.z)]
}

pub fn render(s: &Scene, v: &View, w: usize, h: usize, spp: usize) -> Image {
    let mut img = Image::new(w, h);
    let f = (v.at - v.eye).normalize();
    let r = f.cross(v.up).normalize();
    let u = r.cross(f);
    let scale = v.wide / w as f64 / (v.at - v.eye).length();
    let threads = 2;
    let rows: Vec<&mut [u8]> = img.px.chunks_mut(w * 3).collect();
    let work: Vec<std::sync::Mutex<&mut [u8]>> = rows.into_iter().map(std::sync::Mutex::new).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let y = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if y >= h {
                    break;
                }
                let mut row = work[y].lock().unwrap();
                for x in 0..w {
                    let mut rng = Rng::new(mix64((y * w + x) as u64));
                    let mut c = DVec3::ZERO;
                    for _ in 0..spp {
                        let (a, b) = (x as f64 + rng.f() - w as f64 / 2.0, h as f64 / 2.0 - y as f64 - rng.f());
                        let d = (f + r * (a * scale) + u * (b * scale)).normalize();
                        c += s.colour(v.eye, d, &mut rng).min(DVec3::splat(6.0));
                    }
                    row[x * 3..x * 3 + 3].copy_from_slice(&tone(c / spp as f64));
                }
            });
        }
    });
    img
}
