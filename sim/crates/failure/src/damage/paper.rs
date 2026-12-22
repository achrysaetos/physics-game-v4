//! Plasterboard and corrugated card: paper that tears and a core that crumbles.
use super::Spall;
use super::{ang, Face, GrainKind, Job, N};
use crate::geom::{Convex, Layer, Mesh};
use crate::m;
use crate::material::Material;
use crate::rng::{noise2, RimNoise, Rng};
use glam::{DQuat, DVec2, DVec3};

/// Where the bullet goes in: paper pushed down round a hole with short tears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Punched {
    /// Hole when there is no bore to take it from.
    pub radius: f64,
    pub dimple: f64,
    pub tears: u8,
    /// Length of the tears as a share of the radius.
    pub tear: f64,
    /// Depth when the bullet stayed in.
    pub depth: f64,
    /// Grey ring wiped off the bullet, 0 to 1.
    pub wipe: f64,
    /// How far round the hole the face is drawn in, in radii.
    pub reach: f64,
}

/// Where it comes out: core burst away in a cone, paper torn into flaps that hang on by one edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blown {
    pub radius: f64,
    pub depth: f64,
    pub flaps: u8,
    /// Share of flaps that tore right off.
    pub lost: f64,
    /// Angle a flap has turned at the hinge and at the tip, radians.
    pub curl: DVec2,
    /// Lumpiness of the core, 0 for a hollow board.
    pub crumble: f64,
}

fn at(i: usize) -> f64 {
    m::TAU * i as f64 / N as f64
}

/// Face drawn down from flat at `outer` to `depth` at `inner`, level where it meets the wall.
pub(super) fn dimple(outer: &[DVec3], inner: &[DVec3], depth: f64, out: &mut Mesh) {
    let ring = |k: f64, out: &mut Mesh| {
        let r: Vec<DVec3> = (0..N).map(|i| inner[i].truncate().lerp(outer[i].truncate(), k).extend(-depth * (1.0 - k) * (1.0 - k))).collect();
        out.ring(&r, Layer::Face, 1.0)
    };
    let mut prev = ring(1.0, out);
    for k in [0.8, 0.6, 0.4, 0.2, 0.0] {
        let id = ring(k, out);
        out.band(prev, id, N as u32);
        prev = id;
    }
}

/// Grey bullet wipe on the sloping band between two rings of a surface, darkest at the inner one.
pub(super) fn wipe(outer: &[DVec3], edge: &[DVec3], amount: f64, reach: f64, out: &mut Mesh) {
    if amount <= 0.0 {
        return;
    }
    let ring = |k: f64, a: f64, out: &mut Mesh| {
        let r: Vec<DVec3> = (0..N).map(|i| edge[i].lerp(outer[i], k * reach) + DVec3::Z * 6e-5).collect();
        out.ring(&r, Layer::LeadSmear, a * amount)
    };
    let (a, b, c) = (ring(1.0, 0.0, out), ring(0.45, 0.55, out), ring(0.0, 1.0, out));
    out.band(a, b, N as u32);
    out.band(b, c, N as u32);
}

impl Punched {
    pub(super) fn build(&self, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let nz = RimNoise::new(rng, 0.9);
        let mut tear = [0.0f64; N];
        for _ in 0..self.tears {
            let i = rng.int(0, N - 1);
            let k = self.tear * rng.range(0.35, 1.0);
            tear[i] = tear[i].max(k);
            tear[(i + 1) % N] = tear[(i + 1) % N].max(k * 0.35);
        }
        let base = |i: usize| hole.map_or(ang(i) * self.radius, |h| h[i].truncate());
        let edge: Vec<DVec3> = (0..N)
            .map(|i| (base(i) * (1.04 + 0.06 * nz.at(at(i)) + 0.05 * rng.f() + tear[i])).extend(-self.dimple * (1.0 - 0.6 * tear[i].min(1.0))))
            .collect();
        let dish: Vec<DVec3> = (0..N).map(|i| (base(i) * 1.12 + (edge[i].truncate() - base(i)).max_element().max(0.0) * 0.4 * ang(i) + ang(i) * self.radius * 0.26 * self.reach).extend(-self.dimple * 0.35)).collect();
        let cut: Vec<DVec3> = (0..N).map(|i| (base(i) + ang(i) * self.radius * self.reach).extend(0.0)).collect();
        dimple(&cut, &dish, self.dimple * 0.35, out);
        let (b, c) = (out.ring(&dish, Layer::Face, 1.0), out.ring(&edge, Layer::Face, 1.0));
        out.band(b, c, N as u32);
        let frayed: Vec<DVec3> = (0..N).map(|i| (base(i) * (0.93 + 0.10 * rng.f() + tear[i] * 0.8)).extend(-self.dimple - 0.35e-3)).collect();
        let (d, e) = (out.ring(&edge, Layer::PaperTorn, 1.0), out.ring(&frayed, Layer::PaperTorn, 1.0));
        out.band(d, e, N as u32);
        let core = out.ring(&frayed, Layer::Broken, 1.0);
        match hole {
            Some(h) => {
                let g = out.ring(h, Layer::Broken, 1.0);
                out.band(core, g, N as u32);
            }
            None => {
                let low: Vec<DVec3> = (0..N).map(|i| (base(i) * 0.9).extend(-self.depth)).collect();
                let g = out.ring(&low, Layer::Broken, 1.0);
                out.band(core, g, N as u32);
                let c = out.vert(DVec3::new(0.0, 0.0, -self.depth), Layer::Crushed, 1.0);
                out.cap(g, N as u32, c);
            }
        }
        wipe(&dish, &edge, self.wipe, 0.9, out);
        cut.iter().map(|p| p.truncate()).collect()
    }
}

