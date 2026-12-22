//! dream --run NAME [--from FILE] --minutes 60: trains the clip follower inside a learned model of the body.
//! RUSTFLAGS="-C target-cpu=native" cargo run --profile quick --example dream --target-dir target/native -- ...
#[cfg(not(target_feature = "avx512f"))]
fn main() { eprintln!("build with RUSTFLAGS=\"-C target-cpu=native\""); }

#[cfg(target_feature = "avx512f")]
fn main() { run::main() }

#[cfg(target_feature = "avx512f")]
mod run {
    use sim::batch::{clips, dream::*, follow::*, nn::*};
    use sim::math::Rng;
    use sim::person::track::OUT;
    use std::io::Write;
    use std::time::Instant;

    /// Practice share per second of clip. Standing is short in the library and long in the game; lying and tumbling have their own lesson.
    const SHARE: [(&str, f32); 47] = [("Neutral_ID", 10.0), ("StartStop_ID", 6.0), ("40_1*", 3.0), ("137_28", 3.0), ("139_02", 4.0), ("139_03", 4.0), ("139_04", 4.0), ("139_26", 4.0), ("139_27", 4.0), ("77_02", 4.0), ("77_04", 4.0), ("111_28", 5.0), ("113_21", 5.0),
        ("141_20", 1.0), ("23_14", 0.3), ("82_08", 3.0), ("83_*", 5.0), ("76_*", 2.5), ("69_16", 3.0), ("69_17", 3.0), ("69_18", 3.0), ("69_19", 3.0), ("StartStop_*", 0.6), ("Neutral_*", 0.5), ("Crouched_ID", 2.0), ("Crouched_*", 0.35), ("132_13", 0.4), ("91_24", 0.6), ("91_25", 0.6), ("91_26", 0.6), ("91_59", 3.0), ("22_12", 3.0), ("23_12", 3.0), ("104_13", 2.0), ("16_*", 2.0), ("133_1*", 2.0), ("131_0*", 2.0),
        ("114_*", 0.0), ("140_*", 0.0), ("111_0*", 0.0), ("111_12", 0.0), ("82_05", 0.0), ("113_08", 0.0), ("77_1*", 0.0), ("90_*", 0.0), ("80_08", 0.0), ("*", 1.0)];

    fn share(n: &str) -> f32 { SHARE.iter().find(|(p, _)| p.strip_suffix('*').map_or(*p == n, |q| n.starts_with(q))).unwrap().1 }

    pub struct Args(Vec<String>);
    impl Args {
        fn get<T: std::str::FromStr>(&self, k: &str, d: T) -> T { self.0.iter().position(|a| a == k).and_then(|i| self.0[i + 1].parse().ok()).unwrap_or(d) }
    }

    fn each<R: Send>(w: &mut [Worker], f: impl Fn(usize, &mut Worker) -> R + Sync) -> Vec<R> {
        std::thread::scope(|s| { let h: Vec<_> = w.iter_mut().enumerate().map(|(i, w)| { let f = &f; s.spawn(move || { ready(); f(i, w) }) }).collect(); h.into_iter().map(|h| h.join().unwrap()).collect() })
    }

