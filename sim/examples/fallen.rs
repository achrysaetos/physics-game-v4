//! fallen BRAIN OUT.bin [FALLS] [SEED]: people in the game's own world are knocked over in many ways and try to get up; how they lie
//! and sit meanwhile is kept for the practice of getting up (`dream --riser ... --fallen OUT.bin`). A row is the height of the
//! hips, their turn but for the heading (x y z w), and the joints, all f32. `SECS` is how long each is given (9), `TALK=1` tells of each.
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let brain = Brain::read(&std::fs::read(&a[1]).unwrap()).unwrap();
    let falls: usize = a.get(3).map_or(300, |x| x.parse().unwrap());
    let (secs, talk) = (std::env::var("SECS").map_or(9.0, |x| x.parse().unwrap()), std::env::var("TALK").is_ok());
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let (next, rows, ups, downs) = (AtomicUsize::new(0), Mutex::new(Vec::<f32>::new()), AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().unwrap().get() { s.spawn(|| loop {
        let k = next.fetch_add(1, Ordering::Relaxed);
        if k >= falls { break; }
        let mut r = Rng::new(k as u64 * 7919 + a.get(4).map_or(3, |x| x.parse().unwrap()));
        let who = ["shooter", "p01", "p02", "p03", "p04", "p05"][k % 6];
        let mut w = World::new(serde_json::from_slice(&std::fs::read(format!("{root}spec/materials.json")).unwrap()).unwrap());
        w.record_events = false;
        let c = w.mat("concrete");
        w.add_static_box(v3(30.0, 0.1, 30.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        let p = person::spawn(&mut w, Arc::new(serde_json::from_slice(&std::fs::read(format!("{root}spec/people/{who}.json")).unwrap()).unwrap()), V3::ZERO, 0.0);
        w.people[p].set_brain(Some(brain.clone()));
        if r.f() < 0.5 { sim::play::arm(&mut w, p, 15, 0); }
        if r.f() < 0.5 { let (v, d) = (r.range(0.3, 1.3), r.range(-PI, PI)); w.people[p].cmd.vel = [v * sin(d), v * cos(d)]; }
        let hz = 1.0 / w.rates.h;
        let from = r.range(0.6, 1.8);
        let d = r.range(-PI, PI);
        let trip = r.f() < 0.35;
        let push = v3(sin(d), 0.0, cos(d)) * if trip { r.range(50.0, 100.0) } else { r.range(120.0, 230.0) } / 0.2;
        let on: &[usize] = if trip { &[FOOT_L, FOOT_R] } else if r.f() < 0.3 { &[PELVIS] } else { &[CHEST] };
        let mut last = 0.0;
        let (mut got, mut fell, mut began, mut stood, mut tale) = (vec![], None, None, 0.0, String::new());
        for i in 0..(secs * hz) as u64 {
            let t = i as f64 / hz;
            last = t;
            if t > from + 0.3 { w.people[p].cmd.vel = [0.0; 2]; }
            for &s in on { let b = w.people[p].seg[s] as usize; w.kin[b].f = if t >= from && t < from + 0.2 { push } else { V3::ZERO }; }
            w.step();
            let q = &w.people[p];
            let high = w.origin(q.seg[PELVIS]).y / q.leg;
            if fell.is_none() && t > from && high < 0.4 { fell = Some(t); }
            if began.is_none() && fell.is_some() && q.life.as_ref().is_some_and(|l| l.rises()) { began = Some(t); }
            stood = if fell.is_some() && high > 0.9 { stood + 1.0 / hz } else { 0.0 };
            if talk && i % hz as u64 == 0 { let k = w.kin[q.seg[PELVIS] as usize].q * V3::Z; let u = w.kin[q.seg[PELVIS] as usize].q * V3::Y; tale += &format!(" {high:.1}{}", if u.y > 0.6 { '|' } else if k.y > 0.5 { '^' } else if k.y < -0.5 { 'v' } else { '>' }); }
            if stood > 1.0 { ups.fetch_add(1, Ordering::Relaxed); break; }
            if fell.is_some() && i % (0.4 * hz) as u64 == 0 && high < 0.6 && q.life.as_ref().is_some_and(|l| l.rises()) {
                let k = w.kin[q.seg[PELVIS] as usize].q;
                let tip = rot_y(-yaw_of(k)) * k;
                got.push(w.origin(q.seg[PELVIS]).y as f32);
                got.extend([tip.x, tip.y, tip.z, tip.w].map(|x| x as f32));
                got.extend(q.act.iter().map(|&(j, x)| w.joints[q.joint[j] as usize].c[x] as f32));
            }
        }
        if let (true, Some(f)) = (talk, fell) { println!("{k:3} {who:8} fell {f:.1} {} {tale}", if stood > 1.0 { format!("up in {:.1} s", last - 1.0 - began.unwrap()) } else { "DOWN".into() }); }
        downs.fetch_add(fell.is_some() as usize, Ordering::Relaxed);
        rows.lock().unwrap().extend(got);
    }); });
    let rows = rows.into_inner().unwrap();
    println!("{} poses, {} got up of {} who fell", rows.len() / (5 + sim::person::track::ACTS), ups.into_inner(), downs.into_inner());
    std::fs::write(&a[2], rows.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>()).unwrap();
}
