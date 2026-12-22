use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;
fn main() {
    let spec = Arc::new(Spec::pistol());
    let gun = Pistol::new(spec.clone(), 1).with_magazine(Magazine::loaded(&spec, 5, 1)).with_chambered(Round::live(0.3)).with_hammer_cocked();
    let mut rig = Rig::new(gun, Hold::FIRM);
    let mut n = 0;
    rig.run(0.12, |r, _, t| {
        r.finger.want = 0.0144;
        for f in r.gun.flights() {
            n += 1;
            if n < 90 && (n < 20 || n % 5 == 0) {
                println!("{:7.3} s {:6.2} {f} {:?}", t * 1e3, r.gun.slide().0 * 1e3, r.gun.events().iter().map(|e| (e.hit.name(), (e.energy * 1e4).round() / 1e4)).filter(|e| e.0.starts_with("case") || e.0.starts_with("breech")).collect::<Vec<_>>());
            }
        }
    });
}
