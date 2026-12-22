use crate::bullet::{Bullet, Kind};
use crate::damage::{self, Edge, Grain, Piece, Scar};
use crate::geom::{perp, tilt, Frame};
use crate::m;
use crate::material::{Family, Material, Medium, Resist};
use crate::penetrate::{march, Edges, March};
use crate::rng::Rng;
use glam::{DVec2, DVec3};

/// Where a ray that starts inside the solid leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exit {
    pub dist: f64,
    /// Out of the solid.
    pub normal: DVec3,
}

/// Rectangle of one tile in the wall: centre, in-plane axes and full size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub centre: DVec3,
    pub u: DVec3,
    pub v: DVec3,
    pub size: DVec2,
}

/// What a coat is stuck to. A bullet meets the coat and the wall as one solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bond {
    /// Where it starts, m below the face.
    pub depth: f64,
    pub material: Material,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub point: DVec3,
    /// Out of the solid.
    pub normal: DVec3,
    pub material: Material,
    /// Wood fibres, cardboard flutes, cloth warp. Zero picks one.
    pub grain: DVec3,
    /// The tile that was struck, for `Material::Tile`. None assumes 200 mm tiles laid on the axes.
    pub cell: Option<Cell>,
    /// Strength left, 1 for sound material. Use about 0.3 for a crazed pane.
    pub sound: f64,
    /// For a thin coat: what lies under it, nearest first. `probe` then answers for the whole stack.
    pub bonds: [Option<Bond>; 3],
    /// Where the face ends in open air close by.
    pub edges: [Option<Edge>; 2],
    /// Which way the corner runs, when the struck face is the narrow bevel along it. Zero otherwise.
    pub arris: DVec3,
    /// `material` is loose in a bag of this.
    pub wrap: Option<Wrap>,
}

/// The skin of a bag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    /// Plies of kraft paper, round cement.
    Paper,
    /// Polythene, round rubble.
    Film,
}

impl Hit {
    pub fn new(point: DVec3, normal: DVec3, material: Material) -> Hit {
        Hit { point, normal, material, grain: DVec3::ZERO, cell: None, sound: 1.0, bonds: [None; 3], edges: [None; 2], arris: DVec3::ZERO, wrap: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// Still inside the material, this far along its path. `bullet` is where it rests.
    Embedded { depth: f64 },
    /// Stopped on the face and falls off. `bullet` is the slug, now slow.
    Dropped { depth: f64 },
    /// Out of the far side after this much path.
    Through { path: f64 },
    /// Skipped off, leaving the surface at `angle` radians.
    Ricochet { angle: f64 },
    /// Broke up on the face. Nothing larger than a fragment is left.
    Splashed,
}

impl Outcome {
    /// The `bullet_hit` event code: 0 stop, 1 through, 2 ricochet, 3 breakup.
    pub fn code(&self) -> u32 {
        match self {
            Outcome::Embedded { .. } | Outcome::Dropped { .. } => 0,
            Outcome::Through { .. } => 1,
            Outcome::Ricochet { .. } => 2,
            Outcome::Splashed => 3,
        }
    }
}

/// Where the kinetic energy went, J. The fields other than `before` add up to `before`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ledger {
    pub before: f64,
    pub bullet: f64,
    pub fragments: f64,
    pub ejecta: f64,
    pub ring: f64,
    /// Crushing, cutting, bending and heat.
    pub spent: f64,
}

#[derive(Clone, Debug)]
pub struct Response {
    pub outcome: Outcome,
    /// The main body after the hit. None only when it splashed.
    pub bullet: Option<Bullet>,
    pub fragments: Vec<Bullet>,
    /// N s given to the struck body, applied at `at`.
    pub impulse: DVec3,
    pub at: DVec3,
    /// Remaining angular impulse about `at`, N m s.
    pub twist: DVec3,
    pub energy: Ledger,
    pub scar: Scar,
    /// Loose solids thrown off, already moving.
    pub pieces: Vec<Piece>,
    pub grains: Vec<Grain>,
}

/// Everything the damage generators may look at.
pub(crate) struct Context<'a> {
    pub hit: &'a Hit,
    pub family: Family,
    pub frame: Frame,
    pub exit: Option<Frame>,
    pub back: Option<Frame>,
    pub before: &'a Bullet,
    pub after: &'a Bullet,
    pub dir: DVec3,
    /// sin of the angle between path and surface.
    pub sin: f64,
    /// Thickness along the normal and along the path.
    pub thick: f64,
    pub path: f64,
    /// Thickness of the struck coat, or all of `thick`.
    pub coat: f64,
    pub depth: f64,
    pub lost: f64,
    pub skipped: bool,
    pub probe: Probe<'a>,
}

