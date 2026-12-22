//! Finishes the balance controller in the solver itself: PPO with a motion prior on `learn`, on this machine's own cores.
//! It starts from the networks `batch::dream` made and keeps them as a teacher for whatever they already do well.
//! What moves a body in the game is only the weights this writes. The recorded clips are examples of style.
use crate::batch::{dream, nn::*, simd::*};
use crate::learn::*;
use crate::math::Rng;
use crate::person::track::{mirrors, OUT, SELF};
use std::io::{Read, Write};
use std::time::Instant;

/// Blocks of sixteen bodies that go through a network together.
const NB: usize = 32;
const STEPS: usize = 24;
const GAMMA: f32 = 0.988;
/// Reward units per beat.
const PAY: f32 = 0.03;
const TRACE: f32 = 0.95;
/// Blocks given to the prior from every practice, and how many practices it remembers.
const KEPT: usize = 256;
const MEMORY: usize = 40;

pub struct Plan {
    /// `base` and `teacher` are weights as the game reads them, `from` a checkpoint of this trainer.
    pub run: String, pub from: String, pub base: String, pub teacher: String, pub out: String, pub clips: String, pub keep: String,
    pub envs: usize, pub threads: usize, pub hz: f64, pub minutes: f64, pub level: Option<[f64; 2]>, pub aid: Option<[f32; 2]>, pub seed: u64,
    pub epochs: usize, pub batches: usize, pub kl: f32, pub std: f32, pub least: f32, pub style: f32, pub entropy: f32, pub every: usize, pub lr: f32, pub even: f32, pub keep_to: f32, pub copy: f32, pub warm: usize,
    pub knobs: Vec<(String, f64)>,
}

impl Default for Plan {
    fn default() -> Self {
        Plan {
            run: String::new(), from: String::new(), base: String::new(), teacher: String::new(), out: "/tmp/train".into(), clips: "/tmp/train/clips.bin".into(), keep: "/mnt/project-files/body/a".into(),
            envs: 2048, threads: 4, hz: 1000.0, minutes: 60.0, level: None, aid: None, seed: 1, epochs: 2, batches: 4, kl: 0.1, std: 0.0, least: 0.05, style: 1.0, entropy: 0.0, every: 20, lr: 0.0, even: 0.5, keep_to: 0.05, copy: 0.15, warm: 15, knobs: vec![],
        }
    }
}

/// Clips that need furniture or that a calm grown-up would not produce.
const SKIP: &[&str] = &["13_01", "143_18", "113_15", "139_05", "111_36", "111_37", "111_29", "111_30", "77_19", "77_20", "77_22", "139_19", "139_20", "139_22", "105_24", "105_26", "105_16", "140_06", "140_07",
    "40_10", "BentKnees_FW", "Stiff_ID", "Neutral_FR", "Rushed_FW", "Rushed_TR1", "82_10", "StartStop_ID", "131_09", "131_10", "131_11", "131_12", "131_13", "131_14"];
const FLOOR: &[&str] = &["140_01", "140_02", "140_03", "140_04", "140_08", "140_09", "139_16", "139_17", "139_18"];
const CRAWLS: &[&str] = &["111_03", "133_01"];
const FALLS: &[&str] = &["90_16", "90_17", "90_18"];
const WEIGHT: &[(&str, f32)] = &[("137_28", 2.0), ("77_02", 3.0), ("113_21", 2.0), ("111_28", 2.0), ("40_11", 0.7), ("Neutral_ID", 2.0)];

fn words(b: &[u8]) -> Vec<f32> { b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() }

/// The clip file: count, then for each clip a 24 byte name, a frame count and seventy numbers a frame.
pub fn clips(path: &str) -> (Vec<String>, Vec<f32>, Vec<u32>, Vec<u32>) {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let int = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let (mut at, mut o) = (4, (vec![], vec![], vec![], vec![]));
    for _ in 0..int(0) {
        let name = String::from_utf8_lossy(&b[at..at + 24]).trim_end_matches('\0').to_string();
        let n = int(at + 24) as usize;
        let body = &b[at + 28..at + 28 + n * 280];
        at += 28 + n * 280;
        if SKIP.contains(&name.as_str()) { continue; }
        o.1.extend(words(body));
        o.2.push(n as u32);
        o.3.push([FLOOR, FALLS, CRAWLS].iter().position(|x| x.contains(&name.as_str())).map_or(0, |i| i as u32 + 1));
        o.0.push(name);
    }
    o
}

/// The controller's three networks as one: the will and the habits agree on a skill, the body turns it into orders.
struct Desk { will: Memo, habits: Memo, body: Memo }

impl Desk {
    fn new(n: &[Net], steps: usize) -> Self { Desk { will: n[0].memo(NB, steps), habits: n[1].memo(NB, steps), body: n[2].memo(NB, steps) } }
    fn fill(&mut self, n: &[Net], h: usize, q: usize, o: impl Fn(usize) -> F) {
        let (a, b, c) = (n[0].slot(&mut self.will, h, q), n[1].slot(&mut self.habits, h, q), n[2].slot(&mut self.body, h, q));
        for j in 0..OBS { let x = o(j); a[j] = n[0].scaled(j, x); if j < SELF { b[j] = n[1].scaled(j, x); c[j] = n[2].scaled(j, x); } }
    }
    fn forward(&mut self, n: &[Net], h: usize) {
        n[0].forward(&mut self.will, h);
        n[1].forward(&mut self.habits, h);
        for q in 0..NB {
            let (a, b, x) = (n[0].out(&self.will, h, q), n[1].out(&self.habits, h, q), n[2].slot(&mut self.body, h, q));
            for j in 0..dream::Z { x[SELF + j] = n[2].scaled(SELF + j, a[j] + b[j]); }
        }
        n[2].forward(&mut self.body, h);
    }
    fn backward(&mut self, n: &[Net], h: usize) {
        n[2].backward(&mut self.body, h);
        for q in 0..NB {
            let mut d = [F::ZERO; dream::Z];
            for j in 0..dream::Z { let g = n[2].in_slope(&self.body, q)[SELF + j]; d[j] = n[2].slope(SELF + j, n[2].slot(&mut self.body, h, q)[SELF + j], g); }
            n[0].out_slope(&mut self.will, h, q).copy_from_slice(&d);
            n[1].out_slope(&mut self.habits, h, q).copy_from_slice(&d);
        }
        n[0].backward(&mut self.will, h);
        n[1].backward(&mut self.habits, h);
    }
    fn slopes(&mut self, n: &[Net], steps: usize, g: &mut [Grad]) {
        n[0].slopes(&mut self.will, steps, &mut g[0]);
        n[1].slopes(&mut self.habits, steps, &mut g[1]);
        n[2].slopes(&mut self.body, steps, &mut g[2]);
    }
}

