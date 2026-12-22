//! cargo run --release --example string -- <hold 0..1> <seed> : a full magazine and one in the chamber, shot by shot.
use gunmech::rig::{Hold, Rig};
use gunmech::*;
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let arg = |i: usize, d: f64| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let hold = Hold::blend(Hold::FIRM, Hold::LIMP, arg(1, 0.0));
    let seed = arg(2, 1.0) as u64;
    let quiet = arg(3, 0.0) > 0.0;
    let spec = Arc::new(Spec::pistol());
    let gun = Pistol::new(spec.clone(), seed).with_magazine(Magazine::loaded(&spec, 16, seed)).with_chambered(Round::live(0.3)).with_hammer_cocked();
    let mut rig = Rig::new(gun, hold);
    rig.run(0.1, |_, _, _| {});
    let start = Instant::now();
    let mut steps = 0;
    let mut fired = 0;
    for shot in 0..18 {
        let before = rig.clone();
        let (mut fire, mut back, mut home, mut vmax, mut out, mut deep) = (0.0, 0.0, 0.0, 0.0f64, None, 0.0f64);
        let mut v = 0.0;
        let mut pull = 0.0f64;
        let mut climb = 0.0f64;
        rig.run(0.30, |r, o, t| {
            steps += 1;
            r.finger.want = if t < 0.06 { t * 0.24 } else { 0.0 };
            if fire == 0.0 {
                pull = pull.max(r.finger.force);
            }
            if let Some(m) = &o.muzzle {
                fire = t;
                v = m.vel.z;
            }
            for e in r.gun.events() {
                if e.hit == Hit::SlideRear && back == 0.0 {
                    back = t;
                }
            }
            climb = climb.max(-2.0 * r.rot.x);
            let (s, sv) = r.gun.slide();
            vmax = vmax.min(sv);
            deep = deep.min(s);
            if fire > 0.0 && home == 0.0 && t > fire + 0.01 && s > -3.0e-4 {
                home = t;
            }
            for l in &o.rounds {
                out = Some((l.vel, l.ang.length(), t - fire, l.what.spent));
            }
        });
        let ms = |t: f64| (t - fire) * 1e3;
        fired += (fire > 0.0) as u32;
        let ok = r_ok(&rig.gun);
        if !quiet {
            println!("{shot:2} v{v:6.1} pull{pull:5.1}N slide v{vmax:6.2} deep{:6.1} rear{:5.1} home{:5.1} climb{:5.1} out {} left {} {}", deep * 1e3, ms(back), ms(home), climb.to_degrees(),
                out.map_or("none".into(), |(v, w, t, s)| format!("{} [{:5.2} {:5.2} {:5.2}] spin {:5.0} at {:4.1}", s as u8, v.x, v.y, v.z, w, t * 1e3)), rig.gun.magazine().map_or(0, |m| m.count()), ok);
        }
        if ok != "ready" {
            if !quiet && ok != "locked open" {
                replay(before);
            }
            break;
        }
    }
    let end = r_ok(&rig.gun);
    println!("hold {:.2} seed {seed}: fired {fired}, {end}, {:.1} us per base step", arg(1, 0.0), start.elapsed().as_secs_f64() * 1e6 / steps as f64);
}

/// Run a failed shot again and show what happened inside.
fn replay(mut rig: Rig) {
    let mut k = 0;
    rig.run(0.16, |r, _, t| {
        r.finger.want = if t < 0.06 { t * 0.24 } else { 0.0 };
        for e in r.gun.events() {
            if e.hit != Hit::RoundRattle {
                println!("{:8.3} {:22} {:8.4} J {:6.2}", (t + e.dt) * 1e3, e.hit.name(), e.energy, e.speed);
            }
        }
        if k % 12 == 0 {
            let top = r.gun.rounds().take(2).map(|(c, p, q)| format!("|{} {:6.1} {:6.1} {:5.1} t{:5.1}", c.spent as u8, p.z * 1e3, p.y * 1e3, p.x * 1e3, -2.0 * q.x.atan2(q.w).to_degrees())).collect::<String>();
            println!("   {:6.1} slide {:6.2} trig {:5.3} hammer {:5.3} pin {:6.2} {} {top}", t * 1e3, r.gun.slide().0 * 1e3, r.gun.trigger_angle(), r.gun.hammer().0, r.gun.part_pose(Part::FiringPin).unwrap().0.z * 1e3, r.gun.debug());
        }
        k += 1;
    });
}

fn r_ok(g: &Pistol) -> &'static str {
    if g.slide_locked() {
        return "locked open";
    }
    if !g.in_battery() {
        return "JAM out of battery";
    }
    match g.chambered() {
        Some(r) if r.spent => "JAM spent case in chamber",
        None => "JAM empty chamber",
        Some(_) if !g.is_cocked() => "ready, hammer down",
        Some(_) => "ready",
    }
}
