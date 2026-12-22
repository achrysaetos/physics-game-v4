//! How far a point is from the metal of a gun, for skin that closes on it. `assets/guns/common/field.py` writes the files.
use crate::soft::lanes::{Four, Frame, F3};
use gunmech::Part;
use serde::Deserialize;

#[derive(Deserialize)]
struct Head { cell: f32, step: f32, solids: Vec<Place> }
#[derive(Deserialize)]
struct Place { name: String, from: [f32; 3], size: [usize; 3], at: usize }

/// Distances to one solid part on a grid in its own axes, whose last cells begin at `edge`.
pub struct Solid { pub part: Option<Part>, from: F3, size: [usize; 3], edge: [f32; 3], far: Vec<u8> }
pub struct Field { pub cell: f32, step: f32, pub solids: Vec<Solid> }

impl Field {
    pub fn read(b: &[u8]) -> Option<Field> {
        if b.get(..4)? != b"SOFT" { return None; }
        let n = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize;
        let (head, body): (Head, _) = (serde_json::from_slice(b.get(8..8 + n)?).ok()?, &b[8 + n..]);
        let solids = head.solids.iter().map(|s| {
            let part = Part::ALL.iter().copied().find(|p| p.name() == s.name);
            let far = body.get(s.at..s.at + s.size.iter().product::<usize>())?.to_vec();
            (part.is_some() || s.name == "frame").then_some(Solid { part, from: F3::new(s.from[0], s.from[1], s.from[2]), size: s.size, edge: s.size.map(|n| (n - 1) as f32), far })
        }).collect::<Option<_>>()?;
        Some(Field { cell: head.cell, step: head.step, solids })
    }

    /// Whether anything within `far` of a point in the axes of a solid may touch it.
    pub fn near(&self, s: &Solid, p: F3, far: f32) -> bool {
        // Around the metal the grid has 7 mm of air.
        let (x, more) = ((p - s.from).array(), far - 0.0069);
        if (0..3).any(|k| x[k] < -more || x[k] > (s.size[k] - 1) as f32 * self.cell + more) { return false; }
        let inside = (0..3).all(|k| x[k] >= 0.0 && x[k] < (s.size[k] - 1) as f32 * self.cell);
        !inside || self.gap(s, p, far).is_some() || far > 126.0 * self.step
    }

    /// Distance from a solid at a point in its axes, less than nothing inside, and the way out of it. Nothing more than `most` away, 7 mm at best.
    #[inline]
    pub fn gap(&self, s: &Solid, p: F3, most: f32) -> Option<(f32, F3)> {
        let q = (p - s.from) * (1.0 / self.cell);
        let q = q.array();
        // Not a number is outside too.
        if !(q[0] >= 0.0 && q[1] >= 0.0 && q[2] >= 0.0 && q[0] < s.edge[0] && q[1] < s.edge[1] && q[2] < s.edge[2]) { return None; }
        let i = [q[0] as i32, q[1] as i32, q[2] as i32];
        let f = [q[0] - i[0] as f32, q[1] - i[1] as f32, q[2] - i[2] as f32];
        let (dy, dz) = (s.size[0], s.size[0] * s.size[1]);
        let at = i[0] as usize + i[1] as usize * dy + i[2] as usize * dz;
        let row = |k: usize| { let r: &[u8; 2] = s.far[at + k..at + k + 2].try_into().unwrap(); [r[0] as f32, r[1] as f32] };
        // The four edges along x, each its near end and how much farther the far end is.
        let c = [row(0), row(dy), row(dz), row(dy + dz)];
        let (near, more) = (Four::of(c.map(|c| c[0])), Four::of(c.map(|c| c[1] - c[0])));
        let x = (near + more * f[0]).array();
        let y = [x[0] + (x[1] - x[0]) * f[1], x[2] + (x[3] - x[2]) * f[1]];
        let d = y[0] + (y[1] - y[0]) * f[2] - 128.0;
        if d > 126.0 || d * self.step > most { return None; }
        let more = more.array();
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let g = F3::new(mix(mix(more[0], more[1], f[1]), mix(more[2], more[3], f[1]), f[2]), mix(x[1] - x[0], x[3] - x[2], f[2]), y[1] - y[0]);
        Some((d * self.step, g.unit()))
    }
}

/// The solids of a gun where they are now, for points of the room.
pub struct Metal<'a> { pub field: &'a Field, pub at: Vec<(usize, Frame)> }

impl Metal<'_> {
    /// The deepest a point is in any of them, or the nearest it is, and the way out.
    pub fn gap(&self, p: F3, most: f32) -> Option<(f32, F3)> {
        self.at.iter().filter_map(|(k, f)| { let (d, n) = self.field.gap(&self.field.solids[*k], f.back(p - f.o), most)?; Some((d, f.turn(n))) }).min_by(|a, b| a.0.total_cmp(&b.0))
    }
}