    pub fn main() {
        let a = Args(std::env::args().collect());
        let run: String = a.get("--run", "d".into());
        let from: String = a.get("--from", String::new());
        let (envs, batch, span, every): (usize, usize, usize, usize) = (a.get("--envs", 4096), a.get("--batch", 512), a.get("--span", 24), a.get("--every", 1));
        let (minutes, lr, lessons): (f64, f32, usize) = (a.get("--minutes", 60.0), a.get("--lr", 1e-3), a.get("--study", 2));
        let clip = clips::read(&std::fs::read(a.get::<String>("--clips", "/tmp/work/clips.bin".into())).unwrap());
        let w: Vec<f32> = clip.iter().map(|c| share(&c.name)).collect();
        let mats: Vec<sim::body::Material> = serde_json::from_str(include_str!("../../spec/materials.json")).unwrap();
        let threads = 4;
        let mut g = Gym::new(envs, threads, 1000.0, if from.is_empty() { 1 } else { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() }, &clip, &w, &mats);
        let cl = Clips::of(&g);
        let mut rng = Rng::new(7);
        let (mut world, mut mind, mut lvl, mut it) = if from.is_empty() {
            (World::new(&[768, 768, 512], &mut rng), Net::new(&[OBS, 768, 512, 256, OUT], 0.01, 3e7, &mut rng), 0.0f64, 0usize)
        } else {
            let mut f = std::io::BufReader::new(std::fs::File::open(&from).unwrap());
            let mut b = [0u8; 16];
            std::io::Read::read_exact(&mut f, &mut b).unwrap();
            let (l, i) = (f64::from_le_bytes(b[..8].try_into().unwrap()), u64::from_le_bytes(b[8..].try_into().unwrap()));
            let w = World::load(&mut f);
            (w, Net::load(&mut f, 3e7), l, i as usize)
        };
        let dir = format!("/tmp/train/{run}");
        std::fs::create_dir_all(&dir).unwrap();
        let task = |g: &mut Gym, l: f64| g.task = Task { push: 100.0 * l, vary: 0.3 + 0.7 * l, hurt: 0.15 * l, load: 0.25 * l, effort: 0.3 + 0.7 * l, hop: 0.12 };
        task(&mut g, lvl);
        let blocks = batch / 16 / threads;
        let mut desks: Vec<Worker> = (0..threads).map(|i| Worker::new(i as u64 + 100 * it as u64 + 3, blocks, span, envs / 16 / threads, &world, &mind)).collect();
        let mut past = Past::new(48, envs);
        let (mut obs, mut pri, mut rew, mut done, mut last, mut info, mut act) = (vec![0f32; envs * OBS], vec![0f32; envs * PRI], vec![0f32; envs], vec![0u8; envs], vec![0f32; envs * PRI], vec![0f32; envs * INFO], vec![0f32; envs * OUT]);
        g.observe(&mut obs, &mut pri);
        let blocks_of = |o: &[f32], n: usize| (0..n / 16).map(|b| { let mut x = vec![sim::batch::simd::F::ZERO; OBS]; turn_in(std::array::from_fn(|l| &o[(b * 16 + l) * OBS..][..OBS]), &mut x); x }).collect::<Vec<_>>();
        if from.is_empty() { mind.norm.learn(&blocks_of(&obs, envs)); }
        // Some bodies act cleanly, some with up to a quarter of noise, so the model knows both.
        let noise: Vec<f32> = (0..envs).map(|i| if i % 4 == 0 { 0.0 } else { 0.25 * rng.f() as f32 }).collect();
        let (mut falls, mut seen, mut ends) = (0usize, 0usize, Vec::<[f32; INFO]>::new());
        let mut spent = [0f64; 3];
        let mut live = |k: usize, mind: &Net, desks: &mut [Worker], past: &mut Past, g: &mut Gym, obs: &mut Vec<f32>, falls: &mut usize, seen: &mut usize, ends: &mut Vec<[f32; INFO]>| {
            for _ in 0..k {
                let per = envs / threads;
                let parts: Vec<std::sync::Mutex<&mut [f32]>> = act.chunks_mut(per * OUT).map(std::sync::Mutex::new).collect();
                each(desks, |i, w| w.act(mind, &obs[i * per * OBS..][..per * OBS], &mut parts[i].lock().unwrap(), &noise[i * per..][..per]));
                drop(parts);
                g.step(&act, obs, &mut pri, &mut rew, &mut done, &mut last, &mut info, past.next());
                past.took();
                *seen += envs;
                for (e, d) in done.iter().enumerate() { if *d > 0 { *falls += (*d == 1) as usize; if ends.len() < 20000 { ends.push(info[e * INFO..][..INFO].try_into().unwrap()); } } }
            }
        };
        live(40, &mind, &mut desks, &mut past, &mut g, &mut obs, &mut falls, &mut seen, &mut ends);
        if from.is_empty() { for _ in 0..6 { world.measure(&past, &cl, &mut rng); } }
        if a.0.iter().any(|x| x == "--check") { check(&mut desks, &mut world, &mut mind, &past, &cl, span); return; }
        if a.0.iter().any(|x| x == "--probe") { 
            for i in 0..8 {
                probe(&mut desks, &mut world, &mut mind, &past, &cl, if i == 0 { 1000 } else { 200 });
                falls = 0; seen = 0; ends.clear();
                live(48, &mind, &mut desks, &mut past, &mut g, &mut obs, &mut falls, &mut seen, &mut ends);
                let c = ends.len() as f32;
                println!("  real: falls/min {:.1}, lasting {:.2} s, reward {:.3}", falls as f64 / (seen as f64 * 0.02 / 60.0), ends.iter().map(|x| x[13]).sum::<f32>() / c * 0.02, ends.iter().map(|x| x[0] / x[13]).sum::<f32>() / c);
            }
            return;
        }
        let (t0, first, mut tick) = (Instant::now(), it, Instant::now());
        let mut log = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dir}/log.txt")).unwrap();
        let (mut err, mut sum, mut size, mut n, mut m) = (0.0, vec![0.0; 1 + PARTS.len()], 0.0, 0, 0);
        while t0.elapsed().as_secs_f64() < minutes * 60.0 {
            let s = Instant::now();
            live(every, &mind, &mut desks, &mut past, &mut g, &mut obs, &mut falls, &mut seen, &mut ends);
            if it < 4000 && it % 4 == 0 { mind.norm.learn(&blocks_of(&obs, envs)); }
            spent[0] += s.elapsed().as_secs_f64();
            let s = Instant::now();
            let share = 1.0 / threads as f32;
            let k = if it < 200 { 1 } else if it < 400 { 4 } else { 8 };
            for _ in 0..lessons {
                let t = each(&mut desks, |_, w| w.study(&world, &past, &cl, k, share));
                for x in &t { err += x[0] / threads as f64; }
                let g_: Vec<Grad> = desks.iter_mut().map(|w| std::mem::take(&mut w.gw)).collect();
                world.net.learn(&g_, 1e-3, 5.0);
                for (w, g) in desks.iter_mut().zip(g_) { w.gw = g; }
                m += 1;
            }
            spent[1] += s.elapsed().as_secs_f64();
            let s = Instant::now();
            if it >= 300 {
                let t = each(&mut desks, |_, w| w.dream(&world, &mind, &past, &cl, span, 100.0 * lvl, share));
                for x in &t { for (a, b) in sum.iter_mut().zip(x) { *a += b / threads as f64; } }
                let g_: Vec<Grad> = desks.iter_mut().map(|w| std::mem::take(&mut w.gm)).collect();
                size += mind.learn(&g_, lr, 1.0);
                for (w, g) in desks.iter_mut().zip(g_) { w.gm = g; }
                n += 1;
            }
            spent[2] += s.elapsed().as_secs_f64();
            it += 1;
            if it % 100 == 0 {
                let mut e = [0f32; INFO];
                for x in &ends { for j in 0..INFO { e[j] += if j == 13 { x[13] } else { x[j] / x[13].max(1.0) }; } }
                let c = ends.len().max(1) as f32;
                let e = e.map(|x| x / c);
                let pm = falls as f64 / (seen as f64 * 0.02 / 60.0);
                let ms = spent.map(|x| (x * 10.0).round());
                let q = n.max(1) as f64;
                let line = format!("{it} {:.1}min {:.0}ms {ms:?} lvl {lvl:.2} falls/min {pm:.2} len {:.1}s rew {:.3} joint {:.2} key {:.2} root {:.2} tilt {:.2} vel {:.2} slip {:.3} eff {:.2} pow {:.2} rate {:.1} hit {:.2} off {:.1}cm | model {:.2} dream {:.3} size {:.1} {}",
                    t0.elapsed().as_secs_f64() / 60.0, tick.elapsed().as_secs_f64() * 10.0, e[13] * 0.02, e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7], e[8], e[9], e[11], e[12] * 100.0, err / m as f64, sum[0] / q, size as f64 / q,
                    PARTS.iter().enumerate().map(|(i, p)| format!("{} {:.3}", p.0, sum[1 + i] / q)).collect::<Vec<_>>().join(" "));
                println!("{line}");
                writeln!(log, "{line}").unwrap();
                falls = 0; seen = 0; ends.clear(); spent = [0.0; 3]; err = 0.0; sum.fill(0.0); size = 0.0; n = 0; m = 0; tick = Instant::now();
                if pm < 2.5 && it - first > 600 { lvl = (lvl + 0.02).min(1.0); } else if pm > 6.0 { lvl = (lvl - 0.01).max(0.0); }
                task(&mut g, lvl);
            }
            if it % 1000 == 0 {
                let mut o = vec![];
                o.extend(lvl.to_le_bytes()); o.extend((it as u64).to_le_bytes());
                world.save(&mut o); mind.save(&mut o);
                std::fs::write(format!("{dir}/tmp"), &o).unwrap();
                std::fs::rename(format!("{dir}/tmp"), format!("{dir}/last.bin")).unwrap();
                println!("  hardest: {}", g.worst().iter().take(12).map(|(n, f)| format!("{n} {f:.2}")).collect::<Vec<_>>().join(", "));
            }
        }
    }

    /// Turns of model study, dreaming and real practice in long blocks, to see each one's effect.
    fn probe(desks: &mut [Worker], world: &mut World, mind: &mut Net, past: &Past, cl: &Clips, warm: usize) {
        let k = 1.0 / desks.len() as f32;
        let t = Instant::now();
        let mut e = 0.0;
        for i in 0..warm {
            e = each(desks, |_, w| w.study(world, past, cl, if warm == 1000 && i < 400 { 1 } else { 8 }, k)[0]).iter().sum::<f64>() * k as f64;
            let g: Vec<Grad> = desks.iter_mut().map(|w| std::mem::take(&mut w.gw)).collect();
            world.net.learn(&g, 1e-3, 5.0);
            for (w, g) in desks.iter_mut().zip(g) { w.gw = g; }
        }
        let mut out = format!("model {e:.2} dream");
        let mut sum = vec![0.0; 1 + PARTS.len()];
        for i in 0..100 {
            let r = each(desks, |_, w| w.dream(world, mind, past, cl, 24, 0.0, k));
            for x in &r { for (a, b) in sum.iter_mut().zip(x) { *a += b * k as f64 / 25.0; } }
            let g: Vec<Grad> = desks.iter_mut().map(|w| std::mem::take(&mut w.gm)).collect();
            mind.learn(&g, 1e-3, 1.0);
            for (w, g) in desks.iter_mut().zip(g) { w.gm = g; }
            if i % 25 == 24 { out += &format!(" {:.2}", sum[0]); if i < 99 { sum.fill(0.0); } }
        }
        println!("{out} | {} | {:.0}s", PARTS.iter().enumerate().map(|(i, p)| format!("{} {:.2}", p.0, sum[1 + i])).collect::<Vec<_>>().join(" "), t.elapsed().as_secs_f64());
    }

    /// Slopes against small nudges of output offsets, which bfloat16 does not blur.
    fn check(desks: &mut [Worker], world: &mut World, mind: &mut Net, past: &Past, cl: &Clips, span: usize) {
        ready();
        println!("senses from bones, mean error: {:?}", compare(past, cl, &mut Rng::new(4)));
        let w = &mut desks[0];
        for k in 0..2 {
            for j in [0usize, 1, 5, 20, 40] {
                let f = |world: &World, mind: &Net, w: &mut Worker| { w.rng = Rng::new(99); if k == 0 { w.study(world, past, cl, 4, 1.0)[0] } else { w.dream(world, mind, past, cl, span, 60.0, 1.0)[0] } };
                let h = if k == 0 { 0.02 } else { 0.05 };
                f(world, mind, w);
                let g = if k == 0 { w.gw.offset(j) } else { w.gm.offset(j) };
                let mut at = |d: f32| { if k == 0 { world.net.nudge(j, d) } else { mind.nudge(j, d) }; let r = f(world, mind, w); if k == 0 { world.net.nudge(j, -d) } else { mind.nudge(j, -d) }; r };
                let d = (at(h) - at(-h)) / (2.0 * h as f64);
                println!("{} output {j}: slope {g:.5}, nudged {d:.5}", ["model", "dream"][k]);
            }
        }
        let t = Instant::now();
        for _ in 0..5 { w.study(world, past, cl, 8, 1.0); }
        println!("study {:.1} ms", t.elapsed().as_secs_f64() * 200.0);
        let t = Instant::now();
        for _ in 0..5 { w.dream(world, mind, past, cl, span, 60.0, 1.0); }
        println!("dream {:.1} ms on one thread", t.elapsed().as_secs_f64() * 200.0);
    }
}
