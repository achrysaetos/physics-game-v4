//! Acoustic side of `spec/materials.json`. Ids come from that file; what a material
//! sounds like is looked up here by name.

use crate::json::Json;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Family {
    Stone,
    Board,
    Wood,
    Metal,
    Glass,
    Plastic,
    Paper,
    Soft,
}

#[derive(Clone, Copy, Debug)]
pub struct Mat {
    pub family: Family,
    pub rho: f32,
    /// Young's modulus, Pa.
    pub e: f32,
    pub nu: f32,
    /// Vibration loss factor.
    pub eta: f32,
    /// Spacing of the surface texture that friction rides over, m.
    pub grain: f32,
    /// Absorption coefficient at 125, 250, 500, 1k, 2k, 4k and 8k Hz.
    pub absorb: [f32; 7],
}

pub struct Materials {
    pub list: Vec<Mat>,
    names: Vec<String>,
}

const TABLE: &[(&str, Family, f32, f32, f32, f32, [f32; 7])] = {
    use Family::*;
    &[
        ("concrete", Stone, 30e9, 0.02, 0.2, 0.9e-3, [0.01, 0.01, 0.02, 0.02, 0.03, 0.05, 0.07]),
        ("brick", Stone, 15e9, 0.02, 0.2, 1.2e-3, [0.03, 0.03, 0.03, 0.04, 0.05, 0.07, 0.09]),
        ("plaster", Stone, 5e9, 0.02, 0.2, 0.4e-3, [0.02, 0.02, 0.02, 0.03, 0.04, 0.05, 0.06]),
        ("drywall", Board, 2.2e9, 0.03, 0.25, 0.4e-3, [0.29, 0.10, 0.05, 0.04, 0.07, 0.09, 0.10]),
        ("pine", Wood, 9e9, 0.016, 0.35, 0.5e-3, [0.20, 0.17, 0.12, 0.09, 0.09, 0.10, 0.11]),
        ("plywood", Wood, 6e9, 0.022, 0.3, 0.4e-3, [0.28, 0.22, 0.17, 0.09, 0.10, 0.11, 0.12]),
        ("steel", Metal, 200e9, 0.0022, 0.29, 0.12e-3, [0.05, 0.08, 0.08, 0.06, 0.04, 0.03, 0.03]),
        ("aluminium", Metal, 70e9, 0.0025, 0.33, 0.12e-3, [0.04, 0.05, 0.05, 0.04, 0.03, 0.03, 0.03]),
        ("tile", Stone, 60e9, 0.008, 0.2, 0.1e-3, [0.01, 0.01, 0.01, 0.01, 0.02, 0.02, 0.03]),
        ("glass_tempered", Glass, 70e9, 0.004, 0.22, 0.05e-3, [0.18, 0.06, 0.04, 0.03, 0.02, 0.02, 0.02]),
        ("glass_annealed", Glass, 70e9, 0.004, 0.22, 0.05e-3, [0.30, 0.22, 0.16, 0.11, 0.07, 0.04, 0.04]),
        ("brass", Metal, 105e9, 0.0022, 0.35, 0.10e-3, [0.03; 7]),
        ("lead", Metal, 16e9, 0.05, 0.44, 0.2e-3, [0.03; 7]),
        ("copper", Metal, 120e9, 0.004, 0.34, 0.1e-3, [0.03; 7]),
        ("polymer", Plastic, 2.5e9, 0.05, 0.38, 0.3e-3, [0.05; 7]),
        ("rubber", Soft, 0.02e9, 0.15, 0.49, 0.6e-3, [0.04, 0.05, 0.05, 0.05, 0.06, 0.08, 0.1]),
        ("cardboard", Paper, 1.0e9, 0.07, 0.2, 0.4e-3, [0.10, 0.20, 0.30, 0.30, 0.30, 0.30, 0.30]),
        ("cloth", Soft, 0.002e9, 0.4, 0.4, 0.5e-3, [0.07, 0.25, 0.45, 0.65, 0.70, 0.65, 0.65]),
        ("skin", Soft, 0.002e9, 0.4, 0.49, 0.3e-3, [0.10, 0.20, 0.30, 0.40, 0.40, 0.40, 0.40]),
        ("sole", Soft, 0.02e9, 0.25, 0.49, 0.6e-3, [0.04, 0.05, 0.05, 0.05, 0.06, 0.08, 0.1]),
        ("leather", Soft, 0.1e9, 0.2, 0.4, 0.4e-3, [0.10, 0.10, 0.12, 0.15, 0.20, 0.25, 0.25]),
        ("mineral_wool", Soft, 0.0002e9, 0.5, 0.1, 0.3e-3, [0.30, 0.75, 0.95, 0.95, 0.95, 0.95, 0.95]),
        ("kevlar", Soft, 0.5e9, 0.2, 0.3, 0.4e-3, [0.07, 0.25, 0.45, 0.65, 0.70, 0.65, 0.65]),
        ("shell", Plastic, 0.9e9, 0.05, 0.42, 0.2e-3, [0.05; 7]),
    ]
};

