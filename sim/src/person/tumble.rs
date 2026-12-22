//! Going down. Nobody falls like a plank: from the moment the feet cannot get under the weight any more the hips and
//! knees give and brake as far as they can, so that the seat, a hip or the knees land first. This says only how far the
//! legs want to be bent and how firmly, by the way the body is going; when and how it lands is up to the body.
use super::*;

#[derive(Clone, Debug, Default)]
pub struct Tumble {
    /// How far the legs have given up on standing, 0 to 1.
    pub on: f64,
    /// Which way the weight goes seen from the hips: x left, z ahead.
    way: V3,
    /// Since the hips are on the floor, s, and which side is up there: 1 the belly, -1 the back.
    landed: f64,
    face: f64,
}

/// Bend of hip, knee and ankle in radians going over backwards, forwards, onto the side of that leg and onto the other side.
const BACK: [f64; 3] = [1.25, 1.75, 0.35];
const AHEAD: [f64; 3] = [0.35, 1.45, -0.2];
const UNDER: [f64; 3] = [0.75, 1.25, 0.1];
const OVER: [f64; 3] = [0.55, 0.85, 0.1];
/// Once down: on the back the soles come to the floor, on the side the knees stay drawn up, on the face they lie long.
const SUPINE: [f64; 3] = [0.75, 1.35, 0.0];
const PRONE: [f64; 3] = [0.1, 0.25, -0.4];

impl Tumble {
    /// `high` is the height of the hips over the length of a leg, `up` which way the trunk points and `belly` which way the hips face.
    pub fn beat(&mut self, v: V3, up: V3, belly: V3, high: f64, yaw: f64, dt: f64) {
        let tilt = 1.0 - up.y;
        // Dropping fast while leaning over, or lower than anyone means to go that fast.
        let sure = ((-v.y - 0.45) / 0.45).clamp(0.0, 1.0) * ((tilt - 0.04) / 0.10).max((0.88 - high) / 0.08).clamp(0.0, 1.0);
        if high > 0.6 { self.landed = 0.0; } else if high < 0.4 || self.landed > 0.0 { self.landed += dt; }
        self.face = belly.y;
        if sure > 0.0 && self.landed == 0.0 {
            let d = rot_y(-yaw) * (flat(v) + flat(up) * 1.5);
            self.way += (d.normalize_or_zero() - self.way) * if self.on < 0.05 { 1.0 } else { 0.2 };
            self.on = (self.on + sure * dt / 0.10).min(1.0);
        } else if self.landed > 0.0 {
            self.on = (self.on + dt / 0.2).min(1.0);
        } else {
            self.on = (self.on - dt / 0.25).max(0.0);
        }
    }

    /// Where leg `i` (0 left) wants its hip, knee and ankle.
    pub fn leg(&self, i: usize) -> [f64; 3] {
        let side = if i == 0 { self.way.x } else { -self.way.x };
        let w = [(-self.way.z).max(0.0).powi(2), self.way.z.max(0.0).powi(2), side.max(0.0).powi(2), (-side).max(0.0).powi(2)];
        let all = w.iter().sum::<f64>().max(1e-6);
        let lies = (self.landed / 0.35).min(1.0);
        std::array::from_fn(|k| {
            let falls = [BACK, AHEAD, UNDER, OVER].iter().zip(w).map(|(b, w)| b[k] * w).sum::<f64>() / all;
            let there = PRONE[k] + (SUPINE[k] - PRONE[k]) * (0.5 + self.face).clamp(0.0, 1.0);
            falls + (there - falls) * lies
        })
    }

    /// How firmly: enough to brake, too little to hold.
    pub fn firm(&self) -> f64 { if self.landed > 0.0 { 0.4 } else { 0.55 } }
}
