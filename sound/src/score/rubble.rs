//! What a blow knocks loose that is too small for the simulation to follow: how it flies, where it
//! lands and what each landing sounds like.

use super::PUSH;
use crate::dsp::*;
use crate::engine::Engine;
use crate::materials::Family;
use crate::room::*;
use crate::voices::*;
use std::f32::consts::PI;

/// Larger pieces than this land with impact events of their own.
pub const PIECE: f32 = 0.007;
const CRUMBS: usize = 170;
/// What lands within this time is heard as one, s.
pub(super) const AT_ONCE: f32 = 0.04;
/// Landings of one spill that are worth all the lines of a piece.
const CHIPS: usize = 26;
/// Ids of the pieces the simulation follows one by one start here.
const PIECES: i32 = 1_000_000;

/// How a piece of something brittle sounds when it lands, from its mass.
#[derive(Clone, Copy, Debug)]
pub struct Stuff {
    /// Breaks into flat pieces, whose bends come evenly spaced. Those of a chunk spread out upwards.
    pub flat: bool,
    /// Lowest pitch of a piece of one gram, Hz. It falls with the size.
    pub f: f32,
    /// Time its lines take to fall by 60 dB at 2 kHz, s, and how that falls with the pitch.
    pub t60: f32,
    pub slope: f32,
    /// How the lines weaken upwards, as a power of the pitch.
    pub tilt: f32,
    /// How long a corner of a piece of one gram takes to stop, s.
    pub bite: f32,
    /// Peak at one metre for a square root of a joule, Pa.
    pub loud: f32,
    /// Corners that come down one after another.
    pub corners: (f32, f32),
}

/// Pitches and decays as recorded: shards of window glass and china ring for as long at any pitch,
/// bits of masonry for 25 to 110 ms with their strongest lines from 0.6 to 1.4 kHz.
pub const GLASS: Stuff = Stuff { flat: true, f: 3400.0, t60: 0.075, slope: 0.0, tilt: 0.0, bite: 28e-6, loud: 5.0, corners: (2.0, 5.0) };
pub const CHINA: Stuff = Stuff { flat: true, f: 2300.0, t60: 0.10, slope: 0.1, tilt: 0.1, bite: 38e-6, loud: 4.0, corners: (2.0, 5.0) };
pub const BRICK: Stuff = Stuff { flat: false, f: 1500.0, t60: 0.034, slope: 0.4, tilt: 0.1, bite: 40e-6, loud: 7.0, corners: (2.0, 4.0) };
pub const CONCRETE: Stuff = Stuff { flat: false, f: 2500.0, t60: 0.016, slope: 0.4, tilt: 0.4, bite: 42e-6, loud: 8.0, corners: (1.0, 3.0) };
pub const PLASTER: Stuff = Stuff { flat: false, f: 900.0, t60: 0.007, slope: 0.5, tilt: 0.5, bite: 85e-6, loud: 6.0, corners: (2.0, 6.0) };

