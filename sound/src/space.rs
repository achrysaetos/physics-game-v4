//! Where sound goes: image sources, two ears, and the diffuse tail.
//!
//! Each emitter writes its dry signal, split into four bands, to a ring. A reflection is a
//! pair of reads (one per ear) with a gain per band. Bands are fixed in heard frequency, so
//! at 1/100 speed the same four bands sit a hundred times higher in simulated frequency and
//! pick up the absorption that applies there. The head stays at normal speed: interaural
//! delays are counted in heard frames.

use crate::beam::{all_round, beam, LOBES};
use crate::dsp::*;
use crate::materials::{air_db_per_m, Materials};
use crate::room::*;

mod outside;
pub use outside::*;

const EDGES: [f32; 3] = [350.0, 1400.0, 5600.0];
const CENTRES: [f32; 4] = [170.0, 700.0, 2800.0, 10_000.0];
const RING: usize = 1 << 17;
pub const REACH: f64 = 0.2;
const FADE: usize = 1024;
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
}

impl Listener {
    pub fn new(pos: V3, fwd: V3, up: V3) -> Self {
        let fwd = unit(fwd, [1.0, 0.0, 0.0]);
        let right = unit(cross(fwd, up), [0.0, 0.0, 1.0]);
        Listener { pos, fwd, right, up: cross(right, fwd) }
    }
    pub fn far_from(&self, o: &Listener) -> bool {
        len(sub(self.pos, o.pos)) > 0.01 || dot(self.fwd, o.fwd) < 0.9999 || dot(self.up, o.up) < 0.9999
    }
}

#[derive(Clone, Copy)]
struct Tap {
    delay: f64,
    lag: [f32; 2],
    gain: [[f32; 4]; 2],
    lobe: usize,
}

/// Head shadow of a rigid sphere (Brown and Duda) plus a coarse outer-ear cue.
fn head(l: &Listener, d: V3) -> ([f32; 2], [[f32; 4]; 2]) {
    let side = dot(d, l.right).clamp(-1.0, 1.0);
    let front = dot(d, l.fwd);
    let el = dot(d, l.up).clamp(-1.0, 1.0);
    let mut lag = [0.0; 2];
    let mut gain = [[1.0; 4]; 2];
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

pub struct Emitter {
    /// One ring for a thing that sounds the same all round, three for a muzzle.
    rings: Vec<Vec<[f32; 4]>>,
    lp: [[f32; 3]; LOBES + 1],
    /// What leaves in every direction, in pascal at 1 m.
    pub inp: [f32; MAX_BLOCK],
    /// Muzzles only: what leaves to the front, the side and the rear (0 to 60, 60 to 120 and 120 to
    /// 180 degrees from the bore), in pascal at 1 m in the middle of each. Adds to `inp`.
    pub lobes: [[f32; MAX_BLOCK]; LOBES],
    pub pos: V3,
    pub bore: Option<Bore>,
    now: Vec<Tap>,
    next: Vec<Tap>,
    fade: usize,
    /// Gain into the tail, per lobe and band.
    pub send: [[f32; 4]; LOBES],
    /// The same for the tail outdoors, when a place outside is open.
    pub send_out: [[f32; 4]; LOBES],
    /// When and how strongly its sound first reaches house fronts that scatter it, s after the direct sound.
    scatter: Vec<(f64, f32)>,
    /// Longest path counted, s.
    pub reach: f64,
    /// Frames before this one were never written since it woke.
    born: u64,
    pub live: bool,
    pub held: bool,
    pub last_loud: f64,
    pub placed: bool,
    seen: Listener,
    seen_pos: V3,
    seen_scale: f32,
    seen_panes: u32,
    notch: [[f32; 7]; 2],
}

pub struct Scene<'a> {
    pub room: &'a Room,
    pub mats: &'a Materials,
    pub me: Listener,
    pub scale: f32,
    pub sr: f32,
    pub panes: u32,
    pub tail: f32,
    pub outside: Option<&'a Outside>,
}

