//! A bullet pushing through a continuous medium: Poncelet resistance on the area it presents,
//! with yaw growing on the way, a nose that flattens and a jacket that can burst.
use crate::bullet::{Bullet, Kind};
use crate::geom::tilt;
use crate::m;
use crate::material::Medium;

/// How brittle solids lose strength close to a free face, over `reach` metres.
#[derive(Clone, Copy, Debug)]
pub struct Edges {
    pub floor: f64,
    pub reach: f64,
    /// Metres already crossed in front of this medium, and still to cross behind it.
    pub before: f64,
    pub after: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct March {
    pub depth: f64,
    pub through: bool,
    /// Mass torn off by yaw at speed, kg, and where along the path it mostly happened.
    pub shed: f64,
    pub shed_at: f64,
}

pub struct Step {
    pub depth: f64,
    pub dx: f64,
    pub energy: f64,
    pub yaw: f64,
    pub speed: f64,
}

const STOPPED: f64 = 4.0;

/// Moves `b` up to `length` metres through `med`, changing its speed, course, yaw and shape.
pub fn march(b: &mut Bullet, med: &Medium, length: f64, edges: Option<Edges>, mut each: impl FnMut(&Step)) -> March {
    let load = b.kind.load();
    let mut v = b.vel.length();
    let mut d = b.vel / v;
    let mut out = March::default();
    let mut x: f64 = 0.0;
    let mut yaw_x = b.yaw_rate / v.max(1.0);
    let k_yaw = load.overturn * med.yaw * med.density / 1050.0;
    let damp_yaw = 0.35 * m::sqrt(k_yaw);
    let m0 = b.mass;
    for _ in 0..4000 {
        let (s, c) = (m::sin(b.yaw), m::cos(b.yaw));
        let blunt = m::mix(load.nose, 1.0 + 1.3 * s * s, (s * s).max(b.deform)) + 0.35 * m::smooth(0.0, 1.0, -c) + 1.2 * b.deform;
        let soft = edges.map_or(1.0, |e| m::mix(e.floor, 1.0, m::smooth(0.0, 1.0, (x + e.before).min(length - x + e.after) / e.reach)));
        let nose_pa = soft * med.strength + med.inertia * blunt * med.density * v * v;
        let force = b.area() * nose_pa;
        let e = 0.5 * b.mass * v * v;
        let left = length - x;
        let dx = (0.05 * e / force).clamp(2e-5, 0.004).min(left);
        let e1 = e - force * dx;
        // Below walking pace the static term ends it within this step.
        if e1 <= 0.5 * b.mass * STOPPED * STOPPED {
            let last = (e / force).min(left);
            each(&Step { depth: x, dx: last, energy: e, yaw: b.yaw, speed: v });
            x += last;
            v = 0.0;
            break;
        }
        let v1 = m::sqrt(2.0 * e1 / b.mass);
        each(&Step { depth: x, dx, energy: e - e1, yaw: b.yaw, speed: v });

        // The drag deceleration keeps angular rate per second, so rate per metre grows as speed falls.
        yaw_x += (k_yaw * s - damp_yaw * yaw_x) * dx;
        yaw_x *= v / v1;
        b.yaw += yaw_x * dx;
        b.yaw_rate = yaw_x;
        b.fold_yaw();
        yaw_x = b.yaw_rate;
        // Side force pushes the way the nose leans, and far less once it travels base first.
        let bend = 1.7 * force * s * if c > 0.0 { c } else { 0.3 * c } * dx / (b.mass * v * v);
        let bend = bend.min(0.06);
        let d1 = tilt(d, b.yaw_dir, bend);
        b.yaw_dir = tilt(b.yaw_dir, -d, bend);
        d = d1;

        let over = nose_pa / load.yield_pa - 1.0;
        if over > 0.0 {
            b.flatten(over * dx * 95.0);
        }
        if b.kind == Kind::FiveFiveSix && out.shed < 0.45 * m0 {
            // Side load on a thin jacket: the cannelure gives way and the lead sprays out.
            let side = med.density * v * v * s * s;
            if side > 1.9e8 {
                let lost = (m0 * dx * 9.0).min(0.45 * m0 - out.shed);
                out.shed_at += lost * x;
                out.shed += lost;
                b.mass -= lost;
                b.flatten(1.4 * lost / m0);
                b.length = b.length.min(load.length * m::mix(0.45, 1.0, b.mass / load.mass));
            }
        }
        v = v1;
        x += dx;
        if x >= length - 1e-9 {
            out.through = true;
            break;
        }
    }
    if out.shed > 0.0 {
        out.shed_at /= out.shed;
    }
    out.depth = x;
    b.pos += d * x;
    b.spin *= m::exp(-x * 3.0);
    b.yaw_rate = yaw_x * v;
    b.vel = d * v.max(1e-9);
    out
}
