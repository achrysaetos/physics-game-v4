//! A hand that catches hold of something solid: which spot it can get to, the way there over an edge, how the fingers
//! close on what they touch, and how the grip drags along and slips off.
use super::balance::flat;
use super::hands::*;
use super::limb::*;
use super::*;

/// What a hand can hold back, newtons at full strength: flat on a surface besides plain friction, with the fingers bent
/// over an edge, and closed round something thin.
const FLAT: f64 = 30.0;
const HOOK: f64 = 170.0;
const ROUND: f64 = 320.0;
/// Things up to this weight come along with the hand, kg.
const LOOSE: f64 = 8.0;

/// A spot of something solid that a hand goes for, in the axes of its body, and what the hand has of it.
#[derive(Clone, Copy, Debug)]
pub struct Catch {
    pub body: u32,
    pub at: V3,
    pub n: V3,
    slim: bool,
    /// Which way the fingers point, zero if any way will do.
    along: V3,
    /// Whether the palm has got there.
    pub met: bool,
    /// Grip on it, and on something loose that came under the hand.
    hold: Option<u32>,
    loot: Option<u32>,
    /// Whether the fingers are bent over an edge.
    hooked: bool,
    /// What is left of the fingers' strength, 1 when they close.
    left: f64,
    /// For how long the arm has fallen short of it, or the body has moved away from it, s.
    pub short: f64,
}

/// Where the palm heads for now.
pub struct Way { pub at: V3, pub n: V3, pub along: V3, pub push: f64 }

/// The hand of someone who needs hold: its arm, its shape and what it is made of.
pub struct Reach<'a> { pub i: usize, pub chain: &'a Chain, pub shape: &'a HandShape, pub p: &'a Person }

