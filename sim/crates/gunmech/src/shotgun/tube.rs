//! The magazine tube. The first shell in it moves in the plane, those ahead of it along the tube only.

use super::spec::ShotgunSpec;
use super::{Shotgun, D, PARTS};
use crate::cart::{p2, slip, spot, Cart, Rail, Round};
use crate::core::Coord;
use crate::events::Hit;
use crate::magazine::Accumulator;
use crate::spec::Cartridge;
use glam::{DMat3, DVec2, DVec3};

pub(crate) const MAX: usize = 7;

impl ShotgunSpec {
    /// Height of the axis of a shell that lies on the floor of the tube.
    pub(crate) fn tube_line(&self) -> f64 {
        self.tube.y - self.tube.r + self.cartridge.rim_r
    }
}

/// Mass of a shell and where its centre is.
pub(crate) fn heft(ck: &Cartridge, r: &Round) -> (f64, f64) {
    if r.spent { (ck.case_mass, ck.com_case) } else { (ck.bullet_mass + ck.case_mass + ck.powder_mass, ck.com_live) }
}

pub(crate) fn weigh(s: &ShotgunSpec, r: &Round, z: f64, acc: &mut Accumulator) {
    let ck = &s.cartridge;
    let (m, com) = heft(ck, r);
    let (it, ia) = if r.spent { (ck.it_case, ck.ia_case) } else { (ck.it_live, ck.ia_live) };
    acc.add(m, DVec3::new(0.0, s.tube_line(), z + com), DMat3::from_diagonal(DVec3::new(it, it, ia)));
}

impl Shotgun {
    /// Spring, follower and the shells in line.
    pub(super) fn tube(&mut self) {
        let s = self.spec.clone();
        let (t, ck) = (&s.tube, &s.cartridge);
        let k = &mut self.k;
        let (f, fv) = k.get(D::Follower);
        let at = |z: f64| DVec3::new(0.0, t.y, z);
        let squeeze = f - t.follower_z;
        k.add(D::Follower, -t.spring0 - t.rate * squeeze - 0.4 * fv - slip(fv, t.friction, t.follower_mass));
        k.stop(Hit::Follower, -squeeze, (D::Follower, 1.0), at(f));
        k.stop(Hit::Follower, f + t.follower_length + t.solid - t.z_end, (D::Follower, -1.0), at(t.z_end));

        for i in 0..self.n {
            let j = PARTS + i;
            let long = if self.below[i].spent { ck.case_length } else { ck.length };
            k.add(j, -slip(k.v[j], 0.18 * k.d[j] * 9.81, k.d[j]));
            let front = k.q[j] + long;
            if i + 1 < self.n {
                k.between(Hit::ShellTube, front - k.q[j + 1], (j, -1.0), (j + 1, 1.0), at(front));
            } else {
                k.between(Hit::ShellTube, front - f, (j, -1.0), (D::Follower, 1.0), at(front));
            }
        }
        // The mouth of a shell that moves in the plane, on the head of the next one or on the follower.
        let ahead = if self.n > 0 { PARTS } else { D::Follower.at() };
        let (z, v, inv) = (k.q[ahead], k.v[ahead], k.inv(ahead));
        for c in self.top.iter_mut().chain(self.loose.iter_mut().flatten()).filter(|c| c.fly.is_none()) {
            let p = c.at(c.len(ck), c.leading_edge(ck.mouth_r));
            if p.x > t.mouth_z - 0.004 && (p.y - t.y).abs() < 0.006 + ck.mouth_r {
                let push = c.contact(&mut k.hits, spot::FOLLOWER, Hit::ShellTube, p, -DVec2::X, p.x - z, p2(v, 0.0), inv, 0.1);
                k.tau[ahead] -= push.x;
            }
        }
    }

    /// Which shell counts as the first in the tube.
    pub(super) fn line_up(&mut self) {
        let s = self.spec.clone();
        let ck = &s.cartridge;
        if let Some(c) = self.top {
            if c.head().x < s.tube.mouth_z - 0.02 {
                let Some(slot) = self.loose.iter_mut().find(|c| c.is_none()) else { return };
                *slot = Some(c);
                let speed = c.v.length();
                self.k.hits.emit(Hit::RoundStripped, 0.5 * c.m * speed * speed, speed, c.pose().0);
                self.top = (self.n > 0).then(|| {
                    let mut next = Cart::new(ck, self.below[0], 1.0, p2(self.k.q[PARTS], s.tube_line()), DVec2::X);
                    next.v = p2(self.k.v[PARTS], 0.0);
                    self.k.welcome(&mut next);
                    next
                });
                if self.n > 0 {
                    self.n -= 1;
                    for i in 0..self.n {
                        self.below[i] = self.below[i + 1];
                        for list in [&mut self.k.q, &mut self.k.v, &mut self.k.tau] {
                            list[PARTS + i] = list[PARTS + i + 1];
                        }
                    }
                }
            }
        }
        // Pushed in past the latch it is the first one, and what was first goes ahead of it.
        let limit = self.top.map_or(f64::MAX, |t| t.head().x + 0.003);
        let inside = |c: &Cart| c.fly.is_none() && c.head().x >= s.latch.z && (c.head().y - s.tube.y).abs() < 0.004 && c.head().x + c.len(ck) < limit;
        let Some(i) = self.loose.iter().position(|c| c.as_ref().is_some_and(inside)) else { return };
        if let Some(old) = self.top {
            if self.n == MAX {
                return;
            }
            for j in (0..self.n).rev() {
                self.below[j + 1] = self.below[j];
                for list in [&mut self.k.q, &mut self.k.v, &mut self.k.tau] {
                    list[PARTS + j + 1] = list[PARTS + j];
                }
            }
            self.n += 1;
            self.below[0] = old.round;
            self.k.q[PARTS] = old.head().x;
            self.k.v[PARTS] = old.v.x;
            self.k.tau[PARTS] = old.f.x;
        }
        let mut c = self.loose[i].take().unwrap();
        c.rail = Rail::Front;
        self.top = Some(c);
    }
}
