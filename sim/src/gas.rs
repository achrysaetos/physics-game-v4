//! Smoke, dust and flame. Each is many small clouds, and every cloud is a Gaussian blob with a known area of
//! extinction that the air moves, stretches and thins. Close to a shot or a hit the air is carried by eddies: lumps of
//! moving, turning air that slow down and grow as they swallow the still air in their way. Further out and later the
//! room's own air takes over, and what is too thin to be seen alone goes to the haze.
use crate::damage::Muzzle;
use crate::four::F4;
use crate::math::*;
use crate::world::World;
use gunmech::Mechanism;

pub const SMOKE: u16 = 0x8000;
const AIR: f64 = 1.2;
const ATM: f64 = 101_325.0;
/// Clouds and eddies the room holds at most. Past it nothing splits, and new ones are fewer and fatter.
const MOST: usize = 1500;
const EDDIES: usize = 220;
/// Banks of one kind out of doors before they are joined over longer ways.
const BANKS: usize = 90;

/// Smoke of one round, kg of particles per kg of powder gas, for the pistol, the carbine and the shotgun (weighed by the
/// EPA, AP-42 15.1), and what a kilogram of it hides, m2 (worked out from its measured grain sizes).
const SOOT: [f64; 3] = [0.028, 0.013, 0.026];
const HIDES: f64 = 2000.0;
/// Share of the smoke still in the barrel when its pressure is down to that of the room.
const LAST: f64 = 0.03;

/// Symmetric 3 x 3: xx, yy, zz, xy, xz, yz.
#[derive(Clone, Copy, Debug)]
pub struct Sym(pub [f64; 6]);
impl Sym {
    pub fn round(r: f64) -> Sym { let v = r * r; Sym([v, v, v, 0.0, 0.0, 0.0]) }
    pub fn trace(&self) -> f64 { self.0[0] + self.0[1] + self.0[2] }
    /// Adds the spread of something smeared evenly along `d`, or `k = 1` for a pair of points at both ends of `2 d`.
    pub fn along(&mut self, d: V3, k: f64) {
        let e = d * k;
        for (s, v) in self.0.iter_mut().zip([e.x * d.x, e.y * d.y, e.z * d.z, e.x * d.y, e.x * d.z, e.y * d.z]) { *s += v; }
    }
    pub fn mul(&self, v: V3) -> V3 {
        let s = &self.0;
        v3(s[0] * v.x + s[3] * v.y + s[4] * v.z, s[3] * v.x + s[1] * v.y + s[5] * v.z, s[4] * v.x + s[5] * v.y + s[2] * v.z)
    }
    fn grow(&mut self, v: f64) { for s in &mut self.0[..3] { *s += v; } }
    /// F S F^T.
    fn carried(&self, f: &M3) -> Sym {
        let s = &self.0;
        let m = *f * M3::from_cols(v3(s[0], s[3], s[4]), v3(s[3], s[1], s[5]), v3(s[4], s[5], s[2]));
        let t = f.transpose();
        let e = |i: usize, j: usize| m.row(i).dot(t.col(j));
        Sym([e(0, 0), e(1, 1), e(2, 2), e(0, 1), e(0, 2), e(1, 2)])
    }
    /// About the product of its two longer half axes, for how thick it looks from the side where it is thinnest.
    fn wide(&self) -> f64 {
        let s = &self.0;
        ((s[0] * s[1] + s[1] * s[2] + s[2] * s[0] - s[3] * s[3] - s[4] * s[4] - s[5] * s[5]) / 3.0).max(1e-18).sqrt()
    }
    /// The longest axis, unit, and the variance along it.
    fn long(&self) -> (V3, f64) {
        let s = &self.0;
        let mut v = if s[0] >= s[1] && s[0] >= s[2] { v3(1.0, 0.1, 0.1) } else if s[1] >= s[2] { v3(0.1, 1.0, 0.1) } else { v3(0.1, 0.1, 1.0) };
        for _ in 0..6 { v = self.mul(v).normalize_or(V3::Y); }
        (v, v.dot(self.mul(v)))
    }
}

/// A little smoke or dust.
#[derive(Clone, Copy, Debug)]
pub struct Cloud {
    pub at: V3,
    pub v: V3,
    /// Its shape, and how that changes until it is looked at again, per second.
    pub spread: Sym,
    bends: Sym,
    /// Extinction, m2.
    pub area: f64,
    /// `SMOKE`, or the material the dust came from.
    pub of: u16,
    /// How fast it falls through still air, m/s.
    sink: f64,
    /// How fast its own warmth lifts it, m/s.
    lift: f64,
    age: f64,
    /// Visible light it still has to give, J, when it catches fire, s of age, and how long it burns, s.
    fuel: f64,
    lights: f64,
    burns: f64,
    kelvin: f64,
    /// The shot it came from, the light it gives until it is looked at again, W, and when and where it last handed that on.
    shot: u32,
    burn: f64,
    told: u64,
    told_at: V3,
    /// The puff it is part of keeps turning over: after t seconds it has a radius of 4 `riot` t^(1/4), and its air moves
    /// about at the speed at which that grows.
    riot: f64,
    /// Its own share of that, from eddies about as small as itself.
    sway: V3,
    /// Trace of `spread` when it was last looked at for splitting.
    wide: f64,
    /// Way it may still go before it can meet something new, which way that was looked up, and the face it met last.
    clear: f64,
    ahead: V3,
    wall: (V3, f64),
    born: u64,
    next: u64,
    /// Tick at which it came into the air.
    pub first: u64,
    /// Out of doors, where no grid carries the haze: what many small clouds have run together into.
    pub bank: bool,
}

impl Cloud {
    fn new(at: V3, v: V3, spread: Sym, area: f64, of: u16) -> Cloud {
        Cloud { at, v, spread, bends: Sym([0.0; 6]), area, of, sink: 0.0, lift: 0.0, age: 0.0, fuel: 0.0, lights: 0.0, burns: 1.0, kelvin: 0.0, shot: 0, burn: 0.0, told: 0, told_at: at, riot: 0.0, sway: V3::ZERO, wide: spread.trace(), clear: 0.0, ahead: V3::ZERO, wall: (V3::ZERO, -1.0), born: 0, next: 0, first: 0, bank: false }
    }
    /// Where it is at a later tick, and its shape there.
    pub fn now(&self, tick: u64, h: f64) -> (V3, Sym) {
        let dt = (tick - self.born) as f64 * h;
        (self.at + self.v * dt, Sym(std::array::from_fn(|i| self.spread.0[i] + self.bends.0[i] * dt)))
    }
    /// The light it has given since it last handed some on.
    fn shine(&mut self, tick: u64, h: f64) -> Option<Glow> {
        let joules = self.burn * (tick - self.told) as f64 * h;
        if joules <= 0.0 { return None; }
        let (at, mut spread) = self.now(tick, h);
        spread.along(at - self.told_at, 1.0 / 12.0);
        let glow = Glow { id: self.shot, at: (at + self.told_at) * 0.5, spread, joules, kelvin: self.kelvin, throat: false };
        (self.told, self.told_at) = (tick, at);
        Some(glow)
    }
}

/// See `Cloud::riot`: what a push of `p` N s in still air grows into, when it swallows a quarter of its own way.
fn riot(p: f64) -> f64 { 0.25 * libm::sqrt(libm::sqrt(0.2 * p)) }

/// Way a lump of fast air has gone. It slows as it takes in the air it meets: speed = `start` / (1 + (gone / reach)^3).
#[derive(Clone, Copy, Debug)]
struct Way { dir: V3, start: f64, reach: f64, gone: f64 }
impl Way {
    fn speed(&self) -> f64 { let q = self.gone / self.reach; self.start / (1.0 + q * q * q) }
    /// Exact for any length of step.
    fn go(&mut self, dt: f64) -> f64 {
        let k = 0.25 / (self.reach * self.reach * self.reach);
        let was = self.gone;
        let to = was + k * was * was * was * was + self.start * dt;
        let mut x = (was + self.speed() * dt).min(libm::sqrt(libm::sqrt(to / k)));
        for _ in 0..5 { let c = k * x * x * x; x -= (x + c * x - to) / (1.0 + 4.0 * c); }
        self.gone = x.max(was);
        self.gone - was
    }
}

#[derive(Clone, Copy, Debug)]
struct Eddy {
    at: V3,
    way: Way,
    /// Axis of its turning, longer for a livelier one, and what is left of its own turning when it stands.
    spin: V3,
    size: f64,
    /// Growth in size per metre gone.
    widens: f64,
    /// Momentum it hands to the room's air in the end, N s.
    push: f64,
    /// Way gone when it last threw off smaller ones, and how old it may get.
    shed: f64,
    left: f64,
    // Worked out once a step.
    v: V3,
    w: V3,
    h2: f64,
    /// The air behind it follows: how much less far a point behind counts, 0 for not at all, near 1 for a long wake.
    trail: f64,
    /// Tick at which `at` was true, and the next one at which it is looked at.
    born: u64,
    next: u64,
    /// Way it may still go before it can meet something.
    clear: f64,
}

