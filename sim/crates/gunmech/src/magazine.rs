//! The magazine: a staggered column of cartridges on a spring, narrowing to one
//! round under the feed lips. Its own axes match the gun's when it is seated.

use crate::cart::{at_x, p2, pitch, radius, slip, spot, turn, zy, Cart, Rail, Round};
use crate::core::shifted;
use crate::events::{Hit, Hits};
use crate::spec::{Cartridge, MagazineSpec, Spec};
use crate::walls::throat;
use glam::{DMat3, DQuat, DVec2, DVec3};

pub(crate) const MAX: usize = 17;

#[derive(Clone, Debug)]
pub struct Magazine {
    /// Bottom round first. Plane positions in magazine axes shifted to the gun origin.
    pub(crate) rounds: [Cart; MAX],
    pub(crate) n: usize,
    /// How far the follower stands below the place it has with one round left.
    pub(crate) follower: f64,
    pub(crate) follower_v: f64,
}

/// Fixed geometry of the column.
pub(crate) struct Column {
    /// Down the tube.
    pub down: DVec2,
    /// Across the tube, forward.
    pub across: DVec2,
    /// Axis and normal of a round resting under the lips.
    pub a: DVec2,
    pub n: DVec2,
    /// Head centre of that round.
    pub lip: DVec2,
    pub rear: f64,
    pub front: f64,
    /// Top edge of the front wall, which a nose clears on its way out.
    pub brim: DVec2,
}

impl Column {
    pub fn new(s: &Spec) -> Column {
        Column::of(&s.magazine, &s.cartridge)
    }

    pub fn of(m: &MagazineSpec, ck: &Cartridge) -> Column {
        let down = zy(m.axis).normalize();
        let across = -down.perp();
        let across = if across.x > 0.0 { across } else { -across };
        let a = turn(m.round_tilt);
        let n = a.perp();
        let lip = p2(m.head_z, m.top_y);
        let r = ck.rim_r;
        Column {
            down,
            across,
            a,
            n,
            lip,
            rear: (lip + n * r).dot(across) - m.rear_gap,
            front: (lip + a * ck.nose_z).dot(across) + ck.nose_r + m.front_gap,
            brim: lip + a * ck.nose_z + across * (ck.nose_r + m.front_gap) + down * m.front_wall_drop,
        }
    }

    /// Half distance between the two columns at a depth, and its slope.
    #[inline(always)]
    pub fn half(&self, s: &Spec, depth: f64) -> (f64, f64) {
        let m = &s.magazine;
        let u = (depth / m.taper).clamp(0.0, 1.0);
        (m.half_width * u * u * (3.0 - 2.0 * u), m.half_width * 6.0 * u * (1.0 - u) / m.taper)
    }
}

impl Magazine {
    pub fn empty(s: &Spec) -> Magazine {
        let filler = Cart::new(&s.cartridge, Round::live(0.0), 1.0, DVec2::ZERO, DVec2::X);
        Magazine { rounds: [filler; MAX], n: 0, follower: -s.magazine.follower_empty_rise, follower_v: 0.0 }
    }

