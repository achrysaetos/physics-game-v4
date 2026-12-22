//! The pistol: state, the outside interface, and the coupled solve of frame and parts.

use crate::cart::{at_x, p2, pitch, turn, zy, Cart, Round};
use crate::events::{Event, Hit, Hits, Part, H};
use crate::magazine::{Accumulator, Column, Magazine, MassProps, Rng};
use crate::shot::{Muzzle, Shot};
use crate::spec::Spec;
use glam::{DMat3, DQuat, DVec2, DVec3};
use std::sync::Arc;

pub const DT: f64 = 1.0 / 6000.0;
pub const SUBSTEPS: usize = 8;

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

/// Which side of a hook the other part is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Side {
    /// Held or able to be held.
    Behind,
    /// Slipped past.
    Past,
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

/// What the outside does to the gun during one base step. Gun axes, SI units.
/// Every force given here acts on the gun through the mechanism and is already
/// part of the returned wrench. Apply only the opposite force to the hand.
#[derive(Clone, Copy, Debug)]
pub struct Inputs {
    /// Velocity of the gun origin.
    pub lin: DVec3,
    /// Angular velocity.
    pub ang: DVec3,
    pub gravity: DVec3,
    /// Rearward force on the trigger pad.
    pub finger: f64,
    /// Hand on the slide: force and the point it acts at.
    pub slide: Option<(DVec3, DVec3)>,
    /// Thumb on the slide stop, down positive, up negative.
    pub slide_stop: f64,
    /// Thumb on the magazine catch.
    pub mag_catch: f64,
    /// Thumb on the hammer spur, rearward positive, easing it down negative.
    pub hammer: f64,
    /// Thumb on the decocking lever.
    pub decocker: f64,
    /// Hand on the magazine while it is in the well.
    pub magazine: DVec3,
}

impl Inputs {
    pub fn at_rest(gravity: DVec3) -> Inputs {
        Inputs {
            lin: DVec3::ZERO,
            ang: DVec3::ZERO,
            gravity,
            finger: 0.0,
            slide: None,
            slide_stop: 0.0,
            mag_catch: 0.0,
            hammer: 0.0,
            decocker: 0.0,
            magazine: DVec3::ZERO,
        }
    }

    fn touches(&self) -> [f64; 12] {
        let (f, p) = self.slide.unwrap_or_default();
        let m = self.magazine;
        [self.finger, f.x, f.y, f.z, p.y, self.slide_stop, self.mag_catch, self.hammer, self.decocker, m.x, m.y, m.z]
    }
}

/// A body handed to the outside world. Gun axes at the end of the base step.
#[derive(Clone, Debug)]
pub struct Loose<T> {
    pub what: T,
    /// Reference point: the head centre of a cartridge, `magazine.origin` of a magazine.
    pub pos: DVec3,
    pub rot: DQuat,
    /// Velocity of the centre of mass, including the motion of the gun.
    pub vel: DVec3,
    /// Angular velocity, including that of the gun.
    pub ang: DVec3,
}

#[derive(Clone, Debug, Default)]
pub struct Output {
    /// Mean force and torque about the gun origin over the step. Apply them to a
    /// rigid body that has the mass, centre of mass and inertia of `mass_props`.
    pub force: DVec3,
    pub torque: DVec3,
    pub muzzle: Option<Muzzle>,
    pub rounds: Vec<Loose<Round>>,
    pub magazine: Option<Loose<Magazine>>,
}

/// Plane reaction basis of one coordinate at the gun origin: (z force, y force, nose-up torque).
pub(crate) type Row = DVec3;

#[derive(Clone, Copy)]
pub(crate) struct Mobility {
    pub u: [Row; N],
    pub d: [f64; N],
    /// Barrel velocity per unit of its coordinate: rise and nose-up turn.
    pub rise: f64,
    pub swing: f64,
    pub bend: f64,
}

#[derive(Clone)]
pub struct Pistol {
    pub spec: Arc<Spec>,
    pub(crate) col: Arc<Column>,
    pub(crate) q: [f64; N],
    pub(crate) v: [f64; N],
    pub(crate) tau: [f64; N],
    pub(crate) mob: Mobility,
    pub(crate) sides: Sides,
    /// The firing pin is in front of its block.
    pub(crate) pin_past: bool,
    pub(crate) sear_grip: f64,
    pub(crate) stop_grip: f64,
    pub(crate) rail_grip: f64,
    pub(crate) mag: Option<Magazine>,
    pub(crate) loose: [Option<Cart>; 3],
    pub(crate) shot: Option<Shot>,
    pub(crate) rng: Rng,
    pub(crate) hits: Hits,
    /// External wrench of the current inner step, gun origin.
    pub(crate) ext: (DVec3, DVec3),
    /// Frame acceleration minus gravity at the origin, and angular acceleration.
    pub(crate) felt: (DVec3, DVec3),
    pub(crate) ang: DVec3,
    past: Option<Past>,
    /// Plane wrench of everything outside, followed from `outside_push`.
    hand: Row,
    calm: u32,
    asleep: Option<Asleep>,
    props: MassProps,
    pub(crate) strut0: f64,
}

