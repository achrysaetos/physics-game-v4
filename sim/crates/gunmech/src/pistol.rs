//! The pistol: its state, its parts as bodies, and what the outside can ask of it.

use crate::cart::{at_x, p2, pitch, turn, zy, Cart, Round};
use crate::core::{lever, slider, Coord, Core, Inputs, Loose, Output, Row, Side, Works};
use crate::events::{Event, Part};
use crate::feed::Bore;
use crate::guns::AnyMagazine;
use crate::magazine::{Accumulator, Column, Magazine, MassProps};
use crate::shot::Shot;
use crate::spec::Spec;
use crate::walls::Clear;
use glam::{DMat3, DQuat, DVec2, DVec3};
use std::sync::Arc;

/// One-dimensional parts. Every coordinate is measured against the frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub(crate) enum D {
    /// Forward, 0 in battery.
    Slide,
    /// Forward along the cam, 0 in battery.
    Barrel,
    /// Cocked positive.
    Hammer,
    /// Nose out of the hooks positive.
    Sear,
    /// Pulled positive.
    Trigger,
    /// Rear of the trigger bar, up positive.
    Bar,
    /// Up positive.
    Disc,
    /// Tip, forward positive.
    Pin,
    /// Claw outward positive.
    Extractor,
    /// Catch up positive.
    Stop,
    /// Down the tube.
    Follower,
    /// Down the well, 0 seated.
    Mag,
    /// Pressed positive.
    Catch,
    /// Pressed positive.
    Decock,
}
pub(crate) const N: usize = 14;

