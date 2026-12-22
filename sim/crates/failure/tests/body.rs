//! Wounds: skin has a threshold, the books balance, and the right parts of the body stop working.
use failure::body::{seg, wound, Anatomy, Axis, Bleeding, Bone, Site, Tissue, Vital, Wound};
use failure::{Bullet, Exit, Hit, Kind, Material, Outcome, Response, Rng};
use glam::{DQuat, DVec3};

/// Shoots a segment standing in for by a ball of radius `r` round `at`, along `d`.
fn shoot(kind: Kind, segment: usize, at: DVec3, d: DVec3, r: f64, speed: f64, seed: u64) -> (Bullet, Response, Wound) {
    let body = Anatomy::standard();
    // Turned and moved, so the segment frame is not the world's.
    let (pos, rot) = (DVec3::new(1.0, 0.8, -2.0), DQuat::from_rotation_y(0.7) * DQuat::from_rotation_x(-0.4));
    let rng = &mut Rng::new(seed);
    let (c, d) = (pos + rot * at, rot * d.normalize());
    let b = Bullet::fired(kind, c - d * r, d * speed, rng);
    let site = Site { anatomy: &body, segment, pos, rot, from_inside: false, to_inside: false };
    let probe = move |o: DVec3, e: DVec3| {
        let s = o - c;
        let q = s.dot(e);
        let t = -q + (q * q - s.length_squared() + r * r).max(0.0).sqrt();
        Some(Exit { dist: t.max(0.0), normal: (s + e * t).normalize_or(e) })
    };
    let (res, w) = wound(&b, &Hit::new(c - d * r, -d, Material::Skin), &site, &probe, rng);
    (b, res, w)
}

const AHEAD: DVec3 = DVec3::NEG_Z;

fn weakest(w: &Wound, joint: usize, axis: Axis, toward: f64) -> f64 {
    w.effects.iter().find(|e| e.joint == joint && e.axis == axis && e.toward == toward).map_or(0.0, |e| e.loss)
}

#[test]
fn skin_turns_away_slow_bullets() {
    let gives = |kind| (20..150).find(|&v| shoot(kind, seg::LEG[0], DVec3::new(0.03, -0.2, 0.0), AHEAD, 0.078, v as f64, 1).2.depth > 0.0).unwrap();
    // Published 58 m/s for a .38 round nose and about 70 m/s for buckshot.
    assert!((45..65).contains(&gives(Kind::Nine)), "{}", gives(Kind::Nine));
    assert!((60..85).contains(&gives(Kind::Buck)), "{}", gives(Kind::Buck));
}

#[test]
fn momentum_and_energy_balance() {
    let places = [(seg::CHEST, DVec3::new(0.06, 0.05, 0.045), 0.11), (seg::LEG[0], DVec3::new(0.0, -0.2, 0.0), 0.078), (seg::HEAD, DVec3::new(0.0, 0.1, 0.0), 0.098), (seg::ARM[1] + 1, DVec3::new(-0.11, -0.11, 0.0), 0.05)];
    for seed in 0..200 {
        let (segment, at, r) = places[seed as usize % 4];
        let rng = &mut Rng::new(seed);
        let kind = [Kind::Nine, Kind::FiveFiveSix, Kind::Buck][seed as usize % 3];
        let (b, res, w) = shoot(kind, segment, at + rng.unit3() * 0.02, rng.unit3(), r, rng.range(30.0, 900.0), seed);
        let out: DVec3 = res.bullet.iter().chain(&res.fragments).map(|b| b.momentum()).sum::<DVec3>()
            + res.pieces.iter().map(|p| p.vel * p.mass).sum::<DVec3>()
            + res.grains.iter().map(|g| g.vel * g.mass).sum::<DVec3>();
        assert!((b.momentum() - out - res.impulse).length() < 1e-12 * b.momentum().length().max(1.0));
        let e = &res.energy;
        assert!((e.before - e.bullet - e.fragments - e.ejecta - e.ring - e.spent).abs() < 1e-9 * e.before);
        assert!(e.spent >= 0.0);
        assert!(w.energy <= e.before * (1.0 + 1e-9));
        let mass: f64 = res.bullet.iter().chain(&res.fragments).map(|b| b.mass).sum();
        assert!((mass - b.mass).abs() < 1e-12);
        for s in &w.track {
            assert!(s.to >= s.from && s.energy >= 0.0 && s.width.is_finite());
        }
        assert!(w.flow.is_finite() && w.pain <= 1.0 && w.effects.iter().all(|e| (0.0..=1.0).contains(&e.loss) && (0.0..=1.0).contains(&e.shock)));
    }
}

