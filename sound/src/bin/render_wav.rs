//! render_wav events.json out.wav
//!
//! { "duration": 3, "rate": 48000, "seed": 1, "scale": 1 | [[t_heard, scale], ...],
//!   "room": null | "path.json" | {...}, "areas": ["web/areas/street/area.json" | {...}, ...],
//!   "listener": {"pos":[],"fwd":[],"up":[]} | [[t_heard, px,py,pz, fx,fy,fz], ...],
//!   "raw": false, "tone": true, "ear": true, "people": 2 | [{"id":0,"height":1.8,"mass":80,"female":false}], "panes_broken": [],
//!   "gun_sounds": ["sear_break", ...], "props": [body id of each prop of the room],
//!   "bodies": [{"id":1,"mat":"steel","mass":1,"half":[],"hollow":false,"mesh":"screw"}],
//!   "events": [[kind, t, idA, idB, matA, matB, px,py,pz, nx,ny,nz, p0,p1,p2,p3], ...] }
//!
//! Materials may be given by name. `raw` writes pascal at the ears with no ear model,
//! `dry` pascal at one meter from the sources with no room and no ears; without `ear`
//! the mix is written before the overloaded ear bends it.

use sound::engine::{Engine, EVENT};
use sound::json::Json;
use sound::objects::{Inside, Known};
use sound::score::contact_named;
use sound::things::named;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: render_wav events.json out.wav");
        std::process::exit(2);
    }
    if let Err(e) = run(&args[1], &args[2]) {
        eprintln!("render_wav: {e}");
        std::process::exit(1);
    }
}

