//! hurt OUTDIR [brain=FILE] [secs=8] [times=0,0.05,...] [wall=METRES] [yaw=RAD] [CASE ...]: people are shot, one case a sheet, and what they did is measured.
//! CASE is name:who:segment:left,up:from:state[:shots]. `left,up` moves the aim from the segment's middle in metres, `from` is where the
//! shot comes from in degrees (0 front, 90 their left), `state` is stand, walk, run or crouch. Without cases, a round of all body parts.
use sim::damage::Muzzle;
use sim::film::{art::Art, Film};
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::io::Write;
use std::sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex};

const ROUND: &[&str] = &[
    "chest:p01:chest:0.07,0:0:stand", "chest_r:p02:chest:-0.07,0:0:stand", "belly:p03:abdomen:0.02,0:0:stand", "hip:p01:pelvis:0.09,0:0:stand",
    "thigh:p01:thigh_l:0,0:0:stand", "thigh_r:p05:thigh_r:0,0:0:stand", "shin:p02:shank_l:0,0:0:stand", "foot:p01:foot_l:0,0:0:stand",
    "uarm:p02:uarm_r:0,0:0:stand", "hand:p01:hand_l:0,0:0:stand", "shoulder:p05:clav_l:0.05,0:0:stand", "neck:p01:neck:0.03,0:0:stand",
    "head:p03:head:0,0.05:0:stand", "vest:p04:chest:0,0:0:stand", "back:p01:thorax:0.06,0:180:stand", "side:p02:thorax:0,0:90:stand",
    "miss:p02:head:0.5,0.1:0:stand:3", "walk_thigh:p01:thigh_l:0,0:0:walk", "walk_chest:p02:chest:0.05,0:0:walk", "run_back:p05:chest:-0.05,0:180:run", "crouch_shoulder:p01:clav_r:-0.05,0:0:crouch",
];

struct Case { name: String, who: String, seg: usize, off: [f64; 2], from: f64, state: String, shots: usize }

fn read(s: &str) -> Case {
    let f: Vec<&str> = s.split(':').collect();
    let off: Vec<f64> = f[3].split(',').map(|x| x.parse().unwrap()).collect();
    Case { name: f[0].into(), who: f[1].into(), seg: NAMES.iter().position(|n| *n == f[2]).expect("segment"), off: [off[0], off[1]], from: f[4].parse::<f64>().unwrap().to_radians(), state: f[5].into(), shots: f.get(6).map_or(1, |x| x.parse().unwrap()) }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().find_map(|x| x.strip_prefix(&format!("{k}=")).map(str::to_string));
    let root = env!("CARGO_MANIFEST_DIR");
    let out = a[0].clone();
    std::fs::create_dir_all(&out).unwrap();
    let brain = get("brain").unwrap_or(format!("{root}/../web/public/assets/brain.bin"));
    let brain = Brain::read(&std::fs::read(brain).unwrap());
    let times: Vec<f64> = get("times").unwrap_or("0,0.04,0.08,0.12,0.16,0.2,0.25,0.3,0.4,0.5,0.65,0.8,1,1.25,1.5,1.75,2,2.5,3,3.5,4,5,6.5,8".into()).split(',').map(|x| x.parse().unwrap()).collect();
    let secs = get("secs").map_or(times.last().copied().unwrap(), |v| v.parse().unwrap());
    let wall = get("wall").map(|v| v.parse::<f64>().unwrap());
    let view = get("yaw").map_or(0.75, |v| v.parse::<f64>().unwrap());
    let mut cases: Vec<Case> = a[1..].iter().filter(|x| x.contains(':')).map(|x| read(x)).collect();
    if cases.is_empty() { cases = ROUND.iter().map(|x| read(x)).collect(); }
    let who: std::collections::BTreeSet<&str> = cases.iter().map(|c| c.who.as_str()).collect();
    let art = Art::load(&format!("{root}/../web/public/assets"), &who.into_iter().collect::<Vec<_>>());
    let (next, table) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..4 {
        s.spawn(|| loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(c) = cases.get(i) else { break };
            let line = run(&get, c, &brain, &art, &times, secs, wall, view, &out);
            table.lock().unwrap().push((i, line));
        });
    });
    let mut t = table.into_inner().unwrap();
    t.sort();
    for (_, l) in t { println!("{l}"); }
}