const DEG: f64 = m::PI / 180.0;

/// Energy a 9 mm nose needs to get through plate, J, from the Ballistic Research Laboratory
/// formula for steel plate, raised where the bullet flattens before the plate gives.
pub(crate) fn plate_energy(b: &Bullet, t: f64, rel: f64) -> f64 {
    let l = b.kind.load();
    let d = l.calibre * m::cbrt(b.mass / l.mass);
    let soften = m::mix(1.0, l.plate_k, m::smooth(0.10, 0.23, t * m::pow(rel, 0.6) / d));
    1.4e9 * m::pow(d * t, 1.5) * rel * soften
}

fn critical_angle(b: &Bullet, h: &Hit, thick: f64, speed: f64) -> f64 {
    let p = h.material.props();
    let mut a = p.critical;
    if let Resist::Plate { .. } = p.resist {
        a = m::mix(5.5, a, m::smooth(0.8e-3, 3.5e-3, thick));
    }
    if !p.hard {
        a *= m::pow(360.0 / speed.clamp(120.0, 1000.0), 0.25);
    }
    if b.kind == Kind::Buck {
        a *= 1.25;
    }
    a * DEG
}

pub type Probe<'a> = &'a dyn Fn(DVec3, DVec3) -> Option<Exit>;

/// The line through the struck solid.
pub(crate) struct Line {
    pub speed: f64,
    pub dir: DVec3,
    pub sin: f64,
    pub far: Exit,
    pub near: Exit,
    pub path: f64,
    pub thick: f64,
    pub out_at: DVec3,
}

impl Line {
    /// Turns `h.normal` to face the bullet.
    pub fn new(bullet: &Bullet, h: &mut Hit, probe: Probe) -> Line {
        let speed = bullet.vel.length();
        let dir = bullet.vel / speed;
        if h.normal.dot(dir) > 0.0 {
            h.normal = -h.normal;
        }
        let n = h.normal;
        let sin = (-dir.dot(n)).clamp(0.02, 1.0);
        let inside = h.point + dir * 1e-5 - n * 1e-5;
        let far = probe(inside, dir).unwrap_or(Exit { dist: 1e-3 / sin, normal: -n });
        let near = probe(inside, -n).unwrap_or(Exit { dist: far.dist * sin, normal: -n });
        let out_at = inside + dir * far.dist + far.normal * 1e-6;
        Line { speed, dir, sin, far, near, path: far.dist.max(1e-5), thick: near.dist.max(1e-5), out_at }
    }
    pub fn skips(&self, bullet: &Bullet, h: &Hit, rng: &mut Rng) -> bool {
        m::asin(self.sin) < critical_angle(bullet, h, self.thick, self.speed) + 1.1 * DEG * rng.gauss().clamp(-2.0, 2.0)
    }
}

