//! What every gun shares: a rigid frame, parts with one coordinate each, loose cartridges, and the coupled
//! solve that keeps the momentum of the whole to the last digit.

use crate::cart::{at_x, p2, zy, Cart, Round};
use crate::events::{Hit, Hits, Key, H};
use crate::guns::AnyMagazine;
use crate::magazine::{MassProps, Rng};
use crate::shot::Muzzle;
use glam::{DMat3, DQuat, DVec2, DVec3};

pub const DT: f64 = 1.0 / 6000.0;
pub const SUBSTEPS: usize = 8;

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
    /// Hand on the part that works the action, and the point it acts at: the pistol's
    /// slide, the carbine's charging handle, the shotgun's fore-end.
    pub slide: Option<(DVec3, DVec3)>,
    /// Thumb on the slide stop, the bolt catch or the action release: down or in positive, up negative.
    pub slide_stop: f64,
    /// Thumb on the magazine catch.
    pub mag_catch: f64,
    /// Thumb on the hammer spur, rearward positive, easing it down negative.
    pub hammer: f64,
    /// Thumb on the decocking lever, or on the safety with positive toward fire.
    pub decocker: f64,
    /// Hand on the magazine while it is in the well, or on a shell in the loading port.
    pub magazine: DVec3,
    /// Nose-up torque of the hand on that shell, which it holds between thumb and fingers.
    pub tilt: f64,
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
            tilt: 0.0,
        }
    }

    fn touches(&self) -> [f64; 13] {
        let (f, p) = self.slide.unwrap_or_default();
        let m = self.magazine;
        [self.finger, f.x, f.y, f.z, p.y, self.slide_stop, self.mag_catch, self.hammer, self.decocker, m.x, m.y, m.z, self.tilt]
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
    pub magazine: Option<Box<Loose<AnyMagazine>>>,
}

/// Which side of a hook the other part is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Side {
    /// Held or able to be held.
    Behind,
    /// Slipped past.
    Past,
}

/// Plane reaction basis of one coordinate at the gun origin: (z force, y force, nose-up torque).
pub(crate) type Row = DVec3;

/// Index of a coordinate.
pub(crate) trait Coord: Copy {
    fn at(self) -> usize;
}

impl Coord for usize {
    #[inline(always)]
    fn at(self) -> usize {
        self
    }
}

#[derive(Clone)]
pub(crate) struct Core<const N: usize> {
    pub q: [f64; N],
    pub v: [f64; N],
    pub tau: [f64; N],
    /// Momentum of the whole gun per unit speed of each coordinate, and the mass each one moves.
    pub u: [Row; N],
    pub d: [f64; N],
    /// Where the mass of a coordinate is, for the pull of a turning gun on it.
    pub at: [DVec2; N],
    /// Angular momentum about the bore per unit speed, for parts that turn round a lengthwise axis.
    pub spin: [f64; N],
    /// Coordinates that are in the gun now.
    pub on: [bool; N],
    /// Force along y that a curved path asks of the frame.
    pub bend: f64,
    pub hits: Hits,
    /// External wrench of the current inner step, gun origin.
    pub ext: (DVec3, DVec3),
    /// Frame acceleration minus gravity at the origin, and angular acceleration.
    pub felt: (DVec3, DVec3),
    pub ang: DVec3,
    pub rng: Rng,
    past: Option<Past>,
    /// Tag of the cartridge that came in last.
    tag: u8,
    /// Plane wrench of everything outside, followed from `outside_push`.
    hand: Row,
    calm: u32,
    asleep: Option<Asleep>,
    pub props: MassProps,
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
    touches: [f64; 13],
    felt: DVec3,
    /// How much harder than that it feels now, m/s2.
    jolt: f64,
}

impl<const N: usize> Core<N> {
    pub fn new(seed: u64) -> Core<N> {
        Core {
            q: [0.0; N],
            v: [0.0; N],
            tau: [0.0; N],
            u: [Row::ZERO; N],
            d: [1.0; N],
            at: [DVec2::ZERO; N],
            spin: [0.0; N],
            on: [true; N],
            bend: 0.0,
            hits: Hits::new(),
            ext: (DVec3::ZERO, DVec3::ZERO),
            felt: (DVec3::Y * 9.81, DVec3::ZERO),
            ang: DVec3::ZERO,
            rng: Rng::new(seed),
            past: None,
            tag: 0,
            hand: Row::ZERO,
            calm: 0,
            asleep: None,
            props: MassProps { mass: 1.0, com: DVec3::ZERO, inertia: DMat3::IDENTITY },
        }
    }

