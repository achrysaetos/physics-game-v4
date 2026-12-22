//! walk POLICY|- OUT hz: follows a list of walking commands, films it and prints how well it tracks.
use sim::film::*;
use sim::math::*;
use sim::person::policy::Policy;
use sim::person::{self, *};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let pol = if a[1] == "-" { None } else { Some(Arc::new(Policy::read(&std::fs::read(&a[1]).unwrap()).unwrap())) };
    let hz: f64 = a[3].parse().unwrap();
    let who = std::env::var("WHO").unwrap_or("p01".into());
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let tris: Vec<Vec<[usize; 3]>> = (0..SEGS).map(|s| faces(&def.hulls[NAMES[s]].iter().map(|p| arr(*p)).collect::<Vec<_>>())).collect();
    // seconds, speed ahead, speed left, turn rate
    let runs: [(&str, Vec<[f64; 4]>); 6] = [
        ("walk", vec![[1.0, 0.0, 0.0, 0.0], [6.0, 1.2, 0.0, 0.0], [3.0, 0.0, 0.0, 0.0]]),
        ("slow", vec![[1.0, 0.0, 0.0, 0.0], [6.0, 0.5, 0.0, 0.0], [3.0, 0.0, 0.0, 0.0]]),
        ("back", vec![[1.0, 0.0, 0.0, 0.0], [6.0, -0.6, 0.0, 0.0], [3.0, 0.0, 0.0, 0.0]]),
        ("side", vec![[1.0, 0.0, 0.0, 0.0], [6.0, 0.0, 0.5, 0.0], [3.0, 0.0, 0.0, 0.0]]),
        ("turn", vec![[1.0, 0.0, 0.0, 0.0], [6.0, 1.0, 0.0, 0.6], [3.0, 0.0, 0.0, 0.0]]),
        ("spin", vec![[1.0, 0.0, 0.0, 0.0], [6.0, 0.0, 0.0, 0.7], [3.0, 0.0, 0.0, 0.0]]),
    ];
    let (cw, ch) = (320usize, 300usize);
    let mut reel: Vec<Vec<Vec<u8>>> = vec![];
    for (name, cmds) in &runs {
        let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
        w.rates = Rates::at(hz);
        w.record_events = false;
        let c = w.mat("concrete");
        w.add_static_box(v3(20.0, 0.1, 20.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        person::spawn(&mut w, Arc::new(def.clone()), V3::ZERO, 0.0);
        w.people[0].policy = pol.clone();
    if let Ok(f) = std::env::var("KF") { let v: Vec<f64> = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap(); w.people[0].balance.k[..v.len()].copy_from_slice(&v); }
        let mut f = Film::new(cw, ch, v3(3.6, 1.2, 0.0), V3::ZERO, 0.55);
        let (mut frames, mut t, mut fell) = (vec![], 0.0, 0.0);
        let mut slip = 0.0;
        for q in cmds {
            let (x0, t0) = (w.people[0].com(&w).0, t);
            let mut mean = V3::ZERO;
            while t < t0 + q[0] {
                let h = w.people[0].cmd.heading + q[3] / hz;
                w.people[0].cmd.heading = h;
                w.people[0].cmd.vel = [q[1] * sin(h) + q[2] * cos(h), q[1] * cos(h) - q[2] * sin(h)];
                if w.tick % (hz / 30.0) as u64 == 0 {
                    let c = w.origin(w.people[0].seg[0]);
                    f.look = v3(c.x, 0.85, c.z);
                    f.eye = f.look + v3(3.9, 0.7, 1.2);
                    f.begin();
                    f.person(&w, &w.people[0], &tris);
                    frames.push(f.frame().to_vec());
                }
                w.step();
                t += 1.0 / hz;
                let p = &w.people[0];
                mean += Q::from_rotation_y(-h) * p.com(&w).1 / hz;
                if fell == 0.0 && w.origin(p.seg[0]).y < 0.55 * p.leg { fell = t; }
                if fell == 0.0 {
                    for q in w.active.iter().map(|&q| &w.pairs[q as usize]) {
                        if q.a == 0 && [16u32, 17, 20, 21].iter().any(|&s| p.seg[0] + s == q.b) && q.touching && q.load() * hz > 0.05 * p.weight {
                            let k = &w.kin[q.b as usize];
                            let v = k.v + k.w.cross(q.cb_r);
                            slip += v3(v.x, 0.0, v.z).length() / hz * (q.load() * hz / p.weight).min(1.0);
                        }
                    }
                }
            }
            if q[1].abs() + q[2].abs() + q[3].abs() > 0.0 { let m = mean / q[0]; let yaw = yaw_of(w.kin[w.people[0].seg[0] as usize].q); println!("{name:>5}: ahead {:.2} of {:.2}, left {:.2} of {:.2} m/s, heading off by {:.2} rad, from {:.1} m, fell {fell:.2}", m.z, q[1], m.x, q[2], (w.people[0].cmd.heading - yaw).sin(), (w.people[0].com(&w).0 - x0).length()); }
        }
        println!("{name:>5}: fell {fell:.2}, foot slip {:.1} cm", slip * 100.0);
        reel.push(frames);
    }
    let mut ff = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * 3, ch * 2), "-r", "30", "-i", "-", "-pix_fmt", "yuv420p", "-crf", "20", &format!("{}_walk.mp4", a[2])])
        .stdin(std::process::Stdio::piped()).spawn().unwrap();
    let mut pipe = ff.stdin.take().unwrap();
    for k in 0..reel[0].len() {
        let mut big = vec![0u8; cw * 3 * ch * 2 * 3];
        for (n, r) in reel.iter().enumerate() {
            let (ox, oy) = ((n % 3) * cw, (n / 3) * ch);
            let k = k.min(r.len() - 1);
            for y in 0..ch { let d = ((oy + y) * cw * 3 + ox) * 3; big[d..d + cw * 3].copy_from_slice(&r[k][y * cw * 3..(y + 1) * cw * 3]); }
        }
        pipe.write_all(&big).unwrap();
    }
    drop(pipe);
    ff.wait().unwrap();
}