impl Eddy {
    fn ready(&mut self) {
        let s = self.way.speed();
        self.v = self.way.dir * s;
        self.w = self.spin * (s / self.size);
        self.h2 = 5.0 * self.size * self.size;
    }
    /// The box it stirs, when it is at `at`.
    fn span(&self, at: V3) -> (V3, V3) {
        let r = self.h2.sqrt();
        let far = at - self.way.dir * (r / libm::sqrt(1.0 - self.trail) - r);
        (at.min(far) - V3::splat(r), at.max(far) + V3::splat(r))
    }
    fn now(&self, tick: u64, h: f64) -> V3 { self.at + self.v * ((tick - self.born) as f64 * h) }
    fn row(&self, at: V3) -> Row {
        let (d, v, w) = (self.way.dir, self.v, self.w);
        [at.x, at.y, at.z, d.x, d.y, d.z, v.x, v.y, v.z, w.x, w.y, w.z, self.trail, 1.0 / self.h2, w.length() * self.size * self.size].map(|a| a as f32)
    }
}

/// A gun that is still blowing off.
#[derive(Clone, Copy, Debug)]
struct Jet { id: u32, m: Muzzle, since: f64, light: Light }
#[derive(Clone, Copy, Debug)]
pub struct Light { pub joules: f64, pub kelvin: f64, pub relight: f64 }

/// A grain of powder still burning as it flies, or a hot crumb of metal: its density and heat.
#[derive(Clone, Copy, Debug)]
struct Ember { at: V3, v: V3, size: f64, heavy: f64, kelvin: f64, left: f64, legs: u8, next: u64 }

/// Something that goes on smoking.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Source { Case(u32), Muzzle(u32), Port(u32) }
#[derive(Clone, Copy, Debug)]
struct Wisp { from: Source, was: V3, next: u64 }

/// Light given off by one small piece of hot gas over one step.
#[derive(Clone, Copy, Debug)]
pub struct Glow { pub id: u32, pub at: V3, pub spread: Sym, pub joules: f64, pub kelvin: f64, /** Sits in the mouth of the barrel. */ pub throat: bool }

/// A shot, where its gas came out and which way.
#[derive(Clone, Copy, Debug)]
pub struct Flash { pub id: u32, tick: u64, at: V3, pub dir: V3 }
impl Flash {
    /// The picture shows the gun at the end of the time the shutter was open, and light from the mouth of the barrel
    /// belongs at the mouth, so it goes along with what the gun has moved since.
    pub fn carry(&self, w: &World, g: &Glow) -> V3 {
        if !g.throat { return g.at; }
        let mouths = w.guns.iter().filter(|g| g.last.as_ref().is_some_and(|l| l.tick == self.tick)).map(|g| { let p = g.pose(w); (p.transform_point(g.nose), p.rotation * V3::Z) });
        let Some((at, dir)) = mouths.min_by(|a, b| (a.0 - self.at).length().total_cmp(&(b.0 - self.at).length())) else { return g.at };
        at + Q::from_rotation_arc(self.dir, dir) * (g.at - self.at)
    }
}

#[derive(Clone)]
pub struct Gas {
    pub clouds: Vec<Cloud>,
    eddies: Vec<Eddy>,
    near: Near,
    /// Some cloud is so fast that it needs looking at every step.
    brisk: bool,
    /// Tick at which the first of them is due.
    due: u64,
    jets: Vec<Jet>,
    embers: Vec<Ember>,
    wisps: Vec<Wisp>,
    /// Drained by whoever draws.
    pub glow: Vec<Glow>,
    /// The last few shots and the way they went.
    pub flashes: Vec<Flash>,
    rng: Rng,
}
impl Default for Gas { fn default() -> Self { Gas { clouds: vec![], eddies: vec![], near: Near::default(), brisk: false, due: 0, jets: vec![], embers: vec![], wisps: vec![], glow: vec![], flashes: vec![], rng: Rng::new(0xa1) } } }

/// Close to exp(-x), never negative, for things that only have to die away.
#[inline] fn ease(x: f64) -> f64 { 1.0 / (1.0 + x * (1.0 + x * (0.5 + x * (1.0 / 6.0)))) }

/// Sine good to a thousandth.
#[inline(always)] fn wave(x: F4) -> F4 {
    // Adding and taking away this much rounds to a whole number.
    const WHOLE: f32 = 12_582_912.0;
    let t = x * std::f32::consts::FRAC_1_PI * 0.5;
    let t = t - ((t + WHOLE) - WHOLE);
    let y = t * 8.0 - t * t.abs() * 16.0;
    y * (y.abs() * 0.225 + 0.775)
}

/// The slow stirring of any room: rows of wave vector (rad/m), direction (m/s) and rate (rad/s). Each is free of
/// divergence because it blows across its own waves.
const ROOM: [[f64; 7]; 12] = [
    [5.1, 1.9, -3.2, -0.0085, 0.0140, -0.0052, 0.21],
    [-2.7, 6.3, 4.4, 0.0152, 0.0030, 0.0050, -0.17],
    [7.9, -3.8, 6.1, 0.0040, -0.0092, -0.0109, 0.33],
    [11.3, 9.4, -5.2, -0.0070, 0.0098, 0.0025, -0.52],
    [-13.8, 6.7, 14.9, 0.0068, 0.0070, 0.0031, 0.61],
    [17.6, -21.4, 9.8, 0.0071, 0.0050, -0.0018, -0.94],
    [-26.1, -18.3, -22.7, 0.0050, -0.0058, -0.0011, 1.30],
    [38.4, 21.7, -31.0, -0.0012, 0.0051, 0.0021, -1.73],
    [-33.2, 47.5, 40.6, 0.0035, 0.0041, -0.0019, 2.21],
    [71.0, -52.0, 48.0, 0.0021, 0.0037, 0.0009, -3.1],
    [-64.0, -83.0, 95.0, 0.0030, 0.0006, 0.0026, 3.9],
    [102.0, 88.0, 61.0, -0.0012, 0.0027, -0.0019, -4.6],
];

/// What a breeze between houses adds to its own mean: eddies from the size of a room down to that of a head, going along with it.
const STREET: [[f64; 7]; 8] = [
    [0.7, 0.3, -0.9, 0.055, 0.020, 0.050, 0.62],
    [-1.3, 0.5, 0.6, 0.030, 0.026, 0.045, -0.31],
    [0.9, -1.6, 1.9, -0.050, 0.012, 0.034, -1.24],
    [2.4, 1.1, -1.5, 0.020, -0.034, 0.012, 0.80],
    [-2.9, 2.3, 2.6, 0.022, 0.028, 0.004, -1.47],
    [4.1, -3.0, -3.7, 0.018, 0.017, 0.010, 2.05],
    [-5.2, -4.4, 4.9, 0.016, -0.018, 0.009, -2.78],
    [7.1, 6.2, 6.6, -0.013, 0.004, 0.012, -3.71],
];

/// Four of those waves: wave vector, direction, and phase now.
#[derive(Clone, Copy)]
struct Waves { k: [F4; 3], d: [F4; 3], k2: F4, phase: F4 }
fn waves<const N: usize>(of: &[[f64; 7]], t: f64) -> [Waves; N] {
    std::array::from_fn(|n| {
        let m: [_; 4] = std::array::from_fn(|l| {
            let m = of[4 * n + l];
            let (k, d) = (v3(m[0], m[1], m[2]), v3(m[3], m[4], m[5]));
            // Take out what is left along the wave.
            (k, d - k * (d.dot(k) / k.length_squared()), (m[6] * t + m[0]) % (2.0 * PI))
        });
        let four = |f: &dyn Fn(usize) -> f64| F4::of([f(0) as f32, f(1) as f32, f(2) as f32, f(3) as f32]);
        Waves { k: std::array::from_fn(|a| four(&|l| m[l].0[a])), d: std::array::from_fn(|a| four(&|l| m[l].1[a])), k2: four(&|l| m[l].0.length_squared()), phase: four(&|l| m[l].2) }
    })
}
/// Speed of the room's own stirring and how it changes from place to place. `riot` is how much louder it is inside a
/// puff `wide` across that is still turning over, where only waves that fit in the puff can be.
fn room(waves: &[Waves], p: V3, calm: f64, riot: f64, wide: f64) -> (V3, M3) {
    let (p, calm, riot, q) = (p.as_vec3(), calm as f32, riot as f32, (0.25 * wide * wide) as f32);
    let mut o = [F4::all(0.0); 12];
    for m in waves {
        let fit = m.k2 * q;
        let loud = fit.over(fit + 1.0) * riot + calm;
        let x = m.k[0] * p.x + m.k[1] * p.y + m.k[2] * p.z + m.phase;
        let (s, c) = (wave(x) * loud, wave(x + std::f32::consts::FRAC_PI_2) * loud);
        for a in 0..3 {
            o[a] = o[a] + m.d[a] * s;
            let c = m.d[a] * c;
            for b in 0..3 { o[3 + 3 * b + a] = o[3 + 3 * b + a] + c * m.k[b]; }
        }
    }
    let v = |i: usize| v3(o[i].sum(), o[i + 1].sum(), o[i + 2].sum());
    (v(0), M3::from_cols(v(3), v(6), v(9)))
}

