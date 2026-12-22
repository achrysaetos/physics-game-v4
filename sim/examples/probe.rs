use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let hz: f64 = a[1].parse().unwrap();
    let every: f64 = a[2].parse().unwrap();
    let end: f64 = a[3].parse().unwrap();
    let j: f64 = a[4].parse().unwrap();
    let dir: f64 = a[5].parse().unwrap();
    let vel: f64 = a.get(6).map_or(0.0, |s| s.parse().unwrap());
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.rates = Rates::at(hz);
    if let Ok(s) = std::env::var("PASS") { w.rates.passes = s.parse().unwrap(); }
    let mut peak = 0.0f64; let mut gap = 0.0f64;
    let c = w.mat("concrete");
    w.add_static_box(v3(20.0, 0.1, 20.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let def = match std::env::var("WHO") { Ok(f) => serde_json::from_slice(&std::fs::read(format!("../spec/people/{f}.json")).unwrap()).unwrap(), _ => PersonDef::standard("m", true, 1.80, 82.0) };
    person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    if let Ok(s) = std::env::var("K") { for kv in s.split(',') { let (i, v) = kv.split_once('=').unwrap(); w.people[0].balance.k[i.parse::<usize>().unwrap()] = v.parse().unwrap(); } }
    if let Ok(f) = std::env::var("KF") { let v: Vec<f64> = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap(); w.people[0].balance.k[..v.len()].copy_from_slice(&v); }
    if let Ok(f) = std::env::var("POL") { w.people[0].policy = Some(Arc::new(policy::Policy::read(&std::fs::read(f).unwrap()).unwrap())); }
    if std::env::var("OFF").is_ok() { w.people[0].balance.on = false; }
    for i in 0..(end * hz) as usize {
        let t = i as f64 / hz;
        if t > 1.0 { w.people[0].cmd.vel = [0.0, vel]; }
        let b = w.people[0].seg[3] as usize;
        w.kin[b].f = if t >= 1.0 && t < 1.15 { v3(sin(dir), 0.0, cos(dir)) * (j / 0.15) } else { V3::ZERO };
        w.step();
        { let p = &w.people[0]; for (n, &j) in p.joint.iter().enumerate() { let q = &w.joints[j as usize]; let v = q.cdot.length(); if v > peak { peak = v; if std::env::var("PEAK").is_ok() { println!("peak {t:.3} {} {v:.0}", NAMES[n + 1]); } } let g = (w.kin[q.b as usize].x + w.kin[q.b as usize].rot * q.lb - w.kin[q.a as usize].x - w.kin[q.a as usize].rot * q.la).length(); gap = gap.max(g); } }
        if (i + 1) % (every * hz) as usize == 0 {
            let p = &w.people[0];
            let (c, v) = p.com(&w);
            let o = |s: usize| w.origin(p.seg[s]);
            let c3 = |s: usize| w.joints[p.joint[s - 1] as usize].c;
            let up = (w.kin[p.seg[3] as usize].q * V3::Y).y;
            println!("{:.2} {:?} hope {:.1} com {:+.3} {:+.3} {:.3} v {:+.2} {:+.2} xi {:+.3} {:+.3} up {:.2} fl {:+.2} {:+.2} {:.2} fr {:+.2} {:+.2} {:.2} | hip {:+.2} {:+.2} {:+.2} kn {:+.2} an {:+.2} {:+.2} | hipR {:+.2} {:+.2} {:+.2} kn {:+.2} an {:+.2} {:+.2} | load {:.2} {:.2}", t, p.balance.mode, p.balance.hope, c.x, c.z, c.y, v.x, v.z, p.balance.xi.x, p.balance.xi.z, up,
                o(16).x, o(16).z, o(16).y, o(20).x, o(20).z, o(20).y, c3(14).x, c3(14).y, c3(14).z, c3(15).x, c3(16).x, c3(16).y, c3(18).x, c3(18).y, c3(18).z, c3(19).x, c3(20).x, c3(20).y, p.load[16] + p.load[17], p.load[20] + p.load[21]);
            if std::env::var("FAST").is_ok() { let mut v: Vec<(f64, usize, V3, V3)> = (0..21).map(|j| { let q = &w.joints[p.joint[j] as usize]; (q.cdot.length(), j + 1, q.cdot, q.tau) }).collect(); v.sort_by(|a, b| b.0.total_cmp(&a.0)); for q in &v[..4] { print!("   {} {:.1} {:.1} {:.1} t {:.0} {:.0} {:.0}", NAMES[q.1], q.2.x, q.2.y, q.2.z, q.3.x, q.3.y, q.3.z); } println!(); }
            if let balance::Mode::Swing(i) = p.balance.mode { let f = o(if i == 0 { 16 } else { 20 }); let j = &w.joints[p.joint[if i == 0 { 13 } else { 17 }] as usize]; let n = &w.joints[p.joint[if i == 0 { 14 } else { 18 }] as usize]; println!("       hip at {:+.2} order {:+.2} speed {:+.1} torque {:+.0} of {:.0}/{:.0} | knee at {:+.2} order {:+.2} speed {:+.1} torque {:+.0} of {:.0}/{:.0}", j.c.x, j.target.x, j.cdot.x, j.tau.x, j.tneg.x, j.tpos.x, n.c.x, n.target.x, n.cdot.x, n.tau.x, n.tneg.x, n.tpos.x); let n = &w.joints[p.joint[if i == 0 { 15 } else { 19 }] as usize]; println!("       ankle at {:+.2} {:+.2} order {:+.2} {:+.2} speed {:+.1} torque {:+.0} of {:.0}/{:.0} kp {:.0} toes {:+.2}", n.c.x, n.c.y, n.target.x, n.target.y, n.cdot.x, n.tau.x, n.tneg.x, n.tpos.x, n.kp.x, w.joints[p.joint[if i == 0 { 16 } else { 20 }] as usize].c.x); println!("       {} swing {:.2}/{:.2} to {:+.2} {:+.2} foot {:+.2} {:+.2} up {:.3}", i, p.balance.t, p.balance.swing_t, p.balance.to.x, p.balance.to.z, f.x, f.z, f.y); }
            if a.len() > 7 { let f = |s: usize| (0..3).map(|k| p.act.iter().position(|&a| a == (s - 1, k)).map_or(9.9, |i| p.balance.want[i])).map(|x| format!("{x:+.2}")).collect::<Vec<_>>().join(" "); println!("       want hip {} kn {} an {} | {} {} {} | spine {} {} {} arm {}", f(14), f(15), f(16), f(18), f(19), f(20), f(1), f(2), f(3), f(7)); }
        }
    }
    println!("peak joint speed {peak:.0} rad/s, worst joint gap {:.1} mm", gap * 1000.0);
}
