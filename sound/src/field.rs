//! The sound of the room itself: what the walls scatter, and the tail that grows out of it.
//!
//! The walls are cut into thirty-two patches. Every emitter sends to each patch what falls on
//! it; the rough part of that leaves again in all directions, a little spread in time. What mirrors
//! instead is heard as images (see `space.rs`) until it, too, has been scattered: that share enters
//! through `late`, at the time and strength the emitter works out. Behind the patches thirty-two
//! delay lines keep the sound going round, each pass losing what the room takes in that time.
//! The listener hears every patch from where it is, so ends, sides and nearness come by themselves.

use crate::beam::LOBES;
use crate::dsp::*;
use crate::materials::air_db_per_m;
use crate::room::*;
use crate::space::*;

pub const NODES: usize = 32;
/// Ways into the late field, by lobe and step of time. What is sent twice at different times has to go
/// different ways, or the whole tail carries the colour of that one pair of times.
pub const GATES: usize = LOBES * STEPS.len();
const LINE: usize = 1 << 16;
const SMEAR: usize = 1 << 13;
const GROUPS: usize = NODES / 4;
/// How far apart in path the parts of one patch lie, against its side.
const SPREAD: f32 = 1.3;
/// Share of the lowest band that both ears hear alike.
const ALIKE: f32 = 0.8;
/// How much later one ear may hear a patch than the other, s of what is heard.
const WIDE: f32 = 0.004;
type Row = [f32; NODES];
type Strip = [f32; MAX_BLOCK];

/// What the walls and the air do to each band at the present speed of time.
#[derive(Clone, Copy, Default)]
pub struct Bands {
    pub f: [f32; 4],
    /// Amplitude left after a mirror reflection, by face.
    pub mirror: [[f32; 4]; 6],
    /// Power a face returns, and how much of it in all directions, of what falls on it.
    pub back: [[f32; 4]; 6],
    pub spread: [[f32; 4]; 6],
    /// Amplitude lost per metre, in nepers, in air.
    pub air: [f32; 4],
    /// The same for the loose things that stand about.
    pub thicket: [f32; 4],
    /// Decay rate of the room's energy, 1/s.
    pub decay: [f32; 4],
    /// What a band needs on its way into the late field to come out as strong as the others.
    pub lift: [f32; 4],
}

pub struct Field {
    pub patches: [Patch; NODES],
    pub bands: Bands,
    /// Seconds between two reflections, on average.
    pub hop: f32,
    /// What falls on each patch in this block.
    pub inbox: Box<[Strip; NODES]>,
    /// What joins the diffuse sound in this block, by gate and band.
    pub late: [[Strip; 4]; GATES],
    lines: Vec<Ring>,
    smear: Vec<Vec<f32>>,
    late_ring: Vec<Ring>,
    /// Length of each line, when it takes from `late`, and the spread of a patch, at full speed.
    tau: [f64; NODES],
    join: [[f64; NODES]; GATES],
    apart: [[f64; NODES]; 2],
    /// Share of those lengths in use: slowed far enough, they would outgrow the rings.
    short: f64,
    was_short: f64,
    keep: [Row; 4],
    /// One-pole weights of the band edges inside the lines, which sit where the losses bend.
    edge: [f32; 3],
    join_gain: [Row; GATES],
    in_gain: [Row; 4],
    lp: [Row; 6],
    lp_in: [Row; 3],
    lp_late: [Split; GATES],
    pub ears: [Path; NODES],
    left: i64,
    /// Solid angle of each patch at the listener, and the mean time sound takes from there.
    pub seen: Row,
    pub reach: f32,
    /// Mean time that the spread of the patches adds.
    pub lag: f32,
    scale: f32,
    stamp: u32,
    quiet: u64,
}

