//! Loads the room written by the room builder (see docs/CONTRACTS.md) into a world.
use crate::body::*;
use crate::math::*;
use crate::world::*;
use parry3d_f64::shape::SharedShape;
use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct Room {
    #[serde(default)]
    pub solids: Vec<Solid>,
    #[serde(default)]
    pub panes: Vec<Pane>,
    #[serde(default)]
    pub props: Vec<Prop>,
    #[serde(default)]
    pub spawns: Option<Spawns>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Solid {
    pub id: String,
    pub mat: String,
    #[serde(default)]
    pub shape: String,
    #[serde(default)]
    pub size: Vec<f64>,
    #[serde(default)]
    pub pos: [f64; 3],
    #[serde(default = "unit")]
    pub quat: [f64; 4],
    #[serde(default)]
    pub points: Vec<[f64; 3]>,
    #[serde(default)]
    pub grain: Option<[f64; 3]>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Pane {
    pub id: String,
    pub mat: String,
    pub pos: [f64; 3],
    #[serde(default = "unit")]
    pub quat: [f64; 4],
    /// Across, up, thickness.
    pub size: [f64; 3],
    /// For a pane that is not a rectangle, see `PaneSpec`.
    #[serde(default)]
    pub corners: Option<[[f64; 2]; 4]>,
    #[serde(default)]
    pub film: bool,
    #[serde(default = "framed")]
    pub held: [bool; 4],
}

#[derive(Deserialize, Clone, Debug)]
pub struct Prop {
    pub id: String,
    pub mat: String,
    pub mass: f64,
    #[serde(default)]
    pub com: Option<Vec<f64>>,
    pub shapes: Vec<Shape>,
    pub pos: [f64; 3],
    #[serde(default = "unit")]
    pub quat: [f64; 4],
    /// An open cardboard box whose walls buckle and whose flaps bend. See `carton`.
    #[serde(default)]
    pub carton: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Shape {
    #[serde(rename = "box")]
    pub cuboid: Option<[f64; 3]>,
    pub cyl: Option<[f64; 2]>,
    /// Radius of a `cyl` at its lower end, where it is thicker towards the upper one. The radius in `cyl` is then the mean.
    pub tip: Option<f64>,
    /// Extra rolling drag, m. See `Collider::drag`.
    #[serde(default)]
    pub drag: f64,
    pub hull: Option<Vec<[f64; 3]>>,
    #[serde(default)]
    pub pos: [f64; 3],
    #[serde(default = "unit")]
    pub quat: [f64; 4],
    pub mat: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Spawn { pub pos: Vec<f64>, #[serde(default)] pub yaw: f64 }
#[derive(Deserialize, Clone, Debug)]
pub struct Spawns { pub shooter: Spawn, #[serde(default)] pub people: Vec<Spawn> }

/// A place beside the shop, as `web/areas/<id>/area.json` lays it out. docs/AREAS.md says what is in it.
#[derive(Deserialize, Clone, Debug)]
pub struct Area {
    pub id: String,
    /// Ids of solids, or how they begin, that this area stands in for.
    #[serde(default)]
    pub replaces: Vec<String>,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(flatten)]
    pub room: Room,
}

impl Room {
    /// One room of this one and an area beside it, as `join` in web/src/world/area.ts makes it for the game.
    pub fn join(mut self, a: Area) -> Room {
        self.solids.retain(|s| !a.replaces.iter().any(|r| s.id == *r || s.id.strip_prefix(r.as_str()).is_some_and(|x| x.starts_with('_'))));
        self.solids.extend(a.room.solids);
        self.panes.extend(a.room.panes);
        self.props.extend(a.room.props);
        self.spawns = a.room.spawns.or(self.spawns);
        self
    }

    /// The shop with these areas open and the ones they need, from the files of the repo. For tests and examples.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with(ids: &[&str]) -> Room {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
        let read = |p: &str| std::fs::read(format!("{root}{p}")).unwrap_or_else(|e| panic!("{p}: {e}"));
        let mut todo: Vec<String> = ids.iter().rev().filter(|i| !i.is_empty()).map(|i| i.to_string()).collect();
        let (mut had, mut room): (Vec<String>, Room) = (vec![], serde_json::from_slice(&read("spec/room.json")).expect("room.json"));
        while let Some(id) = todo.pop() {
            if had.contains(&id) { continue; }
            let a: Area = serde_json::from_slice(&read(&format!("web/areas/{id}/area.json"))).expect("area.json");
            let first: Vec<String> = a.needs.iter().filter(|n| !had.contains(n)).cloned().collect();
            if !first.is_empty() { todo.push(id); todo.extend(first.into_iter().rev()); continue; }
            room = room.join(a);
            had.push(id);
        }
        room
    }
}

fn unit() -> [f64; 4] { [0.0, 0.0, 0.0, 1.0] }
fn framed() -> [bool; 4] { [true; 4] }
pub fn quat(q: [f64; 4]) -> Q { Q::from_xyzw(q[0], q[1], q[2], q[3]).normalize() }

/// Collider ids of what was placed, in file order, so ballistics and breakage can find them.
#[derive(Clone, Debug, Default)]
pub struct Placed { pub solids: Vec<u32>, pub panes: Vec<u32>, pub props: Vec<u32> }

/// A turned thing along Y with the thin end down.
fn taper(h: f64, r0: f64, r1: f64) -> SharedShape {
    let ring = |r: f64, y: f64| (0..12).map(move |k| { let (s, c) = libm::sincos(k as f64 * std::f64::consts::PI / 6.0); v3(r * c, y, r * s) });
    SharedShape::convex_hull(&ring(r0, -h).chain(ring(r1, h)).collect::<Vec<_>>()).unwrap()
}

pub fn load(w: &mut World, room: &Room) -> Placed {
    let mut out = Placed::default();
    for s in &room.solids {
        let m = w.mat(&s.mat);
        let shape = if s.points.len() >= 4 {
            SharedShape::convex_hull(&s.points.iter().map(|p| arr(*p)).collect::<Vec<_>>()).unwrap_or_else(|| panic!("solid {} has no hull", s.id))
        } else {
            assert!(s.size.len() == 3, "solid {} needs a size or points", s.id);
            SharedShape::cuboid(s.size[0] * 0.5, s.size[1] * 0.5, s.size[2] * 0.5)
        };
        let c = w.add_collider(0, shape, Pose::from_parts(arr(s.pos), quat(s.quat)), m, L_WORLD, u32::MAX);
        if let Some(g) = s.grain { w.colliders[c as usize].fibre = quat(s.quat).inverse() * arr(g); }
        out.solids.push(c);
    }
    let mut damage = std::mem::take(&mut w.damage);
    for (i, p) in room.panes.iter().enumerate() {
        let m = w.mat(&p.mat);
        let half = arr(p.size) * 0.5;
        let shape = match &p.corners {
            Some(c) => SharedShape::convex_hull(&c.iter().flat_map(|c| [-half.z, half.z].map(|z| V3::new(c[0], c[1], z))).collect::<Vec<_>>()).unwrap_or_else(|| panic!("pane {} is flat", p.id)),
            None => SharedShape::cuboid(half.x, half.y, half.z),
        };
        let c = w.add_collider(0, shape, Pose::from_parts(arr(p.pos), quat(p.quat)), m, L_WORLD, u32::MAX);
        damage.add_pane(w, i, c, p);
        out.panes.push(c);
    }
    w.damage = damage;
    for (i, p) in room.props.iter().enumerate() {
        let m = w.mat(&p.mat);
        let mut shapes = vec![];
        for s in &p.shapes {
            let sh = if let Some(b) = s.cuboid { SharedShape::cuboid(b[0], b[1], b[2]) }
                else if let (Some(c), Some(tip)) = (s.cyl, s.tip) { taper(c[1], tip, 2.0 * c[0] - tip) }
                else if let Some(c) = s.cyl { SharedShape::cylinder(c[1], c[0]) }
                else if let Some(h) = &s.hull { SharedShape::convex_hull(&h.iter().map(|p| arr(*p)).collect::<Vec<_>>()).unwrap_or_else(|| panic!("prop {} has a flat hull", p.id)) }
                else { continue };
            shapes.push((sh, Pose::from_parts(arr(s.pos), quat(s.quat))));
        }
        let b = w.add_prop(&shapes, p.mass, m, arr(p.pos), quat(p.quat), Tag::Prop(i as u32));
        // The room's list only says what a bag is full of.
        w.bodies[b as usize].wrap = if p.id.starts_with("cement_bag") { Some(failure::Wrap::Paper) } else if p.id.starts_with("rubble_bag") { Some(failure::Wrap::Film) } else { None };
        let cs = w.bodies[b as usize].colliders.clone();
        for (c, s) in cs.iter().zip(&p.shapes) {
            if let Some(n) = &s.mat { w.colliders[*c as usize].mat = w.mat(n); }
            let col = &mut w.colliders[*c as usize];
            col.drag = s.drag;
            col.rod = cs.len() == 1 && s.cyl.map_or(false, |c| c[1] > 4.0 * c[0]);
            if let (Some(c), Some(tip)) = (s.cyl, s.tip) { col.round = Some(Round { r0: tip, r1: 2.0 * c[0] - tip, h: c[1] }); }
        }
        if p.carton { let c = crate::carton::Carton::new(w, b, &p.shapes); w.cartons.push(c); }
        out.props.push(b);
    }
    w.out = crate::out::Out::of(w).map(std::sync::Arc::new);
    w.air.out = w.out.clone();
    out
}
