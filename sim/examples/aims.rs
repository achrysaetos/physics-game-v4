//! aims BRAIN OUT N: postures of arms, neck and spine while a pistol is aimed, lowered or reloaded, and where it points, for bodies in training to hold.
use sim::gun::gunmech;
use sim::math::*;
use sim::person::{self, shooter::{Act, Order}, *};
use sim::world::*;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let brain = Brain::read(&std::fs::read(&a[1]).unwrap()).unwrap();
    let n: usize = a[3].parse().unwrap();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().unwrap().get() { s.spawn(|| loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if i >= n { break; }
        let mut r = Rng::new(i as u64 * 7919 + 3);
        let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/p0{}.json", env!("CARGO_MANIFEST_DIR"), 1 + i % 5)).unwrap()).unwrap();
        let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
        w.rates = Rates::at(6000.0);
        w.record_events = false;
        let c = w.mat("concrete");
        w.add_static_box(v3(20.0, 0.1, 20.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        let spec = Arc::new(gunmech::Spec::pistol());
        let mech = gunmech::Pistol::new(spec.clone(), 1).with_magazine(gunmech::Magazine::loaded(&spec, 5, 1)).with_chambered(gunmech::Round::live(0.3)).with_hammer_cocked();
        let id = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
        w.people[id].set_brain(Some(brain.clone()));
        let g = sim::gun::add(&mut w, mech, v3(0.0, 1.5, 0.5), Q::IDENTITY);
        let mags: Vec<usize> = (0..2).map(|n| { sim::gun::add_magazine(&mut w, gunmech::AnyMagazine::loaded(0, 16, 5 + n), v3(1.0 + n as f64, 0.5, 0.0), Q::IDENTITY); n as usize }).collect();
        let (yaw, pitch) = (r.range(-0.7, 0.7), if r.f() < 0.5 { r.range(-0.2, 0.2) } else { r.range(-1.05, 0.55) });
        let raise = match r.f() { x if x < 0.65 => 1.0, x if x < 0.75 => 0.0, _ => r.f() };
        let at = v3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch)) * 6.0 + v3(0.0, 1.45, 0.0);
        sim::person::shooter::arm(&mut w, id, g, &mags, Order::at(at, raise));
        let work = r.f() < 0.2;
        let end = (if work { r.range(0.7, 2.2) } else { r.range(0.6, 0.9) } * 6000.0) as usize;
        for k in 0..end {
            if work && k == 2400 { let mut s = w.people[id].shooter.take().unwrap(); s.ask(&w.people[id], &w, Act::Reload); w.people[id].shooter = Some(s); }
            w.step();
        }
        let p = &w.people[id];
        let to = p.shooter.as_ref().unwrap().goal.rotation * V3::Z;
        let (yc, pc) = person::shooter::angles(w.kin[p.seg[CHEST] as usize].q.conjugate() * to);
        let (yw, pw) = person::shooter::angles(to);
        let mut row: Vec<f32> = p.act.iter().map(|&(j, k)| { let m = &p.muscles[j]; (if j < 3 { m.bias[k] } else if m.over_w[k] > 0.5 { m.over[k] } else { m.lag[k] }) as f32 }).collect();
        // Which way the gun points for the chest, how far it is raised, which way for the hips and the level.
        row.extend([yc, pc, if work { 0.4 } else { raise }, yw - yaw_of(w.kin[p.seg[0] as usize].q), pw].map(|x| x as f32));
        out.lock().unwrap().push(row);
    }); });
    let out = out.into_inner().unwrap();
    let mean: Vec<f32> = (0..out[0].len()).map(|k| out.iter().map(|r| r[k]).sum::<f32>() / out.len() as f32).collect();
    println!("{} postures, mean {:?}", out.len(), mean.iter().map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>());
    std::fs::write(&a[2], out.iter().flatten().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
}