impl Emitter {
    pub fn new(muzzle: bool) -> Self {
        let l = Listener::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        Emitter {
            rings: vec![vec![[0.0; 4]; RING + MAX_BLOCK]; if muzzle { LOBES } else { 1 }],
            lp: [[0.0; 3]; LOBES + 1],
            inp: [0.0; MAX_BLOCK],
            lobes: [[0.0; MAX_BLOCK]; LOBES],
            pos: [0.0; 3],
            bore: None,
            now: Vec::with_capacity(100),
            next: Vec::with_capacity(100),
            fade: 0,
            send: [[0.0; 4]; LOBES],
            send_out: [[0.0; 4]; LOBES],
            scatter: Vec::new(),
            reach: REACH,
            born: 0,
            live: false,
            held: false,
            last_loud: 0.0,
            placed: false,
            seen: l,
            seen_pos: [0.0; 3],
            seen_scale: 0.0,
            seen_panes: 0,
            notch: [[0.0; 7]; 2],
        }
    }

    pub fn wake(&mut self, pos: V3, bore: Option<Bore>, map: &TimeMap, t: f64) {
        let size = self.size();
        let from = map.index(t - REACH) as u64;
        // A long ring is only cleared where a block may still straddle its start; older frames are not read.
        let most = if size > RING { 4 * MAX_BLOCK } else { size };
        let count = (map.w.saturating_sub(from) as usize + 8).min(most);
        for ring in &mut self.rings {
            for k in 0..count {
                ring[(map.w as usize).wrapping_sub(k + 1) & (size - 1)] = [0.0; 4];
            }
            ring.copy_within(..MAX_BLOCK, size);
        }
        self.born = if size > RING { map.w } else { 0 };
        self.lp = [[0.0; 3]; LOBES + 1];
        self.pos = pos;
        self.bore = bore;
        self.live = true;
        self.placed = false;
        self.last_loud = t;
        self.now.clear();
        self.next.clear();
        self.fade = 0;
        self.notch = [[0.0; 7]; 2];
    }

    fn size(&self) -> usize {
        self.rings[0].len() - MAX_BLOCK
    }
    /// Takes the block the voices wrote, and leaves the inputs empty.
    pub fn write(&mut self, b: &Block, map: &TimeMap, k: &[f32; 3]) {
        let split = |x: f32, lp: &mut [f32; 3]| {
            for j in 0..3 {
                lp[j] += k[j] * (x - lp[j]);
            }
            [lp[0], lp[1] - lp[0], lp[2] - lp[1], x - lp[2]]
        };
        let size = self.size();
        let at = |i: usize| (map.w as usize + i) & (size - 1);
        let mut peak = 0.0f32;
        let muzzle = self.rings.len() > 1;
        for i in 0..b.n {
            let x = self.inp[i];
            peak = peak.max(x.abs());
            let f = split(x, &mut self.lp[0]);
            if !muzzle {
                self.rings[0][at(i)] = f;
                continue;
            }
            for q in 0..LOBES {
                let y = self.lobes[q][i];
                peak = peak.max(y.abs());
                let g = split(y, &mut self.lp[q + 1]);
                self.rings[q][at(i)] = [0, 1, 2, 3].map(|j| f[j] * PLAIN[q][j] + g[j]);
            }
        }
        for ring in &mut self.rings {
            for i in 0..b.n {
                if at(i) < MAX_BLOCK {
                    ring[RING + at(i)] = ring[at(i)];
                }
            }
        }
        self.lp.iter_mut().flatten().filter(|x| x.abs() < 1e-15).for_each(|x| *x = 0.0);
        self.inp[..b.n].fill(0.0);
        if muzzle {
            self.lobes.iter_mut().for_each(|x| x[..b.n].fill(0.0));
        }
        if peak > 1e-6 {
            self.last_loud = b.end();
        }
    }