/// What the last step left behind, to work out the force of the hand on the frame.
#[derive(Clone, Copy)]
struct Past {
    lin: DVec3,
    ang: DVec3,
    force: DVec3,
    torque: DVec3,
}

#[derive(Clone, Copy)]
struct Asleep {
    touches: [f64; 12],
    felt: DVec3,
}

impl Pistol {
    /// An empty gun without a magazine, its hammer at rest on the half cock notch. `seed` drives shot to shot variation.
    pub fn new(spec: Arc<Spec>, seed: u64) -> Pistol {
        let col = Arc::new(Column::new(&spec));
        let zero = Mobility { u: [Row::ZERO; N], d: [1.0; N], rise: 0.0, swing: 0.0, bend: 0.0 };
        let mut gun = Pistol {
            col,
            q: [0.0; N],
            v: [0.0; N],
            tau: [0.0; N],
            mob: zero,
            sides: Sides { full: Side::Past, half: Side::Past, tab: Side::Behind, lug: Side::Behind, notch: Side::Past, latch: Side::Past },
            pin_past: false,
            sear_grip: 0.0,
            stop_grip: 0.0,
            rail_grip: 0.0,
            mag: None,
            loose: [None; 3],
            shot: None,
            rng: Rng::new(seed),
            hits: Hits::new(),
            ext: (DVec3::ZERO, DVec3::ZERO),
            felt: (DVec3::Y * 9.81, DVec3::ZERO),
            ang: DVec3::ZERO,
            past: None,
            hand: Row::ZERO,
            calm: 0,
            asleep: None,
            props: MassProps { mass: 1.0, com: DVec3::ZERO, inertia: DMat3::IDENTITY },
            strut0: 0.0,
            spec,
        };
        let s = &gun.spec;
        gun.q[D::Pin as usize] = -s.firing_pin.rest_gap;
        gun.q[D::Hammer as usize] = s.hammer.half + 1.0e-4;
        gun.sides.half = Side::Behind;
        gun.strut0 = gun.strut_length(0.0).0;
        gun.props = gun.weigh();
        gun
    }

    /// A magazine seated on its catch.
    pub fn with_magazine(mut self, mag: Magazine) -> Pistol {
        self.v[D::Mag as usize] = 0.0;
        self.q[D::Mag as usize] = 0.0;
        self.q[D::Follower as usize] = mag.follower;
        self.sides.latch = Side::Behind;
        let press = self.spec.slide.rail_y;
        let mut mag = mag;
        // The closed slide holds the top round down and flat. Start a little lower still,
        // so the spring lifts the column into contact.
        if mag.n > 0 {
            let top = &mut mag.rounds[mag.n - 1];
            *top = Cart::new(&self.spec.cartridge, top.round, top.side, top.head(), DVec2::X);
            let need = top.at(0.0, self.spec.cartridge.rim_r).y - press + 0.0012;
            let by = self.col.down * (need / -self.col.down.y);
            mag.shift(by);
            for c in &mut mag.rounds[..mag.n] {
                c.rail = crate::cart::Rail::Under;
            }
            self.q[D::Follower as usize] += by.length();
        }
        self.mag = Some(mag);
        self.wake();
        self.props = self.weigh();
        self
    }

    /// A live round in the chamber under a closed slide.
    pub fn with_chambered(mut self, round: Round) -> Pistol {
        let mut c = Cart::new(&self.spec.cartridge, round, 1.0, p2(2.0e-5, 0.0), DVec2::X);
        c.hook = crate::cart::Hook::Under;
        self.loose[0] = Some(c);
        self.wake();
        self.props = self.weigh();
        self
    }

    pub fn with_hammer_cocked(mut self) -> Pistol {
        self.q[D::Hammer as usize] = self.spec.hammer.cock + 1.0e-4;
        self.q[D::Sear as usize] = 0.0;
        self.sides.full = Side::Behind;
        self.sides.half = Side::Behind;
        self.q[D::Trigger as usize] = self.spec.hammer.hold_travel / self.spec.trigger.bar_r;
        self.wake();
        self
    }

    pub(crate) fn wake(&mut self) {
        self.asleep = None;
        self.calm = 0;
    }