/// `probe(origin, dir)` returns where a ray that starts just inside the struck solid leaves it.
pub fn hit(bullet: &Bullet, h: &Hit, probe: Probe, rng: &mut Rng) -> Response {
    let mut h = *h;
    let line = Line::new(bullet, &mut h, probe);
    let Line { speed, dir, sin, path, thick, out_at, .. } = line;
    let n = h.normal;
    let props = h.material.props();
    let before = bullet.energy();
    let mut b = bullet.clone();
    b.pos = h.point;
    let mut fragments = Vec::new();
    let beta = m::asin(sin);
    let skip = line.skips(bullet, &h, rng);

    let outcome = if skip {
        let angle = ricochet(&mut b, dir, n, beta, &h, rng);
        Outcome::Ricochet { angle }
    } else {
        match props.resist {
            Resist::Plate { rel } => {
                let need = plate_energy(bullet, thick, rel) * m::pow(sin, -1.3) * h.sound;
                if before > need {
                    let ratio = need / before;
                    b.flatten(m::smooth(0.05, 0.9, ratio) * 0.9);
                    let v = speed * m::sqrt(1.0 - ratio);
                    let out = lean(dir, -n, 0.25 * ratio * (m::PI * 0.5 - beta), rng, 0.03 * ratio);
                    turn_over(&mut b, dir, n, ratio, rng);
                    b.vel = out * v;
                    b.pos = out_at;
                    Outcome::Through { path }
                } else {
                    splash(&mut b, &mut fragments, dir, n, beta, speed, rng)
                }
            }
            Resist::Weave { j_per_kg_m2, packing } => {
                let areal = thick / sin * props.density * packing;
                let need = j_per_kg_m2 * areal * b.kind.load().calibre / 9.01e-3 * h.sound;
                if before > need {
                    b.flatten(0.5 * need / before);
                    b.vel = dir * speed * m::sqrt(1.0 - need / before);
                    b.pos = out_at;
                    turn_over(&mut b, dir, n, 0.5 * need / before, rng);
                    Outcome::Through { path }
                } else {
                    b.flatten(m::smooth(150.0, 420.0, speed));
                    let depth = path.min(b.length) * m::smooth(0.0, 1.0, before / need);
                    b.pos = h.point + dir * depth;
                    b.vel = DVec3::ZERO;
                    Outcome::Embedded { depth }
                }
            }
            Resist::Bulk(mut med) => {
                med.strength *= h.sound;
                // Oblique entry levers the bullet round before it is fully inside.
                let lost = (med.strength + med.inertia * med.density * speed * speed) * b.area() * path.min(0.05) / before;
                turn_over(&mut b, dir, n, lost.min(1.0) * med.yaw.max(0.15), rng);
                b.vel = dir * speed;
                let (r, hard) = bore(&mut b, med, &h, path, sin);
                if r.through {
                    b.pos = out_at;
                }
                shed(&b, r.shed, h.point + dir * r.shed_at, &mut fragments, r.through, rng);
                if r.through {
                    let loss = 1.0 - b.vel.length() / speed;
                    let d = b.vel.normalize();
                    b.vel = lean(d, -n, 0.08 * loss * (m::PI * 0.5 - beta), rng, 0.012 + 0.05 * loss) * b.vel.length();
                    if hard && b.deform > 0.5 {
                        break_through(&mut b, &mut fragments, rng);
                    }
                    Outcome::Through { path }
                } else if hard && r.depth < 1.6 * b.kind.load().length {
                    b.pos = h.point;
                    let o = splash(&mut b, &mut fragments, dir, n, beta, speed, rng);
                    match o {
                        Outcome::Dropped { .. } => Outcome::Dropped { depth: r.depth },
                        o => o,
                    }
                } else {
                    b.vel = DVec3::ZERO;
                    // A wad that has not gone in by half falls out of its dent.
                    if b.kind == Kind::Wad && r.depth < 0.5 * b.length {
                        let nose = b.axis();
                        b.pos = h.point + n * 1e-3;
                        b.vel = n * rng.range(0.5, 2.0);
                        b.set_axis(nose);
                        Outcome::Dropped { depth: r.depth }
                    } else {
                        Outcome::Embedded { depth: r.depth }
                    }
                }
            }
        }
    };

    finish(bullet, &h, &line, probe, outcome, b, fragments, rng)
}

