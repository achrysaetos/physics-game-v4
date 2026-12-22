//! hash steps: fingerprint of the full room through the C interface, to compare with the wasm build (tools in tests/wasm.mjs).
fn main() {
    let n: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../spec/");
    let m = std::fs::read(format!("{root}materials.json")).unwrap();
    let r = std::fs::read(format!("{root}room.json")).unwrap();
    unsafe {
        let h = sim::ffi::sim_new(m.as_ptr(), m.len(), r.as_ptr(), r.len(), 6000.0);
        for i in 0..5 {
            let d = std::fs::read(format!("{root}people/p0{}.json", i + 1)).unwrap();
            sim::ffi::sim_add_person(h, d.as_ptr(), d.len(), 0, -3.0 + i as f64 * 0.9, 0.0, 0.3, 1.0);
        }
        let mut skip = vec![]; if std::env::var("T").is_ok() { println!("0 {:08x}{:08x}", sim::ffi::sim_hash(h, 1) as u32, sim::ffi::sim_hash(h, 0) as u32); let w = &(*h).world; for (i, b) in w.bodies.iter().enumerate().skip(1) { let f = |v: sim::math::V3| v.to_array().map(|x| format!("{:016x}", x.to_bits())).join(" "); skip.push(format!("{i} {:?} m {:016x} com {} i {} x {}", b.tag, b.m.to_bits(), f(b.com), f(b.inertia.x_axis), f(w.kin[i].x))); } }
        for l in &skip { println!("{l}"); }
        let b = sim::ffi::sim_person_body(h, 1, 3);
        sim::ffi::sim_impulse(h, b, -2.0, 1.3, 0.3, 10.0, 0.0, 60.0);
        sim::ffi::sim_person_tone(h, 3, 0.0);
        let t = std::time::Instant::now();
        for i in 0..n / 100 { sim::ffi::sim_step(h, 100); if i % 10 == 9 { println!("{} {:08x}{:08x}", (i + 1) * 100, sim::ffi::sim_hash(h, 1) as u32, sim::ffi::sim_hash(h, 0) as u32); } }
        eprintln!("{:.2} ms a frame", t.elapsed().as_secs_f64() * 1e3 / (n as f64 / 100.0));
    }
}
