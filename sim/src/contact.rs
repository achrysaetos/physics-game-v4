use crate::body::*;
use crate::math::*;
use arrayvec::ArrayVec;
use parry3d_f64::query::{distance, ContactManifold, DefaultQueryDispatcher, PersistentQueryDispatcher};

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub fid: u64,
    pub ra_l: V3,
    pub rb_l: V3,
    pub ra: V3,
    pub rb: V3,
    pub sep: f64,
    pub ln: f64,
    pub kn: f64,
    pub rest: f64,
    pub touching: bool,
}

/// Which flat face of a box a turned part is lying against.
#[derive(Clone, Copy, Debug)]
pub struct Flat {
    /// True when the box is body `a`.
    pub box_is_a: bool,
    pub axis: usize,
    pub sign: f64,
}

#[derive(Clone)]
pub struct Pair {
    pub key: u64,
    pub ca: u32,
    pub cb: u32,
    pub a: u32,
    pub b: u32,
    pub ma: u16,
    pub mb: u16,
    pub mu: f64,
    /// Skin and cloth hold on harder than they slide: friction now over `mu`.
    pub cling: f64,
    pub rest: f64,
    /// The same for the head and the mouth of a round whose ends are not alike.
    pub ends: Option<[f64; 2]>,
    pub hz: f64,
    /// Overlap is undone no faster than this, m/s.
    pub push: f64,
    /// Where one side is a part that runs in the body it belongs to, as a slide on its gun: how fast that part closes in
    /// (with a minus) or gives way on its own, and how much easier than the whole body it is pushed, 1/kg.
    pub runs: f64,
    pub light: f64,
    /// Rolling resistance length in metres; 0 for things that do not roll.
    pub crr: f64,
    pub round: bool,
    /// From a to b.
    pub n: V3,
    pub t1: V3,
    pub t2: V3,
    pub pts: ArrayVec<Point, 8>,
    pub flat: Option<Flat>,
    /// Friction acts at the load-weighted middle of the patch, so it survives points coming and going.
    /// `d` and `da` are the elastic slide and twist that static friction is holding.
    pub lt: V3,
    pub d: V3,
    pub ls: f64,
    pub da: f64,
    pub ca_r: V3,
    pub cb_r: V3,
    pub kt: f64,
    pub ks: f64,
    pub patch: f64,
    pub lr: V3,
    pub kr: f64,
    pub fresh: bool,
    pub touching: bool,
    pub since: f64,
    /// How far soft flesh is pressed in before the shapes push back.
    pub give: f64,
    pub hit_t: f64,
    pub hit_j: f64,
    pub hit_v: f64,
    pub slide_n: f64,
    pub slide_v: f64,
    /// Base steps in one step of this contact. Stored impulses are for that long.
    pace: f64,
    /// What lies between the two solids, on top of how far both bodies had come when that was measured. Zero when it is not known.
    pub clear: f64,
    /// The tick at which the last contact point went.
    left: Option<u64>,
    /// Force over the last reporting window, N.
    pub slide_f: f64,
    man: Vec<ContactManifold<(), ()>>,
}

#[derive(Clone, Copy)]
pub struct Soft {
    pub gamma: f64,
    pub beta: f64,
}

#[inline]
pub fn soft(k_eff: f64, hz: f64, zeta: f64, h: f64) -> Soft {
    let w = 2.0 * PI * hz.min(0.16 / h);
    let m = 1.0 / k_eff;
    let (k, c) = (m * w * w, 2.0 * zeta * m * w);
    let d = c + h * k;
    Soft { gamma: 1.0 / (h * d), beta: k / d }
}

/// Takes the points out. Copies only those that are there: the room for eight of them is a kilobyte, and most pairs have none.
fn drained(pts: &mut ArrayVec<Point, 8>) -> ArrayVec<Point, 8> {
    let old = pts.iter().copied().collect();
    pts.clear();
    old
}

