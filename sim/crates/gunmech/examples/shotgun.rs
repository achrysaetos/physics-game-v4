//! Fire and pump, and print what the parts did.
//! cargo run --release --example shotgun -- [what] [depth mm] [seconds back] [force N] [ms per line] [shells] [seed]
//! what: cycle, dry (nothing in the chamber), load (a shell through the port)
use glam::{DQuat, DVec3};
use gunmech::rig::{Hold, Pump, Rig, Stroke};
use gunmech::*;
use std::sync::Arc;

fn main() {
    let arg = |i: usize, d: f64| std::env::args().nth(i).map_or(d, |a| a.parse().unwrap());
    let what = std::env::args().nth(1).unwrap_or("cycle".into());
    let (depth, back, most, every, shells) = (arg(2, 106.0) * 1.0e-3, arg(3, 0.12), arg(4, 120.0), (arg(5, 5.0) * 6.0) as usize, arg(6, 4.0) as usize);
    let s = Arc::new(ShotgunSpec::new());
    let mut gun = Shotgun::new(s.clone(), arg(7, 1.0) as u64).with_shells(shells, arg(7, 1.0) as u64).with_hammer_cocked();
    if what == "cycle" {
        gun = gun.with_chambered(Round::live(0.3));
    }
    println!("mass {:.3} com {:.4}", gun.mass_props().mass, gun.mass_props().com);
    let mut rig = Rig::new(gun, Hold::SHOULDER);
    let mut pump = Pump::new(DVec3::new(0.0, -0.031, 0.2), most);
    rig.run(0.05, |r, _, _| pump.step(r));
    let load = what == "load";
    if load {
        let rot = DQuat::from_rotation_x(-0.28);
        let nose = DVec3::new(0.0, -0.052, -0.02);
        println!("taken {}", rig.gun.offer_round(Round::live(0.9), nose - rot * DVec3::Z * s.cartridge.length, rot, DVec3::Z * 0.2));
    }
    let stroke = Stroke { back, forward: back * 1.1, depth, ..Stroke::PRACTISED };
    let mut k = 0;
    rig.run(stroke.seconds() + 0.15, |r, o, t| {
        let (f, _) = r.gun.worked();
        if load {
            r.touch.magazine = r.gun.round_in_port().map_or(DVec3::ZERO, |(p, q, v)| {
                // The thumb follows the shell up and into the tube.
                let dir = if p.z > -0.075 { DVec3::Z } else { q * DVec3::Z };
                dir * (120.0 * (0.25 - v.dot(dir))).clamp(0.0, 40.0) + DVec3::Y * ((-0.036 - p.y).clamp(-0.01, 0.01) * 1500.0 - 8.0 * v.y)
            });
        } else {
            r.finger.want = if t < 0.06 { (t * 0.12).min(0.0060) } else { 0.0 };
            pump.want = Some(stroke.want(t - 0.05));
        }
        pump.step(r);
        if let Some(m) = &o.muzzle {
            println!("{:8.2} MUZZLE {:.1} m/s peak {:.1} MPa at exit {:.1} MPa, bore {:.2} ms", t * 1e3, m.vel.length(), m.peak_pressure * 1e-6, m.gas_pressure * 1e-6, m.barrel_time * 1e3);
        }
        for l in &o.rounds {
            println!("{:8.2} OUT {} v {:.2} spin {:.0}", t * 1e3, if l.what.spent { "hull" } else { "LIVE" }, l.vel, l.ang.length());
        }
        for e in r.gun.events().iter().filter(|e| e.energy > 1.0e-4) {
            println!("{:8.2}    {:20} {:7.4} J {:5.2} m/s  fore {:.1}", (t + e.dt) * 1e3, e.hit.name(), e.energy, e.speed, f * 1e3);
        }
        if k % every == 0 {
            let g = &r.gun;
            let flag = |on: bool, c: char| if on { c } else { '-' };
            let shells = g.rounds().skip(g.magazine_count().saturating_sub(1)).map(|(c, p, q)| {
                let a = q * DVec3::Z;
                format!("{}({:.1} {:.1} {:.1} {:.0}deg) ", if c.spent { "x" } else { "o" }, p.x * 1e3, p.y * 1e3, p.z * 1e3, a.y.atan2(a.z).to_degrees())
            });
            println!(
                "{:8.2} fore {:6.1} bolt {:6.1} block {:5.2} lift {:.3} hammer {:.3} pull {:6.1} tube {} {}{}{} | {}",
                t * 1e3, f * 1e3, g.bolt().0 * 1e3, g.block() * 1e3, g.lifter().0, g.hammer().0, r.touch.slide.map_or(0.0, |s| s.0.z), g.magazine_count(),
                flag(g.is_cocked(), 'C'), flag(g.is_locked(), 'L'), flag(g.in_battery(), 'B'), shells.collect::<String>()
            );
        }
        if k % every == 0 && std::env::var("TRACE").is_ok() {
            println!("         {}", r.gun.trace());
        }
        k += 1;
    });
    println!("chamber {:?} tube {}", rig.gun.chambered(), rig.gun.magazine_count());
}
