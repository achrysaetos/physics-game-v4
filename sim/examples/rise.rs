//! rise --from FOLLOWER --run NAME --minutes 30: teaches a small network to get up and to crawl. It practises on its own
//! while the follower, who sees recordings of people doing so, says at every step what it would have done.
//! rise --run NAME --feet BRAIN --export FILE: joins it to the weights that stand and walk, for the game to read.
#[cfg(not(target_feature = "avx512f"))]
fn main() { eprintln!("build with RUSTFLAGS=\"-C target-cpu=native\""); }

#[cfg(target_feature = "avx512f")]
fn main() { run::main() }

#[cfg(target_feature = "avx512f")]
mod run {
    use sim::batch::{clips, dream::*, follow::*, nn::*};
    use sim::math::Rng;
    use sim::person::track::{Skills, ASK, OUT, SELF};
    use std::time::Instant;

    const CLIPS: [(&str, f32); 7] = [("140_01+", 1.0), ("140_03+", 1.0), ("140_04+", 1.0), ("140_08+", 1.0), ("140_09+", 1.0), ("77_16+", 1.0), ("*", 0.0)];
    fn share(n: &str) -> f32 { CLIPS.iter().find(|(p, _)| p.strip_suffix('*').map_or(*p == n, |q| n.starts_with(q))).unwrap().1 }

    fn each<R: Send>(w: &mut [Worker], f: impl Fn(usize, &mut Worker) -> R + Sync) -> Vec<R> {
        std::thread::scope(|s| { let h: Vec<_> = w.iter_mut().enumerate().map(|(i, w)| { let f = &f; s.spawn(move || { ready(); f(i, w) }) }).collect(); h.into_iter().map(|h| h.join().unwrap()).collect() })
    }