fn run(from: &str, to: &str) -> Result<(), String> {
    let doc = Json::parse(&std::fs::read_to_string(from).map_err(|e| format!("{from}: {e}"))?)?;
    let sr = doc.get("rate").f32_or(48_000.0);
    let mut e = Engine::new(doc.get("seed").f32_or(1.0) as u64, sr);
    match doc.get("room") {
        Json::Null => {}
        Json::Str(path) => e.set_room(&std::fs::read_to_string(path).map_err(|x| format!("{path}: {x}"))?)?,
        inline => e.set_room(&write(inline))?,
    }
    for (slot, area) in doc.get("areas").arr().iter().enumerate() {
        match area {
            Json::Str(path) => e.set_area(slot, &std::fs::read_to_string(path).map_err(|x| format!("{path}: {x}"))?)?,
            inline => e.set_area(slot, &write(inline))?,
        }
    }
    e.dry = doc.get("dry").is_true();
    e.raw = e.dry || doc.get("raw").is_true();
    e.tone_on = *doc.get("tone") != Json::Bool(false);
    e.ear_on = *doc.get("ear") != Json::Bool(false);
    let people = doc.get("people");
    e.set_people(if people.arr().is_empty() { people.f32_or(2.0) } else { people.arr().len() as f32 });
    for p in people.arr() {
        e.persons.insert(p.get("id").f32_or(0.0) as i32, (p.get("height").f32_or(1.75), p.get("mass").f32_or(75.0), p.get("female").is_true()));
    }
    let l = doc.get("listener");
    let track: Vec<[f32; 7]> = l.arr().iter().filter_map(|p| p.floats().try_into().ok()).collect();
    if let Some(p) = l.get("pos").vec3() {
        e.set_listener(p, l.get("fwd").vec3().unwrap_or([1.0, 0.0, 0.0]), l.get("up").vec3().unwrap_or([0.0, 1.0, 0.0]));
    }
    for (i, n) in doc.get("gun_sounds").arr().iter().enumerate() {
        e.gun_sounds.insert((-1, i as i32), contact_named(n.str()));
    }
    for i in doc.get("panes_broken").floats() {
        e.set_pane(i as usize, true);
    }
    for (i, id) in doc.get("props").floats().into_iter().enumerate() {
        if let Some(k) = e.prop(i).copied() {
            e.known.insert(id as i32, k);
        }
    }
    for b in doc.get("bodies").arr() {
        let known = Known {
            mat: e.mats.id(b.get("mat").str()),
            mass: b.get("mass").f32_or(0.1),
            half: b.get("half").vec3().unwrap_or([0.05; 3]),
            inside: if b.get("hollow").is_true() { Inside::Empty } else { Inside::Solid },
            thing: named(b.get("mesh").str()),
        };
        e.known.insert(b.get("id").f32_or(0.0) as i32, known);
    }
    for (i, r) in doc.get("events").arr().iter().enumerate() {
        let row = r.arr();
        if row.len() != EVENT {
            return Err(format!("event {i} has {} fields, expected {EVENT}", row.len()));
        }
        let mut ev = [0.0f32; EVENT];
        for (k, v) in row.iter().enumerate() {
            ev[k] = match v {
                Json::Num(n) => *n as f32,
                Json::Str(s) => e.mats.id(s) as f32,
                _ => return Err(format!("event {i} field {k} is not a number or material")),
            };
        }
        e.schedule(row[1].num().unwrap_or(0.0), ev);
    }
    let mut plan: Vec<(f32, f32)> = match doc.get("scale") {
        Json::Num(s) => vec![(0.0, *s as f32)],
        other => other.arr().iter().filter_map(|p| p.floats().try_into().ok()).map(|p: [f32; 2]| (p[0], p[1])).collect(),
    };
    plan.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(first) = plan.first().filter(|p| p.0 <= 0.0) {
        e.snap_time_scale(first.1);
    }
    let n = (doc.get("duration").f32_or(3.0) * sr) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    // The engine glides between speeds, which would leave the sound early after a slowdown and late after a speed-up.
    // Here the whole plan is known, so each block goes at the speed that brings the engine to where the film is.
    let pace = |t: f32| plan.iter().rev().find(|p| p.0 <= t).or(plan.first()).map_or(1.0, |p| p.1);
    let (mut at, mut film) = (0, e.now);
    while at < n {
        let end = (at + 128).min(n);
        let heard = at as f32 / sr;
        if let Some(p) = track.iter().rev().find(|p| p[0] <= heard).or(track.first()) {
            e.set_listener([p[1], p[2], p[3]], [p[4], p[5], p[6]], [0.0, 1.0, 0.0]);
        }
        let span = (end - at) as f32 / sr;
        let speed = pace(at as f32 / sr);
        film += speed as f64 * span as f64;
        let behind = (film - e.now) as f32 - speed * span;
        e.snap_time_scale(if speed < 5e-4 { speed } else { (speed + behind / 0.01).max(speed * 0.25) });
        e.render(&mut l[at..end], &mut r[at..end]);
        at = end;
    }
    std::fs::write(to, wav(&l, &r, sr as u32)).map_err(|x| format!("{to}: {x}"))?;
    if e.stats.dropped > 0 {
        eprintln!("{} events or voices dropped", e.stats.dropped);
    }
    Ok(())
}

fn wav(l: &[f32], r: &[f32], sr: u32) -> Vec<u8> {
    let bytes = (l.len() * 8) as u32;
    let mut o = Vec::with_capacity(bytes as usize + 64);
    o.extend(b"RIFF");
    o.extend((bytes + 50).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(18u32.to_le_bytes());
    o.extend(3u16.to_le_bytes());
    o.extend(2u16.to_le_bytes());
    o.extend(sr.to_le_bytes());
    o.extend((sr * 8).to_le_bytes());
    o.extend(8u16.to_le_bytes());
    o.extend(32u16.to_le_bytes());
    o.extend(0u16.to_le_bytes());
    o.extend(b"fact");
    o.extend(4u32.to_le_bytes());
    o.extend((l.len() as u32).to_le_bytes());
    o.extend(b"data");
    o.extend(bytes.to_le_bytes());
    for (a, b) in l.iter().zip(r) {
        o.extend(a.to_le_bytes());
        o.extend(b.to_le_bytes());
    }
    o
}

fn write(j: &Json) -> String {
    match j {
        Json::Null => "null".into(),
        Json::Bool(b) => b.to_string(),
        Json::Num(n) => n.to_string(),
        Json::Str(s) => format!("{s:?}"),
        Json::Arr(a) => format!("[{}]", a.iter().map(write).collect::<Vec<_>>().join(",")),
        Json::Obj(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{k:?}:{}", write(v))).collect::<Vec<_>>().join(",")),
    }
}