impl Reach<'_> {
    fn palm(&self) -> V3 { self.shape.grip - self.shape.palm * 0.016 }
    fn hand(&self) -> usize { self.p.seg[[HAND_L, HAND_R][self.i]] as usize }

    /// Where the palm's skin is.
    fn palm_at(&self, w: &World) -> V3 { w.origin(self.hand() as u32) + w.kin[self.hand()].q * self.palm() }

    /// What bears a person's weight: the building, heavy things and other people.
    fn bears(&self, w: &World, c: u32) -> bool {
        let b = w.colliders[c as usize].body;
        b == 0 || match w.bodies[b as usize].tag { Tag::Segment { person, .. } => person != self.p.id, _ => w.bodies[b as usize].m > LOOSE }
    }

    /// How far the palm stays from a spot, and how far it is turned from it, when the arm does its best with the
    /// trunk where it will be by then.
    fn short_of(&self, w: &World, at: V3, n: V3, along: V3) -> f64 {
        const SOON: f64 = 0.12;
        let ck = &w.kin[self.p.seg[CHEST] as usize];
        let chest = Pose::from_parts(w.origin(self.p.seg[CHEST]) + ck.v * SOON, (qexp((ck.w * SOON).clamp_length_max(0.4)) * ck.q).normalize());
        let mut c = [V3::ZERO; MAX];
        for (k, &j) in self.chain.joints.iter().enumerate() { c[k] = w.joints[self.p.joint[j] as usize].c; }
        let mut l = self.chain.lay(&chest, &c);
        for _ in 0..5 {
            let g = Goal { point: self.palm(), at, q: self.shape.laid(l.q[self.chain.len() - 1], -n, along), w_at: 40.0, w_q: V3::splat(3.5), elbow: V3::ZERO, clear: V3::ZERO, short: 0.0 };
            let rest = c;
            l = self.chain.reach(&chest, &mut c, &rest, &[0.5, 0.12, 0.10, 0.6], &g, 3);
        }
        let off = (l.o[3] + l.q[3] * self.palm() - at).length();
        off + 0.12 * ((l.q[3] * self.shape.palm).angle_between(-n) - 0.3).max(0.0)
    }

    /// The best spot on the side the body is going down to, `lean` in chest axes, that this arm gets to.
    pub fn find(&self, lean: V3, w: &World) -> Option<Catch> {
        let p = self.p;
        let ck = w.kin[p.seg[CHEST] as usize].q;
        let s = w.origin(p.seg[[7, 11][self.i]]);
        let far = 0.36 * p.def.height;
        let ahead = atan2(lean.x, lean.z);
        let mut spots: arrayvec::ArrayVec<(f64, u32, u32, V3, V3), 40> = arrayvec::ArrayVec::new();
        for turn in [0.0, 0.45, -0.45, 0.9, -0.9, 1.4, -1.4] { for dip in [0.1f64, -0.3, -0.7, -1.05] {
            let d = v3(sin(ahead + turn) * cos(dip), sin(dip), cos(ahead + turn) * cos(dip));
            let l = side(ck.conjugate() * d, self.i == 0);
            if l.x < -0.8 { continue; }
            let Some(hit) = w.cast(s, d, far, |c, _| self.bears(w, c)) else { continue };
            if hit.normal.dot(d) > -0.2 || hit.t < 0.12 { continue; }
            let at = s + d * hit.t;
            let cost = hit.t + 0.25 * turn.abs() + 0.2 * (dip + 0.3).abs() + 0.2 * (1.0 + hit.normal.dot(d));
            spots.push((cost, hit.body, hit.collider, at, hit.normal));
            // Whoever meets the side of a table takes hold of it from above.
            if hit.normal.y.abs() < 0.3 {
                let over = v3(at.x, s.y, at.z) - flat(hit.normal).normalize_or_zero() * 0.07;
                if let Some(top) = w.cast(over, -V3::Y, 0.75, |c, _| self.bears(w, c)).filter(|h| h.normal.y > 0.9 && h.t > 0.15) {
                    spots.push((cost - 0.15, top.body, top.collider, over - V3::Y * top.t, top.normal));
                }
            }
        } }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Behind the back an arm keeps to its own side and low.
        let chest = w.origin(p.seg[CHEST]);
        // The floor is for whoever has gone down.
        let own = |at: V3| at.y > p.balance.floor + 0.3 && { let x = side(ck.conjugate() * (at - chest), self.i == 0); x.z > 0.05 || x.x > 0.12 && at.y < s.y - 0.32 };
        spots.into_iter().filter(|x| own(x.3)).take(8).find_map(|(_, body, collider, at, n)| {
            // On a table it lies as it comes. On a wall in front the fingers point up, on one behind the back down or out.
            let out = side(V3::X, self.i == 0);
            let ways: &[V3] = if n.y.abs() < 0.5 { &[V3::Y, ck * out, ck * (out * 0.6 - V3::Y), -V3::Y] } else { &[V3::ZERO] };
            let best = ways.iter().map(|&a| (self.short_of(w, at, n, a), a)).min_by(|a, b| a.0.total_cmp(&b.0))?;
            (best.0 < 0.09).then_some((body, collider, at, n, best.1))
        }).map(|(body, collider, at, n, along)| {
            let k = &w.kin[body as usize];
            let half = w.colliders[collider as usize].bh;
            let slim = [half.x, half.y, half.z].iter().filter(|&&x| x < 0.045).count() >= 2;
            Catch { body, at: k.q.conjugate() * (at - k.x), n: k.q.conjugate() * n, slim, along: k.q.conjugate() * along, met: false, hold: None, loot: None, hooked: false, left: 1.0, short: 0.0 }
        })
    }
}

impl Catch {
    /// The spot in the room, and the way its surface faces.
    pub fn spot(&self, w: &World) -> (V3, V3) { let k = &w.kin[self.body as usize]; (k.x + k.q * self.at, k.q * self.n) }

    /// Whether the grip has given out.
    pub fn over(&self) -> bool { self.met && self.left <= 0.0 }

