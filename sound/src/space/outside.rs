//! Places outside the shop, heard together with it.
//!
//! A place is a few pockets of air: the street between its two fronts, the passage between its two walls. Each is a
//! box with faces missing where it is open. An upright face is read off the solids cell by cell, so a side street is a
//! hole in it and a broken pane becomes one. Pockets and shop meet at doors: the shop's own panes, and the mouth
//! where one pocket opens into another. A path from one to another goes through a door, round its edge if it must.

use super::*;
use crate::bed::Bed;
use crate::ground::{Ground, GROUNDS};
use crate::json::Json;
use crate::materials::{absorb_at, air_db_per_m};
use crate::voices::GAMMA;

mod carrier;
mod flank;
use carrier::{Carrier, Tail, Tap};
use flank::Flank;

/// Longest path counted outdoors, s: a dozen crossings of a 12 m street.
const FAR: f64 = 0.45;
/// A sound may be this late to the ear as heard, s: 34 m of air, past the ends of a street. Slowed down, it comes no later.
const LATE: f32 = 0.1;
/// Side of a cell of a front, m.
const STEP: f32 = 0.5;
/// A front counts where something stands this near its plane, m. Shop windows lie back and cornices stand out.
const DEEP: f32 = 0.45;
const HOLE: u8 = 255;
/// Share of sound that house fronts, with their reveals, sills and frames, scatter out of the mirror direction.
const SCATTER: [f32; 7] = [0.05, 0.08, 0.13, 0.20, 0.28, 0.35, 0.40];
/// Mirror gain of a hard road or footway.
const GROUND: [f32; 7] = [0.99, 0.985, 0.98, 0.97, 0.95, 0.92, 0.88];
/// Brick lies flush, glass lies back, sills and pilasters stand out: share of the front and depth in units of its relief.
const LAYERS: [(f32, f32); 3] = [(0.5, 0.0), (0.3, 0.45), (0.2, -0.6)];
const PATCHES: usize = 14;
/// Times at which scattered sound enters the tail outdoors. Enough that it hisses rather than rattles.
const ENTRIES: usize = 14;
/// What the town sends back of a shot: metres there and back, dB re 1 m, and whether it had to climb over the roofs.
/// First the houses that close the side street and the two ends of the street, turned a little away; then row behind row,
/// each a ring of fronts that cover 0.3 of the ground they stand on, thinning with the cube of the distance.
const TOWN: [(f32, f32, bool); 12] = [
    (131.0, -52.0, false), (138.0, -49.0, true), (171.0, -53.0, false), (196.0, -51.0, true), (223.0, -55.0, false), (268.0, -52.5, true),
    (322.0, -54.0, true), (391.0, -55.5, true), (468.0, -57.0, true), (575.0, -58.5, true), (704.0, -60.5, true), (866.0, -62.5, true),
];
/// Ring that waits for it: 11 s heard.
const TOWN_RING: usize = 1 << 19;

struct Cover {
    at: f32,
    /// World axis it runs along; the other one is up.
    along: usize,
    from: [f32; 2],
    n: [usize; 2],
    /// Material, or HOLE, and the pane if it is one, numbered as the simulation numbers them.
    cells: Vec<(u8, i32)>,
}

impl Cover {
    fn cell(&self, along: f32, up: f32) -> (u8, i32) {
        // Past what is built the houses go on much as they were.
        let i = ((along - self.from[0]) / STEP).floor() as i64;
        let j = ((up - self.from[1]) / STEP).floor();
        if j >= self.n[1] as f32 {
            return (HOLE, -1);
        }
        self.cells[j.max(0.0) as usize * self.n[0] + i.rem_euclid(self.n[0] as i64) as usize]
    }
}

/// A house front's worth of reveals, sills and doorways, which send sound every way.
struct Patch {
    at: V3,
    n: V3,
    area: f32,
}

struct Pocket {
    lo: V3,
    hi: V3,
    shut: [bool; 6],
    cover: [Option<Cover>; 6],
    relief: f32,
    patches: Vec<Patch>,
    /// Walls past a gap in its sides that do not stand square to it.
    flanks: Vec<Flank>,
    /// Mean loss of its upright faces, holes and all, and its width and height.
    wall: [f32; 7],
    wide: f32,
    high: f32,
    /// Both pairs of sides closed: a yard.
    court: bool,
    area: usize,
}

struct Floor {
    lo: V3,
    hi: V3,
    /// Corners of a top that is not level.
    top: Vec<V3>,
    kind: usize,
}

struct Area {
    room: Room,
    first_pane: usize,
    floors: Vec<Floor>,
}

/// Where one space opens into another. Space 0 is the shop, the pockets follow.
struct Door {
    axis: usize,
    at: f32,
    lo: V3,
    hi: V3,
    /// Pane of the shop, and its mass per area.
    pane: Option<(usize, f32)>,
    sides: [usize; 2],
}

/// Mixes one field into the ears with a gain a band, gliding.
#[derive(Default)]
struct Bus {
    lp: [[f32; 3]; 2],
    g: [[f32; 4]; 2],
}

impl Bus {
    fn add(&mut self, goal: [[f32; 4]; 2], glide: f32, k: &[f32; 3], inp: &[[f32; MAX_BLOCK]; 2], n: usize, out: &mut [[f32; MAX_BLOCK]; 2]) {
        for e in 0..2 {
            let from = self.g[e];
            let to: [f32; 4] = std::array::from_fn(|q| from[q] + (goal[e][q] - from[q]) * glide);
            let z = &mut self.lp[e];
            for i in 0..n {
                let x = inp[e][i];
                for j in 0..3 {
                    z[j] += k[j] * (x - z[j]);
                }
                let f = [z[0], z[1] - z[0], z[2] - z[1], x - z[2]];
                let u = i as f32 / n as f32;
                out[e][i] += (0..4).map(|q| f[q] * (from[q] + (to[q] - from[q]) * u)).sum::<f32>();
            }
            z.iter_mut().filter(|v| v.abs() < 1e-15).for_each(|v| *v = 0.0);
            self.g[e] = to;
        }
    }
}

pub struct Outside {
    areas: Vec<Area>,
    pockets: Vec<Pocket>,
    doors: Vec<Door>,
    /// One for each emitter of the engine.
    carriers: Vec<Carrier>,
    tail: Tail,
    /// The shop's echo as far as it reaches or leaves the street.
    inside: Tail,
    fed: Fed,
    from_shop: Bus,
    from_street: Bus,
    bed: Bed,
    through: Bus,
    town: Town,
    /// 1 with the ear in the shop, 0 outside, gliding.
    pub indoors: f32,
    /// Sound pressure as it is, without the loudness law.
    pub raw: bool,
}

/// What the carriers have added up this block.
struct Fed {
    acc: carrier::Ears,
    out: [[f32; MAX_BLOCK]; 2],
    shop: [f32; MAX_BLOCK],
    street: [f32; MAX_BLOCK],
    town: [[f32; 4]; MAX_BLOCK],
    budget: usize,
}

impl Fed {
    fn new() -> Fed {
        Fed { acc: [[[0.0; 4]; MAX_BLOCK]; 2], out: [[0.0; MAX_BLOCK]; 2], shop: [0.0; MAX_BLOCK], street: [0.0; MAX_BLOCK], town: [[0.0; 4]; MAX_BLOCK], budget: 2 }
    }
}

/// Keeps what goes up out of the street until the town answers.
struct Town {
    ring: Vec<[f32; 4]>,
    /// For the time scale at hand: delay s and gain a band of each answer.
    says: Vec<(f64, [f32; 4])>,
    scale: f32,
    until: f64,
    since: f64,
}

/// One way through a door: where it crosses, how long it is and what is left of the sound.
struct Way {
    q: V3,
    path: f32,
    g: [f32; 4],
}

/// What stays the same while one emitter is placed.
struct View<'a, 'b> {
    s: &'a Now<'b>,
    f: [f32; 4],
    air: [f32; 4],
    mat: Vec<[f32; 4]>,
    ground: [f32; 4],
    shop: [[f32; 4]; 6],
    /// A path that keeps less than this in every band is dropped.
    least: f32,
}

/// The box sound is mirrored in. The ground of a pocket is where it is under the path.
#[derive(Clone, Copy)]
struct Hall {
    space: usize,
    lo: V3,
    hi: V3,
}

