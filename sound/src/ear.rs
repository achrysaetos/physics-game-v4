//! The last stage: an ear, or a small microphone, that a gunshot overloads.

use std::f32::consts::PI;

pub struct Ear {
    sr: f32,
    dose: f32,
    dull: f32,
    lp: [[f32; 2]; 2],
    hp: [[f32; 2]; 2],
    level: [f32; 2],
    phase: [f32; 3],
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
        Ear { sr, dose: 0.0, dull: 0.0, lp: [[0.0; 2]; 2], hp: [[0.0; 2]; 2], level: [0.0; 2], phase: [0.0; 3], bypass: false }
    }
    pub fn clear(&mut self) {
        let keep = self.bypass;
        *self = Ear::new(self.sr);
        self.bypass = keep;
    }
    /// How far hearing is knocked down right now, 0..1.
    pub fn shift(&self) -> f32 {
        self.dull
    }
    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], scale: f32, volume: f32) {
        let n = l.len();
        let dt = 1.0 / self.sr;
        // Slowed sound piles up below hearing, where it would only push the speaker cone.
        let kh = 1.0 - (-2.0 * PI * 16.0 * scale.max(1e-3).powf(-0.25).min(3.2) * dt).exp();
        if self.bypass {
            return;
        }
        let over = l.iter().zip(r.iter()).map(|(a, b)| (a.abs().max(b.abs()) - 1.0).clamp(0.0, 5.0)).sum::<f32>();
        self.dose = (self.dose + over * dt * scale * 1400.0 * (1.0 - self.dose)).min(1.0);
        let span = n as f32 * dt;
        self.dose *= (-span / 1.15).exp();
        let rise = 1.0 - (-span / 0.10).exp();
        let fall = 1.0 - (-span / 0.35).exp();
        let goal = self.dose * scale.powf(0.25);
        let before = self.dull;
        self.dull += (goal - self.dull) * if goal > self.dull { rise } else { fall };
        let fc = 19_000.0 * (1700.0f32 / 19_000.0).powf(self.dull.powf(0.8));
        let kl = 1.0 - (-2.0 * PI * fc.min(0.45 * self.sr) * dt).exp();
        let open = (1.0 - self.dull * 6.0).max(0.0);
        let ring = 0.0075 * self.dull * self.dull;
        let hold = (-dt / 0.03).exp();
        for i in 0..n {
            let d = before + (self.dull - before) * i as f32 / n as f32;
            let g = 1.0 - 0.72 * d;
            self.phase[0] += 5870.0 * dt;
            self.phase[1] += 5893.0 * dt;
            self.phase[2] += 3940.0 * dt;
            let t: f32 = [0.6, 0.45, 0.3].iter().zip(&self.phase).map(|(a, p)| a * (2.0 * PI * p).sin()).sum();
            for (e, x) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                // Recruitment: a deafened ear loses quiet sounds and still hears loud ones as loud.
                let env = &mut self.level[e];
                *env = x.abs().max(*env * hold);
                let heard = 0.8 * *env / (*env + 0.25);
                let z = &mut self.lp[e];
                z[0] += kl * (*x - z[0]);
                z[1] += kl * (z[0] - z[1]);
                let y = z[1] + (*x - z[1]) * open.max(heard);
                let h = &mut self.hp[e];
                h[0] += kh * (y - h[0]);
                let y = y - h[0];
                h[1] += kh * (y - h[1]);
                let y = (y - h[1]) * (g + (1.0 - g) * heard) + ring * t * if e == 0 { 1.0 } else { 0.8 };
                *x = bend(y) * volume;
            }
        }
        for p in self.phase.iter_mut() {
            *p -= p.floor();
        }
        for z in self.lp.iter_mut().chain(self.hp.iter_mut()).flatten() {
            if z.abs() < 1e-15 {
                *z = 0.0;
            }
        }
    }
}
