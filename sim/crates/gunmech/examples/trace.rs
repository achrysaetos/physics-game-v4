//! cargo run --release --example trace -- [ms from] [ms to] [every] [rounds] [skip] [seed] : how the carbine's parts move through one shot, after `skip` others.
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;

fn main() {
    let arg = |i: usize, d: f64| std::env::args().nth(i).map_or(d, |a| a.parse().unwrap());
    let (from, to, every, count) = (arg(1, 0.0), arg(2, 5.0), arg(3, 1.0) as usize, arg(4, 5.0) as usize);
    let seed = arg(6, 1.0) as u64;
    let spec = Arc::new(CarbineSpec::new());
    let gun = Carbine::new(spec.clone(), seed).with_magazine(CarbineMagazine::loaded(&spec, count, seed)).with_chambered(Round::live(0.3)).with_hammer_cocked();
    let mut rig = Rig::new(gun, Hold::SHOULDER);
    rig.run(0.02, |_, _, _| {});
    for _ in 0..arg(5, 0.0) as usize {
        rig.run(0.16, |r, _, t| r.finger.want = if t < 0.07 { (0.0005 + t * 0.12).min(0.0046) } else { 0.0 });
    }
    let (mut t0, mut k) = (None, 0);
    rig.run(0.2, |r, o, t| {
        r.finger.want = (0.0005 + t * 0.12).min(0.0046);
        if t0.is_none() && r.gun.hammer().0 < 0.69 { t0 = Some(t); }
        let Some(t0) = t0 else { return };
        let ms = (t - t0) * 1e3;
        if ms < from || ms > to { return; }
        for e in r.gun.events() { println!("      {:7.3} {} {:.4} J {:.2} m/s z {:.1}", ms + e.dt * 1e3, e.hit.name(), e.energy, e.speed, e.pos.z * 1e3); }
        for l in &o.rounds { println!("      OUT {} {:.2}", if l.what.spent { "case" } else { "live" }, l.vel); }
        if k % every == 0 {
            let g = &r.gun;
            let (c, cv) = g.carrier();
            let (b, turn) = g.bolt();
            print!("{ms:7.3} c {:7.2} {cv:6.2} b {:7.2} turn {turn:5.3} ham {:5.3} pin {:5.2} pist {:6.2} gas {:5.1} bore {:5.1} top {:?}", c * 1e3, b * 1e3, g.hammer().0,
                g.part_pose(Part::FiringPin).unwrap().0.z * 1e3, g.piston().0 * 1e3, g.gas_pressure() * 1e-6, g.pressure() * 1e-6, g.magazine_count());
            let n = g.rounds().count();
            for (c, p, q) in g.rounds().skip(n.saturating_sub(2)) {
                let a = q * glam::DVec3::Z;
                print!(" | {}{:5.1} {:5.1} {:6.1} up {:5.1} left {:5.1} dent {:.2}", if c.spent { "x" } else { "" }, p.x * 1e3, p.y * 1e3, p.z * 1e3, a.y.asin().to_degrees(), a.x.asin().to_degrees(), c.dent * 1e3);
            }
            println!(" {}", if g.extractor_holds() { "held" } else { "" });
        }
        k += 1;
    });
}
