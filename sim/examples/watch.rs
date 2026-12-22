//! watch CHECKPOINT CLIPS OUT(.png|.mp4) SECONDS PUSH clip[@SECOND]...: the follower in the batch simulator, one row or
//! column per clip. GHOST=1 adds a row for the clip itself. HEAPS=1 starts it from the ways limp bodies come to lie.
#[cfg(not(target_feature = "avx512f"))]
fn main() { eprintln!("build with RUSTFLAGS=\"-C target-cpu=native\""); }

#[cfg(target_feature = "avx512f")]
fn main() {
    use sim::{batch::{clips::read, dream::*, follow::*, nn::*, show::*}, film::Film, math::*, person::track::OUT};
    use std::io::Write;
    ready();
    let a: Vec<String> = std::env::args().collect();
    let clips = read(&std::fs::read(&a[2]).unwrap());
    let mut f = std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap());
    let mut b = [0u8; 16];
    std::io::Read::read_exact(&mut f, &mut b).unwrap();
    let world = World::load(&mut f);
    let mind = Mind::load(&mut f);
    let mats: Vec<sim::body::Material> = serde_json::from_str(include_str!("../../spec/materials.json")).unwrap();
    let (secs, push): (f64, f64) = (a[4].parse().unwrap(), a[5].parse().unwrap());
    let steps = (secs * 50.0) as usize;
    let names = &a[6..];
    let mut runs = vec![];
    for n in names {
        let (name, at) = n.split_once('@').map_or((n.as_str(), None), |(a, b)| (a, Some(b.parse::<f64>().unwrap())));
        let w: Vec<f32> = clips.iter().map(|c| (c.name == *name) as u32 as f32).collect();
        let mut g = Gym::new(16, 1, 1000.0, 5, &clips, &w, &mats);
        g.task = Task { push, vary: 0.0, hurt: 0.0, load: 0.0, effort: 1.0, hop: 0.0, arms: 0.0, aim: 0.0, jolt: 0.0, fell: 0.0, fade: 0.0, wall: 0.0, fallen: 0.0, crawl: 0.0, zeal: std::env::var("ZEAL").map_or(1.0, |x| x.parse().unwrap()) };
        g.lesson = mind.lesson();
        if std::env::var("HEAPS").is_ok() { g.drop(4); g.task.fallen = 1.0; }
        if let Some(t) = at { g.cue(0, (t * 50.0) as usize); }
        let judge = Judge::new(&g, |_| 1.0, &mut Rng::new(1));
        let mut d = Worker::new(1, 2, 1, 2, &world, &mind, &judge);
        let (mut o, mut p, mut r, mut dn, mut l, mut i, mut act, mut s) = (vec![0f32; 16 * OBS], vec![0f32; 16 * PRI], vec![0f32; 16], vec![0u8; 16], vec![0f32; 16 * PRI], vec![0f32; 16 * INFO], vec![0f32; 16 * OUT], vec![0f32; 16 * STATE]);
        g.observe(&mut o, &mut p);
        let (mut all, mut ghosts) = (vec![], vec![]);
        let mut falls = 0;
        for _ in 0..steps { d.act(&mind, &o, &mut act, &[0.0; 16]); g.step(&act, &mut o, &mut p, &mut r, &mut dn, &mut l, &mut i, &mut s); falls += dn.iter().filter(|x| **x == 1).count(); ghosts.push(g.ghost(0, &s[..STATE])); all.push(s[..STATE].to_vec()); }
        println!("{n}: {:.1} falls a minute over 16 bodies", falls as f64 / (16.0 * secs / 60.0));
        runs.push(all);
        if std::env::var("GHOST").is_ok() { runs.push(ghosts); }
    }
    let mut st = Stage::new("p01", &mats);
    let mut shot = |s: &[f32], w: usize, h: usize| { let look = v3(s[0] as f64, 0.88, s[2] as f64); let mut f = Film::new(w, h, look + v3(2.6, 0.9, 3.2), look, 0.52); f.begin(); st.state(&mut f, s); f };
    if a[3].ends_with("mp4") {
        let mut sh = Sheet::new(270, 400, runs.len().min(4), runs.len().div_ceil(4));
        let mut p = sh.film(&a[3], 50);
        let mut i = p.stdin.take().unwrap();
        for t in 0..steps { for (k, r) in runs.iter().enumerate() { let f = shot(&r[t], 270, 400); sh.put(k % 4, k / 4, &f); } i.write_all(sh.raw()).unwrap(); }
        drop(i);
        p.wait().unwrap();
    } else {
        let mut sh = Sheet::new(170, 260, 12, runs.len());
        for (k, r) in runs.iter().enumerate() { for c in 0..12 { let f = shot(&r[c * (steps - 1) / 11], 170, 260); sh.put(c, k, &f); } }
        sh.save(&a[3]);
    }
}
