//! Walls that stand askew to the boxes of air, such as the houses along the side street. They are few, so every way over
//! them is followed by itself: the source mirrored in one after the other, and the ways gone back from the ear.

use super::*;

pub(super) struct Flank {
    a: V3,
    along: V3,
    long: f32,
    n: V3,
    top: f32,
    mat: usize,
}

/// One way over the walls: its length, where it comes from and leaves to, what is left of it, how squarely it meets the last wall.
pub(super) struct Bounced {
    pub path: f32,
    pub from: V3,
    pub leave: V3,
    pub g: [f32; 4],
    pub lean: f32,
    pub walls: Vec<usize>,
}

impl Flank {
    pub fn read(j: &Json, m: &Materials) -> Option<Flank> {
        let flat = |k: &str| <[f32; 2]>::try_from(j.get(k).floats()).ok().map(|p| [p[0], 0.0, p[1]]);
        let (a, b, n) = (flat("a")?, flat("b")?, flat("out")?);
        let d = sub(b, a);
        Some(Flank { a, along: unit(d, [1.0, 0.0, 0.0]), long: len(d), n: unit(n, [0.0, 0.0, 1.0]), top: j.get("top").f32_or(10.0), mat: m.id(j.get("mat").str()) })
    }
    fn off(&self, p: V3) -> f32 {
        dot(sub(p, self.a), self.n)
    }
    /// Keeps a point just behind its face, as the mark of a bullet is, on the open side of it.
    fn before(&self, p: V3) -> V3 {
        let (d, u) = (self.off(p), dot(sub(p, self.a), self.along));
        if (-0.5..0.01).contains(&d) && u > 0.0 && u < self.long { add(p, mul(self.n, 0.01 - d)) } else { p }
    }
    /// Its reveals and sills, in pieces of about four metres.
    pub fn patches(&self, seed: u64) -> Vec<Patch> {
        let (n, up) = ((self.long / 4.0).round().max(1.0), (self.top / 3.5).round().max(1.0));
        let mut r = Rng::new(mix(seed));
        (0..n as usize * up as usize).map(|i| {
            let (u, y) = ((i % n as usize) as f32 + r.uni(), (i / n as usize) as f32 + r.uni());
            let mut at = add(self.a, mul(self.along, u * self.long / n));
            at[1] = y * self.top / up;
            Patch { at, n: self.n, area: self.long * self.top / (n * up) }
        }).collect()
    }
}

impl Outside {
    /// Whether the fronts leave the way from `p` to `q` free.
    pub(super) fn sees(&self, shop: &Room, space: usize, p: V3, q: V3) -> bool {
        self.pockets[space - 1].cover.iter().enumerate().all(|(i, c)| {
            let Some(c) = c else { return true };
            let (x, y) = (p[i / 2] - c.at, q[i / 2] - c.at);
            if x * y >= 0.0 || x.abs().min(y.abs()) < 0.05 {
                return true;
            }
            let at = add(p, mul(sub(q, p), x / (x - y)));
            let (mat, pane) = c.cell(at[c.along], at[1]);
            mat == HOLE || self.broken(shop, pane)
        })
    }

    /// Every way from `src` to `me` over up to `deep` of the walls that stand askew, straight and by the ground.
    pub(super) fn askew(&self, v: &View, h: &Hall, src: V3, me: V3, deep: usize) -> Vec<Bounced> {
        let all = &self.pockets[h.space - 1].flanks;
        let (src, me) = all.iter().fold((src, me), |(p, q), f| (f.before(p), f.before(q)));
        let mut out = Vec::new();
        let mut open: Vec<Vec<usize>> = (0..all.len()).map(|i| vec![i]).collect();
        while let Some(walls) = open.pop() {
            if walls.len() < deep {
                open.extend((0..all.len()).filter(|i| Some(i) != walls.last()).map(|i| walls.iter().copied().chain([i]).collect()));
            }
            for ground in [false, true] {
                let up = |p: V3| [p[0], if ground { 2.0 * h.lo[1] - p[1] } else { p[1] }, p[2]];
                let mut img = vec![up(src)];
                for &i in &walls {
                    let p = img[img.len() - 1];
                    img.push(sub(p, mul(all[i].n, 2.0 * all[i].off(p))));
                }
                let far = img[walls.len()];
                let path = len(sub(far, me)).max(0.12);
                if (path / C) as f64 > FAR {
                    continue;
                }
                let mut g = if ground { v.ground } else { [1.0; 4] };
                let leg = |p: V3, q: V3, g: &mut [f32; 4]| {
                    let [p, q] = [p, q].map(|p| [p[0], h.lo[1] + (p[1] - h.lo[1]).abs(), p[2]]);
                    let o = self.trace(v, h, p, q, [0; 3], 6, 0.0, len(sub(q, p)).max(0.12)).unwrap_or([0.0; 4]);
                    (0..4).for_each(|b| g[b] *= o[b]);
                };
                let mut at = me;
                let whole = walls.iter().enumerate().rev().all(|(k, &i)| {
                    let (f, to) = (&all[i], img[k + 1]);
                    let (d0, d1) = (f.off(at), f.off(to));
                    if d0 <= 0.0 || d1 >= 0.0 {
                        return false;
                    }
                    let hit = add(at, mul(sub(to, at), d0 / (d0 - d1)));
                    let u = dot(sub(hit, f.a), f.along);
                    if u < 0.0 || u > f.long || hit[1].abs() > f.top {
                        return false;
                    }
                    leg(at, hit, &mut g);
                    (0..4).for_each(|b| g[b] *= v.mat[f.mat][b]);
                    at = hit;
                    g.iter().any(|g| *g > v.least)
                });
                if !whole {
                    continue;
                }
                leg(at, src, &mut g);
                let d = sub(at, img[0]);
                let from = unit(sub(far, me), v.s.me.fwd);
                out.push(Bounced { path, from, leave: unit([d[0], if ground { -d[1] } else { d[1] }, d[2]], from), g, lean: dot(from, all[walls[walls.len() - 1]].n).abs(), walls: walls.clone() });
            }
        }
        out
    }
}
