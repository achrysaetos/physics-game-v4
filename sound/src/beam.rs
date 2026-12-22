//! How loud a muzzle blast leaves in each direction and band.
//!
//! From measurements at 500 kHz, 3 m from the muzzle, every 16 degrees from the bore: a 9 mm
//! pistol, a rifle with a 5.56 cartridge and a 12 gauge (R. Maher, Montana State University).
//! A blast has three signals, one per lobe: front, side and rear. What a tap or the tail
//! hears is the lobe's signal times a gain that carries the direction inside the lobe.

pub const LOBES: usize = 3;
const FROM: f32 = 30.0;
const HZ: [f32; 5] = [170.0, 700.0, 2800.0, 10_000.0, 40_000.0];
/// Sound exposure level at one metre, dB, by band, every 30 degrees from the bore.
const LEVEL: [[[f32; 7]; 5]; 3] = [
    [
        [127.1, 125.7, 123.7, 121.2, 118.4, 111.0, 109.0],
        [134.8, 134.3, 132.8, 130.6, 128.0, 118.9, 115.0],
        [128.6, 128.0, 126.9, 125.9, 124.1, 115.6, 111.9],
        [122.5, 122.2, 121.1, 119.7, 118.6, 110.2, 106.2],
        [122.5, 122.4, 122.1, 120.7, 118.6, 111.1, 108.4],
    ],
    [
        [131.9, 130.5, 127.2, 122.9, 119.4, 110.9, 108.5],
        [137.8, 136.7, 134.0, 130.1, 126.4, 115.1, 111.1],
        [131.5, 130.5, 128.9, 126.5, 124.0, 115.6, 112.9],
        [124.6, 124.0, 123.1, 121.4, 120.2, 111.5, 108.7],
        [125.0, 124.6, 124.2, 123.0, 121.6, 113.0, 110.1],
    ],
    [
        [137.3, 134.9, 130.7, 127.0, 124.0, 118.7, 117.0],
        [135.1, 133.3, 130.4, 128.8, 128.6, 123.2, 121.5],
        [129.0, 128.2, 127.6, 126.6, 125.0, 120.4, 120.0],
        [123.7, 122.9, 121.8, 121.2, 120.4, 113.7, 111.3],
        [124.3, 123.7, 123.1, 122.2, 121.2, 114.4, 112.2],
    ],
];

fn level(gun: usize, f: f32, degrees: f32) -> f32 {
    let x = (degrees / FROM).clamp(0.0, 5.999);
    let (i, u) = (x as usize, x.fract());
    let row = |b: usize| LEVEL[gun][b][i] + (LEVEL[gun][b][i + 1] - LEVEL[gun][b][i]) * u;
    let b = HZ.iter().skip(1).take(3).filter(|h| f > **h).count();
    let v = ((f / HZ[b]).ln() / (HZ[b + 1] / HZ[b]).ln()).clamp(0.0, 1.0);
    row(b) + (row(b + 1) - row(b)) * v
}

/// The lobe a direction belongs to and the gain on its signal at frequency `f`.
/// `cos` is the cosine of the angle from the bore.
pub fn beam(gun: usize, cos: f32, f: f32) -> (usize, f32) {
    let degrees = cos.clamp(-1.0, 1.0).acos().to_degrees();
    let lobe = ((degrees / 60.0) as usize).min(LOBES - 1);
    let middle = 30.0 + 60.0 * lobe as f32;
    (lobe, 10f32.powf((level(gun, f, degrees) - level(gun, f, middle)) / 20.0))
}

/// Gain on each lobe's signal so that, summed as independent signals, they carry the mean
/// power over all directions.
pub fn all_round(gun: usize, f: f32) -> [f32; LOBES] {
    let mut power = [0.0f32; LOBES];
    let mut whole = 0.0;
    for k in 0..90 {
        let a = 2.0 * k as f32 + 1.0;
        let s = a.to_radians().sin();
        let (lobe, g) = beam(gun, a.to_radians().cos(), f);
        power[lobe] += g * g * s;
        whole += s;
    }
    power.map(|p| (p / whole).sqrt())
}

/// Mean power over all directions against the power towards one, whose angle from the bore has the cosine `cos`.
pub fn round_over(gun: usize, cos: f32, f: f32) -> f32 {
    let power = |d: f32| 10f32.powf(0.1 * level(gun, f, d));
    let (sum, whole) = (0..18).map(|k| 10.0 * k as f32 + 5.0).fold((0.0, 0.0), |s, d| (s.0 + power(d) * d.to_radians().sin(), s.1 + d.to_radians().sin()));
    sum / whole / power(cos.clamp(-1.0, 1.0).acos().to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blast_is_strongest_ahead_and_has_no_step_between_lobes() {
        for gun in 0..3 {
            for f in [100.0, 1000.0, 5000.0, 90_000.0] {
                let at = |d: f32| {
                    let (l, g) = beam(gun, d.to_radians().cos(), f);
                    20.0 * g.log10() + level(gun, f, 30.0 + 60.0 * l as f32)
                };
                assert!(at(5.0) > at(90.0) + 1.0 && at(90.0) > at(175.0) + 5.0);
                for edge in [60.0, 120.0] {
                    assert!((at(edge - 0.1) - at(edge + 0.1)).abs() < 0.2);
                }
            }
        }
    }
}
