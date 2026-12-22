//! cargo run --release --example shotgun -- [what] [force N] [ms per line] : fire and pump, and print what the parts did.
//! what: cycle, dry, short:<mm>, load
use glam::{DQuat, DVec3};
use gunmech::rig::{Hold, Pump, Rig};
use gunmech::*;
use std::sync::Arc;

fn main() {
    let arg = |i: usize, d: &str| std::env::args().nth(i).unwrap_or(d.into());
    let what = arg(1, "cycle");
    let most: f64 = arg(2, "100").parse().unwrap();
    let every = (arg(3, "5").parse::<f64>().unwrap() * 6.0) as usize;
    let s = Arc::new(ShotgunSpec::new());
    let mut gun = Shotgun::new(s.clone(), 1).with_shells(arg(4, "4").parse().unwrap(), 1).with_hammer_cocked();
    if what != "dry" {
        gun = gun.with_chambered(Round::live(0.3));
    }
    println!("mass {:.3} com {:.4}", gun.mass_props().mass, gun.mass_props().com);
    let mut rig = Rig::new(gun, Hold::SHOULDER);
    let mut pump = Pump::new(DVec3::new(0.0, -0.031, 0.2), most);
    rig.run(0.05, |r, _, _| pump.step(r));
    let deep = what.strip_prefix("short:").map_or(0.105, |d| d.parse::<f64>().unwrap() * 1e-3);
    if what == "load" {
        let a = 0.28f64;
        let nose = DVec3::new(0.0, -0.052, -0.02);
        let rot = DQuat::from_rotation_x(-a);
        println!("taken {}", rig.gun.offer_round(Round::live(0.9), nose - rot * DVec3::Z * s.cartridge.length, rot, DVec3::Z * 0.2));
    }
    let mut k = 0;
    let (mut turned, mut home) = (0.0, 0.0);
    let mut fired = None;
    rig.run(0.6, |r, o, t| {
        let (f, _) = r.gun.worked();
        if what != "load" {
            r.finger.want = if t < 0.06 { (t * 0.12).min(0.0060) } else { 0.0 };
            if t > 0.12 && turned == 0.0 { pump.want = Some(-deep - 0.01); }
            if f < -(deep.min(0.0975)) && turned == 0.0 { turned = t; }
            if turned > 0.0 && t > turned + 0.03 { pump.want = Some(0.03); }
            if turned > 0.0 && home == 0.0 && f > -5.0e-4 { home = t; }
        } else if let Some((p, q, v)) = r.gun.round_in_port() {
            // The thumb follows the shell up and into the tube.
            let dir = if p.z > -0.075 { DVec3::Z } else { q * DVec3::Z };
            r.touch.magazine = dir * (120.0 * (0.25 - v.dot(dir))).clamp(0.0, 40.0) + DVec3::Y * ((-0.036 - p.y).clamp(-0.01, 0.01) * 1500.0 - 8.0 * v.y);
        } else { r.touch.magazine = DVec3::ZERO; }
        pump.step(r);
        if let Some(m) = &o.muzzle { fired = Some(t); println!("{:8.2} MUZZLE {:.1} m/s peak {:.1} MPa at exit {:.1} MPa, bore {:.2} ms", t * 1e3, m.vel.length(), m.peak_pressure * 1e-6, m.gas_pressure * 1e-6, m.barrel_time * 1e3); }
        for l in &o.rounds { println!("{:8.2} OUT {} v {:.2} spin {:.0}", t * 1e3, if l.what.spent { "hull" } else { "LIVE" }, l.vel, l.ang.length()); }
        for e in r.gun.events() {
            if e.energy > 1e-4 { println!("{:8.2}    {:20} {:7.4} J {:5.2} m/s  fore {:.1}", (t + e.dt) * 1e3, e.hit.name(), e.energy, e.speed, f * 1e3); }
        }
        if k % every == 0 && std::env::var("TRACE").is_ok() { println!("  {} F {:.1} pad {:.2}", r.gun.trace(), r.finger.force, r.pad_travel() * 1e3); }
        if k % every == 0 {
            let g = &r.gun;
            println!("{:8.2} fore {:6.1} bolt {:6.1} block {:5.2} lift {:.3} ham {:.3} pull {:6.1} n {} {}{}{} | {}", t * 1e3, f * 1e3, g.bolt().0 * 1e3, g.block() * 1e3, g.lifter().0, g.hammer().0,
                r.touch.slide.map_or(0.0, |s| s.0.z), g.magazine_count(), if g.is_cocked() { "C" } else { "-" }, if g.is_locked() { "L" } else { "-" }, if g.in_battery() { "B" } else { "-" },
                g.rounds().skip(g.magazine_count().saturating_sub(1)).map(|(c, p, q)| { let a = q * DVec3::Z; format!("{}({:.1} {:.1} {:.1} {:.0}deg) ", if c.spent { "x" } else { "o" }, p.x * 1e3, p.y * 1e3, p.z * 1e3, a.y.atan2(a.z).to_degrees()) }).collect::<String>());
        }
        k += 1;
    });
    println!("fired {fired:?} rear {turned:.3} home {home:.3} chamber {:?} tube {}", rig.gun.chambered(), rig.gun.magazine_count());
}
