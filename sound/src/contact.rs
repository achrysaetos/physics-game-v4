//! One blow between two solid things: how long they touch and how hard they press meanwhile.
//!
//! The surfaces press on each other as spheres do (Hertz) until the softer one gives way, then as a
//! punch sinking into it (Thornton 1997). Behind each surface its own modes give and spring back, which
//! is what makes a blow on the thin mouth of a case shorter than one on its head, and lets a thing touch twice
//! within a fraction of a millisecond, closer together than the simulation can report.

use crate::dsp::Rng;
use crate::materials::{Family, Mat};
use crate::things::Thing;
use std::f32::consts::PI;

pub const STEPS: usize = 40;
/// Modes slower than this many per contact time move enough to matter.
const REACH: f32 = 4.5;
const MOST: usize = 28;

/// Four modes that give way under a blow: how far each moves the spot struck, its stiffness, where it stands, its speed.
#[derive(Clone, Copy, Default)]
struct Four {
    shape: [f32; 4],
    stiff: [f32; 4],
    at: [f32; 4],
    goes: [f32; 4],
}
/// Hard things press harder while they close than while they part, by this much per m/s: 0.08 to 0.32 for steel,
/// bronze and ivory (Hunt and Crossley 1975), here with oil and dirt between them.
const LOSS: f32 = 1.5 * 0.2;

/// What a contact point feels like from outside.
#[derive(Clone, Copy)]
pub struct Face<'a> {
    /// E / (1 - nu^2), Pa.
    pub stiff: f32,
    /// Pressure at which the surface gives way for good, Pa.
    pub hard: f32,
    /// Something narrower than this, m, has to tear so much fiber at its rim that the surface is harder for it.
    /// Zero but for wood, whose hardness is told by a ball 11 mm wide.
    pub fiber: f32,
    /// Radius of the spot that touches, m.
    pub round: f32,
    /// Height of the grit and the grain on it: until the surfaces are that close they meet at few spots only, m.
    pub rough: f32,
    /// Force that one of its grains bears before it breaks or slips, N, or zero where nothing crumbles.
    pub grain: f32,
    /// The thing behind it and the point of the thing.
    pub ring: Option<(&'a Thing, &'a [f32])>,
    /// Speed per newton, for energy that runs off into something wide and never comes back.
    pub drain: f32,
}

impl Face<'_> {
    pub fn of(m: &Mat, name: &str, round: f32) -> Face<'static> {
        // Wood is met across its grain.
        let e = if m.family == Family::Wood { m.e * 0.09 } else { m.e };
        let fiber = if m.family == Family::Wood { 1.5e-3 } else { 0.0 };
        let (hard, rough) = (hardness(name), roughness(name));
        let crumbles = matches!(m.family, Family::Stone | Family::Board) && hard < 1e9;
        let grain = if crumbles { grain_force(hard, rough, pitch(name)) } else { 0.0 };
        Face { stiff: e / (1.0 - m.nu * m.nu), hard, fiber, round, rough, grain, ring: None, drain: 0.0 }
    }
}

/// Indentation hardness at the speed of a knock, Pa: Brinell or Vickers values, for wood Janka's.
fn hardness(name: &str) -> f32 {
    match name {
        "steel" => 3.0e9,
        "brass" => 1.4e9,
        "aluminium" => 1.0e9,
        "copper" => 0.9e9,
        "lead" => 0.06e9,
        "tile" | "glass_tempered" | "glass_annealed" => 5.0e9,
        // Floor paste with sand in it: the grains stand proud and are pushed in or off.
        "concrete" => 0.45e9,
        "brick" => 0.15e9,
        "plaster" => 0.03e9,
        "drywall" => 0.012e9,
        "pine" => 0.03e9,
        "plywood" => 0.035e9,
        "cardboard" => 0.004e9,
        "polymer" | "shell" => 0.12e9,
        _ => 0.02e9,
    }
}

