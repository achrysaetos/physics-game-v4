//! Hard things that knock, slide and roll.

use crate::dsp::*;
use crate::engine::{Engine, Voice};
use crate::materials::{Family, Mat};
use crate::contact::{blow, scrape, Face, Pulse};
use crate::objects::*;
use crate::room::*;
use crate::voices::*;
use super::{default_dims, hash_place, key, soft, FIXED, LOOSE};
use std::f32::consts::PI;
use std::rc::Rc;

/// Air pressure at one metre per newton on a body whose square metre weighs `backing`, struck from the front.
fn give_way(m: &Mat, thick: f32) -> f32 {
    1.2 / (2.0 * PI * backing(m, thick))
}

/// How much less a sliding foot of wood holds than a standing one, as a share of what presses on it.
const STICKS: f32 = 0.15;

/// One side of a contact: the voice that rings, if any, and what its surface is like.
pub(super) struct End {
    pub voice: Option<Voice>,
    pub along: f32,
    pub face: Face<'static>,
    /// Pressure per newton, for the ground.
    pub direct: f32,
    /// The gun whose part this is.
    pub gun: Option<i32>,
}

/// How one end takes the blow.
struct Taken {
    k: usize,
    weight: Vec<f32>,
    thrown: Thrown,
    spin: f32,
}

impl Engine {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn impact(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, p: [f32; 4], rng: &mut Rng, b: &Block) {
        let [j, v, mass, along] = [p[0].abs(), p[1].abs().max(0.02), p[2].max(1e-5), p[3].clamp(-1.0, 1.0)];
        if j <= 0.0 {
            return;
        }
        // A thing cannot give more than it takes to turn it round. Whatever leans on it from behind, a man on a box or a pile
        // on a screw, gives the rest over as long as that takes to stop, which is a push and not a knock.
        let own = j.min(2.0 * mass * v);
        let (ma, mb) = (self.mats.list[mats.0], self.mats.list[mats.1]);
        if soft(&ma) || soft(&mb) {
            self.thud(t, ids, mats, at, j, v, rng);
            return;
        }
        let tiny = |m: &Mat, id: i32| id > 0 && (mass < 0.0022 || (matches!(m.family, Family::Glass | Family::Stone | Family::Board) && mass < 0.09));
        if tiny(&ma, ids.0) || tiny(&mb, ids.1) {
            let len = contact_time(mass, 5e-3, pair_stiffness(&ma, &mb), v) * rng.range(0.88, 1.15);
            self.crumb(t, if tiny(&ma, ids.0) { ma } else { mb }, mass, own, len, at, rng, b);
            return;
        }
        // The event's mass is that of the lighter body; it says nothing of the other.
        let first = ids.0 > 0 && self.known.get(&ids.0).map_or(ids.1 <= 0 || !self.known.contains_key(&ids.1), |k| k.mass <= 1.01 * mass);
        let light = if first { ids.0 } else { ids.1 };
        if light > 0 && !self.known.contains_key(&light) {
            self.weighed.entry(light).or_insert(mass);
        }
        let ends = [
            self.end(ids.0, mats.0, at, first.then_some((mass, along)), rng),
            self.end(ids.1, mats.1, at, (!first).then_some((mass, along)), rng),
        ];
        // How much of the thing's mass the blow feels follows from the impulse it needed; the rest turned away.
        let felt = (own / (1.45 * v)).min(mass);
        self.meet(t, ends, felt, own, v, (mass, at), rng);
    }

