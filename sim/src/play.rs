//! A running game: the world, everything that was put into it, and the last ten seconds to go back to.
//! Rewinding restores a saved world and plays the same input again, so what comes back is what happened.
use crate::hand;
use crate::gun::{self, gunmech::rig::Stroke, stand::Stand};
use crate::math::*;
use crate::person;
use crate::view::{self, Views};
use crate::world::*;
use std::collections::VecDeque;

/// Seconds between saved worlds, and how many are kept.
const KEY: f64 = 0.1;
const KEYS: usize = 103;
/// Worlds saved between two of those while time is wound a little at a time, and how many stay.
const PER_KEY: u64 = 6;
const NEAR: usize = 12;

/// One thing the player, or a script in the player's place, does at one tick.
#[derive(Clone, Copy, Debug)]
pub struct Input { pub kind: u32, pub a: [f64; 8] }

pub mod input {
    /// person, ground velocity x and z, heading, crouch.
    pub const WALK: u32 = 1;
    /// person, point, how far the gun is raised, 0 to 1.
    pub const AIM: u32 = 2;
    /// person, 0 to 1.
    pub const TRIGGER: u32 = 3;
    /// person. Reload, or clear the gun if it has rounds and will not shoot.
    pub const RELOAD: u32 = 4;
    /// person. With empty hands, takes up the nearest gun instead.
    pub const DROP: u32 = 5;
    /// person, body of a gun, or 0 for the nearest.
    pub const FETCH: u32 = 10;
    /// person, 1 to help him keep his balance a little, 0 to leave him to himself.
    pub const STEADY: u32 = 11;
    /// body, or 0 for the loose thing at the point; point; strength in newtons.
    pub const GRAB: u32 = 6;
    /// point to pull it to.
    pub const HAUL: u32 = 7;
    /// Lets go of what was grabbed or pushed.
    pub const RELEASE: u32 = 8;
    /// body, or 0 for the loose thing at the point; point; way to push in the plane of the floor, x and z; strength in newtons.
    pub const PUSH: u32 = 12;
    /// body, point, impulse: a blow without a hand, for tests and films.
    pub const SHOVE: u32 = 9;
    /// stand, seconds the finger stays.
    pub const SQUEEZE: u32 = 13;
    /// stand, seconds back, at the end and forward, how far back in metres, and the strength of the arm in newtons.
    pub const PUMP: u32 = 14;
    /// stand. One shell up the tube.
    pub const FEED: u32 = 15;
    /// how many, and two corners. Spent pistol cases let go over a stretch of floor.
    pub const CASES: u32 = 16;
}

pub struct Play {
    pub world: World,
    log: Vec<(u64, Input)>,
    keys: VecDeque<World>,
    near: VecDeque<World>,
    /// Newest tick reached. The world is behind it while looking back.
    head: u64,
    next: usize,
    views: Views,
    seen: u64,
    blob: Vec<f32>,
}

impl Play {
    pub fn new(world: World) -> Self {
        let head = world.tick;
        let mut p = Play { world, log: vec![], keys: VecDeque::new(), near: VecDeque::new(), head, next: 0, views: Views::default(), seen: head, blob: vec![] };
        p.keys.push_back(p.world.clone());
        p
    }

    fn every(&self) -> u64 { (KEY / self.world.rates.h).round() as u64 }

    /// New input while looking back starts a new future from there.
    pub fn input(&mut self, i: Input) {
        let t = self.world.tick;
        if t < self.head {
            self.log.truncate(self.next);
            self.keys.retain(|k| k.tick <= t);
            self.near.retain(|k| k.tick <= t);
            self.head = t;
        }
        self.log.push((t, i));
    }

    pub fn run(&mut self, ticks: u64) {
        let every = self.every();
        for _ in 0..ticks {
            while self.next < self.log.len() && self.log[self.next].0 <= self.world.tick {
                let i = self.log[self.next].1;
                self.next += 1;
                apply(&mut self.world, i);
            }
            self.world.step();
            if self.world.tick > self.head {
                self.head = self.world.tick;
                if self.world.tick % every == 0 {
                    self.keys.push_back(still(&mut self.world));
                    if self.keys.len() > KEYS { self.keys.pop_front(); }
                }
            }
        }
    }