    pub fn stale(&self, s: &Scene) -> bool {
        self.fade == 0
            && (!self.placed
                || s.me.far_from(&self.seen)
                || len(sub(self.pos, self.seen_pos)) > 0.01
                || (s.scale / self.seen_scale - 1.0).abs() > 0.04
                || s.panes != self.seen_panes)
    }

    pub fn place(&mut self, s: &Scene) {
        let taps = self.taps(s);
        self.seen = s.me;
        self.seen_pos = self.pos;
        self.seen_scale = s.scale;
        self.seen_panes = s.panes;
        if self.placed {
            self.next = taps;
            self.fade = FADE;
        } else {
            self.now = taps;
            self.placed = true;
        }
    }

    fn taps(&mut self, s: &Scene) -> Vec<Tap> {
        if let Some(t) = s.outside.and_then(|o| o.taps(self, s)) {
            return t;
        }
        let room = s.room;
        let f: [f32; 4] = CENTRES.map(|c| c / s.scale);
        let air: [f32; 4] = f.map(|f| air_db_per_m(f) * 0.115_13);
        let mut wall = [[0.0f32; 4]; 6];
        for (i, w) in wall.iter_mut().enumerate() {
            *w = f.map(|f| room.mirror(i, f));
        }
        let me = room.clamp_inside(s.me.pos, 0.05);
        let src = room.clamp_inside(self.pos, 0.01);
        let straight = len(sub(src, me)).max(0.12);
        let shift = (straight / C - 0.04 * s.scale).max(0.0);
        let size = sub(room.hi, room.lo);
        let mut out = Vec::with_capacity(100);
        let mut early = [0.0f32; 4];

        let mut push = |img: V3, mut g: [f32; 4], leave: V3, out: &mut Vec<Tap>| {
            let to = sub(img, me);
            let r = len(to).max(0.12);
            let dir = unit(to, s.me.fwd);
            for b in 0..4 {
                g[b] *= (-air[b] * r).exp() / r;
            }
            let (mut lobe, mut plain) = (0, [1.0; 4]);
            if let Some(a) = self.bore {
                for b in 0..4 {
                    let (l, k) = beam(a.gun, dot(a.dir, leave), f[b]);
                    g[b] *= k;
                    lobe = l;
                }
                plain = PLAIN[lobe];
            }
            let (lag, h) = head(&s.me, dir);
            let gain = [0, 1].map(|e| [0, 1, 2, 3].map(|b| g[b] * h[e][b]));
            let peak = gain.iter().flatten().fold(0.0f32, |a, b| a.max(*b)) * plain[1];
            let first = out.is_empty();
            if !first {
                for b in 0..4 {
                    early[b] += (g[b] * plain[b]).powi(2);
                }
            }
            if first || peak * straight > 2e-3 {
                let delay = (r / C - shift).max(0.0) as f64;
                if first || delay < REACH - 0.01 {
                    out.push(Tap { delay, lag, gain, lobe });
                }
            }
        };

        let direct = room.obstruct(me, src, &f, s.mats, None);
        push(src, direct, unit(sub(me, src), [1.0, 0.0, 0.0]), &mut out);

        if room.open {
            let img = [src[0], -src[1], src[2]];
            let d = unit(sub(me, img), [0.0, 1.0, 0.0]);
            push(img, wall[2], [d[0], -d[1], d[2]], &mut out);
            self.send = [[0.0; 4]; LOBES];
            return out;
        }

        let deep = if self.bore.is_some() { 3 } else { 2 };
        let far = if self.bore.is_some() { 9 } else { 5 };
        for nx in -deep..=deep {
            for ny in -far..=far {
                for nz in -far..=far {
                    let n: [i32; 3] = [nx, ny, nz];
                    let order: i32 = n.iter().map(|k| k.abs()).sum();
                    let flutter = nx == 0 && (ny == 0 || nz == 0);
                    if order == 0 || (order > deep && !flutter) {
                        continue;
                    }
                    let mut g = [1.0f32; 4];
                    let mut img = [0.0; 3];
                    for a in 0..3 {
                        let k = n[a];
                        let x = src[a] - room.lo[a];
                        let odd = k.rem_euclid(2) == 1;
                        img[a] = room.lo[a] + k as f32 * size[a] + if odd { size[a] - x } else { x };
                        let (more, less) = ((k.abs() + 1) / 2, k.abs() / 2);
                        let (lo, hi) = if k > 0 { (less, more) } else { (more, less) };
                        for b in 0..4 {
                            g[b] *= wall[2 * a][b].powi(lo) * wall[2 * a + 1][b].powi(hi);
                        }
                    }
                    let r = len(sub(img, me));
                    if (r / C - shift) as f64 > REACH - 0.01 || g[1] / r * straight < 1.5e-3 {
                        continue;
                    }
                    let mut p = me;
                    let mut d = unit(sub(img, me), [1.0, 0.0, 0.0]);
                    let mut left = r;
                    for hop in 0..order + 1 {
                        let mut t = left;
                        let mut hit = 3;
                        if hop < order {
                            for a in 0..3 {
                                if d[a].abs() > 1e-6 {
                                    let e = if d[a] > 0.0 { room.hi[a] } else { room.lo[a] };
                                    let u = (e - p[a]) / d[a];
                                    if u < t && u > 1e-6 {
                                        t = u;
                                        hit = a;
                                    }
                                }
                            }
                        }
                        let q = add(p, mul(d, t));
                        if order <= 3 {
                            let o = room.obstruct(p, q, &f, s.mats, None);
                            for b in 0..4 {
                                g[b] *= o[b];
                            }
                        }
                        left -= t;
                        p = q;
                        if hit < 3 {
                            d[hit] = -d[hit];
                        }
                    }
                    push(img, g, mul(d, -1.0), &mut out);
                }
            }
        }

        let mut faces = 0;
        for (i, b) in room.blockers.iter().enumerate() {
            let k = (0..3).min_by(|&x, &y| b.h[x].total_cmp(&b.h[y])).unwrap();
            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            if 4.0 * b.h[u] * b.h[v] < 0.7 || !room.standing(b) || faces >= 6 {
                continue;
            }
            let side = |p: V3| dot(sub(p, b.c), b.ax[k]);
            let (ds, dl) = (side(src), side(me));
            if ds * dl <= 0.0 || ds.abs() < b.h[k] || dl.abs() < b.h[k] {
                continue;
            }
            let face = b.h[k] * ds.signum();
            let img = sub(src, mul(b.ax[k], 2.0 * (ds - face)));
            let t = (dl - face) / ((dl - face) + (ds - face));
            let hit = add(me, mul(sub(img, me), t));
            let h = sub(hit, b.c);
            if dot(h, b.ax[u]).abs() > b.h[u] || dot(h, b.ax[v]).abs() > b.h[v] {
                continue;
            }
            let mat = &s.mats.list[b.mat];
            let mass = mat.rho * 2.0 * b.h[k];
            let o1 = room.obstruct(me, hit, &f, s.mats, Some(i));
            let o2 = room.obstruct(hit, src, &f, s.mats, Some(i));
            let g = [0, 1, 2, 3].map(|q| {
                let z = f[q] * mass / 131.0;
                z / (1.0 + z * z).sqrt() * 0.92 * o1[q] * o2[q]
            });
            push(img, g, unit(sub(hit, src), [1.0, 0.0, 0.0]), &mut out);
            faces += 1;
        }

        // The strongest arrivals carry the place; the rest is dense enough to belong to the tail.
        let keep = if self.bore.is_some() { 44 } else { 14 };
        if out.len() > keep {
            let muzzle = self.bore.is_some();
            let plain = |t: &Tap| if muzzle { PLAIN[t.lobe] } else { [1.0; 4] };
            let size = |t: &Tap| (0..4).map(|b| (t.gain[0][b].powi(2) + t.gain[1][b].powi(2)) * plain(t)[b].powi(2)).sum::<f32>();
            out[1..].sort_by(|a, b| size(b).total_cmp(&size(a)));
            for t in out.drain(keep..) {
                for b in 0..4 {
                    early[b] = (early[b] - 0.5 * (t.gain[0][b].powi(2) + t.gain[1][b].powi(2)) * plain(&t)[b].powi(2)).max(0.0);
                }
            }
        }

        for b in 0..4 {
            let t60 = room.rt60(f[b]);
            let share = self.bore.map_or([1.0, 0.0, 0.0], |a| all_round(a.gun, f[b]));
            let all_round = if self.bore.is_some() { (0..LOBES).map(|q| (share[q] * PLAIN[q][b]).powi(2)).sum() } else { 1.0 };
            let whole = 312.0 * t60 / room.volume * all_round * (-13.8 * straight / C / t60).exp();
            let want = (whole - early[b]).max(0.4 * whole);
            let g = (want / all_round * 13.8 * s.tail / t60).sqrt();
            (0..LOBES).for_each(|q| self.send[q][b] = g * share[q]);
        }
        out
    }

