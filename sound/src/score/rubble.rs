//! What a blow knocks loose that is too small for the simulation to follow: how it flies, where it
//! lands and what each landing sounds like.

use super::PUSH;
use crate::dsp::*;
use crate::engine::Engine;
use crate::room::*;
use crate::voices::*;
use std::f32::consts::PI;

/// Larger pieces than this land with impact events of their own.
pub const PIECE: f32 = 0.007;
const CRUMBS: usize = 170;

#[derive(Clone, Copy, Debug)]
pub struct Spill {
    pub rho: f32,
    /// All that comes loose, kg, and the longest side of the largest crumb, m.
    pub mass: f32,
    pub most: f32,
    /// How fast a crumb of 1 mm leaves, m/s. Heavier ones are slower.
    pub speed: f32,
    /// Directions it leaves in, as angles from the normal.
    pub open: (f32, f32),
    /// How long a crumb of 3 mm landing at 5 m/s takes to stop, s. Soft crumbs and soft floors take longer.
    pub touch: f32,
    /// Pitch times size, m/s, and loss factor of crumbs that ring. Zero for those that do not.
    pub ring: (f32, f32),
    /// Share that slides down the face instead of flying.
    pub clings: f32,
}

impl Engine {
    /// What a bullet knocks loose, drawn as loud as the rest of its work.
    pub(super) fn spill(&mut self, t: f64, at: V3, n: V3, s: &Spill, rng: &mut Rng) {
        self.shed(t, at, n, s, self.push_of(PUSH), rng);
    }

    /// Throws a spill from `at` out along `n` and sounds every landing. Each crumb flies on its own,
    /// so height, energy, angle and the room around it decide what is heard.
    pub(super) fn shed(&mut self, t: f64, at: V3, n: V3, s: &Spill, push: f32, rng: &mut Rng) {
        let most = s.most.min(PIECE);
        if most < 0.6e-3 || s.mass < 1e-6 {
            return;
        }
        // Sizes follow a power law: `many` crumbs of the largest size, then more and more smaller ones.
        let body = |a: f32| 0.4 * s.rho * a.powi(3);
        let many = (s.mass / (2.6 * body(most))).max(0.7);
        let n = unit(n, [0.0, 1.0, 0.0]);
        let side = unit(cross(n, if n[1].abs() > 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }), [1.0, 0.0, 0.0]);
        let up = cross(side, n);
        let wall = n[1].abs() < 0.5;
        let clear = self.flight(add(at, mul(n, 0.02)), n).max(0.3);
        let out = if wall { 0.5f32.min(0.5 * clear) } else { 0.0 };
        let ground = self.floor_under(at);
        let open = self.room.open || self.abroad(at);
        let floor = |d: f32, w: f32| [at[0] + n[0] * d + side[0] * w, ground, at[2] + n[2] * d + side[2] * w];
        let e0 = self.emitter(at, None);
        let spots = [floor(out, -0.45), floor(out * 2.2, 0.6)];
        let e = [e0, self.emitter(spots[0], None), self.emitter(spots[1], None)];
        let mut list: Vec<Knock> = Vec::with_capacity(CRUMBS * 6);
        let start = (at[1] - ground).max(0.03);
        let roof = (self.room.hi[1] - start).max(0.05);
        for i in 0..CRUMBS {
            let a = most * ((i as f32 + many) / many).powf(-0.4) * rng.range(0.75, 1.0);
            if a < 0.45e-3 {
                break;
            }
            let m = body(a) * rng.range(0.6, 1.4);
            let mut land = |t: f32, v: f32, at: u8, hush: f32, rng: &mut Rng| {
                // Crumbs are angular: one corner after another comes down before they leave again.
                let corners = if a > 0.35 * most { 1 + (rng.next() % 3) as usize } else { 1 };
                let (mut t, mut j) = (t, 1.35 * m * v);
                for _ in 0..corners {
                    let touch = s.touch * (m / (s.rho * 1.1e-8)).cbrt() * (5.0 / v.max(0.1)).powf(0.2) * rng.spread(0.55);
                    // A small body thrown into reverse: the push of a dipole.
                    let p = 2.6e-3 * j / (s.rho * touch * touch) * hush * rng.range(0.25, 1.0);
                    let (f, ring) = if s.ring.0 > 0.0 { (s.ring.0 / a * rng.range(0.6, 1.5), 0.35 * p) } else { (0.0, 0.0) };
                    let w = 0.17 * touch;
                    list.push(Knock { t, w, p, f, sigma: PI * f * s.ring.1 * rng.range(0.6, 1.6), ring, at });
                    // What it lands on gives way for longer than the corner bites.
                    if a > 0.5 * most {
                        let slow = rng.range(3.0, 7.0);
                        list.push(Knock { t, w: w * slow, p: 0.8 * p / slow, at, ..Default::default() });
                    }
                    t += a / (0.4 * v + 0.2) * rng.expo();
                    j *= rng.range(0.2, 0.8);
                }
            };
            if wall && rng.uni() < s.clings {
                // Down the face, brushing it, then onto the pile at its foot.
                let t0 = 0.02 * rng.expo();
                let fall = (2.0 * start / 9.81).sqrt() * rng.range(1.0, 1.5);
                for _ in 0..2 {
                    let u = rng.uni().sqrt();
                    land(t0 + fall * u, 1.5 + 2.0 * u, 0, 0.35, rng);
                }
                land(t0 + fall, 0.8 * (2.0 * 9.81 * start).sqrt(), 1, 1.0, rng);
                continue;
            }
            let (turn, lean) = (rng.range(0.0, 2.0 * PI), rng.range(s.open.0, s.open.1));
            let go = add(mul(n, lean.cos()), add(mul(side, lean.sin() * turn.cos()), mul(up, lean.sin() * turn.sin())));
            // Air has slowed the small ones by the time they are half way.
            let v = s.speed * (1e-3 / a).sqrt() * rng.spread(0.45) / (1.0 + 0.7e-3 / a);
            let (mut vy, along) = (v * go[1], v * dot(go, n));
            if vy > 0.0 && vy * vy > 2.0 * 9.81 * roof && !open {
                vy = 0.5 * (2.0 * 9.81 * roof).sqrt();
            }
            let mut when = (vy + (vy * vy + 2.0 * 9.81 * start).sqrt()) / 9.81;
            let mut hit = (2.0 * 9.81 * start + vy * vy).sqrt();
            if wall && along * when > clear {
                // It meets what stands opposite first and drops from there.
                let there = clear / along;
                let height = (start + vy * there - 4.9 * there * there).max(0.02);
                land(there, v * 0.8, 2, 0.5, rng);
                when = there + (2.0 * height / 9.81).sqrt();
                hit = (2.0 * 9.81 * height).sqrt();
            }
            let spot = 1 + (dot(go, side) > 0.0) as u8;
            for _ in 0..4 {
                land(when, hit, spot, 1.0, rng);
                hit *= rng.range(0.15, 0.5);
                when += 2.0 * hit / 9.81;
                if hit < 0.25 {
                    break;
                }
            }
        }
        // Heard at full speed, a push far shorter than 8 us leaves little.
        let pa = 1.5 * list.iter().map(|k| k.p * (k.w / 8e-6).min(1.0)).fold(0.0, f32::max);
        if self.lost(at, pa) {
            return;
        }
        let k = self.loud(pa) * push;
        for x in &mut list {
            x.p *= k;
            x.ring *= k;
        }
        self.add_knocks(Knocks::new(e, t, list));
    }
}