/// One core's share of the school and all it needs to practise and to learn from it.
struct Worker {
    pods: Vec<Pod>,
    rng: Rng,
    obs: Vec<Vec<f32>>, pri: Vec<Vec<f32>>,
    // Per step and pod, in blocks.
    o: Vec<F>, p: Vec<F>, s: Vec<F>, a: Vec<F>, mu: Vec<F>, old: Vec<F>, copied: Vec<F>,
    lp: Vec<F>, r: Vec<F>, v: Vec<F>, nv: Vec<F>, adv: Vec<F>, ret: Vec<F>, d: Vec<F>,
    end: Vec<[u8; L]>, ok: Vec<[u8; L]>,
    cuts: Vec<(usize, usize, Vec<f32>)>,
    ends: Vec<[f32; INFO + 2]>,
    act: Desk, val: Memo, look: Memo,
    order: Vec<usize>,
    replay: Vec<[f32; STYLE]>, at: usize,
    sums: [f64; 8],
    /// Distance from the teacher where it counts, and over how many.
    off: [f64; 4],
    slope: Vec<f32>,
}

struct Mirror { o: Vec<(usize, f32)>, a: Vec<(usize, f32)>, s: Vec<(usize, f32)>, arms: Vec<bool> }

/// Recorded frames by what they are examples of, each kind with its running share.
struct Prior { kinds: [(Vec<[f32; STYLE]>, Vec<f32>); 3] }
impl Prior {
    fn any(&self, kind: usize, r: &mut Rng) -> &[f32; STYLE] { let (x, cum) = &self.kinds[kind]; let u = r.f() as f32; &x[cum.partition_point(|c| *c < u).min(x.len() - 1)] }
}

#[inline(always)] fn mask(b: &[u8; L], f: impl Fn(u8) -> bool) -> M { let mut m = 0u16; for l in 0..L { m |= (f(b[l]) as u16) << l; } M(m) }
fn blocks(n: usize) -> Vec<F> { vec![F::ZERO; n] }

impl Worker {
    fn new(pods: Vec<Pod>, seed: u64, pi: &[Net], vf: &Net, disc: &Net, batches: usize) -> Self {
        let n = pods.len();
        assert!(n % NB == 0 && STEPS * n / batches % NB == 0, "bodies per core must fill whole blocks");
        let b = STEPS * n;
        let steps = b / batches / NB;
        Worker {
            rng: Rng::new(seed), obs: vec![vec![0.0; L * OBS]; n], pri: vec![vec![0.0; L * PRIV]; n],
            o: blocks(b * OBS), p: blocks(b * PRIV), s: blocks(b * STYLE), a: blocks(b * OUT), mu: blocks(b * OUT), old: blocks(b * OUT), copied: blocks(b * OUT),
            lp: blocks(b), r: blocks(b), v: blocks(b), nv: blocks(b), adv: blocks(b), ret: blocks(b), d: blocks(b), end: vec![[0; L]; b], ok: vec![[0; L]; b],
            cuts: vec![], ends: vec![], act: Desk::new(pi, steps + (steps / 4).max(1)), val: vf.memo(NB, steps), look: disc.memo(NB, 6),
            order: (0..b).collect(), replay: vec![], at: 0, sums: [0.0; 8], off: [0.0; 4], slope: vec![0.0; OUT], pods,
        }
    }

    /// Twenty-four beats of every body.
    fn practise(&mut self, school: &School, pi: &[Net], std: &[f32]) {
        let n = self.pods.len();
        self.cuts.clear();
        self.sums = [0.0; 8];
        let (mut acts, mut copied) = (vec![0f32; L * OUT], vec![0f32; L * OUT]);
        let (mut rew, mut end, mut ok) = ([0f32; L], [0u8; L], [0u8; L]);
        let (mut sty, mut last, mut info) = (vec![0f32; L * STYLE], vec![0f32; L * PRIV], vec![0f32; L * (INFO + 1)]);
        for t in 0..STEPS {
            for c in 0..n / NB {
                for q in 0..NB {
                    let (k, i) = (c * NB + q, t * n + c * NB + q);
                    let o = &mut self.o[i * OBS..(i + 1) * OBS];
                    turn_in(std::array::from_fn(|l| &self.obs[k][l * OBS..(l + 1) * OBS]), o);
                    turn_in(std::array::from_fn(|l| &self.pri[k][l * PRIV..(l + 1) * PRIV]), &mut self.p[i * PRIV..(i + 1) * PRIV]);
                    self.act.fill(pi, 0, q, |j| o[j]);
                }
                self.act.forward(pi, 0);
                for q in 0..NB {
                    let (k, i) = (c * NB + q, t * n + c * NB + q);
                    let mu = pi[2].out(&self.act.body, 0, q);
                    let mut lp = F::ZERO;
                    for j in 0..OUT {
                        let mut z = F::ZERO;
                        for l in 0..L { z.set(l, self.rng.normal() as f32); }
                        let a = z.mla(F::of(std[j]), mu[j]);
                        self.mu[i * OUT + j] = mu[j];
                        self.a[i * OUT + j] = a;
                        lp -= z * z * 0.5 + std[j].ln();
                        for l in 0..L { acts[l * OUT + j] = a.get(l); }
                    }
                    self.lp[i] = lp;
                    let led = self.pods[k].copy(school, 3, &mut copied);
                    turn_in(std::array::from_fn(|l| &copied[l * OUT..(l + 1) * OUT]), &mut self.copied[i * OUT..(i + 1) * OUT]);
                    self.pods[k].step(school, &acts, &mut self.obs[k], &mut self.pri[k], &mut rew, &mut end, &mut sty, &mut ok, &mut last, &mut info);
                    turn_in(std::array::from_fn(|l| &sty[l * STYLE..(l + 1) * STYLE]), &mut self.s[i * STYLE..(i + 1) * STYLE]);
                    self.r[i] = load(&rew);
                    self.end[i] = end;
                    self.ok[i] = std::array::from_fn(|l| if led[l] { ok[l] & 3 | 8 } else { ok[l] });
                    for l in 0..L { if end[l] > 0 {
                        if end[l] == 2 { self.cuts.push((i, l, last[l * PRIV..(l + 1) * PRIV].to_vec())); }
                        let mut e = [0f32; INFO + 2];
                        e[..INFO + 1].copy_from_slice(&info[l * (INFO + 1)..(l + 1) * (INFO + 1)]);
                        e[INFO + 1] = (end[l] == 1) as u8 as f32;
                        self.ends.push(e);
                    } }
                }
            }
        }
    }

