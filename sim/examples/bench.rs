use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;
fn main() {
    let hz: f64 = std::env::args().nth(1).map_or(1500.0, |s| s.parse().unwrap());
    let sec: f64 = std::env::args().nth(2).map_or(3.0, |s| s.parse().unwrap());
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    w.rates = Rates::at(hz);
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    person::spawn(&mut w, Arc::new(PersonDef::standard("m", true, 1.80, 82.0)), V3::ZERO, 0.0);
    let t0 = std::time::Instant::now();
    let n = (sec * hz) as u64;
    for _ in 0..n { w.step(); }
    let t = t0.elapsed().as_secs_f64();
    println!("{hz} Hz: {:.2} us per step, {:.3} ms per control step", t / n as f64 * 1e6, t / sec / 50.0 * 1e3);
}
