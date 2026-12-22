//! What stands about: edges, frames, people, benches, the gun itself. None of it mirrors, but each
//! return of a wall gives some of itself to them and comes with a short ragged train behind it, and the
//! straight sound lights them all up before the first wall answers.

use crate::dsp::*;
use crate::field::{read, store, Bands};
use crate::space::{Ears, Mixer};

/// Trains of their own: two for what has met one wall, two for what has met more, one for the straight sound.
pub const SORTS: usize = 5;
pub const STRAIGHT: usize = SORTS - 1;
const TAPS: usize = 16;
const RING: usize = 1 << 13;
const STRIPS: usize = SORTS * 8;
/// How long loose things go on answering, s, and the distance in metres for which their fading is drawn.
const LAST: f64 = 0.016;
const AWAY: f64 = 2.0;

/// What comes in one sort of way, by ear and band.
pub struct Bus {
    pub mix: [Mixer; 2],
    pub x: Ears,
}

impl Bus {
    pub fn new() -> Self {
        Bus { mix: [Mixer::new(), Mixer::new()], x: [[[0.0; MAX_BLOCK]; 4]; 2] }
    }
}

pub struct Haze {
    rings: Vec<Vec<f32>>,
    taps: Vec<[(f64, f32); TAPS]>,
    shrink: f64,
    quiet: [usize; SORTS],
}

/// Fading of what loose things return at `u` metres past the straight way of `r` metres (one bounce, evenly strewn).
fn strewn(r: f64, u: f64) -> f64 {
    ((2.0 * r + u) / u).ln() / (r + u)
}

/// Power that loose things return within `LAST`, against the straight sound, for a share of one knocked off per metre.
pub fn strewn_power(r: f32) -> f32 {
    let (r, a, b) = (r as f64, 0.1f64, LAST * crate::room::C as f64);
    let n = 12;
    let step = (b / a).ln() / n as f64;
    (r * (0..n).map(|i| a * ((i as f64 + 0.5) * step).exp()).map(|u| strewn(r, u) * u * step).sum::<f64>()) as f32
}

/// How far each sort of way goes among loose things, m, before what they knock off is lost to it.
pub const AMONG: [f32; SORTS] = [4.5, 4.5, 9.0, 9.0, 0.0];

/// Share of a mirrored sound that comes late and ragged, at frequency `f`: from the edges and frames of
/// what it met, and what the loose things knocked off, `thicket` nepers of pressure a metre.
fn blur(sort: usize, f: f32, thicket: f32) -> f32 {
    let edges = if sort < 2 { 0.4 * f / (f + 900.0) } else { 0.6 * f / (f + 700.0) };
    1.0 - (1.0 - edges) * (-2.0 * thicket * AMONG[sort]).exp()
}

impl Haze {
    pub fn new() -> Self {
        let mut rng = Rng::new(0x4a2e);
        let mut taps = Vec::with_capacity(STRIPS);
        for s in 0..STRIPS {
            let mut t = [(0.0, 0.0); TAPS];
            for (i, t) in t.iter_mut().enumerate() {
                let u = (i as f64 + rng.uni() as f64) / TAPS as f64;
                let power;
                if s / 8 == STRAIGHT {
                    let far = 0.1 * (LAST * crate::room::C as f64 / 0.1).powf(u);
                    // Evenly strewn in the logarithm, so each stands for a stretch as long as its delay.
                    t.0 = far / crate::room::C as f64;
                    power = strewn(AWAY, far) * far;
                } else {
                    let last = if s / 8 < 2 { 0.0035 } else { 0.009 };
                    t.0 = 0.000_12 + last * u.powf(1.6);
                    power = (-3.0 * u.powf(1.6)).exp() * u.powf(0.6);
                }
                t.1 = power.sqrt() as f32 * if rng.uni() < 0.5 { -1.0 } else { 1.0 };
            }
            let whole = t.iter().map(|t| t.1 * t.1).sum::<f32>().sqrt();
            t.iter_mut().for_each(|t| t.1 /= whole);
            taps.push(t);
        }
        Haze { rings: (0..STRIPS).map(|_| vec![0.0; RING + crate::space::GUARD]).collect(), taps, shrink: 1.0, quiet: [RING; SORTS] }
    }

    pub fn clear(&mut self) {
        self.rings.iter_mut().for_each(|r| r.fill(0.0));
        self.quiet = [RING; SORTS];
    }

    /// Adds what came by every sort of way at both ears, blurred. `open` air has nothing standing about.
    pub fn run(&mut self, b: &Block, map: &TimeMap, w: &Bands, open: bool, buses: &mut [Bus; SORTS], out: &mut Ears) {
        let n = b.n;
        // Slowed far enough, the trains would outgrow their rings.
        let was = std::mem::replace(&mut self.shrink, ((RING - 4 * MAX_BLOCK) as f64 * b.dt / LAST).min(1.0));
        let steady = was == self.shrink && map.span(b, LAST * was).whole;
        for (sort, bus) in buses.iter_mut().enumerate() {
            bus.mix.iter_mut().zip(&mut bus.x).for_each(|(m, x)| m.flush(n, x));
            let loud = bus.x.iter().flatten().any(|x| x[..n].iter().any(|x| x.abs() > 1e-8));
            self.quiet[sort] = if loud { 0 } else { self.quiet[sort] + n };
            if self.quiet[sort] >= RING + MAX_BLOCK {
                continue;
            }
            for (k, x) in bus.x.iter().flatten().enumerate() {
                let (s, f) = (8 * sort + k, w.f[k % 4]);
                store(&mut self.rings[s], RING, map.w as usize, &x[..n]);
                let o = &mut out[k / 4][k % 4][..n];
                let share = if sort == STRAIGHT { 1.0 } else if open { 0.0 } else { blur(sort, f, w.thicket[k % 4]) };
                if share < 1.0 {
                    let g = (1.0 - share).sqrt();
                    o.iter_mut().zip(x).for_each(|(o, x)| *o += x * g);
                }
                if open {
                    continue;
                }
                // A train squeezed together in slow motion would rattle, so it steps back.
                let (ring, g) = (&self.rings[s], (share * self.shrink.sqrt() as f32).sqrt());
                if steady {
                    // Whole frames, four at a time: this is most of what the trains cost.
                    for four in self.taps[s].chunks_exact(4) {
                        let part = |k: usize| {
                            let i = (map.w as usize).wrapping_sub((four[k].0 * was / b.dt).round() as usize) & (RING - 1);
                            &ring[i..i + n]
                        };
                        let (p, q, u, v) = (part(0), part(1), part(2), part(3));
                        let [gp, gq, gu, gv] = [0, 1, 2, 3].map(|k| four[k].1 * g);
                        for (i, o) in o.iter_mut().enumerate() {
                            *o += p[i] * gp + q[i] * gq + u[i] * gu + v[i] * gv;
                        }
                    }
                    continue;
                }
                let mut y = [0.0f32; MAX_BLOCK];
                for (t, g1) in &self.taps[s] {
                    read(ring, RING, b, map, (t * was, t * self.shrink), &mut y[..n]);
                    o.iter_mut().zip(&y).for_each(|(o, y)| *o += y * g1 * g);
                }
            }
        }
    }
}