impl Pair {
    pub fn new(key: u64, ca: u32, cb: u32, a: &Collider, b: &Collider, mats: &[Material]) -> Self {
        let (ma, mb) = (&mats[a.mat as usize], &mats[b.mat as usize]);
        let round = a.round.is_some() || b.round.is_some();
        let rest = ma.rest.min(mb.rest);
        let ends = |m: &Material, on: &Material| m.ends.map(|e| e.map(|e| e * (on.rest / 0.35).min(1.0)));
        let ends = ends(ma, mb).or(ends(mb, ma));
        // The crimp leaves the mouth of a shell less than round.
        let crimp = if ends.is_some() { 0.0003 } else { 0.0 };
        Pair {
            key, ca, cb, a: a.body, b: b.body, ma: a.mat, mb: b.mat,
            mu: (ma.mu * mb.mu).sqrt(), cling: 1.0,
            rest, ends, push: if a.rod || b.rod { 0.4 } else { 3.0 },
            hz: (ma.hz * a.firm).min(mb.hz * b.firm), runs: 0.0, light: 0.0,
            crr: match (round, ma.hz.min(mb.hz) < 60.0) { (true, true) => 0.002, (true, false) => 0.00011 + 0.8 / ma.hz.min(mb.hz).powi(2) + crimp, (false, true) => 0.004, _ => 0.0 } + a.drag + b.drag,
            round, n: V3::Y, t1: V3::X, t2: V3::Z, pts: ArrayVec::new(), flat: None, lt: V3::ZERO, d: V3::ZERO, ls: 0.0, da: 0.0, ca_r: V3::ZERO, cb_r: V3::ZERO, kt: 1.0, ks: 1.0, patch: 0.0, lr: V3::ZERO, kr: 0.0,
            fresh: true, touching: false, since: 1.0, give: 0.0, hit_t: -1.0, hit_j: 0.0, hit_v: 0.0, slide_n: 0.0, slide_v: 0.0, slide_f: 0.0, pace: 1.0, clear: 0.0, left: Some(0), man: vec![],
        }
    }

    /// Forget stored impulses, for when one side has just gone from fixed to free.
    pub fn drop_impulses(&mut self) {
        for p in self.pts.iter_mut() { p.ln = 0.0; }
        self.lt = V3::ZERO;
        self.lr = V3::ZERO;
        self.ls = 0.0;
        self.d = V3::ZERO;
        self.da = 0.0;
    }

    /// Push and drag of the contact, N·s in one base step.
    pub fn load(&self) -> f64 { self.pts.iter().map(|p| p.ln).sum::<f64>() / self.pace }
    pub fn drag(&self) -> V3 { self.lt / self.pace }

    pub fn pace(&mut self, steps: f64) {
        if steps == self.pace { return; }
        let k = steps / self.pace;
        for p in self.pts.iter_mut() { p.ln *= k; }
        self.lt *= k;
        self.lr *= k;
        self.ls *= k;
        self.pace = steps;
    }

    /// Distance between the two solids, or for thin rods a little less.
    pub fn gap(&self, a: &Collider, b: &Collider, ka: &Kin, kb: &Kin) -> f64 {
        let (pa, pb) = (body_pose(ka) * a.local, body_pose(kb) * b.local);
        match (a.round.filter(|_| a.rod), b.round.filter(|_| b.rod), a.half, b.half) {
            (Some(r), Some(s), _, _) => crate::rods::rods_apart(&r, &pa, &s, &pb).max(0.0),
            (Some(r), _, _, Some(h)) => crate::rods::rod_off_box(h, &pb, &r, &pa).max(0.0),
            (_, Some(r), Some(h), _) => crate::rods::rod_off_box(h, &pa, &r, &pb).max(0.0),
            _ => distance(&pa, &*a.shape, &pb, &*b.shape).map_or(0.0, |d| d.distance),
        }
    }

    /// After `collide`: notes when the two come within reach of each other and when they part.
    pub fn met(&mut self, tick: u64, h: f64) {
        match (self.left, self.pts.is_empty()) {
            (None, true) => {
                self.left = Some(tick);
                self.touching = false;
                self.drop_impulses();
            }
            (Some(t), false) => {
                self.since += (tick - t) as f64 * h;
                self.left = None;
            }
            _ => {}
        }
    }

