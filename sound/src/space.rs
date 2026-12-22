//! Where sound goes from its source: straight to two ears, off walls and boards as from a mirror,
//! and into the room (`field.rs`).
//!
//! Each emitter writes its dry signal to a ring. A path is a pair of reads (one per ear) that
//! glide with whoever moves, with a gain per band; the bands are split once, where all paths meet.
//! Bands are fixed in heard frequency, so at 1/100 speed the same four bands sit a hundred times
//! higher in simulated frequency and pick up the absorption that applies there. The head stays at
//! normal speed: interaural delays are counted in heard frames.

use crate::beam::{all_round, beam, round_over, LOBES};
use crate::dsp::*;
use crate::field::{store, Field, NODES};
use crate::haze::{strewn_power, Bus, AMONG, SORTS, STRAIGHT};
use crate::materials::Materials;
use crate::room::*;

mod outside;
pub use outside::Outside;

const EDGES: [f32; 3] = [350.0, 1400.0, 5600.0];
pub const CENTRES: [f32; 4] = [170.0, 700.0, 2800.0, 10_000.0];
const RING: usize = 1 << 17;
/// Longest a sound stays in the ring, in simulated seconds.
pub const REACH: f64 = 0.4;
/// Frames that paths hold a steady course before they look again at who is where.
pub const RAMP: usize = 512;
/// Frames past the end of a ring that repeat its start.
pub const GUARD: usize = MAX_BLOCK + 24;
/// What a voice that knows no direction sends into each lobe, per band: Fansler's direction law at
/// 30, 90 and 150 degrees, bent harder for high bands.
const PLAIN: [[f32; 4]; LOBES] = [[1.39, 2.02, 2.80, 3.54], [1.0; 4], [0.72, 0.49, 0.36, 0.28]];
/// The gun an emitter stands for: which way the bore points, and 0 pistol, 1 carbine, 2 shotgun.
#[derive(Clone, Copy)]
pub struct Bore {
    pub dir: V3,
    pub gun: usize,
}

const HEAD: f32 = 0.0875;

#[derive(Clone, Copy)]
pub struct Listener {
    pub pos: V3,
    pub fwd: V3,
    pub right: V3,
    pub up: V3,
    /// A bare microphone in place of a head.
    pub mic: bool,
}

impl Listener {
    pub fn new(pos: V3, fwd: V3, up: V3) -> Self {
        let fwd = unit(fwd, [1.0, 0.0, 0.0]);
        let right = unit(cross(fwd, up), [0.0, 0.0, 1.0]);
        Listener { pos, fwd, right, up: cross(right, fwd), mic: false }
    }
    /// True when nobody walks or turns from here to there between two reports.
    pub fn jumps_to(&self, o: &Listener) -> bool {
        len(sub(self.pos, o.pos)) > 0.6 || dot(self.fwd, o.fwd) < 0.3
    }
    /// Part of the way to another pose.
    pub fn toward(&self, o: &Listener, k: f32) -> Listener {
        let go = |a: V3, b: V3| add(a, mul(sub(b, a), k));
        Listener { mic: o.mic, ..Listener::new(go(self.pos, o.pos), go(self.fwd, o.fwd), go(self.up, o.up)) }
    }
}

/// Head shadow of a rigid sphere (Brown and Duda) plus a coarse outer-ear cue.
fn head(l: &Listener, d: V3) -> ([f32; 2], [[f32; 4]; 2]) {
    let side = dot(d, l.right).clamp(-1.0, 1.0);
    let front = dot(d, l.fwd);
    let el = dot(d, l.up).clamp(-1.0, 1.0);
    let mut lag = [0.0; 2];
    let mut gain = [[1.0; 4]; 2];
    if l.mic {
        return (lag, gain);
    }
    for e in 0..2 {
        let c = if e == 0 { -side } else { side };
        let th = c.acos();
        lag[e] = HEAD / C * if c > 0.0 { 1.0 - c } else { 1.0 + th - std::f32::consts::FRAC_PI_2 };
        let alpha = 1.05 + 0.95 * (th * 1.2).cos();
        for b in 0..4 {
            let w = CENTRES[b] / 624.0 * 0.5;
            gain[e][b] = ((1.0 + (alpha * w).powi(2)) / (1.0 + w * w)).sqrt();
        }
        let rear = (-front).max(0.0);
        gain[e][2] *= 1.0 - 0.13 * rear;
        gain[e][3] *= (1.0 - 0.40 * rear) * (1.0 + 0.16 * el);
    }
    (lag, gain)
}

/// All that paths and patches need to know at this moment.
pub struct Now<'a> {
    pub room: &'a Room,
    pub mats: &'a Materials,
    pub me: Listener,
    pub scale: f32,
    pub sr: f32,
    pub panes: u32,
    /// The listener is somewhere else all at once: go there without gliding.
    pub snap: bool,
}

impl Now<'_> {
    fn dt(&self) -> f64 {
        (self.scale / self.sr) as f64
    }
    /// Most that a delay may change, in seconds per second. Slowed down, a camera that walks goes
    /// a hundred times faster than anything in the scene, and must not bend its pitch.
    fn bend(&self) -> f64 {
        0.06 * self.scale.powf(0.4) as f64
    }
}

/// Two ears, four bands, one block.
pub type Ears = [[[f32; MAX_BLOCK]; 4]; 2];

/// Splits four band signals as they are added up: each edge is crossed twice by a one-pole, which
/// sums to exactly the input where all bands are alike.
#[derive(Clone, Copy, Default)]
pub struct Split([[f32; 3]; 2]);

impl Split {
    pub fn join(&mut self, x: &[[f32; MAX_BLOCK]; 4], k: &[f32; 3], out: &mut [f32]) {
        let [mut p, mut q] = self.0;
        for (i, o) in out.iter_mut().enumerate() {
            let mut y = x[3][i];
            for j in 0..3 {
                p[j] += k[j] * (x[j][i] - x[j + 1][i] - p[j]);
                q[j] += k[j] * (p[j] - q[j]);
                y += q[j];
            }
            *o += y;
        }
        p.iter_mut().chain(&mut q).filter(|z| z.abs() < 1e-15).for_each(|z| *z = 0.0);
        self.0 = [p, q];
    }
}

/// A way from a signal to both ears, gliding between looks at the scene.
#[derive(Clone, Copy, Default)]
pub struct Path {
    /// Delay in simulated seconds, its change per frame.
    d: f64,
    dd: f64,
    /// Extra frames to each ear.
    lag: [f32; 2],
    dlag: [f32; 2],
    g: [[f32; 4]; 2],
    dg: [[f32; 4]; 2],
    /// Frames by which each ear hears a wide thing later than a point in its middle.
    pub wide: [f32; 2],
}

