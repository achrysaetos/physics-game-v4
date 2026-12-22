//! The mechanism of a gun: every contact between its parts.
//!
//! The simulation says which contact, how fast its two sides met and with what energy, so with what mass
//! behind them. Where on each part it happens, and how the part rings, was solved from the meshes
//! (`things.rs`: `Point::contact` holds the id of the contact in `spec/<gun>.json`). What is left to say
//! by hand is one row of `CONTACTS` for each name. A new gun needs its parts baked and its new names here.

use crate::contact::{blow, Face, Pulse};
use crate::dsp::*;
use crate::engine::Engine;
use crate::objects::*;
use crate::room::*;
use crate::things::{all, named, Point, Thing};
use crate::voices::*;
use super::touch::End;
use super::{key, GUN};
use std::rc::Rc;

pub struct Contact {
    pub name: &'static str,
    /// Radius of the spot that touches, mm. An edge that wear has rounded presses like a ball of the geometric
    /// mean of its two radii. Flat faces are `FLAT`: they take up load over their whole width once their tilt has closed.
    pub round: f32,
    /// How much of the speed goes square into the surface. Parts that slide off each other meet at a slant.
    pub square: f32,
    /// What comes in from outside the mechanism, if any.
    pub guest: Guest,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Guest {
    No,
    Round,
    Case,
}

const fn hit(name: &'static str, round: f32) -> Contact {
    Contact { name, round, square: 1.0, guest: Guest::No }
}
const fn slip(name: &'static str, round: f32, square: f32) -> Contact {
    Contact { name, round, square, guest: Guest::No }
}
const fn with(name: &'static str, round: f32, guest: Guest) -> Contact {
    Contact { name, round, square: 1.0, guest }
}

/// Radii from the drawings the meshes were made from: hooks and noses 0.2 to 0.3 mm across and 3 to 6 mm along,
/// pin tips 1 mm, rims and catches of 1 mm sheet, stops of small levers 2 to 3 mm.
pub const CONTACTS: &[Contact] = &[
    // The energy told is that of the springs let go; the nose itself only drops off its hook.
    slip("sear_break", 1.5, 0.02),
    hit("hammer_firing_pin", FLAT),
    hit("hammer_slide", FLAT),
    hit("hammer_cock", 1.5),
    hit("hammer_half_cock", 1.5),
    hit("hammer_rear_stop", FLAT),
    with("firing_pin_primer", 1.0, Guest::Round),
    hit("firing_pin_return", 1.5),
    // The lugs are already moving apart: they rub off each other.
    slip("slide_unlock", 5.0, 0.03),
    hit("barrel_stop", FLAT),
    hit("slide_rear_stop", FLAT),
    hit("slide_battery", FLAT),
    hit("locking_lugs", FLAT),
    slip("barrel_under_slide", 5.0, 0.3),
    with("breech_round", 2.0, Guest::Round),
    Contact { name: "round_stripped", round: 1.5, square: 0.4, guest: Guest::Round },
    Contact { name: "round_feed_ramp", round: 3.0, square: 0.6, guest: Guest::Round },
    with("round_chamber", 2.0, Guest::Round),
    with("extractor_snap", 1.0, Guest::Round),
    hit("extractor_rest", 1.5),
    with("case_ejector", 1.0, Guest::Case),
    with("case_port", 1.5, Guest::Case),
    hit("slide_slide_stop", 2.5),
    hit("slide_stop_up", 2.0),
    hit("slide_stop_down", 2.0),
    hit("follower_stop", 2.0),
    hit("follower_slide_stop", 2.0),
    hit("magazine_seat", 4.0),
    hit("magazine_latch", 1.5),
    hit("magazine_release", 1.5),
    hit("trigger_reset", 1.0),
    hit("trigger_rear_stop", 3.0),
    hit("trigger_front_stop", 3.0),
    hit("disconnector", 1.5),
    hit("decocker", 2.0),
    with("rounds_rattle", 4.0, Guest::Round),
    hit("trigger_bar_sear", 1.0),
    hit("trigger_bar_hammer", 1.0),
    hit("carrier_battery", FLAT),
    slip("bolt_cam", 2.5, 0.5),
    hit("carrier_bolt", FLAT),
    hit("bolt_lugs", FLAT),
    hit("bolt_home", FLAT),
    slip("bolt_turn", 2.0, 0.5),
    slip("bolt_guide", 3.0, 0.3),
    hit("piston_carrier", FLAT),
    hit("piston_rear_stop", FLAT),
    hit("piston_front_stop", FLAT),
    // Gas, not a blow: the shot has it.
    slip("gas_vent", 1.0, 0.0),
    hit("buffer_carrier", FLAT),
    hit("buffer_rear_stop", FLAT),
    hit("buffer_weights", FLAT),
    hit("hammer_disconnector", 1.5),
    hit("disconnector_rest", 1.5),
    hit("safety_stop", 1.5),
    hit("bolt_on_catch", 2.5),
    hit("bolt_catch_up", 2.0),
    hit("bolt_catch_down", 2.0),
    hit("follower_bolt_catch", 2.0),
    hit("handle_front_stop", FLAT),
    hit("handle_rear_stop", FLAT),
    hit("handle_carrier", 3.0),
    hit("handle_latch", 1.0),
    hit("cover_latch", 1.0),
    hit("cover_open", 2.0),
    hit("ejector_stop", 1.0),
];

/// Radius that the high spots of a flat face press with, mm, and how much wider one edge of the gap stands open, m: a sixth of a degree over a centimeter.
const FLAT: f32 = 15.0;
const TILT: f32 = 25e-6;

const OTHER: Contact = hit("", 2.0);

pub fn contact_named(name: &str) -> &'static Contact {
    CONTACTS.iter().find(|c| c.name == name).unwrap_or(&OTHER)
}

