use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;
fn main() {
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let ms: f64 = std::env::args().nth(2).unwrap().parse().unwrap();
    let every: usize = std::env::args().nth(3).unwrap().parse().unwrap();
    let spec = Arc::new(Spec::pistol());
    let gun = Pistol::new(spec.clone(), 7).with_magazine(Magazine::loaded(&spec, n, 3));
    let mut rig = Rig::new(gun, Hold::FIRM);
    let mut k = 0;
    rig.run(ms * 1e-3, |r, _, t| {
        if k % every == 0 {
            println!("{:.2} asleep {} foll {:.2?}", t * 1e3, r.gun.is_asleep(), r.gun.part_pose(Part::Follower).unwrap().0 * 1e3);
            for (_, p, q) in r.gun.rounds() {
                println!("   z {:7.3} y {:7.3} x {:6.3} t {:6.2}", p.z * 1e3, p.y * 1e3, p.x * 1e3, -2.0 * (q.x / q.w).atan().to_degrees());
            }
        }
        k += 1;
    });
}
