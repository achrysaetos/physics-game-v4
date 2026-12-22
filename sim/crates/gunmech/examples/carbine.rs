//! cargo run --release --example carbine -- [rounds] [seed] [hold 0 shoulder .. 1 loose] : fire a magazine and print what each shot did.
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;

fn main() {
    let arg = |i: usize, d: f64| std::env::args().nth(i).map_or(d, |a| a.parse().unwrap());
    let (count, seed, t) = (arg(1, 30.0) as usize, arg(2, 1.0) as u64, arg(3, 0.0));
    let watch = std::env::args().nth(4).map(|a| a.parse::<usize>().unwrap());
    let spec = Arc::new(CarbineSpec::new());
    let gun = Carbine::new(spec.clone(), seed).with_magazine(CarbineMagazine::loaded(&spec, count, seed)).with_chambered(Round::live(0.3)).with_hammer_cocked();
    println!("mass {:.3} com {:.3}", gun.mass_props().mass, gun.mass_props().com);
    let mut rig = Rig::new(gun, Hold::blend(Hold::SHOULDER, Hold::LIMP, t));
    rig.run(0.02, |_, _, _| {});
    let mut fired = 0;
    for shot in 0..count + 3 {
        let (mut v, mut peak, mut gas, mut port) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut cv, mut deep, mut bolt, mut rear, mut home) = (0.0f64, 0.0f64, 0.0f64, 0.0, 0.0);
        let (mut unlock, mut at_unlock, mut t0, mut pull) = (0.0, 0.0, -1.0, 0.0f64);
        let mut cases = String::new();
        let mut names: Vec<&str> = Vec::new();
        let start = std::time::Instant::now();
        rig.run(0.16, |r, o, t| {
            r.finger.want = if t < 0.07 { (0.0005 + t * 0.12).min(0.0046) } else { 0.0 };
            if t0 < 0.0 { pull = pull.max(r.finger.force); }
            if let Some(m) = &o.muzzle {
                (v, peak, t0) = (m.vel.length(), m.peak_pressure, t);
                fired += 1;
            }
            port = port.max(if t0 >= 0.0 { 0.0 } else { r.gun.pressure() });
            gas = gas.max(r.gun.gas_pressure());
            let (c, s) = r.gun.carrier();
            cv = cv.min(s);
            if c < deep { (deep, rear) = (c, t); }
            bolt = bolt.min(r.gun.bolt().0);
            if unlock == 0.0 && t0 > 0.0 && r.gun.bolt().1 > 0.36 { (unlock, at_unlock) = (t - t0, r.gun.pressure()); }
            if home == 0.0 && deep < -0.08 && c > -1.0e-3 { home = t - t0; }
            if watch == Some(shot) && (t - t0) > 0.0 && (t - t0) < 0.047 && ((t * 6000.0) as usize).is_multiple_of(3) {
                print!("{:.2} c {:.2} b {:.2}", (t - t0) * 1e3, c * 1e3, r.gun.bolt().0 * 1e3);
                for (c, p, q) in r.gun.rounds() { print!(" | {}{:.2} along {:.2}", if c.spent { "x" } else { "" }, p * 1e3, q * glam::DVec3::Z); }
                println!(" {}", r.gun.events().iter().map(|e| e.hit.name()).collect::<Vec<_>>().join(" "));
            }
            for l in &o.rounds {
                cases += &format!("{} [{:5.2} {:5.2} {:5.2}] spin {:4.0} at {:4.1}", if l.what.spent { "case" } else { "LIVE" }, l.vel.x, l.vel.y, l.vel.z, l.ang.length(), (t - t0) * 1e3);
            }
            if shot == 0 { for e in r.gun.events() { if !names.contains(&e.hit.name()) { names.push(e.hit.name()); } } }
        });
        let g = &rig.gun;
        println!("{shot:2} v {v:.0} peak {:.0} MPa gas {:.1} MPa pull {pull:.1} N carrier {cv:.2} m/s unlock {:.2} ms {:.1} MPa deep {:.1}/{:.1} rear {:.1} home {:.1} {cases} left {} {} {}{} {:.1} us",
            peak * 1e-6, gas * 1e-6, unlock * 1e3, at_unlock * 1e-6, deep * 1e3, bolt * 1e3, (rear - t0) * 1e3, home * 1e3, g.magazine_count(),
            if g.is_cocked() { "cocked" } else { "down" }, match g.chambered() { Some(r) if r.spent => "SPENT", Some(_) => "ready", None => "empty" },
            if g.locked_open() { " locked open" } else if !g.in_battery() { " OUT OF BATTERY" } else { "" }, start.elapsed().as_secs_f64() * 1e6 / 960.0);
        if shot == 0 { println!("   {}", names.join(" ")); }
        if g.locked_open() { break; }
        if g.chambered().is_none() || !g.in_battery() {
            for (c, p, q) in g.rounds().skip(g.magazine_count()) { println!("   {} at {:.1} along {:.2}", if c.spent { "case" } else { "round" }, p * 1e3, q * glam::DVec3::Z); }
            break;
        }
    }
    println!("fired {fired}");
}
