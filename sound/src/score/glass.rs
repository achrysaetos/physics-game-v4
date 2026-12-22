//! Glass and other brittle things giving way.

use super::{key, FIXED, PUSH};
use crate::dsp::*;
use crate::engine::Engine;
use crate::materials::Family;
use crate::plates::Plate;
use crate::room::*;
use crate::voices::*;
use std::f32::consts::PI;

/// The front crosses this much of its way between two events of the simulation, s.
const STEP: f32 = 1.7e-4;
/// Loss factor of a shard that hangs free, and of one still wedged between its neighbours.
const FREE: f32 = 0.004;
const WEDGED: f32 = 0.022;

fn rings(f: f32, loss: f32, rng: &mut Rng) -> (f32, f32) {
    (f, PI * f * loss * rng.range(0.6, 1.8) + 12.0)
}

impl Engine {
    fn toughened(&self, pane: i32) -> bool {
        self.room.panes.get(pane.max(0) as usize).is_none_or(|s| self.mats.name(s.mat) != "glass_annealed")
    }

    /// Bends the pane as a whole and leaves it `choke` 1/s less able to ring.
    fn shake_pane(&mut self, t: f64, pane: i32, at: V3, j: f32, len: f32, choke: f32) {
        let Some(s) = self.room.panes.get(pane.max(0) as usize) else { return };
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
        let pa = if tough { 34.0 } else { 26.0 };
        if self.lost(at, pa) {
            return;
        }
        let e = self.emitter(at, None);
        let k = self.loud(pa) * self.push_of(PUSH);
        let mut list = Vec::with_capacity(260);
        if tough {
            // The skin was under tension throughout, so every branch of a crack lets go of a lot at once.
            for _ in 0..(20.0 + 90.0 * area).min(140.0) as usize {
                let w = rng.log_range(2.0e-6, 14e-6);
                let p = pa * k * 0.30 * rng.spread(0.5) * if rng.next() & 1 == 0 { -1.0 } else { 1.0 };
                let (f, sigma) = rings(rng.log_range(4500.0, 19_000.0), WEDGED, rng);
                list.push(Knock { t: STEP * rng.uni(), w, p, f, sigma, ring: 0.25 * p, at: 0 });
            }
            // The dice are now too wide for the frame. They shift and tick until the pane lets go.
            for _ in 0..(8.0 + 45.0 * area).min(90.0) as usize {
                let u = rng.expo();
                let w = rng.log_range(4e-6, 26e-6);
                let p = pa * k * 0.055 * rng.spread(0.9) * (-0.35 * u).exp();
                let (f, sigma) = rings(rng.log_range(3000.0, 14_000.0), WEDGED, rng);
                list.push(Knock { t: 0.0015 + 0.09 * u, w, p, f, sigma, ring: 0.3 * p, at: 0 });
            }
        } else {
            // Long cracks part the pane into shards, which ring as soon as they are cut free.
            for _ in 0..(3.0 + 24.0 * area).min(40.0) as usize {
                let w = rng.log_range(3e-6, 22e-6);
                let p = pa * k * 0.42 * rng.spread(0.6) * if rng.next() & 1 == 0 { -1.0 } else { 1.0 };
                let (f, sigma) = rings(rng.log_range(1500.0, 13_000.0), 0.5 * WEDGED, rng);
                list.push(Knock { t: STEP * rng.uni(), w, p, f, sigma, ring: 0.4 * p, at: 0 });
            }
            // Edge against edge as they settle: a few shards chatter, each at its own pitches.
            for _ in 0..(2.0 + 5.0 * area).min(9.0) as usize {
                let own = [rng.log_range(900.0, 3200.0), rng.log_range(2400.0, 6500.0), rng.log_range(4500.0, 12_000.0)];
                let (mut when, mut gap) = (0.003 + 0.05 * rng.expo(), rng.log_range(0.006, 0.03));
                let mut p = pa * k * 0.11 * rng.spread(0.6);
                for _ in 0..7 {
                    let (f, sigma) = rings(own[(rng.next() % 3) as usize], FREE, rng);
                    list.push(Knock { t: when, w: rng.log_range(5e-6, 24e-6), p, f, sigma, ring: 0.45 * p, at: 0 });
                    when += gap;
                    gap *= rng.range(0.6, 1.15);
                    p *= rng.range(0.55, 0.95);
                }
            }
        }
        self.add_crackle(Crackle::new([e; 3], t, list));
        self.shake_pane(t, pane, at, 0.35 * area, 0.0006, if tough { 160.0 } else { 45.0 });
    }

    /// The pane lets go. Its pieces are followed one by one and land with events of their own, so
    /// this is only what they do to each other on the way down.
    pub(super) fn collapse(&mut self, t: f64, pane: i32, at: V3, area: f32, _pieces: f32, rng: &mut Rng) {
        let area = area.clamp(0.02, 12.0);
        let tough = self.toughened(pane);
        self.set_pane(pane.max(0) as usize, true);
        if !tough {
            return;
        }
        let (mid, half) = match self.room.panes.get(pane.max(0) as usize) {
            Some(s) => (s.c, (0..3).map(|k| (s.ax[k][1] * s.h[k]).abs()).fold(0.0, f32::max)),
            None => (at, 0.5 * area.sqrt()),
        };
        let pa = 7.0;
        if self.lost(mid, pa) {
            return;
        }
        let low = [mid[0], (mid[1] - 0.6 * half).max(0.05), mid[2]];
        let e = [self.emitter(mid, None), self.emitter(low, None)];
        let k = self.loud(pa) * self.push_of(PUSH);
        let fall = (2.0 * (mid[1] + half).max(0.1) / 9.81).sqrt();
        let mut list = Vec::with_capacity(420);
        for _ in 0..(90.0 * area).min(400.0) as usize {
            let u = 0.5 * (rng.uni() + rng.uni()) * rng.range(0.4, 1.0);
            let w = rng.log_range(5e-6, 30e-6);
            let p = pa * k * 0.22 * rng.spread(0.8);
            let (f, sigma) = rings(rng.log_range(2800.0, 15_000.0), WEDGED, rng);
            list.push(Knock { t: fall * 1.1 * u, w, p, f, sigma, ring: 0.3 * p, at: (u > 0.45) as u8 });
        }
        self.add_crackle(Crackle::new([e[0], e[1], e[1]], t, list));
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
        let (w, tau, ring, loss) = match m.family {
            Family::Wood => ((25e-6, 160e-6), 0.012, (500.0, 3600.0), 0.05),
            Family::Glass => ((3e-6, 20e-6), 0.006, (2500.0, 15_000.0), 0.008),
            Family::Board | Family::Paper => ((60e-6, 250e-6), 0.010, (0.0, 0.0), 0.0),
            _ => ((8e-6, 50e-6), 0.006, (0.0, 0.0), 0.0),
        };
        let mut list = vec![Knock { w: 0.7 * w.1, p: k, ..Default::default() }];
        for _ in 0..(3.0 + 40.0 * long).min(60.0) as usize {
            let u = rng.expo();
            let p = 0.35 * k * (-0.5 * u).exp() * rng.spread(0.7);
            let (f, sigma) = if ring.0 > 0.0 { rings(rng.log_range(ring.0, ring.1), loss, rng) } else { (0.0, 0.0) };
            list.push(Knock { t: tau * (1.0 + 2.0 * long.min(2.0)) * u, w: rng.log_range(w.0, w.1), p, f, sigma, ring: 0.4 * p, at: 0 });
        }
        self.add_crackle(Crackle::new([e; 3], t, list));
    }
}

/// Distance over the ground.
fn len2(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
