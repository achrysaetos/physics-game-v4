//! What lies under foot outdoors. The simulation knows it all as concrete or brick; how it looks says which kind.

use crate::materials::Mat;

#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub look: &'static str,
    /// Stiffness Pa, loss and texture spacing m, in place of the material's own.
    feel: Option<(f32, f32, f32)>,
    /// How hard a bullet finds it, against concrete.
    pub hard: f32,
    /// A sole's knock, against the shop's floor: its six bands from 90 to 1900 Hz, then the slap.
    pub body: [f32; 6],
    pub bright: f32,
    /// Grit crushed under the sole: how many grains, how loud, and their pitch.
    pub grit: f32,
    pub rough: f32,
    pub band: (f32, f32),
    /// A sole that slides: pitch, level.
    pub scuff: (f32, f32),
}

/// The shop's own floor.
pub const PLAIN: Ground = Ground { look: "", feel: None, hard: 1.0, body: [1.0; 6], bright: 1.0, grit: 1.0, rough: 1.0, band: (2200.0, 9500.0), scuff: (1.0, 1.0) };

/// Slabs on sand give a little hollow; asphalt is dull under a sole and full of coarse grit, though what is small and hard lands on the stone in it; setts are hard and uneven.
pub const GROUNDS: [Ground; 6] = [
    Ground { look: "flags", feel: Some((32e9, 0.018, 0.9e-3)), hard: 1.0, body: [0.9, 1.35, 1.25, 1.0, 1.0, 1.0], bright: 1.05, grit: 0.8, rough: 0.9, band: (2400.0, 9500.0), scuff: (1.05, 1.0) },
    Ground { look: "kerb", feel: Some((48e9, 0.012, 0.7e-3)), hard: 1.15, body: [0.8, 0.85, 0.95, 1.05, 1.15, 1.2], bright: 1.2, grit: 0.6, rough: 0.8, band: (2600.0, 10_500.0), scuff: (1.1, 0.9) },
    Ground { look: "asphalt", feel: Some((14e9, 0.07, 3.0e-3)), hard: 0.7, body: [1.1, 0.95, 0.85, 0.75, 0.65, 0.5], bright: 0.62, grit: 1.9, rough: 1.25, band: (1300.0, 6200.0), scuff: (0.72, 1.7) },
    Ground { look: "setts", feel: Some((45e9, 0.012, 2.2e-3)), hard: 1.1, body: [0.85, 0.9, 1.05, 1.15, 1.2, 1.15], bright: 1.15, grit: 1.2, rough: 1.0, band: (2000.0, 8800.0), scuff: (0.9, 1.3) },
    Ground { look: "earth", feel: Some((6e7, 0.3, 4.0e-3)), hard: 0.25, body: [1.0, 0.7, 0.5, 0.3, 0.2, 0.12], bright: 0.2, grit: 2.2, rough: 0.8, band: (700.0, 3200.0), scuff: (0.5, 1.4) },
    Ground { look: "yard_concrete", feel: Some((28e9, 0.02, 1.4e-3)), hard: 1.0, body: [1.0; 6], bright: 1.0, grit: 1.4, rough: 1.1, band: (2000.0, 9000.0), scuff: (0.95, 1.2) },
];

impl Ground {
    /// Its share of a sole's knock at frequency `f`, against the shop's floor.
    pub fn answer(&self, f: f32) -> f32 {
        let at = ((f / 90.0).ln() / (1900.0f32 / 90.0).ln() * 5.0).max(0.0);
        match at as usize {
            i @ 0..=4 => self.body[i] + (self.body[i + 1] - self.body[i]) * at.fract(),
            _ => self.bright,
        }
    }
    pub fn on(&self, m: Mat) -> Mat {
        self.feel.map_or(m, |(e, eta, grain)| Mat { e, eta, grain, ..m })
    }
}
