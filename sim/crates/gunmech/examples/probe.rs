//! cargo run --release --example probe -- <click|da|shot|hold|rack|drop|lock|decock> <ms> <steps per line>
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use glam::DVec3;
use std::sync::Arc;
fn main() {
    let s = Arc::new(Spec::pistol());
    let what = std::env::args().nth(1).unwrap();
    let ms: f64 = std::env::args().nth(2).map_or(100.0, |a| a.parse().unwrap());
    let every: usize = std::env::args().nth(3).map_or(30, |a| a.parse().unwrap());
    let mut rig = match what.as_str() {
        "click" => Rig::new(Pistol::new(s.clone(), 1).with_magazine(Magazine::empty(&s)).with_hammer_cocked(), Hold::FIRM),
        "da" => Rig::new(Pistol::new(s.clone(), 2).with_magazine(Magazine::loaded(&s, 3, 2)).with_chambered(Round::live(0.0)), Hold::FIRM),
        "rack" => Rig::new(Pistol::new(s.clone(), 1).with_magazine(Magazine::loaded(&s, 6, 1)), Hold::FIRM),
        _ => Rig::new(Pistol::new(s.clone(), 1).with_magazine(Magazine::loaded(&s, 5, 1)).with_chambered(Round::live(0.3)).with_hammer_cocked(), Hold::FIRM),
    };
    rig.run(0.05, |_, _, _| {});
    if what == "lock" {
        rig.gun = Pistol::new(s.clone(), 1).with_magazine(Magazine::empty(&s)).with_chambered(Round::live(0.3)).with_hammer_cocked();
        rig.run(0.25, |r, _, t| r.finger.want = if t < 0.06 { t * 0.24 } else { 0.0 });
        rig.touch.mag_catch = 25.0;
        rig.run(0.4, |_, _, _| {});
        rig.touch.mag_catch = 0.0;
        rig.gun.insert_magazine(Magazine::loaded(&s, 16, 7), s.magazine.origin + s.magazine.axis * (s.magazine.well_length - 0.006), glam::DQuat::IDENTITY, s.magazine.axis * -0.8).unwrap();
        rig.touch.magazine = s.magazine.axis * -40.0;
        rig.run(0.3, |_, _, _| {});
        rig.touch.magazine = DVec3::ZERO;
        rig.run(0.1, |_, _, _| {});
    }
    let mut k = 0;
    rig.run(ms * 1e-3, |r, o, t| {
        match what.as_str() {
            "da" | "click" => r.finger.want = t * 0.12,
            "shot" => r.finger.want = if t < 0.06 { t * 0.24 } else { 0.0 },
            "hold" => r.finger.want = if t < 0.2 { (t * 0.24).min(0.016) } else { 0.0 },
            "rack" => {
                let (z, v) = r.gun.slide();
                r.touch.slide = (t < 0.25).then(|| (DVec3::new(0.0, 0.0, (4000.0 * (-0.0452 - z) - 60.0 * (v + 0.25)).clamp(-160.0, 0.0)), DVec3::new(0.0, 0.004, -0.045)));
            }
            "drop" => r.touch.mag_catch = 25.0,
            "lock" => {
                r.finger.want = 0.0;
                r.touch.slide_stop = if t > 0.02 && t < 0.2 { 35.0 } else { 0.0 };
            }
            "decock" => r.touch.decocker = if t < 0.2 { 14.0 } else { 0.0 },
            _ => {}
        }
        for e in r.gun.events() {
            if e.hit != Hit::RoundRattle {
                println!("{:8.3} {:22} {:8.4} J {:6.2}", (t + e.dt) * 1e3, e.hit.name(), e.energy, e.speed);
            }
        }
        if o.muzzle.is_some() { println!("{:8.3} MUZZLE", t * 1e3); }
        if let Some(m) = &o.magazine { println!("{:8.3} MAGAZINE OUT {:?}", t * 1e3, m.vel); }
        if k % every == 0 {
            println!("{:8.3} s {:6.2} ham {:6.3} pad {:5.2} F {:5.1} mag {:.4?}", t * 1e3, r.gun.slide().0 * 1e3, r.gun.hammer().0, r.pad_travel() * 1e3, r.finger.force, r.gun.magazine_travel());
        }
        if what == "lock" && k % every == 0 {
            println!("     {}", r.gun.rounds().take(3).map(|(c, p, q)| format!("|{} {:6.1} {:6.1} {:5.1} t{:5.1}", c.spent as u8, p.z * 1e3, p.y * 1e3, p.x * 1e3, -2.0 * q.x.atan2(q.w).to_degrees())).collect::<String>());
        }
        if what == "drop" && k % every == 0 {
            let a = r.gun.spec.magazine.axis;
            let o = r.gun.spec.magazine.origin;
            println!("     follower {:.3} rounds {:.2?} y {:.4} vy {:.3}", r.gun.springs()[1] * 90.0, r.gun.rounds().map(|(_, p, _)| ((p - o).dot(a)) * 1e3).collect::<Vec<_>>(), r.pos.y * 1e3, r.lin.y);
        }
        k += 1;
    });
}
