//! Shells on their way: out of the tube onto the lifter, up into the chamber, out of the port, and in from below.

use super::{Shotgun, D};
use crate::cart::{at_x, p2, slip, spot, turn, zy, Cart, Hook, Rail};
use crate::core::{Inputs, Output};
use crate::events::{Hit, Hits};
use crate::feed::Claw;
use crate::flight::{Block, Mover, Tumble};
use crate::magazine::{hull, pair};
use crate::shot;
use crate::spec::Cartridge;
use crate::walls::{Ball, Line, Presses, Ride, Walls};
use glam::{DVec2, DVec3};

/// Contacts of a shell in this gun, after those of `spot`.
const TUBE: u32 = 1280;
const ROOF: u32 = 1344;
const LIFTER: u32 = 1408;
const CARRIER: u32 = 1536;
pub(super) const LATCH: u32 = 1600;
const BUTT: u32 = 1616;
const POST: u32 = 1632;
const SILL: u32 = 1696;

/// Rounding of a rim and of a mouth.
const EDGE: f64 = 3.0e-4;
const LIP: f64 = 1.0e-3;

/// The top of the lifter, or a shell that lies on it, `z` along the gun.
struct Floor {
    pivot: DVec2,
    dir: DVec2,
    trough: f64,
}

impl Floor {
    fn at(&self, z: f64) -> f64 {
        let n = self.dir.perp();
        // Points of the trough stand `trough` off the line through the pivot.
        self.pivot.y + (self.trough - n.x * (z - self.pivot.x)) / n.y
    }
}

/// The walls a shell meets on its way, each in the axes of the part that carries it.
pub(super) struct Shape {
    /// Floor of the tube, and in front of the loading port the bevel that leads up to it.
    lead: Line<3>,
    /// Roof of the tube, front wall of the receiver, floor of the chamber. The first two of them by themselves.
    front: Line<4>,
    step: Line<2>,
    /// From the roof of the chamber back along the receiver's, and the last of these by itself.
    over: Line<4>,
    ceiling: Line<1>,
    face: Line<2>,
    block: Line<2>,
    /// Two prongs of the trigger group stop a shell that comes back out of the tube, flat on its head.
    post: Line<2>,
    /// The lifter, bevelled in front, so that a rim that comes low out of the tube rides up on it.
    above: Line<3>,
    under: Line<1>,
}

impl Shape {
    pub fn new(s: &super::ShotgunSpec) -> Shape {
        let (ch, t, lf, bolt) = (&s.chamber, &s.tube, &s.lifter, &s.bolt);
        let (hi, lo) = (t.y + t.r, t.y - t.r);
        let sole = s.loading.floor - 0.002;
        let front = [p2(t.z_end, hi), p2(t.mouth_z, hi), p2(ch.funnel_z, -ch.r_funnel), p2(ch.mouth_z, -ch.r_mouth), p2(ch.z_end, -ch.r_front)];
        let over = [p2(ch.z_end, ch.r_front), p2(ch.mouth_z, ch.r_mouth), p2(ch.funnel_z, ch.r_funnel), p2(ch.funnel_z - 0.001, ch.roof), p2(-0.19, ch.roof)];
        let on = |z: f64, y: f64| p2(z, y) - zy(lf.pivot);
        Shape {
            lead: Line::new(&[p2(0.06, sole), p2(t.mouth_z - 0.005, sole), p2(t.mouth_z, lo), p2(t.z_end, lo)]),
            front: Line::new(&front),
            step: Line::new(&front[..3]),
            over: Line::new(&over),
            ceiling: Line::new(&over[3..]),
            face: Line::new(&[p2(0.0, bolt.top), p2(0.0, bolt.belly), p2(bolt.z_rear, bolt.belly)]),
            block: Line::new(&[p2(s.carrier.z_front, bolt.belly), p2(s.carrier.z_front, s.carrier.belly), p2(s.carrier.z_rear, s.carrier.belly)]),
            post: Line::new(&[p2(s.loading.z_rear - 0.003, s.loading.post), p2(s.loading.z_rear, s.loading.post), p2(s.loading.z_rear, s.loading.floor)]),
            above: Line::new(&[on(lf.rear, lf.trough), on(lf.front - 0.006, lf.trough), on(lf.front, lf.trough - 0.0016), on(lf.front, lf.under)]),
            under: Line::new(&[on(lf.front, lf.under), on(lf.rear, lf.under)]),
        }
    }
}