/// Pushes the bullet through every coat in turn. Says whether the last one it met was unyielding.
fn bore(b: &mut Bullet, first: Medium, h: &Hit, path: f64, sin: f64) -> (March, bool) {
    let reach = 1.6 * b.calibre;
    let mut sum = March::default();
    let (mut med, mut mat) = (first, h.material);
    let mut next = h.bonds.iter().flatten();
    loop {
        let bond = next.next();
        let end = bond.map_or(path, |k| (k.depth / sin).min(path));
        let hard = mat.props().hard;
        let edges = hard.then_some(Edges { floor: 0.45, reach, before: sum.depth, after: path - end });
        let r = march(b, &med, end - sum.depth, edges, |_| {});
        if r.shed > 0.0 {
            sum.shed_at = (sum.shed_at * sum.shed + (sum.depth + r.shed_at) * r.shed) / (sum.shed + r.shed);
            sum.shed += r.shed;
        }
        sum.depth += r.depth;
        sum.through = r.through;
        match bond {
            Some(k) if r.through => {
                if let Resist::Bulk(m) = k.material.props().resist {
                    (med, mat) = (m, k.material);
                    med.strength *= h.sound;
                    continue;
                }
                return (sum, hard);
            }
            _ => return (sum, hard),
        }
    }
}

/// Breaks the surface and closes the books: whatever leaves takes its momentum, the target gets the rest.
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish(bullet: &Bullet, h: &Hit, line: &Line, probe: Probe, outcome: Outcome, mut b: Bullet, mut fragments: Vec<Bullet>, rng: &mut Rng) -> Response {
    let Line { dir, sin, far, near, path, thick, out_at, .. } = *line;
    let n = h.normal;
    let props = h.material.props();
    let before = bullet.energy();
    let along = if h.grain.length_squared() > 0.25 { h.grain } else { DVec3::Y.cross(n) };
    let frame = Frame::on(h.point, n, along);
    let back = Frame::on(h.point - n * thick, near.normal, frame.u);
    if let Outcome::Through { .. } = outcome {
        // A bullet that only just got out still has to be leaving.
        for f in fragments.iter_mut().chain([&mut b]) {
            let v = f.vel.length();
            let short = 0.25 * v - f.vel.dot(far.normal);
            if short > 0.0 {
                f.vel = (f.vel + far.normal * short).normalize_or(far.normal) * v;
            }
        }
    }
    let depth = match outcome {
        Outcome::Embedded { depth } | Outcome::Dropped { depth } => depth,
        Outcome::Through { path } => path,
        _ => 0.0,
    };
    let kept = if outcome == Outcome::Splashed { 0.0 } else { b.energy() };
    let flown: f64 = fragments.iter().map(Bullet::energy).sum();
    let lost = (before - kept - flown).max(0.0);
    let cx = Context {
        hit: h,
        family: props.family,
        frame,
        exit: matches!(outcome, Outcome::Through { .. }).then(|| Frame::on(out_at, far.normal, frame.u)),
        back: (thick < 0.5).then_some(back),
        before: bullet,
        after: &b,
        dir,
        sin,
        thick,
        path,
        coat: h.bonds[0].map_or(thick, |b| b.depth),
        depth,
        lost,
        skipped: matches!(outcome, Outcome::Ricochet { .. }),
        probe,
    };
    let made = damage::fail(&cx, rng);
    let ejecta: f64 = made.pieces.iter().map(Piece::energy).sum::<f64>() + made.grains.iter().map(Grain::energy).sum::<f64>();
    let ring = props.ring * lost;

    let at = h.point + dir * (0.5 * depth);
    let main = (outcome != Outcome::Splashed).then_some(b);
    let mut p = bullet.momentum();
    let mut l = (h.point - at).cross(p) + bullet.spin_momentum();
    let mut take = |pos: DVec3, q: DVec3, spin: DVec3| {
        p -= q;
        l -= (pos - at).cross(q) + spin;
    };
    for f in main.iter().chain(&fragments) {
        take(f.pos, f.momentum(), f.spin_momentum());
    }
    for c in &made.pieces {
        take(c.pos, c.vel * c.mass, c.spin_momentum());
    }
    for g in &made.grains {
        take(g.pos, g.vel * g.mass, DVec3::ZERO);
    }
    Response {
        outcome,
        bullet: main,
        fragments,
        impulse: p,
        at,
        twist: l,
        energy: Ledger { before, bullet: kept, fragments: flown, ejecta, ring, spent: lost - ring - ejecta },
        scar: made.scar,
        pieces: made.pieces,
        grains: made.grains,
    }
}

