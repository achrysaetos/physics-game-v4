//! Wood: fibres part and spring back where the bullet goes in, and tear out in strips behind.
//! In both faces `u` runs along the grain.
use super::eject::sliver;
use super::{ang, paper::wipe, wander, Crack, Face, GrainKind, Job, N};
use crate::geom::{Layer, Mesh};
use crate::m;
use crate::material::Material;
use crate::rng::{RimNoise, Rng};
use glam::{DQuat, DVec2, DVec3};

/// Entry: smaller than the bullet, drawn out along the grain, fibres bent in round the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuck {
    /// Half axes along and across the grain.
    pub half: DVec2,
    pub depth: f64,
    /// Length of the fine splits running out along the grain each way.
    pub split: DVec2,
    pub fibres: u8,
    pub wipe: f64,
}

/// Exit: strips of different length and depth torn out along the grain, some still hanging.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splintered {
    /// Reach along the grain each way.
    pub reach: DVec2,
    /// Half width across the grain.
    pub wide: f64,
    pub depth: f64,
    /// Share of strips that still hang on at one end.
    pub hanging: f64,
    /// Bullet radius, which stays open.
    pub radius: f64,
}

impl Tuck {
    pub(super) fn build(&self, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let nz = RimNoise::new(rng, 0.9);
        let edge: Vec<DVec3> = (0..N)
            .map(|i| {
                let e = ang(i);
                let r = 1.0 / ((e / self.half).length());
                (e * r * (1.0 + 0.10 * nz.at(m::TAU * i as f64 / N as f64) + 0.10 * e.x.abs() * rng.range(-1.0, 1.0))).extend(-0.12 * self.depth.min(self.half.y))
            })
            .collect();
        let cut: Vec<DVec3> = (0..N)
            .map(|i| {
                let e = ang(i);
                let split = match i {
                    0 => self.split.x,
                    i if i == N / 2 => self.split.y,
                    _ => 0.0,
                };
                (edge[i].truncate() + e * (self.half.y * 0.22 + split)).extend(0.0)
            })
            .collect();
        let (a, b) = (out.ring(&cut, Layer::Face, 1.0), out.ring(&edge, Layer::Face, 1.0));
        out.band(a, b, N as u32);
        let top = out.ring(&edge, Layer::Crushed, 1.0);
        let base = |i: usize| hole.map_or((edge[i].truncate() * 0.7).extend(-self.depth), |h| h[i]);
        // The bore is full calibre, so the mouth flares out again under the surface.
        let low = out.ring(&(0..N).map(base).collect::<Vec<_>>(), Layer::Crushed, 1.0);
        out.band(top, low, N as u32);
        if hole.is_none() {
            let c = out.vert(DVec3::new(0.0, 0.0, -self.depth), Layer::Crushed, 1.0);
            out.cap(low, N as u32, c);
        }
        for _ in 0..self.fibres {
            let end = if rng.chance(0.5) { 1.0 } else { -1.0 };
            let y = self.half.y * rng.range(-0.95, 0.95);
            let x = end * self.half.x * m::sqrt((1.0 - (y / self.half.y) * (y / self.half.y)).max(0.0));
            let len = self.half.x * rng.range(0.25, 0.75);
            let s = sliver(len, rng.range(0.2e-3, 0.45e-3), rng.range(0.15e-3, 0.3e-3), rng);
            let down = rng.range(0.5, 1.35);
            let rot = DQuat::from_axis_angle(DVec3::Y, -end * down) * DQuat::from_axis_angle(DVec3::Z, 0.15 * rng.gauss());
            let p = DVec3::new(x, y, -0.3 * self.depth.min(self.half.y)) + rot * DVec3::new(-end * len * 0.42, 0.0, 0.0);
            out.add_convex(&s, p, rot, Layer::SplitWood);
        }
        wipe(&cut, &edge, self.wipe, 0.5, out);
        cut.iter().map(|p| p.truncate()).collect()
    }
}

struct Strip {
    y0: f64,
    y1: f64,
    lo: f64,
    hi: f64,
    deep: f64,
    lean: f64,
}

impl Strip {
    fn z(&self, x: f64) -> f64 {
        if x <= self.lo || x >= self.hi {
            return 0.0;
        }
        let f = if x < 0.0 { x / self.lo } else { x / self.hi };
        -self.deep * m::pow(1.0 - f, 0.55 + 0.3 * self.lean)
    }
}