    /// Advance one base step of 1/6000 s.
    pub fn step(&mut self, inp: &Inputs) -> Output {
        self.hits.list.clear();
        self.hits.now = 0.0;
        self.ang = inp.ang;
        let push = self.outside_push(inp);
        let touches = inp.touches();
        if let Some(a) = &self.asleep {
            let moved = (self.felt.0 - a.felt).length() > 8.0 || self.felt.1.length() > 150.0;
            if !moved && a.touches.iter().zip(&touches).all(|(a, b)| (a - b).abs() < 0.03) {
                self.ext = (DVec3::ZERO, DVec3::ZERO);
                self.touch(inp);
                let (force, torque) = self.ext;
                self.hand = push;
                self.past = Some(Past { lin: inp.lin, ang: inp.ang, force, torque });
                return Output { force, torque, ..Output::default() };
            }
            self.wake();
        }

        let mut out = Output::default();
        let (inv, follow) = self.frame_inverse();
        self.hand += (push - self.hand) * follow;
        let hand = self.hand;
        let mut force = DVec3::ZERO;
        let mut torque = DVec3::ZERO;
        for _ in 0..SUBSTEPS {
            let (f, t) = self.inner(inp, &hand, &inv, &mut out);
            force += f;
            torque += t;
            self.hits.tick();
        }
        out.force = force / SUBSTEPS as f64;
        out.torque = torque / SUBSTEPS as f64;
        self.past = Some(Past { lin: inp.lin, ang: inp.ang, force: out.force, torque: out.torque });
        self.release(inp, &mut out);
        for c in self.loose.iter_mut().flatten() {
            c.round.heat *= 1.0 - DT / 45.0;
        }
        self.props = self.weigh();
        self.settle(touches);
        out
    }

    /// Wrench of everything outside the mechanism except gravity, from how the
    /// frame moved during the last step. (plane wrench, felt acceleration is stored)
    fn outside_push(&mut self, inp: &Inputs) -> Row {
        let p = self.props;
        let w = inp.ang;
        let (lin, ang) = match &self.past {
            Some(old) => ((inp.lin - old.lin) / DT + w.cross(inp.lin), (inp.ang - old.ang) / DT),
            None => (DVec3::ZERO, DVec3::ZERO),
        };
        // An impact of the frame on something hard lands within one step.
        let felt = (lin - inp.gravity).clamp_length_max(3.0e4);
        let ang = ang.clamp_length_max(6.0e5);
        self.felt = (felt, ang);
        let io = p.inertia + shifted(p.mass, p.com);
        // The gun's own centrifugal terms stay in, since they hardly change over a step.
        let force = (felt + ang.cross(p.com)) * p.mass;
        let torque = io * ang + p.com.cross(felt) * p.mass;
        let (f0, t0) = self.past.map_or((DVec3::ZERO, DVec3::ZERO), |o| (o.force, o.torque));
        let (f, t) = (force - f0, torque - t0);
        Row::new(f.z, f.y, -t.x)
    }

    /// Inverse of the frame's plane inertia as felt when every free part is let go, and
    /// how fast the estimate of the hand may follow. A rigid hold answers each step with
    /// the opposite of the last wrench, a loop whose gain is free mass over frame mass, so
    /// following at frame mass over whole mass settles it for any hold.
    fn frame_inverse(&mut self) -> (DMat3, f64) {
        self.mobility();
        let p = self.props;
        let c = zy(p.com);
        let io = p.inertia.x_axis.x + p.mass * c.length_squared();
        let m = p.mass;
        let mut a = DMat3::from_cols(
            DVec3::new(m, 0.0, -m * c.y),
            DVec3::new(0.0, m, m * c.x),
            DVec3::new(-m * c.y, m * c.x, io),
        );
        let mut drop = |u: Row, d: f64| a -= DMat3::from_cols(u * u.x, u * u.y, u * u.z) * (1.0 / d);
        for i in 0..N {
            if self.active(i) {
                drop(self.mob.u[i], self.mob.d[i]);
            }
        }
        let carts = self.mag.iter().flat_map(|m| m.rounds[..m.n].iter()).chain(self.loose.iter().flatten());
        for c in carts {
            let at = c.fly.map_or(c.c, |f| zy(f.pos));
            drop(Row::new(c.m, 0.0, -c.m * at.y), c.m);
            drop(Row::new(0.0, c.m, c.m * at.x), c.m);
            drop(Row::new(0.0, 0.0, c.it), c.it);
        }
        let inv = a.inverse();
        let gain = (m * inv.x_axis.x).max(m * inv.y_axis.y).max(io * inv.z_axis.z);
        (inv, 1.0 / gain)
    }

    pub(crate) fn active(&self, i: usize) -> bool {
        self.mag.is_some() || (i != D::Follower as usize && i != D::Mag as usize)
    }