impl Shotgun {
    fn floor(&self) -> Floor {
        let l = &self.spec.lifter;
        Floor { pivot: zy(l.pivot), dir: turn(self.k.q[D::Lifter as usize]), trough: l.trough - l.pivot.y }
    }

    pub(super) fn feeding(&mut self) {
        let s = self.spec.clone();
        let ck = &s.cartridge;
        let (ch, t, lf) = (&s.chamber, &s.tube, &s.lifter);
        let (b, bv) = self.k.get(D::Bolt);
        let b_inv = self.k.inv(D::Bolt);
        let (c, cv) = self.k.get(D::Carrier);
        let c_inv = self.k.inv(D::Carrier);
        let (th, thv) = self.k.get(D::Lifter);
        let th_inv = self.k.inv(D::Lifter);

        let shape = &*self.shape;
        let mouth = Walls { origin: DVec2::ZERO, axis: DVec2::X, lines: &[shape.lead.all(), shape.front.all()], ride: Ride::FIXED, mu: 0.13 };
        let wall = Walls { lines: &[shape.lead.all(), shape.step.all()], ..mouth };
        let roof = Walls { lines: &[shape.over.all()], ..mouth };
        let ceiling = Walls { lines: &[shape.ceiling.all()], ..mouth };
        let post = Walls { lines: &[shape.post.all()], ..mouth };
        let breech = Walls { origin: p2(b, 0.0), axis: DVec2::X, lines: &[shape.face.all()], ride: Ride::slides(bv, b_inv), mu: 0.13 };
        let carrier = Walls { origin: p2(c, 0.0), axis: DVec2::X, lines: &[shape.block.all()], ride: Ride::slides(cv, c_inv), mu: 0.13 };
        let pivot = zy(lf.pivot);
        let turns = Ride { v: thv, inv: th_inv, along: DVec2::ZERO, turn: 1.0, about: pivot };
        let trough = Walls { origin: pivot, axis: turn(th), lines: &[shape.above.all()], ride: turns, mu: 0.12 };
        let belly = Walls { lines: &[shape.under.all()], ..trough };

        let mut carts = [self.top, self.loose[0], self.loose[1], self.loose[2], self.loose[3]];
        let (mut on_bolt, mut on_carrier, mut on_lifter) = (0.0, 0.0, 0.0);
        let shot = self.shot.map_or(0.0, |s| s.pressure);
        let lean = self.k.felt.0.x.abs();
        for c in carts.iter_mut().flatten().filter(|c| c.fly.is_none()) {
            let spent = c.round.spent;
            let side = |t: f64| hull(ck, spent, t);
            let long = c.len(ck);
            let rims: [Ball; 2] = [(EDGE, ck.rim_r - EDGE, EDGE), (EDGE, EDGE - ck.rim_r, EDGE)];
            let lips: [Ball; 2] = [(long - LIP, ck.mouth_r - LIP, LIP), (long - LIP, LIP - ck.mouth_r, LIP)];
            let all = || rims.iter().chain(&lips).copied();
            let hits = &mut self.k.hits;

            let mut p = Presses::new();
            wall.balls(c, rims.into_iter(), &mut p);
            let mut q = Presses::new();
            mouth.balls(c, lips.into_iter(), &mut q);
            mouth.brink(60, c, shape.front.corner(1), 1.0, long, 0.004, side, &mut q);
            mouth.edge(61, c, shape.front.corner(2), -1.0, long, side, &mut q);
            mouth.edge(62, c, shape.front.corner(3), -1.0, long, side, &mut q);
            mouth.brink(63, c, shape.lead.corner(2), -1.0, long, 0.004, side, &mut q);
            mouth.flat(56, c, shape.front.corner(1), long, ck.mouth_r - LIP, &mut q);
            mouth.flat(57, c, shape.front.corner(2), long, ck.mouth_r - LIP, &mut q);
            mouth.flat(58, c, shape.lead.corner(1), long, ck.mouth_r - LIP, &mut q);
            mouth.flat(59, c, shape.lead.corner(2), long, ck.mouth_r - LIP, &mut q);
            let where_ = |p: DVec2| if p.y > t.y + t.r + 0.002 { Hit::ShellChamber } else { Hit::ShellTube };
            wall.press(hits, TUBE, c, &p, where_);
            mouth.press(hits, spot::BARREL, c, &q, where_);
            let mut p = Presses::new();
            post.balls(c, all(), &mut p);
            post.edge(60, c, p2(s.loading.z_rear, s.loading.post), -1.0, long, side, &mut p);
            post.flat(56, c, p2(s.loading.z_rear, s.loading.post), 0.0, ck.rim_r - EDGE, &mut p);
            post.press(hits, POST, c, &p, |_| Hit::ShellLifter);

            if c.rail == Rail::Under {
                let mut p = Presses::new();
                belly.balls(c, all(), &mut p);
                belly.edge(60, c, shape.under.corner(0), 1.0, long, side, &mut p);
                on_lifter += belly.press(hits, LIFTER, c, &p, |_| Hit::ShellLifter);
                continue;
            }

            let mut p = Presses::new();
            ceiling.balls(c, rims.into_iter(), &mut p);
            ceiling.press(hits, ROOF, c, &p, |_| Hit::ShellLifter);
            let mut p = Presses::new();
            roof.balls(c, lips.into_iter(), &mut p);
            roof.edge(61, c, shape.over.corner(1), 1.0, long, side, &mut p);
            roof.edge(62, c, shape.over.corner(2), 1.0, long, side, &mut p);
            // The rim comes to rest on its ledge at the mouth of the chamber.
            let seat = c.at(ck.rim_t, 0.0);
            if seat.y.abs() < 0.0015 {
                p.add(63, seat, -DVec2::X, seat.x - ch.ledge_z);
            }
            roof.press(hits, spot::THROAT, c, &p, |_| Hit::ShellChamber);
            // Pressure swells the hull against the chamber, and a trace of that grip stays.
            if long + c.head().x > 0.02 && c.head().y.abs() < 0.0015 {
                let stuck = if spent { ch.stick * (1.0 + c.head().x / ch.stick_length).clamp(0.0, 1.0) } else { 0.0 };
                let hold = -slip(c.v.x, shot * ch.grip + stuck, c.m);
                c.push(c.c, p2(hold, 0.0));
            }

            let mut p = Presses::new();
            trough.balls(c, all(), &mut p);
            trough.edge(60, c, shape.above.corner(1), -1.0, long, side, &mut p);
            on_lifter += trough.press(hits, LIFTER, c, &p, |_| Hit::ShellLifter);
            // It lies between the arms of the latch and the stop, which rub on its sides. A canted gun leans it on one.
            if c.head().x < lf.front - 0.04 {
                let rub = 0.5 * (s.loading.rub + 0.15 * c.m * lean);
                for z in [0.1 * long, 0.9 * long] {
                    let p = c.at(z, 0.0);
                    let v = c.vel_at(p);
                    let speed = v.length();
                    if speed > 1.0e-6 {
                        let n = v / speed;
                        c.push(p, -n * slip(speed, rub, 0.5 / c.minv(p, n)));
                    }
                }
            }

            if c.head().x > b + 0.03 {
                continue;
            }
            let mut p = Presses::new();
            breech.balls(c, all(), &mut p);
            breech.edge(60, c, shape.face.corner(1), 1.0, long, side, &mut p);
            on_bolt += breech.press(hits, spot::BOLT, c, &p, |_| Hit::RimPickup);
            let mut p = Presses::new();
            carrier.balls(c, all(), &mut p);
            carrier.edge(60, c, shape.block.corner(1), 1.0, long, side, &mut p);
            on_carrier += carrier.press(hits, CARRIER, c, &p, |_| Hit::RimPickup);
        }

        let mut claw = Claw {
            e: &s.extractor,
            ck,
            face: b,
            face_v: bv,
            face_inv: b_inv,
            open: self.k.q[D::Extractor as usize],
            open_v: self.k.v[D::Extractor as usize],
            load_face: 0.0,
            load_claw: 0.0,
        };
        for c in carts[1..].iter_mut().flatten().filter(|c| c.fly.is_none()) {
            claw.press(&mut self.k.hits, c);
        }
        let (lf, lc) = claw.done(&mut self.k.hits);
        self.k.add(D::Bolt, on_bolt + lf);
        self.k.add(D::Extractor, lc);
        self.k.add(D::Carrier, on_carrier);
        self.k.add(D::Lifter, on_lifter);

        for c in carts.iter_mut().flatten().filter(|c| c.fly.is_none()) {
            self.hold_shell(c);
        }
        for i in 1..carts.len() {
            let (a, b) = carts.split_at_mut(i);
            let Some(b) = b[0].as_mut().filter(|c| c.fly.is_none()) else { continue };
            for a in a.iter_mut().flatten().filter(|c| c.fly.is_none()) {
                meet(&mut self.k.hits, ck, s.lifter.front, a, b);
            }
        }

        self.kick(&mut carts);
        // Once its mouth is clear of the barrel and of the front of the port, what the ejector pushes swings out of the plane.
        let clear = ch.mouth_z.min(s.port.z_front) - 1.0e-4;
        for c in carts[1..].iter_mut().flatten().filter(|c| c.fly.is_none()) {
            // The corner of the mouth that reaches farthest forward.
            let mouth = c.at(c.len(ck), 0.0).x + ck.mouth_r * c.a.y.abs();
            let kicked = self.sides.kick == Some(c.tag) && c.hook == Hook::Under && c.head().x < s.ejector.tip.z + self.k.q[D::Ejector as usize];
            if mouth < clear && c.rail == Rail::Front && (kicked || c.a.x < 0.77) {
                c.take_off();
            }
        }
        self.top = carts[0];
        self.loose = [carts[1], carts[2], carts[3], carts[4]];
        self.line_up();
    }