    /// Adds this emitter at both ears and feeds the tail.
    pub fn hear(&mut self, b: &Block, map: &TimeMap, acc: &mut [[[f32; 4]; MAX_BLOCK]; 2], near: &mut [[[f32; 4]; MAX_BLOCK]; 2], sr: f32) {
        if self.fade == 0 {
            read_taps(&self.rings, self.born, map, b, &self.now, sr, near, acc);
            return;
        }
        for (taps, w0, dw) in [(&self.now, self.fade as f32 / FADE as f32, -1.0 / FADE as f32), (&self.next, 1.0 - self.fade as f32 / FADE as f32, 1.0 / FADE as f32)] {
            let mut first = [[[0.0f32; 4]; MAX_BLOCK]; 2];
            let mut rest = [[[0.0f32; 4]; MAX_BLOCK]; 2];
            read_taps(&self.rings, self.born, map, b, taps, sr, &mut first, &mut rest);
            for (from, to) in [(&first, &mut *near), (&rest, &mut *acc)] {
                for e in 0..2 {
                    for (i, (o, x)) in to[e][..b.n].iter_mut().zip(&from[e]).enumerate() {
                        let w = (w0 + dw * i as f32).clamp(0.0, 1.0);
                        for k in 0..4 {
                            o[k] += x[k] * w;
                        }
                    }
                }
            }
        }
        self.fade = self.fade.saturating_sub(b.n);
        if self.fade == 0 {
            std::mem::swap(&mut self.now, &mut self.next);
        }
    }