/// Force over time of one touch. `force` holds means over `step` seconds.
#[derive(Clone, Copy)]
pub struct Pulse {
    pub from: f32,
    pub step: f32,
    pub used: usize,
    pub force: [f32; STEPS],
}

impl Pulse {
    /// A push that swells and sinks over `len` seconds.
    pub fn smooth(len: f32, j: f32) -> Pulse {
        let mut force = [0.0; STEPS];
        for (i, f) in force.iter_mut().enumerate() {
            *f = j / len * (1.0 - (2.0 * PI * (i as f32 + 0.5) / STEPS as f32).cos());
        }
        Pulse { from: 0.0, step: len / STEPS as f32, used: STEPS, force }
    }
    pub fn scale(&mut self, by: f32) {
        self.force.iter_mut().for_each(|f| *f *= by);
    }
    /// Grains of the floor `f` that break or slip under a blow of `v` make its force uneven: each by a third of
    /// what it bears, and the more of them bear it the less it tells.
    pub fn grind(&mut self, f: &Face, v: f32, rng: &mut Rng) {
        let most = self.force.iter().fold(0.0, |a: f32, b| a.max(*b));
        let much = 0.35 * (f.grain / most.max(1e-9)).sqrt().min(1.0);
        let long = f.rough / v;
        let whole = self.impulse();
        let keep = (-self.step / long.max(1e-7)).exp();
        let fresh = (1.0 - keep * keep).sqrt();
        let mut x = rng.gauss();
        for f in &mut self.force[..self.used] {
            *f *= (much * x).exp();
            x = keep * x + fresh * rng.gauss();
        }
        self.scale(whole / self.impulse().max(1e-30));
    }
    pub fn length(&self) -> f32 {
        self.step * self.used as f32
    }
    pub fn impulse(&self) -> f32 {
        self.force[..self.used].iter().sum::<f32>() * self.step
    }
    /// Impulse given by the end of each step, from none on.
    pub fn sums(&self) -> [f32; STEPS + 1] {
        let mut out = [0.0; STEPS + 1];
        for i in 0..self.used {
            out[i + 1] = out[i] + self.force[i] * self.step;
        }
        out
    }
    /// Impulse given by `t` seconds after the touch began, from `sums`.
    pub fn given(&self, sums: &[f32; STEPS + 1], t: f32) -> f32 {
        let x = (t / self.step).clamp(0.0, self.used as f32);
        let i = (x as usize).min(self.used - 1);
        sums[i] + self.force[i] * self.step * (x - i as f32)
    }
    /// Force at `t` seconds after the touch began.
    pub fn at(&self, t: f32) -> f32 {
        let x = t / self.step - 0.5;
        if x <= -1.0 || x >= self.used as f32 {
            return 0.0;
        }
        let i = (x + 1.0) as usize;
        let a = if i == 0 { 0.0 } else { self.force[i - 1] };
        let b = if i < self.used { self.force[i] } else { 0.0 };
        a + (b - a) * (x + 1.0 - i as f32)
    }
    /// Size of the pulse's spectrum at `f` against that of a tap with no length, times the impulse.
    pub fn reach(&self, f: f32) -> f32 {
        let (s, c) = (2.0 * PI * f * self.step).sin_cos();
        let (mut re, mut im, mut a, mut b) = (0.0f32, 0.0f32, 1.0f32, 0.0f32);
        for x in &self.force[..self.used] {
            re += x * a;
            im += x * b;
            (a, b) = (a * c - b * s, a * s + b * c);
        }
        let droop = PI * f * self.step;
        (re * re + im * im).sqrt() * self.step * (droop.sin() / droop.max(1e-6)).abs()
    }
}

/// Peak to valley over a millimetre or two, dust and loose grit included, m. Troweled concrete that has been
/// shot over for years, glazed tile, sawn wood; metal parts as machined or drawn.
fn roughness(name: &str) -> f32 {
    match name {
        "concrete" | "brick" => 60e-6,
        "plaster" | "drywall" => 60e-6,
        "pine" | "plywood" => 40e-6,
        "cardboard" => 20e-6,
        "tile" => 15e-6,
        // Mouth and rim of a case: burrs, crimp marks and dents.
        "brass" => 25e-6,
        "glass_tempered" | "glass_annealed" => 1e-6,
        _ => 3e-6,
    }
}

