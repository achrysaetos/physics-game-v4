//! cargo run --release --example held : how much of the time the mechanism of a gun in someone's hands is worked out while nothing happens to it.
use gunmech::{Magazine, Mechanism, Pistol, Round, Spec};
use sim::gun;
use sim::math::*;
use sim::person::{self, shooter::{self, Order}, *};
use sim::play::{input, Input, Play};
use sim::world::*;
use std::sync::Arc;

fn main() {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let room: sim::scene::Room = serde_json::from_str(include_str!("../../spec/room.json")).unwrap();
    sim::scene::load(&mut w, &room);
    let def: PersonDef = serde_json::from_str(include_str!("../../spec/people/p01.json")).unwrap();
    let me = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    let s = Arc::new(Spec::pistol());
    let mech = Pistol::new(s.clone(), 1).with_magazine(Magazine::loaded(&s, 15, 1)).with_chambered(Round::live(0.3)).with_hammer_cocked();
    let g = gun::add(&mut w, mech, v3(0.0, 1.5, 0.5), Q::IDENTITY);
    gun::add_magazine(&mut w, gunmech::AnyMagazine::loaded(0, 16, 5), v3(1.0, 0.5, 0.0), Q::IDENTITY);
    shooter::arm(&mut w, me, g, &[0], Order::at(v3(0.0, 1.2, 7.0), 0.0));
    for _ in 0..7200 { w.step(); }
    let mut p = Play::new(w);
    // Name, how far the gun is raised, how fast the eye wanders, walking speed.
    for (name, raise, look, walk) in [("lowered", 0.0, 0.0, 0.0), ("aimed", 1.0, 0.0, 0.0), ("lowered, looking round", 0.0, 1.0, 0.0), ("aimed, looking round", 1.0, 1.0, 0.0), ("lowered, walking", 0.0, 0.3, 0.8), ("aimed, walking", 1.0, 0.3, 0.8)] {
        let mut send = |p: &mut Play, i: f64| {
            let t = i / 60.0;
            let yaw = look * 0.5 * (1.3 * t).sin();
            let from = p.world.people[me].com(&p.world).0;
            p.input(Input { kind: input::AIM, a: [me as f64, from.x + 6.0 * yaw.sin(), 1.3 + 0.4 * look * (2.1 * t).sin(), from.z + 6.0 * yaw.cos(), raise, 0.0, 0.0, 0.0] });
            let v = if (t as u64 / 2).is_multiple_of(2) { walk } else { -walk };
            p.input(Input { kind: input::WALK, a: [me as f64, 0.0, v, yaw, 0.0, 0.0, 0.0, 0.0] });
        };
        for i in 0..60 { send(&mut p, i as f64); p.run(100); }
        let (mut awake, mut wakes, mut was) = (0, 0, false);
        let b = p.world.guns[g].body as usize;
        let mut last = (p.world.kin[b].v, p.world.kin[b].w);
        let (mut a, mut al) = (vec![], vec![]);
        let pictures = 240;
        let start = std::time::Instant::now();
        for i in 0..pictures {
            send(&mut p, (60 + i) as f64);
            for _ in 0..100 {
                p.run(1);
                let up = !p.world.guns[g].mech.is_asleep();
                awake += up as u32;
                if up && !was { wakes += 1; }
                was = up;
                let k = &p.world.kin[b];
                a.push(((k.v - last.0) * 6000.0).length());
                al.push(((k.w - last.1) * 6000.0).length());
                last = (k.v, k.w);
            }
        }
        let ms = 1000.0 * start.elapsed().as_secs_f64() / pictures as f64;
        a.sort_by(f64::total_cmp);
        al.sort_by(f64::total_cmp);
        let at = |v: &[f64], q: f64| v[((v.len() - 1) as f64 * q) as usize];
        println!("{name:24} awake {:5.1}%, woken {wakes:4} times in 4 s, {ms:.2} ms a picture | m/s2 half {:.1} 99% {:.1} most {:.0} | rad/s2 half {:.0} 99% {:.0} most {:.0}", awake as f64 / pictures as f64, at(&a, 0.5), at(&a, 0.99), at(&a, 1.0), at(&al, 0.5), at(&al, 0.99), at(&al, 1.0));
    }
}
