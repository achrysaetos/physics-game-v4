//! The shop, with or without places beside it, and people in it, set up from the files of the repo. For tests and examples.
use crate::math::*;
use crate::person::{self, Brain, PersonDef};
use crate::play;
use crate::scene::{self, Room};
use crate::world::*;
use std::sync::Arc;

/// Someone on the stage. `file` is one of spec/people.
#[derive(Clone, Debug)]
pub struct Part { pub file: String, pub at: V3, pub yaw: f64, /** Moved by the learned body. */ pub taught: bool, pub soft: bool, /** Rounds, and which gun. */ pub armed: Option<(usize, usize)>, /** The hidden help with balance that only the player gets. */ pub steady: bool }

impl Part {
    pub fn new(file: &str, at: V3, yaw: f64) -> Part { Part { file: file.into(), at, yaw, taught: true, soft: false, armed: None, steady: false } }
    /// The player's own shooter with a full pistol.
    pub fn player(at: V3, yaw: f64) -> Part { Part { armed: Some((15, 0)), steady: true, ..Part::new("shooter", at, yaw) } }
}

pub fn read(p: &str) -> Vec<u8> { std::fs::read(format!("{}/../{p}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("{p}: {e}")) }

/// An empty world with everything `areas` hold. No area is the shop alone.
pub fn place(areas: &[&str]) -> World { build(&Room::with(areas)) }

pub fn build(room: &Room) -> World {
    let mut w = World::new(serde_json::from_slice(&read("spec/materials.json")).unwrap());
    scene::load(&mut w, room);
    w
}

/// The game's own cast: the shooter armed, and four others.
pub fn cast(room: &Room) -> Vec<Part> {
    let s = room.spawns.as_ref().expect("a room with spawns");
    let at = |s: &scene::Spawn| v3(s.pos[0], s.pos[1], s.pos[2]);
    std::iter::once(Part { soft: true, ..Part::player(at(&s.shooter), s.shooter.yaw) }).chain(s.people.iter().take(4).enumerate().map(|(i, s)| Part { soft: true, ..Part::new(&format!("p0{}", i + 1), at(s), s.yaw) })).collect()
}

pub fn enter(w: &mut World, parts: &[Part]) -> Vec<usize> {
    let brain = Brain::read(&read("web/public/assets/brain.bin")).expect("brain.bin");
    parts.iter().map(|p| {
        let d: PersonDef = serde_json::from_slice(&read(&format!("spec/people/{}.json", p.file))).unwrap();
        let i = person::spawn(w, Arc::new(d), p.at, p.yaw);
        if p.taught { w.people[i].set_brain(Some(brain.clone())); }
        if p.soft { crate::soft::dress(w, i, &read(&format!("web/public/assets/people/soft/{}.cage", p.file))); }
        if let Some((n, kind)) = p.armed { play::arm(w, i, n, kind); }
        if p.steady { w.people[i].steady = Some(Default::default()); }
        i
    }).collect()
}

pub fn run(w: &mut World, secs: f64) { for _ in 0..(secs / w.rates.h).round() as u64 { w.step(); } }