/// What the eddies do at a point: how much of the air there is theirs, 0 to 1, its speed, how that changes from place to
/// place, and how fast they mix what they carry, m2/s.
struct Stir { share: f64, u: V3, g: M3, mix: f64 }

/// Four eddies, to be asked together.
#[derive(Clone, Copy)]
struct Lumps { at: [F4; 3], dir: [F4; 3], v: [F4; 3], w: [F4; 3], trail: F4, thin: F4, mix: F4 }
/// The numbers of one eddy in the order of `Lumps`.
type Row = [f32; 15];
/// No eddy at all is one far away.
const NONE: Row = [1e6, 1e6, 1e6, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
impl Lumps {
    fn of(r: [&Row; 4]) -> Lumps {
        let f = |i: usize| F4::of([r[0][i], r[1][i], r[2][i], r[3][i]]);
        let three = |i: usize| [f(i), f(i + 1), f(i + 2)];
        Lumps { at: three(0), dir: three(3), v: three(6), w: three(9), trail: f(12), thin: f(13), mix: f(14) }
    }
}

/// What of a fast eddy decides whether it wakes smoke, four of them side by side.
#[derive(Clone, Copy)]
struct Gusts { at: [F4; 3], v: [F4; 3], thin: F4 }

/// The eddies sorted into a few boxes, so that a cloud asks only those near it.
#[derive(Clone, Default)]
struct Near { lo: V3, hi: V3, scale: V3, start: Vec<u16>, list: Vec<Lumps>, who: Vec<u16>, rows: Vec<Row>, first: Vec<u16>, gusts: Vec<Gusts>, quick: Vec<[f32; 2]> }
const SIDE: usize = 5;
/// How far fast air goes past resting smoke before it wakes it, as a share of its reach, squared.
const PAST: f32 = 0.06;
impl Near {
    fn sort(&mut self, all: &[Eddy], tick: u64, h: f64) {
        self.list.clear();
        self.rows.clear();
        let mut boxes = Vec::with_capacity(all.len());
        (self.lo, self.hi) = (V3::splat(1e9), V3::splat(-1e9));
        for e in all {
            let at = e.now(tick, h);
            self.rows.push(e.row(at));
            let (a, b) = e.span(at);
            boxes.push((a, b));
            self.lo = self.lo.min(a);
            self.hi = self.hi.max(b);
        }
        if all.is_empty() { return; }
        self.scale = V3::splat(SIDE as f64 * 0.9999) / (self.hi - self.lo);
        let (lo, scale) = (self.lo, self.scale);
        let spans: Vec<[usize; 6]> = boxes.iter().map(|&(a, b)| {
            let (a, b) = ((a - lo) * scale, (b - lo) * scale);
            [a.x, b.x, a.y, b.y, a.z, b.z].map(|a| a as i32 as usize)
        }).collect();
        let mut count = [0u16; SIDE * SIDE * SIDE + 1];
        let each = |s: &[usize; 6], f: &mut dyn FnMut(usize)| for z in s[4]..=s[5] { for y in s[2]..=s[3] { for x in s[0]..=s[1] { f((z * SIDE + y) * SIDE + x); } } };
        for s in &spans { each(s, &mut |i| count[i + 1] += 1); }
        for i in 0..count.len() - 1 { count[i + 1] += count[i]; }
        let mut held = count;
        self.who.clear();
        self.who.resize(count[count.len() - 1] as usize, 0);
        for (k, s) in spans.iter().enumerate() { let who = &mut self.who; each(s, &mut |i| { who[held[i] as usize] = k as u16; held[i] += 1; }); }
        self.start.clear();
        self.start.push(0);
        self.first.clear();
        self.first.push(0);
        self.gusts.clear();
        self.quick.clear();
        let rows = &self.rows;
        for c in count.windows(2) {
            let who = &self.who[c[0] as usize..c[1] as usize];
            let row = |k: Option<&u16>| k.map_or(&NONE, |&k| &rows[k as usize]);
            self.list.extend(who.chunks(4).map(|k| Lumps::of(std::array::from_fn(|l| row(k.get(l))))));
            self.start.push(self.list.len() as u16);
            let mut quick = [0.0f32; 2];
            let mut fast = who.iter().filter(|&&k| {
                let r = &rows[k as usize];
                let v = r[6] * r[6] + r[7] * r[7] + r[8] * r[8];
                if v > 4.0 { quick = [quick[0].max(v * r[13]), quick[1].max(r[13])]; }
                v > 4.0
            });
            while let Some(k) = fast.next() {
                let four = Lumps::of([row(Some(k)), row(fast.next()), row(fast.next()), row(fast.next())]);
                self.gusts.push(Gusts { at: four.at, v: four.v, thin: four.thin });
            }
            self.first.push(self.gusts.len() as u16);
            self.quick.push(quick);
        }
    }
    fn cell(&self, p: V3) -> Option<usize> {
        if self.list.is_empty() || p.cmplt(self.lo).any() || p.cmpge(self.hi).any() { return None; }
        let c = (p - self.lo) * self.scale;
        Some((c.z as usize * SIDE + c.y as usize) * SIDE + c.x as usize)
    }
    fn at(&self, p: V3) -> &[Lumps] { self.cell(p).map_or(&[], |i| &self.list[self.start[i] as usize..self.start[i + 1] as usize]) }
    /// Whether fast air has moved past what has hung at `p` for `since` seconds, going `v`.
    fn rouses(&self, p: V3, v: V3, since: f64) -> bool {
        let Some(i) = self.cell(p) else { return false };
        let some = &self.gusts[self.first[i] as usize..self.first[i + 1] as usize];
        let (p, v, since) = (p.as_vec3(), v.as_vec3(), (since * since) as f32);
        // Not even the fastest could have.
        if 2.0 * (self.quick[i][0] + self.quick[i][1] * v.length_squared()) * since < PAST { return false; }
        some.iter().any(|e| {
            let r = [e.at[0] - p.x, e.at[1] - p.y, e.at[2] - p.z];
            let d = [e.v[0] - v.x, e.v[1] - v.y, e.v[2] - v.z];
            let inside = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]) * e.thin * -1.0 + 1.0;
            let past = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) * e.thin * since - PAST;
            inside.both(past).any()
        })
    }
    /// How the turning of the eddies carries what is at `p`, m/s.
    fn turning(&self, p: V3) -> V3 {
        let p = p.as_vec3();
        let mut o = [F4::all(0.0); 4];
        for e in self.at(p.as_dvec3()) {
            let r = [F4::all(p.x) - e.at[0], F4::all(p.y) - e.at[1], F4::all(p.z) - e.at[2]];
            let a = ((r[0] * r[0] + r[1] * r[1] + r[2] * r[2]) * e.thin * -1.0 + 1.0).max(0.0);
            let k = a * a;
            o[0] = o[0] + (e.w[1] * r[2] - e.w[2] * r[1]) * k;
            o[1] = o[1] + (e.w[2] * r[0] - e.w[0] * r[2]) * k;
            o[2] = o[2] + (e.w[0] * r[1] - e.w[1] * r[0]) * k;
            o[3] = o[3] + k;
        }
        v3(o[0].sum(), o[1].sum(), o[2].sum()) / o[3].sum().max(1.0)
    }
}

/// Whether a cloud is new and fast, or aflame.
fn brisk(c: &Cloud) -> bool { c.fuel > 0.0 || (c.age < 0.0015 && c.v.length_squared() > 25.0) }

/// The tick about `n` after this one. They fall together on a few, so that there is nothing to do on most.
fn later(tick: u64, n: f64, most: f64, beat: u64) -> u64 {
    let n = (n.min(most) as u64).max(beat);
    tick + n - (tick + n) % if n < 4 { beat } else if n < 8 { beat.max(4) } else { 8 }
}