/// A tongue hinged on `a`-`b` that has rolled out of the plane. Both sides are drawn.
pub(super) struct Flap {
    pub a: DVec2,
    pub b: DVec2,
    pub tip: DVec2,
    /// Width at the tip as a share of the hinge.
    pub blunt: f64,
    pub curl: DVec2,
    pub jag: f64,
    pub thick: f64,
    pub outside: Layer,
    pub inside: Layer,
    pub z: f64,
}

impl Flap {
    pub fn build(&self, rng: &mut Rng, out: &mut Mesh) {
        const S: usize = 9;
        const T: usize = 6;
        let hinge = self.b - self.a;
        let wide = hinge.length();
        let h = hinge / wide.max(1e-9);
        let inward = h.perp();
        let len = (self.tip - self.a).dot(inward).max(1e-4);
        let lean = (self.tip - (self.a + self.b) * 0.5).dot(h);
        let (mut y, mut z, mut turn) = (0.0, self.z, self.curl.x);
        let mut top = [[0u32; T + 1]; S + 1];
        let mut low = top;
        let twist = rng.range(-0.35, 0.35);
        let ragged: Vec<f64> = (0..=T).map(|_| rng.range(-1.0, 1.0)).collect();
        for s in 0..=S {
            let f = s as f64 / S as f64;
            let half = 0.5 * wide * m::mix(1.0, self.blunt, m::pow(f, 0.8));
            let (jl, jr) = if s == 0 { (0.0, 0.0) } else { (rng.range(-1.0, 1.0) * self.jag, rng.range(-1.0, 1.0) * self.jag) };
            let up = DVec2::new(-m::sin(turn), m::cos(turn));
            for t in 0..=T {
                let g = t as f64 / T as f64;
                let x = lean * f + m::mix(-half - jl, half + jr, g);
                let end = if s == S { ragged[t] * self.jag * 1.3 } else { 0.0 };
                let roll = twist * f * (g - 0.5) * wide;
                let p = |off: f64| {
                    let q = (self.a + self.b) * 0.5 + h * x + inward * (y + end * m::cos(turn) + up.x * (off + roll));
                    q.extend(z + end * m::sin(turn) + up.y * (off + roll))
                };
                top[s][t] = out.vert(p(0.0), if s + 1 >= S && self.outside == Layer::Face && self.inside == Layer::PaperTorn { Layer::PaperTorn } else { self.outside }, 1.0);
                low[s][t] = out.vert(p(-self.thick), self.inside, 1.0);
            }
            let step = len / S as f64;
            y += m::cos(turn) * step;
            z += m::sin(turn) * step;
            turn += (self.curl.y - self.curl.x) / S as f64;
        }
        for s in 0..S {
            for t in 0..T {
                let q = [top[s][t], top[s][t + 1], top[s + 1][t + 1], top[s + 1][t]];
                out.tri.push([q[0], q[1], q[2]]);
                out.tri.push([q[0], q[2], q[3]]);
                let q = [low[s][t], low[s][t + 1], low[s + 1][t + 1], low[s + 1][t]];
                out.tri.push([q[0], q[2], q[1]]);
                out.tri.push([q[0], q[3], q[2]]);
            }
        }
    }
}

