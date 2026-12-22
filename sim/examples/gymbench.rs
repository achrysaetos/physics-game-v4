use sim::train::*;
fn main() {
    let n: usize = std::env::args().nth(1).map_or(64, |s| s.parse().unwrap());
    let it: usize = std::env::args().nth(2).map_or(40, |s| s.parse().unwrap());
    let th: usize = std::env::args().nth(3).map_or(1, |s| s.parse().unwrap());
    let mut g = Gym::new(n, th, 1000.0, 1, serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let [no, np, na, nm, ni] = g.dims();
    let (mut o, mut p, mut r, mut d, mut m, mut l, mut f) = (vec![0f32; n * no], vec![0f32; n * np], vec![0f32; n], vec![0u8; n], vec![0f32; n * nm], vec![0f32; n * np], vec![0f32; n * ni]);
    let a = vec![0f32; n * na];
    let t = std::time::Instant::now();
    for _ in 0..it { g.step(&a, &mut o, &mut p, &mut r, &mut d, &mut m, &mut l, &mut f); }
    println!("dims {:?}; {:.0} steps/s", g.dims(), (n * it) as f64 / t.elapsed().as_secs_f64());
}