/// Bend `d` toward `to` by `angle`, then scatter by `sigma` radians.
fn lean(d: DVec3, to: DVec3, angle: f64, rng: &mut Rng, sigma: f64) -> DVec3 {
    let side = (to - d * to.dot(d)).try_normalize().unwrap_or_else(|| perp(d));
    let e = tilt(d, side, angle);
    let a = perp(e);
    (e + (a * rng.gauss() + e.cross(a) * rng.gauss()) * sigma).normalize()
}

/// The side of the nose that touches first is held back, so the base swings on past it.
fn turn_over(b: &mut Bullet, dir: DVec3, n: DVec3, share: f64, rng: &mut Rng) {
    if b.kind == Kind::Buck {
        return;
    }
    let slope = n + dir * -n.dot(dir);
    let jitter = perp(dir) * rng.gauss() + dir.cross(perp(dir)) * rng.gauss();
    let kick = slope * -2.2 + jitter * 0.16 + b.yaw_dir * b.yaw;
    let size = kick.length();
    if size < 1e-6 {
        return;
    }
    let v = b.vel.length().max(1.0);
    b.yaw_dir = (kick - dir * kick.dot(dir)).try_normalize().unwrap_or(b.yaw_dir);
    b.yaw = (b.yaw + 0.10 * size * share).min(2.0);
    b.yaw_rate += size * share * 200.0 * v;
}

pub(crate) fn ricochet(b: &mut Bullet, dir: DVec3, n: DVec3, beta: f64, h: &Hit, rng: &mut Rng) -> f64 {
    let p = h.material.props();
    let speed = b.vel.length();
    let along = (dir + n * m::sin(beta)).normalize();
    let (angle, keep) = if p.hard {
        ((beta * rng.range(0.3, 0.75) + rng.range(0.2, 1.2) * DEG).min(beta), 1.0 - (0.04 + 0.95 * m::sin(beta)) * rng.range(0.85, 1.15))
    } else {
        (beta * rng.range(1.05, 1.7) + rng.range(0.0, 1.5) * DEG, 1.0 - (0.08 + 1.5 * m::sin(beta)) * rng.range(0.8, 1.2))
    };
    let nose = b.axis();
    let side = n.cross(along);
    let out = tilt(tilt(along, n, angle), side, 1.4 * DEG * rng.gauss());
    let hard = if p.hard { 1.0 } else { 0.15 };
    b.flatten(hard * (0.08 + 1.1 * m::sin(beta)) * speed / 360.0 * rng.range(0.7, 1.3));
    b.vel = out * speed * keep.clamp(0.1, 0.97);
    b.set_axis(nose);
    b.yaw += rng.range(0.02, 0.12);
    b.yaw_rate = rng.range(1500.0, 7000.0) * m::smooth(0.0, 12.0 * DEG, beta) + 400.0;
    b.pos += n * 1e-4;
    angle
}

