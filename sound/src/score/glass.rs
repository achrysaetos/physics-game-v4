//! Glass and other brittle things giving way.

use super::bullet::Ring;
use super::rubble::{die, AT_ONCE, GLASS};
use super::{key, FIXED, PUSH};
use crate::dsp::*;
use crate::engine::Engine;
use crate::materials::Family;
use crate::plates::Plate;
use crate::room::*;
use crate::voices::*;

/// The front crosses this much of its way between two events of the simulation, s.
const STEP: f32 = 1.7e-4;
/// Shards of a pane as they come free, dice still wedged in their pane, and one shard alone.
pub(super) const SHARDS: Ring = Ring { f: (700.0, 11_000.0), t60: (0.03, 0.3), share: 0.22 };
const WEDGED: Ring = Ring { f: (2600.0, 16_000.0), t60: (0.012, 0.09), share: 0.35 };

impl Engine {
    fn toughened(&self, pane: i32) -> bool {
        self.pane(pane.max(0) as usize).is_none_or(|s| self.mats.name(s.mat) != "glass_annealed")
    }

    /// Bends the pane as a whole and leaves it `choke` 1/s less able to ring.
    pub(super) fn shake_pane(&mut self, t: f64, pane: i32, at: V3, j: f32, len: f32, choke: f32) {
        let Some(s) = self.pane(pane.max(0) as usize) else { return };
        let d = s.dims();
        let p = Plate { a: d[0], b: d[1], h: d[2], rho: 2500.0, e: [70e9; 2], held: [true; 2], eta: 0.02, leak: 30.0, baffled: true };
        let place = [0.5 + 0.31 * (at[1] - s.c[1]) / d[0], 0.5 + 0.6 * len2(at, s.c) / d[1]].map(|x| x.clamp(0.05, 0.95));
        let i = self.panel(key(FIXED, 900 + pane.max(0)), at, |rng| p.leaves(20.0, 9000.0, rng));
        let pa = self.panels[i].answer(place, j, len);
        if !self.lost(at, pa) {
            let k = self.loud(pa) * self.push_of(PUSH);
            self.panels[i].strike(t, len, j * k, place);
            self.panels[i].choke(choke);
        }
    }

    /// One step of the front of cracks: `area` has just been cut up.
    pub(super) fn craze(&mut self, t: f64, pane: i32, at: V3, area: f32, rng: &mut Rng) {
        let area = area.clamp(0.02, 12.0);
        let tough = self.toughened(pane);
        let pa = if tough { 44.0 } else { 26.0 };
        if self.lost(at, pa) {
            return;
        }
        let e = self.emitter(at, None);
        let k = self.loud(pa) * self.push_of(PUSH);
        let mut list = Vec::with_capacity(260);
        if tough {
            // The skin was under tension throughout, so every branch of a crack lets go of a lot at once.
            for _ in 0..(20.0 + 90.0 * area).min(140.0) as usize {
                let w = rng.log_range(1.5e-6, 9e-6);
                let p = pa * k * 0.30 * rng.spread(0.5) * if rng.next() & 1 == 0 { -1.0 } else { 1.0 };
                list.push(WEDGED.knock(STEP * rng.uni(), w, p, rng));
            }
            // The dice are now too wide for the frame. They shift and tick until the pane lets go.
            for _ in 0..(25.0 + 80.0 * area).min(130.0) as usize {
                let u = rng.expo().powf(1.4);
                let w = rng.log_range(3e-6, 24e-6);
                let p = pa * k * 0.11 * rng.spread(0.9) / (1.0 + 0.7 * u);
                list.push(WEDGED.knock(0.0015 + 0.10 * u, w, p, rng));
            }
            // It goes on creaking for a second or two, as often in every tenfold of time.
            for _ in 0..(20.0 + 90.0 * area).min(80.0) as usize {
                let p = pa * k * 0.055 * rng.spread(0.9);
                list.push(WEDGED.knock(rng.log_range(0.03, 2.2), rng.log_range(5e-6, 34e-6), p, rng));
            }
            let (mid, half) = self.stands(pane, at, area);
            self.litter(t, mid, half, (130.0 * area).min(90.0) as usize, true, 0.35, rng);
        } else {
            // Long cracks part the pane into shards, which ring as soon as they are cut free.
            for _ in 0..(4.0 + 40.0 * area).min(60.0) as usize {
                let w = rng.log_range(3e-6, 34e-6);
                let p = pa * k * 0.36 * rng.spread(0.7) * if rng.next() & 1 == 0 { -1.0 } else { 1.0 };
                list.push(SHARDS.knock(STEP * rng.uni(), w, p, rng));
            }
            // Splinters part from every edge and grind between the shards.
            for _ in 0..(10.0 + 90.0 * area).min(130.0) as usize {
                let u = rng.expo().powf(1.3);
                let p = pa * k * 0.10 * rng.spread(0.9) / (1.0 + u);
                list.push(WEDGED.knock(0.001 + 0.045 * u, rng.log_range(4e-6, 60e-6), p, rng));
            }
            // Edge against edge as they settle: a few shards chatter, each at its own pitches.
            for _ in 0..(2.0 + 5.0 * area).min(9.0) as usize {
                let own = [rng.log_range(600.0, 3200.0), rng.log_range(2400.0, 6500.0), rng.log_range(4500.0, 12_000.0)];
                let (mut when, mut gap) = (0.003 + 0.05 * rng.expo(), rng.log_range(0.006, 0.03));
                let mut p = pa * k * 0.11 * rng.spread(0.6);
                for _ in 0..7 {
                    let f = own[(rng.next() % 3) as usize];
                    list.push(Ring { f: (f, f), ..SHARDS }.knock(when, rng.log_range(8e-6, 60e-6), p, rng));
                    when += gap;
                    gap *= rng.range(0.6, 1.15);
                    p *= rng.range(0.55, 0.95);
                }
            }
        }
        self.add_knocks(Knocks::new([e; 3], t, list));
        self.shake_pane(t, pane, at, 0.35 * area, 0.0006, if tough { 160.0 } else { 45.0 });
    }

