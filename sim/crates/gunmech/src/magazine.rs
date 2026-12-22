//! The magazine: a staggered column of cartridges on a spring, narrowing to one
//! round under the feed lips. Its own axes match the gun's when it is seated.

use crate::cart::{at_x, p2, pitch, radius, slip, spot, turn, zy, Cart, Rail, Round};
use crate::core::shifted;
use crate::events::{Hit, Hits, H};
use crate::spec::{Cartridge, MagazineSpec, Spec};
use crate::walls::Throat;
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
    pub(crate) bulk: Option<Bulk>,
    /// Where the rounds bear on each other and on the tube. Kept for the inner steps of one base step.
    touches: Vec<Touch>,
    /// How deep each of them had been driven when it was last looked at, by its slot.
    driven: [f32; SLOTS],
}

/// One place where the round `on[1]` meets what is below it or around it: another round, the tube or the follower,
/// `on[0]`. Where it is and how the push acts there are worked out once in a base step. In between the overlap
/// follows from the speeds.
#[derive(Clone, Copy, Debug)]
struct Touch {
    on: [usize; 2],
    slot: usize,
    pen: f64,
    /// The part of the overlap that has truly been driven in, which is what pushes back.
    driven: f64,
    at: DVec2,
    /// What a push of one newton puts on both: along the plane, about their centres, and down the tube on the tube.
    push: [DVec2; 2],
    twist: [f64; 2],
    tube: f64,
    /// Way of the rubbing on the round, and its arms.
    along: DVec2,
    arm: [f64; 2],
    mu: f64,
    /// Share of the push that presses each sideways on the tube.
    lat: f64,
    /// How many rounds it stands for.
    times: f64,
    /// Mass felt by the push and by the rubbing, spring and damper.
    m: f64,
    mt: f64,
    k: f64,
    damping: f64,
}

/// What a touch needs to know of either side, and what it puts on it.
#[derive(Clone, Copy, Default)]
struct Mover {
    v: DVec2,
    w: f64,
    f: DVec2,
    t: f64,
    lat: f64,
}

/// Rounds come first, then these two.
const TUBE: usize = MAX;
const FOLLOWER: usize = MAX + 1;
/// Places a round can touch at, in the order of `spot`: lips, walls, neighbour or follower, ribs.
const PLACES: usize = 8;
const RIB: u32 = 7;
const SLOTS: usize = MAX * PLACES;
/// Nothing in a magazine comes further than this in one base step.
const NEAR: f64 = 5.0e-4;
/// How far steel gives way at most.
const GIVE: f64 = 0.002;

impl Touch {
    /// The round `i` on something that stands still in its own frame, with the inverse mass `inv` along `n`.
    #[allow(clippy::too_many_arguments)]
    fn wall(i: usize, c: &Cart, on: usize, spot: u32, at: DVec2, n: DVec2, pen: f64, inv: f64, times: f64) -> Touch {
        let along = n.perp();
        let m = 1.0 / (c.minv(at, n) + inv);
        let (k, damping) = Hit::RoundRattle.springs(m);
        Touch {
            on: [on, i],
            slot: i * PLACES + spot as usize,
            pen,
            driven: 0.0,
            at,
            push: [-n, n],
            twist: [0.0, (at - c.c).perp_dot(n)],
            tube: 0.0,
            along,
            arm: [0.0, (at - c.c).perp_dot(along)],
            mu: 0.14,
            lat: 0.0,
            times,
            m,
            mt: 1.0 / (c.minv(at, along) + inv),
            k,
            damping,
        }
    }
}

/// The rounds below the taper once they have come to rest on each other. From then on they turn and swing between
/// the walls as one body, and each only gives along the tube. Those the column lifts into the taper leave it again.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bulk {
    /// How many, from the bottom.
    pub n: usize,
    /// All of them together, with axes of its own.
    pub body: Cart,
    /// Centre and axis of each on the body.
    place: [(DVec2, DVec2); MAX],
    /// How far each has given down the tube from there, and how fast it still does. They add up to nothing.
    give: [f64; MAX],
    speed: [f64; MAX],
    /// What each bears of the next one up, with nothing given.
    load: [f64; MAX],
    bond: Bond,
    /// About its centre along the gun's axes, and how far the centre is to the left.
    inertia: DMat3,
    x: f64,
}

