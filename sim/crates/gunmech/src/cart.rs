//! One cartridge or empty case. Planar in the gun's fore-aft plane until the
//! ejector hits it, a full 3D body after that.

use crate::core::{Inputs, Loose};
use crate::events::{Hit, Hits, Key, H};
use crate::spec::Cartridge;
use glam::{DMat3, DQuat, DVec2, DVec3};

/// Plane vectors are (z forward, y up); angles are counter-clockwise, nose up.
#[inline(always)]
pub(crate) fn p2(z: f64, y: f64) -> DVec2 {
    DVec2::new(z, y)
}

#[inline(always)]
pub(crate) fn zy(v: DVec3) -> DVec2 {
    DVec2::new(v.z, v.y)
}

#[inline(always)]
pub(crate) fn at_x(x: f64, p: DVec2) -> DVec3 {
    DVec3::new(x, p.y, p.x)
}

/// Gun-axes rotation of a body pitched nose up so that its forward axis is `a`.
pub(crate) fn pitch(a: DVec2) -> DQuat {
    let c = ((1.0 + a.x) * 0.5).max(0.0).sqrt();
    let s = ((1.0 - a.x) * 0.5).max(0.0).sqrt();
    DQuat::from_xyzw(if a.y >= 0.0 { -s } else { s }, 0.0, 0.0, c)
}

pub(crate) fn turn(angle_up: f64) -> DVec2 {
    let (x, u) = (angle_up, angle_up * angle_up);
    if u > 0.1 {
        return p2(libm::cos(x), libm::sin(x));
    }
    // Parts that turn a little: the series, exact to the last digits this far out.
    let cos = 1.0 - u / 2.0 * (1.0 - u / 12.0 * (1.0 - u / 30.0 * (1.0 - u / 56.0 * (1.0 - u / 90.0 * (1.0 - u / 132.0)))));
    let sin = x * (1.0 - u / 6.0 * (1.0 - u / 20.0 * (1.0 - u / 42.0 * (1.0 - u / 72.0 * (1.0 - u / 110.0)))));
    p2(cos, sin)
}

#[inline(always)]
pub(crate) fn rotate(a: DVec2, da: f64) -> DVec2 {
    (a + a.perp() * da).normalize()
}