/// What a part is made of where it is not steel.
fn stuff(part: &str) -> &'static str {
    match part {
        "pistol.frame" | "carbine.frame" | "carbine.magazine" | "carbine.buffer" => "aluminium",
        "carbine.follower" => "polymer",
        "round9" | "round556" | "case9" | "case556" => "brass",
        _ => "steel",
    }
}

/// What a part sits on or hangs in, and what of a blow it hands on there through its pin, rails or spring.
/// Everything not named sits in the frame.
fn seats(part: &str) -> &'static [&'static str] {
    match part {
        "firing_pin" | "extractor" => &["slide", "bolt"],
        "ejector" => &["bolt", "frame"],
        "bolt" => &["carrier"],
        "follower" => &["magazine"],
        "piston" => &["barrel"],
        "frame" => &["slide", "barrel", "magazine"],
        _ => &["frame"],
    }
}

/// The free number of the whole mechanism: with none of it handed on a knock is one or two bare tones, with much
/// more every knock sounds like the frame. A third gives recorded knocks their breadth (hammers cocked,
/// slides closing: `/tmp/ref/action/facts.md`), and is what a pin takes when a hammer is struck off its center.
const HANDED: f32 = 0.35;
/// Oil and clearance make what is handed on last longer.
const LATER: f32 = 1.5;

/// Parts that sit loosely in others, and how far they can move there, mm: slides on their rails and barrels in
/// their slides as drawn, magazines and levers as anyone can feel by shaking a gun.
const LOOSE: &[(&str, &str, f32)] = &[
    ("slide", "frame", 0.15),
    ("barrel", "slide", 0.2),
    ("magazine", "frame", 0.5),
    ("slide_stop", "frame", 0.3),
    ("trigger", "frame", 0.4),
    ("hammer", "frame", 0.2),
    ("guide_rod", "slide", 0.3),
    ("decocker", "slide", 0.2),
    ("carrier", "frame", 0.3),
    ("bolt", "carrier", 0.2),
    ("handle", "frame", 0.5),
    ("bolt_catch", "frame", 0.3),
];
/// How fast a blow inside the gun throws loose parts about, against the speed it would give both rigidly joined.
/// Recorded slides closing are 9 to 11 dB down after 2 to 7 ms; with less than this they die away sooner.
const ASTRAY: f32 = 0.8;

/// One side of a contact: a part, where it is struck, and how much of the blow it gets.
struct Side {
    thing: &'static Thing,
    point: &'static Point,
    share: f32,
}

