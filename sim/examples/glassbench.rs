//! Cost of a breaking glass partition, in 0.1 s slices.
use sim::{math::*, scene, world::*, damage::Muzzle};
fn main() {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    scene::load(&mut w, &serde_json::from_str(include_str!("../../spec/room.json")).unwrap());
    for _ in 0..600 { w.step(); }
    w.fire(&Muzzle { kind: failure::Kind::Nine, gun: 0, dt: 0.0, pos: v3(-4.5, 1.4, 2.6), dir: V3::X, vel: V3::X * 360.0, gas_mass: 0.35e-3, gas_pressure: 35e6, gas_temperature: 1400.0 });
    let end: f64 = std::env::args().nth(1).map_or(1.5, |s| s.parse().unwrap());
    for i in 0..(end * 10.0) as usize {
        let t = std::time::Instant::now();
        for _ in 0..600 { w.step(); }
        println!("{:.1} s: {:6.0} ms, {} pieces, {} moving, {} pairs, {} active, {} specks", (i + 1) as f64 * 0.1, t.elapsed().as_secs_f64() * 1e3, w.debris.chips.iter().filter(|c| c.alive).count(), w.debris.moving(), w.pairs.len(), w.active.len(), w.specks.live().count());
    }
}