impl Hall {
    fn mirror(&self, p: V3, k: [i32; 3]) -> V3 {
        std::array::from_fn(|a| {
            let (size, x) = (self.hi[a] - self.lo[a], p[a] - self.lo[a]);
            self.lo[a] + k[a] as f32 * size + if k[a].rem_euclid(2) == 1 { size - x } else { x }
        })
    }
}

fn flip(d: V3, k: [i32; 3]) -> V3 {
    std::array::from_fn(|a| if k[a].rem_euclid(2) == 1 { -d[a] } else { d[a] })
}

fn apart(p: V3, lo: V3, hi: V3) -> f32 {
    len(std::array::from_fn(|a| (lo[a] - p[a]).max(p[a] - hi[a]).max(0.0)))
}

/// Height of the top of a solid over a point, from its upper corners.
fn top_over(top: &[V3], x: f32, z: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for i in 0..top.len() {
        for j in 0..i {
            for k in 0..j {
                let (a, b, c) = (top[i], top[j], top[k]);
                let d = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
                if d.abs() < 1e-5 {
                    continue;
                }
                let u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / d;
                let v = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / d;
                if u > -1e-3 && v > -1e-3 && u + v < 1.002 {
                    let y = a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]);
                    best = Some(best.map_or(y, |h| h.max(y)));
                }
            }
        }
    }
    best
}

impl Outside {
    /// `muzzles` of the engine's emitters, the first ones, stand for guns.
    pub fn new(seed: u64, emitters: usize, muzzles: usize) -> Outside {
        let mut tail = Tail::new();
        // Lines from 16 to 84 ms: enough of them overlap that the street hisses out instead of ringing.
        for (i, t) in tail.full.iter_mut().enumerate() {
            let jitter = ((i * 13 % 32) as f64 / 32.0 - 0.5) * 0.03;
            *t = 0.016 * 5.2f64.powf(i as f64 / 31.0 + jitter);
        }
        tail.wait = 0.008;
        let carriers = (0..emitters).map(|i| Carrier::new(i < muzzles)).collect();
        Outside { areas: vec![], pockets: vec![], doors: vec![], carriers, tail, inside: Tail::new(), fed: Fed::new(), from_shop: Bus::default(), from_street: Bus::default(), bed: Bed::new(seed), through: Bus::default(), town: Town { ring: vec![[0.0; 4]; TOWN_RING], says: vec![], scale: 0.0, until: f64::MIN, since: 0.0 }, indoors: 1.0, raw: false }
    }

    /// Reads an area's package. Areas are numbered in the order they are opened, and one given again takes its place.
    pub fn open(&mut self, slot: usize, text: &str, shop: &Room, m: &Materials) -> Result<(), String> {
        let j = Json::parse(text)?;
        let s = j.get("sound");
        // A place without `sound` only counts: its things have numbers and sizes, and no air of their own.
        let (lo, hi) = s.get("lo").vec3().zip(s.get("hi").vec3()).unwrap_or(([-1e4; 3], [1.0 - 1e4; 3]));
        if slot > self.areas.len() || (0..3).any(|k| hi[k] - lo[k] < 0.5) {
            return Err("areas are opened in order, each with some air in it".into());
        }
        let room = Room::read(&j, Some((lo, hi)), m)?;
        let mut floors = Vec::new();
        let rows = j.get("solids").arr();
        for (s, b) in rows.iter().zip(&room.solids).filter(|_| rows.len() == room.solids.len()) {
            let Some(kind) = GROUNDS.iter().position(|g| g.look == s.get("look").str()) else { continue };
            let reach: V3 = std::array::from_fn(|k| (0..3).map(|i| b.ax[i][k].abs() * b.h[i]).sum());
            let pos = s.get("pos").vec3().unwrap_or([0.0; 3]);
            let all: Vec<V3> = s.get("points").arr().iter().filter_map(|p| p.vec3()).map(|p| (0..3).fold(pos, |q, i| add(q, mul(b.ax[i], p[i])))).collect();
            let top = all.iter().filter(|p| !all.iter().any(|q| q[1] > p[1] + 1e-3 && (q[0] - p[0]).abs() + (q[2] - p[2]).abs() < 2e-3)).copied().collect();
            floors.push(Floor { lo: sub(b.c, reach), hi: add(b.c, reach), top, kind });
        }
        let area = Area { room, first_pane: 0, floors };
        if slot == self.areas.len() { self.areas.push(area) } else { self.areas[slot] = area }
        let mut n = shop.panes.len();
        for a in &mut self.areas {
            a.first_pane = n;
            n += a.room.panes.len();
        }
        self.pockets.retain(|p| p.area != slot);
        for p in std::iter::once(s).chain(s.get("also").arr()) {
            if let Some(p) = self.pocket(p, slot, s.get("relief").f32_or(0.3), shop, m) {
                self.pockets.push(p);
            }
        }
        self.pockets.sort_by_key(|p| p.area);
        self.meet(shop, m);
        Ok(())
    }

    fn pocket(&self, j: &Json, area: usize, relief: f32, shop: &Room, m: &Materials) -> Option<Pocket> {
        let (lo, hi) = (j.get("lo").vec3()?, j.get("hi").vec3()?);
        let faces = j.get("faces").arr();
        let shut: [bool; 6] = std::array::from_fn(|i| faces.get(i).is_some_and(|f| !f.str().is_empty()));
        let slabs: Vec<(&Slab, i32)> = std::iter::once((shop, 0)).chain(self.areas.iter().map(|a| (&a.room, a.first_pane)))
            .flat_map(|(r, first)| r.solids.iter().map(|s| (s, -1)).chain(r.panes.iter().enumerate().map(move |(i, s)| (s, (first + i) as i32))))
            .collect();
        let mut cover: [Option<Cover>; 6] = Default::default();
        let (mut patches, mut wall, mut count) = (Vec::new(), [0.0f32; 7], 0.0f32);
        for i in [0, 1, 4, 5].into_iter().filter(|&i| shut[i]) {
            let (axis, along) = (i / 2, 2 - i / 2);
            let at = if i % 2 == 0 { lo[axis] } else { hi[axis] };
            // Where a face runs past an open end, look a little further for what goes on there.
            let more = |side: usize| if shut[2 * along + side] || apart_ends(&self.pockets, lo, hi, along, side) { 0.0 } else { 4.0 };
            let from = [lo[along] - more(0), lo[1].max(0.0)];
            let n = [((hi[along] + more(1) - from[0]) / STEP).round().max(1.0) as usize, ((hi[1] - from[1]) / STEP).round().max(1.0) as usize];
            let near: Vec<_> = slabs.iter().filter(|(s, _)| (s.c[axis] - at).abs() - (0..3).map(|k| s.ax[k][axis].abs() * s.h[k]).sum::<f32>() < DEEP).collect();
            let mut cells = Vec::with_capacity(n[0] * n[1]);
            for v in 0..n[1] {
                for u in 0..n[0] {
                    let mut p = [0.0; 3];
                    (p[axis], p[along], p[1]) = (at, from[0] + (u as f32 + 0.5) * STEP, from[1] + (v as f32 + 0.5) * STEP);
                    let hit = near.iter().map(|(s, pane)| (s.distance(p), s.mat, *pane)).filter(|t| t.0 < DEEP).min_by(|a, b| a.0.total_cmp(&b.0));
                    cells.push(hit.map_or((HOLE, -1), |t| (t.1 as u8, t.2)));
                    // A side street gives a little back; the sky gives nothing.
                    let a = hit.map_or([0.7; 7], |t| m.list[t.1].absorb);
                    wall.iter_mut().zip(a).for_each(|(w, a)| *w += a);
                    count += 1.0;
                }
            }
            for (v0, u0) in (0..n[1]).step_by(7).flat_map(|v| (0..n[0]).step_by(8).map(move |u| (v, u))) {
                let full: Vec<(usize, usize)> = (v0..(v0 + 7).min(n[1])).flat_map(|v| (u0..(u0 + 8).min(n[0])).map(move |u| (v, u))).filter(|(v, u)| cells[v * n[0] + u].0 != HOLE).collect();
                if full.is_empty() {
                    continue;
                }
                let mut r = Rng::new(mix((i * 7919 + v0 * 131 + u0) as u64));
                let (v, u) = full[r.next() as usize % full.len()];
                let (mut p, mut way) = ([0.0; 3], [0.0; 3]);
                (p[axis], p[along], p[1]) = (at, from[0] + (u as f32 + r.uni()) * STEP, from[1] + (v as f32 + r.uni()) * STEP);
                way[axis] = if i % 2 == 0 { 1.0 } else { -1.0 };
                patches.push(Patch { at: p, n: way, area: full.len() as f32 * STEP * STEP });
            }
            cover[i] = Some(Cover { at, along, from, n, cells });
        }
        wall.iter_mut().for_each(|w| *w = if count > 0.0 { *w / count } else { 1.0 });
        let flanks: Vec<Flank> = j.get("flanks").arr().iter().filter_map(|f| Flank::read(f, m)).collect();
        flanks.iter().enumerate().for_each(|(i, f)| patches.extend(f.patches(i as u64)));
        let (x, z) = (shut[0] && shut[1], shut[4] && shut[5]);
        let size = sub(hi, lo);
        let wide = if x && !z { size[0] } else if z && !x { size[2] } else { size[0].min(size[2]) };
        Some(Pocket { lo, hi, shut, cover, relief, patches, flanks, wall, wide, high: size[1], court: x && z, area })
    }

