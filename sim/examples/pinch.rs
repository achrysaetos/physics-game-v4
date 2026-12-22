use sim::body::*;
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;
fn main() {
    let watch: i64 = std::env::args().nth(1).map_or(-1, |s| s.parse().unwrap());
    let from: u64 = std::env::args().nth(2).map_or(0, |s| s.parse().unwrap());
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    let brass = w.mat("brass");
    w.add_static_box(v3(7.0, 0.1, 5.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let (man, woman) = (Arc::new(PersonDef::standard("m", true, 1.80, 82.0)), Arc::new(PersonDef::standard("f", false, 1.65, 62.0)));
    for i in 0..10 {
        let p = person::spawn(&mut w, if i % 2 == 0 { man.clone() } else { woman.clone() }, v3(-4.5 + (i % 5) as f64 * 2.2, 0.0, if i < 5 { -1.2 } else { 1.5 }), i as f64);
        let mut b = w.people[p].clone(); b.set_tone(&mut w, 0.0); w.people[p] = b;
    }
    let mut r = Rng::new(3);
    let mut id = vec![];
    for i in 0..500 {
        id.push(w.add_round(Round { r0: 0.00498, r1: 0.00483, h: 0.0096 }, 0.0041, true, brass, v3(r.range(-5.0, 5.0), r.range(0.1, 2.0), r.range(-3.0, 3.0)), qexp(v3(r.normal(), r.normal(), r.normal())), Tag::Round(i)));
    }
    let mut said = vec![false; 500];
    let mut n = 0;
    for s in 0..18000u64 {
        w.step();
        for i in 0..500 {
            let k = &w.kin[id[i] as usize];
            if !said[i] && (k.v.length() > 9.0 || k.w.length() > 1500.0 || k.x.y < -0.02) { said[i] = true; n += 1; println!("case {i} step {s} x {:.3?} v {:.2?} w {:.0?}", k.x.to_array(), k.v.to_array(), k.w.to_array()); }
            if i as i64 == watch && s >= from && s < from + 40 {
                println!("{s} y {:.5} v {:.3?} w {:.0?}", k.x.y, k.v.to_array(), k.w.to_array());
                for p in w.active.iter().map(|&q| &w.pairs[q as usize]) { if p.a == id[i] || p.b == id[i] {
                    println!("    with {:?} flat {} n {:.2?} lt {:.1?} lr {:.1e} patch {:.4} d {:.1e} pts {}", w.bodies[if p.a == id[i] { p.b } else { p.a } as usize].tag, p.flat.is_some(), p.n.to_array(), (p.lt * 6000.0).to_array(), p.lr.length(), p.patch, p.d.length(), p.pts.iter().map(|q| format!("[{:.5} {:.1}]", q.sep, q.ln * 6000.0)).collect::<String>());
                } }
            }
        }
    }
    println!("{n} bad");
}