    /// Take in a cartridge, so its contacts are its own.
    pub fn welcome(&mut self, c: &mut Cart) {
        self.tag = self.tag.wrapping_add(1);
        c.tag = self.tag;
    }

    pub fn wake(&mut self) {
        self.asleep = None;
        self.calm = 0;
    }

    pub fn is_asleep(&self) -> bool {
        self.asleep.is_some()
    }

    #[inline(always)]
    pub fn inv(&self, d: impl Coord) -> f64 {
        1.0 / self.d[d.at()]
    }

    #[inline(always)]
    pub fn add(&mut self, d: impl Coord, f: f64) {
        self.tau[d.at()] += f;
    }

    #[inline(always)]
    pub fn get(&self, d: impl Coord) -> (f64, f64) {
        (self.q[d.at()], self.v[d.at()])
    }

    /// Contact between two coordinates. The factors say how the gap opens with each.
    #[inline(always)]
    pub fn between(&mut self, hit: Hit, pen: f64, a: (impl Coord, f64), b: (impl Coord, f64), pos: DVec3) -> f64 {
        if pen <= 0.0 {
            return self.hits.apart(hit, pen);
        }
        let open = self.v[a.0.at()] * a.1 + self.v[b.0.at()] * b.1;
        let meff = 1.0 / (a.1 * a.1 * self.inv(a.0) + b.1 * b.1 * self.inv(b.0));
        let n = self.hits.press_as(key(hit, 1, a), hit, pen, -open, meff, pos);
        self.add(a.0, n * a.1);
        self.add(b.0, n * b.1);
        n
    }

    /// Contact that several coordinates open or close at once.
    #[inline(always)]
    pub fn among<const M: usize>(&mut self, hit: Hit, pen: f64, with: [(usize, f64); M], pos: DVec3) -> f64 {
        if pen <= 0.0 {
            return self.hits.apart(hit, pen);
        }
        let open: f64 = with.iter().map(|&(i, g)| self.v[i] * g).sum();
        let inv: f64 = with.iter().map(|&(i, g)| g * g / self.d[i]).sum();
        let n = self.hits.press_as(key(hit, 2, with[0]), hit, pen, -open, 1.0 / inv, pos);
        for (i, g) in with {
            self.tau[i] += n * g;
        }
        n
    }

    /// Contact between a coordinate and the frame.
    #[inline(always)]
    pub fn stop(&mut self, hit: Hit, pen: f64, a: (impl Coord, f64), pos: DVec3) -> f64 {
        if pen <= 0.0 {
            return self.hits.apart(hit, pen);
        }
        let open = self.v[a.0.at()] * a.1;
        let meff = self.d[a.0.at()] / (a.1 * a.1);
        let n = self.hits.press_as(key(hit, 3, a), hit, pen, -open, meff, pos);
        self.add(a.0, n * a.1);
        n
    }

    /// A part that nothing pushes and that lies on its stop at zero is left out until something does. To be asked
    /// before any other force on it.
    pub fn idle(&mut self, d: impl Coord) -> bool {
        let i = d.at();
        let idle = self.tau[i] == 0.0 && self.q[i] <= 0.0 && self.v[i].abs() < 1.0e-4;
        self.on[i] = !idle;
        if idle {
            self.v[i] = 0.0;
        }
        idle
    }

    /// Push at a point by something outside: joins the wrench.
    pub fn external(&mut self, p: DVec3, f: DVec3) {
        self.ext.0 += f;
        self.ext.1 += p.cross(f);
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
    fn frame_inverse<'a>(&self, carts: impl Iterator<Item = &'a mut Cart>) -> (DMat3, f64) {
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
            if self.on[i] {
                drop(self.u[i], self.d[i]);
            }
        }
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
}

/// Name of a contact by the coordinate it holds and the way it pushes it.
#[inline(always)]
fn key(hit: Hit, kind: u32, (a, way): (impl Coord, f64)) -> Key {
    kind << 24 | (a.at() as u32) << 9 | ((way < 0.0) as u32) << 8 | hit as u32
}

/// One kind of gun on top of the core.
pub(crate) trait Works<const N: usize>: Sized {
    /// Every coordinate asleep is slower than this.
    const CRAWL: [f64; N];

