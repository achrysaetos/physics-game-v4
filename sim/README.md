# sim

One deterministic world for every rigid thing in the room: gun parts, cases, props, people. f64, fixed step, no threads inside a step. The same inputs give the same bits on native and wasm.

Axes: Y up, metres, kilograms, seconds. A person spawned with yaw 0 faces +Z with their left at +X.

## Layout

| File | What it holds |
|---|---|
| `src/math.rs` | Vector types and every trigonometric function, all through `libm` so builds agree bit for bit |
| `src/body.rs` | Bodies, colliders, mass and inertia of hulls |
| `src/grid.rs` | Broadphase for things at rest |
| `src/contact.rs` | Contact patches, bristle friction, rolling, tapered rounds against flat faces |
| `src/joint.rs` | Swing-twist joints with limits and muscles, and `Hold`, the grip with limited force and torque |
| `src/world.rs` | The step, islands, sleep, ray, sweep, hash |
| `src/scene.rs` | `spec/room.json` to colliders and props |
| `src/events.rs` | Impacts, slides, joint loads for sound and damage |
| `src/ffi.rs` | The C interface |
| `src/person/` | `def` shape file, `anatomy` masses and joint tables, `mod` muscles, `sense` what the person feels, `balance` where to put feet and weight, `policy` the learned part |
| `src/train.rs` | Many small worlds side by side for learning |
| `src/film.rs` | Plain software renderer for proof films |

## Rates

`Rates::at(hz)` sets how often each part runs. The game uses 6000 Hz: contacts found at 600 Hz, joint frames at 1500, muscles at 1000, balance at 50. Training uses 650 Hz with two solver passes.

## A person

Muscles pull towards target angles. Pull is limited per joint and direction, falls with speed, lags its order by 40 ms, tires, and scales with strength left (`weaken`) and tone (`set_tone`, 1 awake to 0 limp). A stretch reflex answers in 35 ms. `balance` sees the body 60 ms late, estimates where the fall line will be, moves pressure under the feet, bends at the hips, and steps when that is not enough. The learned policy adds to those targets and never sets a pose.

`balance.on = false` leaves a frozen posture, which topples: standing is the controller's doing.

## Calling it from Rust

```rust
let mut w = World::new(serde_json::from_str(materials)?);
let placed = scene::load(&mut w, &serde_json::from_str(room)?);
let p = person::spawn(&mut w, Arc::new(serde_json::from_str(def)?), v3(0.0, 0.0, 0.0), yaw);
w.people[p].policy = Some(Arc::new(Policy::read(net)?));
w.people[p].cmd.vel = [0.0, 1.0];            // walk
w.impulse_at(body, point, impulse);          // bullets, blast
w.people[p].weaken(joint, share);            // joint = segment - 1
w.step();
for e in w.events.drain(..) { .. }
let saved = w.clone();                       // rewind
```

`World::ray` and `World::sweep` return the first collider met. `add_prop`, `add_round`, `add_body` with `add_collider` add things; `Hold::new` pushed on `world.holds` grips.

## Calling it from C or JavaScript

Allocate with `sim_alloc`, copy bytes in, pass pointer and length.

| Call | Use |
|---|---|
| `sim_new(mats, n, room, n, hz)` | A world. Room may be empty |
| `sim_step(h, n)`, `sim_tick`, `sim_dt`, `sim_hash(h, high)` | Advance and check |
| `sim_save(h)` → slot, `sim_restore(h, slot)`, `sim_drop(h, slot)` | Rewind |
| `sim_add_person(h, def, n, kind, x, y, z, yaw)` | Person, with `spec/people/*.json` or empty for a plain one |
| `sim_person_brain`, `_command`, `_tone`, `_weaken`, `_body` | Learned part, walking, consciousness, injury, body of a segment |
| `sim_impulse(h, body, point, impulse)` | Hit something |
| `sim_grab`, `sim_grab_move`, `sim_grab_end` | Drag with limited force |
| `sim_ray(h, from, dir, max)`, `sim_sweep(h, radius, half, from, quat, dir, max)` | 12 numbers: distance (−1 for nothing), body, collider, material, point, normal, person, segment |
| `sim_view(h)` then `sim_view_ptr/len(h, which)` | 0 props, 8 floats each: id, position, rotation. 1 bones, 7 × 22 per person. 2 centre of mass, its speed, 21 torques per person. 3 touches: point, force, two bodies |
| `sim_poll(h)`, `sim_events(h)` | Events since the last poll, 16 floats each, times inside the interval |

## Checks

```
cargo test --profile quick --test core --test body
cargo run --profile quick --example shove -- POLICY OUT 6000     # pushes, table, films
cargo run --profile quick --example walk -- POLICY OUT 6000
cargo run --profile quick --example crowd                        # 500 cases, 10 limp bodies
cargo run --profile quick --example room                         # the real room with everyone in it
node tests/wasm.mjs target/wasm32-unknown-unknown/quick/sim.wasm 12000
```

`-` for POLICY runs the balance planner alone. `WHO=p02` picks the person.

## Teaching

`web/public/assets/brain.bin` holds what the body has learned, in two parts (`Skills` in `src/person/track.rs`): one network for
everything on the feet, and a small one that gets up from the floor. Both map 0.02 s old senses, what the body knows of itself and
what is asked of it to joint angles; the muscles do the rest. Everything is written in Rust and needs AVX-512 and AMX:

```
RUSTFLAGS="-C target-cpu=native" cargo build --release --example dream --example rise --example fallen --example proof
```

Practice runs in `src/batch`, a copy of the solver for sixteen bodies at a time. A model of the body's next moment is fitted to it, and
the networks improve by sending their misses back through 0.64 s of that model (`src/batch/dream.rs`).

Getting up, from motion data to the game. `clips4.bin` holds six ways to get up (CMU 77_16, 113_08, 140_01, 03, 04, 08, 09), cut to where the
movement starts, and the same 1.35 times faster:

```
dream --low --run A --clips clips4.bin --minutes 600                        # a large network that follows the clips
dream --low --run B --clips clips4.bin --from A/last.bin --riser small.net --fallen fallen.bin   # the small one, which never sees a clip
fallen brain.bin fallen.bin 300                                            # how people lie in the game after 300 falls, for --fallen
dream --low --from B/last.bin --export B/last.net && rise --run B --feet brain.bin --export new.bin
proof new.bin OUT armed down floor                                         # films and tables, all five people
```

What made it work: people push 1.5 times as hard while they get up (`ZEAL`), a body that has strayed from its clip goes on from the
nearest frame of any clip (`Lane::resume`), and lying or sitting evenly it always takes the same side, because a network that
is shown both sides does neither.

Going down is not learned. `src/person/tumble.rs` says how far hips and knees want to bend once the feet cannot catch the weight.