impl Stuff {
    pub fn named(name: &str) -> Option<Stuff> {
        Some(match name {
            "glass_annealed" => GLASS,
            "tile" => CHINA,
            "brick" => BRICK,
            "concrete" => CONCRETE,
            "plaster" | "drywall" => PLASTER,
            _ => return None,
        })
    }
    /// Pitches and decays of a piece of `m` kg. The same `own` gives the same piece.
    fn lines(&self, m: f32, own: &mut Rng, top: f32) -> [(f32, f32); LINES] {
        let least = (self.f * (1e-3 / m).cbrt() * own.spread(0.35)).clamp(350.0, 7000.0);
        let whole = own.spread(0.45);
        let mut lines = [(0.0, 0.0); LINES];
        for (i, l) in lines.iter_mut().enumerate() {
            let u = (i as f32 + if i > 0 { 0.8 * own.uni() } else { 0.0 }) / LINES as f32;
            let f = if self.flat { least + (top - least) * u } else { least * (top / least).powf(u) };
            let t60 = self.t60 * whole * (f / 2000.0).powf(-self.slope) * own.spread(0.4);
            *l = (f, 6.9 / t60.clamp(0.003, 0.6));
        }
        lines
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Spill {
    pub rho: f32,
    /// All that comes loose, kg, and the longest side of the largest crumb, m.
    pub mass: f32,
    pub most: f32,
    /// How fast a crumb of 1 mm leaves, m/s. Heavier ones are slower.
    pub speed: f32,
    /// Directions it leaves in, as angles from the normal.
    pub open: (f32, f32),
    /// How long a crumb of 3 mm landing at 5 m/s takes to stop, s. Soft crumbs and soft floors take longer.
    pub touch: f32,
    /// What the crumbs are made of.
    pub stuff: Stuff,
    /// How fast sizes fall from the largest crumb on, as a power of the rank.
    pub fine: f32,
    /// Share that slides down the face instead of flying.
    pub clings: f32,
}

impl Engine {
    /// What a bullet knocks loose, drawn as loud as the rest of its work.
    pub(super) fn spill(&mut self, t: f64, at: V3, n: V3, s: &Spill, rng: &mut Rng) {
        self.shed(t, at, n, s, self.push_of(PUSH), rng);
    }

    /// Throws a spill from `at` out along `n` and sounds every landing. Each crumb flies on its own,
    /// so height, energy, angle and the room around it decide what is heard.
    pub(super) fn shed(&mut self, t: f64, at: V3, n: V3, s: &Spill, push: f32, rng: &mut Rng) {
        let most = s.most.min(PIECE);
        if most < 0.6e-3 || s.mass < 1e-6 {
            return;
        }
        // Sizes follow a power law: `many` crumbs of the largest size, then more and more smaller ones.
        let body = |a: f32| 0.4 * s.rho * a.powi(3);
        let many = (s.mass / (2.6 * body(most))).max(0.7);
        let n = unit(n, [0.0, 1.0, 0.0]);
        let side = unit(cross(n, if n[1].abs() > 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }), [1.0, 0.0, 0.0]);
        let up = cross(side, n);
        let wall = n[1].abs() < 0.5;
        let clear = self.flight(add(at, mul(n, 0.02)), n).max(0.3);
        let out = if wall { 0.5f32.min(0.5 * clear) } else { 0.0 };
        let ground = self.floor_under(at);
        let open = self.room.open || self.abroad(at);
        let floor = |d: f32, w: f32| [at[0] + n[0] * d + side[0] * w, ground, at[2] + n[2] * d + side[2] * w];
        let e0 = self.emitter(at, None);
        let spots = [floor(out, -0.45), floor(out * 2.2, 0.6)];
        let e = [e0, self.emitter(spots[0], None), self.emitter(spots[1], None)];
        let mut list: Vec<Knock> = Vec::with_capacity(CRUMBS * 6);
        let worth = ((s.mass / 4e-3).cbrt() * CHIPS as f32).clamp(3.0, CHIPS as f32) as usize;
        let mut chips: Vec<(f32, f32, f32, u8)> = Vec::with_capacity(worth);
        let start = (at[1] - ground).max(0.03);
        let roof = (self.room.hi[1] - start).max(0.05);
        for i in 0..CRUMBS {
            let a = most * ((i as f32 + many) / many).powf(-s.fine) * rng.range(0.75, 1.0);
            if a < 0.45e-3 {
                break;
            }
            let m = body(a) * rng.range(0.6, 1.4);
            let mut land = |t: f32, v: f32, at: u8, hush: f32, rng: &mut Rng| {
                let whole = s.stuff.loud * (m * v * v).sqrt() * hush * rng.spread(0.7).min(1.7);
                if a > 0.5 * most && chips.len() < worth {
                    chips.push((t, m, whole, at));
                    return;
                }
                // Crumbs are angular: one corner after another comes down before they leave again.
                let corners = if a > 0.3 * most { 1 + (rng.next() % 3) as usize } else { 1 };
                let (mut t, mut p) = (t, whole);
                for _ in 0..corners {
                    let w = 0.11 * s.touch * (m / (s.rho * 1.1e-8)).cbrt() * (5.0 / v.max(0.1)).powf(0.2) * rng.spread(0.4);
                    // The corner crushes and the crumb with it: a body to the click, gone in a millisecond or two.
                    let f = (s.stuff.f * (1e-3 / m).cbrt().powf(0.6) * rng.spread(0.4)).clamp(700.0, 9000.0);
                    let ring = 0.7 * p / (1.0 + (2.0 * f * w).powi(2));
                    list.push(Knock { t, w, p: 0.8 * p, f, sigma: 6.9 / (s.stuff.t60 * rng.range(0.1, 0.3)).max(0.0025), ring, at });
                    // What it lands on gives way for longer than the corner bites.
                    if a > 0.3 * most {
                        let slow = rng.range(2.5, 6.0);
                        list.push(Knock { t, w: w * slow, p: 0.6 * p / slow.sqrt(), at, ..Default::default() });
                    }
                    t += a / (0.4 * v + 0.2) * rng.expo();
                    p *= rng.range(0.2, 0.8);
                }
            };
            if wall && rng.uni() < s.clings {
                // Down the face, brushing it, then onto the pile at its foot.
                let t0 = 0.02 * rng.expo();
                let fall = (2.0 * start / 9.81).sqrt() * rng.range(1.0, 1.5);
                for _ in 0..2 {
                    let u = rng.uni().sqrt();
                    land(t0 + fall * u, 1.5 + 2.0 * u, 0, 0.35, rng);
                }
                land(t0 + fall, 0.8 * (2.0 * 9.81 * start).sqrt(), 1, 1.0, rng);
                continue;
            }
            let (turn, lean) = (rng.range(0.0, 2.0 * PI), rng.range(s.open.0, s.open.1));
            let go = add(mul(n, lean.cos()), add(mul(side, lean.sin() * turn.cos()), mul(up, lean.sin() * turn.sin())));
            // Air has slowed the small ones by the time they are half way.
            let v = s.speed * (1e-3 / a).sqrt() * rng.spread(0.45) / (1.0 + 0.7e-3 / a);
            let (vy, along) = (v * go[1], v * dot(go, n));
            let mut when = (vy + (vy * vy + 2.0 * 9.81 * start).sqrt()) / 9.81;
            let mut hit = (2.0 * 9.81 * start + vy * vy).sqrt();
            if vy > 0.0 && vy * vy > 2.0 * 9.81 * roof && !open {
                // Off the ceiling, and down again with what is left.
                let up = (vy * vy - 2.0 * 9.81 * roof).sqrt();
                let down = up * rng.range(0.15, 0.5);
                hit = (down * down + 2.0 * 9.81 * (roof + start)).sqrt();
                when = (vy - up + hit - down) / 9.81;
            }
            if wall && along * when > clear {
                // It meets what stands opposite first and drops from there.
                let there = clear / along;
                let height = (start + vy * there - 4.9 * there * there).max(0.02);
                land(there, v * 0.8, 2, 0.5, rng);
                when = there + (2.0 * height / 9.81).sqrt();
                hit = (2.0 * 9.81 * height).sqrt();
            }
            let spot = 1 + (dot(go, side) > 0.0) as u8;
            for _ in 0..4 {
                land(when, hit, spot, 1.0, rng);
                hit *= rng.range(0.15, 0.5);
                when += 2.0 * hit / 9.81;
                if hit < 0.25 {
                    break;
                }
            }
        }
        // Heard at full speed, a push far shorter than 8 us leaves little.
        let pa = 1.3 * list.iter().map(|k| k.p * (k.w / 8e-6).min(1.0)).chain(chips.iter().map(|c| c.2)).fold(0.0, f32::max);
        if self.lost(at, pa) {
            return;
        }
        let k = self.loud(pa) * push;
        for x in &mut list {
            x.p *= k;
            x.ring *= k;
        }
        for (when, m, p, at) in chips {
            let mut own = Rng::new(rng.next() as u64);
            let push = self.clink(t + when as f64, e[at as usize], &s.stuff, m, p * k, &mut own, rng);
            list.extend(push.map(|x| Knock { t: when + x.t, at, ..x }));
        }
        self.add_knocks(Knocks::new(e, t, list));
    }

    /// One piece of `m` kg lands, `p` Pa at its loudest as drawn. `own` is what makes it that piece and no other.
    /// Gives back the push on the air as its first corner stops it, for whoever keeps the list.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn clink(&mut self, t: f64, e: usize, s: &Stuff, m: f32, p: f32, own: &mut Rng, rng: &mut Rng) -> [Knock; 2] {
        // Slowed down, what was too high to hear comes within reach.
        let slow = (self.dt() * 48_000.0) as f32;
        let lines = s.lines(m, own, (15_000.0 * slow.powf(-0.7)).clamp(15_000.0, 260_000.0));
        let grown = (m / 1e-3).cbrt();
        let bite = s.bite * grown;
        let many = rng.range(s.corners.0, s.corners.1 + 1.0) as usize;
        let (mut when, mut hard) = (0.0, 1.0);
        let mut corners = Vec::with_capacity(many);
        for _ in 0..many.max(1) {
            let bite = bite * rng.spread(0.4);
            let mut give = [0.0; LINES];
            for (g, (f, _)) in give.iter_mut().zip(&lines) {
                *g = if rng.next() & 1 == 0 { rng.range(0.35, 1.2) } else { -rng.range(0.35, 1.2) } * (f / lines[0].0).powf(-s.tilt) / (1.0 + (2.0 * f * bite).powi(2));
            }
            let whole = give.iter().map(|g| g * g).sum::<f32>().sqrt().max(1e-9);
            give.iter_mut().for_each(|g| *g *= 0.55 * p * hard / whole);
            corners.push(Corner { t: when, give });
            // It tips over onto the next corner, and a long one slaps down harder than it came.
            when += 0.0035 * grown * rng.spread(0.7);
            hard = rng.range(0.25, 1.0);
        }
        self.add_clink(Clink::new(e, t, &lines, corners, self.dt()));
        [Knock { w: 0.3 * bite, p: 0.5 * p, ..Default::default() }, Knock { t: 0.6 * bite, w: 1.1 * bite, p: -0.35 * p, ..Default::default() }]
    }