    /// Rebuild contact points. Keeps impulses and friction springs of points that persist.
    pub fn collide(&mut self, a: &Collider, b: &Collider, ka: &Kin, kb: &Kin, margin: f64) {
        let pa = body_pose(ka) * a.local;
        let pb = body_pose(kb) * b.local;
        self.flat = None;
        let n = self.n;
        let was = |bp: &Pose, box_is_a: bool| (!self.pts.is_empty()).then(|| bp.rotation.inverse() * if box_is_a { n } else { -n });
        if a.round.is_some() != b.round.is_some() {
            let (rc, rp, bc, bp, box_is_a) = if b.round.is_some() { (b, &pb, a, &pa, true) } else { (a, &pa, b, &pb, false) };
            if let (Some(r), Some(half)) = (rc.round, bc.half) {
                if let Some(f) = find_flat(&r, rp, half, bp, box_is_a, was(bp, box_is_a), margin) {
                    self.flat = Some(f);
                    let old = drained(&mut self.pts);
                    for i in 0..4 {
                        let prev = old.iter().find(|p| p.fid == i as u64);
                        self.pts.push(Point { fid: i as u64, ra_l: V3::ZERO, rb_l: V3::ZERO, ra: V3::ZERO, rb: V3::ZERO, sep: 1.0,
                            ln: prev.map_or(0.0, |p| p.ln), kn: 1.0, rest: self.rest, touching: prev.map_or(false, |p| p.touching) });
                    }
                    self.place_flat(a, b, ka, kb);
                    self.masses(ka, kb);
                    return;
                }
            }
        }
        if a.rod || b.rod {
            use crate::rods::*;
            let flip = |t: Touch| Touch { n: -t.n, at: t.at.into_iter().map(|(k, p, q, s)| (k, q, p, s)).collect() };
            let found = match (a.round.filter(|_| a.rod), b.round.filter(|_| b.rod), a.half, b.half) {
                (Some(r), Some(s), _, _) => Some(rod_rod(&r, &pa, &s, &pb, margin)),
                (Some(r), _, _, Some(h)) => Some(rod_box(h, &pb, &r, &pa, was(&pb, false), margin).map(flip)),
                (_, Some(r), Some(h), _) => Some(rod_box(h, &pa, &r, &pb, was(&pa, true), margin)),
                _ => None,
            };
            if let Some(touch) = found {
                let old = drained(&mut self.pts);
                let Some(t) = touch else { return };
                self.set_normal(t.n);
                let total: f64 = old.iter().map(|p| p.ln).sum();
                for (fid, p, q, sep) in &t.at {
                    let prev = old.iter().find(|o| o.fid == *fid);
                    // When the touching places change number the load is shared out anew.
                    let ln = prev.map_or(if old.iter().any(|o| t.at.iter().any(|x| x.0 == o.fid)) { 0.0 } else { total / t.at.len() as f64 }, |o| o.ln);
                    let (ra, rb) = (*p - ka.x, *q - kb.x);
                    self.pts.push(Point { fid: *fid, ra_l: ka.rot.transpose() * ra, rb_l: kb.rot.transpose() * rb, ra, rb, sep: *sep, ln, kn: 1.0, rest: self.rest, touching: prev.map_or(total > 0.0, |o| o.touching) });
                }
                self.masses(ka, kb);
                return;
            }
        }
        let face = match (&a.verts, a.half, &b.verts, b.half) {
            (Some(v), _, _, Some(h)) => hull_on_face(v, &pa, h, &pb, margin).map(|f| (f, false)),
            (_, Some(h), Some(v), _) => hull_on_face(v, &pb, h, &pa, margin).map(|f| (f, true)),
            (Some(v), _, Some(_), _) if b.slab => hull_on_slab(v, &pa, b, &pb, margin).map(|f| (f, false)),
            (Some(_), _, Some(v), _) if a.slab => hull_on_slab(v, &pb, a, &pa, margin).map(|f| (f, true)),
            _ => None,
        };
        if let Some(((nf, off, list), box_is_a)) = face {
            let (hk, hc, ho) = if box_is_a { (kb, b, &pb) } else { (ka, a, &pa) };
            let bk = if box_is_a { ka } else { kb };
            self.set_normal(if box_is_a { nf } else { -nf });
            let old = drained(&mut self.pts);
            let verts = hc.verts.as_ref().unwrap();
            for (i, sep) in list {
                let q = ho.transform_point(verts[i]);
                let on = q - nf * (q.dot(nf) - off);
                let hl = hc.local.transform_point(verts[i]);
                let bl = bk.rot.transpose() * (on - bk.x);
                let prev = old.iter().find(|p| p.fid == i as u64);
                let (ra_l, rb_l) = if box_is_a { (bl, hl) } else { (hl, bl) };
                let _ = hk;
                self.pts.push(Point { fid: i as u64, ra_l, rb_l, ra: ka.rot * ra_l, rb: kb.rot * rb_l, sep, ln: prev.map_or(0.0, |p| p.ln), kn: 1.0, rest: self.rest, touching: prev.map_or(false, |p| p.touching) });
            }
            self.masses(ka, kb);
            return;
        }
        let p12 = pa.inv_mul(&pb);
        let _ = DefaultQueryDispatcher.contact_manifolds(&p12, &*a.shape, &*b.shape, margin, &mut self.man, &mut None);
        let old = drained(&mut self.pts);
        let mut deepest = None;
        for (i, m) in self.man.iter().enumerate() {
            for p in m.points.iter() {
                if deepest.map_or(true, |(_, d)| p.dist < d) { deepest = Some((i, p.dist)); }
            }
        }
        let Some((mi, _)) = deepest else { return };
        self.set_normal((pa.rotation * self.man[mi].local_n1).normalize());
        let m = &self.man[mi];
        for p in m.points.iter() {
            if p.dist > margin || self.pts.is_full() { continue; }
            if self.pts.iter().any(|q| (q.ra_l - a.local.transform_point(p.local_p1)).length_squared() < 1e-7) { continue; }
            let ra_l = a.local.transform_point(p.local_p1);
            let rb_l = b.local.transform_point(p.local_p2);
            let fid = ((p.fid1.0 as u64) << 32) | p.fid2.0 as u64;
            let near = |q: &&Point| (q.ra_l - ra_l).length_squared() < 4e-4 || (q.rb_l - rb_l).length_squared() < 4e-4;
            let prev = old.iter().find(|q| q.fid == fid && near(q)).or_else(|| {
                old.iter().filter(|q| (q.ra_l - ra_l).length_squared() < 1e-4 && !self.pts.iter().any(|r| r.fid == q.fid)).next()
            });
            let (ln, touching) = prev.map_or((0.0, false), |q| (q.ln, q.touching));
            let ra = ka.rot * ra_l;
            let rb = kb.rot * rb_l;
            self.pts.push(Point { fid, ra_l, rb_l, ra, rb, sep: p.dist + self.give, ln, kn: 1.0, rest: self.rest, touching });
        }
        self.masses(ka, kb);
    }