    fn inner(&mut self, inp: &Inputs, hand: &Row, inv: &DMat3, out: &mut Output) -> (DVec3, DVec3) {
        self.tau = [0.0; N];
        self.ext = (DVec3::ZERO, DVec3::ZERO);
        self.mobility();
        self.touch(inp);
        self.fire_control();
        self.action();
        self.magazine_forces();
        self.feeding();
        self.shoot(inp, out);
        self.flying();

        let s_mag = self.spec.magazine.com + self.spec.magazine.axis * self.q[D::Mag as usize];
        // Frame first, with every free part carried only by the forces on it.
        let mut rhs = *hand + Row::new(self.ext.0.z, self.ext.0.y, -self.ext.1.x);
        for (i, at) in [(D::Slide, self.slide_centre()), (D::Mag, s_mag), (D::Follower, s_mag)] {
            let u = self.mob.u[i as usize];
            let out = -self.ang.cross(self.ang.cross(at));
            self.tau[i as usize] += u.x * out.z + u.y * out.y;
        }
        let bent = self.v[D::Barrel as usize].powi(2) * self.spec.barrel.mass * self.mob.bend;
        rhs.y -= bent;
        for i in 0..N {
            if self.active(i) {
                rhs -= self.mob.u[i] * (self.tau[i] / self.mob.d[i]);
            }
        }
        let carts = self.mag.iter().flat_map(|m| m.rounds[..m.n].iter()).chain(self.loose.iter().flatten());
        for c in carts.filter(|c| c.fly.is_none()) {
            rhs -= Row::new(c.f.x, c.f.y, c.c.perp_dot(c.f) + c.t);
        }
        let acc = *inv * rhs;

        // Then the parts, and the reaction their motion leaves on the whole gun.
        let mut back = Row::ZERO;
        let mut momentum = DVec3::ZERO;
        let mut moment = DVec3::ZERO;
        let w = self.ang;
        for i in 0..N {
            if !self.active(i) {
                continue;
            }
            let u = self.mob.u[i];
            let a = (self.tau[i] - u.dot(acc)) / self.mob.d[i];
            let was = self.v[i];
            self.v[i] += a * H;
            self.q[i] += self.v[i] * H;
            // Parts that turn or ride the cam change direction, so take the change of
            // momentum itself. It balances to the last digit whatever the step.
            back -= match i {
                BARREL => (barrel_row(&self.spec, self.q[i]).0.0 * self.v[i] - u * was) / H,
                HAMMER => (hammer_row(&self.spec, self.q[i]).0 * self.v[i] - u * was) / H,
                _ => u * a,
            };
            let p = DVec3::new(0.0, u.y, u.x) * self.v[i];
            momentum += p;
        }
        moment += self.slide_centre().cross(w.cross(momentum));
        let down = self.felt.0;
        let out_z = p2(w.x * w.x + w.y * w.y, -w.y * w.z);
        let out_y = p2(-w.y * w.z, w.x * w.x + w.z * w.z);
        let mut loose = (DVec3::ZERO, DVec3::ZERO);
        let mut carry = |c: &mut Cart| {
            if let Some(f) = &mut c.fly {
                let base = DVec3::new(down.x, acc.y, acc.x);
                let turn = DVec3::new(-acc.z, self.felt.1.y, self.felt.1.z);
                let rel = -(base + turn.cross(f.pos) + w.cross(w.cross(f.pos)) + 2.0 * w.cross(f.vel));
                f.vel += rel * H;
                f.ang -= (turn + w.cross(f.ang)) * H;
                loose.0 -= rel * c.m;
                loose.1 += turn * c.it - f.pos.cross(rel) * c.m;
                f.pos += f.vel * H;
                f.rot = (f.rot + DQuat::from_xyzw(f.ang.x, f.ang.y, f.ang.z, 0.0) * f.rot * (0.5 * H)).normalize();
                f.time += H;
                c.f = DVec2::ZERO;
                c.t = 0.0;
                return;
            }
            let at = c.c;
            let a = c.f / c.m - p2(acc.x - acc.z * at.y, acc.y + acc.z * at.x) + p2(out_z.dot(at), out_y.dot(at));
            let wa = c.t / c.it - acc.z;
            c.v += a * H;
            c.w += wa * H;
            let f = a * c.m;
            back -= Row::new(f.x, f.y, at.perp_dot(f) + wa * c.it);
            momentum += at_x(0.0, c.v) * c.m;
            c.integrate();
        };
        if let Some(m) = &mut self.mag {
            m.rounds[..m.n].iter_mut().for_each(&mut carry);
        }
        self.loose.iter_mut().flatten().for_each(&mut carry);
        let force = self.ext.0 + loose.0 + DVec3::new(0.0, back.y, back.x) - 2.0 * w.cross(momentum);
        let torque = self.ext.1 + loose.1 - DVec3::X * back.z - 2.0 * moment;
        (force, torque)
    }

    fn slide_centre(&self) -> DVec3 {
        DVec3::new(0.0, 0.0, 0.02 + self.q[D::Slide as usize])
    }

    /// Push at a point by something outside: joins the wrench.
    pub(crate) fn external(&mut self, p: DVec3, f: DVec3) {
        self.ext.0 += f;
        self.ext.1 += p.cross(f);
    }

