//! Pictures of every failure, for judging by eye. `gallery <out dir> [name ...]`
mod render;
use failure::*;
use glam::{DVec2, DVec3};
use render::*;

const CELL: usize = 380;

fn slab(thick: f64, half: f64) -> impl Fn(DVec3, DVec3) -> Option<Exit> {
    move |o, d| {
        let mut best = Exit { dist: f64::INFINITY, normal: DVec3::NEG_Z };
        for (lo, hi, axis) in [(-thick, 0.0, DVec3::Z), (-half, half, DVec3::Y), (-half, half, DVec3::X)] {
            let (p, v) = (o.dot(axis), d.dot(axis));
            let (t, n) = if v > 1e-12 { ((hi - p) / v, axis) } else if v < -1e-12 { ((lo - p) / v, -axis) } else { continue };
            if t < best.dist {
                best = Exit { dist: t, normal: n };
            }
        }
        Some(best)
    }
}

/// A wall in the plane z = 0 facing +z, struck at the origin.
#[derive(Clone, Copy)]
struct Shot {
    mat: Material,
    thick: f64,
    kind: Kind,
    speed: f64,
    beta: f64,
    seed: u64,
    yaw: f64,
}

impl Shot {
    fn fire(&self) -> Response {
        let rng = &mut Rng::new(self.seed);
        let a = self.beta.to_radians();
        let mut b = Bullet::fired(self.kind, DVec3::ZERO, DVec3::new(a.cos(), -0.12 * a.cos(), -a.sin()).normalize() * self.speed, rng);
        if self.yaw > 0.0 {
            b.yaw = self.yaw;
        }
        let mut h = Hit::new(DVec3::ZERO, DVec3::Z, self.mat);
        h.grain = DVec3::X;
        if self.mat == Material::Tile {
            h.cell = Some(Cell { centre: DVec3::new(0.018, -0.03, 0.0), u: DVec3::X, v: DVec3::Y, size: DVec2::splat(0.148) });
        }
        hit(&b, &h, &slab(self.thick, 0.6), rng)
    }
}

fn scene(s: &Shot, r: &Response) -> Scene {
    let g = r.scar.geometry();
    let mut sc = Scene::new();
    let f = r.scar.frame;
    sc.walls.push(Wall { frame: f, cut: g.cut_front, mat: s.mat, half: 0.6, tex: f });
    let back = r.scar.back.as_ref().map_or(Frame::on(DVec3::NEG_Z * s.thick, DVec3::NEG_Z, f.u), |b| b.0);
    sc.walls.push(Wall { frame: back, cut: g.cut_back, mat: s.mat, half: 0.6, tex: f });
    sc.add_mesh(&g.mesh, &f, s.mat);
    sc
}

fn look(back: Option<Frame>, wide: f64) -> View {
    let side = if back.is_some() { -1.0 } else { 1.0 };
    let at = back.map_or(DVec3::ZERO, |f| f.o);
    View { eye: at + DVec3::new(0.32, 0.12, side) * 0.5, at, up: DVec3::Y, wide }
}

fn sheet(cells: Vec<Image>, across: usize, path: &str) {
    let rows = cells.len().div_ceil(across);
    let (w, h) = (cells[0].w, cells[0].h);
    let mut out = Image::new(across * (w + 4) - 4, rows * (h + 4) - 4);
    for (i, c) in cells.iter().enumerate() {
        out.paste(c, (i % across) * (w + 4), (i / across) * (h + 4));
    }
    out.save(path);
}

fn faces(base: Shot, wide: f64, back_wide: f64) -> Vec<Image> {
    let mut out = Vec::new();
    for (i, back) in [(0, false), (1, false), (2, false), (3, false), (0, true), (1, true), (2, true), (3, true)] {
        let mut s = Shot { seed: base.seed + i, ..base };
        if i == 3 {
            s.beta = 38.0;
        }
        let r = s.fire();
        let mut sc = scene(&s, &r);
        if back {
            sc.sun.z = -sc.sun.z;
        }
        sc.build();
        let at = back.then(|| r.scar.back.as_ref().map_or(Frame::on(DVec3::NEG_Z * s.thick, DVec3::NEG_Z, DVec3::X), |b| b.0));
        out.push(render(&sc, &look(at, if back { back_wide } else { wide }), CELL, CELL, 10));
    }
    out
}

