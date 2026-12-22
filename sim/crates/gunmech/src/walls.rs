//! Ramps, chambers and bolt faces as lines of corners that the round parts of a cartridge slide on.

use crate::cart::{p2, radius, spot, Cart};
use crate::events::{Hit, Hits};
use crate::magazine::{hull, Column};
use crate::spec::Cartridge;
use glam::DVec2;

/// A round feature of a cartridge: distance from the head, height over the axis, radius.
pub(crate) type Ball = (f64, f64, f64);

/// How a wall moves with the one coordinate that carries it.
#[derive(Clone, Copy)]
pub(crate) struct Ride {
    pub v: f64,
    pub inv: f64,
    /// Velocity per unit of the coordinate at `about`, and the turn that goes with it.
    pub along: DVec2,
    pub turn: f64,
    pub about: DVec2,
}

impl Ride {
    pub const FIXED: Ride = Ride { v: 0.0, inv: 0.0, along: DVec2::ZERO, turn: 0.0, about: DVec2::ZERO };

    pub fn slides(v: f64, inv: f64) -> Ride {
        Ride { v, inv, along: DVec2::X, ..Ride::FIXED }
    }

    fn jac(&self, p: DVec2) -> DVec2 {
        self.along + (p - self.about).perp() * self.turn
    }
}

/// One straight wall from `a` along `e`, open on the side of `n`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Wall {
    a: DVec2,
    e: DVec2,
    n: DVec2,
    len: f64,
    /// It turns away from the one before it.
    outer: bool,
}

impl Wall {
    /// Normal and depth of a point beside it, past its surface where the depth is positive.
    pub fn over(&self, p: DVec2) -> Option<(DVec2, f64)> {
        let d = p - self.a;
        let s = d.dot(self.e);
        (s >= 0.0 && s <= self.len).then(|| (self.n, -d.dot(self.n)))
    }
}

/// The walls along a line of corners, walked with the open side on the left. `N` of them from one corner more.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line<const N: usize> {
    walls: [Wall; N],
    reach: Reach,
}

/// Box around every place where the centre of a round feature can be when it presses on one of the walls.
#[derive(Clone, Copy, Debug)]
struct Reach {
    lo: DVec2,
    hi: DVec2,
    /// How much the box grows with the radius of the feature.
    lo_r: DVec2,
    hi_r: DVec2,
}

/// No round feature is wider than this.
const WIDE: f64 = 0.012;

impl<const N: usize> Line<N> {
    pub fn new(corners: &[DVec2]) -> Line<N> {
        let mut walls = [Wall::default(); N];
        for (i, w) in corners.windows(2).enumerate() {
            let len = (w[1] - w[0]).length();
            let e = (w[1] - w[0]) / len;
            walls[i] = Wall { a: w[0], e, n: e.perp(), len, outer: i > 0 && walls[i - 1].e.perp_dot(e) < 0.0 };
        }
        let around = |r: f64| {
            let (mut lo, mut hi) = (DVec2::MAX, DVec2::MIN);
            for w in &walls {
                let ends = [w.a, w.a + w.e * w.len];
                let sides = ends.into_iter().flat_map(|p| [p + w.n * r, p - w.n * DEEP]);
                let corner = if w.outer { r } else { 0.0 };
                for p in sides.chain([w.a + DVec2::splat(corner), w.a - DVec2::splat(corner)]) {
                    (lo, hi) = (lo.min(p), hi.max(p));
                }
            }
            (lo, hi)
        };
        // How far it reaches is at most in line with the radius between these two.
        let ((lo, hi), (lo_wide, hi_wide)) = (around(0.0), around(WIDE));
        Line { walls, reach: Reach { lo, hi, lo_r: (lo_wide - lo) / WIDE, hi_r: (hi_wide - hi) / WIDE } }
    }

    pub fn all(&self) -> Side<'_> {
        Side { walls: &self.walls, reach: self.reach }
    }

    pub fn corner(&self, i: usize) -> DVec2 {
        self.walls[i].a
    }

    pub fn wall(&self, i: usize) -> &Wall {
        &self.walls[i]
    }
}

/// A line of walls of any length.
#[derive(Clone, Copy)]
pub(crate) struct Side<'a> {
    walls: &'a [Wall],
    reach: Reach,
}

impl Side<'_> {
    #[inline(always)]
    fn near(&self, p: DVec2, r: f64) -> bool {
        let (lo, hi) = (self.reach.lo + self.reach.lo_r * r, self.reach.hi + self.reach.hi_r * r);
        p.x >= lo.x && p.y >= lo.y && p.x <= hi.x && p.y <= hi.y
    }
}

/// One rigid set of walls.
pub(crate) struct Walls<'a> {
    pub origin: DVec2,
    pub axis: DVec2,
    pub lines: &'a [Side<'a>],
    pub ride: Ride,
    pub mu: f64,
}

/// Front and rear wall of the magazine under a round near its mouth.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Throat {
    front: Line<2>,
    rear: Line<1>,
}

