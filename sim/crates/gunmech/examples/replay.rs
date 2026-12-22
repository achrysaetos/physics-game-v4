//! cargo run --release --example replay -- <inputs.txt> : a recorded fall, numbers per line: lin, ang, gravity, finger.
use glam::DVec3;
use gunmech::*;

fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let mut gun = AnyGun::loaded(0, 15, 3);
    let mut was: Vec<DVec3> = Vec::new();
    for _ in 0..600 {
        gun.step(&Inputs::at_rest(DVec3::NEG_Y * 9.81));
    }
    let mut lin = DVec3::ZERO;
    let mut ang = DVec3::ZERO;
    let mut top = 0.0;
    for (i, line) in text.lines().enumerate() {
        let n: Vec<f64> = line.split_whitespace().map(|x| x.parse().unwrap()).collect();
        let v = |k: usize| DVec3::new(n[k], n[k + 1], n[k + 2]);
        let inp = Inputs { lin: v(0), ang: v(3), finger: n[9], ..Inputs::at_rest(v(6)) };
        let out = gun.step(&inp);
        let now: Vec<DVec3> = gun.cartridges().iter().map(|c| c.1).collect();
        let kick = ((inp.lin - lin).length(), (inp.ang - ang).length());
        (lin, ang) = (inp.lin, inp.ang);
        let mut fast = (0.0, 0);
        if now.len() == was.len() {
            for (k, (a, b)) in now.iter().zip(&was).enumerate() {
                let v = (*a - *b).length() / DT;
                if v > fast.0 { fast = (v, k); }
            }
        }
        if i > 0 && (kick.0 > 0.3 || fast.0 > top + 0.3 || now.iter().any(|p| !p.is_finite()) || !out.force.is_finite()) {
            println!("{i} kick {:.2} {:.1} | round {} of {} at {:.2} m/s, slide {:.4} out {:?}", kick.0, kick.1, fast.1, now.len(), fast.0, gun.worked().0, out.rounds.len());
        }
        if (2984..3000).contains(&i) { for p in &now[13..] { print!("  y {:.3} z {:.3} x {:.3}", p.y * 1e3, p.z * 1e3, p.x * 1e3); } println!(); }
        if i > 0 { top = fast.0.max(top * 0.99); }
        if now.iter().any(|p| !p.is_finite()) { break; }
        was = now;
    }
}
