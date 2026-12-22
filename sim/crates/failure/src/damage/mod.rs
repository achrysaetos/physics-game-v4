//! What a hit leaves behind. A `Scar` is a compact, permanent description; `Scar::geometry`
//! rebuilds the same triangles from it whenever the renderer asks.
mod crater;
mod eject;
mod metal;
mod paper;
mod sack;
mod soft;
mod spall;
mod tile;
mod timber;

use crate::geom::{poly_contains, Convex, Frame, Layer, Mesh};
use crate::hit::{Cell, Context};
use crate::m;
use crate::material::{Family, Material};
use crate::rng::Rng;
use glam::{DQuat, DVec2, DVec3};

pub use metal::{Dish, Petals};
pub use paper::{Blown, Punched};
pub use soft::{Lip, Threads};
pub use crater::Spall;
pub use spall::Cone;
pub use tile::TileBreak;
pub use timber::{Splintered, Tuck};

/// Points round a closed outline, for every face but a crater, which takes as many as its size needs.
pub const N: usize = 60;

/// A loose solid that has just broken off. `shape` is centred on its centre of mass.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub material: Material,
    pub shape: Convex,
    pub pos: DVec3,
    pub rot: DQuat,
    pub vel: DVec3,
    pub ang: DVec3,
    pub mass: f64,
}

impl Piece {
    pub fn energy(&self) -> f64 {
        0.5 * self.mass * self.vel.length_squared() + 0.5 * self.ang.dot(self.spin_momentum())
    }
    /// Rough inertia: a solid ball of the same extent. Chips are too small for more to show.
    pub fn spin_momentum(&self) -> DVec3 {
        let r2 = self.shape.verts.iter().map(|v| v.length_squared()).fold(0.0, f64::max);
        self.ang * (0.25 * self.mass * r2)
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrainKind {
    /// Airborne powder. `size` is the radius of the puff it stands for.
    Dust = 0,
    /// A solid crumb that falls and stays.
    Crumb = 1,
    Splinter = 2,
    Spark = 3,
    Fibre = 4,
    /// Fine droplets from a body.
    Mist = 5,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub kind: GrainKind,
    pub material: Material,
    pub pos: DVec3,
    pub vel: DVec3,
    pub size: f64,
    pub mass: f64,
    /// Of dust: optical depth through the middle of the puff.
    pub opacity: f64,
    /// 0 cold to 1 glowing.
    pub heat: f64,
}

impl Grain {
    pub fn energy(&self) -> f64 {
        0.5 * self.mass * self.vel.length_squared()
    }
}

/// A crack in a face, as points in that face's `u`, `v`, widest at the first point.
#[derive(Clone, Debug, PartialEq)]
pub struct Crack {
    pub path: Vec<DVec2>,
    pub width: f64,
    /// 1 dies out at the end, 0 runs on into an edge.
    pub fade: f64,
}

/// One face of the scar. Every variant can stand alone or open into a bore.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    Spall(Spall),
    Tile(TileBreak),
    Cone(Cone),
    Punched(Punched),
    Blown(Blown),
    Dish(Dish),
    Petals(Petals),
    Tuck(Tuck),
    Splintered(Splintered),
    Threads(Threads),
    Lip(Lip),
}

impl Face {
    /// Points round a face that can have any number of them.
    fn points(&self) -> Option<usize> {
        match self {
            Face::Spall(f) => Some(f.points()),
            _ => None,
        }
    }
    fn build(&self, seed: u32, n: usize, hole: Option<&[DVec3]>, out: &mut Mesh) -> Vec<DVec2> {
        let mut rng = Rng::new(seed as u64);
        match self {
            Face::Spall(f) => f.build(seed, &mut rng, n, hole, out),
            Face::Tile(f) => f.build(seed, hole, out),
            Face::Cone(f) => f.build(seed, &mut rng, hole, out),
            Face::Punched(f) => f.build(&mut rng, hole, out),
            Face::Blown(f) => f.build(seed, &mut rng, hole, out),
            Face::Dish(f) => f.build(hole, out),
            Face::Petals(f) => f.build(&mut rng, hole, out),
            Face::Tuck(f) => f.build(&mut rng, hole, out),
            Face::Splintered(f) => f.build(&mut rng, hole, out),
            Face::Threads(f) => f.build(&mut rng, hole, out),
            Face::Lip(f) => f.build(&mut rng, hole, out),
        }
    }
    /// Depth below the face at which the bore starts.
    fn mouth(&self) -> f64 {
        match self {
            Face::Spall(f) => f.depth,
            Face::Tile(f) => f.thick,
            Face::Cone(f) => f.depth,
            Face::Punched(f) => f.dimple + 0.4e-3,
            Face::Blown(f) => f.depth,
            Face::Dish(f) => f.depth,
            Face::Petals(_) => 0.0,
            Face::Tuck(f) => f.depth,
            Face::Splintered(f) => f.depth * 0.5,
            Face::Threads(_) => 0.0,
            Face::Lip(_) => 0.3e-3,
        }
    }
}

/// The way through, an ellipse that grows from entry to exit when the bullet travels side-on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bore {
    /// Half axes at entry and at exit.
    pub entry: DVec2,
    pub exit: DVec2,
    /// Direction of the long axis, angle in the entry frame.
    pub turn: f64,
    /// Unevenness of the wall as a share of the radius.
    pub rough: f64,
    pub layer: Layer,
}