    /// The ejector's blade and spring, and the head of a shell that is still guided by the chamber.
    fn kick(&mut self, carts: &mut [Option<Cart>]) {
        let e = &self.spec.ejector.clone();
        let k = &mut self.k;
        let (q, v) = k.get(D::Ejector);
        let tip = e.tip + DVec3::Z * q;
        k.add(D::Ejector, e.spring0 - e.rate * q - slip(v, e.friction, e.mass));
        k.stop(Hit::EjectorStop, q, (D::Ejector, -1.0), tip);
        k.stop(Hit::EjectorStop, -e.travel - q, (D::Ejector, 1.0), tip);
        let inv = k.inv(D::Ejector);
        for c in carts.iter_mut().flatten().filter(|c| c.fly.is_none() && c.rail == Rail::Front) {
            let head = c.head();
            let level = (head.y - tip.y).abs() < 0.0085;
            if level && head.x > e.tip.z + 2.0e-4 {
                self.sides.kick = Some(c.tag);
            } else if self.sides.kick == Some(c.tag) && level {
                let p = p2(tip.z, tip.y);
                let deep = tip.z - head.x - (tip.y - head.y) * -c.a.y;
                let f = c.contact(&mut k.hits, spot::EJECTOR, Hit::CaseEjector, p, DVec2::X, deep, p2(v, 0.0), inv, 0.1);
                k.add(D::Ejector, -f.x);
            }
        }
    }

