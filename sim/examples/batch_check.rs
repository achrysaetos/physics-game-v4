//! The sixteen-lane training solver against the real World, and how fast it is. RUSTFLAGS="-C target-cpu=native".
#[cfg(not(target_feature = "avx512f"))]
fn main() { eprintln!("build with RUSTFLAGS=\"-C target-cpu=native\""); }

#[cfg(target_feature = "avx512f")]
fn main() {
    use sim::batch::{self, simd::L, Batch, Shape};
    use sim::math::*;
    use sim::person::{self, *};
    use sim::world::*;
    use std::sync::Arc;
    let mats: Vec<sim::body::Material> = serde_json::from_str(include_str!("../../spec/materials.json")).unwrap();
    let hz: f64 = std::env::args().nth(1).map_or(650.0, |s| s.parse().unwrap());
    let world = |who: &str, hz: f64, passes: u64| {
        let mut w = World::new(mats.clone());
        w.rates = sim::world::Rates::at(hz);
        if passes == 2 { let r = batch::Rates::at(hz); w.rates.collide = r.collide; w.rates.muscles = r.muscles; w.rates.passes = 2; }
        w.record_events = false;
        let c = w.mat("concrete");
        w.add_static_box(v3(30.0, 0.1, 30.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        person::spawn(&mut w, Arc::new(d), V3::ZERO, 0.3);
        w.people[0].external = true;
        w.people[0].balance.on = false;
        w
    };
    let mu = |m: &str| { let g = |n: &str| mats.iter().find(|x| x.id == n).unwrap().mu; ((g(m) * g("concrete")).sqrt()) as f32 };
    let mus = [mu("sole"), mu("skin"), mu("cloth")];
    // name, tone, push N s on the chest, end s
    let cases = [("frozen posture topples", 1.0, 0.0, 2.0), ("shoved 60 N s", 1.0, 60.0, 2.0), ("limp", 0.0, 0.0, 2.0), ("half tone, 30 N s", 0.5, 30.0, 2.0)];
    for who in ["p01", "p03"] { for (name, tone, push, end) in cases {
        let mut fast = Batch::new(batch::Rates::at(hz));
        let mut real = vec![world(who, hz, 2), world(who, 6000.0, 1), world(who, 3000.0, 1)];
        let s = Shape::of(&real[0], 0);
        for l in 0..L {
            fast.load(l, &s, mus);
            let mut c = [[0f32; 3]; JOINTS];
            for (i, &(j, k)) in s.act.iter().enumerate() { c[j][k] = s.rest_c[i]; }
            let mut p = batch::Pose::of(&s, real[0].people[0].def.joint(0), rot_y(0.3), &c);
            let low = p.sole(&s);
            p.lift(-low);
            fast.place(l, &s, &p, &p, 0.02);
            fast.tone.set(l, tone as f32);
        }
        for w in real.iter_mut() { let mut p = w.people.pop().unwrap(); p.set_tone(w, tone); w.people.push(p); }
        println!("{who} {name}: hips x y z (m) | knee, hip, shoulder (deg) at each time");
        for t in 1..=(end / 0.25) as usize {
            let line = |h: V3, c: [f64; 3]| format!("{:6.3} {:6.3} {:6.3} | {:5.0} {:5.0} {:5.0}", h.x, h.y, h.z, c[0] * 57.3, c[1] * 57.3, c[2] * 57.3);
            let f = v3(0.8, 0.0, 0.6) * (push / 0.1);
            let on = |t0: f64| t0 < 0.1;
            for _ in 0..(0.25 * hz) as usize {
                let go = push > 0.0 && on(fast.tick as f64 / hz);
                fast.push(go);
                for l in 0..L { fast.force[3].set(l, if go { [f.x as f32, 0.0, f.z as f32] } else { [0.0; 3] }); }
                fast.step();
            }
            let o = fast.origin(0, 0, s.com[0]);
            print!("  {:.2}s 16x{hz:.0} {}", t as f64 * 0.25, line(v3(o[0] as f64, o[1] as f64, o[2] as f64), [14, 13, 6].map(|j| fast.c[j].x.get(0) as f64)));
            for w in real.iter_mut() {
                for _ in 0..(0.25 / w.rates.h).round() as usize {
                    let b = w.people[0].seg[3] as usize;
                    let go = push > 0.0 && on(w.time());
                    w.kin[b].f = if go { f } else { V3::ZERO };
                    w.step();
                }
                let p = &w.people[0];
                print!(" || {}", line(w.origin(p.seg[0]), [14, 13, 6].map(|j| w.joints[p.joint[j] as usize].c.x)));
            }
            println!();
        }
        for l in 1..L { assert!((0..3).all(|k| fast.x[0].get(l)[k] == fast.x[0].get(0)[k]), "lane {l} differs from lane 0"); }
    } }
    let w = world("p01", hz, 2);
    let s = Shape::of(&w, 0);
    let mut b = Batch::new(batch::Rates::at(hz));
    let mut c = [[0f32; 3]; JOINTS];
    for (i, &(j, k)) in s.act.iter().enumerate() { c[j][k] = s.rest_c[i]; }
    let mut p = batch::Pose::of(&s, w.people[0].def.joint(0), rot_y(0.3), &c);
    p.lift(-p.sole(&s));
    for tone in [1.0, 0.0] {
        for l in 0..L { b.load(l, &s, mus); b.tone.set(l, tone); }
        let t = std::time::Instant::now();
        let mut n = 0;
        for _ in 0..40 {
            for l in 0..L { b.place(l, &s, &p, &p, 0.02); }
            for _ in 0..50 * (hz / 50.0) as usize { b.step(); }
            n += 50 * L;
        }
        println!("tone {tone}: {:.0} control steps a second on one core", n as f64 / t.elapsed().as_secs_f64());
    }
}
