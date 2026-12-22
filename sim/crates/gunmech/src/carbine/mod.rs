//! The carbine: a gas piston drives the carrier, the carrier's cam turns the bolt out of its lugs, and a
//! buffer behind both brings them back.

mod action;
mod feed;
mod spec;
mod tube;

pub use spec::{CarbineSpec, CARBINE_JSON};
pub use tube::CarbineMagazine;

use crate::cart::{at_x, p2, pitch, turn, zy, Cart, Hook, Round};
use crate::core::{lever, slider, Coord, Core, Inputs, Loose, Output, Row, Side, Works};
use crate::events::{Event, Part};
use crate::guns::AnyMagazine;
use crate::magazine::{Accumulator, Column, MassProps};
use crate::shot::Shot;
use glam::{DMat3, DQuat, DVec2, DVec3};
use std::sync::Arc;

/// One-dimensional parts. Every coordinate is measured against the frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub(crate) enum D {
    /// Forward, 0 in battery.
    Carrier,
    /// Forward, 0 locked in the barrel extension.
    Bolt,
    /// Bolt about the bore, 0 locked.
    Turn,
    /// Forward, 0 against a closed carrier.
    Buffer,
    /// Loose weights inside the buffer, forward, 0 at its rear end.
    Weights,
    /// Gas piston with its rod, 0 forward, negative rearward.
    Piston,
    /// Cocked positive.
    Hammer,
    /// Pulled positive.
    Trigger,
    /// Hook toward the hammer positive.
    Disc,
    /// 0 safe.
    Safety,
    /// Tip, forward positive, 0 flush with a closed bolt face.
    Pin,
    /// Claw outward positive.
    Extractor,
    /// Tip of the plunger, forward positive.
    Ejector,
    /// Tip of the bolt catch, up positive, 0 down.
    Catch,
    /// Down the tube.
    Follower,
    /// Down the well, 0 seated.
    Mag,
    /// Pressed positive.
    MagCatch,
    /// Charging handle, 0 forward, negative rearward.
    Handle,
    /// Its latch, open positive.
    Latch,
    /// Port cover, 0 closed.
    Cover,
}
const PARTS: usize = 20;
/// Rounds under the top one follow the parts, nearest first.
const N: usize = PARTS + tube::MAX;

impl Coord for D {
    #[inline(always)]
    fn at(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug)]
struct Sides {
    /// Hammer behind the trigger's nose, and behind the disconnector's hook.
    full: Side,
    disc: Side,
    /// Bolt lugs behind those of the barrel.
    lugs: Side,
    /// Bolt behind its catch.
    catch: Side,
    mag: Side,
    handle: Side,
}

#[derive(Clone)]
pub struct Carbine {
    pub spec: Arc<CarbineSpec>,
    col: Arc<Column>,
    k: Core<N>,
    sides: Sides,
    sear_grip: f64,
    lug_grip: f64,
    /// Force of the powder gas on the breech, and the share of it that the lugs carry.
    breech: f64,
    through_lugs: f64,
    rail_grip: f64,
    catch_grip: f64,
    /// A magazine is in the well. Its rounds live in `top` and in the coordinates after the parts.
    mag: bool,
    top: Option<Cart>,
    below: [Round; tube::MAX],
    n: usize,
    loose: [Option<Cart>; 3],
    shot: Option<Shot>,
    /// Energy of the gas over the piston, J.
    gas: f64,
}

