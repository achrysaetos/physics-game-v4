//! Small software renderer for looking at recorded runs. Internal evidence only, never shipped.
use crate::math::*;
use crate::person::*;
use crate::world::World;

pub mod art;

pub struct Film { pub w: usize, pub h: usize, pub eye: V3, pub look: V3, pub fov: f64, buf: Vec<u8>, z: Vec<f32> }

/// Convex hull faces by brute force, wound outward.
pub fn faces(p: &[V3]) -> Vec<[usize; 3]> {
    let mut f = vec![];
    let c = p.iter().fold(V3::ZERO, |a, b| a + *b) / p.len() as f64;
    for i in 0..p.len() { for j in i + 1..p.len() { for k in j + 1..p.len() {
        let mut n = (p[j] - p[i]).cross(p[k] - p[i]);
        if n.length() < 1e-10 { continue; }
        n = n.normalize();
        let mut t = [i, j, k];
        if n.dot(p[i] - c) < 0.0 { n = -n; t = [i, k, j]; }
        if p.iter().all(|q| n.dot(*q - p[i]) < 1e-6) { f.push(t); }
    } } }
    f
}

impl Film {
    pub fn new(w: usize, h: usize, eye: V3, look: V3, fov: f64) -> Self { Film { w, h, eye, look, fov, buf: vec![0; w * h * 3], z: vec![0.0; w * h] } }

    fn basis(&self) -> (V3, V3, V3, f64) {
        let f = (self.look - self.eye).normalize();
        let r = f.cross(V3::Y).normalize();
        (r, r.cross(f), f, 0.5 * self.h as f64 / libm::tan(self.fov * 0.5))
    }

    pub fn begin(&mut self) {
        let (r, u, f, s) = self.basis();
        for y in 0..self.h { for x in 0..self.w {
            let d = f + r * ((x as f64 + 0.5 - self.w as f64 * 0.5) / s) + u * ((self.h as f64 * 0.5 - y as f64 - 0.5) / s);
            let i = y * self.w + x;
            self.z[i] = f32::INFINITY;
            let mut c = [205.0, 212.0, 220.0];
            if d.y < -1e-4 {
                let t = -self.eye.y / d.y;
                let p = self.eye + d * t;
                let g = (p.x * 2.0).floor() as i64 + (p.z * 2.0).floor() as i64;
                let line = ((p.x * 2.0).fract().abs() < 0.03) || ((p.z * 2.0).fract().abs() < 0.03);
                let v = if line { 120.0 } else if g & 1 == 0 { 168.0 } else { 160.0 };
                c = [v, v * 0.985, v * 0.95];
                self.z[i] = t as f32;
            }
            for k in 0..3 { self.buf[i * 3 + k] = c[k] as u8; }
        } }
    }