    /// Height of the middle of a pane and half of how far it reaches up and down.
    fn stands(&self, pane: i32, at: V3, area: f32) -> (V3, f32) {
        match self.pane(pane.max(0) as usize) {
            Some(s) => (s.c, (0..3).map(|k| (s.ax[k][1] * s.h[k]).abs()).fold(0.0, f32::max)),
            None => (at, 0.5 * area.sqrt()),
        }
    }

    /// What is too small for the simulation to follow, loose dice or splinters off the edges of the cracks,
    /// falls from all over the pane and bounces. The pieces themselves land with events of their own.
    /// `late` is how long they go on coming loose, s.
    fn litter(&mut self, t: f64, mid: V3, half: f32, many: usize, dice: bool, late: f32, rng: &mut Rng) {
        // Of one of them after a fall of a metre and a half.
        let pa = if dice { 0.75 } else { 0.45 };
        if many == 0 || self.lost(mid, pa) {
            return;
        }
        let ground = self.floor_under(mid);
        let spot = |x: f32, z: f32| [mid[0] + x, ground + 0.03, mid[2] + z];
        let e = [self.emitter(spot(0.25, 0.0), None), self.emitter(spot(0.45, 0.6), None), self.emitter(spot(-0.35, -0.6), None)];
        // They come down over about a third of a second.
        let crowd = 1.0 + many as f32 * AT_ONCE / 0.33;
        let k = self.loud(pa * crowd.sqrt()) * self.push_of(PUSH);
        let mut list = Vec::with_capacity(many * 2);
        for i in 0..many {
            let height = (mid[1] - ground + half * rng.bi()).max(0.05);
            let fall = (2.0 * height / 9.81).sqrt();
            // Most part with the crack, some hang on until something shifts.
            let mut when = fall * rng.range(1.0, 1.06) + late * rng.expo().powi(2) * 0.5;
            let mut v = 9.81 * fall;
            let p = pa * k * (v / 5.4) * rng.spread(if dice { 0.55 } else { 0.85 });
            let at = (rng.next() % 3) as u8;
            if !dice && i % 9 == 0 {
                // A splinter long enough to ring.
                let (m, mut own) = (rng.log_range(0.15e-3, 1.5e-3), Rng::new(rng.next() as u64));
                let push = self.clink(t + when as f64, e[at as usize], &GLASS, m, 1.6 * p, &mut own, rng);
                list.extend(push.map(|x| Knock { t: when + x.t, at, ..x }));
                continue;
            }
            let mut p = p;
            for _ in 0..1 + rng.next() % 3 {
                let small = if dice { 1.0 } else { 0.7 };
                let one = die(when, p, rng);
                list.push(Knock { w: one.w * small, at, ..one });
                v *= rng.range(0.2, 0.45);
                when += 2.0 * v / 9.81;
                p *= rng.range(0.2, 0.5);
            }
        }
        self.add_knocks(Knocks::new(e, t, list));
    }