    pub(super) fn shoot(&mut self, inp: &Inputs, out: &mut Output) {
        let Some(mut shot) = self.shot else { return };
        let s = self.spec.clone();
        let tube = shot::Tube { b: &s.ballistics, ck: &s.cartridge, length: s.barrel.length, twist: s.barrel.twist, origin: DVec2::ZERO, axis: DVec2::X, z: 0.0, v: 0.0 };
        let (push, muzzle) = tube.fire(&mut shot, &mut self.k, inp);
        let b = self.k.q[D::Bolt as usize];
        let case = self.loose.iter_mut().flatten().find(|c| c.fly.is_none() && c.head().x > b - 0.001 && c.head().y.abs() < 0.002);
        let hold = case.map_or(0.0, |c| shot::blow(c, &s.cartridge, push.breech));
        self.breech = push.breech;
        self.k.add(D::Bolt, hold - push.breech * (1.0 - self.through_lugs));
        out.muzzle = muzzle.or(out.muzzle);
        self.shot = if shot.done(&s.ballistics) { None } else { Some(shot) };
    }

    /// Hulls and shells that swing on the claw or tumble in the action.
    pub(super) fn flying(&mut self) {
        for i in 0..self.loose.len() {
            if self.loose[i].is_some_and(|c| c.fly.is_some()) {
                self.fly(i);
            }
        }
    }