    /// The voice and surface of body `id`, or of the building when it is no body. `light` is mass and place
    /// struck when it is the lighter of the two.
    fn end(&mut self, id: i32, mat: usize, at: V3, light: Option<(f32, f32)>, rng: &mut Rng) -> End {
        let m = self.mats.list[mat];
        let mut face = Face::of(&m, self.mats.name(mat), 1e3);
        if id <= 0 {
            let (sid, dims) = self.solid(at, mat);
            let direct = give_way(&m, dims[2]);
            // Tiles too: bedded in mortar they have no bending waves of their own that anyone could hear.
            if m.family == Family::Stone {
                return End { voice: None, along: 0.0, face, direct, gun: None };
            }
            let voice = self.fixed_body(sid, mat, dims);
            face.drain = voice.what.drain();
            return End { voice: Some(voice), along: 2.0 * hash_place(at) - 1.0, face, direct: 0.3 * direct, gun: None };
        }
        let gun = (m.family == Family::Metal && (self.guns.contains_key(&id) || light.is_some_and(|l| matches!(kind_of(&m, self.mats.name(mat), l.0, self.known.get(&id)), Kind::Gun { .. })))).then_some(id);
        let part = gun.and_then(|g| self.outside(g, rng));
        let voice = part.unwrap_or_else(|| self.loose_body(id, mat, light.map(|l| l.0)));
        let along = light.map_or_else(|| 2.0 * hash_place(at) - 1.0, |l| l.1);
        let (w, end) = (&voice.what, ((along.abs() - 0.6) / 0.3).clamp(0.0, 1.0));
        face.round = w.side * (w.edge / w.side).powf(end) * rng.spread(0.35);
        face.drain = w.drain();
        End { voice: Some(voice), along, face, direct: 0.0, gun }
    }

    /// True when `pa` at one metre is lost among the things that already sound: 50 dB below them all. A heap of screws that
    /// slides sends thousands of touches a second that nobody hears for the few that they do.
    fn drowned(&self, pa: f32) -> bool {
        !self.raw && self.loud(pa) * pa < 0.003 * self.din
    }

    /// The push of a light touch, remembered for steps in each thing it depends on.
    fn touch(&mut self, faces: [Face; 2], mass: f32, v: f32) -> Pulse {
        // It takes the fifth root of both sizes and of the speed to tell how long the push lasts.
        const FINE: [f32; 4] = [1.0, 1.0, 4.0, 2.0];
        let mut of = [faces[0].round, faces[1].round, mass, v];
        of.iter_mut().zip(FINE).for_each(|(x, n)| *x = (n * x.max(1e-9).ln()).round());
        let key = (faces.map(|f| [f.hard, f.rough].map(f32::to_bits)), of.map(|x| x as i16));
        if let Some(x) = self.touches.get(&key) {
            return *x;
        }
        let [ra, rb, mass, v] = [0, 1, 2, 3].map(|k| (of[k] / FINE[k]).exp());
        let [a, b] = faces;
        let all = blow(Face { round: ra, drain: 0.0, ring: None, ..a }, Face { round: rb, drain: 0.0, ring: None, ..b }, 1.0 / mass, v);
        let one = all.into_iter().max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or_else(|| Pulse::smooth(1e-5, mass * v));
        if self.touches.len() > 4096 {
            self.touches.clear();
        }
        self.touches.insert(key, one);
        one
    }

    fn solid(&mut self, at: V3, mat: usize) -> (i32, V3) {
        const CELL: f32 = 0.03;
        let cell = at.map(|x| (x / CELL).round() as i32);
        let key = (self.panes_now(), mat, cell);
        if let Some(x) = self.found.get(&key) {
            return *x;
        }
        let x = match self.room.solid_at(cell.map(|c| c as f32 * CELL), mat) {
            Some((i, s)) => (i as i32, s.dims()),
            None => (1000 + mat as i32, default_dims(&self.mats.list[mat])),
        };
        if self.found.len() > 4096 {
            self.found.clear();
        }
        self.found.insert(key, x);
        x
    }

    pub(super) fn loose_body(&mut self, id: i32, mat: usize, mass: Option<f32>) -> Voice {
        let known = self.known.get(&id).copied();
        let mass = known.map(|k| k.mass).or(mass).or(self.weighed.get(&id).copied()).unwrap_or(0.5);
        self.thing(key(LOOSE, id), |e, rng| what_is(&e.mats.list[mat], e.mats.name(mat), mass, known.as_ref(), rng))
    }

