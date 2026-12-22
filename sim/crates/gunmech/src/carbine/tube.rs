//! The carbine's magazine: thirty rounds in two columns down a tube that bends forward. Rounds below
//! the top one move along the tube with one coordinate each.

use super::spec::CarbineSpec;
use crate::cart::{at_x, p2, pitch, turn, Round};
use crate::core::Row;
use crate::magazine::{Accumulator, MassProps, Rng};
use glam::{DMat3, DQuat, DVec2, DVec3};

pub(crate) const MAX: usize = 30;

/// A point of the tube a distance down from the lips: where the head of a round there is, which
/// way the tube runs, which way the round points, and how fast it turns on the way.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub head: DVec2,
    pub down: DVec2,
    pub a: DVec2,
    pub bend: f64,
}

impl CarbineSpec {
    pub(crate) fn place(&self, s: f64) -> Place {
        let c = &self.curve;
        let lip = p2(self.magazine.head_z, self.magazine.top_y);
        if s <= c.straight {
            return Place { head: lip - DVec2::Y * s, down: -DVec2::Y, a: DVec2::X, bend: 0.0 };
        }
        let beta = (s - c.straight) / c.bend_r;
        let a = turn(beta);
        let head = lip + p2(c.bend_r * (1.0 - a.x), -c.straight - c.bend_r * a.y);
        Place { head, down: -a.perp(), a, bend: 1.0 / c.bend_r }
    }

    /// Distance along the tube from one round to the next, which lies on the other side.
    pub(crate) fn pitch(&self) -> f64 {
        let ck = &self.cartridge;
        let (d, dx) = (ck.body_r + ck.shoulder_r, 2.0 * self.magazine.half_width);
        (d * d - dx * dx).sqrt()
    }
}

impl Place {
    /// Momentum row and moving mass of a body in the tube, its centre `com` ahead of the head line.
    pub fn row(&self, m: f64, it: f64, com: f64) -> (Row, f64, DVec2) {
        let at = self.head + self.a * com;
        let j = self.down * (1.0 - com * self.bend);
        (Row::new(m * j.x, m * j.y, m * at.perp_dot(j) + it * self.bend), m * j.length_squared() + it * self.bend * self.bend, at)
    }
}

/// A magazine at rest, in or out of the gun. Top round first.
#[derive(Clone, Debug)]
pub struct CarbineMagazine {
    pub(crate) rounds: [Round; MAX],
    pub(crate) n: usize,
    /// Column of the top round, -1 right or 1 left.
    pub(crate) side: f64,
}

impl CarbineMagazine {
    pub fn empty(s: &CarbineSpec) -> CarbineMagazine {
        CarbineMagazine::loaded(s, 0, 1)
    }

    pub fn loaded(s: &CarbineSpec, count: usize, seed: u64) -> CarbineMagazine {
        let mut rng = Rng::new(seed);
        let mut rounds = [Round::live(0.0); MAX];
        for r in &mut rounds {
            r.roll = rng.unit() * std::f64::consts::TAU;
        }
        CarbineMagazine { rounds, n: count.min(s.magazine.capacity as usize), side: 1.0 }
    }

    pub fn count(&self) -> usize {
        self.n
    }

    /// Distance of the follower below the place it has under one round.
    pub(crate) fn follower(&self, s: &CarbineSpec) -> f64 {
        if self.n == 0 { -s.magazine.follower_empty_rise } else { (self.n - 1) as f64 * s.pitch() }
    }

    /// Compression 0 to 1 of its spring.
    pub fn spring(&self, s: &CarbineSpec) -> f64 {
        s.magazine.squeeze(self.follower(s))
    }

    /// Mass, centre of mass and inertia about it, origin at `magazine.origin` of the spec.
    pub fn mass_props(&self, s: &CarbineSpec) -> MassProps {
        let mut acc = Accumulator::new();
        shell(s, self.follower(s), DVec2::ZERO, &mut acc);
        for (i, r) in self.rounds[..self.n].iter().enumerate() {
            weigh(s, r, i as f64 * s.pitch(), column(s, self.side, i), DVec2::ZERO, &mut acc);
        }
        let mut p = acc.finish();
        p.com -= s.magazine.origin;
        p
    }

    /// Poses of the rounds, origin at `magazine.origin`.
    pub fn rounds<'a>(&'a self, s: &'a CarbineSpec) -> impl Iterator<Item = (Round, DVec3, DQuat)> + 'a {
        self.rounds[..self.n].iter().enumerate().map(move |(i, r)| {
            let (p, q) = pose(s, r, i as f64 * s.pitch(), column(s, self.side, i));
            (*r, p - s.magazine.origin, q)
        })
    }

    pub fn follower_pose(&self, s: &CarbineSpec) -> (DVec3, DQuat) {
        let (p, q) = follower_pose(s, self.follower(s));
        (p - s.magazine.origin, q)
    }
}

/// Sideways place of the round `i` below a top round in column `side`.
pub(crate) fn column(s: &CarbineSpec, side: f64, i: usize) -> f64 {
    side * if i.is_multiple_of(2) { 1.0 } else { -1.0 } * s.magazine.half_width
}

pub(crate) fn pose(s: &CarbineSpec, r: &Round, at: f64, x: f64) -> (DVec3, DQuat) {
    let p = s.place(at);
    (at_x(x, p.head), pitch(p.a) * DQuat::from_rotation_z(r.roll))
}

/// Pose of the follower, whose top carries the head of the last round at its origin.
pub(crate) fn follower_pose(s: &CarbineSpec, at: f64) -> (DVec3, DQuat) {
    let p = s.place(at);
    (at_x(0.0, p.head), pitch(p.a))
}

/// Body, spring and follower of a magazine moved by `by`.
pub(crate) fn shell(s: &CarbineSpec, follower: f64, by: DVec2, acc: &mut Accumulator) {
    let m = &s.magazine;
    let i = DVec3::new(3.0e-4, 7.0e-5, 2.6e-4) * (m.mass / 0.112);
    acc.add(m.mass + 2.0 / 3.0 * m.spring_mass, m.com + at_x(0.0, by), DMat3::from_diagonal(i));
    let p = s.place(follower);
    acc.add(m.follower_mass + m.spring_mass / 3.0, at_x(0.0, p.head + p.a * 0.028 + p.down * 0.006 + by), DMat3::from_diagonal(DVec3::splat(1.6e-6)));
}

pub(crate) fn weigh(s: &CarbineSpec, r: &Round, at: f64, x: f64, by: DVec2, acc: &mut Accumulator) {
    let ck = &s.cartridge;
    let (m, it, ia, com) = if r.spent { (ck.case_mass, ck.it_case, ck.ia_case, ck.com_case) } else { (ck.bullet_mass + ck.case_mass + ck.powder_mass, ck.it_live, ck.ia_live, ck.com_live) };
    let p = s.place(at);
    let rot = DMat3::from_quat(pitch(p.a));
    acc.add(m, at_x(x, p.head + p.a * com + by), rot * DMat3::from_diagonal(DVec3::new(it, it, ia)) * rot.transpose());
}
