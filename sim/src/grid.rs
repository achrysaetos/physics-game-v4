use crate::math::*;
use parry3d_f64::bounding_volume::{Aabb, BoundingVolume};

struct Lattice { cell: f64, n: [i32; 3], org: [f64; 3] }
const ROOM: Lattice = Lattice { cell: 0.4, n: [36, 12, 26], org: [-7.2, -0.8, -5.2] };
const STREET: Lattice = Lattice { cell: 0.8, n: [54, 10, 56], org: [-34.4, -0.8, -22.4] };

/// Uniform grid in compressed rows, the size of the room or with an area open that of the street. Rebuilt whole, shared by clones.
#[derive(Clone, Default)]
pub struct Grid {
    wide: bool,
    start: Vec<u32>,
    items: Vec<u32>,
    boxes: Vec<(u32, Aabb)>,
}

impl Lattice {
    fn of(wide: bool) -> &'static Lattice { if wide { &STREET } else { &ROOM } }
    fn cell(&self, p: V3) -> [i32; 3] {
        let f = |v: f64, i: usize| (((v - self.org[i]) / self.cell) as i32).clamp(0, self.n[i] - 1);
        [f(p.x, 0), f(p.y, 1), f(p.z, 2)]
    }
    fn each(&self, b: &Aabb, mut f: impl FnMut(usize)) {
        let (lo, hi) = (self.cell(b.mins), self.cell(b.maxs));
        for y in lo[1]..=hi[1] { for z in lo[2]..=hi[2] { for x in lo[0]..=hi[0] {
            f((x + self.n[0] * (z + self.n[2] * y)) as usize);
        } } }
    }
}

impl Grid {
    pub fn build(src: &[(u32, Aabb)], wide: bool) -> Self {
        let l = Lattice::of(wide);
        let n = (l.n[0] * l.n[1] * l.n[2]) as usize;
        let mut start = vec![0u32; n + 1];
        for (_, b) in src { l.each(b, |c| start[c + 1] += 1); }
        for i in 0..n { start[i + 1] += start[i]; }
        let mut fill = start.clone();
        let mut items = vec![0u32; start[n] as usize];
        for (i, (_, b)) in src.iter().enumerate() { l.each(b, |c| { items[fill[c] as usize] = i as u32; fill[c] += 1; }); }
        Grid { wide, start, items, boxes: src.to_vec() }
    }

    /// May report the same collider more than once.
    pub fn query(&self, b: &Aabb, mut f: impl FnMut(u32)) {
        if self.boxes.is_empty() { return; }
        Lattice::of(self.wide).each(b, |c| {
            for &i in &self.items[self.start[c] as usize..self.start[c + 1] as usize] {
                let (id, bb) = &self.boxes[i as usize];
                if b.intersects(bb) { f(*id); }
            }
        });
    }
}
