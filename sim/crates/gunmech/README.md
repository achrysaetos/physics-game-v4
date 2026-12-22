# gunmech

The inside of the guns. Each moving part is a body with its own mass, travel, springs, friction and contacts. The world steps a gun once per 1/6000 s; inside, the parts move at 48 kHz. Nothing is on a timer: whatever happens comes from forces.

## Files

| File | What it holds |
| --- | --- |
| `core.rs` | `Core<N>`: N coordinates coupled to the frame, the solve, sleep. `Works<N>`: what one kind of gun implements. `Inputs`, `Output` |
| `guns.rs` | The trait `Mechanism` that hands and worlds use, `AnyGun`, `AnyMagazine` |
| `events.rs` | Contacts (`Hit`), parts (`Part`), the contact law, events for the sound |
| `cart.rs`, `flight.rs` | A cartridge in the gun: in the plane of the bore, then free in 3-D once it is clear |
| `walls.rs`, `feed.rs`, `magazine.rs` | Ramps, chambers, bolt faces, extractor claws, magazines and their columns |
| `shot.rs` | Powder, pressure, the bullet in the bore, primers |
| `action.rs` | Pieces that several guns share: hammers, hooks, catches |
| `pistol.rs`, `carbine/` | The guns |
| `rig.rs` | A simple hand and arm for tests and pictures. It is also the reference for how a world drives a gun |

Numbers of a gun live in `spec/<gun>.json`, in SI units and gun axes: z toward the muzzle, y up, x left, the origin on the bore at the breech face. The model scripts read the same file, so the picture and the mechanism cannot drift apart. `parts` in the spec lists the parts in the order of `Mechanism::parts`, `sounds` the contacts that make a sound, `grips` where hands go.

## Rules that keep it honest

- **Momentum.** A force on a part goes through `Core::add`, `between`, `among`, `stop` or `external`, and never straight into a velocity. `Output.force` and `torque` are then exactly what the frame owes the world.
- **Contacts never add energy** (`Hits::driven`). Each contact keeps its state from step to step under a key. For cartridges the key holds a `spot` number, so two contacts of one round must not share a number. The blocks in use are at the top of `cart.rs`.
- **Walls have ends.** A round that tumbles inside the gun can reach any surface. Give each dead end a solid block, or a hard kick will push a round into the metal.
- **Friction limits are never negative.** A limit such as "0.15 times the load" has to be clamped when the load can change its sign.
- **Order of lists.** `Hit` and `Part` numbers are used by the sound and by the view. Add new ones at the end.
- **Sleep.** A gun in which nothing moves stops stepping. It wakes when a touch changes by 0.2 N or more, or when the frame feels a jolt of 30 m/s² more than when it fell asleep. A new kind of touch belongs in `Inputs::touches`.
  Under a closed slide the pistol's column may still creep at 2 cm/s when that happens, since nobody can see it.
- **Rows.** `Works::rows` is called at the start of a base step and again whenever the parts have moved. What the forces need of the present pose (barrel, cam, hammer) is worked out there and kept in `now`. What never changes is in `Fixed`, `Shape` or `Bore`.
- **Clone and determinism.** All state is in the value, all chance comes from its own seed. The rewind of the game depends on both.

## What makes a step cheap

A pistol costs about 97,000 instructions per base step while it cycles, 16 rounds in it. The largest pieces are the column, the contacts and the solve. These save the most, and each has to stay true to what single parts would do:

- **`Bulk`.** Rounds below the taper that have come to rest on each other move as one body. Each may still give along the tube, so the column bounces as it did. The highest of them leaves when it comes near the taper. The next time the gun falls asleep they are gathered again.
- **`Touch`.** Where the rounds in the magazine bear on each other and on the tube is found once per base step (`Magazine::look`). For the eight inner steps the overlaps follow from the speeds.
- **`Clear`.** A round that stands clear of the ramp or of the magazine's mouth is not looked at again until it can have come near. This changes nothing in the motion.
- **`Core::idle`.** A catch or lever that lies on its stop is left out until something pushes it.

`cargo run --release --example pace -- 0 16 3` prints the time per base step after a shot and a number made from the place of every part in every step. When a change should not move anything, that number must stay. For instructions run it under `valgrind --tool=callgrind`. Halving the inner steps does not work: the contacts are as stiff as 48 kHz allows.

When a change does move something, compare many magazines before and after, not one: `string` with holds from 0 to 1. The pistol should lock open in 17 shots up to a hold of 0.4 and reach the rear at 11 ms and home at 47 ms in a firm hand.

## Checking a gun

```
cargo test --release                          # about a minute
KICKS=10 cargo test --release --test kicks    # ten times as many falls and knocks, about nine minutes
cargo run --release --example trace -- 0 80 1 # how the carbine's parts move through one shot
cargo run --release --example string -- 0.2 3 # a full magazine with a loose hold, shot by shot
cargo run --release --example poses -- <gun> <cycle|last|limp> out.json <ms per frame>
```

Let a new gun join `tests/kicks.rs` early. It throws a gun about in each of its states and checks that no round leaves through a wall, that nothing is faster than the knock allows, and that no number breaks. It has found faults that no shooting test showed.