/// How far apart the bumps of a surface stand, m: sand in concrete, rings in sawn wood, waves in rolled or glazed things.
fn pitch(name: &str) -> f32 {
    match name {
        "concrete" | "brick" | "plaster" | "drywall" => 1.0e-3,
        "pine" | "plywood" => 1.5e-3,
        "tile" | "glass_tempered" | "glass_annealed" => 4.0e-3,
        _ => 0.5e-3,
    }
}

/// Force that sinks one grain of a rough floor as deep as it is high, N: a cap of a ball half a pitch wide.
fn grain_force(hard: f32, high: f32, apart: f32) -> f32 {
    PI * hard * high * apart
}

/// Knocks that sliding or rolling over a rough thing is made of.
#[derive(Clone, Copy)]
pub struct Scrape {
    /// Knocks per second, and the impulse of one, N s.
    pub rate: f32,
    pub j: f32,
    /// How long each lasts, and how long it takes to come on, s.
    pub len: [f32; 2],
    /// How fast the thing comes down on the next bump, m/s, or nothing where it is pressed on too many to leave them.
    pub hop: Option<f32>,
}

/// A thing of `mass` pressed on by `force` that goes at `speed` over another. A light one is thrown up by each bump it
/// meets and lands on another: `recorded` cases roll with a knock every 3 to 9 ms (`/tmp/ref/action/facts.md`), which is how
/// long their weight takes to bring them back. A heavy one stands on many grains at once, each sunk into the softer side.
/// `round` is the radius it rolls on or that of the edge that slides.
pub fn scrape(a: (&Face, &str), b: (&Face, &str), round: f32, mass: f32, force: f32, speed: f32) -> Scrape {
    let high = a.0.rough + b.0.rough;
    let apart = if a.0.rough > b.0.rough { pitch(a.1) } else { pitch(b.1) };
    let slope = (2.0 * high / round).sqrt().min(0.3);
    // Half of a bump is met on the way down or aside.
    let up = 0.5 * slope * speed;
    let aloft = 2.0 * up * mass / force;
    let hops = 1.0 / aloft.max(apart / speed);
    let grain = grain_force(a.0.hard.min(b.0.hard), high, apart);
    let grains = force / grain * speed / apart;
    if grains > hops {
        // Under a steady load the furrow of a grain is a third deeper here and shallower there, and its tip is a tenth
        // as wide as the way to the next.
        Scrape { rate: grains, j: 0.3 * force / grains, len: [apart / speed, 0.1 * apart / speed], hop: None }
    } else {
        Scrape { rate: hops, j: force * aloft, len: [1e-4; 2], hop: Some(up.max(1e-3)) }
    }
}