impl Coord for D {
    #[inline(always)]
    fn at(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Sides {
    pub full: Side,
    pub half: Side,
    pub tab: Side,
    pub lug: Side,
    pub notch: Side,
    pub latch: Side,
}

#[derive(Clone)]
pub struct Pistol {
    pub spec: Arc<Spec>,
    pub(crate) fix: Arc<Fixed>,
    pub(crate) k: Core<N>,
    pub(crate) now: Now,
    pub(crate) sides: Sides,
    /// The firing pin is in front of its block.
    pub(crate) pin_past: bool,
    pub(crate) sear_grip: f64,
    pub(crate) stop_grip: f64,
    pub(crate) rail_grip: f64,
    pub(crate) mag: Option<Magazine>,
    pub(crate) loose: [Option<Cart>; 3],
    pub(crate) shot: Option<Shot>,
    /// The top round and the loose ones, where they stand clear of the barrel and of the magazine's mouth.
    pub(crate) clear: [[Clear; 2]; 4],
}

/// What never changes in a gun, worked out once.
pub(crate) struct Fixed {
    pub col: Column,
    pub bore: Bore,
    /// The parts that hardly move the centre of mass.
    body: Accumulator,
    /// From the hammer's pivot to the strut, with the hammer down.
    strut: DVec2,
    /// Length of the strut from the hammer to its seat, with the hammer down.
    pub strut0: f64,
}

/// What follows from the positions, worked out by `rows` for the forces of the next inner step.
#[derive(Clone, Copy, Default)]
pub(crate) struct Now {
    /// Barrel velocity per unit of its coordinate: rise and nose-up turn.
    pub rise: f64,
    pub swing: f64,
    /// Height of the barrel at the cam, and its pose.
    pub drop: f64,
    pub barrel: (DVec2, DVec2),
    /// Direction the hammer's face looks in.
    pub hammer: DVec2,
}

impl Pistol {
    /// Parts in the order of `parts` in the spec.
    pub const PARTS: &'static [Part] = &[
        Part::Slide, Part::Barrel, Part::RecoilSpring, Part::GuideRod, Part::Hammer, Part::Strut, Part::Sear, Part::Disconnector, Part::Trigger,
        Part::TriggerBar, Part::FiringPin, Part::Extractor, Part::Ejector, Part::SlideStop, Part::Decocker, Part::MagCatch, Part::Magazine,
        Part::Follower, Part::MagSpring,
    ];

    /// An empty gun without a magazine, its hammer at rest on the half cock notch. `seed` drives shot to shot variation.
    pub fn new(spec: Arc<Spec>, seed: u64) -> Pistol {
        let fix = Arc::new(Fixed::new(&spec));
        let mut gun = Pistol {
            fix,
            k: Core::new(seed),
            now: Now::default(),
            sides: Sides { full: Side::Past, half: Side::Past, tab: Side::Behind, lug: Side::Behind, notch: Side::Past, latch: Side::Past },
            pin_past: false,
            sear_grip: 0.0,
            stop_grip: 0.0,
            rail_grip: 0.0,
            mag: None,
            loose: [None; 3],
            shot: None,
            clear: [[Clear::default(); 2]; 4],
            spec,
        };
        gun.fixed_rows();
        let s = &gun.spec;
        gun.k.q[D::Pin as usize] = -s.firing_pin.rest_gap;
        gun.k.q[D::Hammer as usize] = s.hammer.half + 1.0e-4;
        gun.sides.half = Side::Behind;
        gun.k.props = gun.weigh();
        gun
    }

    /// A magazine seated on its catch.
    pub fn with_magazine(mut self, mag: Magazine) -> Pistol {
        self.k.v[D::Mag as usize] = 0.0;
        self.k.q[D::Mag as usize] = 0.0;
        self.k.q[D::Follower as usize] = mag.follower;
        self.sides.latch = Side::Behind;
        let press = self.spec.slide.rail_y;
        let mut mag = mag;
        // The closed slide holds the top round down and flat. Start a little lower still,
        // so the spring lifts the column into contact.
        if mag.n > 0 {
            let top = &mut mag.rounds[mag.n - 1];
            *top = Cart::new(&self.spec.cartridge, top.round, top.side, top.head(), DVec2::X);
            let need = top.at(0.0, self.spec.cartridge.rim_r).y - press + 0.0012;
            let by = self.fix.col.down * (need / -self.fix.col.down.y);
            mag.shift(by);
            for c in &mut mag.rounds[..mag.n] {
                c.rail = crate::cart::Rail::Under;
                self.k.welcome(c);
            }
            self.k.q[D::Follower as usize] += by.length();
        }
        self.mag = Some(mag);
        self.k.wake();
        self.k.props = self.weigh();
        self
    }

    /// A live round in the chamber under a closed slide.
    pub fn with_chambered(mut self, round: Round) -> Pistol {
        let mut c = Cart::new(&self.spec.cartridge, round, 1.0, p2(2.0e-5, 0.0), DVec2::X);
        c.hook = crate::cart::Hook::Under;
        self.k.welcome(&mut c);
        self.loose[0] = Some(c);
        self.k.wake();
        self.k.props = self.weigh();
        self
    }

    pub fn with_hammer_cocked(mut self) -> Pistol {
        self.k.q[D::Hammer as usize] = self.spec.hammer.cock + 1.0e-4;
        self.k.q[D::Sear as usize] = 0.0;
        self.sides.full = Side::Behind;
        self.sides.half = Side::Behind;
        self.k.q[D::Trigger as usize] = self.spec.hammer.hold_travel / self.spec.trigger.bar_r;
        self.k.wake();
        self
    }

    /// Advance one base step of 1/6000 s.
    pub fn step(&mut self, inp: &Inputs) -> Output {
        self.advance(inp)
    }

    /// Offer a magazine to the well. `pos` is its reference point, all in gun axes and
    /// relative to the gun. It enters when its top is inside the mouth of the well and
    /// lined up with it, and then `Inputs::magazine` pushes it home. Handed back if not.
    #[allow(clippy::result_large_err)]
    pub fn insert_magazine(&mut self, mag: Magazine, pos: DVec3, rot: DQuat, vel: DVec3) -> Result<(), Magazine> {
        let s = self.spec.clone();
        let deep = match s.magazine.at_mouth(pos, rot) {
            Some(deep) if self.mag.is_none() => deep,
            _ => return Err(mag),
        };
        let mut mag = mag;
        let by = self.fix.col.down * deep;
        mag.shift(by);
        for c in &mut mag.rounds {
            c.rail = crate::cart::Rail::Front;
            c.v = self.fix.col.down * vel.dot(s.magazine.axis);
            self.k.welcome(c);
        }
        let i = D::Mag as usize;
        self.k.q[i] = deep;
        self.k.v[i] = vel.dot(s.magazine.axis);
        self.k.q[D::Follower as usize] = mag.follower + deep;
        self.k.v[D::Follower as usize] = self.k.v[i];
        self.sides.latch = Side::Past;
        self.mag = Some(mag);
        self.k.props = self.weigh();
        self.k.wake();
        Ok(())
    }

    /// Mass, centre of mass and inertia of the whole gun with everything in it.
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
        let (p, _) = self.spec.trigger.pad(self.k.q[D::Trigger as usize]);
        let r = p - self.spec.trigger.pivot;
        (p, DVec3::new(self.k.v[D::Trigger as usize], 0.0, 0.0).cross(r))
    }

