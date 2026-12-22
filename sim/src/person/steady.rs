//! A hidden hand under the player's own shooter. When his weight runs further from his feet than a normal step takes it, or his
//! trunk tips, it pushes back a little. It is the one force in the room that comes from nowhere: Cal agreed to it for him alone,
//! until the walk he has learned holds up without it. It is capped well below what a real shove or a wound does, it never lifts
//! him, and it lets go of anyone who is hurt, falling or on the floor.
use super::*;

/// Most it pushes, as a share of body weight, and most it turns the trunk, N·m for each kilogram.

/// How far the weight may be from the middle of the feet, m, and the trunk from upright, rad, before it wakes.

/// Past this tilt he is falling, and it lets him.
const LOST: f64 = 0.9;

#[derive(Clone, Copy, Debug, Default)]
pub struct Steady {
    /// 0 off to 1 on, eased so that it never jerks.
    grip: f64,
    /// What it did last, N and N·m, for the physics overlay.
    pub push: V3,
    pub turn: V3,
}

/// What is left of `x` beyond a length that costs nothing.
fn beyond(x: V3, free: f64) -> V3 { let l = x.length(); if l > free { x * ((l - free) / l) } else { V3::ZERO } }
fn cap(x: V3, most: f64) -> V3 { let l = x.length(); if l > most { x * (most / l) } else { x } }

impl Steady {
    pub fn hold(&mut self, p: &Person, w: &mut World, vel: [f64; 2], dt: f64) {
        let [PUSH, TURN, FREE, TILT] = *env();
        let (c, v) = p.com(w);
        let feet = [FOOT_L, FOOT_R].map(|f| w.origin(p.seg[f]));
        let mid = (feet[0] + feet[1]) * 0.5;
        let up = w.kin[p.seg[CHEST] as usize].q * V3::Y;
        let legs = p.stand[0].min(p.stand[1]) * p.tone * p.vigor;
        let sound = legs > 0.8 && up.y > cos(LOST) && c.y - mid.y > 0.4 * p.leg && p.load[FOOT_L] + p.load[FOOT_R] > 0.05;
        self.grip = (self.grip + if sound { dt / 0.3 } else { -dt / 0.15 }).clamp(0.0, 1.0);
        let m = p.weight / G;
        let pace = (G / (c.y - mid.y).max(0.3)).sqrt();
        let off = v3(c.x - mid.x, 0.0, c.z - mid.z) + v3(v.x - vel[0], 0.0, v.z - vel[1]) / pace;
        self.push = cap(-beyond(off, FREE) * m * pace * pace, PUSH * p.weight) * self.grip;
        let tip = up.cross(V3::Y);
        let spin = w.kin[p.seg[CHEST] as usize].w;
        let lean = beyond(tip, TILT);
        self.turn = if lean == V3::ZERO { V3::ZERO } else { cap(lean * 8.0 * m - v3(spin.x, 0.0, spin.z) * 0.8 * m, TURN * m) * self.grip };
        for (s, share) in [(0, 0.5), (CHEST, 0.5)] {
            let b = p.seg[s];
            let at = w.kin[b as usize].x;
            w.impulse_at(b, at, self.push * share * dt);
            w.twist(b, self.turn * share * dt);
        }
    }
}

fn env() -> &'static [f64; 4] { static E: std::sync::OnceLock<[f64; 4]> = std::sync::OnceLock::new(); E.get_or_init(|| std::env::var("ST").ok().map_or([0.15, 1.0, 0.12, 0.12], |s| { let v: Vec<f64> = s.split(',').map(|x| x.parse().unwrap()).collect(); [v[0], v[1], v[2], v[3]] })) }
