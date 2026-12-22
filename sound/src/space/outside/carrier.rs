//! How the places outside hear an emitter of the engine: its signal again, split into four bands, in a ring long enough
//! for the houses opposite, read by a list of taps that fades over to the next as things move. The shop's own echo is
//! `field.rs` and `space.rs`; a carrier is silent as long as both the sound and the ear are in there.

use super::*;

const RING: usize = 1 << 17;
/// Ring of a muzzle: 11 s heard, so at 1/100 speed the houses opposite still answer.
const LONG_RING: usize = 1 << 19;
const FADE: usize = 1024;
/// Frames in which a carrier comes and goes as the ear or the sound passes the shop's front.
const CROSS: f32 = 960.0;
const QUIET: Ears = [[[0.0; 4]; MAX_BLOCK]; 2];

/// Two ears, one block, four bands.
pub type Ears = [[[f32; 4]; MAX_BLOCK]; 2];

#[derive(Clone, Copy)]
pub struct Tap {
    pub delay: f64,
    pub lag: [f32; 2],
    pub gain: [[f32; 4]; 2],
    pub lobe: usize,
}

pub struct Carrier {
    /// One ring for a thing that sounds the same all round, three for a muzzle.
    pub rings: Vec<Vec<[f32; 4]>>,
    lp: [[f32; 3]; LOBES + 1],
    pub pos: V3,
    pub bore: Option<Bore>,
    pub now: Vec<Tap>,
    next: Vec<Tap>,
    fade: usize,
    /// Gain into the shop's tail, per lobe and band, for what comes in or goes out through its front.
    pub send: [[f32; 4]; LOBES],
    /// The same for the tail outdoors.
    pub send_out: [[f32; 4]; LOBES],
    /// When and how strongly its sound first reaches house fronts that scatter it, s after the direct sound.
    pub scatter: Vec<(f64, f32)>,
    /// Longest path counted, s.
    pub reach: f64,
    /// Frames before this one were never written since it woke.
    pub born: u64,
    pub live: bool,
    /// The sound is in the shop; the ear is too.
    pub within: bool,
    pub home: bool,
    last_loud: f64,
    placed: bool,
    /// How much of it is let through: 1 with a way outdoors, 0 with both in the shop, gliding.
    lift: f32,
    seen: Listener,
    seen_pos: V3,
    seen_scale: f32,
    seen_panes: u32,
    notch: [[f32; 7]; 2],
}

impl Carrier {
    pub fn new(muzzle: bool) -> Self {
        let l = Listener::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        Carrier {
            rings: if muzzle { vec![vec![[0.0; 4]; LONG_RING + MAX_BLOCK]; LOBES] } else { vec![vec![[0.0; 4]; RING + MAX_BLOCK]] },
            lp: [[0.0; 3]; LOBES + 1],
            pos: [0.0; 3],
            bore: None,
            now: Vec::with_capacity(100),
            next: Vec::with_capacity(100),
            fade: 0,
            send: [[0.0; 4]; LOBES],
            send_out: [[0.0; 4]; LOBES],
            scatter: Vec::new(),
            reach: FAR,
            born: 0,
            live: false,
            within: true,
            home: true,
            last_loud: 0.0,
            placed: false,
            lift: 0.0,
            seen: l,
            seen_pos: [0.0; 3],
            seen_scale: 0.0,
            seen_panes: 0,
            notch: [[0.0; 7]; 2],
        }
    }

    pub fn muzzle(&self) -> bool {
        self.rings.len() > 1
    }

    /// Follows an emitter that sounds, from the first block on.
    pub fn take(&mut self, e: &Emitter, b: &Block, map: &TimeMap, k: &[f32; 3]) {
        (self.pos, self.bore) = (e.pos, e.bore);
        if !self.live {
            self.wake(map, b.t);
        }
        self.write(e, b, map, k);
    }

    fn wake(&mut self, map: &TimeMap, t: f64) {
        let size = self.size();
        let from = map.index(t - FAR) as u64;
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
        self.live = true;
        self.last_loud = t;
        self.notch = [[0.0; 7]; 2];
        self.leap();
    }

    /// Forgets every way: the next look at the scene places all anew.
    pub fn leap(&mut self) {
        self.placed = false;
        self.now.clear();
        self.next.clear();
        self.fade = 0;
    }

