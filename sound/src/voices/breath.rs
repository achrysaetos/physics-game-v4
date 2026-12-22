//! Breath and voice.

use super::law;
use crate::dsp::*;
use std::f32::consts::PI;

/// Breath and the voice that leaks into it: turbulence and a weak glottis through a tract.
pub struct Breath {
    pub key: u64,
    pub e: usize,
    pub size: f32,
    pub female: bool,
    pub goal: [f32; 4],
    now: [f32; 4],
    pub heard: f64,
    air: [Svf; 5],
    vow: [Svf; 3],
    bubbles: Bank<8>,
    phase: f32,
    pitch: f32,
    strain: f32,
    moan: f32,
    moan_goal: f32,
    out_t: f32,
    gurgle: f32,
    gurgle_goal: f32,
    wander: f32,
    rng: Rng,
    pub raw: bool,
}

const NOSE: [(f32, f32, f32); 5] = [(300.0, 0.55, 1.6), (980.0, 0.75, 1.8), (2150.0, 0.45, 2.2), (3300.0, 0.18, 2.5), (5200.0, 0.10, 1.0)];
const MOUTH_OUT: [(f32, f32, f32); 5] = [(640.0, 0.60, 2.2), (1280.0, 0.75, 2.8), (2500.0, 0.50, 3.5), (3550.0, 0.22, 3.5), (5600.0, 0.10, 0.9)];
const MOUTH_IN: [(f32, f32, f32); 5] = [(520.0, 0.28, 2.0), (1650.0, 0.70, 2.8), (2800.0, 0.48, 3.2), (3900.0, 0.26, 3.0), (6400.0, 0.15, 0.9)];

impl Breath {
    pub fn new(key: u64, e: usize, size: f32, female: bool, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let wander = rng.uni();
        Breath {
            key,
            e,
            size,
            female,
            goal: [0.0; 4],
            now: [0.0; 4],
            heard: 0.0,
            air: [Svf::default(); 5],
            vow: [Svf::default(); 3],
            bubbles: Bank::new(),
            phase: 0.0,
            pitch: 1.0,
            strain: 0.0,
            moan: 0.0,
            moan_goal: 0.0,
            out_t: 0.0,
            gurgle: 0.0,
            gurgle_goal: 0.0,
            wander,
            rng,
            raw: false,
        }
    }
    pub fn render(&mut self, b: &Block, out: &mut [f32]) -> bool {
        let dt = b.dt as f32;
        let span = dt * b.n as f32;
        if b.t - self.heard > 0.12 {
            self.goal[0] = 0.0;
        }
        let was = self.now[0];
        let k = 1.0 - (-span / 0.012).exp();
        for i in 0..4 {
            self.now[i] += k * (self.goal[i] - self.now[i]);
        }
        let [flow, effort, pain, wet] = self.now;
        let u = flow.abs();
        let going_out = flow > 0.0;
        if going_out && was <= 0.0 {
            self.out_t = 0.0;
            self.wander = self.rng.uni();
            self.moan_goal = if self.rng.uni() < pain * 0.85 { pain * self.rng.range(0.4, 1.0) } else { 0.0 };
            self.pitch = self.rng.range(0.93, 1.12) * (1.0 + 0.25 * pain);
        }
        if !going_out {
            self.moan_goal = if pain > 0.6 && u > 1.2 { 0.10 * pain } else { 0.0 };
        }
        self.out_t += span;
        let blow = ((u - 2.6) / 2.0).clamp(0.0, 1.0) * going_out as i32 as f32;
        let moan_to = (self.moan_goal.max(0.8 * blow) * (u / 0.5).min(1.0)) * (-self.out_t / 0.7).exp().max(0.0);
        self.moan += (1.0 - (-span / 0.03).exp()) * (moan_to - self.moan);
        let open = (effort * 1.6 + pain * 0.6 + (u - 0.6).max(0.0)).clamp(0.0, 1.0);
        let k_len = 1.75 / self.size;
        let mut amp = [0.0f32; 5];
        let shape = if going_out { &MOUTH_OUT } else { &MOUTH_IN };
        let sway = 1.0 + 0.10 * (self.wander - 0.5) + 0.05 * (self.out_t * 5.0 + self.wander * 6.0).sin();
        for i in 0..5 {
            let f = (NOSE[i].0 + (shape[i].0 - NOSE[i].0) * open) * k_len * if i < 3 { sway } else { 1.0 };
            let q = NOSE[i].2 + (shape[i].2 - NOSE[i].2) * open;
            let r = NOSE[i].1 + (shape[i].1 - NOSE[i].1) * open;
            let f = f.min(b.top());
            self.air[i].set(f, q, dt);
            amp[i] = r * band_noise_amp(f, q, b.rate());
        }
        let vowel = [(480.0, 3.5, 1.0), (1120.0, 6.0, 0.45), (2450.0, 8.0, 0.14)];
        for i in 0..3 {
            self.vow[i].set((vowel[i].0 * k_len).min(b.top()), vowel[i].1, dt);
        }
        let f0 = if self.female { 195.0 } else { 104.0 } * k_len * self.pitch * (1.0 + 0.35 * blow) * (1.0 - 0.22 * (self.out_t / 0.8).min(1.0));
        // Turbulent noise from 22 dB at rest to about 55 dB SPL when panting, at one metre.
        let hiss = 1.5e-3 * u.powf(1.56) * (1.0 + 0.5 * pain);
        let loud = if self.raw { 1.0 } else { law(4.0 * hiss.max(4e-4)) };
        let turb = hiss * loud;
        let voice = 0.019 * (self.moan + blow) * loud;
        self.bubbles.tune(b.dt, false);
        if wet > 0.03 && u > 0.05 {
            let rate = 55.0 * wet * (u / 0.6).min(2.0);
            if self.rng.uni() < rate * span {
                let i = (self.rng.next() % 8) as usize;
                let f = self.rng.log_range(260.0, 1500.0);
                self.bubbles.set_mode(i, f, PI * f * self.rng.range(0.05, 0.12));
                self.bubbles.re[i] = 0.0022 * wet * (u / 0.6).min(1.6) * self.rng.spread(0.55) * loud;
                self.bubbles.im[i] = 0.0;
            }
            if self.rng.uni() < 42.0 * span {
                self.gurgle_goal = self.rng.uni() * wet;
            }
        } else {
            self.gurgle_goal = 0.0;
        }
        let kg = 1.0 - (-dt / 0.007).exp();
        for o in out.iter_mut() {
            self.gurgle += kg * (self.gurgle_goal - self.gurgle);
            self.phase += f0 * (1.0 + self.strain) * dt;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.strain = self.rng.gauss().clamp(-2.0, 2.0) * (0.012 + 0.03 * pain);
            }
            let g = if self.phase < 0.42 {
                (PI * self.phase / 0.42).sin() * 0.5
            } else if self.phase < 0.60 {
                -((self.phase - 0.42) / 0.18 * PI).sin() * 1.15
            } else {
                0.0
            };
            let w = self.rng.white() * turb * (1.0 - 0.8 * self.gurgle) * (1.0 + 0.6 * self.moan * g);
            let mut y = 0.0;
            for i in 0..5 {
                y += self.air[i].band(w * amp[i]);
            }
            let v = g * voice;
            for i in 0..3 {
                y += self.vow[i].band(v) * vowel[i].2 * 2.2;
            }
            *o += y;
        }
        let zero = [0.0f32; MAX_BLOCK];
        self.bubbles.drive(&zero[..b.n], out);
        if self.phase < 1e-20 {
            self.phase = 0.0;
        }
        b.t - self.heard < 2.0
    }
}