    /// Finds where the spaces open into each other.
    fn meet(&mut self, shop: &Room, m: &Materials) {
        self.doors.clear();
        self.inside.size_to(shop);
        self.leap();
        for (i, p) in shop.panes.iter().enumerate() {
            let axis = p.thin_axis_world();
            let reach: V3 = std::array::from_fn(|k| (0..3).map(|i| p.ax[i][k].abs() * p.h[i]).sum());
            for (n, q) in self.pockets.iter().enumerate() {
                let beside = (0..3).all(|k| k == axis || (p.c[k] > q.lo[k] && p.c[k] < q.hi[k]));
                let low = beside && p.c[axis] <= shop.lo[axis] + 0.05 && (q.hi[axis] - p.c[axis]).abs() < 0.6;
                let high = beside && p.c[axis] >= shop.hi[axis] - 0.05 && (q.lo[axis] - p.c[axis]).abs() < 0.6;
                if low || high {
                    let mass = m.list[p.mat].rho * 2.0 * p.h[p.thin_axis()];
                    self.doors.push(Door { axis, at: p.c[axis], lo: sub(p.c, reach), hi: add(p.c, reach), pane: Some((i, mass)), sides: if low { [n + 1, 0] } else { [0, n + 1] } });
                }
            }
        }
        for a in 0..self.pockets.len() {
            for b in 0..self.pockets.len() {
                let (p, q) = (&self.pockets[a], &self.pockets[b]);
                for axis in [0, 2] {
                    let (lo, hi): (V3, V3) = (std::array::from_fn(|k| p.lo[k].max(q.lo[k])), std::array::from_fn(|k| p.hi[k].min(q.hi[k])));
                    let open = (0..3).all(|k| k == axis || hi[k] - lo[k] > 0.3);
                    if a != b && open && (p.hi[axis] - q.lo[axis]).abs() < 0.2 && !(p.shut[2 * axis + 1] && q.shut[2 * axis]) {
                        self.doors.push(Door { axis, at: 0.5 * (p.hi[axis] + q.lo[axis]), lo, hi, pane: None, sides: [a + 1, b + 1] });
                    }
                }
            }
        }
    }

    /// The room has been read again.
    pub fn refit(&mut self, shop: &Room, m: &Materials) {
        self.meet(shop, m);
    }

    /// The space whose air holds `p`, or the nearest one.
    pub fn space_of(&self, shop: &Room, p: V3) -> usize {
        let mut best = (apart(p, shop.lo, shop.hi), 0);
        for (i, q) in self.pockets.iter().enumerate() {
            let d = apart(p, q.lo, q.hi);
            if d < best.0 {
                best = (d, i + 1);
            }
        }
        best.1
    }

    /// A source in the plane of a door is heard from both sides, so it belongs to the ear's.
    fn side(&self, shop: &Room, p: V3, ear: usize) -> usize {
        let at_door = self.doors.iter().any(|d| d.sides.contains(&ear) && apart(p, d.lo, d.hi) < 0.12);
        if at_door { ear } else { self.space_of(shop, p) }
    }

    /// Keeps a sound out of the walls. In the thickness of the shop's front it stays where it is, for `side` to place.
    pub fn hold(&self, shop: &Room, p: V3, pad: f32) -> V3 {
        if self.doors.iter().any(|d| apart(p, d.lo, d.hi) < 0.12) {
            return p;
        }
        self.within(shop, self.space_of(shop, p), p, pad)
    }

    fn within(&self, shop: &Room, space: usize, mut p: V3, pad: f32) -> V3 {
        if space == 0 {
            return shop.clamp_inside(p, pad);
        }
        let q = &self.pockets[space - 1];
        for (i, c) in q.cover.iter().enumerate() {
            let Some(c) = c else { continue };
            let k = i / 2;
            let past = if i % 2 == 0 { c.at + pad - p[k] } else { p[k] - (c.at - pad) };
            let through = self.doors.iter().any(|d| d.sides.contains(&space) && d.axis == k && (d.at - c.at).abs() < 0.5 && past < 0.5 && (0..3).all(|a| a == k || (p[a] > d.lo[a] && p[a] < d.hi[a])));
            if past > 0.0 && (past < 1.0 || through) && (through || c.cell(p[c.along], p[1]).0 != HOLE) {
                p[k] += if i % 2 == 0 { past } else { -past };
            }
        }
        p[1] = p[1].max(self.ground(p).0 + pad);
        p
    }

    /// Height of the ground under a point, and what it is.
    pub fn ground(&self, p: V3) -> (f32, Option<&'static Ground>) {
        let mut best: Option<(f32, usize)> = None;
        for f in self.areas.iter().flat_map(|a| &a.floors) {
            if p[0] < f.lo[0] || p[0] > f.hi[0] || p[2] < f.lo[2] || p[2] > f.hi[2] || f.lo[1] > p[1] + 0.4 {
                continue;
            }
            let y = if f.top.is_empty() { Some(f.hi[1]) } else { top_over(&f.top, p[0], p[2]) };
            if let Some(y) = y.filter(|y| *y < p[1] + 0.4 && best.is_none_or(|b| *y > b.0)) {
                best = Some((y, f.kind));
            }
        }
        best.map_or_else(|| (self.pockets.first().map_or(0.0, |q| q.lo[1]), None), |(y, k)| (y, Some(&GROUNDS[k])))
    }

    pub fn solid_at(&self, p: V3, mat: usize) -> Option<(i32, V3)> {
        // Numbers of their own, clear of the shop's, of its panes at 900 and of the nameless at 1000.
        self.areas.iter().enumerate().find_map(|(k, a)| a.room.solid_at(p, mat).map(|(i, s)| (100_000 * (k as i32 + 1) + i as i32, s.dims())))
    }
    pub fn pane_at(&self, p: V3, mat: usize) -> Option<usize> {
        self.areas.iter().find_map(|a| a.room.solid_at(p, mat).and_then(|(i, _)| i.checked_sub(a.room.solids.len())).map(|i| a.first_pane + i))
    }
    fn owner(&self, pane: usize) -> Option<(usize, usize)> {
        self.areas.iter().enumerate().rev().find(|(_, a)| pane >= a.first_pane).map(|(k, a)| (k, pane - a.first_pane)).filter(|(k, i)| *i < self.areas[*k].room.panes.len())
    }
    pub fn pane(&self, pane: usize) -> Option<&Slab> {
        self.owner(pane).map(|(k, i)| &self.areas[k].room.panes[i])
    }
    /// True if that changed it.
    pub fn set_pane(&mut self, pane: usize, broken: bool) -> bool {
        self.owner(pane).is_some_and(|(k, i)| std::mem::replace(&mut self.areas[k].room.broken[i], broken) != broken)
    }
    pub fn prop(&self, mut i: usize) -> Option<&crate::objects::Known> {
        for a in &self.areas {
            if i < a.room.props.len() {
                return a.room.props.get(i);
            }
            i -= a.room.props.len();
        }
        None
    }
    pub fn mend(&mut self, w: u64) {
        self.areas.iter_mut().for_each(|a| a.room.broken.fill(false));
        (self.town.until, self.town.since) = (f64::MIN, w as f64);
        self.tail.forget(w);
        self.inside.forget(w);
        self.carriers.iter_mut().for_each(|c| c.live = false);
    }
    /// The ear is somewhere else all at once.
    pub fn leap(&mut self) {
        self.carriers.iter_mut().for_each(|c| c.leap());
    }