impl Field {
    pub fn new(room: &Room) -> Self {
        let ring = |n: usize| vec![0.0f32; n + GUARD];
        let mut f = Field {
            patches: room.patches(),
            bands: Bands::default(),
            hop: 0.01,
            inbox: Box::new([[0.0; MAX_BLOCK]; NODES]),
            late: [[[0.0; MAX_BLOCK]; 4]; GATES],
            lines: (0..NODES).map(|_| Ring::new(LINE)).collect(),
            smear: (0..2 * NODES).map(|_| ring(SMEAR)).collect(),
            late_ring: (0..GATES).map(|_| Ring::new(LINE)).collect(),
            tau: [0.03; NODES],
            join: [[0.0; NODES]; GATES],
            apart: [[0.0; NODES]; 2],
            short: 1.0,
            was_short: 1.0,
            keep: [[0.0; NODES]; 4],
            edge: [0.1; 3],
            join_gain: [[0.0; NODES]; GATES],
            in_gain: [[0.0; NODES]; 4],
            lp: [[0.0; NODES]; 6],
            lp_in: [[0.0; NODES]; 3],
            lp_late: [Split::default(); GATES],
            ears: [Path::default(); NODES],
            left: 0,
            seen: [0.0; NODES],
            reach: 0.01,
            lag: 0.0,
            scale: 0.0,
            stamp: 0,
            quiet: LINE as u64,
        };
        f.size_to(room);
        f
    }

    /// Lays the patches and lines out for a room.
    pub fn size_to(&mut self, room: &Room) {
        self.patches = room.patches();
        self.hop = room.mean_free_path() / C;
        let hop = self.hop as f64;
        let longest = [250.0, 500.0, 1000.0, 2000.0].iter().map(|f| room.rt60(*f)).fold(0.0, f32::max) as f64;
        // Long enough together that the modes of the lines overlap and none is heard alone.
        let mean = (0.055 * longest).clamp(2.5 * hop, 14.0 * hop).max(0.012);
        let (a, b) = (0.45 * mean, 1.55 * mean);
        // Times at random, one in each of as many equal steps: evenly spaced ones would sing.
        let mut rng = Rng::new(0x5eed);
        for i in 0..NODES {
            // Neighbours get unlike lengths.
            let k = ((i as u32).reverse_bits() >> 27) as f64;
            self.tau[i] = a + (b - a) * (k + rng.uni() as f64) / NODES as f64;
            // Lines that had been fed forever would return at these times: joining there gives an
            // even flow from the first moment instead of a wait for the shortest line.
            for join in &mut self.join {
                let u = (k + rng.uni() as f64) / NODES as f64 * mean;
                join[i] = if u < a { u } else { b - ((b - a).powi(2) - 2.0 * (b - a) * (u - a)).max(0.0).sqrt() };
            }
            // Coarse parts for the first return, finer ones for what goes round.
            let member = i / GROUPS;
            let part = member as f64 * 0.3 - 0.25 + 0.3 * rng.uni() as f64;
            let whole = (SPREAD * self.patches[i].area.sqrt() / C) as f64;
            for (apart, share) in self.apart.iter_mut().zip([0.8, 0.27]) {
                apart[i] = if member == 0 { 0.0 } else { part * share * whole };
            }
        }
        self.scale = 0.0;
        self.left = 0;
    }

    pub fn clear(&mut self) {
        self.lines.iter_mut().for_each(Ring::clear);
        self.late_ring.iter_mut().for_each(Ring::clear);
        self.smear.iter_mut().for_each(|r| r.fill(0.0));
        self.lp = [[0.0; NODES]; 6];
        self.lp_in = [[0.0; NODES]; 3];
        self.lp_late = [Split::default(); GATES];
        self.quiet = LINE as u64;
        self.left = 0;
    }