/// Places where a cartridge can touch the gun, each a contact of its own.
pub(crate) mod spot {
    pub const LIPS: u32 = 0;
    pub const REAR: u32 = 2;
    pub const FRONT: u32 = 3;
    pub const NEIGHBOUR: u32 = 4;
    pub const FOLLOWER: u32 = 7;
    pub const FACE: u32 = 9;
    pub const ROOF: u32 = 11;
    pub const RAIL: u32 = 12;
    pub const CLAW: u32 = 16;
    pub const EJECTOR: u32 = 17;
    /// In the port: the claw's two edges, the breech recess, the blocks round it.
    pub const EDGES: u32 = 18;
    pub const RECESS: u32 = 24;
    pub const BOLT: u32 = 64;
    pub const BARREL: u32 = 128;
    pub const THROAT: u32 = 192;
    pub const RIBS: u32 = 220;
    pub const BLOCKS: u32 = 256;
    pub const WELL: u32 = 1024;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hook {
    Free,
    Under,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Rail {
    Front,
    Under,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Flight {
    pub pos: DVec3,
    pub rot: DQuat,
    pub vel: DVec3,
    pub ang: DVec3,
    pub time: f64,
    /// How many places touched it in the last step.
    pub crowd: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cart {
    pub round: Round,
    pub m: f64,
    pub it: f64,
    pub ia: f64,
    pub com: f64,
    /// Which column of the magazine it stands in, -1 or 1.
    pub side: f64,
    pub x: f64,
    /// How far the nose points to the left, for a round on its way to the bore's line.
    pub yaw: f64,
    pub c: DVec2,
    pub a: DVec2,
    pub v: DVec2,
    pub w: f64,
    pub f: DVec2,
    pub t: f64,
    /// Side load against the magazine walls, for wall friction.
    pub lat: f64,
    pub hook: Hook,
    pub rail: Rail,
    pub fly: Option<Flight>,
    /// Tells the cartridges of a gun apart.
    pub tag: u8,
}

/// What the outside world knows about a cartridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub spent: bool,
    /// Depth of the firing pin mark in metres. Nonzero on a live round means a light strike.
    pub dent: f64,
    /// 0 cold to 1 just fired.
    pub heat: f64,
    /// Rotation about its own axis, so no two head stamps line up.
    pub roll: f64,
}

impl Round {
    pub fn live(roll: f64) -> Round {
        Round { spent: false, dent: 0.0, heat: 0.0, roll }
    }
}

impl Cart {
    pub fn new(s: &Cartridge, round: Round, side: f64, head: DVec2, a: DVec2) -> Cart {
        let mut c = Cart {
            round,
            m: 0.0,
            it: 0.0,
            ia: 0.0,
            com: 0.0,
            side,
            x: 0.0,
            yaw: 0.0,
            c: head,
            a,
            v: DVec2::ZERO,
            w: 0.0,
            f: DVec2::ZERO,
            t: 0.0,
            lat: 0.0,
            hook: Hook::Free,
            rail: Rail::Front,
            fly: None,
            tag: 0,
        };
        c.weigh(s);
        c
    }

    /// Set mass from the spent flag, keeping the head where it is.
    pub fn weigh(&mut self, s: &Cartridge) {
        let head = self.c - self.a * self.com;
        if self.round.spent {
            (self.m, self.it, self.ia, self.com) = (s.case_mass, s.it_case, s.ia_case, s.com_case);
        } else {
            let m = s.bullet_mass + s.case_mass + s.powder_mass;
            (self.m, self.it, self.ia, self.com) = (m, s.it_live, s.ia_live, s.com_live);
        }
        self.c = head + self.a * self.com;
    }

    #[inline(always)]
    pub fn head(&self) -> DVec2 {
        self.c - self.a * self.com
    }

    #[inline(always)]
    pub fn at(&self, along: f64, up: f64) -> DVec2 {
        self.c + self.a * (along - self.com) + self.a.perp() * up
    }

    pub fn len(&self, s: &Cartridge) -> f64 {
        if self.round.spent { s.case_length } else { s.length }
    }

    #[inline(always)]
    pub fn vel_at(&self, p: DVec2) -> DVec2 {
        self.v + (p - self.c).perp() * self.w
    }

    #[inline(always)]
    pub fn push(&mut self, p: DVec2, f: DVec2) {
        self.f += f;
        self.t += (p - self.c).perp_dot(f);
    }

    #[inline(always)]
    pub fn minv(&self, p: DVec2, n: DVec2) -> f64 {
        let r = (p - self.c).perp_dot(n);
        1.0 / self.m + r * r / self.it
    }

    /// Contact against something with velocity `vo` and inverse mass `wo` along `n`,
    /// which points at the cartridge. Returns the force on the cartridge.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn contact(&mut self, hits: &mut Hits, spot: u32, hit: Hit, p: DVec2, n: DVec2, pen: f64, vo: DVec2, wo: f64, mu: f64) -> DVec2 {
        if pen <= 0.0 { DVec2::ZERO } else { self.bears(hits, spot, hit, p, n, pen, vo, wo, mu) }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn bears(&mut self, hits: &mut Hits, spot: u32, hit: Hit, p: DVec2, n: DVec2, pen: f64, vo: DVec2, wo: f64, mu: f64) -> DVec2 {
        let v = self.vel_at(p) - vo;
        let meff = 1.0 / (self.minv(p, n) + wo);
        let t = n.perp();
        let fn_ = hits.press_shared(self.key(spot), hit, pen, -v.dot(n), v.dot(t), meff, at_x(self.x, p));
        let mt = 1.0 / (self.minv(p, t) + wo);
        let f = n * fn_ - t * slip(v.dot(t), mu * fn_, mt);
        self.push(p, f);
        f
    }

    #[inline(always)]
    pub fn key(&self, spot: u32) -> Key {
        (self.tag as u32) << 12 | spot
    }

    pub fn integrate(&mut self) {
        self.c += self.v * H;
        self.a = rotate(self.a, self.w * H);
        self.f = DVec2::ZERO;
        self.t = 0.0;
        self.lat = 0.0;
    }

    pub fn pose(&self) -> (DVec3, DQuat) {
        let roll = DQuat::from_rotation_z(self.round.roll);
        match &self.fly {
            Some(f) => (f.pos - f.rot * DVec3::new(0.0, 0.0, self.com), f.rot * roll),
            None => (at_x(self.x - self.yaw * self.com, self.head()), DQuat::from_rotation_y(self.yaw) * pitch(self.a) * roll),
        }
    }

    /// Hand a flying cartridge over to the world outside.
    pub fn leave(&self, inp: &Inputs) -> Loose<Round> {
        let f = self.fly.unwrap();
        let (pos, rot) = self.pose();
        Loose { what: self.round, pos, rot, vel: inp.lin + inp.ang.cross(f.pos) + f.vel, ang: inp.ang + f.ang }
    }

    /// Too far from the way up the ramp for the walls that guide a round there.
    pub fn strays(&self, lowest: f64) -> bool {
        self.fly.is_none() && (self.a.x < 0.77 || self.head().y.min(self.at(0.02, 0.0).y) < lowest)
    }

    pub fn take_off(&mut self) {
        self.fly = Some(Flight {
            pos: at_x(self.x, self.c),
            rot: DQuat::from_rotation_y(self.yaw) * pitch(self.a),
            vel: at_x(0.0, self.v),
            ang: DVec3::new(-self.w, 0.0, 0.0),
            time: 0.0,
            crowd: 0.0,
        });
    }
}

/// Coulomb friction, viscous below a crawl. Eight of them on one body still do not overshoot.
#[inline(always)]
pub(crate) fn slip(v: f64, limit: f64, meff: f64) -> f64 {
    let c = (limit / 0.01).min(0.22 * meff / H);
    (c * v).clamp(-limit, limit)
}

impl Flight {
    pub fn inv_inertia(&self, it: f64, ia: f64) -> DMat3 {
        let r = DMat3::from_quat(self.rot);
        r * DMat3::from_diagonal(DVec3::new(1.0 / it, 1.0 / it, 1.0 / ia)) * r.transpose()
    }
}

/// Outer radius at distance `t` from the head.
#[inline]
pub(crate) fn radius(s: &Cartridge, spent: bool, t: f64) -> f64 {
    if t <= s.case_length {
        if t > s.rim_t && t < s.groove_z {
            s.groove_r
        } else if t <= s.shoulder_z {
            s.body_r + (s.shoulder_r - s.body_r) * (t / s.shoulder_z)
        } else if t < s.neck_z {
            s.shoulder_r + (s.mouth_r - s.shoulder_r) * (t - s.shoulder_z) / (s.neck_z - s.shoulder_z)
        } else {
            s.mouth_r
        }
    } else if spent {
        0.0
    } else {
        let u = ((t - s.case_length - 0.0015) / (s.length - s.case_length - 0.0015)).clamp(0.0, 1.0);
        s.bullet_r * (1.0 - u * u * u).max(0.0).sqrt()
    }
}