    /// Follows emitter `i` through this block before the emitter itself takes its input in. True when it is heard, if at
    /// all, by ways that lead outdoors, and the shop has nothing more to say about it.
    pub fn follow(&mut self, i: usize, e: &Emitter, b: &Block, map: &TimeMap, s: &Now, k: &[f32; 3]) -> bool {
        let mut all = std::mem::take(&mut self.carriers);
        let c = &mut all[i];
        c.take(e, b, map, k);
        let done = c.done(b.t);
        if !done {
            if c.fresh() || (self.fed.budget > 0 && c.stale(s)) {
                self.fed.budget -= !c.fresh() as usize;
                let taps = self.taps(c, s);
                c.place(s, taps);
            }
            if c.sound(b, map, s, &mut self.fed.acc, &mut self.fed.out) {
                c.feed(b, map, self.inside.wait, &mut self.fed.shop);
            }
            c.feed_outside(b, map, self.tail.wait, &mut self.fed.street, &mut self.fed.town);
        }
        let shut_out = !c.within || (!c.home && (s.snap || self.indoors < 0.02));
        self.carriers = all;
        shut_out
    }
    /// True once emitter `i` has nothing left to come.
    pub fn done(&mut self, i: usize, t: f64, held: bool) -> bool {
        let c = &mut self.carriers[i];
        let done = c.done(t);
        c.live &= held || !done;
        done
    }

    fn broken(&self, shop: &Room, pane: i32) -> bool {
        let i = pane.max(0) as usize;
        pane >= 0 && shop.broken.get(i).copied().unwrap_or_else(|| self.owner(i).is_some_and(|(k, i)| self.areas[k].room.broken[i]))
    }

    /// Free flight from `p` along `d`. A pane does not stop a bullet, so the way goes on into the next space.
    pub fn flight(&self, shop: &Room, mut p: V3, d: V3) -> f32 {
        let (mut space, mut gone) = (self.space_of(shop, p), 0.0f32);
        for _ in 0..4 {
            let t = if space == 0 { shop.flight(p, d) } else { self.pocket_flight(shop, space, p, d) };
            gone += t;
            let e = add(p, mul(d, t));
            let next = self.doors.iter().filter(|o| o.sides.contains(&space) && d[o.axis].abs() > 1e-3).find_map(|o| {
                let u = (o.at - e[o.axis]) / d[o.axis];
                let c = add(e, mul(d, u));
                let inside = (0..3).all(|k| k == o.axis || (c[k] > o.lo[k] && c[k] < o.hi[k]));
                let onward = if d[o.axis] > 0.0 { o.sides[0] == space } else { o.sides[1] == space };
                (inside && onward && (-0.5..0.8).contains(&u)).then(|| (o.sides[0] + o.sides[1] - space, u.max(0.0) + 0.35 / d[o.axis].abs()))
            });
            let Some((to, step)) = next.filter(|_| gone < 60.0) else { break };
            gone += step;
            p = add(e, mul(d, step));
            space = to;
        }
        gone
    }

    fn pocket_flight(&self, shop: &Room, space: usize, p: V3, d: V3) -> f32 {
        let q = &self.pockets[space - 1];
        let mut best = 70.0f32;
        for (i, c) in q.cover.iter().enumerate() {
            let Some(c) = c else { continue };
            let t = (c.at - p[i / 2]) / d[i / 2];
            if !t.is_finite() || t < 0.0 || t > best || (d[i / 2] > 0.0) != (i % 2 == 1) {
                continue;
            }
            let h = add(p, mul(d, t));
            let (mat, pane) = c.cell(h[c.along], h[1]);
            let door = self.doors.iter().any(|o| o.sides.contains(&space) && o.axis == i / 2 && (o.at - c.at).abs() < 0.5 && (0..3).all(|k| k == o.axis || (h[k] > o.lo[k] && h[k] < o.hi[k])));
            if door || (mat != HOLE && !self.broken(shop, pane)) {
                best = t;
            }
        }
        if d[1] < -1e-3 {
            let g = self.ground(p).0;
            best = best.min(((g - p[1]) / d[1]).max(0.0));
        }
        let far = add(p, mul(d, best.max(0.1)));
        for s in &self.areas[q.area].room.blockers {
            if let Some((t, _)) = s.hit(s.local(p), s.local(far)) {
                best = best.min(t * best.max(0.1));
            }
        }
        best
    }

    /// Whether two sounds may share a place in the mix.
    pub fn together(&self, shop: &Room, a: V3, b: V3) -> bool {
        self.space_of(shop, a) == self.space_of(shop, b)
    }

    /// Energy a source of 1 Pa at 1 m leaves scattered between the fronts, how fast that thins out along the street, 1/m, and its decay time.
    /// Sound that house fronts scatter spreads along a street as heat does along a bar, and leaks into the sky.
    fn canyon(&self, space: usize, f: f32) -> (f32, f32, f32) {
        let Some(p) = self.pockets.get(space - 1) else { return (0.0, 0.0, 1.0) };
        let (w, h) = (p.wide, p.high);
        let wall = absorb_at(&p.wall, f);
        let air = air_db_per_m(f) / 4.343;
        let scatter = absorb_at(&SCATTER, f).min(0.6);
        let upright = 2.0 * h / (2.0 * h + 2.0 * w);
        let turned = upright * (1.0 - (1.0 - scatter).powf(1.0 + 2.0 * h / w));
        if p.court {
            let s = sub(p.hi, p.lo);
            let (floor, sides) = (s[0] * s[2], 2.0 * (s[0] + s[2]) * h);
            let a = floor * 1.03 + sides * wall;
            let volume = floor * h;
            let t = 0.161 * volume / (a + 4.0 * air * volume);
            return (turned * 50.3 / a, 0.0, t);
        }
        let round = 2.0 * (w + h);
        let mean = ((w * 1.03 + 2.0 * h * wall) / round).min(0.95);
        let hop = 4.0 * w * h / round;
        let loss = C * (-(1.0 - mean).ln() / hop + air);
        let spread = hop * C / 3.0;
        let level = C * 4.0 * std::f32::consts::PI / (2.0 * w * h * (spread * loss).sqrt());
        (turned * level, (loss / spread).sqrt(), 0.85 * 13.8 / loss)
    }

    /// The loudness law is applied where a sound starts. Outdoors what comes back is far fainter than that and well apart from it,
    /// so the ear hears it by its own level: this much louder, half of what the law says since a shot has just deafened it.
    fn regained(&self, space: usize) -> f32 {
        if self.raw || space == 0 { 1.0 } else { self.canyon(space, CENTRES[1]).0.clamp(0.01, 1.0).powf(-0.25 * (1.0 - GAMMA)) }
    }

    /// Passes on to the town what the muzzles send up this block, and adds to `fed` what it answers.
    fn answer(&mut self, b: &Block, map: &TimeMap, scale: f32, sent: &[[f32; 4]; MAX_BLOCK], fed: &mut [f32; MAX_BLOCK]) {
        if (self.town.scale / scale - 1.0).abs() > 0.03 && !self.pockets.is_empty() {
            let level = CENTRES.map(|c| self.canyon(1, c / scale).0);
            self.town.scale = scale;
            self.town.says = TOWN.iter().enumerate().map(|(i, &(far, db, over))| {
                let g: [f32; 4] = std::array::from_fn(|q| {
                    let f = CENTRES[q] / scale;
                    let climb = if over { (12.0 + 3.5 * (f / 170.0).log2()).max(6.0) } else { 0.0 };
                    10f32.powf((db - climb - air_db_per_m(f) * far) / 20.0) / level[q].sqrt() * if i % 3 == 1 { -1.0 } else { 1.0 }
                });
                let law = if self.raw { 1.0 } else { g.iter().fold(0.0f32, |a, g| a.max(g.abs())).powf(GAMMA - 1.0) };
                ((far / C) as f64, g.map(|g| g * law))
            }).collect();
        }
        let t = &mut self.town;
        let at = map.w as usize;
        for (j, x) in sent[..b.n].iter().enumerate() {
            t.ring[(at + j) & (TOWN_RING - 1)] = *x;
        }
        if sent[..b.n].iter().flatten().any(|x| x.abs() > 1e-7) {
            t.until = b.end() + 2.6;
            self.bed.hush();
        }
        if b.t > t.until {
            return;
        }
        for (late, g) in &t.says {
            let s = map.span(b, *late);
            if map.w as f64 - s.i0 > (TOWN_RING - 2 * MAX_BLOCK) as f64 {
                break;
            }
            for (i, o) in fed[..b.n].iter_mut().enumerate().skip(carrier::before(t.since, s.i0, s.step, b.n)) {
                let v = &t.ring[(s.i0 + s.step * i as f64) as usize & (TOWN_RING - 1)];
                *o += (0..4).map(|q| v[q] * g[q]).sum::<f32>();
            }
        }
    }

