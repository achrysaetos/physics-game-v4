//! `damage-fixture <out dir>` writes scars.json + scars.bin and glass.json + glass.bin: hits at fixed
//! places in the room and one shattered pane, in the layout of `ScarView` and `ShardDef`.
use failure::glass::{Pane, PaneSpec, Shard};
use failure::*;
use glam::{DQuat, DVec2, DVec3};
use std::fmt::Write as _;

#[derive(Default)]
struct Out {
    bin: Vec<u8>,
    json: Vec<String>,
}
impl Out {
    fn f32s(&mut self, v: impl IntoIterator<Item = f32>) -> String {
        let (at, mut n) = (self.bin.len(), 0);
        for x in v {
            self.bin.extend(x.to_le_bytes());
            n += 1;
        }
        format!("[{at},{n}]")
    }
    fn u32s(&mut self, v: impl IntoIterator<Item = u32>) -> String {
        let (at, mut n) = (self.bin.len(), 0);
        for x in v {
            self.bin.extend(x.to_le_bytes());
            n += 1;
        }
        format!("[{at},{n}]")
    }
    fn mesh(&mut self, m: &Mesh) -> String {
        let p = self.f32s(m.pos.iter().flatten().copied());
        let n = self.f32s(m.nrm.iter().flatten().copied());
        let l = self.f32s(m.layer.iter().map(|&x| x as f32));
        let a = self.f32s(m.amount.iter().copied());
        let t = self.u32s(m.tri.iter().flatten().copied());
        format!("\"positions\":{p},\"normals\":{n},\"layer\":{l},\"amount\":{a},\"index\":{t}")
    }
    fn save(self, dir: &str, name: &str) {
        std::fs::write(format!("{dir}/{name}.json"), format!("[{}]", self.json.join(",\n"))).unwrap();
        std::fs::write(format!("{dir}/{name}.bin"), self.bin).unwrap();
    }
}

struct Shot {
    at: DVec3,
    normal: DVec3,
    mat: Material,
    thick: f64,
    along: DVec3,
    dir: DVec3,
    speed: f64,
    cell: Option<Cell>,
}

fn frame(f: &Frame) -> [f32; 12] {
    let mut o = [0.0; 12];
    for (i, v) in [f.o, f.u, f.v, f.n].iter().enumerate() {
        for a in 0..3 {
            o[i * 3 + a] = v[a] as f32;
        }
    }
    o
}

