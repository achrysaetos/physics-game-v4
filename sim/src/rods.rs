//! Contacts of thin turned things such as screws and pencils, worked out directly. A general routine for cylinders costs
//! ten times as much and jumps between points, which keeps a heap of screws from coming to rest.
//! A rod is its axis with a radius that changes evenly from one end to the other; its ends are rounded.
use crate::body::Round;
use crate::contact::THIN;
use crate::math::*;
use arrayvec::ArrayVec;

/// A normal from the first thing to the second, and up to two touching places: a number that stays the same from one look to
/// the next, the points on both, and how far they are apart.
pub struct Touch { pub n: V3, pub at: ArrayVec<(u64, V3, V3, f64), 2> }

struct Axis { x: V3, d: V3, h: f64, mid: f64, grow: f64 }

impl Axis {
    fn new(r: &Round, p: &Pose) -> Self {
        let blunt = 0.5 * (r.r0 + r.r1);
        Axis { x: p.translation, d: p.rotation * V3::Y, h: (r.h - blunt).max(0.0), mid: blunt, grow: (r.r1 - r.r0) / (2.0 * r.h) }
    }
    fn at(&self, s: f64) -> V3 { self.x + self.d * s }
    fn r(&self, s: f64) -> f64 { self.mid + self.grow * s }
}

pub fn rod_rod(ra: &Round, pa: &Pose, rb: &Round, pb: &Pose, margin: f64) -> Option<Touch> {
    let (a, b) = (Axis::new(ra, pa), Axis::new(rb, pb));
    let w = b.x - a.x;
    let (c, e, f) = (a.d.dot(b.d), a.d.dot(w), b.d.dot(w));
    let wide = 1.0 - c * c;
    let on_b = |s: f64| (c * s - f).clamp(-b.h, b.h);
    let on_a = |t: f64| (e + c * t).clamp(-a.h, a.h);
    let mut s = if wide > 1e-6 { ((e - c * f) / wide).clamp(-a.h, a.h) } else { e.clamp(-a.h, a.h) };
    let mut t = on_b(s);
    s = on_a(t);
    t = on_b(s);
    let gap = b.at(t) - a.at(s);
    let l = gap.length();
    if l - a.r(s) - b.r(t) > margin { return None; }
    let n = if l > 1e-7 { gap / l } else { let x = a.d.cross(b.d); if x.length() > 1e-4 { x.normalize() } else { tangents(a.d).0 } };
    let mut at = ArrayVec::new();
    let put = |at: &mut ArrayVec<(u64, V3, V3, f64), 2>, k: u64, s: f64, t: f64| {
        let (p, q) = (a.at(s) + n * a.r(s), b.at(t) - n * b.r(t));
        let sep = (q - p).dot(n);
        if sep < margin { at.push((k, p, q, sep)); }
    };
    if wide < 0.06 {
        // Side by side: they carry each other at both ends of where they overlap.
        let (u, v) = (on_a(-b.h), on_a(b.h));
        if (u - v).abs() > 0.004 { put(&mut at, 1, u, on_b(u)); put(&mut at, 2, v, on_b(v)); }
    }
    if at.is_empty() { put(&mut at, 0, s, t); }
    Some(Touch { n, at })
}

/// At least this far apart are two rods, and a rod and a box. Quicker than the true distance and never more than it.
pub fn rods_apart(ra: &Round, pa: &Pose, rb: &Round, pb: &Pose) -> f64 {
    let ((x, d), (y, e)) = ((pa.translation, pa.rotation * V3::Y), (pb.translation, pb.rotation * V3::Y));
    let w = y - x;
    let (c, u, f) = (d.dot(e), d.dot(w), e.dot(w));
    let wide = 1.0 - c * c;
    let s = if wide > 1e-6 { ((u - c * f) / wide).clamp(-ra.h, ra.h) } else { u.clamp(-ra.h, ra.h) };
    let t = (c * s - f).clamp(-rb.h, rb.h);
    let s = (u + c * t).clamp(-ra.h, ra.h);
    (w + e * t - d * s).length() - ra.r0.max(ra.r1) - rb.r0.max(rb.r1)
}
pub fn rod_off_box(half: V3, bp: &Pose, r: &Round, rp: &Pose) -> f64 {
    let (x, d) = (bp.rotation.inverse() * (rp.translation - bp.translation), (bp.rotation.inverse() * (rp.rotation * V3::Y)).abs());
    // Along each side of the box the rod reaches out this much at most.
    let past = x.abs() - half - d * r.h;
    past.max(V3::ZERO).max_element() - r.r0.max(r.r1)
}

