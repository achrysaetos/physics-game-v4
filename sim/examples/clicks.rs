//! clicks BRAIN [RUNS] [FROM]: does every click after a reload fire? Shoots 3 to 15 rounds in the real room, presses R, clicks 17 times (0.1 s down, 0.44 s up),
//! presses R again and clicks on. By turns standing and walking, some with clicks during the reload, some with R pressed twice. Prints every run with a click
//! that did nothing, and what gun and hands were like then. WHO=p02 for another player, SHOW=1 prints all runs.
use sim::gun::gunmech::{AnyGun, Mechanism};
use sim::math::*;
use sim::person::{self, *};
use sim::play::{input, Input, Play};
use sim::scene;
use sim::world::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct Dice(u64);
impl Dice {
    fn roll(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
    fn range(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.roll() }
}

struct Run { g: Play, r: Dice, walks: bool, keys: [f64; 2], turn: f64, t: f64, goal: V3, fell: Option<f64>, asked: f64, took: Vec<f64> }

impl Run {
    fn put(&mut self, kind: u32, a: &[f64]) { let mut b = [0.0; 8]; b[..a.len()].copy_from_slice(a); self.g.input(Input { kind, a: b }); }
    /// Pictures of a browser, 11 to 25 ms each, with walking and aiming renewed at each.
    fn wait(&mut self, s: f64) {
        let end = self.t + s;
        while self.t < end - 1e-9 {
            if self.walks && self.t >= self.turn {
                self.turn = self.t + self.r.range(0.5, 1.8);
                let a = (self.r.roll() * 9.0).floor();
                self.keys = if a > 7.5 { [0.0; 2] } else { [sin(a * 0.7854), cos(a * 0.7854)] };
                self.goal = v3(self.r.range(-1.0, 5.5), self.r.range(0.6, 1.8), self.r.range(-3.0, 3.0));
            }
            let p = &self.g.world.people[0];
            let to = self.goal - self.g.world.origin(p.seg[CHEST]);
            let (k, face) = (self.keys, if to.x.hypot(to.z) > 0.35 { libm::atan2(to.x, to.z) } else { p.cmd.heading });
            self.put(input::WALK, &[0.0, k[0] * 1.45, k[1] * 1.45, face, 0.0]);
            let g = self.goal;
            self.put(input::AIM, &[0.0, g.x, g.y, g.z, 1.0]);
            let dt = self.r.range(0.011, 0.025).min(end - self.t);
            self.g.run((dt / self.g.world.rates.h).round().max(1.0) as u64);
            self.t += dt;
            if std::env::var("TRACE").is_ok_and(|t| { let (a, b) = t.split_once(',').unwrap(); (a.parse::<f64>().unwrap()..b.parse::<f64>().unwrap()).contains(&self.t) }) {
                let w = &self.g.world;
                let s = w.people[0].shooter.as_ref().unwrap();
                let mag = |i: usize| { let l = w.guns[0].line_up(w, w.mags[i].body); format!("{i}: {:.3} {:.3} {:.2}", l.0, l.1, l.2) };
                println!("{:.3} {:?} {:.2} hand {:?} {:.1} deep {:.3} mags {} | travel {:?} push {:.0} slide {:.4} finger {} {:.4} {:.0} order {} up {:.2} work {:.2} r {:.2} miss {:.3?} gun v {:.2} {}", self.t, s.jobs.front(), s.job_t, s.hands[0].on, s.hands[0].squeeze, s.deep, (0..w.mags.len()).map(mag).collect::<Vec<_>>().join(", "), w.guns[0].mech.magazine_travel(), s.hands[0].push.length(), w.guns[0].mech.worked().0, s.finger.on, s.finger.want, s.finger.force, s.order.trigger, s.aim.up.x, s.aim.work.x, s.hands[1].squeeze, s.miss, w.kin[w.guns[0].body as usize].v.length(), match &w.guns[0].mech { AnyGun::Pistol(p) => format!("cocked {} hammer {:.3?} trigger {:.4}", p.is_cocked(), p.hammer(), p.trigger_angle()), _ => String::new() });
            }
            if std::env::var("TOUCH").is_ok_and(|t| { let t: f64 = t.parse().unwrap(); self.t >= t && self.t - dt < t }) {
                let (w, p) = (&self.g.world, &self.g.world.people[0]);
                let name = |b: u32, c: u32| match p.seg.iter().position(|x| *x == b) { Some(i) => NAMES[i].to_string(), None if b == w.guns[0].body => "gun".into(), None => w.mags.iter().position(|m| m.body == b).map_or_else(|| { let c = &w.colliders[c as usize]; format!("{:?} {} {:.2?}", w.bodies[b as usize].tag, w.mats[c.mat as usize].id, c.bh) }, |i| format!("mag {i}")) };
                for q in w.active.iter().map(|i| &w.pairs[*i as usize]).filter(|q| q.load() / w.rates.h > 3.0) { println!("{:.2} {} on {}: {:.0} N", self.t, name(q.a, q.ca), name(q.b, q.cb), q.load() / w.rates.h); }
                for i in [0, 3, 11, 12, 13, 7, 8, 9] { let x = w.origin(p.seg[i]); println!("  {} {:.2} {:.2} {:.2}", NAMES[i], x.x, x.y, x.z); }
                println!("  heading {:.2} chest {:.2} hips {:.2} goal {:.2} aim {:.2} {:.2}", p.cmd.heading, yaw_of(w.kin[p.seg[3] as usize].q), yaw_of(w.kin[p.seg[0] as usize].q), self.goal, p.shooter.as_ref().unwrap().aim.yaw.x, p.shooter.as_ref().unwrap().aim.pitch.x);
            }
            if self.g.world.people[0].shooter.as_ref().unwrap().finger.on && self.t - self.asked > 0.1 { self.took.push(self.t - self.asked); self.asked = f64::NAN; }
            if self.fell.is_none() && self.g.world.people[0].shooter.as_ref().unwrap().sprawls { self.fell = Some(self.t); }
        }
    }
    fn fired(&self) -> u32 { self.g.world.guns[0].fired }
    /// Whether this click fired.
    fn click(&mut self) -> bool {
        let n = self.fired();
        self.put(input::TRIGGER, &[0.0, 1.0]);
        self.wait(0.1);
        self.put(input::TRIGGER, &[0.0, 0.0]);
        self.wait(0.44);
        self.fired() > n
    }
    fn state(&self) -> String {
        let w = &self.g.world;
        let m = &w.guns[0].mech;
        let s = w.people[0].shooter.as_ref().unwrap();
        format!("jobs {:?} for {:.2} hands {:?} squeeze {:.1} {:.1} up {:.2} work {:.2} | open {} battery {} chamber {} mag {} of {} pouch {} finger {} want {:.4} order {} sprawls {} slide {:.4}", s.jobs, s.job_t, [s.hands[0].on, s.hands[1].on], s.hands[0].squeeze, s.hands[1].squeeze, s.aim.up.x, s.aim.work.x,
            m.locked_open(), m.in_battery(), match m.chambered() { None => "empty", Some(r) if r.spent => "spent", _ => "live" }, m.magazine_count(), m.has_magazine(), s.pouch.len(), s.finger.on, s.finger.want, s.order.trigger, s.sprawls, m.worked().0)
    }
}

fn play(brain: &Option<Brain>, seed: u64, who: &str) -> (bool, String, bool, Vec<f64>) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}spec/{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("materials.json")).unwrap());
    let room: scene::Room = serde_json::from_slice(&read("room.json")).unwrap();
    scene::load(&mut w, &room);
    w.record_events = false;
    let d: PersonDef = serde_json::from_slice(&read(&format!("people/{who}.json"))).unwrap();
    let me = person::spawn(&mut w, Arc::new(d), v3(-4.6, 0.0, 0.1), std::f64::consts::FRAC_PI_2);
    w.people[me].set_brain(brain.clone());
    sim::play::arm(&mut w, me, 15, 0);
    let mut r = Dice(0x9E3779B97F4A7C15 ^ (seed + 1).wrapping_mul(0xD1342543DE82EF95));
    let (walks, early, twice) = (seed % 2 == 1, seed / 2 % 2 == 1, seed / 4 % 2 == 1);
    let first = 3 + (r.roll() * 13.0) as usize;
    let (gap, pause, again) = (r.range(0.0, 0.5), if early { 0.0 } else { r.range(1.6, 2.6) }, r.range(0.05, 1.8));
    let mut x = Run { g: Play::new(w), r, walks, keys: [0.0; 2], turn: 1.0, t: 0.0, goal: v3(5.8, 1.2, 1.0), fell: None, asked: f64::NAN, took: vec![] };
    x.wait(1.4);
    let mut log = format!("{seed:3} {}{}{} {first} shots", if walks { "walking" } else { "standing" }, if early { ", clicks at once" } else { "" }, if twice { format!(", R again after {again:.2}") } else { String::new() });
    let mut odd = false;
    let one = (0..first).filter(|_| x.click()).count();
    if one < first { log += &format!("; first {one} of {first}"); odd = true; }
    for round in 0..2 {
        x.wait(gap);
        let before = x.state();
        x.put(input::RELOAD, &[0.0]);
        x.asked = x.t;
        x.wait(0.02);
        let took = x.g.world.people[0].shooter.as_ref().unwrap().jobs.len();
        if twice && round == 0 { x.wait(again); x.put(input::RELOAD, &[0.0]); }
        x.wait(if round == 0 { pause } else { 2.2 });
        let mut hits = String::new();
        for k in 0..if round == 0 { 17 } else { 5 } {
            let hit = x.click();
            hits.push(if hit { 'x' } else { '.' });
            if !hit && (!early || round == 1 || k > 6) && hits.matches('.').count() < 9 && hits.matches('.').count() % 4 == 1 || !hit && k == 16 { log += &format!("\n      click {k} at {:.2}: {}", x.t, x.state()); }
        }
        let bad = if early && round == 0 { hits[6..].contains('.') } else { hits.contains('.') };
        odd |= bad || took < 4;
        log += &format!("\n    R {round} took {took} steps: {hits}{}", if took < 4 { format!("  before: {before}") } else { String::new() });
    }
    if let Some(t) = x.fell { log += &format!("\n    fell at {t:.2}"); }
    log += &format!("\n    ready after {:.2?} s", x.took);
    (odd, log, walks, if x.fell.is_none() { x.took } else { vec![] })
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let brain = Some(Brain::read(&std::fs::read(&a[1]).unwrap()).unwrap());
    let runs: usize = a.get(2).map_or(64, |x| x.parse().unwrap());
    let from: usize = a.get(3).map_or(0, |x| x.parse().unwrap());
    let (who, all) = (std::env::var("WHO").unwrap_or("shooter".into()), std::env::var("SHOW").is_ok());
    let (next, out) = (AtomicUsize::new(from), Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().unwrap().get() { s.spawn(|| loop {
        let k = next.fetch_add(1, Ordering::Relaxed);
        if k >= from + runs { break; }
        let r = play(&brain, k as u64, &who);
        out.lock().unwrap().push((k, r));
    }); });
    let mut out = out.into_inner().unwrap();
    out.sort_by_key(|x| x.0);
    for (_, (odd, log, ..)) in &out { if *odd || all { println!("{log}"); } }
    for walks in [false, true] {
        let mut t: Vec<f64> = out.iter().filter(|x| x.1.2 == walks).flat_map(|x| x.1.3.clone()).collect();
        t.sort_by(f64::total_cmp);
        if !t.is_empty() { println!("{}: {} reloads, ready to fire after {:.2} s, one in ten {:.2}, worst {:.2}", if walks { "walking" } else { "standing" }, t.len(), t[t.len() / 2], t[t.len() * 9 / 10], t[t.len() - 1]); }
    }
    println!("{who}: {} of {runs} runs with a click that did nothing", out.iter().filter(|x| x.1.0).count());
}
