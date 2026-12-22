//! The muzzle: shock, escaping gas, gas burning outside, and the crack the bullet drags along.

use crate::dsp::*;
use crate::engine::Engine;
use crate::room::*;
use crate::space::Bore;
use crate::voices::*;

struct Gun {
    bore: f32,
    barrel: f32,
    calibre: f32,
    bullet_len: f32,
    /// Peak of the escaping gas noise, Hz.
    jet: f32,
    /// Level of that noise against the shock.
    hiss: f32,
    /// Centre of the rumble from gas burning outside the muzzle, Hz, and its level.
    boom: f32,
    flash: f32,
}

const GUNS: [Gun; 3] = [
    Gun { bore: 6.36e-5, barrel: 0.102, calibre: 9.0e-3, bullet_len: 0.0155, jet: 1900.0, hiss: 0.13, boom: 520.0, flash: 0.24 },
    Gun { bore: 2.55e-5, barrel: 0.368, calibre: 5.7e-3, bullet_len: 0.0230, jet: 3900.0, hiss: 0.40, boom: 430.0, flash: 0.26 },
    Gun { bore: 2.69e-4, barrel: 0.470, calibre: 18.5e-3, bullet_len: 0.0250, jet: 950.0, hiss: 0.15, boom: 215.0, flash: 0.30 },
];

impl Engine {
    pub(super) fn muzzle(&mut self, t: f64, at: V3, dir: V3, p: [f32; 4], rng: &mut Rng) {
        let gun = (p[0].max(0.0) as usize).min(2);
        let g = &GUNS[gun];
        let (pe, gas, v) = (p[1].max(1e5), p[2].max(1e-5), p[3].max(30.0));
        let axis = unit(dir, [1.0, 0.0, 0.0]);
        // Blast scaling after Fansler: the length set by how fast energy leaves the bore.
        let power = 1.25 / 0.25 * pe * v * g.bore * (1.0 + 0.125 * (v / 1000.0).powi(2));
        let reach = (power / (101_325.0 * 344.0)).sqrt();
        let side = 0.626 * reach;
        let ps = 2.05e4 * side.powf(1.25) * rng.range(0.93, 1.07);
        let r0 = (gas * 2.0e6 / 101_325.0).cbrt();
        let slow = g.barrel / (pe / 7.0e7).powf(0.25).clamp(0.4, 1.2) / 1000.0;
        let plus = (0.32 * r0 / 344.0 + 0.35 * slow) * rng.range(0.92, 1.08);
        let empty = gas * 0.4 / (pe / 330_000.0 * 0.6 * g.bore * 900.0);
        let e = self.emitter(at, Some(Bore { dir: axis, gun }));
        let k = self.loud(ps);
        let ps = ps * k;
        let lead = (g.barrel / 344.0 - g.barrel / (0.5 * v).max(344.0)).max(0.0) * 0.35;
        for i in 0..2 {
            let w = rng.range(0.04, 0.10) / (1.0 + i as f32);
            self.add_shock(Shock { e, t0: t, p: ps * w, wave: Wave::Blast { t: plus * 0.35, b: 1.6 } });
        }
        let t0 = t + (lead * rng.range(0.8, 1.2)) as f64;
        self.add_shock(Shock { e, t0, p: ps, wave: Wave::Blast { t: plus, b: rng.range(1.0, 1.35) } });
        // Gas leaves in lumps: later, weaker shocks no two shots share.
        let mut when = t0;
        for i in 0..3 {
            when += (plus * rng.range(0.7, 2.6)) as f64;
            let w = rng.range(0.05, 0.22) / (1.0 + 0.5 * i as f32);
            self.add_shock(Shock { e, t0: when, p: ps * w, wave: Wave::Blast { t: plus * rng.range(0.3, 0.8), b: 1.4 } });
        }
        let mut child = |s: u64| Rng::new(mix(rng.next() as u64 ^ s));
        let (r1, r2, r3, r4) = (child(1), child(2), child(3), child(4));
        self.add_burst(Burst::new(e, t0, 0.00012, 0.0009 + 1.5 * empty, g.jet * rng.range(0.85, 1.2), 0.42, ps * g.hiss, r1));
        self.add_burst(Burst::new(e, t0, 0.0006, 0.0035 + 3.0 * empty, g.jet * 0.42 * rng.range(0.85, 1.2), 0.5, ps * g.hiss * 0.4, r2));
        // The gas mixes with air and burns again a millisecond later: a swell that repeats, with a
        // rumble that does not.
        let flash = g.flash * rng.spread(0.14);
        let swell = 1.2 / g.boom * rng.range(0.92, 1.09);
        self.add_shock(Shock { e, t0: t0 + 3.5 * plus as f64, p: ps * flash, wave: Wave::Swell { t: swell } });
        self.add_burst(Burst::new(e, t0, 0.0011, 0.0065 + 6.0 * plus, g.boom * rng.range(0.85, 1.2), 0.8, ps * 0.26 * flash, r3).low());
        self.add_burst(Burst::new(e, t0, 0.004, 0.030, 700.0, 0.4, ps * 0.0035, r4));

        let m = v / 344.0;
        if m > 1.02 {
            let me = self.me.pos;
            let to = sub(me, at);
            let along = dot(to, axis);
            let off = len(sub(to, mul(axis, along))).max(0.25);
            let src = along - off / (m * m - 1.0).sqrt();
            let far = self.room.flight(at, axis);
            if src > 0.05 && src < far {
                let from = add(at, mul(axis, src));
                let when = t + (src / v) as f64;
                self.crack_from_muzzle.retain(|c| c.0 > self.now - 0.1);
                self.crack_from_muzzle.push((when + (len(sub(me, from)) / 344.0) as f64, from));
                self.snap(when, from, off, v, g, rng);
            }
        }
    }

