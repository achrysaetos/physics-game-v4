//! tune OUT minutes threads [start.json]: searches the balance planner's constants (diagonal CMA-ES) over shoves and walks.
use sim::math::*;
use sim::person::balance::{DEFAULT, TUNE};
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;

#[derive(Clone, Copy)]
struct Case { push: f64, dir: f64, seg: usize, vel: [f64; 2], turn: f64, kind: usize, dur: f64 }

fn cost(k: &[f64; TUNE], c: &Case, mats: &Vec<sim::body::Material>, hz: f64, defs: &[Arc<PersonDef>; 5], say: bool) -> f64 {
    let mut w = World::new(mats.clone());
    w.rates = Rates::at(hz);
    w.rates.collide = (hz / 250.0).round().max(1.0) as u64;
    if let Ok(s) = std::env::var("PASS") { w.rates.passes = s.parse().unwrap(); }
    w.record_events = false;
    let m = w.mat("concrete");
    w.add_static_box(v3(30.0, 0.1, 30.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, m);
    person::spawn(&mut w, defs[c.kind].clone(), V3::ZERO, 0.0);
    w.people[0].balance.k = *k;
    let scale = defs[c.kind].mass / 82.0;
    let walk = c.vel[0].abs() + c.vel[1].abs() + c.turn.abs() > 0.0;
    let end = if walk { 6.0 } else { 4.5 };
    let (mut effort, mut track, mut slip, mut n) = (0.0, 0.0, 0.0, 0.0);
    let mut look = 0.0;
    let mut fell = end;
    let mut steps = 0;
    let mut mode = person::balance::Mode::Stand;
    for i in 0..(end * hz) as usize {
        let t = i as f64 / hz;
        let b = w.people[0].seg[c.seg] as usize;
        w.kin[b].f = if c.push > 0.0 && t >= 0.8 && t < 0.8 + c.dur { v3(sin(c.dir), 0.0, cos(c.dir)) * (c.push * scale / c.dur) } else { V3::ZERO };
        if walk && t > 0.5 && t < 5.0 {
            let h = w.people[0].cmd.heading + c.turn / hz;
            w.people[0].cmd.heading = h;
            w.people[0].cmd.vel = [c.vel[0] * sin(h) + c.vel[1] * cos(h), c.vel[0] * cos(h) - c.vel[1] * sin(h)];
        } else { w.people[0].cmd.vel = [0.0; 2]; }
        w.step();
        if i % 20 == 0 {
            let p = &w.people[0];
            if w.origin(p.seg[0]).y < 0.6 * p.leg || !w.origin(p.seg[0]).y.is_finite() { fell = t; break; }
            let (_, v) = p.com(&w);
            for (j, m) in p.muscles.iter().enumerate() { let q = &w.joints[p.joint[j] as usize]; for x in 0..3 { let l = if q.tau[x] > 0.0 { m.tpos[x] } else { m.tneg[x] }; if l > 0.0 { effort += (q.tau[x] / l).powi(2); } } }
            let up = (w.kin[p.seg[3] as usize].q * V3::Y).y;
            let e = v3(v.x - p.cmd.vel[0], 0.0, v.z - p.cmd.vel[1]).length();
            let yaw = yaw_of(w.kin[p.seg[0] as usize].q);
            if !walk || t > 1.5 { track += e.min(1.5) + 0.5 * (1.0 - cos(p.cmd.heading - yaw)) + 3.0 * (1.0 - up); }
            for q in w.active.iter().map(|&q| &w.pairs[q as usize]) {
                if q.a == 0 && q.touching {
                    let k = &w.kin[q.b as usize];
                    let v = k.v + k.w.cross(q.cb_r);
                    slip += v3(v.x, 0.0, v.z).length().min(1.0) * (q.load() * hz / p.weight).min(1.0);
                }
            }
            // Straight legs and feet that skim the floor.
            let low = (0.97 - w.origin(p.seg[0]).y / p.leg).max(0.0) * if walk { 1.5 } else if t < 0.8 || t > 3.0 { 8.0 } else { 0.5 };
            let high = [16, 20].iter().map(|&s| (w.origin(p.seg[s]).y - p.def.joint(s).y - 0.10).max(0.0)).sum::<f64>();
            look += low + 6.0 * high;
            n += 1.0;
            if p.balance.mode != mode { mode = p.balance.mode; if let person::balance::Mode::Swing(_) = mode { steps += 1; } }
        }
    }
    let n = f64::max(n, 1.0);
    let extra = if walk { 0.0 } else { 0.03 * steps as f64 };
    let r = 6.0 * (1.0 - fell / end) + if fell < end { 1.0 } else { 0.0 } + 0.8 * track / n + 0.05 * effort / n + 1.0 * slip / n + 1.0 * look / n + extra;
    if say { println!("push {:>4} dir {:+.1} vel {:+.1} {:+.1} turn {:+.1} who {} | fell {} steps {steps} track {:.2} effort {:.2} slip {:.3} look {:.2} cost {r:.2}", c.push, c.dir, c.vel[0], c.vel[1], c.turn, c.kind, if fell < end { format!("{fell:.1}") } else { "-".into() }, track / n, effort / n, slip / n, look / n); }
    r
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let minutes: f64 = a[2].parse().unwrap();
    let threads: usize = a[3].parse().unwrap();
    let mats: Vec<sim::body::Material> = serde_json::from_str(include_str!("../../spec/materials.json")).unwrap();
    let real = |f: &str| -> Arc<PersonDef> { Arc::new(serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{f}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()) };
    let defs = [real("p01"), real("p02"), real("p03"), real("p04"), real("p05")];
    let mut cases = vec![];
    let z = Case { push: 0.0, dir: 0.0, seg: 3, vel: [0.0; 2], turn: 0.0, kind: 0, dur: 0.15 };
    for i in 0..8 { for (n, j) in [25.0, 42.0, 60.0].into_iter().enumerate() { cases.push(Case { push: j, dir: i as f64 * PI / 4.0 + 0.1, kind: (i + n) % 5, seg: if (i + n) % 5 == 4 { 0 } else { 3 }, dur: if (i + n) % 3 == 0 { 0.35 } else { 0.12 }, ..z }); } }
    for (n, (v, t)) in [([1.2, 0.0], 0.0), ([0.6, 0.0], 0.0), ([1.0, 0.0], 0.6), ([0.9, 0.0], -0.5), ([-0.5, 0.0], 0.0), ([0.0, 0.4], 0.0), ([0.0, -0.4], 0.0), ([0.0, 0.0], 0.8), ([0.5, 0.3], 0.0), ([1.3, 0.0], 0.0), ([0.8, 0.0], 0.0), ([0.3, 0.0], -0.8)].into_iter().enumerate() {
        cases.push(Case { vel: v, turn: t, kind: n % 5, ..z });
    }
    let hz = std::env::var("HZ").map_or(1000.0, |s| s.parse().unwrap());
    let mut mean = [0.0f64; TUNE];
    let base: [f64; TUNE] = match a.get(4) { Some(f) => { let v: Vec<f64> = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap(); let mut b = DEFAULT; b[..v.len()].copy_from_slice(&v); b } None => DEFAULT };
    let decode = |x: &[f64; TUNE]| { let mut k = base; for i in 0..TUNE { let s = if base[i].abs() < 1e-9 { 0.03 } else { base[i].abs() * 0.3 }; k[i] = base[i] + s * x[i]; if base[i] > 0.0 { k[i] = k[i].max(0.15 * base[i]); } } k };
    if minutes <= 0.0 { let mut t = 0.0; for c in &cases { t += cost(&base, c, &mats, hz, &defs, true); } println!("mean {:.3}", t / cases.len() as f64); return; }
    let mut sigma = [0.5f64; TUNE];
    let mut step = 1.0f64;
    let (mut pc, mut ps) = ([0.0f64; TUNE], [0.0f64; TUNE]);
    let lam = 15;
    let mu = 7;
    let wt: Vec<f64> = { let r: Vec<f64> = (0..mu).map(|i| (mu as f64 + 0.5).ln() - ((i + 1) as f64).ln()).collect(); let s: f64 = r.iter().sum(); r.iter().map(|x| x / s).collect() };
    let mueff = 1.0 / wt.iter().map(|x| x * x).sum::<f64>();
    let n = TUNE as f64;
    let (cs, cc) = ((mueff + 2.0) / (n + mueff + 5.0), 4.0 / (n + 4.0));
    let (c1, cmu) = (2.0 / ((n + 1.3).powi(2) + mueff) * (n + 2.0) / 3.0, (2.0 * (mueff - 2.0 + 1.0 / mueff) / ((n + 2.0).powi(2) + mueff) * (n + 2.0) / 3.0).min(0.6));
    let chi = n.sqrt() * (1.0 - 1.0 / (4.0 * n) + 1.0 / (21.0 * n * n));
    let mut rng = Rng::new(5);
    let t0 = std::time::Instant::now();
    let mut best = (f64::MAX, base);
    let mut gen = 0;
    while t0.elapsed().as_secs_f64() < minutes * 60.0 {
        let mut xs: Vec<([f64; TUNE], [f64; TUNE])> = (0..lam).map(|_| { let mut z = [0.0; TUNE]; let mut x = [0.0; TUNE]; for i in 0..TUNE { z[i] = rng.normal(); x[i] = mean[i] + step * sigma[i] * z[i]; } (x, z) }).collect();
        if gen == 0 { xs[0] = (mean, [0.0; TUNE]); }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let out: Vec<std::sync::Mutex<f64>> = (0..lam).map(|_| std::sync::Mutex::new(0.0)).collect();
        std::thread::scope(|s| for _ in 0..threads { s.spawn(|| loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if i >= lam * cases.len() { break; }
            let c = cost(&decode(&xs[i / cases.len()].0), &cases[i % cases.len()], &mats, hz, &defs, false);
            *out[i / cases.len()].lock().unwrap() += c / cases.len() as f64;
        }); });
        let f: Vec<f64> = out.into_iter().map(|m| m.into_inner().unwrap()).collect();
        let mut o: Vec<usize> = (0..lam).collect();
        o.sort_by(|&a, &b| f[a].total_cmp(&f[b]));
        if f[o[0]] < best.0 { best = (f[o[0]], decode(&xs[o[0]].0)); std::fs::write(&a[1], serde_json::to_string(&best.1.to_vec()).unwrap()).unwrap(); }
        let old = mean;
        let mut zm = [0.0; TUNE];
        for i in 0..TUNE { mean[i] = (0..mu).map(|r| wt[r] * xs[o[r]].0[i]).sum(); zm[i] = (0..mu).map(|r| wt[r] * xs[o[r]].1[i]).sum(); }
        let mut nps = 0.0;
        for i in 0..TUNE { ps[i] = (1.0 - cs) * ps[i] + (cs * (2.0 - cs) * mueff).sqrt() * zm[i]; nps += ps[i] * ps[i]; }
        step *= ((cs / (1.0 + cs)) * (nps.sqrt() / chi - 1.0)).exp();
        for i in 0..TUNE {
            pc[i] = (1.0 - cc) * pc[i] + (cc * (2.0 - cc) * mueff).sqrt() * (mean[i] - old[i]) / step.max(1e-9);
            let c = sigma[i] * sigma[i];
            let rank: f64 = (0..mu).map(|r| wt[r] * c * xs[o[r]].1[i].powi(2)).sum();
            sigma[i] = ((1.0 - c1 - cmu) * c + c1 * pc[i] * pc[i] + cmu * rank).max(1e-6).sqrt();
        }
        gen += 1;
        println!("gen {gen} {:.1} min best {:.3} this {:.3} median {:.3} step {step:.2}", t0.elapsed().as_secs_f64() / 60.0, best.0, f[o[0]], f[o[lam / 2]]);
    }
}
