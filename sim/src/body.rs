use crate::math::*;
use parry3d_f64::shape::SharedShape;
use std::sync::Arc;

/// What a body is, for filters, views and events.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tag {
    Static,
    Prop(u32),
    Segment { person: u32, seg: u8 },
    Gun(u32),
    Round(u32),
    Magazine(u32),
}

/// Solver state, kept small and contiguous. A sleeping or static body has `im = 0` and `ii = 0`.
#[derive(Clone, Copy, Debug)]
pub struct Kin {
    pub x: V3,
    pub q: Q,
    pub v: V3,
    pub w: V3,
    pub im: f64,
    pub ii: M3,
    pub rot: M3,
    /// Extra force and torque applied every base step until cleared by the caller.
    pub f: V3,
    pub t: V3,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub m: f64,
    pub inertia: M3,
    pub inv_inertia: M3,
    /// Centre of mass in the authoring frame. The authoring origin is `x - q * com`.
    pub com: V3,
    pub tag: Tag,
    pub awake: bool,
    pub can_sleep: bool,
    pub still: f64,
    /// It took at least half a second to get here from the place before.
    pub slow: bool,
    /// Pose when it last started to look still.
    pub was: (V3, Q),
    pub group: u32,
    /// Small and loose: moved in longer steps than the rest, see `World::solve`.
    pub easy: bool,
    pub colliders: Vec<u32>,
    pub alive: bool,
    /// It is a bag of loose stuff.
    pub wrap: Option<failure::Wrap>,
    pub lin_damp: f64,
    pub ang_damp: f64,
}

impl Body {
    /// Where `r`, from the centre of mass in body axes, lies along the longest axis: -1 at one end, 1 at the other.
    /// The length is that of the box with the same mass and inertia.
    pub fn along(&self, r: V3) -> f64 {
        let i = v3(self.inertia.x_axis.x, self.inertia.y_axis.y, self.inertia.z_axis.z);
        let half = [i.y + i.z - i.x, i.z + i.x - i.y, i.x + i.y - i.z].map(|s| (1.5 * s.max(0.0) / self.m).sqrt());
        let k = (0..3).fold(0, |a, b| if half[b] > half[a] { b } else { a });
        (r[k] / half[k].max(1e-4)).clamp(-1.0, 1.0)
    }
}

/// A turned part lying about: cartridge, case, screw. Axis is the shape's local +Y.
/// `r0` is the radius at y = -h (case head), `r1` at y = +h (mouth).
#[derive(Clone, Copy, Debug)]
pub struct Round {
    pub r0: f64,
    pub r1: f64,
    pub h: f64,
}

#[derive(Clone)]
pub struct Collider {
    pub body: u32,
    pub shape: SharedShape,
    /// Pose in the body's centre-of-mass frame.
    pub local: Pose,
    pub mat: u16,
    /// Pairs collide when `a.layer & b.mask` and `b.layer & a.mask` are both non-zero.
    pub layer: u32,
    pub mask: u32,
    pub round: Option<Round>,
    pub half: Option<V3>,
    /// Vertices of a convex hull, for exact contact with flat faces.
    pub verts: Option<std::sync::Arc<Vec<V3>>>,
    /// Bounding box in the shape's own axes: centre and half size.
    pub bc: V3,
    pub bh: V3,
    /// Direction of the wood's fibres in the shape's own axes, zero when it has none.
    pub fibre: V3,
    /// Outward face planes of a hull, normal and offset, in the shape's own axes.
    pub planes: Option<std::sync::Arc<Vec<(V3, f64)>>>,
    /// Ground that is not a level box: a tilted slab of road, a kerb, the passage, 100 mm thick or more. Hulls rest on its faces as on a box's.
    pub slab: bool,
    /// How much harder than its material alone: bone close under the skin.
    pub firm: f64,
    /// Thin and alone, so that `rods` finds its contacts.
    pub rod: bool,
    /// Extra rolling drag as a length in metres, for a thread that has to climb over every grain of the floor.
    pub drag: f64,
    /// Something else answers for it when a bullet comes.
    pub ghost: bool,
    pub alive: bool,
}

impl Collider {
    /// Take on a shape, with all that is worked out from it.
    pub fn form(&mut self, shape: SharedShape) {
        self.half = shape.as_cuboid().map(|c| c.half_extents);
        self.verts = shape.as_convex_polyhedron().map(|c| Arc::new(c.points().to_vec()));
        self.planes = shape.as_convex_polyhedron().map(|c| Arc::new(c.faces().iter().map(|f| (f.normal, f.normal.dot(c.points()[c.vertices_adj_to_face()[f.first_vertex_or_edge as usize] as usize]))).collect::<Vec<_>>()));
        let bb = shape.compute_local_aabb();
        (self.bc, self.bh, self.shape) = (bb.center(), bb.half_extents(), shape);
    }

