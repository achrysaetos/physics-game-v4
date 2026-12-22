use gunmech::rig::{Stroke, Thumb};
use gunmech::{Mechanism, Round, Shotgun, ShotgunSpec};
use sim::body::Tag;
use sim::gun::{self, Touch};
use sim::joint::Hold;
use sim::math::*;
use sim::person::{self, PersonDef};
use sim::view::{id, Views};
use sim::world::*;
use std::sync::Arc;

const UP: V3 = V3::new(0.0, 1.5, 0.0);

fn floor() -> World {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(20.0, 0.1, 20.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    w
}

fn loaded(shells: usize, seed: u64) -> Shotgun {
    Shotgun::new(Arc::new(ShotgunSpec::new()), seed).with_shells(shells, seed).with_chambered(Round::live(0.3)).with_hammer_cocked()
}

/// A shoulder and a firing hand that weigh 4 kg, the flesh between them and the gun, and a body behind them.
fn shouldered(w: &mut World, g: usize) {
    let b = w.guns[g].body;
    let at = w.guns[g].pose(w);
    let grip = v3(0.0, -0.05, -0.24);
    let hand = w.add_body(4.0, V3::ZERO, M3::from_diagonal(V3::splat(0.05)), at.transform_point(grip), at.rotation, Tag::Prop(0));
    let mut t = Hold::new(hand, b, V3::ZERO, grip - w.bodies[b as usize].com, Q::IDENTITY);
    (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (4.5e4, 320.0, 420.0, 9.0, 3000.0, 150.0);
    w.holds.push(t);
    let mut t = Hold::new(0, hand, at.transform_point(grip), V3::ZERO, at.rotation);
    (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (5000.0, 240.0, 420.0, 12.0, 3000.0, 150.0);
    w.holds.push(t);
}

/// The hand on the fore-end: 1.3 kg that an arm of 140 N moves along the bore.
#[derive(Clone, Copy, Default)]
struct Pump { z: f64, v: f64 }

impl Pump {
    fn work(&mut self, w: &mut World, g: usize, want: f64) {
        let (z, v) = w.guns[g].mech.worked();
        let pull = (self.z - z) * 4.0e4 + (self.v - v) * 120.0;
        let arm = (3000.0 * (want - self.z) - 45.0 * self.v).clamp(-140.0, 140.0);
        self.v += (arm - pull) / 1.3 * DT;
        self.z += self.v * DT;
        let at = V3::Z * (z + 0.205) - V3::Y * 0.0312;
        w.guns[g].touch.slide = Some((V3::Z * pull, at));
    }
}

/// Squeeze the trigger the way a finger does, until the shot has gone.
fn squeeze(w: &mut World, g: usize, t: f64) {
    let gun = &mut w.guns[g];
    let tr = gun.mech.trigger();
    let (pad, v) = gun.mech.trigger_pad();
    let gone = tr.pivot.z + tr.pad_r * sin(tr.pad_phase) - pad.z;
    gun.touch.finger = if t < 0.06 { (9.0e3 * (0.12 * t - gone) + 9.0 * v.z).clamp(0.0, 90.0) } else { 0.0 };
}

/// One shot, and one pump if there is a hand for it.
fn shoot(w: &mut World, g: usize, pump: Option<&mut Pump>, seconds: f64) {
    let mut pump = pump;
    for i in 0..(seconds / DT) as usize {
        let t = i as f64 * DT;
        squeeze(w, g, t);
        if let Some(p) = pump.as_deref_mut() { p.work(w, g, Stroke::PRACTISED.want(t - 0.05).min(0.002)); }
        w.step();
    }
    w.guns[g].touch = Touch::default();
}

#[test]
fn it_fires_and_a_hand_on_the_fore_end_brings_the_next_shell() {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(5, 1), UP, Q::IDENTITY);
    shouldered(&mut w, g);
    let mut pump = Pump::default();
    for i in 0..6 {
        shoot(&mut w, g, Some(&mut pump), Stroke::PRACTISED.seconds() + 0.2);
        let gun = &w.guns[g];
        let s = gun.last.unwrap().at;
        let r = w.rounds.last();
        println!("shot {i}: {:.0} m/s, {:.1} N s, {} in the tube, {} hulls out, last at {:?}", s.vel.length(), s.vel.length() * s.bullet_mass + s.gas_momentum, gun.mech.magazine_count(), w.rounds.len(), r.map(|r| (w.kin[r.body as usize].x, w.kin[r.body as usize].v)));
        assert_eq!(gun.fired, i + 1);
        assert_eq!(w.rounds.len(), i as usize + 1);
        assert_eq!(gun.mech.magazine_count(), 4usize.saturating_sub(i as usize));
        assert_eq!(gun.mech.chambered().is_some(), i < 5);
    }
    for _ in 0..48000 { w.step(); }
    for r in &w.rounds {
        let k = &w.kin[r.body as usize];
        println!("hull at {:.3?}, awake {}", k.x, w.bodies[r.body as usize].awake);
        assert!(r.spent && r.kind == 2 && !w.bodies[r.body as usize].awake);
        assert!(k.x.x < -0.1 && k.x.y > 0.009 && k.x.y < 0.012, "it lies on the floor to the right, at {:?}", k.x);
    }
}

/// A hand brings a live shell up to the port from below, 1.5 mm to the side and a degree or two askew, and lets it in.
/// Gives its place in `World::rounds` once the gun has it.
fn bring(w: &mut World, g: usize, thumb: &Thumb) -> Option<usize> {
    let (head, rot) = thumb.start();
    let (com, off) = (w.guns[g].mech.cartridge().com_live, qexp(v3(0.01, 0.03, 0.4)));
    let place = |w: &World, s: f64| { let at = w.guns[g].pose(w); let q = rot * off; (at.transform_point(head + v3(0.0015, s, 0.0)), at.rotation * q) };
    let (x, q) = place(w, -0.05);
    let i = gun::add_loose(w, g, Round::live(0.2), x, q);
    let b = w.rounds[i].body;
    let turn = w.kin[b as usize].q.conjugate() * q;
    let mut t = Hold::new(0, b, V3::ZERO, V3::ZERO, Q::IDENTITY);
    (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (4.0e3, 14.0, 1.5, 0.008, 30.0, 0.3);
    w.holds.push(t);
    let h = w.holds.len() - 1;
    for n in 0..3000 {
        let (x, q) = place(w, -0.05 + 0.2 * n as f64 * DT);
        (w.holds[h].la, w.holds[h].q_ab) = (x + q * V3::Z * com, (q * turn.conjugate()).normalize());
        w.step();
        let mut guns = std::mem::take(&mut w.guns);
        let took = guns[g].guide_round(w, i);
        w.guns = guns;
        if took { return Some(i); }
    }
    None
}

#[test]
fn a_shell_pushed_into_the_port_goes_up_the_tube() {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(2, 1), UP, Q::IDENTITY);
    shouldered(&mut w, g);
    let thumb = Thumb::new(Arc::new(ShotgunSpec::new()), 0.25, 60.0);
    for _ in 0..9000 { w.step(); }
    let before = w.guns[g].pose(&w);
    for n in 0..2 {
        let i = bring(&mut w, g, &thumb).expect("the port takes it");
        let left = w.guns[g].pose(&w).inv_mul(&before);
        println!("taken with the gun {:.2} mm and {:.2} mrad off", left.translation.length() * 1e3, qlog(left.rotation).length() * 1e3);
        assert!(!w.bodies[w.rounds[i].body as usize].alive && w.guns[g].mech.magazine_count() == 2 + n);
        let mut t = 0.0;
        while let Some(c) = w.guns[g].mech.round_in_port() {
            let (push, tilt) = thumb.push(&c);
            (w.guns[g].touch.magazine, w.guns[g].touch.tilt) = (push, tilt);
            w.step();
            t += DT;
            assert!(t < 1.0, "stuck at {:?}", c.pos);
        }
        w.guns[g].touch = Touch::default();
        println!("home after {t:.2} s");
        for _ in 0..600 { w.step(); }
        assert_eq!(w.guns[g].mech.magazine_count(), 3 + n);
    }
    let mut pump = Pump::default();
    shoot(&mut w, g, Some(&mut pump), Stroke::PRACTISED.seconds() + 0.2);
    assert!(w.guns[g].fired == 1 && w.guns[g].mech.chambered().is_some(), "and the gun still works");
}

#[test]
fn a_shell_let_go_in_the_port_falls_out() {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(2, 1), UP, Q::IDENTITY);
    shouldered(&mut w, g);
    let thumb = Thumb::new(Arc::new(ShotgunSpec::new()), 0.25, 60.0);
    bring(&mut w, g, &thumb).expect("the port takes it");
    let mut fast = 0.0f64;
    for _ in 0..12000 {
        w.step();
        if let Some(r) = w.rounds.get(1) { fast = fast.max(w.kin[r.body as usize].v.with_y(0.0).length()); }
    }
    let r = w.rounds[1];
    let k = &w.kin[r.body as usize];
    println!("out, at {:?}, {fast:.2} m/s sideways at most", k.x);
    assert!(!r.spent && w.guns[g].mech.magazine_count() == 2 && w.guns[g].mech.round_in_port().is_none());
    assert!(k.x.y < 0.05 && k.x.with_y(0.0).length() < 1.0 && fast < 1.0, "it drops, nothing throws it");
}

#[test]
fn a_free_gun_takes_the_recoil_of_what_left_the_muzzle() {
    let mut w = floor();
    w.gravity = V3::ZERO;
    let g = gun::add(&mut w, loaded(2, 1), UP, qexp(v3(0.3, 0.7, -0.2)));
    let b = w.guns[g].body as usize;
    let (mut push, mut moved, mut n) = (V3::ZERO, V3::ZERO, 0);
    for i in 0..600 {
        squeeze(&mut w, g, i as f64 * DT);
        push -= w.kin[b].q * V3::Z * w.guns[g].touch.finger * DT;
        let x0 = w.kin[b].x;
        w.step();
        if w.guns[g].fired > 0 && w.guns[g].mech.pressure() == 0.0 { moved += (w.kin[b].x - x0) / DT * w.bodies[b].m - push; n += 1; }
    }
    let s = w.guns[g].last.unwrap().at;
    let left = s.vel * s.bullet_mass + s.dir * s.gas_momentum;
    println!("{:.2} N s out of the muzzle, gun of {:.2} kg back at {:.2} m/s, off by {:.2} % over {n} steps", left.length(), w.bodies[b].m, w.kin[b].v.length(), (moved / n as f64 + left).length() / left.length() * 100.0);
    assert!(n > 100 && (moved / n as f64 + left).length() < 0.02 * left.length());
    assert!((14.5..16.5).contains(&left.length()));
}

#[test]
fn nothing_cycles_without_the_hand() {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(5, 1), UP, Q::IDENTITY);
    shouldered(&mut w, g);
    for _ in 0..3 { shoot(&mut w, g, None, 0.4); }
    assert!(w.guns[g].fired == 1 && w.rounds.is_empty() && w.guns[g].mech.magazine_count() == 5);
    assert!(w.guns[g].mech.chambered().is_some_and(|r| r.spent), "the hull stays where it is");
}

