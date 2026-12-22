//! The pump shotgun. Two bars tie the fore-end to a carrier under the bolt. The carrier's cam works a block that
//! locks the bolt to the barrel, and a rail on the right bar works the lifter. Only a hand moves the fore-end.

mod action;
mod feed;
mod spec;
mod tube;

pub use spec::{ShotgunSpec, SHOTGUN_JSON};

use crate::cart::{at_x, p2, pitch, turn, zy, Cart, Hook, Rail, Round};
use crate::core::{lever, slider, Coord, Core, Inputs, Loose, Output, Row, Side, Works};
use crate::events::{Event, Part};
use crate::magazine::{Accumulator, MassProps};
use crate::shot::Shot;
use glam::{DMat3, DQuat, DVec2, DVec3};
use std::sync::Arc;

/// One-dimensional parts. Every coordinate is measured against the frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub(crate) enum D {
    /// Fore-end with its bars, 0 forward, negative rearward.
    Forend,
    /// Forward, 0 locked.
    Carrier,
    /// Forward, 0 locked.
    Bolt,
    /// Block in the bolt, 0 up in the barrel's notch, negative down.
    Block,
    /// Tip, forward positive, 0 flush with a closed bolt face.
    Pin,
    /// Claw outward positive.
    Extractor,
    /// Blade along the left wall, pushed rearward negative.
    Ejector,
    /// Front up positive, 0 down.
    Lifter,
    /// On the lifter, 0 against its stop, folded rearward positive.
    Dog,
    /// Holds the first shell in the tube, outward positive.
    Latch,
    /// Holds the second one while the first is on its way, outward positive.
    Stop,
    /// Cocked positive.
    Hammer,
    /// Nose away from the hammer positive.
    Sear,
    /// Pulled positive.
    Trigger,
    /// Link between trigger and sear, pushed clear of the sear positive.
    Disc,
    /// Behind the left bar, 0 up, negative down.
    ActionLock,
    /// 0 safe.
    Safety,
    /// Its rear face, forward positive.
    Follower,
}
const PARTS: usize = 18;
/// Shells ahead of the first one in the tube follow the parts, nearest first.
const N: usize = PARTS + tube::MAX;

impl Coord for D {
    #[inline(always)]
    fn at(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug)]
struct Sides {
    /// Hammer behind the sear's nose.
    full: Side,
    /// Link behind the sear's tab.
    tab: Side,
    /// Block in front of the barrel's notch.
    lugs: Side,
    /// Left bar in front of the action lock.
    bar: Side,
    /// Tag of the shell whose head stands before the latch, and before the stop.
    held: [Option<u8>; 2],
    /// Tag of the shell whose head has been in front of the ejector.
    kick: Option<u8>,
}

#[derive(Clone)]
pub struct Shotgun {
    pub spec: Arc<ShotgunSpec>,
    k: Core<N>,
    sides: Sides,
    sear_grip: f64,
    lock_grip: f64,
    tube_grip: f64,
    breech: f64,
    through_lugs: f64,
    /// First shell in the tube. Those ahead of it are coordinates.
    top: Option<Cart>,
    below: [Round; tube::MAX],
    n: usize,
    loose: [Option<Cart>; 4],
    shot: Option<Shot>,
}