    /// Fits losses to the present speed of time and the state of the panes.
    fn tune(&mut self, s: &Now) {
        if (self.scale / s.scale - 1.0).abs() < 0.03 && self.stamp == s.panes {
            return;
        }
        self.scale = s.scale;
        self.stamp = s.panes;
        let room = s.room;
        let b = &mut self.bands;
        b.f = CENTRES.map(|c| c / s.scale);
        b.air = b.f.map(|f| air_db_per_m(f) * 0.115_13);
        b.thicket = b.f.map(|f| 0.5 * room.thicket(f));
        b.decay = b.f.map(|f| 13.8 / room.rt60(f));
        for i in 0..6 {
            for k in 0..4 {
                let (back, rough) = (1.0 - room.absorption(i, b.f[k]).min(0.99), room.scattering(i, b.f[k]));
                b.back[i][k] = back;
                b.mirror[i][k] = (back * (1.0 - rough)).sqrt();
                b.spread[i][k] = back * rough;
            }
        }
        if room.open {
            return;
        }
        let dt = (s.scale / s.sr) as f64;
        let longest = self.tau.iter().fold(0.0, |a: f64, x| a.max(*x));
        self.short = ((LINE - 4 * MAX_BLOCK) as f64 * dt / longest).min(1.0);
        // The spread of the patches is part of the way round.
        let extra = self.spread_scale(dt) * self.apart.iter().flatten().sum::<f64>() / NODES as f64;
        self.lag = extra as f32;
        let round = self.short * self.tau.iter().sum::<f64>() / NODES as f64 + extra;
        let edges = bends(s.scale);
        self.edge = edges.map(|f| pole(f, 1.0 / s.sr));
        let rate = fit_decay(room, s.scale, s.sr, round as f32, edges);
        let flow = 4.0 * std::f32::consts::PI * round as f32 / self.hop;
        // It joins ahead of a line's losses, which are meant for the whole length of the line.
        let ahead = round - self.short * self.join.iter().flatten().sum::<f64>() / (GATES * NODES) as f64;
        self.bands.lift = self.bands.decay.map(|r| (0.5 * (r - self.bands.decay[1]) * ahead as f32).exp().min(20.0));
        let area = room.surface / NODES as f32;
        for i in 0..NODES {
            let tau = (self.tau[i] * self.short + extra) as f32;
            let p = &self.patches[i];
            for k in 0..4 {
                self.keep[k][i] = (-0.5 * rate[k] * tau).exp();
                self.in_gain[k][i] = (self.bands.spread[p.face][k] * area / p.area).sqrt();
            }
            for (q, g) in self.join_gain.iter_mut().enumerate() {
                let early = (self.join[q][i] * self.short) as f32 - tau;
                let sign = if mix((NODES * q + i) as u64) & 1 == 0 { 1.0 } else { -1.0 };
                g[i] = sign * (flow / NODES as f32).sqrt() * (-0.5 * self.bands.decay[1] * early).exp().clamp(0.2, 5.0);
            }
        }
    }

    /// Keeps up with time, panes and the listener. Goes before the emitters, which ask what is seen.
    pub fn look(&mut self, s: &Now, n: usize) {
        self.tune(s);
        self.left -= n as i64;
        if !s.room.open && (self.left <= 0 || s.snap) {
            self.steer(s);
            self.left = RAMP as i64;
        }
    }

    /// Slowed far enough, the spread of the patches would outgrow its rings.
    fn spread_scale(&self, dt: f64) -> f64 {
        let most = self.apart.iter().flatten().fold(1e-9, |a: f64, x| a.max(*x));
        ((SMEAR - 4 * MAX_BLOCK) as f64 * dt / most).min(1.0)
    }

    /// Sets the course of every patch to both ears for the next few milliseconds.
    fn steer(&mut self, s: &Now) {
        let area = s.room.surface / NODES as f32;
        let cap = (LINE - 8 * MAX_BLOCK) as f64 * (s.scale / s.sr) as f64;
        for (i, ear) in self.ears.iter_mut().enumerate() {
            let late = WIDE * s.sr * ((i as u32).reverse_bits() >> 28) as f32 / 15.0;
            ear.wide = if i < 16 { [late, 0.0] } else { [0.0, late] };
        }
        let far = self.patches.iter().map(|p| len(sub(p.c, s.me.pos))).fold(0.0, f32::max) as f64 / C as f64;
        let fold = (cap / far).min(1.0);
        let (mut sum, mut whole) = (0.0, 0.0);
        for i in 0..NODES {
            let p = &self.patches[i];
            let to = sub(p.c, s.me.pos);
            let r = len(to).max(0.3);
            self.seen[i] = p.seen_from(s.me.pos);
            sum += self.seen[i] * r / C;
            whole += self.seen[i];
            let open = s.room.obstruct(s.me.pos, add(p.c, mul(p.n, 0.05)), &self.bands.f, s.mats, None);
            let g = (self.seen[i] / (std::f32::consts::PI * area)).sqrt();
            let mut g = [0, 1, 2, 3].map(|k| g * open[k] * (-self.bands.air[k] * r).exp());
            g[0] *= (1.0 - ALIKE).sqrt();
            self.ears[i].aim(s, (r / C) as f64 * fold, unit(to, s.me.fwd), [g; 2], s.snap);
        }
        self.reach = sum / whole.max(1e-3);
    }

