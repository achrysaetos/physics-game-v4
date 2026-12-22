//! clips CLIPS.bin OUT.png WHO name[~][@seconds]...: contact sheet of fitted clips, one per row, to judge the fit by eye.
#[cfg(not(target_feature = "avx512f"))]
fn main() { eprintln!("build with RUSTFLAGS=\"-C target-cpu=native\""); }

#[cfg(target_feature = "avx512f")]
fn main() {
    use sim::{batch::{clips::*, show::*}, film::Film, math::*};
    let a: Vec<String> = std::env::args().collect();
    let clips = read(&std::fs::read(&a[1]).unwrap());
    let mut st = Stage::new(&a[3], &serde_json::from_str::<Vec<sim::body::Material>>(include_str!("../../spec/materials.json")).unwrap());
    let mut sheet = Sheet::new(170, 260, 12, a.len() - 4);
    for (n, name) in a[4..].iter().enumerate() {
        let (name, len) = name.split_once('@').map_or((name.as_str(), 0.0), |(a, b)| (a, b.parse().unwrap()));
        let base = name.trim_end_matches('~');
        let c = clips.iter().find(|c| c.name == base).unwrap_or_else(|| panic!("no clip {base}"));
        let m = if name.ends_with('~') { Some(mirrored(c)) } else { None };
        let c = m.as_ref().unwrap_or(c);
        let span = if len > 0.0 { ((len * 50.0) as usize).min(c.rows.len() - 1) } else { c.rows.len() - 1 };
        for k in 0..sheet.cols {
            let r = &c.rows[k * span / (sheet.cols - 1)];
            let p = r.root.map(|x| x as f64);
            let look = v3(p[0], 0.88, p[2]);
            let mut f = Film::new(sheet.w, sheet.h, look + v3(2.6, 0.9, 3.2), look, 0.52);
            f.begin();
            let q = r.rot.map(|x| x as f64);
            st.draw(&mut f, v3(p[0], p[1], p[2]), Q::from_xyzw(q[0], q[1], q[2], q[3]).normalize(), &r.c);
            sheet.put(k, n, &f);
        }
    }
    sheet.save(&a[2]);
}