    /// How hard it holds, N.
    pub fn pull(&self, w: &World) -> f64 { self.hold.map_or(0.0, |h| w.holds[h as usize].force(w.rates.h).length()) }

    /// How far the fingers close: hardly on the way, all the way round something thin or over an edge.
    pub fn shut(&self) -> f64 { if !self.met { 0.08 } else if self.slim || self.hooked { 0.9 } else { 0.45 } }

    /// How it is getting on, for looking at.
    pub fn tell(&self, w: &World, palm: V3) -> String {
        let (at, n) = self.spot(w);
        let f = |h: Option<u32>| h.map_or(0.0, |h| w.holds[h as usize].force(w.rates.h).length());
        format!(" off ({:.2} along {:.2}) n ({:.1} {:.1} {:.1}){} grip {:.0} N, loose thing {:.0} N, left {:.2}, at ({:.2} {:.2} {:.2})", (palm - at).dot(n), (palm - at - n * (palm - at).dot(n)).length(), n.x, n.y, n.z, if self.met { " met" } else { "" }, f(self.hold), f(self.loot), self.left, at.x, at.y, at.z)
    }

    /// Whether it holds the body back.
    pub fn holds(&self) -> bool { self.hold.is_some() }

    /// Along the surface to the point nearest `to`, as far as the surface goes.
    fn slide(&mut self, r: &Reach, w: &World, to: V3) {
        let (at, n) = self.spot(w);
        let to = to - n * (to - at).dot(n);
        let Some(h) = w.cast(to + n * 0.05, -n, 0.09, |c, _| r.bears(w, c)).filter(|h| h.normal.dot(n) > 0.8) else { return };
        let k = &w.kin[h.body as usize];
        if h.body != self.body && self.hold.is_some() { return; }
        (self.body, self.at, self.n) = (h.body, k.q.conjugate() * (to + n * (0.05 - h.t) - k.x), k.q.conjugate() * h.normal);
    }

    /// Where the palm goes from here. The arm's plan was `told` a place for it and has `got` it to another.
    pub fn way(&mut self, r: &Reach, w: &World, told: V3, got: V3, lean: f64, dt: f64) -> Way {
        let palm = r.palm_at(w);
        let (at, n) = self.spot(w);
        let apart = (palm - at) - n * (palm - at).dot(n);
        let high = (palm - at).dot(n);
        // On a table something loose may lie between.
        let touches = high < if n.y > 0.7 { 0.16 } else { 0.09 } && r.p.load_now(w, [HAND_L, HAND_R][r.i]) > 5.0;
        // Wherever it strikes the surface it was sent to, there it stays.
        if !self.met && (high.abs() < 0.03 && apart.length() < 0.12 || touches && high > -0.03 && apart.length() < 0.35) {
            self.slide(r, w, palm);
            let (at, n) = self.spot(w);
            self.met = (palm - at - n * (palm - at).dot(n)).length() < 0.05;
        }
        if self.met && !self.slim {
            // It stays where it came down for as long as friction and fingers keep it there.
            if apart.length() > 0.02 { self.slide(r, w, palm - apart.normalize() * 0.02); }
        } else {
            // What the arm does not get to slides nearer along the surface.
            let miss = got - at;
            if miss.length() > 0.05 && (told - at).length() < 0.08 {
                self.short += dt;
                let mut to = at + (miss - n * miss.dot(n)) * (dt / 0.05).min(1.0);
                to.y = to.y.min(at.y.max(w.origin(r.p.seg[[7, 11][r.i]]).y - 0.1));
                self.slide(r, w, to);
            } else { self.short = (self.short - 2.0 * dt).max(0.0); }
        }
        let (at, n) = self.spot(w);
        let along = w.kin[self.body as usize].q * self.along;
        // From below the edge of a table the hand goes up beside it first and comes down on top.
        if !self.met && n.y > 0.7 && high < 0.02 && apart.length() > 0.05 {
            let up = v3(palm.x, at.y, palm.z).lerp(at, 0.15);
            return Way { at: up + V3::Y * 0.12, n, along: V3::ZERO, push: 0.0 };
        }
        // It stays above whatever stands there until it is over its place.
        let over = if !self.met && n.y > 0.7 { n * 0.10 * ((apart.length().min((told - at - n * (told - at).dot(n)).length()) - 0.05) / 0.12).clamp(0.0, 1.0) } else { V3::ZERO };
        let push = if self.slim || !self.met { 0.0 } else { (40.0 + 500.0 * lean).min(200.0) * r.p.vigor };
        Way { at: at + over - n * if self.slim { 0.0 } else { 0.03 }, n, along, push }
    }