impl Path {
    /// Heads for a delay, a direction and a gain at each ear, to be there after one ramp.
    pub fn aim(&mut self, s: &Now, d: f64, dir: V3, g: [[f32; 4]; 2], snap: bool) {
        let (lag, shade) = head(&s.me, dir);
        let most = s.bend() * s.dt() * RAMP as f64;
        let to = if snap { d } else { self.d + (d - self.d).clamp(-most, most) };
        let per = 1.0 / RAMP as f32;
        let goal = [0, 1].map(|e| [0, 1, 2, 3].map(|b| g[e][b] * shade[e][b]));
        let lag = [0, 1].map(|e| lag[e] * s.sr + self.wide[e]);
        if snap {
            *self = Path { d: to, dd: 0.0, lag, dlag: [0.0; 2], g: goal, dg: [[0.0; 4]; 2], wide: self.wide };
            return;
        }
        self.dd = (to - self.d) / RAMP as f64;
        for e in 0..2 {
            self.dlag[e] = (lag[e] - self.lag[e]) * per;
            for b in 0..4 {
                self.dg[e][b] = (goal[e][b] - self.g[e][b]) * per;
            }
        }
    }
    /// Reads the middle of a wide thing, before `hear` moves on.
    pub fn centre(&self, ring: &Ring, b: &Block, map: &TimeMap, out: &mut [f32]) {
        let (n, size) = (b.n as f64, ring.size());
        let (p, q) = (map.index(b.t - self.d), map.index(b.end() - self.d - self.dd * n));
        if map.w as f64 - p > (size - 4 * MAX_BLOCK) as f64 {
            return;
        }
        let mut x = [0.0; MAX_BLOCK];
        glide(&ring.x, size, p.min(map.w as f64 - 3.0), (q - p) / n, &mut x[..b.n]);
        let (g, dg) = (0.5 * (self.g[0][0] + self.g[1][0]), 0.5 * (self.dg[0][0] + self.dg[1][0]));
        out.iter_mut().zip(&x).zip(&COUNT).for_each(|((o, x), t)| *o += x * (g + dg * t));
    }
    fn silent(&self) -> bool {
        self.g.iter().flatten().all(|g| g.abs() < 1e-7)
    }
    /// Reads a block for each ear into the mixers and moves on. Says whether there was anything to read.
    pub fn hear(&mut self, ring: &Ring, b: &Block, map: &TimeMap, to: &mut [Mixer; 2], ears: &mut Ears) -> bool {
        let (n, size) = (b.n as f64, ring.size());
        let (p, q) = (map.index(b.t - self.d), map.index(b.end() - self.d - self.dd * n));
        self.d += self.dd * n;
        let mute = map.w as f64 - p > (size - 4 * MAX_BLOCK) as f64 || ring.silent(p - 64.0, q);
        for e in 0..2 {
            let from = self.lag[e];
            self.lag[e] += self.dlag[e] * b.n as f32;
            let g = self.g[e];
            for k in 0..4 {
                self.g[e][k] += self.dg[e][k] * b.n as f32;
            }
            if !mute {
                let (p, q) = (p - from as f64, q - self.lag[e] as f64);
                let x = to[e].next(b.n, g, self.dg[e], &mut ears[e]);
                glide(&ring.x, size, p.min(map.w as f64 - 3.0), (q - p) / n, &mut x[..b.n]);
            }
        }
        !mute
    }
}

/// Collects reads and adds them four at a time, which spares most of the loads and stores.
pub struct Mixer {
    x: [[f32; MAX_BLOCK]; 4],
    g: [[f32; 4]; 4],
    dg: [[f32; 4]; 4],
    held: usize,
}

impl Mixer {
    pub fn new() -> Self {
        Mixer { x: [[0.0; MAX_BLOCK]; 4], g: [[0.0; 4]; 4], dg: [[0.0; 4]; 4], held: 0 }
    }
    fn next(&mut self, n: usize, g: [f32; 4], dg: [f32; 4], out: &mut [[f32; MAX_BLOCK]; 4]) -> &mut [f32; MAX_BLOCK] {
        if self.held == 4 {
            self.flush(n, out);
        }
        let i = self.held;
        self.held += 1;
        (self.g[i], self.dg[i]) = (g, dg);
        &mut self.x[i]
    }
    pub fn flush(&mut self, n: usize, out: &mut [[f32; MAX_BLOCK]; 4]) {
        for j in self.held..4 {
            (self.g[j], self.dg[j]) = ([0.0; 4], [0.0; 4]);
        }
        if self.held == 0 {
            return;
        }
        self.held = 0;
        let still = self.dg.iter().flatten().all(|d| *d == 0.0);
        let [x, y, z, w] = &self.x;
        for (k, o) in out.iter_mut().enumerate() {
            let g = [0, 1, 2, 3].map(|j| self.g[j][k]);
            let d = [0, 1, 2, 3].map(|j| self.dg[j][k]);
            if still {
                for i in 0..n {
                    o[i] += x[i] * g[0] + y[i] * g[1] + z[i] * g[2] + w[i] * g[3];
                }
            } else {
                for i in 0..n {
                    let t = COUNT[i];
                    o[i] += x[i] * (g[0] + d[0] * t) + y[i] * (g[1] + d[1] * t) + z[i] * (g[2] + d[2] * t) + w[i] * (g[3] + d[3] * t);
                }
            }
        }
    }
}

const COUNT: [f32; MAX_BLOCK] = {
    let mut a = [0.0; MAX_BLOCK];
    let mut i = 0;
    while i < MAX_BLOCK {
        a[i] = i as f32;
        i += 1;
    }
    a
};

/// Weights of four neighbours for a point `f` past the second (Lagrange).
#[inline(always)]
fn cubic(f: f32) -> [f32; 4] {
    let (a, b, c) = (f + 1.0, f - 1.0, f - 2.0);
    [-f * b * c / 6.0, 0.5 * a * b * c, -0.5 * a * f * c, a * f * b / 6.0]
}

/// What was sent, with a note of where there is anything to hear at all.
pub struct Ring {
    pub x: Vec<f32>,
    loud: Vec<bool>,
}

impl Ring {
    const PART: usize = 256;