    /// 0 in battery, negative rearward, and its speed.
    pub fn slide(&self) -> (f64, f64) {
        (self.k.q[D::Slide as usize], self.k.v[D::Slide as usize])
    }

    /// Hammer angle, 0 down, `hammer.cock` at full cock, and its rate.
    pub fn hammer(&self) -> (f64, f64) {
        (self.k.q[D::Hammer as usize], self.k.v[D::Hammer as usize])
    }

    pub fn trigger_angle(&self) -> f64 {
        self.k.q[D::Trigger as usize]
    }

    pub fn is_cocked(&self) -> bool {
        self.sides.full == Side::Behind
    }

    pub fn locked_open(&self) -> bool {
        self.sides.notch == Side::Behind
    }

    pub fn in_battery(&self) -> bool {
        self.k.q[D::Slide as usize] > -self.spec.disconnector.cam_start
    }

    /// The round in line with the chamber, if any.
    pub fn chambered(&self) -> Option<Round> {
        let mouth = self.spec.chamber.face_z;
        self.loose.iter().flatten().find(|c| c.fly.is_none() && c.at(c.len(&self.spec.cartridge), 0.0).x > mouth + 0.012).map(|c| c.round)
    }

    pub fn magazine(&self) -> Option<&Magazine> {
        self.mag.as_ref()
    }

    pub fn magazine_count(&self) -> usize {
        self.mag.as_ref().map_or(0, |m| m.n)
    }

    pub fn has_magazine(&self) -> bool {
        self.mag.is_some()
    }

    /// How far the magazine stands below its seat, its speed out, and whether the catch holds it.
    pub fn magazine_travel(&self) -> Option<(f64, f64, bool)> {
        let i = D::Mag as usize;
        self.mag.as_ref().map(|_| (self.k.q[i], self.k.v[i], self.sides.latch == Side::Behind))
    }

    /// Chamber pressure in pascal, 0 when no shot is under way.
    pub fn pressure(&self) -> f64 {
        self.shot.map_or(0.0, |s| s.pressure)
    }

    /// Bullet base centre while the bullet is in the bore.
    pub fn bullet(&self) -> Option<DVec3> {
        let sh = self.shot.filter(|s| s.in_bore())?;
        let (o, a) = self.barrel_pose();
        Some(at_x(0.0, o + a * (self.spec.cartridge.bullet_base + sh.z - self.k.q[D::Barrel as usize])))
    }