    /// Hands and fingers.
    fn touch(&mut self, inp: &Inputs) {
        let s = self.spec.clone();
        if inp.finger != 0.0 {
            let (p, arm) = self.pad();
            self.tau[D::Trigger as usize] += inp.finger * arm;
            self.external(p, DVec3::NEG_Z * inp.finger);
        }
        if let Some((f, p)) = inp.slide {
            self.tau[D::Slide as usize] += f.z;
            self.external(p, f);
        }
        if inp.slide_stop != 0.0 {
            let st = &s.slide_stop;
            self.tau[D::Stop as usize] -= inp.slide_stop * (st.pivot.z - st.thumb_z);
            self.external(DVec3::new(0.014, st.pivot.y, st.thumb_z), DVec3::NEG_Y * inp.slide_stop);
        }
        if inp.mag_catch != 0.0 {
            self.tau[D::Catch as usize] += inp.mag_catch;
            self.external(DVec3::new(0.015, s.mag_catch.y, s.mag_catch.z), DVec3::NEG_X * inp.mag_catch);
        }
        if inp.hammer != 0.0 {
            let up = turn(self.q[D::Hammer as usize]).perp();
            let r = up * s.hammer.spur_r;
            self.tau[D::Hammer as usize] += inp.hammer * s.hammer.spur_r;
            self.external(at_x(0.0, zy(s.hammer.pivot) + r), at_x(0.0, r.perp().normalize() * inp.hammer));
        }
        if inp.decocker != 0.0 {
            let d = &s.decocker;
            self.tau[D::Decock as usize] += inp.decocker * d.thumb_r;
            self.external(d.pivot - DVec3::Z * d.thumb_r, DVec3::NEG_Y * inp.decocker);
        }
        if inp.magazine != DVec3::ZERO && self.mag.is_some() {
            self.tau[D::Mag as usize] += inp.magazine.dot(s.magazine.axis);
            self.external(s.magazine.origin + s.magazine.axis * (0.11 + self.q[D::Mag as usize]), inp.magazine);
        }
    }

    fn mobility(&mut self) {
        let s = &*self.spec;
        let m = &mut self.mob;
        let q = &self.q;
        let slider = |mass: f64, dir: DVec2, at: DVec2| (Row::new(mass * dir.x, mass * dir.y, mass * at.perp_dot(dir)), mass * dir.length_squared());
        let mut put = |i: D, r: (Row, f64)| {
            m.u[i as usize] = r.0;
            m.d[i as usize] = r.1;
        };
        let z = DVec2::X;
        let y = DVec2::Y;
        let sz = q[D::Slide as usize];
        put(D::Slide, slider(s.slide.mass + s.extractor.mass + s.recoil_spring.mass / 3.0, z, zy(s.slide.com) + z * sz));

        let ((row, d), slope) = barrel_row(s, q[D::Barrel as usize]);
        put(D::Barrel, (row, d));
        put(D::Hammer, hammer_row(s, q[D::Hammer as usize]));
        put(D::Sear, lever(s.sear.mass, s.sear.inertia, zy(s.sear.pivot), p2(0.002, 0.003), -1.0));
        let t = &s.trigger;
        let mut row = lever(t.mass, t.inertia, zy(t.pivot), p2(0.0, -0.0085), -1.0);
        let bar = slider(s.trigger_bar.mass, z * t.bar_r, zy(s.trigger_bar.com));
        row.0 += bar.0;
        row.1 += bar.1;
        put(D::Trigger, row);
        put(D::Bar, slider(s.trigger_bar.drop_mass, y, p2(-0.045, -0.022)));
        put(D::Disc, slider(s.disconnector.mass, y, p2(s.disconnector.z, -0.017)));
        put(D::Pin, slider(s.firing_pin.mass, z, DVec2::ZERO));
        put(D::Extractor, (Row::ZERO, s.extractor.eff_mass));
        let st = &s.slide_stop;
        put(D::Stop, lever(st.mass, st.inertia, zy(st.pivot), p2(-0.012, 0.0), -1.0));
        let g = &s.magazine;
        let down = self.col.down;
        put(D::Follower, slider(g.follower_mass + g.spring_mass / 3.0, down, self.col.lip + down * (q[D::Follower as usize] + 0.012)));
        put(D::Mag, slider(g.mass + g.spring_mass * 2.0 / 3.0, down, zy(g.com) + down * q[D::Mag as usize]));
        put(D::Catch, (Row::ZERO, s.mag_catch.mass));
        put(D::Decock, (Row::ZERO, s.decocker.inertia));
        (m.rise, m.swing, m.bend) = slope;
    }