impl Carbine {
    /// Parts in the order of `parts` in the spec.
    pub const PARTS: &'static [Part] = &[
        Part::Barrel, Part::Carrier, Part::Bolt, Part::FiringPin, Part::Extractor, Part::Ejector, Part::Buffer, Part::BufferSpring,
        Part::Piston, Part::PistonSpring, Part::Hammer, Part::Trigger, Part::Disconnector, Part::Safety, Part::BoltCatch, Part::MagCatch,
        Part::Handle, Part::HandleLatch, Part::Cover, Part::Magazine, Part::Follower, Part::MagSpring,
    ];

    /// An empty gun without a magazine, bolt closed, hammer down, on fire, its port cover shut.
    pub fn new(spec: Arc<CarbineSpec>, seed: u64) -> Carbine {
        let s = &spec;
        let mut k = Core::new(seed);
        k.q[D::Pin.at()] = -s.firing_pin.rest;
        k.q[D::Ejector.at()] = s.ejector.proud;
        k.q[D::Safety.at()] = s.safety.fire;
        k.q[D::Trigger.at()] = (s.hammer.hook_depth + s.sear.clear) / s.trigger.bar_r;
        k.q[D::Disc.at()] = k.q[D::Trigger.at()];
        let mut gun = Carbine {
            col: Arc::new(Column::of(&s.magazine, &s.cartridge)),
            k,
            sides: Sides { full: Side::Past, disc: Side::Past, lugs: Side::Behind, catch: Side::Past, mag: Side::Past, handle: Side::Behind },
            sear_grip: 0.0,
            lug_grip: 0.0,
            breech: 0.0,
            through_lugs: 0.0,
            rail_grip: 0.0,
            catch_grip: 0.0,
            mag: false,
            top: None,
            below: [Round::live(0.0); tube::MAX],
            n: 0,
            loose: [None; 3],
            shot: None,
            gas: 0.0,
            spec,
        };
        gun.k.props = gun.weigh();
        gun
    }

    /// A magazine seated on its catch, under a closed bolt.
    pub fn with_magazine(mut self, mag: CarbineMagazine) -> Carbine {
        self.take(mag, 0.0, 0.0);
        self.sides.mag = Side::Behind;
        // The closed bolt holds the column down. Start a little lower still, so the spring lifts it into contact.
        if let Some(c) = &mut self.top {
            let by = c.at(0.0, self.spec.cartridge.rim_r).y - self.spec.bolt.belly + 0.0006;
            c.c.y -= by;
            for i in 0..self.n {
                self.k.q[PARTS + i] += by;
            }
            self.k.q[D::Follower.at()] += by;
        }
        self.k.props = self.weigh();
        self
    }

    /// Put a magazine in the well, `deep` below its seat and moving down at `v`.
    fn take(&mut self, mag: CarbineMagazine, deep: f64, v: f64) {
        let s = self.spec.clone();
        self.k.q[D::Follower.at()] = mag.follower(&s) + deep;
        self.k.v[D::Follower.at()] = v;
        self.k.q[D::Mag.at()] = deep;
        self.k.v[D::Mag.at()] = v;
        self.sides.mag = Side::Past;
        self.mag = true;
        self.top = (mag.n > 0).then(|| {
            let mut c = Cart::new(&s.cartridge, mag.rounds[0], mag.side, s.place(0.0).head - DVec2::Y * deep, DVec2::X);
            c.x = mag.side * s.magazine.half_width;
            c.v = -DVec2::Y * v;
            self.k.welcome(&mut c);
            c
        });
        self.n = mag.n.saturating_sub(1);
        for i in 0..self.n {
            self.below[i] = mag.rounds[i + 1];
            self.k.q[PARTS + i] = (i + 1) as f64 * s.pitch() + deep;
            self.k.v[PARTS + i] = v;
        }
        self.k.wake();
    }

    /// A live round in the chamber under a closed bolt.
    pub fn with_chambered(mut self, round: Round) -> Carbine {
        let mut c = Cart::new(&self.spec.cartridge, round, 1.0, p2(2.0e-5, 0.0), DVec2::X);
        c.hook = Hook::Under;
        self.k.welcome(&mut c);
        self.loose[0] = Some(c);
        self.k.q[D::Ejector.at()] = 0.0;
        self.k.wake();
        self.k.props = self.weigh();
        self
    }

    pub fn with_hammer_cocked(mut self) -> Carbine {
        self.k.q[D::Hammer.at()] = self.spec.hammer.cock + 1.0e-4;
        self.k.q[D::Trigger.at()] = 0.0;
        self.k.q[D::Disc.at()] = 0.0;
        self.sides.full = Side::Behind;
        self.k.wake();
        self
    }

    /// Advance one base step of 1/6000 s.
    pub fn step(&mut self, inp: &Inputs) -> Output {
        self.advance(inp)
    }

    /// Offer a magazine to the well. See `Pistol::insert_magazine`.
    #[allow(clippy::result_large_err)]
    pub fn insert_magazine(&mut self, mag: CarbineMagazine, pos: DVec3, rot: DQuat, vel: DVec3) -> Result<(), CarbineMagazine> {
        let deep = self.spec.magazine.at_mouth(pos, rot);
        match deep {
            Some(deep) if !self.mag => {
                let v = vel.dot(self.spec.magazine.axis);
                self.take(mag, deep, v);
                self.k.props = self.weigh();
                Ok(())
            }
            _ => Err(mag),
        }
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

    /// Carrier: 0 in battery, negative rearward, and its speed.
    pub fn carrier(&self) -> (f64, f64) {
        self.k.get(D::Carrier)
    }

    /// Bolt: how far it stands behind its locked place, its turn, 0 locked.
    pub fn bolt(&self) -> (f64, f64) {
        (self.k.q[D::Bolt.at()], self.k.q[D::Turn.at()])
    }

    pub fn piston(&self) -> (f64, f64) {
        self.k.get(D::Piston)
    }

    /// Charging handle, 0 forward, negative rearward.
    pub fn handle(&self) -> (f64, f64) {
        self.k.get(D::Handle)
    }

    pub fn hammer(&self) -> (f64, f64) {
        self.k.get(D::Hammer)
    }

    /// Pressure over the gas piston, Pa.
    pub fn gas_pressure(&self) -> f64 {
        self.over_piston().0
    }

    pub fn pressure(&self) -> f64 {
        self.shot.as_ref().map_or(0.0, |s| s.pressure)
    }

    pub fn bullet(&self) -> Option<DVec3> {
        self.shot.as_ref().filter(|s| s.in_bore()).map(|s| DVec3::Z * (self.spec.cartridge.bullet_base + s.z))
    }

    pub fn is_cocked(&self) -> bool {
        self.sides.full == Side::Behind || self.sides.disc == Side::Behind
    }

    pub fn is_safe(&self) -> bool {
        self.k.q[D::Safety.at()] < self.spec.safety.free
    }

    /// The bolt rests on its catch.
    pub fn locked_open(&self) -> bool {
        self.sides.catch == Side::Behind
    }

    pub fn in_battery(&self) -> bool {
        self.k.q[D::Carrier.at()] > -self.spec.cam.start
    }

    /// The round in line with the chamber, if any.
    pub fn chambered(&self) -> Option<Round> {
        let long = self.spec.chamber.face_z + 0.02;
        self.loose.iter().flatten().find(|c| c.fly.is_none() && c.at(c.len(&self.spec.cartridge), 0.0).x > long).map(|c| c.round)
    }

    pub fn extractor_holds(&self) -> bool {
        self.loose.iter().flatten().any(|c| c.hook == Hook::Under)
    }

    pub fn has_magazine(&self) -> bool {
        self.mag
    }

    /// How far the magazine stands below its seat, its speed out, and whether the catch holds it.
    pub fn magazine_travel(&self) -> Option<(f64, f64, bool)> {
        self.mag.then(|| (self.k.q[D::Mag.at()], self.k.v[D::Mag.at()], self.sides.mag == Side::Behind))
    }

    /// Rounds in the magazine.
    pub fn magazine_count(&self) -> usize {
        self.n + self.top.is_some() as usize
    }

    /// Every cartridge in the gun with its head centre and rotation in gun axes.
    pub fn rounds(&self) -> impl Iterator<Item = (Round, DVec3, DQuat)> + '_ {
        let m = self.k.q[D::Mag.at()];
        let side = self.side();
        let below = (0..self.n).map(move |i| {
            let (p, q) = tube::pose(&self.spec, &self.below[i], self.k.q[PARTS + i] - m, tube::column(&self.spec, side, i + 1));
            (self.below[i], p - DVec3::Y * m, q)
        });
        let carts = self.top.iter().chain(self.loose.iter().flatten()).map(|c| {
            let (p, q) = c.pose();
            (c.round, p, q)
        });
        below.chain(carts)
    }

    /// Column of the round at the lips, or of the one that will be next there.
    fn side(&self) -> f64 {
        self.top.map_or(1.0, |c| c.side)
    }

    /// Compression 0 to 1 of the buffer spring, the piston spring and the magazine spring.
    pub fn springs(&self) -> [f64; 3] {
        let s = &self.spec;
        let q = |d: D| self.k.q[d.at()];
        let f = if self.mag { q(D::Follower) - q(D::Mag) } else { 0.0 };
        [-q(D::Buffer) / s.buffer.travel, -q(D::Piston) / s.piston.travel, s.magazine.squeeze(f)]
    }

    /// Pose of a part in gun axes, `None` for parts this gun lacks and for magazine parts when no magazine is in it.
    pub fn part_pose(&self, part: Part) -> Option<(DVec3, DQuat)> {
        let s = &*self.spec;
        let q = |d: D| self.k.q[d.at()];
        let up = |a: f64| pitch(turn(a));
        let about_z = DQuat::from_rotation_z;
        let bolt = q(D::Bolt);
        let sunk = -DVec3::Y * q(D::Mag);
        if matches!(part, Part::Magazine | Part::Follower | Part::MagSpring) && !self.mag {
            return None;
        }
        let along = |z: f64| (DVec3::Z * z, DQuat::IDENTITY);
        Some(match part {
            Part::Barrel => along(0.0),
            Part::Carrier => along(q(D::Carrier)),
            Part::Bolt => (DVec3::Z * bolt, about_z(-q(D::Turn))),
            Part::FiringPin => along(q(D::Pin)),
            Part::Extractor => {
                let e = &s.extractor;
                let turn = about_z(-q(D::Turn));
                let open = DQuat::from_rotation_y(-q(D::Extractor) / (e.hook_z - e.pivot.z));
                (DVec3::Z * bolt + turn * e.pivot, turn * open)
            }
            Part::Ejector => {
                let turn = about_z(-q(D::Turn));
                (turn * DVec3::new(s.ejector.x, s.ejector.y, 0.0) + DVec3::Z * q(D::Ejector), turn)
            }
            Part::Buffer => along(q(D::Buffer)),
            Part::BufferSpring => (DVec3::Z * s.buffer_spring.z_seat, DQuat::IDENTITY),
            Part::Piston => (DVec3::new(0.0, s.gas.y, q(D::Piston)), DQuat::IDENTITY),
            Part::PistonSpring => (DVec3::new(0.0, s.gas.y, s.piston.z_spring), DQuat::IDENTITY),
            Part::Hammer => (s.hammer.pivot, up(q(D::Hammer))),
            Part::Trigger => (s.trigger.pivot, up(-q(D::Trigger))),
            Part::Disconnector => (s.trigger.pivot, up(-q(D::Disc))),
            Part::Safety => (s.safety.pivot, up(q(D::Safety))),
            Part::BoltCatch => (s.bolt_catch.pivot, about_z(-q(D::Catch) / (s.bolt_catch.pivot.x - s.bolt_catch.x))),
            Part::MagCatch => (DVec3::new(q(D::MagCatch), s.mag_catch.y, s.mag_catch.z), DQuat::IDENTITY),
            Part::Handle => (DVec3::new(0.0, s.handle.y, q(D::Handle)), DQuat::IDENTITY),
            Part::HandleLatch => (DVec3::new(s.handle.latch_x, s.handle.y, s.handle.z_latch + q(D::Handle)), DQuat::from_rotation_y(q(D::Latch))),
            Part::Cover => (s.cover.pivot, about_z(q(D::Cover))),
            Part::Magazine => (s.magazine.origin + sunk, DQuat::IDENTITY),
            Part::Follower => {
                let (p, q) = tube::follower_pose(s, q(D::Follower) - q(D::Mag));
                (p + sunk, q)
            }
            Part::MagSpring => (s.magazine.origin + sunk, DQuat::IDENTITY),
            _ => return None,
        })
    }
}