/// The parts that take up what those in contact hand on, in two steps.
fn neighbors(gun: &str, contact: i32, ends: &[Side]) -> Vec<Side> {
    let mut out: Vec<Side> = Vec::new();
    let mut from: Vec<(&'static Thing, f32)> = ends.iter().map(|s| (s.thing, 1.0)).collect();
    for _ in 0..2 {
        let mut next = Vec::new();
        for (t, share) in from {
            let Some(part) = t.name.strip_prefix(gun).and_then(|r| r.strip_prefix('.')) else { continue };
            for seat in seats(part) {
                let Some(t) = named(&format!("{gun}.{seat}")) else { continue };
                if ends.iter().chain(&out).any(|s| std::ptr::eq(s.thing, t)) {
                    continue;
                }
                // The same contact always shakes the same place.
                let i = mix(contact as u64 ^ (t.points.len() as u64) << 32) as usize % t.points.len();
                out.push(Side { thing: t, point: &t.points[i], share: share * HANDED });
                next.push((t, share * HANDED));
            }
        }
        from = next;
    }
    out
}

fn sides(gun: &str, contact: i32, guest: Guest) -> Vec<Side> {
    let at = |t: &'static Thing| Some(Side { thing: t, point: t.contact(contact as u16)?, share: 1.0 });
    let mut out: Vec<Side> = all().iter().filter(|t| t.name.strip_prefix(gun).is_some_and(|r| r.starts_with('.'))).filter_map(at).collect();
    out.sort_by(|a, b| b.thing.mass.total_cmp(&a.thing.mass));
    // A light part squeezed between two others is pushed from both sides and keeps only what moves its own mass.
    let heavy = out.first().map_or(1.0, |s| s.thing.mass);
    for s in out.iter_mut().skip(2) {
        s.share = s.thing.mass / heavy;
    }
    let small = gun == "pistol";
    let name = match guest {
        Guest::No => return out,
        Guest::Round => if small { "round9" } else { "round556" },
        Guest::Case => if small { "case9" } else { "case556" },
    };
    if let Some(s) = all().iter().find(|t| t.name == name).and_then(at) {
        out.truncate(1);
        out.push(s);
    }
    out
}

/// Parts of the guns in the order of their specs, which is how events number them. Contact and part together
/// tell the guns apart, though most contacts are named in all of them.
const PARTS: [(&str, &[&str]); 2] = [
    ("pistol", &["slide", "barrel", "recoil_spring", "guide_rod", "hammer", "strut", "sear", "disconnector", "trigger", "trigger_bar", "firing_pin", "extractor", "ejector", "slide_stop", "decocker", "mag_catch", "magazine", "follower", "mag_spring"]),
    ("carbine", &["barrel", "carrier", "bolt", "firing_pin", "extractor", "ejector", "buffer", "buffer_spring", "piston", "piston_spring", "hammer", "trigger", "disconnector", "safety", "bolt_catch", "mag_catch", "handle", "handle_latch", "cover", "magazine", "follower", "mag_spring"]),
];

fn gun_of(part: usize, contact: i32) -> Option<&'static str> {
    let has = |(gun, parts): &&(&'static str, &[&str])| {
        parts.get(part).and_then(|p| named(&format!("{gun}.{p}"))).is_some_and(|t| t.contact(contact as u16).is_some())
    };
    PARTS.iter().find(has).map(|g| g.0)
}

impl Engine {
    pub(super) fn part(&mut self, t: f64, gun: i32, at: V3, p: [f32; 4], rng: &mut Rng) {
        let (energy, speed, id) = (p[1].max(0.0), p[2].abs().max(0.02), p[3] as i32);
        let contact = self.gun_sounds.get(&(gun, id)).or_else(|| self.gun_sounds.get(&(-1, id))).copied().unwrap_or(&OTHER);
        if !self.guns.contains_key(&gun) {
            if let Some(k) = gun_of(p[0].max(0.0) as usize, id) {
                self.guns.insert(gun, k);
            }
        }
        let kind = self.guns.get(&gun).copied().unwrap_or("shotgun");
        let v = speed * contact.square;
        let ends = sides(kind, id, contact.guest);
        let near = neighbors(kind, id, &ends);
        // The mass behind the contact, as the simulation has it.
        let m = 2.0 * energy / (speed * speed);
        if m * v < 1e-7 {
            return;
        }
        if ends.is_empty() {
            self.unsolved(t, (gun, kind), id, contact.round, m, v, at, rng);
        } else {
            self.clash(t, (gun, kind), (&ends, &near), contact.round, m, v, at, rng);
        }
    }

