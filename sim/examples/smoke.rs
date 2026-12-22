//! What one pistol shot leaves in the air, in numbers.
use sim::math::*;
use sim::{damage::Muzzle, specks, world::World};
fn main() {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 6.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    w.fire(&Muzzle { kind: failure::Kind::Nine, gun: 0, dt: 0.0, pos: v3(0.0, 1.4, 0.0), dir: V3::Z, vel: V3::Z * 360.0, gas_mass: 0.4e-3, gas_pressure: 3e7, gas_temperature: 1800.0 });
    println!("     ms  puffs  extinction cm2  along cm (mean, sd)  wide cm  radius cm  depth of one");
    for stop in [1, 3, 10, 30, 100, 300, 1000, 3000, 6000] {
        while w.time() < stop as f64 * 1e-3 { w.step(); }
        let s: Vec<_> = w.specks.live().filter(|s| s.kind == specks::SMOKE).collect();
        let n = s.len().max(1) as f64;
        let mean = |f: &dyn Fn(&&specks::Speck) -> f64| s.iter().map(f).sum::<f64>() / n;
        let z = mean(&|s| s.now(&w).z);
        let sd = mean(&|s| (s.now(&w).z - z).powi(2)).sqrt();
        println!("{stop:7} {:6} {:14.0} {:10.1} {:6.1} {:8.1} {:9.1} {:9.3}", s.len(), 1e4 * mean(&|s| 0.9 * s.opacity * s.size * s.size) * n, z * 100.0, sd * 100.0, 100.0 * mean(&|s| s.now(&w).x.powi(2)).sqrt(), 100.0 * mean(&|s| s.size), mean(&|s| s.opacity));
    }
}
