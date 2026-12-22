//! Averages over many seeds against published figures. `cargo test calibration -- --nocapture` prints the table.
mod common;
use common::*;
use failure::material::MUSCLE;
use failure::penetrate::march;
use failure::Material::*;
use failure::*;

struct Row {
    what: &'static str,
    unit: &'static str,
    got: f64,
    lo: f64,
    hi: f64,
    published: &'static str,
}

fn depth(r: &Response) -> f64 {
    match r.outcome {
        Outcome::Embedded { depth } | Outcome::Dropped { depth } => depth,
        Outcome::Through { path } => path,
        _ => 0.0,
    }
}

fn through(kind: Kind, v: f64, mat: Material, t: f64) -> f64 {
    mean(60, |r| matches!(shoot(&incoming(kind, v, 90.0, r), mat, t, r).outcome, Outcome::Through { .. }) as u8 as f64)
}

/// Lowest speed that gets through half the time.
fn limit(kind: Kind, mat: Material, t: f64) -> f64 {
    let (mut lo, mut hi) = (20.0, 1500.0);
    for _ in 0..24 {
        let v = 0.5 * (lo + hi);
        if through(kind, v, mat, t) > 0.5 { hi = v } else { lo = v }
    }
    0.5 * (lo + hi)
}

fn critical(mat: Material, t: f64) -> f64 {
    let (mut lo, mut hi) = (0.5, 60.0);
    for _ in 0..16 {
        let a = 0.5 * (lo + hi);
        let p = mean(80, |r| {
            let x = shoot(&incoming(Kind::Nine, 360.0, a, r), mat, t, r);
            (matches!(x.outcome, Outcome::Ricochet { .. }) && x.fragments.is_empty()) as u8 as f64
        });
        if p > 0.5 { lo = a } else { hi = a }
    }
    0.5 * (lo + hi)
}

fn gel(kind: Kind, v: f64, len: f64, rng: &mut Rng) -> (f64, f64, f64, Bullet, f64) {
    let mut b = incoming(kind, v, 90.0, rng);
    let d0 = b.vel.normalize();
    let (mut e15, mut peak) = (0.0, 0.0f64);
    let r = march(&mut b, &MUSCLE, len, None, |s| {
        if s.depth < 0.15 { e15 += s.energy }
        peak = peak.max(s.energy / s.dx);
    });
    let bend = b.vel.normalize().dot(d0).clamp(-1.0, 1.0).acos().to_degrees();
    (r.depth, e15, peak, b, bend)
}

fn skin(kind: Kind) -> f64 {
    use failure::body::{seg, wound, Anatomy, Site};
    let body = Anatomy::standard();
    let site = Site { anatomy: &body, segment: seg::LEG[0], pos: glam::DVec3::new(0.08, 0.2, 0.0), rot: glam::DQuat::IDENTITY, from_inside: false, to_inside: false };
    let probe = slab(0.16, 0.5);
    let hit = Hit::new(glam::DVec3::ZERO, glam::DVec3::NEG_X, Skin);
    (20..200).find(|&v| mean(20, |r| (wound(&incoming(kind, v as f64, 90.0, r), &hit, &site, &probe, r).1.depth > 0.0) as u8 as f64) > 0.5).unwrap() as f64
}