    /// `count` rounds standing at rest under the lips.
    pub fn loaded(s: &Spec, count: usize, seed: u64) -> Magazine {
        let mut mag = Magazine::empty(s);
        let col = Column::new(s);
        let count = count.min(s.magazine.capacity as usize);
        let d = s.cartridge.body_r + s.cartridge.mouth_r;
        let mut depth = 0.0;
        let mut side = 1.0;
        let mut rng = Rng::new(seed);
        for k in 0..count {
            if k > 0 {
                let x0 = -side * col.half(s, depth).0;
                let (mut lo, mut hi) = (depth, depth + 0.012);
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    let dx = side * col.half(s, mid).0 - x0;
                    let dn = (mid - depth) * -col.down.dot(col.n);
                    if dx * dx + dn * dn < d * d { lo = mid } else { hi = mid }
                }
                depth = hi;
            }
            let round = Round::live(rng.unit() * std::f64::consts::TAU);
            let mut c = Cart::new(&s.cartridge, round, side, col.lip + col.down * depth, col.a);
            c.x = side * col.half(s, depth).0;
            mag.rounds[count - 1 - k] = c;
            side = -side;
        }
        mag.n = count;
        if count > 0 {
            mag.follower = depth;
        }
        mag
    }

    pub fn count(&self) -> usize {
        self.n
    }

    pub fn mass(&self, s: &Spec) -> f64 {
        s.magazine.mass + s.magazine.spring_mass + s.magazine.follower_mass + self.rounds[..self.n].iter().map(|c| c.m).sum::<f64>()
    }

    /// Compression 0 to 1 of its spring.
    pub fn spring(&self, s: &Spec) -> f64 {
        s.magazine.squeeze(self.follower)
    }

    /// Mass, centre of mass and inertia about it, in magazine axes with the origin
    /// at `magazine.origin` of the spec.
    pub fn mass_props(&self, s: &Spec) -> MassProps {
        let mut acc = Accumulator::new();
        self.accumulate(s, DVec2::ZERO, &mut acc);
        let mut p = acc.finish();
        p.com -= s.magazine.origin;
        p
    }

    pub(crate) fn accumulate(&self, s: &Spec, shift: DVec2, acc: &mut Accumulator) {
        let m = &s.magazine;
        let sh = DVec3::new(0.0, shift.y, shift.x);
        let shell = DVec3::new(2.0e-4, 6.0e-5, 1.6e-4) * (m.mass / 0.074);
        acc.add(m.mass + 2.0 / 3.0 * m.spring_mass, m.com + sh, DMat3::from_diagonal(shell));
        let f = self.follower_point(s) + shift;
        acc.add(m.follower_mass + m.spring_mass / 3.0, DVec3::new(0.0, f.y - 0.006, f.x + 0.014), DMat3::from_diagonal(DVec3::splat(4.0e-7)));
        for c in &self.rounds[..self.n] {
            acc.add_cart(c, shift);
        }
    }

    /// Point on the follower's top line below the head of the round it carries.
    pub(crate) fn follower_point(&self, s: &Spec) -> DVec2 {
        let col = Column::new(s);
        col.lip - col.n * s.cartridge.rim_r + col.down * self.follower
    }

    /// Poses of the rounds in magazine axes (origin `magazine.origin`), bottom first.
    pub fn rounds<'a>(&'a self, s: &'a Spec) -> impl Iterator<Item = (Round, DVec3, DQuat)> + 'a {
        self.rounds[..self.n].iter().map(move |c| {
            let (p, q) = c.pose();
            (c.round, p - s.magazine.origin, q)
        })
    }

    /// Follower pose in magazine axes (origin `magazine.origin`).
    pub fn follower_pose(&self, s: &Spec) -> (DVec3, DQuat) {
        let f = self.follower_point(s);
        (DVec3::new(0.0, f.y, f.x) - s.magazine.origin, pitch(turn(s.magazine.round_tilt)))
    }

    pub(crate) fn shift(&mut self, by: DVec2) {
        for c in &mut self.rounds[..self.n] {
            c.c += by;
        }
    }
}

/// Two cartridges lying side by side. They can touch at the rear end of their overlap,
/// at a case mouth, and near a bullet tip. Returns the push of the tapering side walls
/// on both, down the tube, for the walls to take back.
pub(crate) fn pair(c: &Cartridge, hits: &mut Hits, lo: &mut Cart, up: &mut Cart, down: DVec2, slope: (f64, f64)) -> f64 {
    let mut wedge = 0.0;
    let ahead = (up.head() - lo.head()).dot(lo.a);
    let tip = |k: &Cart| if k.round.spent { c.case_length } else { c.nose_z };
    let last = (ahead + tip(up)).min(tip(lo)) - 5.0e-4;
    let stations = [ahead.max(0.0) + 5.0e-4, ahead.min(0.0) + c.shoulder_z - 5.0e-4, last];
    let n = up.a.perp();
    for (i, t) in stations.into_iter().enumerate() {
        if t > last || t < stations[0] || (i > 0 && t < stations[i - 1] + 1.0e-3) {
            continue;
        }
        let p = lo.at(t, 0.0);
        let rel = up.head() - p;
        let dn = rel.dot(n);
        let along = -rel.dot(up.a);
        let dx = (up.x + up.yaw * (along - up.com)) - (lo.x + lo.yaw * (t - lo.com));
        let dist = (dn * dn + dx * dx).sqrt();
        let reach = side(c, lo, t) + side(c, up, along);
        let pen = reach - dist;
        if pen <= 0.0 || dist < 1.0e-4 {
            continue;
        }
        // The walls keep them apart sideways, so they bear on each other at the slant they rest at.
        let tilt = (1.0 - (dx / reach).powi(2)).max(0.0).sqrt();
        let q = p + n * (0.5 * dn);
        let v = up.vel_at(q) - lo.vel_at(q);
        let meff = 1.0 / (up.minv(q, n) + lo.minv(q, n));
        let press = hits.press_shared(up.key(spot::NEIGHBOUR + i as u32), Hit::RoundRattle, pen, -v.dot(n) * tilt, v.dot(up.a).abs().max(v.dot(n).abs()), meff, DVec3::new(0.0, q.y, q.x));
        let f = n * (press * tilt) - up.a * slip(v.dot(up.a), 0.14 * press, meff);
        up.push(q, f);
        lo.push(q, -f);
        let side = press * dx / dist;
        let (on_up, on_lo) = (side * up.side * slope.1, -side * lo.side * slope.0);
        up.f += down * on_up;
        lo.f += down * on_lo;
        wedge += on_up + on_lo;
        up.lat += side.abs();
        lo.lat += side.abs();
    }
    wedge
}

