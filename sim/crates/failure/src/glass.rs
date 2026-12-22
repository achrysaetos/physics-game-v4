//! Panes. A struck pane becomes a set of convex shards joined by bonds. Tempered and annealed glass
//! share that state and differ in the pattern of shards and in how long the bonds hold.
use crate::damage::{Grain, GrainKind};
use crate::geom::{poly_area, poly_centroid, poly_clip, Convex, Frame, Layer, Mesh};
use crate::m;
use crate::material::Material;
use crate::rng::{mix64, noise2, Rng};
use glam::{DQuat, DVec2, DVec3};

/// Speed of a crack front in glass, m/s.
pub const CRACK_SPEED: f64 = 1500.0;
const DENSITY: f64 = 2500.0;
const YOUNG: f64 = 70e9;
const POISSON: f64 = 0.23;
/// Two new faces, J per m^2 of crack.
const FRACTURE: f64 = 8.0;
/// Share of the stored energy that goes into new surface. Fitted to 42 dice per 5 x 5 cm in 10 mm
/// glass at 100 MPa, just above the 40 that EN 12150 asks for.
const TO_SURFACE: f64 = 0.0909;
/// Fixed inner step of a hanging pane, s.
const H: f64 = 1.0 / 3000.0;
/// Broken tempered glass takes more room than whole glass, because the cracks do not close again.
/// In a channel that squeezes the pane until it bows. A plausible value, not a measured one.
const SWELL: f64 = 0.003;
/// Play between a pane and its channel, m.
const PLAY: f64 = 1.2e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneSpec {
    /// Origin at the middle of the pane, `u` across, `v` up, `n` out of one face.
    pub frame: Frame,
    /// Width, height.
    pub size: DVec2,
    pub thick: f64,
    pub material: Material,
    /// Which edges sit in a channel: -u, +u, -v, +v.
    pub held: [bool; 4],
    /// Surface compression from tempering, Pa. About 100e6. Ignored for annealed glass.
    pub temper: f64,
    /// Width of the rigid clumps a tempered pane falls apart into. 0.085 gives about 150 per m^2.
    pub clump: f64,
    /// Corners of a pane that is not a rectangle, convex: (-u, -v), (+u, -v), (+u, +v), (-u, +v). They lie inside `size`.
    pub corners: Option<[DVec2; 4]>,
    /// Two sheets with a film between them, like a windscreen: what cracks stays in the frame.
    pub film: bool,
}

impl PaneSpec {
    pub fn new(frame: Frame, size: DVec2, thick: f64, material: Material) -> PaneSpec {
        PaneSpec { frame, size, thick, material, held: [true; 4], temper: 100e6, clump: 0.085, corners: None, film: false }
    }
    /// Counter-clockwise, seen from the side `n` points to.
    pub fn outline(&self) -> Vec<DVec2> {
        let h = self.size * 0.5;
        self.corners.unwrap_or([DVec2::new(-h.x, -h.y), DVec2::new(h.x, -h.y), DVec2::new(h.x, h.y), DVec2::new(-h.x, h.y)]).to_vec()
    }
    /// The edges in the order of `held`: which way each faces, and how far it is from the middle.
    fn edges(&self) -> [(DVec2, f64); 4] {
        let h = self.size * 0.5;
        match self.corners {
            None => [(DVec2::NEG_X, h.x), (DVec2::X, h.x), (DVec2::NEG_Y, h.y), (DVec2::Y, h.y)],
            Some(c) => [(3, 0), (1, 2), (0, 1), (2, 3)].map(|(a, b)| {
                let n = -(c[b] - c[a]).perp().normalize();
                (n, n.dot(c[a]))
            }),
        }
    }
    fn tempered(&self) -> bool {
        self.material == Material::GlassTempered
    }

    /// Elastic energy locked in by tempering, J per m^2 of pane, for the parabolic stress profile.
    pub fn stored_energy(&self) -> f64 {
        if self.tempered() {
            0.2 * self.temper * self.temper * (1.0 - POISSON) / YOUNG * self.thick
        } else {
            0.0
        }
    }
    /// Mean width of the dice the stored energy can pay for.
    pub fn dice_size(&self) -> f64 {
        2.0 * self.thick * FRACTURE / (TO_SURFACE * self.stored_energy().max(1.0))
    }
}

/// The dice pattern as a function of position. The renderer can evaluate it per pixel: a Voronoi
/// diagram of `site(i, j)` over the nine or more nearest lattice cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dice {
    pub seed: u32,
    pub pitch: f64,
    /// The strike that broke it. Dice shrink and lie radially round it.
    pub origin: DVec2,
    pub squeeze: f64,
    pub reach: f64,
    /// The side of the pane the bullet left by, 1 for +n or -1. The hole opens out that way.
    pub way: f64,
}

