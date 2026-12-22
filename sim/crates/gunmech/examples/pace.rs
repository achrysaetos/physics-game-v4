//! cargo run --release --example pace -- <gun 0..2> <rounds> <strings> [bits] : what a base step costs while the gun
//! cycles, and a number made from every part's place in every step, to tell whether a change moved anything.
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::time::Instant;

fn main() {
    let arg = |i: usize, d: usize| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (kind, rounds, strings) = (arg(1, 0), arg(2, 16), arg(3, 3));
    let hold = if kind == 0 { Hold::FIRM } else { Hold::SHOULDER };
    let (mut took, mut steps, mut fired, mut bits) = (0.0, 0u32, 0, 0xcbf2_9ce4_8422_2325u64);
    for seed in 0..strings as u64 {
        let mut rig = Rig::new(AnyGun::loaded(kind, rounds, seed), hold);
        rig.run(0.05, |_, _, _| {});
        for _ in 0..rounds + 1 {
            // The trigger comes back in 30 ms. What is timed is the 60 ms after the shot.
            let mut shot = None;
            for i in 0..if kind == 0 { 1800 } else { 1200 } {
                let t = i as f64 * DT;
                rig.finger.want = if t < 0.07 { (0.0005 + t * 0.3).min(0.013) } else { 0.0 };
                let start = Instant::now();
                let out = rig.step();
                if out.muzzle.is_some() {
                    shot = Some(i);
                    fired += 1;
                }
                if shot.is_some_and(|s| i < s + 360) {
                    took += start.elapsed().as_secs_f64();
                    steps += 1;
                }
                for p in rig.gun.parts().iter().filter_map(|&p| rig.gun.part_pose(p)).map(|p| p.0).chain(rig.gun.cartridges().iter().map(|c| c.1)) {
                    for x in p.to_array() {
                        bits = (bits ^ x.to_bits()).wrapping_mul(0x100_0000_01b3);
                    }
                }
            }
        }
    }
    println!("gun {kind}, {rounds} rounds: {fired} shots, {:.2} us per base step, motion {bits:016x}", took * 1e6 / steps as f64);
}