impl Shotgun {
    /// Parts in the order of `parts` in the spec.
    pub const PARTS: &'static [Part] = &[
        Part::Barrel, Part::Forend, Part::Carrier, Part::Bolt, Part::LockBlock, Part::FiringPin, Part::Extractor, Part::Ejector,
        Part::Lifter, Part::LifterDog, Part::ShellLatch, Part::ShellStop, Part::Hammer, Part::Sear, Part::Trigger, Part::Disconnector, Part::ActionLock,
        Part::Safety, Part::Follower, Part::MagSpring,
    ];

    /// An empty gun, action closed, hammer down, on fire.
    pub fn new(spec: Arc<ShotgunSpec>, seed: u64) -> Shotgun {
        let s = &spec;
        let mut k = Core::new(seed);
        k.q[D::Pin.at()] = -s.firing_pin.rest;
        k.q[D::Safety.at()] = s.safety.travel;
        k.q[D::ActionLock.at()] = -s.action_lock.lift;
        k.q[D::Disc.at()] = s.disconnector.off;
        k.q[D::Sear.at()] = s.hammer.hook_depth / s.sear.nose_r;
        k.q[D::Stop.at()] = s.stop.open;
        k.q[D::Follower.at()] = s.tube.follower_z;
        let mut gun = Shotgun {
            k,
            sides: Sides { full: Side::Past, tab: Side::Past, lugs: Side::Behind, bar: Side::Past, held: [None; 2], kick: None },
            sear_grip: 0.0,
            lock_grip: 0.0,
            tube_grip: 0.0,
            breech: 0.0,
            through_lugs: 0.0,
            top: None,
            below: [Round::live(0.0); tube::MAX],
            n: 0,
            loose: [None; 4],
            shot: None,
            spec,
        };
        gun.k.props = gun.weigh();
        gun
    }

    /// `count` shells in the tube, held by the latch.
    pub fn with_shells(mut self, count: usize, seed: u64) -> Shotgun {
        let s = self.spec.clone();
        let mut rng = crate::magazine::Rng::new(seed);
        let count = count.min(s.tube.capacity as usize);
        let long = s.cartridge.length;
        let mut roll = || Round::live(rng.unit() * std::f64::consts::TAU);
        if count > 0 {
            let mut c = Cart::new(&s.cartridge, roll(), 1.0, p2(s.latch.z, s.tube_line()), DVec2::X);
            self.k.welcome(&mut c);
            self.sides.held[0] = Some(c.tag);
            self.top = Some(c);
        }
        self.n = count.saturating_sub(1);
        for i in 0..self.n {
            self.below[i] = roll();
            self.k.q[PARTS + i] = s.latch.z + (i + 1) as f64 * long;
        }
        if count > 0 {
            self.k.q[D::Follower.at()] = s.latch.z + count as f64 * long;
        }
        self.k.wake();
        self.k.props = self.weigh();
        self
    }

    /// A live shell in the chamber under a closed bolt.
    pub fn with_chambered(mut self, round: Round) -> Shotgun {
        let mut c = Cart::new(&self.spec.cartridge, round, 1.0, p2(2.0e-5, 0.0), DVec2::X);
        c.hook = Hook::Under;
        self.k.welcome(&mut c);
        self.loose[0] = Some(c);
        self.k.wake();
        self.k.props = self.weigh();
        self
    }

    pub fn with_hammer_cocked(mut self) -> Shotgun {
        self.k.q[D::Hammer.at()] = self.spec.hammer.cock + 1.0e-4;
        self.k.q[D::Sear.at()] = 0.0;
        self.k.q[D::Disc.at()] = 0.0;
        self.k.q[D::ActionLock.at()] = 0.0;
        self.sides.full = Side::Behind;
        self.sides.tab = Side::Behind;
        self.sides.bar = Side::Behind;
        self.k.wake();
        self
    }

    /// Advance one base step of 1/6000 s.
    pub fn step(&mut self, inp: &Inputs) -> Output {
        self.advance(inp)
    }

    /// Offer a shell to the loading port, by the pose of its head and its velocity. It is taken when its nose is
    /// in the mouth of the port, under the lifter, and points at the tube.
    pub fn offer_round(&mut self, round: Round, pos: DVec3, rot: DQuat, vel: DVec3) -> bool {
        let s = self.spec.clone();
        let fwd = rot * DVec3::Z;
        let a = p2(fwd.z, fwd.y).normalize_or_zero();
        let nose = pos + fwd * s.cartridge.length;
        let lined = fwd.x.abs() < 0.2 && a.x > 0.8 && a.y > -0.1 && pos.x.abs().max(nose.x.abs()) < 0.005;
        let mouth = nose.y > s.lifter.under - 0.012 && nose.y < s.tube.y && nose.z > s.loading.z_rear + 0.02 && nose.z < s.tube.mouth_z;
        let taken = self.loose.iter().flatten().any(|c| c.rail == Rail::Under);
        let slot = self.loose.iter().position(|c| c.is_none());
        let (true, true, false, Some(slot)) = (lined, mouth, taken || round.spent, slot) else { return false };
        let mut c = Cart::new(&s.cartridge, round, 1.0, zy(pos), a);
        c.v = zy(vel);
        c.rail = Rail::Under;
        self.k.welcome(&mut c);
        self.loose[slot] = Some(c);
        self.k.wake();
        self.k.props = self.weigh();
        true
    }

    /// The shell a hand is pushing into the port, as it moves against the frame. `Inputs::magazine` pushes at its
    /// centre and `Inputs::tilt` turns it.
    pub fn round_in_port(&self) -> Option<Loose<Round>> {
        self.loose.iter().flatten().find(|c| c.rail == Rail::Under).map(|c| {
            let (pos, rot) = c.pose();
            Loose { what: c.round, pos, rot, vel: at_x(0.0, c.v), ang: DVec3::NEG_X * c.w }
        })
    }

    pub fn mass_props(&self) -> MassProps {
        self.k.props
    }

    pub fn events(&self) -> &[Event] {
        &self.k.hits.list
    }

    /// True while nothing inside moves and the step is almost free.
    pub fn is_asleep(&self) -> bool {
        self.k.is_asleep()
    }

    /// Trigger pad position in gun axes, and its velocity relative to the frame.
    pub fn trigger_pad(&self) -> (DVec3, DVec3) {
        let (p, _) = self.spec.trigger.pad(self.k.q[D::Trigger.at()]);
        (p, DVec3::new(self.k.v[D::Trigger.at()], 0.0, 0.0).cross(p - self.spec.trigger.pivot))
    }

    /// Fore-end: 0 forward, negative rearward, and its speed.
    pub fn forend(&self) -> (f64, f64) {
        self.k.get(D::Forend)
    }

    pub fn bolt(&self) -> (f64, f64) {
        self.k.get(D::Bolt)
    }

    /// Height of the locking block, 0 up in its notch.
    pub fn block(&self) -> f64 {
        self.k.q[D::Block.at()]
    }

    /// How far the shell latch and the shell stop stand aside.
    pub fn latches(&self) -> [f64; 2] {
        [D::Latch, D::Stop].map(|d| self.k.q[d.at()])
    }

    pub fn lifter(&self) -> (f64, f64) {
        self.k.get(D::Lifter)
    }

    pub fn hammer(&self) -> (f64, f64) {
        self.k.get(D::Hammer)
    }

    pub fn pressure(&self) -> f64 {
        self.shot.as_ref().map_or(0.0, |s| s.pressure)
    }

    /// Base of the wad while the load is in the bore.
    pub fn bullet(&self) -> Option<DVec3> {
        self.shot.as_ref().filter(|s| s.in_bore()).map(|s| DVec3::Z * (self.spec.cartridge.bullet_base + s.z))
    }

    pub fn is_cocked(&self) -> bool {
        self.sides.full == Side::Behind
    }

    pub fn is_safe(&self) -> bool {
        self.k.q[D::Safety.at()] < self.spec.safety.free
    }

    /// The fore-end cannot come back: the hammer is cocked and nobody presses the release.
    pub fn is_locked(&self) -> bool {
        self.sides.bar == Side::Behind
    }

    /// Nothing holds a pump open but the hand.
    pub fn locked_open(&self) -> bool {
        false
    }

    pub fn in_battery(&self) -> bool {
        self.sides.lugs == Side::Behind && self.k.q[D::Block.at()] > -0.0005
    }

    /// The shell in line with the chamber, if any.
    pub fn chambered(&self) -> Option<Round> {
        self.loose.iter().flatten().find(|c| c.fly.is_none() && c.head().y > -0.006 && c.at(c.len(&self.spec.cartridge), 0.0).x > 0.01).map(|c| c.round)
    }

    pub fn extractor_holds(&self) -> bool {
        self.loose.iter().flatten().any(|c| c.hook == Hook::Under)
    }

    /// Shells in the tube.
    pub fn magazine_count(&self) -> usize {
        self.n + self.top.is_some() as usize
    }

    /// Every shell in the gun with its head centre and rotation in gun axes.
    pub fn rounds(&self) -> impl Iterator<Item = (Round, DVec3, DQuat)> + '_ {
        let line = self.spec.tube_line();
        let below = (0..self.n).map(move |i| {
            let r = self.below[i];
            (r, DVec3::new(0.0, line, self.k.q[PARTS + i]), DQuat::from_rotation_z(r.roll))
        });
        let carts = self.top.iter().chain(self.loose.iter().flatten()).map(|c| {
            let (p, q) = c.pose();
            (c.round, p, q)
        });
        below.chain(carts)
    }

    /// Compression 0 to 1 of the magazine spring.
    pub fn springs(&self) -> [f64; 1] {
        let t = &self.spec.tube;
        [(self.k.q[D::Follower.at()] - t.follower_z) / (t.z_end - t.solid - t.follower_length - t.follower_z)]
    }

    /// Where the dog turns on the lifter.
    fn dog_pivot(&self, lift: f64) -> DVec2 {
        let (l, d) = (&self.spec.lifter, &self.spec.dog);
        zy(l.pivot) + turn(lift).rotate(zy(d.pivot) - zy(l.pivot))
    }

    /// Pose of a part in gun axes, `None` for parts this gun lacks.
    pub fn part_pose(&self, part: Part) -> Option<(DVec3, DQuat)> {
        let s = &*self.spec;
        let q = |d: D| self.k.q[d.at()];
        let up = |a: f64| pitch(turn(a));
        let along = |z: f64| (DVec3::Z * z, DQuat::IDENTITY);
        let bolt = q(D::Bolt);
        // The latches are springy arms, pinned at the rear.
        let arm = |l: &spec::Latch, open: f64| (l.pivot, DQuat::from_rotation_y(open * l.x_free.signum() / (l.z - l.pivot.z)));
        Some(match part {
            Part::Barrel => along(0.0),
            Part::Forend => along(q(D::Forend)),
            Part::Carrier => along(q(D::Carrier)),
            Part::Bolt => along(bolt),
            Part::LockBlock => (DVec3::new(0.0, q(D::Block), s.lock.z + bolt), DQuat::IDENTITY),
            Part::FiringPin => along(q(D::Pin)),
            Part::Extractor => {
                let e = &s.extractor;
                (e.pivot + DVec3::Z * bolt, DQuat::from_rotation_y(-q(D::Extractor) / (e.hook_z - e.pivot.z)))
            }
            Part::Ejector => (s.ejector.tip + DVec3::Z * q(D::Ejector), DQuat::IDENTITY),
            Part::Lifter => (s.lifter.pivot, up(q(D::Lifter))),
            Part::LifterDog => (at_x(s.dog.pivot.x, self.dog_pivot(q(D::Lifter))), up(q(D::Lifter) - q(D::Dog))),
            Part::ShellLatch => arm(&s.latch, q(D::Latch)),
            Part::ShellStop => arm(&s.stop, q(D::Stop)),
            Part::Hammer => (s.hammer.pivot, up(q(D::Hammer))),
            Part::Sear => (s.sear.pivot, up(-q(D::Sear))),
            Part::Trigger => (s.trigger.pivot, up(-q(D::Trigger))),
            Part::Disconnector => {
                let r = s.trigger.bar_r;
                (s.trigger.pivot + DVec3::new(0.0, r - q(D::Disc), r * q(D::Trigger)), DQuat::IDENTITY)
            }
            Part::ActionLock => (s.action_lock.pivot, up(q(D::ActionLock) / (s.action_lock.z - s.action_lock.pivot.z))),
            Part::Safety => (s.safety.at + DVec3::X * q(D::Safety), DQuat::IDENTITY),
            Part::Follower => (DVec3::new(0.0, s.tube.y, q(D::Follower)), DQuat::IDENTITY),
            Part::MagSpring => (DVec3::new(0.0, s.tube.y, s.tube.z_end), DQuat::IDENTITY),
            _ => return None,
        })
    }
}

