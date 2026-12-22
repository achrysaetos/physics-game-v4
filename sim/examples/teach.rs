//! Trains the balance controller on this machine: `teach RUN [--minutes 60] [--base brain.bin | --from X.net] [--teacher brain.bin] [--set push=60 still=0.4] ...`.
//! The same RUN name goes on from where it stopped.
#[cfg(all(target_arch = "x86_64", target_feature = "avx512f"))]
fn main() {
    let mut p = sim::teach::Plan::default();
    let mut a = std::env::args().skip(1).peekable();
    p.run = a.next().expect("a name for the run");
    while let Some(k) = a.next() {
        if k == "--set" {
            while let Some(x) = a.next_if(|x| !x.starts_with("--")) { let (n, v) = x.split_once('=').expect("knob=value"); p.knobs.push((n.into(), v.parse().unwrap())); }
            continue;
        }
        let v = a.next().unwrap_or_else(|| panic!("{k} wants a value"));
        let f = || v.parse::<f64>().unwrap_or_else(|_| panic!("{k} wants a number"));
        match &k[..] {
            "--from" => p.from = v, "--base" => p.base = v, "--teacher" => p.teacher = v, "--out" => p.out = v, "--clips" => p.clips = v, "--keep" => p.keep = v,
            "--envs" => p.envs = f() as usize, "--threads" => p.threads = f() as usize, "--hz" => p.hz = f(), "--minutes" => p.minutes = f(), "--seed" => p.seed = f() as u64,
            "--epochs" => p.epochs = f() as usize, "--batches" => p.batches = f() as usize, "--kl" => p.kl = f() as f32, "--std" => p.std = f() as f32, "--least" => p.least = f() as f32,
            "--style" => p.style = f() as f32, "--entropy" => p.entropy = f() as f32, "--every" => p.every = f() as usize, "--lr" => p.lr = f() as f32, "--even" => p.even = f() as f32, "--keep-to" => p.keep_to = f() as f32, "--copy" => p.copy = f() as f32, "--warm" => p.warm = f() as usize,
            "--level" => p.level = Some([f(), a.next().unwrap().parse().unwrap()]),
            "--aid" => p.aid = Some([f() as f32, a.next().unwrap().parse().unwrap()]),
            _ => panic!("no option {k}"),
        }
    }
    sim::teach::teach(p);
}
#[cfg(not(all(target_arch = "x86_64", target_feature = "avx512f")))]
fn main() { panic!("training needs an AVX-512 machine: RUSTFLAGS=\"-C target-cpu=native\""); }
