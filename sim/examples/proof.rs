//! proof POLICY OUT [part ...]: puts all five people through the balance tests in the game's own world, films
//! them and prints what was measured. Parts: shoves, series, quiet, life, round, falls, down, floor, armed, hurt, walls. Films show one person; WHO=p02 picks who, ALONE=1 leaves out the others.
use sim::film::*;
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

const HZ: f64 = 6000.0;
const FEET: [usize; 4] = [FOOT_L, TOES_L, FOOT_R, TOES_R];
const LEFT_LEG: std::ops::Range<usize> = 13..17;
const CW: usize = 320;
const CH: usize = 300;

#[derive(Clone, Debug)]
enum Cue {
    /// Speed ahead and to the left, m/s.
    Walk(f64, f64),
    /// Turning speed, rad/s.
    Turn(f64),
    Crouch(f64),
    /// Where it comes from (0 front, π/2 left, π back), N·s, seconds, segment.
    Shove(f64, f64, f64, usize),
    /// Joints, share of strength left.
    Weaken(std::ops::Range<usize>, f64),
    /// Muscle tone falls to this over this many seconds.
    Fade(f64, f64),
    /// Pistol up and on a point five metres ahead, or down.
    Aim(f64),
}
use Cue::*;

#[derive(Clone)]
struct Scene { name: String, who: String, secs: f64, cues: Vec<(f64, Cue)>, from: f64, yaw: f64,
    /// Direction to a wall, as for shoves, and its distance from the middle of the body.
    wall: Option<(f64, f64)>,
    /// With a pistol in the hands.
    armed: bool }

#[derive(Default, Clone, Debug)]
struct Out { sway: f64, slip: f64, react: f64, steps: u32, fell: f64, head: f64, moved: f64, knee: f64, shake: f64, speed: V3, path: f64, off: f64, lying: f64, hip: f64, up: f64, kept: bool,
    /// Speed of the hips just before they land, how far the knees are bent then, and for how long a foot was above half a metre.
    seat: f64, bent: f64, legs_up: f64 }