impl Blown {
    pub(super) fn build(&self, seed: u32, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let nz = RimNoise::new(rng, 0.7);
        let core: Vec<DVec2> = (0..N).map(|i| ang(i) * self.radius * (1.0 + 0.20 * nz.at(at(i)))).collect();
        let k = self.flaps as usize;
        let turn = rng.f();
        let mut stops: Vec<usize> = (0..k).map(|i| (((i as f64 + turn + rng.range(-0.3, 0.3)) / k as f64) * N as f64) as usize % N).collect();
        stops.sort_unstable();
        stops.dedup();
        let k = stops.len();
        let gone: Vec<bool> = (0..k).map(|_| rng.chance(self.lost)).collect();
        let sector = |i: usize| (0..k).rev().find(|&s| stops[s] <= i).unwrap_or(k - 1);
        // Paper peels past the core where a flap tore away, showing the fuzzy ply underneath.
        let fringe = RimNoise::new(rng, 1.0);
        let cut: Vec<DVec2> = (0..N)
            .map(|i| {
                let peel = if gone[sector(i)] { 1.10 + 0.22 * fringe.at(at(i)).abs() } else { 1.03 };
                core[i] * peel + ang(i) * rng.range(0.0, 0.5e-3)
            })
            .collect();
        let rim = out.ring(&cut.iter().map(|p| p.extend(0.0)).collect::<Vec<_>>(), Layer::PaperTorn, 1.0);
        let ply = out.ring(&core.iter().map(|p| p.extend(-0.4e-3)).collect::<Vec<_>>(), Layer::PaperTorn, 1.0);
        out.band(rim, ply, N as u32);
        let mut prev = out.ring(&core.iter().map(|p| p.extend(-0.4e-3)).collect::<Vec<_>>(), Layer::Broken, 1.0);
        for s in 1..=7 {
            let f = 1.0 - s as f64 / 7.0;
            let r: Vec<DVec3> = (0..N)
                .map(|i| {
                    let (inner, zi) = hole.map_or((DVec2::ZERO, -self.depth), |h| (h[i].truncate(), h[i].z));
                    let p = inner.lerp(core[i], f);
                    let lumps = noise2(seed, p / 3.2e-3) + 0.6 * noise2(seed ^ 5, p / 1.3e-3) + 0.4 * noise2(seed ^ 6, p / 0.6e-3);
                    let z = zi * m::pow(1.0 - f, 0.62) + self.crumble * lumps * m::smooth(0.0, 0.2, f);
                    p.extend(z.min(-0.4e-3))
                })
                .collect();
            let id = out.ring(&r, Layer::Broken, 1.0);
            out.band(prev, id, N as u32);
            prev = id;
        }
        for s in 0..k {
            if gone[s] {
                continue;
            }
            let (i, j) = (stops[s], stops[(s + 1) % k]);
            let span = if k == 1 { N } else { (j + N - i) % N };
            // Wide sectors tear into narrower tongues.
            let parts = 1 + span / 13;
            for q in 0..parts {
                let i0 = (i + span * q / parts) % N;
                let i1 = (i + span * (q + 1) / parts) % N;
                if i0 == i1 {
                    continue;
                }
                let (a, b) = (cut[i0], cut[i1]);
                let mid = (a + b) * 0.5;
                let reach = rng.range(0.55, 1.05);
                let tip = mid * (1.0 - reach) + (a - b) * rng.range(-0.3, 0.3);
                let flap = Flap {
                    a,
                    b,
                    tip,
                    blunt: rng.range(0.12, 0.5),
                    curl: DVec2::new(self.curl.x * rng.range(0.6, 1.3), self.curl.y * rng.range(0.7, 1.25)),
                    jag: 0.05 * self.radius,
                    thick: 0.35e-3,
                    outside: Layer::Face,
                    inside: Layer::PaperTorn,
                    z: 0.0,
                };
                flap.build(rng, out);
                if self.crumble > 0.0 && rng.chance(0.7) {
                    let c = Convex::lump(DVec3::splat(self.radius * rng.range(0.12, 0.26)), 8, rng);
                    let lift = flap.curl.x + 0.4;
                    let p = mid * (1.0 - 0.25 * reach * m::cos(lift));
                    out.add_convex(&c, p.extend(self.radius * 0.12 * m::sin(lift) - 0.6e-3), DQuat::from_axis_angle(rng.unit3(), 1.0), Layer::Broken);
                }
            }
        }
        cut
    }
}

