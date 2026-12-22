//! A stand that shoulders a pump gun, squeezes its trigger, works its fore-end and fills its tube, all by forces no
//! greater than an arm's. For measuring, filming and hearing a gun that no hands in the world can work yet.
use super::*;
use crate::joint::Hold;
use gunmech::rig::{Stroke, Thumb};
use gunmech::ShotgunSpec;

/// Hand and the part of the forearm that goes with it, kg.
const HAND: f64 = 1.3;
/// How fast a shell is brought up to the loading port, m/s, and from how far below, m.
const RISE: f64 = 0.2;
const BELOW: f64 = 0.05;

/// The arm at the fore-end. Without a stroke to make it holds it forward.
#[derive(Clone)]
struct Arm { stroke: Option<Stroke>, most: f64, since: u64, z: f64, v: f64 }

#[derive(Clone, Copy)]
enum Shell {
    /// Held below the port: its place in `World::rounds`, the hold on it, and how the body lies against the shell's axes.
    Rising { round: usize, hold: usize, turn: Q, since: u64 },
    Inside,
}

#[derive(Clone)]
pub struct Stand {
    pub gun: usize,
    until: u64,
    since: u64,
    arm: Option<Arm>,
    shell: Option<Shell>,
    thumb: Thumb,
}

impl Stand {
    /// Takes the gun where it is: a shoulder and a firing hand of 4 kg, the flesh between them and the gun, and a body
    /// behind them.
    pub fn new(w: &mut World, gun: usize) -> Self {
        let b = w.guns[gun].body;
        let at = w.guns[gun].pose(w);
        let grip = v3(0.0, -0.05, -0.24);
        let hand = w.add_body(4.0, V3::ZERO, M3::from_diagonal(V3::splat(0.05)), at.transform_point(grip), at.rotation, Tag::Static);
        let mut hold = |a, b, la, lb, q, k, c, ca| {
            let mut t = Hold::new(a, b, la, lb, q);
            (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (k, c, 420.0, ca, 3000.0, 150.0);
            w.holds.push(t);
        };
        hold(hand, b, V3::ZERO, grip - w.bodies[b as usize].com, Q::IDENTITY, 4.5e4, 320.0, 9.0);
        hold(0, hand, at.transform_point(grip), V3::ZERO, at.rotation, 5000.0, 240.0, 12.0);
        Stand { gun, until: 0, since: 0, arm: None, shell: None, thumb: Thumb::new(Arc::new(ShotgunSpec::new()), 0.25, 60.0) }
    }

    /// Squeeze the trigger with a hand on the fore-end, and let go of the trigger after this many seconds.
    pub fn squeeze(&mut self, w: &World, seconds: f64) {
        if self.arm.is_none() { self.take(w, None, 120.0); }
        self.since = w.tick;
        self.until = w.tick + (seconds / w.rates.h) as u64;
    }

    /// One stroke of the fore-end by an arm that pulls and pushes with `most` newtons at most.
    pub fn pump(&mut self, w: &World, stroke: Stroke, most: f64) { self.take(w, Some(stroke), most); }

    fn take(&mut self, w: &World, stroke: Option<Stroke>, most: f64) {
        let (z, v) = self.arm.as_ref().map_or(w.guns[self.gun].mech.worked(), |a| (a.z, a.v));
        self.arm = Some(Arm { stroke, most, since: w.tick, z, v });
    }

    /// One shell into the loading port. A hand brings it up from below, a little to the side and askew.
    pub fn feed(&mut self, w: &mut World) {
        if self.shell.is_some() { return; }
        let (x, q) = self.held(w, 0.0);
        let round = add_loose(w, self.gun, gunmech::Round::live(0.2), x, q);
        let b = w.rounds[round].body;
        let mut t = Hold::new(0, b, V3::ZERO, V3::ZERO, Q::IDENTITY);
        (t.k, t.c, t.ka, t.ca, t.f_max, t.t_max) = (4.0e3, 14.0, 1.5, 0.008, 30.0, 0.3);
        w.holds.push(t);
        self.shell = Some(Shell::Rising { round, hold: w.holds.len() - 1, turn: w.kin[b as usize].q.conjugate() * q, since: w.tick });
    }

    /// Whether the last shell asked for is up the tube, or lost.
    pub fn fed(&self) -> bool { self.shell.is_none() }

    /// Takes the hand off the fore-end and off a shell in the port.
    pub fn let_go(&mut self) { (self.arm, self.shell) = (None, None); }

    /// Head and rotation of the shell in the hand, `t` seconds after it was brought.
    fn held(&self, w: &World, t: f64) -> (V3, Q) {
        let ((head, rot), at) = (self.thumb.start(), w.guns[self.gun].pose(w));
        (at.transform_point(head + v3(0.0015, RISE * t - BELOW, 0.0)), at.rotation * rot * qexp(v3(0.01, 0.03, 0.4)))
    }

    fn step(&mut self, w: &mut World) {
        let (h, now) = (w.rates.h, w.tick);
        let after = |since: u64| (now - since) as f64 * h;
        let mech = &w.guns[self.gun].mech;
        let mut touch = Touch::default();
        if now < self.until {
            let (tr, (pad, v)) = (mech.trigger(), mech.trigger_pad());
            let gone = tr.pivot.z + tr.pad_r * sin(tr.pad_phase) - pad.z;
            touch.finger = (9.0e3 * (0.12 * after(self.since) - gone) + 9.0 * v.z).clamp(0.0, 90.0);
        }
        if let Some(a) = &mut self.arm {
            let (t, (z, v)) = (after(a.since), mech.worked());
            // The palm gives a little before the fore-end follows.
            let pull = (a.z - z) * 4.0e4 + (a.v - v) * 120.0;
            let arm = (3000.0 * (a.stroke.as_ref().map_or(0.0, |s| s.want(t).min(0.002)) - a.z) - 45.0 * a.v).clamp(-a.most, a.most);
            a.v += (arm - pull) / HAND * h;
            a.z += a.v * h;
            touch.slide = Some((V3::Z * pull, V3::Z * (z + 0.205) - V3::Y * 0.0312));
            if a.stroke.as_ref().is_some_and(|s| t > s.seconds() + 0.1) { a.stroke = None; }
        }
        match self.shell {
            Some(Shell::Inside) => match mech.round_in_port() {
                Some(c) => (touch.magazine, touch.tilt) = self.thumb.push(&c),
                None => self.shell = None,
            },
            Some(Shell::Rising { round, hold, turn, since }) => {
                let (x, q) = self.held(w, after(since));
                (w.holds[hold].la, w.holds[hold].q_ab) = (x + q * V3::Z * w.guns[self.gun].mech.cartridge().com_live, (q * turn.conjugate()).normalize());
                let mut guns = std::mem::take(&mut w.guns);
                let took = guns[self.gun].guide_round(w, round);
                w.guns = guns;
                if took { self.shell = Some(Shell::Inside); } else if after(since) > 0.5 { w.holds[hold].alive = false; self.shell = None; }
            }
            None => {}
        }
        w.guns[self.gun].touch = touch;
    }
}

pub(crate) fn step(w: &mut World) {
    let mut stands = std::mem::take(&mut w.stands);
    for s in &mut stands { s.step(w); }
    w.stands = stands;
}
