//! What a bullet does to what it hits.

use crate::dsp::*;
use crate::engine::Engine;
use crate::materials::Family;
use crate::room::*;
use crate::voices::*;
use super::default_dims;

impl Engine {
    pub(super) fn bullet(&mut self, t: f64, mats: (usize, usize), at: V3, n: V3, p: [f32; 4], rng: &mut Rng) {
        let mat = if self.mats.name(mats.0) == "lead" || self.mats.name(mats.0) == "copper" { mats.1 } else { mats.0 };
        let m = self.mats.list[mat];
        let (lost, vin, vout, how) = (p[0].max(0.0), p[1].max(1.0), p[2], p[3] as i32);
        let hit = (lost / 450.0).clamp(0.02, 6.0).sqrt();
        let mass = (2.0 * lost / (vin * vin - vout * vout).max(vin * vin * 0.05)).clamp(0.002, 0.04);
        let e = self.emitter(at, None);
        let j = mass * (vin - vout * if how == 2 { 0.7 } else { 1.0 }).max(0.0);
        let mut kid = |s: u64| Rng::new(mix(rng.next() as u64 ^ s));
        let (r1, r2, r3, r4) = (kid(1), kid(2), kid(3), kid(4));
        let up = at[1].max(0.05);
        let name = self.mats.name(mat).to_string();
        match (m.family, name.as_str()) {
            (Family::Stone, _) => {
                let hard = match name.as_str() {
                    "plaster" => 0.5,
                    "brick" => 0.8,
                    "tile" => 1.25,
                    _ => 1.0,
                };
                let pa = 60.0 * hit * hard;
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Blast { t: 45e-6 / hard, b: 1.2 } });
                self.add_burst(Burst::new(e, t, 0.00004, 0.0011, 3600.0 * hard * rng.range(0.85, 1.2), 0.5, pa * k * 0.62, r1));
                self.add_burst(Burst::new(e, t, 0.0003, 0.006, 900.0 * hard * rng.range(0.85, 1.2), 0.6, pa * k * 0.10, r2));
                self.add_burst(Burst::new(e, t, 0.0005, 0.005, 260.0, 0.9, pa * k * 0.045, r3).low());
                self.rain(t + 0.02, e, at, up, 46.0 * hit * hard, (2400.0 * hard, 10_500.0), 0.05 / hard, 0.16, r4);
                if name == "tile" {
                    let i = self.fixed_body(1000 + mat as i32, mat, default_dims(&m), at);
                    let g = self.bodies[i].mode_sum() * j * 0.25;
                    let k = self.loud(g);
                    self.bodies[i].strike(t, 40e-6, j * k * 0.25, 0.0, 0.0, rng.uni(), None);
                }
            }
            (Family::Board | Family::Paper, _) => {
                let pa = 16.0 * hit.powf(0.7);
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Push { t: 0.0011 * rng.range(0.85, 1.2) } });
                self.add_burst(Burst::new(e, t, 0.00025, 0.0038, rng.range(620.0, 860.0), 0.7, pa * k * 0.50, r1));
                self.add_burst(Burst::new(e, t, 0.0002, 0.0016, rng.range(2100.0, 3000.0), 0.6, pa * k * 0.16, r2));
                let (id, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                let i = self.fixed_body(id, mat, dims, at);
                let g = self.bodies[i].mode_sum() * j * 0.6;
                let k = self.loud(g.max(1.0));
                self.bodies[i].strike(t, 0.0011, j * k, 0.0, 0.0, rng.uni(), None);
                self.rain(t + 0.01, e, at, up, 70.0 * hit, (650.0, 3600.0), 0.35, 0.05, r3);
            }
            (Family::Metal, _) => {
                let (id, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                let i = self.fixed_body(id, mat, dims, at);
                let pa = 70.0 * hit;
                let g = self.bodies[i].mode_sum() * j * 0.5 + pa;
                let k = self.loud(g);
                self.bodies[i].strike(t, 85e-6 * rng.range(0.85, 1.2), j * k, 0.0, 0.0, rng.uni(), None);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Blast { t: 38e-6, b: 1.2 } });
                self.add_burst(Burst::new(e, t, 0.00003, 0.0009, 5200.0 * rng.range(0.85, 1.2), 0.6, pa * k * 0.4, r1));
                self.rain(t + 0.01, e, at, up, 9.0 * hit, (5200.0, 14_000.0), 0.006, 0.02, r2);
            }
            (Family::Wood, _) => {
                let pa = 30.0 * hit;
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Push { t: 0.00055 * rng.range(0.85, 1.2) } });
                self.add_burst(Burst::new(e, t, 0.0001, 0.0024, rng.range(900.0, 1500.0), 0.7, pa * k * 0.35, r1));
                let (id, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                let i = self.fixed_body(id, mat, dims, at);
                let g = self.bodies[i].mode_sum() * j * 0.6;
                let k2 = self.loud(g);
                self.bodies[i].strike(t, 0.00055, j * k2, 0.0, 0.0, rng.uni(), None);
                self.split(t, e, 5.0 * hit, pa * k * 0.30, 0.009, (900.0, 4200.0), 0.10, r2);
                self.rain(t + 0.02, e, at, up, 12.0 * hit, (1400.0, 5000.0), 0.10, 0.05, r3);
            }
            (Family::Glass, _) => {
                let pa = 18.0 * hit.max(0.4);
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Blast { t: 35e-6, b: 1.2 } });
                self.add_burst(Burst::new(e, t, 0.00003, 0.0012, 7200.0 * rng.range(0.85, 1.2), 0.4, pa * k * 0.75, r1));
                let (id, dims) = self.room.solid_at(at, mat).map(|(i, s)| (i as i32, s.dims())).unwrap_or((1000 + mat as i32, default_dims(&m)));
                let i = self.fixed_body(id, mat, dims, at);
                let g = self.bodies[i].mode_sum() * j * 0.6;
                let k2 = self.loud(g.max(1.0));
                self.bodies[i].strike(t, 0.0003, j * k2, 0.0, 0.0, rng.uni(), None);
                if name == "glass_annealed" {
                    self.split(t, e, 60.0 * hit, pa * k * 0.30, 0.010, (2600.0, 15_000.0), 0.05, r2);
                    self.rain(t + 0.01, e, at, up, 45.0 * hit, (3200.0, 14_000.0), 0.03, 0.12, r3);
                }
            }
            (Family::Plastic, _) => {
                let pa = 9.0 * hit;
                let k = self.loud(pa);
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Push { t: 0.0004 } });
                self.add_burst(Burst::new(e, t, 0.0001, 0.0022, rng.range(1300.0, 2200.0), 0.8, pa * k * 0.4, r1));
            }
            (Family::Soft, _) => {
                let armour = name == "kevlar";
                let pa = if armour { 7.0 } else { 3.4 } * hit.powf(0.6);
                let k = self.loud(pa);
                let len = if armour { 0.0016 } else { 0.0010 };
                self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Push { t: len } });
                self.add_burst(Burst::new(e, t, 0.0004, if armour { 0.009 } else { 0.006 }, rng.range(230.0, 380.0), 0.8, pa * k * 0.45, r1).low());
                self.add_burst(Burst::new(e, t, 0.0002, 0.0022, rng.range(1000.0, 1700.0), 0.6, pa * k * 0.16, r2));
            }
        }
        if how == 2 && vout > 60.0 {
            let d = unit(n, [0.0, 1.0, 0.0]);
            let life = (self.room.flight(add(at, mul(d, 0.05)), d) / vout).clamp(0.02, 0.45);
            let pa = 1.6 * (vout / 250.0);
            let k = self.loud(pa);
            let seed = Rng::new(rng.next() as u64);
            let f = rng.range(2300.0, 5200.0) * (vout / 300.0).powf(0.5);
            self.whines.push(Whine { e, t0: t + 0.0004, life: life * 1.4, f, drop: rng.range(0.25, 0.5), p: pa * k, tumble: rng.range(160.0, 420.0), phase: [0.0; 2], rng: seed, svf: Svf::default() });
        }
    }

    pub(super) fn wound(&mut self, t: f64, at: V3, p: [f32; 4], rng: &mut Rng) {
        let hit = (p[1].max(0.0) / 300.0).clamp(0.05, 4.0).sqrt();
        let pa = 1.6 * hit;
        let k = self.loud(pa);
        let e = self.emitter(at, None);
        self.add_burst(Burst::new(e, t, 0.0009, 0.0045, rng.range(420.0, 720.0), 0.8, pa * k * 0.5, *rng));
    }
}
