//! scene OUT.jpg SECONDS [key=value ...]: people in the real room, seen from above with the walls cut away; a sheet of 24 pictures, or pics= of them.
//! area=street[,yard] opens those places too, and shows the pieces and the smoke as well; at=x,z,y then also takes a height, and cut= is how high walls are shown there.
//! people=x,z,yaw,id[,limp[,height of the floor there]];...  drag=t0,t1,person,seg,x,y,z (pulls a segment to a point);...  armed (the first aims a pistol at the second)  shots=t,x,y,z,tx,ty,tz;...  shoves=t,person,seg,jx,jy,jz;...  brain=FILE  walk=t,person,vx,vz,heading,crouch;...  at=x,z  tall=METRES  yaw=  tilt=  from=
use sim::film::{art::Art, faces, Film};
use sim::math::*;
use sim::person::{self, *};
use sim::play::{Input, Play};
use sim::scene;
use sim::world::*;
use std::io::Write;
use std::sync::Arc;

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
    for _ in 0..(num("settle", 1.0) * hz) as u64 { w.step(); }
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
    acts.sort_by(|a, b| a.0.total_cmp(&b.0));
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
    let mut run = |p: &mut Play, to: f64| {
        let to = (to * hz) as u64;
        while p.world.tick - begun < to {
            while acts.first().map_or(false, |x| (x.0 * hz) as u64 <= p.world.tick - begun) { let x = acts.remove(0).1; p.input(x); }
            p.run(1);
        }
    };
    for k in 0..n {
        let t = from + (secs - from) * k as f64 / (n - 1) as f64;
        run(&mut p, t);
        let w = &p.world;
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
                film.haze(c.now(w), r, 1.0 - (-c.area / (2.0 * PI * r * r)).exp(), if c.of == sim::gas::SMOKE { [0.93, 0.93, 0.95] } else { [0.80, 0.72, 0.64] });
            }
        }
        let px = film.frame();
        for y in 0..ch { let d = ((k / cols * ch + y) * cw * cols + k % cols * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&px[y * cw * 3..(y + 1) * cw * 3]); }
        for (i, q) in w.people.iter().enumerate().filter(|_| get("quiet").is_none()) {
            let c = q.com(w).0;
            println!("{t:.2} s  {i} at ({:.2} {:.2} {:.2}) wants ({:.1} {:.1}) crouch {:.1}  {}", c.x, c.y, c.z, q.cmd.vel[0], q.cmd.vel[1], q.cmd.crouch, q.instinct.as_ref().map_or(String::new(), |d| d.tell(q, w)));
        }
    }
    let mut o = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * n / cols), "-i", "-", "-q:v", "3", &a[1]]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    o.stdin.take().unwrap().write_all(&sheet).unwrap();
    o.wait().unwrap();
}