    pub fn main() {
        let a: Vec<String> = std::env::args().collect();
        let get = |k: &str, d: &str| a.iter().position(|x| x == k).map_or(d.to_string(), |i| a[i + 1].clone());
        let (run, minutes, envs, threads) = (get("--run", "rise"), get("--minutes", "30").parse::<f64>().unwrap(), 2048, 4);
        let dir = format!("/tmp/train/{run}");
        let last = format!("{dir}/last.net");
        let (out, feet) = (get("--export", ""), get("--feet", ""));
        if !out.is_empty() { std::fs::write(out, Skills::join(&std::fs::read(feet).unwrap(), &std::fs::read(last).unwrap())).unwrap(); return; }
        let clip = clips::read(&std::fs::read(get("--clips", "/tmp/clips4.bin")).unwrap());
        let w: Vec<f32> = clip.iter().map(|c| share(&c.name)).collect();
        let mats: Vec<sim::body::Material> = serde_json::from_str(include_str!("../../spec/materials.json")).unwrap();
        let mut f = std::io::BufReader::new(std::fs::File::open(get("--from", "")).unwrap());
        std::io::Read::read_exact(&mut f, &mut [0u8; 16]).unwrap();
        let (world, elder) = (World::load(&mut f), Mind::load(&mut f));
        let mut rng = Rng::new(7);
        let mut g = Gym::new(envs, threads, 1000.0, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), &clip, &w, &mats);
        g.lesson = Lesson::Rise;
        g.task = Task { push: 25.0, vary: 0.8, hurt: 0.15, load: 0.2, effort: 1.0, hop: 0.0, arms: 0.0, aim: 0.0, jolt: 0.1, fell: 0.0, fade: 0.0, wall: 0.0, fallen: 0.6, crawl: 0.0, zeal: sim::person::track::ZEAL };
        if let Ok(x) = std::env::var("FALLEN") { g.task.fallen = x.parse().unwrap(); g.task.push = 0.0; g.task.hurt = 0.0; g.task.load = 0.0; g.task.vary = 0.3; g.task.jolt = 0.0; }
        g.drop(128);
        std::fs::create_dir_all(&dir).unwrap();
        let mut pupil = match std::fs::read(&last) { Ok(b) => Mind { kind: Kind::One, nets: vec![Net::import(&b, 3e7)] }, _ => Mind::one(&elder, &[512, 384, 256], &mut rng) };
        if pupil.nets[0].dims()[0] != SELF + ASK { panic!("not a pupil of this lesson"); }
        let judge = Judge::new(&g, |_| 1.0, &mut rng);
        let per = envs / threads;
        let team = |m: &Mind, k: u64| (0..threads).map(|i| Worker::new(i as u64 + k, 2, 1, per / 16, &world, m, &judge)).collect::<Vec<_>>();
        let (mut elders, mut desks) = (team(&elder, 50), team(&pupil, 90));
        let (mut obs, mut pri, mut rew, mut done, mut lst, mut info, mut state) = (vec![0f32; envs * OBS], vec![0f32; envs * PRI], vec![0f32; envs], vec![0u8; envs], vec![0f32; envs * PRI], vec![0f32; envs * INFO], vec![0f32; envs * STATE]);
        let (mut said, mut act, mut ask, mut sees) = (vec![0f32; envs * OUT], vec![0f32; envs * OUT], vec![0f32; envs * ASK], vec![0f32; envs * OBS]);
        g.observe(&mut obs, &mut pri);
        let (quiet, noise): (Vec<f32>, Vec<f32>) = (vec![0.0; envs], (0..envs).map(|i| [0.0, 0.1, 0.2, 0.0][i % 4]).collect());
        let (t0, mut it, mut far, mut ends, mut up, mut lost, mut score) = (Instant::now(), 0usize, 0.0, 0, 0, 0, 0.0f64);
        let first: usize = get("--shown", "600").parse().unwrap();
        let mut size = 0.0;
        let (mut lead, mut alone) = (vec![0f32; envs], vec![true; envs]);
        let lr: f32 = get("--lr", "5e-4").parse().unwrap();
        while t0.elapsed().as_secs_f64() < minutes * 60.0 {
            let speak = |team: &mut [Worker], m: &Mind, x: &[f32], o: &mut [f32], n: &[f32]| {
                let parts: Vec<_> = o.chunks_mut(per * OUT).map(std::sync::Mutex::new).collect();
                each(team, |i, w| w.act(m, &x[i * per * OBS..][..per * OBS], &mut parts[i].lock().unwrap(), &n[i * per..][..per]));
            };
            speak(&mut elders, &elder, &obs, &mut said, &quiet);
            g.lead(&mut said);
            size += (said.iter().map(|x| x * x).sum::<f32>() / said.len() as f32).sqrt();
            g.asks(&mut ask);
            sees.copy_from_slice(&obs);
            for (s, a) in sees.chunks_mut(OBS).zip(ask.chunks(ASK)) { s[SELF..SELF + ASK].copy_from_slice(a); }
            for x in each(&mut desks, |i, w| w.copy(&pupil, &sees[i * per * OBS..][..per * OBS], &said[i * per * OUT..][..per * OUT], 1.0 / threads as f32)) { far += x / threads as f64; }
            let gr: Vec<Vec<Grad>> = desks.iter_mut().map(|w| std::mem::take(&mut w.gm)).collect();
            let slow = (1.0 - t0.elapsed().as_secs_f64() / (minutes * 60.0)).clamp(0.05, 1.0) as f32;
            pupil.learn(&gr, [lr * slow, 0.0]);
            for (w, g) in desks.iter_mut().zip(gr) { w.gm = g; }
            speak(&mut desks, &pupil, &sees, &mut act, &noise);
            // The elder starts half of the lives and hands over somewhere on the way, so the pupil practises the end of it too.
            for e in 0..envs { if it < first || lead[e] > 0.0 { lead[e] -= 0.02; for j in 0..OUT { act[e * OUT + j] = said[e * OUT + j] + if e % 16 < 8 { 0.0 } else { 0.1 * rng.normal() as f32 }; } } }
            g.step(&act, &mut obs, &mut pri, &mut rew, &mut done, &mut lst, &mut info, &mut state);
            for e in 0..envs {
                score += rew[e] as f64;
                if done[e] == 0 { continue; }
                if alone[e] || it < first { ends += 1; if done[e] == 1 { lost += 1; } else if done[e] == 5 { up += 1; } }
                alone[e] = rng.f() < 0.5;
                lead[e] = if alone[e] { 0.0 } else { rng.f() as f32 * 3.0 };
            }
            it += 1;
            if it % 100 == 0 {
                let n = ends.max(1) as f64;
                println!("{it} {:.1}min apart {:.3} of {:.2} rew {:.3} | {ends} ended: {:.0}% up, {:.0}% lost it", t0.elapsed().as_secs_f64() / 60.0, far / 100.0, size / 100.0, score / (100 * envs) as f64, 100.0 * up as f64 / n, 100.0 * lost as f64 / n);
                size = 0.0;
                (far, ends, up, lost, score) = (0.0, 0, 0, 0, 0.0);
            }
            if it % 500 == 0 { std::fs::write(format!("{dir}/tmp"), pupil.export()).unwrap(); std::fs::rename(format!("{dir}/tmp"), &last).unwrap(); }
        }
        std::fs::write(&last, pupil.export()).unwrap();
    }
}