    pub fn oldest(&self) -> u64 { self.keys.front().map_or(self.head, |k| k.tick) }

    /// Go to any tick between the oldest saved world and the newest one reached.
    pub fn seek(&mut self, tick: u64) { self.toward(tick, u64::MAX); }

    /// At most `most` steps of the way to a tick. True once there.
    pub fn toward(&mut self, tick: u64, most: u64) -> bool {
        let tick = tick.clamp(self.oldest(), self.head);
        let near = self.every() / PER_KEY;
        let saved = self.keys.iter().chain(&self.near).filter(|k| k.tick <= tick).max_by_key(|k| k.tick);
        if let Some(k) = saved.filter(|k| tick < self.world.tick || k.tick > self.world.tick) {
            self.world = k.clone();
            let t = self.world.tick;
            self.next = self.log.partition_point(|l| l.0 < t);
        }
        for _ in 0..most.min(tick - self.world.tick) {
            self.run(1);
            let t = self.world.tick;
            if t % near != 0 || t % self.every() == 0 || self.near.iter().any(|k| k.tick == t) { continue; }
            self.near.push_back(still(&mut self.world));
            if self.near.len() > NEAR { self.near.pop_front(); }
        }
        self.world.events.clear();
        self.world.gas.glow.clear();
        self.seen = self.world.tick;
        self.world.tick == tick
    }
}

/// A copy to go back to. What flashed and sounded on the way there has been shown.
fn still(w: &mut World) -> World {
    let (events, glow) = (std::mem::take(&mut w.events), std::mem::take(&mut w.gas.glow));
    let k = w.clone();
    (w.events, w.gas.glow) = (events, glow);
    k
}

fn apply(w: &mut World, i: Input) {
    let a = i.a;
    let p = v3(a[1], a[2], a[3]);
    match i.kind {
        input::WALK => {
            let n = a[0] as usize;
            if n >= w.people.len() { return; }
            let c = w.people[n].com(w).0;
            let q = &mut w.people[n];
            let moving = |v: [f64; 2]| v[0].abs() + v[1].abs() > 0.05;
            let v = [a[1], a[2]];
            if moving(q.cmd.vel) && !moving(v) { q.cmd.anchor = [c.x, c.z]; }
            q.cmd = person::Command { vel: v, heading: a[3], crouch: a[4], anchor: q.cmd.anchor, thrown: false };
        }
        input::AIM | input::TRIGGER => {
            let Some(s) = w.people.get_mut(a[0] as usize).and_then(|p| p.shooter.as_mut()) else { return };
            if i.kind == input::AIM { s.order.target = p; s.order.raise = a[4]; } else if a[1] > 0.5 { s.order.trigger = true; s.finger.tap = false; } else { s.finger.tap = s.order.trigger; }
        }
        input::RELOAD | input::DROP | input::FETCH => {
            let Some(mut s) = w.people.get_mut(a[0] as usize).and_then(|p| p.shooter.take()) else { return };
            use person::shooter::Act;
            s.ask(&w.people[a[0] as usize], w, match i.kind { input::RELOAD => Act::Ready, input::DROP if s.gun.is_some() => Act::Drop, input::DROP => Act::Fetch(0), _ => Act::Fetch(a[1] as u32) });
            w.people[a[0] as usize].shooter = Some(s);
        }
        input::STEADY => if let Some(q) = w.people.get_mut(a[0] as usize) { q.steady = (a[1] > 0.5).then(Default::default); },
        input::GRAB => hand::grab(w, a[0] as u32, p, a[4]),
        input::HAUL => hand::haul(w, v3(a[0], a[1], a[2])),
        input::PUSH => hand::push(w, a[0] as u32, p, v3(a[4], 0.0, a[5]), a[6]),
        input::RELEASE => hand::release(w),
        100..=102 => {
            let (kind, speed, gas) = [(failure::Kind::Nine, 360.0, 0.35e-3), (failure::Kind::FiveFiveSix, 900.0, 1.65e-3), (failure::Kind::Buck, 400.0, 1.9e-3)][i.kind as usize - 100];
            let dir = v3(a[4], a[5], a[6]).normalize();
            w.fire(&crate::damage::Muzzle { kind, gun: i.kind - 100, dt: 0.0, pos: p, dir, vel: dir * speed, gas_mass: gas, gas_pressure: 35e6, gas_temperature: 1400.0 });
        }
        input::SQUEEZE | input::PUMP | input::FEED => {
            let mut stands = std::mem::take(&mut w.stands);
            if let Some(s) = stands.get_mut(a[0] as usize) {
                match i.kind {
                    input::SQUEEZE => s.squeeze(w, a[1]),
                    input::PUMP => s.pump(w, Stroke { start: 0.0, back: a[1], dwell: a[2], forward: a[3], depth: a[4] }, a[5]),
                    _ => s.feed(w),
                }
            }
            w.stands = stands;
        }
        input::CASES => gun::scatter(w, 0, a[0] as usize, p, v3(a[4], a[5], a[6])),
        input::SHOVE => w.impulse_at(a[0] as u32, p, v3(a[4], a[5], a[6])),
        _ => {}
    }
}