/// What shows inside a break at some depth. Below 24 it is a `Material`.
pub const BASE_COAT: u8 = 24;
pub const ADHESIVE: u8 = 25;
pub const CEMENT: u8 = 26;

/// How the broken inside looks, beyond its shape. The renderer draws everything finer than the mesh from it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Core {
    /// Radius of the broken part and of what the nose crushed, m.
    pub radius: f64,
    pub pit: f64,
    /// Lead left in the middle, 0 to 1.
    pub lead: f64,
    /// Powder thrown on the face round it, 0 to 1.
    pub powder: f64,
    /// Unevenness of the edge of the cut that is finer than the mesh, m.
    pub ragged: f64,
    /// What shows from the face down, each with the depth it ends at, m. At most four.
    pub strata: Vec<(u8, f64)>,
}

/// A free edge of the solid close to a hit: where the face ends, and which way the next one looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub normal: DVec3,
    /// From the point struck, m.
    pub dist: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scar {
    pub material: Material,
    pub seed: u32,
    /// Entry face. Origin is the point struck.
    pub frame: Frame,
    /// Direction the bullet was going.
    pub dir: DVec3,
    pub front: Face,
    /// The far face, when it was hurt.
    pub back: Option<(Frame, Face)>,
    /// Open from one face to the other. Light passes.
    pub bore: Option<Bore>,
    pub cracks: Vec<Crack>,
    pub core: Core,
    /// Where a crater runs out over the edge of the solid and takes the corner with it.
    pub edges: [Option<Edge>; 2],
    /// Largest distance from the origin that the scar changes, for culling and overlap tests.
    pub reach: f64,
}

/// What to take out of one flat face.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub frame: Frame,
    /// In the frame's u, v.
    pub outline: Vec<DVec2>,
    /// How far below the face the break goes, m. Faces hidden behind this one have to open too.
    pub deep: f64,
}

/// Triangles of a scar in entry-frame coordinates, and the outlines to remove from the flat faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    /// The entry face first.
    pub cuts: Vec<Cut>,
    /// The clear opening at the entry face. Empty when nothing shows through.
    pub open: Vec<DVec2>,
    pub mesh: Mesh,
}

fn ellipse(half: DVec2, turn: f64, i: usize, n: usize) -> DVec2 {
    let t = m::TAU * i as f64 / n as f64 - turn;
    let (c, s) = (m::cos(t), m::sin(t));
    let r = half.x * half.y / m::sqrt((half.y * c) * (half.y * c) + (half.x * s) * (half.x * s));
    spoke(i, n) * r
}

pub(crate) fn ang(i: usize) -> DVec2 {
    spoke(i, N)
}

pub(crate) fn spoke(i: usize, n: usize) -> DVec2 {
    let t = m::TAU * i as f64 / n as f64;
    DVec2::new(m::cos(t), m::sin(t))
}

