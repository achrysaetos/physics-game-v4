//! cargo run --release --example log -- <ms of finger ramp per 14 mm> <ms total> : events of one pull.
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;
fn main() {
    let arg = |i: usize, d: f64| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (ramp, total, cocked) = (arg(1, 60.0), arg(2, 90.0), arg(3, 1.0) > 0.0);
    let spec = Arc::new(Spec::pistol());
    let mut gun = Pistol::new(spec.clone(), 1).with_magazine(Magazine::loaded(&spec, 5, 1)).with_chambered(Round::live(0.3));
    if cocked {
        gun = gun.with_hammer_cocked();
    }
    let mut rig = Rig::new(gun, Hold::FIRM);
    rig.run(0.05, |_, _, _| {});
    let mut k = 0;
    rig.run(total * 1e-3, |r, _, t| {
        r.finger.want = (t * 1e3 / ramp * 0.0144).min(0.0144);
        for e in r.gun.events() {
            println!("{:8.3} {:22} {:8.4} J {:6.2}", (t + e.dt) * 1e3, e.hit.name(), e.energy, e.speed);
        }
        if k % 12 == 0 {
            println!("   {:6.1} trig {:5.3} F {:5.1} pad {:5.2} hammer {:5.3} pin {:6.2} {:?}", t * 1e3, r.gun.trigger_angle(), r.finger.force, r.pad_travel() * 1e3, r.gun.hammer().0, r.gun.part_pose(Part::FiringPin).unwrap().0.z * 1e3, r.gun.debug());
        }
        k += 1;
    });
}