    pub fn tri(&mut self, v: [V3; 3], col: [f64; 3], shade: bool, dark: f64) {
        let (r, u, f, s) = self.basis();
        let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
        let l = v3(0.45, 0.8, 0.35).normalize();
        let k = if shade { 0.35 + 0.65 * n.dot(l).max(0.0) + 0.12 * n.dot(-f).max(0.0) } else { 1.0 };
        let pr = v.map(|p| { let d = p - self.eye; let z = d.dot(f); (self.w as f64 * 0.5 + d.dot(r) / z * s, self.h as f64 * 0.5 - d.dot(u) / z * s, z) });
        if pr.iter().any(|p| p.2 < 0.05) { return; }
        let (x0, x1) = (pr.iter().map(|p| p.0).fold(1e9, f64::min).max(0.0) as usize, pr.iter().map(|p| p.0).fold(-1e9, f64::max).min(self.w as f64 - 1.0));
        let (y0, y1) = (pr.iter().map(|p| p.1).fold(1e9, f64::min).max(0.0) as usize, pr.iter().map(|p| p.1).fold(-1e9, f64::max).min(self.h as f64 - 1.0));
        if x1 < 0.0 || y1 < 0.0 { return; }
        let a = (pr[1].0 - pr[0].0) * (pr[2].1 - pr[0].1) - (pr[2].0 - pr[0].0) * (pr[1].1 - pr[0].1);
        if a.abs() < 1e-9 { return; }
        for y in y0..=y1 as usize { for x in x0..=x1 as usize {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let e = |i: usize, j: usize| ((pr[j].0 - pr[i].0) * (py - pr[i].1) - (px - pr[i].0) * (pr[j].1 - pr[i].1)) / a;
            let (w0, w1, w2) = (e(1, 2), e(2, 0), e(0, 1));
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }
            let z = 1.0 / (w0 / pr[0].2 + w1 / pr[1].2 + w2 / pr[2].2);
            let i = y * self.w + x;
            if dark > 0.0 {
                if z < self.z[i] as f64 * 1.004 && self.z[i].is_finite() && self.buf[i * 3 + 1] > 90 { for c in 0..3 { self.buf[i * 3 + c] = 88; } }
                continue;
            }
            if (z as f32) < self.z[i] { self.z[i] = z as f32; for c in 0..3 { self.buf[i * 3 + c] = (col[c] * k * 255.0).clamp(0.0, 255.0) as u8; } }
        } }
    }

    pub fn person(&mut self, w: &World, p: &Person, tris: &[Vec<[usize; 3]>]) {
        let l = v3(0.45, 0.8, 0.35).normalize();
        for pass in 0..2 { for s in 0..SEGS {
            let j = p.def.joint(s);
            let k = &w.kin[p.seg[s] as usize];
            let o = w.origin(p.seg[s]);
            let v: Vec<V3> = p.def.hulls[NAMES[s]].iter().map(|h| o + k.q * (arr(*h) - j)).collect();
            let c = match s { 5 | 9 | 13 => [0.80, 0.60, 0.48], 16 | 17 | 20 | 21 => [0.22, 0.17, 0.14], 14 | 15 | 18 | 19 | 0 => [0.24, 0.30, 0.42], _ if NAMES[s].ends_with("_l") => [0.62, 0.32, 0.25], _ => [0.52, 0.42, 0.34] };
            for t in &tris[s] {
                let q = t.map(|i| v[i]);
                if pass == 0 { self.tri(q.map(|a| { let g = a - l * (a.y / l.y); v3(g.x, 0.001, g.z) }), c, false, 1.0); } else { self.tri(q, c, true, 0.0); }
            }
        } }
    }

    /// An upright box, flat shaded.
    pub fn slab(&mut self, half: V3, at: V3, col: [f64; 3]) {
        for axis in 0..3 { for s in [-1.0, 1.0] {
            let c = |u: f64, v: f64| { let mut p = V3::ZERO; p[axis] = s; p[(axis + 1) % 3] = u * s; p[(axis + 2) % 3] = v; at + p * half };
            let q = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
            self.tri([q[0], q[1], q[2]], col, true, 0.0);
            self.tri([q[0], q[2], q[3]], col, true, 0.0);
        } }
    }

    pub fn arrow(&mut self, a: V3, d: V3, col: [f64; 3]) {
        let b = a + d;
        let side = d.cross(self.look - self.eye).normalize_or_zero() * 0.015;
        self.tri([a - side, a + side, b], col, false, 0.0);
        self.tri([a + side, a - side, b], col, false, 0.0);
    }

    pub fn bar(&mut self, x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) {
        for j in y..(y + h).min(self.h) { for i in x..(x + w).min(self.w) { let k = (j * self.w + i) * 3; self.buf[k..k + 3].copy_from_slice(&c); } }
    }

    /// Nothing but sky, for a place that brings its own ground.
    pub fn sky(&mut self) {
        self.z.fill(f32::INFINITY);
        for c in self.buf.chunks_mut(3) { c.copy_from_slice(&[205, 212, 220]); }
    }
    /// A round soft cloud: its width, and how much of what is behind its middle it hides.
    pub fn haze(&mut self, at: V3, wide: f64, hides: f64, col: [f64; 3]) {
        let (r, u, f, s) = self.basis();
        let d = at - self.eye;
        let z = d.dot(f);
        if z < 0.2 { return; }
        let (x, y, q) = (self.w as f64 * 0.5 + d.dot(r) / z * s, self.h as f64 * 0.5 - d.dot(u) / z * s, (wide / z * s).max(0.4));
        let span = |c: f64, n: usize| (c - 2.6 * q).max(0.0) as usize..((c + 2.6 * q).max(0.0) as usize).min(n);
        for j in span(y, self.h) { for i in span(x, self.w) {
            let k = j * self.w + i;
            if z > self.z[k] as f64 { continue; }
            let a = hides * libm::exp(-0.5 * ((i as f64 - x).powi(2) + (j as f64 - y).powi(2)) / (q * q));
            for c in 0..3 { self.buf[k * 3 + c] = (self.buf[k * 3 + c] as f64 * (1.0 - a) + col[c] * 255.0 * a) as u8; }
        } }
    }
    pub fn frame(&self) -> &[u8] { &self.buf }
}