fn stir(near: &Near, p: V3) -> Stir {
    let list = near.at(p);
    let p = p.as_vec3();
    // Weight, mixing, speed, and the nine rates of change.
    let mut o = [F4::all(0.0); 14];
    for e in list {
        let r = [F4::all(p.x) - e.at[0], F4::all(p.y) - e.at[1], F4::all(p.z) - e.at[2]];
        let back = (r[0] * e.dir[0] + r[1] * e.dir[1] + r[2] * e.dir[2]).min(0.0);
        let q = r[0] * r[0] + r[1] * r[1] + r[2] * r[2] - e.trail * back * back;
        let a = (q * e.thin * -1.0 + 1.0).max(0.0);
        if !a.any() { continue; }
        let k = a * a;
        let v = [e.v[0] + e.w[1] * r[2] - e.w[2] * r[1], e.v[1] + e.w[2] * r[0] - e.w[0] * r[2], e.v[2] + e.w[0] * r[1] - e.w[1] * r[0]];
        let (s, t) = (a * e.thin * -4.0, e.trail * back);
        o[0] = o[0] + k;
        o[1] = o[1] + k * e.mix;
        for i in 0..3 { o[2 + i] = o[2 + i] + v[i] * k; }
        for j in 0..3 {
            let b = (r[j] - e.dir[j] * t) * s;
            for i in 0..3 { o[5 + 3 * j + i] = o[5 + 3 * j + i] + v[i] * b; }
        }
        // The turning itself.
        let w = [e.w[0] * k, e.w[1] * k, e.w[2] * k];
        o[6] = o[6] + w[2]; o[7] = o[7] - w[1];
        o[8] = o[8] - w[2]; o[10] = o[10] + w[0];
        o[11] = o[11] + w[1]; o[12] = o[12] - w[0];
    }
    let v = |i: usize| v3(o[i].sum(), o[i + 1].sum(), o[i + 2].sum());
    let (sum, mix) = (o[0].sum(), o[1].sum());
    if sum <= 0.0 { return Stir { share: 0.0, u: V3::ZERO, g: M3::ZERO, mix: 0.0 }; }
    Stir { share: sum / (sum + 0.12), u: v(2) / sum, g: M3::from_cols(v(5), v(8), v(11)) * (1.0 / (sum + 0.12)), mix: 0.005 * mix / sum }
}

impl Gas {
    /// Hands on all light given up to now.
    pub fn shine(&mut self, tick: u64, h: f64) { self.glow.extend(self.clouds.iter_mut().filter_map(|c| c.shine(tick, h))); }
    /// How many lumps of air are still turning.
    pub fn stirring(&self) -> usize { self.eddies.len() }
    pub fn reseed(&mut self, seed: u64) { self.rng = Rng::new(seed); }
    pub fn idle(&self) -> bool { self.clouds.is_empty() && self.jets.is_empty() && self.eddies.is_empty() && self.embers.is_empty() }

    fn add(&mut self, tick: u64, mut c: Cloud) {
        if self.clouds.len() >= MOST + MOST / 4 { return; }
        c.born = tick;
        c.next = tick;
        c.first = tick;
        self.brisk |= brisk(&c);
        self.due = tick;
        self.clouds.push(c);
    }

    /// A round has left the bore; its gas follows over the next thousandths of a second.
    pub fn shot(&mut self, tick: u64, id: u32, m: &Muzzle, light: Light) {
        if self.flashes.len() > 5 { self.flashes.remove(0); }
        self.flashes.push(Flash { id, tick, at: m.pos, dir: m.dir });
        self.jets.push(Jet { id, m: *m, since: -m.dt, light });
    }

    fn blow(&mut self, j: &mut Jet, h: f64, tick: u64) -> bool {
        let m = &j.m;
        let gas = m.gas_mass / 0.35e-3;
        let bore = match m.gun { 0 => 0.0045, 1 => 0.0028, _ => 0.0092 };
        // The barrel empties in a few passes of sound, faster than its length alone would say.
        let drain = 0.21e-3 * libm::cbrt(gas);
        let (a, b) = (j.since.max(0.0), j.since + h);
        j.since = b;
        if b <= 0.0 { return true; }
        let left = |t: f64| exp(-t / drain);
        let share = left(a) - left(b);
        let mut rng = self.rng;
        let (sx, sy) = tangents(m.dir);
        // Where the gas has fallen to the pressure of the room and past it, and is stopped short: a clear bottle of
        // cold fast gas from the muzzle to the shock.
        let shock = |t: f64| 1.34 * bore * (m.gas_pressure * left(t) / ATM - 1.0).max(0.0).sqrt();
        let whole = m.gas_mass * SOOT[m.gun.min(2) as usize] * HIDES;
        let count = |n: f64, r: f64| (n + r).floor() as usize;
        let lumps = count(34.0 * share * pow(gas, 0.3), rng.f());
        for _ in 0..lumps {
            // Which part of this step's gas it is.
            let u = rng.f();
            let t = -drain * libm::log(left(a) - u * share);
            let (p, z) = (left(t), shock(t));
            let turn = 2.0 * PI * rng.f();
            let out = rng.f().sqrt();
            let side = sx * cos(turn) + sy * sin(turn);
            // The last of the gas goes narrowly, in the wake of the first: none of it stops on its own.
            let angle = (0.27 * out + 0.08 * rng.normal().clamp(-1.4, 1.4)) * (0.35 + 0.65 * p);
            let dir = (m.dir * cos(angle) + side * sin(angle)).normalize();
            let rim = out * out;
            let start = (230.0 + 780.0 * pow(p, 0.45)) * (1.0 - 0.4 * rim) * rng.range(0.75, 1.15);
            let reach = 0.135 * libm::cbrt(gas) * (0.5 + 0.5 * pow(p, 0.6)) * (1.0 - 0.45 * rim) * rng.range(0.75, 1.3);
            let from = m.pos + m.dir * (0.004 + z * (0.95 - 0.55 * rim) * rng.range(0.8, 1.0)) + side * ((0.0025 + 0.30 * z) * out);
            let size = (0.007 + 0.17 * z) * rng.range(0.7, 1.3);
            let axis = m.dir.cross(side) * 0.62 + toss(&mut rng) * 0.55;
            let mut e = Eddy { at: from, way: Way { dir, start, reach, gone: 0.0 }, spin: axis * (0.36 * rng.range(0.4, 1.4)), size, widens: 0.085, push: m.gas_mass * 1350.0 / (34.0 * pow(gas, 0.3)), shed: 0.05, left: 1.6, v: V3::ZERO, w: V3::ZERO, h2: 1.0, trail: 0.4, born: tick, next: tick, clear: 0.0 };
            let rest = b - t;
            e.at += dir * e.way.go(rest);
            e.size += e.widens * e.way.gone;
            e.ready();
            // Fuel left in the gas lights again where it meets air, in some lumps and not in others.
            let some = 0.25 + 0.7 * j.light.relight;
            let burns = rng.f() < some;
            // More gas takes longer to mix with the air it burns in.
            let wide = libm::cbrt(gas);
            let n = 12;
            for _ in 0..n {
                let off = v3(rng.normal(), rng.normal(), rng.normal()) * (0.62 * e.size);
                let mut c = Cloud::new(e.at + off, e.v + e.w.cross(off), Sym::round(e.size * rng.range(0.16, 0.42)), (1.0 - LAST) * whole / (34.0 * n as f64) * rng.range(0.4, 1.6), SMOKE);
                c.spread.along(dir * (0.25 * e.size), 1.0);
                c.age = rest;
                c.lift = 0.13;
                c.riot = 0.6 * riot(m.gas_mass * 1350.0);
                if burns {
                    c.fuel = j.light.joules * rng.range(0.1, 1.9) / (34.0 * n as f64 * some);
                    c.lights = rng.range(0.04e-3, 0.3e-3) * wide;
                    c.burns = rng.range(0.12e-3, 0.4e-3) * wide;
                    c.shot = j.id;
                    c.kelvin = j.light.kelvin * rng.range(0.84, 1.0);
                }
                self.add(tick, c);
            }
            if self.eddies.len() < EDDIES { self.eddies.push(e); }
        }
        // The hot throat of the jet, brightest at the crown, and the dull red patches where the shock heats the gas
        // again. What these give hardly changes from shot to shot; the burning further out does.
        let shine = |s: f64| exp(-a / s) - exp(-b / s);
        let (hot, disc) = (0.22 * gas * shine(0.26e-3), 0.16 * gas * shine(0.32e-3));
        let mid = 0.5 * (a + b);
        let (p, z) = (left(mid), shock(mid));
        let lean = (sx * (rng.f() - 0.5) + sy * (rng.f() - 0.5)) * 0.12;
        // It thins and cools as it widens, so each further piece is larger and much fainter.
        let mut sum = 0.0;
        let part: [f64; 7] = std::array::from_fn(|k| { let f = k as f64 / 6.0; let v = exp(-3.4 * f) * rng.range(0.6, 1.4); sum += v; v });
        for (k, part) in part.iter().enumerate() {
            let f = k as f64 / 6.0;
            let at = bore * (0.2 + (1.5 + 7.0 * p) * f);
            let mut s = Sym::round(bore * (0.34 + 0.9 * f * (0.4 + p)));
            s.along(m.dir * (bore * (0.4 + 1.1 * p * f)), 1.0);
            let off = (sx * rng.normal() + sy * rng.normal()) * (0.35 * bore * f);
            self.glow.push(Glow { id: j.id, at: m.pos + (m.dir + lean * f) * at + off, spread: s, joules: hot * part / sum, kelvin: 2150.0 - 450.0 * f, throat: true });
        }
        if z > 0.012 {
            for _ in 0..9 {
                let side = (sx * rng.normal() + sy * rng.normal()) * (0.17 * z);
                let mut s = Sym::round(z * rng.range(0.05, 0.12));
                s.along(sx * (z * 0.12 * rng.normal()) + sy * (z * 0.12 * rng.normal()), 1.0);
                s.along(m.dir * (z * rng.range(0.1, 0.45)), 1.0);
                self.glow.push(Glow { id: j.id, at: m.pos + m.dir * (z * rng.range(0.75, 1.6)) + side, spread: s, joules: disc / 9.0 * rng.range(0.3, 1.7), kelvin: rng.range(1450.0, 1650.0), throat: true });
            }
        }
        // Grains of powder that did not burn in the barrel.
        for _ in 0..count(8.0 * share * pow(gas, 0.5) * (0.3 + 1.6 * j.light.relight), rng.f()) {
            let turn = 2.0 * PI * rng.f();
            let dir = (m.dir + (sx * cos(turn) + sy * sin(turn)) * (0.30 * rng.f().sqrt())).normalize();
            self.embers.push(Ember { at: m.pos + m.dir * 0.004 + dir * (0.15 * rng.f().powi(2)), v: dir * rng.range(120.0, 420.0), size: rng.range(0.15e-3, 0.45e-3), heavy: 1600.0, kelvin: 2250.0, left: rng.range(0.3e-3, 3e-3) * (1.0 + 2.0 * rng.f().powi(6)), legs: 0, next: 0 });
        }
        self.rng = rng;
        if b < 9.0 * drain { return true; }
        // With the pressure gone, what the barrel still holds comes out at a walk and hangs about the mouth.
        self.breath(tick, m.pos, m.dir, V3::ZERO, LAST * whole, 15.0, (0.015, 0.07));
        false
    }

