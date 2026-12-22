//! Someone thrown off balance beside the bench gets a hand on it.
use sim::math::*;
use sim::person::{self, Brain, PersonDef, CHEST, HAND_L, HAND_R};
use sim::scene::{self, Room};
use sim::world::*;
use std::sync::Arc;

fn beside(id: &str) -> World {
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let r: Room = serde_json::from_str(include_str!("../../spec/room.json")).unwrap();
    scene::load(&mut w, &r);
    let f = std::fs::read(format!("{}/../spec/people/{id}.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let d: PersonDef = serde_json::from_slice(&f).unwrap();
    let p = person::spawn(&mut w, Arc::new(d), v3(5.0, 0.0, 0.55), -PI / 2.0);
    let brain = Brain::read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../web/public/assets/brain.bin")).unwrap()).unwrap();
    w.people[p].set_brain(Some(brain));
    for _ in 0..(0.8 / w.rates.h) as u64 { w.step(); }
    w
}

#[test]
fn a_hand_catches_the_bench() {
    for id in ["p01", "p04"] {
        let mut w = beside(id);
        let b = w.people[0].seg[CHEST];
        let at = w.kin[b as usize].x;
        // At 60 to 80 N s they often save themselves with a step and need no hand.
        w.impulse_at(b, at, v3(25.0, 0.0, 90.0));
        let (mut first, mut most, mut low) = (None, 0.0f64, f64::INFINITY);
        for ms in 0..1300 {
            for _ in 0..(0.001 / w.rates.h).round() as u64 { w.step(); }
            for i in 0..2 {
                let Some((_, at, n)) = w.people[0].instinct.as_ref().unwrap().caught(&w, i) else { continue };
                first.get_or_insert((ms, at));
                most = most.max(n);
                low = low.min(w.origin(w.people[0].seg[[HAND_L, HAND_R][i]]).y);
            }
        }
        println!("{id}: {first:.2?} holds {most:.0} N, wrist never below {low:.2}, chest at {:.2}", w.kin[b as usize].x.y);
        let (ms, at) = first.expect("no hand got there");
        assert!(ms < 1000 && at.y > 0.85, "{id}: after {ms} ms, at {at}");
        assert!(most > 15.0, "{id}: held with {most} N");
        // On top of it, not in it.
        assert!(low > 0.90, "{id}: wrist went down to {low}");
    }
}