    /// Fingers catch hold where they lie, tire while they are dragged along, and let go in the end. False when it is over.
    pub fn grip(&mut self, r: &Reach, w: &mut World, bend: &[Bend; 5], wanted: bool, dt: f64) -> bool {
        let hand = r.hand();
        let com = w.bodies[hand].com;
        let hq = w.kin[hand].q;
        // The pads of the three longest fingers do the work.
        let pads = [1, 2, 3].map(|f| r.shape.inside(f, &r.shape.finger(f, &bend[f]), 2, 0.55)).iter().sum::<V3>() / 3.0 - com;
        let pads_at = w.kin[hand].x + hq * pads;
        let (at, n) = self.spot(w);
        let able = r.p.muscles[[7, 11][r.i]].cap_pos.x * r.p.vigor * r.p.tone;
        // Nobody holds on to what they are walking away from.
        let leaves = w.kin[r.p.seg[CHEST] as usize].v.dot(n) > 0.25 && n.y < 0.5;
        if leaves && !self.met { self.short += dt; }
        if !wanted || leaves && !self.slim { self.left -= dt / 0.12; }
        let near = (pads_at - at).dot(n);
        if self.hold.is_none() && wanted && self.met && self.left > 0.2 && near.abs() < 0.05 {
            let k = &w.kin[self.body as usize];
            let mut h = Hold::new(self.body, hand as u32, k.q.conjugate() * (pads_at - k.x), pads, Q::IDENTITY);
            (h.k, h.c, h.f_max, h.t_max) = (1.2e4, 80.0, 0.0, 0.0);
            w.holds.push(h);
            self.hold = Some(w.holds.len() as u32 - 1);
        }
        if let Some(i) = self.hold {
            let k = w.kin[self.body as usize];
            // How far it is from the pads to the edge they are pulled towards.
            let pull = -w.holds[i as usize].force(w.rates.h);
            let pull = (pull - n * pull.dot(n)).normalize_or_zero();
            let edge = if pull == V3::ZERO { None } else { w.cast(pads_at - n * 0.012 + pull * 0.11, -pull, 0.13, |c, _| r.bears(w, c)).map(|h| 0.11 - h.t) };
            let hooked = edge.map_or(0.0, |e| ((0.085 - e) / 0.05).clamp(0.0, 1.0));
            self.hooked = hooked > 0.5;
            let h = &mut w.holds[i as usize];
            // What drags wears the grip out.
            let slid = h.slip > 0.0;
            if slid { self.left -= dt / if hooked > 0.5 { 0.45 } else { 0.9 }; }
            h.f_max = if self.slim { ROUND } else { FLAT + (HOOK - FLAT) * hooked } * able * self.left.max(0.0);
            // The fingers move in the hand while their pads stay put.
            let shift = hq * (pads - h.lb);
            h.lb = pads;
            h.la += k.q.conjugate() * shift;
            // Pads press on the surface and are not stuck to it.
            let off = (h.la - self.at).dot(self.n);
            h.la -= self.n * off;
            let gone = near > 0.06 || edge.map_or(false, |e| e < 0.004) || self.left <= 0.0;
            if gone { h.alive = false; self.hold = None; self.left = self.left.min(0.0); }
        }
        self.pocket(r, w, pads_at, able);
        wanted || self.left > 0.0 && (self.hold.is_some() || self.loot.is_some())
    }