impl Scar {
    pub fn geometry(&self) -> Geometry {
        let mut g = Geometry::default();
        let mut rng = Rng::new(self.seed as u64 ^ 0xb0_4e);
        let d = self.frame.dir_to_local(self.dir);
        // Sideways drift of the bore per metre of depth.
        let skew = DVec2::new(d.x, d.y) / (-d.z).max(0.15);
        let n = match (self.front.points(), self.back.as_ref().map(|b| b.1.points())) {
            (Some(a), None) => a,
            (Some(a), Some(Some(b))) => a.max(b),
            _ => N,
        };
        let rings = self.bore.map(|b| {
            let nz = crate::rng::RimNoise::new(&mut rng, 0.5);
            let wall = |half: DVec2, c: DVec2, z: f64, k: f64| -> Vec<DVec3> {
                (0..n).map(|i| (c + ellipse(half, b.turn, i, n) * (1.0 + b.rough * k * nz.at(m::TAU * i as f64 / n as f64 + k))).extend(-z)).collect()
            };
            let z0 = self.front.mouth();
            let first = wall(b.entry, skew * z0, z0, 1.0);
            let (z1, c1) = match &self.back {
                Some((f, face)) => {
                    let o = self.frame.to_local(f.o);
                    let z = (-o.z - face.mouth()).max(z0 + 1e-5);
                    (z, DVec2::new(o.x, o.y) - skew * face.mouth().min(-o.z))
                }
                None => (z0 + 1e-3, skew * z0),
            };
            // It is dark a calibre down, so there must be corners to say so.
            let wide = 2.6 * b.entry.max_element() / (z1 - z0);
            let between: &[f64] = if wide < 0.3 { &[wide, 0.5, 1.0 - wide] } else { &[0.5] };
            let mut walls = vec![first];
            walls.extend(between.iter().map(|&f| wall(b.entry.lerp(b.exit, f), (skew * z0).lerp(c1, f), m::mix(z0, z1, f), 1.0 + 1.2 * f)));
            walls.push(wall(b.exit, c1, z1, 2.2));
            (walls, b.layer)
        });
        let front = self.front.build(self.seed, n, rings.as_ref().map(|r| &r.0[0][..]), &mut g.mesh);
        for c in &self.cracks {
            // It starts at the lip of the crater, wherever that came out.
            let from = c.path.iter().rposition(|p| poly_contains(&front, *p));
            let mut path = c.path[from.unwrap_or(0)..].to_vec();
            if let (Some(_), true) = (from, path.len() > 1) {
                let (mut a, mut b) = (0.0, 1.0);
                for _ in 0..8 {
                    let t = 0.5 * (a + b);
                    if poly_contains(&front, path[0].lerp(path[1], t)) { a = t } else { b = t }
                }
                path[0] = path[0].lerp(path[1], b);
            }
            if path.len() > 1 {
                crack_ribbon(&path, c.width, c.fade, &mut g.mesh);
            }
        }
        if let Some((walls, layer)) = &rings {
            let ids: Vec<u32> = walls.iter().map(|w| g.mesh.ring(w, *layer, 1.0)).collect();
            ids.windows(2).for_each(|w| g.mesh.band(w[0], w[1], n as u32));
            g.open = walls[0].iter().map(|p| p.truncate()).collect();
        }
        let deep = |m: &Mesh| -m.pos.iter().map(|p| p[2]).fold(0.0, f32::min) as f64;
        g.cuts.push(Cut { frame: self.frame, outline: front, deep: if self.back.is_some() { 0.0 } else { deep(&g.mesh) } });
        for e in self.edges.iter().flatten() {
            if let Some(cut) = corner(&mut g.mesh, &self.frame, e) {
                g.cuts.push(cut);
            }
        }
        g.mesh.open_sky();
        if let Some((frame, face)) = &self.back {
            let hole = rings.as_ref().map(|r| (0..n).map(|i| frame.to_local(self.frame.to_world(r.0[r.0.len() - 1][(n - i) % n]))).collect::<Vec<_>>());
            let mut far = Mesh::default();
            let outline = face.build(self.seed ^ 0x5bd1_e995, n, hole.as_deref(), &mut far);
            far.open_sky();
            g.cuts.push(Cut { frame: *frame, outline, deep: 0.0 });
            let base = g.mesh.pos.len() as u32;
            for (i, p) in far.pos.iter().enumerate() {
                let q = self.frame.to_local(frame.to_world(DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64)));
                g.mesh.pos.push([q.x as f32, q.y as f32, q.z as f32]);
                g.mesh.layer.push(far.layer[i]);
                g.mesh.amount.push(far.amount[i]);
                let s = far.sky[i];
                let s = self.frame.dir_to_local(frame.dir_to_world(DVec3::new(s[0] as f64, s[1] as f64, s[2] as f64)));
                g.mesh.sky.push([s.x as f32, s.y as f32, s.z as f32]);
            }
            g.mesh.tri.extend(far.tri.iter().map(|t| t.map(|i| i + base)));
        }
        g.mesh = g.mesh.finish();
        g
    }
}