    /// A little smoke that comes out of an opening of the gun, area in m2, as torn wisps of all speeds up to `start`.
    fn breath(&mut self, tick: u64, at: V3, out: V3, v: V3, area: f64, start: f64, reach: (f64, f64)) {
        let mut rng = self.rng;
        for _ in 0..6 {
            let dir = (out + toss(&mut rng) * 0.3).normalize();
            let size = rng.range(0.004, 0.008);
            let mut e = Eddy { at: at + dir * size, way: Way { dir, start: start * rng.range(0.2, 1.0).powi(3), reach: rng.range(reach.0, reach.1), gone: 0.0 }, spin: toss(&mut rng) * rng.range(0.3, 0.7), size, widens: 0.16, push: 0.0, shed: 0.02, left: 1.2, v: V3::ZERO, w: V3::ZERO, h2: 1.0, trail: 0.5, born: tick, next: tick, clear: 0.0 };
            e.ready();
            for _ in 0..14 {
                let off = v3(rng.normal(), rng.normal(), rng.normal()) * (0.6 * size);
                let mut c = Cloud::new(e.at + off, v + dir * (e.way.start * rng.range(0.3, 1.0)), Sym::round(size * rng.range(0.15, 0.4)), area / 84.0 * rng.range(0.4, 1.6), SMOKE);
                c.lift = 0.14;
                c.riot = riot(3e-4);
                self.add(tick, c);
            }
            if self.eddies.len() < EDDIES { self.eddies.push(e); }
        }
        self.rng = rng;
    }
}

fn toss(r: &mut Rng) -> V3 { v3(r.normal(), r.normal(), r.normal()).normalize_or(V3::Y) }

/// Dust of a hit: how fast each class of grain falls, m/s, how much a gram of it hides, m2, and its share of the mass.
const CLASS: [(f64, f64, f64); 3] = [(0.006, 0.16, 0.16), (0.07, 0.036, 0.30), (0.42, 0.011, 0.54)];
/// Plaster has no grit in it: a bullet crushes it to flour, which hides more than twice as much a gram as what comes off concrete.
fn flour(material: u16) -> f64 { if material == 2 { 2.3 } else { 1.0 } }

impl Gas {
    /// Dust thrown off a face. `parts` go the same way out; together they drag the air along.
    pub fn burst(&mut self, tick: u64, parts: &[&failure::Grain], n: V3) {
        if parts.is_empty() { return; }
        let mass: f64 = parts.iter().map(|g| g.mass).sum();
        let reach = libm::cbrt(mass / (AIR * 4.19 * 0.028));
        let mut rng = self.rng;
        let every = (parts.len() / 14).max(1);
        let mean = parts.iter().map(|g| g.vel.length()).sum::<f64>() / parts.len() as f64;
        // A little dust makes do with few clouds, each standing for several: they are needed where more is to be seen.
        let hidden = mass * flour(parts[0].material as u16) * 1e3 * CLASS.iter().map(|c| c.1 * c.2).sum::<f64>();
        let times = if parts.len() < 60 { 2 } else { 1 };
        let kept = (hidden / (0.3e-4 * (7 * times * parts.len()) as f64)).clamp(0.1, 1.0);
        for (i, g) in parts.iter().enumerate() {
            let speed = g.vel.length();
            let dir = g.vel / speed.max(1e-6);
            let size = 0.5 * g.size;
            let e = Eddy { at: g.pos + dir * size, way: Way { dir, start: speed, reach: reach * rng.range(0.6, 1.3), gone: 0.0 }, spin: (n.cross(dir).normalize_or(V3::Y) * 0.5 + toss(&mut rng) * 0.6) * (0.5 * rng.range(0.4, 1.4)), size, widens: 0.14, push: mass * speed / parts.len() as f64 * every as f64, shed: 0.03, left: 1.6, v: V3::ZERO, w: V3::ZERO, h2: 1.0, trail: 0.6, born: tick, next: tick, clear: 0.0 };
            if i % every == 0 && self.eddies.len() < EDDIES { let mut e = e; e.ready(); self.eddies.push(e); }
            for (k, &(sink, hides, share)) in CLASS.iter().enumerate() {
                let some = [3, 2, 2][k] * times;
                for _ in 0..some {
                    if rng.f() > kept { continue; }
                    let off = v3(rng.normal(), rng.normal(), rng.normal()) * (0.35 * g.size);
                    // Every speed down to almost none, so that a tail joins the puff to the hole.
                    let fast = (0.05 + 1.2 * libm::pow(rng.f(), 1.5)) * [0.8, 1.0, 1.25][k];
                    let r = g.size * rng.range(0.25, 0.55);
                    let mut c = Cloud::new(g.pos + off + n_out(n, off), dir * (speed * fast) + toss(&mut rng) * (0.3 * speed), Sym::round(r), g.mass * flour(g.material as u16) * 1e3 * hides * share / (some as f64 * kept) * rng.range(0.4, 1.6), g.material as u16);
                    c.spread.along(dir * (r * 3.5 * rng.f()), 1.0);
                    c.sink = sink * rng.range(0.6, 1.5);
                    c.riot = 1.5 * riot(mass * mean);
                    self.add(tick, c);
                }
            }
        }
        // The air it pulled along goes on turning, and opens up what hangs at the face.
        for _ in 0..3 {
            if self.eddies.len() >= EDDIES { break; }
            let g = parts[(rng.f() * parts.len() as f64) as usize % parts.len()];
            let dir = (n * 0.7 + toss(&mut rng) * 0.6).normalize_or(n);
            let size = 0.25 * reach * rng.range(0.7, 1.3);
            let mut e = Eddy { at: g.pos + n * (size * rng.range(0.5, 1.6)) + toss(&mut rng) * (0.5 * size), way: Way { dir, start: rng.range(0.7, 1.8), reach: 0.8 * reach, gone: 0.0 }, spin: toss(&mut rng) * rng.range(0.5, 0.9), size, widens: 0.15, push: 0.0, shed: 0.01, left: 2.5, v: V3::ZERO, w: V3::ZERO, h2: 1.0, trail: 0.0, born: tick, next: tick, clear: 0.0 };
            e.ready();
            self.eddies.push(e);
        }
        self.rng = rng;
    }

