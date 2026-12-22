//! What must hold for every hit, whatever the numbers are.
mod common;
use common::*;
use failure::*;
use glam::DVec3;

const KINDS: [Kind; 6] = [Kind::Nine, Kind::FiveFiveSix, Kind::Buck, Kind::Wad, Kind::LeadFragment, Kind::JacketFragment];
const THICK: [f64; 6] = [0.5e-3, 2e-3, 6e-3, 12.7e-3, 0.04, 0.4];

fn sweep(mut f: impl FnMut(&Bullet, &Response, Material, f64)) {
    for (i, mat) in MATERIALS.iter().enumerate() {
        for (j, kind) in KINDS.iter().enumerate() {
            for (k, t) in THICK.iter().enumerate() {
                for (l, beta) in [4.0, 12.0, 25.0, 55.0, 90.0].iter().enumerate() {
                    for speed in [18.0, 140.0, 360.0, 930.0] {
                        let rng = &mut Rng::new((i * 7919 + j * 104729 + k * 1299709 + l * 15485863) as u64 + speed as u64);
                        let mut b = incoming(*kind, speed, *beta, rng);
                        b.yaw = rng.range(0.0, 1.5);
                        let r = shoot(&b, *mat, *t, rng);
                        f(&b, &r, *mat, *t);
                    }
                }
            }
        }
    }
}

#[test]
fn momentum_leaving_equals_momentum_arriving() {
    sweep(|b, r, mat, t| {
        let at = r.at;
        let mut p = r.impulse;
        let mut l = r.twist;
        for f in r.bullet.iter().chain(&r.fragments) {
            p += f.vel * f.mass;
            l += (f.pos - at).cross(f.vel * f.mass) + f.spin_momentum();
        }
        for c in &r.pieces {
            p += c.vel * c.mass;
            l += (c.pos - at).cross(c.vel * c.mass) + c.spin_momentum();
        }
        for g in &r.grains {
            p += g.vel * g.mass;
            l += (g.pos - at).cross(g.vel * g.mass);
        }
        let l0 = (b.pos - at).cross(b.vel * b.mass) + b.spin_momentum();
        let tag = format!("{mat:?} {:?} t={t} v={:.0} {:?}", b.kind, b.vel.length(), r.outcome);
        assert!((p - b.momentum()).length() < 1e-12 * (1.0 + b.momentum().length()), "{tag}: {p} vs {}", b.momentum());
        assert!((l - l0).length() < 1e-12, "{tag}: {l} vs {l0}");
    });
}

#[test]
fn energy_is_never_made() {
    sweep(|b, r, mat, t| {
        let e = r.energy;
        let out = r.bullet.iter().chain(&r.fragments).map(|f| f.energy()).sum::<f64>()
            + r.pieces.iter().map(|p| p.energy()).sum::<f64>()
            + r.grains.iter().map(|g| g.energy()).sum::<f64>();
        let tag = format!("{mat:?} {:?} t={t} v={:.0} {:?} {e:?}", b.kind, b.vel.length(), r.outcome);
        assert!((e.before - b.energy()).abs() < 1e-9, "{tag}");
        assert!((e.bullet + e.fragments + e.ejecta + e.ring + e.spent - e.before).abs() < 1e-9 * e.before, "{tag}");
        assert!((out - e.bullet - e.fragments - e.ejecta).abs() < 1e-9 * e.before.max(1.0), "{tag}");
        for part in [e.bullet, e.fragments, e.ejecta, e.ring, e.spent] {
            assert!(part >= -1e-9, "{tag}");
        }
    });
}

#[test]
fn mass_of_the_bullet_is_accounted_for() {
    sweep(|b, r, mat, t| {
        let m: f64 = r.bullet.iter().chain(&r.fragments).map(|f| f.mass).sum();
        assert!((m - b.mass).abs() < 1e-12, "{mat:?} {:?} t={t} {:?}: {m} vs {}", b.kind, r.outcome, b.mass);
    });
}

#[test]
fn everything_is_finite_and_on_the_right_side() {
    sweep(|b, r, mat, t| {
        let tag = format!("{mat:?} {:?} t={t} v={:.0} {:?}", b.kind, b.vel.length(), r.outcome);
        for f in r.bullet.iter().chain(&r.fragments) {
            assert!(f.pos.is_finite() && f.vel.is_finite() && f.axis().is_finite() && f.calibre > 0.0, "{tag} {f:?}");
        }
        if let Some(o) = &r.bullet {
            match r.outcome {
                Outcome::Through { .. } => {
                    let (far, side) = (o.pos.x > t, o.pos.y.abs().max(o.pos.z.abs()) > 0.6);
                    let out = if far { DVec3::X } else { DVec3::new(0.0, o.pos.y, o.pos.z).normalize() };
                    assert!((far || side) && o.vel.dot(out) > 0.0, "{tag} {} {}", o.pos, o.vel)
                }
                Outcome::Ricochet { .. } | Outcome::Dropped { .. } => assert!(o.vel.x < 0.0 && o.pos.x <= 0.0, "{tag} {} {}", o.pos, o.vel),
                Outcome::Embedded { depth } => assert!(o.vel == DVec3::ZERO && depth <= 1.0, "{tag}"),
                Outcome::Splashed => unreachable!(),
            }
        }
        for p in &r.pieces {
            assert!(p.mass > 0.0 && p.vel.is_finite() && p.shape.volume_and_centre().0 > 0.0, "{tag}");
            assert!((p.shape.volume_and_centre().1).length() < 1e-6, "{tag} shape is not centred");
        }
        let g = r.scar.geometry();
        assert_eq!(g.mesh.pos.len(), g.mesh.nrm.len());
        assert!(g.mesh.pos.iter().all(|p| p.iter().all(|x| x.is_finite() && x.abs() < 2.0)), "{tag}");
        assert!(g.mesh.tri.iter().all(|x| x.iter().all(|&i| (i as usize) < g.mesh.pos.len())), "{tag}");
        assert_eq!(!g.open.is_empty(), matches!(r.outcome, Outcome::Through { .. }), "{tag} light passes only through holes");
    });
}

