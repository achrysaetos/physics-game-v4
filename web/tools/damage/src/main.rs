//! `damage-fixture <out dir>` writes glass.json + glass.bin: one shattered pane, in the layout of `ShardDef`.
//! For real hits use `takes/breaks.mjs` with `tools/moment.mjs`.
use failure::glass::{Pane, PaneSpec, Shard};
use failure::*;
use glam::{DQuat, DVec2, DVec3};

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
    fn save(self, dir: &str, name: &str) {
        std::fs::write(format!("{dir}/{name}.json"), format!("[{}]", self.json.join(",\n"))).unwrap();
        std::fs::write(format!("{dir}/{name}.bin"), self.bin).unwrap();
    }
}

fn main() {
    let dir = std::env::args().nth(1).expect("out dir");
    std::fs::create_dir_all(&dir).unwrap();
    let v = DVec3::new;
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