impl Works<N> for Carbine {
    const CRAWL: [f64; N] = {
        let mut c = [3.0e-3; N];
        let turning = [D::Turn, D::Hammer, D::Trigger, D::Disc, D::Safety, D::Latch, D::Cover];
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
        let s = &*self.spec;
        let k = &mut self.k;
        let q = k.q;
        let (z, y) = (DVec2::X, DVec2::Y);
        let mut put = |i: D, r: (Row, f64), at: DVec2| {
            k.u[i.at()] = r.0;
            k.d[i.at()] = r.1;
            k.at[i.at()] = at;
        };
        let mut slide = |i: D, mass: f64, dir: DVec2, at: DVec2| put(i, slider(mass, dir, at), at);
        // A third of a spring's mass moves with its free end, here and in `weigh`.
        slide(D::Carrier, s.carrier.mass, z, zy(s.carrier.com) + z * q[D::Carrier.at()]);
        slide(D::Bolt, s.bolt.mass + s.extractor.mass, z, zy(s.bolt.com) + z * q[D::Bolt.at()]);
        slide(D::Buffer, s.buffer.mass + s.buffer_spring.mass / 3.0, z, z * (s.buffer.z_front - 0.5 * s.buffer.length + q[D::Buffer.at()]));
        slide(D::Weights, s.buffer.weights, z, z * (s.buffer.z_front - 0.5 * s.buffer.length + q[D::Weights.at()]));
        slide(D::Piston, s.piston.mass, z, p2(0.5 * (s.piston.z_front + s.piston.z_rear) + q[D::Piston.at()], s.gas.y));
        slide(D::Pin, s.firing_pin.mass, z, z * (q[D::Pin.at()] - 0.5 * s.firing_pin.length));
        slide(D::Ejector, s.ejector.mass, z, p2(q[D::Ejector.at()] - 0.01, s.ejector.y));
        slide(D::Catch, s.bolt_catch.mass, y, p2(s.bolt_catch.z, -0.015));
        slide(D::Handle, s.handle.mass, z, p2(-0.12 + q[D::Handle.at()], s.handle.y));
        let g = &s.magazine;
        let m = q[D::Mag.at()];
        slide(D::Mag, g.mass + g.spring_mass * 2.0 / 3.0, -y, zy(g.com) - y * m);
        put(D::Hammer, hammer_row(s, q[D::Hammer.at()]), zy(s.hammer.pivot));
        let t = &s.trigger;
        put(D::Trigger, lever(t.mass, t.inertia, zy(t.pivot), p2(0.0, -0.008), -1.0), zy(t.pivot));
        let d = &s.disconnector;
        put(D::Disc, lever(d.mass, d.inertia, zy(t.pivot), p2(0.0, 0.004), -1.0), zy(t.pivot));
        let f = &s.safety;
        put(D::Safety, lever(f.mass, f.inertia, zy(f.pivot), DVec2::ZERO, 1.0), zy(f.pivot));
        // These turn round the bore or move sideways.
        put(D::Turn, (Row::ZERO, s.bolt.inertia), DVec2::ZERO);
        put(D::Extractor, (Row::ZERO, s.extractor.eff_mass), DVec2::ZERO);
        put(D::MagCatch, (Row::ZERO, s.mag_catch.mass), DVec2::ZERO);
        put(D::Latch, (Row::ZERO, s.handle.latch_inertia), DVec2::ZERO);
        put(D::Cover, (Row::ZERO, s.cover.inertia), DVec2::ZERO);
        k.spin[D::Turn.at()] = -s.bolt.inertia;
        k.spin[D::Cover.at()] = -s.cover.inertia;
        k.on[D::Mag.at()] = self.mag;
        k.on[D::Follower.at()] = self.mag;
        let sunk = -y * m;
        let mut inside = |i: usize, r: (Row, f64, DVec2)| {
            // The tube has gone down with the magazine, so the place in the gun is lower.
            k.u[i] = r.0 + Row::Z * sunk.perp_dot(p2(r.0.x, r.0.y));
            k.d[i] = r.1;
            k.at[i] = r.2 + sunk;
        };
        inside(D::Follower.at(), s.place(q[D::Follower.at()] - m).row(g.follower_mass + g.spring_mass / 3.0, 0.0, 0.028));
        for i in 0..self.n {
            inside(PARTS + i, round_row(s, &self.below[i], q[PARTS + i] - m));
        }
        for (i, on) in k.on[PARTS..].iter_mut().enumerate() {
            *on = i < self.n;
        }
    }