    /// Plays one block of the room: takes what the emitters sent, adds at both ears.
    pub fn run(&mut self, b: &Block, map: &TimeMap, k: &[f32; 3], mix: &mut [Mixer; 2], ears: &mut Ears) {
        let n = b.n;
        let loud = |x: &[f32]| x.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let peak = self.inbox.iter().chain(self.late.iter().flatten()).fold(0.0f32, |a, x| a.max(loud(&x[..n])));
        if peak > 1e-8 {
            self.quiet = 0;
        }
        let at = map.w as usize;
        if self.quiet >= LINE as u64 {
            return;
        }
        if self.quiet > (0.2 / b.dt) as u64 {
            // Nothing left to hear: run on with silence until the rings hold nothing else.
            let zero = [0.0; MAX_BLOCK];
            self.lines.iter_mut().chain(&mut self.late_ring).for_each(|r| r.write(at, &zero[..n]));
            for r in self.smear.iter_mut() {
                store(r, SMEAR, at, &zero[..n]);
            }
            self.quiet += n as u64;
            return;
        }
        for ((x, z), ring) in self.late.iter().zip(&mut self.lp_late).zip(&mut self.late_ring) {
            let mut mono = [0.0; MAX_BLOCK];
            z.join(x, k, &mut mono[..n]);
            ring.write(at, &mono[..n]);
        }

        let (was, now) = (self.was_short, self.short);
        self.was_short = now;
        // A line shorter than a block would read what is not written yet.
        let least = (MAX_BLOCK + 8) as f64 * b.dt;
        let mut x = [[0.0f32; MAX_BLOCK]; NODES];
        let mut tap = [0.0f32; MAX_BLOCK];
        for i in 0..NODES {
            read(&self.lines[i].x, LINE, b, map, ((self.tau[i] * was).max(least), (self.tau[i] * now).max(least)), &mut x[i][..n]);
            for q in 0..GATES {
                let (ring, d) = (&self.late_ring[q], (self.join[q][i] * was, self.join[q][i] * now));
                if ring.silent(map.index(b.t - d.0), map.index(b.end() - d.1)) {
                    continue;
                }
                read(&ring.x, LINE, b, map, d, &mut tap[..n]);
                let g = self.join_gain[q][i];
                for (a, t) in x[i][..n].iter_mut().zip(&tap) {
                    *a += t * g;
                }
            }
        }
        // What has been round once is spread twice, what comes straight from a wall only once.
        let spread = self.spread_scale(b.dt);
        let (once, again) = self.smear.split_at_mut(NODES);
        smear(&mut x, &self.apart[1].map(|a| a * spread), again, b, map);
        let mut v = [[0.0f32; NODES]; MAX_BLOCK];
        turn(&x, &mut v, n);
        let mut w = [[0.0f32; NODES]; MAX_BLOCK];
        turn(&self.inbox, &mut w, n);
        let edges = |g: &[Row; 4]| {
            let mut d = *g;
            for q in 0..3 {
                (0..NODES).for_each(|i| d[q][i] = g[q][i] - g[q + 1][i]);
            }
            d
        };
        let (keep, fresh) = (edges(&self.keep), edges(&self.in_gain));
        let (mut lp, mut li, edge) = (self.lp, self.lp_in, self.edge);
        for (v, w) in v[..n].iter_mut().zip(&w) {
            for q in 0..3 {
                for i in 0..NODES {
                    lp[q][i] += edge[q] * (v[i] - lp[q][i]);
                    lp[q + 3][i] += edge[q] * (lp[q][i] - lp[q + 3][i]);
                    li[q][i] += k[q] * (w[i] - li[q][i]);
                }
            }
            for i in 0..NODES {
                v[i] = lp[3][i] * keep[0][i] + lp[4][i] * keep[1][i] + lp[5][i] * keep[2][i] + v[i] * keep[3][i];
            }
            hadamard(v);
            for i in 0..NODES {
                v[i] += li[0][i] * fresh[0][i] + li[1][i] * fresh[1][i] + li[2][i] * fresh[2][i] + w[i] * fresh[3][i];
            }
        }
        for z in lp.iter_mut().chain(&mut li).flatten() {
            if z.abs() < 1e-15 {
                *z = 0.0;
            }
        }
        (self.lp, self.lp_in) = (lp, li);
        back(&v, &mut x, n);
        smear(&mut x, &self.apart[0].map(|a| a * spread), once, b, map);
        let mut top = 0.0f32;
        for i in 0..NODES {
            top = top.max(loud(&x[i][..n]));
            self.lines[i].write(at, &x[i][..n]);
        }
        self.quiet = if top.max(peak) > 1e-8 { 0 } else { self.quiet + n as u64 };
        // Deep tones reach both ears alike from all of a patch, the rest from other parts of it to each.
        let mut deep = [0.0; MAX_BLOCK];
        for i in 0..NODES {
            self.ears[i].centre(&self.lines[i], b, map, &mut deep[..n]);
            self.ears[i].hear(&self.lines[i], b, map, mix, ears);
        }
        for ear in ears.iter_mut() {
            ear[0].iter_mut().zip(&deep).for_each(|(o, x)| *o += x * (ALIKE / (1.0 - ALIKE)).sqrt());
        }
        self.inbox.iter_mut().for_each(|x| x[..n].fill(0.0));
        self.late.iter_mut().flatten().for_each(|x| x[..n].fill(0.0));
    }
}

