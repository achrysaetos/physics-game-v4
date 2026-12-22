/// Ids are the row numbers of `spec/materials.json`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Material {
    Concrete, Brick, Plaster, Drywall, Pine, Plywood, Steel, Aluminium, Tile, GlassTempered, GlassAnnealed, Brass,
    Lead, Copper, Polymer, Rubber, Cardboard, Cloth, Skin, Sole, Leather, MineralWool, Kevlar, Shell,
}
use Material::*;

pub const MATERIALS: [Material; 24] = [
    Concrete, Brick, Plaster, Drywall, Pine, Plywood, Steel, Aluminium, Tile, GlassTempered, GlassAnnealed, Brass, Lead,
    Copper, Polymer, Rubber, Cardboard, Cloth, Skin, Sole, Leather, MineralWool, Kevlar, Shell,
];

/// How a material resists a bullet.
#[derive(Clone, Copy, Debug)]
pub enum Resist {
    /// Poncelet: pressure on the nose is `strength + inertia * density * v^2`.
    Bulk(Medium),
    /// Ductile sheet or block: perforation energy against steel of the same thickness.
    Plate { rel: f64 },
    /// Woven armour: energy stopped per unit areal density for a 9 mm nose.
    Weave { j_per_kg_m2: f64, packing: f64 },
}

#[derive(Clone, Copy, Debug)]
pub struct Medium {
    pub density: f64,
    /// Pa.
    pub strength: f64,
    pub inertia: f64,
    /// How strongly the medium turns a bullet over, 1 for tissue at equal density.
    pub yaw: f64,
}

/// Family of failure. Each has its own generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Masonry, Tile, Board, Timber, Metal, Glass, Polymer, Rubber, Card, Weave, Skin, Wool,
}

#[derive(Clone, Copy, Debug)]
pub struct Props {
    pub density: f64,
    pub resist: Resist,
    pub family: Family,
    /// Degrees between path and surface below which a 9 mm bullet skips off at pistol speed.
    pub critical: f64,
    /// Unyielding: a bullet that does not get in breaks up on the face.
    pub hard: bool,
    /// Fraction of lost energy that rings as sound and vibration.
    pub ring: f64,
}

const fn bulk(density: f64, mpa: f64, inertia: f64, yaw: f64) -> Resist {
    Resist::Bulk(Medium { density, strength: mpa * 1e6, inertia, yaw })
}
const fn p(density: f64, resist: Resist, family: Family, critical: f64, hard: bool, ring: f64) -> Props {
    Props { density, resist, family, critical, hard, ring }
}

impl Material {
    pub fn from_index(i: u32) -> Option<Material> {
        MATERIALS.get(i as usize).copied()
    }
    pub const fn props(self) -> Props {
        use Family as F;
        match self {
            Concrete => p(2400.0, bulk(2400.0, 150.0, 0.30, 0.30), F::Masonry, 15.0, true, 0.004),
            Brick => p(1900.0, bulk(1900.0, 95.0, 0.30, 0.30), F::Masonry, 15.0, true, 0.004),
            Plaster => p(1300.0, bulk(1300.0, 50.0, 0.40, 0.30), F::Masonry, 13.0, false, 0.002),
            Drywall => p(700.0, bulk(700.0, 13.0, 0.40, 0.55), F::Board, 7.5, false, 0.004),
            Pine => p(510.0, bulk(510.0, 16.0, 0.42, 0.30), F::Timber, 16.0, false, 0.004),
            Plywood => p(600.0, bulk(600.0, 26.0, 0.42, 0.20), F::Timber, 16.0, false, 0.005),
            Steel => p(7850.0, Resist::Plate { rel: 1.0 }, F::Metal, 15.0, true, 0.04),
            Aluminium => p(2700.0, Resist::Plate { rel: 0.42 }, F::Metal, 13.0, true, 0.03),
            Tile => p(2300.0, bulk(2300.0, 210.0, 0.30, 0.30), F::Tile, 16.0, true, 0.01),
            GlassTempered => p(2500.0, bulk(2500.0, 170.0, 0.25, 0.30), F::Glass, 15.8, true, 0.008),
            GlassAnnealed => p(2500.0, bulk(2500.0, 140.0, 0.25, 0.30), F::Glass, 15.8, true, 0.008),
            Brass => p(8500.0, Resist::Plate { rel: 0.80 }, F::Metal, 15.0, true, 0.05),
            Lead => p(11300.0, Resist::Plate { rel: 0.16 }, F::Metal, 12.0, false, 0.001),
            Copper => p(8900.0, Resist::Plate { rel: 0.62 }, F::Metal, 14.0, true, 0.03),
            Polymer => p(1200.0, bulk(1200.0, 95.0, 0.35, 0.20), F::Polymer, 12.0, false, 0.01),
            Rubber => p(1150.0, bulk(1150.0, 45.0, 0.45, 0.10), F::Rubber, 9.0, false, 0.001),
            Cardboard => p(690.0, bulk(690.0, 14.0, 0.35, 0.10), F::Card, 5.0, false, 0.004),
            Cloth => p(400.0, bulk(400.0, 9.0, 0.35, 0.05), F::Weave, 0.0, false, 0.0),
            Skin => p(1050.0, Resist::Bulk(MUSCLE), F::Skin, 8.0, false, 0.0),
            Sole => p(1100.0, bulk(1100.0, 45.0, 0.45, 0.10), F::Rubber, 9.0, false, 0.001),
            Leather => p(900.0, bulk(900.0, 25.0, 0.40, 0.10), F::Weave, 5.0, false, 0.0),
            MineralWool => p(30.0, bulk(30.0, 0.05, 0.60, 0.05), F::Wool, 0.0, false, 0.0),
            Kevlar => p(1440.0, Resist::Weave { j_per_kg_m2: 185.0, packing: 0.62 }, F::Weave, 8.0, false, 0.0),
            Shell => p(950.0, bulk(950.0, 40.0, 0.35, 0.20), F::Polymer, 12.0, false, 0.01),
        }
    }
    pub fn is_glass(self) -> bool {
        matches!(self, GlassTempered | GlassAnnealed)
    }
}

/// Muscle and 10 % gelatin behave alike.
pub const MUSCLE: Medium = Medium { density: 1050.0, strength: 2.4e6, inertia: 0.092, yaw: 1.0 };