#[test]
fn gun_and_shell_keep_the_momentum_books() {
    let mut w = floor();
    w.gravity = V3::ZERO;
    let g = gun::add(&mut w, loaded(2, 1), UP, qexp(v3(0.3, 0.7, -0.2)));
    let thumb = Thumb::new(Arc::new(ShotgunSpec::new()), 0.25, 60.0);
    let (head, rot) = thumb.start();
    let at = w.guns[g].pose(&w);
    let i = gun::add_loose(&mut w, g, Round::live(0.2), at.transform_point(head + v3(0.0008, -0.016, 0.0)), at.rotation * rot * qexp(v3(0.0, 0.025, 0.0)));
    let (b, c) = (w.guns[g].body as usize, w.rounds[i].body as usize);
    (w.kin[c].v, w.kin[c].w) = (at.rotation * v3(0.05, 1.5, 0.3), at.rotation * v3(0.0, 0.6, 4.0));
    // Everything that moves, about a point at rest.
    let books = |w: &World| w.rounds.iter().map(|r| r.body as usize).filter(|&c| w.bodies[c].alive).chain([b]).fold((V3::ZERO, V3::ZERO), |(p, l), i| {
        let (k, d) = (&w.kin[i], &w.bodies[i]);
        (p + k.v * d.m, l + (k.x - UP).cross(k.v) * d.m + k.rot * d.inertia * (k.rot.transpose() * k.w))
    });
    let (before, m) = (books(&w), w.bodies[b].m + w.bodies[c].m);
    let (mut took, mut moved, mut n, mut out) = (false, V3::ZERO, 0, 0);
    while out < 600 {
        let x0 = w.kin[b].x;
        w.step();
        if w.rounds.len() > 1 { out += 1; } else if took { moved += w.kin[b].x - x0; n += 1; }
        if !took {
            let mut guns = std::mem::take(&mut w.guns);
            took = guns[g].guide_round(&mut w, i);
            w.guns = guns;
            if took { assert!((w.bodies[b].m - m).abs() < 1e-9, "the gun weighs as much as both did"); }
        }
        assert!(w.tick < 6000, "took {took}");
    }
    let (inside, after) = (moved / (n as f64 * DT) * m, books(&w));
    let off = |a: V3, b: V3| (a - b).length() / b.length();
    println!("{n} steps in the gun, momentum {:.4?} N s, {:.2} % off, then {:.2} % off and spin {:.5?} {:.2} % off", before.0, 100.0 * off(inside, before.0), 100.0 * off(after.0, before.0), before.1, 100.0 * off(after.1, before.1));
    assert!(n > 100 && off(inside, before.0) < 0.02 && off(after.0, before.0) < 0.02 && off(after.1, before.1) < 0.05);
}