    /// Dust that a gust or a blow lifts off a patch of a surface `size` in radius: `along` its speed, `area` how much it
    /// hides, in `n` clouds.
    pub fn lift(&mut self, tick: u64, at: V3, face: V3, along: V3, size: f64, area: f64, of: u16, n: usize) {
        let mut rng = self.rng;
        let v = along.length();
        let dir = along.normalize_or_zero();
        if v > 0.3 && self.eddies.len() < EDDIES {
            let wide = size.min(0.08);
            let mut e = Eddy { at: at + face * (0.4 * wide), way: Way { dir, start: v, reach: 3.0 * wide, gone: 0.0 }, spin: dir.cross(face) * -0.6 + toss(&mut rng) * 0.25, size: 0.6 * wide, widens: 0.12, push: 0.0, shed: 0.05, left: 1.0, v: V3::ZERO, w: V3::ZERO, h2: 1.0, trail: 0.0, born: tick, next: tick, clear: 0.0 };
            e.ready();
            self.eddies.push(e);
        }
        let (x, y) = tangents(face);
        let whole: f64 = CLASS.iter().map(|c| c.1 * c.2).sum();
        for _ in 0..n {
            // One size of grain a cloud, each as often as it hides.
            let mut k = rng.f() * whole;
            let sink = CLASS.iter().find(|c| { k -= c.1 * c.2; k <= 0.0 }).unwrap_or(&CLASS[0]).0;
            let off = x * (rng.normal() * 0.5 * size) + y * (rng.normal() * 0.5 * size);
            let low = (0.25 * size).min(0.02) * rng.range(0.5, 1.3);
            let mut c = Cloud::new(at + off + face * low, along * rng.range(0.4, 1.2) + face * (0.45 * v * rng.f()), Sym::round(low), area / n as f64 * rng.range(0.4, 1.6), of);
            // It leaves the face as a thin, torn sheet.
            c.spread.along(x * (rng.normal() * 0.4 * size) + y * (rng.normal() * 0.4 * size), 1.0);
            c.spread.along(dir * (0.3 * size), 1.0);
            c.sink = sink * rng.range(0.6, 1.5);
            c.riot = 0.05 * libm::sqrt(v);
            self.add(tick, c);
        }
        self.rng = rng;
    }
}
fn n_out(n: V3, off: V3) -> V3 { n * (-off.dot(n)).max(0.0) }

pub fn step(w: &mut World) {
    let mut g = std::mem::take(&mut w.gas);
    let h = w.rates.h;
    let mut jets = std::mem::take(&mut g.jets);
    jets.retain_mut(|j| g.blow(j, h, w.tick));
    g.jets = jets;
    g.spark(w);
    g.smoulder(w);
    g.turn(w);
    g.drift(w);
    if g.glow.len() > 8192 { g.glow.drain(..4096); }
    w.gas = g;
}

impl Gas {
    fn spark(&mut self, w: &World) {
        // A streak of light for every stretch of the way, short ones first so that it starts where the ember did.
        let glow = &mut self.glow;
        self.embers.retain_mut(|e| {
            if w.tick < e.next { return true; }
            e.legs = (e.legs + 1).min(6);
            e.next = w.tick + e.legs as u64;
            let (dt, was) = (e.legs as f64 * w.rates.h, e.at);
            let speed = e.v.length();
            // Air drag of a tumbling flake.
            e.v = e.v / (1.0 + speed * dt * 0.75 * 0.8 * AIR / (e.heavy * e.size)) - V3::Y * (9.81 * dt);
            let by = e.v * dt;
            let len = by.length().max(1e-9);
            if let Some(r) = w.cast(e.at, by / len, len, |_, _| true) {
                let n = r.normal;
                e.at += by / len * (r.t - 1e-4).max(0.0);
                e.v = (e.v - n * (1.4 * e.v.dot(n))) * 0.4;
            } else { e.at += by; }
            let mut s = Sym::round(0.35 * e.size);
            s.along(e.at - was, if e.legs == 1 { 1.0 / 12.0 } else { 0.2 });
            // It burns at its skin, dimmer toward the end.
            glow.push(Glow { id: 0, at: (e.at + was) * 0.5, spread: s, joules: 5.67e-8 * 0.8 * e.kelvin.powi(4) * PI * e.size * e.size * dt * (e.left / 3e-3).min(1.0), kelvin: e.kelvin, throat: false });
            e.left -= dt;
            e.left > 0.0
        });
    }

    fn turn(&mut self, w: &mut World) {
        let beat = self.beat();
        if self.eddies.is_empty() || w.tick % beat != 0 { return; }
        let (h, tick) = (w.rates.h, w.tick);
        let near = &self.near;
        let mut moved = false;
        let mut young = vec![];
        for e in self.eddies.iter_mut() {
            if e.next > tick { continue; }
            moved = true;
            let dt = (tick - e.born) as f64 * h;
            e.left -= dt;
            let step = e.way.go(dt);
            let mut by = e.way.dir * step;
            // The others carry it about: only their turning, for each already has its own speed.
            if step < 2.0 * e.size {
                by += near.turning(e.at) * dt;
            }
            by += w.air.at(e.at) * dt;
            let len = by.length();
            let reach = len + 0.3 * e.size;
            if reach > e.clear {
                let far = reach + 0.1;
                let hit = w.cast(e.at, by / len.max(1e-9), far, |_, _| true);
                e.clear = hit.as_ref().map_or(far, |r| r.t);
                if let Some(r) = hit.filter(|r| r.t < reach) {
                    // It spreads along what it meets.
                    if r.normal.length_squared() > 0.5 {
                        let n = r.normal;
                        by -= n * by.dot(n).min(0.0);
                        let d = e.way.dir - n * e.way.dir.dot(n);
                        let keep = d.length();
                        let any = tangents(n);
                        e.way.dir = (d + (any.0 * sin(e.spin.x * 900.0) + any.1 * cos(e.spin.x * 900.0)) * (0.8 * (1.0 - keep))).normalize_or(any.0);
                        e.way.start *= 0.55 + 0.45 * keep;
                    }
                }
            }
            e.at += by;
            e.clear -= len;
            e.size += e.widens * step;
            e.ready();
            e.born = tick;
            // Until it has gone a part of its own size.
            e.next = later(tick, 0.3 * e.size / (e.v.length() * h), 32.0, beat);
            if e.way.gone - e.shed > 0.8 * e.size + 0.02 && e.v.length_squared() > 0.09 { e.shed = e.way.gone; young.push(*e); }
        }
        for p in young {
            if self.eddies.len() >= EDDIES { break; }
            let off = toss(&mut self.rng) * (0.7 * p.size);
            let mut e = p;
            e.at += off;
            e.size = 0.42 * p.size;
            e.spin = toss(&mut self.rng) * (0.33 * self.rng.range(0.6, 1.4));
            e.widens = 0.04;
            e.push = 0.0;
            e.trail = 0.0;
            e.shed = 1e9;
            (e.next, e.clear) = (tick, 0.0);
            e.left = (7.0 * e.size / p.v.length().max(0.05)).min(0.6);
            e.ready();
            self.eddies.push(e);
        }
        let mut done = vec![];
        self.eddies.retain(|e| {
            let on = e.left > 0.0 && e.v.length_squared() > 0.0016 && e.size < 0.24;
            if !on && e.push > 0.0 { done.push((e.at, e.way.dir * e.push, e.size)); }
            on
        });
        for (at, j, r) in done { w.air.push(at, j, r.max(0.2)); }
        if moved { self.near.sort(&self.eddies, tick, h); }
    }

    /// The fewest ticks from one look to the next, while something is new and once it is not.
    fn beat(&self) -> u64 { if self.brisk { 2 } else { 8 } }