impl Works<N> for Shotgun {
    const CRAWL: [f64; N] = {
        let mut c = [3.0e-3; N];
        let turning = [D::Lifter, D::Dog, D::Hammer, D::Sear, D::Trigger];
        let mut i = 0;
        while i < turning.len() {
            c[turning[i] as usize] = 0.25;
            i += 1;
        }
        c
    };

    fn core(&self) -> &Core<N> {
        &self.k
    }

    fn core_mut(&mut self) -> &mut Core<N> {
        &mut self.k
    }

    fn split(&mut self) -> (&mut Core<N>, impl Iterator<Item = &mut Cart>) {
        (&mut self.k, self.top.iter_mut().chain(self.loose.iter_mut().flatten()))
    }

    fn rows(&mut self) {
        let s = self.spec.clone();
        let dog = self.dog_pivot(self.k.q[D::Lifter.at()]);
        let k = &mut self.k;
        let q = k.q;
        let (z, y) = (DVec2::X, DVec2::Y);
        let mut put = |i: D, r: (Row, f64), at: DVec2| {
            k.u[i.at()] = r.0;
            k.d[i.at()] = r.1;
            k.at[i.at()] = at;
        };
        let mut slide = |i: D, mass: f64, dir: DVec2, at: DVec2| put(i, slider(mass, dir, at), at);
        let b = q[D::Bolt.at()];
        slide(D::Forend, s.forend.mass, z, zy(s.forend.com) + z * q[D::Forend.at()]);
        slide(D::Carrier, s.carrier.mass, z, zy(s.carrier.com) + z * q[D::Carrier.at()]);
        slide(D::Bolt, s.bolt.mass + s.extractor.mass + s.lock.mass, z, zy(s.bolt.com) + z * b);
        slide(D::Block, s.lock.mass, y, p2(s.lock.z + b, q[D::Block.at()]));
        slide(D::Pin, s.firing_pin.mass, z, z * (q[D::Pin.at()] - 0.5 * s.firing_pin.length));
        slide(D::Ejector, s.ejector.mass, z, zy(s.ejector.tip) + z * (q[D::Ejector.at()] - 0.02));
        slide(D::Disc, s.disconnector.mass, -y, p2(s.trigger.pivot.z + 0.01, s.trigger.pivot.y + s.trigger.bar_r));
        slide(D::ActionLock, s.action_lock.mass, y, p2(s.action_lock.z, s.action_lock.pivot.y));
        let t = &s.tube;
        // A third of a spring's mass moves with its free end, here and in `weigh`.
        slide(D::Follower, t.follower_mass + t.spring_mass / 3.0, z, p2(q[D::Follower.at()] + 0.5 * t.follower_length, t.y));
        put(D::Hammer, hammer_row(&s, q[D::Hammer.at()]), zy(s.hammer.pivot));
        put(D::Lifter, lifter_row(&s, q[D::Lifter.at()]), zy(s.lifter.pivot));
        let hang = turn(q[D::Lifter.at()] - q[D::Dog.at()]).rotate(p2(0.0, -0.4 * s.dog.length));
        put(D::Dog, lever(s.dog.mass, s.dog.inertia, dog, hang, -1.0), dog);
        put(D::Sear, lever(s.sear.mass, s.sear.inertia, zy(s.sear.pivot), p2(0.004, 0.002), -1.0), zy(s.sear.pivot));
        put(D::Trigger, lever(s.trigger.mass, s.trigger.inertia, zy(s.trigger.pivot), p2(0.0, -0.008), -1.0), zy(s.trigger.pivot));
        // These move sideways.
        put(D::Extractor, (Row::ZERO, s.extractor.eff_mass), DVec2::ZERO);
        put(D::Latch, (Row::ZERO, s.latch.mass), DVec2::ZERO);
        put(D::Stop, (Row::ZERO, s.stop.mass), DVec2::ZERO);
        put(D::Safety, (Row::ZERO, s.safety.mass), DVec2::ZERO);
        for i in 0..tube::MAX {
            let j = PARTS + i;
            k.on[j] = i < self.n;
            if k.on[j] {
                let (m, com) = tube::heft(&s.cartridge, &self.below[i]);
                let at = p2(q[j] + com, s.tube_line());
                (k.u[j], k.d[j]) = slider(m, z, at);
                k.at[j] = at;
            }
        }
    }

