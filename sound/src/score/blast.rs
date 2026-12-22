//! The muzzle: the blast in three directions, its roughness, and the crack the bullet drags along.

use crate::beam::LOBES;
use crate::dsp::*;
use crate::engine::{port, Engine};
use crate::room::*;
use crate::space::{Bore, Track};
use crate::voices::*;

/// One direction's share of a blast, pascal at one metre and milliseconds: a push that falls
/// through zero after `d`, then the swells and hollows of the gas that follows it.
struct Lobe {
    peak: f32,
    d: f32,
    b: f32,
    humps: [(f32, f32, f32); 3],
    /// Level of the small shocks at their strongest, when they are, and how fast they fade.
    rough: f32,
    rise: f32,
    fall: f32,
}

struct Gun {
    calibre: f32,
    bullet_len: f32,
    /// Muzzle pressure times bullet speed of the rounds that were measured: .357 SIG, 5.56 mm and
    /// buckshot. A 9 mm is weaker than the first, and comes out as weak as it was measured to be.
    power: f32,
    lobes: [Lobe; LOBES],
}

/// The blast that the loudness law is applied to, Pa at one metre ahead of a pistol.
const BLAST: f32 = 10_300.0;

/// Fitted to the mean of 9, 10 and 3 shots per direction, recorded 3 m from the muzzle.
const GUNS: [Gun; 3] = [
    Gun {
        calibre: 9.0e-3,
        bullet_len: 0.0155,
        power: 45e6 * 411.0,
        lobes: [
            Lobe { peak: 8940.0, d: 0.494, b: 0.60, humps: [(-0.205, 0.439, 0.179), (0.307, 0.804, 0.759), (0.0, 0.0, 1.0)], rough: 560.0, rise: 0.45, fall: 0.55 },
            Lobe { peak: 6290.0, d: 0.545, b: 1.08, humps: [(-0.235, 0.179, 0.382), (0.178, 0.812, 0.399), (0.0, 0.0, 1.0)], rough: 400.0, rise: 0.45, fall: 0.60 },
            Lobe { peak: 2200.0, d: 0.376, b: 1.10, humps: [(-0.212, 0.440, 0.144), (0.059, 0.847, 0.203), (0.0, 0.0, 1.0)], rough: 300.0, rise: 0.40, fall: 0.50 },
        ],
    },
    Gun {
        calibre: 5.7e-3,
        bullet_len: 0.0230,
        power: 72e6 * 890.0,
        lobes: [
            Lobe { peak: 11_900.0, d: 0.608, b: 0.76, humps: [(-0.166, 0.336, 0.494), (0.257, 1.040, 0.654), (0.0, 0.0, 1.0)], rough: 620.0, rise: 0.7, fall: 1.3 },
            Lobe { peak: 6110.0, d: 0.860, b: 1.81, humps: [(-0.287, 0.144, 0.404), (0.087, 0.748, 0.331), (0.0, 0.0, 1.0)], rough: 620.0, rise: 0.6, fall: 1.7 },
            Lobe { peak: 1480.0, d: 0.418, b: 1.32, humps: [(-0.264, 0.677, 0.309), (0.204, 0.887, 0.133), (0.0, 0.0, 1.0)], rough: 330.0, rise: 0.4, fall: 2.0 },
        ],
    },
    Gun {
        calibre: 18.5e-3,
        bullet_len: 0.0250,
        power: 6.5e6 * 400.0,
        lobes: [
            Lobe { peak: 9610.0, d: 0.814, b: 0.95, humps: [(-0.186, 1.110, 0.468), (0.229, 0.721, 0.413), (-0.013, 2.204, 0.185)], rough: 820.0, rise: 0.5, fall: 1.4 },
            Lobe { peak: 5850.0, d: 0.991, b: 2.81, humps: [(-0.214, 0.133, 0.131), (0.199, 0.947, 0.310), (-0.193, 1.628, 0.551)], rough: 620.0, rise: 0.4, fall: 1.9 },
            Lobe { peak: 1660.0, d: 0.730, b: 0.70, humps: [(-0.325, 0.423, 0.117), (0.720, 1.258, 0.252), (-0.202, 2.017, 0.342)], rough: 380.0, rise: 0.4, fall: 1.7 },
        ],
    },
];