impl Materials {
    pub fn from_json(text: &str) -> Materials {
        let doc = Json::parse(text).unwrap_or(Json::Null);
        let mut m = Materials { list: vec![], names: vec![] };
        for row in doc.arr() {
            let id = row.get("id").str();
            let rho = row.get("density").f32_or(1000.0);
            let t = TABLE.iter().find(|t| t.0 == id).unwrap_or(&TABLE[0]);
            m.list.push(Mat { family: t.1, rho, e: t.2, eta: t.3, nu: t.4, grain: t.5, absorb: t.6 });
            m.names.push(id.into());
        }
        m
    }
    pub fn embedded() -> Materials {
        Self::from_json(include_str!("../../spec/materials.json"))
    }
    pub fn id(&self, name: &str) -> usize {
        self.names.iter().position(|n| n == name).unwrap_or(0)
    }
    pub fn name(&self, i: usize) -> &str {
        self.names.get(i).map(|s| s.as_str()).unwrap_or("concrete")
    }
    pub fn at(&self, i: f32) -> usize {
        (i.max(0.0) as usize).min(self.list.len() - 1)
    }
    pub fn unknown(&self) -> Vec<&str> {
        self.names.iter().filter(|n| TABLE.iter().all(|t| t.0 != *n)).map(|s| s.as_str()).collect()
    }
}

/// Absorption coefficient at any frequency, including the ultrasonic range slow motion exposes.
pub fn absorb_at(a: &[f32; 7], f: f32) -> f32 {
    let x = (f / 125.0).max(1e-3).log2();
    if x <= 0.0 {
        // Boards and panes no longer follow, and nothing else takes much this low.
        return a[0] * (1.0 + 0.4 * x).max(0.4);
    }
    if x >= 6.0 {
        return (a[6] * (1.0 + 0.25 * (x - 6.0))).min(0.97);
    }
    let i = x as usize;
    a[i] + (a[i + 1] - a[i]) * (x - i as f32)
}

/// ISO 9613-1 air absorption at 22 C, 45 % humidity, sea level. Returns dB per metre.
pub fn air_db_per_m(f: f32) -> f32 {
    let f2 = (f as f64) * (f as f64);
    let (t, h) = (295.15f64, 1.18f64);
    let tr = t / 293.15;
    let fo = 24.0 + 4.04e4 * h * (0.02 + h) / (0.391 + h);
    let fn_ = tr.powf(-0.5) * (9.0 + 280.0 * h * (-4.170 * (tr.powf(-1.0 / 3.0) - 1.0)).exp());
    let a = 8.686
        * f2
        * (1.84e-11 * tr.sqrt()
            + tr.powf(-2.5)
                * (0.01275 * (-2239.1 / t).exp() / (fo + f2 / fo) + 0.1068 * (-3352.0 / t).exp() / (fn_ + f2 / fn_)));
    a as f32
}