    /// Something loose under the palm or the fingers comes along.
    fn pocket(&mut self, r: &Reach, w: &mut World, pads_at: V3, able: f64) {
        let hand = r.hand();
        if let Some(l) = self.loot {
            let h = &mut w.holds[l as usize];
            h.f_max = 45.0 * able * self.left.max(0.0);
            if self.left <= 0.0 || h.slip > 3.0 { h.alive = false; self.loot = None; }
            return;
        }
        if !self.met || self.left < 0.3 { return; }
        let mid = (r.palm_at(w) + pads_at) * 0.5;
        let reach = V3::splat(0.07);
        let mut best: Option<(f64, u32, V3)> = None;
        w.around(&parry3d_f64::bounding_volume::Aabb::new(mid - reach, mid + reach), |c| {
            let c = &w.colliders[c as usize];
            let b = &w.bodies[c.body as usize];
            if c.body == 0 || !matches!(b.tag, Tag::Prop(_)) || b.m > LOOSE || b.m < 0.03 || c.body == self.body { return; }
            let pose = w.collider_pose(c);
            let (d, _) = c.surface(pose.rotation.inverse() * (mid - pose.translation));
            if d < 0.035 && best.map_or(true, |x| d < x.0) { best = Some((d, c.body, mid)); }
        });
        if let Some((_, b, at)) = best {
            let (k, m) = (w.kin[b as usize], w.kin[hand]);
            let mut h = Hold::new(b, hand as u32, k.q.conjugate() * (at - k.x), m.q.conjugate() * (at - m.x), (k.q.conjugate() * m.q).normalize());
            (h.k, h.c, h.ka, h.ca, h.f_max, h.t_max) = (4.0e3, 25.0, 8.0, 0.08, 45.0 * able, 0.8);
            w.wake(b);
            w.holds.push(h);
            self.loot = Some(w.holds.len() as u32 - 1);
        }
    }

    pub fn drop(&mut self, w: &mut World) { for h in [self.hold.take(), self.loot.take()].into_iter().flatten() { w.holds[h as usize].alive = false; } }
}

fn side(x: V3, left: bool) -> V3 { if left { x } else { v3(-x.x, x.y, x.z) } }

/// Colliders a hand could touch.
pub type Near = arrayvec::ArrayVec<(Pose, u32), 12>;

/// What lies round a hand, in the hand's own axes. Not the person's own body, and nothing as small as a screw.
pub fn near(w: &World, person: u32, hand: u32) -> Near {
    let mut out = Near::new();
    let at = Pose::from_parts(w.origin(hand), w.kin[hand as usize].q);
    let mid = w.kin[hand as usize].x;
    let half = V3::splat(0.13);
    w.around(&parry3d_f64::bounding_volume::Aabb::new(mid - half, mid + half), |c| {
        let k = &w.colliders[c as usize];
        if !k.alive || k.ghost || k.bh.max_element() < 0.012 || out.is_full() || out.iter().any(|o| o.1 == c) { return; }
        if matches!(w.bodies[k.body as usize].tag, Tag::Segment { person: q, .. } if q == person) { return; }
        out.push((at.inverse() * w.collider_pose(k), c));
    });
    out
}

/// Distance from a point to a collider, less than nothing inside.
fn gap(c: &crate::body::Collider, p: V3) -> f64 {
    if let Some(h) = c.half { let q = p.abs() - h; return q.max(V3::ZERO).length() + q.max_element().min(0.0); }
    c.surface(p).0
}