/// Peak and length of a bullet's shock one metre off its line (Whitham), Pa and s. Three AR-15 shots
/// recorded 0.85 and 1.62 m off the line carry a quarter more push than the formula, in the same time.
fn whitham(m: f32, g: &Gun) -> (f32, f32) {
    let (b, slim) = ((m * m - 1.0).max(0.02), g.bullet_len.powf(0.25));
    (1.25 * 0.53 * 101_325.0 * b.powf(0.125) * g.calibre / slim, 1.82 * m * g.calibre / (344.0 * b.powf(0.375) * slim))
}

impl Engine {
    pub(super) fn muzzle(&mut self, t: f64, at: V3, dir: V3, p: [f32; 4], rng: &mut Rng) {
        let gun = (p[0].max(0.0) as usize).min(2);
        let g = &GUNS[gun];
        let v = p[3].max(30.0);
        let axis = unit(dir, [1.0, 0.0, 0.0]);
        // Blast scaling after Fansler: length grows with the root of the power leaving the bore.
        let power = (p[1].max(1e5) * v / g.power).clamp(0.05, 8.0);
        let (loudness, length) = (power.powf(0.6), power.powf(0.3));
        let e = self.emitter(at, Some(Bore { dir: axis, gun }));
        // One gain for every gun, so that they differ in the mix as much as they do in the open.
        let k = self.loud(BLAST) * loudness * rng.spread(0.03);
        let length = length * rng.spread(0.04);
        for (i, l) in g.lobes.iter().enumerate() {
            let e = port(e, i);
            let ms = 1e-3 * length;
            let peak = l.peak * k;
            self.add_shock(Shock { e, t0: t, p: peak, wave: Wave::Blast { t: l.d * ms * rng.spread(0.03), b: l.b } });
            // The bow of the shock, too thin to hear at full speed.
            self.add_shock(Shock { e, t0: t, p: peak * rng.range(0.7, 1.3), wave: Wave::Blast { t: 40e-6, b: 4.0 } });
            for (a, start, d) in l.humps.into_iter().filter(|h| h.0 != 0.0) {
                let t0 = t + (start * ms * rng.spread(0.06)) as f64;
                self.add_shock(Shock { e, t0, p: peak * a * rng.spread(0.08), wave: Wave::Hump { t: d * ms * rng.spread(0.06) } });
            }
            let r = Rng::new(rng.next() as u64);
            self.crackles.push(Crackle::new(e, t, l.rise * ms, l.fall * ms, l.rough * k * rng.spread(0.12), r));
        }

        let m = v / 344.0;
        if m > 1.02 {
            let me = self.me.pos;
            let to = sub(me, at);
            let along = dot(to, axis);
            let off = len(sub(to, mul(axis, along))).max(0.25);
            let src = along - off / (m * m - 1.0).sqrt();
            let far = self.flight(at, axis);
            // Heard or fired out of doors it comes from one point of the flight.
            let open = self.abroad(at) || self.abroad(me);
            if src > 0.05 && src < far {
                let from = add(at, mul(axis, src));
                let when = t + (src / v) as f64;
                self.crack_from_muzzle.retain(|c| c.0 > self.now - 0.1);
                self.crack_from_muzzle.push((when + (len(sub(me, from)) / 344.0) as f64, from));
                if open {
                    self.snap(when, from, off, v, g, rng);
                }
            }
            // A shock that hardly outruns the bullet has not formed by the end of a room.
            let formed = ((m - 1.1) / 0.2).clamp(0.0, 1.0);
            if formed > 0.0 && !open {
                let (p, wave) = whitham(m, g);
                let e = self.track(Track { from: at, dir: axis, v, len: far, wave });
                let p = p * formed * self.loud(BLAST) * rng.spread(0.05);
                self.add_shock(Shock { e, t0: t, p, wave: Wave::Crack { t: wave * rng.range(0.94, 1.06) } });
            }
        }
    }

    /// Ballistic shock of a bullet that comes from elsewhere: short N-wave from the point it is nearest.
    fn snap(&mut self, t: f64, from: V3, off: f32, v: f32, g: &Gun, rng: &mut Rng) {
        let (p, wave) = whitham(v / 344.0, g);
        let (p, dur) = (p * off.powf(-0.75), wave * off.powf(0.25));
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
