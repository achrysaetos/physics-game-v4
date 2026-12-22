//! Glass and other brittle things giving way.

use crate::dsp::*;
use crate::engine::Engine;
use crate::materials::Family;
use crate::room::*;
use crate::voices::*;

impl Engine {
    pub(super) fn craze(&mut self, t: f64, pane: i32, at: V3, area: f32, rng: &mut Rng) {
        let area = area.clamp(0.02, 12.0);
        let e = self.emitter(at, None);
        // Cracks run through toughened glass at about 1500 m/s and branch every centimetre.
        let run = (0.75 * area.sqrt() / 1500.0).max(0.0004);
        let pa = 5.0 * area.sqrt();
        let k = self.loud(pa) * 0.55;
        let r = Rng::new(rng.next() as u64);
        self.add_burst(Burst::new(e, t, run * 0.8, run * 1.6, 8200.0, 0.5, pa * k * 0.5, r));
        let r = Rng::new(rng.next() as u64);
        self.add_shower(Shower { e: [e; 3], t0: t, rain: Rain::Front { t: run * 3.0, after: 0.045 }, count: 90.0 * area, f: (3800.0, 17_000.0), loss: 0.09, amp: pa * k * 0.22, spread: 1.0, rng: r });
        let mat = self.mats.id("glass_tempered");
        let dims = self.pane(pane.max(0) as usize).map(|s| s.dims()).unwrap_or([area.sqrt(), area.sqrt(), 0.01]);
        let i = self.fixed_body(900 + pane.max(0), mat, dims, at);
        let g = self.bodies[i].mode_sum() * 0.4;
        let k = self.loud(g.max(0.1));
        self.bodies[i].strike(t, 0.0008, 0.4 * k, 0.0, 0.0, rng.uni(), None);
    }

    pub(super) fn collapse(&mut self, t: f64, pane: i32, at: V3, area: f32, pieces: f32, rng: &mut Rng) {
        let area = area.clamp(0.02, 12.0);
        self.set_pane(pane.max(0) as usize, true);
        let slab = self.pane(pane.max(0) as usize).cloned();
        let (mid, across, half) = match &slab {
            Some(s) => {
                let wide = (0..3).filter(|k| s.ax[*k][1].abs() < 0.7).max_by(|a, b| s.h[*a].total_cmp(&s.h[*b])).unwrap_or(0);
                let top = (0..3).max_by(|a, b| s.ax[*a][1].abs().total_cmp(&s.ax[*b][1].abs())).unwrap();
                (s.c, mul(s.ax[wide], s.h[wide]), s.h[top])
            }
            None => (at, [0.0, 0.0, 0.5 * area.sqrt()], 0.5 * area.sqrt()),
        };
        let floor = self.floor_under(at);
        let mut e = [0; 3];
        for (i, slot) in e.iter_mut().enumerate() {
            let p = add(mid, mul(across, (i as f32 - 1.0) * 0.62));
            *slot = self.emitter([p[0], 0.05 + floor, p[2]], None);
        }
        let dice = (pieces.max(area * 700.0)).min(9000.0);
        let (h0, h1) = ((mid[1] - floor - half).max(0.02), mid[1] - floor + half);
        let pa = 0.9 * area.sqrt();
        let k = self.loud(pa) * 0.5;
        let mut kid = || Rng::new(mix(rng.next() as u64));
        let (r1, r2, r3, r4, r5) = (kid(), kid(), kid(), kid(), kid());
        // Dice, then the lumps still holding together, which ring lower and hit harder.
        self.add_shower(Shower { e, t0: t, rain: Rain::Fall { h0, h1, settle: 0.22 }, count: dice, f: (4200.0, 19_000.0), loss: 0.045, amp: pa * k * 0.17, spread: 0.9, rng: r1 });
        self.add_shower(Shower { e, t0: t, rain: Rain::Fall { h0, h1, settle: 0.16 }, count: 80.0 * area, f: (1900.0, 8000.0), loss: 0.032, amp: pa * k * 0.36, spread: 0.6, rng: r2 });
        self.add_shower(Shower { e, t0: t, rain: Rain::Fade { tau: 0.55 }, count: 26.0 * area, f: (5000.0, 16_000.0), loss: 0.02, amp: pa * k * 0.07, spread: 1.0, rng: r5 });
        let fall = (2.0 * h1 / 9.81f32).sqrt();
        self.add_burst(Burst::new(e[1], t, 0.010, 0.05, 6500.0, 0.4, pa * k * 0.22, r3));
        self.add_burst(Burst::new(e[1], t, fall * 0.8, 0.10, 330.0, 0.6, pa * k * 0.16, r4).low());
    }

    pub(super) fn crack(&mut self, t: f64, mat: usize, at: V3, p: [f32; 4], rng: &mut Rng) {
        let m = self.mats.list[mat];
        let (energy, long) = (p[0].max(1e-4), p[1].max(0.005));
        let pa = (2.6 * energy.powf(0.5)).min(40.0);
        if self.lost(at, pa) {
            return;
        }
        let k = self.loud(pa);
        let e = self.emitter(at, None);
        let (f, loss, tau, snap) = match m.family {
            Family::Wood => ((500.0, 3600.0), 0.09, 0.012, 0.00030),
            Family::Glass => ((3200.0, 15_000.0), 0.012, 0.006, 0.00004),
            Family::Board | Family::Paper => ((400.0, 2400.0), 0.3, 0.010, 0.00060),
            _ => ((1200.0, 7000.0), 0.08, 0.006, 0.00010),
        };
        self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Blast { t: snap * rng.range(0.8, 1.25), b: 1.3 } });
        let count = (3.0 + 40.0 * long).min(60.0);
        let r = Rng::new(rng.next() as u64);
        self.split(t, e, count, pa * k * 0.4, tau * (1.0 + 2.0 * long.min(2.0)), f, loss, r);
    }
}
