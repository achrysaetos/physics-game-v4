//! Owns every sounding thing and turns events plus time into stereo.

use crate::dsp::*;
use crate::ear::Ear;
use crate::field::Field;
use crate::haze::{Bus, Haze, SORTS};
use crate::materials::Materials;
use crate::objects::{Known, What};
use crate::room::*;
use crate::score::People;
use crate::space::*;
use crate::score::Contact;
use crate::voices::*;
use std::collections::BTreeMap;
use std::rc::Rc;

pub const EVENT: usize = 16;
pub type Event = [f32; EVENT];
/// The first emitters are kept for muzzle blasts, which have a direction and deeper reflections.
pub(crate) const MUZZLES: usize = 3;
pub(crate) const EMITTERS: usize = 13;
/// The last are for bullets faster than sound, which are heard from their whole flight.
const TRACKS: usize = 2;
const MAX_BODIES: usize = 192;
const MAX_SHOCKS: usize = 96;
const MAX_BURSTS: usize = 64;
const MAX_SHOWERS: usize = 14;
const MAX_KNOCKS: usize = 96;
/// Pieces still falling, and pieces ringing at once.
const MAX_CLINKS: usize = 320;
const MAX_RINGING: usize = 14;
const MAX_PANELS: usize = 12;
const MAX_QUEUE: usize = 6000;

/// Where a voice puts its signal: an emitter as a whole, or one lobe of a muzzle.
pub fn port(emitter: usize, lobe: usize) -> usize {
    emitter | (lobe + 1) << 8
}
fn split(port: usize) -> (usize, usize) {
    (port & 255, port >> 8)
}
fn slot(em: &mut [Emitter], port: usize) -> &mut [f32; MAX_BLOCK] {
    match split(port) {
        (e, 0) => &mut em[e].inp,
        (e, lobe) => &mut em[e].lobes[lobe - 1],
    }
}

