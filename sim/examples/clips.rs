//! clips CLIPS.bin OUT.png WHO name[~][@seconds]...: contact sheet of fitted clips, one per row, to judge the fit by eye.
#[cfg(not(target_feature = "avx512f"))]
fn main() { eprintln!("build with RUSTFLAGS=\"-C target-cpu=native\""); }

#[cfg(target_feature = "avx512f")]
fn main() {
    use sim::film::*;
    use sim::math::*;
    use sim::person::{self, *};
    use sim::world::*;
    let a: Vec<String> = std::env::args().collect();
    let clips = sim::batch::clips::read(&std::fs::read(&a[1]).unwrap());
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{}.json", env!("CARGO_MANIFEST_DIR"), a[3])).unwrap()).unwrap();
    person::spawn(&mut w, std::sync::Arc::new(d), V3::ZERO, 0.0);
    let s = sim::batch::Shape::of(&w, 0);
    let tris: Vec<Vec<[usize; 3]>> = (0..SEGS).map(|i| faces(&w.people[0].def.hulls[NAMES[i]].iter().map(|p| arr(*p)).collect::<Vec<_>>())).collect();
    let (cw, ch, cols) = (170usize, 260usize, 12usize);
    let names: Vec<&String> = a[4..].iter().collect();
    let mut sheet = vec![0u8; cw * cols * ch * names.len() * 3];
    for (n, name) in names.iter().enumerate() {
        let (name, len) = name.split_once('@').map_or((name.as_str(), 0.0), |(a, b)| (a, b.parse().unwrap()));
        let base = name.trim_end_matches('~');
        let c = clips.iter().find(|c| c.name == base).unwrap_or_else(|| panic!("no clip {base}"));
        let m = if name.ends_with('~') { Some(sim::batch::clips::mirrored(c)) } else { None };
        let c = m.as_ref().unwrap_or(c);
        let span = if len > 0.0 { ((len * 50.0) as usize).min(c.rows.len() - 1) } else { c.rows.len() - 1 };
        for k in 0..cols {
            let r = &c.rows[k * span / (cols - 1)];
            let q = Q::from_xyzw(r.rot[0] as f64, r.rot[1] as f64, r.rot[2] as f64, r.rot[3] as f64);
            let p = sim::batch::Pose::of(&s, v3(r.root[0] as f64, r.root[1] as f64, r.root[2] as f64), q, &r.c);
            for i in 0..SEGS {
                let b = w.people[0].seg[i] as usize;
                let com = w.bodies[b].com;
                w.kin[b].q = p.q[i].normalize();
                w.kin[b].x = p.o[i] + p.q[i] * com;
            }
            let look = v3(r.root[0] as f64, 0.88, r.root[2] as f64);
            let mut f = Film::new(cw, ch, look + v3(2.6, 0.9, 3.2), look, 0.52);
            f.begin();
            f.person(&w, &w.people[0], &tris);
            for y in 0..ch { let d = ((n * ch + y) * cw * cols + k * cw) * 3; sheet[d..d + cw * 3].copy_from_slice(&f.frame()[y * cw * 3..(y + 1) * cw * 3]); }
        }
    }
    let ppm = format!("{}.ppm", a[2]);
    let mut out = format!("P6\n{} {}\n255\n", cw * cols, ch * names.len()).into_bytes();
    out.extend(sheet);
    std::fs::write(&ppm, out).unwrap();
    std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-i", &ppm, &a[2]]).status().unwrap();
    std::fs::remove_file(ppm).unwrap();
}