    fn core(&self) -> &Core<N>;
    fn core_mut(&mut self) -> &mut Core<N>;
    /// The core and every cartridge that moves on its own.
    fn split(&mut self) -> (&mut Core<N>, impl Iterator<Item = &mut Cart>);
    /// Fill `u`, `d`, `at`, `on` and `bend` for the present positions. Called before the first inner step and
    /// whenever the parts have moved.
    fn rows(&mut self);
    /// Hands and fingers.
    fn touch(&mut self, inp: &Inputs);
    /// All other forces of one inner step.
    fn forces(&mut self, inp: &Inputs, out: &mut Output);
    fn weigh(&self) -> MassProps;
    /// Hand over what has left the gun.
    fn release(&mut self, inp: &Inputs, out: &mut Output);
    /// No shot under way and every loose cartridge at rest.
    fn still(&self) -> bool;
    /// Called when everything has come to rest.
    fn rest(&mut self) {}

    /// Advance one base step of 1/6000 s.
    fn advance(&mut self, inp: &Inputs) -> Output {
        let k = self.core_mut();
        k.hits.list.clear();
        k.hits.now = 0.0;
        k.ang = inp.ang;
        let push = k.outside_push(inp);
        let touches = inp.touches();
        if let Some(a) = &mut k.asleep {
            // Springs hold every part at rest against three times its weight, some 0.1 m from the turning grip,
            // and what lasts less than a millisecond moves none of them.
            a.jolt += ((k.felt.0 - a.felt).length() + 0.1 * k.felt.1.length() - a.jolt) * (DT / 0.001);
            if a.jolt < 30.0 && a.touches.iter().zip(&touches).all(|(a, b)| (a - b).abs() < 0.2) {
                k.ext = (DVec3::ZERO, DVec3::ZERO);
                self.touch(inp);
                for c in self.split().1 {
                    (c.f, c.t) = (DVec2::ZERO, 0.0);
                }
                let k = self.core_mut();
                let (force, torque) = k.ext;
                k.hand = push;
                k.past = Some(Past { lin: inp.lin, ang: inp.ang, force, torque });
                self.cool();
                return Output { force, torque, ..Output::default() };
            }
            k.wake();
        }

        let mut out = Output::default();
        self.rows();
        let (k, carts) = self.split();
        let (inv, follow) = k.frame_inverse(carts);
        k.hand += (push - k.hand) * follow;
        let mut force = DVec3::ZERO;
        let mut torque = DVec3::ZERO;
        for _ in 0..SUBSTEPS {
            let (f, t) = self.inner(inp, &inv, &mut out);
            force += f;
            torque += t;
            self.core_mut().hits.tick();
        }
        out.force = force / SUBSTEPS as f64;
        out.torque = torque / SUBSTEPS as f64;
        self.core_mut().past = Some(Past { lin: inp.lin, ang: inp.ang, force: out.force, torque: out.torque });
        self.release(inp, &mut out);
        self.cool();
        self.core_mut().props = self.weigh();
        self.settle(touches);
        out
    }