    fn set_normal(&mut self, n: V3) {
        self.n = n;
        self.lt -= n * self.lt.dot(n);
        self.d -= n * self.d.dot(n);
        let (t1, t2) = tangents(n);
        self.t1 = t1;
        self.t2 = t2;
    }

    fn masses(&mut self, a: &Kin, b: &Kin) {
        let im = a.im + b.im;
        let k = |ra: V3, rb: V3, u: V3| {
            let ca = ra.cross(u);
            let cb = rb.cross(u);
            im + ca.dot(a.ii * ca) + cb.dot(b.ii * cb)
        };
        for p in self.pts.iter_mut() { p.kn = k(p.ra, p.rb, self.n).max(1e-12); }
        self.centre();
        let (ra, rb) = (self.ca_r, self.cb_r);
        self.kt = (0.5 * (k(ra, rb, self.t1) + k(ra, rb, self.t2))).max(1e-12);
        self.ks = self.n.dot((a.ii + b.ii) * self.n).max(1e-12);
        if self.crr > 0.0 {
            let k = a.ii + b.ii;
            self.kr = ((k.x_axis.x + k.y_axis.y + k.z_axis.z) / 3.0).max(1e-12);
        }
    }

    fn centre(&mut self) {
        let mut total = 0.0;
        let (mut a, mut b) = (V3::ZERO, V3::ZERO);
        for p in &self.pts { total += p.ln; a += p.ra * p.ln; b += p.rb * p.ln; }
        if total > 0.0 {
            self.ca_r = a / total;
            self.cb_r = b / total;
            self.patch = self.pts.iter().map(|p| p.ln * (p.ra - self.ca_r).length()).sum::<f64>() / total;
        } else if let Some(p) = self.pts.iter().min_by(|p, q| p.sep.total_cmp(&q.sep)) {
            self.ca_r = p.ra;
            self.cb_r = p.rb;
            self.patch = 0.0;
        }
    }