/// Writes a block at frame `at`, with the first frames repeated past the end so reads need no wrap.
pub fn store(ring: &mut [f32], size: usize, at: usize, x: &[f32]) {
    let i = at & (size - 1);
    let first = x.len().min(size - i);
    ring[i..i + first].copy_from_slice(&x[..first]);
    ring[..x.len() - first].copy_from_slice(&x[first..]);
    if i < GUARD || first < x.len() {
        ring.copy_within(..GUARD, size);
    }
    // Reads that start a frame early may start at the last one.
}

/// Reads a block at a delay in simulated seconds that goes from `d.0` to `d.1`.
/// At a steady speed of time it reads whole frames.
pub fn read(ring: &[f32], size: usize, b: &Block, map: &TimeMap, d: (f64, f64), out: &mut [f32]) {
    let s = map.span(b, d.0);
    if s.whole && d.0 == d.1 {
        let i = s.i0 as usize & (size - 1);
        out.copy_from_slice(&ring[i..i + out.len()]);
        return;
    }
    let (p, q) = (map.index(b.t - d.0), map.index(b.end() - d.1));
    glide(ring, size, p, (q - p) / b.n as f64, out);
}

/// Heard frequencies at which the decay changes slope: at full speed walls rule and air takes the
/// top, slowed down air takes over from ever lower.
fn bends(scale: f32) -> [f32; 3] {
    const AT: [(f32, [f32; 3]); 5] = [(1.0, [300.0, 3000.0, 10_000.0]), (0.3, [120.0, 1000.0, 3000.0]), (0.1, [120.0, 350.0, 700.0]), (0.03, [80.0, 180.0, 350.0]), (0.01, [80.0, 200.0, 400.0])];
    let i = AT[1..4].iter().take_while(|a| scale < a.0).count();
    let (a, b) = (AT[i], AT[i + 1]);
    let u = ((scale / a.0).ln() / (b.0 / a.0).ln()).clamp(0.0, 1.0);
    [0, 1, 2].map(|k| a.1[k] * (b.1[k] / a.1[k]).powf(u))
}

