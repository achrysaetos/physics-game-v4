//! The last stage: a small microphone, or an ear, that a gunshot overloads.

use std::f32::consts::PI;

pub struct Ear {
    sr: f32,
    hp: [[f32; 2]; 2],
    pub bypass: bool,
}

/// Linear to half scale, then bends. Suction bends later than pressure, as an eardrum does.
#[inline(always)]
fn bend(x: f32) -> f32 {
    let (knee, room) = if x >= 0.0 { (0.50, 0.47) } else { (0.55, 0.42) };
    let a = x.abs();
    if a <= knee {
        x
    } else {
        let u = (a - knee) / room;
        (knee + room * (u / (1.0 + u.powf(1.6)).powf(0.625))).copysign(x)
    }
}

impl Ear {
    pub fn new(sr: f32) -> Self {
        Ear { sr, hp: [[0.0; 2]; 2], bypass: false }
    }
    pub fn clear(&mut self) {
        self.hp = [[0.0; 2]; 2];
    }
    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], scale: f32, volume: f32) {
        if self.bypass {
            return;
        }
        // Slowed sound piles up below hearing, where it would only push the speaker cone.
        let kh = 1.0 - (-2.0 * PI * 16.0 * scale.max(1e-3).powf(-0.25).min(3.2) / self.sr).exp();
        for (x, h) in [l, r].into_iter().zip(&mut self.hp) {
            for x in x.iter_mut() {
                h[0] += kh * (*x - h[0]);
                let y = *x - h[0];
                h[1] += kh * (y - h[1]);
                *x = bend(y - h[1]) * volume;
            }
            h.iter_mut().filter(|z| z.abs() < 1e-15).for_each(|z| *z = 0.0);
        }
    }
}
