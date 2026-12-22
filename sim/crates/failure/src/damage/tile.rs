//! Glazed tile: a hole with the glaze shelled off round it, cracks to the edges, and whole wedges off the wall.
use super::{Crack, Face, GrainKind, Job, Piece};
use crate::geom::{poly_area, Convex, Layer, Mesh};
use crate::m;
use crate::material::Material;
use crate::rng::noise2;
use glam::{DVec2, DVec3};

/// A crack from the hole to the edge of the tile. It wanders, and so do the pieces it parts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    pub angle: f64,
    /// How far it bows and how much it shakes, radians.
    pub bow: f64,
    pub jag: f64,
    pub seed: u32,
}

impl Split {
    /// Direction at a distance from the middle.
    fn at(&self, r: f64) -> f64 {
        let shake = noise2(self.seed, DVec2::new(r / 11e-3, 0.5)) + 0.5 * noise2(self.seed ^ 7, DVec2::new(r / 4e-3, 0.5));
        self.angle + self.bow * m::sin(r * 28.0) + self.jag * shake * m::smooth(0.0, 0.02, r) * (0.02 / (r + 0.02))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TileBreak {
    /// Mean radius of the shell off the glaze, and of the hole through the tile.
    pub shell: f64,
    pub hole: f64,
    /// Bottom of the pit in the wall, below the face, and how it drifts per metre.
    pub pit: f64,
    pub drift: DVec2,
    /// Corners of the tile in face coordinates, counter-clockwise.
    pub corners: [DVec2; 4],
    /// Sorted by angle.
    pub cracks: Vec<Split>,
    /// Bit i set: the wedge between crack i and crack i + 1 has fallen off.
    pub gone: u32,
    pub thick: f64,
}

fn dir(a: f64) -> DVec2 {
    DVec2::new(m::cos(a), m::sin(a))
}

/// Rings between the hole and the end of a sector.
const OUT: usize = 14;

impl TileBreak {
    fn edge(&self, e: DVec2) -> f64 {
        let mut best = f64::INFINITY;
        for i in 0..4 {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % 4]);
            let n = -(b - a).perp();
            let (nd, ne) = (n.dot(a), n.dot(e));
            if ne > 1e-12 {
                best = best.min(nd / ne);
            }
        }
        best.max(1e-4)
    }
    fn span(&self, i: usize) -> f64 {
        (self.cracks[(i + 1) % self.cracks.len()].angle - self.cracks[i].angle).rem_euclid(m::TAU)
    }
    fn fell(&self, i: usize) -> bool {
        self.gone & (1 << i) != 0
    }
    /// Where a crack meets the edge of the tile.
    fn end(&self, c: &Split) -> f64 {
        let mut r = self.edge(dir(c.angle));
        for _ in 0..4 {
            r = self.edge(dir(c.at(r)));
        }
        r
    }
    pub fn line(&self, i: usize) -> Vec<DVec2> {
        let c = &self.cracks[i];
        let (from, to) = (self.shell * 0.6, self.end(c));
        let steps = ((to - from).max(0.0) / 3.5e-3) as usize + 2;
        (0..=steps).map(|s| m::mix(from, to, s as f64 / steps as f64)).map(|r| dir(c.at(r)) * r).collect()
    }
    /// Outline of wedge `i` from the hole to the edge of the tile, counter-clockwise, with straight sides.
    pub fn wedge(&self, i: usize) -> Vec<DVec2> {
        let (a, b) = (&self.cracks[i], &self.cracks[(i + 1) % self.cracks.len()]);
        let span = self.span(i);
        let inner = self.hole * 1.2;
        let (ea, eb) = (dir(a.at(self.end(a))) * self.end(a), dir(b.at(self.end(b))) * self.end(b));
        let mut out = vec![dir(b.angle) * inner.min(eb.length()), dir(a.angle) * inner.min(ea.length()), ea];
        out.extend(self.between(a.angle, span).into_iter().map(|c| c.1));
        out.push(eb);
        out
    }
    /// Corners of the tile seen between two directions, by angle past the first.
    fn between(&self, a: f64, span: f64) -> Vec<(f64, DVec2)> {
        let mut mid: Vec<(f64, DVec2)> =
            self.corners.iter().map(|c| ((m::atan2(c.y, c.x) - a).rem_euclid(m::TAU), *c)).filter(|c| c.0 > 1e-3 && c.0 < span - 1e-3).collect();
        mid.sort_by(|x, y| x.0.total_cmp(&y.0));
        mid
    }