    /// Every cartridge the gun holds, pose of the head centre in gun axes.
    pub fn rounds(&self) -> impl Iterator<Item = (Round, DVec3, DQuat)> + '_ {
        self.loose
            .iter()
            .flatten()
            .chain(self.mag.iter().flat_map(|m| m.rounds[..m.n].iter()))
            .map(|c| {
                let (p, q) = c.pose();
                (c.round, p, q)
            })
    }

    /// Compression of the recoil spring and the magazine spring, 0 as installed, 1 at full travel.
    pub fn springs(&self) -> [f64; 2] {
        let s = &self.spec;
        let recoil = -self.k.q[D::Slide as usize] / s.slide.travel;
        let f = self.mag.as_ref().map_or(0.0, |_| self.k.q[D::Follower as usize] - self.k.q[D::Mag as usize]);
        [recoil, s.magazine.squeeze(f)]
    }

    /// Pose of a part in gun axes, `None` for magazine parts when no magazine is in the gun.
    pub fn part_pose(&self, part: Part) -> Option<(DVec3, DQuat)> {
        let s = &*self.spec;
        let q = |d: D| self.k.q[d as usize];
        let slide = DVec3::Z * q(D::Slide);
        let up = |a: f64| pitch(turn(a));
        let sunk = s.magazine.axis * q(D::Mag);
        if matches!(part, Part::Magazine | Part::Follower | Part::MagSpring) {
            self.mag.as_ref()?;
        }
        Some(match part {
            Part::Slide => (slide, DQuat::IDENTITY),
            Part::Barrel => {
                let (o, a) = self.barrel_pose();
                (at_x(0.0, o), pitch(a))
            }
            Part::RecoilSpring => (DVec3::new(0.0, s.recoil_spring.y, s.recoil_spring.z_seat), DQuat::IDENTITY),
            Part::GuideRod => (DVec3::new(0.0, s.recoil_spring.y, s.guide_rod.z0), DQuat::IDENTITY),
            Part::Hammer => (s.hammer.pivot, up(q(D::Hammer))),
            Part::Strut => {
                let (_, p) = strut(s, &self.fix, turn(q(D::Hammer)));
                let d = (zy(s.mainspring.seat) - p).normalize();
                (at_x(0.0, p), pitch(d.perp()))
            }
            Part::Sear => (s.sear.pivot, up(-q(D::Sear))),
            Part::Disconnector => (DVec3::new(-0.0108, s.slide.y_bottom + q(D::Disc), s.disconnector.z), DQuat::IDENTITY),
            Part::Trigger => (s.trigger.pivot, up(-q(D::Trigger))),
            Part::TriggerBar => {
                let r = turn(-q(D::Trigger)).perp() * s.trigger.bar_r;
                let long = 0.0760;
                let lift = turn(-q(D::Bar) / long + (s.trigger.bar_r - r.y) / long);
                (at_x(-0.0118, zy(s.trigger.pivot) + r), pitch(lift))
            }
            Part::FiringPin => (DVec3::Z * q(D::Pin), DQuat::IDENTITY),
            Part::Extractor => {
                let e = &s.extractor;
                let lever = e.hook_z - e.pivot.z;
                (e.pivot + slide, DQuat::from_rotation_y(-q(D::Extractor) / lever))
            }
            Part::Ejector => (s.ejector.tip, DQuat::IDENTITY),
            Part::SlideStop => (s.slide_stop.pivot, up(-q(D::Stop))),
            Part::Decocker => (s.decocker.pivot, up(q(D::Decock))),
            Part::MagCatch => (DVec3::new(-q(D::Catch), s.mag_catch.y, s.mag_catch.z), DQuat::IDENTITY),
            Part::Magazine => (s.magazine.origin + sunk, DQuat::IDENTITY),
            Part::Follower => {
                let mut m = Magazine::empty(s);
                m.follower = q(D::Follower) - q(D::Mag);
                let (p, r) = m.follower_pose(s);
                (p + s.magazine.origin + sunk, r)
            }
            Part::MagSpring => (s.magazine.origin + s.magazine.axis * s.magazine.spring_seat + sunk, DQuat::IDENTITY),
            _ => return None,
        })
    }

    pub(crate) fn barrel_pose(&self) -> (DVec2, DVec2) {
        let b = self.k.q[D::Barrel as usize];
        barrel_pose(&self.spec, b, cam(&self.spec, b).0)
    }

    /// Rows of the parts whose direction never changes.
    fn fixed_rows(&mut self) {
        let s = &*self.spec;
        let k = &mut self.k;
        let (z, y, down) = (DVec2::X, DVec2::Y, self.fix.col.down);
        let mut put = |i: D, r: (Row, f64), at: DVec2| {
            k.u[i as usize] = r.0;
            k.d[i as usize] = r.1;
            k.at[i as usize] = at;
        };
        let mut slide = |i: D, mass: f64, dir: DVec2, at: DVec2| put(i, slider(mass, dir, at), at);
        let g = &s.magazine;
        // A third of a spring's mass moves with its free end, here and in `weigh`.
        slide(D::Slide, s.slide.mass + s.extractor.mass + s.recoil_spring.mass / 3.0, z, zy(s.slide.com));
        slide(D::Bar, s.trigger_bar.drop_mass, y, p2(-0.045, -0.022));
        slide(D::Disc, s.disconnector.mass, y, p2(s.disconnector.z, -0.017));
        slide(D::Pin, s.firing_pin.mass, z, DVec2::ZERO);
        slide(D::Follower, g.follower_mass + g.spring_mass / 3.0, down, self.fix.col.lip);
        slide(D::Mag, g.mass + g.spring_mass * 2.0 / 3.0, down, zy(g.com));
        put(D::Hammer, (Row::ZERO, s.hammer.inertia), zy(s.hammer.pivot));
        put(D::Sear, lever(s.sear.mass, s.sear.inertia, zy(s.sear.pivot), p2(0.002, 0.003), -1.0), zy(s.sear.pivot));
        let t = &s.trigger;
        let mut row = lever(t.mass, t.inertia, zy(t.pivot), p2(0.0, -0.0085), -1.0);
        let bar = slider(s.trigger_bar.mass, z * t.bar_r, zy(s.trigger_bar.com));
        row.0 += bar.0;
        row.1 += bar.1;
        put(D::Trigger, row, zy(t.pivot));
        let st = &s.slide_stop;
        put(D::Stop, lever(st.mass, st.inertia, zy(st.pivot), p2(-0.012, 0.0), -1.0), zy(st.pivot));
        // These move sideways or hardly at all.
        put(D::Extractor, (Row::ZERO, s.extractor.eff_mass), DVec2::ZERO);
        put(D::Catch, (Row::ZERO, s.mag_catch.mass), DVec2::ZERO);
        put(D::Decock, (Row::ZERO, s.decocker.inertia), DVec2::ZERO);
    }
}

