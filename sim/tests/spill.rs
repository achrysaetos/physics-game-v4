//! The box of screws goes over the edge of the bench.
use sim::math::*;
use sim::play::{input, Input, Play};
use sim::scene::{self, Room};
use sim::world::*;

struct Spill { p: Play, tray: u32, screws: Vec<u32> }

fn spill() -> Spill {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let room: Room = serde_json::from_str(include_str!("../../spec/room.json")).unwrap();
    let placed = scene::load(&mut w, &room);
    let of = |mesh: &str| room.props.iter().zip(&placed.props).filter(|(p, _)| p.id.starts_with(mesh)).map(|(_, b)| *b).collect::<Vec<_>>();
    let tray = of("screw_box")[0];
    let screws = of("screw_").into_iter().filter(|&b| b != tray).collect();
    for _ in 0..3000 { w.step(); }
    Spill { p: Play::new(w), tray, screws }
}

impl Spill {
    /// An arm takes it off the front edge in 0.3 s.
    fn sweep(&mut self) {
        let x = self.p.world.kin[self.tray as usize].x + v3(0.0, 0.0, 0.05);
        self.p.input(Input { kind: input::GRAB, a: [self.tray as f64, x.x, x.y, x.z, 60.0, 0.0, 0.0, 0.0] });
        for k in 1..=72 {
            let q = x + v3(0.12, -0.02, -0.45) * (k as f64 / 72.0);
            self.p.input(Input { kind: input::HAUL, a: [q.x, q.y, q.z, 0.0, 0.0, 0.0, 0.0, 0.0] });
            self.p.run(25);
        }
        self.p.input(Input { kind: input::RELEASE, a: [0.0; 8] });
    }
    fn energy(&self) -> f64 {
        let w = &self.p.world;
        self.screws.iter().chain([&self.tray]).map(|&b| {
            let (m, i, (x, _), k) = (w.bodies[b as usize].m, w.bodies[b as usize].inertia, w.shown(b), &w.kin[b as usize]);
            let r = k.rot.transpose() * k.w;
            m * 9.81 * x.y + 0.5 * m * k.v.length_squared() + 0.5 * r.dot(i * r)
        }).sum()
    }
    fn easy(&self) -> usize { self.screws.iter().filter(|&&b| self.p.world.bodies[b as usize].easy).count() }
}

#[test]
fn screws_spill_and_lie_still_near_where_they_fell() {
    let mut s = spill();
    s.sweep();
    let mut last = s.energy();
    let mut longer = 0;
    for ms in 0..3000 {
        s.p.run(6);
        longer = longer.max(s.easy());
        if ms % 10 == 9 {
            let e = s.energy();
            assert!(e < last + 0.002, "{:.1} mJ out of nothing at {ms} ms", (e - last) * 1e3);
            last = e;
        }
    }
    assert!(longer > 60, "only {longer} screws ever took longer steps");
    let w = &s.p.world;
    let down: Vec<V3> = s.screws.iter().map(|&b| w.kin[b as usize].x).filter(|x| x.y < 0.12).collect();
    assert!(down.len() > 100, "{} on the floor", down.len());
    assert!(s.screws.iter().all(|&b| w.kin[b as usize].x.y > 0.0), "one sank into the floor");
    let mid = down.iter().fold(V3::ZERO, |a, x| a + *x) / down.len() as f64;
    let mut far: Vec<f64> = down.iter().map(|x| (*x - mid).length()).collect();
    far.sort_by(f64::total_cmp);
    assert!((0.1..0.4).contains(&far[far.len() / 2]) && far[far.len() * 9 / 10] < 0.9, "half within {:.2} m, most within {:.2} m", far[far.len() / 2], far[far.len() * 9 / 10]);
    let moving = s.screws.iter().filter(|&&b| w.kin[b as usize].v.length() > 0.02).count();
    assert!(moving < 6, "{moving} still moving");
}

/// Rewinding copies the world at any step, also while small things have been moved ahead of the others.
#[test]
fn a_copy_taken_in_mid_air_goes_on_the_same() {
    let mut s = spill();
    s.sweep();
    s.p.run(1203);
    assert!(s.easy() > 30, "{} take longer steps", s.easy());
    let mut a = s.p.world.clone();
    let b = &mut s.p.world;
    for _ in 0..3000 { a.step(); }
    for _ in 0..3000 { b.step(); }
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn a_blow_in_mid_air_counts_from_that_very_step() {
    for late in 0..5 {
        let mut s = spill();
        s.sweep();
        s.p.run(1200 + late);
        let w = &mut s.p.world;
        let b = *s.screws.iter().filter(|&&b| w.bodies[b as usize].easy).max_by(|&&a, &&b| w.kin[a as usize].x.y.total_cmp(&w.kin[b as usize].x.y)).unwrap();
        let (x, v) = (w.shown(b).0, w.kin[b as usize].v);
        w.impulse_at(b, w.kin[b as usize].x, v3(0.0, 0.0042, 0.0));
        assert!(!w.bodies[b as usize].easy);
        assert!((w.shown(b).0 - x).length() < 1e-9, "it jumped {:?}", w.shown(b).0 - x);
        assert!((w.kin[b as usize].v - v - v3(0.0, 1.0, 0.0)).length() < 0.01);
        w.step();
        let went = w.shown(b).0 - x;
        assert!((went - w.kin[b as usize].v * w.rates.h).length() < 1e-5, "it went {went:?}");
    }
}