/// Put a loaded gun in someone's hands, 0 pistol, 1 carbine or 2 shotgun, and two full magazines or six shells on their belt. For a world not yet shown, before `play_new`.
#[no_mangle]
pub unsafe extern "C" fn sim_arm(host: *mut crate::ffi::Host, person: u32, rounds: u32, kind: u32) { arm(&mut (*host).world, person as usize, rounds as usize, kind as usize); }

/// Puts a loaded gun in someone's hands and two spare magazines in their pouch, or loose shells where it takes no magazine.
pub fn arm(w: &mut World, person: usize, rounds: usize, kind: usize) {
    use crate::gun::{self, gunmech::{AnyGun, AnyMagazine, Mechanism}};
    let seed = w.guns.len() as u64 + 1;
    let mech = AnyGun::loaded(kind, rounds, seed);
    let k = w.people[person].seg[person::CHEST];
    let at = w.origin(k) + w.kin[k as usize].q * V3::Z * 0.5;
    let g = gun::add(w, mech, at, w.kin[k as usize].q);
    let ahead = at + w.kin[k as usize].q * v3(0.0, -0.3, 6.0);
    let full = w.guns[g].mech.well().map(|m| m.capacity as usize);
    let spares = full.map_or(vec![], |full| [1, 2].map(|n| { gun::add_magazine(w, AnyMagazine::loaded(kind, full, seed * 100 + n), at, Q::IDENTITY); w.mags.len() - 1 }).to_vec());
    person::shooter::arm(w, person, g, &spares, person::shooter::Order::at(ahead, 0.0));
}

/// Put a loaded pump gun on a stand, its bore at this point, `yaw` as for people and `rise` upward from there.
#[no_mangle]
pub unsafe extern "C" fn sim_stand(host: *mut crate::ffi::Host, rounds: u32, x: f64, y: f64, z: f64, yaw: f64, rise: f64) {
    let w = &mut (*host).world;
    let mech = gun::gunmech::AnyGun::loaded(2, rounds as usize, w.guns.len() as u64 + 1);
    let g = gun::add(w, mech, v3(x, y, z), rot_y(yaw) * rot_x(-rise));
    let s = Stand::new(w, g);
    w.stands.push(s);
}