pub struct Engine {
    pub mats: Materials,
    pub room: Room,
    /// Places open beside the shop. None leaves everything as it is in the shop alone.
    pub outside: Option<Box<Outside>>,
    pub me: Listener,
    pub sr: f32,
    pub seed: u64,
    scale: f32,
    scale_goal: f32,
    /// Audio time in simulated seconds. Event times are shifted onto it.
    pub now: f64,
    pub(crate) map: TimeMap,
    pub emitters: Vec<Emitter>,
    pub pools: Vec<Pool>,
    field: Field,
    haze: Haze,
    /// The listener as heard: glides after `me`, unless that jumped.
    ears: [Listener; 2],
    jump: Jump,
    split: [Split; 2],
    ear: Ear,
    pub shocks: Vec<Shock>,
    pub bursts: Vec<Burst>,
    pub crackles: Vec<Crackle>,
    pub grounds: Vec<Ground>,
    pub bodies: Vec<Body>,
    pub showers: Vec<Shower>,
    pub knocks: Vec<Knocks>,
    pub clinks: Vec<Clink>,
    /// Pieces that came down just now: when the last did, and their pressures at one metre squared and added up.
    pub(crate) hail: (f64, f32),
    /// Where a bullet last went into a coat of plaster, and when.
    pub(crate) skim: (f64, V3),
    pub panels: Vec<Panel>,
    pub whines: Vec<Whine>,
    pub people: People,
    tone: Tone,
    queue: Vec<(f64, Event)>,
    pub known: BTreeMap<i32, Known>,
    /// Mass of bodies nobody told of, from the first impact in which one was the lighter.
    pub(crate) weighed: BTreeMap<i32, f32>,
    pub persons: BTreeMap<i32, (f32, f32, bool)>,
    /// Contacts by gun (-1 for all) and the id its spec gives them, and what gun each body turned out to be.
    pub gun_sounds: BTreeMap<(i32, i32), &'static Contact>,
    pub(crate) guns: BTreeMap<i32, &'static str>,
    /// Physical output in pascal at the ears: no loudness law, no ear, no room tone.
    pub raw: bool,
    /// What the sources give off at one metre in open air, all added up, in place of what the ears hear.
    pub dry: bool,
    pub tone_on: bool,
    /// False leaves the overloaded ear out, so that peaks go past full scale.
    pub ear_on: bool,
    pub(crate) panes_stamp: u32,
    /// The longest touch of two surfaces of about these sizes, with this weight and speed.
    pub(crate) touches: std::collections::HashMap<([[u32; 2]; 2], [i16; 4]), crate::contact::Pulse>,
    /// Knocks of a gun's loose parts by gun, pair and speed.
    pub(crate) knocked: std::collections::HashMap<(&'static str, usize, i16), Rc<Vec<crate::contact::Pulse>>>,
    /// What the things are that have rung since the last reset.
    pub(crate) whats: std::collections::HashMap<u64, Rc<What>>,
    /// Loudness of everything solid that rings.
    pub(crate) din: f32,
    /// What lies where, once asked: the solid and its size by material and place, for contacts that go on and on.
    pub(crate) found: std::collections::HashMap<(u32, usize, [i32; 3]), (i32, V3)>,
    turn: usize,
    offset: f64,
    synced: bool,
    volume: f32,
    pub(crate) exposure: f32,
    volume_now: f32,
    mute: f32,
    pub crack_from_muzzle: Vec<(f64, V3)>,
    pub stats: Stats,
}

/// A thing that can ring, by the name its body goes by.
#[derive(Clone)]
pub struct Voice {
    pub key: u64,
    pub what: Rc<What>,
}

/// A listener who is suddenly elsewhere is heard there after one block of fading out and one of
/// fading in.
#[derive(PartialEq, Clone, Copy)]
enum Jump {
    No,
    Leave,
    Land,
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub taps: usize,
    pub voices: usize,
    pub dropped: usize,
}

/// Street through the shop glass, a mains hum somewhere, air.
struct Tone {
    rng: Rng,
    lp: [f32; 8],
    svf: [Svf; 4],
    phase: f32,
    car: (f32, f32, f32),
    sway: f32,
}

impl Engine {
    pub fn new(seed: u64, sr: f32) -> Engine {
        let mats = Materials::embedded();
        let room = Room::from_json(Room::default_json(), &mats).expect("built-in room parses");
        let dt = 1.0 / sr as f64;
        let me = Listener::new([-2.0, 1.7, 2.0], [1.0, -0.2, -0.4], [0.0, 1.0, 0.0]);
        Engine {
            field: Field::new(&room),
            haze: Haze::new(),
            mats,
            room,
            outside: None,
            me,
            sr,
            seed,
            scale: 1.0,
            scale_goal: 1.0,
            now: 0.0,
            map: TimeMap::new(dt, REACH + 0.1),
            emitters: (0..EMITTERS + TRACKS).map(|i| Emitter::new(i < MUZZLES)).collect(),
            pools: (0..EMITTERS).map(|_| Pool::new()).collect(),
            ears: [me; 2],
            jump: Jump::Land,
            split: [Split::default(); 2],
            ear: Ear::new(sr),
            shocks: Vec::with_capacity(MAX_SHOCKS),
            bursts: Vec::with_capacity(MAX_BURSTS),
            crackles: Vec::with_capacity(12),
            grounds: Vec::with_capacity(32),
            bodies: Vec::with_capacity(2 * MAX_BODIES),
            showers: Vec::with_capacity(MAX_SHOWERS),
            knocks: Vec::with_capacity(MAX_KNOCKS),
            clinks: Vec::with_capacity(MAX_CLINKS),
            hail: (0.0, 0.0),
            skim: (-1.0, [0.0; 3]),
            panels: Vec::with_capacity(MAX_PANELS),
            whines: Vec::with_capacity(6),
            people: People::default(),
            tone: Tone { rng: Rng::new(seed ^ 77), lp: [0.0; 8], svf: [Svf::default(); 4], phase: 0.0, car: (0.0, 6.0, 0.0), sway: 0.0 },
            queue: Vec::with_capacity(1024),
            known: BTreeMap::new(),
            weighed: BTreeMap::new(),
            persons: BTreeMap::new(),
            gun_sounds: BTreeMap::new(),
            guns: BTreeMap::new(),
            raw: false,
            dry: false,
            tone_on: true,
            ear_on: true,
            panes_stamp: 0,
            found: Default::default(),
            touches: Default::default(),
            whats: Default::default(),
            knocked: Default::default(),
            din: 0.0,
            turn: 0,
            offset: 0.0,
            synced: false,
            volume: 1.0,
            exposure: 1.0,
            volume_now: 1.0,
            mute: 1.0,
            crack_from_muzzle: Vec::new(),
            stats: Stats::default(),
        }
    }

