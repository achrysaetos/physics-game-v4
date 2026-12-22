use parry3d_f64::shape::SharedShape;
use sim::body::*;
use sim::math::*;
use sim::world::*;

fn mats() -> Vec<Material> { serde_json::from_str(include_str!("../../spec/materials.json")).unwrap() }

fn floor() -> World {
    let mut w = World::new(mats());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    w
}

fn run(w: &mut World, t: f64) { for _ in 0..(t / w.rates.h).round() as u64 { w.step(); } }

const CASE: Round = Round { r0: 0.00498, r1: 0.00483, h: 0.0096 };

fn case(w: &mut World, p: V3, q: Q) -> u32 {
    let m = w.mat("brass");
    let i = w.bodies.len() as u32;
    w.add_round(CASE, 0.0041, true, m, p, q, Tag::Round(i))
}

fn boxy(w: &mut World, h: V3, m: f64, p: V3, q: Q, mat: &str) -> u32 {
    let mt = w.mat(mat);
    let i = w.bodies.len() as u32;
    w.add_prop(&[(SharedShape::cuboid(h.x, h.y, h.z), Pose::IDENTITY)], m, mt, p, q, Tag::Prop(i))
}

#[test]
fn falls_at_9_81() {
    let mut w = floor();
    let b = boxy(&mut w, V3::splat(0.1), 5.0, v3(0.0, 3.0, 0.0), Q::IDENTITY, "pine");
    run(&mut w, 0.5);
    let drop = 3.0 - w.kin[b as usize].x.y;
    // Half a long step of fall more than the formula, which is 2 mm here.
    assert!((drop - 0.5 * 9.81 * 0.25).abs() < 0.0025, "{drop}");
}

#[test]
fn stack_settles_and_sleeps() {
    let mut w = floor();
    let ids: Vec<u32> = (0..6).map(|i| boxy(&mut w, v3(0.15, 0.1, 0.12), 4.0, v3(0.003 * i as f64, 0.1005 + 0.2003 * i as f64, 0.0), Q::IDENTITY, "pine")).collect();
    run(&mut w, 2.5);
    for (i, &b) in ids.iter().enumerate() {
        let k = &w.kin[b as usize];
        assert!((k.x.y - (0.1 + 0.2 * i as f64)).abs() < 0.002, "{i} {}", k.x.y);
        assert!(!w.bodies[b as usize].awake, "{i} still awake {:?} {:?}", k.v, k.w);
    }
}

#[test]
fn slides_to_a_stop_where_friction_says() {
    let mut w = floor();
    let b = boxy(&mut w, v3(0.2, 0.05, 0.2), 3.0, v3(-2.0, 0.05, 0.0), Q::IDENTITY, "steel");
    w.kin[b as usize].v = v3(3.0, 0.0, 0.0);
    let mu = (0.72f64 * 0.45).sqrt();
    run(&mut w, 1.5);
    let d = w.kin[b as usize].x.x + 2.0;
    let want = 9.0 / (2.0 * mu * 9.81);
    assert!((d - want).abs() < 0.02 * want, "{d} want {want}");
    let at = w.kin[b as usize].x;
    run(&mut w, 1.0);
    assert!((w.kin[b as usize].x - at).length() < 1e-5);
}

#[test]
fn case_rolls_in_an_arc_then_stops_for_good() {
    let mut w = floor();
    let b = case(&mut w, v3(0.0, 0.3, 0.0), Q::from_rotation_z(1.2));
    w.kin[b as usize].v = v3(0.2, 0.0, 0.9);
    w.kin[b as usize].w = v3(60.0, 20.0, 0.0);
    let mut hits = 0;
    let mut path = vec![];
    for i in 0..60 * 12 {
        run(&mut w, 1.0 / 60.0);
        hits += w.events.iter().filter(|e| e.kind == 1).count();
        w.events.clear();
        if i % 30 == 0 { path.push(w.kin[b as usize].x); }
    }
    println!("hits {hits} path {path:?}");
    assert!(hits >= 3);
    let at = w.kin[b as usize].x;
    assert!(!w.bodies[b as usize].awake);
    assert!((at.y - 0.0049).abs() < 0.0006 || (at.y - 0.0096).abs() < 0.003, "{at:?}");
    run(&mut w, 1.0);
    assert_eq!(at, w.kin[b as usize].x);
}

#[test]
fn rolling_case_curves_toward_its_mouth() {
    let mut w = floor();
    let b = case(&mut w, v3(0.0, 0.00491, 0.0), Q::from_rotation_z(-PI / 2.0));
    w.kin[b as usize].v = v3(0.0, 0.0, 0.6);
    w.kin[b as usize].w = v3(0.6 / 0.0049, 0.0, 0.0);
    run(&mut w, 4.0);
    let k = &w.kin[b as usize];
    println!("rolled to {:?} v {:?} awake {}", k.x, k.v, w.bodies[b as usize].awake);
    assert!(k.x.z > 0.3 && k.x.z < 3.0, "{:?}", k.x);
    assert!(k.x.x > 0.02, "a tapered case must curve toward its small end: {:?}", k.x);
}

fn messy(w: &mut World) {
    for i in 0..40 {
        let f = i as f64;
        case(w, v3(0.05 * (f % 5.0), 0.3 + 0.05 * f, 0.03 * (f % 7.0)), Q::from_rotation_x(f));
        if i % 4 == 0 { boxy(w, v3(0.1, 0.05, 0.08), 1.0, v3(0.02 * f, 0.6 + 0.12 * f, 0.1), Q::from_rotation_z(0.3 * f), "pine"); }
    }
}

#[test]
fn same_start_same_bits() {
    let mut a = floor();
    messy(&mut a);
    let mut b = a.clone();
    run(&mut a, 0.7);
    let snap = a.clone();
    run(&mut a, 0.7);
    run(&mut b, 1.4);
    assert_eq!(a.hash(), b.hash());
    let mut c = snap;
    run(&mut c, 0.7);
    assert_eq!(a.hash(), c.hash());
}

#[test]
fn hull_mass_matches_box() {
    let h = v3(0.05, 0.03, 0.11);
    let q = qexp(v3(0.3, -0.5, 0.8));
    let at = v3(0.02, 0.4, -0.1);
    let pts: Vec<V3> = (0..8).map(|i| at + q * v3(if i & 1 == 0 { h.x } else { -h.x }, if i & 2 == 0 { h.y } else { -h.y }, if i & 4 == 0 { h.z } else { -h.z })).collect();
    let (_, c, i) = compound_mass(&[(SharedShape::convex_hull(&pts).unwrap(), Pose::IDENTITY)], 2.0);
    let r = M3::from_quat(q);
    let want = r * M3::from_diagonal(v3(h.y * h.y + h.z * h.z, h.x * h.x + h.z * h.z, h.x * h.x + h.y * h.y) * (2.0 / 3.0)) * r.transpose();
    assert!((c - at).length() < 1e-9);
    for k in 0..3 { assert!((i.col(k) - want.col(k)).length() < 1e-9, "{i:?} {want:?}"); }
}