/// How two neighbours deep in the column bear on each other, along the tube.
#[derive(Clone, Copy, Debug, Default)]
struct Bond {
    stiff: f64,
    damping: f64,
    /// Sideways push for what they carry.
    slant: f64,
}

/// A round this far below the taper may join, and leaves when it is this near to it.
const JOIN: f64 = 1.0e-3;
const LEAVE: f64 = 3.0e-4;
/// Neighbours rub on each other as they are pressed together, since single rounds also rock and slide.
const RUB: f64 = 0.3;

impl Bulk {
    /// Rounds that lie on each other, each with a velocity of its own.
    fn of(ck: &Cartridge, col: &Column, rounds: &[Cart]) -> Bulk {
        let mut acc = Accumulator::new();
        let (mut push, mut turn) = (DVec2::ZERO, 0.0);
        for c in rounds {
            acc.add_cart(c);
            push += c.v * c.m;
        }
        let all = acc.finish();
        let (c, v) = (zy(all.com), push / all.mass);
        for r in rounds {
            turn += r.w * r.it + (r.c - c).perp_dot(r.v - v) * r.m;
        }
        let w = turn / all.inertia.x_axis.x;
        let body = Cart { m: all.mass, it: all.inertia.x_axis.x, com: 0.0, c, a: DVec2::X, v, w, tag: 0, ..rounds[0] };
        let mut b = Bulk {
            n: rounds.len(),
            body,
            place: [(DVec2::ZERO, DVec2::X); MAX],
            give: [0.0; MAX],
            speed: [0.0; MAX],
            load: [0.0; MAX],
            bond: bear(ck, col, &rounds[0], &rounds[1]).1,
            inertia: all.inertia,
            x: all.com.x,
        };
        for (i, r) in rounds.iter().enumerate() {
            b.place[i] = (r.c - c, r.a);
            b.speed[i] = (r.v - body.vel_at(r.c)).dot(col.down);
        }
        for (i, two) in rounds.windows(2).enumerate() {
            b.load[i] = bear(ck, col, &two[0], &two[1]).0;
        }
        b
    }

    /// Put a round where the body has it.
    #[inline(always)]
    fn set(&self, down: DVec2, i: usize, c: &mut Cart) {
        let (r, a) = self.place[i];
        let r = self.body.a.rotate(r) + down * self.give[i];
        c.c = self.body.c + r;
        c.a = self.body.a.rotate(a);
        c.v = self.body.v + r.perp() * self.body.w + down * self.speed[i];
        c.w = self.body.w;
    }

    /// Let the rounds give for one inner step. `ends` is what the lowest and the highest bear from outside down
    /// the tube, `lat` the sideways push on the highest. Returns their drag on the walls.
    fn yields(&mut self, down: DVec2, ends: [f64; 2], lat: f64, wall_v: f64) -> f64 {
        let (n, bond) = (self.n, self.bond);
        let m = self.body.m / n as f64;
        let v = self.body.v.dot(down) - wall_v;
        let (give, speed) = (&mut self.give[..n], &mut self.speed[..n]);
        let mut force = [0.0; MAX];
        let force = &mut force[..n];
        (force[0], force[n - 1]) = (ends[0], force[n - 1] + ends[1]);
        let (mut below, mut drag, mut sum) = (0.0, 0.0, ends[0] + ends[1]);
        for i in 0..n {
            let above = if i + 1 < n {
                let shut = speed[i + 1] - speed[i];
                let bears = (self.load[i] + bond.stiff * (give[i + 1] - give[i]) + bond.damping * shut).max(0.0);
                bears + slip(shut, RUB * bears, 0.5 * m)
            } else {
                0.0
            };
            let push = bond.slant * (below + above) + if i + 1 < n { 0.0 } else { lat };
            let wall = roll(v + speed[i], push, m);
            force[i] += above - below - wall;
            drag += wall;
            below = above;
        }
        sum -= drag;
        let mean = sum / self.body.m;
        for i in 0..n {
            speed[i] += (force[i] / m - mean) * H;
            give[i] += speed[i] * H;
        }
        drag
    }
}

