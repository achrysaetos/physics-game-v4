//! aiming BRAIN [SECONDS [WHO SITUATION]]: all six people stand, walk, crouch, swing and shoot with a pistol held out. Who stays up, how upright the chest is, how the feet and knees behave, how steady the muzzle is.
//! With WHO and SITUATION, that one run in steps of 0.2 s.
use sim::gun::{self, gunmech};
use sim::math::*;
use sim::person::{self, shooter::Order, *};
use sim::world::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq)]
enum What { Level, Up, Down, Left, Right, Swing, Pairs, Walk, Strafe, Crouch, Push }
use What::*;
const ALL: [What; 11] = [Level, Up, Down, Left, Right, Swing, Pairs, Walk, Strafe, Crouch, Push];

#[derive(Default, Clone, Debug)]
struct Got { fell: Option<f64>, lean: f64, most: f64, knee: f64, slip: f64, sway: f64, spin: f64, off: f64, n: f64, n_off: f64 }

fn run(brain: &Option<Brain>, who: &str, what: What, secs: f64, trace: bool) -> Got {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(60.0, 0.1, 60.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let id = person::spawn(&mut w, Arc::new(d), V3::ZERO, 0.0);
    w.people[id].set_brain(brain.clone());
    let spec = Arc::new(gunmech::Spec::pistol());
    let mech = gunmech::Pistol::new(spec.clone(), 1).with_magazine(gunmech::Magazine::loaded(&spec, 16, 1)).with_hammer_cocked().with_chambered(gunmech::Round::live(0.7));
    let g = gun::add(&mut w, mech, v3(0.0, 1.2, 0.5), Q::IDENTITY);
    let at = |yaw: f64, pitch: f64| v3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch)) * 7.0;
    let eye = w.origin(w.people[id].seg[CHEST]) + V3::Y * 0.15;
    let way = |t: f64| match what { Up => (0.0, 0.8), Down => (0.0, -0.95), Left => (0.7, 0.0), Right => (-0.7, 0.0), Swing => [(0.35, 0.0), (-0.45, 0.1), (0.1, -0.5), (-0.2, 0.4)][(t / 1.2) as usize % 4], _ => (0.0, 0.0) };
    person::shooter::arm(&mut w, id, g, &[], Order::at(eye + at(way(0.0).0, way(0.0).1), 1.0));
    let hz = 1.0 / w.rates.h;
    let mut o = Got::default();
    let mut last = [V3::ZERO; 2];
    let mut mid: Vec<V3> = vec![];
    for i in 0..(secs * hz) as u64 {
        let t = i as f64 / hz;
        let c0 = w.people[id].com(&w).0;
        {
            let from = v3(c0.x * matches!(what, Walk | Strafe) as u8 as f64, eye.y, c0.z * matches!(what, Walk | Strafe) as u8 as f64);
            let (y, q) = way(t);
            let target = from + at(y, q);
            let p = &mut w.people[id];
            p.cmd.crouch = if what == Crouch { ((t - 1.0) / 0.7).clamp(0.0, 0.8) } else { 0.0 };
            p.cmd.vel = match what { Walk if t > 1.0 && t < secs - 2.0 => [0.0, 1.2], Strafe if t > 1.0 && t < secs - 2.0 => [0.7, 0.0], _ => [0.0; 2] };
            if matches!(what, Walk | Strafe) && t >= secs - 2.0 && t < secs - 2.0 + 1.0 / hz { p.cmd.anchor = [c0.x, c0.z]; }
            if let Some(s) = p.shooter.as_mut() { s.order.target = target; s.order.trigger = what == Pairs && t > 1.5 && (t % 1.5) % 0.2 < 0.1 && t % 1.5 < 0.4; }
            let chest = p.seg[CHEST] as usize;
            w.kin[chest].f = if what == Push && t % 4.0 > 2.0 && t % 4.0 < 2.2 { let a = (t / 4.0).floor() * 1.7; v3(sin(a), 0.0, cos(a)) * 200.0 } else { V3::ZERO };
        }
        w.step();
        if i % 60 == 0 {
            let p = &w.people[id];
            let up = (w.kin[p.seg[CHEST] as usize].q * V3::Y).y;
            if w.origin(p.seg[0]).y < 0.55 * p.leg { o.fell = Some(t); break; }
            let feet = [FOOT_L, FOOT_R].map(|s| w.origin(p.seg[s]));
            if trace && i % 1200 == 0 {
                let mid = (feet[0] + feet[1]) * 0.5;
                let (m, dir) = w.guns[g].bore(&w);
                let to = (p.shooter.as_ref().unwrap().order.target - m).normalize();
                let deg = |x: f64| x * 57.3;
                let j = |k: usize| deg(w.joints[p.joint[k] as usize].c.x);
                println!("{t:5.2} hips {:.2} m | centre of mass from feet {:5.0} {:5.0} mm | load {:.2} {:.2} | feet at {:5.0} {:5.0}, {:5.0} {:5.0} | knees {:4.0} {:4.0} hip {:4.0} {:4.0} ankle {:4.0} {:4.0} | chest {:4.0} | muzzle yaw {:5.1} pitch {:5.1}", w.origin(p.seg[0]).y, (c0.x - mid.x) * 1e3, (c0.z - mid.z) * 1e3, p.load[FOOT_L], p.load[FOOT_R], feet[0].x * 1e3, feet[0].z * 1e3, feet[1].x * 1e3, feet[1].z * 1e3, j(14), j(18), j(13), j(17), j(15), j(19), deg(libm::atan2((w.kin[p.seg[CHEST] as usize].q * V3::Z).y, 1.0)), deg(libm::atan2(dir.x, dir.z) - libm::atan2(to.x, to.z)), deg(libm::asin(dir.normalize().y) - libm::asin(to.y)));
            }
            if t > 1.5 {
                let lean = libm::acos(up.min(1.0)) * 57.3;
                o.lean += lean; o.most = o.most.max(lean); o.n += 1.0;
                o.knee += 0.5 * 57.3 * (w.joints[p.joint[14] as usize].c.x + w.joints[p.joint[18] as usize].c.x);
                for (k, s) in [FOOT_L, FOOT_R].into_iter().enumerate() { if p.load[s] > 0.05 { let d = feet[k] - last[k]; o.slip += v3(d.x, 0.0, d.z).length(); } }
                o.spin += w.kin[p.seg[0] as usize].w.y.powi(2);
                mid.push(c0);
                let (m, dir) = w.guns[g].bore(&w);
                let to = (p.shooter.as_ref().unwrap().order.target - m).normalize();
                if !matches!(what, Pairs | Swing | Push) || (what == Swing && t % 1.2 > 0.7) { o.off += (libm::acos(dir.normalize().dot(to).min(1.0)) * 57.3).powi(2); o.n_off += 1.0; }
            }
            last = feet;
        }
    }
    let n = o.n.max(1.0);
    (o.lean, o.knee, o.spin, o.off) = (o.lean / n, o.knee / n, (o.spin / n).sqrt(), (o.off / o.n_off.max(1.0)).sqrt());
    let m = mid.iter().copied().sum::<V3>() / mid.len().max(1) as f64;
    o.sway = (mid.iter().map(|x| (x.x - m.x).powi(2) + (x.z - m.z).powi(2)).sum::<f64>() / mid.len().max(1) as f64).sqrt();
    o
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let brain = if a[1] == "-" { None } else { Some(Brain::read(&std::fs::read(&a[1]).unwrap()).unwrap()) };
    let secs: f64 = a.get(2).map_or(10.0, |x| x.parse().unwrap());
    if let [_, _, _, who, what] = &a[..] { run(&brain, who, *ALL.iter().find(|w| format!("{w:?}") == *what).expect("a situation"), secs, true); return; }
    let who = ["shooter", "p01", "p02", "p03", "p04", "p05"];
    let jobs: Vec<(usize, usize)> = (0..ALL.len()).flat_map(|k| (0..who.len()).map(move |i| (k, i))).collect();
    let (next, out) = (AtomicUsize::new(0), Mutex::new(vec![vec![Got::default(); who.len()]; ALL.len()]));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().unwrap().get() { s.spawn(|| while let Some(&(k, i)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) { let g = run(&brain, who[i], ALL[k], secs, false); out.lock().unwrap()[k][i] = g; }); });
    println!("{:8} {:>5}  chest lean mean, most  knees  foot slip mm/s  sway mm  hips rad/s  muzzle off deg   falls (person at second)", "", "up");
    let mut up = 0;
    for (k, r) in out.into_inner().unwrap().iter().enumerate() {
        let ok: Vec<&Got> = r.iter().filter(|g| g.fell.is_none()).collect();
        up += ok.len();
        let mean = |f: &dyn Fn(&Got) -> f64| ok.iter().map(|g| f(g)).sum::<f64>() / ok.len().max(1) as f64;
        println!("{:8} {:>2}/{}  {:10.1} {:6.1} {:10.1} {:12.1} {:10.0} {:10.2} {:12.2}     {}", format!("{:?}", ALL[k]), ok.len(), r.len(), mean(&|g| g.lean), mean(&|g| g.most), mean(&|g| g.knee), mean(&|g| g.slip * 1e3 / (secs - 1.5)), mean(&|g| g.sway * 1e3), mean(&|g| g.spin), mean(&|g| g.off), r.iter().zip(who).filter_map(|(g, w)| g.fell.map(|t| format!("{w} {t:.1}"))).collect::<Vec<_>>().join(", "));
    }
    println!("{up}/{} stayed up", ALL.len() * who.len());
}
