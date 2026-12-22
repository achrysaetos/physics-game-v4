//! Going down and getting up again, with the weights the game ships.
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;

const PEOPLE: [&str; 5] = ["p01", "p02", "p03", "p04", "p05"];

fn read(p: &str) -> Vec<u8> { std::fs::read(format!("{}/../{p}", env!("CARGO_MANIFEST_DIR"))).unwrap() }

/// Someone on a bare floor who is pushed in the chest from the front, N·s.
fn pushed(who: &str, armed: bool, push: f64) -> (World, usize) {
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(20.0, 0.1, 20.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let p = person::spawn(&mut w, Arc::new(serde_json::from_slice(&read(&format!("spec/people/{who}.json"))).unwrap()), V3::ZERO, 0.0);
    w.people[p].set_brain(Brain::read(&read("web/public/assets/brain.bin")));
    if armed { sim::play::arm(&mut w, p, 15, 0); }
    let hz = 1.0 / w.rates.h;
    for _ in 0..hz as u64 { w.step(); }
    let b = w.people[p].seg[CHEST] as usize;
    for _ in 0..(0.2 * hz) as u64 { w.kin[b].f = v3(0.0, 0.0, -push / 0.2); w.step(); }
    w.kin[b].f = V3::ZERO;
    (w, p)
}

/// The same for all of them at once.
fn each<T: Send>(f: impl Fn(&'static str) -> T + Sync) -> Vec<(&'static str, T)> {
    std::thread::scope(|s| PEOPLE.map(|who| { let f = &f; (who, s.spawn(move || f(who))) }).into_iter().map(|(who, t)| (who, t.join().unwrap())).collect())
}


fn main() {
    let armed = std::env::args().nth(1).map_or(true, |x| x == "armed");
    let (mut up, mut n, mut late) = (0, 0, 0.0);
    for push in [170.0, 180.0, 190.0, 200.0, 205.0, 210.0, 220.0, 230.0, 240.0] {
        let seen = each(|who| {
            let (mut w, p) = pushed(who, armed, push);
            let hz = 1.0 / w.rates.h;
            let (mut fell, mut stood) = (false, None);
            for i in 0..(10.0 * hz) as u64 {
                w.step();
                let q = &w.people[p];
                let high = w.origin(q.seg[PELVIS]).y / q.leg;
                fell |= high < 0.4;
                if high < 0.85 { stood = None; } else if fell && stood.is_none() { stood = Some(i as f64 / hz); }
            }
            (fell, stood)
        });
        for (_, (f, s)) in seen { if f { n += 1; if let Some(t) = s { up += 1; late += t; } } }
    }
    println!("{up} of {n} up again within 10 s, after {:.1} s", late / up as f64);
}