impl HandShape {
    /// Outline of the hand laid open on something flat, relative to the wrist, from its outline at rest. The palm and
    /// the pads of the fingers come to one level.
    pub fn open(&self, rest: &[V3]) -> Vec<V3> {
        let ahead = (self.fingers[2][1] - self.fingers[2][0]).normalize();
        let level = (self.grip - self.palm * 0.016).dot(self.palm);
        let knuckles = (1..5).map(|f| self.fingers[f][0].dot(ahead)).sum::<f64>() / 4.0;
        let mut out: Vec<V3> = rest.iter().copied().filter(|p| p.dot(ahead) < knuckles + 0.01).collect();
        for f in 0..5 {
            let low = |b: &Bend| { let l = self.finger(f, b); (0..3).map(|k| self.inside(f, &l, k, 0.8).dot(self.palm) + self.flesh[f][k].1).fold(f64::NEG_INFINITY, f64::max) };
            let mut b = STRAIGHT;
            while b[0] > -0.6 && low(&b) > level { b[0] -= 0.03; }
            let l = self.finger(f, &b);
            let across = self.palm.cross(ahead);
            for t in [0.2, 0.9] { let (c, r) = (self.inside(f, &l, 2, t), self.flesh[f][2].1); for d in [self.palm, -self.palm, across, -across] { out.push(c + d * r); } }
        }
        for p in &mut out { *p -= self.palm * (p.dot(self.palm) - level).max(0.0); }
        out
    }

    /// How a hand turned as `q` turns to lay its palm on something, `face` being the way the palm looks and `along` the way the fingers point.
    pub fn laid(&self, q: Q, face: V3, along: V3) -> Q {
        if along == V3::ZERO { return (Q::from_rotation_arc((q * self.palm).normalize(), face.normalize()) * q).normalize(); }
        let frame = |n: V3, f: V3| { let n = n.normalize(); let f = (f - n * n.dot(f)).normalize_or(n.any_orthonormal_vector()); M3::from_cols(n, f, n.cross(f)) };
        Q::from_mat3(&(frame(face, along) * frame(self.palm, self.fingers[2][1] - self.fingers[2][0]).transpose()))
    }

    fn room(&self, w: &World, f: usize, b: &Bend, from: usize, near: &Near) -> f64 {
        let l = self.finger(f, b);
        let mut least = f64::INFINITY;
        for k in from..3 { for t in [[0.6, 1.0], [0.5, 1.0], [0.4, 0.8]][k] {
            let p = self.inside(f, &l, k, t);
            for (at, c) in near { least = least.min(gap(&w.colliders[*c as usize], at.inverse_transform_point(p)) - self.flesh[f][k].1 + 0.0015); }
        } }
        least
    }

    /// Fingers on their way to `want` stop at what they touch, and are pushed open by what pushes into them.
    pub fn close_on(&self, w: &World, now: &[Bend; 5], want: &[Bend; 5], near: &Near, dt: f64) -> [Bend; 5] {
        let step = 9.0 * dt;
        std::array::from_fn(|f| {
            let mut b = now[f];
            for k in 0..4 {
                let mut c = b;
                c[k] += (want[f][k] - b[k]).clamp(-step, step);
                if c[k] <= b[k] || near.is_empty() || self.room(w, f, &c, k.min(2), near) > 0.0 { b = c; }
            }
            if near.is_empty() { return b; }
            // Whatever is in the way straightens them, the joint first that makes most room.
            let mut room = self.room(w, f, &b, 0, near);
            for _ in 0..12 {
                if room >= 0.0 { break; }
                let mut best = (room + 1e-5, None);
                for (k, lo) in [(0, -0.5), (1, 0.0), (2, -0.3)] {
                    let mut c = b;
                    c[k] = (c[k] - 0.05).max(lo);
                    let r = self.room(w, f, &c, 0, near);
                    if r > best.0 { best = (r, Some(c)); }
                }
                let Some(c) = best.1 else { break };
                (b, room) = (c, best.0);
            }
            b
        })
    }
}
