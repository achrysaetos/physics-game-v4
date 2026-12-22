//! Pictures of every failure, for judging by eye. `gallery <out dir> [name ...]`
mod render;
use failure::glass::{Freed, Pane, PaneSpec};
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
    sc.walls.push(Wall { frame: f, cut: g.cuts[0].outline.clone(), mat: s.mat, half: 0.6, tex: f });
    let s_back = r.scar.back.as_ref().and_then(|_| g.cuts.last()).map_or(vec![], |c| c.outline.clone());
    let back = r.scar.back.as_ref().map_or(Frame::on(DVec3::NEG_Z * s.thick, DVec3::NEG_Z, f.u), |b| b.0);
    sc.walls.push(Wall { frame: back, cut: s_back, mat: s.mat, half: 0.6, tex: f });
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

/// What a pane looks like `t` seconds after the shot, with whatever has fallen lying on the floor.
struct Break {
    pane: Pane,
    loose: Vec<(f64, Freed)>,
    grains: Vec<(f64, Grain)>,
}

fn smash(spec: PaneSpec, at: DVec3, seed: u64, energy: f64, until: f64) -> Break {
    smash_with(spec, at, seed, energy, until, 0.007, DVec3::new(0.1, 0.0, -0.9))
}

fn smash_with(spec: PaneSpec, at: DVec3, seed: u64, energy: f64, until: f64, hole: f64, push: DVec3) -> Break {
    let rng = &mut Rng::new(seed);
    let mut pane = Pane::new(spec, seed as u32);
    let mut b = Break { pane: pane.clone(), loose: Vec::new(), grains: Vec::new() };
    let mut shed = pane.strike(at, push, hole, energy, rng);
    while pane.time < until {
        let t = pane.time;
        b.loose.extend(shed.freed.drain(..).map(|f| (t, f)));
        b.grains.extend(shed.grains.drain(..).map(|f| (t, f)));
        shed = pane.step(1.0 / 6000.0, rng);
    }
    b.pane = pane;
    b
}

fn drop(p: DVec3, v: DVec3, age: f64, rest: f64) -> (DVec3, bool) {
    let fall = |t: f64| p + v * t + DVec3::NEG_Y * 4.905 * t * t;
    let q = fall(age);
    if q.y > rest {
        return (q, false);
    }
    let land = (v.y + (v.y * v.y + 19.62 * (p.y - rest).max(0.0)).sqrt()) / 9.81;
    let slide = v * (1.0 - (-(age - land).max(0.0) / 0.12).exp()) * 0.25;
    (DVec3::new(fall(land).x + slide.x, rest, fall(land).z + slide.z), true)
}