    fn drift(&mut self, w: &mut World) {
        // The slow ones are looked at every few steps, and between looks they go straight on.
        let beat = self.beat();
        if self.clouds.is_empty() || w.tick % beat != 0 { return; }
        let rouse = w.tick % if self.brisk { 8 } else { 16 } == 0 && !self.near.gusts.is_empty();
        if self.due > w.tick && !rouse { return; }
        let h = w.rates.h;
        let t = w.time();
        let waves: [Waves; 3] = waves(&ROOM, t);
        let street: Option<[Waves; 2]> = w.out.is_some().then(|| self::waves(&STREET, t));
        let mut hasty = false;
        let full = self.clouds.len() as f64 / MOST as f64;
        let (room_left, tick) = (MOST.saturating_sub(self.clouds.len()), w.tick);
        // While there are few, even faint ones may divide: else dust off a dark wall shows as so many petals.
        let least = 0.1e-4 * (1.0 + 9.0 * full * full);
        let mut split = vec![];
        let mut over_to: Vec<Cloud> = vec![];
        let out = w.out.clone();
        let mut rng = self.rng;
        let (near, glow) = (&self.near, &mut self.glow);
        let mut due = u64::MAX;
        let mut look = |c: &mut Cloud| {
            let dt = (tick - c.born) as f64 * h;
            // A fast lump wakes smoke that was hanging still.
            if c.next > tick && !(rouse && near.rouses(c.at + c.v * dt, c.v, dt)) { due = due.min(c.next); return true; }
            glow.extend(c.shine(tick, h));
            (c.at, c.spread) = c.now(tick, h);
            c.born = tick;
            c.age += dt;
            let s = stir(near, c.at);
            let small = (c.spread.trace() / 3.0).sqrt();
            let still = 1.0 - s.share;
            // A thin warm thread is smooth where it starts, then it buckles, and the bends feed on themselves.
            let loose = ((c.age - 0.12) / 0.7).clamp(0.0, 1.0);
            let old = c.age + 0.004;
            let root = libm::sqrt(libm::sqrt(old));
            let (wild, wide) = (c.riot * root / old, 4.0 * c.riot * root);
            let fine = if small < wide { libm::cbrt(small / wide) } else { 1.0 };
            let (mut ru, mut rg) = if still > 0.02 || wild > 0.01 { room(&waves, c.at, still * if c.lift > 0.0 { 1.0 + 1.4 * loose } else { 1.0 }, wild / 0.025, wide) } else { (V3::ZERO, M3::ZERO) };
            let rise = c.lift * (1.0 - ease(c.age / 0.05));
            c.lift *= ease(dt / 1.6);
            if wild > 0.01 {
                let (own, hold) = (0.5 * wild * fine, ease(dt * wild / (3.0 * wide)));
                c.sway = c.sway * hold + v3(rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5) * (3.46 * own * libm::sqrt(1.0 - hold * hold));
            } else { c.sway = V3::ZERO; }
            let blows = w.air.at(c.at);
            let open = out.as_deref().filter(|_| !crate::out::Out::inside(c.at));
            if let (Some(street), true) = (&street, open.is_some()) {
                let (u, g) = room(street, c.at, still * (0.35 + 1.1 * blows.length()), 0.0, 0.0);
                (ru, rg) = (ru + u, rg + g);
            }
            let u = s.u * s.share + c.sway + blows * still + ru + v3(0.0, rise - c.sink, 0.0);
            // What moves against the air is stopped by it within a few times its own width; heavy grains take their time.
            let rel = c.v - u;
            let slip = rel.length();
            let grip = (slip / (4.0 * small + 0.01)).min(9.81 / c.sink.max(1e-3)).max(1.0 / 0.05f64.max(c.sink / 9.81));
            c.v = u + rel * ease(grip * dt);
            c.fuel -= c.burn * dt;
            let tr = c.spread.trace();
            let r = (tr / 3.0).sqrt();
            // Once wider than a hand it goes over, little by little, to the haze that the air itself carries.
            let deep = c.area / (2.0 * PI * c.spread.wide());
            let over = 1.0 + 6.0 * full.powi(4);
            if open.is_some() {
                if !c.bank && (deep < 0.0012 * over || r > 0.22) { over_to.push(*c); return false; }
                if c.bank {
                    if deep < 1.5e-4 * over || c.at.y > 9.0 { return false; }
                    c.area *= ease(dt * 0.5 * (0.004 / deep).min(3.0));
                }
            } else if deep < 0.0012 * over || r > 0.22 { w.air.soak(c.at, c.area, 1.5 * r); return false; }
            if r > 0.07 && open.is_none() {
                let part = 1.0 - exp(-dt * 2.0 * over);
                w.air.soak(c.at, c.area * part, 1.5 * r);
                c.area *= 1.0 - part;
            }
            if tr > 1.7 * c.wide {
                c.wide = tr;
                let (axis, var) = c.spread.long();
                // A long one becomes two, so that it can go round bends.
                let thin = (0.5 * (tr - var)).max(1e-12);
                // So does a dense one that has only grown: no eddy leaves smoke smooth.
                let long = var > 5.0 * thin;
                if deep > if long { 0.006 } else { 0.02 } && (c.area > least || c.riot == 0.0) && split.len() < room_left {
                    let off = if long { axis * (0.72 * var.sqrt()) } else { let a = toss(&mut rng); let b = c.spread.mul(a); b * (0.72 / a.dot(b).sqrt()) };
                    c.spread.along(off, -1.0);
                    c.wide = c.spread.trace();
                    let part = rng.range(0.3, 0.7);
                    let mut d = *c;
                    (d.area, d.fuel) = (c.area * part, c.fuel * part);
                    c.area -= d.area;
                    c.fuel -= d.fuel;
                    (d.sway, d.bends, d.burn) = (V3::ZERO, Sym([0.0; 6]), 0.0);
                    d.at -= off;
                    c.at += off;
                    split.push(d);
                }
            }
            let speed = c.v.length();
            // Straight on, until it has gone a hand's width, or the air has stopped it, or bent it by much.
            let unlit = (c.lights - c.age).max(0.0);
            let burning = c.fuel > 0.0 && unlit < 2.0 * h;
            hasty |= brisk(c);
            let slip = (c.v - u).length();
            // A cloud is wide: what bends all of it is less than what bends the point at its middle.
            let mut f = (s.g * s.share + rg) * 0.72;
            let tr = (f.x_axis.x + f.y_axis.y + f.z_axis.z) / 3.0;
            f.x_axis.x -= tr; f.y_axis.y -= tr; f.z_axis.z -= tr;
            let bend = (f.x_axis.length_squared() + f.y_axis.length_squared() + f.z_axis.length_squared()).sqrt();
            let step = (0.1 / (speed + 0.03)).min((4.0 * small + 0.01) / slip.max(1e-9)).min(0.7 / bend.max(1e-9)) / h;
            let most = if burning { 4.0 } else if c.fuel > 0.0 { unlit / h } else { 1.0 / (40.0 * h) };
            c.next = later(tick, step, most, beat);
            let step = (c.next - tick) as f64;
            let dt = step * h;
            f *= dt.min(1.0 / bend.max(1e-9));
            let mut to = c.spread.carried(&(M3::IDENTITY + f + f * f * 0.5));
            // Fine mixing, by the eddies too small to follow and by its own way through the air.
            let mid = old + 0.5 * dt;
            let wild = c.riot * libm::sqrt(libm::sqrt(mid)) / mid;
            to.grow(2.0 * dt * (3e-5 + 0.5 * s.mix * s.share + (0.014 + 0.015 * still) * slip * small + 0.08 * wild * small * fine));
            // In the open the breeze's own small eddies take over, the faster the wider it is.
            if open.is_some() { to.grow(2.0 * dt * 0.035 * still * small * libm::cbrt(small)); }
            c.bends = Sym(std::array::from_fn(|i| (to.0[i] - c.spread.0[i]) / dt));
            c.burn = if burning { c.fuel / dt * if c.age > c.lights + 4.0 * c.burns { 1.0 } else { 1.0 - exp((unlit - dt).min(0.0) / c.burns) } } else { 0.0 };
            (c.told, c.told_at) = (tick, c.at);
            let go = speed * step * h;
            if speed > 1e-6 && (go > c.clear || c.v.dot(c.ahead) < 0.8 * speed) {
                let look = (0.5 * speed).min(0.4).max(go) + r;
                (c.clear, c.ahead) = (look, c.v / speed);
                c.wall.1 = -1e9;
                if let Some(hit) = w.cast(c.at, c.v / speed, look, |_, _| true) {
                    if hit.normal.length_squared() > 0.5 { c.wall = (hit.normal, hit.normal.dot(c.at + c.v * (hit.t / speed))); } else { c.clear = 0.02; }
                }
            }
            c.clear -= go;
            let near = c.at.dot(c.wall.0) - c.wall.1;
            if near < r + go {
                let into = c.v.dot(c.wall.0).min(0.0);
                c.v -= c.wall.0 * into;
                // The floor keeps what has fallen as far as it.
                if c.wall.0.y > 0.6 && c.sink > 0.0 { c.area *= exp(-step * h * c.sink / r.max(0.004)); }
            }
            // Rays along its way miss a floor that climbs under it.
            if let Some(o) = open {
                if let Some(g) = o.ground(c.at.x, c.at.z).filter(|g| (g - 0.3..g + r + go).contains(&c.at.y)) {
                    c.at.y = c.at.y.max(g + 0.01);
                    c.v.y = c.v.y.max(0.0);
                    if c.sink > 0.0 { c.area *= exp(-step * h * c.sink / r.max(0.004)); }
                }
            }
            due = due.min(c.next);
            true
        };
        let mut i = 0;
        while i < self.clouds.len() { if look(&mut self.clouds[i]) { i += 1; } else { self.clouds.swap_remove(i); } }
        self.due = if split.is_empty() && over_to.is_empty() { due } else { tick };
        self.rng = rng;
        self.brisk = hasty;
        for d in split { self.clouds.push(d); }
        for c in over_to { self.bank(w, c); }
    }