impl Dice {
    fn warp(&self, q: DVec2) -> DVec2 {
        let d = q - self.origin;
        self.origin + d * (1.0 - self.squeeze * m::exp(-d.length() / self.reach))
    }
    /// Position in warped space back to lattice space. Fixed-point, converges in a few rounds.
    fn unwarp(&self, p: DVec2) -> DVec2 {
        let mut q = p;
        for _ in 0..6 {
            let d = q - self.origin;
            q = self.origin + (p - self.origin) / (1.0 - self.squeeze * m::exp(-d.length() / self.reach));
        }
        q
    }
    pub fn site(&self, i: i32, j: i32) -> DVec2 {
        let h = mix64((self.seed as u64) << 32 ^ (i as u32 as u64).wrapping_mul(0x9e37_79b9) ^ (j as u32 as u64).wrapping_mul(0x85eb_ca77_c2b2_ae63));
        let f = |s: u32| ((h >> s) & 0xffff) as f64 / 65536.0 - 0.5;
        let row = if j & 1 == 0 { 0.25 } else { -0.25 };
        self.warp(DVec2::new(i as f64 + row + 0.62 * f(0), (j as f64 + 0.62 * f(16)) * 0.92) * self.pitch)
    }
    fn cell_of(&self, p: DVec2) -> (i32, i32) {
        let q = self.unwarp(p) / self.pitch;
        (m::floor(q.x + 0.5) as i32, m::floor(q.y / 0.92 + 0.5) as i32)
    }
    /// Calls `f(site, polygon)` for the dice whose site is inside a convex outline.
    fn each(&self, inside: &[DVec2], mut f: impl FnMut(DVec2, Vec<DVec2>)) {
        let (mut a, mut b) = (inside[0], inside[0]);
        for p in inside {
            a = a.min(*p);
            b = b.max(*p);
        }
        let mut lo = (i32::MAX, i32::MAX);
        let mut hi = (i32::MIN, i32::MIN);
        for p in [a, b, DVec2::new(a.x, b.y), DVec2::new(b.x, a.y), (a + b) * 0.5] {
            let c = self.cell_of(p);
            lo = (lo.0.min(c.0), lo.1.min(c.1));
            hi = (hi.0.max(c.0), hi.1.max(c.1));
        }
        for j in lo.1 - 1..=hi.1 + 1 {
            for i in lo.0 - 1..=hi.0 + 1 {
                let s = self.site(i, j);
                if within(inside, s) {
                    f(s, self.cell(i, j, s));
                }
            }
        }
    }
    fn cell(&self, i: i32, j: i32, s: DVec2) -> Vec<DVec2> {
        let r = self.pitch * 1.6;
        let mut p = vec![s + DVec2::new(-r, -r), s + DVec2::new(r, -r), s + DVec2::new(r, r), s + DVec2::new(-r, r)];
        for dj in -2..=2 {
            for di in -2..=2 {
                if di != 0 || dj != 0 {
                    let o = self.site(i + di, j + dj);
                    let n = o - s;
                    if n.length_squared() < 7.0 * self.pitch * self.pitch {
                        p = poly_clip(&p, n, n.dot((s + o) * 0.5));
                    }
                }
            }
        }
        p
    }
}

fn within(convex: &[DVec2], p: DVec2) -> bool {
    (0..convex.len()).all(|i| {
        let (a, b) = (convex[i], convex[(i + 1) % convex.len()]);
        (b - a).perp_dot(p - a) >= 0.0
    })
}

/// A flat piece of glass. `poly` is in pane coordinates, convex and counter-clockwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Shard {
    pub poly: Vec<DVec2>,
    pub centre: DVec2,
    pub area: f64,
    pub thick: f64,
    pub material: Material,
    pub dice: Dice,
}

impl Shard {
    fn new(poly: Vec<DVec2>, thick: f64, material: Material, dice: Dice) -> Option<Shard> {
        let area = poly_area(&poly);
        (poly.len() >= 3 && area > 1e-7).then(|| Shard { centre: poly_centroid(&poly), area, poly, thick, material, dice })
    }
    pub fn mass(&self) -> f64 {
        self.area * self.thick * DENSITY
    }
    /// For collision, centred on `centre`, shrunk a touch so neighbours do not start in contact.
    pub fn hull(&self) -> Convex {
        let p: Vec<DVec2> = self.poly.iter().map(|q| (*q - self.centre) * 0.985).collect();
        Convex::prism(&p, 0.5 * self.thick)
    }
    /// How many dice it is made of. One for annealed glass.
    pub fn dice_count(&self) -> f64 {
        if self.material == Material::GlassTempered { self.area / (self.dice.pitch * self.dice.pitch * 0.92) } else { 1.0 }
    }

    /// Triangles to draw, centred on `centre`, z along the pane normal. A tempered clump is a raft of
    /// dice with a stepped edge and open joints. An annealed shard has rippled, bevelled edges.
    pub fn mesh(&self) -> Mesh {
        let mut out = Mesh::default();
        let h = 0.5 * self.thick;
        if self.material == Material::GlassTempered {
            self.dice.each(&self.poly, |s, cell| {
                let k = mix64(s.x.to_bits() ^ s.y.to_bits().rotate_left(17));
                let f = |b: u32| ((k >> b) & 0xff) as f64 / 255.0 - 0.5;
                // Each die has slipped and tipped a little, so every one catches the light its own way.
                let tip = DVec2::new(f(0), f(8)) * 0.10;
                let lift = f(16) * 0.05 * self.thick;
                let z = |p: DVec2, top: f64| top + lift + tip.dot(p - s);
                let gap = 0.985;
                let q: Vec<DVec2> = cell.iter().map(|p| s + (*p - s) * gap - self.centre).collect();
                let c = self.centre;
                let mut face = |top: f64, up: bool| {
                    let ids: Vec<u32> = q.iter().map(|p| out.vert(p.extend(z(*p + c, top)), Layer::Face, 1.0)).collect();
                    for i in 1..ids.len() - 1 {
                        out.tri.push(if up { [ids[0], ids[i], ids[i + 1]] } else { [ids[0], ids[i + 1], ids[i]] });
                    }
                };
                face(h, true);
                face(-h, false);
                for i in 0..q.len() {
                    let (a, b) = (q[i], q[(i + 1) % q.len()]);
                    let v = [a.extend(z(a + c, -h)), b.extend(z(b + c, -h)), b.extend(z(b + c, h)), a.extend(z(a + c, h))].map(|p| out.vert(p, Layer::GlassEdge, 1.0));
                    out.tri.push([v[0], v[1], v[2]]);
                    out.tri.push([v[0], v[2], v[3]]);
                }
            });
            return out.finish();
        }
        let rim = self.rim();
        let n = rim.len() as u32;
        // Cracks run through the thickness at a slant, which is why they glint.
        let slant = |p: DVec2, z: f64| {
            let e = DVec2::new(noise2(self.dice.seed ^ 11, p / 0.07), noise2(self.dice.seed ^ 13, p / 0.07));
            e * (0.55 * z) + self.cone(p) * m::pow(0.5 + 0.5 * z * self.dice.way / h, 1.6)
        };
        let ring = |z: f64, k: f64, layer: Layer, out: &mut Mesh| {
            let first = out.pos.len() as u32;
            for p in &rim {
                let crushed = if layer == Layer::Face { 1.0 } else { m::smooth(0.034, 0.016, (*p - self.dice.origin).length()) };
                out.vert((*p + slant(*p, z) - self.centre - (*p - self.centre).normalize_or_zero() * k).extend(z), layer, crushed);
            }
            first
        };
        for (z, up) in [(h, true), (-h, false)] {
            let r = ring(z, 0.2e-3, Layer::Face, &mut out);
            let c = out.vert(DVec3::new(0.0, 0.0, z), Layer::Face, 1.0);
            for i in 0..n {
                let (a, b) = (r + i, r + (i + 1) % n);
                out.tri.push(if up { [a, b, c] } else { [b, a, c] });
            }
        }
        let mut prev = ring(h, 0.2e-3, Layer::GlassEdge, &mut out);
        for (z, k) in [(0.7 * h, 0.0), (-0.2 * h, 0.35e-3), (-h, 0.2e-3)] {
            let id = ring(z, k, Layer::GlassEdge, &mut out);
            for i in 0..n {
                let j = (i + 1) % n;
                out.tri.push([prev + i, id + i, id + j]);
                out.tri.push([prev + i, id + j, prev + j]);
            }
            prev = id;
        }
        out.finish()
    }

