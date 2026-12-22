//! player BRAIN [SECONDS] [SEEDS] [PERSON] [OUT.jpg]: a restless player at the keys in the real room. Every second or so another act: walk, turn back, stop, crouch, aim somewhere else, shoot, hurry, reload. Counts falls and says what was asked just before each. With OUT, films the end of the one run SEEDS. OPEN=1 leaves out the room, BARE=1 the gun, SKIP=7,10 those acts. RISE=1 plays on after a fall and says how long he took to get up.
use sim::film::{faces, Film};
use sim::math::*;
use sim::person::{self, *};
use sim::play::{Input, Play};
use sim::scene;
use sim::world::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct Dice(u64);
impl Dice {
    fn roll(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
    fn pick(&mut self, n: usize) -> usize { (self.roll() * n as f64) as usize }
}

fn play(brain: &Option<Brain>, secs: f64, seed: u64, who: &str, mut look: impl FnMut(&World, f64)) -> (f64, Vec<String>) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}spec/{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("materials.json")).unwrap());
    let room: scene::Room = serde_json::from_slice(&read("room.json")).unwrap();
    if std::env::var("OPEN").is_ok() { let c = w.mat("concrete"); w.add_static_box(v3(60.0, 0.1, 60.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c); } else { scene::load(&mut w, &room); }
    w.record_events = false;
    let d: PersonDef = serde_json::from_slice(&read(&format!("people/{who}.json"))).unwrap();
    let me = person::spawn(&mut w, Arc::new(d), v3(-4.6, 0.0, 0.1), std::f64::consts::FRAC_PI_2);
    w.people[me].set_brain(brain.clone());
    if std::env::var("BARE").is_err() { sim::play::arm(&mut w, me, 15, 0); }
    let mut g = Play::new(w);
    if std::env::var("STEADY").is_ok() { g.input(Input { kind: 11, a: [me as f64, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }); }
    let dt = 1.0 / 60.0;
    let n = (dt / g.world.rates.h).round() as u64;
    let mut r = Dice(0x9E3779B97F4A7C15 ^ (seed + 1).wrapping_mul(0xD1342543DE82EF95));
    let (mut keys, mut low, mut fast, mut goal, mut until, mut fire) = ([0.0f64; 2], 0.0, false, v3(4.5, 1.2, 0.1), 1.5, 0.0);
    let (mut log, mut falls, mut t, mut touched, mut down, mut stood) = (vec![], vec![], 0.0, vec![], 0.0, 0.0);
    while t < secs {
        if t >= until {
            until = t + 0.4 + 1.6 * r.roll();
            let mut k = r.pick(12);
            if std::env::var("SKIP").is_ok_and(|s| s.split(',').any(|x| x.parse() == Ok(k))) { k = 5; }
            let what = match k {
                0..=3 => { let a = r.pick(8) as f64 * std::f64::consts::FRAC_PI_4; keys = [sin(a), cos(a)]; fast = false; format!("walk {:.0}", a.to_degrees()) }
                4 => { keys = [-keys[0], -keys[1]]; "back".into() }
                5 | 6 => { keys = [0.0; 2]; "stop".into() }
                7 => { low = 1.0 - low; if low > 0.0 { "crouch" } else { "up" }.into() }
                8 | 9 => { goal = v3(-5.5 + 11.0 * r.roll(), 0.1 + 2.0 * r.roll(), -3.5 + 7.0 * r.roll()); format!("aim {:.1} {:.1} {:.1}", goal.x, goal.y, goal.z) }
                10 => { fire = t + 0.1 + 0.9 * r.roll(); "fire".into() }
                _ => if r.roll() < 0.5 { fast = true; "hurry".into() } else { g.input(Input { kind: 4, a: [me as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }); "reload".into() },
            };
            log.push(format!("{t:.1} {what}"));
        }
        let p = &g.world.people[me];
        let chest = g.world.origin(p.seg[CHEST]);
        let to = goal - chest;
        let v = if fast { 2.6 } else { 1.45 } * (1.0 - 0.45 * low);
        let face = if to.x.hypot(to.z) > 0.35 { libm::atan2(to.x, to.z) } else { p.cmd.heading };
        g.input(Input { kind: 1, a: [me as f64, keys[0] * v, keys[1] * v, face, low, 0.0, 0.0, 0.0] });
        g.input(Input { kind: 2, a: [me as f64, goal.x, goal.y, goal.z, 1.0, 0.0, 0.0, 0.0] });
        g.input(Input { kind: 3, a: [me as f64, (t < fire && (t * 5.0).fract() < 0.5) as u8 as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] });
        for _ in 0..4 {
            g.run(n / 4);
            let (w, p) = (&g.world, &g.world.people[me]);
            let mine = |b: u32| p.seg.iter().position(|x| *x == b);
            for q in w.active.iter().map(|i| &w.pairs[*i as usize]).filter(|q| q.load() / w.rates.h > 20.0) {
                let (a, b) = (mine(q.a), mine(q.b));
                let what = match (a, b) {
                    (Some(a), Some(b)) if a.min(b) >= 14 && a.min(b) < 18 && a.max(b) >= 18 => format!("own {}", NAMES[a]),
                    (Some(s), None) | (None, Some(s)) => { let (o, c) = if a.is_some() { (q.b, q.cb) } else { (q.a, q.ca) }; if o == 0 && s >= 16 && w.colliders[c as usize].bh.y < 0.09 { continue; } format!("{} on {} {:.1} kg", NAMES[s], w.mats[w.colliders[c as usize].mat as usize].id, w.bodies[o as usize].m) }
                    _ => continue,
                };
                if touched.iter().rev().take(6).all(|x: &(f64, String)| x.1 != what) { touched.push((t, what)); }
            }
        }
        t += dt;
        look(&g.world, t);
        let p = &g.world.people[me];
        let c = p.com(&g.world).0;
        if g.world.origin(p.seg[0]).y - ((c.y > 1.9) as u8 as f64) < 0.32 * p.leg {
            if down == 0.0 {
                let near: Vec<String> = touched.iter().filter(|x| x.0 > t - 2.0 && x.0 < t - 0.5).map(|x| format!("{:.1} {}", x.0 - t, x.1)).collect();
                falls.push(format!("{t:.1} s at {:.1} {:.1}: {}{}", c.x, c.z, log[log.len().saturating_sub(4)..].join(", "), if near.is_empty() { String::new() } else { format!("; touched {}", near.join(", ")) }));
            }
            if std::env::var("RISE").is_err() || down > 15.0 { break; }
            down += dt;
            stood = 0.0;
        } else if down > 0.0 {
            down += dt;
            stood = if (g.world.kin[p.seg[CHEST] as usize].q * V3::Y).y > 0.85 - 0.25 * low && g.world.origin(p.seg[0]).y - p.balance.floor > (0.85 - 0.3 * low) * p.leg { stood + dt } else { 0.0 };
            if stood > 0.3 { falls.last_mut().unwrap().push_str(&format!("; up after {:.1} s", down - stood)); down = 0.0; }
        }
    }
    (t, falls)
}

/// The last second and a half before a fall, 24 pictures.
fn show(brain: &Option<Brain>, secs: f64, seed: u64, who: &str, out: &str) {
    let end = play(brain, secs, seed, who, |_, _| {}).0;
    let (cw, ch, cols, rows) = (400usize, 480usize, 8usize, 3usize);
    let mut sheet = vec![0u8; cw * cols * ch * rows * 3];
    let mut k = 0;
    play(brain, end - 0.001, seed, who, |w, t| {
        if k >= cols * rows || t < end - 1.75 + 1.75 * k as f64 / (cols * rows - 1) as f64 { return; }
        let q = &w.people[0];
        let skin: Vec<_> = (0..SEGS).map(|i| faces(&q.def.hulls[NAMES[i]].iter().map(|p| v3(p[0] as f64, p[1] as f64, p[2] as f64)).collect::<Vec<_>>())).collect();
        let c = q.com(w).0;
        let c = v3(c.x, 0.85, c.z);
        let yaw = yaw_of(w.kin[q.seg[0] as usize].q) + 0.9;
        let mut film = Film::new(cw, ch, c + v3(sin(yaw) * 0.96, 0.28, cos(yaw) * 0.96) * 9.0, c, 0.24);
        film.begin();
        film.person(w, q, &skin);
        let px = film.frame();
        for y in 0..ch { let d = ((k / cols * ch + y) * cw * cols + k % cols * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&px[y * cw * 3..(y + 1) * cw * 3]); }
        println!("{k:2} {t:.2} wants {:.2} {:.2} facing {:.2} low {:.1}; hips face {:.2}, feet {:.2} {:.2}", q.cmd.vel[0], q.cmd.vel[1], q.cmd.heading, q.cmd.crouch, yaw - 0.9, q.load[FOOT_L] + q.load[FOOT_L + 1], q.load[FOOT_R] + q.load[FOOT_R + 1]);
        k += 1;
    });
    let mut o = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * rows), "-i", "-", "-q:v", "3", out]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(&mut o.stdin.take().unwrap(), &sheet).unwrap();
    o.wait().unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let brain = (a[1] != "-").then(|| Brain::read(&std::fs::read(&a[1]).unwrap()).unwrap());
    let secs: f64 = a.get(2).map_or(60.0, |x| x.parse().unwrap());
    let seeds: usize = a.get(3).map_or(16, |x| x.parse().unwrap());
    let who = a.get(4).map_or("shooter", |x| x.as_str());
    if let Some(out) = a.get(5) { return show(&brain, secs, seeds as u64, who, out); }
    let (next, out) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().unwrap().get() { s.spawn(|| loop {
        let k = next.fetch_add(1, Ordering::Relaxed);
        if k >= seeds { break; }
        let r = play(&brain, secs, k as u64, who, |_, _| {});
        out.lock().unwrap().push((k, r));
    }); });
    let mut out = out.into_inner().unwrap();
    out.sort_by_key(|x| x.0);
    let (time, falls): (f64, usize) = out.iter().fold((0.0, 0), |s, x| (s.0 + x.1.0, s.1 + x.1.1.len()));
    for (k, (_, f)) in &out { for f in f { println!("{k:3}  {f}"); } }
    println!("{who}: {falls} falls in {:.1} minutes, one every {:.0} s", time / 60.0, time / falls.max(1) as f64);
}