    /// Outer-ear notch on the direct sound: rises from about 6 to 11 kHz with elevation.
    pub fn outer_ear(&mut self, near: &mut [[[f32; 4]; MAX_BLOCK]; 2], n: usize, sr: f32, out: &mut [[f32; MAX_BLOCK]; 2]) {
        let d = unit(sub(self.pos, self.seen.pos), self.seen.fwd);
        let el = dot(d, self.seen.up).clamp(-1.0, 1.0).asin();
        for e in 0..2 {
            let f = (7600.0 + 2700.0 * el + if e == 0 { 260.0 } else { -260.0 }).clamp(5200.0, 0.44 * sr);
            let w = 2.0 * std::f32::consts::PI * f / sr;
            let (sn, cs) = w.sin_cos();
            let (depth, q) = (0.30f32, 2.6f32);
            let al = sn / (2.0 * q);
            let a0 = 1.0 + al;
            let z = &mut self.notch[e];
            let co = [(1.0 + al * depth) / a0, -2.0 * cs / a0, (1.0 - al * depth) / a0, -2.0 * cs / a0, (1.0 - al) / a0];
            for i in 0..n {
                let x: f32 = near[e][i].iter().sum();
                let y = co[0] * x + z[0];
                z[0] = co[1] * x - co[3] * y + z[1];
                z[1] = co[2] * x - co[4] * y;
                out[e][i] += y;
                near[e][i] = [0.0; 4];
            }
            for v in z.iter_mut().take(2) {
                if v.abs() < 1e-15 {
                    *v = 0.0;
                }
            }
        }
    }

