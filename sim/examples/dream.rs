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
    use sim::person::track::{ASK, OUT, SELF};
    use std::io::Write;
    use std::time::Instant;

    /// Practice share per second of clip. Standing is short in the library and long in the game; lying and tumbling have their own lesson.
    const SHARE: [(&str, f32); 49] = [("Neutral_ID", 10.0), ("143_04", 6.0), ("104_*", 3.0), ("127_04", 3.0), ("StartStop_ID", 6.0), ("40_1*", 3.0), ("137_28", 3.0), ("139_02", 4.0), ("139_03", 4.0), ("139_04", 4.0), ("139_26", 4.0), ("139_27", 4.0), ("77_02", 4.0), ("77_04", 4.0), ("111_28", 5.0), ("113_21", 5.0),
        ("141_20", 1.0), ("23_14", 0.3), ("82_08", 3.0), ("83_*", 5.0), ("76_*", 2.5), ("69_16", 3.0), ("69_17", 3.0), ("69_18", 3.0), ("69_19", 3.0), ("StartStop_*", 0.6), ("Neutral_*", 0.5), ("Crouched_ID", 2.0), ("Crouched_*", 0.35), ("132_13", 0.4), ("91_24", 0.6), ("91_25", 0.6), ("91_26", 0.6), ("91_59", 3.0), ("22_12", 3.0), ("23_12", 3.0), ("16_*", 2.0), ("133_1*", 2.0), ("131_0*", 2.0),
        ("114_*", -6.0), ("140_*", -6.0), ("111_0*", -6.0), ("111_12", 0.0), ("82_05", 0.0), ("113_08", -6.0), ("77_1*", -6.0), ("90_*", 0.0), ("80_08", 0.0), ("*", 1.0)];

    /// The lesson of getting up and crawling, from clips cut to where the movement starts; a plus marks one a third faster.
    const LOW: [(&str, f32); 10] = [("140_01+", 4.0), ("140_03+", 4.0), ("140_04+", 4.0), ("140_08+", 4.0), ("140_09+", 4.0), ("77_16+", 4.0), ("113_08+", 2.0), ("111_03", 1.0), ("Neutral_ID", 0.5), ("*", 0.0)];

    /// Clips of plain standing, walking, turning and stopping, which show the judge what people look like.
    const PLAIN: [(&str, f32); 27] = [("Neutral_ID", 5.0), ("143_04", 4.0), ("104_5*", 3.0), ("104_09", 3.0), ("104_10", 3.0), ("127_04", 2.0), ("16_57", 3.0), ("16_08", 3.0), ("StartStop_ID", 0.0), ("40_1*", 5.0), ("137_28", 4.0), ("113_21", 3.0), ("Neutral_TR1", 1.5), ("Neutral_FW", 1.5), ("Neutral_BW", 0.7), ("Neutral_SW", 0.7), ("StartStop_*", 1.0), ("69_*", 2.5), ("16_1*", 3.0), ("16_2*", 3.0), ("16_3*", 3.0), ("82_08", 2.0), ("83_*", 2.0), ("41_*", 0.7), ("104_13", 1.0), ("09_12", 2.0), ("*", 0.0)];
    fn pick(l: &[(&str, f32)], n: &str) -> f32 { l.iter().find(|(p, _)| p.strip_suffix('*').map_or(*p == n, |q| n.starts_with(q))).unwrap().1 }
    fn share(n: &str) -> f32 { pick(&SHARE, n) }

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
        // Pace of the habits and the body relative to the will's; they are not to forget how people move.
        let others: f32 = a.get("--others", 1.0);
        let clip = clips::read(&std::fs::read(a.get::<String>("--clips", "/tmp/work/clips.bin".into())).unwrap());
        let low = a.0.iter().any(|x| x == "--low");
        let w: Vec<f32> = clip.iter().map(|c| if low { pick(&LOW, &c.name) } else { share(&c.name) }).collect();
        let mats: Vec<sim::body::Material> = serde_json::from_str(include_str!("../../spec/materials.json")).unwrap();
        let threads = 4;
        let mut g = Gym::new(envs, threads, 1000.0, if from.is_empty() { 1 } else { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() }, &clip, &w, &mats);
        let aims: String = a.get("--aims", "/tmp/work/aims.bin".into());
        g.aims = Aims::read(&std::fs::read(aims).unwrap());
        let cl = Clips::of(&g);
        let mut rng = Rng::new(7);
        let read = |from: &str| {
            let mut f = std::io::BufReader::new(std::fs::File::open(from).unwrap());
            let mut b = [0u8; 16];
            std::io::Read::read_exact(&mut f, &mut b).unwrap();
            let (l, i) = (f64::from_le_bytes(b[..8].try_into().unwrap()), u64::from_le_bytes(b[8..].try_into().unwrap()));
            let w = World::load(&mut f);
            (w, Mind::load(&mut f), l, i as usize)
        };
        let new = |r: &mut Rng| World::new(&[1024, 768, 512], r);
        let (mut world, mut mind, mut lvl, mut it) = if from.is_empty() { (new(&mut rng), Mind::follow(&mut rng), 0.0f64, 0usize) } else { read(&from) };
        // The body's model may come from another run, or start afresh when it now sees more.
        let other: String = a.get("--world", String::new());
        if !other.is_empty() { world = read(&other).0; }
        if world.net.dims()[0] < IN && !a.0.iter().any(|x| x == "--fresh") { world.net.grow(IN); }
        let fresh = world.net.dims()[0] != IN || from.is_empty();
        if fresh { world = new(&mut rng); }
        mind.grow();
        lvl = a.get("--level", lvl);
        if a.0.iter().any(|x| x == "--skill") && mind.kind == Kind::Follow { mind = Mind::skill(&mind.nets[0], &mut rng); lvl = 0.0; }
        if a.0.iter().any(|x| x == "--will") && mind.kind == Kind::Skill { mind = mind.will(&mut rng); lvl = a.get("--level", 0.0); }
        // A pupil copies its elder for a while, then practises for itself with a look at the elder now and then.
        let elder: String = a.get("--elder", String::new());
        let elder = (!elder.is_empty()).then(|| read(&elder).1);
        if let (Some(e), true) = (&elder, mind.kind != Kind::One) { mind = Mind::one(e, &[384, 256, 192], &mut rng); }
        // A small network that has begun to copy a follower of floor clips goes on by itself.
        let riser: String = a.get("--riser", String::new());
        let fallen: String = a.get("--fallen", String::new());
        let fallen: Vec<f32> = if fallen.is_empty() { vec![] } else { std::fs::read(fallen).unwrap().chunks_exact(4).map(|x| f32::from_le_bytes(x.try_into().unwrap())).collect() };
        if !riser.is_empty() && mind.kind != Kind::Riser { mind = Mind::riser(&std::fs::read(&riser).unwrap()); lvl = a.get("--level", 0.0); }
        let rises = mind.kind == Kind::Riser;
        let copying: usize = a.get("--copying", 0);
        let out: String = a.get("--export", String::new());
        if !out.is_empty() { std::fs::write(out, mind.export()).unwrap(); return; }
        g.lesson = mind.lesson();
        let start = it;
        let dir = format!("/tmp/train/{run}");
        std::fs::create_dir_all(&dir).unwrap();
        let floor = if mind.kind.obeys() { 0.5 } else { 0.0 };
        let crawl: f64 = a.get("--crawl", 0.0);
        let task = |g: &mut Gym, lvl: f64| { let l = lvl.min(1.0); g.task = Task { push: 100.0 * lvl, vary: 0.3 + 0.7 * l, hurt: 0.15 * l, load: 0.25 * l, effort: 0.3 + 0.7 * l, hop: 0.12, arms: if floor > 0.0 { 0.6 } else { 0.35 * l }, aim: 0.7, jolt: 0.25 * l.max(floor), fell: if floor > 0.0 { 0.3 } else { 0.0 }, fade: 0.6 * floor, wall: 0.6 * floor, fallen: if low { 0.35 + 0.25 * l } else { 0.0 }, crawl, zeal: if low { sim::person::track::ZEAL } else { 1.0 } } };
        task(&mut g, lvl);
        if low { g.drop(128); if !fallen.is_empty() { g.fallen(&fallen, 2); } }
        let blocks = batch / 16 / threads;
        let guide = Guide::new(&g, &cl, |n| if n == "Neutral_FR" { 1.0 } else { pick(&PLAIN, n) });
        println!("{} moments to follow", guide.len());
        let mut judge = Judge::new(&g, |n| pick(&PLAIN, n), &mut rng);
        for _ in 0..6 { let x = judge.people(&cl, 64, &mut rng); judge.net.norm.learn(&x); }
        let mut desks: Vec<Worker> = (0..threads).map(|i| Worker::new(i as u64 + 100 * it as u64 + 3, blocks, span, envs / 16 / threads, &world, &mind, &judge)).collect();
        let mut elders: Vec<Worker> = elder.iter().flat_map(|e| (0..threads).map(|i| Worker::new(i as u64 + 50, 2, 1, envs / 16 / threads, &world, e, &judge)).collect::<Vec<_>>()).collect();
        let (mut said, mut apart, mut copies) = (vec![0f32; envs * OUT], 0.0, 0);
        let mut past = Past::new(128, envs);
        let will = mind.kind.obeys();
        let style: f32 = a.get("--style", 0.5);
        let (mut obs, mut pri, mut rew, mut done, mut last, mut info, mut act) = (vec![0f32; envs * OBS], vec![0f32; envs * PRI], vec![0f32; envs], vec![0u8; envs], vec![0f32; envs * PRI], vec![0f32; envs * INFO], vec![0f32; envs * OUT]);
        g.observe(&mut obs, &mut pri);
        let mut ask = vec![0f32; envs * ASK];
        let mut tell = move |g: &Gym, obs: &mut [f32]| if rises { g.asks(&mut ask); for (o, a) in obs.chunks_mut(OBS).zip(ask.chunks(ASK)) { o[SELF..SELF + ASK].copy_from_slice(a); } };
        tell(&g, &mut obs);
        let blocks_of = |o: &[f32], n: usize| (0..n / 16).map(|b| { let mut x = vec![sim::batch::simd::F::ZERO; OBS]; turn_in(std::array::from_fn(|l| &o[(b * 16 + l) * OBS..][..OBS]), &mut x); x }).collect::<Vec<_>>();
        if from.is_empty() { mind.nets[0].norm.learn(&blocks_of(&obs, envs)); }
        // Some bodies act cleanly, some with up to a quarter of noise, so the model knows both.
        let noise: Vec<f32> = (0..envs).map(|i| if i % 4 == 0 { 0.0 } else { 0.25 * rng.f() as f32 }).collect();
        let (mut falls, mut aim_falls, mut seen, mut ends) = (0usize, 0usize, 0usize, Vec::<[f32; INFO]>::new());
        let mut spent = [0f64; 3];
        let mut ups = 0;
        let mut live = |k: usize, lead: Option<&[f32]>, mind: &Mind, desks: &mut [Worker], past: &mut Past, g: &mut Gym, obs: &mut Vec<f32>, falls: &mut usize, aim_falls: &mut usize, seen: &mut usize, ends: &mut Vec<[f32; INFO]>, ups: &mut usize| {
            for _ in 0..k {
                let per = envs / threads;
                let parts: Vec<std::sync::Mutex<&mut [f32]>> = act.chunks_mut(per * OUT).map(std::sync::Mutex::new).collect();
                each(desks, |i, w| w.act(mind, &obs[i * per * OBS..][..per * OBS], &mut parts[i].lock().unwrap(), &noise[i * per..][..per]));
                drop(parts);
                // An elder leads half of the bodies, so that the pupil sees what goes well.
                if let Some(x) = lead { for (a, x) in act.chunks_mut(16 * OUT).zip(x.chunks(16 * OUT)).step_by(2) { a.copy_from_slice(x); } }
                g.step(&act, obs, &mut pri, &mut rew, &mut done, &mut last, &mut info, past.next());
                tell(g, obs);
                past.took();
                *seen += envs;
                for (e, d) in done.iter().enumerate() { if *d > 0 { *falls += (*d == 1 || *d == 4) as usize; *aim_falls += (*d == 4) as usize; *ups += (*d == 5) as usize; if ends.len() < 20000 { ends.push(info[e * INFO..][..INFO].try_into().unwrap()); } } }
            }
        };
        live(40, None, &mind, &mut desks, &mut past, &mut g, &mut obs, &mut falls, &mut aim_falls, &mut seen, &mut ends, &mut ups);
        if fresh { for _ in 0..6 { world.measure(&past, &cl, &mut rng); } }
        if a.0.iter().any(|x| x == "--check") { check(&mut desks, &mut world, &mut mind, (style > 0.0).then_some((&judge, style)), &guide, &past, &cl, span); return; }
        let (t0, first, mut tick) = (Instant::now(), it, Instant::now());
        let mut log = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dir}/log.txt")).unwrap();
        let mut mark = [0f64; 2];
        let (mut err, mut sum, mut size, mut n, mut m) = (0.0, vec![0.0; 3 + PARTS.len().max(ASKED.len())], 0.0, 0, 0);
        let mut lost = 0;
        // What is handed over is the mean of the last few hundred versions, which is steadier than any one of them.
        let mut mean = { let mut o = vec![]; mind.save(&mut o); Mind::load(&mut &o[..]) };
        while t0.elapsed().as_secs_f64() < minutes * 60.0 {
            let s = Instant::now();
            live(every, (elder.is_some() && it > start && it < start + copying).then_some(&said[..]), &mind, &mut desks, &mut past, &mut g, &mut obs, &mut falls, &mut aim_falls, &mut seen, &mut ends, &mut ups);
            if it < 4000 && it % 4 == 0 && mind.kind == Kind::Follow { mind.nets[0].norm.learn(&blocks_of(&obs, envs)); }
            spent[0] += s.elapsed().as_secs_f64();
            let s = Instant::now();
            let share = 1.0 / threads as f32;
            let age = if fresh { it - start } else { 1000 };
            let k = if age < 200 { 1 } else if age < 400 { 4 } else { 8 };
            // While it only copies, nobody dreams, so the model and the judge can wait.
            let only = elder.is_some() && it < start + copying;
            for _ in 0..if only { 0 } else { lessons } {
                let t = each(&mut desks, |_, w| w.study(&world, &past, &cl, k, share));
                for x in &t { err += x[0] / threads as f64; }
                let g_: Vec<Grad> = desks.iter_mut().map(|w| std::mem::take(&mut w.gw)).collect();
                world.net.learn(&g_.iter().collect::<Vec<_>>(), 1e-3, 5.0);
                for (w, g) in desks.iter_mut().zip(g_) { w.gw = g; }
                m += 1;
            }
            if will && style > 0.0 && !only {
                let t = each(&mut desks, |_, w| w.teach(&judge, &past, &cl, share));
                for x in &t { mark[0] += x[0] / threads as f64; mark[1] += x[1] / threads as f64; }
                let g_: Vec<Grad> = desks.iter_mut().map(|w| std::mem::take(&mut w.gj)).collect();
                judge.net.learn(&g_.iter().collect::<Vec<_>>(), 2e-4, 5.0);
                for (w, g) in desks.iter_mut().zip(g_) { w.gj = g; }
            }
            spent[1] += s.elapsed().as_secs_f64();
            let s = Instant::now();
            let copy = elder.is_some() && (only || it % 2 == 0);
            if let (Some(e), true) = (&elder, copy) {
                let per = envs / threads;
                let parts: Vec<std::sync::Mutex<&mut [f32]>> = said.chunks_mut(per * OUT).map(std::sync::Mutex::new).collect();
                each(&mut elders, |i, w| w.act(e, &obs[i * per * OBS..][..per * OBS], &mut parts[i].lock().unwrap(), &vec![0.0; per]));
                drop(parts);
                for x in each(&mut desks, |i, w| w.copy(&mind, &obs[i * per * OBS..][..per * OBS], &said[i * per * OUT..][..per * OUT], share)) { apart += x / threads as f64; }
                copies += 1;
                let g_: Vec<Vec<Grad>> = desks.iter_mut().map(|w| std::mem::take(&mut w.gm)).collect();
                mind.learn(&g_, [lr, 0.0]);
                for (w, g) in desks.iter_mut().zip(g_) { w.gm = g; }
            }
            if !copy && age >= 300 && (!will || it >= start + 150) {
                let t = each(&mut desks, |_, w| w.dream(&world, &mind, (style > 0.0).then_some((&judge, style)), &guide, &past, &cl, span, 100.0 * lvl, 0.25 * lvl.clamp(floor, 1.0), share));
                for x in &t { for (a, b) in sum.iter_mut().zip(x) { *a += b / threads as f64; } }
                let g_: Vec<Vec<Grad>> = desks.iter_mut().map(|w| std::mem::take(&mut w.gm)).collect();
                { let x = mind.learn(&g_, [lr, lr * others]); if x.is_finite() { size += x; } else { lost += 1; } }
                for (w, g) in desks.iter_mut().zip(g_) { w.gm = g; }
                n += 1;
            }
            spent[2] += s.elapsed().as_secs_f64();
            it += 1;
            if it % 10 == 0 { for (a, b) in mean.nets.iter_mut().zip(&mind.nets) { a.near(b, 0.04); } }
            if it % 100 == 0 {
                let mut e = [0f32; INFO];
                for x in &ends { for j in 0..INFO { e[j] += if j == 13 { x[13] } else { x[j] / x[13].max(1.0) }; } }
                let c = ends.len().max(1) as f32;
                let e = e.map(|x| x / c);
                let pm = falls as f64 / (seen as f64 * 0.02 / 60.0);
                let ms = spent.map(|x| (x * 10.0).round());
                let of_aim = 100.0 * aim_falls as f64 / falls.max(1) as f64;
                let q = n.max(1) as f64;
                let n5 = if will { ["speed", "turn", "high", "lean", "feet"] } else { ["joint", "key", "root", "tilt", "vel"] };
                let line = format!("{it} {:.1}min {:.0}ms {ms:?} lvl {lvl:.2} falls/min {pm:.2} ({:.0}% aiming) len {:.1}s rew {:.3} {} {:.2} {} {:.2} {} {:.2} {} {:.2} {} {:.2} slip {:.3} eff {:.2} pow {:.2} rate {:.1} hit {:.2} off {:.1}cm mark {:.2} {:.2} | model {:.2} dream {:.3} size {:.1} lost {lost} {}",
                    t0.elapsed().as_secs_f64() / 60.0, tick.elapsed().as_secs_f64() * 10.0, of_aim, e[13] * 0.02, e[0], n5[0], e[1], n5[1], e[2], n5[2], e[3], n5[3], e[4], n5[4], e[5], e[6], e[7], e[8], e[9], e[11], e[12] * 100.0, mark[0] / m.max(1) as f64 * lessons as f64, mark[1] / m.max(1) as f64 * lessons as f64, err / m.max(1) as f64, sum[0] / q, size as f64 / q,
                    if will { ASKED.iter() } else { PARTS.iter() }.map(|p| p.0).chain(["tell", "style"]).enumerate().map(|(i, p)| format!("{p} {:.3}", sum[1 + i] / q)).collect::<Vec<_>>().join(" "));
                let line = if copies > 0 { format!("{line} | apart {:.3}", apart / copies as f64) } else { line };
                let up = ups as f64 / c as f64;
                let line = if rises { format!("{line} | {:.0}% of {} got up", 100.0 * up, ends.len()) } else { line };
                (apart, copies, ups) = (0.0, 0, 0);
                let line = if will { let u = unrest(&past); format!("{line} | unrest {:.2} {:.2} | trips/min {:.3}", u[0], u[1], std::mem::take(&mut past.tripped) as f64 / (seen as f64 * 0.02 / 60.0)) } else { line };
                println!("{line}");
                writeln!(log, "{line}").unwrap();
                falls = 0; aim_falls = 0; seen = 0; ends.clear(); mark = [0.0; 2]; spent = [0.0; 3]; err = 0.0; sum.fill(0.0); size = 0.0; lost = 0; n = 0; m = 0; tick = Instant::now();
                let well = if rises { up > 0.75 } else { pm < 2.5 };
                if well && it - first > 600 { lvl = (lvl + 0.04).min(if will { 1.4 } else { 1.0 }); } else if pm > 6.0 { lvl = (lvl - 0.01).max(0.0); }
                task(&mut g, lvl);
            }
            if it % 500 == 0 {
                let mut o = vec![];
                o.extend(lvl.to_le_bytes()); o.extend((it as u64).to_le_bytes());
                world.save(&mut o); mind.save(&mut o);
                std::fs::write(format!("{dir}/tmp"), &o).unwrap();
                std::fs::rename(format!("{dir}/tmp"), format!("{dir}/last.bin")).unwrap();
                if will { std::fs::write(format!("{dir}/skills.bin"), mean.export()).unwrap(); }
                println!("  hardest: {}", g.worst().iter().take(12).map(|(n, f)| format!("{n} {f:.2}")).collect::<Vec<_>>().join(", "));
            }
        }
    }

    /// Slopes against small nudges of output offsets, which bfloat16 does not blur.
    fn check(desks: &mut [Worker], world: &mut World, mind: &mut Mind, judge: Option<(&Judge, f32)>, guide: &Guide, past: &Past, cl: &Clips, span: usize) {
        ready();
        println!("senses from bones, mean error: {:?}", compare(past, cl, &mut Rng::new(4)));
        let w = &mut desks[0];
        for k in 0..2 {
            for j in [0usize, 1, 5, 20, 40] {
                let f = |world: &World, mind: &Mind, w: &mut Worker| { w.rng = Rng::new(99); if k == 0 { w.study(world, past, cl, 4, 1.0)[0] } else { w.dream(world, mind, judge, guide, past, cl, span, 60.0, 0.5, 1.0)[0] } };
                let h = if k == 0 { 0.02 } else { 0.05 };
                f(world, mind, w);
                let g = if k == 0 { w.gw.offset(j) } else { w.gm.last().unwrap().offset(j) };
                let mut at = |d: f32| { if k == 0 { world.net.nudge(j, d) } else { mind.nets.last_mut().unwrap().nudge(j, d) }; let r = f(world, mind, w); if k == 0 { world.net.nudge(j, -d) } else { mind.nets.last_mut().unwrap().nudge(j, -d) }; r };
                let d = (at(h) - at(-h)) / (2.0 * h as f64);
                println!("{} output {j}: slope {g:.5}, nudged {d:.5}", ["model", "dream"][k]);
            }
        }
        let t = Instant::now();
        for _ in 0..5 { w.study(world, past, cl, 8, 1.0); }
        println!("study {:.1} ms", t.elapsed().as_secs_f64() * 200.0);
        let t = Instant::now();
        for _ in 0..5 { w.dream(world, mind, judge, guide, past, cl, span, 60.0, 0.5, 1.0); }
        println!("dream {:.1} ms on one thread", t.elapsed().as_secs_f64() * 200.0);
    }
}