    /// A piece the simulation follows has come down. True if it is one of those.
    pub(super) fn piece(&mut self, t: f64, ids: (i32, i32), mats: (usize, usize), at: V3, p: [f32; 4], rng: &mut Rng) -> bool {
        let (id, mat) = if ids.0 >= PIECES { (ids.0, mats.0) } else { (ids.1, mats.1) };
        if id < PIECES {
            return false;
        }
        let (j, v, m) = (p[0].abs(), p[1].abs().max(0.02), p[2].max(1e-5));
        let name = self.mats.name(mat).to_string();
        let dice = name == "glass_tempered";
        let Some(s) = Stuff::named(&name).or(dice.then_some(GLASS)) else { return false };
        let other = if id == ids.0 { mats.1 } else { mats.0 };
        // Never more than it takes to turn the piece round.
        let felt = (j / (1.3 * v)).min(m);
        // What gives way under it leaves less for the piece to ring with.
        let soft = match self.mats.list[other].family {
            Family::Soft => 0.12,
            Family::Wood | Family::Board | Family::Paper => 0.6,
            _ => 1.0,
        };
        let pa = s.loud * (felt * v * v).sqrt() * soft * rng.range(0.7, 1.2);
        if self.lost(at, pa) {
            return true;
        }
        // The loudness law is meant for what is heard at once. Two hundred pieces that land together, each
        // drawn as if it were alone, would come out louder than the shot.
        let left = self.hail.1 * (-((t - self.hail.0).max(0.0) as f32) / AT_ONCE).exp();
        self.hail = (t, left + pa * pa);
        let drawn = pa * self.loud(self.hail.1.sqrt());
        let e = self.emitter(at, None);
        if dice {
            self.dice(t, e, m, v, drawn, rng);
        } else {
            let mut own = Rng::new(mix(self.seed ^ mix(id as u64)));
            let push = self.clink(t, e, &s, m, drawn, &mut own, rng);
            self.add_knocks(Knocks::new([e; 3], t, push.to_vec()));
        }
        true
    }