    pub fn feed(&self, b: &Block, map: &TimeMap, wait: f64, out: &mut [f32; MAX_BLOCK]) {
        self.feed_by(&self.send, b, map, wait, out);
    }
    fn feed_by(&self, send: &[[f32; 4]; LOBES], b: &Block, map: &TimeMap, wait: f64, out: &mut [f32; MAX_BLOCK]) {
        let d = self.now.first().map(|t| t.delay).unwrap_or(0.0) + wait;
        for (q, ring) in self.rings.iter().enumerate() {
            // Apart in time, so that lobes that carry the same wave add as energy.
            let s = map.span(b, d + 0.0021 * q as f64);
            let send = &send[q];
            for i in 0..b.n {
                let k = (s.i0 + s.step * i as f64) as usize & (self.size() - 1);
                let v = &ring[k];
                out[i] += v[0] * send[0] + v[1] * send[1] + v[2] * send[2] + v[3] * send[3];
            }
        }
    }

    pub fn tap_count(&self) -> usize {
        self.now.len() + if self.fade > 0 { self.next.len() } else { 0 }
    }
    pub fn loudness(&self) -> f32 {
        self.now.first().map(|t| t.gain[0][1].max(t.gain[1][1])).unwrap_or(0.0)
    }
}

type Ears = [[[f32; 4]; MAX_BLOCK]; 2];

/// Adds what every tap reads. The first tap is the direct sound and is kept apart.
#[allow(clippy::too_many_arguments)]
fn read_taps(rings: &[Vec<[f32; 4]>], born: u64, map: &TimeMap, b: &Block, taps: &[Tap], sr: f32, near: &mut Ears, acc: &mut Ears) {
    let Some((direct, rest)) = taps.split_first() else { return };
    let size = rings[0].len() - MAX_BLOCK;
    for e in 0..2 {
        let place = |t: &Tap| {
            let s = map.span(b, t.delay);
            let i0 = s.i0 - (t.lag[e] * sr).round() as f64;
            let heard = map.w as f64 - i0 <= (size - 2 * MAX_BLOCK) as f64 && i0 + 2.0 * MAX_BLOCK as f64 >= born as f64;
            heard.then_some((i0, s, t.gain[e]))
        };
        let slice = |i0: f64, lobe: usize| {
            let at = i0 as usize & (size - 1);
            &rings[lobe][at..at + b.n]
        };
        if let Some((i0, s, g)) = place(direct) {
            if s.whole {
                add_one(&mut near[e][..b.n], slice(i0, direct.lobe), &g);
            } else {
                add_between(&mut near[e][..b.n], &rings[direct.lobe], i0, s.step, &g);
            }
        }
        // Four reads share one pass over the output, which spares most of the loads and stores.
        let mut held: [(f64, usize, [f32; 4]); 4] = [(0.0, 0, [0.0; 4]); 4];
        let mut n = 0;
        let dst = &mut acc[e][..b.n];
        for t in rest {
            let Some((i0, s, g)) = place(t) else { continue };
            if !s.whole {
                add_between(dst, &rings[t.lobe], i0, s.step, &g);
                continue;
            }
            held[n] = (i0, t.lobe, g);
            n += 1;
            if n == 4 {
                add_four(dst, held.map(|h| slice(h.0, h.1)), &held.map(|h| h.2));
                n = 0;
            }
        }
        for h in &held[..n] {
            add_one(dst, slice(h.0, h.1), &h.2);
        }
    }
}