#[test]
fn calibration_table() {
    let n = 60;
    let nine = Kind::Nine;
    let row = |what, unit, got, lo, hi, published| Row { what, unit, got, lo, hi, published };
    let loss = |layers: &[(Material, f64, f64)], v: f64, mass: f64| {
        mean(n, |r| {
            let mut b = incoming(nine, v, 90.0, r);
            b.mass = mass;
            100.0 * (1.0 - stack(b, layers, r).0 / v)
        })
    };
    let skid = |mat, t, a| {
        mean(n, |r| match shoot(&incoming(nine, 360.0, a, r), mat, t, r).outcome {
            Outcome::Ricochet { angle } => angle.to_degrees(),
            _ => 0.0,
        })
    };
    let vinyl = [(Polymer, 1.0e-3, 0.0), (Plywood, 9.5e-3, 0.0), (MineralWool, 0.1, 0.0), (Drywall, 12.7e-3, 0.0)];
    let sheets = [(Drywall, 9.5e-3, 0.0); 60];
    let rows = vec![
        row("9 mm, 10% gelatin, 352 m/s: energy in first 15 cm", "J", mean(n, |r| gel(nine, 352.0, 2.0, r).1), 190.0, 275.0, "233 (Gaylord 2013)"),
        row("9 mm, gelatin: peak retarding force", "N", mean(n, |r| gel(nine, 352.0, 2.0, r).2), 1700.0, 2700.0, "2100 (Gaylord 2013)"),
        row("9 mm, gelatin: depth", "cm", 100.0 * mean(n, |r| gel(nine, 352.0, 2.0, r).0), 55.0, 82.0, "62 clear gel; 81 at 366 m/s (Fackler)"),
        row("9 mm, 23 cm gelatin: deflection", "deg", mean(n, |r| gel(nine, 352.0, 0.23, r).4), 4.0, 9.0, "5.7 to 7.4 (Kerkhoff 2023)"),
        row("5.56 mm at 930 m/s, gelatin: depth", "cm", 100.0 * mean(n, |r| gel(Kind::FiveFiveSix, 930.0, 2.0, r).0), 30.0, 42.0, "33 to 37, nose section (AR15.com)"),
        row("5.56 mm at 930 m/s, gelatin: breaks up at", "cm", 100.0 * mean(n, |r| { let mut b = incoming(Kind::FiveFiveSix, 930.0, 90.0, r); march(&mut b, &MUSCLE, 2.0, None, |_| {}).shed_at }), 9.0, 19.0, "10 to 18 (AR15.com)"),
        row("00 buck at 400 m/s, gelatin: depth", "cm", 100.0 * mean(n, |r| gel(Kind::Buck, 400.0, 2.0, r).0), 36.0, 50.0, "43 to 46 (Ballistic Products, TTAG)"),
        row("9 mm, pine", "cm", 100.0 * mean(n, |r| depth(&shoot(&incoming(nine, 360.0, 90.0, r), Pine, 2.0, r))), 16.0, 25.0, "17 to 19 in stacked studs (informal)"),
        row("5.56 mm, softwood at 948 m/s", "cm", 100.0 * mean(n, |r| depth(&shoot(&incoming(Kind::FiveFiveSix, 948.0, 90.0, r), Pine, 2.0, r))), 21.0, 34.0, "just passes 24.8 CLT (Lo Ricco 2023)"),
        row("9 mm, one 12.7 mm drywall: speed lost", "m/s", mean(n, |r| { let b = incoming(nine, 360.0, 90.0, r); 360.0 - stack(b, &[(Drywall, 12.7e-3, 0.0)], r).0 }), 10.0, 17.0, "12 to 15 (AFTE)"),
        row("9 mm at 396 m/s, 9.5 mm drywall sheets", "sheets", mean(n, |r| stack(incoming(nine, 396.0, 90.0, r), &sheets, r).1 as f64), 17.0, 28.0, "22, dents 23rd (TTAG)"),
        row("9 mm 7.45 g at 345 m/s, vinyl-sided house wall: speed lost", "%", loss(&vinyl, 345.0, 7.45e-3), 8.0, 14.0, "10.6 to 11.0 (Schiefke 1997)"),
        row("9 mm at 342 m/s, 20 mm concrete panel: share through", "", through(nine, 342.0, Concrete, 0.020), 0.4, 1.0, "perforated (Jamnam 2020)"),
        row("9 mm at 342 m/s, 30 mm concrete panel: share through", "", through(nine, 342.0, Concrete, 0.030), 0.0, 0.05, "stopped, back cracked (Jamnam 2020)"),
        row("9 mm, thick concrete: crater depth", "mm", 1e3 * mean(n, |r| depth(&shoot(&incoming(nine, 342.0, 90.0, r), Concrete, 0.4, r))), 8.0, 20.0, "under 20 (Jamnam 2020)"),
        row("9 mm, thick concrete: crater width", "mm", 2e3 * mean(n, |r| match shoot(&incoming(nine, 342.0, 90.0, r), Concrete, 0.4, r).scar.front { Face::Spall(s) => s.radius, _ => 0.0 }), 26.0, 50.0, "25 to 45 in photographs (Jamnam 2020)"),
        row("5.56 mm, 90 mm clay brick: hole depth", "mm", 1e3 * mean(n, |r| depth(&shoot(&incoming(Kind::FiveFiveSix, 900.0, 90.0, r), Brick, 0.09, r))), 32.0, 58.0, "to centre, 45 (Kashuba 2002)"),
        row("5.56 mm, brick: chip width", "mm", 2e3 * mean(n, |r| match shoot(&incoming(Kind::FiveFiveSix, 900.0, 90.0, r), Brick, 0.09, r).scar.front { Face::Spall(s) => s.radius, _ => 0.0 }), 55.0, 95.0, "85 x 45 (Kashuba 2002)"),
        row("9 mm, 1 mm steel: limit speed", "m/s", limit(nine, Steel, 1e-3), 85.0, 125.0, "97 (Uludag)"),
        row("9 mm, 2 mm steel: limit speed", "m/s", limit(nine, Steel, 2e-3), 290.0, 360.0, "332; passes at 370 (Uludag, JEASD)"),
        row("9 mm at 360 m/s, 3 mm steel: share through", "", through(nine, 360.0, Steel, 3e-3), 0.0, 0.0, "stops, follows from 2 mm limit"),
        row("9 mm at 360 m/s, 6 and 10 mm steel: share through", "", through(nine, 360.0, Steel, 6e-3) + through(nine, 360.0, Steel, 10e-3), 0.0, 0.0, "stops"),
        row("9 mm, critical angle, heavy steel", "deg", critical(Steel, 0.02), 13.0, 17.0, "about 15 (Diaczuk 2015)"),
        row("9 mm, critical angle, concrete", "deg", critical(Concrete, 0.4), 13.0, 17.0, "about 15 (Diaczuk 2015)"),
        row("9 mm, critical angle, drywall", "deg", critical(Drywall, 12.7e-3), 6.5, 8.5, "7 to 8 (Diaczuk 2015)"),
        row("9 mm, critical angle, car sheet steel", "deg", critical(Steel, 0.8e-3), 4.5, 6.5, "5 to 6 (Diaczuk 2015)"),
        row("9 mm, critical angle, float glass", "deg", critical(GlassAnnealed, 6e-3), 14.5, 17.0, "15.8 (Mattijssen 2016)"),
        row("9 mm, critical angle, plywood", "deg", critical(Plywood, 0.018), 14.0, 18.0, "14 to 18 (Kent 2025)"),
        row("9 mm, critical angle, pine", "deg", critical(Pine, 0.09), 13.0, 19.0, "16 by density (Kerkhoff 2015)"),
        row("9 mm, critical angle, tile", "deg", critical(Tile, 0.01), 14.8, 17.0, "14.8 to 16.6 (Kent 2023)"),
        row("9 mm on glass at 10 deg: leaves at", "deg", skid(GlassAnnealed, 6e-3, 10.0), 3.0, 9.0, "8, below arrival (AAFS B39)"),
        row("9 mm on pine at 9 deg: leaves at", "deg", skid(Pine, 0.09, 9.0), 9.0, 17.0, "above arrival (Haag)"),
        row("9 mm, skin and flesh: least speed to break in", "m/s", skin(nine), 45.0, 72.0, "38 to 62 marks, about 70 enters (DiMaio 1982)"),
        row("00 buck, skin and flesh: least speed to break in", "m/s", skin(Kind::Buck), 55.0, 85.0, "about 70 (DiMaio 1982)"),
        row("9 mm, level II vest, 4.9 kg/m2: limit speed", "m/s", limit(nine, Kevlar, 5.5e-3), 420.0, 520.0, "above 398 rated (NIJ 0101.06)"),
        row("5.56 mm at 900 m/s, same vest: share through", "", through(Kind::FiveFiveSix, 900.0, Kevlar, 5.5e-3), 1.0, 1.0, "soft armour does not stop rifle rounds"),
    ];
    let mut bad = 0;
    println!("{:<62}{:>9} {:<7}{:<16}published", "case", "model", "", "accepted");
    for r in &rows {
        let ok = r.got >= r.lo && r.got <= r.hi;
        bad += !ok as u32;
        println!("{:<62}{:>9.2} {:<7}{:<16}{} {}", r.what, r.got, r.unit, format!("{} to {}", r.lo, r.hi), r.published, if ok { "" } else { "  <-- OUT" });
    }
    assert_eq!(bad, 0, "{bad} rows outside the accepted range");
}