    fn weigh(&self) -> MassProps {
        let s = &*self.spec;
        let mut acc = Accumulator::new();
        let small = |m: f64, r: f64| DMat3::from_diagonal(DVec3::splat(m * r * r));
        acc.add(s.frame.mass, s.frame.com, DMat3::from_diagonal(s.frame.inertia));
        acc.add(s.guide_rod.mass, DVec3::new(0.0, s.recoil_spring.y, 0.5 * (s.guide_rod.z0 + s.guide_rod.z1)), DMat3::from_diagonal(DVec3::new(8.2e-6, 8.2e-6, 6.0e-8)));
        let sz = self.q[D::Slide as usize];
        // A third of a spring's mass moves with its free end, here and in `mobility`.
        let ms = s.slide.mass + s.recoil_spring.mass / 3.0;
        acc.add(2.0 / 3.0 * s.recoil_spring.mass, DVec3::new(0.0, s.recoil_spring.y, 0.060), small(s.recoil_spring.mass, 0.02));
        acc.add(ms, s.slide.com + DVec3::Z * sz, DMat3::from_diagonal(DVec3::new(8.6e-4, 8.7e-4, 4.6e-5) * (ms / 0.34)));
        let (o, a) = self.barrel_pose();
        acc.add(s.barrel.mass, at_x(0.0, o + a * s.barrel.com.z), DMat3::from_diagonal(DVec3::new(s.barrel.inertia, s.barrel.inertia, 4.5e-6)));
        let up = turn(self.q[D::Hammer as usize]).perp();
        acc.add(s.hammer.mass, at_x(0.0, zy(s.hammer.pivot) + up * s.hammer.com_r), small(s.hammer.mass, 0.011));
        acc.add(s.sear.mass, s.sear.pivot, small(s.sear.mass, 0.006));
        acc.add(s.trigger.mass, s.trigger.pivot - DVec3::Y * 0.0085, small(s.trigger.mass, 0.010));
        acc.add(s.trigger_bar.mass, s.trigger_bar.com, small(s.trigger_bar.mass, 0.022));
        acc.add(s.disconnector.mass, DVec3::new(-0.0108, -0.017, s.disconnector.z), small(s.disconnector.mass, 0.003));
        acc.add(s.firing_pin.mass, DVec3::new(0.0, 0.0, self.q[D::Pin as usize] - 0.5 * s.firing_pin.length), small(s.firing_pin.mass, 0.017));
        acc.add(s.extractor.mass, s.extractor.pivot + DVec3::Z * (sz + 0.01), small(s.extractor.mass, 0.009));
        acc.add(s.slide_stop.mass, s.slide_stop.pivot - DVec3::Z * 0.012, small(s.slide_stop.mass, 0.015));
        acc.add(s.decocker.mass, s.decocker.pivot, small(s.decocker.mass, 0.009));
        acc.add(s.mag_catch.mass, DVec3::new(0.0, s.mag_catch.y, s.mag_catch.z), small(s.mag_catch.mass, 0.009));
        if let Some(m) = &self.mag {
            let mut m = m.clone();
            m.follower = self.q[D::Follower as usize] - self.q[D::Mag as usize];
            let by = self.col.down * self.q[D::Mag as usize];
            m.shift(-by);
            m.accumulate(s, by, &mut acc);
        }
        for c in self.loose.iter().flatten() {
            acc.add_cart(c, DVec2::ZERO);
        }
        acc.finish()
    }

    fn settle(&mut self, touches: [f64; 12]) {
        let slow = self.shot.is_none()
            && self.loose.iter().flatten().all(|c| c.fly.is_none() && c.v.length() < 4.0e-3 && c.w.abs() < 0.6)
            && self.mag.iter().all(|m| m.rounds[..m.n].iter().all(|c| c.v.length() < 4.0e-3 && c.w.abs() < 0.6))
            && (0..N).all(|i| {
                let turning = matches!(i, 2 | 3 | 4 | 9 | 13);
                self.v[i].abs() < if turning { 0.25 } else { 3.0e-3 }
            });
        self.calm = if slow { self.calm + 1 } else { 0 };
        if self.calm > 30 {
            self.v = [0.0; N];
            for c in self.loose.iter_mut().flatten().chain(self.mag.iter_mut().flat_map(|m| m.rounds.iter_mut())) {
                c.v = DVec2::ZERO;
                c.w = 0.0;
            }
            self.asleep = Some(Asleep { touches, felt: self.felt.0 });
        }
    }