#[inline(always)]
fn add_one(dst: &mut [[f32; 4]], src: &[[f32; 4]], g: &[f32; 4]) {
    for (o, x) in dst.iter_mut().zip(src) {
        for k in 0..4 {
            o[k] += x[k] * g[k];
        }
    }
}

#[inline(always)]
fn add_four(dst: &mut [[f32; 4]], src: [&[[f32; 4]]; 4], g: &[[f32; 4]; 4]) {
    let n = dst.len();
    let [p, q, r, s] = src.map(|x| &x[..n]);
    for i in 0..n {
        for k in 0..4 {
            dst[i][k] += p[i][k] * g[0][k] + q[i][k] * g[1][k] + r[i][k] * g[2][k] + s[i][k] * g[3][k];
        }
    }
}

#[inline(always)]
fn add_between(dst: &mut [[f32; 4]], ring: &[[f32; 4]], i0: f64, step: f64, g: &[f32; 4]) {
    let mask = ring.len() - MAX_BLOCK - 1;
    let base = i0.floor();
    let at = base as usize;
    let lead = i0 - base;
    for (n, o) in dst.iter_mut().enumerate() {
        let p = lead + step * n as f64;
        let i = p as usize;
        let f = (p - i as f64) as f32;
        let (a, c) = (&ring[(at + i) & mask], &ring[(at + i + 1) & mask]);
        for k in 0..4 {
            o[k] += (a[k] + (c[k] - a[k]) * f) * g[k];
        }
    }
}

const LINES: usize = 32;
const LINE_RING: usize = 1 << 18;

/// Diffuse tail: thirty-two delay lines through an orthogonal mix, each losing per pass
/// exactly what its length costs at the room's decay time in that band.
pub struct Tail {
    rings: Vec<Vec<f32>>,
    full: [f64; LINES],
    tau: [f64; LINES],
    lp: [[f32; LINES]; 3],
    g: [[f32; LINES]; 4],
    side_lp: f32,
    scale: f32,
    pub wait: f64,
    last_loud: f64,
}