    /// A contact of a gun whose parts have not been solved: a lump of the mass that moved against a body such guns have.
    #[allow(clippy::too_many_arguments)]
    fn unsolved(&mut self, t: f64, (gun, kind): (i32, &str), id: i32, round: f32, m: f32, v: f32, at: V3, rng: &mut Rng) {
        let long = kind != "pistol";
        let steel = self.mats.id("steel");
        let mat = self.mats.list[steel];
        let place = 2.0 * (mix(id as u64) >> 40) as f32 / 16_777_216.0 - 1.0;
        let m = m.clamp(1e-4, 0.6);
        let whole = self.thing(key(GUN, gun), at, |_, rng| What::new(Ring::Made(Rc::new(made(Kind::Gun { long }, &mat, if long { 1.6 } else { 0.7 }, rng))), 0.0, rng));
        let mover = self.thing(key(GUN, gun) ^ mix(1 + id as u64) >> 8, at, |_, rng| {
            let cube = (m.max(1e-3) / mat.rho).cbrt();
            What::new(Ring::Made(Rc::new(made(Kind::Lump { len: 2.6 * cube, thick: 0.6 * cube }, &mat, m.max(1e-3), rng))), 0.0, rng)
        });
        let ends = [whole, mover].map(|i| {
            let face = Face { rough: if round >= FLAT { TILT } else { 3e-6 }, ..Face::of(&mat, "steel", 2e-3 * round) };
            End { body: Some(i), what: self.bodies[i].what.clone(), along: place, face, direct: 0.0, gun: None }
        });
        self.meet(t, ends, m, 1.5 * m * v, v, (m, at), rng);
    }

    /// Parts of one gun meet at `v` with `m` kilograms behind them. The blow is between the two heaviest.
    #[allow(clippy::too_many_arguments)]
    fn clash(&mut self, t: f64, (gun, kind): (i32, &str), (ends, near): (&[Side], &[Side]), round: f32, m: f32, v: f32, at: V3, rng: &mut Rng) {
        let whole: Vec<&Side> = ends.iter().chain(near).collect();
        let whats: Vec<Rc<What>> = whole.iter().filter_map(|s| { let i = self.gun_part(gun, s.thing, at); self.bodies[i].what.clone() }).collect();
        let weights: Vec<Vec<f32>> = whats.iter().zip(&whole).map(|(w, s)| w.weights(s.point, 0.5, 0.7).into_iter().map(|x| x * s.share).collect()).collect();
        let tilt = if round >= FLAT { TILT * rng.spread(0.3) } else { 3e-6 };
        let face = |k: usize| match ends.get(k) {
            Some(s) => {
                let name = stuff(&s.thing.name);
                let mat = &self.mats.list[self.mats.id(name)];
                Face { ring: Some((s.thing, weights[k].as_slice())), rough: tilt, ..Face::of(mat, name, 2e-3 * round) }
            }
            None => Face::of(&self.mats.list[self.mats.id("steel")], "steel", 2e-3 * round),
        };
        let mut pulses = blow(face(0), face(1), 1.0 / m, v * rng.spread(0.06));
        let handed = |p: &Pulse, side: &Side| if side.share < 1.0 { Pulse { step: p.step * LATER, force: p.force.map(|f| f / LATER), ..*p } } else { *p };
        // Inside the gun the push on one part is the pull on the other: what they do to the air as a whole
        // cancels but for what a lighter metal takes up more room.
        let room = |k: usize| ends.get(k).map(|s| self.mats.list[self.mats.id(stuff(&s.thing.name))].rho).map_or(0.0, |rho| 1.0 / rho);
        let thrown = whats.first().map_or(Thrown::default(), |w| {
            let one = w.thrown();
            Thrown { gain: one.gain * (1.0 - room(1) / room(0)).abs().max(0.4), tau: one.tau }
        });

        let mut loud = 0.0f32;
        for (k, w) in whats.iter().enumerate() {
            for p in pulses.iter().map(|p| handed(p, whole[k])) {
                let ring: f32 = w.ring.modes.iter().zip(&weights[k]).filter(|x| x.0.hz < 20e3).map(|(q, s)| (q.gain * s * p.reach(q.hz)).powi(2)).sum();
                loud += 2.0 * ring;
            }
        }
        let loud = loud.sqrt();
        if self.lost(at, loud) {
            return;
        }
        let g = self.loud(loud);
        for p in &mut pulses {
            p.scale(g);
        }
        for (k, s) in whole.iter().enumerate() {
            let i = self.gun_part(gun, s.thing, at);
            for p in pulses.iter().map(|p| handed(p, s)) {
                let thrown = if k == 0 { thrown } else { Thrown::default() };
                self.bodies[i].push(Push { t0: t + p.from as f64, pulse: p, weight: weights[k].clone(), direct: 0.0, thrown, spares: 0.9 });
            }
        }
        let j = pulses.iter().map(Pulse::impulse).sum::<f32>() / g;
        self.rattle(t, (gun, kind), |m| ASTRAY * j / m, g, at, rng);
    }