impl Works<N> for Pistol {
    const CRAWL: [f64; N] = {
        let mut c = [3.0e-3; N];
        // The follower goes with the rounds, see `still`.
        c[D::Follower as usize] = f64::MAX;
        let turning = [D::Hammer, D::Sear, D::Trigger, D::Stop, D::Decock];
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
        let held = self.mag.iter_mut().flat_map(|m| m.movers());
        (&mut self.k, held.chain(self.loose.iter_mut().flatten()))
    }

    fn rows(&mut self) {
        let Pistol { spec, fix, k, now, mag, .. } = self;
        let (s, col) = (&**spec, &fix.col);
        let z = DVec2::X;
        let i = |d: D| d as usize;
        let q = k.q;
        // A part that slides keeps its row wherever it is.
        k.at[i(D::Slide)] = zy(s.slide.com) + z * q[i(D::Slide)];
        k.at[i(D::Pin)] = z * (q[i(D::Pin)] - 0.5 * s.firing_pin.length);
        k.at[i(D::Follower)] = col.lip + col.down * (q[i(D::Follower)] + 0.012);
        k.at[i(D::Mag)] = zy(s.magazine.com) + col.down * q[i(D::Mag)];

        let b = q[i(D::Barrel)];
        let (pose, slope) = cam(s, b);
        let (rise, swing, bend) = slope;
        (k.u[i(D::Barrel)], k.d[i(D::Barrel)]) = barrel_row(s, b, slope);
        k.at[i(D::Barrel)] = zy(s.barrel.com) + z * b;
        k.bend = k.v[i(D::Barrel)].powi(2) * s.barrel.mass * bend;
        let hammer = turn(q[i(D::Hammer)]);
        let h = &s.hammer;
        k.u[i(D::Hammer)] = lever(h.mass, h.inertia, zy(h.pivot), hammer.perp() * h.com_r, 1.0).0;
        k.on[i(D::Follower)] = mag.is_some();
        k.on[i(D::Mag)] = mag.is_some();
        *now = Now { rise, swing, drop: pose.0, barrel: barrel_pose(s, b, pose), hammer };
    }