impl Tail {
    pub fn new() -> Self {
        Tail {
            rings: (0..LINES).map(|_| vec![0.0; LINE_RING + MAX_BLOCK]).collect(),
            full: [0.03; LINES],
            tau: [0.03; LINES],
            lp: [[0.0; LINES]; 3],
            g: [[0.0; LINES]; 4],
            side_lp: 0.0,
            scale: 0.0,
            wait: 0.01,
            last_loud: 0.0,
        }
    }
    pub fn size_to(&mut self, room: &Room) {
        // Together a little over a second in the shop, so modes overlap and none rings alone.
        let hop = (room.mean_free_path() / C) as f64;
        for (i, t) in self.full.iter_mut().enumerate() {
            let jitter = ((i * 13 % 32) as f64 / 32.0 - 0.5) * 0.03;
            *t = (1.15 * 5.2f64.powf(i as f64 / 31.0 + jitter) * hop).max(0.0034 + 0.0002 * i as f64);
        }
        self.wait = hop * 0.55;
        self.scale = 0.0;
    }
    pub fn total(&self) -> f32 {
        self.full.iter().sum::<f64>() as f32
    }
    pub fn clear(&mut self) {
        self.rings.iter_mut().for_each(|r| r.fill(0.0));
        self.lp = [[0.0; LINES]; 3];
        self.side_lp = 0.0;
    }
    pub fn run(&mut self, b: &Block, map: &TimeMap, decay: &dyn Fn(f32) -> f32, scale: f32, k: &[f32; 3], inp: &[f32; MAX_BLOCK], sr: f32, out: &mut [[f32; MAX_BLOCK]; 2]) {
        if (self.scale / scale - 1.0).abs() > 0.03 {
            self.scale = scale;
            let room_for = (LINE_RING - 4 * MAX_BLOCK) as f64 * b.dt;
            for i in 0..LINES {
                let folds = (self.full[i] / room_for).ceil().max(1.0);
                self.tau[i] = self.full[i] / folds;
            }
            for q in 0..4 {
                let t60 = decay(CENTRES[q] / scale) as f64;
                for i in 0..LINES {
                    self.g[q][i] = 10f64.powf(-3.0 * self.tau[i] / t60) as f32;
                }
            }
        }
        let peak = inp[..b.n].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        if peak > 1e-9 {
            self.last_loud = b.t;
        } else if b.t - self.last_loud > 0.15 {
            self.skip(b, map);
            return;
        }
        let mut read = [[0.0f32; LINES]; MAX_BLOCK];
        for i in 0..LINES {
            let s = map.span(b, self.tau[i]);
            if s.whole {
                let at = s.i0 as usize & (LINE_RING - 1);
                for (r, x) in read[..b.n].iter_mut().zip(&self.rings[i][at..at + b.n]) {
                    r[i] = *x;
                }
            } else {
                for (j, r) in read[..b.n].iter_mut().enumerate() {
                    r[i] = read_frac(&self.rings[i], LINE_RING - 1, s.i0 + s.step * j as f64, s.step);
                }
            }
        }
        let ks = pole(430.0, 1.0 / sr);
        let mut top = 0.0f32;
        let mut lp = self.lp;
        let mut d = [[0.0f32; LINES]; 4];
        for i in 0..LINES {
            for q in 0..3 {
                d[q][i] = self.g[q][i] - self.g[q + 1][i];
            }
            d[3][i] = self.g[3][i];
        }
        for (j, v) in read[..b.n].iter_mut().enumerate() {
            for q in 0..3 {
                for i in 0..LINES {
                    lp[q][i] += k[q] * (v[i] - lp[q][i]);
                }
            }
            for i in 0..LINES {
                v[i] = lp[0][i] * d[0][i] + lp[1][i] * d[1][i] + lp[2][i] * d[2][i] + v[i] * d[3][i];
            }
            let (mut mid, mut side) = (0.0, 0.0);
            for c in v.chunks_exact(4) {
                mid += c[0] - c[1] + c[2] - c[3];
                side += c[0] + c[1] - c[2] - c[3];
            }
            self.side_lp += ks * (side - self.side_lp);
            let s = (side - self.side_lp) * 0.125;
            let m = mid * 0.125;
            top = top.max(m.abs());
            out[0][j] += m + s;
            out[1][j] += m - s;
            hadamard(v);
            let x = inp[j] * 0.176_78;
            for (i, y) in v.iter_mut().enumerate() {
                *y += if i & 8 == 0 { x } else { -x };
            }
        }
        self.lp = lp;
        // One line at a time: rings of equal size would fight over the same cache sets.
        let at = map.w as usize & (LINE_RING - 1);
        for (i, ring) in self.rings.iter_mut().enumerate() {
            for (j, v) in read[..b.n].iter().enumerate() {
                let q = (at + j) & (LINE_RING - 1);
                ring[q] = v[i];
                if q < MAX_BLOCK {
                    ring[LINE_RING + q] = v[i];
                }
            }
        }
        if top > 1e-7 {
            self.last_loud = b.t;
        }
    }
    fn skip(&mut self, b: &Block, map: &TimeMap) {
        for r in self.rings.iter_mut() {
            for j in 0..b.n {
                let at = (map.w as usize + j) & (LINE_RING - 1);
                r[at] = 0.0;
                if at < MAX_BLOCK {
                    r[LINE_RING + at] = 0.0;
                }
            }
        }
    }
}

#[inline(always)]
fn hadamard(v: &mut [f32; LINES]) {
    let mut h = LINES / 2;
    while h > 0 {
        let mut i = 0;
        while i < LINES {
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

pub fn band_poles(sr: f32) -> [f32; 3] {
    EDGES.map(|f| pole(f, 1.0 / sr))
}