fn pane_scene(b: &Break) -> Scene {
    let mut sc = Scene::new();
    sc.street = true;
    sc.sun = DVec3::new(-0.5, 0.6, -0.62).normalize();
    let p = &b.pane;
    let (spec, now) = (p.spec, p.time);
    let glass = spec.material;
    let floor = Frame::on(DVec3::ZERO, DVec3::Y, DVec3::X);
    sc.walls.push(Wall { frame: floor, cut: vec![], mat: Material::Concrete, half: 3.0, tex: floor });
    let h = spec.size * 0.5;
    let bar = |sc: &mut Scene, c: DVec2, e: DVec2| sc.add_convex(&Convex::cuboid(DVec3::new(e.x, e.y, 0.02)), spec.frame.to_world(c.extend(0.0)), spec.frame.rot(), Material::Steel, Layer::Face, None);
    for s in [-1.0, 1.0] {
        bar(&mut sc, DVec2::new(s * (h.x + 0.008), 0.0), DVec2::new(0.02, h.y + 0.03));
        bar(&mut sc, DVec2::new(0.0, s * (h.y + 0.008)), DVec2::new(h.x + 0.03, 0.02));
    }
    let on = |c: DVec3, r: glam::DQuat| Frame { o: c, u: r * DVec3::X, v: r * DVec3::Y, n: r * DVec3::Z };
    let unbroken = p.front() < 3.0;
    if glass == Material::GlassAnnealed && unbroken {
    } else if unbroken {
        for s in p.shards.iter() {
            let mut m = s.mesh();
            let far: Vec<bool> = m.pos.iter().map(|q| p.arrival(DVec2::new(q[0] as f64, q[1] as f64) + s.centre) > now).collect();
            m.tri.retain(|t| !far[t[0] as usize] && m.layer[t[0] as usize] == Layer::GlassEdge as u8);
            sc.add_mesh(&m, &on(spec.frame.to_world(s.centre.extend(0.0)), spec.frame.rot()), glass);
        }
    } else {
        for i in (0..p.shards.len()).filter(|&i| p.is_standing(i)) {
            let (c, r) = p.pose(i);
            sc.add_mesh(&p.shards[i].mesh(), &on(c, r), glass);
        }
    }
    if unbroken {
        sc.add_convex(&Convex::cuboid(DVec3::new(h.x, h.y, 0.5 * spec.thick)), spec.frame.o, spec.frame.rot(), glass, Layer::Face, None);
    }
    let rng = &mut Rng::new(5);
    for (t0, f) in &b.loose {
        let age = now - t0;
        let (c, down) = drop(f.pos, f.vel, age, 0.006);
        let turn = glam::DQuat::from_scaled_axis(f.ang * age) * f.rot;
        if !down {
            sc.add_mesh(&f.shard.mesh(), &on(c, turn), glass);
            continue;
        }
        let flat = |rng: &mut Rng| glam::DQuat::from_axis_angle(DVec3::Y, rng.range(0.0, std::f64::consts::TAU)) * glam::DQuat::from_axis_angle(DVec3::X, -std::f64::consts::FRAC_PI_2 + rng.gauss() * 0.08);
        match f.shard.shatter(0.5 * f.shard.mass() * (f.vel.length_squared() + 19.6 * f.pos.y), rng) {
            Some(br) => {
                for s in &br.shards {
                    let off = DVec3::new(rng.gauss(), 0.0, rng.gauss()) * 0.05;
                    let q = flat(rng);
                    sc.add_mesh(&s.mesh(), &on(c + off + DVec3::Y * rng.f() * 0.02, q), glass);
                }
                for g in &br.grains {
                    let (q, _) = drop(c + DVec3::new(g.pos.x, 0.01, g.pos.y), g.vel, 1.0, 0.5 * g.size);
                    let turn = flat(rng);
                    sc.add_convex(&Convex::cuboid(DVec3::new(g.size, g.size * 0.8, spec.thick) * 0.5), q, turn, glass, Layer::GlassEdge, Some(Layer::Face));
                }
            }
            None => sc.add_mesh(&f.shard.mesh(), &on(c, flat(rng)), glass),
        }
    }
    for (t0, g) in &b.grains {
        let (c, _) = drop(g.pos, g.vel, now - t0, 0.5 * g.size);
        let turn = glam::DQuat::from_scaled_axis(g.vel * 9.0 * (now - t0));
        sc.add_convex(&Convex::cuboid(DVec3::new(g.size, g.size * 0.8, spec.thick) * 0.5), c, turn, glass, Layer::GlassEdge, Some(Layer::Face));
    }
    if glass == Material::GlassAnnealed && unbroken {
        for l in &p.lines {
            let shown = l.time.iter().take_while(|&&t| t <= now).count();
            let mut m = Mesh::default();
            for w in l.path[..shown].windows(2) {
                let side = (w[1] - w[0]).normalize_or_zero().perp() * 1.5e-3;
                let z = 0.5 * spec.thick;
                let q = [w[0].extend(-z), w[1].extend(-z), (w[1] + side).extend(z), (w[0] + side).extend(z)].map(|p| m.vert(p, Layer::GlassEdge, 1.0));
                m.tri.push([q[0], q[1], q[2]]);
                m.tri.push([q[0], q[2], q[3]]);
            }
            sc.add_mesh(&m.finish(), &spec.frame, glass);
        }
    }
    sc.build();
    sc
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
    let pane = |mat, w, h, t| PaneSpec::new(Frame::on(DVec3::new(0.0, 0.5 * h + 0.03, 0.0), DVec3::Z, DVec3::X), DVec2::new(w, h), t, mat);
    let view = |eye: DVec3, at: DVec3, wide| View { eye, at, up: DVec3::Y, wide };
    if want("tempered") {
        let spec = pane(GlassTempered, 2.0, 2.4, 0.010);
        let hit = DVec3::new(0.25, 1.45, 0.0);
        let front = view(DVec3::new(-0.7, 1.5, 4.2), DVec3::new(0.0, 1.15, 0.0), 2.9);
        let cells = [0.15e-3, 0.45e-3, 0.9e-3, 0.1, 0.70, 0.85, 1.0, 1.6].iter().map(|&t| render(&pane_scene(&smash(spec, hit, 1, 60.0, t)), &front, 420, 480, 8)).collect();
        sheet(cells, 4, &format!("{dir}/glass_tempered.png"));
    }
    if want("dice") {
        let spec = pane(GlassTempered, 2.0, 2.4, 0.010);
        let hit = DVec3::new(0.25, 1.45, 0.0);
        let hang = pane_scene(&smash(spec, hit, 1, 60.0, 0.1));
        let down = pane_scene(&smash(spec, hit, 1, 60.0, 1.6));
        let cells = vec![
            render(&hang, &view(DVec3::new(0.1, 1.5, 1.0), DVec3::new(0.25, 1.45, 0.0), 0.36), 760, 620, 14),
            render(&down, &view(DVec3::new(0.2, 0.8, 1.3), DVec3::new(0.1, 0.0, 0.05), 0.75), 760, 620, 14),
        ];
        sheet(cells, 2, &format!("{dir}/glass_dice.png"));
    }
    if want("clumps") {
        let front = view(DVec3::new(-0.7, 1.5, 4.2), DVec3::new(0.0, 1.15, 0.0), 2.9);
        // When half of each pane has come away, and a little later.
        let cells = [0.0, 0.14]
            .iter()
            .flat_map(|&late| [(0.06, 0.85), (0.085, 0.92), (0.13, 1.28)].map(|(clump, half)| (half + late, clump)))
            .map(|(t, clump)| render(&pane_scene(&smash(PaneSpec { clump, ..pane(GlassTempered, 2.0, 2.4, 0.010) }, DVec3::new(0.25, 1.45, 0.0), 1, 60.0, t)), &front, 420, 480, 8))
            .collect();
        sheet(cells, 3, &format!("{dir}/glass_clumps.png"));
    }
    if want("annealed") {
        let spec = pane(GlassAnnealed, 1.8, 2.2, 0.006);
        let front = view(DVec3::new(-0.7, 1.5, 4.2), DVec3::new(0.0, 1.05, 0.0), 2.7);
        let at = DVec3::new(-0.2, 1.3, 0.0);
        let mut cells: Vec<Image> = [0.1e-3, 0.3e-3, 0.8e-3].iter().map(|&t| render(&pane_scene(&smash(spec, at, 2, 60.0, t)), &front, 420, 480, 12)).collect();
        cells.push(render(&pane_scene(&smash(spec, at, 2, 60.0, 0.05)), &view(DVec3::new(-0.3, 1.45, 1.2), at, 0.42), 420, 480, 16));
        cells.extend([(4u64, 100.0), (5, 60.0)].iter().map(|&(s, e)| render(&pane_scene(&smash(spec, DVec3::new(0.2 * s as f64 - 0.9, 1.4, 0.0), s, e, 1.5)), &front, 420, 480, 12)));
        // A person falling against it.
        cells.extend([0.25, 1.5].iter().map(|&t| render(&pane_scene(&smash_with(spec, DVec3::new(0.1, 1.1, 0.0), 7, 400.0, t, 0.16, DVec3::new(0.0, 0.0, -14.0))), &front, 420, 480, 12)));
        sheet(cells, 4, &format!("{dir}/glass_annealed.png"));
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