    /// True once the last echo of what it sent has come by.
    pub fn done(&self, t: f64) -> bool {
        t - self.last_loud > self.reach
    }

    pub fn size(&self) -> usize {
        self.rings[0].len() - MAX_BLOCK
    }
    /// Takes the block the voices wrote.
    pub fn write(&mut self, from: &Emitter, b: &Block, map: &TimeMap, k: &[f32; 3]) {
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
            let x = from.inp[i];
            peak = peak.max(x.abs());
            let f = split(x, &mut self.lp[0]);
            if !muzzle {
                self.rings[0][at(i)] = f;
                continue;
            }
            for q in 0..LOBES {
                let y = from.lobes[q][i];
                peak = peak.max(y.abs());
                let g = split(y, &mut self.lp[q + 1]);
                self.rings[q][at(i)] = [0, 1, 2, 3].map(|j| f[j] * PLAIN[q][j] + g[j]);
            }
        }
        for ring in &mut self.rings {
            for i in 0..b.n {
                if at(i) < MAX_BLOCK {
                    ring[size + at(i)] = ring[at(i)];
                }
            }
        }
        self.lp.iter_mut().flatten().filter(|x| x.abs() < 1e-15).for_each(|x| *x = 0.0);
        if peak > 1e-6 {
            self.last_loud = b.end();
        }
    }

    pub fn fresh(&self) -> bool {
        !self.placed
    }
    pub fn stale(&self, s: &Now) -> bool {
        let moved = |a: &Listener, b: &Listener| len(sub(a.pos, b.pos)) > 0.01 || dot(a.fwd, b.fwd) < 0.9999 || dot(a.up, b.up) < 0.9999;
        self.fade == 0 && (!self.placed || moved(&s.me, &self.seen) || len(sub(self.pos, self.seen_pos)) > 0.01 || (s.scale / self.seen_scale - 1.0).abs() > 0.04 || s.panes != self.seen_panes)
    }

    /// Takes up the ways found from where all is now. None keeps the last ones to fade out by.
    pub fn place(&mut self, s: &Now, taps: Option<Vec<Tap>>) {
        (self.seen, self.seen_pos, self.seen_scale, self.seen_panes) = (s.me, self.pos, s.scale, s.panes);
        let first = !self.placed;
        self.placed = true;
        let apart = taps.is_some();
        if first {
            self.lift = apart as u8 as f32;
        }
        let Some(taps) = taps else { return };
        if first || self.now.is_empty() {
            (self.now, self.fade) = (taps, 0);
        } else {
            (self.next, self.fade) = (taps, FADE);
        }
    }

    /// True when some of it is heard by a way that leads outdoors. Adds that at both ears.
    pub fn sound(&mut self, b: &Block, map: &TimeMap, s: &Now, acc: &mut Ears, out: &mut [[f32; MAX_BLOCK]; 2]) -> bool {
        let apart = !(self.within && self.home);
        let from = self.lift;
        self.lift = (from + if apart { b.n as f32 } else { -(b.n as f32) } / CROSS).clamp(0.0, 1.0);
        if from == 0.0 && self.lift == 0.0 {
            self.now.clear();
            self.fade = 0;
            return false;
        }
        let mut near = QUIET;
        if from == 1.0 && self.lift == 1.0 {
            self.hear(b, map, acc, &mut near, s.sr);
        } else {
            let mut rest = QUIET;
            self.hear(b, map, &mut rest, &mut near, s.sr);
            for (i, u) in (0..b.n).map(|i| (i, from + (self.lift - from) * i as f32 / b.n as f32)) {
                for e in 0..2 {
                    (0..4).for_each(|k| acc[e][i][k] += rest[e][i][k] * u);
                    near[e][i].iter_mut().for_each(|x| *x *= u);
                }
            }
        }
        self.outer_ear(&mut near, b.n, s.sr, out);
        true
    }

    /// Adds what comes by this block at both ears.
    fn hear(&mut self, b: &Block, map: &TimeMap, acc: &mut Ears, near: &mut Ears, sr: f32) {
        if self.fade == 0 {
            read_taps(&self.rings, self.born, map, b, &self.now, sr, near, acc);
            return;
        }
        for (taps, w0, dw) in [(&self.now, self.fade as f32 / FADE as f32, -1.0 / FADE as f32), (&self.next, 1.0 - self.fade as f32 / FADE as f32, 1.0 / FADE as f32)] {
            let mut first = QUIET;
            let mut rest = QUIET;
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
    fn outer_ear(&mut self, near: &mut Ears, n: usize, sr: f32, out: &mut [[f32; MAX_BLOCK]; 2]) {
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

    /// Feeds the shop's tail.
    pub fn feed(&self, b: &Block, map: &TimeMap, wait: f64, out: &mut [f32; MAX_BLOCK]) {
        self.feed_by(&self.send, b, map, wait, out);
    }
    pub fn feed_by(&self, send: &[[f32; 4]; LOBES], b: &Block, map: &TimeMap, wait: f64, out: &mut [f32; MAX_BLOCK]) {
        let d = self.now.first().map(|t| t.delay).unwrap_or(0.0) + wait;
        for (q, ring) in self.rings.iter().enumerate() {
            // Apart in time, so that lobes that carry the same wave add as energy.
            let s = map.span(b, d + 0.0021 * q as f64);
            let send = &send[q];
            // Older frames are left from a turn of the ring ago.
            for i in before(self.born as f64, s.i0, s.step, b.n)..b.n {
                let k = (s.i0 + s.step * i as f64) as usize & (self.size() - 1);
                let v = &ring[k];
                out[i] += v[0] * send[0] + v[1] * send[1] + v[2] * send[2] + v[3] * send[3];
            }
        }
    }

    /// Feeds the tail outdoors, once for every way over a house front.
    pub fn feed_outside(&self, b: &Block, map: &TimeMap, wait: f64, out: &mut [f32; MAX_BLOCK], sent: &mut [[f32; 4]; MAX_BLOCK]) {
        let first = self.now.first().map_or(0.0, |t| t.delay);
        if self.muzzle() {
            for (l, ring) in self.rings.iter().enumerate() {
                let s = map.span(b, first + wait + 0.0021 * l as f64);
                for (i, o) in sent[..b.n].iter_mut().enumerate().skip(before(self.born as f64, s.i0, s.step, b.n)) {
                    let v = &ring[(s.i0 + s.step * i as f64) as usize & (self.size() - 1)];
                    (0..4).for_each(|q| o[q] += v[q] * self.send_out[l][q]);
                }
            }
        }
        for (late, g) in &self.scatter {
            let back = map.w as f64 - map.span(b, first + wait + late).i0;
            if back <= (self.size() - 2 * MAX_BLOCK) as f64 && map.w as f64 - back + 2.0 * MAX_BLOCK as f64 >= self.born as f64 {
                self.feed_by(&self.send_out.map(|s| s.map(|s| s * g)), b, map, wait + late, out);
            }
        }
    }
}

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
    pub full: [f64; LINES],
    tau: [f64; LINES],
    lp: [[f32; LINES]; 3],
    g: [[f32; LINES]; 4],
    side_lp: f32,
    scale: f32,
    pub wait: f64,
    last_loud: f64,
    /// Nothing older than this is still in the lines, though the rings may hold it.
    since: f64,
}

impl Tail {
    /// Holds the place of one that is out at work.
    pub fn hollow() -> Tail {
        Tail { rings: vec![], full: [0.0; LINES], tau: [0.0; LINES], lp: [[0.0; LINES]; 3], g: [[0.0; LINES]; 4], side_lp: 0.0, scale: 0.0, wait: 0.0, last_loud: 0.0, since: 0.0 }
    }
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
            since: 0.0,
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
    /// Clears it at once: writing zeros over 32 MB would take longer than the sound card waits, and a rewind asks for it every frame.
    pub fn forget(&mut self, w: u64) {
        self.since = w as f64;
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
            let gone = before(self.since, s.i0, s.step, b.n);
            if gone == b.n {
                continue;
            }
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
            read[..gone].iter_mut().for_each(|r| r[i] = 0.0);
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

/// How many of `n` readings from `at` on, `step` apart, fall before `since`.
pub fn before(since: f64, at: f64, step: f64, n: usize) -> usize {
    ((since - at) / step).ceil().clamp(0.0, n as f64) as usize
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