#[test]
fn a_thigh_shot_through_muscle_weakens_it_and_a_broken_femur_drops_the_leg() {
    let knee = seg::LEG[0] + 1;
    let (_, r, w) = shoot(Kind::Nine, seg::LEG[0], DVec3::new(0.035, -0.2, 0.0), AHEAD, 0.078, 350.0, 3);
    assert!(matches!(r.outcome, Outcome::Through { .. }) && w.left && w.exit > 0.0);
    assert!(w.bones.is_empty());
    let loss = weakest(&w, knee, Axis::Flex, -1.0);
    assert!((0.03..0.4).contains(&loss), "quadriceps lose {loss}");
    assert!((Bleeding::Slight..=Bleeding::Steady).contains(&w.bleeding), "{:?}", w.bleeding);

    let (_, _, w) = shoot(Kind::Nine, seg::LEG[0], DVec3::new(0.0, -0.2, 0.0), AHEAD, 0.078, 350.0, 3);
    let femur = w.bones.iter().find(|b| b.bone == Bone::Femur).unwrap();
    assert!(femur.broken && femur.bone.bears());
    assert!(weakest(&w, knee, Axis::Flex, -1.0) > 0.4);
}

#[test]
fn main_vessels_bleed_worst() {
    // The femoral artery lies in front near the groin.
    let (_, _, w) = shoot(Kind::Nine, seg::LEG[0], DVec3::new(-0.0137, -0.06, 0.03), DVec3::X, 0.078, 350.0, 3);
    assert_eq!(w.bleeding, Bleeding::Critical, "{} ml/min", w.flow);
}

#[test]
fn the_trunk_and_head_know_what_was_hit() {
    let (_, _, w) = shoot(Kind::Nine, seg::CHEST, DVec3::new(0.08, 0.05, 0.045), AHEAD, 0.11, 350.0, 5);
    assert!(w.vitals.contains(&Vital::Lung(true)) && !w.vitals.contains(&Vital::Lung(false)));
    assert!(w.winded > 0.3);
    let (_, _, w) = shoot(Kind::Nine, seg::CHEST, DVec3::new(-0.08, 0.05, 0.045), AHEAD, 0.11, 350.0, 5);
    assert!(w.vitals.contains(&Vital::Lung(false)));
    let (_, _, w) = shoot(Kind::Nine, seg::HEAD, DVec3::new(0.0, 0.11, 0.0), AHEAD, 0.098, 350.0, 5);
    assert!(w.vitals.contains(&Vital::Brain) && w.bones.iter().any(|b| b.bone == Bone::Skull));
    let (_, _, w) = shoot(Kind::Nine, seg::ABDOMEN, DVec3::new(0.0, 0.07, 0.025), DVec3::Z, 0.105, 350.0, 5);
    assert!(w.vitals.contains(&Vital::Cord { arms: false }), "{:?}", w.vitals);
    assert!(w.track.iter().any(|s| s.tissue == Tissue::Cortex));
}

#[test]
fn left_and_right_mirror() {
    let v = DVec3::new;
    let (_, _, l) = shoot(Kind::Nine, seg::ARM[0] + 2, v(0.09, -0.09, 0.0), v(0.7, 0.7, 0.0), 0.04, 350.0, 9);
    let (_, _, r) = shoot(Kind::Nine, seg::ARM[1] + 2, v(-0.09, -0.09, 0.0), v(-0.7, 0.7, 0.0), 0.04, 350.0, 9);
    let (a, b) = (weakest(&l, seg::ARM[0] + 3, Axis::Grip, 1.0), weakest(&r, seg::ARM[1] + 3, Axis::Grip, 1.0));
    assert!(a > 0.2 && (a - b).abs() < 0.1, "grip {a} and {b}");
}

#[test]
fn moving_on_into_the_next_segment_meets_no_skin() {
    let body = Anatomy::standard();
    let rng = &mut Rng::new(2);
    let b = Bullet::fired(Kind::Nine, DVec3::new(0.03, 0.0, 0.0), DVec3::Y * 40.0, rng);
    let probe = |o: DVec3, e: DVec3| Some(Exit { dist: if e.y > 0.0 { (0.14 - o.y) / e.y } else { 0.1 }, normal: e });
    let site = Site { anatomy: &body, segment: seg::ABDOMEN, pos: DVec3::ZERO, rot: DQuat::IDENTITY, from_inside: true, to_inside: true };
    let (_, w) = wound(&b, &Hit::new(b.pos, DVec3::NEG_Y, Material::Skin), &site, &probe, rng);
    assert!(w.depth > 0.0 && w.entry == 0.0);
    assert!(w.track.iter().all(|s| s.tissue != Tissue::Skin));
}
