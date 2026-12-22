//! shoot DRILL OUT [slow]: a person runs a drill with the pistol. Writes OUT.mp4 when OUT is not "-", and OUT.csv with a trace.
//! WX, WZ walk while drilling. Env: FPS (film frames a second of film time), FROM and TO (seconds filmed), VIEW side|front|back|hands|over, W, H.
use sim::gun::gunmech::Mechanism;
use sim::film::{art::Art, Film};
use sim::math::*;
use sim::person::{self, shooter::{Act, Order}, *};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

fn env(k: &str, d: f64) -> f64 { std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d) }

struct Drill { end: f64, raise: fn(f64) -> f64, target: fn(f64) -> V3, trigger: fn(f64) -> bool, acts: &'static [(f64, Act)], rounds: usize, firm: fn(f64) -> f64 }

const AHEAD: V3 = V3::new(0.0, 1.45, 7.0);

fn drill(name: &str) -> Drill {
    match name {
        "hold" => Drill { end: 6.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |_| false, acts: &[], rounds: 16, firm: |_| 1.0 },
        "raise" => Drill { end: 3.0, raise: |t| if t > 1.0 { 1.0 } else { 0.0 }, target: |_| AHEAD, trigger: |_| false, acts: &[], rounds: 16, firm: |_| 1.0 },
        "single" => Drill { end: 3.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| t > 1.5 && t < 1.65, acts: &[], rounds: 16, firm: |_| 1.0 },
        "pairs" => Drill { end: 5.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| [1.5, 1.7, 3.0, 3.2].iter().any(|a| t >= *a && t < *a + 0.1), acts: &[], rounds: 16, firm: |_| 1.0 },
        "magazine" => Drill { end: 6.5, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| t > 1.5 && (t - 1.5) % 0.21 < 0.1, acts: &[], rounds: 16, firm: |_| 1.0 },
        "sweep" => Drill { end: 5.0, raise: |_| 1.0, target: |t| if (t % 2.0) < 1.0 { v3(-2.0, 1.45, 6.5) } else { v3(2.0, 1.3, 6.5) }, trigger: |_| false, acts: &[], rounds: 16, firm: |_| 1.0 },
        "reload" => Drill { end: 6.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| (1.0..1.1).contains(&t) || (1.25..1.35).contains(&t) || (4.6..4.7).contains(&t), acts: &[(1.6, Act::Reload)], rounds: 1, firm: |_| 1.0 },
        "rack" => Drill { end: 3.5, raise: |_| 1.0, target: |_| AHEAD, trigger: |_| false, acts: &[(1.0, Act::Rack)], rounds: 16, firm: |_| 1.0 },
        // Two shots with slack hands, then the hands take hold and clear what that did.
        "jam" => Drill { end: 6.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| (1.5..1.6).contains(&t) || (1.71..1.81).contains(&t) || (5.0..5.1).contains(&t), acts: &[(2.4, Act::Clear)], rounds: 16, firm: |t| if t < 2.0 { 0.15 } else { 1.0 } },
        "check" => Drill { end: 4.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| (3.5..3.6).contains(&t), acts: &[(1.0, Act::PressCheck)], rounds: 16, firm: |_| 1.0 },
        "drop" => Drill { end: 3.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |_| false, acts: &[(1.0, Act::Drop)], rounds: 16, firm: |_| 1.0 },
        // Lets it fall, then fetches it from wherever it came to lie. GX, GZ, GY and GS lay it down elsewhere, turned, on its left side (-1) or right (1).
        "fetch" => Drill { end: 11.0, raise: |_| 1.0, target: |_| AHEAD, trigger: |t| (10.0..10.1).contains(&t), acts: &[(1.0, Act::Drop), (2.2, Act::Fetch(0))], rounds: 16, firm: |_| 1.0 },
        // The same from a bench.
        "bench" => Drill { end: 9.0, trigger: |t| (8.0..8.1).contains(&t), ..drill("fetch") },
        // Swings the barrel into a door post and pulls the trigger there, then swings back.
        "door" => Drill { end: 5.0, raise: |_| 1.0, target: |t| if (1.0..3.0).contains(&t) { v3(6.0, 1.45, 3.0) } else { v3(-1.0, 1.45, 7.0) }, trigger: |t| (2.4..2.5).contains(&t) || (4.4..4.5).contains(&t), acts: &[], rounds: 16, firm: |_| 1.0 },
        n => panic!("no drill {n}"),
    }
}

/// How far the finger has the trigger back, m.
fn pull(g: &gunmech::AnyGun) -> f64 {
    let t = g.trigger();
    t.pivot.z + t.pad_r * sin(t.pad_phase) - g.trigger_pad().0.z
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let slow: f64 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let root = env!("CARGO_MANIFEST_DIR");
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 6.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    // What stands in the way: half size and middle.
    let props: Vec<(V3, V3)> = match a[1].as_str() {
        "door" => vec![(v3(0.05, 1.05, 0.06), v3(0.38, 1.05, 0.62))],
        "bench" => vec![(v3(0.7, 0.40, 0.3), v3(0.0, 0.40, 1.15))],
        _ => vec![],
    };
    let wood = w.mat("pine");
    for &(half, at) in &props { w.add_static_box(half, at, Q::IDENTITY, wood); }
    let who = std::env::var("WHO").unwrap_or("shooter".into());
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}/../spec/people/{}.json", who)).unwrap()).unwrap();
    let id = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    // The learned body, or the stepping controller with BRAIN=0.
    if env("BRAIN", 1.0) > 0.0 { w.people[id].set_brain(Brain::read(&std::fs::read(format!("{root}/../web/public/assets/brain.bin")).unwrap())); }
    if env("STEADY", 0.0) > 0.0 { w.people[id].steady = Some(Default::default()); }
    let s = Arc::new(gunmech::Spec::pistol());
    let mech = gunmech::Pistol::new(s.clone(), 1).with_magazine(gunmech::Magazine::loaded(&s, drill(&a[1]).rounds, 1)).with_chambered(gunmech::Round::live(0.3)).with_hammer_cocked();
    let g = sim::gun::add(&mut w, mech, v3(0.0, 1.5, 0.5), Q::IDENTITY);
    let mut d = drill(&a[1]);
    d.end = env("END", d.end);
    let acts: Vec<(f64, Act)> = d.acts.iter().map(|a| (if d.acts.len() == 1 { env("AT", a.0) } else { a.0 }, a.1)).collect();
    let aside = v3(env("TX", 0.0), env("TY", 0.0), env("TZ", 0.0));
    let mags: Vec<usize> = (0..2).map(|n| { sim::gun::add_magazine(&mut w, gunmech::AnyMagazine::loaded(0, 16, 5 + n), v3(1.0 + n as f64, 0.5, 0.0), Q::IDENTITY); n as usize }).collect();
    shooter::arm(&mut w, id, g, &mags, Order::at((d.target)(0.0), (d.raise)(0.0)));
    let hz = 1.0 / w.rates.h;
    let film = a[2] != "-";
    let (cw, ch) = (env("W", 960.0) as usize, env("H", 720.0) as usize);
    let fps = env("FPS", 60.0);
    let every = (hz / (fps * slow)).round().max(1.0) as u64;
    let (from, to) = (env("FROM", 0.0), env("TO", d.end));
    let art = film.then(|| Art::load(&format!("{root}/../web/public/assets"), &[&who]));
    let mut out = film.then(|| std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{cw}x{ch}"), "-r", &fps.to_string(), "-i", "-", "-pix_fmt", "yuv420p", "-crf", "20", &format!("{}.mp4", a[2])]).stdin(std::process::Stdio::piped()).spawn().unwrap());
    let csv = if film { format!("{}.csv", a[2]) } else { std::env::var("CSV").unwrap_or("/tmp/shoot.csv".into()) };
    let mut csv = std::io::BufWriter::new(std::fs::File::create(csv).unwrap());
    writeln!(csv, "t,yaw,pitch,plan_yaw,plan_pitch,trim_yaw,trim_pitch,slide,finger,gx,gy,gz,goalx,goaly,goalz,slip,chest_pitch,com_x,com_z,wrist_y,hammer,pad,chest_yaw,pelvis_yaw,com_y,foot_l,foot_r,heading,load_l,load_r").unwrap();
    let deg = 180.0 / PI;
    let joints = env("JOINTS", 0.0) > 0.0;
    let touch = env("TOUCH", 0.0) > 0.0;
    let (mut mean, mut count) = ([[V3::ZERO; 5]; 13], 0);
    let start = std::time::Instant::now();
    let (mut peak, mut last_shot, mut shots) = (0.0f64, 0.0, 0);
    let mut aim = [0.0; 2];
    let mut step = None;
    for i in 0..(d.end * hz) as u64 {
        let t = i as f64 / hz;
        if let Some(mut sh) = w.people[id].shooter.take() { sh.order = Order { target: (d.target)(t) + aside, raise: (d.raise)(t), trigger: (d.trigger)(t), firm: env("FIRM", 1.0) * (d.firm)(t) }; for &(at, what) in &acts { if (t - at).abs() < 0.5 / hz { sh.ask(&w.people[id], &w, what); } } w.people[id].shooter = Some(sh); }
        if film && t >= from && t < to && i % every == 0 {
            let p = w.people[id].clone();
            let ch_ = w.origin(p.seg[CHEST]);
            let gun = w.guns[g].pose(&w).translation;
            let (eye, look, fov) = match std::env::var("VIEW").unwrap_or("side".into()).as_str() {
                "front" => (v3(1.1, 1.6, 2.6), v3(0.0, 1.1, 0.0), 0.75),
                "back" => (v3(0.9, 1.9, -2.2), v3(0.0, 1.2, 0.4), 0.8),
                "hands" => (gun + v3(0.55, 0.15, 0.12), gun + v3(0.0, -0.03, 0.0), 0.5),
                "right" => (gun + v3(-0.6, 0.12, 0.05), gun + v3(0.0, -0.03, -0.02), 0.5),
                "thumbs" => (gun + v3(0.24, 0.10, 0.10), gun + v3(0.0, -0.03, -0.03), 0.6),
                "port" => (gun + v3(-0.24, 0.06, 0.10), gun + v3(0.0, -0.03, -0.02), 0.6),
                "above" => (gun + v3(0.05, 0.28, -0.05), gun + v3(0.0, -0.03, -0.02), 0.6),
                "over" => (ch_ + v3(-0.35, 0.45, -0.7), ch_ + v3(0.0, 0.2, 1.0), 0.8),
                "low" => (v3(2.4, 0.9, 1.2), v3(0.0, 0.7, 0.3), 0.8),
                "upper" => (v3(1.5, 1.6, 0.6), v3(0.0, 1.35, 0.3), 0.62),
                _ => (v3(2.6, 1.3, 0.5), v3(0.0, 0.95, 0.2), 0.75),
            };
            let mut f = Film::new(cw, ch, eye, look, fov);
            f.begin();
            let art = art.as_ref().unwrap();
            f.body(&w, &p, art, &[]);
            f.arms(&w, art);
            for &(half, at) in &props { f.slab(half, at, [0.55, 0.42, 0.29]); }
            out.as_mut().unwrap().stdin.as_mut().unwrap().write_all(f.frame()).unwrap();
        }
        if (a[1] == "bench" || a[1] == "fetch" && std::env::var("GX").is_ok()) && (t - 1.6).abs() < 0.5 / hz {
            let b = w.guns[g].body;
            let q = rot_y(env("GY", 0.0)) * qexp(V3::Z * (0.5 * PI * env("GS", 1.0)));
            let com = w.bodies[b as usize].com;
            w.wake(b);
            let k = &mut w.kin[b as usize];
            (k.q, k.rot, k.x, k.v, k.w) = (q, M3::from_quat(q), v3(env("GX", -0.1), if a[1] == "bench" { 0.83 } else { 0.03 }, env("GZ", 1.05)) + q * com, V3::ZERO, V3::ZERO);
        }
        // WX and WZ walk that fast from the first second to the fourth.
        if (env("WX", 0.0) != 0.0 || env("WZ", 0.0) != 0.0) && [1.0, 4.0].iter().any(|at| (t - at).abs() < 0.5 / hz) { let on = if t < 2.0 { 1.0 } else { 0.0 }; w.people[id].cmd.vel = [env("WX", 0.0) * on, env("WZ", 0.0) * on]; }
        w.step();
        if env("DBG", 0.0) > 0.0 && i % 600 == 0 { let p = &w.people[id]; let h = w.origin(p.seg[HEAD]).y / p.def.joint(HEAD).y; if h < 0.7 && p.shooter.as_ref().unwrap().stoop.is_none() { println!("   DOWN {t:.2} {h:.2} heading {:.2} yaw {:.2}", p.cmd.heading, yaw_of(w.kin[p.seg[0] as usize].q)); } }
        if env("FALL", 0.0) > 0.0 && t > env("FALL", 0.0) { let k = &w.kin[w.guns[g].body as usize]; let m = &w.guns[g].mech; println!("{t:.5} y {:.4} v {:.2?} w {:.1?} slide {:.2} trig {:.3} hammer {:.3}", k.x.y, k.v.to_array(), k.w.to_array(), m.worked().0 * 1e3, pull(m), m.hammer().0); }
        if let Some(sh) = w.people[id].shooter.as_ref() { let now = sh.jobs.front().copied(); if now != step { println!("{t:.3} {now:?}, left hand {:?}, slide {:.1} mm, magazine {:?}, chamber {}", sh.hands[0].on, w.guns[g].mech.worked().0 * 1e3, w.guns[g].mech.magazine_travel().map(|m| (m.0 * 1e3, m.2)), match w.guns[g].mech.chambered() { None => "empty", Some(r) if !r.spent => "live", _ => "fired" }); step = now; } }
        if w.guns[g].fired > shots { shots = w.guns[g].fired; println!("shot {shots} at {t:.4}, {:.4} after the last; muzzle {:.2} deg up before it, {:5.2} up {:5.2} left at the shot", t - last_shot, peak, aim[0], aim[1]); last_shot = t; peak = 0.0; }
        // TOUCH=1 lists what the left arm and what it carries are pressed against.
        if touch && i % 120 == 0 {
            let p = &w.people[id];
            let ours: Vec<u32> = [7, 8, 9, 11, 12, 13].iter().map(|&s| p.seg[s]).chain(w.mags.iter().map(|m| m.body)).collect();
            let what = |b: u32| match w.bodies[b as usize].tag { sim::body::Tag::Segment { seg, .. } => NAMES[seg as usize].to_string(), ref o => format!("{o:?}") };
            for q in w.pairs.iter().filter(|q| q.touching && (ours.contains(&q.a) || ours.contains(&q.b))) { println!("      {t:.2} {} against {} n {:.2?} push {:.0} N", what(q.a), what(q.b), q.n, q.pts.iter().map(|p| p.ln).sum::<f64>() * hz); }
            for &b in &ours[..3] { let k = &w.kin[b as usize]; println!("      {} f {:.1?} t {:.1?} v {:.2?}", what(b), k.f, k.t, k.v); }
            for (n, h) in w.holds.iter().enumerate().filter(|h| h.1.alive) { println!("      {t:.2} hold {n}: {} to {} f_max {:.0}", what(h.a), what(h.b), h.f_max); }
        }
        if env("ARMS", 0.0) > 0.0 && i % 1200 == 0 { let p = &w.people[id]; let sh = p.shooter.as_ref().unwrap(); println!("{t:.2} busy {:?} | {}", sh.busy(), p.instinct.as_ref().map_or(String::new(), |d| d.tell(p, &w))); for j in [6, 7, 10, 11] { let m = &p.muscles[j]; println!("     {} c {:.2?} want {:.2?} over {:.2?} w {:.2?} push {:.1?} bias {:.2?} stiff {:.1?}", NAMES[j + 1], w.joints[p.joint[j] as usize].c.to_array(), m.want.to_array(), m.over.to_array(), m.over_w.to_array(), m.push.to_array(), m.bias.to_array(), m.stiff.x); } }
        if joints && t > d.end - 1.0 {
            count += 1;
            let p = &w.people[id];
            for n in 0..13 { let (j, m) = (&w.joints[p.joint[n] as usize], &p.muscles[n]); for (o, v) in mean[n].iter_mut().zip([j.c, m.over * m.over_w + m.bias, j.tau, m.push, m.push * m.push]) { *o += v; } }
        }
        if i % 12 == 0 {
            let p = &w.people[id];
            let sh = p.shooter.as_ref().unwrap();
            let (at, dir) = w.guns[g].bore(&w);
            let to = (d.target)(t) + aside - at;
            let yp = |d: V3| (atan2(d.x, d.z) * deg, atan2(d.y, (d.x * d.x + d.z * d.z).sqrt()) * deg);
            let ((y, q), (ty, tq), (gy, gq)) = (yp(dir), yp(to), yp(sh.goal.rotation * V3::Z));
            aim = [q - tq, y - ty];
            if t - last_shot < 0.5 { peak = peak.max(q - tq); }
            let gp = w.guns[g].pose(&w).translation;
            let slip = sh.hands[1].hold.map_or(0.0, |h| w.holds[h as usize].slip);
            let chest = w.kin[p.seg[CHEST] as usize].q * V3::Y;
            let com = p.com(&w).0;
            writeln!(csv, "{t:.4},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.4},{:.1},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.2},{:.3},{:.3},{:.3},{:.3},{:.4},{:.2},{:.2},{:.3},{:.1},{:.1},{:.1},{:.2},{:.2}", y - ty, q - tq, gy - ty, gq - tq, sh.aim.trim.0 * deg, sh.aim.trim.1 * deg, w.guns[g].mech.worked().0, sh.finger.force, gp.x, gp.y, gp.z, sh.goal.translation.x, sh.goal.translation.y, sh.goal.translation.z, slip, atan2(chest.z, chest.y) * deg, com.x, com.z, w.joints[p.joint[12] as usize].c.y * deg, w.guns[g].mech.hammer().0, pull(&w.guns[g].mech), yaw_of(w.kin[p.seg[CHEST] as usize].q) * deg, yaw_of(w.kin[p.seg[0] as usize].q) * deg, com.y, yaw_of(w.kin[p.seg[FOOT_L] as usize].q) * deg, yaw_of(w.kin[p.seg[FOOT_R] as usize].q) * deg, p.cmd.heading * deg, p.load[FOOT_L] + p.load[TOES_L], p.load[FOOT_R] + p.load[TOES_R]).unwrap();
        }
    }
    for (n, m) in mean.iter().enumerate().take(13) {
        if joints { let m = m.map(|v| v / count as f64); println!("{:8} at {:6.3} asked {:6.3} | torque {:6.1} pushed {:6.1}, uneven by {:5.1}", NAMES[n + 1], m[0], m[1], m[2], m[3], (m[4] - m[3] * m[3]).max(V3::ZERO).powf(0.5)); }
    }
    let p = &w.people[id];
    println!("head at {:.2} of its height, hands on {:?}", w.origin(p.seg[HEAD]).y / p.def.joint(HEAD).y, p.shooter.as_ref().unwrap().hands.each_ref().map(|h| h.on));
    println!("{:.1} us a step; {} shots; slide locked {}", start.elapsed().as_secs_f64() * 1e6 / (d.end * hz), shots, w.guns[g].mech.locked_open());
    if let Some(mut o) = out { drop(o.stdin.take()); o.wait().unwrap(); }
}