    pub fn new(size: usize) -> Self {
        Ring { x: vec![0.0; size + GUARD], loud: vec![false; size / Self::PART] }
    }
    pub fn size(&self) -> usize {
        self.x.len() - GUARD
    }
    pub fn clear(&mut self) {
        self.x.fill(0.0);
        self.loud.fill(false);
    }
    pub fn write(&mut self, at: usize, x: &[f32]) {
        let size = self.size();
        let any = x.iter().fold(0.0f32, |a, x| a.max(x.abs())) > 1e-6;
        store(&mut self.x, size, at, x);
        for k in at / Self::PART..=(at + x.len() - 1) / Self::PART {
            let part = &mut self.loud[k % (size / Self::PART)];
            *part = any || (*part && k * Self::PART < at);
        }
    }
    pub fn silent(&self, p: f64, q: f64) -> bool {
        let (from, to) = ((p.min(q) as usize - 16) / Self::PART, (p.max(q) as usize + 16) / Self::PART);
        (from..=to).all(|k| !self.loud[k % self.loud.len()])
    }
}

/// Reads a ring from position `p` on, `step` frames per frame.
pub fn glide(ring: &[f32], size: usize, p: f64, step: f64, out: &mut [f32]) {
    const HOP: usize = 16;
    if (step - 1.0).abs() > 0.03 {
        for (i, o) in out.iter_mut().enumerate() {
            *o = read_frac(ring, size - 1, p + step * i as f64, step);
        }
        return;
    }
    // The weights go along straight lines between points at most a seventh of a frame apart.
    let slip = (step - 1.0).abs();
    if slip < 0.0011 {
        weigh::<128>(ring, size, p, step, out);
    } else if slip < 0.0045 {
        weigh::<32>(ring, size, p, step, out);
    } else {
        weigh::<HOP>(ring, size, p, step, out);
    }
}

#[inline(always)]
fn weigh<const HOP: usize>(ring: &[f32], size: usize, p: f64, step: f64, out: &mut [f32]) {
    for (j, o) in out.chunks_mut(HOP).enumerate() {
        let n = o.len();
        let from = p + step * (j * HOP) as f64;
        let slip = (step - 1.0) * HOP as f64;
        let base = (from + 0.5 * slip).floor();
        let f = (from - base) as f32;
        let (c, e) = (cubic(f), cubic(f + slip as f32));
        let d = [0, 1, 2, 3].map(|k| (e[k] - c[k]) * (1.0 / HOP as f32));
        let at = (base as usize).wrapping_sub(1) & (size - 1);
        let x = &ring[at..at + n + 3];
        let (w, x, y, z) = (&x[..n], &x[1..n + 1], &x[2..n + 2], &x[3..n + 3]);
        for i in 0..n {
            let t = COUNT[i];
            o[i] = w[i] * (c[0] + d[0] * t) + x[i] * (c[1] + d[1] * t) + y[i] * (c[2] + d[2] * t) + z[i] * (c[3] + d[3] * t);
        }
    }
}

/// Where an image stands.
#[derive(Clone, Copy, PartialEq)]
enum Via {
    /// Mirrored so many times in each pair of walls; none at all is the source itself.
    Walls([i8; 3]),
    /// Mirrored in a standing board or pane.
    Board(usize),
}

impl Via {
    /// Which train of scattered sound it draws behind it.
    fn sort(&self) -> usize {
        match self {
            Via::Board(i) => i % 2,
            Via::Walls(n) => {
                let order: i32 = n.iter().map(|k| k.abs() as i32).sum();
                let odd = (n[0] as i32 + 2 * n[1] as i32 + 3 * n[2] as i32).rem_euclid(2) as usize;
                if order == 1 { (n[1] == 0) as usize } else { 2 + odd }
            }
        }
    }
}

/// A bullet faster than sound. Its shock leaves the whole line at one angle, so that every place, and
/// every wall, hears it from its own point of the flight.
#[derive(Clone, Copy)]
pub struct Track {
    pub from: V3,
    pub dir: V3,
    pub v: f32,
    pub len: f32,
    /// Length of the wave one metre off the line, s. That is where its signal is given.
    pub wave: f32,
}

/// How a sound gets to a place: the point it leaves, how far, when it is there, how strong before walls and air.
#[derive(Clone, Copy)]
struct Way {
    from: V3,
    r: f32,
    d: f32,
    g: [f32; 4],
}

impl Track {
    fn way(&self, to: V3, f: &[f32; 4]) -> Way {
        let m = self.v / C;
        let to_it = sub(to, self.from);
        let along = dot(to_it, self.dir);
        let off = len(sub(to_it, mul(self.dir, along)));
        let s = along - off / (m * m - 1.0).sqrt();
        // The wave does not end at a knife's edge where the flight begins and ends.
        let within = |x: f32| (0.5 + x / 0.3).clamp(0.0, 1.0);
        let on = within(s) * within(self.len - s);
        let from = add(self.from, mul(self.dir, s.clamp(0.0, self.len)));
        let r = len(sub(to, from)).max(0.12);
        // Whitham: the peak falls with the power -3/4 of the distance, and the wave grows with the
        // power 1/4. So tones longer than the wave lose only a quarter.
        let g = f.map(|f| {
            let x = (f * self.wave / 0.6).powi(2);
            on * off.max(0.3).powf(-0.25 - 0.5 * x / (1.0 + x))
        });
        Way { from, r, d: s.clamp(0.0, self.len) / self.v + r / C, g }
    }
    fn nearest(&self, p: V3) -> f32 {
        let s = dot(sub(p, self.from), self.dir).clamp(0.0, self.len);
        len(sub(p, add(self.from, mul(self.dir, s))))
    }
}

struct Image {
    via: Via,
    lobe: usize,
    /// Gain per band of all that it met on the way, but distance and air.
    loss: [f32; 4],
    path: Path,
    fresh: bool,
    leaving: bool,
}

/// What an emitter gives to a patch or to the late field: a delay and a gain, which move only for
/// a while after the emitter has looked around.
#[derive(Clone, Copy)]
struct Send<const B: usize> {
    d: f64,
    dd: f64,
    to: f64,
    g: [f32; B],
    dg: [f32; B],
    goal: [f32; B],
    left: usize,
    /// The lobe it takes from, or the gate it goes to.
    lobe: usize,
}

impl<const B: usize> Send<B> {
    const NONE: Self = Send { d: 0.0, dd: 0.0, to: 0.0, g: [0.0; B], dg: [0.0; B], goal: [0.0; B], left: 0, lobe: 0 };