    /// What the critic, the prior and the teacher make of it, then how much better each decision was than expected.
    fn weigh(&mut self, vf: &Net, disc: &Net, old: Option<&[Net]>, rm: f32, rs: f32, style: f32, usual: f32) {
        let n = self.pods.len();
        let b = STEPS * n;
        for c in 0..b / NB {
            if let Some(old) = old {
                for q in 0..NB { let i = c * NB + q; let o = &self.o[i * OBS..(i + 1) * OBS]; self.act.fill(old, 0, q, |j| o[j]); }
                self.act.forward(old, 0);
                for q in 0..NB { let i = c * NB + q; self.old[i * OUT..(i + 1) * OUT].copy_from_slice(old[2].out(&self.act.body, 0, q)); }
            }
            // Those who started in a recording have its next poses for a teacher.
            for i in c * NB..(c + 1) * NB { let m = mask(&self.ok[i], |x| x & 8 > 0); if m.0 > 0 { for j in i * OUT..(i + 1) * OUT { self.old[j] = m.pick(self.copied[j], self.old[j]); } } }
            for q in 0..NB { let i = c * NB + q; let x = vf.slot(&mut self.val, 0, q); for j in 0..PRIV { x[j] = vf.scaled(j, self.p[i * PRIV + j]); } }
            vf.forward(&mut self.val, 0);
            for q in 0..NB { self.v[c * NB + q] = vf.out(&self.val, 0, q)[0].mla(F::of(rs), F::of(rm)); }
            for q in 0..NB { let i = c * NB + q; let x = disc.slot(&mut self.look, 0, q); for j in 0..STYLE { x[j] = disc.scaled(j, self.s[i * STYLE + j]); } }
            disc.forward(&mut self.look, 0);
            for q in 0..NB { self.d[c * NB + q] = disc.out(&self.look, 0, q)[0]; }
        }
        for t in 0..STEPS - 1 { for k in 0..n { self.nv[t * n + k] = self.v[(t + 1) * n + k]; } }
        let mut late: Vec<(usize, usize, &[f32])> = self.cuts.iter().map(|c| (c.0, c.1, &c.2[..])).collect();
        for k in 0..n { for l in 0..L { late.push(((STEPS - 1) * n + k, l, &self.pri[k][l * PRIV..(l + 1) * PRIV])); } }
        // A life cut short by the clock at the very last step has its own last sight; that one goes in second.
        late.sort_by_key(|x| x.2.as_ptr() != self.pri.get(x.0 % n).map_or(std::ptr::null(), |p| p[x.1 * PRIV..].as_ptr()));
        for c in late.chunks(NB * L) {
            let blank = [0f32; PRIV];
            for q in 0..NB {
                let mut raw = blocks(PRIV);
                turn_in(std::array::from_fn(|l| c.get(q * L + l).map_or(&blank[..], |x| x.2)), &mut raw);
                let x = vf.slot(&mut self.val, 0, q);
                for j in 0..PRIV { x[j] = vf.scaled(j, raw[j]); }
            }
            vf.forward(&mut self.val, 0);
            for (m, x) in c.iter().enumerate() { self.nv[x.0].set(x.1, vf.out(&self.val, 0, m / L)[0].get(m % L) * rs + rm); }
        }
        let mut run = blocks(n);
        for t in (0..STEPS).rev() { for k in 0..n {
            let i = t * n + k;
            let (ok, end) = (&self.ok[i], &self.end[i]);
            let e = self.d[i] - F::ONE;
            let s = (F::ONE - e * e * 0.25).max(F::ZERO);
            let judged = mask(ok, |x| x & 1 == 1);
            self.sums[0] += judged.keep(s).sum() as f64;
            self.sums[1] += judged.0.count_ones() as f64;
            let calm = judged.and(self.s[i * STYLE + CALM].gt(F::of(0.5)));
            self.sums[2] += calm.keep(s).sum() as f64;
            self.sums[3] += calm.0.count_ones() as f64;
            // Catching a shove is not in the examples, so the prior has less say right after one.
            let s = judged.pick(s, F::of(usual)) * mask(ok, |x| x & 2 > 0).pick(F::of(0.6), F::ONE);
            let r = (self.r[i] + s * style) * PAY;
            let nv = mask(end, |x| x != 1).keep(self.nv[i]);
            let on = mask(end, |x| x == 0);
            run[k] = r + nv * GAMMA - self.v[i] + on.keep(run[k]) * (GAMMA * TRACE);
            self.adv[i] = run[k];
            self.ret[i] = run[k] + self.v[i];
            self.sums[4] += self.adv[i].sum() as f64;
            self.sums[5] += (self.adv[i] * self.adv[i]).sum() as f64;
            self.sums[6] += self.ret[i].sum() as f64;
            self.sums[7] += (self.ret[i] * self.ret[i]).sum() as f64;
        } }
        for _ in 0..KEPT {
            let (i, l) = ((self.rng.next() % b as u64) as usize, (self.rng.next() % L as u64) as usize);
            if self.ok[i][l] & 1 == 0 { continue; }
            let row = std::array::from_fn(|j| self.s[i * STYLE + j].get(l));
            if self.replay.len() < KEPT * MEMORY { self.replay.push(row); } else { self.replay[self.at] = row; self.at = (self.at + 1) % (KEPT * MEMORY); }
        }
    }

