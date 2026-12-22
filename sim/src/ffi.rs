//! The C interface the game, the capture tools and other languages use. A `Host` is one running game:
//! the live world, saved clones of it, and buffers the caller may read until the next call that fills them.
use crate::joint::Hold;
use crate::math::*;
use crate::person::{self, Brain, PersonDef, SEGS};
use crate::scene;
use crate::world::*;
use crate::body::Tag;
use parry3d_f64::shape::SharedShape;
use std::sync::Arc;

pub struct Host {
    pub world: World,
    pub placed: scene::Placed,
    saved: Vec<Option<World>>,
    bodies: Vec<f32>,
    bones: Vec<f32>,
    joints: Vec<f32>,
    touches: Vec<f32>,
    events: Vec<f32>,
    polled: u64,
    out: [f64; 16],
}

impl Host {
    /// t, body, collider, material, point, normal, person, segment; t < 0 for a miss.
    fn report(&mut self, r: Option<RayHit>, at: impl Fn(&RayHit) -> V3) -> *const f64 {
        self.out = [-1.0; 16];
        if let Some(r) = r {
            let p = at(&r);
            let (a, s) = match self.world.bodies[r.body as usize].tag { Tag::Segment { person, seg } => (person as f64, seg as f64), _ => (-1.0, -1.0) };
            self.out[..12].copy_from_slice(&[r.t, r.body as f64, r.collider as f64, self.world.colliders[r.collider as usize].mat as f64, p.x, p.y, p.z, r.normal.x, r.normal.y, r.normal.z, a, s]);
        }
        self.out.as_ptr()
    }
}

unsafe fn bytes<'a>(p: *const u8, n: usize) -> &'a [u8] { if n == 0 { &[] } else { std::slice::from_raw_parts(p, n) } }

/// Memory the caller can write into before passing it to another function.
#[no_mangle]
pub extern "C" fn sim_alloc(n: usize) -> *mut u8 { let mut v = Vec::<u8>::with_capacity(n); let p = v.as_mut_ptr(); std::mem::forget(v); p }
#[no_mangle]
pub unsafe extern "C" fn sim_dealloc(p: *mut u8, n: usize) { drop(Vec::from_raw_parts(p, 0, n)); }

/// `mats`: spec/materials.json. `room`: spec/room.json, or empty for a bare concrete floor.
#[no_mangle]
pub unsafe extern "C" fn sim_new(mats: *const u8, mats_n: usize, room: *const u8, room_n: usize, hz: f64) -> *mut Host {
    let mut w = World::new(serde_json::from_slice(bytes(mats, mats_n)).expect("materials.json"));
    if hz > 0.0 { w.rates = Rates::at(hz); }
    let placed = if room_n > 0 {
        let r: scene::Room = serde_json::from_slice(bytes(room, room_n)).expect("room.json");
        scene::load(&mut w, &r)
    } else {
        let c = w.mat("concrete");
        w.add_static_box(v3(6.0, 0.1, 3.75), v3(0.0, -0.1, 0.0), Q::IDENTITY, c);
        scene::Placed::default()
    };
    Box::into_raw(Box::new(Host { world: w, placed, saved: vec![], bodies: vec![], bones: vec![], joints: vec![], touches: vec![], events: vec![], polled: 0, out: [0.0; 16] }))
}
#[no_mangle]
pub unsafe extern "C" fn sim_free(h: *mut Host) { drop(Box::from_raw(h)); }
#[no_mangle]
pub unsafe extern "C" fn sim_step(h: *mut Host, n: u32) { let w = &mut (*h).world; for _ in 0..n { w.step(); } }
#[no_mangle]
pub unsafe extern "C" fn sim_tick(h: *mut Host) -> f64 { (*h).world.tick as f64 }
#[no_mangle]
pub unsafe extern "C" fn sim_dt(h: *mut Host) -> f64 { (*h).world.rates.h }
/// Fingerprint of the motion state, split in two halves that fit a double.
#[no_mangle]
pub unsafe extern "C" fn sim_hash(h: *mut Host, high: u32) -> f64 { let x = (*h).world.hash(); (if high != 0 { x >> 32 } else { x & 0xffff_ffff }) as f64 }

/// Save the whole world in a slot; restore it later. Slots stay valid until dropped.
#[no_mangle]
pub unsafe extern "C" fn sim_save(h: *mut Host) -> u32 {
    let h = &mut *h;
    let w = h.world.clone();
    match h.saved.iter().position(|s| s.is_none()) {
        Some(i) => { h.saved[i] = Some(w); i as u32 }
        None => { h.saved.push(Some(w)); (h.saved.len() - 1) as u32 }
    }
}
#[no_mangle]
pub unsafe extern "C" fn sim_restore(h: *mut Host, slot: u32) -> u32 {
    let h = &mut *h;
    match h.saved.get(slot as usize) { Some(Some(w)) => { h.world = w.clone(); h.polled = h.world.tick; 1 } _ => 0 }
}
#[no_mangle]
pub unsafe extern "C" fn sim_drop(h: *mut Host, slot: u32) { let h = &mut *h; if let Some(s) = h.saved.get_mut(slot as usize) { *s = None; } }