    /// The outline of an annealed shard with the slight wander of a real crack, chipped where the bullet went by. Both
    /// sides of a crack get the same curve, because it depends only on where the crack is.
    pub fn rim(&self) -> Vec<DVec2> {
        let mut out = Vec::with_capacity(self.poly.len() * 10);
        for i in 0..self.poly.len() {
            let (a, b) = (self.poly[i], self.poly[(i + 1) % self.poly.len()]);
            let len = (b - a).length();
            let mut t = 0.0;
            while t < len - 0.4e-3 {
                let p = a.lerp(b, t / len);
                let sway = DVec2::new(noise2(self.dice.seed, p / 0.045), noise2(self.dice.seed ^ 7, p / 0.045));
                out.push(p + sway * 0.0022 * m::smooth(0.0, 0.03, t.min(len - t)) + self.chip(p));
                t += (0.11 * (p - self.dice.origin).length()).clamp(1.1e-3, 0.02);
            }
        }
        out
    }

    /// How far the edge at a point is chipped away from the middle of the hole.
    fn chip(&self, p: DVec2) -> DVec2 {
        let d = p - self.dice.origin;
        let e = d.normalize_or_zero();
        let n = |k: f64, s: u32| noise2(self.dice.seed ^ s, e * k);
        e * (1.6e-3 * n(1.7, 17) + 1.6e-3 * n(4.5, 19) + 1.2e-3 * n(13.0, 23)) * m::smooth(0.05, 0.018, d.length())
    }

    /// How much wider the hole is on the side the bullet left by.
    fn cone(&self, p: DVec2) -> DVec2 {
        let d = p - self.dice.origin;
        let e = d.normalize_or_zero();
        let n = |k: f64, s: u32| noise2(self.dice.seed ^ s, e * k);
        e * self.thick * (1.0 + 0.7 * n(2.3, 29) + 0.35 * n(9.0, 31)).max(0.15) * m::smooth(0.04, 0.015, d.length())
    }

    /// What a hard landing leaves: at most two smaller shards and loose dice, with offsets in the
    /// shard's own frame. The number of rigid bodies stays bounded however often it is called.
    pub fn shatter(&self, energy: f64, rng: &mut Rng) -> Option<Broken> {
        let tempered = self.material == Material::GlassTempered;
        let need = if tempered { 0.02 + 0.4 * self.mass() } else { 0.08 + 9.0 * self.thick * self.thick * 1e3 + if self.thick > 0.0065 { 1.5 * self.mass() } else { 0.0 } };
        if energy < need || self.area < if tempered { 3.5e-4 } else { 6e-4 } {
            return None;
        }
        let mut long = DVec2::X;
        let mut reach = 0.0;
        for p in &self.poly {
            for q in &self.poly {
                if (*p - *q).length() > reach {
                    reach = (*p - *q).length();
                    long = (*p - *q) / reach;
                }
            }
        }
        let cut = |n: DVec2, d: f64, keep: &[DVec2]| (poly_clip(keep, n, d), poly_clip(keep, -n, -d));
        let turn = |a: f64| DVec2::new(m::cos(a), m::sin(a)).rotate(long);
        let mid = long.dot(self.centre) + reach * rng.range(-0.16, 0.16);
        let n = turn(rng.range(-0.5, 0.5));
        let at = self.centre + long * (mid - long.dot(self.centre));
        let (a, b) = cut(n, n.dot(at), &self.poly);
        let mut shards = Vec::new();
        let mut lost = 0.0;
        for half in [a, b] {
            if half.len() < 3 {
                continue;
            }
            // Corners crumble off tempered halves and become loose dice.
            let whole = poly_area(&half);
            let mut kept = half;
            if tempered {
                for _ in 0..2 {
                    let c = poly_centroid(&kept);
                    let e = rng.unit2();
                    let far = kept.iter().map(|p| e.dot(*p - c)).fold(0.0, f64::max);
                    kept = poly_clip(&kept, e, e.dot(c) + far * rng.range(0.25, 0.75));
                }
            }
            match Shard::new(kept, self.thick, self.material, self.dice) {
                Some(s) if s.area > 1.6e-4 => {
                    lost += whole - s.area;
                    shards.push(s);
                }
                _ => lost += whole,
            }
        }
        let die = if tempered { self.dice.pitch } else { 0.004 };
        let count = ((lost / (die * die)) as usize).min(14);
        let mut grains = Vec::with_capacity(count);
        for _ in 0..count {
            let e = rng.unit2() * reach * 0.4 * m::sqrt(rng.f());
            grains.push(Grain {
                kind: GrainKind::Crumb,
                material: self.material,
                pos: e.extend(0.0),
                vel: rng.unit3() * rng.range(0.2, 1.6),
                size: die * rng.range(0.7, 1.15),
                mass: lost * self.thick * DENSITY / count as f64,
                opacity: 1.0,
                heat: 0.0,
            });
        }
        Some(Broken { shards, grains })
    }
}