    /// Distance from the surface (negative inside) and the way out, for a point in the shape's own axes.
    /// Outside a corner the distance is an underestimate, which is all that near contacts need.
    pub fn surface(&self, p: V3) -> (f64, V3) {
        if let Some(h) = self.half {
            let d = p.abs() - h;
            let k = if d.x >= d.y && d.x >= d.z { 0 } else if d.y >= d.z { 1 } else { 2 };
            let mut n = V3::ZERO;
            n[k] = if p[k] < 0.0 { -1.0 } else { 1.0 };
            return (d[k], n);
        }
        if let Some(planes) = &self.planes {
            let mut best = (f64::NEG_INFINITY, V3::Y);
            for (n, o) in planes.iter() { let d = n.dot(p) - o; if d > best.0 { best = (d, *n); } }
            return best;
        }
        if let Some(c) = self.shape.as_cylinder() {
            let r = (p.x * p.x + p.z * p.z).sqrt();
            let (side, end) = (r - c.radius, p.y.abs() - c.half_height);
            return if side > end { (side, if r > 1e-9 { v3(p.x / r, 0.0, p.z / r) } else { V3::X }) } else { (end, if p.y < 0.0 { -V3::Y } else { V3::Y }) };
        }
        let q = self.shape.project_local_point(p, false);
        let d = p - q.point;
        let l = d.length();
        if l < 1e-9 { return (0.0, V3::Y); }
        if q.is_inside { (-l, -d / l) } else { (l, d / l) }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MassDef {
    pub m: f64,
    pub com: [f64; 3],
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Material {
    pub id: String,
    pub density: f64,
    pub mu: f64,
    pub rest: f64,
    pub hz: f64,
    /// Restitution of the head and of the mouth on concrete, for a round whose ends are not alike.
    #[serde(default)]
    pub ends: Option<[f64; 2]>,
}

/// Mass, centre and inertia of a set of shapes scaled to a total mass (density 1 weighting).
/// Volume, centroid and unit-density inertia about it. Plain arithmetic: parry's own goes through an
/// eigen-solve whose last bit differs between native and WebAssembly.
fn solid(s: &SharedShape) -> (f64, V3, M3) {
    if let Some(b) = s.as_cuboid() {
        let h = b.half_extents;
        let v = 8.0 * h.x * h.y * h.z;
        let q = h * h;
        return (v, V3::ZERO, M3::from_diagonal(v3(q.y + q.z, q.x + q.z, q.x + q.y) * (v / 3.0)));
    }
    if let Some(c) = s.as_cylinder() {
        let (r2, h) = (c.radius * c.radius, c.half_height);
        let v = 2.0 * PI * r2 * h;
        let side = v * (r2 / 4.0 + h * h / 3.0);
        return (v, V3::ZERO, M3::from_diagonal(v3(side, v * r2 / 2.0, side)));
    }
    if let Some(p) = s.as_convex_polyhedron() {
        let (pts, tris) = p.to_trimesh();
        let (mut v, mut c, mut q) = (0.0, V3::ZERO, M3::ZERO);
        for t in &tris {
            let [a, b, d] = t.map(|i| pts[i as usize]);
            let six = a.dot(b.cross(d));
            v += six / 6.0;
            c += (a + b + d) * (six / 24.0);
            let sum = a + b + d;
            q += (outer(a, a) + outer(b, b) + outer(d, d) + outer(sum, sum)) * (six / 120.0);
        }
        c /= v;
        q -= outer(c, c) * v;
        let tr = q.x_axis.x + q.y_axis.y + q.z_axis.z;
        return (v, c, M3::IDENTITY * tr - q);
    }
    let mp = s.mass_properties(1.0);
    (if mp.inv_mass > 0.0 { 1.0 / mp.inv_mass } else { 0.0 }, mp.local_com, mp.reconstruct_inertia_matrix())
}

pub fn compound_mass(shapes: &[(SharedShape, Pose)], total: f64) -> (f64, V3, M3) {
    let mut m = 0.0;
    let mut c = V3::ZERO;
    let mut parts = vec![];
    for (s, p) in shapes {
        let (mi, com, i) = solid(s);
        let com = p.transform_point(com);
        let r = M3::from_quat(p.rotation);
        parts.push((mi, com, r * i * r.transpose()));
        m += mi;
        c += com * mi;
    }
    if m <= 0.0 { return (total, V3::ZERO, M3::IDENTITY * total * 1e-4); }
    c /= m;
    let mut i = M3::ZERO;
    for (mi, com, ii) in parts {
        let d = com - c;
        i += ii + (M3::IDENTITY * d.length_squared() - outer(d, d)) * mi;
    }
    (total, c, i * (total / m))
}

pub fn outer(a: V3, b: V3) -> M3 {
    M3::from_cols(a * b.x, a * b.y, a * b.z)
}