fn run(pol: &Option<Brain>, s: &Scene, film: bool) -> (Out, Vec<Vec<u8>>) {
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{}.json", env!("CARGO_MANIFEST_DIR"), s.who)).unwrap()).unwrap();
    let tris: Vec<Vec<[usize; 3]>> = (0..SEGS).map(|i| faces(&def.hulls[NAMES[i]].iter().map(|p| arr(*p)).collect::<Vec<_>>())).collect();
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.rates = Rates::at(HZ);
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(20.0, 0.1, 20.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    if let Some((from, d)) = s.wall { let (a, r) = (from + s.yaw, d + 0.1); w.add_static_box(v3(2.0, 1.4, 0.1), v3(sin(a) * r, 1.4, cos(a) * r), rot_y(a), c); }
    let id = person::spawn(&mut w, Arc::new(def), V3::ZERO, s.yaw);
    w.people[id].set_brain(pol.clone());
    if s.armed { sim::play::arm(&mut w, id, 15, 0); }
    let first = s.cues.iter().find(|c| matches!(c.1, Shove(..) | Weaken(..) | Fade(..))).map_or(s.secs, |c| c.0);
    let (mut ahead, mut left, mut rate, mut fade, mut pushes) = (0.0, 0.0, 0.0, None, vec![]);
    let mut f = Film::new(CW, CH, V3::ZERO, V3::ZERO, 0.55);
    let (mut frames, mut next) = (vec![], 0);
    let mut o = Out::default();
    let (mut air, mut x0, mut calm, mut quiet) = ([0.0f64; 2], V3::ZERO, Vec::<[f64; 4]>::new(), None);
    let (mut slid, mut last, mut knees) = ([0.0f64; 4], V3::ZERO, 0.0);
    let mut shake = [0.0f64; 2];
    let n = (s.secs * HZ) as u64;
    for i in 0..n {
        let t = i as f64 / HZ;
        while next < s.cues.len() && s.cues[next].0 <= t {
            match s.cues[next].1.clone() {
                Walk(a, l) => { ahead = a; left = l; if a == 0.0 && l == 0.0 { let (c, v) = w.people[id].com(&w); w.people[id].cmd.anchor = [c.x + 0.35 * v.x, c.z + 0.35 * v.z]; } }
                Turn(r) => rate = r,
                Crouch(c) => w.people[id].cmd.crouch = c,
                Shove(from, j, dur, seg) => { let d = from + s.yaw; pushes.push((t + dur, v3(-sin(d), 0.0, -cos(d)) * (j / dur), seg)); }
                Weaken(js, x) => for j in js { w.people[id].weaken(j, x); },
                Aim(raise) => if let Some(q) = w.people[id].shooter.as_mut() { q.order.raise = raise; q.order.target = rot_y(s.yaw) * v3(0.0, 1.3, 5.0); },
                Fade(to, over) => fade = Some((t, w.people[id].tone, to, over)),
            }
            next += 1;
        }
        let h = w.people[id].cmd.heading + rate / HZ;
        w.people[id].cmd.heading = h;
        w.people[id].cmd.vel = [ahead * sin(h) + left * cos(h), ahead * cos(h) - left * sin(h)];
        if let Some((t0, a, b, over)) = fade { if i % 60 == 0 { let k: f64 = ((t - t0) / over).min(1.0); let mut p = w.people.swap_remove(id); p.set_tone(&mut w, a + (b - a) * k); w.people.push(p); } }
        for b in 0..SEGS { w.kin[w.people[id].seg[b] as usize].f = V3::ZERO; }
        for &(end, force, seg) in &pushes { if t < end { w.kin[w.people[id].seg[seg] as usize].f += force; } }
        if film && t >= s.from && i % (HZ / 30.0) as u64 == 0 {
            let c = w.origin(w.people[id].seg[0]);
            f.look = v3(c.x, 0.8, c.z);
            f.eye = f.look + v3(3.6, 1.0, 2.6);
            f.begin();
            if let Some((from, d)) = s.wall {
                let a = from + s.yaw;
                let (n, u) = (v3(sin(a), 0.0, cos(a)) * d, v3(cos(a), 0.0, -sin(a)));
                let mut strip = |a: V3, b: V3, side: V3| for t in [[a - side, b - side, b + side], [a - side, b + side, a + side]] { f.tri(t, [0.45, 0.47, 0.52], false, 1.0); };
                for i in -4..=4 { let x = n + u * (i as f64 * 0.5); strip(x, x + v3(0.0, 2.2, 0.0), u * 0.012); }
                for i in 0..5 { let y = v3(0.0, 0.55 * i as f64, 0.0); strip(n - u * 2.0 + y, n + u * 2.0 + y, v3(0.0, 0.012, 0.0)); }
            }
            f.person(&w, &w.people[id], &tris);
            for g in &w.guns { let p = g.pose(&w); let at = |z: f64, y: f64| p.transform_point(v3(0.0, y, z)); let x = p.rotation * V3::X * 0.014; for (a, b, r) in [(at(-0.05, 0.0), at(0.14, 0.0), p.rotation * V3::Y * 0.016), (at(-0.035, 0.0), at(-0.05, -0.10), p.rotation * V3::Z * 0.018)] { for s in [x, r] { for t in [[a - s, b - s, b + s], [a - s, b + s, a + s]] { f.tri(t, [0.05, 0.05, 0.06], false, 1.0); } } } }
            for &(end, force, seg) in &pushes { if t < end + 0.1 { let at = w.origin(w.people[id].seg[seg]) + v3(0.0, 0.1, 0.0); let d = force.normalize(); f.arrow(at - d * 0.85, d * 0.6, [0.9, 0.1, 0.1]); } }
            frames.push(f.frame().to_vec());
        }
        let nod = (-w.kin[w.people[id].seg[HEAD] as usize].v.y).max(0.0);
        let drop = w.kin[w.people[id].seg[PELVIS] as usize].v.length();
        w.step();
        let p = &w.people[id];
        let (c, v) = p.com(&w);
        o.speed += rot_y(-h) * v / n as f64;
        if i % 100 == 0 { o.path += v3(c.x - last.x, 0.0, c.z - last.z).length() * (i > 0) as u8 as f64; last = c; }
        let k = |s: usize| &w.kin[p.seg[s] as usize];
        let told = |s: usize, a: usize| { let j = &w.joints[p.joint[s - 1] as usize]; j.target[a] * j.kp[a] };
        let now = [told(16, 0) + told(20, 0), told(16, 1) + told(20, 1), told(14, 0) + told(18, 0), told(14, 1) - told(18, 1)];
        let bend = |s: usize| w.joints[p.joint[s - 1] as usize].c.x;
        if t < first {
            if t <= 1.0 { x0 = c; } else { o.sway = o.sway.max(v3(c.x - x0.x, 0.0, c.z - x0.z).length()); knees += bend(15).abs().max(bend(19).abs()); shake[0] += k(FOOT_L).w.length() + k(FOOT_R).w.length(); shake[1] += 1.0; }
            if t > first - 1.0 { calm.push(now); }
        } else if !calm.is_empty() {
            // Beyond anything the last quiet second did in a quarter of a second.
            if quiet.is_none() {
                let q = (HZ * 0.25) as usize;
                quiet = Some([0, 1, 2, 3].map(|k| (q..calm.len()).step_by(20).map(|i| (calm[i][k] - calm[i - q][k]).abs()).fold(6.0, f64::max)));
            }
            for a in 0..4 { if o.react == 0.0 && (now[a] - calm[calm.len() - 1][a]).abs() > 1.3 * quiet.unwrap()[a] { o.react = t - first; } }
            for (n, &s) in [FOOT_L, FOOT_R].iter().enumerate() {
                if (p.load_now(&w, s) + p.load_now(&w, s + 1)) / p.weight < 0.01 { air[n] += 1.0 / HZ; } else { if air[n] > 0.06 && o.fell == 0.0 { o.steps += 1; } air[n] = 0.0; }
            }
            o.hip = o.hip.max(acos((k(CHEST).q * V3::Y).dot(k(0).q * V3::Y).min(1.0)));
            o.moved = v3(c.x - x0.x, 0.0, c.z - x0.z).length();
        }
        if o.fell == 0.0 && w.origin(p.seg[0]).y < 0.48 * p.leg * (1.0 - 0.4 * p.cmd.crouch) { o.fell = if t > first { t - first } else { t }; }
        if o.fell > 0.0 && t > first + o.fell + 0.5 { if w.origin(p.seg[0]).y > 0.8 * p.leg { if o.up == 0.0 { o.up = t - first - o.fell; } } else { o.up = 0.0; } }
        for q in w.active.iter().map(|&q| &w.pairs[q as usize]) {
            if q.a != 0 || !q.touching { continue; }
            let k = &w.kin[q.b as usize];
            let v = k.v + k.w.cross(q.cb_r);
            if let Some(n) = FEET.iter().position(|&s| p.seg[0] + s as u32 == q.b) {
                if o.fell == 0.0 && q.load() * HZ > 0.05 * p.weight { slid[n] += v3(v.x, 0.0, v.z).length() / HZ; }
            }
            if q.b == p.seg[HEAD] && o.head == 0.0 { o.head = nod; }
            if (q.b == p.seg[PELVIS] || q.b == p.seg[13] || q.b == p.seg[17]) && o.seat == 0.0 && w.origin(p.seg[0]).y < 0.35 { o.seat = drop; o.bent = 0.5 * (bend(15) + bend(19)); }
        }
        if o.fell > 0.0 && w.origin(p.seg[FOOT_L]).y.max(w.origin(p.seg[FOOT_R]).y) > 0.5 { o.legs_up += 1.0 / HZ; }
        if t > s.secs - 0.5 { o.lying = o.lying.max((0..SEGS).map(|s| k(s).v.length()).sum::<f64>() / SEGS as f64); }
        o.off = sin(h - yaw_of(k(0).q));
    }
    o.kept = w.people[id].shooter.as_ref().is_some_and(|s| s.gun.is_some());
    o.slip = slid.iter().sum();
    o.knee = knees / shake[1].max(1.0);
    o.shake = shake[0] / shake[1].max(1.0) / 2.0;
    (o, frames)
}

/// Films side by side, `cols` across, and a sheet with one row per scene.
fn show(path: &str, reel: &[Vec<Vec<u8>>], cols: usize, stills: usize) {
    let rows = reel.len().div_ceil(cols);
    let mut ff = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", CW * cols, CH * rows), "-r", "30", "-i", "-", "-pix_fmt", "yuv420p", "-crf", "20", &format!("{path}.mp4")])
        .stdin(std::process::Stdio::piped()).spawn().unwrap();
    let mut pipe = ff.stdin.take().unwrap();
    let long = reel.iter().map(Vec::len).max().unwrap();
    for k in 0..long {
        let mut big = vec![0u8; CW * cols * CH * rows * 3];
        for (n, r) in reel.iter().enumerate() {
            let (ox, oy) = ((n % cols) * CW, (n / cols) * CH);
            for y in 0..CH { let d = ((oy + y) * CW * cols + ox) * 3; big[d..d + CW * 3].copy_from_slice(&r[k.min(r.len() - 1)][y * CW * 3..(y + 1) * CW * 3]); }
        }
        pipe.write_all(&big).unwrap();
    }
    drop(pipe);
    ff.wait().unwrap();
    let mut sheet = vec![0u8; CW * stills * CH * reel.len() * 3];
    for (n, r) in reel.iter().enumerate() { for c in 0..stills {
        let k = c * (r.len() - 1) / (stills - 1);
        for y in 0..CH { let d = ((n * CH + y) * CW * stills + c * CW) * 3; sheet[d..d + CW * 3].copy_from_slice(&r[k][y * CW * 3..(y + 1) * CW * 3]); }
    } }
    let ppm = format!("{path}.ppm");
    let mut out = format!("P6\n{} {}\n255\n", CW * stills, CH * reel.len()).into_bytes();
    out.extend(sheet);
    std::fs::write(&ppm, out).unwrap();
    std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-i", &ppm, "-vf", "scale=iw/2:-1", &format!("{path}.png")]).status().unwrap();
    std::fs::remove_file(ppm).unwrap();
}

/// Runs every scene on all cores, filming those `film` picks. Results keep their order.
fn all(pol: &Option<Brain>, scenes: &[Scene], film: impl Fn(&Scene) -> bool + Sync) -> Vec<(Out, Vec<Vec<u8>>)> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(vec![(Out::default(), vec![]); scenes.len()]);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
        s.spawn(|| loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if i >= scenes.len() { break; }
            let r = run(pol, &scenes[i], film(&scenes[i]));
            out.lock().unwrap()[i] = r;
        });
    });
    out.into_inner().unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let pol = if a[1] == "-" { None } else { Some(Brain::read(&std::fs::read(&a[1]).unwrap()).unwrap()) };
    let star = std::env::var("WHO").unwrap_or("p01".into());
    let part = |s: &str| a.len() < 4 || a[3..].iter().any(|x| x == s);
    let people: Vec<&str> = if std::env::var("ALONE").is_ok() { vec![&star] } else { vec!["p01", "p02", "p03", "p04", "p05"] };
    let scene = |name: &str, who: &str, secs: f64, from: f64, cues: Vec<(f64, Cue)>| Scene { name: name.into(), who: who.into(), secs, cues, from, yaw: 0.0, wall: None, armed: false };
    std::fs::create_dir_all(&a[2]).unwrap();
    let mm = |x: f64| x * 1000.0;

    let table = |name: &str, l: Vec<Scene>, cols: usize, stills: usize| {
        println!("{:>16} | who | path m | ahead m/s | left m/s | heading off | steps | slip mm | fell s | head m/s | end m/s | up after s | hips land m/s | knees deg | foot up s | gun", name);
        let r = all(&pol, &l, |s| s.who == star);
        for (s, (o, _)) in l.iter().zip(&r) { println!("{:>16} | {} | {:>6.2} | {:>9.2} | {:>8.2} | {:>11.2} | {:>5} | {:>7.0} | {:>6.2} | {:>8.1} | {:>7.2} | {:>10.1} | {:>13.1} | {:>9.0} | {:>9.1} | {}", s.name, s.who, o.path, o.speed.z, o.speed.x, o.off, o.steps, mm(o.slip), o.fell, o.head, o.lying, o.up, o.seat, o.bent.to_degrees(), o.legs_up, if !s.armed { "" } else if o.kept { "kept" } else { "lost" }); }
        show(&format!("{}/{name}", a[2]), &r.into_iter().map(|x| x.1).filter(|x| !x.is_empty()).collect::<Vec<_>>(), cols, stills);
    };
    let each = |f: &dyn Fn(&str) -> Vec<Scene>| people.iter().flat_map(|who| f(who)).collect::<Vec<_>>();
    if part("shoves") {
        let shoves = [20.0, 40.0, 60.0, 90.0, 130.0, 180.0];
        println!("{:>4} {:>5} {:>4} | sway mm | first ms | trunk deg | steps | moved m | slip mm | fell s | head m/s", "who", "from", "N.s");
        for (from, dir) in [("front", 0.0), ("back", PI), ("left", PI / 2.0)] {
            let mut l = vec![];
            for &who in &people { for j in shoves { l.push(scene(&format!("{who} {from:>5} {j:>4}"), who, 7.0, 2.5, vec![(3.0, Shove(dir, j, 0.15, CHEST))])); } }
            let r = all(&pol, &l, |s| s.who == star);
            for (s, (o, _)) in l.iter().zip(&r) { println!("{} | {:>7.0} | {:>8.0} | {:>9.0} | {:>5} | {:>7.2} | {:>7.0} | {:>6.2} | {:.1}", s.name, mm(o.sway), mm(o.react), o.hip.to_degrees(), o.steps, o.moved, mm(o.slip), o.fell, o.head); }
            let reel: Vec<_> = r.into_iter().map(|x| x.1).filter(|x| !x.is_empty()).collect();
            show(&format!("{}/shoves_{from}", a[2]), &reel, 3, 12);
        }
    }
    if part("series") {
        let harder = |from: f64| [15.0, 30.0, 50.0, 75.0, 110.0].iter().enumerate().map(|(i, &j)| (1.2 + 3.6 * i as f64, Shove(from, j, 0.133, CHEST))).collect::<Vec<_>>();
        table("series", each(&|who| vec![scene("front, harder", who, 20.0, 11.0, harder(0.0)), scene("back, harder", who, 20.0, 11.0, harder(PI)), scene("right, harder", who, 20.0, 11.0, harder(-PI / 2.0))]), 3, 20);
    }
    if part("quiet") {
        let l: Vec<_> = people.iter().map(|who| scene(who, who, 20.0, 0.0, vec![])).collect();
        println!(" who | sway mm | knees deg | ankle shake deg/s | slip mm | fell s");
        let r = all(&pol, &l, |_| true);
        for (s, (o, _)) in l.iter().zip(&r) { println!("{:>4} | {:>7.0} | {:>9.0} | {:>17.1} | {:>7.0} | {:.2}", s.name, mm(o.sway), o.knee.to_degrees(), o.shake.to_degrees(), mm(o.slip), o.fell); }
        show(&format!("{}/quiet", a[2]), &r.into_iter().map(|x| x.1).collect::<Vec<_>>(), 3, 8);
    }
    if part("life") {
        table("life", each(&|who| vec![
            scene("walk and stop", who, 8.0, 0.5, vec![(1.0, Walk(1.2, 0.0)), (5.5, Walk(0.0, 0.0))]),
            scene("slow", who, 8.0, 0.5, vec![(1.0, Walk(0.5, 0.0)), (5.5, Walk(0.0, 0.0))]),
            scene("backwards", who, 8.0, 0.5, vec![(1.0, Walk(-0.6, 0.0)), (5.5, Walk(0.0, 0.0))]),
            scene("sideways", who, 8.0, 0.5, vec![(1.0, Walk(0.0, 0.5)), (5.5, Walk(0.0, 0.0))]),
            scene("curve", who, 8.0, 0.5, vec![(1.0, Walk(1.0, 0.0)), (1.0, Turn(0.6)), (5.5, Turn(0.0)), (5.5, Walk(0.0, 0.0))]),
            scene("turn on spot", who, 8.0, 0.5, vec![(1.0, Turn(0.8)), (4.0, Turn(0.0))]),
            scene("about turn", who, 8.0, 0.5, vec![(1.0, Turn(40.0)), (1.0 + 2.6 / 40.0, Turn(0.0))]),
            scene("run and stop", who, 8.0, 0.5, vec![(1.0, Walk(3.0, 0.0)), (5.0, Walk(0.0, 0.0))]),
            scene("crouch and rise", who, 8.0, 0.5, vec![(1.0, Crouch(1.0)), (4.5, Crouch(0.0))]),
            scene("crouch walk", who, 8.0, 0.5, vec![(0.5, Crouch(0.7)), (1.0, Walk(0.6, 0.0)), (5.5, Walk(0.0, 0.0))]),
            scene("shoved walking", who, 8.0, 0.5, vec![(1.0, Walk(1.2, 0.0)), (3.5, Shove(PI / 2.0, 60.0, 0.15, CHEST)), (6.0, Walk(0.0, 0.0))]),
        ]), 3, 12);
    }
    if part("falls") {
        table("falls", each(&|who| vec![
            scene("front 250", who, 7.0, 2.7, vec![(3.0, Shove(0.0, 250.0, 0.2, CHEST)), (3.6, Crouch(1.0))]),
            scene("back 250", who, 7.0, 2.7, vec![(3.0, Shove(PI, 250.0, 0.2, CHEST)), (3.6, Crouch(1.0))]),
            scene("left 250", who, 7.0, 2.7, vec![(3.0, Shove(PI / 2.0, 250.0, 0.2, CHEST)), (3.6, Crouch(1.0))]),
            scene("tripped", who, 7.0, 2.7, vec![(1.0, Walk(1.3, 0.0)), (3.0, Shove(0.0, 70.0, 0.2, FOOT_L)), (3.1, Shove(0.0, 70.0, 0.2, FOOT_R)), (3.3, Walk(0.0, 0.0)), (3.6, Crouch(1.0))]),
            scene("legs swept", who, 7.0, 2.7, vec![(3.0, Shove(PI / 2.0, 110.0, 0.12, 15)), (3.0, Shove(PI / 2.0, 110.0, 0.12, 19)), (3.0, Shove(-PI / 2.0, 90.0, 0.12, CHEST)), (3.6, Crouch(1.0))]),
            scene("hip check", who, 7.0, 2.7, vec![(3.0, Shove(-2.2, 230.0, 0.2, PELVIS)), (3.6, Crouch(1.0))]),
        ]), 3, 12);
    }
    if part("round") {
        table("round", each(&|who| [0.8, 1.7, 3.0, -0.8, -1.7, -3.0].map(|a: f64| Scene { armed: a.abs() > 2.0, ..scene(&format!("turns by {a}"), who, 6.0, 2.9, vec![(3.0, Turn(30.0 * a.signum())), (3.0 + a.abs() / 30.0, Turn(0.0))]) }).into()), 3, 12);
    }
    if part("down") {
        let push = |from: f64, j: f64| vec![(3.0, Shove(from, j, 0.2, CHEST)), (3.4, Crouch(1.0))];
        table("down", each(&|who| vec![
            scene("front 130", who, 6.0, 2.95, push(0.0, 130.0)),
            scene("front left 140", who, 6.0, 2.95, push(0.8, 140.0)),
            scene("left 150", who, 6.0, 2.95, push(PI / 2.0, 150.0)),
            scene("back 190", who, 6.0, 2.95, push(PI, 190.0)),
            scene("tripped", who, 6.0, 2.95, vec![(1.0, Walk(1.3, 0.0)), (3.0, Shove(0.0, 70.0, 0.2, FOOT_L)), (3.1, Shove(0.0, 70.0, 0.2, FOOT_R)), (3.3, Walk(0.0, 0.0)), (3.4, Crouch(1.0))]),
            scene("weak legs, 60", who, 6.0, 2.95, vec![(2.9, Weaken(13..21, 0.6)), (3.0, Shove(0.4, 60.0, 0.2, CHEST)), (3.4, Crouch(1.0))]),
            scene("faints", who, 6.0, 2.95, vec![(3.0, Fade(0.1, 0.8)), (3.4, Crouch(1.0))]),
        ]), 4, 20);
    }
    if part("floor") {
        table("floor", each(&|who| vec![
            scene("front, gets up", who, 11.0, 0.7, vec![(1.0, Shove(0.0, 220.0, 0.2, CHEST))]),
            scene("back, gets up", who, 11.0, 0.7, vec![(1.0, Shove(PI, 220.0, 0.2, CHEST))]),
            scene("left, gets up", who, 11.0, 0.7, vec![(1.0, Shove(PI / 2.0, 220.0, 0.2, CHEST))]),
            scene("crawls", who, 11.0, 0.7, vec![(1.0, Shove(PI, 220.0, 0.2, CHEST)), (1.6, Crouch(1.0)), (3.0, Walk(0.4, 0.0))]),
            scene("legs go, crawls", who, 11.0, 0.7, vec![(1.0, Weaken(13..21, 0.1)), (3.0, Walk(0.35, 0.0))]),
            scene("left leg, crawls", who, 11.0, 0.7, vec![(1.0, Weaken(LEFT_LEG, 0.0)), (3.0, Walk(0.35, 0.0))]),
        ]), 3, 12);
    }
    if part("armed") {
        let with = |name: &str, who: &str, cues: Vec<(f64, Cue)>| Scene { armed: true, ..scene(name, who, 9.0, 0.7, std::iter::once((0.0, Aim(1.0))).chain(cues).collect()) };
        table("armed", each(&|who| vec![
            with("onto the back", who, vec![(1.0, Shove(0.0, 260.0, 0.2, CHEST))]),
            with("onto the face", who, vec![(1.0, Shove(PI, 260.0, 0.2, CHEST))]),
            with("onto the right", who, vec![(1.0, Shove(PI / 2.0, 260.0, 0.2, CHEST))]),
            with("onto the left", who, vec![(1.0, Shove(-PI / 2.0, 260.0, 0.2, CHEST))]),
            with("tripped", who, vec![(0.3, Walk(1.2, 0.0)), (2.0, Shove(0.0, 70.0, 0.2, FOOT_L)), (2.1, Shove(0.0, 70.0, 0.2, FOOT_R)), (2.4, Walk(0.0, 0.0))]),
            with("tripped back", who, vec![(0.3, Walk(-0.6, 0.0)), (2.0, Shove(PI, 80.0, 0.2, FOOT_L)), (2.1, Shove(PI, 80.0, 0.2, FOOT_R)), (2.4, Walk(0.0, 0.0))]),
        ]), 3, 12);
    }
    if part("hurt") {
        table("hurt", each(&|who| vec![
            scene("out in 0.2 s", who, 7.0, 0.7, vec![(1.0, Fade(0.0, 0.2))]),
            scene("fading over 2 s", who, 7.0, 0.7, vec![(1.0, Fade(0.0, 2.0))]),
            scene("fading over 5 s", who, 9.0, 0.7, vec![(1.0, Fade(0.0, 5.0))]),
            scene("left leg gone", who, 7.0, 0.7, vec![(1.0, Weaken(LEFT_LEG, 0.0))]),
            scene("left thigh weak", who, 7.0, 0.7, vec![(1.0, Weaken(14..15, 0.15))]),
            scene("leg lost walking", who, 7.0, 0.7, vec![(1.0, Walk(1.2, 0.0)), (2.8, Weaken(LEFT_LEG, 0.05)), (4.0, Walk(0.0, 0.0))]),
        ]), 3, 12);
    }
    if part("walls") {
        let by = |name: &str, who: &str, secs: f64, wall: (f64, f64), cues| Scene { wall: Some(wall), ..scene(name, who, secs, 0.7, cues) };
        table("walls", each(&|who| vec![
            by("fades, wall behind", who, 8.0, (PI, 0.22), vec![(1.0, Fade(0.0, 3.0))]),
            by("legs go, behind", who, 8.0, (PI, 0.30), vec![(1.0, Weaken(13..21, 0.12))]),
            by("legs go, left", who, 8.0, (PI / 2.0, 0.40), vec![(1.0, Weaken(13..21, 0.12))]),
            by("left leg, behind", who, 8.0, (PI, 0.45), vec![(1.0, Weaken(LEFT_LEG, 0.0))]),
            by("shoved into it", who, 8.0, (PI, 0.60), vec![(1.0, Shove(0.0, 110.0, 0.15, CHEST))]),
            by("limp, in front", who, 8.0, (0.0, 0.35), vec![(1.0, Fade(0.0, 1.0))]),
        ]), 3, 12);
    }
}