    fn touch(&mut self, inp: &Inputs) {
        let s = self.spec.clone();
        if inp.finger != 0.0 {
            let (p, arm) = s.trigger.pad(self.k.q[D::Trigger as usize]);
            self.k.tau[D::Trigger as usize] += inp.finger * arm;
            self.k.external(p, DVec3::NEG_Z * inp.finger);
        }
        if let Some((f, p)) = inp.slide {
            self.k.tau[D::Slide as usize] += f.z;
            self.k.external(p, f);
        }
        if inp.slide_stop != 0.0 {
            let st = &s.slide_stop;
            self.k.tau[D::Stop as usize] -= inp.slide_stop * (st.pivot.z - st.thumb_z);
            self.k.external(DVec3::new(0.014, st.pivot.y, st.thumb_z), DVec3::NEG_Y * inp.slide_stop);
        }
        if inp.mag_catch != 0.0 {
            self.k.tau[D::Catch as usize] += inp.mag_catch;
            self.k.external(DVec3::new(0.015, s.mag_catch.y, s.mag_catch.z), DVec3::NEG_X * inp.mag_catch);
        }
        if inp.hammer != 0.0 {
            let up = turn(self.k.q[D::Hammer as usize]).perp();
            let r = up * s.hammer.spur_r;
            self.k.tau[D::Hammer as usize] += inp.hammer * s.hammer.spur_r;
            self.k.external(at_x(0.0, zy(s.hammer.pivot) + r), at_x(0.0, r.perp().normalize() * inp.hammer));
        }
        if inp.decocker != 0.0 {
            let d = &s.decocker;
            self.k.tau[D::Decock as usize] += inp.decocker * d.thumb_r;
            self.k.external(d.pivot - DVec3::Z * d.thumb_r, DVec3::NEG_Y * inp.decocker);
        }
        if inp.magazine != DVec3::ZERO && self.mag.is_some() {
            self.k.tau[D::Mag as usize] += inp.magazine.dot(s.magazine.axis);
            self.k.external(s.magazine.origin + s.magazine.axis * (0.11 + self.k.q[D::Mag as usize]), inp.magazine);
        }
    }

    fn forces(&mut self, inp: &Inputs, out: &mut Output) {
        self.fire_control();
        self.action();
        self.magazine_forces();
        self.feeding();
        self.shoot(inp, out);
        self.flying();
    }

    fn weigh(&self) -> MassProps {
        let s = &*self.spec;
        let mut acc = self.fix.body.clone();
        let small = |m: f64, r: f64| DMat3::from_diagonal(DVec3::splat(m * r * r));
        let sz = self.k.q[D::Slide as usize];
        let ms = s.slide.mass + s.recoil_spring.mass / 3.0;
        acc.add(ms, s.slide.com + DVec3::Z * sz, DMat3::from_diagonal(DVec3::new(8.6e-4, 8.7e-4, 4.6e-5) * (ms / 0.34)));
        let (o, a) = self.barrel_pose();
        acc.add(s.barrel.mass, at_x(0.0, o + a * s.barrel.com.z), DMat3::from_diagonal(DVec3::new(s.barrel.inertia, s.barrel.inertia, 4.5e-6)));
        let up = turn(self.k.q[D::Hammer as usize]).perp();
        acc.add(s.hammer.mass, at_x(0.0, zy(s.hammer.pivot) + up * s.hammer.com_r), small(s.hammer.mass, 0.011));
        acc.add(s.firing_pin.mass, DVec3::new(0.0, 0.0, self.k.q[D::Pin as usize] - 0.5 * s.firing_pin.length), small(s.firing_pin.mass, 0.017));
        acc.add(s.extractor.mass, s.extractor.pivot + DVec3::Z * (sz + 0.01), small(s.extractor.mass, 0.009));
        if let Some(m) = &self.mag {
            let sunk = self.k.q[D::Mag as usize];
            m.accumulate(s, &self.fix.col, self.k.q[D::Follower as usize], sunk, &mut acc);
        }
        for c in self.loose.iter().flatten() {
            acc.add_cart(c);
        }
        acc.finish()
    }