    /// The pane lets go. Its pieces are followed one by one and land with events of their own, so
    /// this is only what they do to each other on the way down, and what is too small to be followed.
    pub(super) fn collapse(&mut self, t: f64, pane: i32, at: V3, area: f32, pieces: f32, rng: &mut Rng) {
        let area = area.clamp(0.02, 12.0);
        let tough = self.toughened(pane);
        self.set_pane(pane.max(0) as usize, true);
        let (mid, half) = self.stands(pane, at, area);
        if !tough {
            // Every metre of crack sheds splinters from both its edges.
            let cracks = 2.0 * (area * pieces.clamp(3.0, 400.0)).sqrt();
            self.litter(t, mid, half, (11.0 * cracks).min(260.0) as usize, false, 0.12, rng);
            return;
        }
        // The simulation frees three to seven loose dice with every clump.
        self.litter(t, mid, half, (5.0 * pieces).clamp(40.0 * area, 420.0) as usize, true, 0.05, rng);
        let pa = 7.0;
        if self.lost(mid, pa) {
            return;
        }
        let floor = self.floor_under(mid);
        let low = [mid[0], (mid[1] - 0.6 * half).max(floor + 0.05), mid[2]];
        let e = [self.emitter(mid, None), self.emitter(low, None)];
        let k = self.loud(pa) * self.push_of(PUSH);
        let fall = (2.0 * (mid[1] - floor + half).max(0.1) / 9.81).sqrt();
        let mut list = Vec::with_capacity(420);
        for _ in 0..(90.0 * area).min(400.0) as usize {
            let u = 0.5 * (rng.uni() + rng.uni()) * rng.range(0.4, 1.0);
            let w = rng.log_range(5e-6, 30e-6);
            let p = pa * k * 0.22 * rng.spread(0.8);
            list.push(Knock { at: (u > 0.45) as u8, ..WEDGED.knock(fall * 1.1 * u, w, p, rng) });
        }
        self.add_knocks(Knocks::new([e[0], e[1], e[1]], t, list));
    }

    pub(super) fn crack(&mut self, t: f64, mat: usize, at: V3, p: [f32; 4], rng: &mut Rng) {
        let m = self.mats.list[mat];
        let (energy, long) = (p[0].max(1e-4), p[1].max(0.005));
        let pa = (2.6 * energy.powf(0.5)).min(40.0);
        if self.lost(at, pa) {
            return;
        }
        let k = self.loud(pa) * pa;
        let e = self.emitter(at, None);
        // Pushes of the first break and of those that follow, over how long, and what rings after.
        let mute = Ring { f: (0.0, 0.0), t60: (1.0, 1.0), share: 0.0 };
        let (w, tau, ring) = match m.family {
            Family::Wood => ((25e-6, 160e-6), 0.012, Ring { f: (500.0, 5200.0), t60: (0.027, 0.2), share: 0.3 }),
            Family::Glass => ((3e-6, 20e-6), 0.006, SHARDS),
            Family::Board | Family::Paper => ((60e-6, 250e-6), 0.010, mute),
            _ => ((8e-6, 50e-6), 0.006, mute),
        };
        let mut list = vec![Knock { w: 0.7 * w.1, p: k, ..Default::default() }];
        for _ in 0..(3.0 + 40.0 * long).min(60.0) as usize {
            let u = rng.expo();
            let p = 0.35 * k * (-0.5 * u).exp() * rng.spread(0.7);
            list.push(ring.knock(tau * (1.0 + 2.0 * long.min(2.0)) * u, rng.log_range(w.0, w.1), p, rng));
        }
        self.add_knocks(Knocks::new([e; 3], t, list));
    }
}

/// Distance over the ground.
fn len2(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
