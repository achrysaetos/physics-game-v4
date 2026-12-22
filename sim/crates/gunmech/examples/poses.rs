//! cargo run --release --example poses -- <gun> <scene> <out.json> <ms per frame> : part and round poses of one scene.
//! Guns: pistol, carbine, shotgun. Scenes: cycle (magazine half full), last (last round, locks open), limp (a loose hold).
//! The shotgun is pumped after the shot, too short a way in `short`, and takes a shell through its port in `load`.
use gunmech::rig::{Hold, Pump, Rig, Stroke, Thumb};
use gunmech::*;
use glam::{DQuat, DVec3};
use std::fmt::Write;
use std::sync::Arc;

fn pose(p: DVec3, q: DQuat) -> String {
    format!("[{:.7},{:.7},{:.7},{:.7},{:.7},{:.7},{:.7}]", p.x, p.y, p.z, q.x, q.y, q.z, q.w)
}

fn main() {
    let arg = |i: usize| std::env::args().nth(i).unwrap();
    let step: f64 = arg(4).parse().unwrap();
    let every = (step * 6.0).round().max(1.0) as usize;
    let live = Round::live(0.3);
    let scene = arg(2);
    let last = scene == "last";
    let shells = Arc::new(ShotgunSpec::new());
    // The gun, how it is held, the time to show, how far the finger has gone at the start, how fast it moves, where it stops.
    let (gun, firm, ms, pull): (AnyGun, Hold, f64, (f64, f64, f64)) = match arg(1).as_str() {
        "pistol" => {
            let s = Arc::new(Spec::pistol());
            let g = Pistol::new(s.clone(), 7).with_magazine(Magazine::loaded(&s, if last { 0 } else { 8 }, 3)).with_chambered(live).with_hammer_cocked();
            (g.into(), Hold::FIRM, 62.0, (0.006, 0.35, 0.0135))
        }
        "carbine" => {
            let s = Arc::new(CarbineSpec::new());
            let g = Carbine::new(s.clone(), 7).with_magazine(CarbineMagazine::loaded(&s, if last { 0 } else { 15 }, 3)).with_chambered(live).with_hammer_cocked();
            (g.into(), Hold::SHOULDER, 80.0, (0.0005, 0.12, 0.0046))
        }
        "shotgun" => {
            let g = Shotgun::new(shells.clone(), 7).with_shells(if last { 0 } else { 3 }, 3).with_hammer_cocked();
            if scene == "load" { (g.into(), Hold::SHOULDER, 420.0, (0.0, 0.0, 0.0)) } else { (g.with_chambered(live).into(), Hold::SHOULDER, 420.0, (0.0005, 0.12, 0.006)) }
        }
        g => panic!("no gun {g}"),
    };
    let cocked = gun.hammer().0 - 0.05;
    let mut rig = Rig::new(gun, if scene == "limp" { Hold::LIMP } else { firm });
    rig.finger.want = 0.0;
    let mut pump = (rig.gun.kind() == 2).then(|| Pump::new(DVec3::new(0.0, -0.031, 0.2), 120.0));
    let stroke = Stroke { start: 0.05, depth: if scene == "short" { 0.076 } else { Stroke::PRACTISED.depth }, ..Stroke::PRACTISED };
    let thumb = Thumb::new(shells, 0.25, 60.0);
    rig.run(0.05, |r, _, _| if let Some(p) = &mut pump { p.step(r) });
    let mut t0 = None;
    if scene == "load" {
        let (at, rot) = thumb.start();
        rig.gun.offer_round(Round::live(0.9), at, rot, DVec3::Z * 0.2);
        t0 = Some(0.0);
    }
    let mut frames = String::new();
    let mut gone: Vec<(DVec3, DQuat, DVec3, DVec3, Round)> = Vec::new();
    let mut k = 0;
    rig.run(0.55, |r, o, t| {
        r.finger.want = (pull.0 + t * pull.1).min(pull.2);
        if let Some(p) = &mut pump {
            if scene == "load" {
                (r.touch.magazine, r.touch.tilt) = r.gun.round_in_port().map_or((DVec3::ZERO, 0.0), |c| thumb.push(&c));
            } else if let Some(t0) = t0 {
                p.want = Some(stroke.want(t - t0));
            }
            p.step(r);
        }
        for l in &o.rounds {
            gone.push((r.pos + r.rot * l.pos, r.rot * l.rot, r.rot * l.vel, r.rot * l.ang, l.what));
        }
        for g in &mut gone {
            g.2 += r.gravity * DT;
            g.0 += g.2 * DT;
            g.1 = (DQuat::from_scaled_axis(g.3 * DT) * g.1).normalize();
        }
        if t0.is_none() && r.gun.hammer().0 < cocked {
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
            for p in r.gun.parts() {
                if let Some((x, q)) = r.gun.part_pose(*p) {
                    write!(frames, "{}\"{}\":{}", if first { "" } else { "," }, p.name(), pose(x, q)).unwrap();
                    first = false;
                }
            }
            let springs = r.gun.springs().iter().map(|s| format!("{s:.5}")).collect::<Vec<_>>().join(",");
            write!(frames, "}},\"springs\":[{springs}],\"rounds\":[").unwrap();
            let back = r.rot.inverse();
            let held = r.gun.cartridges();
            let out = gone.iter().map(|g| (g.4, back * (g.0 - r.pos), back * g.1));
            for (i, (c, x, q)) in held.into_iter().chain(out).enumerate() {
                write!(frames, "{}[{},{}]", if i == 0 { "" } else { "," }, 2 * r.gun.kind() + c.spent as usize, pose(x, q)).unwrap();
            }
            write!(frames, "],\"bullet\":{},\"pressure\":{:.0}}}", r.gun.bullet().map_or("null".into(), |b| format!("[{:.6},{:.6},{:.6}]", b.x, b.y, b.z)), r.gun.pressure()).unwrap();
        }
        k += 1;
    });
    std::fs::write(arg(3), format!("{{\"frames\":[{frames}]}}")).unwrap();
}