    fn row(&self, i: usize, q: f64) -> Option<Row> {
        const HAMMER: usize = D::Hammer as usize;
        const LIFTER: usize = D::Lifter as usize;
        match i {
            HAMMER => Some(hammer_row(&self.spec, q).0),
            LIFTER => Some(lifter_row(&self.spec, q).0),
            _ => None,
        }
    }

    fn touch(&mut self, inp: &Inputs) {
        let s = self.spec.clone();
        let k = &mut self.k;
        if inp.finger != 0.0 {
            let (p, arm) = s.trigger.pad(k.q[D::Trigger.at()]);
            k.add(D::Trigger, inp.finger * arm);
            k.external(p, DVec3::NEG_Z * inp.finger);
        }
        if let Some((f, p)) = inp.slide {
            k.add(D::Forend, f.z);
            k.external(p, f);
        }
        if inp.slide_stop != 0.0 {
            k.add(D::ActionLock, -inp.slide_stop);
            k.external(s.action_lock.thumb, DVec3::NEG_X * inp.slide_stop);
        }
        if inp.decocker != 0.0 {
            k.add(D::Safety, inp.decocker);
            k.external(s.safety.at, DVec3::X * inp.decocker);
        }
        if inp.magazine != DVec3::ZERO || inp.tilt != 0.0 {
            if let Some(c) = self.loose.iter_mut().flatten().find(|c| c.rail == Rail::Under && c.fly.is_none()) {
                c.push(c.c, zy(inp.magazine));
                c.t += inp.tilt;
                self.k.external(at_x(c.x, c.c), inp.magazine);
                self.k.ext.1 -= DVec3::X * inp.tilt;
            }
        }
    }