/// Offsets of the shards from the broken one are `shard.centre - original.centre`, in its frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    pub shards: Vec<Shard>,
    pub grains: Vec<Grain>,
}

#[derive(Clone, Debug, PartialEq)]
struct Node {
    /// Displacement from the unbroken pane, in pane axes.
    off: DVec3,
    vel: DVec3,
    /// When the crack front gets here.
    since: f64,
    standing: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Bond {
    a: u32,
    /// `FRAME` for a channel.
    b: u32,
    n: DVec2,
    len: f64,
    /// Between centres.
    span: f64,
    k: f64,
    damp: f64,
    hold: f64,
    slip: DVec2,
    broken: bool,
}
const FRAME: u32 = u32::MAX;

/// A crack to draw before and after its pieces move. The tip passes point i at `time[i]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub path: Vec<DVec2>,
    pub time: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub at: DVec2,
    pub time: f64,
    pub hole: f64,
    /// The side the bullet left by, as in `Dice::way`.
    pub way: f64,
}

/// A shard that has just come away, ready to become a rigid body.
#[derive(Clone, Debug, PartialEq)]
pub struct Freed {
    /// Index in `Pane::shards`.
    pub id: usize,
    pub shard: Shard,
    pub pos: DVec3,
    pub rot: DQuat,
    pub vel: DVec3,
    pub ang: DVec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shed {
    pub freed: Vec<Freed>,
    pub grains: Vec<Grain>,
    /// Pane area the crack front ran over during this call, m^2.
    pub crazed: f64,
}

/// Whole, breaking or in ruins: everything about one pane. Clones with the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub spec: PaneSpec,
    pub strikes: Vec<Strike>,
    /// Empty while the pane is whole.
    pub shards: Vec<Shard>,
    /// Cracks in annealed glass, including ones that stopped inside a shard.
    pub lines: Vec<Line>,
    pub time: f64,
    nodes: Vec<Node>,
    bonds: Vec<Bond>,
    seed: u32,
    rest: f64,
    quiet: u32,
    /// Time since a shard last came away.
    calm: f64,
}

impl Pane {
    pub fn new(spec: PaneSpec, seed: u32) -> Pane {
        Pane { spec, strikes: Vec::new(), shards: Vec::new(), lines: Vec::new(), time: 0.0, nodes: Vec::new(), bonds: Vec::new(), seed, rest: 0.0, quiet: 0, calm: 0.0 }
    }
    pub fn whole(&self) -> bool {
        self.shards.is_empty()
    }
    /// Nothing will change until the next strike.
    pub fn settled(&self) -> bool {
        self.whole() || (self.quiet > 900 && self.time - self.strikes.last().map_or(0.0, |s| s.time) > 0.01)
    }
    /// Tempered glass cracks once, from the first strike. In a window every strike cracks the shard it lands on.
    fn dice(&self) -> Dice {
        let from = if self.spec.tempered() { self.strikes.first() } else { self.strikes.last() };
        let (origin, way) = from.map_or((DVec2::ZERO, 1.0), |s| (s.at, s.way));
        Dice { seed: self.seed, pitch: self.spec.dice_size(), origin, squeeze: 0.55, reach: 0.09, way }
    }
    /// Radius the first crack front has reached.
    pub fn front(&self) -> f64 {
        self.strikes.first().map_or(0.0, |s| (self.time - s.time) * CRACK_SPEED)
    }
    /// When the first crack front reaches a point of a tempered pane. Its edge is slightly ragged.
    pub fn arrival(&self, p: DVec2) -> f64 {
        self.strikes.first().map_or(f64::INFINITY, |s| {
            let d = (p - s.at).length();
            s.time + d / CRACK_SPEED * (1.0 + 0.035 * noise2(self.seed ^ 5, p / 0.05) + 0.03 * noise2(self.seed ^ 6, p / 0.3))
        })
    }
    pub fn to_pane(&self, world: DVec3) -> DVec2 {
        self.spec.frame.to_local(world).truncate()
    }
    /// The shard still standing at a point, or None where the pane is open.
    pub fn standing_at(&self, p: DVec2) -> Option<usize> {
        self.shards.iter().zip(&self.nodes).position(|(s, n)| n.standing && within(&s.poly, p))
    }
    /// Is there glass here to hit?
    pub fn solid_at(&self, p: DVec2) -> bool {
        let h = self.spec.size * 0.5;
        if p.x.abs() > h.x || p.y.abs() > h.y || self.spec.corners.is_some_and(|c| !within(&c, p)) {
            return false;
        }
        self.strikes.iter().all(|s| (p - s.at).length() > s.hole) && (self.whole() || self.standing_at(p).is_some())
    }
    /// Strength for `Hit::sound`.
    pub fn soundness(&self) -> f64 {
        if self.whole() { 1.0 } else if self.spec.tempered() { 0.15 } else { 0.7 }
    }
    pub fn is_standing(&self, id: usize) -> bool {
        self.nodes[id].standing
    }
    /// World pose of a standing shard, which shifts slightly while the pane hangs.
    pub fn pose(&self, id: usize) -> (DVec3, DQuat) {
        let f = &self.spec.frame;
        (f.to_world(self.shards[id].centre.extend(0.0) + self.nodes[id].off), f.rot())
    }