/// How much of its speed a shell keeps that falls half a metre this way up.
fn bounce(spent: bool, q: Q) -> f64 {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(2, 1), v3(10.0, 1.0, 10.0), Q::IDENTITY);
    let i = gun::add_loose(&mut w, g, Round { spent, ..Round::live(0.0) }, v3(0.0, 0.5, 0.0), q);
    let b = w.rounds[i].body as usize;
    let (mut down, mut up) = (0.0f64, 0.0f64);
    for _ in 0..2400 {
        w.step();
        down = down.min(w.kin[b].v.y);
        up = up.max(w.kin[b].v.y);
    }
    -up / down
}

#[test]
fn hulls_and_shells_bounce_by_the_end_they_land_on() {
    for spent in [true, false] {
        let e = [rot_x(-0.5 * PI), Q::IDENTITY, rot_x(0.5 * PI)].map(|q| bounce(spent, q));
        println!("spent {spent}: head {:.2}, side {:.2}, mouth {:.2}", e[0], e[1], e[2]);
        for (e, want) in e.iter().zip([0.40, 0.35, 0.30]) { assert!((e - want).abs() < 0.05); }
    }
}

#[test]
fn a_hull_rolls_in_an_arc_and_stops() {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(2, 1), v3(10.0, 1.0, 10.0), Q::IDENTITY);
    let i = gun::add_loose(&mut w, g, Round { spent: true, ..Round::live(0.0) }, v3(0.0, 0.012, 0.0), Q::IDENTITY);
    let b = w.rounds[i].body as usize;
    for _ in 0..900 { w.step(); }
    (w.kin[b].v, w.kin[b].w) = (V3::X, V3::Z * (-1.0 / 0.0107));
    let mut at = vec![w.kin[b].x];
    let mut t = 0.0;
    while w.bodies[b].awake || at.len() < 5 {
        for _ in 0..600 { w.step(); }
        at.push(w.kin[b].x);
        t += 0.1;
        assert!(t < 10.0, "still rolling");
    }
    let (p, q, r) = (at[0], at[2], at[4]);
    let radius = (p - q).length() * (q - r).length() * (r - p).length() / (2.0 * (q - p).cross(r - p).length());
    let path: f64 = at.windows(2).map(|p| (p[1] - p[0]).length()).sum();
    println!("rolls round {radius:.2} m, {path:.2} m far in {t:.1} s");
    assert!((radius - 0.7).abs() < 0.1 && path < 4.0);
}

