//! Going down and getting up again, with the weights the game ships.
use sim::math::*;
use sim::person::{self, *};
use sim::world::*;
use std::sync::Arc;

const PEOPLE: [&str; 5] = ["p01", "p02", "p03", "p04", "p05"];

fn read(p: &str) -> Vec<u8> { std::fs::read(format!("{}/../{p}", env!("CARGO_MANIFEST_DIR"))).unwrap() }

/// Someone on a bare floor who is pushed in the chest from the front, N·s.
fn pushed(who: &str, armed: bool, push: f64) -> (World, usize) {
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    w.record_events = false;
    let c = w.mat("concrete");
    w.add_static_box(v3(20.0, 0.1, 20.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let p = person::spawn(&mut w, Arc::new(serde_json::from_slice(&read(&format!("spec/people/{who}.json"))).unwrap()), V3::ZERO, 0.0);
    w.people[p].set_brain(Brain::read(&read("web/public/assets/brain.bin")));
    if armed { sim::play::arm(&mut w, p, 15, 0); }
    let hz = 1.0 / w.rates.h;
    for _ in 0..hz as u64 { w.step(); }
    let b = w.people[p].seg[CHEST] as usize;
    for _ in 0..(0.2 * hz) as u64 { w.kin[b].f = v3(0.0, 0.0, -push / 0.2); w.step(); }
    w.kin[b].f = V3::ZERO;
    (w, p)
}

/// The same for all of them at once.
fn each<T: Send>(f: impl Fn(&'static str) -> T + Sync) -> Vec<(&'static str, T)> {
    std::thread::scope(|s| PEOPLE.map(|who| { let f = &f; (who, s.spawn(move || f(who))) }).into_iter().map(|(who, t)| (who, t.join().unwrap())).collect())
}

#[test]
fn nobody_falls_like_a_plank() {
    let seen = each(|who| {
        let (mut w, p) = pushed(who, false, 170.0);
        w.people[p].cmd.crouch = 1.0;
        let hz = 1.0 / w.rates.h;
        let (mut bent, mut up) = (None, 0.0);
        for _ in 0..(3.0 * hz) as u64 {
            w.step();
            let q = &w.people[p];
            if bent.is_none() && w.origin(q.seg[PELVIS]).y < 0.2 { bent = Some([14, 18].map(|j| w.joints[q.joint[j] as usize].c.x.to_degrees())); }
            if bent.is_some() && [FOOT_L, FOOT_R].iter().any(|&f| w.origin(q.seg[f]).y > 0.55) { up += 1.0 / hz; }
        }
        (bent, up)
    });
    for (who, (bent, up)) in seen {
        let [l, r] = bent.unwrap_or_else(|| panic!("{who} kept standing"));
        println!("{who}: knees {l:.0} and {r:.0} degrees when the hips land, a foot in the air for {up:.2} s after");
        assert!(l.max(r) > 35.0 && up < 0.5, "{who}");
    }
}

#[test]
fn most_get_up_again_with_the_pistol() {
    let (mut tries, mut up) = (0, 0);
    for push in [180.0, 200.0, 220.0] {
        for (who, (fell, stood, armed)) in each(|who| {
            let (mut w, p) = pushed(who, true, push);
            let hz = 1.0 / w.rates.h;
            let (mut fell, mut stood) = (false, None);
            for i in 0..(10.0 * hz) as u64 {
                w.step();
                let q = &w.people[p];
                let high = w.origin(q.seg[PELVIS]).y / q.leg;
                fell |= high < 0.4;
                if high < 0.85 { stood = None; } else if fell && stood.is_none() { stood = Some(i as f64 / hz); }
            }
            (fell, stood, w.people[p].shooter.as_ref().unwrap().gun.is_some())
        }) {
            println!("{who} at {push} N s: down {fell}, up after {stood:?}");
            assert!(armed, "{who} lost the pistol");
            tries += fell as u32;
            up += (fell && stood.is_some()) as u32;
        }
    }
    println!("{up} of {tries} up again");
    assert!(tries >= 12 && up * 10 >= tries * 8, "{up} of {tries} got up");
}

#[test]
fn a_new_floor_part_replaces_the_old_one() {
    use sim::person::track::Skills;
    let old = Skills::join(b"feet", b"old floor");
    assert_eq!(Skills::join(&old, b"new floor"), Skills::join(b"feet", b"new floor"));
}