    fn inner(&mut self, inp: &Inputs, inv: &DMat3, out: &mut Output) -> (DVec3, DVec3) {
        let k = self.core_mut();
        k.tau = [0.0; N];
        k.ext = (DVec3::ZERO, DVec3::ZERO);
        self.touch(inp);
        self.forces(inp, out);

        // Frame first, with every free part carried only by the forces on it.
        let (k, carts) = self.split();
        let w = k.ang;
        // Pull of the turning gun on a part at `p`: the outward push along z and y.
        let out_z = p2(w.x * w.x + w.y * w.y, -w.y * w.z);
        let out_y = p2(-w.y * w.z, w.x * w.x + w.z * w.z);
        let mut rhs = k.hand + Row::new(k.ext.0.z, k.ext.0.y - k.bend, -k.ext.1.x);
        let (mut free, mut had) = ([0.0; N], [Row::ZERO; N]);
        for i in 0..N {
            if k.on[i] {
                let pull = k.u[i].x * out_z.dot(k.at[i]) + k.u[i].y * out_y.dot(k.at[i]) - k.spin[i] * k.felt.1.z;
                free[i] = (k.tau[i] + pull) / k.d[i];
                rhs -= k.u[i] * free[i];
            }
        }
        carts.for_each(|c| {
            if c.fly.is_none() {
                rhs -= Row::new(c.f.x, c.f.y, c.c.perp_dot(c.f) + c.t);
            }
        });
        let acc = *inv * rhs;

        // Then the parts, and the reaction their motion leaves on the whole gun.
        let k = self.core_mut();
        let mut turn = 0.0;
        for i in 0..N {
            if k.on[i] {
                had[i] = k.u[i] * k.v[i];
                let a = free[i] - k.u[i].dot(acc) / k.d[i];
                k.v[i] += a * H;
                k.q[i] += k.v[i] * H;
                turn += k.spin[i] * a;
            }
        }
        self.rows();
        let (k, carts) = self.split();
        let mut back = Row::ZERO;
        let mut flow = Flow::default();
        for i in 0..N {
            if k.on[i] {
                // Parts that turn or ride a curve change direction, so take the change of
                // momentum itself. It balances to the last digit whatever the step.
                let p = k.u[i] * k.v[i];
                back -= (p - had[i]) / H;
                flow.add(k.at[i], p2(p.x, p.y));
            }
        }
        let down = k.felt.0;
        let mut loose = (DVec3::ZERO, DVec3::ZERO);
        carts.for_each(|c| {
            if let Some(f) = &mut c.fly {
                let base = DVec3::new(down.x, acc.y, acc.x);
                let turn = DVec3::new(-acc.z, k.felt.1.y, k.felt.1.z);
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
            flow.add(at, c.v * c.m);
            c.integrate();
        });
        let force = k.ext.0 + loose.0 + DVec3::new(0.0, back.y, back.x) - 2.0 * w.cross(at_x(0.0, flow.sum));
        let torque = k.ext.1 + loose.1 - DVec3::X * back.z - DVec3::Z * turn - 2.0 * flow.moment(w);
        (force, torque)
    }

    fn cool(&mut self) {
        for c in self.split().1.filter(|c| c.round.heat > 0.0) {
            c.round.heat *= 1.0 - DT / 45.0;
        }
    }

    fn settle(&mut self, touches: [f64; 13]) {
        let slow = self.still() && (0..N).all(|i| self.core().v[i].abs() < Self::CRAWL[i]);
        let k = self.core_mut();
        k.calm = if slow { k.calm + 1 } else { 0 };
        if k.calm > 12 {
            k.v = [0.0; N];
            k.asleep = Some(Asleep { touches, felt: k.felt.0, jolt: 0.0 });
            let (_, carts) = self.split();
            for c in carts {
                c.v = DVec2::ZERO;
                c.w = 0.0;
            }
            self.rest();
        }
    }
}

/// Momentum in the plane, summed over places.
#[derive(Default)]
struct Flow {
    sum: DVec2,
    /// The same weighted by how far forward and how high each place is.
    ahead: DVec2,
    above: DVec2,
}

impl Flow {
    #[inline(always)]
    fn add(&mut self, at: DVec2, p: DVec2) {
        self.sum += p;
        self.ahead += p * at.x;
        self.above += p * at.y;
    }

    /// Sum of `at x (w x p)`.
    fn moment(&self, w: DVec3) -> DVec3 {
        let across = |p: DVec2| w.y * p.x - w.z * p.y;
        DVec3::new(w.x * (self.above.y + self.ahead.x), across(self.ahead), -across(self.above))
    }
}

/// Momentum row and mass of a part that slides along `dir`.
pub(crate) fn slider(mass: f64, dir: DVec2, at: DVec2) -> (Row, f64) {
    (Row::new(mass * dir.x, mass * dir.y, mass * at.perp_dot(dir)), mass * dir.length_squared())
}

/// Momentum row and inertia of a lever. `way` is +1 when its coordinate grows nose up.
pub(crate) fn lever(mass: f64, inertia: f64, pivot: DVec2, arm: DVec2, way: f64) -> (Row, f64) {
    let j = arm.perp() * way;
    let about = inertia - mass * arm.length_squared();
    (Row::new(mass * j.x, mass * j.y, mass * (pivot + arm).perp_dot(j) + about.max(0.0) * way), inertia)
}

/// Inertia of a point mass about the origin.
pub(crate) fn shifted(m: f64, c: DVec3) -> DMat3 {
    let outer = DMat3::from_cols(c * c.x, c * c.y, c * c.z);
    (DMat3::IDENTITY * c.length_squared() - outer) * m
}

/// Friction that truly holds: a stiff bristle that slides once `limit` is reached.
pub(crate) fn bristle(z: &mut f64, v: f64, limit: f64, meff: f64) -> f64 {
    let k = 0.02 * meff / (H * H);
    let c = 0.5 * (k * meff).sqrt();
    *z += v * H;
    let f = k * *z + c * v;
    let held = f.clamp(-limit, limit);
    if held != f {
        *z = (held - c * v) / k;
    }
    held
}

/// Follow a hook relative to the edge it catches on. `ahead` is how far it has pushed
/// into the edge, `over` how much height they share, `slope` the length of its bevel.
pub(crate) fn beside(side: Side, ahead: f64, over: f64, slope: f64) -> Side {
    match side {
        Side::Behind if over <= 0.0 && ahead > -slope => Side::Past,
        Side::Past if ahead <= -slope => Side::Behind,
        s => s,
    }
}