    fn release(&mut self, inp: &Inputs, out: &mut Output) {
        let s = self.spec.clone();
        for slot in &mut self.loose {
            let Some(c) = slot else { continue };
            let Some(f) = &c.fly else { continue };
            let p = f.pos;
            let reach = 0.5 * c.len(&s.cartridge) + 0.004;
            let clear = p.x < -s.slide.width * 0.5 - reach
                || p.x > s.slide.width * 0.5 + reach
                || p.y > s.slide.y_top + reach
                || p.y < s.magazine.origin.y - s.magazine.well_length
                || p.z > s.slide.z_front + 0.03;
            if clear {
                let (pos, rot) = c.pose();
                out.rounds.push(Loose {
                    what: c.round,
                    pos,
                    rot,
                    vel: inp.lin + inp.ang.cross(p) + f.vel,
                    ang: inp.ang + f.ang,
                });
                *slot = None;
            }
        }
        let i = D::Mag as usize;
        if self.mag.is_some() && self.q[i] > s.magazine.well_length + 5.0e-4 {
            let mut mag = self.mag.take().unwrap();
            let by = self.col.down * self.q[i];
            mag.shift(-by);
            mag.follower = self.q[D::Follower as usize] - self.q[i];
            mag.follower_v = 0.0;
            for c in &mut mag.rounds {
                c.v = DVec2::ZERO;
                c.w = 0.0;
            }
            let pos = s.magazine.origin + at_x(0.0, by);
            let com = at_x(0.0, zy(s.magazine.com) + by);
            out.magazine = Some(Loose {
                what: mag,
                pos,
                rot: DQuat::IDENTITY,
                vel: inp.lin + inp.ang.cross(com) + s.magazine.axis * self.v[i],
                ang: inp.ang,
            });
            self.sides.latch = Side::Past;
            self.v[i] = 0.0;
            self.wake();
        }
    }

    /// Offer a magazine to the well. `pos` is its reference point, all in gun axes and
    /// relative to the gun. It enters when its top is inside the mouth of the well and
    /// lined up with it, and then `Inputs::magazine` pushes it home. Handed back if not.
    #[allow(clippy::result_large_err)]
    pub fn insert_magazine(&mut self, mag: Magazine, pos: DVec3, rot: DQuat, vel: DVec3) -> Result<(), Magazine> {
        let s = self.spec.clone();
        let m = &s.magazine;
        let off = pos - m.origin;
        let deep = off.dot(m.axis);
        let aside = (off - m.axis * deep).length();
        let tilt = 2.0 * libm::acos(rot.w.abs().min(1.0));
        let at_mouth = deep < m.well_length && deep > m.well_length - 0.02;
        if self.mag.is_some() || !at_mouth || aside > m.mouth_tolerance || tilt > m.angle_tolerance {
            return Err(mag);
        }
        let mut mag = mag;
        let by = self.col.down * deep;
        mag.shift(by);
        for c in &mut mag.rounds {
            c.rail = crate::cart::Rail::Front;
            c.v = self.col.down * vel.dot(m.axis);
        }
        let i = D::Mag as usize;
        self.q[i] = deep;
        self.v[i] = vel.dot(m.axis);
        self.q[D::Follower as usize] = mag.follower + deep;
        self.v[D::Follower as usize] = self.v[i];
        self.sides.latch = Side::Past;
        self.mag = Some(mag);
        self.props = self.weigh();
        self.wake();
        Ok(())
    }

    /// Mass, centre of mass and inertia of the whole gun with everything in it.
    pub fn mass_props(&self) -> MassProps {
        self.props
    }

    pub fn events(&self) -> &[Event] {
        &self.hits.list
    }

    /// True while nothing inside moves and the step is almost free.
    pub fn is_asleep(&self) -> bool {
        self.asleep.is_some()
    }

    /// Trigger pad position in gun axes, and its velocity relative to the frame.
    pub fn trigger_pad(&self) -> (DVec3, DVec3) {
        let (p, _) = self.pad();
        let r = p - self.spec.trigger.pivot;
        (p, DVec3::new(self.v[D::Trigger as usize], 0.0, 0.0).cross(r))
    }

    fn pad(&self) -> (DVec3, f64) {
        let t = &self.spec.trigger;
        let d = turn(t.pad_phase - self.q[D::Trigger as usize]);
        (t.pivot + DVec3::new(0.0, -d.x, d.y) * t.pad_r, t.pad_r * d.x)
    }

    /// 0 in battery, negative rearward, and its speed.
    pub fn slide(&self) -> (f64, f64) {
        (self.q[D::Slide as usize], self.v[D::Slide as usize])
    }

    /// Hammer angle, 0 down, `hammer.cock` at full cock, and its rate.
    pub fn hammer(&self) -> (f64, f64) {
        (self.q[D::Hammer as usize], self.v[D::Hammer as usize])
    }

    pub fn trigger_angle(&self) -> f64 {
        self.q[D::Trigger as usize]
    }

    pub fn is_cocked(&self) -> bool {
        self.sides.full == Side::Behind
    }

    pub fn slide_locked(&self) -> bool {
        self.sides.notch == Side::Behind
    }

    pub fn in_battery(&self) -> bool {
        self.q[D::Slide as usize] > -self.spec.disconnector.cam_start
    }