/// `def`: a person file, or empty for the standard adult (`kind` 0 man, 1 woman).
#[no_mangle]
pub unsafe extern "C" fn sim_add_person(h: *mut Host, def: *const u8, n: usize, kind: u32, x: f64, y: f64, z: f64, yaw: f64) -> u32 {
    let d = if n > 0 { serde_json::from_slice(bytes(def, n)).expect("person file") } else if kind == 0 { PersonDef::standard("man", true, 1.80, 82.0) } else { PersonDef::standard("woman", false, 1.65, 62.0) };
    person::spawn(&mut (*h).world, Arc::new(d), v3(x, y, z), yaw) as u32
}
#[no_mangle]
pub unsafe extern "C" fn sim_person_brain(h: *mut Host, p: u32, net: *const u8, n: usize) -> u32 {
    let w = &mut (*h).world;
    let Some(b) = Brain::read(bytes(net, n)) else { return 0 };
    let b = w.people.iter().filter_map(|q| q.brain()).find(|q| *q == b).unwrap_or(b);
    w.people[p as usize].set_brain(Some(b));
    1
}
/// A person's clothes or flesh: the bytes of `people/soft/<id>.cage` or `.flesh`.
#[no_mangle]
pub unsafe extern "C" fn sim_person_soft(h: *mut Host, p: u32, cage: *const u8, n: usize) -> u32 { crate::soft::dress(&mut (*h).world, p as usize, bytes(cage, n)) as u32 }
/// How far every point near a kind of gun is from its metal: the bytes of `guns/<name>.field`.
#[no_mangle]
pub unsafe extern "C" fn sim_gun_field(h: *mut Host, kind: u32, field: *const u8, n: usize) -> u32 { (*h).world.know(kind as usize, bytes(field, n)) as u32 }
/// Ground velocity (world x, z), heading, crouch 0..1. Standing still holds the spot where it was asked.
#[no_mangle]
pub unsafe extern "C" fn sim_person_command(h: *mut Host, p: u32, vx: f64, vz: f64, heading: f64, crouch: f64) {
    let w = &mut (*h).world;
    let moving = |v: [f64; 2]| v[0].abs() + v[1].abs() > 0.05;
    let c = w.people[p as usize].com(w).0;
    let q = &mut w.people[p as usize];
    if moving(q.cmd.vel) && !moving([vx, vz]) { q.cmd.anchor = [c.x, c.z]; }
    q.cmd.vel = [vx, vz];
    q.cmd.heading = heading;
    q.cmd.crouch = crouch;
}
#[no_mangle]
pub unsafe extern "C" fn sim_person_tone(h: *mut Host, p: u32, tone: f64) {
    let w = &mut (*h).world;
    let mut q = w.people[p as usize].clone();
    q.set_tone(w, tone);
    w.people[p as usize] = q;
}
/// Strength left in the muscles across the joint above segment `seg`, 0..1.
#[no_mangle]
pub unsafe extern "C" fn sim_person_weaken(h: *mut Host, p: u32, seg: u32, share: f64) { let h = &mut *h; if seg > 0 { h.world.people[p as usize].weaken(seg as usize - 1, share); } }

#[no_mangle]
pub unsafe extern "C" fn sim_person_body(h: *mut Host, p: u32, seg: u32) -> u32 { let h = &*h; h.world.people[p as usize].seg[seg as usize] }
#[no_mangle]
pub unsafe extern "C" fn sim_impulse(h: *mut Host, body: u32, px: f64, py: f64, pz: f64, jx: f64, jy: f64, jz: f64) { (*h).world.impulse_at(body, v3(px, py, pz), v3(jx, jy, jz)); }

/// Take hold of a body at a world point with a hand of limited strength. Returns a hold id.
#[no_mangle]
pub unsafe extern "C" fn sim_grab(h: *mut Host, body: u32, px: f64, py: f64, pz: f64, force: f64) -> u32 {
    let w = &mut (*h).world;
    w.wake(body);
    let k = &w.kin[body as usize];
    let at = v3(px, py, pz);
    let mut t = Hold::new(0, body, at, k.rot.transpose() * (at - k.x), Q::IDENTITY);
    t.k = 4000.0;
    t.c = 250.0;
    t.f_max = force;
    t.t_max = 0.0;
    w.holds.push(t);
    (w.holds.len() - 1) as u32
}
#[no_mangle]
pub unsafe extern "C" fn sim_grab_move(h: *mut Host, id: u32, px: f64, py: f64, pz: f64) {
    let w = &mut (*h).world;
    let b = w.holds[id as usize].b;
    w.wake(b);
    w.holds[id as usize].la = v3(px, py, pz);
}
#[no_mangle]
pub unsafe extern "C" fn sim_grab_end(h: *mut Host, id: u32) { let h = &mut *h; h.world.holds[id as usize].alive = false; }