#[test]
fn same_seed_same_result_and_no_two_alike() {
    let shot = |seed: u64, mat: Material| {
        let rng = &mut Rng::new(seed);
        let b = incoming(Kind::Nine, 350.0, 80.0, rng);
        shoot(&b, mat, 12.7e-3, rng)
    };
    for mat in MATERIALS {
        let (a, b, c) = (shot(5, mat), shot(5, mat), shot(6, mat));
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "{mat:?}");
        assert_eq!(a.scar.geometry(), b.scar.geometry(), "{mat:?}");
        assert_ne!(a.scar.geometry().mesh.pos, c.scar.geometry().mesh.pos, "{mat:?}");
    }
}

/// The digest is part of the replay contract: native and wasm builds must both give it.
#[test]
fn digest_is_stable() {
    let mut h = 0u64;
    sweep(|_, r, _, _| {
        for v in [r.impulse, r.twist, r.at] {
            for x in v.to_array() {
                h = failure::rng::mix64(h ^ x.to_bits());
            }
        }
    });
    let mut again = 0u64;
    sweep(|_, r, _, _| {
        for v in [r.impulse, r.twist, r.at] {
            for x in v.to_array() {
                again = failure::rng::mix64(again ^ x.to_bits());
            }
        }
    });
    println!("digest {h:016x}");
    assert_eq!(h, again);
}

#[test]
fn material_ids_match_the_spec() {
    let spec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../spec/materials.json")).unwrap();
    let field = |row: &str, key: &str| row.split(&format!("\"{key}\":")).nth(1).unwrap().split([',', '}']).next().unwrap().trim_matches('"').to_string();
    let rows: Vec<&str> = spec.lines().filter(|l| l.contains("\"id\"")).collect();
    assert_eq!(rows.len(), MATERIALS.len());
    for (row, mat) in rows.iter().zip(MATERIALS) {
        let snake: String = format!("{mat:?}").chars().enumerate().flat_map(|(i, c)| (i > 0 && c.is_uppercase()).then_some('_').into_iter().chain(c.to_lowercase())).collect();
        assert_eq!(field(row, "id"), snake);
        assert_eq!(field(row, "density").parse::<f64>().unwrap(), mat.props().density, "{mat:?}");
    }
}

#[test]
fn drag_slows_and_gravity_drops() {
    let air = Air::default();
    for (kind, v0, at, v_lo, v_hi) in [
        // Published 9 mm 124 gr tables: 350 m/s at the muzzle, about 311 at 50 m.
        (Kind::Nine, 350.0, 50.0, 300.0, 322.0),
        // Factory table for 62 gr ball: 3020 ft/s falls to about 2730 in 100 yd, a tenth.
        (Kind::FiveFiveSix, 930.0, 91.4, 830.0, 850.0),
        (Kind::Buck, 400.0, 25.0, 320.0, 365.0),
    ] {
        let mut b = Bullet::fired(kind, DVec3::ZERO, DVec3::X * v0, &mut Rng::new(3));
        let mut t = 0.0;
        while b.pos.x < at {
            let s = b.advance(1.0 / 6000.0, &air);
            assert_eq!(s.to, b.pos);
            t += s.dt;
        }
        let v = b.vel.length();
        assert!(v > v_lo && v < v_hi, "{kind:?} {v}");
        assert!((b.pos.y + 0.5 * 9.81 * t * t).abs() < 0.25 * 0.5 * 9.81 * t * t, "{kind:?} drop {}", b.pos.y);
        assert!(b.yaw.to_degrees() < 4.0, "{kind:?} must fly nose first, yaw {}", b.yaw.to_degrees());
    }
}

#[test]
fn slanting_through_a_wall_makes_it_tumble() {
    let mut key = 0;
    for seed in 0..40 {
        let rng = &mut Rng::new(seed);
        let b = incoming(Kind::FiveFiveSix, 850.0, 45.0, rng);
        let r = shoot(&b, Material::Plywood, 9.5e-3, rng);
        let mut b = r.bullet.unwrap();
        let mut most = 0.0f64;
        for _ in 0..60 {
            b.advance(1.0 / 6000.0 / 4.0, &Air::default());
            most = most.max(b.yaw);
        }
        key += (most.to_degrees() > 60.0) as u32;
    }
    assert!(key > 25, "{key} of 40 keyholed");
}