/// A blow at closing speed `v` between faces whose bodies, taken as rigid, change speed by `give` per
/// newton second. Returns the touches in order; more than one when the thing rattles against the surface.
pub fn blow(a: Face, b: Face, give: f32, v: f32) -> Vec<Pulse> {
    let stiff = 1.0 / (1.0 / a.stiff + 1.0 / b.stiff);
    let round = 1.0 / (1.0 / a.round + 1.0 / b.round);
    let hard = [a, b].map(|f| f.hard * (1.0 + f.fiber / round));
    let hard = hard[0].min(hard[1]);
    let k = 4.0 / 3.0 * stiff * round.sqrt();
    // Depth and force at which the softer side starts to sink.
    let soft_at = (PI * hard / (2.0 * stiff)).powi(2) * round;
    let soft_force = k * soft_at * soft_at.sqrt();
    let sink = PI * hard * round;

    // Rigid bodies without loss set the scale of time; whichever law is softer at this speed rules.
    let hertz = 2.87 * (stiff * stiff * give * give * round * v).powf(-0.2);
    let punch = 0.6 * PI / (give * sink).sqrt();
    let scale = if v * v / give > 2.0 * soft_force * soft_at { hertz.max(punch) } else { hertz };

    let rough = a.rough + b.rough;
    // One less an exponential, to one part in a hundred.
    let filled = |deep: f32| {
        let x = deep / rough;
        let y = x * (1.0 + x * (0.5 + x * (1.0 / 6.0 + x / 24.0)));
        y / (1.0 + y)
    };

    let mut modes = [Four::default(); MOST / 4];
    let mut n = 0;
    let mut local = give;
    for (t, shape) in a.ring.iter().chain(b.ring.iter()) {
        let room = (MOST - n) / if n == 0 && b.ring.is_some() { 2 } else { 1 };
        for (m, s) in t.modes.iter().zip(shape.iter()).take(room) {
            if m.hz * scale > REACH {
                break;
            }
            (modes[n / 4].shape[n % 4], modes[n / 4].stiff[n % 4]) = (*s, (2.0 * PI * m.hz).powi(2));
            local += s * s;
            n += 1;
        }
    }
    let modes = &mut modes[..n.div_ceil(4)];
    let fastest = modes.iter().flat_map(|m| m.stiff).fold(0.0, f32::max).sqrt();
    let deepest = v * scale * 0.4;
    let tight = (local * 1.5 * k * deepest.min(4.0 * soft_at).sqrt()).sqrt();
    let h = (scale / 60.0).min(0.5 / fastest.max(1.0)).min(0.35 / tight);
    let drain = a.drain + b.drain;

    let mut out: Vec<Pulse> = Vec::with_capacity(2);
    let mut trace = [0.0f32; 160];
    let (mut len, mut began) = (0usize, 0.0f32);
    let (mut x, mut u, mut t) = (0.0f32, v, 0.0f32);
    let (mut most, mut most_force) = (0.0f32, 0.0f32);
    let (mut each, mut steps) = (1, 0u32);
    let limit = (24.0 * scale).min(3e-3).max(3.0 * scale);
    while t < limit && out.len() < 4 {
        let mut gave = [0.0f32; 4];
        for m in modes.iter() {
            for k in 0..4 {
                gave[k] += m.shape[k] * m.at[k];
            }
        }
        let deep = x - gave.iter().sum::<f32>();
        let f = if deep <= 0.0 {
            0.0
        } else if deep >= most {
            most = deep;
            most_force = filled(deep) * if deep < soft_at { k * deep * deep.sqrt() } else { soft_force + sink * (deep - soft_at) };
            most_force
        } else if most <= soft_at {
            filled(deep) * k * deep * deep.sqrt()
        } else {
            // The dent is rounder than the surface was, and part of it stays. Grains let go one after another.
            let springs = (most * (most_force / (k * most * most.sqrt())) + 0.3 * rough).min(most);
            let left = ((deep - most + springs) / springs).max(0.0);
            most_force * left * left.sqrt()
        };
        let mut gives = [0.0f32; 4];
        if f > 0.0 {
            for m in modes.iter() {
                for k in 0..4 {
                    gives[k] += m.shape[k] * m.goes[k];
                }
            }
        }
        let closing = u - gives.iter().sum::<f32>();
        let f = f * (1.0 + LOSS * closing).clamp(0.0, 3.0);
        steps += 1;
        if f > 0.0 {
            if len == 0 {
                began = t;
                each = 1;
            }
            if len / each >= trace.len() {
                for i in 0..trace.len() / 2 {
                    trace[i] = 0.5 * (trace[2 * i] + trace[2 * i + 1]);
                }
                let half = trace.len() / 2;
                trace[half..].fill(0.0);
                each *= 2;
            }
            trace[len / each] += f / each as f32;
            len += 1;
        } else if len > 0 {
            out.push(pack(&mut trace, len, each, h, began));
            len = 0;
        }
        u -= f * give * h;
        x += (u - f * drain) * h;
        for m in modes.iter_mut() {
            for k in 0..4 {
                m.goes[k] += (f * m.shape[k] - m.stiff[k] * m.at[k]) * h;
                m.at[k] += m.goes[k] * h;
            }
        }
        t += h;
        if f == 0.0 && u < 0.0 && steps % 4 == 0 {
            // Gone for good once no swing of its surface can bring it back.
            let swing: f32 = modes.iter().flat_map(|m| [0, 1, 2, 3].map(|k| m.shape[k].abs() * (m.at[k] * m.at[k] + m.goes[k] * m.goes[k] / m.stiff[k].max(1.0)).sqrt())).sum();
            if x + swing < 0.0 {
                break;
            }
        }
    }
    if len > 0 {
        out.push(pack(&mut trace, len, each, h, began));
    }
    // A touch that carries next to nothing is no sound, only work.
    let all: f32 = out.iter().map(Pulse::impulse).sum();
    out.retain(|p| p.impulse() > 0.004 * all);
    out
}