/// Radius without the extractor groove, for contacts along the whole case.
#[inline(always)]
pub(crate) fn hull(c: &Cartridge, spent: bool, t: f64) -> f64 {
    if t < c.groove_z { c.body_r } else { radius(c, spent, t) }
}

/// Radius against a neighbour. The tube's ribs keep the rounds parallel in spite of
/// their taper, so the case counts as a plain cylinder here.
#[inline(always)]
pub(crate) fn side(c: &Cartridge, k: &Cart, t: f64) -> f64 {
    if t <= c.shoulder_z { 0.5 * (c.body_r + c.shoulder_r) } else { radius(c, k.round.spent, t) }
}

/// The parts of the gun a stack of rounds touches, as velocities and mobilities.
pub(crate) struct Tube {
    /// Magazine displacement down the well, its speed, inverse mass.
    pub at: f64,
    pub v: f64,
    pub inv: f64,
    pub follower: f64,
    pub follower_v: f64,
    pub follower_inv: f64,
}

/// Forces the stack puts back on the magazine and the follower, along `down`.
#[derive(Default, Clone, Copy)]
pub(crate) struct TubeLoad {
    pub mag: f64,
    pub follower: f64,
}

impl Magazine {
    /// Contacts between the rounds, the follower, the tube walls and the lips.
    pub(crate) fn stack(&mut self, s: &Spec, col: &Column, hits: &mut Hits, tube: &Tube) -> TubeLoad {
        let mut load = TubeLoad::default();
        let sm = &s.magazine;
        let home = col.lip + col.down * tube.at;
        let vm = col.down * tube.v;
        let n = self.n;
        // Steel walls hold whatever the blow: a round knocked past their give is put back against them.
        const GIVE: f64 = 0.002;
        for c in &mut self.rounds[..n] {
            let depth = (c.head() - home).dot(col.down);
            let behind = col.rear - c.at(0.0, s.cartridge.rim_r).dot(col.across);
            let ahead = if depth > sm.front_wall_drop && !c.round.spent { c.at(s.cartridge.nose_z, 0.0).dot(col.across) + s.cartridge.nose_r - col.front } else { 0.0 };
            let below = depth - (tube.follower - tube.at).max(0.0);
            for (out, n) in [(behind, -col.across), (ahead, col.across), (below, col.down)] {
                if out > GIVE {
                    c.c -= n * (out - GIVE);
                    c.v -= n * (c.v - vm).dot(n).max(0.0);
                }
            }
        }
        let mut slopes = [0.0; MAX];
        for (c, wall) in self.rounds[..n].iter_mut().zip(&mut slopes) {
            let depth = (c.head() - home).dot(col.down);
            let (half, slope) = col.half(s, depth);
            c.x = c.side * half;
            *wall = slope;
        }
        if n > 0 {
            let line = col.lip + col.down * tube.follower - col.n * s.cartridge.rim_r;
            let vf = col.down * tube.follower_v;
            let inv = col.n.dot(col.down).powi(2) * tube.follower_inv;
            let c = &mut self.rounds[0];
            for (i, t) in [(0, 0.0008), (1, 0.0172)] {
                let p = c.at(t, -side(&s.cartridge, c, t));
                let pen = (line - p).dot(col.n);
                let f = c.contact(hits, spot::FOLLOWER + i, Hit::RoundRattle, p, col.n, pen, vf, inv, 0.14);
                load.follower -= f.dot(col.down);
            }
        }
        for i in 1..n {
            let (a, b) = self.rounds.split_at_mut(i);
            load.mag -= pair(&s.cartridge, hits, &mut a[i - 1], &mut b[0], col.down, (slopes[i - 1], slopes[i]));
        }
        let inv = tube.inv;
        for (i, c) in self.rounds[..n].iter_mut().enumerate() {
            let top = c.at(0.0, s.cartridge.rim_r);
            let f = c.contact(hits, spot::REAR, Hit::RoundRattle, top, col.across, col.rear - top.dot(col.across), vm, 0.0, 0.14);
            load.mag -= f.dot(col.down);
            let depth = (c.head() - home).dot(col.down);
            ribs(hits, c, col.a, if i + 1 == n { depth } else { 1.0 }, sm.front_wall_drop);
            if i + 1 == n {
                throat(hits, c, &s.cartridge, col, tube.at);
            } else if depth > sm.front_wall_drop && !c.round.spent {
                let p = c.at(s.cartridge.nose_z, 0.0) + col.across * s.cartridge.nose_r;
                let f = c.contact(hits, spot::FRONT, Hit::RoundRattle, p, -col.across, p.dot(col.across) - col.front, vm, 0.0, 0.14);
                load.mag -= f.dot(col.down);
            }
            // Rounds roll along the side walls more than they slide.
            let wall = slip((c.v - vm).dot(col.down), 0.015 * c.lat, c.m);
            c.f -= col.down * wall;
            load.mag += wall;
        }
        if n > 0 {
            load.mag += lips(&s.cartridge, sm.lip_front, col, hits, &mut self.rounds[n - 1], home, vm, inv);
        }
        load
    }

