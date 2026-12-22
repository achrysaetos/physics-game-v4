//! What the clothes of one person cost, alone: node steps a second at rest in place, while a bone frame is shaken.
use sim::math::*;
use sim::person::{self, *};
use sim::soft::{bones::*, cage::Cage, lanes::*, layer::*};
use sim::world::*;
use std::sync::Arc;
fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    let mut w = World::new(serde_json::from_slice(&std::fs::read(format!("{root}spec/materials.json")).unwrap()).unwrap());
    let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{root}spec/people/shooter.json")).unwrap()).unwrap();
    person::spawn(&mut w, Arc::new(d), V3::ZERO, 0.0);
    let cage = Cage::read(&std::fs::read(format!("{root}web/public/assets/people/soft/shooter.cage")).unwrap()).unwrap();
    let bones = Skeleton::of(&Joints::of(&w.people[0].def), &w.people[0], &w, true);
    let folds: Vec<_> = cage.sheets.iter().map(|s| fold_weights(s.drive.as_ref().unwrap(), &bones.turns)).collect();
    let mut layers: Vec<Layer> = cage.sheets.iter().map(Layer::still).collect();
    for ((l, s), f) in layers.iter_mut().zip(&cage.sheets).zip(&folds) { l.wake(s, &bones.frames, f); }
    let n: usize = std::env::args().nth(1).map_or(2000, |a| a.parse().unwrap());
    let (_, mut desk) = (0, Desk::default());
    let t = std::time::Instant::now();
    let mut fast = 0.0f32;
    for k in 0..n {
        let mut frames = bones.frames.clone();
        let dy = 0.01 * (k as f32 * 0.3).sin();
        for f in &mut frames { f.o += F3::new(0.0, dy, 0.0); }
        for (i, (l, s)) in layers.iter_mut().zip(&cage.sheets).enumerate() {
            let m = Moment { hems: None, bones: &frames, folds: folds[i], under: folds[1], lean: [F3::new(0.0, 0.0, 1.0); 5], dt: 1.0 / 300.0, haste: 1.0, most: 15.0, torn: 3.0, solids: &[], worn: &[], flesh: &[], quiver: [F3::ZERO; 3], flip: k & 1 == 0, fresh: k == 0 };
            fast = fast.max(l.step(s, &m, &mut desk).fastest);
        }
    }
    let s = t.elapsed().as_secs_f64() / n as f64;
    println!("{} nodes, {:.1} us a step, {:.0} ns a node, {:.2} ms a picture at 300 Hz (fastest {:.2})", cage.nodes(), s * 1e6, s * 1e9 / cage.nodes() as f64, s * 5e3, fast.sqrt());
}
