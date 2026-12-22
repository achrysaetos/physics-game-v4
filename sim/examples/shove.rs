//! shove POLICY OUT [hz]: pushes a standing person harder and harder from three sides, films it, measures it.
use sim::film::*;
use sim::math::*;
use sim::person::policy::Policy;
use sim::person::{self, *};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

struct Out { sway: f64, hip: f64, steps: u32, fell: f64, ankle: f64, hip_t: f64, slip: f64, moved: f64 }

fn run(pol: &Option<Arc<Policy>>, j: f64, dir: f64, hz: f64, d: &PersonDef, film: Option<&mut dyn FnMut(&World, f64)>) -> Out {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.rates = Rates::at(hz);
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let id = person::spawn(&mut w, Arc::new(d.clone()), V3::ZERO, 0.0);
    w.people[id].policy = pol.clone();
    if let Ok(f) = std::env::var("KF") { let v: Vec<f64> = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap(); w.people[0].balance.k[..v.len()].copy_from_slice(&v); }
    let (t_push, dur) = (3.0, 0.15);
    let end = 7.0;
    let n = (end * hz) as u64;
    let every = (hz / 30.0) as u64;
    let mut o = Out { sway: 0.0, hip: 0.0, steps: 0, fell: 0.0, ankle: 0.0, hip_t: 0.0, slip: 0.0, moved: 0.0 };
    let mut film = film;
    let push = v3(sin(dir), 0.0, cos(dir)) * (j / dur);
    let feet = [FOOT_L, FOOT_R];
    let mut air = [0.0f64; 2];
    let (mut x0, mut calm, mut quiet): (V3, Vec<[f64; 4]>, Option<[f64; 4]>) = (V3::ZERO, vec![], None);
    for i in 0..n {
        let t = i as f64 / hz;
        let b = w.people[id].seg[CHEST] as usize;
        let on = t >= t_push && t < t_push + dur;
        w.kin[b].f = if on { push } else { V3::ZERO };
        if let Some(f) = film.as_mut() { if i % every == 0 { f(&w, t); } }
        w.step();
        let p = &w.people[id];
        let (c, _) = p.com(&w);
        // What the muscles are told, as torque, so passive stiffness does not count as a reaction.
        let told = |s: usize, k: usize| { let j = &w.joints[p.joint[s - 1] as usize]; j.target[k] * j.kp[k] };
        let now = [told(16, 0) + told(20, 0), told(16, 1) + told(20, 1), told(14, 0) + told(18, 0), told(14, 1) - told(18, 1)];
        if t < t_push {
            if t > 1.0 { o.sway = o.sway.max(v3(c.x - x0.x, 0.0, c.z - x0.z).length()); }
            if t <= 1.0 { x0 = c; }
            if t > t_push - 1.0 { calm.push(now); }
        } else {
            let past = |k: usize, back: usize| calm[calm.len().saturating_sub(back)][k];
            // Beyond anything the last quiet second did in a quarter of a second.
            if quiet.is_none() {
                let q = (hz * 0.25) as usize;
                quiet = Some([0, 1, 2, 3].map(|k| (q..calm.len()).step_by(20).map(|i| (calm[i][k] - calm[i - q][k]).abs()).fold(6.0, f64::max)));
            }
            for k in 0..4 { if (now[k] - past(k, 1)).abs() > 1.3 * quiet.unwrap()[k] { let r = if k < 2 { &mut o.ankle } else { &mut o.hip_t }; if *r == 0.0 { *r = t - t_push; } } }
            let lean = 1.0 - (w.kin[p.seg[CHEST] as usize].q.conjugate() * w.kin[p.seg[0] as usize].q).w.abs();
            o.hip = o.hip.max(2.0 * acos(1.0 - lean)).max((w.joints[p.joint[13] as usize].c.x - 0.09).abs());
            for (n, &s) in feet.iter().enumerate() {
                let f = (p.load_now(&w, s) + p.load_now(&w, s + 1)) / p.weight;
                if f < 0.01 { air[n] += 1.0 / hz; } else { if air[n] > 0.06 { o.steps += 1; } air[n] = 0.0; }
            }
            if o.fell == 0.0 && w.origin(p.seg[0]).y < 0.48 * p.leg { o.fell = t - t_push; }
            o.moved = v3(c.x - x0.x, 0.0, c.z - x0.z).length();
        }
        if o.fell == 0.0 {
            for q in w.active.iter().map(|&q| &w.pairs[q as usize]) {
                if q.a == 0 && [16u32, 17, 20, 21].iter().any(|&s| p.seg[0] + s == q.b) && q.touching && q.load() * hz > 0.05 * p.weight {
                    let k = &w.kin[q.b as usize];
                    let v = k.v + k.w.cross(q.cb_r);
                    o.slip += v3(v.x, 0.0, v.z).length() / hz * (q.load() * hz / p.weight).min(1.0);
                }
            }
        }
    }
    o
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let pol = if a[1] == "-" { None } else { Some(Arc::new(Policy::read(&std::fs::read(&a[1]).unwrap()).unwrap())) };
    let hz: f64 = a.get(3).map_or(6000.0, |s| s.parse().unwrap());
    let shoves = [20.0, 40.0, 60.0, 90.0, 130.0, 180.0];
    let dirs = [("front", PI), ("back", 0.0), ("left", -PI / 2.0)];
    println!("{:>6} {:>5} | sway cm | hip deg | steps | fell s | ankle ms | hip ms | slip cm | moved m", "from", "N.s");
    let who = std::env::var("WHO").unwrap_or("p01".into());
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let tris: Vec<Vec<[usize; 3]>> = (0..SEGS).map(|s| faces(&def.hulls[NAMES[s]].iter().map(|p| arr(*p)).collect::<Vec<_>>())).collect();
    let (cw, ch) = (320usize, 300usize);
    for (name, dir) in dirs {
        let mut reel: Vec<Vec<Vec<u8>>> = vec![];
        for j in shoves {
            let mut frames = vec![];
            let mut f = Film::new(cw, ch, v3(3.6, 2.2, 3.0), v3(0.0, 0.85, 0.0), 0.55);
            let push = v3(sin(dir), 0.0, cos(dir));
            let mut shot = |w: &World, t: f64| {
                if t < 2.0 { return; }
                let c = w.origin(w.people[0].seg[0]);
                f.look = v3(c.x * 0.6, 0.85, c.z * 0.6);
                f.eye = f.look + v3(3.6, 1.5, 3.0);
                f.begin();
                f.person(w, &w.people[0], &tris);
                if t >= 3.0 && t < 3.15 { let h = w.origin(w.people[0].seg[CHEST]) + v3(0.0, 0.1, 0.0); f.arrow(h - push * 0.8, push * 0.6, [0.9, 0.1, 0.1]); }
                f.bar(6, 6, (j * 1.2) as usize, 7, [200, 40, 30]);
                frames.push(f.frame().to_vec());
            };
            let o = run(&pol, j, dir, hz, &def, Some(&mut shot));
            println!("{name:>6} {j:>5} | {:>7.1} | {:>7.0} | {:>5} | {:>6.2} | {:>8.0} | {:>6.0} | {:>7.1} | {:.2}", o.sway * 100.0, o.hip * 180.0 / PI, o.steps, o.fell, o.ankle * 1000.0, o.hip_t * 1000.0, o.slip * 100.0, o.moved);
            reel.push(frames);
        }
        let mut ff = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * 3, ch * 2), "-r", "30", "-i", "-", "-pix_fmt", "yuv420p", "-crf", "20", &format!("{}_{name}.mp4", a[2])])
            .stdin(std::process::Stdio::piped()).spawn().unwrap();
        let mut pipe = ff.stdin.take().unwrap();
        for k in 0..reel[0].len() {
            let mut big = vec![0u8; cw * 3 * ch * 2 * 3];
            for (n, r) in reel.iter().enumerate() {
                let (ox, oy) = ((n % 3) * cw, (n / 3) * ch);
                for y in 0..ch { let d = ((oy + y) * cw * 3 + ox) * 3; big[d..d + cw * 3].copy_from_slice(&r[k][y * cw * 3..(y + 1) * cw * 3]); }
            }
            pipe.write_all(&big).unwrap();
        }
        drop(pipe);
        ff.wait().unwrap();
        // One shove per row, a frame every 0.2 s from the moment of contact.
        let cols = 12;
        let mut sheet = vec![0u8; cw * cols * ch * 6 * 3];
        for (n, r) in reel.iter().enumerate() { for c in 0..cols {
            let k = (30 + c * 4 + c * c / 3).min(r.len() - 1);
            for y in 0..ch { let d = ((n * ch + y) * cw * cols + c * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&r[k][y * cw * 3..(y + 1) * cw * 3]); }
        } }
        let ppm = format!("{}_{name}.ppm", a[2]);
        let mut out = format!("P6\n{} {}\n255\n", cw * cols, ch * 6).into_bytes();
        out.extend(sheet);
        std::fs::write(&ppm, out).unwrap();
        std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-i", &ppm, "-vf", "scale=iw/2:-1", &format!("{}_{name}.png", a[2])]).status().unwrap();
        std::fs::remove_file(ppm).unwrap();
    }
}