fn main() {
    let dir = std::env::args().nth(1).expect("out dir");
    std::fs::create_dir_all(&dir).unwrap();
    let v = DVec3::new;
    let shot = |at, normal, mat, thick, along, dir: DVec3| Shot { at, normal, mat, thick, along, dir: dir.normalize(), speed: 350.0, cell: None };
    let mut shots = vec![
        shot(v(1.53975, 1.35, 1.62), DVec3::NEG_X, Material::Drywall, 0.0125, DVec3::Y, v(1.0, -0.02, 0.05)),
        shot(v(1.53975, 1.52, 1.68), DVec3::NEG_X, Material::Drywall, 0.0125, DVec3::Y, v(1.0, -0.1, 0.6)),
        shot(v(1.53975, 1.30, 2.0), DVec3::NEG_X, Material::Drywall, 0.0125, DVec3::Y, v(1.0, 0.03, 0.03)),
        shot(v(1.64775, 1.303, 2.003), DVec3::NEG_X, Material::Drywall, 0.0125, DVec3::Y, v(1.0, 0.03, 0.03)),
        shot(v(-1.4, 1.2, -0.9), DVec3::NEG_X, Material::Concrete, 0.4, DVec3::Y, v(1.0, -0.05, 0.1)),
        shot(v(6.0, 1.25, 1.0), DVec3::NEG_X, Material::Plaster, 0.018, DVec3::Y, v(1.0, -0.05, 0.1)),
        shot(v(-2.5, 1.31, -3.7685), DVec3::Z, Material::Brick, 0.215, DVec3::X, v(0.3, 0.0, -1.0)),
        shot(v(1.215, 0.86, -3.738), DVec3::Z, Material::Tile, 0.008, DVec3::X, v(0.3, 0.0, -1.0)),
        shot(v(1.6475, 1.2, 1.423), DVec3::X, Material::Pine, 0.095, DVec3::Y, v(-1.0, 0.0, 0.05)),
        shot(v(6.0044, 1.6, -2.9), DVec3::NEG_X, Material::Steel, 0.0012, DVec3::Y, v(1.0, 0.0, 0.1)),
        shot(v(6.0044, 1.72, -3.1), DVec3::NEG_X, Material::Steel, 0.0012, DVec3::Y, v(1.0, 0.0, 1.4)),
        shot(v(3.0, 0.0, 0.6), DVec3::Y, Material::Concrete, 0.15, DVec3::X, v(1.0, -0.2, 0.05)),
        shot(v(1.64775, 1.62, 2.3), DVec3::X, Material::Drywall, 0.0125, DVec3::Y, v(-1.0, 0.0, 0.1)),
    ];
    shots[7].cell = Some(Cell { centre: v(1.2, 0.856, -3.738), u: DVec3::X, v: DVec3::Y, size: DVec2::new(0.198, 0.098) });

    let mut out = Out::default();
    for (i, s) in shots.iter().enumerate() {
        let rng = &mut Rng::new(40 + i as u64);
        let b = Bullet::fired(Kind::Nine, s.at, s.dir * s.speed, rng);
        let mut h = Hit::new(s.at, s.normal, s.mat);
        h.grain = s.along;
        h.cell = s.cell;
        let slab = |o: DVec3, d: DVec3| {
            let (z, w) = ((o - s.at).dot(s.normal), d.dot(s.normal));
            let far = (-s.thick - z) / w;
            let near = -z / w;
            Some(if w < 0.0 { Exit { dist: far, normal: -s.normal } } else { Exit { dist: near, normal: s.normal } })
        };
        let r = hit(&b, &h, &slab, rng);
        let g = r.scar.geometry();
        let mesh = out.mesh(&g.mesh);
        let f = out.f32s(frame(&r.scar.frame));
        let cut = out.f32s(g.cut_front.iter().flat_map(|p| [p.x as f32, p.y as f32]));
        let mut j = format!("{{\"material\":{},\"body\":-1,\"frame\":{f},\"cut\":{cut},{mesh}", s.mat as u8);
        if let Some((bf, _)) = &r.scar.back {
            let bf = out.f32s(frame(bf));
            let bc = out.f32s(g.cut_back.iter().flat_map(|p| [p.x as f32, p.y as f32]));
            write!(j, ",\"back\":{{\"frame\":{bf},\"cut\":{bc}}}").unwrap();
        }
        println!("{:?}: {} vertices, {} triangles, cut {} + {}, {} pieces, {} grains, {:?}", s.mat, g.mesh.pos.len(), g.mesh.tri.len(), g.cut_front.len(), g.cut_back.len(), r.pieces.len(), r.grains.len(), r.outcome);
        out.json.push(j + "}");
    }
    out.save(&dir, "scars");

    let spec = PaneSpec::new(Frame { o: v(-3.0, 1.215, 2.73), u: DVec3::NEG_Z, v: DVec3::Y, n: DVec3::X }, DVec2::new(2.0, 2.4), 0.010, Material::GlassTempered);
    let rng = &mut Rng::new(9);
    let mut pane = Pane::new(spec, 9);
    let mut out = Out::default();
    let mut loose: Vec<(Shard, DVec3, DQuat, DVec3, DVec3, f64)> = Vec::new();
    let mut take = |s: failure::glass::Shed, t: f64| loose.extend(s.freed.into_iter().map(|f| (f.shard, f.pos, f.rot, f.vel, f.ang, t)));
    take(pane.strike(v(-3.005, 1.5, 2.5), v(1.2, 0.0, 0.0), 0.006, 60.0, rng), 0.0);
    let (dt, until) = (1.0 / 6000.0, std::env::args().nth(2).map_or(0.34, |s| s.parse().unwrap()));
    for i in 0..(until / dt) as usize {
        take(pane.step(dt, rng), i as f64 * dt);
    }
    println!("glass: {} shards, {} loose after {until} s", pane.shards.len(), loose.len());
    println!("dice pitch 10 mm {:.4}, 6 mm {:.4}", spec.dice_size(), PaneSpec { thick: 0.006, ..spec }.dice_size());
    let mut put = |s: &Shard, p: DVec3, q: DQuat| {
        let o = out.f32s(s.poly.iter().flat_map(|p| [p.x as f32, p.y as f32]));
        out.json.push(format!("{{\"material\":{},\"pose\":[{},{},{},{},{},{},{}],\"raft\":{{\"outline\":{o},\"centreU\":{},\"centreV\":{},\"thick\":{},\"pitch\":{},\"strikeU\":{},\"strikeV\":{},\"seed\":{}}}}}",
            s.material as u8, p.x, p.y, p.z, q.x, q.y, q.z, q.w, s.centre.x, s.centre.y, s.thick, s.dice.pitch, s.dice.origin.x, s.dice.origin.y, s.dice.seed));
    };
    for (s, p, q, vel, ang, t) in &loose {
        let a = (until - t).max(0.0);
        let mut at = *p + *vel * a + DVec3::NEG_Y * 4.905 * a * a;
        let mut turn = DQuat::from_scaled_axis(*ang * a) * *q;
        if at.y < 0.006 {
            at.y = 0.006;
            turn = DQuat::from_rotation_x(-std::f64::consts::FRAC_PI_2) * DQuat::from_rotation_z(ang.length() * 7.0);
        }
        put(s, at, turn);
    }
    for i in (0..pane.shards.len()).filter(|&i| pane.is_standing(i)) {
        let (p, q) = pane.pose(i);
        put(&pane.shards[i], p, q);
    }
    out.save(&dir, "glass");
}
