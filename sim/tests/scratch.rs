use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;
#[test]
fn creep() {
    for m in [true,false] { for y in 0..5 {
        let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
        let c = w.mat("concrete");
        w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        let d = if m {PersonDef::standard("m", true, 1.80, 82.0)} else {PersonDef::standard("f", false, 1.65, 62.0)};
        let p = person::spawn(&mut w, Arc::new(d), V3::ZERO, y as f64);
        let mut b = w.people[p].clone(); b.set_tone(&mut w, 0.0); w.people[p] = b;
        let mut quiet=0.0; let mut slept=0.0;
        for t in 0..160 {
          for _ in 0..300 { w.step(); }
          let v = (0..SEGS).map(|s| w.kin[w.people[p].seg[s] as usize].v.length()).fold(0.0,f64::max);
          if v>0.05 {quiet=t as f64*0.05}
          if slept==0.0 && !w.bodies[w.people[p].seg[0] as usize].awake {slept=t as f64*0.05}
          if t==155 && slept==0.0 { for s in 0..SEGS { let k=&w.kin[w.people[p].seg[s] as usize]; if k.v.length()>0.01||k.w.length()>0.05 { println!("   {} v {:.4} w {:.3}", NAMES[s], k.v.length(), k.w.length()); } } }
        }
        println!("male {m} yaw {y}: below 5 cm/s after {quiet:.2}, asleep {slept:.2}");
    } }
}