    fn row(&self, i: usize, q: f64) -> Option<Row> {
        const HAMMER: usize = D::Hammer as usize;
        const FOLLOWER: usize = D::Follower as usize;
        let s = &*self.spec;
        let g = &s.magazine;
        let m = self.k.q[D::Mag.at()];
        let r = match i {
            HAMMER => return Some(hammer_row(s, q).0),
            FOLLOWER => s.place(q - m).row(g.follower_mass + g.spring_mass / 3.0, 0.0, 0.028).0,
            PARTS.. => round_row(s, &self.below[i - PARTS], q - m).0,
            _ => return None,
        };
        Some(r + Row::Z * (-DVec2::Y * m).perp_dot(p2(r.x, r.y)))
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
            // The hand hooks the wings of the charging handle, and the left one is the latch.
            k.add(D::Handle, f.z);
            k.add(D::Latch, (-f.z).max(0.0) * s.handle.latch_arm);
            k.external(p, f);
        }
        if inp.slide_stop != 0.0 {
            k.add(D::Catch, -inp.slide_stop);
            k.external(s.bolt_catch.thumb, DVec3::NEG_X * inp.slide_stop);
        }
        if inp.mag_catch != 0.0 {
            k.add(D::MagCatch, inp.mag_catch);
            k.external(DVec3::new(-0.015, s.mag_catch.y, s.mag_catch.z), DVec3::X * inp.mag_catch);
        }
        if inp.decocker != 0.0 {
            let f = &s.safety;
            k.add(D::Safety, inp.decocker * f.thumb_r);
            let arm = turn(k.q[D::Safety.at()]) * -f.thumb_r;
            k.external(at_x(f.pivot.x, zy(f.pivot) + arm), at_x(0.0, arm.perp().normalize() * inp.decocker));
        }
        if inp.magazine != DVec3::ZERO && self.mag {
            let g = &s.magazine;
            k.add(D::Mag, inp.magazine.dot(g.axis));
            k.external(g.origin + g.axis * (0.15 + k.q[D::Mag.at()]) + DVec3::Z * 0.045, inp.magazine);
        }
    }

    fn forces(&mut self, inp: &Inputs, out: &mut Output) {
        self.gas_system();
        self.action();
        self.fire_control();
        self.handle_and_cover();
        self.magazine();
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
        acc.add(s.frame.mass, s.frame.com, DMat3::from_diagonal(s.frame.inertia));
        acc.add(s.carrier.mass, s.carrier.com + on_axis(q(D::Carrier)), bar(s.carrier.mass, 0.15, 0.0125));
        acc.add(s.bolt.mass + s.extractor.mass, s.bolt.com + on_axis(q(D::Bolt)), bar(s.bolt.mass, 0.066, 0.007));
        let buffer = s.buffer.z_front - 0.5 * s.buffer.length;
        let spring = &s.buffer_spring;
        acc.add(s.buffer.mass + spring.mass / 3.0, on_axis(buffer + q(D::Buffer)), bar(s.buffer.mass, s.buffer.length, 0.012));
        acc.add(s.buffer.weights, on_axis(buffer + q(D::Weights)), bar(s.buffer.weights, 0.05, 0.007));
        acc.add(2.0 / 3.0 * spring.mass, on_axis(0.5 * (spring.z_seat + spring.z_front)), bar(spring.mass, 0.12, 0.012));
        let p = &s.piston;
        acc.add(p.mass, DVec3::new(0.0, s.gas.y, 0.5 * (p.z_front + p.z_rear) + q(D::Piston)), bar(p.mass, p.z_front - p.z_rear, 0.004));
        acc.add(s.firing_pin.mass, on_axis(q(D::Pin) - 0.5 * s.firing_pin.length), bar(s.firing_pin.mass, s.firing_pin.length, 0.002));
        acc.add(s.ejector.mass, DVec3::new(s.ejector.x, s.ejector.y, q(D::Ejector) - 0.01), small(s.ejector.mass, 0.004));
        let up = turn(q(D::Hammer)).perp();
        acc.add(s.hammer.mass, at_x(0.0, zy(s.hammer.pivot) + up * s.hammer.com_r), small(s.hammer.mass, 0.012));
        acc.add(s.trigger.mass, s.trigger.pivot - DVec3::Y * 0.008, small(s.trigger.mass, 0.012));
        acc.add(s.disconnector.mass, s.trigger.pivot + DVec3::Y * 0.004, small(s.disconnector.mass, 0.009));
        acc.add(s.safety.mass, s.safety.pivot, small(s.safety.mass, 0.007));
        acc.add(s.bolt_catch.mass, DVec3::new(0.012, -0.015 + q(D::Catch), s.bolt_catch.z), small(s.bolt_catch.mass, 0.01));
        acc.add(s.mag_catch.mass, DVec3::new(0.0, s.mag_catch.y, s.mag_catch.z), small(s.mag_catch.mass, 0.01));
        acc.add(s.handle.mass, DVec3::new(0.0, s.handle.y, -0.12 + q(D::Handle)), bar(s.handle.mass, 0.17, 0.01));
        acc.add(s.cover.mass, s.cover.pivot, small(s.cover.mass, 0.014));
        if self.mag {
            let m = q(D::Mag);
            let by = -DVec2::Y * m;
            tube::shell(s, q(D::Follower) - m, by, &mut acc);
            let side = self.side();
            for i in 0..self.n {
                tube::weigh(s, &self.below[i], self.k.q[PARTS + i] - m, tube::column(s, side, i + 1), by, &mut acc);
            }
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
            let reach = 0.5 * c.len(&s.cartridge) + 0.004;
            let well = s.magazine.origin.y - s.magazine.well_length;
            // A hard knock can throw a round down through an empty well.
            if c.fly.is_none() && c.c.y < well {
                c.take_off();
            }
            let Some(f) = &c.fly else { continue };
            let p = f.pos;
            if p.x < s.port.x_out - reach || p.x > 0.0129 + reach || p.y > 0.03 + reach || p.y < well {
                out.rounds.push(c.leave(inp));
                *slot = None;
            }
        }
        let i = D::Mag.at();
        if self.mag && self.k.q[i] > s.magazine.well_length + 5.0e-4 {
            let mut rounds = [Round::live(0.0); tube::MAX];
            let mut n = 0;
            for r in self.top.iter().map(|c| c.round).chain(self.below[..self.n].iter().copied()) {
                rounds[n] = r;
                n += 1;
            }
            let what = CarbineMagazine { rounds, n, side: self.side() };
            let by = s.magazine.axis * self.k.q[i];
            out.magazine = Some(Loose {
                what: AnyMagazine::Carbine(what, s.clone()),
                pos: s.magazine.origin + by,
                rot: DQuat::IDENTITY,
                vel: inp.lin + inp.ang.cross(s.magazine.com + by) + s.magazine.axis * self.k.v[i],
                ang: inp.ang,
            });
            self.mag = false;
            self.top = None;
            self.n = 0;
            self.sides.mag = Side::Past;
            self.k.v[i] = 0.0;
            self.k.v[D::Follower.at()] = 0.0;
            self.k.wake();
        }
    }

    fn still(&self) -> bool {
        self.shot.is_none()
            && self.gas < 1.0e-4
            && self.top.iter().chain(self.loose.iter().flatten()).all(|c| c.fly.is_none() && c.v.length() < 4.0e-3 && c.w.abs() < 0.6)
    }
}

fn hammer_row(s: &CarbineSpec, q: f64) -> (Row, f64) {
    let h = &s.hammer;
    lever(h.mass, h.inertia, zy(h.pivot), turn(q).perp() * h.com_r, 1.0)
}

fn round_row(s: &CarbineSpec, r: &Round, at: f64) -> (Row, f64, DVec2) {
    let ck = &s.cartridge;
    let (m, it, com) = if r.spent { (ck.case_mass, ck.it_case, ck.com_case) } else { (ck.bullet_mass + ck.case_mass + ck.powder_mass, ck.it_live, ck.com_live) };
    s.place(at).row(m, it, com)
}
