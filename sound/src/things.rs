//! How each hard object rings: modes solved from its real mesh and material by `sound/things`.
//!
//! What the numbers mean. An impulse `J` (N s, along the surface normal) at point `k` of a thing makes,
//! at 1 m in open air, averaged (rms) over directions, the pressure in Pa
//!
//! ```text
//! p(t) = sum over modes m of  J * points[k].shape[m] * modes[m].gain * exp(-pi * hz * eta * t) * sin(2 pi hz t)
//! ```
//!
//! `shape` is the mass-normalised modal displacement along the outward normal (kg^-1/2), `gain` is Pa at
//! 1 m per unit of modal velocity (Pa s kg^-1/2 m^-1) and already falls off where the thing is small
//! against the wave. Pressure falls as 1/r. A real blow is no impulse: it lasts for a contact time `tc`,
//! so multiply each mode by the spectrum of the force pulse at its frequency (for a half sine of the same
//! J: |cos(pi hz tc) / (1 - (2 hz tc)^2)|). A blow does not end at the surface that gives it: a contact
//! between two parts has a point with the same `contact` id on both things, and both get the same J.
//!
//! Between points interpolate nothing: take `Thing::near(along)` or, for a contact of the mechanism,
//! `Thing::contact(id)`. The sign of `shape` matters when a body is hit again while it still rings.
//!
//! `eta` holds the material, what is fastened to the thing or loose in it, and the sound it gives off.
//! It is that of the thing free in the air (gun parts: sitting in the gun). While the thing lies on
//! something, add the loss of that contact.
//!
//! Above the last mode. Slow motion brings ultrasound down into hearing, so `tail` continues the
//! spectrum: around `f >= from_hz` there are `per_hz * (f / from_hz)^grow` modes per hertz. Walk up from
//! `from_hz` in steps of `1 / density(f)` times a random number of mean 1, giving each mode
//! `shape = tail.shape * gaussian()` (new for every point), `gain = tail.gain` and
//! `eta = tail.eta`. When the modes lie closer than their width (`density * eta * f > 1`) use noise
//! instead, whose power per hertz is that of the modes it replaces.

use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub struct Mode {
    pub hz: f32,
    /// Loss factor: amplitude falls as exp(-pi hz eta t).
    pub eta: f32,
    /// Pressure at 1 m per unit modal velocity.
    pub gain: f32,
}

pub struct Point {
    /// Id of the mechanism's contact in `spec/<gun>.json` `sounds`, for the points where a known part strikes.
    pub contact: Option<u16>,
    /// From the centre of mass, in the mesh's own axes, m.
    pub at: [f32; 3],
    /// Place along the longest axis: -1..1 about the centre of mass.
    pub along: f32,
    /// One value per mode.
    pub shape: Vec<f32>,
}

pub struct Tail {
    pub from_hz: f32,
    pub per_hz: f32,
    pub grow: f32,
    pub shape: f32,
    pub gain: f32,
    pub eta: f32,
}

pub struct Thing {
    /// Mesh name of a prop, `<gun>.<part>`, or `case9`, `round9`, `case556`, `round556`.
    pub name: String,
    pub mass: f32,
    /// Farthest reach from the centre of mass along the longest axis, m.
    pub half: f32,
    /// Centre of mass in the mesh's own axes, m.
    pub com: [f32; 3],
    /// The longest axis of the mesh: 0, 1 or 2.
    pub axis: usize,
    /// Sorted by frequency.
    pub modes: Vec<Mode>,
    /// Contacts of the mechanism first, then points all over the outside, corners before faces.
    pub points: Vec<Point>,
    pub tail: Tail,
}

impl Thing {
    /// The point where contact `id` of the mechanism happens.
    pub fn contact(&self, id: u16) -> Option<&Point> {
        self.points.iter().find(|p| p.contact == Some(id))
    }
    /// The free point closest to a place along the longest axis.
    pub fn near(&self, along: f32) -> Option<&Point> {
        let far = |p: &&Point| (p.along - along).abs();
        self.points.iter().filter(|p| p.contact.is_none()).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
}

pub fn named(name: &str) -> Option<&'static Thing> {
    let all = all();
    all.binary_search_by(|t| t.name.as_str().cmp(name)).ok().map(|i| &all[i])
}