    pub fn set_room(&mut self, json: &str) -> Result<(), String> {
        let people = self.room.people;
        self.room = Room::from_json(json, &self.mats)?;
        self.room.people = people;
        if let Some(o) = &mut self.outside {
            o.refit(&self.room, &self.mats);
        }
        self.settle_in();
        self.panes_stamp += 1;
        self.jump = Jump::Leave;
        Ok(())
    }
    /// Fits the field to the room, and hearing to how much the room builds up. The loudness law
    /// sees the source alone; a room that returns more than the shop does is turned down by the same law.
    fn settle_in(&mut self) {
        self.field.size_to(&self.room);
        let built = |t: f32, v: f32| 312.0 * t / v + 0.11;
        let over = if self.room.open { 1.0 } else { built(self.room.rt60(700.0), self.room.volume) / built(1.05, 288.0) };
        self.exposure = over.max(1.0).powf(0.5 * (GAMMA - 1.0));
    }
    pub(crate) fn panes_now(&self) -> u32 {
        self.panes_stamp
    }
    pub fn set_people(&mut self, n: f32) {
        self.room.people = n;
        self.settle_in();
        self.panes_stamp += 1;
    }
    pub fn set_pane(&mut self, i: usize, broken: bool) {
        if let Some(b) = self.room.broken.get_mut(i) {
            if *b != broken {
                *b = broken;
                self.panes_stamp += 1;
            }
        } else if self.outside.as_mut().is_some_and(|o| o.set_pane(i, broken)) {
            self.panes_stamp += 1;
        }
    }
    pub fn set_listener(&mut self, pos: V3, fwd: V3, up: V3) {
        if pos.iter().chain(&fwd).chain(&up).all(|x| x.is_finite()) {
            let me = Listener::new(pos, fwd, up);
            if self.me.jumps_to(&me) && self.jump == Jump::No {
                self.jump = Jump::Leave;
            }
            self.me = me;
        }
    }
    pub fn set_time_scale(&mut self, s: f32) {
        self.scale_goal = if s.is_finite() { s.clamp(0.0, 4.0) } else { 1.0 };
    }
    pub fn snap_time_scale(&mut self, s: f32) {
        self.set_time_scale(s);
        self.scale = self.scale_goal.max(0.001);
    }
    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 2.0);
    }
    /// Queues events polled over simulated `[t0, t1]`. The engine keeps its own clock behind
    /// the simulation by the smallest lag that recent polls have needed.
    pub fn push(&mut self, events: &[f32], t0: f64, t1: f64) {
        let lead = 0.004 * self.scale as f64;
        let need = self.now + lead - t0;
        let jump = (need - self.offset).abs() > 0.35 * self.scale.max(0.02) as f64 + (t1 - t0).abs();
        if !self.synced || jump || need > self.offset {
            self.offset = need;
            self.synced = true;
        } else {
            self.offset -= 0.01 * (self.offset - need);
        }
        for r in events.chunks_exact(EVENT) {
            if !r.iter().all(|x| x.abs() < 1e9) || self.queue.len() >= MAX_QUEUE {
                self.stats.dropped += 1;
                continue;
            }
            let mut ev: Event = r.try_into().unwrap();
            ev[1] = (t0 + r[1] as f64) as f32;
            self.queue.push((t0 + r[1] as f64 + self.offset, ev));
        }
    }
    /// Queues events against the engine's own clock, for offline rendering.
    pub fn schedule(&mut self, t: f64, ev: Event) {
        self.queue.push((t, ev));
    }

    /// Drops everything in flight after a rewind or a room reset.
    pub fn reset(&mut self) {
        self.queue.clear();
        self.weighed.clear();
        self.whats.clear();
        self.shocks.clear();
        self.bursts.clear();
        self.crackles.clear();
        self.grounds.clear();
        self.bodies.clear();
        self.showers.clear();
        self.knocks.clear();
        self.clinks.clear();
        self.hail = (0.0, 0.0);
        self.skim = (-1.0, [0.0; 3]);
        self.panels.clear();
        self.whines.clear();
        self.people.clear();
        self.crack_from_muzzle.clear();
        for (e, p) in self.emitters.iter_mut().zip(&mut self.pools) {
            e.live = false;
            *p = Pool::new();
        }
        self.field.clear();
        self.haze.clear();
        self.jump = Jump::Land;
        self.split = [Split::default(); 2];
        self.ear.clear();
        self.synced = false;
        self.room.broken.iter_mut().for_each(|b| *b = false);
        if let Some(o) = &mut self.outside {
            o.mend(self.map.w);
        }
        self.panes_stamp += 1;
        self.mute = 0.0;
    }

    pub fn loud(&self, pa: f32) -> f32 {
        if self.raw { 1.0 } else { law(pa) * self.exposure }
    }

    pub fn dt(&self) -> f64 {
        self.scale as f64 / self.sr as f64
    }

    /// The emitter a sound at `pos` should use, waking or sharing one as needed.
    pub fn emitter(&mut self, pos: V3, bore: Option<Bore>) -> usize {
        let pos = if pos.iter().all(|x| x.is_finite()) { self.hold(pos) } else { self.me.pos };
        let range = if bore.is_some() { 0..MUZZLES } else { MUZZLES..EMITTERS };
        let near = len(sub(pos, self.me.pos)).max(0.3);
        let mut best = (f32::MAX, range.start);
        let mut idle = None;
        for i in range.clone() {
            let e = &self.emitters[i];
            if !e.live {
                idle = idle.or(Some(i));
                continue;
            }
            let mut err = len(sub(e.pos, pos)) / near;
            if !self.together(e.pos, pos) {
                err += 1.0;
            }
            if let (Some(a), Some(b)) = (bore, e.bore) {
                err += 0.5 * (1.0 - dot(a.dir, b.dir)) + if a.gun == b.gun { 0.0 } else { 1.0 };
            }
            if err < best.0 {
                best = (err, i);
            }
        }
        if best.0 < if bore.is_some() { 0.02 } else { 0.10 } {
            return best.1;
        }
        if let Some(i) = idle {
            self.emitters[i].wake(pos, bore, &self.map, self.now);
            return i;
        }
        if bore.is_some() {
            let i = range.min_by(|a, b| self.emitters[*a].last_loud.total_cmp(&self.emitters[*b].last_loud)).unwrap();
            self.emitters[i].pos = pos;
            self.emitters[i].bore = bore;
            return i;
        }
        best.1
    }

    /// The emitter for a flight. Shots along the same line share one.
    pub fn track(&mut self, t: Track) -> usize {
        let old = |e: &Emitter| e.track.filter(|_| e.live);
        let range = EMITTERS..EMITTERS + TRACKS;
        if let Some(i) = range.clone().find(|i| old(&self.emitters[*i]).is_some_and(|o| dot(o.dir, t.dir) > 0.9997 && len(sub(o.from, t.from)) < 0.1)) {
            return i;
        }
        let age = |i: &usize| if self.emitters[*i].live { self.emitters[*i].last_loud } else { f64::MIN };
        let i = range.min_by(|a, b| age(a).total_cmp(&age(b))).unwrap();
        self.emitters[i].wake(t.from, None, &self.map, self.now);
        self.emitters[i].track = Some(t);
        i
    }

    pub fn add_shock(&mut self, s: Shock) {
        if self.shocks.len() < MAX_SHOCKS {
            self.shocks.push(s);
        } else {
            self.stats.dropped += 1;
        }
    }
    pub fn add_ground(&mut self, s: Ground) {
        if self.grounds.len() < 128 {
            self.grounds.push(s);
        } else {
            self.stats.dropped += 1;
        }
    }
    pub fn add_burst(&mut self, s: Burst) {
        if self.bursts.len() >= MAX_BURSTS {
            let t = self.now;
            let weight = |b: &Burst| b.rms * (-((t - b.t0).max(0.0) as f32) / b.fall).exp();
            let (i, w) = self.bursts.iter().enumerate().map(|(i, b)| (i, weight(b))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            // Nobody misses what has all but died away.
            if w.min(s.rms) > 0.02 * self.bursts.iter().map(weight).fold(s.rms, f32::max) {
                self.stats.dropped += 1;
            }
            if w > s.rms {
                return;
            }
            self.bursts.swap_remove(i);
        }
        self.bursts.push(s);
    }
    pub fn add_shower(&mut self, s: Shower) {
        if self.showers.len() >= MAX_SHOWERS {
            self.stats.dropped += 1;
            self.showers.remove(0);
        }
        self.showers.push(s);
    }
    pub fn add_knocks(&mut self, k: Knocks) {
        if self.knocks.len() < MAX_KNOCKS {
            self.knocks.push(k);
        } else {
            self.stats.dropped += 1;
        }
    }
    pub fn add_clink(&mut self, c: Clink) {
        if self.clinks.len() < MAX_CLINKS {
            self.clinks.push(c);
        } else {
            self.stats.dropped += 1;
        }
    }
    /// Finds the built-in part for `key` or makes it from its modes, dropping the oldest when full.
    pub fn panel(&mut self, key: u64, pos: V3, make: impl FnOnce(&mut Rng) -> Vec<Leaf>) -> usize {
        let e = self.emitter(pos, None);
        if let Some(i) = self.panels.iter().position(|p| p.key == key) {
            self.panels[i].e = e;
            return i;
        }
        if self.panels.len() >= MAX_PANELS {
            self.panels.remove(0);
            self.stats.dropped += 1;
        }
        let leaves = make(&mut Rng::new(mix(self.seed ^ mix(key))));
        self.panels.push(Panel::new(key, e, leaves, self.dt()));
        self.panels.len() - 1
    }
    /// Finds the ringing body for `key` or makes one.
    pub fn body(&mut self, key: u64, pos: V3, make: impl FnOnce(&Engine, &mut Rng) -> (Vec<Mode>, f32)) -> usize {
        self.ringing(key, pos, |e, rng, em, seed| {
            let (modes, hold) = make(e, rng);
            Body::new(key, em, pos, &modes, hold, e.dt(), seed, e.now)
        })
    }
    /// What the thing `key` is. It takes up no voice until it is woken.
    pub fn thing(&mut self, key: u64, make: impl FnOnce(&Engine, &mut Rng) -> What) -> Voice {
        if let Some(what) = self.whats.get(&key) {
            return Voice { key, what: what.clone() };
        }
        let what = Rc::new(make(self, &mut Rng::new(mix(self.seed ^ mix(key)))));
        if self.whats.len() > 1024 {
            self.whats.clear();
        }
        self.whats.insert(key, what.clone());
        Voice { key, what }
    }
    /// The body of a thing that is about to ring.
    pub fn wake(&mut self, v: &Voice, pos: V3) -> usize {
        self.ringing(v.key, pos, |e, _, em, seed| Body::of(v.key, em, pos, v.what.clone(), e.dt(), seed))
    }
    fn ringing(&mut self, key: u64, pos: V3, make: impl FnOnce(&Engine, &mut Rng, usize, u64) -> Body) -> usize {
        let e = self.emitter(pos, None);
        if let Some(i) = self.bodies.iter().position(|b| b.key == key) {
            self.bodies[i].e = e;
            self.bodies[i].pos = pos;
            return i;
        }
        let seed = mix(self.seed ^ mix(key));
        let body = make(self, &mut Rng::new(seed), e, seed);
        self.bodies.push(body);
        self.bodies.len() - 1
    }
    /// Lets the quietest bodies go. Only between blocks, when nobody holds the number of one and all have been heard.
    fn thin_out(&mut self) {
        while self.bodies.len() > MAX_BODIES {
            let i = (0..self.bodies.len()).min_by(|a, b| self.bodies[*a].level.total_cmp(&self.bodies[*b].level)).unwrap();
            self.stats.dropped += self.bodies[i].sounding() as usize;
            self.bodies.swap_remove(i);
        }
    }

    pub fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (l, r) in l.chunks_mut(MAX_BLOCK).zip(r.chunks_mut(MAX_BLOCK)) {
            self.block(l, r);
        }
    }

    fn block(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        let span = n as f32 / self.sr;
        self.volume_now += (self.volume - self.volume_now) * (1.0 - (-span / 0.03).exp());
        let paused = self.scale_goal < 5e-4;
        if !paused {
            let k = 1.0 - (-span / 0.05).exp();
            let s = (self.scale.ln() + (self.scale_goal.ln() - self.scale.ln()) * k).exp();
            self.scale = if (s / self.scale_goal - 1.0).abs() < 1e-3 { self.scale_goal } else { s };
        }
        let mute_goal = if paused { 0.0 } else { 1.0 };
        let mute_was = self.mute;
        self.mute += (mute_goal - self.mute) * (1.0 - (-span / 0.012).exp());
        if paused && self.mute < 1e-3 {
            self.mute = 0.0;
            l.fill(0.0);
            r.fill(0.0);
            return;
        }

        let b = Block { t: self.now, dt: self.dt(), n };
        self.map.begin(b.t, b.dt);
        let end = b.end();
        if self.queue.iter().any(|q| q.0 < end) {
            let mut due: Vec<(f64, Event)> = Vec::new();
            self.queue.retain(|q| {
                if q.0 < end {
                    due.push(*q);
                }
                q.0 >= end
            });
            due.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (t, ev) in due {
                self.on_event(t.max(b.t), &ev, &b);
            }
        }
        self.voices(&b);
        self.thin_out();
        let bare: Option<Vec<f32>> = self.dry.then(|| (0..n).map(|i| self.emitters.iter().map(|e| e.inp[i]).sum()).collect());
        self.hear(&b, l, r);
        if let Some(x) = bare {
            l.copy_from_slice(&x);
            r.copy_from_slice(&x);
        }
        if !self.raw {
            if self.tone_on {
                self.room_tone(&b, l, r);
            }
            for i in 0..n {
                let m = mute_was + (self.mute - mute_was) * i as f32 / n as f32;
                l[i] *= m;
                r[i] *= m;
            }
        }
        self.ear.bypass = self.raw || !self.ear_on;
        self.ear.run(l, r, self.scale, self.volume_now);
        self.now = end;
        self.map.w += n as u64;
    }

    fn voices(&mut self, b: &Block) {
        let n = b.n;
        self.stats.voices = self.shocks.len() + self.bursts.len() + self.crackles.len() + self.bodies.len() + self.showers.len() + self.knocks.len() + self.clinks.len() + self.panels.len() + self.people.presses.len() + self.people.breaths.len();
        let em = &mut self.emitters;
        let one = |e: usize| [split(e).0; 3];
        let held = (self.shocks.iter().map(|v| one(v.e)))
            .chain(self.bursts.iter().map(|v| one(v.e)))
            .chain(self.crackles.iter().map(|v| one(v.e)))
            .chain(self.grounds.iter().map(|v| one(v.e)))
            .chain(self.bodies.iter().map(|v| one(v.e)))
            .chain(self.whines.iter().map(|v| one(v.e)))
            .chain(self.people.presses.iter().map(|v| one(v.e)))
            .chain(self.people.breaths.iter().map(|v| one(v.e)))
            .chain(self.panels.iter().map(|v| one(v.e)))
            .chain(self.knocks.iter().map(|v| v.e))
            .chain(self.clinks.iter().map(|v| one(v.e)))
            .chain(self.showers.iter().map(|v| v.e));
        held.flatten().for_each(|e| em[e].held = true);
        self.shocks.retain_mut(|v| b.end() < v.t0 || v.render(b, &mut slot(em, v.e)[..n]));
        self.bursts.retain_mut(|v| b.end() < v.t0 || v.render(b, &mut slot(em, v.e)[..n]));
        self.crackles.retain_mut(|v| b.end() < v.t0 || v.render(b, &mut slot(em, v.e)[..n]));
        self.grounds.retain_mut(|v| b.end() < v.t0 || v.render(b, &mut em[v.e].inp[..n]));
        self.bodies.retain_mut(|v| v.render(b, &mut em[v.e].inp[..n]));
        self.din = self.bodies.iter().map(|v| v.level * v.level).sum::<f32>().sqrt();
        self.whines.retain_mut(|v| b.end() < v.t0 || v.render(b, &mut em[v.e].inp[..n]));
        self.people.presses.retain_mut(|v| v.render(b, &mut em[v.e].inp[..n]));
        self.people.breaths.retain_mut(|v| v.render(b, &mut em[v.e].inp[..n]));
        for (p, e) in self.pools.iter_mut().zip(em.iter_mut()) {
            p.render(b, &mut e.inp[..n]);
        }
        let pools = &mut self.pools;
        self.showers.retain_mut(|v| v.render(b, pools, em));
        self.panels.retain_mut(|v| v.render(b, &mut em[v.e].inp[..n]));
        self.knocks.retain_mut(|v| b.end() < v.t0 || v.render(b, em));
        self.clinks.retain_mut(|v| b.end() < v.t0 || v.render(b, &mut em[v.e].inp[..n]));
        while self.clinks.iter().filter(|v| v.t0 < b.t).count() > MAX_RINGING {
            let ringing = self.clinks.iter().enumerate().filter(|v| v.1.t0 < b.t);
            let i = ringing.min_by(|a, b| a.1.level.total_cmp(&b.1.level)).unwrap().0;
            self.clinks.swap_remove(i);
        }
    }

    fn hear(&mut self, b: &Block, l: &mut [f32], r: &mut [f32]) {
        let k = band_poles(self.sr);
        self.outside.iter_mut().for_each(|o| o.raw = self.raw);
        // Twice round the corner, so that a listener reported 30 or 60 times a second moves evenly.
        let near_by = 1.0 - (-(b.n as f32) / self.sr / 0.018).exp();
        self.ears[0] = self.ears[0].toward(&self.me, near_by);
        self.ears[1] = self.ears[1].toward(&self.ears[0], near_by);
        if self.jump == Jump::Land {
            self.ears = [self.me; 2];
            self.emitters.iter_mut().for_each(|e| e.leap());
            if let Some(o) = &mut self.outside {
                o.leap();
            }
        }
        let now = Now {
            room: &self.room,
            mats: &self.mats,
            me: self.ears[1],
            scale: self.scale,
            sr: self.sr,
            panes: self.panes_stamp,
            snap: self.jump == Jump::Land,
        };
        self.field.look(&now, b.n);
        let count = self.emitters.len();
        self.turn = (self.turn + 1) % count;
        let mut rest: Ears = [[[0.0; MAX_BLOCK]; 4]; 2];
        let mut mix = [Mixer::new(), Mixer::new()];
        let mut buses: [Bus; SORTS] = std::array::from_fn(|_| Bus::new());
        let mut near: Ears = [[[0.0; MAX_BLOCK]; 4]; 2];
        let mut out = [[0.0f32; MAX_BLOCK]; 2];
        self.stats.taps = 0;
        let mut budget = 1;
        for i in (0..count).map(|i| (i + self.turn) % count) {
            let e = &mut self.emitters[i];
            if !e.live {
                continue;
            }
            // A flight is only heard in the shop; outdoors its shock comes from a carrier like any other sound.
            let away = self.outside.as_mut().is_some_and(|o| if i < EMITTERS { o.follow(i, e, b, &self.map, &now, &k) } else { o.space_of(&self.room, now.me.pos) > 0 });
            e.write(b, &self.map, &k);
            // A voice still to sound, such as chips in mid-air, keeps its place in the room.
            let held = std::mem::take(&mut e.held);
            if e.done(b.t) && (i >= EMITTERS || self.outside.as_mut().is_none_or(|o| o.done(i, b.t, held))) {
                e.live = held;
                continue;
            }
            if away {
                e.leap();
                continue;
            }
            if e.fresh() || (budget > 0 && e.stale(&now)) {
                budget -= if e.fresh() { 0 } else { 1 };
                e.look(&now, &self.field);
            }
            e.hear(b, &self.map, &now, &mut self.field, &mut near, &mut buses);
            e.outer_ear(&mut near, b.n, &now, &k, &mut out);
            self.stats.taps += e.tap_count();
        }
        self.haze.run(b, &self.map, &self.field.bands, self.room.open, &mut buses, &mut rest);
        if !self.room.open {
            self.field.run(b, &self.map, &k, &mut mix, &mut rest);
        }
        mix.iter_mut().zip(&mut rest).for_each(|(m, o)| m.flush(b.n, o));
        for e in 0..2 {
            self.split[e].join(&rest[e], &k, &mut out[e][..b.n]);
        }
        if let Some(o) = &mut self.outside {
            // The shop's own echo is left behind with it.
            let was = o.indoors;
            let mut beyond = [[0.0f32; MAX_BLOCK]; 2];
            o.render(b, &self.map, &now, &k, self.tone_on, &mut beyond);
            for (own, x) in out.iter_mut().zip(&beyond) {
                own[..b.n].iter_mut().zip(x).enumerate().for_each(|(i, (y, x))| *y = *y * (was + (o.indoors - was) * i as f32 / b.n as f32) + x);
            }
        }
        for (e, o) in [l, r].into_iter().enumerate() {
            for i in 0..b.n {
                o[i] = out[e][i] * match self.jump {
                    Jump::No => 1.0,
                    Jump::Leave => 1.0 - i as f32 / b.n as f32,
                    Jump::Land => i as f32 / b.n as f32,
                };
            }
        }
        self.jump = if self.jump == Jump::Leave { Jump::Land } else { Jump::No };
    }

    pub(crate) fn tone(&mut self, b: &Block, l: &mut [f32], r: &mut [f32]) {
        let dt = b.dt as f32;
        let t = &mut self.tone;
        let to_glass = unit(sub([self.room.lo[0], 1.5, 0.0], self.me.pos), [1.0, 0.0, 0.0]);
        let side = dot(to_glass, self.me.right);
        let (gl, gr) = ((1.0 - 0.35 * side).sqrt(), (1.0 + 0.35 * side).sqrt());
        t.car.0 += dt * b.n as f32;
        if t.car.0 > t.car.1 {
            t.car = (0.0, t.rng.range(7.0, 19.0), t.rng.range(0.15, 1.0));
        }
        let u = (t.car.0 / t.car.1 - 0.5) * t.car.1 / 1.7;
        // Once the street can be seen, what drives by is on the main road behind the houses.
        let car = t.car.2 * (-u * u).exp() * if self.outside.is_some() { 0.12 } else { 1.0 };
        t.sway += (t.rng.bi() - t.sway) * (0.4 * dt * b.n as f32).min(1.0);
        let street = 0.85e-3 * (1.0 + 0.5 * t.sway) * (1.0 + 2.2 * car);
        let wind = 0.40e-3;
        let (fl, fh) = (115.0, (420.0 + 500.0 * car).min(b.top()));
        t.svf[0].set(fl, 0.6, dt);
        t.svf[1].set(fl, 0.6, dt);
        t.svf[2].set(fh, 0.5, dt);
        t.svf[3].set(fh, 0.5, dt);
        let (al, ah) = (street * band_noise_amp(fl, 0.6, b.rate()), 0.4 * street * band_noise_amp(fh, 0.5, b.rate()));
        let ka = pole(2600.0_f32.min(b.top()), dt);
        let aa = wind * (b.rate() / 24_000.0).sqrt() * 0.6;
        for i in 0..b.n {
            let c = t.rng.white();
            let (x, y) = (t.rng.white(), t.rng.white());
            let (p, q) = (0.8 * c + 0.6 * x, 0.8 * c + 0.6 * y);
            t.phase += 50.0 * dt;
            let w = 2.0 * std::f32::consts::PI * t.phase;
            let hum = 1.8e-4 * ((2.0 * w).sin() + 0.35 * (4.0 * w).sin() + 0.22 * (6.0 * w + 0.7).sin() + 0.08 * (12.0 * w).sin());
            t.lp[0] += ka * (t.rng.white() * aa - t.lp[0]);
            t.lp[1] += ka * (t.rng.white() * aa - t.lp[1]);
            l[i] += (t.svf[0].band(p * al) + t.svf[2].band(p * ah)) * gl + hum + t.lp[0];
            r[i] += (t.svf[1].band(q * al) + t.svf[3].band(q * ah)) * gr + hum + t.lp[1];
        }
        t.phase -= t.phase.floor();
    }
}