    fn aim(&mut self, s: &Now, d: f64, g: [f32; B], snap: bool) {
        // Whole frames, so that a thing at rest needs no interpolation.
        let d = (d / s.dt()).round() * s.dt();
        let most = s.bend() * s.dt() * RAMP as f64;
        if snap {
            (self.d, self.g) = (d, g);
        }
        (self.to, self.goal, self.left) = (self.d + (d - self.d).clamp(-most, most), g, RAMP);
        self.dd = (self.to - self.d) / RAMP as f64;
        for b in 0..B {
            self.dg[b] = (g[b] - self.g[b]) / RAMP as f32;
        }
    }
    fn give(&mut self, ring: &Ring, b: &Block, map: &TimeMap, out: &mut [[f32; MAX_BLOCK]]) {
        let n = b.n;
        let (g, dg) = (self.g, self.dg);
        let (p, q) = (map.index(b.t - self.d), map.index(b.end() - self.d - self.dd * n as f64));
        self.d += self.dd * n as f64;
        for k in 0..B {
            self.g[k] += self.dg[k] * n as f32;
        }
        if self.left > 0 {
            self.left = self.left.saturating_sub(n);
            if self.left == 0 {
                (self.d, self.dd, self.g, self.dg) = (self.to, 0.0, self.goal, [0.0; B]);
            }
        }
        if g.iter().chain(&self.g).all(|g| *g == 0.0) || map.w as f64 - p > (RING - 4 * MAX_BLOCK) as f64 || ring.silent(p, q) {
            return;
        }
        let step = (q - p) / n as f64;
        let mut y = [0.0f32; MAX_BLOCK];
        let x = if (step - 1.0).abs() < 1e-6 && (p - p.round()).abs() < 0.02 {
            let i = p.round() as usize & (RING - 1);
            &ring.x[i..i + n]
        } else {
            glide(&ring.x, RING, p, step, &mut y[..n]);
            &y[..n]
        };
        for k in 0..B {
            let (g, dg, out) = (g[k], dg[k], &mut out[k][..n]);
            if dg == 0.0 {
                out.iter_mut().zip(x).for_each(|(o, x)| *o += x * g);
            } else {
                out.iter_mut().zip(x).zip(&COUNT).for_each(|((o, x), t)| *o += x * (g + dg * t));
            }
        }
    }
}

/// Times from the source, in mean flights between walls, at which the late field is topped up.
pub const STEPS: [f32; 4] = [0.6, 1.5, 3.5, 8.0];

pub struct Emitter {
    /// One ring for a thing that sounds the same all round, three for a muzzle.
    rings: Vec<Ring>,
    lp: [[f32; 3]; LOBES],
    /// What leaves in every direction, in pascal at 1 m.
    pub inp: [f32; MAX_BLOCK],
    /// Muzzles only: what leaves to the front, the side and the rear (0 to 60, 60 to 120 and 120 to
    /// 180 degrees from the bore), in pascal at 1 m in the middle of each. Adds to `inp`.
    pub lobes: [[f32; MAX_BLOCK]; LOBES],
    /// Where it should be, and where it is heard while it glides there.
    pub pos: V3,
    at: V3,
    pub bore: Option<Bore>,
    pub track: Option<Track>,
    /// The point heard straight.
    whence: V3,
    /// The straight way first.
    images: Vec<Image>,
    walls: [Send<1>; NODES],
    late: [[Send<4>; STEPS.len()]; LOBES],
    left: i64,
    pub live: bool,
    pub held: bool,
    pub last_loud: f64,
    placed: bool,
    /// Longest delay in use.
    span: f64,
    seen: V3,
    seen_at: V3,
    seen_scale: f32,
    seen_panes: u32,
    /// What loose things return of the straight sound, by band: now and at the end of the course.
    strewn: [[f32; 4]; 2],
    split: [Split; 2],
    notch: [[f32; 2]; 2],
    /// Whether the straight way has anything to say in this block.
    direct: bool,
    /// By how much the ways into the room are shortened. Settled once: nobody hears a wash shift.
    lead: f32,
    /// When the late field is topped up. Settled once too: a delay that glides bends the pitch.
    starts: [f32; STEPS.len()],
}

impl Emitter {
    pub fn new(muzzle: bool) -> Self {
        Emitter {
            rings: (0..if muzzle { LOBES } else { 1 }).map(|_| Ring::new(RING)).collect(),
            lp: [[0.0; 3]; LOBES],
            inp: [0.0; MAX_BLOCK],
            lobes: [[0.0; MAX_BLOCK]; LOBES],
            pos: [0.0; 3],
            at: [0.0; 3],
            bore: None,
            track: None,
            whence: [0.0; 3],
            images: Vec::with_capacity(80),
            walls: [Send::NONE; NODES],
            late: [[Send::NONE; STEPS.len()]; LOBES],
            left: 0,
            live: false,
            held: false,
            last_loud: 0.0,
            placed: false,
            span: REACH,
            seen: [0.0; 3],
            seen_at: [0.0; 3],
            seen_scale: 0.0,
            seen_panes: 0,
            strewn: [[0.0; 4]; 2],
            split: [Split::default(); 2],
            notch: [[0.0; 2]; 2],
            direct: false,
            lead: 0.0,
            starts: [0.0; STEPS.len()],
        }
    }

    pub fn wake(&mut self, pos: V3, bore: Option<Bore>, map: &TimeMap, t: f64) {
        let from = map.index(t - REACH) as u64;
        let count = (map.w.saturating_sub(from) as usize + 8).min(RING);
        for ring in &mut self.rings {
            for k in 0..count {
                ring.x[(map.w as usize).wrapping_sub(k + 1) & (RING - 1)] = 0.0;
            }
            ring.x.copy_within(..GUARD, RING);
            ring.loud.fill(false);
        }
        self.lp = [[0.0; 3]; LOBES];
        self.pos = pos;
        self.at = pos;
        self.bore = bore;
        self.track = None;
        self.live = true;
        self.last_loud = t;
        self.split = [Split::default(); 2];
        self.notch = [[0.0; 2]; 2];
        self.leap();
    }

    /// Forgets every course: the next look at the scene places all anew.
    pub fn leap(&mut self) {
        self.placed = false;
        self.at = self.pos;
        self.images.clear();
        self.left = 0;
    }

