//! stance BRAIN WHO: how a body stands with a pistol raised, and walks from 1.5 to 5.5 s; trunk and leg angles as numbers.
//! `-` for no brain. TX TY TZ is where he aims, VX VZ how fast he walks, GUN=0 leaves his hands empty.
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let env = |k: &str, d: f64| std::env::var(k).map_or(d, |v| v.parse().unwrap());
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(9.0, 0.1, 9.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{}.json", env!("CARGO_MANIFEST_DIR"), a[2])).unwrap()).unwrap();
    let id = person::spawn(&mut w, Arc::new(d), V3::ZERO, 0.0);
    if a[1] != "-" { w.people[id].set_brain(Brain::read(&std::fs::read(&a[1]).unwrap())); }
    let t = v3(env("TX", 0.0), env("TY", 1.3), env("TZ", 5.0));
    if env("GUN", 1.0) > 0.0 {
        use sim::gun::{self, gunmech};
        let spec = Arc::new(gunmech::Spec::pistol());
        let mech = gunmech::Pistol::new(spec.clone(), 1).with_magazine(gunmech::Magazine::loaded(&spec, 15, 1)).with_hammer_cocked().with_chambered(gunmech::Round::live(0.7));
        let g = gun::add(&mut w, mech, v3(0.0, 1.2, 0.5), Q::IDENTITY);
        person::shooter::arm(&mut w, id, g, &[], person::shooter::Order::at(t, 1.0));
    }
    let hz = 1.0 / w.rates.h;
    for k in 0..=16 {
        let p = &w.people[id];
        let deg = |q: Q| { let u = rot_y(-yaw_of(q)) * (q * V3::Y); (libm::atan2(u.z, u.y) * 57.3, libm::atan2(-u.x, u.y) * 57.3) };
        let s = |i: usize| w.kin[p.seg[i] as usize].q;
        let c = |j: usize, k: usize| w.joints[p.joint[j] as usize].c[k] * 57.3;
        let (pel, che, hea) = (deg(s(0)), deg(s(CHEST)), deg(s(HEAD)));
        let com = p.com(&w).0;
        println!("{:4.1} s  lean fwd,side pelvis {:4.0} {:4.0} chest {:4.0} {:4.0} head {:4.0}  yaw pel {:4.0} chest {:4.0} cmd {:4.0}  spine x {:4.0} {:4.0} {:4.0} want {:4.0} {:4.0} {:4.0}  knees {:3.0} {:3.0}  com {:.2} {:.2} y {:.2}", k as f64 * 0.5, pel.0, pel.1, che.0, che.1, hea.0,
            yaw_of(s(0)) * 57.3, yaw_of(s(CHEST)) * 57.3, p.cmd.heading * 57.3, c(0, 0), c(1, 0), c(2, 0), p.muscles[0].want.x * 57.3, p.muscles[1].want.x * 57.3, p.muscles[2].want.x * 57.3, c(14, 0), c(18, 0), com.x, com.z, com.y);
        if k == 3 { let p = &mut w.people[id]; p.cmd.vel = [env("VX", 0.0), env("VZ", 0.0)]; }
        if k == 11 { let c = w.people[id].com(&w).0; let p = &mut w.people[id]; p.cmd.vel = [0.0; 2]; p.cmd.anchor = [c.x, c.z]; }
        for _ in 0..(0.5 * hz) as u64 { w.step(); }
    }
}