    fn shuffle(&mut self) { for i in (1..self.order.len()).rev() { let j = (self.rng.next() % (i as u64 + 1)) as usize; self.order.swap(i, j); } }

    /// Slopes of the critic's error over one batch.
    fn judge(&mut self, vf: &Net, batch: usize, batches: usize, total: f32, rm: f32, rs: f32, g: &mut Grad) -> f64 {
        let size = self.order.len() / batches;
        let pick = &self.order[batch * size..(batch + 1) * size];
        let mut e2 = 0.0;
        for (h, c) in pick.chunks(NB).enumerate() {
            for (q, &i) in c.iter().enumerate() { let x = vf.slot(&mut self.val, h, q); for j in 0..PRIV { x[j] = vf.scaled(j, self.p[i * PRIV + j]); } }
            vf.forward(&mut self.val, h);
            for (q, &i) in c.iter().enumerate() {
                let e = vf.out(&self.val, h, q)[0] - (self.ret[i] - F::of(rm)) * (1.0 / rs);
                e2 += (e * e).sum() as f64;
                let d = vf.out_slope(&mut self.val, h, q);
                d.fill(F::ZERO);
                d[0] = e * (2.0 / total);
            }
            vf.backward(&mut self.val, h);
        }
        vf.slopes(&mut self.val, size / NB, g);
        e2
    }

    /// Slopes of the controller's gain over one batch. Returns how far it has already moved.
    #[allow(clippy::too_many_arguments)]
    fn improve(&mut self, pi: &[Net], std: &[f32], std0: &[f32], batch: usize, batches: usize, total: f32, am: f32, asd: f32, m: &Mirror, even: f32, keep_to: [f32; 2], g: &mut [Grad]) -> f64 {
        let size = self.order.len() / batches;
        let pick = &self.order[batch * size..(batch + 1) * size];
        let steps = size / NB;
        let twins = (steps / 4).max(1);
        self.slope.fill(0.0);
        let mut slope = [F::ZERO; OUT];
        let mut kl = 0.0;
        for (h, c) in pick.chunks(NB).enumerate() {
            for (q, &i) in c.iter().enumerate() { let o = &self.o[i * OBS..(i + 1) * OBS]; self.act.fill(pi, h, q, |j| o[j]); }
            self.act.forward(pi, h);
            for (q, &i) in c.iter().enumerate() {
                let mu: [F; OUT] = pi[2].out(&self.act.body, h, q).try_into().unwrap();
                let mut lp = F::ZERO;
                let mut z = [F::ZERO; OUT];
                let mut k = F::ZERO;
                for j in 0..OUT {
                    z[j] = (self.a[i * OUT + j] - mu[j]) * (1.0 / std[j]);
                    lp -= z[j] * z[j] * 0.5 + std[j].ln();
                    let e = mu[j] - self.mu[i * OUT + j];
                    k += (e * e + F::of(std0[j] * std0[j])) * (0.5 / (std[j] * std[j])) + ((std[j] / std0[j]).ln() - 0.5);
                }
                kl += k.sum() as f64;
                let r = (lp - self.lp[i]).clamp(F::of(-10.0), F::of(10.0)).exp();
                let adv = ((self.adv[i] - F::of(am)) * (1.0 / asd)).clamp(F::of(-5.0), F::of(5.0));
                let held = r.clamp(F::of(0.8), F::of(1.2));
                // Only the lower of the plain and the held-back gain counts, and the held-back one is flat.
                let free = (held * adv).lt(r * adv).not();
                let w = free.keep(adv * r) * (-1.0 / total);
                // Where the teacher knows better, being unlike it costs.
                let t = mask(&self.ok[i], |x| x & 4 > 0).keep(F::of(keep_to[0] / (0.15 * 0.15))) + mask(&self.ok[i], |x| x & 8 > 0).keep(F::of(keep_to[1] / (0.15 * 0.15)));
                let d = pi[2].out_slope(&mut self.act.body, h, q);
                let mut off = F::ZERO;
                for j in 0..OUT {
                    let e = mu[j] - self.old[i * OUT + j];
                    off = e.mla(e, off);
                    let big = (mu[j].abs() - F::of(3.5)).max(F::ZERO) * mu[j].gt(F::ZERO).pick(F::ONE, -F::ONE);
                    d[j] = w * z[j] * (1.0 / std[j]) + big * (0.2 / total) + t * e * (1.0 / total);
                    slope[j] += w * (z[j] * z[j] - F::ONE);
                }
                let t = mask(&self.ok[i], |x| x & 4 > 0);
                self.off[0] += (t.keep(off).sum() / OUT as f32) as f64;
                self.off[1] += t.0.count_ones() as f64;
                let t = mask(&self.ok[i], |x| x & 8 > 0);
                self.off[2] += (t.keep(off).sum() / OUT as f32) as f64;
                self.off[3] += t.0.count_ones() as f64;
            }
        }
        let count = (twins * NB * L * OUT) as f32 * (total / (size * L) as f32);
        for h in 0..twins {
            for q in 0..NB { let i = pick[h * NB + q]; let o = &self.o[i * OBS..(i + 1) * OBS]; self.act.fill(pi, steps + h, q, |j| o[m.o[j].0] * m.o[j].1); }
            self.act.forward(pi, steps + h);
            for q in 0..NB {
                let mu: [F; OUT] = pi[2].out(&self.act.body, h, q).try_into().unwrap();
                let tw: [F; OUT] = pi[2].out(&self.act.body, steps + h, q).try_into().unwrap();
                let d = pi[2].out_slope(&mut self.act.body, steps + h, q);
                for j in 0..OUT { let (s, k) = m.a[j]; d[j] = (tw[j] - mu[s] * k) * (2.0 * even / count); }
            }
        }
        for h in 0..steps + twins { self.act.backward(pi, h); }
        self.act.slopes(pi, steps + twins, g);
        for j in 0..OUT { self.slope[j] = slope[j].sum(); }
        kl
    }

