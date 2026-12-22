//! Fitted motion clips (train/track/retarget.py) for training. Nothing in the game reads these.
use super::simd::L;
use crate::person::{def::*, JOINTS};

pub const ROW: usize = 3 + 4 + 3 * JOINTS + 4;

#[derive(Clone, Copy)]
pub struct Row { pub root: [f32; 3], pub rot: [f32; 4], pub c: [[f32; 3]; JOINTS], pub contact: [f32; 4] }

pub struct Clip { pub name: String, pub rows: Vec<Row> }

pub fn read(b: &[u8]) -> Vec<Clip> {
    let _ = L;
    assert_eq!(&b[..4], b"CLP1", "not a clip file");
    let mut at = 4;
    let u = |at: &mut usize| { let v = u32::from_le_bytes(b[*at..*at + 4].try_into().unwrap()) as usize; *at += 4; v };
    let n = u(&mut at);
    (0..n).map(|_| {
        let k = u(&mut at);
        let name = String::from_utf8(b[at..at + k].to_vec()).unwrap();
        at += k;
        let t = u(&mut at);
        let rows = b[at..at + t * ROW * 4].chunks_exact(ROW * 4).map(|r| {
            let f = |i: usize| f32::from_le_bytes(r[i * 4..i * 4 + 4].try_into().unwrap());
            let mut c = [[0.0; 3]; JOINTS];
            for j in 0..JOINTS { for k in 0..3 { c[j][k] = f(7 + 3 * j + k); } }
            Row { root: [f(0), f(1), f(2)], rot: [f(3), f(4), f(5), f(6)], c, contact: [f(70), f(71), f(72), f(73)] }
        }).collect();
        at += t * ROW * 4;
        Clip { name, rows }
    }).collect()
}

/// The same motion seen in a mirror.
pub fn mirrored(c: &Clip) -> Clip {
    let twin = |s: usize| match s { 6..=9 => s + 4, 10..=13 => s - 4, 14..=17 => s + 4, 18..=21 => s - 4, _ => s };
    let rows = c.rows.iter().map(|r| {
        let mut m = *r;
        m.root[0] = -r.root[0];
        m.rot = [r.rot[0], -r.rot[1], -r.rot[2], r.rot[3]];
        for s in 1..SEGS {
            let t = twin(s);
            m.c[t - 1] = r.c[s - 1];
            if t == s { m.c[t - 1][1] *= -1.0; m.c[t - 1][2] *= -1.0; }
        }
        m.contact = [r.contact[2], r.contact[3], r.contact[0], r.contact[1]];
        m
    }).collect();
    Clip { name: format!("{}~", c.name), rows }
}