    /// Out of doors what is too thin or too wide to follow alone runs together with others like it, and the whole goes on with the
    /// breeze, with the same smoke in the same place spread as wide as before.
    fn bank(&mut self, w: &World, mut c: Cloud) {
        let near = |b: &Cloud| (b.now(w.tick, w.rates.h).0 - c.at).length_squared() / (0.3 + (b.spread.trace() / 3.0).sqrt()).powi(2);
        let (mut best, mut n) = ((f64::INFINITY, 0), 0);
        for (i, b) in self.clouds.iter().enumerate().filter(|(_, b)| b.bank && b.of == c.of) { n += 1; let d = near(b); if d < best.0 { best = (d, i); } }
        // Never through a wall or the edge of a step.
        let joins = best.0 < if n < BANKS { 1.0 } else { 16.0 } && { let d = self.clouds[best.1].now(w.tick, w.rates.h).0 - c.at; let l = d.length(); l < 1e-6 || w.cast(c.at, d / l, l, |c, _| w.colliders[c as usize].body == 0).is_none() };
        if !joins {
            c.bank = true;
            c.bends = Sym([0.0; 6]);
            c.next = w.tick;
            if n < 2 * BANKS { self.clouds.push(c); }
            return;
        }
        let b = &mut self.clouds[best.1];
        (b.at, b.spread) = b.now(w.tick, w.rates.h);
        b.age += (w.tick - b.born) as f64 * w.rates.h;
        b.born = w.tick;
        let part = c.area / (b.area + c.area).max(1e-12);
        let d = c.at - b.at;
        for (x, y) in b.spread.0.iter_mut().zip(c.spread.0) { *x += (y - *x) * part; }
        b.spread.along(d, part * (1.0 - part));
        b.at += d * part;
        b.v += (c.v - b.v) * part;
        b.sink += (c.sink - b.sink) * part;
        b.area += c.area;
        b.wide = b.wide.max(b.spread.trace());
    }

    /// Thin threads from what is still hot inside: cases, the barrel, and the open breech.
    fn smoulder(&mut self, w: &mut World) {
        if w.tick % 6 != 0 { return; }
        let h = w.rates.h;
        if w.tick % 60 == 0 {
            // Cases cool in seconds, so only the last few out can smoke.
            let mut found = vec![];
            for i in w.rounds.len().saturating_sub(24)..w.rounds.len() { if w.rounds[i].spent { found.push(Source::Case(i as u32)); } }
            for i in 0..w.guns.len() {
                w.guns[i].warm *= exp(-60.0 * h / 20.0);
                found.push(Source::Muzzle(i as u32));
                found.push(Source::Port(i as u32));
            }
            for s in found {
                if self.wisps.iter().any(|x| x.from == s) { continue; }
                let (at, _, much) = look(w, s);
                if much > 0.0 { self.wisps.push(Wisp { from: s, was: at, next: w.tick }); }
            }
        }
        let mut wisps = std::mem::take(&mut self.wisps);
        wisps.retain_mut(|x| {
            let (at, v, rate) = look(w, x.from);
            if rate <= 0.0 { return false; }
            if x.next > w.tick { return true; }
            // One link of the thread for every few millimetres on the way, or every hundredth of a second at rest.
            let speed = v.length();
            let every = ((0.006 / speed.max(0.4)) / h).round().max(6.0);
            let way = at - x.was;
            let dt = every * h;
            x.was = at;
            x.next = w.tick + every as u64;
            if way.length() > 0.08 { return true; }
            let r = 0.0011 + 0.0006 * self.rng.f();
            let mut c = Cloud::new(at - way * 0.5, v * 0.25, Sym::round(r), rate * dt, SMOKE);
            c.spread.along(way, 0.14);
            if speed < 0.4 { c.spread.along(V3::Y * 0.0012, 1.0); }
            c.lift = 0.24;
            self.add(w.tick, c);
            true
        });
        self.wisps = wisps;
    }
}

/// Where a source is, how fast it moves, and how much smoke it lets go, m2/s.
fn look(w: &World, s: Source) -> (V3, V3, f64) {
    match s {
        Source::Case(i) => {
            let r = &w.rounds[i as usize];
            if !w.bodies[r.body as usize].alive { return (V3::ZERO, V3::ZERO, 0.0); }
            let (head, q) = r.head(w);
            let heat = r.heat(w.time());
            let mouth = head + q * V3::Z * 0.0185;
            // The gas left inside goes first, then what the hot walls give off.
            let t = w.time() - r.born;
            (mouth, w.point_vel(r.body, mouth), if t > 8.0 { 0.0 } else { heat.min(1.0) * (1.3e-4 * exp(-t / 0.3) + 0.12e-4 * exp(-t / 2.0)) })
        }
        Source::Port(i) => {
            let g = &w.guns[i as usize];
            let Some(l) = &g.last else { return (V3::ZERO, V3::ZERO, 0.0) };
            let at = g.pose(w).transform_point(g.breech + V3::Y * 0.006);
            let t = (w.tick - l.tick) as f64 * w.rates.h;
            let open = g.mech.worked().0 < -0.004;
            let much = (1.1e-3 * exp(-t / 0.04) + 0.5e-4 * (g.warm * 0.14).min(1.0) * exp(-t / 4.0)) * if open { 1.0 } else { 0.25 };
            (at, w.point_vel(g.body, at), if much < 4e-6 { 0.0 } else if !g.vented { 1e-12 } else { much })
        }
        Source::Muzzle(i) => {
            let g = &w.guns[i as usize];
            let Some(l) = &g.last else { return (V3::ZERO, V3::ZERO, 0.0) };
            let at = g.pose(w).transform_point(g.nose);
            let t = (w.tick - l.tick) as f64 * w.rates.h;
            // One shot leaves a little smoke in the barrel, a string of them a hot barrel that keeps smoking.
            let warm = (g.warm * 0.14).min(1.0);
            let much = 2.6e-4 * exp(-t / 0.25) + 1.3e-4 * warm * exp(-t / 4.0);
            (at, w.point_vel(g.body, at), if much < 4e-6 { 0.0 } else if t < 0.004 { 1e-12 } else { much })
        }
    }
}

/// What a hit threw off: dust goes into the air here, everything heavier flies on its own.
pub fn settle(w: &mut World, grains: &[failure::Grain], n: V3, rng: &mut failure::Rng) {
    let (mut near, mut far) = (vec![], vec![]);
    for g in grains {
        if g.kind == failure::GrainKind::Spark { w.gas.embers.push(Ember { at: g.pos, v: g.vel, size: 2.0 * g.size, heavy: 7800.0, kelvin: 1500.0 + 700.0 * g.heat, left: 0.001 + 0.2 * g.heat.powi(4) * rng.f(), legs: 0, next: 0 }); }
        else if g.kind != failure::GrainKind::Dust { w.specks.add(w.tick, crate::specks::Speck::from_grain(g, rng)); }
        else if g.vel.dot(n) >= 0.0 { near.push(g); } else { far.push(g); }
    }
    w.gas.burst(w.tick, &near, n);
    w.gas.burst(w.tick, &far, -n);
}

/// The breech opens on a barrel that still holds a little gas, and it comes out where the case does. A hand opens the
/// pump gun so late that its smoke only drifts.
pub fn vent(w: &mut World, at: V3, out: V3, v: V3, gun: u32) {
    let (area, speed) = [(1.5e-4, 22.0), (3.0e-4, 22.0), (2.0e-4, 9.0)][gun.min(2) as usize];
    w.gas.breath(w.tick, at, out, v, area, speed, (0.012, 0.045));
}

/// The blast of a shot sweeps loose dust off what lies near the muzzle.
pub fn sweep(w: &mut World, m: &Muzzle) {
    let gas = m.gas_mass / 0.35e-3;
    let mut rng = Rng::new(w.rng.next());
    let rays = (110.0 * (1.0 - w.gas.clouds.len() as f64 / MOST as f64)).max(20.0);
    for _ in 0..rays as usize {
        let d = toss(&mut rng);
        let Some(r) = w.cast(m.pos, d, 1.9 * pow(gas, 0.4), |_, _| true) else { continue };
        if matches!(w.bodies[r.body as usize].tag, crate::body::Tag::Segment { .. } | crate::body::Tag::Gun(_)) || r.normal.length_squared() < 0.5 { continue; }
        // The brief wind behind the front, against that at a third of a metre. Straight ahead the jet itself blows.
        let gust = (0.35 / r.t.max(0.12)).powi(2) * pow(gas, 0.8) * (0.7 + 0.8 * d.dot(m.dir).max(0.0));
        // What this ray stands for of the face, and the loose dust on it: a building site has some tens of grams a square
        // metre lying on everything level, and little on what stands upright.
        let part = 4.0 * PI * r.t * r.t / (rays * d.dot(r.normal).abs().max(0.25));
        let lies = 0.05 * (0.06 + 0.94 * r.normal.y.max(0.0));
        let area = lies * gust.min(1.6) * part * rng.range(0.3, 1.7);
        if area < 0.4e-4 { continue; }
        let along = (d - r.normal * d.dot(r.normal)).normalize_or_zero();
        let (at, of) = (m.pos + d * r.t + r.normal * 0.004, w.colliders[r.collider as usize].mat);
        // Faint dust makes do with few clouds: they are needed where something is to be seen.
        let n = (area / 0.7e-4).clamp(1.0, 4.0) as usize;
        w.gas.lift(w.tick, at, r.normal, along * (2.8 * gust.min(4.0).sqrt() * rng.range(0.4, 1.3)), (part / PI).sqrt().min(0.25), area, of, n);
    }
}
