//! The frame of a dropped gun changes its speed within one step. Whatever is inside must take it.
use glam::DVec3;
use gunmech::rig::Thumb;
use gunmech::*;
use std::sync::Arc;

const G: DVec3 = DVec3::new(0.0, -9.81, 0.0);

struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn vec(&mut self, most: f64) -> DVec3 {
        loop {
            let v = DVec3::new(self.unit(), self.unit(), self.unit()) * 2.0 - 1.0;
            let l = v.length();
            if l > 0.05 && l <= 1.0 {
                return v / l * most * self.unit();
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Action closed on a round, magazine in.
    Closed,
    /// Held open by its catch, magazine in.
    Open,
    /// The action is on its way home with the next round.
    Feeding,
    /// Magazine out, a round in the chamber.
    Bare,
    /// A shell half way in through the loading port.
    Loading,
}

/// Rounds a full gun holds in its magazine.
const MOST: [usize; 3] = [16, 30, 6];

struct Case {
    gun: AnyGun,
    lin: DVec3,
    ang: DVec3,
}

impl Case {
    fn step(&mut self, touch: &Inputs) -> Output {
        self.gun.step(&Inputs { lin: self.lin, ang: self.ang, ..*touch })
    }
    fn rest(&mut self, ms: f64) {
        for _ in 0..(ms * 6.0) as usize {
            self.step(&Inputs::at_rest(G));
        }
    }
}

/// A gun of a kind in a state, with `n` rounds in the magazine.
fn set(kind: usize, state: State, n: usize, seed: u64, dice: &mut Dice) -> Case {
    let mut c = Case { gun: AnyGun::loaded(kind, n, seed), lin: DVec3::ZERO, ang: DVec3::ZERO };
    c.rest(40.0);
    match state {
        State::Closed => {}
        State::Loading => {
            let thumb = Thumb::new(Arc::new(ShotgunSpec::new()), 0.25, 60.0);
            let (at, rot) = thumb.start();
            assert!(c.gun.offer_round(Round::live(-1.0), at, rot, DVec3::Z * 0.2));
            for _ in 0..(300.0 * dice.unit() * 6.0) as usize {
                let (magazine, tilt) = c.gun.round_in_port().map_or((DVec3::ZERO, 0.0), |r| thumb.push(&r));
                c.step(&Inputs { magazine, tilt, ..Inputs::at_rest(G) });
            }
        }
        State::Open | State::Feeding if kind == 2 => {
            // Back with the release pressed. Nothing but friction holds it there.
            let pull = Inputs { slide: Some((DVec3::Z * -90.0, DVec3::new(0.0, -0.031, 0.2))), slide_stop: 25.0, ..Inputs::at_rest(G) };
            for _ in 0..(200.0 * 6.0) as usize {
                c.step(&pull);
            }
            assert!(c.gun.worked().0 < -0.09, "it is not open");
            if state == State::Feeding {
                let push = Inputs { slide: Some((DVec3::Z * 60.0, DVec3::new(0.0, -0.031, 0.1))), ..Inputs::at_rest(G) };
                for _ in 0..(90.0 * dice.unit() * 6.0) as usize {
                    c.step(&push);
                }
            }
        }
        State::Bare => {
            let mut touch = Inputs { mag_catch: 60.0, ..Inputs::at_rest(G) };
            for i in 0..4000 {
                touch.mag_catch = if i < 600 { 60.0 } else { 0.0 };
                c.step(&touch);
            }
            assert!(!c.gun.has_magazine(), "{kind} keeps its magazine");
        }
        State::Open | State::Feeding => {
            // Pull it back with the catch pressed up, let go, and take the catch off to feed.
            let pull = Inputs { slide: Some((DVec3::new(0.0, 0.0, -160.0), DVec3::new(0.0, 0.01, -0.15))), slide_stop: -12.0, ..Inputs::at_rest(G) };
            for _ in 0..1500 {
                c.step(&pull);
            }
            let hold = Inputs { slide: None, ..pull };
            for _ in 0..1200 {
                c.step(&hold);
            }
            c.rest(60.0);
            assert!(c.gun.locked_open(), "{kind} is not open");
            if state == State::Feeding {
                let go = Inputs { slide_stop: 60.0, ..Inputs::at_rest(G) };
                let ms = 2.0 + 28.0 * dice.unit();
                for _ in 0..(ms * 6.0) as usize {
                    c.step(&go);
                }
            }
        }
    }
    c
}

/// A light part struck by a heavy one leaves with up to twice its speed, and no more.
///
/// Two kicks a few steps apart, like a corner that lands and then the rest of it. Returns the fastest
/// a cartridge and a sliding part went, as a share of what the kicks can give.
fn kick(case: &mut Case, dice: &mut Dice, free: f64) -> Result<(f64, f64), String> {
    let had = case.gun.cartridges().len();
    // The plunger in the carbine's bolt throws a round by itself.
    let slack = [1.0, 3.5, 2.0][case.gun.kind()];
    let spots: Vec<DVec3> = case.gun.cartridges().iter().map(|c| c.1).collect();
    let reach = spots.iter().map(|p| p.length()).fold(0.12, f64::max);
    let mut gone = 0;
    let mut given = free;
    let mut worst = (0.0f64, 0.0f64);
    let turning = [Part::Hammer, Part::Sear, Part::Trigger, Part::SlideStop, Part::Decocker, Part::Strut, Part::TriggerBar, Part::Disconnector, Part::Magazine, Part::MagSpring, Part::Follower, Part::Lifter, Part::LifterDog, Part::ActionLock];
    let second = 1 + (30.0 * dice.unit()) as usize;
    let mut before = snap(&case.gun);
    for i in 0..600 {
        if i == 0 || i == second {
            let (dv, dw) = (dice.vec(4.0), dice.vec(60.0));
            // The second one ends the turning, or a held spin would go on doing work.
            let dw = if i == 0 { dw } else { -case.ang };
            case.lin += dv;
            case.ang += dw;
            given += dv.length() + dw.length() * reach;
        }
        let out = case.step(&Inputs::at_rest(G));
        if !(out.force.is_finite() && out.torque.is_finite()) {
            return Err(format!("step {i}: force {:?}", out.force));
        }
        gone += out.rounds.len() + out.magazine.as_ref().map_or(0, |m| m.what.count());
        let now = snap(&case.gun);
        if now.0.iter().any(|p| !p.1.is_finite()) {
            return Err(format!("step {i}: a round is nowhere"));
        }
        if now.0.len() + gone != had {
            return Err(format!("step {i}: {} rounds in the gun and {gone} out of {had}", now.0.len()));
        }
        for (name, a) in &now.0 {
            // No two rounds are rolled alike.
            let Some((_, b)) = before.0.iter().find(|b| b.0 == *name) else { continue };
            let v = (*a - *b).length() / DT;
            worst.0 = worst.0.max(v / given);
            if v > 2.0 * given + slack {
                return Err(format!("step {i}: a round at {v:.1} m/s from {given:.1} m/s, y {:.1} z {:.1} mm", a.y * 1e3, a.z * 1e3));
            }
        }
        for ((p, a), (_, b)) in now.1.iter().zip(&before.1) {
            if let (Some(a), Some(b), false) = (a, b, turning.contains(p)) {
                let v = (*a - *b).length() / DT;
                worst.1 = worst.1.max(v / given);
                if !v.is_finite() || v > 2.0 * given + 3.0 {
                    return Err(format!("step {i}: {} at {v:.1} m/s from {given:.1} m/s", p.name()));
                }
            }
        }
        before = now;
    }
    Ok(worst)
}

type Snap = (Vec<(f64, DVec3)>, Vec<(Part, Option<DVec3>)>);

fn snap(g: &AnyGun) -> Snap {
    (g.cartridges().iter().map(|c| (c.0.roll, c.1)).collect(), g.parts().iter().map(|&p| (p, g.part_pose(p).map(|x| x.0))).collect())
}

/// Both ends of every round below the lips are inside the tube, which a full magazine shows.
fn in_tube(kind: usize, g: &AnyGun) -> Result<(), String> {
    if kind == 2 {
        return in_shotgun(g);
    }
    let full = AnyGun::loaded(kind, 99, 1).cartridges();
    let long = DVec3::Z * g.cartridge().length;
    let line: Vec<(DVec3, DVec3)> = full.iter().filter(|c| c.1.y < -0.004).map(|c| (c.1, c.1 + c.2 * long)).collect();
    let top = line.iter().map(|p| p.0.y).fold(f64::MIN, f64::max);
    let Some((sunk, ..)) = g.magazine_travel() else { return Ok(()) };
    let sunk = g.well().unwrap().axis * sunk;
    for (_, p, q) in g.cartridges() {
        for e in [p - sunk, p + q * long - sunk] {
            if e.y > top - 0.006 || e.x.abs() > 0.0105 {
                continue;
            }
            let at = line.iter().min_by(|a, b| (a.0.y - e.y).abs().total_cmp(&(b.0.y - e.y).abs())).unwrap();
            let off = (at.0.z - e.z).max(e.z - at.1.z);
            if off > 0.004 {
                return Err(format!("a round at y {:.1} z {:.1} mm reaches out of the tube by {:.1} mm", p.y * 1e3, p.z * 1e3, off * 1e3));
            }
        }
    }
    Ok(())
}

/// A shell ahead of the receiver is in line with the tube or with the chamber.
fn in_shotgun(g: &AnyGun) -> Result<(), String> {
    for (r, p, q) in g.cartridges() {
        let nose = p + q * DVec3::Z * if r.spent { 0.0695 } else { 0.058 };
        for e in [p, nose] {
            if e.z > 0.004 && e.x.hypot(e.y).min(e.x.hypot(e.y + 0.0312)) > 0.0035 {
                return Err(format!("a shell at y {:.1} z {:.1} mm stands in the steel", e.y * 1e3, e.z * 1e3));
            }
        }
    }
    Ok(())
}

fn batter(kind: usize, state: State, times: u64) {
    let most = MOST[kind];
    let mut bad = Vec::new();
    let mut top = (0.0f64, 0.0f64);
    for seed in seeds(times) {
        let mut dice = Dice(seed * 7919 + kind as u64 * 131 + state as u64 * 17);
        let n = match seed % 4 {
            0 => most,
            1 => most - 1,
            2 => 1 + (dice.unit() * 3.0) as usize,
            _ => (dice.unit() * most as f64) as usize,
        };
        let n = if matches!(state, State::Closed | State::Bare | State::Loading) { n } else { n.max(1) };
        let mut case = set(kind, state, n, seed, &mut dice);
        // A blow can take the action off its catch, and then its spring drives it.
        let free = if matches!(state, State::Feeding | State::Open) { 5.0 } else { 0.8 };
        let r = kick(&mut case, &mut dice, free).and_then(|w| {
            top = (top.0.max(w.0), top.1.max(w.1));
            in_tube(kind, &case.gun)
        });
        if let Err(e) = r {
            bad.push(format!("seed {seed}, {n} rounds: {e}"));
        }
    }
    println!("kind {kind} {state:?}: rounds {:.2}, parts {:.2} of the kick, {} bad of {times}", top.0, top.1, bad.len());
    assert!(bad.is_empty(), "kind {kind} {state:?}: {} of {times}\n{}", bad.len(), bad[..bad.len().min(12)].join("\n"));
}

/// Trigger held, catches brushed and blow after blow, in every state. Shots give their own energy, so this only
/// asks for numbers, whole counts, speeds a gun can give, and rounds that keep to their tube.
fn maul(kind: usize, times: u64) {
    let most = MOST[kind];
    let mut bad = Vec::new();
    for seed in seeds(times) {
        let mut dice = Dice(seed * 6007 + kind as u64);
        let state = [State::Closed, State::Open, State::Feeding, if kind == 2 { State::Loading } else { State::Bare }][seed as usize % 4];
        let n = (dice.unit() * (most as f64 + 0.99)) as usize;
        let mut case = set(kind, state, if matches!(state, State::Open | State::Feeding) { n.max(1) } else { n }, seed, &mut dice);
        let had = case.gun.cartridges().len();
        let mut gone = 0;
        let mut before = snap(&case.gun);
        let mut touch = Inputs::at_rest(G);
        for i in 0..1500 {
            if i % 97 == 0 {
                case.lin = dice.vec(4.0);
                case.ang = dice.vec(60.0);
                touch.finger = if dice.unit() < 0.7 { 60.0 * dice.unit() } else { 0.0 };
                touch.slide_stop = if dice.unit() < 0.2 { 80.0 * (dice.unit() - 0.5) } else { 0.0 };
                touch.mag_catch = if dice.unit() < 0.05 { 40.0 } else { 0.0 };
            }
            let out = case.step(&touch);
            gone += out.rounds.len() + out.magazine.as_ref().map_or(0, |m| m.what.count());
            let now = snap(&case.gun);
            let whole = out.force.is_finite() && out.torque.is_finite() && now.0.iter().all(|p| p.1.is_finite());
            let fast = now.0.iter().filter_map(|(k, a)| Some((*a - before.0.iter().find(|b| b.0 == *k)?.1).length() / DT)).fold(0.0, f64::max);
            before = now;
            let fault = if !whole {
                Some("numbers broke".into())
            } else if before.0.len() + gone != had {
                Some(format!("{} rounds in the gun and {gone} out of {had}", before.0.len()))
            } else if fast > 45.0 {
                Some(format!("a round at {fast:.0} m/s"))
            } else {
                None
            };
            if let Some(f) = fault {
                bad.push(format!("seed {seed} {state:?} step {i}: {f}"));
                break;
            }
        }
        if let Err(e) = in_tube(kind, &case.gun) {
            bad.push(format!("seed {seed} {state:?}: {e}"));
        }
    }
    assert!(bad.is_empty(), "kind {kind}: {} of {times}\n{}", bad.len(), bad[..bad.len().min(12)].join("\n"));
}

#[test]
fn pistol_mauled() {
    maul(0, times(160));
}

#[test]
fn carbine_mauled() {
    maul(1, times(160));
}

#[test]
fn shotgun_mauled() {
    maul(2, times(160));
}

/// The cases to run, or the one in SEED.
fn seeds(times: u64) -> std::ops::RangeInclusive<u64> {
    let one: Option<u64> = std::env::var("SEED").ok().and_then(|s| s.parse().ok());
    one.unwrap_or(1)..=one.unwrap_or(times)
}

/// How many cases to run. KICKS=20 runs twenty times as many.
fn times(n: u64) -> u64 {
    n * std::env::var("KICKS").ok().and_then(|k| k.parse::<u64>().ok()).unwrap_or(1)
}

macro_rules! kicks {
    ($($name:ident: $kind:literal $state:ident $n:literal;)*) => { $(#[test] fn $name() { batter($kind, State::$state, times($n)); })* };
}

kicks! {
    pistol_closed: 0 Closed 300;
    pistol_open: 0 Open 200;
    pistol_feeding: 0 Feeding 300;
    pistol_without_magazine: 0 Bare 100;
    carbine_closed: 1 Closed 300;
    carbine_open: 1 Open 200;
    carbine_feeding: 1 Feeding 300;
    carbine_without_magazine: 1 Bare 100;
    shotgun_closed: 2 Closed 300;
    shotgun_open: 2 Open 200;
    shotgun_feeding: 2 Feeding 300;
    shotgun_loading: 2 Loading 200;
}
