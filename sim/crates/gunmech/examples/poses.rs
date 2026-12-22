//! cargo run --release --example poses -- <gun> <scene> <out.json> <ms per frame> : part and round poses of one scene.
//! Scenes: cycle (magazine half full), last (last round, locks open), limp (a hold that jams).
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use glam::{DQuat, DVec3};
use std::fmt::Write;
use std::sync::Arc;

fn pose(p: DVec3, q: DQuat) -> String {
    format!("[{:.7},{:.7},{:.7},{:.7},{:.7},{:.7},{:.7}]", p.x, p.y, p.z, q.x, q.y, q.z, q.w)
}

fn main() {
    let arg = |i: usize| std::env::args().nth(i).unwrap();
    assert_eq!(arg(1), "pistol");
    let step: f64 = arg(4).parse().unwrap();
    let every = (step * 6.0).round().max(1.0) as usize;
    let spec = Arc::new(Spec::pistol());
    let (n, hold, ms) = match arg(2).as_str() {
        "cycle" => (8, Hold::FIRM, 62.0),
        "last" => (0, Hold::FIRM, 62.0),
        "limp" => (8, Hold::LIMP, 90.0),
        s => panic!("no scene {s}"),
    };
    let gun = Pistol::new(spec.clone(), 7).with_magazine(Magazine::loaded(&spec, n, 3)).with_chambered(Round::live(0.3)).with_hammer_cocked();
    let mut rig = Rig::new(gun, hold);
    rig.finger.want = 0.0;
    rig.run(0.05, |_, _, _| {});
    let mut t0 = None;
    let mut frames = String::new();
    let mut gone: Vec<(DVec3, DQuat, DVec3, DVec3, Round)> = Vec::new();
    let mut k = 0;
    rig.run(0.2, |r, o, t| {
        r.finger.want = (0.006 + t * 0.35).min(0.0135);
        for l in &o.rounds {
            gone.push((r.pos + r.rot * l.pos, r.rot * l.rot, r.rot * l.vel, r.rot * l.ang, l.what));
        }
        for g in &mut gone {
            g.2 += r.gravity * DT;
            g.0 += g.2 * DT;
            g.1 = (DQuat::from_scaled_axis(g.3 * DT) * g.1).normalize();
        }
        if t0.is_none() && r.gun.hammer().0 < 0.80 {
            t0 = Some(t);
        }
        let Some(t0) = t0 else { return };
        if t - t0 > ms * 1e-3 {
            return;
        }
        if k % every == 0 {
            if !frames.is_empty() {
                frames.push(',');
            }
            write!(frames, "{{\"t\":{:.6},\"gun\":{},\"parts\":{{", t - t0, pose(r.pos, r.rot)).unwrap();
            let mut first = true;
            for p in Part::ALL {
                if let Some((x, q)) = r.gun.part_pose(*p) {
                    write!(frames, "{}\"{}\":{}", if first { "" } else { "," }, p.name(), pose(x, q)).unwrap();
                    first = false;
                }
            }
            let [a, b] = r.gun.springs();
            write!(frames, "}},\"springs\":[{a:.5},{b:.5}],\"rounds\":[").unwrap();
            let back = r.rot.inverse();
            let held = r.gun.rounds().collect::<Vec<_>>();
            let out = gone.iter().map(|g| (g.4, back * (g.0 - r.pos), back * g.1));
            for (i, (c, x, q)) in held.into_iter().chain(out).enumerate() {
                write!(frames, "{}[{},{}]", if i == 0 { "" } else { "," }, c.spent as u8, pose(x, q)).unwrap();
            }
            write!(frames, "],\"bullet\":{},\"pressure\":{:.0}}}", r.gun.bullet().map_or("null".into(), |b| format!("[{:.6},{:.6},{:.6}]", b.x, b.y, b.z)), r.gun.pressure()).unwrap();
        }
        k += 1;
    });
    std::fs::write(arg(3), format!("{{\"frames\":[{frames}]}}")).unwrap();
}