    /// Lowest points of a turned part over a flat face, exact at every step so it rolls smoothly.
    pub fn place_flat(&mut self, a: &Collider, b: &Collider, ka: &Kin, kb: &Kin) {
        let f = self.flat.unwrap();
        let (rc, rk, bc, bk) = if f.box_is_a { (b, kb, a, ka) } else { (a, ka, b, kb) };
        let r = rc.round.unwrap();
        let rp = body_pose(rk) * rc.local;
        let bp = body_pose(bk) * bc.local;
        let axis = [V3::X, V3::Y, V3::Z][f.axis] * f.sign;
        let nf = bp.rotation * axis;
        let off = bp.translation.dot(nf) + bc.half.unwrap()[f.axis];
        let ax = rp.rotation * V3::Y;
        let c = nf.dot(ax);
        // Direction in the end plane that points most towards the face.
        let mut u = -(nf - ax * c);
        let s = u.length();
        if s < 1e-9 { u = rp.rotation * V3::X } else { u /= s }
        let w = ax.cross(u);
        // Which end is lower: the 3-point tripod sits there.
        let low = if c > 0.0 { -1.0 } else { 1.0 };
        let (rl, ru) = if low < 0.0 { (r.r0, r.r1) } else { (r.r1, r.r0) };
        let [e0, e1] = self.ends.unwrap_or([self.rest; 2]);
        let (el, eu) = if low < 0.0 { (e0, e1) } else { (e1, e0) };
        let cl = rp.translation + ax * (low * r.h);
        let cu = rp.translation - ax * (low * r.h);
        let q = [cl + u * rl, cu + u * ru, cl + (w * 0.8660254037844386 - u * 0.5) * rl, cl - (w * 0.8660254037844386 + u * 0.5) * rl];
        self.n = if f.box_is_a { nf } else { -nf };
        let (t1, t2) = tangents(self.n);
        self.t1 = t1;
        self.t2 = t2;
        for i in 0..4 {
            let p = &mut self.pts[i];
            let sep = q[i].dot(nf) - off;
            let on = q[i] - nf * sep;
            p.sep = sep;
            p.rest = if i == 1 { eu } else { el };
            let (wa, wb) = if f.box_is_a { (on, q[i]) } else { (q[i], on) };
            p.ra = wa - ka.x;
            p.rb = wb - kb.x;
        }
    }

    #[inline]
    pub fn warm(&mut self, a: &mut Kin, b: &mut Kin, ca: &Collider, cb: &Collider) {
        if self.flat.is_some() {
            self.place_flat(ca, cb, a, b);
        } else {
            for p in self.pts.iter_mut() {
                p.ra = a.rot * p.ra_l;
                p.rb = b.rot * p.rb_l;
                p.sep = (b.x + p.rb - a.x - p.ra).dot(self.n) + self.give;
            }
        }
        // A small spinning part turns enough between collision passes to change how heavy each point feels.
        if self.round { self.masses(a, b); }
        if !self.touching { return; }
        self.centre();
        let (mut j, mut ta, mut tb) = (V3::ZERO, self.lr + self.n * self.ls, self.lr + self.n * self.ls);
        for p in self.pts.iter() {
            if p.ln == 0.0 { continue; }
            let q = self.n * p.ln;
            j += q;
            ta += p.ra.cross(q);
            tb += p.rb.cross(q);
        }
        j += self.lt;
        ta += self.ca_r.cross(self.lt);
        tb += self.cb_r.cross(self.lt);
        a.v -= j * a.im;
        b.v += j * b.im;
        a.w -= a.ii * ta;
        b.w += b.ii * tb;
    }

