//! cargo run --release --example trace -- <hold 0 firm .. 1 limp> <rounds> <ms> <every> : what happens inside, as text.
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;

fn main() {
    let arg = |i: usize, d: f64| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let hold = Hold::blend(Hold::FIRM, Hold::LIMP, arg(1, 0.0));
    let rounds = arg(2, 5.0) as usize;
    let ms = arg(3, 80.0);
    let every = arg(4, 6.0) as usize;
    let spec = Arc::new(Spec::pistol());
    let gun = Pistol::new(spec.clone(), 7).with_magazine(Magazine::loaded(&spec, rounds, 3)).with_chambered(Round::live(0.3)).with_hammer_cocked();
    let mut rig = Rig::new(gun, hold);
    rig.run(0.05, |r, _, t| {
        for e in r.gun.events() {
            println!("settle {:.2} {} {:.4}", t * 1e3, e.hit.name(), e.energy);
        }
    });
    let p = rig.gun.mass_props();
    println!("asleep {} mass {:.3} com {:.1?}", rig.gun.is_asleep(), p.mass, p.com * 1e3);
    let mut k = 0;
    rig.run(ms * 1e-3, |r, o, t| {
        r.finger.want = (t * 0.35).min(0.0135);
        for e in r.gun.events() {
            println!("    {:8.3} ms  {:24} {:8.4} J {:7.2} m/s", (t + e.dt) * 1e3, e.hit.name(), e.energy, e.speed);
        }
        if let Some(m) = &o.muzzle {
            println!("    MUZZLE v {:.1} peak {:.0} MPa exit {:.0} MPa time {:.3} ms", m.vel.z, m.peak_pressure / 1e6, m.gas_pressure / 1e6, m.barrel_time * 1e3);
        }
        for l in &o.rounds {
            println!("    OUT spent {} pos {:.1?} vel {:.2?} ang {:.0?}", l.what.spent, l.pos * 1e3, l.vel, l.ang);
        }
        if k % every == 0 {
            let (s, v) = r.gun.slide();
            let b = r.gun.part_pose(Part::Barrel).unwrap().0;
            print!("{:6.2} s{:7.2} v{:6.2} b{:6.2} y{:6.2} h{:5.3} t{:5.3} F{:5.1} P{:4.0}", t * 1e3, s * 1e3, v, b.z * 1e3, b.y * 1e3, r.gun.hammer().0, r.gun.trigger_angle(), r.finger.force, r.gun.pressure() / 1e6);
            for (c, p, q) in r.gun.rounds().take(2) {
                print!(" |{} z{:6.2} y{:6.2} x{:5.2} t{:5.1}", c.spent as u8, p.z * 1e3, p.y * 1e3, p.x * 1e3, -2.0 * (q.x / q.w).atan().to_degrees());
            }
            println!(" |g {:5.2} pt {:5.2}", r.pos.z * 1e3, -2.0 * r.rot.x.to_degrees());
        }
        k += 1;
    });
}