    /// The round in line with the chamber, if any.
    pub fn chambered(&self) -> Option<Round> {
        let mouth = self.spec.chamber.face_z;
        self.loose.iter().flatten().find(|c| c.fly.is_none() && c.at(c.len(&self.spec.cartridge), 0.0).x > mouth + 0.012).map(|c| c.round)
    }

    pub fn magazine(&self) -> Option<&Magazine> {
        self.mag.as_ref()
    }

    /// How far the magazine stands below its seat, its speed out, and whether the catch holds it.
    pub fn magazine_travel(&self) -> Option<(f64, f64, bool)> {
        let i = D::Mag as usize;
        self.mag.as_ref().map(|_| (self.q[i], self.v[i], self.sides.latch == Side::Behind))
    }

    /// Chamber pressure in pascal, 0 when no shot is under way.
    pub fn pressure(&self) -> f64 {
        self.shot.map_or(0.0, |s| s.pressure)
    }

    /// Bullet base centre while the bullet is in the bore.
    pub fn bullet(&self) -> Option<DVec3> {
        let sh = self.shot.filter(|s| s.in_bore())?;
        let (o, a) = self.barrel_pose();
        Some(at_x(0.0, o + a * (self.spec.cartridge.bullet_base + sh.z - self.q[D::Barrel as usize])))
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
    pub fn springs(&self) -> (f64, f64) {
        let s = &self.spec;
        let recoil = -self.q[D::Slide as usize] / s.slide.travel;
        let f = self.mag.as_ref().map_or(0.0, |_| self.q[D::Follower as usize] - self.q[D::Mag as usize]);
        (recoil, (f + s.magazine.follower_empty_rise) / 0.0900)
    }

    /// Pose of a part in gun axes, `None` for magazine parts when no magazine is in the gun.
    pub fn part_pose(&self, part: Part) -> Option<(DVec3, DQuat)> {
        let s = &*self.spec;
        let q = |d: D| self.q[d as usize];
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
                let (_, p) = self.strut_length(q(D::Hammer));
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
            Part::MagSpring => (s.magazine.origin + s.magazine.axis * 0.1130 + sunk, DQuat::IDENTITY),
        })
    }

    pub(crate) fn barrel_pose(&self) -> (DVec2, DVec2) {
        let b = self.q[D::Barrel as usize];
        let (y, tilt) = cam(&self.spec, b).0;
        let a = turn(tilt);
        (p2(b, y) + DVec2::X * self.spec.barrel.cam_z - a * self.spec.barrel.cam_z, a)
    }

    pub(crate) fn strut_length(&self, h: f64) -> (f64, DVec2) {
        let m = &self.spec.mainspring;
        let (s0, c0) = (libm::sin(m.strut_phase), libm::cos(m.strut_phase));
        let t = turn(h);
        let r = p2(-c0, s0);
        let p = zy(self.spec.hammer.pivot) + (t * r.x + t.perp() * r.y) * m.strut_r;
        ((p - zy(m.seat)).length(), p)
    }

    pub(crate) fn strike(&mut self, hit: Hit, energy: f64, speed: f64, pos: DVec3) {
        self.hits.emit(hit, energy, speed, pos);
    }
}

const BARREL: usize = D::Barrel as usize;
const HAMMER: usize = D::Hammer as usize;

/// Momentum row and inertia of a lever. `way` is +1 when its coordinate grows nose up.
fn lever(mass: f64, inertia: f64, pivot: DVec2, arm: DVec2, way: f64) -> (Row, f64) {
    let j = arm.perp() * way;
    let about = inertia - mass * arm.length_squared();
    (Row::new(mass * j.x, mass * j.y, mass * (pivot + arm).perp_dot(j) + about.max(0.0) * way), inertia)
}

fn hammer_row(s: &Spec, q: f64) -> (Row, f64) {
    let h = &s.hammer;
    lever(h.mass, h.inertia, zy(h.pivot), turn(q).perp() * h.com_r, 1.0)
}

/// Row and inertia, then (rise, swing, curvature of the cam) per unit of travel.
fn barrel_row(s: &Spec, q: f64) -> ((Row, f64), (f64, f64, f64)) {
    let b = &s.barrel;
    let (rise, swing, bend) = cam(s, q).1;
    let j = p2(1.0, rise + swing * (b.com.z - b.cam_z));
    let at = zy(b.com) + DVec2::X * q;
    let row = Row::new(b.mass, b.mass * j.y, b.mass * at.perp_dot(j) + b.inertia * swing);
    ((row, b.mass * (1.0 + j.y * j.y) + b.inertia * swing * swing), (rise, swing, bend))
}

pub(crate) fn shifted(m: f64, c: DVec3) -> DMat3 {
    let outer = DMat3::from_cols(c * c.x, c * c.y, c * c.z);
    (DMat3::IDENTITY * c.length_squared() - outer) * m
}

type Pose = (f64, f64);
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