    fn release(&mut self, inp: &Inputs, out: &mut Output) {
        let s = self.spec.clone();
        if let Some(m) = &mut self.mag {
            m.follow(&self.fix.col);
            m.blink();
        }
        for slot in &mut self.loose {
            let Some(c) = slot else { continue };
            let reach = 0.5 * c.len(&s.cartridge) + 0.004;
            let well = s.magazine.origin.y - s.magazine.well_length;
            // A hard knock can throw a round down through an empty well or out behind the slide.
            if c.fly.is_none() && (c.c.y < well || c.c.x < s.slide.z_rear - reach || c.c.x > s.slide.z_front + 0.03) {
                c.take_off();
            }
            let Some(f) = &c.fly else { continue };
            let p = f.pos;
            let clear = p.x < -s.slide.width * 0.5 - reach
                || p.x > s.slide.width * 0.5 + reach
                || p.y > s.slide.y_top + reach
                || p.y < well
                || p.z < s.slide.z_rear - reach
                || p.z > s.slide.z_front + 0.03;
            if clear {
                out.rounds.push(c.leave(inp));
                *slot = None;
            }
        }
        let i = D::Mag as usize;
        if self.mag.is_some() && self.k.q[i] > s.magazine.well_length + 5.0e-4 {
            let mut mag = self.mag.take().unwrap();
            mag.bulk = None;
            let by = self.fix.col.down * self.k.q[i];
            mag.shift(-by);
            mag.follower = self.k.q[D::Follower as usize] - self.k.q[i];
            mag.follower_v = 0.0;
            for c in &mut mag.rounds {
                c.v = DVec2::ZERO;
                c.w = 0.0;
            }
            let pos = s.magazine.origin + at_x(0.0, by);
            let com = at_x(0.0, zy(s.magazine.com) + by);
            out.magazine = Some(Box::new(Loose {
                what: AnyMagazine::Pistol(mag, s.clone()),
                pos,
                rot: DQuat::IDENTITY,
                vel: inp.lin + inp.ang.cross(com) + s.magazine.axis * self.k.v[i],
                ang: inp.ang,
            }));
            self.sides.latch = Side::Past;
            self.k.v[i] = 0.0;
            self.k.wake();
        }
    }

    fn rest(&mut self) {
        if let Some(m) = &mut self.mag {
            m.join(&self.spec, &self.fix.col, self.k.q[D::Mag as usize]);
        }
    }

    fn still(&self) -> bool {
        // Nobody sees the last millimetres per second of the column under a closed slide.
        let hidden = if self.in_battery() { 5.0 } else { 1.0 };
        let slow = |c: &Cart, much: f64| c.fly.is_none() && c.v.length() < 4.0e-3 * much && c.w.abs() < 0.6 * much;
        let held = || self.mag.iter().flat_map(|m| m.rounds[..m.n].iter());
        self.shot.is_none()
            && self.k.v[D::Follower as usize].abs() < 3.0e-3 * hidden
            && self.loose.iter().flatten().all(|c| slow(c, 1.0))
            && held().all(|c| slow(c, hidden))
    }
}