    /// A clump of dice comes down and falls apart on what it hits.
    fn dice(&mut self, t: f64, e: usize, m: f32, v: f32, drawn: f32, rng: &mut Rng) {
        let many = m / DIE;
        let long = (0.03 * many.sqrt() * 0.2 / v.max(0.4)).clamp(0.002, 0.045);
        let count = (1.5 * many).clamp(2.0, 26.0) as usize;
        let mut list = Vec::with_capacity(count + 1);
        for i in 0..count {
            let u = if i == 0 { 0.0 } else { rng.expo() };
            let p = drawn * if i == 0 { 0.7 } else { 0.5 * rng.spread(0.8) } / (1.0 + 0.5 * u);
            list.push(die(long * u, p, rng));
        }
        // The clump as a whole, before it gives.
        list.push(Knock { w: 9e-5 * many.max(1.0).cbrt(), p: 0.35 * drawn, ..Default::default() });
        self.add_knocks(Knocks::new([e; 3], t, list));
    }
}

/// Mass of one of the dice a tempered pane falls into, kg.
const DIE: f32 = 0.75e-3;

/// One of the dice knocks on its neighbours or on the floor. It rings too high to hear; what is heard is
/// the edge giving way and the rattle against the next.
pub(super) fn die(t: f32, p: f32, rng: &mut Rng) -> Knock {
    let w = rng.log_range(11e-6, 42e-6);
    let f = if rng.next() & 1 == 0 { rng.log_range(3200.0, 14_000.0) } else { 0.0 };
    Knock { t, w, p: if rng.next() & 1 == 0 { p } else { -p }, f, sigma: 6.9 / rng.log_range(0.004, 0.03), ring: if f > 0.0 { 0.45 * p } else { 0.0 }, at: 0 }
}