/// Drag of a side wall on what is pushed against it. Rounds roll along it more than they slide.
#[inline(always)]
fn roll(v: f64, push: f64, m: f64) -> f64 {
    slip(v, 0.015 * push, m)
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
    pub throat: Throat,
}

/// Way down the tube, and axis and head centre of a round under the lips.
fn under_lip(m: &MagazineSpec) -> (DVec2, DVec2, DVec2) {
    (zy(m.axis).normalize(), turn(m.round_tilt), p2(m.head_z, m.top_y))
}

impl Column {
    pub fn new(s: &Spec) -> Column {
        Column::of(&s.magazine, &s.cartridge)
    }

    pub fn of(m: &MagazineSpec, ck: &Cartridge) -> Column {
        let (down, a, lip) = under_lip(m);
        let across = -down.perp();
        let across = if across.x > 0.0 { across } else { -across };
        let n = a.perp();
        let r = ck.rim_r;
        let rear = (lip + n * r).dot(across) - m.rear_gap;
        let brim = lip + a * ck.nose_z + across * (ck.nose_r + m.front_gap) + down * m.front_wall_drop;
        Column {
            down,
            across,
            a,
            n,
            lip,
            rear,
            front: (lip + a * ck.nose_z).dot(across) + ck.nose_r + m.front_gap,
            brim,
            throat: Throat::new(down, brim, lip + across * (rear - lip.dot(across))),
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
        Magazine { rounds: [filler; MAX], n: 0, follower: -s.magazine.follower_empty_rise, follower_v: 0.0, bulk: None, touches: Vec::new(), driven: [0.0; SLOTS] }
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
        self.accumulate(s, &Column::new(s), self.follower, 0.0, &mut acc);
        let mut p = acc.finish();
        p.com -= s.magazine.origin;
        p
    }

    /// Masses of a magazine that stands `sunk` below its seat, with its rounds where they are.
    pub(crate) fn accumulate(&self, s: &Spec, col: &Column, follower: f64, sunk: f64, acc: &mut Accumulator) {
        let m = &s.magazine;
        let shell = DVec3::new(2.0e-4, 6.0e-5, 1.6e-4) * (m.mass / 0.074);
        acc.add(m.mass + 2.0 / 3.0 * m.spring_mass, m.com + at_x(0.0, col.down * sunk), DMat3::from_diagonal(shell));
        let f = col.lip - col.n * s.cartridge.rim_r + col.down * follower;
        acc.add(m.follower_mass + m.spring_mass / 3.0, DVec3::new(0.0, f.y - 0.006, f.x + 0.014), DMat3::from_diagonal(DVec3::splat(4.0e-7)));
        if let Some(b) = &self.bulk {
            acc.add(b.body.m, at_x(b.x, b.body.c), b.inertia);
        }
        for c in &self.rounds[self.lone()..self.n] {
            acc.add_cart(c);
        }
    }

    /// Number of the lowest round that moves on its own.
    #[inline(always)]
    pub(crate) fn lone(&self) -> usize {
        self.bulk.as_ref().map_or(0, |b| b.n)
    }

    /// Everything in it that moves on its own.
    pub(crate) fn movers(&mut self) -> impl Iterator<Item = &mut Cart> {
        let lone = self.lone();
        self.bulk.iter_mut().map(|b| &mut b.body).chain(&mut self.rounds[lone..self.n])
    }

    /// The rounds lie still, `sunk` below the seat: those under the taper become one body.
    pub(crate) fn join(&mut self, s: &Spec, col: &Column, sunk: f64) {
        self.follow(col);
        for c in &mut self.rounds[..self.n] {
            (c.v, c.w) = (DVec2::ZERO, 0.0);
        }
        let deep = |c: &Cart| (c.head() - col.lip).dot(col.down) - sunk > s.magazine.taper + JOIN;
        let n = self.rounds[..self.n.saturating_sub(1)].iter().take_while(|c| deep(c)).count();
        self.bulk = (n > 1).then(|| Bulk::of(&s.cartridge, col, &self.rounds[..n]));
    }

    /// Put the rounds of the bulk where it has taken them.
    pub(crate) fn follow(&mut self, col: &Column) {
        if let Some(b) = &self.bulk {
            for (i, c) in self.rounds[..b.n].iter_mut().enumerate() {
                b.set(col.down, i, c);
            }
        }
    }

    /// Point on the follower's top line below the head of the round it carries.
    pub(crate) fn follower_point(&self, s: &Spec) -> DVec2 {
        let (down, a, lip) = under_lip(&s.magazine);
        lip - a.perp() * s.cartridge.rim_r + down * self.follower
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

/// Where two cartridges lying side by side meet, as seen from the upper one.
#[derive(Clone, Copy)]
struct Meet {
    at: DVec2,
    n: DVec2,
    pen: f64,
    /// The walls keep them apart sideways, so they bear on each other at the slant they rest at: the share of the
    /// push in the plane, and the one to the side.
    tilt: f64,
    aside: f64,
}

/// They can touch at the rear end of their overlap, at a case mouth, and near a bullet tip.
#[inline(always)]
fn meets(c: &Cartridge, lo: &Cart, up: &Cart) -> [Option<Meet>; 3] {
    let ahead = (up.head() - lo.head()).dot(lo.a);
    let tip = |k: &Cart| if k.round.spent { c.case_length } else { c.nose_z };
    let last = (ahead + tip(up)).min(tip(lo)) - 5.0e-4;
    let stations = [ahead.max(0.0) + 5.0e-4, ahead.min(0.0) + c.shoulder_z - 5.0e-4, last];
    let n = up.a.perp();
    let mut out = [None; 3];
    for (i, t) in stations.into_iter().enumerate() {
        if t > last || t < stations[0] || (i > 0 && t < stations[i - 1] + 1.0e-3) {
            continue;
        }
        let p = lo.at(t, 0.0);
        let rel = up.head() - p;
        let dn = rel.dot(n);
        let along = -rel.dot(up.a);
        let dx = (up.x + up.yaw * (along - up.com)) - (lo.x + lo.yaw * (t - lo.com));
        let near = dn * dn + dx * dx;
        let most = c.body_r + if t > c.case_length { c.bullet_r } else { c.body_r } + NEAR;
        if near > most * most || near < 1.0e-8 {
            continue;
        }
        let dist = near.sqrt();
        let reach = side(c, lo, t) + side(c, up, along);
        let tilt = (1.0 - (dx / reach).powi(2)).max(0.0).sqrt();
        out[i] = Some(Meet { at: p + n * (0.5 * dn), n, pen: reach - dist, tilt, aside: dx / dist });
    }
    out
}

/// Two cartridges lying side by side, out of reach of the tapering walls of the tube.
pub(crate) fn pair(c: &Cartridge, hits: &mut Hits, lo: &mut Cart, up: &mut Cart, down: DVec2, slope: (f64, f64)) -> f64 {
    let mut wedge = 0.0;
    for (i, meet) in meets(c, lo, up).into_iter().enumerate() {
        let Some(Meet { at: q, n, pen, tilt, aside }) = meet else { continue };
        if pen <= 0.0 {
            continue;
        }
        let v = up.vel_at(q) - lo.vel_at(q);
        let meff = 1.0 / (up.minv(q, n) + lo.minv(q, n));
        let press = hits.press_shared(up.key(spot::NEIGHBOUR + i as u32), Hit::RoundRattle, pen, -v.dot(n) * tilt, v.dot(up.a).abs().max(v.dot(n).abs()), meff, DVec3::new(0.0, q.y, q.x));
        let f = n * (press * tilt) - up.a * slip(v.dot(up.a), 0.14 * press, meff);
        up.push(q, f);
        lo.push(q, -f);
        let side = press * aside;
        let (on_up, on_lo) = (side * up.side * slope.1, -side * lo.side * slope.0);
        up.f += down * on_up;
        lo.f += down * on_lo;
        wedge += on_up + on_lo;
        up.lat += side.abs();
        lo.lat += side.abs();
    }
    wedge
}

/// What one of two parallel neighbours at rest bears of the one above along the tube, and how that changes.
fn bear(c: &Cartridge, col: &Column, lo: &Cart, up: &Cart) -> (f64, Bond) {
    let n = up.a.perp();
    let mut load = 0.0;
    let mut bond = Bond::default();
    // The case touches at both ends. The turn that a load off the centre asks for makes it softer.
    let (mut soft, mut share) = (0.0, 0.0);
    let along = |t: f64| t - lo.com;
    let ends = [5.0e-4, c.shoulder_z - 5.0e-4];
    let arm = along(ends[1]) - along(ends[0]);
    for (i, t) in ends.into_iter().enumerate() {
        let p = lo.at(t, 0.0);
        let rel = up.head() - p;
        let (dn, dx) = (rel.dot(n), up.x - lo.x);
        let reach = side(c, lo, t) + side(c, up, t);
        let tilt = (1.0 - (dx / reach).powi(2)).max(0.0).sqrt() * -n.dot(col.down);
        let meff = 1.0 / (up.minv(p, n) + lo.minv(p, n));
        let (k, damping) = Hit::RoundRattle.springs(meff);
        load += k * (reach - (dn * dn + dx * dx).sqrt()).max(0.0) * tilt;
        let carries = (along(ends[1 - i]) / arm).abs();
        soft += carries * carries / (k * tilt * tilt);
        share += carries * carries / (damping * tilt * tilt);
        bond.slant += 0.5 * dx.abs() / dn.abs();
    }
    bond.stiff = 1.0 / soft;
    bond.damping = 1.0 / share;
    (load, bond)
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
        if self.n == 0 {
            return TubeLoad::default();
        }
        let since = if self.touches.is_empty() {
            self.look(s, col, tube);
            0.0
        } else {
            H
        };
        if self.touches.iter().any(|c| c.pen > 0.5 * GIVE) {
            self.hold(s, col, tube);
        }
        let (n, lone) = (self.n, self.lone());
        let mut all = [Mover::default(); MAX + 2];
        all[TUBE].v = col.down * tube.v;
        all[FOLLOWER].v = col.down * tube.follower_v;
        if let Some(b) = &self.bulk {
            for i in [0, b.n - 1] {
                (all[i].v, all[i].w) = (b.body.vel_at(self.rounds[i].c) + col.down * b.speed[i], b.body.w);
            }
        }
        for (c, m) in self.rounds[lone..n].iter().zip(&mut all[lone..]) {
            (m.v, m.w) = (c.v, c.w);
        }
        let mut on_tube = 0.0;
        for c in &mut self.touches {
            let (a, b) = (all[c.on[0]], all[c.on[1]]);
            let rate = -(c.push[0].dot(a.v) + c.push[1].dot(b.v) + c.twist[0] * a.w + c.twist[1] * b.w + c.tube * tube.v);
            c.pen += rate * since;
            if c.pen <= 0.0 {
                c.driven = 0.0;
                continue;
            }
            let rub = c.along.dot(b.v - a.v) + c.arm[0] * a.w + c.arm[1] * b.w;
            c.driven = hits.strike(Hit::RoundRattle, c.driven, c.pen, rate, rub, c.m, || at_x(self.rounds[c.on[1]].x, c.at));
            let push = (c.k * c.driven + c.damping * rate).max(0.0);
            let drag = slip(rub, c.mu * push, c.mt);
            let (push, drag) = (push * c.times, drag * c.times);
            on_tube += c.tube * push;
            let mut bear = |i: usize, way: f64| {
                let m = &mut all[c.on[i]];
                m.f += c.push[i] * push + c.along * (way * drag);
                m.t += c.twist[i] * push - c.arm[i] * drag;
                m.lat += c.lat * push;
            };
            bear(0, 1.0);
            bear(1, -1.0);
        }
        let mut load = TubeLoad { mag: on_tube + all[TUBE].f.dot(col.down), follower: all[FOLLOWER].f.dot(col.down) };
        if let Some(b) = &mut self.bulk {
            let top = b.n - 1;
            for i in [0, top] {
                b.body.push(self.rounds[i].c, all[i].f);
                b.body.t += all[i].t;
            }
            let drag = b.yields(col.down, [0, top].map(|i| all[i].f.dot(col.down)), all[top].lat, tube.v);
            b.body.f -= col.down * drag;
            load.mag += drag;
        }
        for (c, m) in self.rounds[lone..n].iter_mut().zip(&all[lone..]) {
            let drag = roll(m.v.dot(col.down) - tube.v, m.lat, c.m);
            c.f += m.f - col.down * drag;
            c.t += m.t;
            load.mag += drag;
        }
        load
    }

    /// Steel walls hold whatever the blow: a round knocked past their give is put back against them.
    fn hold(&mut self, s: &Spec, col: &Column, tube: &Tube) {
        let (sm, ck) = (&s.magazine, &s.cartridge);
        let home = col.lip + col.down * tube.at;
        let vm = col.down * tube.v;
        let bottom = (tube.follower - tube.at).max(0.0);
        let put_back = |c: &Cart, by: &mut Cart| {
            let d = (c.head() - home).dot(col.down);
            let behind = col.rear - c.at(0.0, ck.rim_r).dot(col.across);
            let ahead = if d > sm.front_wall_drop && !c.round.spent { c.at(ck.nose_z, 0.0).dot(col.across) + ck.nose_r - col.front } else { 0.0 };
            for (out, n) in [(behind, -col.across), (ahead, col.across), (d - bottom, col.down)] {
                if out > GIVE {
                    by.c -= n * (out - GIVE);
                    by.v -= n * (by.v - vm).dot(n).max(0.0);
                }
            }
        };
        if let Some(b) = &mut self.bulk {
            for i in [0, b.n - 1] {
                b.set(col.down, i, &mut self.rounds[i]);
                put_back(&self.rounds[i], &mut b.body);
                b.set(col.down, i, &mut self.rounds[i]);
            }
        }
        let lone = self.lone();
        for c in &mut self.rounds[lone..self.n] {
            put_back(&c.clone(), c);
        }
    }

    /// Find every place where something in the magazine touches or may do so within the base step.
    fn look(&mut self, s: &Spec, col: &Column, tube: &Tube) {
        let (sm, ck) = (&s.magazine, &s.cartridge);
        let home = col.lip + col.down * tube.at;
        let depth = |c: &Cart| (c.head() - home).dot(col.down);
        let n = self.n;
        self.follow(col);
        if let Some(b) = &mut self.bulk {
            let top = b.n - 1;
            // What the gun does to the top round goes to that round alone.
            if depth(&self.rounds[top]) < sm.taper + LEAVE || b.n == n {
                self.bulk = (top > 1).then(|| Bulk::of(ck, col, &self.rounds[..top]));
            }
        }
        self.hold(s, col, tube);
        let lone = self.lone();
        let mut slopes = [0.0; MAX];
        for (c, wall) in self.rounds[lone..n].iter_mut().zip(&mut slopes[lone..]) {
            let (half, slope) = col.half(s, depth(c));
            c.x = c.side * half;
            *wall = slope;
        }

        let (touches, driven) = (&mut self.touches, &self.driven);
        let mut add = |c: Touch| {
            if c.pen > -NEAR {
                touches.push(Touch { driven: driven[c.slot] as f64, ..c });
            }
        };
        let line = col.lip + col.down * tube.follower - col.n * ck.rim_r;
        let inv = col.n.dot(col.down).powi(2) * tube.follower_inv;
        let c = &self.rounds[0];
        for (i, t) in [(0, 0.0008), (1, 0.0172)] {
            let p = c.at(t, -side(ck, c, t));
            add(Touch::wall(0, c, FOLLOWER, spot::NEIGHBOUR + i, p, col.n, (line - p).dot(col.n), inv, 1.0));
        }
        for i in lone.max(1)..n {
            let (lo, up) = (&self.rounds[i - 1], &self.rounds[i]);
            for (j, meet) in meets(ck, lo, up).into_iter().enumerate() {
                let Some(m) = meet else { continue };
                let (wedge_up, wedge_lo) = (m.aside * up.side * slopes[i], -m.aside * lo.side * slopes[i - 1]);
                let mass = 1.0 / (up.minv(m.at, m.n) + lo.minv(m.at, m.n));
                let (k, damping) = Hit::RoundRattle.springs(mass);
                let arms = |of: DVec2| [-(m.at - lo.c).perp_dot(of), (m.at - up.c).perp_dot(of)];
                add(Touch {
                    on: [i - 1, i],
                    slot: i * PLACES + spot::NEIGHBOUR as usize + j,
                    pen: m.pen,
                    driven: 0.0,
                    at: m.at,
                    push: [col.down * wedge_lo - m.n * m.tilt, col.down * wedge_up + m.n * m.tilt],
                    twist: arms(m.n * m.tilt),
                    tube: -(wedge_up + wedge_lo),
                    along: up.a,
                    arm: arms(up.a),
                    mu: 0.14,
                    lat: m.aside.abs(),
                    times: 1.0,
                    m: mass,
                    mt: mass,
                    k,
                    damping,
                });
            }
        }
        // The lowest and the highest round of the bulk meet the walls, each for half of it, or for as much as the
        // bulk weighs there if that is less: out at its ends it turns away.
        let ends = (lone > 0).then(|| [0, lone - 1]);
        for i in ends.into_iter().flatten().chain(lone..n) {
            let c = &self.rounds[i];
            let times = |p: DVec2, across: DVec2| match &self.bulk {
                Some(b) if i < lone => (c.minv(p, across) / b.body.minv(p, across)).min(0.5 * lone as f64),
                _ => 1.0,
            };
            let d = depth(c);
            let top = c.at(0.0, ck.rim_r);
            add(Touch::wall(i, c, TUBE, spot::REAR, top, col.across, col.rear - top.dot(col.across), 0.0, times(top, col.across)));
            // The front wall is lower than the lips.
            if d > sm.front_wall_drop && i + 1 < n && !c.round.spent {
                let p = c.at(ck.nose_z, 0.0) + col.across * ck.nose_r;
                add(Touch::wall(i, c, TUBE, spot::FRONT, p, -col.across, p.dot(col.across) - col.front, 0.0, times(p, col.across)));
            }
        }
        for (i, c) in self.rounds[..n].iter().enumerate().skip(lone) {
            if let Some((way, over)) = tipped(c, col.a, if i + 1 < n { 1.0 } else { depth(c) }, sm.front_wall_drop) {
                let m = c.it / (ARM * ARM);
                let (k, damping) = Hit::RoundRattle.springs(m);
                let rest = Touch::wall(i, c, TUBE, RIB, c.c, DVec2::ZERO, over, 0.0, 1.0);
                add(Touch { twist: [0.0, -way * ARM], arm: [0.0; 2], mu: 0.0, m, mt: m, k, damping, ..rest });
            }
        }
        let c = &self.rounds[n - 1];
        for (i, at, pen) in under_lips(ck, sm.lip_front, col, c, home) {
            add(Touch::wall(n - 1, c, TUBE, spot::LIPS + i, at, -col.n, pen, tube.inv, 1.0));
        }
    }

    /// Before the rounds are looked at again: remember how deep each place was driven in.
    pub(crate) fn blink(&mut self) {
        self.driven = [0.0; SLOTS];
        for c in self.touches.drain(..) {
            self.driven[c.slot] = c.driven as f32;
        }
    }

    /// The top round goes its own way, and takes along how it bears on the one below.
    pub(crate) fn pop(&mut self, hits: &mut Hits) -> Cart {
        self.n -= 1;
        let c = self.rounds[self.n];
        self.blink();
        for i in 0..3 {
            let slot = self.n * PLACES + spot::NEIGHBOUR as usize + i;
            hits.know(c.key(spot::NEIGHBOUR + i as u32), self.driven[slot]);
        }
        c
    }

    /// The top round has been pushed out from under the lips.
    pub(crate) fn top_free(&self, s: &Spec, col: &Column, at: f64) -> bool {
        self.n > 0 && {
            let c = &self.rounds[self.n - 1];
            (c.head() - col.lip - col.down * at).dot(col.a) > s.magazine.lip_front && c.rail == Rail::Front
        }
    }
}

const ARM: f64 = 0.012;

/// The ribs of the tube keep a round lengthwise. Near the mouth, above `drop`, it has room to tip. Returns the way
/// it has tipped and how far past that room, at the arm the ribs have.
fn tipped(c: &Cart, along: DVec2, depth: f64, drop: f64) -> Option<(f64, f64)> {
    let (sin, cos) = (along.perp_dot(c.a), along.dot(c.a));
    // Nowhere near the sine of 0.12.
    if sin.abs() < 0.06 && cos > 0.0 {
        return None;
    }
    let tip = libm::atan2(sin, cos);
    let room = 0.12 + 0.7 * (1.0 - (depth - drop) / 0.006).clamp(0.0, 1.0);
    Some((tip.signum(), (tip.abs() - room) * ARM))
}

pub(crate) fn ribs(hits: &mut Hits, c: &mut Cart, along: DVec2, depth: f64, drop: f64) {
    let Some((way, over)) = tipped(c, along, depth, drop) else { return };
    let n = hits.press_shared(c.key(spot::RIBS), Hit::RoundRattle, over, way * c.w * ARM, 0.0, c.it / (ARM * ARM), at_x(c.x, c.c));
    c.t -= way * n * ARM;
}

/// Where the feed lips reach over the top round, and how far it has come into them.
fn under_lips(ck: &Cartridge, front: f64, col: &Column, c: &Cart, home: DVec2) -> impl Iterator<Item = (u32, DVec2, f64)> {
    let roof = home + col.n * ck.rim_r;
    let ahead = (c.head() - home).dot(col.a);
    let t0 = (-0.001 - ahead).max(0.0);
    let t1 = (front - ahead).min(ck.shoulder_z);
    let places = [(0, t0), (1, t1)].map(|(i, t)| {
        let p = c.at(t, hull(ck, c.round.spent, t));
        (i, p, (p - roof).dot(col.n))
    });
    places.into_iter().filter(move |_| t1 > t0)
}

/// Feed lips over the top round. Returns their load along the tube.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lips(ck: &Cartridge, front: f64, col: &Column, hits: &mut Hits, c: &mut Cart, home: DVec2, vm: DVec2, inv: f64) -> f64 {
    let mut load = 0.0;
    for (i, p, pen) in under_lips(ck, front, col, &c.clone(), home) {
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

#[derive(Clone)]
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

    pub fn add_cart(&mut self, c: &Cart) {
        let (axis, pos) = match &c.fly {
            Some(f) => (f.rot * DVec3::Z, f.pos),
            None => (at_x(0.0, c.a), at_x(c.x, c.c)),
        };
        // Every direction across a cartridge is alike.
        let long = axis * (c.ia - c.it);
        self.add(c.m, pos, DMat3::from_cols(long * axis.x, long * axis.y, long * axis.z) + DMat3::from_diagonal(DVec3::splat(c.it)));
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