impl Throat {
    /// `brim` is the top edge of the front wall and `back` a point near the top of the rear one.
    pub fn new(down: DVec2, brim: DVec2, back: DVec2) -> Throat {
        Throat { front: Line::new(&[brim + down * 0.06, brim, brim + DVec2::X * 0.012]), rear: Line::new(&[back + down * 0.002, back + down * 0.06]) }
    }
}

/// Front and rear wall of a magazine `sunk` below its seat. The round can come to rest on the edge of the front one.
pub(crate) fn throat(hits: &mut Hits, c: &mut Cart, ck: &Cartridge, col: &Column, sunk: f64, clear: &mut Clear) {
    let edge = col.brim + col.down * sunk;
    if c.head().y.min(c.at(ck.nose_z, 0.0).y) > edge.y + ck.body_r {
        return;
    }
    let walls = Walls { origin: col.down * sunk, axis: DVec2::X, lines: &[col.throat.front.all(), col.throat.rear.all()], ride: Ride::FIXED, mu: 0.14 };
    if clear.holds(c, &walls) {
        return;
    }
    let long = c.len(ck);
    let tip = if c.round.spent { (long, 0.0, 0.0) } else { (ck.nose_z, 0.0, ck.nose_r) };
    let rim = ck.rim_r;
    let mouth = ck.mouth_r;
    let balls = [tip, (0.0, rim, 0.0), (0.0, -rim, 0.0), (ck.case_length, mouth, 0.0), (ck.case_length, -mouth, 0.0)];
    let mut all = Presses::new();
    walls.balls(c, balls.into_iter(), &mut all);
    let spent = c.round.spent;
    let side = |t: f64| if t < ck.shoulder_z { hull(ck, false, t) } else { radius(ck, spent, t) };
    walls.edge(60, c, col.brim, -1.0, long - 0.0015, side, &mut all);
    if all.none() {
        *clear = Clear::new(c, &walls, walls.room(c, ck, balls.into_iter(), &[col.brim], long - 0.0015, side));
        return;
    }
    walls.press(hits, spot::THROAT, c, &all, |_| Hit::RoundRattle);
}

/// Where a round and some walls stood when they were clear of each other, and how far they may move from there
/// before they can touch.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Clear {
    tag: u8,
    c: DVec2,
    a: DVec2,
    origin: DVec2,
    axis: DVec2,
    room: f64,
}

impl Clear {
    pub fn new(c: &Cart, walls: &Walls, room: f64) -> Clear {
        Clear { tag: c.tag, c: c.c, a: c.a, origin: walls.origin, axis: walls.axis, room }
    }

    #[inline(always)]
    pub fn holds(&self, c: &Cart, walls: &Walls) -> bool {
        // No part of a round is further than this from its centre, or from the origin of the walls it can touch.
        const REACH: f64 = 0.035;
        let size = |d: DVec2| d.x.abs() + d.y.abs();
        self.tag == c.tag && size(c.c - self.c - walls.origin + self.origin) + REACH * (size(c.a - self.a) + size(walls.axis - self.axis)) < self.room
    }
}

/// Deeper than this a feature belongs to some other wall.
const DEEP: f64 = 0.0035;
const MOST: usize = 16;

pub(crate) struct Presses {
    list: [(u32, DVec2, DVec2, f64); MOST],
    n: usize,
}

impl Presses {
    pub fn new() -> Presses {
        Presses { list: [(0, DVec2::ZERO, DVec2::X, 0.0); MOST], n: 0 }
    }

    pub fn none(&self) -> bool {
        self.n == 0
    }

    /// Contact number `id` at `p` with normal `n` toward the cartridge, both in the walls' own axes.
    pub fn add(&mut self, id: u32, p: DVec2, n: DVec2, pen: f64) {
        if pen > 0.0 && pen < DEEP && self.n < MOST {
            self.list[self.n] = (id, p, n, pen);
            self.n += 1;
        }
    }
}