    pub(super) fn build(&self, seed: u32, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let bed = -self.thick;
        // The shell off the glaze: scalloped, wide here and narrow there.
        let ring_noise = |s: u32, a: f64, k: f64| noise2(seed ^ s, dir(a) * k + DVec2::splat(9.0));
        let shell = |a: f64| (self.shell * (1.0 + 0.30 * ring_noise(31, a, 1.4) + 0.16 * ring_noise(32, a, 4.0) + 0.07 * ring_noise(33, a, 11.0))).max(self.hole * 1.12);
        let mouth = |a: f64| self.hole * (1.0 + 0.16 * ring_noise(34, a, 1.6) + 0.10 * ring_noise(35, a, 5.0));
        // Conchoidal: steep at the hole, running out flat under the glaze in faint ripples.
        let standing = |p: DVec2| {
            let (r, a) = (p.length(), m::atan2(p.y, p.x));
            let f = ((r - mouth(a)) / (shell(a) - mouth(a)).max(1e-5)).clamp(0.0, 1.0);
            bed * m::pow(1.0 - f, 1.9) - 0.10e-3 * m::sin(f * 19.0) * f * (1.0 - f) * 4.0 - 0.25e-3 * (f < 1.0) as u32 as f64
        };
        // The mortar, some of it torn off with the tile. Its trowel marks are too fine for the mesh.
        let mortar = |p: DVec2| bed - 0.3e-3 - 1.6e-3 * m::smooth(0.0, 0.6, noise2(seed ^ 42, p / 15e-3)) - 0.5e-3 * noise2(seed ^ 43, p / 7e-3).abs();
        let k = self.cracks.len();
        let count: Vec<usize> = (0..k).map(|i| ((self.span(i) * 76.0 / m::TAU) as usize).clamp(2, 60)).collect();
        // The hole, shared by every sector.
        let mut round: Vec<f64> = Vec::new();
        for (i, c) in self.cracks.iter().enumerate() {
            round.extend((0..count[i]).map(|j| c.angle + self.span(i) * j as f64 / count[i] as f64));
        }
        let n = round.len();
        let deep = (self.pit - self.thick).max(0.0);
        let mut prev: Option<u32> = None;
        for q in [1.0, 0.92, 0.80, 0.62, 0.4, 0.18] {
            let r: Vec<DVec3> = round
                .iter()
                .map(|&a| {
                    let p = dir(a) * mouth(a) * q;
                    let fall = 1.0 - m::smooth(0.35, 1.0, q);
                    let z = bed - deep.max(1.5e-3) * fall + 0.5e-3 * noise2(seed ^ 44, p / 2.2e-3) * (1.0 - q);
                    let at = (p + self.drift * deep * fall).extend(z);
                    hole.map_or(at, |h| {
                        let i = ((a / m::TAU).rem_euclid(1.0) * h.len() as f64) as usize % h.len();
                        at.lerp(h[i], 1.0 - m::smooth(0.18, 1.0, q))
                    })
                })
                .collect();
            let id = out.ring(&r, Layer::Broken, 1.0);
            if let Some(p) = prev {
                out.band(p, id, n as u32);
            }
            prev = Some(id);
        }
        if let (None, Some(p)) = (hole, prev) {
            let c = out.vert((self.drift * deep).extend(bed - deep.max(1.5e-3)), Layer::Broken, 1.0);
            out.cap(p, n as u32, c);
        }

        let mut cut: Vec<DVec2> = Vec::new();
        for i in 0..k {
            let (a, b) = (&self.cracks[i], &self.cracks[(i + 1) % k]);
            let (span, cols) = (self.span(i), count[i]);
            let fell = self.fell(i);
            let turned = |u: f64, r: f64| {
                let (x, y) = (a.at(r) - a.angle, b.at(r) - b.angle);
                a.angle + span * u + m::mix(x, y, u)
            };
            // Columns run along the cracks, and one of them into every corner of the tile.
            let mut us: Vec<f64> = (0..=cols).map(|j| j as f64 / cols as f64).collect();
            if fell {
                for (t, _) in self.between(a.angle, span) {
                    let j = us.iter().enumerate().skip(1).take(cols.saturating_sub(1)).min_by(|x, y| (x.1 * span - t).abs().total_cmp(&(y.1 * span - t).abs())).map(|x| x.0);
                    if let Some(j) = j {
                        us[j] = t / span;
                    }
                }
            }
            let far = |u: f64| {
                let a0 = a.angle + span * u;
                if !fell {
                    return shell(a0).min(self.edge(dir(a0)));
                }
                let mut r = self.edge(dir(a0));
                for _ in 0..3 {
                    r = self.edge(dir(turned(u, r)));
                }
                r
            };
            let mut last: Option<Vec<u32>> = None;
            for s in 0..=OUT {
                let t = s as f64 / OUT as f64;
                let row: Vec<u32> = us
                    .iter()
                    .map(|&u| {
                        let a0 = a.angle + span * u;
                        let (near, end) = (mouth(a0), far(u));
                        // Close together where the shell bends.
                        let r = m::mix(near, end, if fell { t } else { m::pow(t, 1.25) });
                        let p = dir(turned(u, r)) * r;
                        let z = if s == 0 { bed } else if fell { mortar(p) } else if s == OUT { 0.0 } else { standing(p) };
                        out.vert(p.extend(z), Layer::Broken, 1.0)
                    })
                    .collect();
                if let Some(l) = &last {
                    out.ribbon(&row, l);
                }
                last = Some(row);
            }
            if fell {
                self.sides(seed, i, &standing, &mortar, &mut cut, out);
                // The edge of the bed against the grout.
                let rim: Vec<DVec2> = us.iter().map(|&u| { let r = far(u); dir(turned(u, r)) * r }).collect();
                let top: Vec<u32> = rim.iter().map(|p| out.vert((*p * 1.004).extend(-0.3e-3), Layer::Broken, 1.0)).collect();
                let low: Vec<u32> = rim.iter().map(|p| out.vert(p.extend(mortar(*p)), Layer::Broken, 1.0)).collect();
                out.ribbon(&top, &low);
                cut.extend(rim);
                if !self.fell((i + 1) % k) {
                    let mut back = self.lip(seed, (i + 1) % k, 1.0);
                    back.reverse();
                    cut.extend(back.into_iter().filter(|p| p.length() > shell(m::atan2(p.y, p.x))));
                }
            } else {
                cut.extend(us[..cols].iter().map(|&u| dir(a.angle + span * u) * far(u)));
            }
        }
        cut
    }