    /// Two ends meet at speed `v`, feeling `felt` kilograms and passing on `j` newton seconds.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn meet(&mut self, t: f64, ends: [End; 2], felt: f32, j: f32, v: f32, light: (f32, V3), rng: &mut Rng) {
        let (mass, at) = light;
        let guess: f32 = ends.iter().map(|e| e.voice.as_ref().map_or(0.0, |x| x.what.loudness * j)).sum::<f32>() + ends[0].direct.max(ends[1].direct) * j / 5e-5;
        if self.lost(at, guess) || self.drowned(guess) {
            return;
        }
        let mut taken = Vec::with_capacity(2);
        for (k, e) in ends.iter().enumerate() {
            let Some(Voice { what: w, .. }) = &e.voice else { continue };
            let point = w.point(e.along, rng);
            if e.direct > 0.0 {
                taken.push(Taken { k, weight: w.weights(point, 1.0, 0.0), thrown: Thrown::default(), spin: 0.0 });
                continue;
            }
            // A blow off the axis spends itself on turning the thing, so what it lacks in mass tells the angle.
            let m = w.ring.mass;
            let (reach, turn) = (point.along * w.ring.half, 0.33 * w.ring.half * w.ring.half);
            let aside = ((m / felt.min(m) - 1.0) * turn / (reach * reach).max(1e-9)).clamp(0.0, 1.0);
            let spin = j * reach.abs() * aside.sqrt() / (m * turn) / (2.0 * PI);
            taken.push(Taken { k, weight: w.weights(point, aside.sqrt(), (1.0 - aside).sqrt()), thrown: w.thrown(), spin });
        }
        let face = |k: usize| {
            let ring = taken.iter().find(|x| x.k == k).and_then(|x| Some((&*ends[k].voice.as_ref()?.what.ring, x.weight.as_slice())));
            Face { ring, ..ends[k].face }
        };
        // Nobody can tell just how a touch went that is 30 dB under all that sounds already.
        let mut pulses = if guess < 0.03 * self.din && !self.raw { vec![self.touch([0, 1].map(|k| ends[k].face), felt, v)] } else { blow(face(0), face(1), 1.0 / felt, v) };
        let sum: f32 = pulses.iter().map(Pulse::impulse).sum();
        for p in &mut pulses {
            p.scale(j / sum);
            for e in &ends {
                if e.face.grain > 0.0 {
                    p.grind(&e.face, v, rng);
                }
            }
        }