/// The same hit 0.3, 2, 8 and 25 ms later with everything it threw.
fn action(base: Shot, back: bool, wide: f64) -> Vec<Image> {
    let r = base.fire();
    [0.3e-3, 2.0e-3, 8.0e-3, 25e-3]
        .iter()
        .map(|&t| {
            let mut sc = scene(&base, &r);
            if back {
                sc.sun.z = -sc.sun.z;
            }
            let g = DVec3::NEG_Y * 9.81 * 0.5 * t * t;
            for p in &r.pieces {
                let turn = glam::DQuat::from_scaled_axis(p.ang * t);
                sc.add_convex(&p.shape, p.pos + p.vel * t + g, turn * p.rot, p.material, if matches!(p.material, Material::Pine | Material::Plywood) { Layer::SplitWood } else { Layer::Broken }, None);
            }
            for q in &r.grains {
                if q.kind == GrainKind::Dust {
                    let slow = 0.02;
                    let d = q.vel * slow * (1.0 - (-t / slow).exp());
                    let size = q.size * (0.35 + 1.8 * (1.0 - (-t / 0.01f64).exp()));
                    sc.puffs.push(Puff { c: q.pos + d, r: size, colour: dust(q.material), alpha: q.opacity * (0.35 * q.size / size).powf(0.6) });
                } else {
                    let c = Convex::cuboid(DVec3::new(if matches!(q.kind, GrainKind::Splinter | GrainKind::Fibre) { 1.0 } else { 0.5 }, if q.kind == GrainKind::Splinter { 0.12 } else { 0.5 }, 0.12f64.max(if q.kind == GrainKind::Crumb { 0.5 } else { 0.1 })) * q.size);
                    let rot = glam::DQuat::from_axis_angle(q.vel.normalize_or(DVec3::X), q.size * 9e4 + t * 300.0);
                    sc.add_convex(&c, q.pos + q.vel * t + g, rot, q.material, if matches!(q.material, Material::Pine | Material::Plywood) { Layer::SplitWood } else { Layer::Broken }, None);
                }
            }
            for b in r.fragments.iter().chain(&r.bullet) {
                let c = Convex::cuboid(DVec3::new(b.calibre, b.calibre, b.length) * 0.45);
                sc.add_convex(&c, b.pos + b.vel * t, glam::DQuat::from_rotation_arc(DVec3::Z, b.axis()), Material::Copper, Layer::Face, None);
            }
            sc.build();
            let side = if back { -1.0 } else { 1.0 };
            let at = DVec3::new(0.0, -0.02, side * wide * 0.38);
            sc.back_light = DVec3::splat(0.05);
            sc.walls.iter_mut().for_each(|w| w.half = 0.24);
            render(&sc, &View { eye: at + DVec3::new(1.2, 0.16, side * 0.42), at, up: DVec3::Y, wide }, CELL, CELL, 8)
        })
        .collect()
}

fn dust(m: Material) -> DVec3 {
    match m {
        Material::Brick => DVec3::new(0.75, 0.42, 0.30),
        Material::Pine | Material::Plywood => DVec3::new(0.75, 0.62, 0.42),
        Material::Lead => DVec3::splat(0.35),
        _ => DVec3::splat(0.85),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.first().cloned().unwrap_or("/tmp/failure".into());
    std::fs::create_dir_all(&dir).unwrap();
    let want = |n: &str| args.len() < 2 || args[1..].iter().any(|a| a == n);
    use Material::*;
    let nine = |mat, thick| Shot { mat, thick, kind: Kind::Nine, speed: 355.0, beta: 84.0, seed: 11, yaw: 0.0 };
    let list = [
        ("drywall", nine(Drywall, 12.5e-3), 0.055, 0.085),
        ("concrete", nine(Concrete, 0.4), 0.08, 0.10),
        ("concrete_thin", nine(Concrete, 0.018), 0.08, 0.12),
        ("brick", nine(Brick, 0.10), 0.11, 0.11),
        ("plaster", nine(Plaster, 0.015), 0.13, 0.13),
        ("tile", nine(Tile, 0.009), 0.20, 0.12),
        ("steel_1mm", nine(Steel, 1.0e-3), 0.06, 0.06),
        ("steel_3mm", nine(Steel, 3.0e-3), 0.06, 0.06),
        ("steel_10mm", nine(Steel, 10.0e-3), 0.06, 0.06),
        ("aluminium", nine(Aluminium, 2.0e-3), 0.05, 0.05),
        ("pine", nine(Pine, 0.045), 0.05, 0.10),
        ("plywood", nine(Plywood, 0.018), 0.05, 0.10),
        ("polymer", nine(Polymer, 2.5e-3), 0.05, 0.05),
        ("cardboard", nine(Cardboard, 4.0e-3), 0.05, 0.05),
        ("cloth", nine(Cloth, 0.8e-3), 0.030, 0.030),
        ("kevlar", nine(Kevlar, 6.0e-3), 0.05, 0.05),
        ("rubber", nine(Rubber, 8.0e-3), 0.04, 0.04),
        ("wool", nine(MineralWool, 0.09), 0.06, 0.06),
    ];
    for (name, shot, a, b) in list {
        if want(name) {
            sheet(faces(shot, a, b), 4, &format!("{dir}/{name}.png"));
        }
    }
    if want("action") {
        let mut cells = action(nine(Drywall, 12.5e-3), true, 0.36);
        cells.extend(action(nine(Concrete, 0.4), false, 0.30));
        cells.extend(action(nine(Pine, 0.045), true, 0.30));
        cells.extend(action(nine(Steel, 0.01), false, 0.24));
        sheet(cells, 4, &format!("{dir}/action.png"));
    }
    if want("ricochet") {
        let cells = [(Concrete, 0.4, 0.14), (Steel, 0.01, 0.10), (Drywall, 12.5e-3, 0.14), (Pine, 0.045, 0.10)]
            .iter()
            .flat_map(|&(m, t, w)| {
                [6.0, 6.0].iter().enumerate().map(move |(i, &beta)| {
                    let s = Shot { beta, seed: 40 + i as u64, ..nine(m, t) };
                    let r = s.fire();
                    let mut sc = scene(&s, &r);
                    sc.build();
                    render(&sc, &look(None, w), CELL, CELL, 10)
                })
            })
            .collect();
        sheet(cells, 4, &format!("{dir}/ricochet.png"));
    }
}