/// Loses in each band what the room takes in a second, so that the filter in the lines, whose bands
/// overlap, comes out at the wanted decay all along the range and not only at the band centres.
fn fit_decay(room: &Room, scale: f32, sr: f32, tau: f32, edges: [f32; 3]) -> [f32; 4] {
    let k = edges.map(|f| pole(f, 1.0 / sr));
    let [a, b, c] = edges;
    let mid = [0.5 * a, (a * b).sqrt(), (b * c).sqrt(), (1.6 * c).min(0.4 * sr)];
    let at: Vec<f32> = (0..17).map(|i| 63.0 * 2f32.powf(0.5 * i as f32)).filter(|f| *f < 0.42 * sr).collect();
    let want: Vec<f64> = at.iter().map(|f| (13.8 / room.rt60(f / scale)) as f64).collect();
    // Complex response of each band at each frequency.
    let bands: Vec<[(f64, f64); 4]> = at
        .iter()
        .map(|f| {
            let w = 2.0 * std::f64::consts::PI * (*f / sr) as f64;
            let low = k.map(|k| {
                let (a, k) = (1.0 - k as f64, k as f64);
                let (re, im) = (1.0 - a * w.cos(), a * w.sin());
                let m = k / (re * re + im * im);
                let h = (re * m, -im * m);
                (h.0 * h.0 - h.1 * h.1, 2.0 * h.0 * h.1)
            });
            let less = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0, a.1 - b.1);
            [low[0], less(low[1], low[0]), less(low[2], low[1]), less((1.0, 0.0), low[2])]
        })
        .collect();
    let tau = 0.5 * tau as f64;
    let mut r = mid.map(|c| (13.8 / room.rt60(c / scale)) as f64);
    for _ in 0..6 {
        let mut a = [[0.0f64; 5]; 4];
        for (h, want) in bands.iter().zip(&want) {
            let g = r.map(|r| (-r * tau).exp());
            let (re, im) = (0..4).fold((0.0, 0.0), |s, q| (s.0 + g[q] * h[q].0, s.1 + g[q] * h[q].1));
            let m = re * re + im * im;
            let got = -0.5 * m.ln() / tau;
            let slope: Vec<f64> = (0..4).map(|q| g[q] * (h[q].0 * re + h[q].1 * im) / m / want).collect();
            for p in 0..4 {
                for q in 0..4 {
                    a[p][q] += slope[p] * slope[q];
                }
                a[p][4] += slope[p] * (want - got) / want;
            }
        }
        for p in 0..4 {
            // A band is not to stray far from its own value to mend a slope it can hardly reach.
            a[p][p] += 0.02 / (r[p] * r[p]);
        }
        for p in 0..4 {
            for q in 0..4 {
                if q != p {
                    let m = a[q][p] / a[p][p];
                    (p..5).for_each(|c| a[q][c] -= m * a[p][c]);
                }
            }
        }
        for p in 0..4 {
            r[p] = (r[p] + a[p][4] / a[p][p]).clamp(0.4 * r[p], 2.5 * r[p]);
        }
    }
    r.map(|r| r as f32)
}

#[inline(always)]
fn hadamard(v: &mut Row) {
    let mut h = NODES / 2;
    while h > 0 {
        let mut i = 0;
        while i < NODES {
            for j in i..i + h {
                let (a, b) = (v[j], v[j + h]);
                v[j] = a + b;
                v[j + h] = a - b;
            }
            i += 2 * h;
        }
        h /= 2;
    }
    v.iter_mut().for_each(|x| *x *= 0.176_776_7);
}

/// Spreads each signal over four times, without loss or colour: mixed in fours, held apart, mixed again.
fn smear(x: &mut [Strip; NODES], apart: &[f64; NODES], rings: &mut [Vec<f32>], b: &Block, map: &TimeMap) {
    quads(x, b.n);
    for i in GROUPS..NODES {
        store(&mut rings[i], SMEAR, map.w as usize, &x[i][..b.n]);
        read(&rings[i], SMEAR, b, map, (apart[i], apart[i]), &mut x[i][..b.n]);
    }
    quads(x, b.n);
}

/// Mixes each patch with the three others of its group, without loss.
fn quads(x: &mut [Strip; NODES], n: usize) {
    let (p, q) = x.split_at_mut(2 * GROUPS);
    let ((a, b), (c, d)) = (p.split_at_mut(GROUPS), q.split_at_mut(GROUPS));
    for g in 0..GROUPS {
        let (a, b, c, d) = (&mut a[g][..n], &mut b[g][..n], &mut c[g][..n], &mut d[g][..n]);
        for i in 0..n {
            let (s, t, u, v) = (a[i] + b[i], a[i] - b[i], c[i] + d[i], c[i] - d[i]);
            a[i] = 0.5 * (s + u);
            b[i] = 0.5 * (t + v);
            c[i] = 0.5 * (s - u);
            d[i] = 0.5 * (t - v);
        }
    }
}

fn turn(x: &[Strip; NODES], v: &mut [Row; MAX_BLOCK], n: usize) {
    for q in (0..NODES).step_by(4) {
        for (i, v) in v[..n].iter_mut().enumerate() {
            v[q] = x[q][i];
            v[q + 1] = x[q + 1][i];
            v[q + 2] = x[q + 2][i];
            v[q + 3] = x[q + 3][i];
        }
    }
}

fn back(v: &[Row; MAX_BLOCK], x: &mut [Strip; NODES], n: usize) {
    for q in (0..NODES).step_by(4) {
        let [a, b, c, d] = &mut x[q..q + 4] else { return };
        for (i, v) in v[..n].iter().enumerate() {
            a[i] = v[q];
            b[i] = v[q + 1];
            c[i] = v[q + 2];
            d[i] = v[q + 3];
        }
    }
}