/// Cuts a crater off where the solid ends and works out what is missing from the face round the corner.
fn corner(mesh: &mut Mesh, f: &Frame, e: &Edge) -> Option<Cut> {
    let m = f.dir_to_local(e.normal);
    let (out, side) = (DVec2::new(m.x, m.y).normalize_or_zero(), DVec2::new(-m.y, m.x).normalize_or_zero());
    let seam = mesh.clip(out, e.dist);
    let mut curve: Vec<DVec2> = seam.iter().map(|&i| { let p = mesh.pos[i as usize]; DVec2::new(side.dot(DVec2::new(p[0] as f64, p[1] as f64)), p[2] as f64) }).collect();
    curve.sort_by(|a, b| a.x.total_cmp(&b.x));
    curve.dedup_by(|a, b| (a.x - b.x).abs() < 1e-6);
    let (a, b) = (curve.first()?.x, curve.last()?.x);
    // The seam comes up to the face at both ends; above it lies whatever bevel the edge was drawn with.
    curve.push(DVec2::new(b, 0.004));
    curve.push(DVec2::new(a, 0.004));
    let n = e.normal;
    let v = f.n;
    let frame = Frame { o: f.o + n * e.dist, u: v.cross(n), v, n };
    let k = f.dir_to_local(frame.u);
    let flip = k.x * side.x + k.y * side.y;
    let mut outline: Vec<DVec2> = curve.iter().map(|p| DVec2::new(p.x * flip, p.y)).collect();
    if crate::geom::poly_area(&outline) < 0.0 {
        outline.reverse();
    }
    Some(Cut { frame, outline, deep: 0.0 })
}

/// Cracks lie a hair above the face so they draw over it.
fn crack_ribbon(path: &[DVec2], width: f64, fade: f64, out: &mut Mesh) {
    let n = path.len();
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let d = path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)];
        let side = d.perp().normalize_or_zero();
        let t = 1.0 - fade * i as f64 / (n - 1).max(1) as f64;
        let w = side * (0.5 * width * m::sqrt(t));
        l.push(out.vert((path[i] + w).extend(4e-5), Layer::Crack, 0.3 + 0.7 * t));
        r.push(out.vert((path[i] - w).extend(4e-5), Layer::Crack, 0.3 + 0.7 * t));
    }
    out.ribbon(&l, &r);
}

/// A wandering crack from `from` along `dir`.
pub(crate) fn wander(from: DVec2, dir: DVec2, len: f64, jag: f64, rng: &mut Rng) -> Vec<DVec2> {
    let steps = 7 + (len / 0.012) as usize;
    let steps = steps.min(24);
    let (mut p, mut d) = (from, dir);
    let mut out = vec![p];
    for _ in 0..steps {
        let turn = jag * rng.gauss();
        d = DVec2::new(m::cos(turn), m::sin(turn)).rotate(d);
        d = (d * 0.8 + dir * 0.2).normalize();
        p += d * (len / steps as f64) * rng.range(0.6, 1.4);
        out.push(p);
    }
    out
}

pub(crate) struct Made {
    pub scar: Scar,
    pub pieces: Vec<Piece>,
    pub grains: Vec<Grain>,
}

