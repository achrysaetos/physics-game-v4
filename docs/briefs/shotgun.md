# The pump shotgun

Caches: `pistol`. Paths: `sim/crates/gunmech/src/shotgun*`, `spec/shotgun.json`, `assets/guns/shotgun/`, `web/public/assets/guns/shotgun*`. The thread "Finish the pistol, then other guns" (branch `claude/project-thread-ih9u2k`) wrote the pistol and the carbine and is now drawing the carbine: read its README, use its trait `Mechanism`, its tools for shapes, paint and export, and talk to it before you change anything shared. It hands the shotgun over to you.

1. **The mechanism**: 12 gauge, tube magazine with spring and follower, shell stop and interrupter, lifter, twin action bars, bolt with a locking lug that holds until the hammer has fallen or the release is pressed, extractor and ejector, hammer, sear, trigger, disconnector, safety. Every part has mass, travel and springs. Every shell is a body with an elastic plastic hull. **Nothing cycles unless a hand moves the fore-end.** Short strokes, slow strokes and weak holds cause the failures they cause in life: failure to eject, double feed, a shell left on the lifter. Exact momentum balance, deterministic, `Clone`, events with a `sounds` table, sleeping when at rest like the pistol.
2. **The shot**: nine 00 pellets and a wad, each pellet a swept bullet with its own small spread, speed about 400 m/s; about 12 to 14 N s of recoil. The simulation takes pellets through `sim/src/damage.rs` like any bullet; the wad flies, slows and drops.
3. **The hands**: fore-end as a grip that moves, loading port that takes a shell from a hand, shoulder contact at the butt. List grip points and forces for "Put the pistol in simulated hands", which will teach the arms to pump and load.
4. **The model** at the pistol's standard: parkerised or blued steel, walnut or synthetic stock with real wear, shells with brass heads, crimp and print, and a readable action seen through the port. An original design without brand marks, plausible at game level, no manufacturing drawings.
Prove it with strips of one full cycle, posed from the mechanism, at 1 ms steps, and with the pistol's kinds of tests (`gunmech/tests`).

## Where it stands (paused on 2026-12-22)

Cal put the pistol and the people first, so this work stopped part way. It is on branch `claude/project-thread-bz8gsv`. Nobody holds a shotgun in the game yet, and nothing there needs one.

**Finished**

- The mechanism (`sim/crates/gunmech/src/shotgun/`, `spec/shotgun.json`), points 1 and 2 of the brief. `cargo test --release` in `gunmech` passes for all three guns.
- The gun in the world (`sim/src/gun/mod.rs`, tests in `sim/tests/shotgun.rs`): nine pellets at 385 m/s and a wad, 15.7 N s of recoil, balanced to 0.01 %. A shell held at the port goes in (`Gun::guide_round`), and one let go there falls out. Hulls bounce by the end they land on, roll in an arc and stop. The wad drops as a piece of plastic. `play::arm(w, person, rounds, 2)` gives someone a shotgun and six shells on the belt.
- The shape of every part of the gun, the shell, the fired hull and the wad (`assets/guns/shotgun/`).
- The paint of the shells (`round12.glb`).

**Left to do**

1. A few violent cases still go wrong. `KICKS=6 cargo test --release --test kicks shotgun` in `gunmech` finds 5 faults in 6,960 cases; the normal run finds none. In `shotgun_open` seed 227 throws a shell too fast. In `shotgun_mauled` seeds 210 and 395 do the same, and seeds 473 and 650 leave a shell inside the steel.
2. The paint of the gun is a first coat at 2048 (`finish.py`). In `walnut` the dents look like drops of water: take them out. The worn upper edge of the fore-end is one flat pale band. The stock is duller than the fore-end. The sides of the receiver are bare.
3. `blued` shows slanting stripes on the barrel and patches of dashes on the receiver. `noise.streaks` makes lines finer than a texel there (0.4 mm at 2048, 0.2 mm at 4096), so give it fewer octaves.
4. A row of dots runs along the stock. They are single wrong texels in the bake of the rounded normals (`bev` in `common/build.py`), along one line of the mesh. Replace lone texels that disagree with all their neighbours in `common/paint.py`, or clean the mesh as `kit.comb` does.
5. Bake at 4096. With the two shotgun files (5.5 MB) all runtime art is 154.7 MB and the limit is 150, so save elsewhere first. The shapes alone take 2.6 MB. The stock and the fore-end have 30,000 triangles each and need far fewer.
6. Nobody has listened to it. The sound engine has a 12 gauge blast, pump sounds and hulls, picked by the names under `sounds` in the spec. Aim for a pump of 2 to 6 kHz with two or three knocks at the rear and two at the front 8 to 12 ms apart, and a hollow 1.3 kHz knock for a hull on concrete.
7. The renderer draws the wad (`bullet:whole:185` in `web/src/render/world.ts`), but no picture of it has been looked at. `sim.wasm` on this branch is older than this code.
8. The proof: strips of one cycle at 1 ms (`pictures.py shotgun OUT strip 1ms`), of the last shot, of a short stroke and of loading. Then fresh reviewers. `examples/poses.rs` lets a hull that has left the gun fly without contact, so in the strips its mouth swings through the receiver at about 200 ms. In the game the two collide, so take those moments from the game.
9. The arms cannot pump or load. The next section has what they need.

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

**To pick it up**

Merge the lead's branch, then run `cargo test --release` in `sim/crates/gunmech` and `cargo test --release --test shotgun` in `sim`. For the model, read `assets/guns/README.md` and run `make.sh shotgun /tmp/shotgun 2048`. Pictures of the first coat are in `/mnt/project-files/proof/shotgun/`. The script that writes the lists of parts, sounds and hulls in the spec is `/mnt/project-files/build/shotgun/lists.py`.
