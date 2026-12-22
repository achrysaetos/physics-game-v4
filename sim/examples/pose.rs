//! pose WHO seconds: joint coordinates and targets of a standing person.
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.rates = Rates::at(1000.0);
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{}.json", env!("CARGO_MANIFEST_DIR"), a[1])).unwrap()).unwrap();
    person::spawn(&mut w, std::sync::Arc::new(d), V3::ZERO, 0.0);
    for _ in 0..(a[2].parse::<f64>().unwrap() * 1000.0) as usize { w.step(); }
    let p = &w.people[0];
    for s in 1..SEGS {
        let j = &w.joints[p.joint[s - 1] as usize];
        let want = |k| p.act.iter().position(|&x| x == (s - 1, k)).map_or("    -".into(), |i| format!("{:+.2}", p.balance.want[i]));
        println!("{:>8} at {:+.2} {:+.2} {:+.2}  want {} {} {}  torque {:+.1} {:+.1} {:+.1}", NAMES[s], j.c.x, j.c.y, j.c.z, want(0), want(1), want(2), j.tau.x, j.tau.y, j.tau.z);
    }
    for q in w.active.iter().map(|&q| &w.pairs[q as usize]) { if q.touching && q.a != 0 { println!("touch {} {} load {:.1} N", NAMES[(q.a - p.seg[0]) as usize], NAMES[(q.b - p.seg[0]) as usize], q.load() / w.rates.h); } }
}
