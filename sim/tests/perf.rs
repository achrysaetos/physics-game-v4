use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;
#[test]
fn one_person_cost() {
    for hz in [6000.0, 3000.0, 1500.0] {
        let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
        w.rates = Rates::at(hz);
        let c = w.mat("concrete");
        w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        person::spawn(&mut w, Arc::new(PersonDef::standard("m", true, 1.80, 82.0)), V3::ZERO, 0.0);
        let t0 = std::time::Instant::now();
        let n = (1.5 * hz) as u64;
        for _ in 0..n { w.step(); }
        let t = t0.elapsed().as_secs_f64();
        println!("{hz} Hz: {:.2} us per step, {:.3} ms per 60 Hz frame, {:.3} ms per control step, pairs {} active {}", t / n as f64 * 1e6, t / 90.0 * 1e3, t / 75.0 * 1e3, w.pairs.len(), w.active.len());
    }
}