impl Splintered {
    pub(super) fn build(&self, rng: &mut Rng, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let mut strips: Vec<Strip> = Vec::with_capacity(24);
        let mut y = -self.wide;
        while y < self.wide - 0.3e-3 && strips.len() < 22 {
            let w = rng.range(0.7e-3, 2.3e-3).min(self.wide - y);
            let mid = (y + 0.5 * w) / self.wide;
            // Strips over the bullet's own path tear longest and deepest.
            let env = m::pow((1.0 - mid * mid).max(0.03), 0.55);
            let deep = self.depth * (0.25 + 0.75 * env) * rng.range(0.35, 1.0);
            strips.push(Strip {
                y0: y,
                y1: y + w,
                lo: -self.reach.y * env * rng.range(0.25, 1.0),
                hi: self.reach.x * env * rng.range(0.25, 1.0),
                deep,
                lean: rng.f(),
            });
            y += w;
        }
        let open = |p: DVec2| hole.is_some() && p.length() < self.radius * 0.97;
        const S: usize = 16;
        for s in &strips {
            let mut prev: Option<[u32; 2]> = None;
            for i in 0..=S {
                // Even spacing at the ends, dense near the hole.
                let g = 2.0 * i as f64 / S as f64 - 1.0;
                let f = g * g.abs().sqrt();
                let x = if f < 0.0 { -f * s.lo } else { f * s.hi };
                let z = s.z(x) - 0.12e-3 * rng.f() * (i > 0 && i < S) as u32 as f64;
                let ids = [out.vert(DVec3::new(x, s.y0, z), Layer::SplitWood, 1.0), out.vert(DVec3::new(x, s.y1, z), Layer::SplitWood, 1.0)];
                if let Some(q) = prev {
                    if !open(DVec2::new(x, 0.5 * (s.y0 + s.y1))) || (i > 0 && !open(DVec2::new(out.pos[q[0] as usize][0] as f64, 0.5 * (s.y0 + s.y1)))) {
                        out.tri.push([q[0], ids[0], ids[1]]);
                        out.tri.push([q[0], ids[1], q[1]]);
                    }
                }
                prev = Some(ids);
            }
        }
        // Torn walls between neighbours of different depth.
        for j in 0..=strips.len() {
            let flat = Strip { y0: 0.0, y1: 0.0, lo: 0.0, hi: 0.0, deep: 0.0, lean: 0.0 };
            let a = if j > 0 { &strips[j - 1] } else { &flat };
            let b = strips.get(j).unwrap_or(&flat);
            let y = if j > 0 { a.y1 } else { b.y0 };
            let (lo, hi) = (a.lo.min(b.lo), a.hi.max(b.hi));
            for i in 0..20 {
                let (x0, x1) = (m::mix(lo, hi, i as f64 / 20.0), m::mix(lo, hi, (i + 1) as f64 / 20.0));
                if open(DVec2::new(0.5 * (x0 + x1), y)) {
                    continue;
                }
                let v = [DVec3::new(x0, y, a.z(x0)), DVec3::new(x1, y, a.z(x1)), DVec3::new(x1, y, b.z(x1)), DVec3::new(x0, y, b.z(x0))];
                let v = v.map(|p| out.vert(p, Layer::SplitWood, 1.0));
                out.tri.push([v[0], v[1], v[2]]);
                out.tri.push([v[0], v[2], v[3]]);
            }
        }
        if let Some(h) = hole {
            let collar: Vec<DVec3> = h
                .iter()
                .map(|p| {
                    let s = strips.iter().find(|s| p.y >= s.y0 && p.y < s.y1);
                    p.truncate().extend(s.map_or(0.0, |s| s.z(p.x)).max(p.z))
                })
                .collect();
            let (a, b) = (out.ring(&collar, Layer::SplitWood, 1.0), out.ring(h, Layer::SplitWood, 1.0));
            out.band(a, b, N as u32);
        }
        for s in &strips {
            if !rng.chance(self.hanging) {
                continue;
            }
            let end = if rng.chance(0.5) { s.hi } else { s.lo };
            let len = end.abs() * rng.range(0.55, 1.05);
            if len < 3e-3 {
                continue;
            }
            let w = (s.y1 - s.y0) * rng.range(0.5, 0.95);
            let body = sliver(len, w, w * rng.range(0.25, 0.6), rng);
            let lift = rng.range(0.12, 0.85);
            let rot = DQuat::from_axis_angle(DVec3::Y, end.signum() * lift) * DQuat::from_axis_angle(DVec3::Z, 0.12 * rng.gauss());
            let base = DVec3::new(end * 0.97, 0.5 * (s.y0 + s.y1), 0.0);
            out.add_convex(&body, base + rot * DVec3::new(-end.signum() * len * 0.45, 0.0, 0.0), rot, Layer::SplitWood);
        }
        let mut cut: Vec<DVec2> = Vec::with_capacity(strips.len() * 4);
        for s in &strips {
            cut.push(DVec2::new(s.hi, s.y0));
            cut.push(DVec2::new(s.hi, s.y1));
        }
        for s in strips.iter().rev() {
            cut.push(DVec2::new(s.lo, s.y1));
            cut.push(DVec2::new(s.lo, s.y0));
        }
        cut
    }
}