    /// Takes the block the voices wrote, and leaves the inputs empty.
    pub fn write(&mut self, b: &Block, map: &TimeMap, k: &[f32; 3]) {
        let n = b.n;
        let mut peak = self.inp[..n].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        if self.rings.len() == 1 {
            self.rings[0].write(map.w as usize, &self.inp[..n]);
        } else {
            let mut plain = 0.0;
            if peak > 0.0 || self.lp.iter().flatten().any(|x| *x != 0.0) {
                plain = 1.0;
            }
            for (q, ring) in self.rings.iter_mut().enumerate() {
                let x = &mut self.lobes[q];
                peak = x[..n].iter().fold(peak, |a, x| a.max(x.abs()));
                if plain > 0.0 {
                    let (lp, g) = (&mut self.lp[q], &PLAIN[q]);
                    for i in 0..n {
                        let mut y = self.inp[i] * g[3];
                        for j in 0..3 {
                            lp[j] += k[j] * (self.inp[i] - lp[j]);
                            y += lp[j] * (g[j] - g[j + 1]);
                        }
                        x[i] += y;
                    }
                    lp.iter_mut().filter(|x| x.abs() < 1e-15).for_each(|x| *x = 0.0);
                }
                ring.write(map.w as usize, &x[..n]);
                x[..n].fill(0.0);
            }
        }
        self.inp[..n].fill(0.0);
        if peak > 1e-6 {
            self.last_loud = b.end();
        }
    }

    /// True once the last echo of what it sent has been handed on.
    pub fn done(&self, t: f64) -> bool {
        t - self.last_loud > self.span
    }

    pub fn fresh(&self) -> bool {
        !self.placed
    }
    pub fn stale(&self, s: &Now) -> bool {
        len(sub(s.me.pos, self.seen)) > 0.05
            || len(sub(self.at, self.seen_at)) > 0.05
            || (s.scale / self.seen_scale - 1.0).abs() > 0.04
            || s.panes != self.seen_panes
    }

    /// Time by which every path is shortened: far or slowed sound is not to trail its picture.
    fn shift(&self, s: &Now, straight: f32) -> f32 {
        (straight / C - (0.04 + 0.26 * s.scale) * s.scale).max(0.0)
    }

    fn way(&self, src: V3, to: V3, f: &[f32; 4]) -> Way {
        if let Some(t) = &self.track {
            return t.way(to, f);
        }
        let r = len(sub(to, src)).max(0.12);
        Way { from: src, r, d: r / C, g: [1.0 / r; 4] }
    }

    fn nearest(&self, src: V3, me: V3) -> f32 {
        self.track.map_or(len(sub(src, me)), |t| t.nearest(me)).max(0.12)
    }

    /// When the middle of what it has to say is out: a flight goes on for a while.
    fn middle(&self) -> f32 {
        self.track.map_or(0.0, |t| 0.5 * t.len / t.v)
    }

    /// Chooses the images worth hearing and works out what stands in their way, then what the room
    /// is owed beyond them.
    pub fn look(&mut self, s: &Now, field: &Field) {
        let snap = !self.placed || s.snap;
        self.placed = true;
        self.seen = s.me.pos;
        self.seen_at = self.at;
        self.seen_scale = s.scale;
        self.seen_panes = s.panes;
        let (room, w) = (s.room, &field.bands);
        let me = room.clamp_inside(s.me.pos, 0.05);
        let src = room.clamp_inside(self.at, 1e-3);
        let straight = self.nearest(src, me);
        let shift = self.shift(s, straight);
        let muzzle = self.bore.is_some();

        let mut list: Vec<(Via, [f32; 4], f32)> = Vec::with_capacity(160);
        // All that the first walls return before the time `soon`, mirrored or not.
        let soon = STEPS[1] * field.hop + self.middle();
        let mut early = [0.0f32; 4];
        if room.open {
            list.push((Via::Walls([0, -1, 0]), w.mirror[2], 1.0));
        } else {
            let deep = if muzzle { 3i32 } else { 2 };
            let far = if muzzle { 9i32 } else { 5 };
            for nx in -far..=far {
                for ny in -far..=far {
                    for nz in -far..=far {
                        let n = [nx, ny, nz];
                        let order: i32 = n.iter().map(|k| k.abs()).sum();
                        let flutter = n.iter().filter(|k| **k != 0).count() == 1;
                        if order == 0 || (order > 3 && !flutter) {
                            continue;
                        }
                        let via = Via::Walls([nx as i8, ny as i8, nz as i8]);
                        let way = self.way(src, seen_back(room, via, me), &w.f);
                        let r = way.r;
                        let (mut g, mut all) = ([1.0f32; 4], [1.0f32; 4]);
                        for a in 0..3 {
                            let k = n[a];
                            let (more, less) = ((k.abs() + 1) / 2, k.abs() / 2);
                            let (lo, hi) = if k > 0 { (less, more) } else { (more, less) };
                            for b in 0..4 {
                                g[b] *= w.mirror[2 * a][b].powi(lo) * w.mirror[2 * a + 1][b].powi(hi);
                                all[b] *= w.back[2 * a][b].powi(lo) * w.back[2 * a + 1][b].powi(hi);
                            }
                        }
                        if way.d < soon {
                            (0..4).for_each(|b| early[b] += all[b] * (-2.0 * w.air[b] * r).exp() * way.g[b].powi(2));
                        }
                        if order > deep && !flutter {
                            continue;
                        }
                        // What loose things knock off comes a little later, as part of the train behind it (`haze.rs`).
                        let beyond = (r - AMONG[via.sort()]).max(0.0);
                        for b in 0..4 {
                            g[b] *= (-w.thicket[b] * beyond).exp();
                        }
                        let p = (0..4).map(|b| (g[b] * way.g[b] * (-w.air[b] * r).exp()).powi(2)).sum::<f32>() * straight * straight;
                        if ((way.d - shift) as f64) < REACH - 0.01 && p > 1e-6 {
                            list.push((via, g, p));
                        }
                    }
                }
            }
        }
        // What is heard already stays unless clearly outdone.
        for l in list.iter_mut().filter(|l| self.images.iter().any(|i| !i.leaving && i.via == l.0)) {
            l.2 *= 1.4;
        }
        list.sort_by(|a, b| b.2.total_cmp(&a.2));
        list.truncate(if muzzle { 32 } else { 10 });
        for l in list.iter_mut() {
            let from = self.way(src, seen_back(room, l.0, me), &w.f).from;
            let open = clear_way(s, l.0, from, me, &w.f);
            (0..4).for_each(|b| l.1[b] *= open[b]);
        }
        let straight_on = self.way(src, me, &w.f).from;
        list.insert(0, (Via::Walls([0; 3]), room.obstruct(me, straight_on, &w.f, s.mats, None), 0.0));
        if !room.open && self.track.is_none() {
            list.extend(boards(s, src, me, &w.f));
        }

        for i in self.images.iter_mut() {
            if !i.leaving {
                match list.iter().find(|l| l.0 == i.via) {
                    Some(l) => i.loss = l.1,
                    None => i.leaving = true,
                }
            }
        }
        for (via, loss, _) in &list {
            if !self.images.iter().any(|i| !i.leaving && i.via == *via) {
                self.images.push(Image { via: *via, lobe: LOBES, loss: *loss, path: Path::default(), fresh: true, leaving: false });
            }
        }
        // The straight way keeps the first place, whatever comes and goes.
        if let Some(i) = self.images.iter().position(|i| !i.leaving && i.via == Via::Walls([0; 3])) {
            self.images.swap(0, i);
        }
        self.steer(s, field, snap);
        if snap || (shift - self.lead).abs() > 0.5 * field.hop {
            self.lead = shift;
        }
        if !room.open {
            self.owe(s, field, src, me, early, snap);
        }
    }