    /// How a door passes sound in the four bands. Whole shop glass follows its mass up to about 30 dB; above that a front leaks
    /// at the coincidence of the glass, round the frames and under the door.
    fn passes(&self, shop: &Room, d: &Door, f: &[f32; 4]) -> [f32; 4] {
        match d.pane {
            Some((i, mass)) if !shop.broken[i] => {
                let t = f.map(|f| (290.0 / (mass * f)).hypot(0.025).min(1.0));
                // The loudness law, applied at the source, has to count the glass as part of it, or a shot behind a pane is fainter than a step before it.
                let law = if self.raw { 1.0 } else { (t.iter().map(|t| t * t).sum::<f32>() / 4.0).sqrt().powf(GAMMA - 1.0) };
                t.map(|t| (t * law).min(1.0))
            }
            _ => [1.0; 4],
        }
    }

    /// Part of the field on the far side of the doors between `ear`'s space and `there` that reaches `ear`, as energy:
    /// the share of all directions in which it sees them.
    fn seen(&self, shop: &Room, ear: V3, here: usize, there: usize, f: &[f32; 4], only_open: bool) -> [f32; 4] {
        let mut g = [0.0f32; 4];
        for d in self.doors.iter().filter(|d| d.sides.contains(&here) && d.sides.contains(&there)) {
            if only_open && d.pane.is_some_and(|(i, _)| !shop.broken[i]) {
                continue;
            }
            let (area, r, cos) = facing(d, ear);
            let x = area * cos / (2.0 * std::f32::consts::PI * r * r);
            let t = self.passes(shop, d, f);
            for b in 0..4 {
                g[b] += t[b] * t[b] * 0.5 * x / (1.0 + x);
            }
        }
        g.map(|g| g.min(0.5))
    }

    /// Open area of the doors between two spaces, weighted by what they pass.
    fn gap(&self, shop: &Room, a: usize, b: usize, f: &[f32; 4], only_open: bool) -> [f32; 4] {
        let mut g = [0.0f32; 4];
        for d in self.doors.iter().filter(|d| d.sides.contains(&a) && d.sides.contains(&b)) {
            if only_open && d.pane.is_some_and(|(i, _)| !shop.broken[i]) {
                continue;
            }
            let t = self.passes(shop, d, f);
            (0..4).for_each(|q| g[q] += t[q] * t[q] * spread(d));
        }
        g
    }

    fn joined(&self, a: usize, b: usize) -> bool {
        self.doors.iter().any(|d| d.sides.contains(&a) && d.sides.contains(&b))
    }

    /// The best ways from `a` to `b` through the doors between two spaces, strongest first.
    fn ways(&self, v: &View, a: V3, b: V3, from: usize, to: usize, most: usize) -> Vec<Way> {
        let straight = len(sub(b, a));
        let mut out: Vec<Way> = Vec::new();
        for d in self.doors.iter().filter(|d| d.sides.contains(&from) && d.sides.contains(&to)) {
            let (x, y) = (a[d.axis] - d.at, b[d.axis] - d.at);
            // `from` has to lie on its own side, or this is a mirror image nobody can see.
            if x * y >= 0.0 || (x < 0.0) != (d.sides[0] == from) {
                continue;
            }
            let c = add(a, mul(sub(b, a), x / (x - y)));
            let mut q = c;
            let mut clear = f32::MAX;
            for k in (0..3).filter(|&k| k != d.axis) {
                q[k] = c[k].clamp(d.lo[k], d.hi[k]);
                clear = clear.min((c[k] - d.lo[k]).min(d.hi[k] - c[k]));
            }
            let (r1, r2) = (len(sub(q, a)).max(0.05), len(sub(b, q)).max(0.05));
            let path = (r1 + r2).max(0.12);
            let rho = r1 * r2 / (r1 + r2);
            let pass = self.passes(v.s.room, d, &v.f);
            let g = std::array::from_fn(|i| {
                let wave = C / v.f[i];
                // Round the edge as behind a screen; well inside the opening as if there were no wall.
                let edge = if clear < 0.0 { 1.0 / (3.0 + 40.0 * (path - straight).max(0.0) / wave).sqrt() } else { 1.0 - 0.423 * (-2.2 * (clear * clear / (rho * wave)).sqrt()).exp() };
                edge.min(spread(d) / (wave * rho)).min(1.0) * pass[i]
            });
            out.push(Way { q, path, g });
        }
        out.sort_by(|a, b| (b.g[1] / b.path).total_cmp(&(a.g[1] / a.path)));
        out.truncate(most);
        for b in 0..4 {
            // Two openings side by side pass no more than one that has no frame between them.
            let sum: f32 = out.iter().map(|w| w.g[b]).sum();
            if sum > 1.0 {
                out.iter_mut().for_each(|w| w.g[b] /= sum);
            }
        }
        out
    }

    fn hall(&self, shop: &Room, space: usize, a: V3, b: V3) -> Hall {
        if space == 0 {
            return Hall { space, lo: shop.lo, hi: shop.hi };
        }
        let q = &self.pockets[space - 1];
        let (ha, hb) = ((a[1] - self.ground(a).0).max(0.0), (b[1] - self.ground(b).0).max(0.0));
        let mid = add(a, mul(sub(b, a), (ha + 0.01) / (ha + hb + 0.02)));
        let mut lo = q.lo;
        lo[1] = self.ground([mid[0], mid[1].min(a[1]).min(b[1]) + 0.05, mid[2]]).0.min(a[1]).min(b[1]);
        Hall { space, lo, hi: q.hi }
    }

    /// Which mirror images a space can make.
    fn orders(&self, space: usize, deep: i32, flutter: i32) -> Vec<[i32; 3]> {
        let shut = if space == 0 { [true; 6] } else { self.pockets[space - 1].shut };
        let most = if space == 0 { deep } else { flutter.max(deep) };
        let span = |a: usize| match (shut[2 * a], shut[2 * a + 1]) {
            (true, true) => -most..=most,
            (true, false) => -1..=0,
            (false, true) => 0..=1,
            _ => 0..=0,
        };
        let mut out = Vec::new();
        for x in span(0) {
            for y in span(1) {
                for z in span(2) {
                    let n = x.abs() + y.abs() + z.abs();
                    let flutter = space > 0 && n <= flutter + 1 && (x == 0 || z == 0) && y.abs() <= 1;
                    if n > 0 && (n <= deep || flutter) {
                        out.push([x, y, z]);
                    }
                }
            }
        }
        out
    }

    /// Gain of one face at a point, averaged over the patch of it that sound of each band needs to be mirrored.
    fn face(&self, v: &View, space: usize, i: usize, p: V3, radius: &[f32; 4], pass: bool) -> [f32; 4] {
        if space == 0 {
            return if pass { [0.0; 4] } else { v.shop[i] };
        }
        let Some(c) = &self.pockets[space - 1].cover[i] else {
            return if pass { [1.0; 4] } else if i == 2 { v.ground } else { [0.0; 4] };
        };
        const SPOTS: [(f32, f32); 9] = [(0.0, 0.0), (0.45, 0.0), (-0.45, 0.0), (0.0, 0.45), (0.0, -0.45), (0.65, 0.65), (-0.65, 0.65), (0.65, -0.65), (-0.65, -0.65)];
        std::array::from_fn(|b| {
            let sum: f32 = SPOTS.iter().map(|s| {
                let (mat, pane) = c.cell(p[c.along] + s.0 * radius[b], (p[1] + s.1 * radius[b]).max(0.0));
                let hole = mat == HOLE || self.broken(v.s.room, pane);
                if pass { hole as u8 as f32 } else if hole { 0.0 } else { v.mat[mat as usize][b] }
            }).sum();
            (sum / 9.0).max(if pass { 0.03 } else { 0.0 })
        })
    }