        let mut loud = ends.iter().filter(|e| e.voice.is_none()).flat_map(|e| pulses.iter().map(|p| e.direct * p.force.iter().fold(0.0, |a: f32, b| a.max(*b)))).fold(0.0, f32::max);
        for x in &taken {
            let Some(Voice { what: w, .. }) = &ends[x.k].voice else { continue };
            for p in &pulses {
                let ring: f32 = w.ring.modes.iter().zip(&x.weight).filter(|x| x.0.hz < 20e3).map(|(q, s)| (q.gain * s * p.reach(q.hz)).powi(2)).sum();
                let hum: f32 = w.hums().iter().filter(|h| h.f < 20e3).map(|h| (h.gain * p.reach(h.f)).powi(2)).sum();
                let most = p.force.iter().fold(0.0, |a: f32, b| a.max(*b));
                loud = loud.max((2.0 * ring + 2.0 * hum).sqrt() + x.thrown.gain * most / x.thrown.tau.max(1e-6));
            }
        }
        if self.lost(at, loud) {
            return;
        }
        let g = self.loud(loud);
        for p in &mut pulses {
            p.scale(g);
        }
        for e in ends.iter().filter(|e| e.voice.is_none()) {
            let em = self.emitter(at, None);
            for p in &pulses {
                self.add_ground(Ground { e: em, t0: t + p.from as f64, pulse: *p, direct: e.direct });
            }
        }
        for x in taken {
            let e = &ends[x.k];
            let Some(voice) = &e.voice else { continue };
            let i = self.wake(voice, at);
            let (body, w) = (&mut self.bodies[i], &voice.what);
            for p in &pulses {
                body.push(Push { t0: t + p.from as f64, pulse: *p, weight: x.weight.clone(), direct: e.direct, thrown: x.thrown, spares: w.spares });
            }
            if e.direct == 0.0 {
                body.spin(x.spin.min(90.0));
                // Too slow to leave the floor again: the thing is resting and its ring is choked.
                body.held_until = if j / w.ring.mass < 0.12 { t + 0.4 } else { 0.0 };
            }
            // Whatever is loose in a gun flies on when the gun stops.
            if let Some(gun) = e.gun {
                let kind = self.guns.get(&gun).copied().unwrap_or("pistol");
                self.rattle(t, (gun, kind), |_| j / mass, g, at, rng);
            }
        }
    }

    /// A push of a given length on a loose thing, for the other workers' blows.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn knock_loose(&mut self, t: f64, id: i32, _m: &Mat, mat: usize, mass: f32, j: f32, len: f32, at: V3, place: f32, _rng: &mut Rng) {
        let voice = self.loose_body(id, mat, Some(mass));
        let pa = voice.what.loudness * j;
        if !self.lost(at, pa) {
            let i = self.wake(&voice, at);
            let g = self.loud(pa);
            self.bodies[i].strike(t, len, j * g, 0.0, 0.0, place, |_| 1.0);
        }
    }

    pub(super) fn fixed_body(&mut self, id: i32, mat: usize, dims: V3) -> Voice {
        self.thing(key(FIXED, id), |e, rng| {
            let m = e.mats.list[mat];
            let (kind, mass) = match m.family {
                Family::Metal => {
                    let (a, b, h) = (dims[0].max(0.2), dims[1].max(0.03), dims[2].min(0.006).max(0.0012));
                    (Kind::Sheet { a, b, h }, m.rho * a * b * h * 1.6)
                }
                _ => {
                    let (a, b, h) = (dims[0].clamp(0.2, 2.4), dims[1].clamp(0.04, 0.8), dims[2].clamp(0.004, 0.05));
                    (Kind::Sheet { a, b, h }, m.rho * a * b * h)
                }
            };
            let mut thing = made(kind, &m, mass, rng);
            // Fixings, neighbours and the wall behind take energy out of anything built in.
            // Boards of a floor or a wall lie on joists, screws and each other.
            let rubs = if m.family == Family::Wood { 0.06 } else { 0.0 };
            let extra = match m.family {
                Family::Metal => 1.6,
                Family::Glass => 45.0,
                Family::Board => 60.0,
                _ => 38.0,
            };
            for m in &mut thing.modes {
                m.eta += rubs + extra / (PI * m.hz);
            }
            thing.tail.eta += rubs + extra / (PI * thing.tail.from_hz);
            let mut w = What::new(Ring::Made(Rc::new(thing)), 0.0, rng);
            (w.rest, w.spares) = (30.0, 1.0);
            w
        })
    }

    /// Dice of glass, chips, crumbs of plaster: a click and a partial or two.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn crumb(&mut self, t: f64, m: Mat, mass: f32, j: f32, len: f32, at: V3, rng: &mut Rng, b: &Block) {
        let size = (mass / m.rho).cbrt();
        let c = (m.e / m.rho).sqrt();
        let flat = if m.family == Family::Glass { 0.16 } else { 0.24 };
        let f = (flat * c / size * rng.range(0.6, 1.5)).min(60_000.0);
        let pa = 34.0 * j * (0.4 / (f * len)).clamp(0.15, 1.0);
        if self.lost(at, pa) {
            return;
        }
        let a = pa * self.loud(pa);
        let e = self.emitter(at, None);
        let click = (0.32 / len).min(b.top() * 0.9);
        let out = &mut self.emitters[e].inp[..b.n];
        let pool = &mut self.pools[e];
        pool.strike(b, t, click, click * 2.2, a, out);
        for k in 0..2 {
            let f = f * [1.0, 1.7][k] * rng.range(0.9, 1.1);
            pool.strike(b, t, f, std::f32::consts::PI * f * (m.eta * 2.5 + 0.004), a * [0.7, 0.4][k], out);
        }
    }

    /// Two hard things slide over each other, or one rolls if `radius` is not zero. `p` holds the force, the speed, how
    /// much the force changed and how long this lasts.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rub(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, p: [f32; 4], radius: f32, rng: &mut Rng) {
        let (force, speed, change, dur) = (p[0].abs().min(3000.0), p[1].abs(), p[2].abs(), p[3]);
        if speed < 0.004 || force <= 0.0 {
            return;
        }
        let until = t + (dur.clamp(0.0, 0.1) as f64 * 1.6).max(0.006);
        // Something met for the first time while it slides weighs what presses.
        for id in [ids.0, ids.1].into_iter().filter(|id| *id > 0 && !self.known.contains_key(id)) {
            self.weighed.entry(id).or_insert(force / 9.81);
        }
        let ends = [self.end(ids.0, mats.0, at, None, rng), self.end(ids.1, mats.1, at, None, rng)];
        let names = [self.mats.name(mats.0), self.mats.name(mats.1)];
        let round = if radius > 0.0 { radius } else { ends[0].face.round.min(ends[1].face.round) };
        let mass = ends.iter().filter(|e| e.direct == 0.0).filter_map(|e| Some(e.voice.as_ref()?.what.ring.mass)).fold(force / 9.81, f32::min);
        let mut s = scrape((&ends[0].face, names[0]), (&ends[1].face, names[1]), round, mass, force, speed);
        // What each side makes of it, if nothing but the load it lies under took the ring out of it.
        let guess = |e: &End| {
            let w = &e.voice.as_ref()?.what;
            let dies = 2.0 * w.rest * (force / (9.81 * w.ring.mass)).max(1.0);
            Some(w.loudness * s.j * (s.rate / dies).max(1.0).sqrt() + w.joint * w.loudness)
        };
        let pa: f32 = ends.iter().filter_map(guess).sum();
        if self.lost(at, pa) || self.drowned(pa) {
            return;
        }
        let mut up = s.hop.unwrap_or(0.0);
        if up > 0.0 {
            let len;
            (up, len) = ends.iter().find_map(|e| self.bodies.iter().find(|b| Some(b.key) == e.voice.as_ref().map(|v| v.key))?.knocked(up)).unwrap_or_else(|| {
                let face = |k: usize| Face { round: if radius > 0.0 && ends[k].direct == 0.0 { radius } else { ends[k].face.round }, ..ends[k].face };
                (up, self.touch([face(0), face(1)], mass, up).length().max(1e-5))
            });
            s.len = [len; 2];
        }
        // Stone has no voice of its own: what rubs on it speaks for it.
        let mute: f32 = ends.iter().filter(|e| e.voice.is_none()).map(|e| e.direct).sum();
        for e in &ends {
            let Some(voice) = &e.voice else { continue };
            let (i, w) = (self.wake(voice, at), &voice.what);
            // A thing rolls and slides on its ends: a case on its rim and lip, a plank or a leg on its foot.
            let side = if rng.uni() < 0.5 { 1.0 } else { -1.0 };
            let weight = if self.bodies[i].stays(up, s.j) { Vec::new() } else { w.weights(w.point(side, rng), 1.0, 0.0) };
            let spin = if radius > 0.0 { speed / radius / (2.0 * PI) } else { 0.0 };
            // A heavy thing on legs also sticks and slips, at the pace at which the leg swings.
            let swing = w.ring.modes.iter().map(|m| m.hz).find(|f| *f > 60.0).unwrap_or(0.0);
            let grip = if s.hop.is_none() && w.joint > 0.0 { STICKS * force } else { 0.0 };
            let exposure = if self.raw { 0.0 } else { self.exposure };
            let body = &mut self.bodies[i];
            body.rub(Rubbing { from: t, until, rate: s.rate, j: s.j, contact: s.len, up, spin, direct: e.direct + mute, weight, press: force / (9.81 * w.ring.mass), grip, swing, speed, mass: 0.1 * w.ring.mass, joint: w.joint, exposure }, change);
            body.held_until = until + 0.02;
        }
    }
}