    /// What goes to the patches, and what the late field needs on top of images and patches for the
    /// room to return as much as its volume and absorption say, at every moment from the first echo on.
    fn owe(&mut self, s: &Now, field: &Field, src: V3, me: V3, early: [f32; 4], snap: bool) {
        let shift = self.lead;
        let w = &field.bands;
        let middle = self.middle();
        let edge = STEPS.map(|k| k * field.hop + middle);
        let slot = |t: f32| edge.iter().rposition(|e| t >= *e).unwrap_or(0);
        let mut done = [[0.0f32; 4]; STEPS.len()];
        for i in self.images.iter().skip(1).filter(|i| !i.leaving) {
            let way = self.way(src, seen_back(s.room, i.via, me), &w.f);
            for b in 0..4 {
                done[slot(way.d)][b] += (i.loss[b] * (-w.air[b] * way.r).exp() * way.g[b]).powi(2);
            }
        }
        let (mut first, mut nearest) = (f32::MAX, f32::MAX);
        // All that leaves the source, against the square of its signal.
        let mut sent = [4.0 * std::f32::consts::PI; 4];
        if self.track.is_some() {
            sent = [1e-6; 4];
        }
        for i in 0..NODES {
            let p = &field.patches[i];
            let way = self.way(src, p.c, &w.f);
            let (to, r) = (sub(p.c, way.from), way.r);
            let falls = match &self.track {
                Some(t) => fall_on(t, p, &w.f),
                None => [p.seen_from(src); 4],
            };
            if self.track.is_some() {
                (0..4).for_each(|b| sent[b] += falls[b]);
            }
            let open = s.room.obstruct(way.from, add(p.c, mul(p.n, 0.05)), &w.f, s.mats, None);
            let (mut lobe, mut g) = (0, open[1] * (-w.air[1] * r).exp());
            if let Some(a) = self.bore {
                let (l, k) = beam(a.gun, dot(a.dir, unit(to, a.dir)), w.f[1]);
                (lobe, g) = (l, g * k);
            }
            let out = len(sub(p.c, me)) / C;
            nearest = nearest.min(out);
            // The nearest point of a wall answers first; to a flight, the wall by which it is heard first.
            first = first.min(match self.track {
                None => dot(sub(src, p.c), p.n) / C,
                Some(_) if falls[1] > 0.0 => way.d + out,
                _ => f32::MAX,
            });
            for b in 0..4 {
                done[slot(way.d + out + field.lag)][b] += falls[b] * open[b].powi(2) * w.spread[p.face][b] * field.seen[i] / (std::f32::consts::PI * p.area);
            }
            let x = &mut self.walls[i];
            if x.lobe != lobe && !snap {
                x.g = [0.0];
            }
            x.lobe = lobe;
            // One gain for all bands: where most of a shock is.
            x.aim(s, (way.d - shift).max(0.0) as f64, [falls[2].sqrt() * g], snap);
        }
        let heard = self.way(src, me, &w.f).d;
        if self.track.is_some() {
            first = (first - nearest).max(0.0);
        }
        // From the ways into the field to the ears it takes this long, give or take the half of it.
        let lag = field.reach + field.lag;
        // What the room returns between two times, by volume and absorption.
        let returns = |b: usize, from: f32, to: f32| {
            let rate = w.decay[b];
            let from = from.max(heard);
            sent[b] * C / s.room.volume / rate * ((-rate * (from - middle)).exp() - (-rate * (to.max(from) - middle)).exp())
        };
        let end = |k: usize| if k + 1 < STEPS.len() { edge[k + 1] } else { f32::MAX };
        let through = |b: usize, start: f32, k: usize| [0.5, 0.8, 1.2, 1.5].iter().map(|x| returns(b, edge[k].max(start + x * lag), end(k))).sum::<f32>() / 4.0;
        let mut more = [[0.0f32; 4]; STEPS.len()];
        for k in 0..STEPS.len() {
            let start = (edge[k] - lag).max(first).max(heard - 0.5 * lag);
            if snap {
                self.starts[k] = start;
            }
            let start = self.starts[k];
            let mut g = [0.0f32; 4];
            let mut level = [0.0f32; 4];
            for b in 0..4 {
                let rate = w.decay[b];
                level[b] = more[..k].iter().map(|m| m[b]).sum();
                let whole = if k == 0 { returns(b, 0.0, edge[1]).min(early[b]) } else { returns(b, edge[k], end(k)) };
                let given: f32 = (0..k).map(|j| more[j][b] * through(b, self.starts[j], k)).sum();
                let can = through(b, start, k);
                if can > 1e-12 {
                    more[k][b] = ((whole - done[k][b] - given) / can).clamp(0.0, 1.0 - level[b]);
                }
                level[b] += more[k][b];
                g[b] = (more[k][b] * (-rate * (start - middle)).exp() * sent[b] / (4.0 * std::f32::consts::PI)).sqrt() * w.lift[b];
            }
            for q in 0..self.rings.len() {
                let to = match self.bore {
                    Some(a) => [0, 1, 2, 3].map(|b| g[b] * all_round(a.gun, w.f[b])[q]),
                    None => g,
                };
                // Apart in time, so that lobes that carry the same wave add as energy.
                let d = (start - shift).max(0.0) + 0.21 * q as f32 * field.hop;
                self.late[q][k].aim(s, d as f64, to, snap);
                self.late[q][k].lobe = q * STEPS.len() + k;
            }
        }
        self.span = self.images.iter().map(|i| i.path.d).fold((edge[STEPS.len() - 1] + field.hop) as f64, f64::max) + 0.01;
    }

