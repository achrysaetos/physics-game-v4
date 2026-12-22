//! scene OUT.jpg SECONDS [key=value ...]: people in the real room, seen from above with the walls cut away; a sheet of 24 pictures, or pics= of them.
//! area=street[,yard] opens those places too, and shows the pieces and the smoke as well; at=x,z,y then also takes a height, and cut= is how high walls are shown there.
//! audit=1 tells in numbers what the first one shot does (parts/audit.rs)
//! hands=1 prints every hand that catches hold of something, each 10 ms
//! take=FILE: people and deeds of a web take, `node -e` its default export as JSON, played step for step as the browser plays it
//! people=x,z,yaw,id[,limp[,height of the floor there]];...  drag=t0,t1,person,seg,x,y,z (pulls a segment to a point);...  armed (the first aims a pistol at the second)  shots=t,x,y,z,tx,ty,tz;...  shoves=t,person,seg,jx,jy,jz;...  brain=FILE  walk=t,person,vx,vz,heading,crouch;...  at=x,z  tall=METRES  yaw=  tilt=  from=
use sim::film::{art::Art, faces, Film};
use sim::math::*;
use sim::person::{self, *};
use sim::play::{Input, Play};
use sim::scene;
use sim::world::*;
use std::io::Write;
use std::sync::Arc;
#[path = "parts/audit.rs"]
mod audit;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().find_map(|x| x.strip_prefix(&format!("{k}=")).map(str::to_string));
    let num = |k: &str, d: f64| get(k).map_or(d, |v| v.parse().unwrap());
    let rows = |k: &str| get(k).map_or(vec![], |v| v.split(';').map(|r| r.split(',').map(str::to_string).collect::<Vec<_>>()).collect());
    let f = |s: &String| s.parse::<f64>().unwrap();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let read = |p: &str| std::fs::read(format!("{root}spec/{p}")).unwrap();
    let mut w = World::new(serde_json::from_slice(&read("materials.json")).unwrap());
    let areas = get("area").unwrap_or_default();
    let areas: Vec<&str> = areas.split(',').filter(|a| !a.is_empty()).collect();
    let room = scene::Room::with(&areas);
    scene::load(&mut w, &room);
    let brain = get("brain").map(|b| Brain::read(&std::fs::read(b).unwrap()).unwrap());
    for r in rows("people") {
        let d: PersonDef = serde_json::from_slice(&read(&format!("people/{}.json", r[3]))).unwrap();
        let i = person::spawn(&mut w, Arc::new(d), v3(f(&r[0]), r.get(5).map_or(0.0, f), f(&r[1])), f(&r[2]));
        w.people[i].set_brain(brain.clone());
        if r.len() > 4 { let mut b = w.people[i].clone(); b.set_tone(&mut w, 0.0); w.people[i] = b; }
    }
    let hz = 1.0 / w.rates.h;
    if a.iter().any(|x| x == "armed") {
        use sim::gun::{self, gunmech};
        let spec = Arc::new(gunmech::Spec::pistol());
        let mech = gunmech::Pistol::new(spec.clone(), 1).with_magazine(gunmech::Magazine::loaded(&spec, 15, 1)).with_hammer_cocked().with_chambered(gunmech::Round::live(0.7));
        let at = w.origin(w.people[0].seg[CHEST]) + rot_y(f(&rows("people")[0][2])) * V3::Z * 0.5;
        let g = gun::add(&mut w, mech, at, Q::IDENTITY);
        let target = w.origin(w.people[1].seg[CHEST]);
        person::shooter::arm(&mut w, 0, g, &[], person::shooter::Order::at(target, 1.0));
    }
    let take: serde_json::Value = get("take").map_or(serde_json::Value::Null, |f| serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap());
    let of = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0);
    for r in take["people"].as_array().unwrap_or(&vec![]) {
        let id = r["id"].as_str().unwrap();
        let i = person::spawn(&mut w, Arc::new(serde_json::from_slice(&read(&format!("people/{id}.json"))).unwrap()), v3(of(&r["at"][0]), of(&r["at"][1]), of(&r["at"][2])), of(&r["yaw"]));
        w.people[i].set_brain(brain.clone().or_else(|| Brain::read(&std::fs::read(format!("{root}web/public/assets/brain.bin")).unwrap())));
        if let Ok(b) = std::fs::read(format!("{root}web/public/assets/people/soft/{id}.cage")) { sim::soft::dress(&mut w, i, &b); }
        if let Some(n) = r["armed"].as_u64() { sim::play::arm(&mut w, i, n as usize, 0); }
    }
    for _ in 0..(if take.is_null() { num("settle", 1.0) } else { take["settle"].as_f64().unwrap_or(1.2) } / w.rates.h) as u64 { w.step(); }
    let art = Art::load(&format!("{root}web/public/assets"), &["p01"]);
    let mut acts: Vec<(f64, Input)> = rows("shots").iter().map(|r| { let v: Vec<f64> = r.iter().map(f).collect(); (v[0], Input { kind: 100, a: [0.0, v[1], v[2], v[3], v[4] - v[1], v[5] - v[2], v[6] - v[3], 0.0] }) }).collect();
    acts.extend(rows("shoves").iter().map(|r| {
        let v: Vec<f64> = r.iter().map(f).collect();
        let b = w.people[v[1] as usize].seg[v[2] as usize];
        let x = w.kin[b as usize].x;
        (v[0], Input { kind: 9, a: [b as f64, x.x, x.y, x.z, v[3], v[4], v[5], 0.0] })
    }));
    acts.extend(rows("walk").iter().map(|r| { let v: Vec<f64> = r.iter().map(f).collect(); (v[0], Input { kind: 1, a: [v[1], v[2], v[3], v[4], v[5], 0.0, 0.0, 0.0] }) }));
    for r in rows("drag") {
        let v: Vec<f64> = r.iter().map(f).collect();
        let b = w.people[v[2] as usize].seg[v[3] as usize];
        let x = w.kin[b as usize].x;
        acts.push((v[0], Input { kind: 6, a: [b as f64, x.x, x.y, x.z, 900.0, 0.0, 0.0, 0.0] }));
        let n = ((v[1] - v[0]) * 60.0) as usize;
        for k in 1..=n { let t = k as f64 / n as f64; let q = x + (v3(v[4], v[5], v[6]) - x) * t; acts.push((v[0] + (v[1] - v[0]) * t, Input { kind: 7, a: [q.x, q.y, q.z, 0.0, 0.0, 0.0, 0.0, 0.0] })); }
        acts.push((v[1] + 0.02, Input { kind: 8, a: [0.0; 8] }));
    }
    let mut on: Vec<Option<(usize, usize)>> = vec![None; acts.len()];
    for a in take["acts"].as_array().unwrap_or(&vec![]) {
        let kind = match a["do"].as_str().unwrap() { "walk" => 1, "aim" => 2, "trigger" => 3, "reload" => 4, "drop" => 5, "shot" => 100, x => panic!("{x}?") };
        let (at, sits) = (&a["at"], a["at"]["who"].is_u64());
        let p = if sits { &at["off"] } else { at };
        let mut args = vec![of(&a["who"])];
        if !at.is_null() { args.extend((0..3).map(|k| of(&p[k]))); }
        args.extend(a["args"].as_array().unwrap_or(&vec![]).iter().map(of));
        args.resize(8, 0.0);
        let mut t = of(&a["t"]);
        loop {
            acts.push((t, Input { kind, a: args.clone().try_into().unwrap() }));
            on.push(sits.then(|| (at["who"].as_u64().unwrap() as usize, at["seg"].as_u64().unwrap() as usize)));
            t += 1.0 / 60.0;
            if !a["to"].is_number() || t >= of(&a["to"]) { break; }
        }
    }
    let mut acts: Vec<(u64, Input, Option<(usize, usize)>)> = acts.into_iter().zip(on).map(|((t, i), on)| ((t * hz).round() as u64, i, on)).collect();
    acts.sort_by_key(|a| a.0);
    let (cw, ch, cols, n) = (640usize, 440usize, (num("pics", 24.0) as usize).min(6), num("pics", 24.0) as usize);
    let (from, secs) = (num("from", 0.0), a[2].parse::<f64>().unwrap());
    let c = get("at").map_or(V3::ZERO, |v| { let p: Vec<f64> = v.split(',').map(|x| x.parse().unwrap()).collect(); v3(p[0], p.get(2).copied().unwrap_or(0.9), p[1]) });
    let (yaw, tilt, tall) = (num("yaw", 0.3), num("tilt", 0.75), num("tall", 6.0));
    let fov = 0.3;
    let far = tall / (2.0 * libm::tan(fov * 0.5));
    let mut film = Film::new(cw, ch, c + v3(sin(yaw) * cos(tilt), sin(tilt), cos(yaw) * cos(tilt)) * far, c, fov);
    let hulls: Vec<(Vec<V3>, Vec<[usize; 3]>)> = w.colliders.iter().map(|c| {
        let pts: Vec<V3> = match (&c.half, &c.verts) { (Some(h), _) => (0..8).map(|i| v3(if i & 1 > 0 { h.x } else { -h.x }, if i & 2 > 0 { h.y } else { -h.y }, if i & 4 > 0 { h.z } else { -h.z })).collect(), (_, Some(v)) if v.len() < 40 => v.to_vec(), _ => vec![] };
        let t = if pts.len() > 3 { faces(&pts) } else { vec![] };
        (pts, t)
    }).collect();
    let skins: Vec<Vec<Vec<[usize; 3]>>> = w.people.iter().map(|p| (0..SEGS).map(|i| faces(&p.def.hulls[NAMES[i]].iter().map(|p| arr(*p)).collect::<Vec<_>>())).collect()).collect();
    let mut p = Play::new(w);
    let mut sheet = vec![0u8; cw * cols * ch * (n / cols) * 3];
    let begun = p.world.tick;
    let stood: Vec<V3> = p.world.kin.iter().map(|k| k.x).collect();
    // When each thing on a table was first knocked, and each person's hips came down: enough to compare many plays without looking.
    let mut knocked: Vec<Option<f64>> = vec![None; stood.len()];
    let mut sat: Vec<Option<f64>> = vec![None; p.world.people.len()];
    let mut audit: Option<(f64, usize, usize, audit::Audit)> = None;
    let audits = get("audit").is_some();
    let hands = get("hands").is_some();
    let mut run = |p: &mut Play, to: f64| {
        let to = (to * hz) as u64;
        while p.world.tick - begun < to {
            while acts.first().map_or(false, |x| x.0 <= p.world.tick - begun) {
                let (_, mut x, on) = acts.remove(0);
                if let Some((who, seg)) = on { let c = p.world.kin[p.world.people[who].seg[seg] as usize].x; for k in 0..3 { x.a[1 + k] += c[k]; } }
                p.input(x);
            }
            p.run(1);
            let w = &mut p.world;
            for e in w.events.iter().filter(|e| matches!(e.kind, sim::events::MUZZLE | sim::events::BULLET_HIT | sim::events::WOUND)) {
                let on = match (e.kind, w.bodies.get(e.b as usize).map(|b| b.tag)) {
                    (sim::events::WOUND, _) => format!("in person {} {}", e.a, NAMES[e.p[0] as usize]),
                    (sim::events::BULLET_HIT, Some(tag)) => format!("on {tag:?}"),
                    _ => String::new(),
                };
                if audits && audit.is_none() && e.kind == sim::events::WOUND { audit = Some(((e.tick - begun) as f64 / hz, e.a as usize, (e.p[0] as usize >= 10) as usize, audit::Audit::default())); }
                println!("{:.3} s  {} at ({:.2} {:.2} {:.2}) {on}", (e.tick - begun) as f64 / hz, ["shot", "", "strikes", "", "", "", "wound"][e.kind as usize - 4], e.pos.x, e.pos.y, e.pos.z);
            }
            w.events.clear();
            if (w.tick - begun) % 60 > 0 { continue; }
            let t = (w.tick - begun) as f64 / hz;
            if hands { for (i, q) in w.people.iter().enumerate() { for x in q.instinct.iter().map(|d| d.tell(q, w)).flat_map(|t| t.split(" | ").filter(|h| h.contains(" off ")).map(str::to_string).collect::<Vec<_>>()) { println!("hand {t:.2} s  {i} {x}"); } } }
            if let Some((_, who, _, a)) = &mut audit { a.look(t, &w.people[*who], w); }
            for (b, was) in stood.iter().enumerate().filter(|(b, _)| matches!(w.bodies[*b].tag, sim::body::Tag::Prop(_))) { if knocked[b].is_none() && (w.kin[b].x - *was).length() > 0.03 { knocked[b] = Some(t); } }
            for (i, q) in w.people.iter().enumerate() { if sat[i].is_none() && w.kin[q.seg[0] as usize].x.y < 0.45 { sat[i] = Some(t); } }
        }
    };
    for k in 0..n {
        let t = from + (secs - from) * k as f64 / (n - 1) as f64;
        run(&mut p, t);
        let w = &p.world;
        if let Some(who) = get("follow") { let x = w.kin[w.people[who.parse::<usize>().unwrap()].seg[0] as usize].x; let to = v3(x.x, 0.85, x.z); film.eye += to - film.look; film.look = to; }
        film.begin();
        let out = !areas.is_empty();
        if out { film.sky(); }
        for (i, c) in w.colliders.iter().enumerate().filter(|(i, c)| c.alive && hulls.get(*i).is_some_and(|h| !h.1.is_empty()) && (c.body == 0 || matches!(w.bodies[c.body as usize].tag, sim::body::Tag::Prop(_)))) {
            let pose = w.collider_pose(c);
            let (pts, tri) = &hulls[i];
            let q: Vec<V3> = pts.iter().map(|&x| pose.transform_point(x)).collect();
            let lo = q.iter().fold(9.0f64, |m, x| m.min(x.y));
            let top = q.iter().fold(-9.0f64, |m, x| m.max(x.y));
            let stuff = sim::damage::stuff(c.mat);
            if out {
                let cut = num("cut", 3.2);
                if c.body == 0 && (lo > cut || stuff.is_glass()) { continue; }
                let hue = if c.body != 0 { [0.9, 0.45, 0.2] } else if top < 0.03 { [0.42, 0.42, 0.44] } else { [0.70, 0.62, 0.55] };
                for t in tri { film.tri(t.map(|i| v3(q[i].x, if c.body == 0 { q[i].y.min(cut) } else { q[i].y }, q[i].z)), hue, true, 0.0); }
                continue;
            }
            if c.body == 0 && (lo > if q[0].x > 3.0 && q[0].z < -1.9 { 2.2 } else { 1.2 } || top < 0.03) { continue; }
            // What reaches the ceiling is cut off at the shin.
            let cut = if c.body == 0 && top > 1.9 { 0.35 } else { 9.0 };
            for t in tri { film.tri(t.map(|i| v3(q[i].x, q[i].y.min(cut), q[i].z)), [0.66, 0.63, 0.56], true, 0.0); }
        }
        for (q, t) in w.people.iter().zip(&skins) { if q.def.id == "p01" { film.body(w, q, &art, &[]); } else { film.person(w, q, t); } }
        if out {
            for c in w.debris.chips.iter().filter(|c| c.alive) {
                let (x, r) = c.pose(w, 0.0);
                let (pts, hue) = match &c.glass { Some(g) => (g.hull().verts, [0.35, 0.75, 0.85]), None => ((0..4).map(|i| v3([1.0, -1.0, 0.0, 0.0][i], [-0.7, -0.7, -0.7, 1.0][i], [-0.6, -0.6, 1.0, 0.0][i]) * 0.008).collect(), [0.75, 0.3, 0.2]) };
                if pts.len() > 3 { for t in faces(&pts) { film.tri(t.map(|i| x + r * pts[i]), hue, true, 0.0); } }
            }
            for c in &w.gas.clouds {
                let r = (c.spread.trace() / 3.0).sqrt();
                film.haze(c.now(w.tick, w.rates.h).0, r, 1.0 - (-c.area / (2.0 * PI * r * r)).exp(), if c.of == sim::gas::SMOKE { [0.93, 0.93, 0.95] } else { [0.80, 0.72, 0.64] });
            }
        }
        let px = film.frame();
        for y in 0..ch { let d = ((k / cols * ch + y) * cw * cols + k % cols * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&px[y * cw * 3..(y + 1) * cw * 3]); }
        for (i, q) in w.people.iter().enumerate().filter(|_| get("quiet").is_none()) {
            let c = q.com(w).0;
            if get("limbs").is_some() && i > 0 {
                let c = |j: usize| w.joints[q.joint[j] as usize].c * 57.3;
                let m = |j: usize| &q.muscles[j];
                let sum = |f: &dyn Fn(usize) -> V3| { let s = (0..3).fold(V3::ZERO, |a, j| a + f(j)); format!("({:.0} {:.0} {:.0})", s.x, s.y, s.z) };
                println!("      trunk is {} told {} wanted {} share {:.2} jolt {} | pain {:.2} awake {:.2} vigor {:.2} lost {:.0} | knees {:.0} {:.0} stand {:.2} {:.2} load {:.2} {:.2}", sum(&c), sum(&|j| m(j).over * 57.3), sum(&|j| m(j).want * 57.3), m(1).over_w.x, sum(&|j| m(j).jolt * 57.3), q.harm.pain, q.harm.awake, q.vigor, q.harm.lost, c(14).x, c(18).x, q.stand[0], q.stand[1], q.load[16] + q.load[17], q.load[20] + q.load[21]);
            }
            if get("legs").is_some() && i > 0 {
                for j in [13, 14, 17, 18] { let m = &q.muscles[j]; print!("  {j}: is {:.0} y {:.0} z {:.0} told y {:.0} told {:.0} wanted {:.0} share {:.2} stiff {:.2} jolt {:.2} |", w.joints[q.joint[j] as usize].c.x * 57.3, w.joints[q.joint[j] as usize].c.y * 57.3, w.joints[q.joint[j] as usize].c.z * 57.3, m.over.y * 57.3, m.over.x * 57.3, m.want.x * 57.3, m.over_w.x, m.stiff.x, m.jolt.x); }
                let at = |i: u32| match w.bodies[i as usize].tag { sim::body::Tag::Segment { person, seg } => format!("{person}/{}", NAMES[seg as usize]), t => format!("{t:?}") };
                let legs = (14..22).map(|s| q.seg[s]).collect::<Vec<_>>();
                for &c in &w.active { let c = &w.pairs[c as usize]; if legs.contains(&c.a) || legs.contains(&c.b) { print!("{} on {} {:.0} N, ", at(c.a), at(c.b), c.load() / w.rates.h); } }
                println!("strain {:.2} tone {:.2}", q.strain, q.tone);
            }
            if get("arms").is_some() && i > 0 {
                let at = |i: u32| match w.bodies[i as usize].tag { sim::body::Tag::Segment { person, seg } => format!("{person}/{}", NAMES[seg as usize]), t => format!("{t:?}") };
                for j in if get("arms").as_deref() == Some("l") { 5..9 } else { 9..13 } { let (m, c) = (&q.muscles[j], w.joints[q.joint[j] as usize].c * 57.3); print!("  {}: is ({:.0} {:.0} {:.0}) told ({:.0} {:.0} {:.0}) push ({:.0} {:.0} {:.0}) |", NAMES[j + 1], c.x, c.y, c.z, m.over.x * 57.3, m.over.y * 57.3, m.over.z * 57.3, m.push.x, m.push.y, m.push.z); }
                let arms = (10..14).map(|s| q.seg[s]).collect::<Vec<_>>();
                for &c in &w.active { let c = &w.pairs[c as usize]; if arms.contains(&c.a) || arms.contains(&c.b) { print!("{} on {} {:.0} N, ", at(c.a), at(c.b), c.load() / w.rates.h); } }
                println!();
            }
            println!("{t:.2} s  {i} at ({:.2} {:.2} {:.2}) wants ({:.1} {:.1}) crouch {:.1}  {}", c.x, c.y, c.z, q.cmd.vel[0], q.cmd.vel[1], q.cmd.crouch, q.instinct.as_ref().map_or(String::new(), |d| d.tell(q, w)));
        }
    }
    for (b, was) in stood.iter().take(p.world.bodies.len()).enumerate() {
        let sim::body::Tag::Prop(i) = p.world.bodies[b].tag else { continue };
        let far = (p.world.kin[b].x - *was).length();
        if far > 0.15 { println!("moved {} {far:.2} m from {:.2} s", room.props[i as usize].id, knocked[b].unwrap_or(0.0)); }
    }
    for (i, t) in sat.iter().enumerate() { println!("person {i} {}", t.map_or("stays up".into(), |t| format!("is down at {t:.2} s"))); }
    if let Some((hit, _, side, a)) = &audit { a.tell(*hit, *side); }
    let mut o = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * n / cols), "-i", "-", "-q:v", "3", &a[1]]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    o.stdin.take().unwrap().write_all(&sheet).unwrap();
    o.wait().unwrap();
}