    /// After a hard blow the loose parts knock to and fro in their play until they lie still again: tens of
    /// small knocks within a few milliseconds, closer together than the simulation tells them apart. It
    /// moves each part along the gun only and reports those as contacts of their own.
    /// `speed` tells how fast a pair of so many kilograms is set moving, `g` is what `loud` said of the blow.
    pub(super) fn rattle(&mut self, t: f64, (gun, kind): (i32, &str), speed: impl Fn(f32) -> f32, g: f32, at: V3, rng: &mut Rng) {
        for (part, seat, gap) in LOOSE {
            let (Some(a), Some(b)) = (named(&format!("{kind}.{part}")), named(&format!("{kind}.{seat}"))) else { continue };
            let mut v = speed(a.mass + b.mass) * rng.spread(0.3);
            if v < 0.06 {
                continue;
            }
            let m = a.mass * b.mass / (a.mass + b.mass);
            let mut when = 0.0f32;
            let still = (0.12 * v).max(0.02);
            for _ in 0..12 {
                when += gap * 1e-3 * rng.range(0.4, 1.6) / v;
                if when > 0.03 || v < still {
                    break;
                }
                let two = [a, b].map(|x| &x.points[(rng.uni() * x.points.len() as f32) as usize % x.points.len()]);
                let face = |x: &'static Thing, p: &'static Point| {
                    let name = stuff(&x.name);
                    Face { ring: Some((x, p.shape.as_slice())), ..Face::of(&self.mats.list[self.mats.id(name)], name, 4e-3) }
                };
                let pulses = blow(face(a, two[0]), face(b, two[1]), 1.0 / m, v);
                for (x, p) in [a, b].into_iter().zip(two) {
                    let i = self.gun_part(gun, x, at);
                    let Some(w) = self.bodies[i].what.clone() else { continue };
                    for q in &pulses {
                        let mut pulse = *q;
                        pulse.scale(g);
                        self.bodies[i].push(Push { t0: t + (when + q.from) as f64, pulse, weight: w.weights(p, 1.0, 0.0), direct: 0.0, thrown: Thrown::default(), spares: 0.9 });
                    }
                }
                v *= rng.range(0.68, 0.93);
            }
        }
    }

    /// The part of a gun that meets the floor when it falls.
    pub(super) fn outside(&mut self, gun: i32, at: V3, rng: &mut Rng) -> Option<usize> {
        let kind = self.guns.get(&gun).copied().unwrap_or("pistol");
        let skin: &[&str] = if kind == "pistol" { &["slide", "frame", "frame", "slide", "magazine"] } else { &["barrel", "frame", "frame", "handle", "magazine"] };
        let thing = named(&format!("{kind}.{}", skin[(rng.uni() * 4.99) as usize]))?;
        Some(self.gun_part(gun, thing, at))
    }

    fn gun_part(&mut self, gun: i32, thing: &'static Thing, at: V3) -> usize {
        let part = thing.name.bytes().fold(gun as u64, |h, b| mix(h ^ b as u64)) >> 8;
        self.thing(key(GUN, 0) ^ part, at, |e, rng| {
            let name = stuff(&thing.name);
            let mat = &e.mats.list[e.mats.id(name)];
            if name == "brass" {
                return what_is(mat, name, thing.mass, None, rng);
            }
            What::new(Ring::Solved(thing), thing.mass / mat.rho, rng)
        })
    }
}
