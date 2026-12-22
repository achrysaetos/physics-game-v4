//! The player's own hand in the room. It takes hold of a point and pulls, or lays a palm on one and pushes. It is as strong as it is told and
//! no quicker than an arm, so heavy things lag behind it and light ones do not leave it like bullets. Nothing else about it is special: what it
//! moves answers with weight, friction and muscles as it would to anyone's hand.
use crate::body::Tag;
use crate::joint::Hold;
use crate::math::*;
use crate::world::*;

/// Fastest a hand goes, m/s, and how hard it can speed up, m/s².
const QUICK: f64 = 5.0;
const SNAP: f64 = 90.0;
/// Nobody drags with what he lifts with: this much of its strength it has to the side.
const ASIDE: f64 = 0.4;
/// A palm gives up pushing at this speed, m/s, has this much reach, m, and lasts this long, s. Even a tap is a push of `TAP`.
const PALM: f64 = 3.2;
const REACH: f64 = 0.8;
const LAST: f64 = 1.0;
const TAP: f64 = 0.09;

#[derive(Clone, Debug)]
pub enum Hand {
    /// `hold` is a place in `World::holds`. `goal` is where the player points, `was` where the hand was a step ago.
    Pull { hold: u32, goal: V3, was: V3, strong: f64 },
    /// On the point `at` of a body, in its own axes. `done` once the player lets go; `force` is what it pushes with now, for the overlay.
    Push { body: u32, at: V3, way: V3, from: V3, strong: f64, time: f64, done: bool, force: f64 },
}

impl Hand {
    /// The body it is at.
    pub fn on(&self, w: &World) -> u32 { match self { Hand::Pull { hold, .. } => w.holds[*hold as usize].b, Hand::Push { body, .. } => *body } }
}

/// How much a hand of strength `strong` puts into this body: a cup is not gripped like a man.
fn measure(w: &World, body: u32, strong: f64) -> f64 {
    let m = match w.bodies[body as usize].tag { Tag::Segment { person, .. } => w.people[person as usize].weight / G, _ => w.bodies[body as usize].m };
    strong.min(15.0 + 60.0 * m * G)
}

/// The loose thing nearest to a point, within a finger's width. People are named by their segment instead.
pub fn nearest(w: &World, p: V3) -> Option<u32> {
    let mut best = (0.03, None);
    for c in w.colliders.iter().filter(|c| c.alive && c.body != 0) {
        let b = &w.bodies[c.body as usize];
        if !b.alive || matches!(b.tag, Tag::Segment { .. }) || (w.kin[c.body as usize].x - p).length_squared() > 9.0 { continue; }
        let d = c.shape.distance_to_point(&w.collider_pose(c), p, true);
        if d < best.0 { best = (d, Some(c.body)); }
    }
    best.1
}

fn on(w: &World, body: u32, p: V3) -> Option<u32> {
    if body == 0 { nearest(w, p) } else { w.bodies.get(body as usize).filter(|b| b.alive && b.m > 0.0).map(|_| body) }
}

/// Takes hold of the body at `p`, or of the nearest loose thing when `body` is 0. `strong` is the most it pulls with, N.
pub fn grab(w: &mut World, body: u32, p: V3, strong: f64) {
    release(w);
    let Some(body) = on(w, body, p) else { return };
    w.wake(body);
    let (k, strong) = (w.kin[body as usize], measure(w, body, strong));
    let mut t = Hold::new(0, body, p, k.rot.transpose() * (p - k.x), Q::IDENTITY);
    t.k = 12.0e3;
    t.c = 500.0;
    t.f_max = ASIDE * strong;
    // Fingers do not let it swing for ever, though they give way to every turn.
    let i = w.bodies[body as usize].inertia;
    t.ka = 0.0;
    t.ca = (i.x_axis.x + i.y_axis.y + i.z_axis.z) / 3.0 / 0.2;
    t.t_max = (0.01 * strong).min(4.0);
    w.holds.push(t);
    w.hand = Some(Hand::Pull { hold: w.holds.len() as u32 - 1, goal: p, was: p, strong });
}

/// Where the hand that has hold of something should go.
pub fn haul(w: &mut World, p: V3) { if let Some(Hand::Pull { goal, .. }) = &mut w.hand { *goal = p; } }

/// A palm against the body at `p`, pushing along `way` until the player lets go or the arm is out of reach.
pub fn push(w: &mut World, body: u32, p: V3, way: V3, strong: f64) {
    release(w);
    let (Some(body), Some(way)) = (on(w, body, p), way.try_normalize()) else { return };
    w.wake(body);
    let k = w.kin[body as usize];
    w.hand = Some(Hand::Push { body, at: k.rot.transpose() * (p - k.x), way, from: p, strong: measure(w, body, strong), time: 0.0, done: false, force: 0.0 });
}

/// Lets go. A push that has only just begun is finished first.
pub fn release(w: &mut World) {
    match &mut w.hand {
        Some(Hand::Pull { hold, .. }) => {
            let t = &mut w.holds[*hold as usize];
            t.alive = false;
            let b = t.b;
            w.hand = None;
            w.wake(b);
        }
        Some(Hand::Push { done, .. }) => *done = true,
        None => {}
    }
}

/// What it holds or pushes, at which point of the world, and with what force.
pub fn feel(w: &World) -> Option<(u32, V3, V3)> {
    Some(match w.hand.as_ref()? {
        Hand::Pull { hold, .. } => { let t = &w.holds[*hold as usize]; let k = &w.kin[t.b as usize]; (t.b, k.x + k.rot * t.lb, t.force(w.rates.h)) }
        Hand::Push { body, at, way, force, .. } => { let k = &w.kin[*body as usize]; (*body, k.x + k.rot * *at, *way * *force) }
    })
}

pub fn step(w: &mut World) {
    let h = w.rates.h;
    let Some(mut hand) = w.hand.take() else { return };
    let stays = match &mut hand {
        Hand::Pull { hold, goal, was, strong } => {
            let b = w.holds[*hold as usize].b;
            if w.holds[*hold as usize].alive && w.bodies[b as usize].alive {
                w.wake(b);
                let t = &mut w.holds[*hold as usize];
                // Where its grip held it back, the hand has not got on.
                let v = t.run + (t.la - *was) / h;
                let to = *goal - t.la;
                let far = to.length();
                let want = to * ((30.0 * far).min((1.4 * SNAP * far).sqrt()).min(QUICK) / far.max(1e-9));
                t.run = v + (want - v).clamp_length_max(SNAP * h);
                t.la += t.run * h;
                *was = t.la;
                let f = t.force(h);
                t.f_max = *strong * (ASIDE + (1.0 - ASIDE) * (f.y / f.length().max(1.0)).max(0.0));
                true
            } else { false }
        }
        Hand::Push { body, at, way, from, strong, time, done, force } => {
            let k = w.kin[*body as usize];
            let p = k.x + k.rot * *at;
            let v = w.point_vel(*body, p).dot(*way);
            // The palm takes up the slack first, and a thing that runs away from it feels less and less of it.
            *force = *strong * (*time / 0.04).min(1.0) * (1.0 - v / PALM).clamp(0.0, 1.0);
            *time += h;
            let on = w.bodies[*body as usize].alive && !(*done && *time > TAP) && *time < LAST && (p - *from).dot(*way) < REACH;
            if on { w.impulse_at(*body, p, *way * (*force * h)); }
            on
        }
    };
    if stays { w.hand = Some(hand); }
}