    fn forces(&mut self, inp: &Inputs, out: &mut Output) {
        self.action();
        self.fire_control();
        self.lifter_works();
        self.tube();
        self.feeding();
        self.shoot(inp, out);
        self.flying();
    }

    fn weigh(&self) -> MassProps {
        let s = &*self.spec;
        let q = |d: D| self.k.q[d.at()];
        let mut acc = Accumulator::new();
        let small = |m: f64, r: f64| DMat3::from_diagonal(DVec3::splat(m * r * r));
        // A round bar along the bore: length and radius.
        let bar = |m: f64, l: f64, r: f64| {
            let across = m * (l * l / 12.0 + r * r / 4.0);
            DMat3::from_diagonal(DVec3::new(across, across, 0.5 * m * r * r))
        };
        let on_axis = |z: f64| DVec3::Z * z;
        let b = q(D::Bolt);
        acc.add(s.frame.mass, s.frame.com, DMat3::from_diagonal(s.frame.inertia));
        acc.add(s.forend.mass, s.forend.com + on_axis(q(D::Forend)), bar(s.forend.mass, 0.26, 0.022));
        acc.add(s.carrier.mass, s.carrier.com + on_axis(q(D::Carrier)), bar(s.carrier.mass, 0.035, 0.011));
        acc.add(s.bolt.mass + s.extractor.mass, s.bolt.com + on_axis(b), bar(s.bolt.mass, 0.1, 0.011));
        acc.add(s.lock.mass, DVec3::new(0.0, q(D::Block), s.lock.z + b), small(s.lock.mass, 0.008));
        acc.add(s.firing_pin.mass, on_axis(q(D::Pin) - 0.5 * s.firing_pin.length), bar(s.firing_pin.mass, s.firing_pin.length, 0.002));
        acc.add(s.ejector.mass, s.ejector.tip + on_axis(q(D::Ejector) - 0.02), small(s.ejector.mass, 0.012));
        let lifted = zy(s.lifter.pivot) + turn(q(D::Lifter)).rotate(zy(s.lifter.com) - zy(s.lifter.pivot));
        acc.add(s.lifter.mass, at_x(0.0, lifted), bar(s.lifter.mass, 0.1, 0.01));
        acc.add(s.dog.mass, at_x(s.dog.pivot.x, self.dog_pivot(q(D::Lifter))), small(s.dog.mass, 0.005));
        for l in [&s.latch, &s.stop] {
            acc.add(l.mass, DVec3::new(l.x_free, l.pivot.y, 0.5 * (l.z + l.pivot.z)), bar(l.mass, 0.09, 0.003));
        }
        let up = turn(q(D::Hammer)).perp();
        acc.add(s.hammer.mass, at_x(0.0, zy(s.hammer.pivot) + up * s.hammer.com_r), small(s.hammer.mass, 0.014));
        acc.add(s.sear.mass, s.sear.pivot, small(s.sear.mass, 0.008));
        acc.add(s.trigger.mass, s.trigger.pivot - DVec3::Y * 0.008, small(s.trigger.mass, 0.012));
        acc.add(s.disconnector.mass, s.trigger.pivot + DVec3::new(0.0, s.trigger.bar_r - q(D::Disc), 0.01), small(s.disconnector.mass, 0.008));
        acc.add(s.action_lock.mass, DVec3::new(s.action_lock.x, s.action_lock.pivot.y + q(D::ActionLock), s.action_lock.z), small(s.action_lock.mass, 0.012));
        acc.add(s.safety.mass, s.safety.at, small(s.safety.mass, 0.008));
        let t = &s.tube;
        let f = q(D::Follower);
        acc.add(t.follower_mass + t.spring_mass / 3.0, DVec3::new(0.0, t.y, f + 0.5 * t.follower_length), bar(t.follower_mass, t.follower_length, t.r));
        let free = t.z_end - f - t.follower_length;
        acc.add(2.0 / 3.0 * t.spring_mass, DVec3::new(0.0, t.y, t.z_end - 0.5 * free), bar(t.spring_mass, free, t.r));
        for i in 0..self.n {
            tube::weigh(s, &self.below[i], self.k.q[PARTS + i], &mut acc);
        }
        for c in self.top.iter().chain(self.loose.iter().flatten()) {
            acc.add_cart(c, DVec2::ZERO);
        }
        acc.finish()
    }