    /// The top edge of a crack wall: the glaze chips back from the crack into the tile that stays.
    fn lip(&self, seed: u32, i: usize, side: f64) -> Vec<DVec2> {
        let line = self.line(i);
        (0..line.len())
            .map(|j| {
                let d = (line[(j + 1).min(line.len() - 1)] - line[j.saturating_sub(1)]).normalize_or_zero();
                let chip = m::smooth(-0.3, 0.9, noise2(seed ^ 50 ^ i as u32, line[j] / 5.5e-3));
                let r = line[j].length();
                line[j] + d.perp() * side * (0.25e-3 + 1.7e-3 * chip * chip).min(0.2 * r)
            })
            .collect()
    }

    /// Broken edges of the tiles left standing on both sides of wedge `i`.
    fn sides(&self, seed: u32, i: usize, standing: &dyn Fn(DVec2) -> f64, mortar: &dyn Fn(DVec2) -> f64, cut: &mut Vec<DVec2>, out: &mut Mesh) {
        let k = self.cracks.len();
        for (c, side, beside) in [(i, -1.0, (i + k - 1) % k), ((i + 1) % k, 1.0, (i + 1) % k)] {
            // No wall is left standing between two wedges that both fell.
            if self.fell(beside) {
                continue;
            }
            let (line, lip) = (self.line(c), self.lip(seed, c, side));
            let mut rows = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for (p, q) in line.iter().zip(&lip) {
                let top = standing(*q).min(0.0);
                let bevel = (q.distance(*p) * 0.75).min(0.6 * self.thick);
                let foot = *p + (*p - *q).normalize_or_zero() * 0.35e-3 * noise2(seed ^ 60, *p / 3e-3);
                rows[0].push(out.vert(q.extend(top), Layer::Broken, 1.0));
                rows[1].push(out.vert(p.extend((top - bevel).max(-self.thick)), Layer::Broken, 1.0));
                rows[2].push(out.vert(foot.extend(m::mix(top - bevel, -self.thick, 0.5).max(-self.thick)), Layer::Broken, 1.0));
                rows[3].push(out.vert(p.extend(mortar(*p)), Layer::Broken, 1.0));
            }
            for w in rows.windows(2) {
                if side < 0.0 { out.ribbon(&w[0], &w[1]) } else { out.ribbon(&w[1], &w[0]) }
            }
            if side < 0.0 {
                cut.extend(lip.into_iter().filter(|p| standing(*p) > -0.3e-3));
            }
        }
    }
}