/// `host` comes from `sim_new` and is used up: spawn people and set brains first.
#[no_mangle]
pub unsafe extern "C" fn play_new(host: *mut crate::ffi::Host, settle: f64) -> *mut Play {
    let mut w = Box::from_raw(host).world;
    // Things find their rest before anyone looks.
    w.record_events = false;
    for _ in 0..(settle / w.rates.h) as u64 { w.step(); }
    w.record_events = true;
    w.events.clear();
    Box::into_raw(Box::new(Play::new(w)))
}
#[no_mangle]
pub unsafe extern "C" fn play_free(p: *mut Play) { drop(Box::from_raw(p)); }
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn play_input(p: *mut Play, kind: u32, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, g: f64) { (*p).input(Input { kind, a: [a, b, c, d, e, f, g, 0.0] }); }
#[no_mangle]
pub unsafe extern "C" fn play_run(p: *mut Play, ticks: u32) { (*p).run(ticks as u64); }
#[no_mangle]
pub unsafe extern "C" fn play_seek(p: *mut Play, tick: f64) { (*p).seek(tick.max(0.0) as u64); }
/// 1 once the tick is reached, 0 when it takes more than `most` steps from here.
#[no_mangle]
pub unsafe extern "C" fn play_toward(p: *mut Play, tick: f64, most: u32) -> u32 { (*p).toward(tick.max(0.0) as u64, most as u64) as u32 }
/// 0 now, 1 newest tick, 2 oldest tick that can be gone back to.
#[no_mangle]
pub unsafe extern "C" fn play_tick(p: *mut Play, which: u32) -> f64 { let p = &*p; (match which { 0 => p.world.tick, 1 => p.head, _ => p.oldest() }) as f64 }
/// `fine` when the camera is near enough to see the skin of a hand give way.
#[no_mangle]
pub unsafe extern "C" fn play_view(p: *mut Play, fine: u32) { let p = &mut *p; p.views.coarse = fine == 0; p.views.fill(&mut p.world, p.seen); p.seen = p.world.tick; }
#[no_mangle]
pub unsafe extern "C" fn play_ptr(p: *mut Play, which: u32) -> *const f32 { (&(*p).views.of)[which as usize].as_ptr() }
#[no_mangle]
pub unsafe extern "C" fn play_len(p: *mut Play, which: u32) -> usize { (&(*p).views.of)[which as usize].len() }
/// How many scars (0) and loose-piece shapes (1) there are.
#[no_mangle]
pub unsafe extern "C" fn play_count(p: *mut Play, which: u32) -> usize { let d = &(*p).world.damage; if which == 0 { d.scars.len() } else { d.defs.len() } }
/// A number that names one scar or shape whatever was undone and done again since.
#[no_mangle]
pub unsafe extern "C" fn play_name(p: *mut Play, which: u32, i: u32) -> f64 {
    let d = &(*p).world.damage;
    (if which == 0 { d.scars[i as usize].name } else { d.defs[i as usize].name } & ((1 << 52) - 1)) as f64
}
/// Fills the blob with one scar (0), shape (1) or the overlay (2) and returns its length; read it at `play_blob`.
#[no_mangle]
pub unsafe extern "C" fn play_describe(p: *mut Play, which: u32, i: u32) -> usize {
    let p = &mut *p;
    match which {
        0 => view::scar(&mut p.blob, &p.world.damage.scars[i as usize]),
        1 => view::def(&mut p.blob, &p.world.damage.defs[i as usize]),
        _ => view::overlay(&mut p.blob, &p.world),
    }
    p.blob.len()
}
#[no_mangle]
pub unsafe extern "C" fn play_blob(p: *mut Play) -> *const f32 { (*p).blob.as_ptr() }
#[no_mangle]
pub unsafe extern "C" fn play_body(p: *mut Play, person: u32, seg: u32) -> u32 { (&(*p).world.people)[person as usize].seg[seg as usize] }
/// Where the middle of a person's segment is.
#[no_mangle]
pub unsafe extern "C" fn play_where(p: *mut Play, person: u32, seg: u32, axis: u32) -> f64 {
    let w = &(*p).world;
    let x = w.kin[w.people[person as usize].seg[seg as usize] as usize].x;
    [x.x, x.y, x.z][axis as usize]
}
/// Fingerprint of the motion state, split in two halves that fit a double.
#[no_mangle]
pub unsafe extern "C" fn play_hash(p: *mut Play, high: u32) -> f64 { let x = (*p).world.hash(); (if high != 0 { x >> 32 } else { x & 0xffff_ffff }) as f64 }

/// Fire a shot without a gun, for scripts that test bullets alone.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn play_shot(p: *mut Play, kind: u32, x: f64, y: f64, z: f64, dx: f64, dy: f64, dz: f64) { (*p).input(Input { kind: 100 + kind, a: [0.0, x, y, z, dx, dy, dz, 0.0] }); }
