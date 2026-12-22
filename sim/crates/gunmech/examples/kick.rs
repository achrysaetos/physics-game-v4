use gunmech::rig::{Hold, Rig};
use gunmech::*;
use glam::DVec3;
use std::sync::Arc;
fn main() {
    let spec = Arc::new(Spec::pistol());
    for hold in [Hold::FIRM, Hold::FREE] {
        let gun = Pistol::new(spec.clone(), 7).with_magazine(Magazine::loaded(&spec, 5, 3)).with_chambered(Round::live(0.3)).with_hammer_cocked();
        let mut rig = Rig::new(gun, hold);
        rig.gravity = DVec3::ZERO;
        rig.finger.want = 0.0135;
        let (mut f, mut t, mut k) = (DVec3::ZERO, DVec3::ZERO, 0);
        rig.run(0.03, |r, o, at| {
            f += o.force * DT;
            t += o.torque * DT;
            if k % 12 == 0 {
                println!("{:5.1} F {:7.3} {:7.3} T {:7.4} | gun v {:6.3} {:6.3} w {:7.2} slide {:6.1} given {:.3}", at * 1e3, f.z, f.y, t.x, r.lin.z, r.lin.y, r.ang.x, r.gun.slide().0 * 1e3, r.given.z);
            }
            k += 1;
        });
        println!("{:?}", rig.gun.mass_props());
    }
}
