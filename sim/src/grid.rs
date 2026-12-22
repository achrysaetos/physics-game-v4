use crate::math::*;
use parry3d_f64::bounding_volume::{Aabb, BoundingVolume};

const CELL: f64 = 0.4;
const N: [i32; 3] = [36, 12, 26];
const ORG: [f64; 3] = [-7.2, -0.8, -5.2];

/// Room-sized uniform grid in compressed rows. Rebuilt whole, shared by clones.
#[derive(Clone, Default)]
pub struct Grid {
    start: Vec<u32>,
    items: Vec<u32>,
    boxes: Vec<(u32, Aabb)>,
}

fn cell(p: V3) -> [i32; 3] {
    let f = |v: f64, i: usize| (((v - ORG[i]) / CELL) as i32).clamp(0, N[i] - 1);
    [f(p.x, 0), f(p.y, 1), f(p.z, 2)]
}

fn each(b: &Aabb, mut f: impl FnMut(usize)) {
    let (lo, hi) = (cell(b.mins), cell(b.maxs));
    for y in lo[1]..=hi[1] { for z in lo[2]..=hi[2] { for x in lo[0]..=hi[0] {
        f((x + N[0] * (z + N[2] * y)) as usize);
    } } }
}

impl Grid {
    pub fn build(src: &[(u32, Aabb)]) -> Self {
        let n = (N[0] * N[1] * N[2]) as usize;
        let mut start = vec![0u32; n + 1];
        for (_, b) in src { each(b, |c| start[c + 1] += 1); }
        for i in 0..n { start[i + 1] += start[i]; }
        let mut fill = start.clone();
        let mut items = vec![0u32; start[n] as usize];
        for (i, (_, b)) in src.iter().enumerate() { each(b, |c| { items[fill[c] as usize] = i as u32; fill[c] += 1; }); }
        Grid { start, items, boxes: src.to_vec() }
    }

    /// May report the same collider more than once.
    pub fn query(&self, b: &Aabb, mut f: impl FnMut(u32)) {
        if self.boxes.is_empty() { return; }
        each(b, |c| {
            for &i in &self.items[self.start[c] as usize..self.start[c + 1] as usize] {
                let (id, bb) = &self.boxes[i as usize];
                if b.intersects(bb) { f(*id); }
            }
        });
    }
}