    /// A bullet or a body part has broken the glass at `at`. `impulse` is what it gave the pane,
    /// in world axes. A pane that is already broken loses the shards it hits.
    pub fn strike(&mut self, at: DVec3, impulse: DVec3, hole: f64, energy: f64, rng: &mut Rng) -> Shed {
        let p = self.to_pane(at);
        let first = self.whole();
        let push = self.spec.frame.dir_to_local(impulse);
        self.strikes.push(Strike { at: p, time: self.time, hole, way: if push.z < 0.0 { -1.0 } else { 1.0 } });
        self.quiet = 0;
        self.calm = 0.0;
        let mut out = Shed::default();
        let tempered = self.spec.tempered();
        if first {
            let whole = self.spec.outline();
            let polys = if tempered { self.clumps(p, &whole, rng) } else { self.radials(p, &whole, energy, rng) };
            self.adopt(polys, p, rng);
        } else if !tempered {
            if let Some(i) = self.standing_at(p) {
                self.recrack(i, p, energy, rng);
            }
        }
        let reach = if tempered { 0.075 } else { 0.05 } + 1.5 * hole;
        let near: Vec<(usize, f64)> = (0..self.shards.len())
            .filter(|&i| self.nodes[i].standing)
            .map(|i| {
                let d = nearest(&self.shards[i].poly, p);
                (i, m::exp(-(d / reach) * (d / reach)))
            })
            .filter(|x| x.1 > 1e-3)
            .collect();
        let sum: f64 = near.iter().map(|&(i, w)| w * self.shards[i].mass()).sum();
        for &(i, w) in &near {
            self.nodes[i].vel += push * (0.6 * w / sum.max(0.02));
            if !first {
                self.nodes[i].since = self.nodes[i].since.min(self.time);
            }
        }
        // What the hole itself took goes straight through.
        for &(i, _) in &near {
            let s = &self.shards[i];
            let r = m::sqrt(s.area / m::PI);
            let taken = if tempered { (s.centre - p).length() < 0.03 + 1.5 * hole } else { nearest(&s.poly, p) < hole && r < 2.6 * hole.max(0.008) };
            if taken {
                let v = push.normalize_or(DVec3::Z) * (1.5 + push.length() * 6.0) * rng.range(0.6, 1.4) + rng.unit3() * 0.8;
                self.nodes[i].vel = v;
                self.free(i, &mut out, rng);
            }
        }
        for b in &mut self.bonds {
            let mid = self.shards[b.a as usize].centre;
            let d = (mid - p).length();
            b.hold *= 1.0 - 0.75 * m::exp(-(d / (2.0 * reach)) * (d / (2.0 * reach)));
        }
        out
    }

    /// Advance. Costs nothing while whole or settled.
    pub fn step(&mut self, dt: f64, rng: &mut Rng) -> Shed {
        let mut out = Shed::default();
        let before = self.front();
        self.time += dt;
        if self.settled() {
            return out;
        }
        // Once it has run past every edge there is nothing left to sweep.
        if before < 2.0 * self.spec.size.length() { out.crazed = self.swept(self.front()) - self.swept(before); }
        self.rest += dt;
        while self.rest >= H {
            self.rest -= H;
            self.relax(&mut out, rng);
        }
        out
    }

    /// Pane area inside a circle round the first strike.
    fn swept(&self, r: f64) -> f64 {
        let Some(s) = self.strikes.first() else { return 0.0 };
        let h = self.spec.size * 0.5;
        const RAYS: usize = 48;
        let mut a = 0.0;
        for i in 0..RAYS {
            let t = m::TAU * (i as f64 + 0.5) / RAYS as f64;
            let d = DVec2::new(m::cos(t), m::sin(t));
            let edge = match &self.spec.corners {
                Some(c) => reach_to(c, s.at, d),
                None => ((h.x * d.x.signum() - s.at.x) / d.x).min((h.y * d.y.signum() - s.at.y) / d.y),
            };
            let q = r.min(edge);
            a += 0.5 * q * q * m::TAU / RAYS as f64;
        }
        a
    }

    /// Convex Voronoi clumps on a jittered lattice, finer round the strike.
    fn clumps(&self, at: DVec2, whole: &[DVec2], rng: &mut Rng) -> Vec<Vec<DVec2>> {
        let pitch = self.spec.clump;
        let flat = Dice { seed: rng.u64() as u32, pitch, origin: at, squeeze: 0.0, reach: 1.0, way: 1.0 };
        let fine = Dice { squeeze: 0.5, reach: 2.6 * pitch, ..flat };
        let h = self.spec.size * 0.5;
        let (nx, ny) = ((h.x / pitch) as i32 + 4, (h.y / pitch / 0.92) as i32 + 4);
        let across = (2 * nx + 1) as usize;
        let sites: Vec<DVec2> = (-ny..=ny).flat_map(|j| (-nx..=nx).map(move |i| (i, j))).map(|(i, j)| fine.warp(flat.site(i, j))).collect();
        let inside = |s: DVec2| s.x.abs() < h.x && s.y.abs() < h.y && self.spec.corners.is_none_or(|c| within(&c, s));
        let mut out = Vec::new();
        for (k, s) in sites.iter().enumerate().filter(|x| inside(*x.1)) {
            let mut p = whole.to_vec();
            let (row, col) = ((k / across) as i32, (k % across) as i32);
            for r in 1..=3i32 {
                for (dj, di) in (-r..=r).flat_map(|dj| (-r..=r).map(move |di| (dj, di))).filter(|(a, b)| a.abs().max(b.abs()) == r) {
                    let (y, x) = (row + dj, col + di);
                    if y < 0 || x < 0 || x >= across as i32 || y > 2 * ny {
                        continue;
                    }
                    let o = sites[y as usize * across + x as usize];
                    if inside(o) {
                        let n = o - *s;
                        p = poly_clip(&p, n, n.dot((*s + o) * 0.5));
                    }
                }
            }
            out.push(p);
        }
        out
    }

