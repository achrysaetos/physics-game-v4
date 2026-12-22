//! grip OUT.png: both hands closed round the pistol, seen from four sides, to judge where palms and fingers lie.
use sim::film::{art::Art, Film};
use sim::math::*;
use sim::person::{self, hands::*, *};
use sim::world::*;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = env!("CARGO_MANIFEST_DIR");
    let num = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}/../spec/people/p01.json")).unwrap()).unwrap();
    let id = person::spawn(&mut w, Arc::new(def.clone()), v3(30.0, 0.0, 0.0), 0.0);
    let s = Arc::new(gunmech::Spec::pistol());
    let mech = gunmech::Pistol::new(s.clone(), 1).with_magazine(gunmech::Magazine::loaded(&s, 16, 1)).with_hammer_cocked();
    let g = sim::gun::add(&mut w, mech, v3(0.0, 1.5, 0.0), Q::IDENTITY);
    let shape = w.guns[g].shape.clone();
    let mut curls = [LAX; 2];
    let up = v3(0.0, 0.95106, 0.30902);
    let mut hands = grip_pair(&[def.hand(0), def.hand(1)], &shape);
    // ON=slide|mag|palm shows the left hand on that instead.
    let all = person::handle::Grasps::new(&[def.hand(0), def.hand(1)], &shape);
    match std::env::var("ON").as_deref() { Ok("slide") => hands[0] = all.slide, Ok("mag") => hands[0] = all.mag, Ok("palm") => hands[0] = all.palm, _ => {} }
    for side in 0..2 {
        let (at, c) = &hands[side];
        if num(["L", "R"][side], 1.0) == 0.0 { continue; }
        curls[side] = *c;
        println!("{} wrist {:?} curls {:.2?}", ["left", "right"][side], at.translation, c);
        let mut place = |s: usize, at: Pose| { let b = w.people[id].seg[s] as usize; let com = w.bodies[b].com; let k = &mut w.kin[b]; k.q = at.rotation; k.rot = M3::from_quat(k.q); k.x = v3(0.0, 1.5, 0.0) + at.transform_point(com); };
        let h = [HAND_L, HAND_R][side];
        place(h, *at);
        // Forearm and upper arm in line behind the hand.
        let mut o = at.translation;
        for k in [h - 1, h - 2, h - 3] { o -= at.rotation * (def.joint(k + 1) - def.joint(k)); place(k, Pose::from_parts(o, at.rotation)); }
    }
    let _ = up;
    let art = Art::load(&format!("{root}/../web/public/assets"), &["p01"]);
    let (cw, ch) = (num("W", 640.0) as usize, num("H", 480.0) as usize);
    let mut sheet = vec![0u8; cw * 2 * ch * 2 * 3];
    let c = v3(0.0, 1.45, -0.01);
    let d = num("D", 0.55);
    for (n, dir) in [v3(1.0, 0.15, 0.35), v3(-1.0, 0.15, 0.35), v3(0.15, 0.5, -1.0), v3(-0.3, -0.35, 1.0)].iter().enumerate() {
        let mut f = Film::new(cw, ch, c + dir.normalize() * d, c, 0.42);
        f.begin();
        let p = w.people[id].clone();
        f.body_with(&w, &p, &art, &["top", "hair", "eyes", "corneas", "wet", "brows", "legs", "boots"], &curls);
        f.arms(&w, &art);
        for y in 0..ch { let o = ((n / 2 * ch + y) * cw * 2 + n % 2 * cw) * 3; sheet[o..o + cw * 3].copy_from_slice(&f.frame()[y * cw * 3..(y + 1) * cw * 3]); }
    }
    let ppm = "/tmp/grip.ppm";
    let mut out = format!("P6\n{} {}\n255\n", cw * 2, ch * 2).into_bytes();
    out.extend(sheet);
    std::fs::write(ppm, out).unwrap();
    std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-i", ppm, &a[1]]).status().unwrap();
}
