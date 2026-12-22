//! crowd [standing]: 500 cases and ten limp people on a floor (or a few standing); prints cost and who is still awake.
use sim::body::*;
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;
fn main() {
    let standing: usize = std::env::args().nth(1).map_or(0, |s| s.parse().unwrap());
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    let brass = w.mat("brass");
    w.add_static_box(v3(7.0, 0.1, 5.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let (man, woman) = (Arc::new(PersonDef::standard("m", true, 1.80, 82.0)), Arc::new(PersonDef::standard("f", false, 1.65, 62.0)));
    for i in 0..if standing > 0 { standing } else { 10 } {
        let p = person::spawn(&mut w, if i % 2 == 0 { man.clone() } else { woman.clone() }, v3(-4.5 + (i % 5) as f64 * 2.2, 0.0, if i < 5 { -1.2 } else { 1.5 }), i as f64);
        if standing == 0 { let mut b = w.people[p].clone(); b.set_tone(&mut w, 0.0); w.people[p] = b; }
    }
    let mut r = Rng::new(3);
    if standing == 0 { for i in 0..500 {
        w.add_round(Round { r0: 0.00498, r1: 0.00483, h: 0.0096 }, 0.0041, true, brass, v3(r.range(-5.0, 5.0), r.range(0.1, 2.0), r.range(-3.0, 3.0)), qexp(v3(r.normal(), r.normal(), r.normal())), Tag::Round(i));
    } }
    for s in 0..12 {
        let t0 = std::time::Instant::now();
        let mut worst = 0.0f64;
        for _ in 0..60 { let t = std::time::Instant::now(); for _ in 0..100 { w.step(); } worst = worst.max(t.elapsed().as_secs_f64() * 1e3); }
        let mut seg = [0; 16];
        let mut rounds = 0;
        for b in &w.bodies { if b.awake { match b.tag { Tag::Segment { person, .. } => seg[person as usize] += 1, Tag::Round(_) => rounds += 1, _ => {} } } }
        println!("{:>2} s: {:.2} ms a frame (worst {worst:.1}), awake cases {rounds}, segments {:?}, pairs {}", s + 1, t0.elapsed().as_secs_f64() * 1e3 / 60.0, &seg[..10], w.active.len());
        if s > 6 && standing == 0 { for i in 1..w.bodies.len() { if w.bodies[i].awake { if let Tag::Round(n) = w.bodies[i].tag { println!("   case {n} at {:.3?} v {:.4?} w {:.3?}", w.kin[i].x.to_array(), w.kin[i].v.to_array(), w.kin[i].w.to_array()); } } } }
    }
}
