//! What a person does with a pistol: hold it, shoot it, feed it, clear it, drop it. Every number is measured on the gun.
use gunmech::{AnyGun, AnyMagazine, Magazine, Mechanism, Pistol, Round, Spec};
use sim::gun;
use sim::math::*;
use sim::person::{self, hands::{Solid, FINGERS}, handle::Step, shooter::{self, Act, Order}, *};
use sim::world::*;
use std::sync::Arc;

struct Range { w: World, me: usize, g: usize, order: Order }

impl Range {
    fn new(rounds: usize) -> Self { Range::with("p01", rounds) }

    fn with(who: &str, rounds: usize) -> Self { Range::fed(who, rounds, 1) }

    fn fed(who: &str, rounds: usize, spares: usize) -> Self {
        let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
        let c = w.mat("concrete");
        w.add_static_box(v3(6.0, 0.1, 6.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        let def: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        let me = person::spawn(&mut w, Arc::new(def), V3::ZERO, 0.0);
        w.people[me].set_brain(Brain::read(&std::fs::read(format!("{}/../web/public/assets/brain.bin", env!("CARGO_MANIFEST_DIR"))).unwrap()));
        let s = Arc::new(Spec::pistol());
        let mech = Pistol::new(s.clone(), 1).with_magazine(Magazine::loaded(&s, rounds, 1)).with_chambered(Round::live(0.3)).with_hammer_cocked();
        let g = gun::add(&mut w, mech, v3(0.0, 1.5, 0.5), Q::IDENTITY);
        for i in 0..spares { gun::add_magazine(&mut w, AnyMagazine::loaded(0, 16, 5 + i as u64), v3(1.0 + 0.2 * i as f64, 0.5, 0.0), Q::IDENTITY); }
        let order = Order::at(v3(0.0, 1.45, 7.0), 1.0);
        shooter::arm(&mut w, me, g, &[0, 1][..spares], order);
        let mut r = Range { w, me, g, order };
        r.run(1.0, |_| {});
        r
    }

    fn step(&mut self) {
        self.w.people[self.me].shooter.as_mut().unwrap().order = self.order;
        self.w.step();
    }

    fn run(&mut self, secs: f64, mut see: impl FnMut(&Range)) {
        for _ in 0..(secs / self.w.rates.h).round() as u64 { self.step(); see(self); }
    }

    /// Press the trigger for a tenth of a second at each of these times, and watch for `secs`.
    fn shoot(&mut self, at: &[f64], secs: f64, mut see: impl FnMut(&Range, f64)) {
        for i in 0..(secs / self.w.rates.h).round() as u64 {
            let t = i as f64 * self.w.rates.h;
            self.order.trigger = at.iter().any(|a| t >= *a && t < a + 0.1);
            self.step();
            see(self, t);
        }
    }

    fn ask(&mut self, a: Act) {
        let mut s = self.w.people[self.me].shooter.take().unwrap();
        s.ask(&self.w.people[self.me], &self.w, a);
        self.w.people[self.me].shooter = Some(s);
    }

    /// Run until the hands are done, and how long that took.
    fn done(&mut self, most: f64) -> f64 {
        let from = self.w.time();
        while !self.w.people[self.me].shooter.as_ref().unwrap().jobs.is_empty() {
            self.step();
            assert!(self.w.time() - from < most, "still at it after {most} s");
        }
        self.w.time() - from
    }

    /// Degrees the muzzle points left of and above the target.
    fn off(&self) -> (f64, f64) {
        let (at, d) = self.w.guns[self.g].bore(&self.w);
        let t = self.order.target - at;
        let a = |v: V3| (atan2(v.x, v.z).to_degrees(), atan2(v.y, (v.x * v.x + v.z * v.z).sqrt()).to_degrees());
        (a(d).0 - a(t).0, a(d).1 - a(t).1)
    }

    /// Deepest that the flesh of a finger lies in the steel, m, and which finger. The web of the hand folds round the
    /// tang, and the thumb's root belongs to it.
    fn deepest(&self) -> (f64, String) {
        let (w, p) = (&self.w, &self.w.people[self.me]);
        let g = &w.guns[self.g];
        let shape = gun::Shape::pistol();
        let back = g.mech.part_pose(gunmech::Part::Slide).map_or(V3::ZERO, |p| p.0);
        let solid = |b: &gun::Block, by: V3| Solid { at: Pose::from_parts(b.at.translation + by, b.at.rotation), half: b.half, round: 0.002 };
        let mut steel: Vec<Solid> = shape.frame[..4].iter().map(|b| solid(b, V3::ZERO)).chain(shape.slide.iter().map(|b| solid(b, back))).collect();
        steel[1].round = 0.012;
        let at = g.pose(w);
        let mut worst = (0.0, String::new());
        for side in 0..2 {
            let h = p.def.hand(side);
            let seg = p.seg[[HAND_L, HAND_R][side]];
            let hand = at.inverse() * Pose::from_parts(w.origin(seg), w.kin[seg as usize].q);
            for f in 0..5 {
                let line = h.finger(f, &p.fingers()[side][f]);
                for k in if f == 0 { 2 } else { 0 }..3 { for t in [0.2, 0.4, 0.6, 0.8] {
                    let x = hand.transform_point(h.inside(f, &line, k, if k == 2 { 0.9 * t } else { t }));
                    for (n, s) in steel.iter().enumerate() {
                        let deep = h.flesh[f][k].1 - s.gap(x);
                        if deep > worst.0 { worst = (deep, format!("{} {} bone {k} in block {n}", ["left", "right"][side], FINGERS[f])); }
                    }
                } }
            }
        }
        worst
    }

    fn live(&self) -> bool { self.w.guns[self.g].mech.chambered().is_some_and(|r| !r.spent) }
}

#[test]
fn holds_the_gun_on_the_target() {
    let mut r = Range::new(16);
    let mut worst = 0.0f64;
    // From where he was put he first has to come to rest.
    r.run(1.0, |_| {});
    r.run(3.0, |r| { let (y, q) = r.off(); worst = worst.max(y.abs()).max(q.abs()); });
    println!("never more than {worst:.2} degrees off");
    assert!(worst < 0.7);
}

#[test]
fn no_finger_is_inside_the_steel() {
    for who in ["shooter", "p01", "p02", "p03", "p04", "p05"] {
        let mut r = Range::with(who, 16);
        let still = r.deepest();
        let mut firing = (0.0, String::new());
        r.shoot(&[0.3, 0.5], 1.0, |r, _| if r.w.tick % 12 == 0 { let d = r.deepest(); if d.0 > firing.0 { firing = d; } });
        println!("{who}: {:.1} mm {} at rest, {:.1} mm {} while firing", still.0 * 1e3, still.1, firing.0 * 1e3, firing.1);
        assert!(still.0 < 0.0025 && firing.0 < 0.006, "{who}");
    }
}

#[test]
fn a_fast_pair_climbs_and_comes_back() {
    let mut r = Range::new(16);
    let (mut shots, mut peak, mut second, mut n) = (vec![], 0.0f64, 0.0, 0);
    r.shoot(&[0.3, 0.5], 1.2, |r, t| {
        let q = r.off().1;
        if r.w.guns[0].fired > n { n = r.w.guns[0].fired; shots.push(t); if n == 2 { second = q; } }
        if n == 1 { peak = peak.max(q); }
    });
    println!("shots at {shots:.3?}, muzzle up {peak:.1} degrees, {second:.1} off at the second; {:?} at the end", r.off());
    assert_eq!(shots.len(), 2);
    assert!((shots[1] - shots[0] - 0.2).abs() < 0.03);
    assert!(peak > 6.0 && peak < 20.0);
    assert!(second.abs() < 3.0 && r.off().1.abs() < 1.0);
}

#[test]
fn shoots_dry_and_reloads() {
    let mut r = Range::new(1);
    r.shoot(&[0.2, 0.5], 1.0, |_, _| {});
    assert!(r.w.guns[0].fired == 2 && r.w.guns[0].mech.locked_open());
    r.ask(Act::Ready);
    let took = r.done(4.0);
    println!("reloaded in {took:.2} s");
    assert!(r.live() && r.w.guns[0].mech.in_battery());
    r.shoot(&[0.8], 1.2, |_, _| {});
    assert_eq!(r.w.guns[0].fired, 3);
}

#[test]
fn a_magazine_that_falls_out_again_is_replaced_and_a_full_gun_left_alone() {
    let mut r = Range::fed("p01", 4, 2);
    r.ask(Act::Ready);
    while r.w.people[r.me].shooter.as_ref().unwrap().jobs.front() != Some(&Step::Latch) { r.step(); assert!(r.w.time() < 6.0, "no magazine goes in"); }
    // The gun is as if it had not caught: without a magazine, and nothing in the chamber.
    r.w.guns[r.g].mech = AnyGun::Pistol(Pistol::new(Arc::new(Spec::pistol()), 1).with_hammer_cocked());
    let took = r.done(8.0);
    let loaded = |r: &Range| { let m = &r.w.guns[r.g].mech; (m.magazine_count(), m.in_battery(), m.chambered().is_some_and(|x| !x.spent)) };
    println!("loaded {:?} after another {took:.2} s", loaded(&r));
    assert_eq!(loaded(&r), (15, true, true));
    r.shoot(&[0.4, 0.9], 1.4, |_, _| {});
    assert_eq!(r.w.guns[r.g].fired, 2);

    let mut r = Range::fed("p01", 4, 2);
    r.ask(Act::Ready);
    r.done(6.0);
    let pouch = |r: &Range| r.w.people[r.me].shooter.as_ref().unwrap().pouch.len();
    assert_eq!((pouch(&r), loaded(&r)), (1, (16, true, true)));
    r.ask(Act::Ready);
    r.run(1.0, |_| {});
    assert_eq!((pouch(&r), loaded(&r)), (1, (16, true, true)), "a full magazine was thrown away");
}

#[test]
fn a_round_that_did_not_go_off_is_fired_by_the_next_click() {
    let mut r = Range::new(4);
    let s = Arc::new(Spec::pistol());
    // The hammer is down on a live round while the finger rests on the trigger.
    r.w.guns[r.g].mech = AnyGun::Pistol(Pistol::new(s.clone(), 1).with_magazine(Magazine::loaded(&s, 4, 1)).with_chambered(Round::live(0.3)));
    r.shoot(&[0.3, 0.9, 1.5], 2.0, |_, _| {});
    assert_eq!(r.w.guns[r.g].fired, 3);
    assert!(r.w.guns[r.g].mech.is_cocked());
}

#[test]
fn slack_hands_jam_the_gun_and_clear_it() {
    let mut r = Range::new(16);
    r.order.firm = 0.15;
    r.run(0.3, |_| {});
    r.shoot(&[0.1, 0.31, 0.52, 0.73], 1.2, |_, _| {});
    assert!(!r.live(), "it should have failed to feed after {} shots", r.w.guns[0].fired);
    r.order.firm = 1.0;
    r.run(0.4, |_| {});
    r.ask(Act::Ready);
    println!("cleared in {:.2} s", r.done(4.0));
    assert!(r.live() && r.w.guns[0].mech.in_battery());
}

#[test]
fn a_dropped_gun_lies_on_the_floor_and_does_not_go_off() {
    let mut r = Range::new(16);
    r.ask(Act::Drop);
    let b = r.w.guns[0].body as usize;
    let mut top = 0.0f64;
    // It lands on its muzzle here: the floor stops the slide, and must not throw the gun back up.
    r.run(2.5, |r| { let k = &r.w.kin[b]; if r.w.time() > 1.7 { top = top.max(k.x.y); } });
    println!("bounced to {top:.2} m");
    assert!(top < 0.6);
    println!("lies at {:.3?}", r.w.kin[b].x);
    assert!(r.w.people[r.me].shooter.as_ref().unwrap().gun.is_none());
    assert!(r.w.kin[b].x.y < 0.15 && r.w.kin[b].v.length() < 0.2 && r.w.guns[0].fired == 0);
}

#[test]
fn a_copy_of_the_world_goes_on_the_same() {
    let mut r = Range::new(1);
    r.shoot(&[0.2, 0.5], 1.0, |_, _| {});
    r.ask(Act::Ready);
    r.run(1.0, |_| {});
    let mut c = Range { w: r.w.clone(), me: r.me, g: r.g, order: r.order };
    for r in [&mut r, &mut c] { r.run(1.0, |_| {}); }
    assert_eq!(r.w.hash(), c.w.hash());
}