/// A bullet that cannot get in: it flattens, sheds lead and jacket low along the face, and what is
/// left either skids on or drops.
fn splash(b: &mut Bullet, out: &mut Vec<Bullet>, dir: DVec3, n: DVec3, beta: f64, speed: f64, rng: &mut Rng) -> Outcome {
    let l = b.kind.load();
    let (vn, vt) = (speed * m::sin(beta), speed * m::cos(beta));
    let scale = m::sqrt(l.yield_pa / 120e6);
    let broken = if b.kind == Kind::Wad { 0.0 } else { m::smooth(70.0 * scale, 350.0 * scale, vn) };
    b.flatten(m::smooth(20.0 * scale, 220.0 * scale, vn));
    let along = (dir + n * m::sin(beta)).try_normalize().unwrap_or_else(|| perp(n));
    let across = n.cross(along);
    let m0 = b.mass;
    let gone = m0 * broken * rng.range(0.55, 0.9);
    let count = if gone < 2e-5 { 0 } else { 1 + (broken * 6.0) as usize + rng.int(0, 2) };
    let shares: Vec<f64> = (0..count).map(|_| rng.range(0.25, 1.0) * rng.f() + 0.05).collect();
    let sum: f64 = shares.iter().sum();
    let bend = m::smooth(0.0, 0.9, beta);
    for (i, s) in shares.iter().enumerate() {
        let a = m::TAU * (i as f64 + rng.f()) / count as f64;
        let ring = along * m::cos(a) + across * m::sin(a);
        let flat = along * (vt * rng.range(0.45, 0.85)) + ring * (vn * rng.range(0.15, 0.62));
        let lift = m::tan(rng.range(1.5, 6.0 + 10.0 * bend) * DEG);
        let v = flat + n * flat.length() * lift;
        let kind = if l.yield_pa > 5e7 && i % 3 == 2 { Kind::JacketFragment } else { Kind::LeadFragment };
        out.push(Bullet::fragment(kind, gone * s / sum, b.pos + n * 1e-3 + ring * 2e-3, v, rng));
    }
    b.mass -= gone * (count > 0) as u32 as f64;
    b.pos += n * 1e-3;
    let nose = b.axis();
    if b.mass < 0.18 * l.mass {
        let v = along * vt * 0.3 + n * rng.range(1.0, 6.0);
        let rest = Bullet::fragment(Kind::LeadFragment, b.mass, b.pos, v, rng);
        out.push(rest);
        return Outcome::Splashed;
    }
    let slide = 1.0 - (0.25 + 1.15 * m::sin(beta)) * rng.range(0.9, 1.1);
    if vt * slide > 25.0 && beta < 50.0 * DEG {
        let angle = rng.range(1.0, 7.0) * DEG;
        b.vel = tilt(tilt(along, n, angle), across, 5.0 * DEG * rng.gauss()) * vt * slide;
        b.set_axis(nose);
        b.yaw_rate = rng.range(3000.0, 9000.0);
        return Outcome::Ricochet { angle };
    }
    b.vel = n * rng.range(1.5, 7.0) + along * (vt * 0.05).min(6.0) + rng.unit3() * 1.2;
    b.set_axis(nose);
    b.yaw_rate = rng.range(100.0, 900.0);
    b.spin *= 0.05;
    Outcome::Dropped { depth: 0.0 }
}

/// Fragments torn off inside a medium fly on around the main body if it left, or stay in it.
pub(crate) fn shed(b: &Bullet, mass: f64, at: DVec3, out: &mut Vec<Bullet>, through: bool, rng: &mut Rng) {
    if mass < 1e-5 {
        return;
    }
    let count = 3 + rng.int(0, 3);
    let shares: Vec<f64> = (0..count).map(|_| 0.1 + rng.f()).collect();
    let sum: f64 = shares.iter().sum();
    for (i, s) in shares.iter().enumerate() {
        let kind = if i % 3 == 0 { Kind::JacketFragment } else { Kind::LeadFragment };
        let v = if through { crate::geom::cone(b.vel.normalize(), 0.35, rng) * b.vel.length() * rng.range(0.3, 0.8) } else { DVec3::ZERO };
        out.push(Bullet::fragment(kind, mass * s / sum, if through { b.pos } else { at }, v, rng));
    }
}

/// Core and jacket part company on the way out of something hard.
fn break_through(b: &mut Bullet, out: &mut Vec<Bullet>, rng: &mut Rng) {
    let f = m::smooth(0.5, 1.0, b.deform) * rng.range(0.15, 0.5);
    let count = 1 + (f * 6.0) as usize;
    let gone = b.mass * f;
    b.mass -= gone;
    for i in 0..count {
        let kind = if i == 0 { Kind::JacketFragment } else { Kind::LeadFragment };
        let v = crate::geom::cone(b.vel.normalize(), 0.30, rng) * b.vel.length() * rng.range(0.5, 1.0);
        out.push(Bullet::fragment(kind, gone / count as f64, b.pos, v, rng));
    }
}
