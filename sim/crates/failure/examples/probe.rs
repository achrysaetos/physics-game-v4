//! Prints what a bullet does along its way through tissue. For tuning.
use failure::{material::MUSCLE, penetrate::march, Bullet, Kind, Rng};
use glam::DVec3;
fn main() {
    for (kind, v) in [(Kind::Nine, 352.0), (Kind::FiveFiveSix, 900.0), (Kind::Buck, 380.0)] {
        for seed in 0..3 {
            let mut b = Bullet::fired(kind, DVec3::ZERO, DVec3::X * v, &mut Rng::new(seed));
            let mut next = 0.0;
            print!("{kind:?} yaw0 {:.1}:", b.yaw.to_degrees());
            let r = march(&mut b, &MUSCLE, 2.0, None, |s| {
                if s.depth >= next {
                    print!(" {:.0}cm {:.0}deg {:.0}m/s {:.0}N |", s.depth * 100.0, s.yaw.to_degrees(), s.speed, s.energy / s.dx);
                    next += 0.04;
                }
            });
            println!(" depth {:.1} cm shed {:.2} g at {:.1} cm deform {:.2}", r.depth * 100.0, r.shed * 1e3, r.shed_at * 100.0, b.deform);
        }
    }
}