/// What is under a ray: `[distance or -1, body, collider, material, px,py,pz, nx,ny,nz, person or -1, segment]`.
#[no_mangle]
pub unsafe extern "C" fn sim_ray(h: *mut Host, ox: f64, oy: f64, oz: f64, dx: f64, dy: f64, dz: f64, max: f64) -> *const f64 {
    let (o, d) = (v3(ox, oy, oz), v3(dx, dy, dz).normalize());
    let r = (*h).world.ray(o, d, max, |_, _| false);
    (*h).report(r, |r| o + d * r.t)
}

/// Slide a round-ended bar (radius, half length along its own Y) from a pose along a direction. Same answer layout as `sim_ray`;
/// the point is where the bar's centre stops.
#[no_mangle]
pub unsafe extern "C" fn sim_sweep(h: *mut Host, radius: f64, half: f64, ox: f64, oy: f64, oz: f64, qx: f64, qy: f64, qz: f64, qw: f64, dx: f64, dy: f64, dz: f64, max: f64) -> *const f64 {
    let (o, d) = (v3(ox, oy, oz), v3(dx, dy, dz).normalize());
    let shape = SharedShape::capsule_y(half, radius);
    let r = (*h).world.sweep(&shape, Pose::from_parts(o, Q::from_xyzw(qx, qy, qz, qw).normalize()), d, max, |_, _| false);
    (*h).report(r, |r| o + d * r.t)
}

fn pose(o: &mut Vec<f32>, x: V3, q: Q) { for v in [x.x, x.y, x.z, q.x, q.y, q.z, q.w] { o.push(v as f32); } }

/// Refresh every view. Call once per drawn frame, then read the pointers below.
#[no_mangle]
pub unsafe extern "C" fn sim_view(h: *mut Host) {
    let h = &mut *h;
    let w = &h.world;
    h.bodies.clear();
    for i in 1..w.bodies.len() {
        if let (Tag::Prop(d), true) = (w.bodies[i].tag, w.bodies[i].alive) { h.bodies.push(d as f32); pose(&mut h.bodies, w.origin(i as u32), w.kin[i].q); }
    }
    h.bones.clear();
    h.joints.clear();
    for p in &w.people {
        for s in 0..SEGS { pose(&mut h.bones, w.origin(p.seg[s]), w.kin[p.seg[s] as usize].q); }
        let (c, v) = p.com(w);
        h.joints.extend([c.x as f32, c.y as f32, c.z as f32, v.x as f32, v.y as f32, v.z as f32]);
        for &j in &p.joint { let j = &w.joints[j as usize]; let t = w.kin[j.a as usize].rot * (M3::from_quat(j.fa) * j.tau); h.joints.extend([t.x as f32, t.y as f32, t.z as f32]); }
    }
    h.touches.clear();
    for &i in &w.active {
        let p = &w.pairs[i as usize];
        if !p.touching { continue; }
        let f = (p.n * p.load() + p.lt) / w.rates.h;
        let at = w.kin[p.a as usize].x + p.ca_r;
        for v in [at.x, at.y, at.z, f.x, f.y, f.z, p.a as f64, p.b as f64] { h.touches.push(v as f32); }
    }
}
/// `which`: 0 bodies (stride 8), 1 bones (7 × 22 per person), 2 joints (centre of mass, its velocity, then 21 torques per person), 3 touches (point, force, a, b).
#[no_mangle]
pub unsafe extern "C" fn sim_view_ptr(h: *mut Host, which: u32) -> *const f32 { let h = &*h; [&h.bodies, &h.bones, &h.joints, &h.touches][which as usize].as_ptr() }
#[no_mangle]
pub unsafe extern "C" fn sim_view_len(h: *mut Host, which: u32) -> usize { let h = &*h; [&h.bodies, &h.bones, &h.joints, &h.touches][which as usize].len() }

/// Move everything that happened since the last poll into the event buffer; returns the number of events.
#[no_mangle]
pub unsafe extern "C" fn sim_poll(h: *mut Host) -> usize {
    let h = &mut *h;
    h.events.clear();
    for e in h.world.events.drain(..) { h.events.extend(e.pack(h.polled, h.world.rates.h)); }
    h.polled = h.world.tick;
    h.events.len() / 16
}
#[no_mangle]
pub unsafe extern "C" fn sim_events(h: *mut Host) -> *const f32 { (*h).events.as_ptr() }
/// Bit pattern of body numbers for comparing builds: 0 mass, 1..3 centre of mass, 4..6 first inertia column, 7..9 position, 10..13 rotation.
#[no_mangle]
pub unsafe extern "C" fn sim_body_bits(h: *mut Host, b: u32, k: u32) -> f64 {
    let w = &(*h).world;
    let (d, n) = (&w.bodies[b as usize], &w.kin[b as usize]);
    [d.m, d.com.x, d.com.y, d.com.z, d.inertia.x_axis.x, d.inertia.x_axis.y, d.inertia.x_axis.z, n.x.x, n.x.y, n.x.z, n.q.x, n.q.y, n.q.z, n.q.w][k as usize]
}