#[test]
fn the_wad_flies_a_little_way_and_drops() {
    let mut w = floor();
    let g = gun::add(&mut w, loaded(0, 1), v3(0.0, 1.5, -15.0), Q::IDENTITY);
    shouldered(&mut w, g);
    let mut wad = vec![];
    let mut pellets = vec![];
    for i in 0..18000 {
        squeeze(&mut w, g, i as f64 * DT);
        w.step();
        if pellets.is_empty() { pellets = w.damage.flying.iter().filter(|f| f.b.kind == failure::Kind::Buck).map(|f| f.b.vel.length()).collect(); }
        let nose = w.guns[g].last.map_or(V3::ZERO, |s| s.at.pos);
        for f in &w.damage.flying { if f.b.kind == failure::Kind::Wad { wad.push(((f.b.pos - nose).length(), f.b.vel.length())); } }
        for c in &w.debris.chips { if w.debris.moving() > 0 { wad.push(((c.x - nose).length(), c.v.length())); } }
    }
    assert!(pellets.len() == 9 && pellets.iter().all(|v| (370.0..415.0).contains(v)), "{pellets:?}");
    for (far, want) in [(1.0, 275.0), (3.0, 140.0), (5.0, 75.0), (10.0, 15.0)] {
        let v = wad.iter().find(|x| x.0 > far).unwrap().1;
        println!("wad at {far} m: {v:.0} m/s");
        assert!((v / want - 1.0).abs() < 0.12);
    }
    let c = &w.debris.chips;
    println!("lies at {:.2?}", c[0].x);
    assert!(c.len() == 1 && w.debris.moving() == 0 && c[0].x.y < 0.03 && c[0].mat == w.mat("shell"), "one piece of plastic on the floor");
}