    /// A shell comes down. A plastic tube is in touch for a good millisecond, and all the points that come down in
    /// that time throw it back together, each as hard as its end is.
    fn land(&mut self, a: &mut Kin, b: &mut Kin, h: f64) {
        let n = self.n;
        let s = soft(1.0, self.hz, 1.0, h);
        let speed = |p: &Point| (b.v + b.w.cross(p.rb) - a.v - a.w.cross(p.ra)).dot(n);
        let hits = self.pts.iter().any(|p| speed(p) * h < -p.sep);
        let mut goal = [0.0; 4];
        for (p, to) in self.pts.iter().zip(&mut goal) {
            let vn = speed(p);
            let meets = hits && vn < -0.06 && vn * (0.5 / self.hz) < -p.sep;
            if meets { self.hit_v = self.hit_v.max(-vn); }
            *to = if meets { -p.rest * vn } else if p.sep > 0.0 { -p.sep / h } else { (-s.beta * p.sep).min(self.push) };
        }
        for _ in 0..12 {
            for (p, to) in self.pts.iter_mut().zip(goal) {
                let vn = (b.v + b.w.cross(p.rb) - a.v - a.w.cross(p.ra)).dot(n);
                let old = p.ln;
                p.ln = (old + (to - vn) / p.kn).max(0.0);
                let j = n * (p.ln - old);
                a.v -= j * a.im;
                b.v += j * b.im;
                a.w -= a.ii * p.ra.cross(j);
                b.w += b.ii * p.rb.cross(j);
            }
        }
    }

    #[inline]
    pub fn solve(&mut self, a: &mut Kin, b: &mut Kin, h: f64) {
        let n = self.n;
        let mut total = 0.0;
        let landing = self.ends.is_some() && self.flat.is_some() && !self.touching;
        if landing {
            self.land(a, b, h);
            total = self.pts.iter().map(|p| p.ln).sum();
        }
        let (runs, light) = (self.runs, self.light);
        let mut sum = if light > 0.0 { self.load() } else { 0.0 };
        for p in self.pts.iter_mut().filter(|_| !landing) {
            let vn = (b.v + b.w.cross(p.rb) - a.v - a.w.cross(p.ra)).dot(n) + runs + light * sum;
            let kn = p.kn + light;
            let old = p.ln;
            if p.sep > 0.0 {
                // Not touching yet. Arrive exactly at the surface, or bounce off it if the pair is hard.
                let reach = p.sep / h;
                let x = if vn < -reach && vn < -0.06 && p.rest > 0.08 { -(vn + p.rest * vn) / kn } else { -(vn + reach) / kn };
                p.ln = (old + x).max(0.0);
                if x > 0.0 && old == 0.0 { self.hit_v = self.hit_v.max(-vn); }
            } else {
                let s = soft(kn, self.hz, 1.0, h);
                let bias = (s.beta * p.sep).max(-self.push);
                if !p.touching && vn < -0.06 {
                    self.hit_v = self.hit_v.max(-vn);
                    if p.rest > 0.08 {
                        let x = -(vn + p.rest * vn) / kn;
                        p.ln = (old + x).max(0.0);
                    } else {
                        p.ln = (old - (vn + bias + s.gamma * old) / (kn + s.gamma)).max(0.0);
                    }
                } else {
                    p.ln = (old - (vn + bias + s.gamma * old) / (kn + s.gamma)).max(0.0);
                }
            }
            let dl = p.ln - old;
            if dl != 0.0 {
                sum += dl;
                let j = n * dl;
                a.v -= j * a.im;
                b.v += j * b.im;
                a.w -= a.ii * p.ra.cross(j);
                b.w += b.ii * p.rb.cross(j);
            }
            total += p.ln;
        }
        if total == 0.0 && !self.touching { return; }
        {
            let s = soft(self.kt, self.hz, 1.0, h);
            let v = b.v + b.w.cross(self.cb_r) - a.v - a.w.cross(self.ca_r);
            let e = v + self.d * s.beta + self.lt * s.gamma;
            let x = -(self.t1 * e.dot(self.t1) + self.t2 * e.dot(self.t2)) / (self.kt + s.gamma);
            let old = self.lt;
            let mut l = old + x;
            let lim = self.mu * self.cling * total;
            let m = l.length();
            if m > lim { l *= if m > 0.0 { lim / m } else { 0.0 }; }
            self.lt = l;
            let j = l - old;
            a.v -= j * a.im;
            b.v += j * b.im;
            a.w -= a.ii * self.ca_r.cross(j);
            b.w += b.ii * self.cb_r.cross(j);
        }
        let grip = self.patch + if self.hz < 200.0 { 0.012 } else { 0.0003 };
        {
            let s = soft(self.ks, self.hz, 1.0, h);
            let e = (b.w - a.w).dot(n) + self.da * s.beta + self.ls * s.gamma;
            let lim = self.mu * total * grip;
            let old = self.ls;
            self.ls = (old - e / (self.ks + s.gamma)).clamp(-lim, lim);
            let j = n * (self.ls - old);
            a.w -= a.ii * j;
            b.w += b.ii * j;
        }
        if self.crr > 0.0 {
            let lim = self.crr * total;
            let old = self.lr;
            let mut l = old - (b.w - a.w) / self.kr;
            let m = l.length();
            if m > lim { l *= if m > 0.0 { lim / m } else { 0.0 }; }
            self.lr = l;
            let j = l - old;
            a.w -= a.ii * j;
            b.w += b.ii * j;
        }
    }