impl Job<'_, '_> {
    pub(super) fn drywall(&mut self) {
        let (r, e) = (0.5 * self.cx.before.calibre, self.cx.lost);
        let mat = Material::Drywall;
        let t = self.cx.thick;
        if self.cx.skipped {
            let radius = r * self.rng.range(1.0, 1.5);
            let groove = Spall {
                radius,
                depth: (0.35 * t).min(r * 0.9),
                pit: DVec2::new(r, 0.0),
                stretch: self.tangent.normalize_or_zero() * (self.stretch() + 2.0),
                drift: DVec2::ZERO,
                scoops: 4,
                bumps: 0.35e-3,
                lip: 0.0,
                skim: Some(DVec2::new(radius * self.rng.range(1.3, 1.9), 0.35e-3)),
                under: Layer::PaperTorn,
            };
            self.front(Face::Spall(groove), radius * 9.0);
            let fan = self.back_fan(14.0, radius, (0.1, 0.8));
            self.crumbs(fan, GrainKind::Crumb, mat, 24, (0.4e-3, 1.8e-3), 0.0);
            self.dust(fan, mat, 0.25e-3, 30, 0.02, 0.9);
            return;
        }
        let depth = if self.through() { 0.0 } else { self.cx.depth.min(t * 0.92) };
        let punched = Punched {
            radius: r,
            dimple: r * self.rng.range(0.12, 0.35),
            tears: self.rng.int(2, 7) as u8,
            tear: self.rng.range(0.15, 0.6),
            depth,
            wipe: self.rng.range(0.25, 0.6),
            reach: 1.7,
        };
        self.front(Face::Punched(punched), r * 4.0);
        let fan = self.back_fan(11.0, r, (0.0, 0.9));
        self.dust(fan.at(24.0), mat, 0.07e-3, 30, 0.012, 0.9);
        self.crumbs(fan, GrainKind::Crumb, mat, 10, (0.3e-3, 1.3e-3), 0.0);
        // A spent bullet still lifts the paper on the far side.
        let near_out = !self.through() && depth > 0.55 * t;
        if !self.through() && !near_out {
            return;
        }
        let side = m::sin(self.cx.after.yaw);
        let wide = (r * self.rng.range(1.5, 2.3) + 2.4e-3 * m::cbrt(e) * self.rng.spread(0.22)) * (1.0 + 0.5 * side);
        let speed = self.cx.after.vel.length();
        if let Some(b) = self.made.scar.bore.as_mut() {
            b.rough = 0.12;
        }
        let blown = Blown {
            radius: wide,
            depth: t * self.rng.range(0.45, 0.72),
            flaps: self.rng.int(4, 7) as u8,
            lost: self.rng.range(0.1, 0.4),
            curl: if near_out { DVec2::new(0.1, 0.5) } else { DVec2::new(self.rng.range(0.3, 0.9), self.rng.range(1.3, 2.7)) },
            crumble: 1.0e-3,
        };
        self.back(Face::Blown(blown), wide * 2.0);
        if let Some(fan) = self.exit_fan(0.11 * speed + 3.0, wide * 0.6, (0.0, 0.5)) {
            let volume = 0.45 * m::PI * wide * wide * blown.depth;
            self.chips(fan.at(0.05 * speed + 2.0), mat, volume * 0.55, 7, 0.6, 0.0);
            self.crumbs(fan, GrainKind::Crumb, mat, 46, (0.4e-3, 2.6e-3), 0.0);
            // The plug goes with the bullet; the gypsum that breaks off around it only spills out behind.
            let fines = volume * 700.0 * 0.15;
            self.dust(fan, mat, fines * 0.6, 40, 0.022, 1.2);
            self.dust(fan.at(0.02 * speed + 1.0), mat, fines * 0.4, 28, 0.018, 1.2);
        }
    }

    pub(super) fn card(&mut self) {
        let r = 0.5 * self.cx.before.calibre;
        let mat = Material::Cardboard;
        let punched = Punched {
            radius: r,
            dimple: r * self.rng.range(0.2, 0.5),
            tears: self.rng.int(3, 5) as u8,
            tear: self.rng.range(0.3, 0.8),
            depth: self.cx.depth.min(self.cx.thick),
            wipe: 0.2,
            reach: 0.75,
        };
        self.front(Face::Punched(punched), r * 3.5);
        if self.through() {
            let wide = r * self.rng.range(1.15, 1.6);
            let blown = Blown {
                radius: wide,
                depth: self.cx.thick * 0.3,
                flaps: self.rng.int(3, 5) as u8,
                lost: 0.05,
                curl: DVec2::new(self.rng.range(0.5, 1.0), self.rng.range(1.0, 1.6)),
                crumble: 0.0,
            };
            self.back(Face::Blown(blown), wide * 2.0);
            if let Some(fan) = self.exit_fan(9.0, wide, (0.0, 0.6)) {
                self.crumbs(fan, GrainKind::Fibre, mat, 14, (0.6e-3, 2.5e-3), 0.0);
            }
        }
    }
}