/// Half axes of the hole the bullet punches, long when it arrives or leaves side-on.
fn print(b: &crate::bullet::Bullet, sin: f64) -> DVec2 {
    let r = 0.5 * b.calibre;
    let long = m::mix(r, 0.5 * b.length.max(b.calibre), m::sin(b.yaw).abs());
    DVec2::new((long / sin.max(0.35)).max(r), r)
}

pub(crate) fn fail(cx: &Context, rng: &mut Rng) -> Made {
    let seed = (rng.u64() >> 32) as u32;
    let d = cx.frame.dir_to_local(cx.dir);
    let entry = print(cx.before, cx.sin);
    let exit = print(cx.after, cx.sin);
    let lean = if entry.x > entry.y * 1.05 && cx.sin < 0.97 {
        DVec2::new(d.x, d.y)
    } else {
        let y = cx.frame.dir_to_local(cx.after.yaw_dir);
        DVec2::new(y.x, y.y)
    };
    let mut job = Job {
        cx,
        rng,
        made: Made {
            scar: Scar {
                material: cx.hit.material,
                seed,
                frame: cx.frame,
                dir: cx.dir,
                front: Face::Lip(Lip { radius: 0.0, lip: 0.0, stress: 0.0, slit: 0.0 }),
                back: None,
                bore: cx.exit.map(|_| Bore { entry, exit, turn: m::atan2(lean.y, lean.x), rough: 0.04, layer: Layer::Broken }),
                cracks: Vec::new(),
                core: Core { strata: vec![(cx.hit.material as u8, f64::INFINITY)], ..Core::default() },
                edges: [None; 2],
                reach: 0.0,
            },
            pieces: Vec::new(),
            grains: Vec::new(),
        },
        tangent: DVec2::new(d.x, d.y),
    };
    if let Some(wrap) = cx.hit.wrap {
        job.sack(wrap);
    } else {
        match cx.family {
            Family::Masonry => job.masonry(),
            Family::Tile => job.tile(),
            Family::Board => job.drywall(),
            Family::Card => job.card(),
            Family::Timber => job.timber(),
            Family::Metal => job.metal(),
            Family::Glass => job.glass(),
            Family::Polymer => job.polymer(),
            Family::Rubber => job.rubber(),
            Family::Weave => job.weave(),
            Family::Skin => job.skin(),
            Family::Wool => job.wool(),
        }
    }
    let mut made = job.made;
    eject::limit(&mut made, 0.45 * cx.lost);
    made
}

/// One hit being turned into damage.
pub(crate) struct Job<'a, 'b> {
    cx: &'a Context<'b>,
    rng: &'a mut Rng,
    made: Made,
    /// Bullet direction within the face, length cos of the incidence angle.
    tangent: DVec2,
}

impl Job<'_, '_> {
    fn through(&self) -> bool {
        self.cx.exit.is_some()
    }
    /// Stretch along the path for a slanting or skipping hit.
    fn stretch(&self) -> f64 {
        let s = (1.0 / self.cx.sin).min(4.5);
        if self.cx.skipped { s.max(1.5) } else { s.min(1.8) }
    }
    fn front(&mut self, f: Face, reach: f64) {
        self.made.scar.front = f;
        self.made.scar.reach = self.made.scar.reach.max(reach);
    }
    fn back(&mut self, f: Face, reach: f64) {
        if let Some(fr) = self.cx.exit.or(self.cx.back) {
            self.made.scar.back = Some((fr, f));
            self.made.scar.reach = self.made.scar.reach.max(reach + self.cx.path);
        }
    }
    fn cell(&self) -> Cell {
        self.cx.hit.cell.unwrap_or_else(|| {
            let f = &self.cx.frame;
            let v = (DVec3::Y - f.n * f.n.y).try_normalize().unwrap_or(f.v);
            let u = v.cross(f.n);
            let (a, b) = (f.o.dot(u), f.o.dot(v));
            let s = 0.2;
            let centre = f.o + u * ((m::floor(a / s) + 0.5) * s - a) + v * ((m::floor(b / s) + 0.5) * s - b);
            Cell { centre, u, v, size: DVec2::splat(s - 0.002) }
        })
    }
}