    /// Sets every path's course for the next few milliseconds.
    fn steer(&mut self, s: &Now, field: &Field, snap: bool) {
        self.left = RAMP as i64;
        let (room, w) = (s.room, &field.bands);
        let me = room.clamp_inside(s.me.pos, 0.05);
        let src = room.clamp_inside(self.at, 1e-3);
        let shift = self.shift(s, self.nearest(src, me));
        self.whence = self.way(src, me, &w.f).from;
        let away = len(sub(self.whence, me)).max(0.12);
        let around = strewn_power(away);
        self.strewn[1] = [0, 1, 2, 3].map(|b| {
            let over = self.bore.map_or(1.0, |a| round_over(a.gun, dot(a.dir, unit(sub(me, src), a.dir)), w.f[b]));
            (around * 2.0 * w.thicket[b] * over).sqrt()
        });
        if snap {
            self.strewn[0] = self.strewn[1];
        }
        self.images.retain(|i| !(i.leaving && i.path.silent()));
        let mut handed = Vec::new();
        let track = self.track;
        for i in self.images.iter_mut() {
            let way = match &track {
                Some(t) => t.way(seen_back(room, i.via, me), &w.f),
                None => {
                    let r = len(sub(place(room, i.via, src), me)).max(0.12);
                    Way { from: src, r, d: r / C, g: [1.0 / r; 4] }
                }
            };
            let dir = unit(sub(place(room, i.via, way.from), me), s.me.fwd);
            let mut g = [0, 1, 2, 3].map(|b| i.loss[b] * (-w.air[b] * way.r).exp() * way.g[b]);
            let mut lobe = 0;
            if let Some(a) = self.bore {
                let mut leave = mul(dir, -1.0);
                match i.via {
                    Via::Walls(n) => (0..3).filter(|k| n[*k] % 2 != 0).for_each(|k| leave[k] = -leave[k]),
                    Via::Board(k) => {
                        let n = board_normal(room, k);
                        leave = sub(leave, mul(n, 2.0 * dot(leave, n)));
                    }
                }
                let c = dot(a.dir, leave);
                for b in 0..4 {
                    let (l, k) = beam(a.gun, c, w.f[b]);
                    (lobe, g[b]) = (l, g[b] * k);
                }
            }
            let d = (way.d - shift).max(0.0) as f64;
            if i.leaving {
                g = [0.0; 4];
            } else if i.lobe != lobe {
                if !i.fresh {
                    // The way out has crossed into another lobe: one fades as the other comes up.
                    handed.push(Image { path: i.path, via: i.via, lobe: i.lobe, loss: i.loss, fresh: false, leaving: true });
                    i.path.g = [[0.0; 4]; 2];
                }
                i.lobe = lobe;
            }
            if i.fresh && !snap {
                i.path.aim(s, d, dir, [[0.0; 4]; 2], true);
            }
            i.path.aim(s, d, dir, [g; 2], snap);
            i.fresh = false;
        }
        for mut i in handed {
            let to = sub(place(room, i.via, src), me);
            i.path.aim(s, i.path.d, unit(to, s.me.fwd), [[0.0; 4]; 2], false);
            self.images.push(i);
        }
    }

    /// Adds this emitter at both ears, on the patches and in the late field.
    pub fn hear(&mut self, b: &Block, map: &TimeMap, s: &Now, field: &mut Field, near: &mut Ears, buses: &mut [Bus; SORTS]) {
        if self.left <= 0 {
            // No faster than a walk, or a ringing thing would bend its pitch as it is handed about.
            let step = sub(self.pos, self.at);
            let most = 2.0 * RAMP as f32 * s.dt() as f32 / len(step).max(1e-6);
            self.at = add(self.at, mul(step, most.min(0.4)));
            self.steer(s, field, false);
        }
        for (k, i) in self.images.iter_mut().enumerate() {
            let ring = &self.rings[i.lobe.min(self.rings.len() - 1)];
            if k == 0 {
                // The straight way goes through the outer ear, by itself.
                let mut one = [Mixer::new(), Mixer::new()];
                self.direct = i.path.hear(ring, b, map, &mut one, near);
                one.iter_mut().zip(near.iter_mut()).for_each(|(m, o)| m.flush(b.n, o));
                if self.direct && !s.room.open {
                    for (x, o) in near.iter().zip(&mut buses[STRAIGHT].x) {
                        for k in 0..4 {
                            let (g, dg) = (self.strewn[0][k], (self.strewn[1][k] - self.strewn[0][k]) / self.left.max(1) as f32);
                            o[k][..b.n].iter_mut().zip(&x[k]).zip(&COUNT).for_each(|((o, x), t)| *o += x * (g + dg * t));
                        }
                    }
                }
            } else {
                let bus = &mut buses[i.via.sort()];
                i.path.hear(ring, b, map, &mut bus.mix, &mut bus.x);
            }
        }
        for k in 0..4 {
            self.strewn[0][k] += (self.strewn[1][k] - self.strewn[0][k]) * (b.n as f32 / self.left.max(1) as f32).min(1.0);
        }
        self.left -= b.n as i64;
        if s.room.open {
            return;
        }
        for (x, to) in self.walls.iter_mut().zip(field.inbox.iter_mut()) {
            x.give(&self.rings[x.lobe], b, map, std::slice::from_mut(to));
        }
        for (ring, late) in self.rings.iter().zip(&mut self.late) {
            late.iter_mut().for_each(|x| x.give(ring, b, map, &mut field.late[x.lobe]));
        }
    }

    /// Adds the direct sound through the outer ear, whose notch rises from about 6 to 11 kHz with elevation.
    pub fn outer_ear(&mut self, near: &mut Ears, n: usize, s: &Now, k: &[f32; 3], out: &mut [[f32; MAX_BLOCK]; 2]) {
        if !self.direct && self.notch.iter().flatten().chain(self.split.iter().flat_map(|s| s.0.iter().flatten())).all(|z| *z == 0.0) {
            return;
        }
        let d = unit(sub(self.whence, s.me.pos), s.me.fwd);
        let el = dot(d, s.me.up).clamp(-1.0, 1.0).asin();
        for e in 0..2 {
            let f = (7600.0 + 2700.0 * el + if e == 0 { 260.0 } else { -260.0 }).clamp(5200.0, 0.44 * s.sr);
            let w = 2.0 * std::f32::consts::PI * f / s.sr;
            let (sn, cs) = w.sin_cos();
            let (depth, q) = (if s.me.mic { 1.0 } else { 0.30 }, 2.6f32);
            let al = sn / (2.0 * q);
            let a0 = 1.0 + al;
            let z = &mut self.notch[e];
            let co = [(1.0 + al * depth) / a0, -2.0 * cs / a0, (1.0 - al * depth) / a0, -2.0 * cs / a0, (1.0 - al) / a0];
            let mut x = [0.0f32; MAX_BLOCK];
            self.split[e].join(&near[e], k, &mut x[..n]);
            for i in 0..n {
                let y = co[0] * x[i] + z[0];
                z[0] = co[1] * x[i] - co[3] * y + z[1];
                z[1] = co[2] * x[i] - co[4] * y;
                out[e][i] += y;
            }
            z.iter_mut().filter(|v| v.abs() < 1e-15).for_each(|v| *v = 0.0);
            near[e].iter_mut().for_each(|x| x[..n].fill(0.0));
        }
    }