pub fn all() -> &'static [Thing] {
    static ALL: OnceLock<Vec<Thing>> = OnceLock::new();
    ALL.get_or_init(|| parse(include_bytes!("../data/things.bin")).unwrap_or_default())
}

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn byte(&mut self) -> Option<usize> {
        self.array::<1>().map(|b| b[0] as usize)
    }
    fn i16(&mut self) -> Option<i16> {
        self.array().map(i16::from_le_bytes)
    }
    fn f32(&mut self) -> Option<f32> {
        self.array().map(f32::from_le_bytes)
    }
    fn log2(&mut self) -> Option<f32> {
        self.array().map(|b| (u16::from_le_bytes(b) as f32 / 2048.0 - 20.0).exp2())
    }
}

/// The layout is described at the top of `sound/things/bake.py`.
fn parse(file: &[u8]) -> Option<Vec<Thing>> {
    let mut b = Bytes(file.strip_prefix(b"THG1")?);
    let count = u16::from_le_bytes(b.array()?);
    (0..count)
        .map(|_| {
            let len = b.byte()?;
            let name = std::str::from_utf8(b.take(len)?).ok()?.to_string();
            let size = u32::from_le_bytes(b.array()?) as usize;
            thing(name, Bytes(b.take(size)?))
        })
        .collect()
}

fn thing(name: String, mut b: Bytes) -> Option<Thing> {
    let (mass, half) = (b.f32()?, b.f32()?);
    let com = [b.f32()?, b.f32()?, b.f32()?];
    let (axis, modes, points) = (b.byte()?.min(2), b.byte()?, b.byte()?);
    let tail = Tail { from_hz: b.f32()?, per_hz: b.f32()?, grow: b.f32()?, shape: b.f32()?, gain: b.f32()?, eta: b.f32()? };
    let biggest = b.f32()? / 32767.0;
    let modes: Vec<Mode> =
        (0..modes).map(|_| Some(Mode { hz: b.f32()?, eta: b.log2()?, gain: b.log2()? })).collect::<Option<_>>()?;
    let mut points: Vec<Point> = (0..points)
        .map(|_| {
            let contact = u16::try_from(b.i16()?).ok();
            let r = [b.i16()?, b.i16()?, b.i16()?].map(|q| q as f32 / 16384.0);
            Some(Point { contact, at: r.map(|q| q * half), along: r[axis], shape: vec![] })
        })
        .collect::<Option<_>>()?;
    for p in &mut points {
        p.shape = (0..modes.len()).map(|_| Some(b.i16()? as f32 * biggest)).collect::<Option<_>>()?;
    }
    Some(Thing { name, mass, half, com, axis, modes, points, tail })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_is_whole_and_sane() {
        let all = all();
        assert!(!all.is_empty());
        assert!(all.windows(2).all(|w| w[0].name < w[1].name));
        for t in all {
            assert!(t.mass > 0.0 && t.half > 0.0, "{}", t.name);
            assert!(t.modes.len() >= 8 && t.points.len() >= 12, "{}", t.name);
            assert!(t.modes.windows(2).all(|w| w[0].hz <= w[1].hz), "{}", t.name);
            for m in &t.modes {
                assert!(m.hz > 1.0 && m.eta > 1e-5 && m.eta < 2.0 && m.gain > 0.0 && m.gain.is_finite(), "{}", t.name);
            }
            for p in &t.points {
                assert_eq!(p.shape.len(), t.modes.len());
                assert!(p.along.abs() < 1.05, "{}", t.name);
                assert!(p.shape.iter().any(|s| s.abs() > 0.0), "{}", t.name);
            }
            assert!(t.tail.from_hz >= t.modes.last().unwrap().hz * 0.999 && t.tail.per_hz > 0.0, "{}", t.name);
        }
    }

    #[test]
    fn finds_by_name() {
        let c = named("case9").expect("case9");
        assert!((c.mass - 0.004).abs() < 1e-5);
        assert!(c.near(1.0).unwrap().along > 0.9 && c.near(-1.0).unwrap().along < -0.3);
        assert!(named("no such thing").is_none());
        assert!(c.contact(9999).is_none());
    }
}