fn pack(trace: &mut [f32], len: usize, each: usize, h: f32, from: f32) -> Pulse {
    let cells = len.div_ceil(each);
    let used = cells.min(STEPS);
    let total = len as f32 * h;
    let mut p = Pulse { from, step: total / used as f32, used, force: [0.0; STEPS] };
    // Each cell of the trace is shared out over the steps it covers, so the impulse is kept.
    let ratio = used as f32 * each as f32 / len as f32;
    for (i, x) in trace[..cells].iter().enumerate() {
        let (a, b) = (i as f32 * ratio, ((i + 1) as f32 * ratio).min(used as f32));
        let mut j = a as usize;
        while (j as f32) < b && j < used {
            p.force[j] += x * (b.min((j + 1) as f32) - a.max(j as f32));
            j += 1;
        }
    }
    trace.fill(0.0);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::things::named;

    fn plain(stiff: f32, hard: f32, round: f32) -> Face<'static> {
        Face { stiff, hard, fiber: 0.0, round, rough: 1e-9, grain: 0.0, ring: None, drain: 0.0 }
    }

    #[test]
    fn a_steel_ball_on_steel_bounces_as_hertz_says() {
        let steel = 2.2e11;
        let (m, r, v) = (0.0327f32, 0.01, 0.2);
        let p = blow(plain(steel, 1e12, r), plain(steel, 1e12, 1e3), 1.0 / m, v);
        assert_eq!(p.len(), 1);
        let t = 2.87 * (m * m / (r * (steel / 2.0).powi(2) * v)).powf(0.2);
        assert!((p[0].length() / t - 1.0).abs() < 0.03, "{} against {t}", p[0].length());
        assert!((p[0].impulse() / (2.0 * m * v) - 1.0).abs() < 0.02, "{}", p[0].impulse());
        assert!((p[0].reach(10.0) / p[0].impulse() - 1.0).abs() < 0.01);
        assert!(p[0].reach(3.0 / t) < 0.05 * p[0].impulse());
    }

    #[test]
    fn what_gives_way_is_struck_longer_and_bounces_less() {
        let hit = |hard: f32| blow(plain(1e11, hard, 1e-3), plain(3e10, hard, 1e3), 250.0, 3.0)[0];
        let (hard, soft) = (hit(1e12), hit(0.1e9));
        assert!(soft.length() > 1.5 * hard.length(), "{} {}", soft.length(), hard.length());
        assert!(soft.impulse() < 0.8 * hard.impulse());
    }

    #[test]
    fn a_shell_gives_at_its_mouth() {
        let t = named("case9").unwrap();
        let hit = |along: f32| {
            let p = t.near(along).unwrap();
            blow(Face { ring: Some((t, &p.shape)), ..plain(1.2e11, 1.4e9, 0.3e-3) }, plain(3.1e10, 0.45e9, 1.0), 250.0, 3.0)
        };
        for along in [1.0, 0.0, -0.4] {
            let p = hit(along);
            assert!(!p.is_empty());
            for q in &p {
                assert!(q.length() > 1e-6 && q.length() < 1e-3 && q.impulse().is_finite());
            }
        }
    }
}