    /// After velocities are final: load or slip the friction springs, track touches for events.
    #[inline]
    pub fn finish(&mut self, a: &Kin, b: &Kin, h: f64) {
        let mut j = 0.0;
        let mut vs = 0.0;
        for p in self.pts.iter_mut() {
            p.touching = p.ln > 0.0;
            j += p.ln;
        }
        if j > 0.0 {
            let v = b.v + b.w.cross(self.cb_r) - a.v - a.w.cross(self.ca_r);
            let vt = v - self.n * v.dot(self.n);
            let speed = vt.length();
            vs = speed * j;
            if self.hz < 85.0 { self.cling = 1.0 + 0.35 * exp(-(speed / 0.03).powi(2)); }
            let w = 2.0 * PI * self.hz.min(0.16 / h);
            self.d += vt * h;
            let lim = self.mu * self.cling * j / h * self.kt / (w * w);
            let m = self.d.length();
            if m > lim { self.d *= lim / m; }
            let grip = self.patch + if self.hz < 200.0 { 0.012 } else { 0.0003 };
            let lim = self.mu * j * grip / h * self.ks / (w * w);
            self.da = (self.da + (b.w - a.w).dot(self.n) * h).clamp(-lim, lim);
        } else {
            self.d = V3::ZERO;
            self.da = 0.0;
            self.lt = V3::ZERO;
            self.ls = 0.0;
            self.lr = V3::ZERO;
        }
        if j > 0.0 {
            self.slide_n += j;
            self.slide_v += vs;
            if !self.touching {
                self.touching = true;
                if self.since > 0.008 { self.hit_t = 0.0; self.hit_j = 0.0; }
            }
            self.since = 0.0;
        } else {
            self.touching = false;
            self.since += h;
        }
        if self.hit_t >= 0.0 { self.hit_j += j; self.hit_t += h; }
    }
}

#[inline]
pub fn body_pose(k: &Kin) -> Pose { Pose::from_parts(k.x, k.q) }

type Seat = (V3, f64, ArrayVec<(usize, f64), 8>);

/// The same for the one face of a slab that the whole hull is over.
fn hull_on_slab(verts: &[V3], hp: &Pose, slab: &Collider, sp: &Pose, margin: f64) -> Option<Seat> {
    let l = sp.inv_mul(hp);
    let mut top = None;
    for &(n, off) in slab.planes.as_ref()?.iter() {
        let (n_h, off_h) = (l.rotation.conjugate() * n, off - n.dot(l.translation));
        if verts.iter().any(|v| n_h.dot(*v) > off_h) {
            if top.is_some() { return None; }
            top = Some((n, off, n_h, off_h));
        }
    }
    let (n, off, n_h, off_h) = top?;
    let mut low: ArrayVec<(usize, f64), 8> = ArrayVec::new();
    for (i, v) in verts.iter().enumerate() { lowest(&mut low, i, n_h.dot(*v) - off_h, margin); }
    let nf = sp.rotation * n;
    Some((nf, sp.translation.dot(nf) + off, low))
}

