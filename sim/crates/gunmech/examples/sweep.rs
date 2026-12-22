//! cargo run --release --example sweep -- [guns] [depths mm, comma] [seconds back, comma] : fire six and pump, count what went wrong.
use glam::DVec3;
use gunmech::rig::{Hold, Pump, Rig, Stroke};
use gunmech::*;
use std::sync::Arc;

fn state(g: &Shotgun) -> String {
    let ch = g.chambered().map_or("empty", |r| if r.spent { "HULL" } else { "live" });
    let lose: String = g.rounds().skip(g.magazine_count()).map(|(c, p, q)| { let a = q * DVec3::Z; format!("{}({:.0},{:.0},{:.0} {:.0}) ", if c.spent { "x" } else { "o" }, p.x*1e3, p.y * 1e3, p.z * 1e3, a.y.atan2(a.z).to_degrees()) }).collect();
    format!("chamber {ch} tube {} fore {:.0} {}{} [{lose}]", g.magazine_count(), g.forend().0 * 1e3, if g.is_cocked() { "cocked " } else { "" }, if g.is_locked() { "locked" } else { "OPEN" })
}

/// Shots before something went wrong, what it was, and the hulls' velocities.
fn string(s: &Arc<ShotgunSpec>, seed: u64, back: f64, depth: f64, shells: usize) -> (usize, Option<String>, Vec<DVec3>) {
    let gun = Shotgun::new(s.clone(), seed).with_shells(shells, seed).with_hammer_cocked().with_chambered(Round::live(0.3));
    let hold = match std::env::var("HOLD").as_deref() { Ok("relaxed") => Hold::RELAXED, _ => [Hold::SHOULDER, Hold::HIP][seed as usize % 2] };
    let mut rig = Rig::new(gun, hold);
    // GRAVITY=<muzzle up, degrees>,<canted to the right, degrees>
    let lean: Vec<f64> = std::env::var("GRAVITY").map_or(vec![0.0, 0.0], |v| v.split(',').map(|x| x.parse::<f64>().unwrap().to_radians()).collect());
    let (up, cant) = (lean[0], lean[1]);
    rig.gravity = DVec3::new(-cant.sin() * up.cos(), -cant.cos() * up.cos(), -up.sin()) * 9.81;
    let mut pump = Pump::new(DVec3::new(0.0, -0.031, 0.2), 140.0);
    rig.run(0.03, |r, _, _| pump.step(r));
    let mut v = Vec::new();
    // No two pumps are timed alike.
    let vary = |n: usize, k: f64| 1.0 + 0.12 * ((seed as f64 * 7.13 + n as f64 * 3.77) * k).sin();
    for n in 0..=shells {
        let stroke = Stroke { back: back * vary(n, 1.0), forward: back * 1.1 * vary(n, 1.7), dwell: 0.03 * vary(n, 2.3), depth, ..Stroke::PRACTISED };
        let (mut bang, mut out) = (false, 0);
        let mut path = String::new();
        let mut i = 0;
        rig.run(stroke.seconds() + 0.15, |r, o, t| {
            r.finger.want = if t < 0.06 { (t * 0.12).min(0.0060) } else { 0.0 };
            pump.want = Some(stroke.want(t - 0.05));
            pump.step(r);
            i += 1;
            let of = std::env::var("PATH_OF");
            if of.is_ok() && i % 6 == 0 && path.len() < 60000 {
                let g = &r.gun;
                let near = g.rounds().filter(|(_, p, _)| p.z < 0.03 && p.x > -0.05).map(|(c, p, q)| { let a = q * DVec3::Z; format!("{}{:.1} up {:.2} right {:.2}  ", if c.spent { "x" } else { "o" }, p * 1e3, a.y, -a.x) }).collect::<String>();
                let from: f64 = of.unwrap().parse().unwrap();
                if t > from {
                    path += &format!("\n        {:.0} fore {:.1} bolt {:.1} lift {:.3} latch {:.1?} {near}", t * 1e3, g.forend().0 * 1e3, g.bolt().0 * 1e3, g.lifter().0, g.latches().map(|x| x * 1e3));
                }
            }
            bang |= o.muzzle.is_some();
            for l in &o.rounds { out += 1; v.push(l.vel); }
        });
        let g = &rig.gun;
        let last = n == shells;
        if !bang || out != 1 || !g.is_locked() || g.chambered().is_none_or(|r| r.spent) != last || g.rounds().skip(g.magazine_count()).count() != !last as usize {
            return (n, Some(format!("seed {seed} shot {n} bang {bang} out {out} {}", state(g) + &path)), v);
        }
    }
    (shells + 1, None, v)
}

fn main() {
    let s = Arc::new(ShotgunSpec::new());
    let list = |i: usize, d: &str| -> Vec<f64> { std::env::args().nth(i).unwrap_or(d.into()).split(',').map(|x| x.parse().unwrap()).collect() };
    let guns = list(1, "8")[0] as u64;
    let show = std::env::var("SHOW").map_or(4, |n| n.parse().unwrap());
    for depth in list(2, "106") {
        for back in list(3, "0.07,0.12,0.25,0.5") {
            let all: Vec<_> = std::thread::scope(|t| {
                let jobs: Vec<_> = (0..4u64).map(|k| { let s = &s; t.spawn(move || (0..guns).filter(|g| g % 4 == k).map(|g| string(s, g + 1, back, depth * 1e-3, 5)).collect::<Vec<_>>()) }).collect();
                jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
            });
            let shots: usize = all.iter().map(|a| a.0 + a.1.is_some() as usize).sum();
            let bad = all.iter().filter(|a| a.1.is_some()).count();
            let v: Vec<DVec3> = all.iter().flat_map(|a| a.2.clone()).collect();
            let mean = v.iter().sum::<DVec3>() / v.len().max(1) as f64;
            println!("depth {depth} back {back}: {bad} failures in {shots} pumps, hulls out at {mean:.2}");
            for a in all.iter().filter_map(|a| a.1.as_ref()).take(show) { println!("    {a}"); }
        }
    }
}