#[allow(clippy::too_many_arguments)]
fn run(get: &(dyn Fn(&str) -> Option<String> + Sync), c: &Case, brain: &Option<Brain>, art: &Art, times: &[f64], secs: f64, wall: Option<f64>, view: f64, out: &str) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let m = w.mat("concrete");
    w.add_static_box(v3(20.0, 0.1, 20.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, m);
    if let Some(d) = wall { w.add_static_box(v3(3.0, 1.5, 0.1), v3(0.0, 1.5, -d - 0.1), Q::IDENTITY, m); }
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}/../spec/people/{}.json", c.who)).unwrap()).unwrap();
    let id = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    w.people[id].set_brain(brain.clone());
    let hz = 1.0 / w.rates.h;
    let (v, crouch) = match c.state.as_str() { "walk" => (1.2, 0.0), "run" => (2.2, 0.0), "crouch" => (0.0, 0.8), _ => (0.0, 0.0) };
    for _ in 0..(0.7 * hz) as u64 { w.step(); }
    w.people[id].cmd.vel = [0.0, v];
    w.people[id].cmd.crouch = crouch;
    for _ in 0..(1.6 * hz) as u64 { w.step(); }
    let high = w.people[id].def.height;
    let (cw, ch, cols) = (300usize, 380usize, 8usize);
    let rows = times.len().div_ceil(cols);
    let mut sheet = vec![0u8; cw * cols * ch * rows * 3];
    let begun = w.tick;
    let mut fired = 0;
    let mut log = vec![];
    let (mut shot, mut down, mut touch, mut kicks, mut kick, mut press) = (0, None, None, 0, [false; 2], 0.0f64);
    let (mut still, mut peak) = (0.0f64, 0.0f64);
    let mut near_sum = (0.0, 0);
    let mut stir = (0.0, 0);
    for ms in 0..=(secs * 1000.0).round() as u64 {
        let t = ms as f64 * 1e-3;
        if fired < c.shots && t >= 0.25 * fired as f64 {
            let q = &w.people[id];
            let b = q.seg[c.seg];
            let k = &w.kin[w.people[id].seg[PELVIS] as usize];
            let turn = rot_y(yaw_of(k.q));
            let at = w.kin[b as usize].x + k.q * v3(c.off[0], c.off[1], 0.0) + if v > 0.0 { w.kin[b as usize].v * 0.022 } else { V3::ZERO };
            let from = at + turn * v3(sin(c.from), 0.0, cos(c.from)) * 8.0 + v3(0.0, 1.45 - at.y, 0.0);
            let dir = (at - from).normalize();
            w.fire(&Muzzle { kind: failure::Kind::Nine, gun: 0, dt: 0.0, pos: from, dir, vel: dir * 360.0, gas_mass: 0.35e-3, gas_pressure: 35e6, gas_temperature: 1400.0 });
            fired += 1;
        }
        if shot < times.len() && t + 1e-9 >= times[shot] {
            let p = &w.people[id];
            let o = p.com(&w).0;
            let look = v3(o.x, (o.y * 0.55 + 0.35).min(0.95), o.z);
            let mut f = Film::new(cw, ch, look + v3(sin(view) * 4.6, 0.9, cos(view) * 4.6), look, 0.42);
            f.begin();
            f.body(&w, p, art, &[]);
            for o in &p.harm.openings {
                let b = p.seg[o.seg];
                f.dot(w.origin(b) + w.kin[b as usize].q * o.at, 0.008 + 0.012 * (o.lost / 20.0).min(1.0), [0.55, 0.02, 0.02]);
            }
            let px = f.frame();
            for y in 0..ch { let d = ((shot / cols * ch + y) * cw * cols + shot % cols * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&px[y * cw * 3..(y + 1) * cw * 3]); }
            let g = &p.harm;
            let fc = p.face(w.tick, w.rates.h);
            log.push(format!("{t:.2} at ({:+.2} {:+.2}) goes ({:+.1} {:+.1}) crouch {:.2} stand {:.2} {:.2} awake {:.2} pain {:.2} vigor {:.2} lost {:.0} press {:.2} effort {:.2} air {:+.2} face {} | {}", o.x, o.z, p.cmd.vel[0], p.cmd.vel[1], p.cmd.crouch, p.stand[0], p.stand[1], g.awake, g.pain, p.vigor, g.lost, g.pressure, g.effort, g.air, fc.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" "), p.instinct.as_ref().unwrap().tell(p, &w)));
            if get("legs").is_some() {
                let at = |i: u32| match w.bodies[i as usize].tag { sim::body::Tag::Segment { seg, .. } => NAMES[seg as usize].to_string(), t => format!("{t:?}") };
                let legs = (14..22).map(|s| p.seg[s]).collect::<Vec<_>>();
                let mut l = format!("     feet {:.2} {:.2}", w.origin(p.seg[16]).y, w.origin(p.seg[20]).y);
                for j in [13, 14, 17, 18] { let (m, c) = (&p.muscles[j], w.joints[p.joint[j] as usize].c * 57.3); l += &format!(" | {j}: is ({:.0} {:.0} {:.0}) told ({:.0} {:.0} {:.0}) wanted {:.0} share {:.2} stiff {:.2}", c.x, c.y, c.z, m.over.x * 57.3, m.over.y * 57.3, m.over.z * 57.3, m.want.x * 57.3, m.over_w.x, m.stiff.x); }
                for &c in &w.active { let c = &w.pairs[c as usize]; if legs.contains(&c.a) != legs.contains(&c.b) || legs.contains(&c.a) && c.load() > 0.0 { l += &format!(" {} on {} {:.0} N,", at(c.a), at(c.b), c.load() / w.rates.h); } }
                log.push(l);
            }
            shot += 1;
        }
        for _ in 0..(hz / 1000.0) as u64 { w.step(); }
        w.events.clear();
        let p = &w.people[id];
        let speed = p.seg.iter().map(|&b| w.kin[b as usize].v.length()).fold(0.0, f64::max);
        if t > 0.02 { peak = peak.max(p.com(&w).1.length()); }
        let low = w.origin(p.seg[CHEST]).y - p.balance.floor < 0.27 * high;
        if low && down.is_none() { down = Some(t); }
        if let Some(d) = down {
            if t > d + 1.5 { stir.0 += speed; stir.1 += 1; }
            if t > d + 0.6 { for (i, s) in [FOOT_L, FOOT_R].into_iter().enumerate() {
                let y = w.origin(p.seg[s]).y;
                if y > 0.42 && !kick[i] { kick[i] = true; kicks += 1; } else if y < 0.25 { kick[i] = false; }
            } }
        }
        if let Some(o) = p.harm.openings.first() {
            let b = p.seg[o.seg];
            let at = w.origin(b) + w.kin[b as usize].q * o.at;
            let d = [0, 1].map(|i| { let h = p.seg[[HAND_L, HAND_R][i]]; let g = p.def.hand(i).grip; (w.origin(h) + w.kin[h as usize].q * g - at).length() });
            let d = if [9, 13].contains(&o.seg) { if o.seg == 9 { d[1] } else { d[0] } } else { d[0].min(d[1]) };
            if d < 0.09 && touch.is_none() { touch = Some(t); }
            if t > 1.0 && t < 4.0 { near_sum.0 += (d < 0.10) as u32 as f64; near_sum.1 += 1; }
            if touch.is_some() {
                let mine = p.seg[0]..p.seg[0] + SEGS as u32;
                let hands = [p.seg[HAND_L], p.seg[HAND_R]];
                let f: f64 = w.active.iter().map(|&i| &w.pairs[i as usize]).filter(|q| mine.contains(&q.a) && mine.contains(&q.b) && (hands.contains(&q.a) != hands.contains(&q.b))).map(|q| q.load()).sum::<f64>() / w.rates.h;
                press += (f - press) * 0.002;
                still = still.max(press);
            }
        }
    }
    let p = &w.people[id];
    std::fs::write(format!("{out}/{}.txt", c.name), log.join("\n")).unwrap();
    let mut o = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * rows), "-i", "-", "-q:v", "3", &format!("{out}/{}.jpg", c.name)]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    o.stdin.take().unwrap().write_all(&sheet).unwrap();
    o.wait().unwrap();
    let _ = begun;
    let x = p.harm.record.iter().map(|(_, x)| format!("{} pain {:.2} winded {:.2} flow {:.0} {:?} broke {:?}", NAMES[x.segment], x.pain, x.winded, x.flow, x.vitals, x.bones.iter().filter(|b| b.broken).map(|b| b.bone).collect::<Vec<_>>())).collect::<Vec<_>>().join(" + ");
    format!("{:16} down {:>5} hand on it {:>5} ({:3.0}% of 1-4 s, {:3.0} N) peak com {:.2} m/s stirs {:.2} high feet {kicks} awake {:.2} at {:.2} m | {x}",
        c.name, down.map_or("-".into(), |t| format!("{t:.2}")), touch.map_or("-".into(), |t| format!("{t:.2}")), 100.0 * near_sum.0 / near_sum.1.max(1) as f64, still, peak, stir.0 / stir.1.max(1) as f64, p.harm.awake, w.origin(p.seg[CHEST]).y)
}