/// What a wad alone does to a chest this far away: whether it breaks the skin, and how much it hurts.
fn hurt(far: f64) -> (bool, f64) {
    let mut w = floor();
    let def: PersonDef = serde_json::from_str(include_str!("../../spec/people/p01.json")).unwrap();
    let me = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    let chest = w.origin(w.people[me].seg[person::CHEST]);
    let wad = failure::Bullet::fired(failure::Kind::Wad, chest + V3::Z * (far + 0.12), V3::Z * -378.0, &mut failure::Rng::new(1));
    w.damage.flying.push(sim::damage::Flying { b: wad, wait: 0.0, id: 1, left: None });
    for _ in 0..3000 { w.step(); }
    let hits = &w.people[me].harm.record;
    assert_eq!(hits.len(), 1);
    println!("wad from {far} m: {:.0} J, {:.0} mm deep, pain {:.2}, bleeding {:?}", hits[0].1.energy, hits[0].1.depth * 1e3, hits[0].1.pain, hits[0].1.bleeding);
    (hits[0].1.entry > 0.0, hits[0].1.pain)
}

#[test]
fn a_wad_breaks_the_skin_only_from_close_by() {
    assert!(hurt(1.0).0);
    let (open, pain) = hurt(4.0);
    assert!(!open && pain < 0.4);
    assert!(hurt(8.0).1 < 0.2);
}

#[test]
fn the_same_shots_give_the_same_world() {
    let run = |copy: bool| {
        let mut w = floor();
        let g = gun::add(&mut w, loaded(3, 1), UP, Q::IDENTITY);
        shouldered(&mut w, g);
        let mut pump = Pump::default();
        for _ in 0..2 {
            shoot(&mut w, g, Some(&mut pump), 0.6);
            if copy { w = w.clone(); }
        }
        bring(&mut w, g, &Thumb::new(Arc::new(ShotgunSpec::new()), 0.25, 60.0)).expect("the port takes it");
        for _ in 0..3000 { w.step(); }
        w.hash()
    };
    let a = run(false);
    assert!(a == run(false) && a == run(true));
}

#[test]
fn someone_is_given_a_shotgun() {
    let mut w = floor();
    let def: PersonDef = serde_json::from_str(include_str!("../../spec/people/p01.json")).unwrap();
    let me = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
    sim::play::arm(&mut w, me, 6, 2);
    w.people[me].shooter.as_mut().unwrap().order.raise = 1.0;
    for _ in 0..12000 { w.step(); }
    assert_eq!(w.guns[0].fired, 0, "a finger that rests on the trigger does not fire it");
    w.people[me].shooter.as_mut().unwrap().order.trigger = true;
    for _ in 0..6000 { w.step(); }
    let up = w.kin[w.people[me].seg[person::HEAD] as usize].x.y;
    let belt = w.origin(w.people[me].seg[person::PELVIS]);
    let far = w.rounds.iter().map(|r| (w.kin[r.body as usize].x - belt).length()).fold(0.0, f64::max);
    println!("head at {up:.2} m, gun at {:.2?}, fired {}, {} spare shells, {far:.2} m from the belt at most", w.guns[0].pose(&w).translation, w.guns[0].fired, w.rounds.len());
    assert!(up > 1.4 && w.guns[0].fired == 1 && w.rounds.len() == 6 && far < 0.35);
    let mut v = Views::default();
    v.fill(&mut w, 0);
    let kinds: Vec<f32> = v.of[id::ROUNDS].chunks(9).map(|r| r[0]).collect();
    assert!(kinds.iter().filter(|k| **k == 4.0).count() == 12 && kinds.iter().filter(|k| **k == 5.0).count() == 1, "{kinds:?}");
    let parts = serde_json::from_str::<serde_json::Value>(include_str!("../../spec/shotgun.json")).unwrap()["parts"].as_array().unwrap().len();
    assert!(v.of[id::GUNS][0] == 2.0 && v.of[id::GUNS].len() == 2 + 7 * (1 + parts));
}