    /// Slopes for the prior: tell recorded motion from practised, with a gentle slope around the recorded.
    fn compare(&mut self, disc: &Net, prior: &Prior, m: &Mirror, threads: usize, g: &mut Grad) -> [f64; 2] {
        // Steps: 0 recorded, 1 practised, 2 and 3 recorded moved up and down the slope.
        let total = (NB * L * threads) as f32;
        // Every practised row is met by a recorded one of the same kind.
        let mut like = vec![(0usize, false); NB * L];
        let mut rows = vec![[0f32; STYLE]; L];
        let mut out = [0.0; 2];
        for q in 0..NB {
            for (l, r) in rows.iter_mut().enumerate() { *r = self.replay[(self.rng.next() % self.replay.len() as u64) as usize]; like[q * L + l] = (if r[LOW] > 0.5 { 2 } else { (r[CALM] > 0.5) as usize }, r[STYLE - 1] > 0.5); }
            let mut x = blocks(STYLE);
            turn_in(std::array::from_fn(|l| &rows[l][..]), &mut x);
            let s = disc.slot(&mut self.look, 1, q);
            for j in 0..STYLE { s[j] = disc.scaled(j, x[j]) + rough(&mut self.rng); }
        }
        for q in 0..NB {
            for (l, r) in rows.iter_mut().enumerate() {
                let (kind, hide) = like[q * L + l];
                let e = prior.any(kind, &mut self.rng);
                let flip = self.rng.f() < 0.5;
                *r = if flip { std::array::from_fn(|j| e[m.s[j].0] * m.s[j].1) } else { *e };
                if hide { for j in 0..STYLE { if m.arms[j] { r[j] = 0.0; } } }
                r[STYLE - 1] = hide as u8 as f32;
            }
            let mut x = blocks(STYLE);
            turn_in(std::array::from_fn(|l| &rows[l][..]), &mut x);
            let s = disc.slot(&mut self.look, 0, q);
            for j in 0..STYLE { s[j] = disc.scaled(j, x[j]) + rough(&mut self.rng); }
        }
        disc.forward(&mut self.look, 0);
        disc.forward(&mut self.look, 1);
        for q in 0..NB { let d = disc.out_slope(&mut self.look, 0, q); d.fill(F::ZERO); d[0] = F::ONE; }
        disc.backward(&mut self.look, 0);
        const E: f32 = 0.5;
        let mut size = vec![F::ZERO; NB];
        for q in 0..NB {
            let v: Vec<F> = disc.in_slope(&self.look, q)[..STYLE].to_vec();
            let x: Vec<F> = disc.slot(&mut self.look, 0, q)[..STYLE].to_vec();
            let mut n = F::of(1e-12);
            for a in &v { n = a.mla(*a, n); }
            size[q] = n.sqrt();
            let k = F::of(E) / size[q];
            for (h, k) in [(2, k), (3, -k)] { let s = disc.slot(&mut self.look, h, q); for j in 0..STYLE { s[j] = v[j].mla(k, x[j]); } }
        }
        disc.forward(&mut self.look, 2);
        disc.forward(&mut self.look, 3);
        for q in 0..NB {
            let (a, b) = (disc.out(&self.look, 0, q)[0], disc.out(&self.look, 1, q)[0]);
            out[0] += a.sum() as f64;
            out[1] += b.sum() as f64;
            let w = size[q] * (6.0 / E / total);
            for (h, x) in [(0, (a - F::ONE) * (2.0 / total)), (1, (b + F::ONE) * (2.0 / total)), (2, w), (3, -w)] { let d = disc.out_slope(&mut self.look, h, q); d.fill(F::ZERO); d[0] = x; }
        }
        for h in 0..4 { disc.backward(&mut self.look, h); }
        disc.slopes(&mut self.look, 4, g);
        out
    }
}

#[inline(always)] fn rough(r: &mut Rng) -> F { let mut z = r.next(); let mut o = F::ZERO; for l in 0..L { z = z.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F); o.set(l, ((z >> 40) as f32 / 8388608.0 - 1.0) * 0.05); } o }

/// Means and spreads of the inputs, gathered by every core at once.
fn notice(n: &mut Net, ws: &[Worker], of: impl Fn(&Worker) -> &[F] + Sync, wide: usize) {
    let parts: Vec<(Vec<f64>, Vec<f64>, f64)> = std::thread::scope(|s| ws.iter().map(|w| { let x = of(w); s.spawn(move || {
        let (mut a, mut b) = (vec![F::ZERO; wide], vec![F::ZERO; wide]);
        let (mut aa, mut bb) = (vec![0f64; wide], vec![0f64; wide]);
        for (i, r) in x.chunks_exact(wide).enumerate() {
            for j in 0..wide { a[j] += r[j]; b[j] = r[j].mla(r[j], b[j]); }
            if i % 32 == 31 || (i + 1) * wide == x.len() { for j in 0..wide { aa[j] += a[j].sum() as f64; bb[j] += b[j].sum() as f64; a[j] = F::ZERO; b[j] = F::ZERO; } }
        }
        (aa, bb, (x.len() / wide * L) as f64)
    }) }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
    let c: f64 = parts.iter().map(|p| p.2).sum();
    let z = &mut n.norm;
    let t = z.count + c;
    for j in 0..wide {
        let (s, q) = parts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0[j], a.1 + p.1[j]));
        let (m, v) = (s / c, (q / c - (s / c) * (s / c)).max(0.0));
        let d = m - z.mean[j];
        z.var[j] = (z.var[j] * z.count + v * c + d * d * z.count * c / t) / t;
        z.mean[j] += d * c / t;
    }
    z.count = t.min(z.cap);
    z.settle();
}