impl Job<'_, '_> {
    pub(super) fn tile(&mut self) {
        let cell = self.cell();
        let f = self.cx.frame;
        let h = cell.size * 0.5;
        let corner = |x: f64, y: f64| f.to_local(cell.centre + cell.u * x + cell.v * y).truncate();
        let mut corners = [corner(-h.x, -h.y), corner(h.x, -h.y), corner(h.x, h.y), corner(-h.x, h.y)];
        if poly_area(&corners) < 0.0 {
            corners.reverse();
        }
        let e = self.cx.lost * if self.cx.skipped { 0.5 } else { 1.0 };
        let cal = self.cx.before.calibre;
        let force = m::smooth(40.0, 420.0, e);
        let hole = cal * m::mix(0.35, 0.78, force) * self.rng.spread(0.12);
        let shell = (hole * 1.15 + 1.35e-3 * m::cbrt(e) * self.rng.spread(0.2)).max(cal * 0.6);
        let count = (3.0 + 4.0 * force + self.rng.range(-0.5, 1.5)) as usize;
        let turn = self.rng.f() * m::TAU;
        let mut cracks: Vec<Split> = (0..count)
            .map(|i| Split {
                angle: (turn + m::TAU * (i as f64 + self.rng.range(-0.30, 0.30)) / count as f64).rem_euclid(m::TAU),
                bow: self.rng.range(-0.10, 0.10),
                jag: self.rng.range(0.10, 0.30),
                seed: self.rng.u64() as u32,
            })
            .collect();
        cracks.sort_by(|a, b| a.angle.total_cmp(&b.angle));
        let coat = self.cx.coat;
        let mut tile = TileBreak {
            shell,
            hole,
            pit: if self.through() { 0.0 } else { self.cx.depth },
            drift: self.tangent / self.cx.sin.max(0.35),
            corners,
            cracks,
            gone: 0,
            thick: coat,
        };
        let mut widest = (0.0, 0);
        for i in 0..count {
            let w = tile.wedge(i);
            let area = poly_area(&w);
            // Small wedges hold on to little adhesive.
            let p = (0.06 + 0.52 * force) * (1.0 - m::smooth(0.10, 0.45, area / (cell.size.x * cell.size.y)) * 0.75);
            if tile.span(i) < 2.6 && area > 1e-4 {
                let luck = self.rng.f();
                if luck < p {
                    tile.gone |= 1 << i;
                }
                if p / luck.max(1e-3) > widest.0 {
                    widest = (p / luck.max(1e-3), i);
                }
            }
        }
        if force > 0.8 && tile.gone == 0 && widest.0 > 0.0 {
            tile.gone |= 1 << widest.1;
        }
        for i in (0..count).filter(|i| tile.fell(*i)) {
            self.shed(&tile, i);
        }
        for i in 0..count {
            let beside = (i + count - 1) % count;
            if tile.fell(i) || tile.fell(beside) || tile.end(&tile.cracks[i]) <= shell {
                continue;
            }
            let path = tile.line(i);
            let width = self.rng.range(0.18e-3, 0.5e-3);
            // Every so often a crack forks on its way out.
            if self.rng.chance(0.45) && path.len() > 6 {
                let at = self.rng.int(2, path.len() / 2);
                let (p, d) = (path[at], (path[at + 1] - path[at]).normalize_or_zero());
                let d = d.rotate(dir(self.rng.range(0.35, 0.8) * if self.rng.chance(0.5) { 1.0 } else { -1.0 }));
                let to = tile_exit(&tile.corners, p, d);
                let bend = self.rng.range(-0.08, 0.08);
                let fork = (0..=6).map(|s| { let t = s as f64 / 6.0; p + d * to * t + d.perp() * to * bend * m::sin(t * m::PI) }).collect();
                self.made.scar.cracks.push(Crack { path: fork, width: width * 0.8, fade: 0.3 });
            }
            self.made.scar.cracks.push(Crack { path, width, fade: 0.25 });
        }
        self.strata(None);
        let through = self.through();
        let core = &mut self.made.scar.core;
        core.radius = shell;
        core.pit = hole;
        core.lead = if through { 0.2 } else { 0.6 };
        core.powder = 0.35 * force;
        core.ragged = 0.12e-3;
        self.front(Face::Tile(tile), cell.size.length());
        let volume = m::PI * shell * shell * coat * 0.6;
        if self.through() {
            let br = shell * self.rng.range(1.1, 1.5);
            let back = super::Spall {
                radius: br,
                depth: self.cx.thick * 0.45,
                pit: DVec2::new(cal * 0.7, 0.0),
                drift: DVec2::ZERO,
                stretch: DVec2::ZERO,
                scoops: 6,
                bumps: 0.12e-3,
                lip: 0.2e-3,
                skim: None,
                under: Layer::Broken,
            };
            self.back(Face::Spall(back), br * 1.4);
        }
        let fan = self.back_fan(24.0, shell * 0.6, (0.1, 1.2));
        self.chips(fan, Material::Tile, volume, 9, 0.30, 0.7);
        self.crumbs(fan, GrainKind::Crumb, Material::Tile, 34, (0.3e-3, 1.8e-3), 0.0);
        self.grit(fan, Material::Tile, 0.2 * volume * 2300.0, 60);
        self.dust(self.back_fan(70.0, shell * 0.4, (0.5, 1.2)), Material::Tile, volume * 2300.0 * 0.1, 18, 0.010, 0.4);
    }

