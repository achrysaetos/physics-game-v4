//! How far a point is from the metal of a gun, for skin that closes on it. `assets/guns/common/field.py` writes the files.
use crate::soft::lanes::{Frame, F3};
use gunmech::Part;
use serde::Deserialize;

#[derive(Deserialize)]
struct Head { cell: f32, step: f32, solids: Vec<Place> }
#[derive(Deserialize)]
struct Place { name: String, from: [f32; 3], size: [usize; 3], at: usize }

/// Distances to one solid part on a grid in its own axes.
pub struct Solid { pub part: Option<Part>, from: F3, size: [usize; 3], far: Vec<u8> }
pub struct Field { pub cell: f32, step: f32, pub solids: Vec<Solid> }

impl Field {
    pub fn read(b: &[u8]) -> Option<Field> {
        if b.get(..4)? != b"SOFT" { return None; }
        let n = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize;
        let (head, body): (Head, _) = (serde_json::from_slice(b.get(8..8 + n)?).ok()?, &b[8 + n..]);
        let solids = head.solids.iter().map(|s| {
            let part = Part::ALL.iter().copied().find(|p| p.name() == s.name);
            let far = body.get(s.at..s.at + s.size.iter().product::<usize>())?.to_vec();
            (part.is_some() || s.name == "frame").then_some(Solid { part, from: F3::new(s.from[0], s.from[1], s.from[2]), size: s.size, far })
        }).collect::<Option<_>>()?;
        Some(Field { cell: head.cell, step: head.step, solids })
    }

    /// Distance from a solid at a point in its axes, less than nothing inside, and the way out of it. Nothing more than 7 mm away.
    pub fn gap(&self, s: &Solid, p: F3) -> Option<(f32, F3)> {
        let q = ((p - s.from) * (1.0 / self.cell)).array();
        let mut i = [0usize; 3];
        for k in 0..3 {
            if !(q[k] >= 0.0 && q[k] < (s.size[k] - 1) as f32) { return None; }
            i[k] = q[k] as usize;
        }
        let f = [q[0] - i[0] as f32, q[1] - i[1] as f32, q[2] - i[2] as f32];
        let (dy, dz) = (s.size[0], s.size[0] * s.size[1]);
        let at = i[0] + i[1] * dy + i[2] * dz;
        let v = |x: usize, y: usize, z: usize| s.far[at + x + y * dy + z * dz] as f32 - 128.0;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let c = [[v(0, 0, 0), v(1, 0, 0)], [v(0, 1, 0), v(1, 1, 0)], [v(0, 0, 1), v(1, 0, 1)], [v(0, 1, 1), v(1, 1, 1)]];
        let x = c.map(|c| mix(c[0], c[1], f[0]));
        let y = [mix(x[0], x[1], f[1]), mix(x[2], x[3], f[1])];
        let d = mix(y[0], y[1], f[2]);
        if d > 126.0 { return None; }
        let g = F3::new(
            mix(mix(c[0][1] - c[0][0], c[1][1] - c[1][0], f[1]), mix(c[2][1] - c[2][0], c[3][1] - c[3][0], f[1]), f[2]),
            mix(x[1] - x[0], x[3] - x[2], f[2]), y[1] - y[0]);
        Some((d * self.step, g.unit()))
    }
}

/// The solids of a gun where they are now, for points of the room.
pub struct Metal<'a> { pub field: &'a Field, pub at: Vec<(usize, Frame)> }

impl Metal<'_> {
    /// The deepest a point is in any of them, or the nearest it is, and the way out.
    pub fn gap(&self, p: F3) -> Option<(f32, F3)> {
        self.at.iter().filter_map(|(k, f)| { let (d, n) = self.field.gap(&self.field.solids[*k], f.back(p - f.o))?; Some((d, f.turn(n))) }).min_by(|a, b| a.0.total_cmp(&b.0))
    }
}
