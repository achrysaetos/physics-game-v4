//! think BRAIN: microseconds one decision of a body's brain takes.
use sim::person::{track::{ASK, SELF}, Brain};
use std::time::Instant;

fn main() {
    let b = Brain::read(&std::fs::read(std::env::args().nth(1).unwrap()).unwrap()).unwrap();
    let Brain::Skills(s) = b else { panic!("not a learned walking body") };
    let mut r = sim::math::Rng::new(5);
    let x: Vec<Vec<f32>> = (0..64).map(|_| (0..SELF + ASK).map(|_| r.normal() as f32 * 0.3).collect()).collect();
    let mut best = f64::INFINITY;
    let mut sum = 0.0;
    for _ in 0..40 {
        let t = Instant::now();
        for x in &x { sum += s.decide(x)[0]; }
        best = best.min(t.elapsed().as_secs_f64() * 1e6 / 64.0);
    }
    println!("{best:.0} us a decision ({sum:.6})");
}
