//! air OUT.png [key=value ...]: what a shot leaves in the air, drawn as the game draws it but on a plain backdrop; a
//! sheet of pictures in a second or two. scene=muzzle|case|hit|floor  wall=drywall|concrete|brick|pine|tile|plaster
//! kind=0..2  at=ms,ms,...  tall=metres  x= y= (middle of the picture, metres from the muzzle or the hit)  n=shots
//! seed=  cols=  size=WxH  open=ms (how long the shutter is open)
use sim::damage::Muzzle;
use sim::gas;
use sim::math::*;
use sim::view::{id, Views};
use sim::world::World;
use std::io::Write;

/// Lumens per watt of a black body's whole output.
fn lumens(k: f64) -> f64 {
    let mut y = 0.0;
    for l in (380..=780).step_by(10) { let m = l as f64 * 1e-9; let v = f64::exp(-0.5 * ((l as f64 - 556.0) / 44.0).powi(2)); y += v * (3.7418e-16 / (m.powi(5) * (f64::exp(0.014387769 / (m * k)) - 1.0))) * 1e-8; }
    683.0 * y / (5.670374e-8 * k.powi(4))
}
fn colour(k: f64) -> [f64; 3] {
    let t = k / 100.0;
    let g = (99.47 * f64::ln(t) - 161.12) / 255.0;
    let b = if t < 19.0 { 0.0 } else { (138.5 * f64::ln(t - 10.0) - 305.0) / 255.0 };
    let c = [1.0, g.clamp(0.0, 1.0).powf(2.2), b.clamp(0.0, 1.0).powf(2.2)];
    let y = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    c.map(|v| v / y)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().find_map(|x| x.strip_prefix(&format!("{k}=")).map(str::to_string));
    let num = |k: &str, d: f64| get(k).map_or(d, |v| v.parse().unwrap());
    let scene = get("scene").unwrap_or("muzzle".into());
    let mut w = World::new(serde_json::from_str(include_str!("../../spec/materials.json")).unwrap());
    let c = w.mat("concrete");
    w.add_static_box(v3(6.0, 0.1, 6.0), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
    let kind = num("kind", 0.0) as usize;
    let hit = scene == "hit";
    let mat = get("wall").unwrap_or("drywall".into());
    let thick = match mat.as_str() { "drywall" => 0.0125, "tile" => 0.008, "pine" => 0.045, _ => 0.2 };
    let from = v3(0.0, if scene == "floor" { 0.25 } else { 1.4 }, if hit { -2.5 } else { 0.0 });
    if hit { let m = w.mat(&mat); w.add_static_box(v3(1.2, 1.4, thick * 0.5), v3(0.0, 1.4, thick * 0.5), Q::IDENTITY, m); }
    let slant = num("slant", 0.0);
    let dir = v3(sin(slant), 0.0, cos(slant));
    for _ in 0..num("seed", 0.0) as usize { w.rng.next(); w.gas.reseed(w.rng.0); w.damage.rng.get_or_insert_with(|| failure::Rng::new(0x51ab)).f(); }
    let (mass, press, speed) = [(0.35e-3, 30e6, 360.0), (1.65e-3, 55e6, 900.0), (1.9e-3, 25e6, 400.0)][kind];
    let k = [failure::Kind::Nine, failure::Kind::FiveFiveSix, failure::Kind::Buck][kind];
    let shot = |w: &mut World| { w.fire(&Muzzle { kind: k, gun: kind as u32, dt: 0.4 / 6000.0, pos: from - dir * if hit { 0.0 } else { 0.0 }, dir, vel: dir * speed, gas_mass: if hit { 1e-9 } else { mass }, gas_pressure: press, gas_temperature: 1800.0 }) };
    let at: Vec<f64> = get("at").map_or(vec![0.17, 0.33, 0.5, 0.67, 1.0, 1.5, 2.0, 3.0, 5.0, 10.0, 20.0, 50.0], |v| v.split(',').map(|x| x.parse().unwrap()).collect());
    let size = get("size").unwrap_or("640x400".into());
    let (cw, ch) = size.split_once('x').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap();
    let cols = num("cols", 4.0) as usize;
    let rows = at.len().div_ceil(cols);
    let mut sheet = vec![0u8; cw * cols * ch * rows * 3];
    let tall = num("tall", 0.3);
    let mid = v3(0.0, from.y + num("y", 0.0), if hit { 0.0 } else { from.z } + num("x", 0.12));
    let eye = mid - V3::X * (tall * 3.5);
    let (r, u, f) = (V3::Z, V3::Y, V3::X);
    let s = ch as f64 / tall * 3.5 * tall; // pixels per unit of tangent
    if hit { while w.time() < 2.5 / speed { w.step(); if w.damage.flying.is_empty() { shot(&mut w); } if w.gas.clouds.len() > 0 { break; } } } else { w.step(); shot(&mut w); }
    let t0 = w.time();
    let n = num("n", 1.0) as usize;
    let gap = num("gap", 0.2);
    let mut fired = 1;
    let mut views = Views::default();
    let clock = std::time::Instant::now();
    let (mut spent, mut frames) = (0.0, vec![0.0f64]);
    for (i, ms) in at.iter().enumerate() {
        let shut = w.tick;
        while w.time() - t0 < ms * 1e-3 - 1e-9 {
            if fired < n && w.time() - t0 >= gap * fired as f64 { shot(&mut w); fired += 1; }
            let c = std::time::Instant::now();
            w.step();
            let c = c.elapsed().as_secs_f64();
            spent += c;
            let k = ((w.time() - t0) * 60.0) as usize;
            if frames.len() <= k { frames.resize(k + 1, 0.0); }
            frames[k] += c * 1e3;
        }
        let since = if num("open", 0.0) > 0.0 { w.tick.saturating_sub((num("open", 0.0) * 12.0) as u64) } else { shut.max(w.tick - 1) };
        views.fill(&mut w, since);
        let mut img = vec![[0.0f64; 3]; cw * ch];
        for y in 0..ch { for x in 0..cw {
            let (px, py) = ((x as f64 / cw as f64), (y as f64 / ch as f64));
            let mut c = if py < 0.45 { [0.42, 0.30, 0.23] } else { [0.52, 0.50, 0.47] };
            if px > 0.60 && px < 0.66 && py < 0.8 { c = [0.05, 0.05, 0.055]; }
            if px > 0.82 { c = c.map(|v| v * 0.22); }
            let q = mid + r * ((x as f64 + 0.5 - cw as f64 * 0.5) / s * 3.5 * tall) - u * ((y as f64 + 0.5 - ch as f64 * 0.5) / s * 3.5 * tall);
            if !hit && scene != "case" && q.z < from.z && q.z > from.z - 0.18 && (q.y - from.y).abs() < 0.012 { c = [0.10, 0.10, 0.11]; }
            if hit && q.z > 0.0 && q.z < thick { c = [0.6, 0.58, 0.52]; }
            img[y * cw + x] = c;
        } }
        let splat = |c: &[f32]| -> Option<(f64, f64, f64, [f64; 3], f64)> {
            let p = v3(c[0] as f64, c[1] as f64, c[2] as f64) - eye;
            let z = p.dot(f);
            if z < 0.02 { return None; }
            let k = s / z;
            let e = gas::Sym([3, 4, 5, 6, 7, 8].map(|i| c[i] as f64));
            let (a, b) = ((r - f * (p.dot(r) / z)) * k, (u - f * (p.dot(u) / z)) * k);
            let (sa, sb) = (e.mul(a), e.mul(b));
            Some((cw as f64 * 0.5 + p.dot(r) * k, ch as f64 * 0.5 - p.dot(u) * k, z, [a.dot(sa) + 0.3, b.dot(sb) + 0.3, -a.dot(sb)], k))
        };
        let mut paint = |c: &[f32], put: &dyn Fn(&mut [f64; 3], f64)| {
            let Some((x, y, _, q, k)) = splat(c) else { return };
            let det = (q[0] * q[1] - q[2] * q[2]).max(1e-9);
            let peak = c[9] as f64 * k * k / (2.0 * PI * det.sqrt());
            let (rx, ry) = (3.2 * q[0].sqrt(), 3.2 * q[1].sqrt());
            for j in (y - ry).max(0.0) as usize..((y + ry + 1.0).max(0.0) as usize).min(ch) { for i in (x - rx).max(0.0) as usize..((x + rx + 1.0).max(0.0) as usize).min(cw) {
                let (dx, dy) = (i as f64 + 0.5 - x, j as f64 + 0.5 - y);
                let m = (q[1] * dx * dx - 2.0 * q[2] * dx * dy + q[0] * dy * dy) / det;
                if m < 10.0 { put(&mut img[j * cw + i], peak * f64::exp(-0.5 * m)); }
            } }
        };
        let far = |c: &[f32]| c[0];
        let mut list: Vec<&[f32]> = views.of[id::CLOUDS].chunks(11).collect();
        list.sort_by(|a, b| far(b).total_cmp(&far(a)));
        for c in &list {
            let j = if c[10] < 0.0 { [0.62, 0.63, 0.66] } else { [0.86, 0.84, 0.80] };
            paint(c, &|p, d| { let t = f64::exp(-d); for k in 0..3 { p[k] = p[k] * t + j[k] * (1.0 - t); } });
        }
        let mut lum = 0.0;
        for c in views.of[id::GLOW].chunks(11) {
            let c2 = colour(c[10] as f64);
            let e = lumens(c[10] as f64) / (4.0 * PI) / num("sync", 0.9e-3) / 1500.0;
            lum += c[9] as f64 * lumens(c[10] as f64);
            paint(c, &|p, d| for k in 0..3 { p[k] += c2[k] * e * d; });
        }
        let total: f64 = list.iter().map(|c| c[9] as f64).sum();
        let mean = |g: &dyn Fn(&[f32]) -> f64| list.iter().map(|c| g(c) * c[9] as f64).sum::<f64>() / total.max(1e-12);
        let z = mean(&|c| c[2] as f64 - from.z);
        println!("{ms:8.2} ms  {:5} clouds {:4} eddies  {:6.1} cm2  ahead {:6.1} cm (sd {:5.1})  high {:5.1}  wide {:5.1}  each {:5.2} cm  light {lum:6.2} lm s", list.len(), w.gas.stirring(), total * 1e4, z * 100.0, 100.0 * mean(&|c| (c[2] as f64 - from.z - z).powi(2)).sqrt(), 100.0 * mean(&|c| c[1] as f64 - from.y), 100.0 * mean(&|c| (c[0] as f64 * c[0] as f64)).sqrt(), 100.0 * mean(&|c| ((c[3] + c[4] + c[5]) as f64 / 3.0).sqrt()));
        if num("say", 0.0) > 0.0 {
            let mut r: Vec<(f64, f64)> = list.iter().filter(|c| c[10] < 0.0).map(|c| { let s: Vec<f64> = c[3..9].iter().map(|v| *v as f64).collect(); (((s[0] * s[1] + s[1] * s[2] + s[2] * s[0] - s[3] * s[3] - s[4] * s[4] - s[5] * s[5]) / 3.0).max(0.0).powf(0.25), c[9] as f64) }).collect();
            r.sort_by(|a, b| a.0.total_cmp(&b.0));
            let all: f64 = r.iter().map(|c| c.1).sum();
            let at = |q: f64| { let mut k = 0.0; r.iter().find(|c| { k += c.1; k >= q * all }).map_or(0.0, |c| c.0 * 100.0) };
            println!("   smoke {:.1} cm2 in {} clouds, widths cm {:.2} {:.2} {:.2} {:.2} {:.2}", all * 1e4, r.len(), at(0.1), at(0.3), at(0.5), at(0.7), at(0.9));
        }
        for y in 0..ch { for x in 0..cw {
            let c = img[y * cw + x];
            let d = ((i / cols * ch + y) * cw * cols + i % cols * cw + x) * 3;
            // A film-like shoulder that lets bright colours pale.
            let top = c[0].max(c[1]).max(c[2]);
            let fade = 1.0 - f64::exp(-(top - 0.8).max(0.0) * 0.22);
            for k in 0..3 { let v = c[k] + (top - c[k]) * fade * 0.8; let v = v * (1.0 + v / 9.0) / (1.0 + v) * 1.25; sheet[d + k] = (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8; }
        } }
    }
    if num("cost", 0.0) > 0.0 { frames.sort_by(|a, b| b.total_cmp(a)); println!("worst pictures' share of 1/60 s, ms: {:.1} {:.1} {:.1} {:.1} {:.1}  middle {:.1}", frames[0], frames[1], frames[2], frames[4], frames[8], frames[frames.len() / 2]); }
    #[allow(static_mut_refs)] unsafe { println!("ms: blow {:.1} spark {:.1} smoulder {:.1} turn {:.1} drift {:.1} (cast {:.1} stir {:.1} room {:.1});  looks {} near {:.1} casts {}", sim::gas::T[0] as f64 * 1e-6, sim::gas::T[1] as f64 * 1e-6, sim::gas::T[2] as f64 * 1e-6, sim::gas::T[3] as f64 * 1e-6, sim::gas::T[4] as f64 * 1e-6, sim::gas::T[5] as f64 * 1e-6, sim::gas::T[6] as f64 * 1e-6, sim::gas::T[7] as f64 * 1e-6, sim::gas::C[0], sim::gas::C[1] as f64 / sim::gas::C[0].max(1) as f64, sim::gas::C[2]); }
    println!("simulated in {:.1} ms, all {:.0} ms", spent * 1e3, clock.elapsed().as_secs_f64() * 1e3);
    let mut o = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cw * cols, ch * rows), "-i", "-", &a[1]]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    o.stdin.take().unwrap().write_all(&sheet).unwrap();
    o.wait().unwrap();
}
