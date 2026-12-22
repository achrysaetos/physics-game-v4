//! A small feed-forward network trained offline (see train/). Pure f32 arithmetic with a fixed
//! evaluation order, so native and wasm agree bit for bit.
use crate::four::F4;

#[derive(Clone, Debug, PartialEq)]
pub struct Policy {
    mean: Vec<f32>,
    inv_std: Vec<f32>,
    layers: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq)]
struct Layer { rows: usize, cols: usize, w: Vec<f32>, b: Vec<f32> }

/// `x` above zero, `exp(x) - 1` below, to about one part in a million, without branches so that several go at once.
#[inline(always)]
fn elu(x: f32) -> f32 {
    let t = x.clamp(-17.0, 0.0) * std::f32::consts::LOG2_E;
    let k = (t - 0.5) as i32;
    let f = (t - k as f32) * std::f32::consts::LN_2;
    let e = 1.0 + f * (1.0 + f * (0.5 + f * (1.0 / 6.0 + f * (1.0 / 24.0 + f * (1.0 / 120.0 + f / 720.0)))));
    let e = e * f32::from_bits(((k + 127) << 23) as u32);
    if x > 0.0 { x } else { e - 1.0 }
}

const ROWS: usize = 4;

/// `x` times each of `N` rows, every row in eight sums side by side. Each comes out the same whatever `N` is.
#[inline(always)]
fn dots<const N: usize>(rows: &[f32], x: &[f32]) -> [f32; N] {
    let whole = x.len() / 8 * 8;
    let rows: [&[f32]; N] = std::array::from_fn(|r| &rows[r * x.len()..][..x.len()]);
    let four = |x: &[f32], at: usize| F4::of(x[at..at + 4].try_into().unwrap());
    let mut acc = [[F4::all(0.0); 2]; N];
    for at in (0..whole).step_by(8) {
        let q = [four(x, at), four(x, at + 4)];
        for r in 0..N { for h in 0..2 { acc[r][h] = acc[r][h] + four(rows[r], at + 4 * h) * q[h]; } }
    }
    std::array::from_fn(|r| {
        let all: f32 = acc[r].iter().flat_map(|x| x.list()).sum();
        all + rows[r][whole..].iter().zip(&x[whole..]).map(|(p, q)| p * q).sum::<f32>()
    })
}

impl Policy {
    /// `PGP1`, obs count, layer count, then mean, 1/std, and per layer rows, cols, weights (row major), biases. Little endian.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 12 || &bytes[..4] != b"PGP1" { return None; }
        let mut at = 4;
        let u = |at: &mut usize| { let v = u32::from_le_bytes(bytes[*at..*at + 4].try_into().unwrap()); *at += 4; v as usize };
        let n = u(&mut at);
        let l = u(&mut at);
        let f = |at: &mut usize, n: usize| -> Vec<f32> {
            let v = bytes[*at..*at + 4 * n].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
            *at += 4 * n;
            v
        };
        let mean = f(&mut at, n);
        let inv_std = f(&mut at, n);
        let mut layers = vec![];
        for _ in 0..l {
            let rows = u(&mut at);
            let cols = u(&mut at);
            let w = f(&mut at, rows * cols);
            let b = f(&mut at, rows);
            layers.push(Layer { rows, cols, w, b });
        }
        Some(Policy { mean, inv_std, layers })
    }

    pub fn inputs(&self) -> usize { self.mean.len() }

    pub fn eval(&self, obs: &[f32], out: &mut Vec<f32>) {
        assert_eq!(obs.len(), self.mean.len(), "policy was trained on a different observation");
        let mut x: Vec<f32> = obs.iter().zip(&self.mean).zip(&self.inv_std).map(|((o, m), s)| ((o - m) * s).clamp(-5.0, 5.0)).collect();
        let n = self.layers.len();
        for (i, l) in self.layers.iter().enumerate() {
            let mut y = l.b.clone();
            // Four rows at a time: one row alone would wait for each of its own additions.
            for (y, rows) in y.chunks_mut(ROWS).zip(l.w.chunks(ROWS * l.cols)) {
                if y.len() == ROWS { for (y, s) in y.iter_mut().zip(dots::<ROWS>(rows, &x)) { *y += s; } }
                else { for (y, row) in y.iter_mut().zip(rows.chunks(l.cols)) { *y += dots::<1>(row, &x)[0]; } }
            }
            if i + 1 < n { for v in y.iter_mut() { *v = elu(*v); } }
            x = y;
        }
        *out = x;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn elu_is_close() {
        for i in -3000..200 { let x = i as f32 * 0.01; assert!((super::elu(x) - if x > 0.0 { x } else { libm::expm1f(x) }).abs() < 2e-6, "{x}"); }
    }
}
