//! C interface for the AudioWorklet. One engine per instance, plain numbers only.

use crate::engine::{Engine, EVENT};
use crate::score::contact_named;

pub struct Handle {
    engine: Engine,
    scratch: Vec<f32>,
    text: Vec<u8>,
    left: Vec<f32>,
    right: Vec<f32>,
}

fn at<'a>(h: *mut Handle) -> &'a mut Handle {
    // SAFETY: the host passes back the pointer `sound_new` returned and calls from one thread.
    unsafe { &mut *h }
}

#[no_mangle]
pub extern "C" fn sound_new(seed: u32, sample_rate: f32) -> *mut Handle {
    Box::into_raw(Box::new(Handle {
        engine: Engine::new(seed as u64, sample_rate.clamp(16_000.0, 192_000.0)),
        scratch: Vec::new(),
        text: Vec::new(),
        left: vec![0.0; 4096],
        right: vec![0.0; 4096],
    }))
}
#[no_mangle]
pub extern "C" fn sound_free(h: *mut Handle) {
    // SAFETY: as in `at`; the host drops its pointer after this call.
    drop(unsafe { Box::from_raw(h) });
}
/// Room for `n` bytes of text; write there, then call the function that reads it.
#[no_mangle]
pub extern "C" fn sound_text(h: *mut Handle, n: usize) -> *mut u8 {
    let h = at(h);
    h.text.resize(n, 0);
    h.text.as_mut_ptr()
}
/// Room for `n` events of 16 floats.
#[no_mangle]
pub extern "C" fn sound_events(h: *mut Handle, n: usize) -> *mut f32 {
    let h = at(h);
    h.scratch.resize(n * EVENT, 0.0);
    h.scratch.as_mut_ptr()
}
/// Reads the text buffer as `spec/room.json`. Returns 0 on success.
#[no_mangle]
pub extern "C" fn sound_set_room(h: *mut Handle) -> i32 {
    let h = at(h);
    match std::str::from_utf8(&h.text).map_err(|e| e.to_string()).and_then(|t| h.engine.set_room(t)) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
/// Reads the text buffer as the `area.json` of a place beside the shop, or the parts of it that sound: `sound`, `solids`,
/// `panes`, `props`. Places are opened in order, `slot` 0 first, after the room. Returns 0 on success.
#[no_mangle]
pub extern "C" fn sound_set_area(h: *mut Handle, slot: u32) -> i32 {
    let h = at(h);
    match std::str::from_utf8(&h.text).map_err(|e| e.to_string()).and_then(|t| h.engine.set_area(slot as usize, t)) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
#[no_mangle]
pub extern "C" fn sound_set_people(h: *mut Handle, n: f32) {
    at(h).engine.set_people(n.clamp(0.0, 40.0));
}
#[no_mangle]
pub extern "C" fn sound_set_pane(h: *mut Handle, i: u32, broken: u32) {
    at(h).engine.set_pane(i as usize, broken != 0);
}
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn sound_set_listener(h: *mut Handle, px: f32, py: f32, pz: f32, fx: f32, fy: f32, fz: f32, ux: f32, uy: f32, uz: f32) {
    at(h).engine.set_listener([px, py, pz], [fx, fy, fz], [ux, uy, uz]);
}
/// Ties body `id` in the events to prop `prop` of the room file, or of the places after it. Without it, mass and
/// material decide what a body sounds like. Returns 0 on success.
#[no_mangle]
pub extern "C" fn sound_set_prop(h: *mut Handle, id: i32, prop: u32) -> i32 {
    let e = &mut at(h).engine;
    let Some(known) = e.prop(prop as usize).copied() else { return 1 };
    e.known.insert(id, known);
    e.whats.clear();
    0
}
#[no_mangle]
pub extern "C" fn sound_set_person(h: *mut Handle, id: i32, height: f32, mass: f32, female: u32) {
    at(h).engine.persons.insert(id, (height, mass, female != 0));
}
/// Names contact `contact` of gun `gun` (-1 for all guns) from the text buffer.
#[no_mangle]
pub extern "C" fn sound_set_gun_sound(h: *mut Handle, gun: i32, contact: i32) {
    let h = at(h);
    let c = contact_named(std::str::from_utf8(&h.text).unwrap_or(""));
    h.engine.gun_sounds.insert((gun, contact), c);
}
/// Queues `n` events from the event buffer, polled over simulated [t0, t1].
#[no_mangle]
pub extern "C" fn sound_push(h: *mut Handle, n: usize, t0: f64, t1: f64) {
    let h = at(h);
    let n = (n * EVENT).min(h.scratch.len());
    h.engine.push(&h.scratch[..n], t0, t1);
}
#[no_mangle]
pub extern "C" fn sound_set_time_scale(h: *mut Handle, s: f32) {
    at(h).engine.set_time_scale(s);
}
#[no_mangle]
pub extern "C" fn sound_set_volume(h: *mut Handle, v: f32) {
    at(h).engine.set_volume(v);
}
#[no_mangle]
pub extern "C" fn sound_reset(h: *mut Handle) {
    at(h).engine.reset();
}
/// Renders up to 4096 stereo frames into the left and right buffers.
#[no_mangle]
pub extern "C" fn sound_render(h: *mut Handle, n: usize) {
    let h = at(h);
    let n = n.min(h.left.len());
    h.engine.render(&mut h.left[..n], &mut h.right[..n]);
}
#[no_mangle]
pub extern "C" fn sound_left(h: *mut Handle) -> *const f32 {
    at(h).left.as_ptr()
}
#[no_mangle]
pub extern "C" fn sound_right(h: *mut Handle) -> *const f32 {
    at(h).right.as_ptr()
}
#[no_mangle]
pub extern "C" fn sound_voices(h: *mut Handle) -> u32 {
    at(h).engine.stats.voices as u32
}
#[no_mangle]
pub extern "C" fn sound_dropped(h: *mut Handle) -> u32 {
    at(h).engine.stats.dropped as u32
}