    /// Ballistic shock (Whitham): short N-wave from the point on the path the listener hears.
    fn snap(&mut self, t: f64, from: V3, off: f32, v: f32, g: &Gun, rng: &mut Rng) {
        let m = v / 344.0;
        let b = m * m - 1.0;
        if b <= 0.02 {
            return;
        }
        let lq = g.bullet_len.powf(0.25);
        let p = 0.53 * 101_325.0 * b.powf(0.125) * g.calibre / (off.powf(0.75) * lq);
        let dur = 1.82 * m * off.powf(0.25) * g.calibre / (344.0 * b.powf(0.375) * lq);
        let r = len(sub(self.me.pos, from)).max(0.2);
        let pa = p * r * 0.8;
        let k = self.loud(pa);
        let e = self.emitter(from, None);
        self.add_shock(Shock { e, t0: t, p: pa * k, wave: Wave::Crack { t: dur * rng.range(0.94, 1.06) } });
        let r = Rng::new(rng.next() as u64);
        self.add_burst(Burst::new(e, t, 0.0001, 0.0016, 5200.0, 0.5, pa * k * 0.06, r));
    }

    pub(super) fn pass(&mut self, t: f64, at: V3, p: [f32; 4], rng: &mut Rng) {
        let (off, v) = (p[0].max(0.15), p[1]);
        if v > 344.0 * 1.02 {
            let near = |c: &(f64, V3)| (c.0 - t).abs() < 0.03 && len(sub(c.1, at)) < 3.0;
            if self.crack_from_muzzle.iter().any(near) {
                return;
            }
            let g = if v > 550.0 { &GUNS[1] } else { &GUNS[0] };
            self.snap(t, at, off, v, g, rng);
        } else if v > 30.0 {
            let pa = 1.2 * (v / 300.0).powi(3) / off;
            let k = self.loud(pa);
            let e = self.emitter(at, None);
            self.add_burst(Burst::new(e, t, off / v, off / v * 1.6, (0.8 * v / off).clamp(900.0, 6500.0), 0.8, pa * k, *rng));
        }
    }
}