/// The box is the first thing, the rod the second. `was` is the normal of the last look, seen from the box.
pub fn rod_box(half: V3, bp: &Pose, r: &Round, rp: &Pose, was: Option<V3>, margin: f64) -> Option<Touch> {
    let a = Axis::new(r, &bp.inv_mul(rp));
    let gap = |s: f64| {
        let p = a.at(s);
        let d = p.abs() - half;
        d.max(V3::ZERO).length() + d.max_element().min(0.0) - a.r(s)
    };
    // The distance to a convex thing has one dip along a line.
    let (mut lo, mut hi) = (-a.h, a.h);
    for _ in 0..14 {
        let (u, v) = (lo + (hi - lo) * 0.382, lo + (hi - lo) * 0.618);
        if gap(u) < gap(v) { hi = v } else { lo = u }
    }
    let ends = [-a.h, a.h];
    let mut s = 0.5 * (lo + hi);
    for e in ends { if gap(e) <= gap(s) { s = e; } }
    if gap(s) > margin { return None; }
    let p = a.at(s);
    let d = p.abs() - half;
    let sign = v3(p.x.signum(), p.y.signum(), p.z.signum());
    let out = d.max(V3::ZERO);
    let mut touch = Touch { n: V3::Y, at: ArrayVec::new() };
    let flat = (0..3).filter(|&k| out[k] > 0.0).count() <= 1;
    // A thin wall pushes back to the side that the rod came from, however deep it is pressed in.
    let held = was.and_then(|n| (0..3).find(|&i| n[i].abs() > 0.9 && half[i] < THIN).map(|i| (i, n[i].signum())))
        .filter(|&(i, s)| (a.at(-a.h)[i] * s).max(a.at(a.h)[i] * s) > -half[i] && (0..3).all(|j| j == i || out[j] == 0.0));
    if let Some((i, up)) = held {
        // Unless it is much nearer to slip off over the rim.
        let deep = (0..=1).map(|k| a.at(if k == 0 { -a.h } else { a.h })[i] * up).fold(f64::INFINITY, f64::min);
        let j = (0..3).filter(|&j| j != i).max_by(|&j, &k| d[j].total_cmp(&d[k])).unwrap();
        if half[i] - deep > a.mid - 2.0 * d[j] {
            let mut n = V3::ZERO;
            n[j] = sign[j];
            let mut on = p;
            on[j] = half[j] * sign[j];
            touch.n = bp.rotation * n;
            touch.at.push((3, bp.transform_point(on), bp.transform_point(p - n * a.r(s)), d[j] - a.r(s)));
            return Some(touch);
        }
    }
    if flat || held.is_some() {
        let (i, up) = held.unwrap_or_else(|| { let i = if d.x >= d.y && d.x >= d.z { 0 } else if d.y >= d.z { 1 } else { 2 }; (i, sign[i]) });
        let mut n = V3::ZERO;
        n[i] = up;
        // The stretch of the rod that lies over this face.
        let (mut lo, mut hi) = (-a.h, a.h);
        for j in (0..3).filter(|&j| j != i) {
            if a.d[j].abs() < 1e-9 { continue; }
            let (u, v) = ((-half[j] - a.x[j]) / a.d[j], (half[j] - a.x[j]) / a.d[j]);
            lo = lo.max(u.min(v));
            hi = hi.min(u.max(v));
        }
        if hi < lo { lo = s; hi = s; }
        touch.n = bp.rotation * n;
        for (k, u) in [(1, lo), (2, hi)] {
            let q = a.at(u) - n * a.r(u);
            let sep = q[i] * up - half[i];
            if sep < margin && (k == 1 || hi - lo > 0.002) {
                let mut on = q;
                on[i] = half[i] * up;
                touch.at.push((k, bp.transform_point(on), bp.transform_point(q), sep));
            }
        }
        if !touch.at.is_empty() { return Some(touch); }
        return None;
    }
    let l = out.length();
    let n = out * sign / l;
    let on = p - n * l;
    touch.n = bp.rotation * n;
    touch.at.push((0, bp.transform_point(on), bp.transform_point(p - n * a.r(s)), l - a.r(s)));
    Some(touch)
}