/// Hull resting against the inside of a large flat face: the face normal, its offset and up to 8 low vertices.
fn hull_on_face(verts: &[V3], hp: &Pose, half: V3, bp: &Pose, margin: f64) -> Option<Seat> {
    let l = bp.inv_mul(hp);
    let r = M3::from_quat(l.rotation);
    let (mut lo, mut hi) = (V3::INFINITY, V3::NEG_INFINITY);
    let mut p: ArrayVec<V3, 48> = ArrayVec::new();
    if verts.len() > 48 { return None; }
    for v in verts { let q = r * *v + l.translation; lo = lo.min(q); hi = hi.max(q); p.push(q); }
    for i in 0..3 {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        if lo[j] < -half[j] || hi[j] > half[j] || lo[k] < -half[k] || hi[k] > half[k] { continue; }
        for s in [1.0, -1.0] {
            let low = if s > 0.0 { lo[i] } else { -hi[i] };
            let mid = if s > 0.0 { hi[i] } else { -lo[i] };
            // The body must be mostly outside this face, or another face is the right one.
            if mid < half[i] || low < -half[i] { continue; }
            let mut out: ArrayVec<(usize, f64), 8> = ArrayVec::new();
            for (n, q) in p.iter().enumerate() { lowest(&mut out, n, s * q[i] - half[i], margin); }
            let nf = bp.rotation * ([V3::X, V3::Y, V3::Z][i] * s);
            return Some((nf, bp.translation.dot(nf) + half[i], out));
        }
    }
    None
}

/// Keep the eight lowest of the points nearer than the margin.
fn lowest(out: &mut ArrayVec<(usize, f64), 8>, n: usize, d: f64, margin: f64) {
    if d >= margin { return; }
    if !out.is_full() { out.push((n, d)); return; }
    let (w, far) = out.iter().enumerate().max_by(|x, y| x.1 .1.total_cmp(&y.1 .1)).map(|(w, x)| (w, x.1)).unwrap();
    if d < far { out[w] = (n, d); }
}

/// Half the thickness below which a wall can be pressed right through in a hard knock.
pub const THIN: f64 = 0.004;

fn find_flat(r: &Round, rp: &Pose, half: V3, bp: &Pose, box_is_a: bool, was: Option<V3>, margin: f64) -> Option<Flat> {
    let l = bp.inv_mul(rp);
    let ax = l.rotation * V3::Y;
    let c0 = l.translation - ax * r.h;
    let c1 = l.translation + ax * r.h;
    let above = |i: usize, s: f64| {
        let rr = (1.0 - ax[i] * ax[i]).max(0.0).sqrt();
        (s * c0[i] - rr * r.r0).min(s * c1[i] - rr * r.r1) - half[i]
    };
    let mut best = (-1e9, 0, 1.0);
    for i in 0..3 {
        for s in [-1.0, 1.0] {
            let d = above(i, s);
            if d > best.0 { best = (d, i, s); }
        }
    }
    if best.0 > margin { return None; }
    // A thin wall pushes back to the side that a thing came from, however deep it is pressed in.
    if let Some(n) = was {
        let (_, i, s) = best;
        if n[i] * s < -0.9 && half[i] < THIN && (-s * c0[i]).max(-s * c1[i]) > -half[i] { best = (0.0, i, -s); }
    }
    // Only when the whole part is over the face; at edges the general routine takes over.
    let over = |c: V3, rad: f64| (0..3).all(|j| j == best.1 || c[j].abs() + rad * 0.5 <= half[j]);
    if best.0 > -r.r0 && over(c0, r.r0) && over(c1, r.r1) { Some(Flat { box_is_a, axis: best.1, sign: best.2 }) } else { None }
}
