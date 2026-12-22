//! A bag of loose stuff: the skin tears or stretches, and what is inside stops the bullet and runs out.
use super::{Blown, Face, GrainKind, Job, Lip, CEMENT};
use crate::hit::Wrap;
use crate::material::Material;
use glam::DVec2;

impl Job<'_, '_> {
    pub(super) fn sack(&mut self, wrap: Wrap) {
        let (r, slant) = (0.5 * self.cx.before.calibre, self.stretch());
        // The bag closes over a hole that goes on into loose grains, so nothing shows through.
        self.made.scar.bore = None;
        let core = &mut self.made.scar.core;
        match wrap {
            Wrap::Paper => {
                let wide = r * self.rng.range(1.15, 1.45) * slant;
                core.strata = vec![(CEMENT, f64::INFINITY)];
                (core.radius, core.pit, core.lead, core.powder) = (wide, 0.4 * wide, 0.0, 0.95);
                let torn = Blown {
                    radius: wide,
                    depth: wide * self.rng.range(1.0, 1.5),
                    flaps: self.rng.int(4, 6) as u8,
                    lost: 0.12,
                    curl: DVec2::new(self.rng.range(0.15, 0.45), self.rng.range(0.7, 1.5)),
                    crumble: 0.35e-3,
                };
                self.front(Face::Blown(torn), wide * 2.0);
                // It spurts back once, then trickles.
                let fan = self.back_fan(6.0, r, (0.0, 0.7));
                self.dust(fan, Material::Concrete, 0.5e-3, 26, 0.020, 0.7);
                self.crumbs(fan.at(1.2), GrainKind::Crumb, Material::Concrete, 90, (0.3e-3, 1.5e-3), 0.0);
            }
            Wrap::Film => {
                let hole = r * self.rng.range(0.62, 0.80);
                core.strata = vec![(Material::Polymer as u8, f64::INFINITY)];
                (core.radius, core.pit, core.lead, core.powder) = (hole, hole, 0.0, 0.0);
                let rim = Lip { radius: hole, lip: 0.5 * hole, stress: hole * self.rng.range(1.9, 2.5), slit: self.rng.range(0.2, 0.7) };
                self.front(Face::Lip(rim), hole * 4.0);
                let fan = self.back_fan(3.0, r, (0.0, 0.7));
                self.crumbs(fan, GrainKind::Crumb, Material::Plaster, 8, (0.4e-3, 1.8e-3), 0.0);
                self.dust(fan, Material::Plaster, 0.05e-3, 6, 0.010, 0.3);
            }
        }
    }
}
