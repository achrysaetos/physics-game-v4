use crate::math::*;
use parry3d_f64::shape::SharedShape;

/// What a body is, for filters, views and events.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tag {
    Static,
    Prop(u32),
    Segment { person: u32, seg: u8 },
    Gun(u32),
    Round(u32),
    Magazine(u32),
    Shard(u32),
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
    /// Pose when it last started to look still.
    pub was: (V3, Q),
    pub group: u32,
    pub colliders: Vec<u32>,
    pub alive: bool,
    pub lin_damp: f64,
    pub ang_damp: f64,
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
    pub alive: bool,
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
}

/// Mass, centre and inertia of a set of shapes scaled to a total mass (density 1 weighting).
pub fn compound_mass(shapes: &[(SharedShape, Pose)], total: f64) -> (f64, V3, M3) {
    let mut m = 0.0;
    let mut c = V3::ZERO;
    let mut parts = vec![];
    for (s, p) in shapes {
        let mp = s.mass_properties(1.0);
        let mi = if mp.inv_mass > 0.0 { 1.0 / mp.inv_mass } else { 0.0 };
        let com = p.transform_point(mp.local_com);
        let i = mp.reconstruct_inertia_matrix();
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
