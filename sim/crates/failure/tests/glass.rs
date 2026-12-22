//! Panes: the glass adds up, the crack front keeps its speed, a tempered pane hangs and then falls.
mod common;
use failure::glass::{Pane, PaneSpec, Shed, CRACK_SPEED};
use failure::{Frame, Material, Rng};
use glam::{DVec2, DVec3};

const DT: f64 = 1.0 / 6000.0;

fn spec(mat: Material, thick: f64) -> PaneSpec {
    PaneSpec::new(Frame::on(DVec3::new(-3.0, 1.2, 0.5), DVec3::X, DVec3::Z), DVec2::new(2.0, 2.4), thick, mat)
}

struct Run {
    pane: Pane,
    shed: Vec<(f64, Shed)>,
}

fn run(mat: Material, thick: f64, seed: u64, at: DVec2, push: f64, hole: f64, until: f64) -> Run {
    let rng = &mut Rng::new(seed);
    let s = spec(mat, thick);
    let mut pane = Pane::new(s, seed as u32);
    let first = pane.strike(s.frame.to_world(at.extend(0.0)), s.frame.n * -push, hole, 60.0, rng);
    let mut shed = vec![(0.0, first)];
    while pane.time < until {
        let out = pane.step(DT, rng);
        if out != Shed::default() {
            shed.push((pane.time, out));
        }
    }
    Run { pane, shed }
}

fn fallen(r: &Run) -> usize {
    r.shed.iter().map(|s| s.1.freed.len()).sum()
}

#[test]
fn shards_tile_the_pane() {
    for (mat, thick) in [(Material::GlassTempered, 0.010), (Material::GlassAnnealed, 0.006)] {
        for seed in 0..12 {
            let rng = &mut Rng::new(seed + 90);
            // Strikes near corners and edges too.
            let at = DVec2::new(rng.range(-0.98, 0.98), rng.range(-1.18, 1.18));
            let r = run(mat, thick, seed, at, 0.8, 0.007, 0.0);
            let area: f64 = r.pane.shards.iter().map(|s| s.area).sum();
            assert!((area - 4.8).abs() < 1e-6, "{mat:?} seed {seed}: {area}");
            let hit = r.pane.shards.iter().filter(|s| failure::geom::poly_contains(&s.poly, DVec2::new(0.317, -0.411))).count();
            assert_eq!(hit, 1, "{mat:?} seed {seed}: shards overlap or leave a gap");
        }
    }
}

#[test]
fn tempered_glass_breaks_into_hundreds_of_clumps_of_centimetre_dice() {
    let r = run(Material::GlassTempered, 0.010, 1, DVec2::new(0.3, 0.2), 0.8, 0.007, 0.0);
    let n = r.pane.shards.len();
    assert!((400..900).contains(&n), "{n} clumps");
    assert!((0.006..0.0125).contains(&r.pane.spec.dice_size()));
    // EN 12150 asks for at least 40 pieces in a 50 mm square.
    let dice: f64 = r.pane.shards.iter().map(|s| s.dice_count()).sum();
    assert!(dice / 4.8 * 0.0025 >= 40.0, "{} per 50 mm square", dice / 4.8 * 0.0025);
}

#[test]
fn the_crack_front_runs_at_its_speed_and_can_be_watched() {
    let mut pane = Pane::new(spec(Material::GlassTempered, 0.010), 3);
    let rng = &mut Rng::new(3);
    pane.strike(pane.spec.frame.o, DVec3::ZERO, 0.007, 60.0, rng);
    let mut sum = 0.0;
    for i in 1..=600 {
        // A hundredth of the world step, as in slow motion.
        sum += pane.step(DT / 100.0, rng).crazed;
        if i == 200 {
            let r: f64 = CRACK_SPEED * 200.0 * DT / 100.0;
            assert!((sum - std::f64::consts::PI * r * r).abs() < 0.03 * sum, "{sum} at radius {r}");
        }
    }
    let far = pane.arrival(DVec2::new(1.0, 1.2));
    assert!((0.95e-3..1.15e-3).contains(&far), "the corner cracks at {far}");
}

#[test]
fn a_tempered_pane_hangs_then_drops() {
    for seed in 0..4 {
        let r = run(Material::GlassTempered, 0.010, seed, DVec2::new(0.25, 0.2), 0.9, 0.007, 3.0);
        let n = r.pane.shards.len();
        let by = |t: f64| r.shed.iter().filter(|s| s.0 < t).map(|s| s.1.freed.len()).sum::<usize>();
        assert!(by(0.15) < n / 20, "seed {seed}: {} of {n} gone at once", by(0.15));
        assert!(by(3.0) > n * 7 / 10, "seed {seed}: only {} of {n} fell", by(3.0));
        let half = (0..3000).map(|i| i as f64 * 1e-3).find(|&t| by(t) > n / 2).unwrap();
        assert!((0.2..2.0).contains(&half), "seed {seed}: half down at {half}");
        assert!(r.pane.settled());
        let grains: usize = r.shed.iter().map(|s| s.1.grains.len()).sum();
        assert!((1000..6000).contains(&grains), "{grains} grains");
    }
}