    /// Radial cracks out to the frame, a few joined by rings, and more that stop short.
    fn radials(&mut self, at: DVec2, whole: &[DVec2], energy: f64, rng: &mut Rng) -> Vec<Vec<DVec2>> {
        let t0 = self.time;
        let force = m::smooth(5.0, 160.0, energy);
        let size = m::sqrt(poly_area(whole));
        let full = (5.5 + 4.0 * force + rng.range(-0.5, 1.5)) as usize;
        let turn = rng.f();
        let angles: Vec<f64> = (0..full).map(|i| m::TAU * (i as f64 + turn + rng.range(-0.27, 0.27)) / full as f64).collect();
        let dir = |a: f64| DVec2::new(m::cos(a), m::sin(a));
        let mut rings = Vec::new();
        let mut r = rng.range(0.010, 0.016);
        while r < 0.42 * size {
            rings.push(r);
            r *= rng.range(1.6, 2.5);
        }
        let mut polys = Vec::new();
        for i in 0..full {
            let (a, b) = (angles[i], angles[(i + 1) % full] + if i + 1 == full { m::TAU } else { 0.0 });
            let (da, db) = (dir(a), dir(b));
            let mut cell = poly_clip(&poly_clip(whole, da.perp() * -1.0, -da.perp().dot(at)), db.perp(), db.perp().dot(at));
            let half = 0.5 * (b - a);
            let reach = cell.iter().map(|p| (*p - at).length()).fold(0.0, f64::max);
            self.lines.push(self.line(at, at + da * reach_to(whole, at, da), t0));
            for (k, r) in rings.iter().enumerate() {
                // The hole is always chipped out. Rings close to it are common, far ones rare.
                if k > 0 && !rng.chance((0.95 - 0.22 * k as f64) * (0.65 + 0.35 * force)) {
                    continue;
                }
                let r = r * rng.range(0.85, 1.18);
                if r > 0.8 * reach {
                    break;
                }
                let n = dir(0.5 * (a + b) + rng.range(-0.22, 0.22));
                let d = n.dot(at) + r * m::cos(half * 0.7);
                let (inner, outer) = (poly_clip(&cell, n, d), poly_clip(&cell, -n, -d));
                if inner.len() >= 3 && outer.len() >= 3 {
                    let ends: Vec<DVec2> = inner.iter().copied().filter(|p| (n.dot(*p) - d).abs() < 1e-9).collect();
                    if let [p, q] = ends[..] {
                        self.lines.push(self.line(p, q, t0 + r / CRACK_SPEED + 1.2e-4 * rng.range(0.5, 1.5)));
                    }
                    self.split_wide(inner, at, rng, &mut polys, t0);
                    cell = outer;
                }
            }
            self.split_wide(cell, at, rng, &mut polys, t0);
        }
        let short = 5 + (9.0 * force) as usize;
        for _ in 0..short {
            let a = rng.f() * m::TAU;
            let len = (0.03 + 0.22 * rng.f() * rng.f() * size) * (0.4 + force);
            let end = at + dir(a) * len.min(reach_to(whole, at, dir(a)));
            self.lines.push(self.line(at, end, t0));
        }
        polys
    }

    /// Far from the hole a radial crack forks, which makes the long narrow daggers.
    fn split_wide(&mut self, cell: Vec<DVec2>, at: DVec2, rng: &mut Rng, out: &mut Vec<Vec<DVec2>>, t0: f64) {
        let c = poly_centroid(&cell);
        let far = (c - at).length();
        let e = (c - at).normalize_or(DVec2::X);
        let side = e.perp();
        let (lo, hi) = cell.iter().fold((0.0f64, 0.0f64), |s, p| (s.0.min(side.dot(*p - c)), s.1.max(side.dot(*p - c))));
        if hi - lo > 0.24 && far > 0.15 && rng.chance(0.75) {
            let lean = rng.range(-0.3, 0.3);
            let n = DVec2::new(m::cos(lean), m::sin(lean)).rotate(side);
            let d = n.dot(c) + (hi - lo) * rng.range(-0.16, 0.16);
            let (a, b) = (poly_clip(&cell, n, d), poly_clip(&cell, -n, -d));
            if a.len() >= 3 && b.len() >= 3 {
                let ends: Vec<DVec2> = a.iter().copied().filter(|p| (n.dot(*p) - d).abs() < 1e-9).collect();
                if let [p, q] = ends[..] {
                    let (p, q) = if (p - at).length() < (q - at).length() { (p, q) } else { (q, p) };
                    self.lines.push(self.line(p, q, t0 + (p - at).length() / CRACK_SPEED));
                }
                self.split_wide(a, at, rng, out, t0);
                self.split_wide(b, at, rng, out, t0);
                return;
            }
        }
        out.push(cell);
    }