impl Walls<'_> {
    pub fn local(&self, p: DVec2) -> DVec2 {
        let d = p - self.origin;
        p2(d.dot(self.axis), d.dot(self.axis.perp()))
    }

    pub fn world(&self, p: DVec2) -> DVec2 {
        self.origin + self.axis * p.x + self.axis.perp() * p.y
    }

    /// Round features on the walls and on the corners between them.
    pub fn balls(&self, c: &Cart, balls: impl Iterator<Item = Ball>, out: &mut Presses) {
        for (b, (t, u, r)) in balls.enumerate() {
            let p = self.local(c.at(t, u));
            for (l, side) in self.lines.iter().enumerate().filter(|(_, side)| side.near(p, r)) {
                let line = side.walls;
                let id = |i: usize| (b * 4 + l * 2 + (i & 1)) as u32;
                // Beside an outer corner a feature is over two walls and rests on the nearer one.
                let mut last: Option<(DVec2, f64)> = None;
                for (i, w) in line.iter().enumerate() {
                    let d = p - w.a;
                    let (s, pen) = (d.dot(w.e), r - d.dot(w.n));
                    let over = pen > 0.0 && s >= 0.0 && s <= w.len;
                    if w.outer && s < 0.0 {
                        let dist = d.length();
                        if dist < r && dist > 1.0e-6 && d.dot(line[i - 1].e) > 0.0 {
                            out.add(id(i), w.a, d / dist, r - dist);
                        }
                    }
                    match last {
                        Some((n, deep)) if !(over && w.outer && deep > pen) => out.add(id(i - 1), p - n * r, n, deep),
                        _ => {}
                    }
                    last = if over && !(w.outer && last.is_some_and(|l| l.1 <= pen)) { Some((w.n, pen)) } else { None };
                }
                if let Some((n, pen)) = last {
                    out.add(id(line.len() - 1), p - n * r, n, pen);
                }
            }
        }
    }

    /// How far at least round features are from where they would press on the walls, and `corners` from the side of
    /// the cartridge.
    pub fn room(&self, c: &Cart, ck: &Cartridge, balls: impl Iterator<Item = Ball>, corners: &[DVec2], long: f64, hull: impl Fn(f64) -> f64) -> f64 {
        let mut room = f64::MAX;
        for (t, u, r) in balls {
            let p = self.local(c.at(t, u));
            for w in self.lines.iter().flat_map(|l| l.walls) {
                let d = p - w.a;
                let (s, up) = (d.dot(w.e), d.dot(w.n) - r);
                room = room.min(p2(s - s.clamp(0.0, w.len), up - up.clamp(-DEEP, 0.0)).length());
                if w.outer {
                    room = room.min(d.length() - r);
                }
            }
        }
        for &corner in corners {
            let d = self.world(corner) - c.head();
            let (t, u) = (d.dot(c.a), d.dot(c.a.perp()).abs());
            // Beside a box that reaches to `end`.
            let box_to = |end: f64| (t - end).max(-t).max(u - ck.body_r);
            if t <= 0.0 || t >= long {
                room = room.min(box_to(long));
                continue;
            }
            // The outline bends inward toward the nose, so all of it lies below the line that leaves it here. The
            // case stands out over the bullet.
            const STEP: f64 = 5.0e-4;
            let slope = (hull(t) - hull(t + STEP)) / STEP;
            room = room.min((u - hull(t)) / (1.0 + slope * slope).sqrt());
            if t > ck.case_length {
                room = room.min(box_to(ck.case_length));
            }
        }
        room
    }

    /// A corner of the walls against the side of a cartridge. `way` is 1 for a corner above it, -1 below.
    #[allow(clippy::too_many_arguments)]
    pub fn edge(&self, id: u32, c: &Cart, corner: DVec2, way: f64, long: f64, hull: impl Fn(f64) -> f64, out: &mut Presses) {
        self.brink(id, c, corner, way, long, 0.0, hull, out);
    }

    /// The same for a corner that no head can run into from behind, like the mouth of a tube that the head has
    /// just left: up to `deep` it presses on the side all the same.
    #[allow(clippy::too_many_arguments)]
    pub fn brink(&self, id: u32, c: &Cart, corner: DVec2, way: f64, long: f64, deep: f64, hull: impl Fn(f64) -> f64, out: &mut Presses) {
        let rel = self.world(corner) - c.head();
        let t = rel.dot(c.a);
        if t > 0.0 && t < long {
            let n = c.a.perp() * -way;
            let pen = hull(t) - rel.dot(c.a.perp()) * way;
            // Nearer to the flat of the head than to the side, the corner has run into the head.
            if pen < t.max(deep) {
                out.add(id, corner, p2(n.dot(self.axis), n.dot(self.axis.perp())), pen);
            }
        }
    }

    /// Put the contacts on the cartridge. Returns the load on the coordinate that carries the walls.
    /// A corner of the walls that has run into the flat of a cartridge, `end` from its head and `r` wide.
    pub fn flat(&self, id: u32, c: &Cart, corner: DVec2, end: f64, r: f64, out: &mut Presses) {
        let rel = self.world(corner) - c.head();
        let (t, u) = (rel.dot(c.a), rel.dot(c.a.perp()));
        if u.abs() < r {
            let (n, pen) = if end > 0.0 { (-c.a, end - t) } else { (c.a, t) };
            out.add(id, corner, p2(n.dot(self.axis), n.dot(self.axis.perp())), pen);
        }
    }

    pub fn press(&self, hits: &mut Hits, spot: u32, c: &mut Cart, all: &Presses, hit: impl Fn(DVec2) -> Hit) -> f64 {
        let mut load = 0.0;
        for &(id, p, nl, pen) in &all.list[..all.n] {
            let n = self.axis * nl.x + self.axis.perp() * nl.y;
            let at = self.world(p);
            let j = self.ride.jac(at);
            let jn = j.dot(n);
            let f = c.contact(hits, spot + id, hit(p), at, n, pen, j * self.ride.v, jn * jn * self.ride.inv, self.mu);
            load -= f.dot(j);
        }
        load
    }
}
