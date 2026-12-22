//! shape WHO OUT: one person's joint frames, offsets, limits and soles as JSON, for the motion fitter.
#[cfg(not(target_feature = "avx512f"))]
fn main() { eprintln!("build with RUSTFLAGS=\"-C target-cpu=native\""); }

#[cfg(target_feature = "avx512f")]
fn main() {
    use sim::math::*;
    use sim::person::{self, *};
    use sim::world::*;
    let a: Vec<String> = std::env::args().collect();
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{}.json", env!("CARGO_MANIFEST_DIR"), a[1])).unwrap()).unwrap();
    person::spawn(&mut w, std::sync::Arc::new(d), V3::ZERO, 0.0);
    let s = sim::batch::Shape::of(&w, 0);
    let p = &w.people[0];
    let tip: Vec<[f64; 3]> = (0..SEGS).map(|i| { let t = p.def.tip(i) - p.def.joint(i); [t.x, t.y, t.z] }).collect();
    let hull: Vec<_> = [FOOT_L, TOES_L, FOOT_R, TOES_R].iter().map(|&i| s.hull[i].to_vec()).collect();
    let v = serde_json::json!({ "names": NAMES, "parent": PARENT, "off": s.off, "f": s.f, "lo": s.lo, "hi": s.hi, "act": s.act, "rest_c": s.rest_c, "scale": s.scale, "com": s.com, "m": s.m,
        "hull": hull, "leg": s.leg, "root_y": p.def.joint(0).y, "tip": tip });
    std::fs::write(&a[2], serde_json::to_vec(&v).unwrap()).unwrap();
}