    /// The top round has been pushed out from under the lips.
    pub(crate) fn top_free(&self, s: &Spec, col: &Column, at: f64) -> bool {
        self.n > 0 && {
            let c = &self.rounds[self.n - 1];
            (c.head() - col.lip - col.down * at).dot(col.a) > s.magazine.lip_front && c.rail == Rail::Front
        }
    }
}

/// The ribs of the tube keep a round lengthwise. Near the mouth, above `drop`, it has room to tip.
pub(crate) fn ribs(hits: &mut Hits, c: &mut Cart, along: DVec2, depth: f64, drop: f64) {
    const ARM: f64 = 0.012;
    let tip = libm::atan2(along.perp_dot(c.a), along.dot(c.a));
    let room = 0.12 + 0.7 * (1.0 - (depth - drop) / 0.006).clamp(0.0, 1.0);
    let way = tip.signum();
    let n = hits.press_shared(c.key(spot::RIBS), Hit::RoundRattle, (tip.abs() - room) * ARM, way * c.w * ARM, 0.0, c.it / (ARM * ARM), at_x(c.x, c.c));
    c.t -= way * n * ARM;
}

/// Feed lips over the top round. Returns their load along the tube.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lips(ck: &Cartridge, front: f64, col: &Column, hits: &mut Hits, c: &mut Cart, home: DVec2, vm: DVec2, inv: f64) -> f64 {
    let roof = home + col.n * ck.rim_r;
    let ahead = (c.head() - home).dot(col.a);
    let t0 = (-0.001 - ahead).max(0.0);
    let t1 = (front - ahead).min(ck.shoulder_z);
    let mut load = 0.0;
    if t1 <= t0 {
        return 0.0;
    }
    for (i, t) in [(0, t0), (1, t1)] {
        let p = c.at(t, hull(ck, c.round.spent, t));
        let pen = (p - roof).dot(col.n);
        let f = c.contact(hits, spot::LIPS + i, Hit::RoundRattle, p, -col.n, pen, vm, inv, 0.14);
        load -= f.dot(col.down);
    }
    load
}

#[derive(Clone, Copy, Debug)]
pub struct MassProps {
    pub mass: f64,
    pub com: DVec3,
    /// About the centre of mass, along the gun's axes.
    pub inertia: DMat3,
}

pub(crate) struct Accumulator {
    m: f64,
    mc: DVec3,
    io: DMat3,
}

impl Accumulator {
    pub fn new() -> Accumulator {
        // glam's default matrix is the identity, so spell the zero out.
        Accumulator { m: 0.0, mc: DVec3::ZERO, io: DMat3::ZERO }
    }

    pub fn add(&mut self, m: f64, c: DVec3, i: DMat3) {
        self.m += m;
        self.mc += c * m;
        self.io += i + shifted(m, c);
    }

    pub fn add_cart(&mut self, c: &Cart, shift: DVec2) {
        let (rot, pos) = match &c.fly {
            Some(f) => (DMat3::from_quat(f.rot), f.pos),
            None => (DMat3::from_quat(pitch(c.a)), DVec3::new(c.x, c.c.y + shift.y, c.c.x + shift.x)),
        };
        let d = DMat3::from_diagonal(DVec3::new(c.it, c.it, c.ia));
        self.add(c.m, pos, rot * d * rot.transpose());
    }

    pub fn finish(self) -> MassProps {
        let com = self.mc / self.m;
        MassProps { mass: self.m, com, inertia: self.io - shifted(self.m, com) }
    }
}

#[derive(Clone)]
pub(crate) struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Roughly normal, unit variance, bounded at about 3.5.
    pub fn bell(&mut self) -> f64 {
        (0..4).map(|_| self.unit() - 0.5).sum::<f64>() * 1.732
    }
}
