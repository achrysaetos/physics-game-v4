//! One number over flight, hits, scars, wounds and panes. `check_wasm.sh` compares it between native and wasm.
use failure::body::{wound, Anatomy, Site};
use failure::glass::{Pane, PaneSpec};
use failure::rng::mix64;
use failure::*;
use glam::{DQuat, DVec2, DVec3};

struct Sum(u64);
impl Sum {
    fn f(&mut self, x: f64) {
        self.0 = mix64(self.0 ^ x.to_bits());
    }
    fn v(&mut self, v: DVec3) {
        v.to_array().iter().for_each(|&x| self.f(x));
    }
    fn mesh(&mut self, m: &Mesh) {
        m.pos.iter().chain(&m.nrm).flatten().for_each(|&x| self.f(x as f64));
    }
}

#[no_mangle]
pub extern "C" fn digest() -> u64 {
    let mut h = Sum(0);
    let slab = |t: f64| move |o: DVec3, d: DVec3| Some(Exit { dist: if d.z < 0.0 { (o.z + t) / -d.z } else { 1.0 }, normal: DVec3::NEG_Z });
    let body = Anatomy::standard();
    for i in 0..600u64 {
        let rng = &mut Rng::new(i);
        let kind = [Kind::Nine, Kind::FiveFiveSix, Kind::Buck][i as usize % 3];
        let mut b = Bullet::fired(kind, DVec3::Z, (DVec3::NEG_Z + rng.unit3() * rng.f() * 0.95).normalize() * rng.range(40.0, 900.0), rng);
        for _ in 0..5 {
            b.advance(1.0 / 6000.0, &Air::default());
        }
        h.v(b.pos);
        let at = Hit::new(b.pos, DVec3::Z, MATERIALS[i as usize % MATERIALS.len()]);
        let thick = rng.range(0.001, 0.08);
        let z = b.pos.z;
        let probe = |o: DVec3, d: DVec3| slab(thick)(o - DVec3::Z * z, d);
        let r = hit(&b, &at, &probe, rng);
        h.v(r.impulse);
        h.v(r.twist);
        r.pieces.iter().for_each(|p| h.v(p.vel));
        r.grains.iter().for_each(|g| h.v(g.vel));
        h.mesh(&r.scar.geometry().mesh);
        let site = Site { anatomy: &body, segment: i as usize % 22, pos: b.pos - DVec3::Z * 0.08, rot: DQuat::IDENTITY, from_inside: false, to_inside: false };
        let (r, w) = wound(&b, &Hit { material: Material::Skin, ..at }, &site, &probe, rng);
        h.v(r.impulse);
        h.f(w.flow);
        w.effects.iter().for_each(|e| h.f(e.loss + e.shock));
    }
    for mat in [Material::GlassTempered, Material::GlassAnnealed] {
        let rng = &mut Rng::new(9);
        let mut p = Pane::new(PaneSpec::new(Frame::on(DVec3::ZERO, DVec3::X, DVec3::Z), DVec2::new(1.0, 1.2), 0.008, mat), 9);
        p.strike(DVec3::new(0.0, 0.1, 0.2), DVec3::X, 0.007, 60.0, rng);
        while p.time < 1.3 {
            for f in p.step(1.0 / 6000.0, rng).freed {
                h.v(f.pos);
                h.v(f.ang);
            }
        }
        h.mesh(&p.shards[3].mesh());
    }
    h.0
}

fn main() {
    println!("{:016x}", digest());
}
