//! gait BRAIN [SECONDS]: how everyone walks on an open floor, against what people do. Each line is one person or, for the
//! first block, the mean of all six: steps, knees, trunk and arms once the walk is steady, and how it sets off.
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

const HZ: f64 = 6000.0;
const WAYS: [(&str, f64, f64); 6] = [("slow", 0.7, 0.0), ("walk", 1.3, 0.0), ("fast", 1.8, 0.0), ("left", 0.7, FRAC_PI_2), ("back", 0.7, PI), ("crouched", 0.8, 0.0)];

/// Speed m/s, step m, steps a minute, knee in the middle of stance and at most in swing, trunk ahead of upright, arm swing, all degrees; height of the toes in
/// swing and rise and fall of the hips, mm; highest foot of the first second, mm, slip of the standing foot, mm/s, and how often a minute one leg catches on the other.
#[derive(Default, Clone, Copy)]
struct Gait([f64; 12]);

fn walk(brain: &Brain, who: &str, (name, v, way): (&str, f64, f64), secs: f64) -> Option<Gait> {
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.rates = Rates::at(HZ);
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(60.0, 0.1, 60.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let me = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    w.people[me].set_brain(Some(brain.clone()));
    let dir = v3(sin(way), 0.0, cos(way));
    let (mut down, mut since, mut steps, mut mid, mut swing, mut toes) = ([true; 2], [0.0; 2], vec![], vec![], vec![], vec![]);
    let (mut lean, mut arm, mut hips, mut x, mut kick) = (vec![], [[9.0f64, -9.0]; 2], [9.0f64, -9.0], None, 0.0f64);
    let (mut knee, mut slid, mut high) = ([0.0f64; 2], (0.0f64, 0.0f64), [0.0f64; 2]);
    let every = (HZ / 100.0) as u64;
    let (mut caught, mut last) = (0, -1.0);
    for i in 0..(secs * HZ) as u64 {
        let t = i as f64 / HZ;
        let go = t > 1.0;
        w.people[me].cmd.vel = if go { [dir.x * v, dir.z * v] } else { [0.0; 2] };
        w.people[me].cmd.crouch = if name == "crouched" { 0.5 } else { 0.0 };
        w.step();
        if i % every != 0 { continue; }
        let p = &w.people[me];
        let leg = |b: u32| p.seg.iter().position(|x| *x == b).filter(|s| *s >= 14).map(|s| s < 18);
        let touch = w.active.iter().map(|i| &w.pairs[*i as usize]).any(|q| matches!((leg(q.a), leg(q.b)), (Some(a), Some(b)) if a != b) && q.load() / w.rates.h > 20.0);
        if touch && go { if t - last > 0.2 { caught += 1; } last = t; }
        let q = w.kin[p.seg[0] as usize].q;
        let y = w.origin(p.seg[0]);
        if y.y < 0.5 * p.leg { return None; }
        let bend = |j: usize| w.joints[p.joint[j] as usize].c[0].abs();
        let steady = t > 3.5;
        if steady && x.is_none() { x = Some((t, y)); }
        for s in 0..2 {
            let (f, toe) = ([FOOT_L, FOOT_R][s], [TOES_L, TOES_R][s]);
            let at = w.origin(p.seg[f]);
            let on = p.load[f] + p.load[toe] > 0.03;
            let ground = 0.08;
            if go && t < 2.5 { kick = kick.max(at.y - ground); }
            if on != down[s] && t - since[s] > 0.08 {
                (down[s], since[s]) = (on, t);
                if steady && on { steps.push(t); swing.push(knee[s]); toes.push(high[s]); }
                (knee[s], high[s]) = (0.0, 0.0);
            }
            if !on { knee[s] = knee[s].max(bend(15 + 4 * s - 1).to_degrees()); high[s] = high[s].max(w.origin(p.seg[toe]).y); }
            if steady && down[s] && !down[1 - s] && (at - y).dot(dir).abs() < 0.08 { mid.push(bend(15 + 4 * s - 1).to_degrees()); }
            // How fast the soles move over the floor, by the weight on them.
            for b in [f, toe] { if steady { let at = w.origin(p.seg[b]); let v = w.point_vel(p.seg[b], v3(at.x, p.balance.floor, at.z)); slid.0 += p.load[b] * v3(v.x, 0.0, v.z).length(); slid.1 += p.load[b]; } }
            if steady { let c = w.joints[p.joint[[6, 10][s]] as usize].c[0].to_degrees(); arm[s] = [arm[s][0].min(c), arm[s][1].max(c)]; }
        }
        if steady {
            hips = [hips[0].min(y.y), hips[1].max(y.y)];
            let up = w.kin[p.seg[CHEST] as usize].q * V3::Y;
            lean.push((rot_y(-yaw_of(q)) * up).z.asin().to_degrees());
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let y = w.origin(w.people[me].seg[0]);
    let (t0, x0) = x?;
    let pace = if steps.len() > 1 { 60.0 * (steps.len() - 1) as f64 / (steps[steps.len() - 1] - steps[0]) } else { 0.0 };
    Some(Gait([(y - x0).dot(dir) / (secs - t0), (y - x0).dot(dir) / (secs - t0) * 60.0 / pace.max(1.0), pace, mean(&mid), mean(&swing), mean(&lean), 0.5 * (arm[0][1] - arm[0][0] + arm[1][1] - arm[1][0]), 1000.0 * mean(&toes), 1000.0 * (hips[1] - hips[0]), 1000.0 * kick, 1000.0 * slid.0 / slid.1.max(1e-9), 60.0 * caught as f64 / (secs - 1.0)]))
}

/// Asked to face `by` from where it stands: how far the hips, the left and the right foot are off four seconds later, degrees, and how far it wandered, m.
fn round(brain: &Brain, who: &str, by: f64) -> [f64; 4] {
    let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.rates = Rates::at(HZ);
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(60.0, 0.1, 60.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let me = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    w.people[me].set_brain(Some(brain.clone()));
    let yaw = |w: &World, b: usize| { let d = w.kin[w.people[me].seg[b] as usize].q * V3::Z; d.x.atan2(d.z) };
    let start = [0, FOOT_L, FOOT_R].map(|b| yaw(&w, b));
    for i in 0..(5.0 * HZ) as u64 { if i as f64 > HZ { w.people[me].cmd.heading = by; } w.step(); }
    let y = w.origin(w.people[me].seg[0]);
    let off = |k: usize, b: usize| { let d = yaw(&w, b) - start[k] - by; d.sin().atan2(d.cos()).to_degrees() };
    [off(0, 0), off(1, FOOT_L), off(2, FOOT_R), y.x.hypot(y.z)]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let brain = Brain::read(&std::fs::read(&a[1]).unwrap()).unwrap();
    let secs: f64 = a.get(2).map_or(8.0, |x| x.parse().unwrap());
    let who = ["p01", "p02", "p03", "p04", "p05", "shooter"];
    let all: Vec<Vec<Option<Gait>>> = std::thread::scope(|s| { let h: Vec<_> = who.iter().map(|p| { let b = &brain; s.spawn(move || WAYS.iter().map(|x| walk(b, p, *x, secs)).collect()) }).collect(); h.into_iter().map(|h| h.join().unwrap()).collect() });
    println!("{:>17} | speed | step | /min | knee mid | swing | lean | arms | toes | bob | kick | slip | catch", "");
    let line = |name: &str, g: &Gait| { let g = g.0; println!("{name:>17} | {:>5.2} | {:.2} | {:>4.0} | {:>8.0} | {:>5.0} | {:>4.0} | {:>4.0} | {:>4.0} | {:>3.0} | {:>4.0} | {:>4.0} | {:>5.0}", g[0], g[1], g[2], g[3], g[4], g[5], g[6], g[7], g[8], g[9], g[10], g[11]); };
    println!("{:>17} |  1.30 | 0.70 |  112 |       10 |    60 |    3 |   30 |   60 |  40 |  150 |    0 |     0", "people at 1.3");
    for (i, w) in WAYS.iter().enumerate() {
        let ok: Vec<&Gait> = all.iter().filter_map(|p| p[i].as_ref()).collect();
        let mut m = Gait::default();
        for g in &ok { for k in 0..12 { m.0[k] += g.0[k] / ok.len() as f64; } }
        line(&format!("{} {}/6", w.0, ok.len()), &m);
    }
    for (p, g) in who.iter().zip(&all) { match &g[1] { Some(g) => line(&format!("walk {p}"), g), None => println!("{:>17} | falls", format!("walk {p}")) } }
    println!("asked to face another way: hips, left foot, right foot off, degrees; wandered, m");
    for by in [0.5, 1.0, 1.7, 3.0, -1.0, -1.7] {
        let r: Vec<String> = std::thread::scope(|s| { let h: Vec<_> = who.iter().map(|p| { let b = &brain; s.spawn(move || round(b, p, by)) }).collect(); h.into_iter().map(|h| { let x = h.join().unwrap(); format!("{:>4.0} {:>4.0} {:>4.0} {:.2}", x[0], x[1], x[2], x[3]) }).collect() });
        println!("{by:>5.1} | {}", r.join(" | "));
    }
}