impl Job<'_, '_> {
    pub(super) fn timber(&mut self) {
        let mat = self.cx.hit.material;
        let ply = mat == Material::Plywood;
        let r = 0.5 * self.cx.before.calibre;
        let e = self.cx.lost;
        let f = self.cx.frame;
        let end_grain = self.cx.hit.grain.dot(f.n).abs() > 0.8;
        // How far to the edges of the board, along and across the grain.
        let inside = f.o - f.n * (0.4 * self.cx.thick).min(0.01);
        let gap = |d: DVec3| (self.cx.probe)(inside, d).map_or(1.0, |x| x.dist);
        let across = gap(f.v).min(gap(-f.v));
        let (ahead, behind) = (gap(f.u), gap(-f.u));

        let skid = if self.cx.skipped { self.stretch() } else { 1.0 };
        let long = if end_grain { 1.0 } else { self.rng.range(1.0, 1.3) };
        // Close to an edge or into end grain the board splits along the fibres.
        let near = 1.0 - m::smooth(2.5 * r, 9.0 * r, across);
        let hurt = near.max(if end_grain { 0.75 } else { 0.0 }) * m::smooth(20.0, 250.0, e);
        let splits = !ply && !self.cx.skipped && self.rng.chance(hurt * 0.95);
        let tuck = Tuck {
            half: DVec2::new(r * long * 0.92 * skid, r * self.rng.range(0.74, 0.92)),
            depth: if self.through() { (0.8 * r).min(self.cx.thick * 0.3) } else { self.cx.depth.clamp(0.5 * r, 5.0 * r).min(self.cx.thick * 0.8) },
            split: DVec2::new(self.rng.f(), self.rng.f()) * r * if splits { 0.0 } else if end_grain { 0.4 } else { 1.5 },
            fibres: self.rng.int(8, 15) as u8,
            wipe: 0.45,
        };
        if self.cx.skipped {
            // It ploughs a groove and tears the strips on ahead of it.
            let ahead = if self.tangent.x >= 0.0 { 1.0 } else { 0.0 };
            let long = r * self.rng.range(3.0, 5.0) * skid;
            let groove = Splintered {
                reach: DVec2::new(m::mix(0.3, 1.0, ahead), m::mix(1.0, 0.3, ahead)) * long,
                wide: r * self.rng.range(0.8, 1.2),
                depth: r * self.rng.range(0.4, 0.8),
                hanging: 0.5,
                radius: r,
            };
            self.front(Face::Splintered(groove), long);
        } else {
            self.front(Face::Tuck(tuck), r * 5.0);
        }

        if splits {
            for (sign, room) in [(1.0, ahead), (-1.0, behind)] {
                let len = (self.rng.range(0.02, 0.09) * (0.5 + hurt)).min(room);
                let path = wander(DVec2::new(sign * tuck.half.x, 0.0), DVec2::new(sign, 0.0), len, 0.03, self.rng);
                let width = self.rng.range(0.9e-3, 2.0e-3) * hurt;
                self.made.scar.reach = self.made.scar.reach.max(len);
                self.made.scar.cracks.push(Crack { path, width, fade: 1.0 });
            }
        }
        let grain_axis = DVec3::Z;
        let fan = super::eject::Fan { axis: grain_axis, ..self.back_fan(9.0, r, (0.2, 1.0)) };
        self.crumbs(fan, GrainKind::Splinter, mat, 10, (0.8e-3, 4.0e-3), 0.0);
        self.dust(fan, mat, 0.02e-3, 6, 0.010, 0.25);
        if self.cx.skipped {
            self.slivers(fan, mat, 2, (0.012, 0.035));
            return;
        }
        if !self.through() {
            return;
        }
        if let Some(b) = self.made.scar.bore.as_mut() {
            b.rough = 0.10;
            b.layer = Layer::Crushed;
        }
        let side = m::sin(self.cx.after.yaw);
        let grow = self.rng.spread(0.25) * (1.0 + 0.6 * side);
        let push = m::cbrt(e.min(400.0) / 60.0).clamp(0.6, 1.7);
        let torn = Splintered {
            reach: DVec2::new(self.rng.range(2.5, 6.5), self.rng.range(2.5, 6.5)) * r * grow * push * if end_grain { 0.3 } else if ply { 0.75 } else { 1.0 },
            wide: r * self.rng.range(1.5, 2.5) * grow.clamp(0.8, 1.4),
            depth: (r * self.rng.range(0.8, 1.6)).min(self.cx.thick * 0.35),
            hanging: self.rng.range(0.45, 0.75),
            radius: r,
        };
        self.back(Face::Splintered(torn), torn.reach.max_element());
        let speed = 6.0 + 0.05 * self.cx.after.vel.length();
        if let Some(fan) = self.exit_fan(speed, r * 1.5, (0.0, 0.55)) {
            let count = self.rng.int(3, 7);
            self.slivers(fan, mat, count, (0.010, 0.02 + 0.05 * push * if ply { 0.6 } else { 1.0 }));
            self.crumbs(fan.at(speed * 1.8), GrainKind::Splinter, mat, 34, (0.7e-3, 6.0e-3), 0.0);
            self.dust(fan.at(speed * 2.0), mat, 0.06e-3, 10, 0.012, 0.25);
        }
    }
}