#[test]
fn window_glass_keeps_long_shards_in_the_frame() {
    let mut stood = 0;
    for seed in 0..8 {
        let r = run(Material::GlassAnnealed, 0.006, seed, DVec2::new(0.1, 0.1), 0.8, 0.007, 1.0);
        let n = r.pane.shards.len();
        assert!((8..90).contains(&n), "{n} shards");
        stood += (0..n).filter(|&i| r.pane.is_standing(i)).count() * 10 / n;
        let long = r.pane.shards.iter().map(|s| s.poly.iter().map(|p| (*p - s.centre).length()).fold(0.0, f64::max)).fold(0.0, f64::max);
        assert!(long > 0.3, "longest shard {long}");
        assert!(r.pane.lines.iter().all(|l| l.path.len() == l.time.len() && l.time.windows(2).all(|w| w[1] >= w[0])));
        assert!(!r.pane.solid_at(DVec2::new(0.1, 0.1)), "there is a hole where it was shot");
    }
    assert!(stood >= 8 * 6, "most of it stays up, {stood} of 80");
}

#[test]
fn a_body_takes_more_glass_out_than_a_bullet() {
    let sum = |push, hole| (0..6).map(|s| fallen(&run(Material::GlassAnnealed, 0.006, s, DVec2::ZERO, push, hole, 1.0))).sum::<usize>();
    let (small, big) = (sum(0.8, 0.007), sum(14.0, 0.16));
    assert!(big > small, "{big} against {small}");
}

#[test]
fn the_same_seed_breaks_the_same_way_and_a_clone_carries_on_alike() {
    let a = run(Material::GlassTempered, 0.010, 5, DVec2::new(-0.4, 0.5), 0.9, 0.007, 0.8);
    let b = run(Material::GlassTempered, 0.010, 5, DVec2::new(-0.4, 0.5), 0.9, 0.007, 0.8);
    assert_eq!(a.pane, b.pane);
    let (mut p, mut q) = (a.pane.clone(), b.pane);
    let (mut r, mut s) = (Rng::new(1), Rng::new(1));
    for _ in 0..600 {
        assert_eq!(p.step(DT, &mut r), q.step(DT, &mut s));
    }
    let c = run(Material::GlassTempered, 0.010, 6, DVec2::new(-0.4, 0.5), 0.9, 0.007, 0.0);
    assert_ne!(a.pane.shards[40].poly, c.pane.shards[40].poly);
}

#[test]
fn a_dropped_clump_breaks_into_few_bodies_and_loses_no_glass() {
    let r = run(Material::GlassTempered, 0.010, 2, DVec2::new(0.25, 0.2), 0.9, 0.007, 1.5);
    let rng = &mut Rng::new(4);
    let mut broke = 0;
    for f in r.shed.iter().flat_map(|s| &s.1.freed) {
        let m = f.shard.mass();
        if let Some(b) = f.shard.shatter(m * 9.81 * 1.2, rng) {
            broke += 1;
            assert!(b.shards.len() <= 2 && b.grains.len() <= 14);
            let after: f64 = b.shards.iter().map(|s| s.mass()).sum::<f64>() + b.grains.iter().map(|g| g.mass).sum::<f64>();
            assert!((after - m).abs() < 0.02 * m, "{after} of {m}");
        }
        assert!(f.shard.shatter(1e-4, rng).is_none(), "a gentle touch breaks nothing");
    }
    assert!(broke > 100);
}

#[test]
fn shard_meshes_are_finite_and_stay_inside_their_outline() {
    for (mat, thick) in [(Material::GlassTempered, 0.010), (Material::GlassAnnealed, 0.006)] {
        let r = run(mat, thick, 8, DVec2::new(0.2, -0.6), 0.9, 0.007, 0.0);
        for s in r.pane.shards.iter().step_by(9) {
            let m = s.mesh();
            assert!(!m.tri.is_empty());
            let reach = s.poly.iter().map(|p| (*p - s.centre).length()).fold(0.0, f64::max) + 0.02;
            for p in &m.pos {
                assert!(p.iter().all(|x| x.is_finite()));
                assert!((p[0] as f64).hypot(p[1] as f64) < reach && (p[2] as f64).abs() < thick);
            }
            let (v, _) = s.hull().volume_and_centre();
            assert!((v * 2500.0 - s.mass()).abs() < 0.05 * s.mass());
        }
    }
}