    fn fly(&mut self, i: usize) {
        let s = self.spec.clone();
        let (ck, port, bolt, ch, lf) = (&s.cartridge, &s.port, &s.bolt, &s.chamber, &s.lifter);
        const BOLT: usize = 1;
        const CARRIER: usize = 2;
        const EJECTOR: usize = 3;
        let mover = |d: D| Mover { z: self.k.q[d as usize], v: self.k.v[d as usize], inv: self.k.inv(d), load: 0.0 };
        let on = [Mover::default(), mover(D::Bolt), mover(D::Carrier), mover(D::Ejector)];
        let (b, c) = (on[BOLT].z, on[CARRIER].z);
        let floor = self.floor();
        // What lies on the lifter raises the floor for what tumbles above it.
        let lying = self.top.iter().chain(self.loose.iter().flatten()).find(|c| c.fly.is_none() && c.rail == Rail::Front && c.head().x < lf.front - 0.02 && c.head().y < bolt.belly);
        let step = (lf.front - lf.rear) / 3.0;
        let height = |n: usize| {
            let z = lf.rear + (n as f64 + 0.5) * step;
            let shell = lying.map_or(f64::MIN, |c| c.at((z - c.head().x) / c.a.x, ck.body_r).y);
            floor.at(z).max(shell)
        };
        let v = DVec3::new;
        // The rounded edges of the port, finer than the points along a hull.
        let (r, x) = (0.5 * (port.x_in - port.x_out), 0.5 * (port.x_in + port.x_out));
        let (inside, outside, wide) = (port.x_in, port.x_out, s.port.x_left);
        let deep = s.loading.floor;
        let stair = |n: usize| -> Block {
            let z = lf.rear + n as f64 * step;
            (v(-0.0125, height(n) - 0.006, z), v(0.0125, height(n), z + step), 0)
        };
        let blocks: [Block; 15] = [
            // Receiver: left wall, roof, right wall under, over, before and behind the port.
            (v(wide, deep, -0.2), v(0.03, 0.03, 0.02), 0),
            (v(-0.03, ch.roof, -0.2), v(0.03, 0.03, 0.02), 0),
            (v(outside, deep, -0.2), v(inside, port.y_low - r, 0.02), 0),
            (v(outside, port.y_high + r, -0.2), v(inside, 0.03, 0.02), 0),
            (v(outside, deep, port.z_front + r), v(inside, 0.03, 0.02), 0),
            (v(outside, deep, -0.2), v(inside, 0.03, port.z_rear - r), 0),
            // End of the barrel and mouth of the tube, shut to what tumbles, and the trigger group behind the lifter.
            (v(-0.02, -ch.r_funnel, ch.mouth_z), v(0.02, 0.02, 0.1), 0),
            (v(-0.02, deep, s.tube.mouth_z), v(0.02, -ch.r_funnel, 0.1), 0),
            (v(-0.02, deep, -0.2), v(0.02, s.carrier.belly - 0.012, s.loading.z_rear), 0),
            (v(-0.02, deep, s.loading.z_rear - 0.003), v(0.02, s.loading.post, s.loading.z_rear), 0),
            (v(-bolt.half_width, bolt.belly, b + bolt.z_rear), v(bolt.half_width, bolt.top, b), BOLT),
            (v(-bolt.half_width, s.carrier.belly, c + s.carrier.z_rear), v(bolt.half_width, bolt.belly, c + s.carrier.z_front), CARRIER),
            stair(0),
            stair(1),
            stair(2),
        ];
        let c = self.loose[i].unwrap();
        let len = c.len(ck);
        let rings = [0.0004, len / 3.0, len * 2.0 / 3.0, len];
        let mut t = Tumble::new(c, on, &mut self.k.hits, &mut self.k.ext);
        if self.sides.kick == Some(c.tag) {
            t.ejector(ck, s.ejector.tip + DVec3::Z * on[EJECTOR].z, EJECTOR, 0.004);
        }
        let claw = t.claw(ck, &s.extractor, self.k.q[D::Extractor as usize], BOLT, s.bolt.undercut);
        let corner = |y: f64, z: f64| v(x, if y > 0.0 { port.y_high + r } else { port.y_low - r }, if z > 0.0 { port.z_front + r } else { port.z_rear - r });
        for (i, (a, b)) in [((-1.0, -1.0), (-1.0, 1.0)), ((-1.0, 1.0), (1.0, 1.0)), ((1.0, 1.0), (1.0, -1.0)), ((1.0, -1.0), (-1.0, -1.0))].into_iter().enumerate() {
            t.edge(ck, SILL + i as u32, Hit::CasePort, corner(a.0, a.1), corner(b.0, b.1), r, 0.2);
        }
        t.blocks(ck, rings, &blocks, |p| p.x > outside && p.x < wide + 0.004 && p.y < ch.roof + 0.004);
        let (c, on) = t.done();
        self.loose[i] = Some(c);
        self.k.add(D::Extractor, claw);
        self.k.add(D::Bolt, on[BOLT].load);
        self.k.add(D::Carrier, on[CARRIER].load);
        self.k.add(D::Ejector, on[EJECTOR].load);
    }
}

