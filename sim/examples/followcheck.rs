//! First steps of the clip follower with no learned correction: errors should start small.
#[cfg(not(target_feature = "avx512f"))]
fn main() { eprintln!("build with RUSTFLAGS=\"-C target-cpu=native\""); }
#[cfg(target_feature = "avx512f")]
fn main() {
    use sim::batch::follow::*;
    let a: Vec<String> = std::env::args().collect();
    let clips = sim::batch::clips::read(&std::fs::read(&a[1]).unwrap());
    let w: Vec<f32> = clips.iter().map(|c| if a.len() < 3 || a[2..].iter().any(|n| c.name.starts_with(n.as_str())) { 1.0 } else { 0.0 }).collect();
    let mats: Vec<sim::body::Material> = serde_json::from_str(include_str!("../../spec/materials.json")).unwrap();
    let n = 256;
    let mut g = Gym::new(n, 1, 1000.0, 5, &clips, &w, &mats);
    if std::env::var("WAYS").is_ok() { return g.describe(); }
    g.task = Task { push: 0.0, vary: 0.0, hurt: 0.0, load: 0.0, effort: 1.0, hop: 0.0, arms: 0.0, aim: 0.0, jolt: 0.0, fell: 0.0, fade: 0.0, wall: 0.0, fallen: 0.0, crawl: 0.0, zeal: 1.0 };
    let (mut o, mut p, mut r, mut d, mut l, mut f) = (vec![0f32; n * OBS], vec![0f32; n * PRI], vec![0f32; n], vec![0u8; n], vec![0f32; n * PRI], vec![0f32; n * INFO]);
    let mut st = vec![0f32; n * STATE];
    let act = vec![0f32; n * sim::person::track::OUT];
    let mut gone = vec![false; n];
    let mut prev = vec![0f32; n * INFO];
    let name = ["rew", "joint", "key", "root", "tilt", "vel", "slip", "eff", "pow", "rate", "jerk", "hit", "off m"];
    for t in 0..60 {
        g.step(&act, &mut o, &mut p, &mut r, &mut d, &mut l, &mut f, &mut st);
        let mut m = vec![0f32; INFO];
        let mut k = 0;
        for i in 0..n { if gone[i] { continue; } k += 1; for j in 0..INFO { m[j] += f[i * INFO + j] - prev[i * INFO + j]; } if d[i] > 0 { gone[i] = true; } }
        prev.copy_from_slice(&f);
        if t < 8 || t % 10 == 9 { println!("step {:2} alive {k:3} {}", t + 1, name.iter().enumerate().map(|(j, s)| format!("{s} {:.3}", m[j] / k.max(1) as f32)).collect::<Vec<_>>().join("  ")); }
    }
}
