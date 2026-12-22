//! Prints what each call costs. `cargo run --release --example cost`
use failure::body::{Anatomy, Site};
use failure::glass::{Pane, PaneSpec};
use failure::*;
use glam::{DQuat, DVec2, DVec3};
use std::hint::black_box;
use std::time::Instant;

fn time(what: &str, n: usize, mut f: impl FnMut(u64)) {
    let mut t: Vec<f64> = (0..n as u64)
        .map(|i| {
            let s = Instant::now();
            f(i);
            s.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    t.sort_by(f64::total_cmp);
    println!("{what:<44}{:>9.2} median {:>9.2} p90", t[n / 2], t[n * 9 / 10]);
}

fn main() {
    println!("microseconds");
    let air = Air::default();
    let slab = |thick: f64| move |o: DVec3, d: DVec3| Some(Exit { dist: if d.z < 0.0 { (o.z + thick) / -d.z } else { 1.0 }, normal: DVec3::NEG_Z });
    let down = DVec3::new(0.05, 0.02, -1.0).normalize();
    let mut b = Bullet::fired(Kind::Nine, DVec3::ZERO, down * 350.0, &mut Rng::new(1));
    time("advance, 100 steps of 1/6000 s", 2000, |_| {
        for _ in 0..100 {
            black_box(b.advance(1.0 / 6000.0, &air));
        }
    });
    use Material::*;
    for (m, t) in [(Drywall, 0.0125), (Concrete, 0.3), (Brick, 0.1), (Plaster, 0.015), (Tile, 0.009), (Steel, 0.001), (Steel, 0.01), (Aluminium, 0.002), (Pine, 0.045), (Plywood, 0.018), (Polymer, 0.0025), (Cardboard, 0.004), (Cloth, 0.0008), (Kevlar, 0.006), (MineralWool, 0.09), (GlassAnnealed, 0.006)] {
        let mut scars = Vec::new();
        time(&format!("hit, {m:?} {} mm", t * 1e3), 400, |i| {
            let rng = &mut Rng::new(i);
            let b = Bullet::fired(Kind::Nine, DVec3::ZERO, down * 350.0, rng);
            scars.push(hit(&b, &Hit::new(DVec3::ZERO, DVec3::Z, m), &slab(t), rng));
        });
        let tris = scars.iter().map(|r| r.scar.geometry().mesh.tri.len()).sum::<usize>() / scars.len();
        let loose = scars.iter().map(|r| r.pieces.len()).sum::<usize>() / scars.len();
        let grains = scars.iter().map(|r| r.grains.len()).sum::<usize>() / scars.len();
        time(&format!("  its geometry: {tris} triangles, {loose} pieces, {grains} grains"), 400, |i| {
            black_box(scars[i as usize].scar.geometry());
        });
    }
    let body = Anatomy::standard();
    time("wound, chest", 1000, |i| {
        let rng = &mut Rng::new(i);
        let b = Bullet::fired(Kind::Nine, DVec3::Z * 0.16, down * 350.0, rng);
        let site = Site { anatomy: &body, segment: 3, pos: DVec3::ZERO, rot: DQuat::IDENTITY, from_inside: false, to_inside: false };
        black_box(body::wound(&b, &Hit::new(DVec3::Z * 0.16, DVec3::Z, Skin), &site, &slab(0.07), rng));
    });
    for (m, t) in [(GlassTempered, 0.010), (GlassAnnealed, 0.006)] {
        let spec = PaneSpec::new(Frame::on(DVec3::ZERO, DVec3::Z, DVec3::X), DVec2::new(2.0, 2.4), t, m);
        let mut last = None;
        time(&format!("{m:?} pane 2.0 x 2.4 m: strike"), 40, |i| {
            let rng = &mut Rng::new(i);
            let mut p = Pane::new(spec, i as u32);
            p.strike(DVec3::new(0.2, 0.3, 0.0), DVec3::NEG_Z, 0.007, 60.0, rng);
            last = Some(p);
        });
        let mut p = last.unwrap();
        let rng = &mut Rng::new(1);
        time("  step of 1/6000 s while it hangs", 3000, |_| {
            black_box(p.step(1.0 / 6000.0, rng));
        });
        let n = p.shards.len();
        time(&format!("  mesh of one of {n} shards"), n.min(400), |i| {
            black_box(p.shards[i as usize].mesh());
        });
        time("  shatter one shard", n.min(400), |i| {
            black_box(p.shards[i as usize].shatter(5.0, rng));
        });
        time("  clone", 200, |_| {
            black_box(p.clone());
        });
    }
}