impl Cart {
    /// Flat faces that lean touch at an edge: how far above the axis the mouth of a shell leads, at most `r`.
    /// Its head leads as far below.
    pub(super) fn leading_edge(&self, r: f64) -> f64 {
        r * (-self.a.y / 0.02).clamp(-1.0, 1.0)
    }
}

/// Two shells end to end, or one on top of the other. The lifter ends at `on`.
fn meet(hits: &mut Hits, ck: &Cartridge, on: f64, a: &mut Cart, b: &mut Cart) {
    let (rear, ahead) = if a.head().x < b.head().x { (a, b) } else { (b, a) };
    let nose = rear.at(rear.len(ck), 0.0);
    let rel = nose - ahead.head();
    let (deep, off) = (rel.dot(ahead.a), rel.dot(ahead.a.perp()));
    if deep <= 0.0 {
        return;
    }
    if off.abs() > 0.8 * (ck.rim_r + ck.mouth_r) || deep > 0.0035 {
        // Under the lifter and on it, they never meet.
        if rear.rail == ahead.rail || ahead.head().x > on {
            let below = rear.at((ahead.head() - rear.head()).dot(rear.a), 0.0).y < ahead.head().y;
            let (lo, up) = if below { (rear, ahead) } else { (ahead, rear) };
            pair(ck, hits, lo, up, -DVec2::Y, (0.0, 0.0));
        }
        return;
    }
    let p = rear.at(rear.len(ck), (-off).clamp(-ck.mouth_r, ck.mouth_r) * 0.5);
    let n = ahead.a;
    let v = rear.vel_at(p) - ahead.vel_at(p);
    let meff = 1.0 / (rear.minv(p, n) + ahead.minv(p, n));
    let press = hits.press_shared(rear.key(BUTT + (ahead.tag & 7) as u32), Hit::ShellTube, deep, v.dot(n), v.dot(n.perp()), meff, at_x(0.0, p));
    let f = n * press + n.perp() * slip(v.dot(n.perp()), 0.12 * press, meff);
    rear.push(p, -f);
    ahead.push(p, f);
}
