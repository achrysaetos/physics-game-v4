# The pump shotgun

Caches: `pistol`. Paths: `sim/crates/gunmech/src/shotgun*`, `spec/shotgun.json`, `assets/guns/shotgun/`, `web/public/assets/guns/shotgun*`. The thread "Finish the pistol, then other guns" (branch `claude/project-thread-ih9u2k`) wrote the pistol and the carbine and is now drawing the carbine: read its README, use its trait `Mechanism`, its tools for shapes, paint and export, and talk to it before you change anything shared. It hands the shotgun over to you.

1. **The mechanism**: 12 gauge, tube magazine with spring and follower, shell stop and interrupter, lifter, twin action bars, bolt with a locking lug that holds until the hammer has fallen or the release is pressed, extractor and ejector, hammer, sear, trigger, disconnector, safety. Every part has mass, travel and springs. Every shell is a body with an elastic plastic hull. **Nothing cycles unless a hand moves the fore-end.** Short strokes, slow strokes and weak holds cause the failures they cause in life: failure to eject, double feed, a shell left on the lifter. Exact momentum balance, deterministic, `Clone`, events with a `sounds` table, sleeping when at rest like the pistol.
2. **The shot**: nine 00 pellets and a wad, each pellet a swept bullet with its own small spread, speed about 400 m/s; about 12 to 14 N s of recoil. The simulation takes pellets through `sim/src/damage.rs` like any bullet; the wad flies, slows and drops.
3. **The hands**: fore-end as a grip that moves, loading port that takes a shell from a hand, shoulder contact at the butt. List grip points and forces for "Put the pistol in simulated hands", which will teach the arms to pump and load.
4. **The model** at the pistol's standard: parkerised or blued steel, walnut or synthetic stock with real wear, shells with brass heads, crimp and print, and a readable action seen through the port. An original design without brand marks, plausible at game level, no manufacturing drawings.
Prove it with strips of one full cycle, posed from the mechanism, at 1 ms steps, and with the pistol's kinds of tests (`gunmech/tests`).

## Where it stands

Branch `claude/project-thread-bz8gsv`. Nobody holds a shotgun in the game yet. A stand does, until the hands can.

**Finished**

- The mechanism (`sim/crates/gunmech/src/shotgun/`, `spec/shotgun.json`), points 1 and 2 of the brief. `KICKS=6 cargo test --release --test kicks shotgun` in `gunmech` throws, twists and slams it 6,960 times and finds no fault.
- The gun in the world (`sim/src/gun/mod.rs`, tests in `sim/tests/shotgun.rs`): nine pellets at about 385 m/s and a wad, 15.7 N s of recoil, balanced to 0.01 %. A shell held at the port goes in (`Gun::guide_round`), and one let go there falls out. Hulls bounce by the end they land on, roll in an arc and stop. The wad drops as a piece of plastic. `play::arm(w, person, rounds, 2)` gives someone a shotgun and six shells on the belt.
- A stand that shoulders the gun, squeezes, pumps and feeds it (`sim/src/gun/stand.rs`). A take puts one up with `stands` and drives it with the acts `squeeze`, `pump` and `feed`. `web/takes/pump.mjs` is the film of it: `n=` shots, `load=` shells, `depth=0.07` for a stroke that is too short, `fine=0.001` for pictures 1 ms apart.
- The model of the gun, painted at 4096, and of the shell, the fired hull and the wad (`assets/guns/shotgun/`).

**Traps**

- The gun is long, so a texel covers 0.2 mm. Noise finer than that turns into stripes, dashes and lone dots. `TEXELS` in `finish.py` holds all noise to what the texels can show. A gun without it is painted as before.
- The painter needs 6 GB. With a browser open beside it, Linux kills one of its workers and the old pictures stay. Close the shot server first.
- Rows of single bright pixels come from hair-thin triangles. `kit.HAIR` in `parts.py` sets how thin a triangle has to be before `comb` takes it out.

**Left to do**

- The sound of the action, the hulls and the wad. The blast is done by "Make the sound carry the shot". Contacts 40 to 80 in `spec/shotgun.json` name the parts that meet.
- Firing, pumping and loading by a person. The stand gives the recoil of a stand, so every shot kicks the same. A new shell appears at the loading port of the stand, because no hand brings it.
- Seen by fresh reviewers and left for now: stock and fore-end look like two woods when one of them is in the sun, the receiver is a little boxy, the lettering on the shell heads is soft up close, the barrel shows the ceiling joists as slanted streaks.
- Smoke at the muzzle after a shot stands as hard white streaks at normal speed. That belongs to the air (`Gas::breath`).

**For the hands**

Points are under `grips` in the spec. `slide_grab` and `fore_end` move with the fore-end, whose travel is 98 mm. `rig::Pump`, `Stroke::PRACTISED` and `Thumb` are working stand-ins for the hands.

| What | Where | Force |
|---|---|---|
| Pump | `fore_end`, `slide_grab` | about 18 N of friction and up to 30 N of hammer spring, 50 to 60 N at the peak. An arm good for 140 N pumps it cleanly |
| Trigger | `trigger_pad` | about 24 N, breaks after 3 mm |
| Action release | `slide_stop_thumb` | 25 N |
| Safety | `decocker_thumb` | across the gun |
| Load a shell | `loading_port`: nose at `nose`, pointing along `arrow` | 15 to 60 N, more as the tube fills |
| Shoulder | `butt` | takes the 15.7 N s |

One pump takes about 0.28 s. A fore-end that stops short leaves the hull in the gun.