impl Fixed {
    fn new(s: &Spec) -> Fixed {
        let small = |m: f64, r: f64| DMat3::from_diagonal(DVec3::splat(m * r * r));
        let mut body = Accumulator::new();
        body.add(s.frame.mass, s.frame.com, DMat3::from_diagonal(s.frame.inertia));
        body.add(s.guide_rod.mass, DVec3::new(0.0, s.recoil_spring.y, 0.5 * (s.guide_rod.z0 + s.guide_rod.z1)), DMat3::from_diagonal(DVec3::new(8.2e-6, 8.2e-6, 6.0e-8)));
        body.add(2.0 / 3.0 * s.recoil_spring.mass, DVec3::new(0.0, s.recoil_spring.y, 0.060), small(s.recoil_spring.mass, 0.02));
        body.add(s.sear.mass, s.sear.pivot, small(s.sear.mass, 0.006));
        body.add(s.trigger.mass, s.trigger.pivot - DVec3::Y * 0.0085, small(s.trigger.mass, 0.010));
        body.add(s.trigger_bar.mass, s.trigger_bar.com, small(s.trigger_bar.mass, 0.022));
        body.add(s.disconnector.mass, DVec3::new(-0.0108, -0.017, s.disconnector.z), small(s.disconnector.mass, 0.003));
        body.add(s.slide_stop.mass, s.slide_stop.pivot - DVec3::Z * 0.012, small(s.slide_stop.mass, 0.015));
        body.add(s.decocker.mass, s.decocker.pivot, small(s.decocker.mass, 0.009));
        body.add(s.mag_catch.mass, DVec3::new(0.0, s.mag_catch.y, s.mag_catch.z), small(s.mag_catch.mass, 0.009));
        let m = &s.mainspring;
        let strut = p2(-libm::cos(m.strut_phase), libm::sin(m.strut_phase)) * m.strut_r;
        let strut0 = (zy(s.hammer.pivot) + strut - zy(m.seat)).length();
        Fixed { col: Column::new(s), bore: Bore::new(&s.chamber), body, strut, strut0 }
    }
}

/// Row and inertia of the barrel at a travel, for the slope of its cam there.
fn barrel_row(s: &Spec, q: f64, (rise, swing, _): Slope) -> (Row, f64) {
    let b = &s.barrel;
    let j = p2(1.0, rise + swing * (b.com.z - b.cam_z));
    let at = zy(b.com) + DVec2::X * q;
    let row = Row::new(b.mass, b.mass * j.y, b.mass * at.perp_dot(j) + b.inertia * swing);
    (row, b.mass * (1.0 + j.y * j.y) + b.inertia * swing * swing)
}

fn barrel_pose(s: &Spec, b: f64, (y, tilt): Pose) -> (DVec2, DVec2) {
    let a = turn(tilt);
    (p2(b, y) + DVec2::X * s.barrel.cam_z - a * s.barrel.cam_z, a)
}

/// Length of the mainspring's strut and where it stands on the hammer, for a hammer that looks along `fwd`.
pub(crate) fn strut(s: &Spec, fix: &Fixed, fwd: DVec2) -> (f64, DVec2) {
    let p = zy(s.hammer.pivot) + fwd.rotate(fix.strut);
    ((p - zy(s.mainspring.seat)).length(), p)
}

/// Height and tilt of the barrel at its cam.
type Pose = (f64, f64);
/// Rise, swing and curvature of the cam per unit of travel.
type Slope = (f64, f64, f64);

/// Height and tilt of the barrel at the cam for a rearward travel, with derivatives.
pub(crate) fn cam(s: &Spec, b: f64) -> (Pose, Slope) {
    let k = &s.barrel;
    let len = k.drop_end - k.lock_travel;
    let u = ((-b - k.lock_travel) / len).clamp(0.0, 1.0);
    let f = u * u * (3.0 - 2.0 * u);
    let df = 6.0 * u * (1.0 - u) / len;
    let ddf = if u > 0.0 && u < 1.0 { (6.0 - 12.0 * u) / (len * len) } else { 0.0 };
    ((-k.drop * f, k.tilt * f), (k.drop * df, -k.tilt * df, -k.drop * ddf))
}
