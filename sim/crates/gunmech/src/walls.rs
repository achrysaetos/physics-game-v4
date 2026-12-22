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

/// One rigid set of walls. Each line is walked with its open side on the left.
pub(crate) struct Walls<'a> {
    pub origin: DVec2,
    pub axis: DVec2,
    pub lines: &'a [&'a [DVec2]],
    pub ride: Ride,
    pub mu: f64,
}

/// Front and rear wall of the magazine, `sunk` below its seat, under a round near its mouth. The round can come
/// to rest on the edge of the front one.
pub(crate) fn throat(hits: &mut Hits, c: &mut Cart, ck: &Cartridge, col: &Column, sunk: f64) {
    let edge = col.brim + col.down * sunk;
    let back = col.across * (col.rear - col.lip.dot(col.across)) + col.lip + col.down * sunk;
    if c.head().y.min(c.at(ck.nose_z, 0.0).y) > edge.y + ck.body_r {
        return;
    }
    let front = [edge + col.down * 0.06, edge, edge + DVec2::X * 0.012];
    let rear = [back + col.down * 0.002, back + col.down * 0.06];
    let walls = Walls { origin: DVec2::ZERO, axis: DVec2::X, lines: &[&front, &rear], ride: Ride::FIXED, mu: 0.14 };
    let long = c.len(ck);
    let tip = if c.round.spent { (long, 0.0, 0.0) } else { (ck.nose_z, 0.0, ck.nose_r) };
    let rim = ck.rim_r;
    let mouth = ck.mouth_r;
    let balls = [tip, (0.0, rim, 0.0), (0.0, -rim, 0.0), (ck.case_length, mouth, 0.0), (ck.case_length, -mouth, 0.0)];
    let mut all = Presses::new();
    walls.balls(c, balls.into_iter(), &mut all);
    walls.edge(60, c, edge, -1.0, long - 0.0015, |t| if t < ck.shoulder_z { hull(ck, false, t) } else { radius(ck, c.round.spent, t) }, &mut all);
    walls.press(hits, spot::THROAT, c, &all, |_| Hit::RoundRattle);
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
            for (l, line) in self.lines.iter().enumerate() {
                let id = |i: usize| (b * 4 + l * 2 + (i & 1)) as u32;
                // Beside an outer corner a feature is over two walls and rests on the nearer one.
                let mut last: Option<(DVec2, f64)> = None;
                for (i, w) in line.windows(2).enumerate() {
                    let (a, b) = (w[0], w[1]);
                    let len = (b - a).length();
                    let e = (b - a) / len;
                    let nl = e.perp();
                    let s = (p - a).dot(e);
                    let outer = i > 0 && (a - line[i - 1]).perp_dot(b - a) < 0.0;
                    let pen = r - (p - a).dot(nl);
                    let over = (0.0..=len).contains(&s) && pen > 0.0;
                    if outer {
                        let d = p - a;
                        let dist = d.length();
                        if dist < r && dist > 1.0e-6 && d.dot(a - line[i - 1]) > 0.0 && s < 0.0 {
                            out.add(id(i), a, d / dist, r - dist);
                        }
                    }
                    match last {
                        Some((n, deep)) if !(over && outer && deep > pen) => out.add(id(i - 1), p - n * r, n, deep),
                        _ => {}
                    }
                    last = if over && !(outer && last.is_some_and(|l| l.1 <= pen)) { Some((nl, pen)) } else { None };
                }
                if let Some((n, pen)) = last {
                    out.add(id(line.len() - 2), p - n * r, n, pen);
                }
            }
        }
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
