//! Threads of smoke that climb from hot cases and the muzzle: a string of parcels let go one after another, each
//! carried by its own warmth and the air it meets. What makes a thread straight below and curly above is that story.
use crate::math::*;
use crate::world::World;

/// Parcels let go per second.
const RATE: f64 = 120.0;
/// Radius of a fresh thread, m.
const FINE: f64 = 0.0015;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Source { Case(u32), Muzzle(u32) }

#[derive(Clone, Copy, Debug)]
pub struct Parcel { pub at: V3, pub radius: f64, pub thick: f64, age: f64 }

#[derive(Clone, Debug)]
struct Wisp { from: Source, seed: f64, was: V3, parcels: std::collections::VecDeque<Parcel> }

#[derive(Clone, Default)]
pub struct Wisps { all: Vec<Wisp> }

impl Wisps {
    pub fn parcels(&self) -> impl Iterator<Item = (&Parcel, f64)> { self.all.iter().flat_map(|w| w.parcels.iter().map(|p| (p, w.seed))) }
}

/// Where a source is, how fast it moves, and how much it still smokes, 0 to 1.
fn look(w: &World, s: Source) -> (V3, V3, f64) {
    match s {
        Source::Case(i) => {
            let r = &w.rounds[i as usize];
            let (head, q) = r.head(w);
            let heat = r.heat(w.time());
            let on = w.bodies[r.body as usize].alive as u8 as f64;
            let mouth = head + q * V3::Z * 0.0185;
            (mouth, w.point_vel(r.body, mouth), on * ((heat - 0.08) / 0.9).clamp(0.0, 1.0))
        }
        Source::Muzzle(i) => {
            let g = &w.guns[i as usize];
            let Some(l) = &g.last else { return (V3::ZERO, V3::ZERO, 0.0) };
            let at = g.pose(w).transform_point(g.nose);
            let t = (w.tick - l.tick) as f64 * w.rates.h;
            // One shot leaves a little smoke in the barrel, a string of them a hot barrel that keeps smoking.
            let warm = (g.warm * 0.14).min(1.0);
            (at, w.point_vel(g.body, at), if t < 0.05 { 0.0 } else { (0.35 + 0.65 * warm) * exp(-t / (0.5 + 2.5 * warm)) })
        }
    }
}

pub fn step(w: &mut World) {
    let every = (1.0 / (RATE * w.rates.h)).round() as u64;
    if w.tick % every != 0 { return; }
    let dt = every as f64 * w.rates.h;
    let mut all = std::mem::take(&mut w.wisps.all);
    let known = |all: &[Wisp], s: Source| all.iter().any(|x| x.from == s);
    // Cases cool in seconds, so only the last few out can smoke.
    for i in w.rounds.len().saturating_sub(24)..w.rounds.len() {
        let s = Source::Case(i as u32);
        if w.rounds[i].spent && !known(&all, s) && look(w, s).2 > 0.05 { all.push(Wisp { from: s, seed: (i as f64 * 0.618 + 0.31).fract(), was: look(w, s).0, parcels: Default::default() }); }
    }
    for i in 0..w.guns.len() {
        w.guns[i].warm *= exp(-dt / 20.0);
        let s = Source::Muzzle(i as u32);
        if !known(&all, s) && look(w, s).2 > 0.05 { all.push(Wisp { from: s, seed: (i as f64 * 0.618 + 0.77).fract(), was: look(w, s).0, parcels: Default::default() }); }
    }
    let t = w.time();
    all.retain_mut(|x| {
        let (at, v, much) = look(w, x.from);
        if much > 0.05 {
            // The same smoke let go along a longer way is thinner, and the wake of a case in flight stirs it into nothing.
            let thick = 0.55 * much * libm::pow(0.22 / (0.22 + v.length()), 1.7);
            let way = at - x.was;
            let n = (way.length() / (1.2 * FINE)).ceil().clamp(1.0, 12.0);
            let radius = FINE.max(0.8 * way.length() / n);
            if thick > 0.012 { for k in 1..=n as usize { x.parcels.push_back(Parcel { at: x.was + way * (k as f64 / n), radius, thick, age: dt * (1.0 - k as f64 / n) }); } }
        }
        x.was = at;
        let s = x.seed * 40.0;
        for p in &mut x.parcels {
            p.age += dt;
            let rise = 0.26 * (1.0 - exp(-(p.age + 0.02) / 0.22)) * exp(-p.age / 3.0);
            // Smooth at first, then it buckles, and the bends feed on themselves.
            let loose = ((p.age - 0.18) / 0.9).clamp(0.0, 1.0);
            let q = p.at;
            let curl = v3(
                sin(11.0 * q.y - 2.3 * t + s) + 0.6 * sin(31.0 * q.y + 9.0 * q.z - 5.1 * t + 2.0 * s),
                0.35 * sin(17.0 * q.x + 13.0 * q.z + 3.0 * t + s),
                sin(9.7 * q.y - 1.9 * t + 1.7 * s) + 0.6 * sin(27.0 * q.y - 8.0 * q.x - 4.3 * t + 3.1 * s),
            ) * (0.075 * loose);
            p.at += (w.air.at(q) + v3(0.0, rise, 0.0) + curl) * dt;
            let was = p.radius;
            p.radius += (0.0022 + 0.0095 * loose) * dt + 0.010 * rise * dt;
            p.thick *= (was / p.radius).powf(1.15);
        }
        while x.parcels.front().map_or(false, |p| p.thick < 0.004 || p.age > 4.0) { x.parcels.pop_front(); }
        much > 0.05 || !x.parcels.is_empty()
    });
    w.wisps.all = all;
}