    /// Follows the unfolded line from `a` to the image `img` of a point and gathers what every wall leaves of it.
    /// `gate` is the face it came in by. `before` and `whole` are the path before `a` and all of it.
    #[allow(clippy::too_many_arguments)]
    fn trace(&self, v: &View, h: &Hall, a: V3, img: V3, k: [i32; 3], gate: usize, before: f32, whole: f32) -> Option<[f32; 4]> {
        let mut hits: Vec<(f32, usize, i32, bool)> = Vec::new();
        for x in 0..3 {
            let size = h.hi[x] - h.lo[x];
            let (p, q) = (a[x] - h.lo[x], img[x] - h.lo[x]);
            let mut found = 0;
            if (q - p).abs() > 1e-6 {
                let up = q > p;
                let mut j = if up { (p / size).floor() as i32 + 1 } else { (p / size).ceil() as i32 - 1 };
                while hits.len() < 24 && if up { j as f32 * size < q } else { j as f32 * size > q } {
                    let bounce = if k[x] > 0 { (1..=k[x]).contains(&j) } else { (k[x] + 1..=0).contains(&j) };
                    found += bounce as i32;
                    // Far out on either side there are no more of its faces.
                    if (k[x].min(0)..=k[x].max(0) + 1).contains(&j) {
                        hits.push(((j as f32 * size - p) / (q - p), x, j, bounce));
                    }
                    j += if up { 1 } else { -1 };
                }
            }
            if found != k[x].abs() {
                return None;
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let order: i32 = k.iter().map(|k| k.abs()).sum();
        let mut done = [0i32; 3];
        let fold = |t: f32, done: &[i32; 3]| -> V3 {
            std::array::from_fn(|x| {
                let size = h.hi[x] - h.lo[x];
                let u = a[x] - h.lo[x] + (img[x] - a[x]) * t;
                let n = done[x];
                h.lo[x] + match (k[x] > 0, n % 2) {
                    (true, 0) => u - n as f32 * size,
                    (true, _) => (n + 1) as f32 * size - u,
                    (false, 0) => u + n as f32 * size,
                    (false, _) => -u - (n - 1) as f32 * size,
                }
            })
        };
        let here = len(sub(img, a));
        let mut g = [1.0f32; 4];
        let mut last = a;
        let block = |p: V3, q: V3, g: &mut [f32; 4]| {
            let room = if h.space == 0 { v.s.room } else { &self.areas[self.pockets[h.space - 1].area].room };
            let o = room.obstruct(p, q, &v.f, v.s.mats, None);
            (0..4).for_each(|b| g[b] *= o[b]);
        };
        for (t, x, j, bounce) in hits {
            let face = 2 * x + j.rem_euclid(2) as usize;
            if !bounce && face == gate {
                continue;
            }
            let p = fold(t, &done);
            let d = before + t * here;
            let radius = v.f.map(|f| 0.7 * (C / f * d * (whole - d).max(0.0) / whole).sqrt());
            let w = self.face(v, h.space, face, p, &radius, !bounce);
            (0..4).for_each(|b| g[b] *= w[b]);
            if g.iter().all(|g| *g < v.least) {
                return None;
            }
            if bounce {
                if order <= 2 {
                    block(last, p, &mut g);
                }
                last = p;
                done[x] += 1;
            }
        }
        if order <= 2 {
            block(last, fold(1.0, &done), &mut g);
        }
        Some(g)
    }

    /// Arrivals for an emitter when it or the ear is outside. In the shop with the ear there too, the shop answers as ever.
    fn taps(&self, e: &mut Carrier, s: &Now) -> Option<Vec<Tap>> {
        let f: [f32; 4] = CENTRES.map(|c| c / s.scale);
        let here = self.space_of(s.room, s.me.pos);
        let there = self.side(s.room, e.pos, here);
        let me = self.within(s.room, here, s.me.pos, 0.05);
        let src = self.within(s.room, there, e.pos, 0.01);
        let early = if here > 0 && here == there { self.patches_of(s.room, here, src, me, &f) } else { vec![] };
        self.sends(e, s, &f, (here, me), (there, src), &early[..early.len().min(PATCHES)]);
        e.scatter = scatter(&early, len(sub(src, me)), e.pos);
        (e.within, e.home) = (there == 0, here == 0);
        if here == 0 && there == 0 {
            return None;
        }
        // A shot is followed through every return of the street; a step or a case is lost in the bed after the first few.
        let muzzle = e.bore;
        let (deep, flutter) = if muzzle.is_some() { (3, 8) } else { (2, 3) };
        let v = View {
            s,
            f,
            air: f.map(|f| air_db_per_m(f) * 0.115_13),
            mat: s.mats.list.iter().map(|m| f.map(|f| (1.0 - absorb_at(&m.absorb, f) - absorb_at(&SCATTER, f)).max(0.02).sqrt())).collect(),
            ground: f.map(|f| absorb_at(&GROUND, f).min(0.99)),
            shop: std::array::from_fn(|i| f.map(|f| ((1.0 - s.room.absorption(i, f)).max(0.0) * (1.0 - s.room.scattering(i, f))).sqrt())),
            least: if muzzle.is_some() { 1e-4 } else { 3e-3 },
        };
        // From the shop into the passage the way leads over the street.
        let relay = if here == there || self.joined(here, there) { None } else {
            (1..=self.pockets.len()).filter(|&x| self.joined(there, x)).find_map(|x| {
                let d = self.doors.iter().find(|d| d.sides.contains(&x) && d.sides.contains(&here))?;
                let mut q: V3 = std::array::from_fn(|k| if k == d.axis { d.at } else { src[k].clamp(d.lo[k], d.hi[k]) });
                q[d.axis] += if d.sides[0] == x { -0.02 } else { 0.02 };
                Some((x, q))
            })
        };
        let (near, ear) = relay.unwrap_or((here, me));
        let extra = len(sub(ear, me));
        let round = if extra > 0.0 { v.f.map(|f| 1.0 / (3.0 + 40.0 * 0.5 * f / C).sqrt()) } else { [1.0; 4] };
        let last = unit(sub(ear, me), s.me.fwd);

        let regained = if here == there { self.regained(here) } else { 1.0 };
        let mut out: Vec<Tap> = Vec::with_capacity(100);
        let mut shift = 0.0f32;
        let mut straight = 1.0f32;
        let mut push = |path: f32, dir: V3, leave: V3, mut g: [f32; 4], out: &mut Vec<Tap>| {
            let r = (path + extra).max(0.12);
            if out.is_empty() {
                straight = r;
                shift = (r / C - LATE * s.scale).max(0.0);
            }
            let delay = (r / C - shift).max(0.0) as f64;
            for b in 0..4 {
                g[b] *= (-v.air[b] * r).exp() / r * round[b];
            }
            // What comes within some milliseconds of the sound itself is one with it.
            let apart = ((r - straight) / C / 0.03).min(1.0);
            g = g.map(|g| g * regained.powf(apart));
            let (mut lobe, mut plain) = (0, 1.0);
            if let Some(a) = muzzle {
                for b in 0..4 {
                    let (l, k) = beam(a.gun, dot(a.dir, leave), v.f[b]);
                    g[b] *= k;
                    lobe = l;
                }
                plain = PLAIN[lobe][1];
            }
            let (lag, h) = head(&s.me, if extra > 0.0 { last } else { dir });
            let gain = [0, 1].map(|e| [0, 1, 2, 3].map(|b| g[b] * h[e][b]));
            let peak = gain.iter().flatten().fold(0.0f32, |a, b| a.max(*b)) * plain;
            if out.is_empty() || (delay < FAR - 0.01 && peak * straight > 2e-3) {
                out.push(Tap { delay, lag, gain, lobe });
            }
        };
        // A front with windows and sills is several mirrors at slightly different depths.
        let layers = |space: usize, k: [i32; 3], d: V3| -> Vec<(f32, f32)> {
            let n = (k[0].abs() + k[2].abs()) as f32;
            if space == 0 || n == 0.0 {
                return vec![(1.0, 0.0)];
            }
            let relief = self.pockets[space - 1].relief;
            let lean = if k[0] != 0 { d[0].abs() } else { d[2].abs() };
            let mut r = Rng::new(mix((k[0] + 40) as u64 * 1009 + (k[2] + 40) as u64 + 77 * space as u64));
            LAYERS.iter().map(|l| (l.0, 2.0 * l.1 * relief * lean * n.sqrt() * r.range(0.75, 1.3))).collect()
        };

        if here == there {
            let h = self.hall(s.room, here, src, me);
            let r = len(sub(src, me)).max(0.12);
            let g = self.trace(&v, &h, me, src, [0; 3], 6, 0.0, r).unwrap_or([0.0; 4]);
            push(r, unit(sub(src, me), s.me.fwd), unit(sub(me, src), [1.0, 0.0, 0.0]), g, &mut out);
            for k in self.orders(here, deep, flutter) {
                let img = h.mirror(src, k);
                let (to, r) = (sub(img, me), len(sub(img, me)).max(0.12));
                if (r / C) as f64 > FAR + 0.2 {
                    continue;
                }
                let Some(g) = self.trace(&v, &h, me, img, k, 6, 0.0, r) else { continue };
                let dir = unit(to, s.me.fwd);
                for (share, more) in layers(here, k, dir) {
                    push(r + more, dir, flip(mul(dir, -1.0), k), g.map(|g| g * share), &mut out);
                }
            }
            for w in self.askew(&v, &h, src, me, if muzzle.is_some() { 4 } else { 2 }) {
                let mut r = Rng::new(mix(w.walls.iter().fold(5, |h, i| h * 9 + *i as u64)));
                for (share, deep) in LAYERS {
                    let more = 2.0 * deep * self.pockets[here - 1].relief * w.lean * (w.walls.len() as f32).sqrt() * r.range(0.75, 1.3);
                    push(w.path + more, w.from, w.leave, w.g.map(|g| g * share), &mut out);
                }
            }
            for (i, r, g) in early.into_iter().take(PATCHES) {
                let p = &self.pockets[here - 1].patches[i];
                push(r, unit(sub(p.at, me), s.me.fwd), unit(sub(p.at, src), [1.0, 0.0, 0.0]), g.map(|g| g.sqrt() * r), &mut out);
            }
        } else {
            let (a, b) = (self.hall(s.room, there, src, src), self.hall(s.room, near, ear, ear));
            let gate = |h: &Hall, q: V3| (0..3).flat_map(|k| [(2 * k, (q[k] - h.lo[k]).abs()), (2 * k + 1, (q[k] - h.hi[k]).abs())]).filter(|t| t.0 != 2 && t.0 != 3).min_by(|x, y| x.1.total_cmp(&y.1)).unwrap().0;
            for w in self.ways(&v, src, ear, there, near, 3) {
                let (r1, r2) = (len(sub(src, w.q)), len(sub(ear, w.q)));
                let g1 = self.trace(&v, &a, w.q, src, [0; 3], gate(&a, w.q), r2, r1 + r2).unwrap_or([0.0; 4]);
                let g2 = self.trace(&v, &b, w.q, ear, [0; 3], gate(&b, w.q), r1, r1 + r2).unwrap_or([0.0; 4]);
                push(w.path, unit(sub(w.q, ear), s.me.fwd), unit(sub(w.q, src), [1.0, 0.0, 0.0]), std::array::from_fn(|i| w.g[i] * g1[i] * g2[i]), &mut out);
            }
            if out.is_empty() {
                push(len(sub(src, ear)), unit(sub(src, ear), s.me.fwd), unit(sub(ear, src), [1.0, 0.0, 0.0]), [1e-3, 1e-4, 1e-5, 1e-6], &mut out);
            }
            // The space the sound is made in answers, and is heard through the door.
            for k in self.orders(there, 2, flutter) {
                let img = a.mirror(src, k);
                for w in self.ways(&v, img, ear, there, near, 2) {
                    let r2 = len(sub(ear, w.q));
                    if (w.path / C) as f64 > FAR + 0.2 {
                        continue;
                    }
                    let Some(g) = self.trace(&v, &a, w.q, img, k, gate(&a, w.q), r2, w.path) else { continue };
                    let way = unit(sub(w.q, img), [1.0, 0.0, 0.0]);
                    for (share, more) in layers(there, k, way) {
                        push(w.path + more, unit(sub(w.q, ear), s.me.fwd), flip(way, k), std::array::from_fn(|i| w.g[i] * g[i] * share), &mut out);
                    }
                }
            }
            // What comes through the door is answered by the space the ear is in.
            for k in self.orders(near, 2, flutter) {
                let img = b.mirror(ear, k);
                for w in self.ways(&v, src, img, there, near, 2) {
                    let r1 = len(sub(src, w.q));
                    if (w.path / C) as f64 > FAR + 0.2 {
                        continue;
                    }
                    let Some(g) = self.trace(&v, &b, w.q, img, k, gate(&b, w.q), r1, w.path) else { continue };
                    let way = unit(sub(w.q, img), s.me.fwd);
                    for (share, more) in layers(near, k, way) {
                        push(w.path + more, flip(way, k), unit(sub(w.q, src), [1.0, 0.0, 0.0]), std::array::from_fn(|i| w.g[i] * g[i] * share), &mut out);
                    }
                }
            }
        }
        let keep = if muzzle.is_some() { 60 } else { 18 };
        if out.len() > keep {
            let plain = |t: &Tap| if muzzle.is_some() { PLAIN[t.lobe] } else { [1.0; 4] };
            let size = |t: &Tap| (0..4).map(|b| (t.gain[0][b].powi(2) + t.gain[1][b].powi(2)) * plain(t)[b].powi(2)).sum::<f32>();
            out[1..].sort_by(|a, b| size(b).total_cmp(&size(a)));
            out.truncate(keep);
        }
        Some(out)
    }

    /// What reveals, sills and doorways send from `src` to `me`, by Lambert's law: patch, path and energy in the four bands.
    fn patches_of(&self, shop: &Room, space: usize, src: V3, me: V3, f: &[f32; 4]) -> Vec<(usize, f32, [f32; 4])> {
        let p = &self.pockets[space - 1];
        let share = f.map(|f| absorb_at(&SCATTER, f).min(0.6));
        let mut out: Vec<(usize, f32, [f32; 4])> = p.patches.iter().enumerate().filter_map(|(i, q)| {
            let (a, b) = (sub(src, q.at), sub(me, q.at));
            let (r1, r2) = (len(a).max(2.0), len(b).max(2.0));
            let (c1, c2) = (dot(a, q.n) / r1, dot(b, q.n) / r2);
            let e = q.area * c1 * c2 / (std::f32::consts::PI * r1 * r1 * r2 * r2);
            (c1 > 0.0 && c2 > 0.0 && self.sees(shop, space, src, q.at) && self.sees(shop, space, q.at, me)).then(|| (i, r1 + r2, share.map(|s| s * e)))
        }).collect();
        out.sort_by(|a, b| b.2[1].total_cmp(&a.2[1]));
        out
    }

    /// How much of an emitter goes into each of the two tails: the shop's, and the one outdoors.
    fn sends(&self, e: &mut Carrier, s: &Now, f: &[f32; 4], (here, me): (usize, V3), (there, src): (usize, V3), early: &[(usize, f32, [f32; 4])]) {
        let shop = s.room;
        let absorbs = |t60: f32| 0.161 * shop.volume / t60;
        // The outdoor tail as it stands in the street, or at the shop's front when the ear is inside.
        let ear = if here > 0 { me } else { self.doors.iter().filter(|d| d.sides.contains(&0)).map(|d| mul(add(d.lo, d.hi), 0.5)).min_by(|a, b| len(sub(*a, me)).total_cmp(&len(sub(*b, me)))).unwrap_or(me) };
        let near = if here > 0 { here } else { 1 };
        let lobes = f.map(|f| e.bore.map_or([1.0, 0.0, 0.0], |a| all_round(a.gun, f)));
        let shared = |g: [f32; 4]| std::array::from_fn(|q| std::array::from_fn(|b| g[b] * lobes[b][q]));
        let gone = len(sub(src, ear));
        let regained = self.regained(near);
        let part = |d: &Door, p: V3| {
            let (area, r, cos) = facing(d, p);
            let x = area * cos / (2.0 * std::f32::consts::PI * r * r);
            0.5 * x / (1.0 + x)
        };
        let out: [f32; 4] = std::array::from_fn(|b| {
            let (level, thins, _) = self.canyon(near, f[b]);
            let whole = if there == 0 {
                let away: f32 = self.doors.iter().filter(|d| d.sides.contains(&0)).map(|d| {
                    let t = self.passes(shop, d, f)[b];
                    t * t * (part(d, src) + spread(d) / absorbs(shop.rt60(f[b])))
                }).sum();
                away.min(0.5) * level * (-thins * gone).exp() * if self.joined(0, near) { 1.0 } else { 0.1 }
            } else if there == near {
                level * (-thins * gone).exp()
            } else {
                // Two pockets with a mouth between them: what the one holds and what goes straight into the other.
                let (own, own_thins, _) = self.canyon(there, f[b]);
                self.doors.iter().filter(|d| d.sides.contains(&there) && d.sides.contains(&near)).map(|d| {
                    let q = mul(add(d.lo, d.hi), 0.5);
                    own * (-own_thins * len(sub(src, q))).exp() * 2.0 * part(d, ear) + part(d, src) * level * (-thins * len(sub(q, ear))).exp()
                }).sum()
            };
            let had: f32 = early.iter().map(|p| p.2[b]).sum();
            let want = (whole - had).max(0.4 * whole);
            regained * (want * 13.8 * self.tail.total() / self.canyon(1, f[b]).2).sqrt()
        });
        e.send_out = shared(out);
        if here == 0 && there == 0 {
            return;
        }
        let inside: [f32; 4] = std::array::from_fn(|b| {
            let t60 = shop.rt60(f[b]);
            let share = if there == 0 { 1.0 } else {
                self.doors.iter().filter(|d| d.sides.contains(&0)).map(|d| { let t = self.passes(shop, d, f)[b]; t * t * part(d, src) }).sum::<f32>() * if self.joined(0, there) { 1.0 } else { 0.1 }
            };
            (312.0 * t60 / shop.volume * share * 13.8 * self.inside.total() / t60).sqrt()
        });
        e.send = shared(inside);
    }

    /// All that is heard by ways outdoors, both tails and the bed, each through whatever lies between it and the ear.
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, b: &Block, map: &TimeMap, s: &Now, k: &[f32; 3], tone: bool, out: &mut [[f32; MAX_BLOCK]; 2]) {
        let (shop, me, scale, sr) = (s.room, &s.me, s.scale, s.sr);
        let fed = std::mem::replace(&mut self.fed, Fed::new());
        for e in 0..2 {
            (0..b.n).for_each(|i| out[e][i] += fed.out[e][i] + fed.acc[e][i].iter().sum::<f32>());
        }
        let (send, sent) = (&fed.shop, &fed.town);
        let f = CENTRES.map(|c| c / scale);
        let here = self.space_of(shop, me.pos);
        let glide = if s.snap { 1.0 } else { 1.0 - (-(b.n as f32) / (0.05 * sr)).exp() };
        self.indoors += (if here == 0 { 1.0 } else { 0.0 } - self.indoors) * glide;
        // Seen through a door a field comes from there; around the ear it comes from everywhere.
        let toward = |g: [f32; 4]| {
            let mid = self.doors.iter().filter(|d| d.sides.contains(&0)).fold(([0.0f32; 3], 0.0f32), |(p, n), d| (add(p, mul(add(d.lo, d.hi), 0.5)), n + 1.0));
            let side = if mid.1 > 0.0 { dot(unit(sub(mul(mid.0, 1.0 / mid.1), me.pos), me.fwd), me.right) } else { 0.0 };
            [g.map(|g| (g * (1.0 - 0.6 * side)).sqrt()), g.map(|g| (g * (1.0 + 0.6 * side)).sqrt())]
        };
        let (from_shop, from_street, from_bed) = if here == 0 {
            let open = |only: bool| {
                let (seen, gap) = (self.seen(shop, me.pos, 0, 1, &f, only), self.gap(shop, 0, 1, &f, only));
                std::array::from_fn(|q| seen[q] + gap[q] * shop.rt60(f[q]) / (0.161 * shop.volume))
            };
            // The shop's own tone already holds the street as it comes through whole glass.
            ([[1.0; 4]; 2], toward(open(false)), toward(open(true)))
        } else {
            let g = if self.joined(0, here) { self.seen(shop, me.pos, here, 0, &f, false) } else {
                // Round the corner: out through the shop's front, then in at the mouth.
                let mouth = self.doors.iter().find(|d| d.sides.contains(&here)).map_or(me.pos, |d| mul(add(d.lo, d.hi), 0.5));
                let (a, b) = (self.seen(shop, mouth, 1, 0, &f, false), self.seen(shop, me.pos, here, 1, &f, false));
                std::array::from_fn(|q| 2.0 * a[q] * b[q])
            };
            // Off the street the town comes over the roofs and in at the mouth.
            let town = if here == 1 { [1.0; 4] } else { self.seen(shop, me.pos, here, 1, &f, false).map(|g| (0.35 + 1.3 * g).sqrt()) };
            (toward(g), [[1.0; 4]; 2], [town; 2])
        };
        let mut x = [[0.0f32; MAX_BLOCK]; 2];
        self.inside.run(b, map, &|f| shop.rt60(f), scale, k, send, sr, &mut x);
        self.from_shop.add(from_shop, glide, k, &x, b.n, out);
        let mut fed = fed.street;
        self.answer(b, map, scale, sent, &mut fed);
        if tone && !self.raw {
            let (mut x, mut air) = ([[0.0f32; MAX_BLOCK]; 2], [0.0f32; MAX_BLOCK]);
            self.bed.run(b, me, &mut x, &mut air);
            self.through.add(from_bed, glide, k, &x, b.n, out);
            // A bird over the roofs is answered by the whole street.
            fed.iter_mut().zip(air).for_each(|(o, x)| *o += 0.8 * x);
        }
        let mut tail = std::mem::replace(&mut self.tail, Tail::hollow());
        let mut x = [[0.0f32; MAX_BLOCK]; 2];
        // Heard moment by moment by its own level it dies away more slowly.
        let slow = if self.raw { 1.0 } else { 1.0 / GAMMA };
        tail.run(b, map, &|f| self.canyon(1, f).2 * slow, scale, k, &fed, sr, &mut x);
        self.tail = tail;
        self.from_street.add(from_street, glide, k, &x, b.n, out);
    }
}

/// Area a door passes sound by, its distance from `p`, and the cosine it is seen at.
fn facing(d: &Door, p: V3) -> (f32, f32, f32) {
    let q: V3 = std::array::from_fn(|k| p[k].clamp(d.lo[k], d.hi[k]));
    let mid = mul(add(q, mul(add(d.lo, d.hi), 0.5)), 0.5);
    let r = len(sub(mid, p)).max(0.1);
    (spread(d), r, ((mid[d.axis] - p[d.axis]).abs() / r).max(0.08))
}

/// Shares the scattered sound out over a few of the ways it takes, in step with what each carries.
fn scatter(ways: &[(usize, f32, [f32; 4])], straight: f32, at: V3) -> Vec<(f64, f32)> {
    let mut r = Rng::new(mix(at.iter().fold(7, |h, x| h * 31 + (x * 2.0).round() as i64 as u64)));
    let mut list: Vec<(f32, f32)> = ways.iter().map(|w| ((w.1 - straight).max(0.0) / C, w.2[1])).collect();
    if list.is_empty() {
        list = (0..ENTRIES).map(|i| (0.004 * i as f32, 1.0)).collect();
    }
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    let sum: f32 = list.iter().map(|l| l.1).sum::<f32>().max(1e-12);
    (0..ENTRIES).map(|i| {
        let mut left = (i as f32 + r.uni()) / ENTRIES as f32 * sum;
        let t = list.iter().find(|l| { left -= l.1; left <= 0.0 }).unwrap_or(&list[list.len() - 1]).0;
        // A front four metres wide smears what it sends over some milliseconds.
        ((t + r.range(0.0, 0.012)) as f64, (1.0 / ENTRIES as f32).sqrt() * if r.uni() < 0.5 { -1.0 } else { 1.0 })
    }).collect()
}

fn spread(d: &Door) -> f32 {
    (0..3).filter(|&k| k != d.axis).map(|k| d.hi[k] - d.lo[k]).product()
}

/// Whether a pocket's end opens into another pocket instead of going on.
fn apart_ends(all: &[Pocket], lo: V3, hi: V3, along: usize, side: usize) -> bool {
    all.iter().any(|p| (0..3).all(|k| k == along || (p.lo[k] < hi[k] && p.hi[k] > lo[k])) && if side == 0 { (p.hi[along] - lo[along]).abs() < 0.2 } else { (p.lo[along] - hi[along]).abs() < 0.2 })
}