    pub fn tap_count(&self) -> usize {
        self.images.len()
    }
}

fn mirrored(room: &Room, via: Via, src: V3) -> V3 {
    let Via::Walls(n) = via else { return src };
    [0, 1, 2].map(|a| {
        let (k, size, x) = (n[a] as i32, room.hi[a] - room.lo[a], src[a] - room.lo[a]);
        if room.open {
            return if k == 0 { src[a] } else { -src[a] };
        }
        room.lo[a] + k as f32 * size + if k.rem_euclid(2) == 1 { size - x } else { x }
    })
}

/// Where the listener stands as the source sees it by way of `via`: the same reflections taken back.
fn seen_back(room: &Room, via: Via, me: V3) -> V3 {
    match via {
        Via::Walls(n) => mirrored(room, Via::Walls(n.map(|k| if k % 2 == 0 { -k } else { k })), me),
        Via::Board(_) => place(room, via, me),
    }
}

/// What of a flight's shock falls on a patch, per band, against the square of its signal.
fn fall_on(t: &Track, p: &Patch, f: &[f32; 4]) -> [f32; 4] {
    let mut sum = [0.0; 4];
    for q in 0..16 {
        let at = |k: usize| (k as f32 - 1.5) * 0.5;
        let x = add(p.c, add(mul(p.u, at(q % 4)), mul(p.v, at(q / 4))));
        let way = t.way(x, f);
        let slant = dot(unit(sub(way.from, x), p.n), p.n).max(0.0);
        (0..4).for_each(|b| sum[b] += way.g[b].powi(2) * slant * p.area / 16.0);
    }
    sum
}

fn board_normal(room: &Room, i: usize) -> V3 {
    let b = &room.blockers[i];
    b.ax[b.thin_axis()]
}

fn place(room: &Room, via: Via, src: V3) -> V3 {
    let Via::Board(i) = via else { return mirrored(room, via, src) };
    let (b, n) = (&room.blockers[i], board_normal(room, i));
    let off = dot(sub(src, b.c), n);
    sub(src, mul(n, 2.0 * (off - b.h[b.thin_axis()] * off.signum())))
}

/// What boards and pillars leave of a reflection, followed back from the ear wall by wall.
fn clear_way(s: &Now, via: Via, src: V3, me: V3, f: &[f32; 4]) -> [f32; 4] {
    let mut g = [1.0f32; 4];
    let Via::Walls(n) = via else { return g };
    let order: i32 = n.iter().map(|k| k.abs() as i32).sum();
    let img = mirrored(s.room, via, src);
    let (mut p, mut d, mut left) = (me, unit(sub(img, me), [1.0, 0.0, 0.0]), len(sub(img, me)));
    if order > 3 {
        return g;
    }
    for hop in 0..=order {
        let (mut t, mut hit) = (left, 3);
        for a in (0..3).filter(|a| hop < order && d[*a].abs() > 1e-6) {
            let e = if s.room.open { 0.0 } else if d[a] > 0.0 { s.room.hi[a] } else { s.room.lo[a] };
            let u = (e - p[a]) / d[a];
            if u < t && u > 1e-6 {
                (t, hit) = (u, a);
            }
        }
        let q = add(p, mul(d, t));
        let o = s.room.obstruct(p, q, f, s.mats, None);
        (0..4).for_each(|b| g[b] *= o[b]);
        left -= t;
        p = q;
        if hit < 3 {
            d[hit] = -d[hit];
        }
    }
    g
}

/// Images in the boards, panes and doors that stand in the room.
fn boards(s: &Now, src: V3, me: V3, f: &[f32; 4]) -> Vec<(Via, [f32; 4], f32)> {
    let mut out = Vec::new();
    for (i, b) in s.room.blockers.iter().enumerate() {
        let k = b.thin_axis();
        let (u, v) = ((k + 1) % 3, (k + 2) % 3);
        if 4.0 * b.h[u] * b.h[v] < 0.5 || !s.room.standing(b) || out.len() >= 6 {
            continue;
        }
        let side = |p: V3| dot(sub(p, b.c), b.ax[k]);
        let (ds, dl) = (side(src), side(me));
        if ds * dl <= 0.0 || ds.abs() < b.h[k] || dl.abs() < b.h[k] {
            continue;
        }
        let face = b.h[k] * ds.signum();
        let img = place(s.room, Via::Board(i), src);
        let (a, c) = ((dl - face).abs(), (ds - face).abs());
        let hit = add(me, mul(sub(img, me), a / (a + c)));
        let h = sub(hit, b.c);
        // A board mirrors as far as it covers the first Fresnel zone around the point of reflection.
        let far = len(sub(img, me));
        let cover = f.map(|f| {
            let zone = (C / f * far * a * c / (a + c).powi(2)).sqrt().max(0.01);
            let part = |x: f32, h: f32| {
                let s = |z: f32| 1.0 / (1.0 + (-3.0 * z).exp());
                s((h - x) / zone) - s((-h - x) / zone)
            };
            part(dot(h, b.ax[u]), b.h[u]) * part(dot(h, b.ax[v]), b.h[v])
        });
        if cover[1].max(cover[2]) < 0.05 {
            continue;
        }
        let mass = s.mats.list[b.mat].rho * 2.0 * b.h[k];
        let o1 = s.room.obstruct(me, hit, f, s.mats, Some(i));
        let o2 = s.room.obstruct(hit, src, f, s.mats, Some(i));
        let g = [0, 1, 2, 3].map(|q| {
            let z = f[q] * mass / 131.0;
            z / (1.0 + z * z).sqrt() * 0.92 * cover[q] * o1[q] * o2[q]
        });
        out.push((Via::Board(i), g, 0.0));
    }
    out
}

pub fn band_poles(sr: f32) -> [f32; 3] {
    EDGES.map(|f| pole(f, 1.0 / sr))
}