struct Mind { pi: dream::Mind, vf: Net, disc: Net, std: Vec<f32>, sm: Vec<f32>, sv: Vec<f32>, rm: f32, rs: f32, lr: f32, it: u32, total: f64, lvl: f32, usual: f32, aid: [f32; 2] }

impl Mind {
    fn new(pi: dream::Mind, r: &mut Rng, std: f32) -> Self {
        let cap = 3e7;
        Mind {
            pi, vf: Net::new(&[PRIV, 512, 256, 128, 1], 1.0, cap, r), disc: Net::new(&[STYLE, 256, 128, 1], 1.0, cap, r),
            std: vec![std.ln(); OUT], sm: vec![0.0; OUT], sv: vec![0.0; OUT], rm: 0.0, rs: 1.0, lr: 2e-5, it: 0, total: 0.0, lvl: 0.0, usual: 0.3, aid: [1.0; 2],
        }
    }
    fn save(&self, path: &str) {
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{path}.tmp")).unwrap());
        for x in [self.rm, self.rs, self.lr, self.it as f32, (self.total / 1e6) as f32, self.lvl, self.aid[0], self.aid[1]].iter().chain(&self.std).chain(&self.sm).chain(&self.sv) { f.write_all(&x.to_le_bytes()).unwrap(); }
        self.pi.save(&mut f);
        for n in [&self.vf, &self.disc] { n.save(&mut f); }
        f.flush().unwrap();
        std::fs::rename(format!("{path}.tmp"), path).unwrap();
    }
    fn load(path: &str) -> Self {
        let mut f = std::io::BufReader::new(std::fs::File::open(path).unwrap_or_else(|e| panic!("{path}: {e}")));
        let mut b = vec![0u8; 4 * (8 + 3 * OUT)];
        f.read_exact(&mut b).unwrap();
        let x = words(&b);
        let z = |i: usize| x[8 + i * OUT..8 + (i + 1) * OUT].to_vec();
        let cap = 3e7;
        let disc = |n: Net| if n.dims()[0] == STYLE { n } else { Net::new(&[STYLE, 256, 128, 1], 1.0, cap, &mut Rng::new(5)) };
        Mind { rm: x[0], rs: x[1], lr: x[2], it: x[3] as u32, total: x[4] as f64 * 1e6, lvl: x[5], usual: 0.3, aid: [x[6], x[7]], std: z(0), sm: z(1), sv: z(2), pi: dream::Mind::load(&mut f), vf: Net::load(&mut f, cap), disc: disc(Net::load(&mut f, cap)) }
    }
    /// Adam on the spread of the orders.
    fn spread(&mut self, g: &[f32], least: f32) {
        let t = self.it as f32 + 1.0;
        for j in 0..OUT {
            self.sm[j] = 0.9 * self.sm[j] + 0.1 * g[j];
            self.sv[j] = 0.999 * self.sv[j] + 0.001 * g[j] * g[j];
            let k = (1.0 / (1.0 - 0.9f32.powf(t * 12.0)), 1.0 / (1.0 - 0.999f32.powf(t * 12.0)));
            self.std[j] = (self.std[j] - 3e-4 * self.sm[j] * k.0 / ((self.sv[j] * k.1).sqrt() + 1e-6)).clamp(least.ln(), -0.5);
        }
    }
}

/// Networks as the game reads them.
fn skills(path: &str) -> dream::Mind {
    let m = dream::Mind::import(&std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}")));
    assert!(m.nets[0].dims()[0] == OBS && m.nets[2].dims().last() == Some(&OUT), "{path} is for other senses");
    m
}

fn write(path: &str, x: &[u8]) { std::fs::write(format!("{path}.tmp"), x).unwrap(); std::fs::rename(format!("{path}.tmp"), path).unwrap(); }

/// Runs `f` on every worker at once, each with its own slopes.
fn crew<G: Send, R: Send>(ws: &mut [Worker], gs: &mut [G], f: impl Fn(&mut Worker, &mut G) -> R + Sync) -> Vec<R> {
    std::thread::scope(|s| { let f = &f; ws.iter_mut().zip(gs).map(|(w, g)| s.spawn(move || { ready(); f(w, g) })).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect() })
}