    /// Wedge `i` comes off the wall as one piece.
    fn shed(&mut self, tile: &TileBreak, i: usize) {
        let f = self.cx.frame;
        let w = tile.wedge(i);
        let c = w.iter().copied().sum::<DVec2>() / w.len() as f64;
        let mut shape = Convex::prism(&crate::geom::hull2(&w.iter().map(|p| *p - c).collect::<Vec<_>>()), 0.5 * tile.thick);
        let (v, shift) = shape.recentre();
        let out = self.rng.range(0.4, 2.2);
        self.made.pieces.push(Piece {
            material: Material::Tile,
            shape,
            pos: f.to_world((c + shift.truncate()).extend(0.5e-3 - 0.5 * tile.thick + shift.z)),
            rot: f.rot(),
            vel: f.dir_to_world((c.normalize_or_zero() * out * 0.35).extend(out)),
            ang: self.rng.unit3() * self.rng.range(0.5, 5.0),
            mass: v * Material::Tile.props().density,
        });
    }
}

/// How far from `p` along `d` the tile ends.
fn tile_exit(corners: &[DVec2; 4], p: DVec2, d: DVec2) -> f64 {
    (0..4)
        .filter_map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let n = -(b - a).perp();
            let s = n.dot(d);
            (s > 1e-9).then(|| (n.dot(a - p) / s).max(1e-4))
        })
        .fold(f64::INFINITY, f64::min)
}
