//! skeleton WHO: joint frames, limits and rest positions as JSON, for the motion retargeting in train/.
use sim::person::{anatomy, *};
fn main() {
    let who = std::env::args().nth(1).unwrap_or("p01".into());
    let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let row = |s: usize| {
        let f = if s == 0 { [0.0, 0.0, 0.0, 1.0] } else { let q = anatomy::frame(&d, s); [q.x, q.y, q.z, q.w] };
        let (lo, hi) = if s == 0 { ([0.0; 3], [0.0; 3]) } else { let j = anatomy::spec(s); (j.lo, j.hi) };
        serde_json::json!({ "name": NAMES[s], "parent": PARENT[s], "joint": d.joint(s).to_array(), "tip": d.tip(s).to_array(), "frame": f, "lo": lo, "hi": hi, "hull": d.hulls[NAMES[s]] })
    };
    println!("{}", serde_json::json!({ "id": who, "height": d.height, "mass": d.mass, "segments": (0..SEGS).map(row).collect::<Vec<_>>() }));
}
