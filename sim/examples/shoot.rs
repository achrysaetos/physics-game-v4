//! shoot DRILL OUT [slow]: a person runs a drill with the pistol. Writes OUT.mp4 when OUT is not "-", and OUT.csv with a trace.
//! Env: FPS (film frames a second of film time), FROM and TO (seconds filmed), VIEW side|front|back|hands|over, W, H.
use sim::film::{art::Art, Film};
use sim::math::*;
use sim::person::{self, shooter::Order, *};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

fn env(k: &str, d: f64) -> f64 { std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d) }

struct Drill { end: f64, raise: fn(f64) -> f64, target: fn(f64) -> V3, trigger: fn(f64) -> bool }

const AHEAD: V3 = V3::new(0.0, 1.45, 7.0);

fn drill(name: &str) -> Drill {
    match name {
        "hold" => Drill { end: 6.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |_| false },
        "raise" => Drill { end: 3.0, raise: |t| if t > 1.0 { 1.0 } else { 0.0 }, target: |_| AHEAD, trigger: |_| false },
        "single" => Drill { end: 3.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| t > 1.5 && t < 1.65 },
        "pairs" => Drill { end: 5.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| [1.5, 1.7, 3.0, 3.2].iter().any(|a| t >= *a && t < *a + 0.1) },
        "magazine" => Drill { end: 6.5, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| t > 1.5 && (t - 1.5) % 0.21 < 0.1 },
        "sweep" => Drill { end: 5.0, raise: |_| 1.0, target: |t| if (t % 2.0) < 1.0 { v3(-2.0, 1.45, 6.5) } else { v3(2.0, 1.3, 6.5) }, trigger: |_| false },
        n => panic!("no drill {n}"),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let slow: f64 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let root = env!("CARGO_MANIFEST_DIR");
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 6.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}/../spec/people/p01.json")).unwrap()).unwrap();
    let id = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    let s = Arc::new(gunmech::Spec::pistol());
    let mech = gunmech::Pistol::new(s.clone(), 1).with_magazine(gunmech::Magazine::loaded(&s, 16, 1)).with_hammer_cocked();
    let g = sim::gun::add(&mut w, mech, v3(0.0, 1.5, 0.5), Q::IDENTITY);
    let d = drill(&a[1]);
    shooter::arm(&mut w, id, g, Order { target: (d.target)(0.0), raise: (d.raise)(0.0), trigger: false });
    let hz = 1.0 / w.rates.h;
    let film = a[2] != "-";
    let (cw, ch) = (env("W", 960.0) as usize, env("H", 720.0) as usize);
    let fps = env("FPS", 60.0);
    let every = (hz / (fps * slow)).round().max(1.0) as u64;
    let (from, to) = (env("FROM", 0.0), env("TO", d.end));
    let art = film.then(|| Art::load(&format!("{root}/../web/public/assets"), &["p01"]));
    let mut out = film.then(|| std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{cw}x{ch}"), "-r", &fps.to_string(), "-i", "-", "-pix_fmt", "yuv420p", "-crf", "20", &format!("{}.mp4", a[2])]).stdin(std::process::Stdio::piped()).spawn().unwrap());
    let csv = if film { format!("{}.csv", a[2]) } else { "/tmp/shoot.csv".into() };
    let mut csv = std::io::BufWriter::new(std::fs::File::create(csv).unwrap());
    writeln!(csv, "t,yaw,pitch,plan_yaw,plan_pitch,trim_yaw,trim_pitch,slide,finger,gx,gy,gz,goalx,goaly,goalz,slip,chest_pitch,com_x,com_z,wrist_y").unwrap();
    let deg = 180.0 / PI;
    let start = std::time::Instant::now();
    let (mut peak, mut last_shot, mut shots) = (0.0f64, 0.0, 0);
    for i in 0..(d.end * hz) as u64 {
        let t = i as f64 / hz;
        if let Some(sh) = w.people[id].shooter.as_mut() { sh.order = Order { target: (d.target)(t), raise: (d.raise)(t), trigger: (d.trigger)(t) }; }
        if film && t >= from && t < to && i % every == 0 {
            let p = w.people[id].clone();
            let ch_ = w.origin(p.seg[CHEST]);
            let gun = w.guns[g].pose(&w).translation;
            let (eye, look, fov) = match std::env::var("VIEW").unwrap_or("side".into()).as_str() {
                "front" => (v3(1.1, 1.6, 2.6), v3(0.0, 1.1, 0.0), 0.75),
                "back" => (v3(0.9, 1.9, -2.2), v3(0.0, 1.2, 0.4), 0.8),
                "hands" => (gun + v3(0.55, 0.15, 0.12), gun + v3(0.0, -0.03, 0.0), 0.5),
                "right" => (gun + v3(-0.6, 0.12, 0.05), gun + v3(0.0, -0.03, -0.02), 0.5),
                "over" => (ch_ + v3(-0.35, 0.45, -0.7), ch_ + v3(0.0, 0.2, 1.0), 0.8),
                "upper" => (v3(1.5, 1.6, 0.6), v3(0.0, 1.35, 0.3), 0.62),
                _ => (v3(2.6, 1.3, 0.5), v3(0.0, 0.95, 0.2), 0.75),
            };
            let mut f = Film::new(cw, ch, eye, look, fov);
            f.begin();
            let art = art.as_ref().unwrap();
            f.body(&w, &p, art, &[]);
            f.arms(&w, art);
            out.as_mut().unwrap().stdin.as_mut().unwrap().write_all(f.frame()).unwrap();
        }
        w.step();
        if w.shots.len() > shots { shots = w.shots.len(); println!("shot {shots} at {t:.4}, {:.4} after the last; muzzle {:.2} deg up before it", t - last_shot, peak); last_shot = t; peak = 0.0; }
        if i % 12 == 0 {
            let p = &w.people[id];
            let sh = p.shooter.as_ref().unwrap();
            let (at, dir) = w.guns[g].bore(&w);
            let to = (d.target)(t) - at;
            let yp = |d: V3| (atan2(d.x, d.z) * deg, atan2(d.y, (d.x * d.x + d.z * d.z).sqrt()) * deg);
            let ((y, q), (ty, tq), (gy, gq)) = (yp(dir), yp(to), yp(sh.goal.rotation * V3::Z));
            if t - last_shot < 0.5 { peak = peak.max(q - tq); }
            let gp = w.guns[g].pose(&w).translation;
            let slip = sh.holds[1].map_or(0.0, |h| w.holds[h as usize].slip);
            let chest = w.kin[p.seg[CHEST] as usize].q * V3::Y;
            let com = p.com(&w).0;
            writeln!(csv, "{t:.4},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.4},{:.1},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.2},{:.3},{:.3},{:.3}", y - ty, q - tq, gy - ty, gq - tq, sh.trim.0 * deg, sh.trim.1 * deg, w.guns[g].mech.slide().0, sh.finger.force, gp.x, gp.y, gp.z, sh.goal.translation.x, sh.goal.translation.y, sh.goal.translation.z, slip, atan2(chest.z, chest.y) * deg, com.x, com.z, w.joints[p.joint[12] as usize].c.y * deg).unwrap();
        }
    }
    println!("{:.1} us a step; {} shots; slide locked {}", start.elapsed().as_secs_f64() * 1e6 / (d.end * hz), w.shots.len(), w.guns[g].mech.slide_locked());
    if let Some(mut o) = out { drop(o.stdin.take()); o.wait().unwrap(); }
}