    fn release(&mut self, inp: &Inputs, out: &mut Output) {
        let s = self.spec.clone();
        for slot in &mut self.loose {
            let Some(c) = slot else { continue };
            // A hull is long, and turns about a point near its head: outside means that its far end is out too.
            let reach = c.com.max(c.len(&s.cartridge) - c.com) + s.cartridge.rim_r;
            let floor = s.loading.floor;
            // Out of the loading port, back into the hand or down to the ground. What hangs behind the port, under the
            // trigger group, is out already.
            let (rear, nose) = (s.loading.z_rear, c.at(c.len(&s.cartridge), 0.0));
            let tail = c.at(((rear - c.head().x) / c.a.x.max(1e-3)).clamp(0.0, c.len(&s.cartridge)), 0.0);
            if c.fly.is_none() && c.rail == Rail::Under && (nose.x < rear || tail.y.max(nose.y) < floor - 0.013) {
                c.take_off();
                out.rounds.push(c.leave(inp));
                *slot = None;
                continue;
            }
            let Some(f) = &c.fly else { continue };
            let p = f.pos;
            let ends = [-c.com, c.len(&s.cartridge) - c.com].map(|t| (p + f.rot * DVec3::Z * t).x + s.cartridge.rim_r);
            let beside = ends.into_iter().all(|x| x < s.port.x_out);
            if beside || p.x < s.port.x_out - reach || p.x > -s.port.x_out + reach || p.y > 0.03 + reach || p.y < floor - reach {
                out.rounds.push(c.leave(inp));
                *slot = None;
            }
        }
    }