pub fn teach(a: Plan) {
    let dir = format!("{}/{}", a.out, a.run);
    std::fs::create_dir_all(&dir).unwrap();
    let (names, raw, len, kind) = clips(&a.clips);
    let mats = serde_json::from_str(include_str!("../../spec/materials.json")).unwrap();
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let mut school = School::new(a.envs, a.hz, a.seed + clock % 100_000, mats, &raw, &len, &kind);
    for (k, v) in [("push", 150.0), ("speed", 1.3), ("turn", 1.0), ("crouch", 0.6), ("vary", 1.0), ("still", 0.5), ("clip_start", 0.6), ("effort", 1.0), ("smooth", 1.0), ("slip", 1.0), ("calm", 1.0), ("care", 1.0), ("rise", 0.6), ("crawl", 0.4)] { school.task.set(k, v); }
    for (k, v) in &a.knobs { school.task.set(k, *v); }
    let (examples, frame, kinds) = school.examples();
    let mut ends = vec![];
    len.iter().fold(0, |s, n| { ends.push(s + n); s + n });
    let mut prior = Prior { kinds: Default::default() };
    for ((x, f), &k) in examples.into_iter().zip(&frame).zip(&kinds) {
        let n = &names[ends.partition_point(|e| e <= f)];
        let c = prior.kinds[k].1.last().unwrap_or(&0.0) + WEIGHT.iter().find(|x| x.0 == n).map_or(1.0, |x| x.1);
        prior.kinds[k].0.push(x);
        prior.kinds[k].1.push(c);
    }
    for k in &mut prior.kinds { let all = *k.1.last().unwrap(); for c in &mut k.1 { *c /= all; } }
    println!("{} clips, examples: {:?} living, calm, on the floor", names.len(), prior.kinds.each_ref().map(|k| k.0.len()));
    let (o, x) = mirrors(school.act());
    let mirror = Mirror { o, a: x, s: school.style_mirror(), arms: school.style_arms() };

    let mut rng = Rng::new(a.seed * 31 + clock);
    ready();
    let last = format!("{dir}/last.net");
    let src = if std::path::Path::new(&last).exists() { last.clone() } else { a.from.clone() };
    let mut m = if src.is_empty() { Mind::new(skills(&a.base), &mut rng, if a.std > 0.0 { a.std } else { 0.15 }) } else { Mind::load(&src) };
    if src.is_empty() { m.pi.nets[0].revive("will"); }
    let old = if a.teacher.is_empty() { None } else { Some(skills(&a.teacher).nets) };
    let old = old.as_deref();
    if !src.is_empty() { println!("from {src} {:.0}M", m.total / 1e6); }
    let fresh = src.is_empty();
    // A newer body can take over from an older one and keep its critic.
    if !fresh && src != last && !a.base.is_empty() { m.pi = skills(&a.base); m.pi.nets[0].revive("will"); }
    if !fresh && src != last { m.vf.revive("critic"); if a.std > 0.0 { for s in m.std.iter_mut() { *s = s.max(a.std.ln()); } } }
    if let Some(x) = a.aid { m.aid = x; }
    if a.lr > 0.0 { m.lr = a.lr; }
    {
        let z = &mut m.disc.norm;
        for j in 0..STYLE {
            // Each kind counts the same, however many frames there are of it.
            let (mut s, mut q) = (0.0, 0.0);
            for (x, _) in &prior.kinds { let n = 3.0 * x.len() as f64; for r in x { s += r[j] as f64 / n; q += (r[j] as f64).powi(2) / n; } }
            z.mean[j] = s;
            z.var[j] = (q - s * s).max(0.0);
        }
        z.mean[STYLE - 1] = 0.5;
        z.var[STYLE - 1] = 0.25;
        z.settle();
    }
    let l = a.level.unwrap_or(if fresh { [0.0, 0.1] } else { [(m.lvl as f64 - 0.25).max(0.0), (m.lvl as f64 + 0.25).min(1.0)] });
    school.levels(l[0], l[1]);
    school.aids(m.aid.map(|x| x as f64));
    let pods = school.take();
    let per = pods.len() / a.threads;
    let mut pods = pods.into_iter();
    let mut ws: Vec<Worker> = (0..a.threads).map(|i| Worker::new(pods.by_ref().take(per).collect(), rng.next() + i as u64, &m.pi.nets, &m.vf, &m.disc, a.batches)).collect();
    let mut gp: Vec<Vec<Grad>> = ws.iter().map(|_| m.pi.nets.iter().map(|n| n.grads()).collect()).collect();
    let mut gv: Vec<Grad> = ws.iter().map(|_| m.vf.grads()).collect();
    let mut gd: Vec<Grad> = ws.iter().map(|_| m.disc.grads()).collect();
    crew(&mut ws, &mut gp, |w, _| for k in 0..w.pods.len() { w.pods[k].start(&school, &mut w.obs[k], &mut w.pri[k]); });
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dir}/log.txt")).unwrap();
    writeln!(log, "# {:?} epochs {} batches {} kl {} style {} level {l:?}", school.task, a.epochs, a.batches, a.kl, a.style).unwrap();
    let (t0, mut saved, mut kept) = (Instant::now(), Instant::now(), Instant::now());
    let total = (a.envs * STEPS) as f32;
    let mut recent: Vec<[f32; INFO + 2]> = vec![];
    let mut first = fresh;
    let mut begun = if fresh { 0 } else { a.warm };
    loop {
        let tick = Instant::now();
        begun += 1;
        for w in ws.iter_mut() { w.off = [0.0; 4]; }
        let std0: Vec<f32> = m.std.iter().map(|x| x.exp()).collect();
        crew(&mut ws, &mut gp, |w, _| w.practise(&school, &m.pi.nets, &std0));
        let mut laps = vec![tick.elapsed().as_secs_f64()];
        if first { notice(&mut m.vf, &ws, |w| &w.p, PRIV); first = false; continue; }
        crew(&mut ws, &mut gp, |w, _| w.weigh(&m.vf, &m.disc, old, m.rm, m.rs, a.style, m.usual));
        laps.push(tick.elapsed().as_secs_f64());
        let z: Vec<f64> = (0..8).map(|i| ws.iter().map(|w| w.sums[i]).sum()).collect();
        if z[1] > 0.0 { m.usual = (z[0] / z[1]) as f32; }
        let n = total as f64;
        let (am, asd) = ((z[4] / n) as f32, (z[5] / n - (z[4] / n).powi(2)).max(1e-12).sqrt() as f32);
        m.rm += 0.05 * ((z[6] / n) as f32 - m.rm);
        m.rs += 0.05 * ((z[7] / n - (z[6] / n).powi(2)).max(1e-12).sqrt() as f32 - m.rs);
        let (mut kls, mut e2, mut stop) = (vec![], vec![], false);
        let part = total / a.batches as f32;
        for _ in 0..a.epochs {
            for w in ws.iter_mut() { w.shuffle(); }
            for b in 0..a.batches {
                let (rm, rs) = (m.rm, m.rs);
                let e: f64 = crew(&mut ws, &mut gv, |w, g| w.judge(&m.vf, b, a.batches, part, rm, rs, g)).iter().sum();
                m.vf.learn(&gv.iter().collect::<Vec<_>>(), 7e-4, 1.0);
                e2.push(e / part as f64);
                if stop || begun <= a.warm { continue; }
                let std: Vec<f32> = m.std.iter().map(|x| x.exp()).collect();
                let kl: f64 = crew(&mut ws, &mut gp, |w, g| w.improve(&m.pi.nets, &std, &std0, b, a.batches, part, am, asd, &mirror, a.even, [if old.is_some() { a.keep_to } else { 0.0 }, a.copy], g)).iter().sum::<f64>() / part as f64;
                kls.push(kl as f32);
                if kl as f32 > 2.5 * a.kl { stop = true; continue; }
                m.pi.learn(&gp, [m.lr; 2]);
                let g: Vec<f32> = (0..OUT).map(|j| ws.iter().map(|w| w.slope[j]).sum::<f32>() - a.entropy).collect();
                m.spread(&g, a.least);
            }
        }
        laps.push(tick.elapsed().as_secs_f64());
        if kls.is_empty() { kls.push(a.kl); }
        let kl = kls[kls.len().saturating_sub(2)..].iter().sum::<f32>() / kls.len().min(2) as f32;
        m.lr = if kl > 1.6 * a.kl { (m.lr / 1.3).max(3e-6) } else if kl < 0.7 * a.kl { (m.lr * 1.15).min(1.5e-3) } else { m.lr };
        let mut d = [0.0; 2];
        if ws.iter().all(|w| w.replay.len() > 200) { for _ in 0..3 {
            let r = crew(&mut ws, &mut gd, |w, g| w.compare(&m.disc, &prior, &mirror, a.threads, g));
            for i in 0..2 { d[i] = r.iter().map(|x| x[i]).sum::<f64>() / (NB * L * a.threads) as f64; }
            m.disc.learn(&gd.iter().collect::<Vec<_>>(), 1e-4, 1e9);
        } }
        laps.push(tick.elapsed().as_secs_f64());
        notice(&mut m.vf, &ws, |w| &w.p, PRIV);
        m.it += 1;
        m.total += n;
        for w in ws.iter_mut() { recent.append(&mut w.ends); }
        if recent.len() > 3000 { recent.drain(..recent.len() - 3000); }
        let life = |i: usize| recent.iter().map(|e| e[i] as f64).sum::<f64>();
        let many = recent.len().max(1) as f64;
        m.lvl = (life(INFO) / many) as f32;
        for (a, n) in [(0, GOING + 6), (1, GOING + 8)] { if life(n) > 20.0 { m.aid[a] = (life(GOING + 10 + a) / life(n)) as f32; } }
        let secs = tick.elapsed().as_secs_f64();
        if m.it % a.every as u32 == 0 {
            let steps = life(COUNT).max(1.0);
            let q = |i: usize| life(i) / steps;
            let of = |i: usize, j: usize| life(i) / life(j).max(1e-9);
            let off = |k: usize| { let o = ws.iter().fold([0.0, 1e-9], |a, w| [a[0] + w.off[k], a[1] + w.off[k + 1]]); (o[0] / o[1]).sqrt() };
            let line = format!("{} {:.1}M {:.0}min {:.0}k/s {:.2?} of {:.2}s | lvl {:.2} fell {:.2} len {:.1}s | rew {:.2} vel {:.2} head {:.2} h {:.2}({:.2}) up {:.2} slip {:.3} eff {:.2} pow {:.2} rate {:.1} jerk {:.1} bang {:.2} over {:.2} | still {:.2}: calm {:.2} steps {:.2}/s lift {:.3} footv {:.3} | going {:.2}: vel {:.2} along {:.2} | off {:.3} {:.3} away {:.2} | down {:.2} head {:.1} up {:.0}% aid {:.2} crawl {:.2} aid {:.2} near {:.2} | style {:.2} calm {:.2} D {:.2}/{:.2} | kl {:.3}/{} lr {:.1e} std {:.3} vl {:.3} V {:.2}+-{:.2}",
                m.it, m.total / 1e6, t0.elapsed().as_secs_f64() / 60.0, n / secs / 1e3, laps, secs, m.lvl, life(INFO + 1) / many, steps / many / 50.0,
                q(0), q(1), q(2), q(3), q(18), q(4), q(5), q(6), q(7), q(8), q(9), q(10), q(14), 1.0 - q(GOING), q(15), q(11) * 50.0, q(12), q(13), q(GOING), of(GOING + 1, GOING), of(GOING + 2, GOING), off(0), off(2), q(16), q(GOING + 3), of(GOING + 5, GOING + 4), 100.0 * of(GOING + 7, GOING + 6), m.aid[0], of(GOING + 9, GOING + 8), m.aid[1], of(GOING + 13, GOING + 12),
                m.usual, z[2] / z[3].max(1.0), d[0], d[1], kl, kls.len(), m.lr, m.std.iter().map(|x| x.exp()).sum::<f32>() / OUT as f32, e2.iter().sum::<f64>() / e2.len() as f64, m.rm, m.rs);
            println!("{line}");
            writeln!(log, "{line}").unwrap();
        }
        let done = t0.elapsed().as_secs_f64() > a.minutes * 60.0;
        if done || saved.elapsed().as_secs() > 60 {
            saved = Instant::now();
            assert!(m.std.iter().all(|x| x.is_finite()), "the spread ran away");
            m.save(&last);
            write(&format!("{dir}/last.bin"), &m.pi.export());
            let mark = (m.total / 25e6) as u32 * 25;
            let path = format!("{dir}/{mark}M.bin");
            if mark > 0 && !std::path::Path::new(&path).exists() { write(&path, &m.pi.export()); }
            if (done || kept.elapsed().as_secs() > 900) && std::path::Path::new(&a.keep).parent().is_some_and(|p| p.exists()) {
                kept = Instant::now();
                let k = format!("{}/{}", a.keep, a.run);
                std::fs::create_dir_all(&k).ok();
                for x in ["last.net", "last.bin", "log.txt"] { std::fs::copy(format!("{dir}/{x}"), format!("{k}/{x}")).ok(); }
            }
        }
        if done { break; }
    }
}