    /// A crack along a straight cut, with the same wander the shard outlines have.
    fn line(&self, a: DVec2, b: DVec2, start: f64) -> Line {
        let len = (b - a).length();
        let steps = ((len / 0.02) as usize).clamp(2, 60);
        let mut l = Line { path: Vec::with_capacity(steps + 1), time: Vec::with_capacity(steps + 1) };
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let p = a.lerp(b, t);
            let sway = DVec2::new(noise2(self.seed, p / 0.045), noise2(self.seed ^ 7, p / 0.045));
            l.path.push(p + sway * 0.0022 * m::smooth(0.0, 0.03, (len * t).min(len * (1.0 - t))));
            l.time.push(start + t * len / CRACK_SPEED);
        }
        l
    }

    fn adopt(&mut self, polys: Vec<Vec<DVec2>>, at: DVec2, rng: &mut Rng) {
        let from = self.shards.len();
        let dice = self.dice();
        let stir = 0.4 * m::sqrt(2.0 * 0.02 * self.spec.stored_energy() / (self.spec.thick * DENSITY));
        for p in polys {
            if let Some(s) = Shard::new(p, self.spec.thick, self.spec.material, dice) {
                let far = nearest(&s.poly, at);
                self.nodes.push(Node {
                    off: DVec3::ZERO,
                    vel: DVec3::new(0.12 * rng.gauss(), 0.0, rng.gauss()) * stir,
                    // The far corner of a clump cracks last, and only then can it move on its own.
                    since: self.time + far / CRACK_SPEED + 1e-4,
                    standing: true,
                });
                self.shards.push(s);
            }
        }
        let size: Vec<f64> = self.shards.iter().map(|s| s.poly.iter().map(|p| (*p - s.centre).length()).fold(0.0, f64::max)).collect();
        for i in from..self.shards.len() {
            for j in 0..i {
                let near = size[i] + size[j] + 1e-6;
                if self.nodes[j].standing && (self.shards[i].centre - self.shards[j].centre).length_squared() < near * near {
                    self.join(i, j, rng);
                }
            }
            self.seat(i, rng);
        }
    }

    fn join(&mut self, i: usize, j: usize, rng: &mut Rng) {
        let (a, b) = (&self.shards[i], &self.shards[j]);
        let span = b.centre - a.centre;
        for k in 0..a.poly.len() {
            let (p, q) = (a.poly[k], a.poly[(k + 1) % a.poly.len()]);
            let e = (q - p).normalize_or_zero();
            let n = -e.perp();
            for l in 0..b.poly.len() {
                let (r, s) = (b.poly[l], b.poly[(l + 1) % b.poly.len()]);
                if n.dot(r - p).abs() > 1e-6 || n.dot(s - p).abs() > 1e-6 || e.dot(s - r) >= 0.0 {
                    continue;
                }
                let len = (q - p).length().min(e.dot(r - p)) - e.dot(s - p).max(0.0);
                if len > 1.5e-3 {
                    self.push_bond(i as u32, j as u32, n, len, span.length(), rng);
                    return;
                }
            }
        }
    }

    fn push_bond(&mut self, a: u32, b: u32, n: DVec2, len: f64, span: f64, rng: &mut Rng) {
        let light = if b == FRAME { self.shards[a as usize].mass() } else { self.shards[a as usize].mass().min(self.shards[b as usize].mass()) };
        let tempered = self.spec.tempered();
        let grip = match (tempered, b == FRAME) {
            (true, true) => 420.0,
            (true, false) => 95.0,
            (false, true) => 260.0,
            (false, false) => 12.0,
        };
        // Beads and interlock are no stronger round heavy plate, whose pieces weigh more and prise themselves out of them.
        let grip = if tempered { grip } else { grip * (0.0065 / self.spec.thick).min(1.0).powi(2) };
        let k = (0.11 * light / (H * H)).min(1.2e5);
        self.bonds.push(Bond { a, b, n, len, span, k, damp: 0.35 * m::sqrt(k * light), hold: grip * rng.range(0.35, 1.6), slip: DVec2::ZERO, broken: false });
    }

    fn seat(&mut self, i: usize, rng: &mut Rng) {
        for (e, (n, d)) in self.spec.edges().into_iter().enumerate() {
            if !self.spec.held[e] {
                continue;
            }
            let s = &self.shards[i];
            let touch: Vec<f64> = s.poly.iter().filter(|p| (n.dot(**p) - d).abs() < 1e-6).map(|p| n.perp().dot(*p)).collect();
            if touch.len() >= 2 {
                let (lo, hi) = touch.iter().fold((f64::MAX, f64::MIN), |r, x| (r.0.min(*x), r.1.max(*x)));
                let span = (d - n.dot(s.centre)).max(0.01);
                self.push_bond(i as u32, FRAME, n, hi - lo, span, rng);
            }
        }
    }

    /// A second hit on a cracked annealed pane cracks only the shard it lands on.
    fn recrack(&mut self, i: usize, at: DVec2, energy: f64, rng: &mut Rng) {
        let whole = self.shards[i].poly.clone();
        if self.shards[i].area < 4e-3 {
            return;
        }
        let polys = self.radials(at, &whole, energy * 0.6, rng);
        self.nodes[i].standing = false;
        self.shards[i].poly.clear();
        self.shards[i].area = 0.0;
        self.bonds.retain(|b| b.a != i as u32 && b.b != i as u32);
        self.adopt(polys, at, rng);
    }

    fn free(&mut self, i: usize, out: &mut Shed, rng: &mut Rng) {
        let n = &mut self.nodes[i];
        if !n.standing {
            return;
        }
        n.standing = false;
        let (vel, off) = (n.vel, n.off);
        let s = self.shards[i].clone();
        // It tips the way the neighbours that let go last were pulling it.
        let mut tip = DVec2::ZERO;
        let mut weight = 0.0;
        for b in &mut self.bonds {
            let other = if b.a == i as u32 { b.b } else if b.b == i as u32 { b.a } else { continue };
            let n = if b.a == i as u32 { b.n } else { -b.n };
            let v = if other == FRAME { 0.0 } else { self.nodes[other as usize].vel.z };
            tip += n * ((v - vel.z) / b.span);
            weight += 1.0;
            b.broken = true;
        }
        let tip = tip / f64::max(weight, 1.0) + rng.unit2() * 0.7;
        let f = self.spec.frame;
        let size = m::sqrt(s.area);
        if s.material == Material::GlassTempered {
            for _ in 0..rng.int(3, 7) {
                let e = rng.unit2() * size * 0.55;
                out.grains.push(Grain {
                    kind: GrainKind::Crumb,
                    material: s.material,
                    pos: f.to_world((s.centre + e).extend(0.0) + off),
                    vel: f.dir_to_world(vel * rng.range(0.6, 1.2) + rng.unit3() * rng.range(0.1, 0.9)),
                    size: s.dice.pitch * rng.range(0.7, 1.1),
                    mass: s.dice.pitch * s.dice.pitch * s.thick * DENSITY,
                    opacity: 1.0,
                    heat: 0.0,
                });
            }
        }
        out.freed.push(Freed {
            id: i,
            pos: f.to_world(s.centre.extend(0.0) + off),
            rot: f.rot(),
            vel: f.dir_to_world(vel),
            ang: f.dir_to_world(DVec3::new(tip.y, -tip.x, 0.4 * rng.gauss())),
            shard: s,
        });
    }

    /// One inner step of the hanging pane. Broken glass carries push between shards, and pull and
    /// slip only as far as the pieces interlock.
    fn relax(&mut self, out: &mut Shed, rng: &mut Rng) {
        if self.spec.film {
            self.quiet += 1;
            return;
        }
        let tempered = self.spec.tempered();
        let (t, thick) = (self.time, self.spec.thick);
        let fade = m::exp(-H / 0.26);
        let heavy = if tempered { 0.0 } else { m::smooth(0.0065, 0.0095, thick) };
        let mut force = vec![DVec3::ZERO; self.nodes.len()];
        for b in &mut self.bonds {
            let i = b.a as usize;
            let (na, nb) = (&self.nodes[i], if b.b == FRAME { None } else { Some(&self.nodes[b.b as usize]) });
            let live = na.standing && na.since <= t && nb.is_none_or(|n| n.since <= t);
            if !live || (b.broken && nb.is_none()) || nb.is_some_and(|n| !n.standing) {
                continue;
            }
            let (ob, vb) = nb.map_or((DVec3::ZERO, DVec3::ZERO), |n| (n.off, n.vel));
            let (d, v) = (ob - na.off, vb - na.vel);
            let gap = d.truncate().dot(b.n);
            let e = b.n.perp();
            let slide = DVec2::new(d.truncate().dot(e), d.z);
            // Out of plane by most of its thickness, a piece no longer meets its neighbour's edge.
            if d.z.abs() > 0.7 * thick {
                b.broken = true;
                continue;
            }
            let damp = b.damp;
            let closing = -v.truncate().dot(b.n);
            let gap = gap - if !tempered { 0.0 } else if nb.is_none() { SWELL * b.span - PLAY } else { SWELL * b.span };
            let mut f = DVec3::ZERO;
            let mut grip = if b.broken { 0.0 } else { b.hold * b.len };
            // As the interlock goes the pieces ride on a few points and roll, so little friction is left.
            // So do the long clean edges of heavy plate, which carry its weight from piece to piece.
            let worn = if tempered && nb.is_some() { (b.hold / 60.0).min(1.0) } else if tempered { 1.0 } else { 1.0 - heavy };
            let rub = 0.03 + 0.32 * worn;
            if gap < 0.0 {
                let push = (b.k * -gap + damp * closing).max(0.0);
                // The thrust runs from centre to centre, so a bowed pane is pushed further out.
                f -= b.n.extend(d.z / b.span) * push;
                grip += rub * push;
            } else if !b.broken {
                let pull = (0.5 * b.k * gap - 0.5 * damp * closing).clamp(0.0, grip);
                f += b.n.extend(0.0) * pull;
                if gap > if tempered { 1.6e-3 } else { 0.9e-3 } {
                    b.broken = true;
                }
            }
            let ks = 0.45 * b.k;
            let mut q = (slide - b.slip) * ks + DVec2::new(v.truncate().dot(e), v.z) * (0.5 * damp);
            // Worn joints hinge, so nothing but drag keeps the pane flat and its own thrust bows it.
            q.y = m::mix((v.z * 0.5 * damp).clamp(-6.0 * grip, 6.0 * grip), q.y, m::smooth(0.02, 0.5, worn));
            let size = q.length();
            if size > grip {
                q *= grip / size;
                b.slip = slide - q / ks;
                // Every slip wears the interlock away.
                b.hold *= 0.985;
            }
            f += (e * q.x).extend(q.y);
            force[i] += f;
            if b.b != FRAME {
                force[b.b as usize] -= f;
                if tempered && !b.broken {
                    b.hold *= fade;
                }
            }
        }
        let down = self.spec.frame.dir_to_local(DVec3::NEG_Y * 9.81);
        // What is left after the fall jams and stops trembling.
        let drag = m::mix(0.8, 120.0, m::smooth(0.4, 1.4, self.calm));
        let mut moving = false;
        let mut gone = Vec::new();
        for (i, n) in self.nodes.iter_mut().enumerate() {
            if !n.standing || n.since > t {
                moving |= n.standing && n.since > t;
                continue;
            }
            n.vel += (force[i] / self.shards[i].mass() + down) * H;
            n.vel *= 1.0 - drag * H;
            n.off += n.vel * H;
            moving |= n.vel.length_squared() > 2.5e-5;
            if n.off.z.abs() > if tempered { 0.09 } else { 0.9 * thick } || n.off.truncate().length() > 0.011 {
                gone.push(i);
            }
        }
        self.calm = if gone.is_empty() { self.calm + H } else { 0.0 };
        for i in gone {
            self.free(i, out, rng);
        }
        self.bonds.retain(|b| {
            let up = |i: u32| self.nodes[i as usize].standing;
            up(b.a) && (b.b == FRAME && !b.broken || b.b != FRAME && up(b.b))
        });
        self.quiet = if moving { 0 } else { self.quiet + 1 };
    }
}

/// Distance from a point to a convex outline, 0 inside.
fn nearest(poly: &[DVec2], p: DVec2) -> f64 {
    if poly.len() < 3 {
        return f64::INFINITY;
    }
    if within(poly, p) {
        return 0.0;
    }
    (0..poly.len())
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let e = b - a;
            let t = ((p - a).dot(e) / e.length_squared().max(1e-18)).clamp(0.0, 1.0);
            (a + e * t - p).length()
        })
        .fold(f64::INFINITY, f64::min)
}

/// Distance from a point inside a convex outline to its edge along `d`.
fn reach_to(poly: &[DVec2], p: DVec2, d: DVec2) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let n = -(b - a).perp();
        let along = n.dot(d);
        if along > 1e-12 {
            best = best.min(n.dot(a - p) / along);
        }
    }
    if best.is_finite() { best.max(0.0) } else { 0.0 }
}