    fn still(&self) -> bool {
        self.shot.is_none() && self.top.iter().chain(self.loose.iter().flatten()).all(|c| c.fly.is_none() && c.v.length() < 4.0e-3 && c.w.abs() < 0.6)
    }
}

fn hammer_row(s: &ShotgunSpec, q: f64) -> (Row, f64) {
    let h = &s.hammer;
    lever(h.mass, h.inertia, zy(h.pivot), turn(q).perp() * h.com_r, 1.0)
}

fn lifter_row(s: &ShotgunSpec, q: f64) -> (Row, f64) {
    let l = &s.lifter;
    lever(l.mass + s.dog.mass, l.inertia, zy(l.pivot), turn(q).rotate(zy(l.com) - zy(l.pivot)), 1.0)
}

impl Shotgun {
    /// Every part and shell, in mm and m/s, for traces.
    #[doc(hidden)]
    pub fn trace(&self) -> String {
        let q = |d: D| self.k.q[d.at()] * 1e3;
        let mut s = format!(
            "fore {:.1} car {:.1} bolt {:.1} v {:.1} lift {:.0} dog {:.0} latch {:.2} stop {:.2} ej {:.2} fol {:.1} n {}",
            q(D::Forend), q(D::Carrier), q(D::Bolt), self.k.v[D::Bolt.at()], q(D::Lifter), q(D::Dog), q(D::Latch), q(D::Stop), q(D::Ejector), q(D::Follower), self.n
        );
        for c in self.top.iter().chain(self.loose.iter().flatten()) {
            let (p, r) = c.pose();
            let (head, mouth) = (p * 1e3, (p + r * DVec3::Z * c.len(&self.spec.cartridge)) * 1e3);
            let v = c.fly.map_or(DVec3::new(0.0, c.v.y, c.v.x), |f| f.vel);
            s += &format!("\n    {}{} {:?}/{:?}{} head {head:.1} mouth {mouth:.1} v {v:.2}", c.tag, if c.round.spent { "x" } else { "" }, c.rail, c.hook, if c.fly.is_some() { " free" } else { "" });
        }
        s
    }
}
