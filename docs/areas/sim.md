# What in the simulation assumes one room

A survey made on 2026-12-22 at commit 955694b, read only. Line numbers are of that commit. The layout has changed since: `docs/AREAS.md` is right where they differ.

Repo `/home/user/physics-game-v4`, branch `claude/project-thread-3xtr8w`. I changed nothing in the repo. `?? assets/world/` in `git status` is not mine; it holds `fetch.py`, dated 18:03.

Items marked [M] I measured. Everything else is read from code.

## Headlines
- [M] 1500 extra static boxes in the street leave shop motion bit-identical and add about 10% to a picture.
- [M] The walker steps **down** 130–170 mm in every run. Stepping **up** 130 or 150 mm, he fell in every run. He manages up to 60 mm at 1.3 m/s or faster. A 1.2 m ramp fixes it.
- Pavement, kerb and road are **already** static solids in `spec/room.json` (x -20..-6.33, z ±12). Repeating them in an area gives double contacts.
- The shop door is static and shut, so nobody can walk out today.
- There is no kill plane for props, people, guns or specks. Only debris pieces are culled.
- Air/haze, litter height and escape planning stop at the shop walls. Sound is clamped inside the shop.
- Sound ids collide once room solids + panes exceed 900. The shop already uses 860.

## 1. Bounds, flat floor, fixed grids

| Where | What it covers | At x=-15, z=12, or ground -0.15 / +1.0 |
|---|---|---|
| `sim/src/grid.rs:4-6` `CELL 0.4; N [36,12,26]; ORG [-7.2,-0.8,-5.2]` | x ±7.2, y -0.8..4.0, z ±5.2 | Correct but slow. `cell()` clamps to edge cells, and line 46 filters by AABB (`if b.intersects(bb) { f(*id); }`). All of x<-6.8 shares column ix=0. Shop queries at x>-6.8 never touch it. |
| `sim/src/air.rs:8-10` `N [50,15,32]; ORG (-6.25,-0.25,-4.0)`, cell 0.25 | x ±6.25, y -0.25..3.5, z ±4 | No wind outside. `soak` drops smoke and dust (63: `if x < 0 \|\| … { continue; }`). `open` is mapped once (132: `if self.open.is_empty() { self.map(w); }`), so a broken shop window never opens the front. |
| `sim/src/view.rs:29-30,194`, `web/src/sim/game.ts:9` | haze fixed at 48x13x30 | No haze outside. |
| `sim/src/debris.rs:55-75` Litter `LN [312,200]; LO [-6.24,-4.0]` | shop floor at y=0 | Returns 0 outside. Lines 162 and 255 need `low < 0.13` / `low < 0.1`, so nothing heaps at +1.0. |
| `debris.rs:90` `column()` | -10..53.75 | x or z < -10 falls into bin 0. Correct, slower. |
| `debris.rs:166` `if c.x.y < -3.0 \|\| c.x.length_squared() > 2500.0 { c.alive = false; return false; }` | y>-3, radius 50 m | Fine for both areas. |
| `debris.rs:291` `if m.y - r > 1.5 { continue; }` | body parts below 1.5 m wake pieces | At ground +1.0 feet still wake them; parts above the knee do not. |
| `debris.rs:35,154` `ArrayVec<u32,8>`, overflow dropped | 8 near colliders per piece | In dense geometry the ground can be crowded out. Put ground slabs **first** in the file. |
| `sim/src/specks.rs:122` `s.pos.y < 0.05` | litter lift near y=0 only | No effect outside. |
| `sim/src/person/escape.rs:5-7` `CELL 0.2; NX 62; NZ 40` | x ±6.2, z ±4 | 54: `if flat(centre(start) - at).length() > 0.8 { return None; }`. The person hides and never runs (`instinct.rs:435`). Nobody in the shop can plan a way out. |
| `sim/src/person/balance.rs:113-120` `feel_floor` | none | Works at any height, from loaded feet. [M] Standing at x=-14: felt floor -0.150. |
| `sim/src/person/instinct.rs:684` | hands land at `balance.floor + 0.02` | Wrong hand height when falling across a kerb. |
| `sim/src/person/pickup.rs:43` | hand never below `balance.floor + 0.004` | A gun in the road cannot be picked up from the kerb. |
| `sim/src/person/mod.rs:440-458` wall sense | none, 1.7 m rays | Works, for static body 0 only. A loose car is not a wall. |
| `sim/src/ffi.rs:48-60` | one `sim_new(mats, room)` | No call adds an area later. |

- An aimed gun is noticed only within 9 m (`instinct.rs:834` `l < 9.0`).
- `aim.rs`, `shooter.rs` and `play.rs` have no room bounds.
- If an area is added after `play_new`, it must be an input-log entry or be applied to every saved key. Otherwise `seek` (`play.rs:100-112`) restores worlds without it.

**Outside `sim/`, shop bounds are assumed in:**
- `web/src/audio/index.ts:77-88`: ear held inside `room.size`.
- `sound/src/space.rs:207-208`: listener **and** source `clamp_inside`. A street shot sounds as if at the shop wall, with shop echo.
- `web/src/render/glsl/light.glsl:20` `#define OUTDOORS -6.35`: west of it, light is a flat sky term (`lighting.frag.glsl:115`).
- `web/src/render/gi.ts:9-11`: probes only inside the shop.

## 2. Static colliders
- All sit on body 0 in `World.colliders: Vec<Collider>`. The broadphase is a uniform grid, `statics: Arc<Grid>` (`world.rs:69`), plus `sleepers` and `movers`. There is no BVH.
- The grid is rebuilt whole when `grid_dirty` is set (`world.rs:304-309`), by adding or removing a collider on body 0 (152, 192).
- **A bullet scar rebuilds nothing.** It pushes `Arc<Mark3>` and `holes[c]` (`damage.rs:299-314`). Only panes rebuild: first crack removes the collider (379), standing annealed shards add or remove hulls (402-415).
- Linear scans over all colliders: `World::ray` (`world.rs:705`), `World::sweep` (720), escape `free` (`escape.rs:34`). `World::cast` uses the grid.
- Shop today: 849 solids (833 boxes, 16 hulls), 11 panes, 167 props with 261 shapes.

[M] +1500 boxes over x -26..-7, z ±16, y 0..9:

| | shop | +1500 |
|---|---|---|
| picture, 100 steps, shooter + 4 people with clothes (quieter pairs) | 6.43 / 6.44 ms | 7.07 / 6.91 ms |
| `World::cast` 20 m | 2.0 us | 2.2 us |
| `World::ray` 20 m | 93 us | 164 us |
| `World::clone` | 1.33 ms | 1.50 ms |

- [M] One person standing at (-14, 0) or (-14, 11): 18–20 us per step with or without the 1500 boxes. The clamped edge cells do not matter at this count.
- `World::ray` is worth moving to `cast`; `mod.rs:447` calls it at 50 Hz per person.

## 3. Leaving the world
- **Bullets:** below 25 m/s they become a slug piece (`damage.rs:171`). At 60 m or more from the origin they vanish with no event (172: `if p.length() < 60.0 { self.flying.push(f); }`).
- **Props, people, guns, cartridges:** no kill plane. [M] A prop dropped at x=-30 was at y=-396 after 9 s, still awake.
- **Debris pieces:** culled at y<-3 or beyond 50 m.
- **Specks:** `specks.rs:93-130` has no lower bound. [M] 8 s after 10 rifle shots at brick with no ground, 260 of 260 were still moving, lowest at y=-23. `World::busy()` (`world.rs:427`) then stays true.
- Needed: a ground slab wider than anything reachable, plus a kill plane for bodies and specks.
- Behind the back wall (x>6.23) there is no ground at all.
- [M] 10 rifle shots at brick filled the shared cloud cap (1494 of 1500, `gas.rs:15`). Worst picture 32 ms, or 80 ms with 1500 boxes. That run also hit more boxes (172 scars against 57).

## 4. Materials
- The id is the row number in `spec/materials.json`. Properties: `sim/crates/failure/src/material.rs:69-92`.

| Ids | Behaviour when hit |
|---|---|
| 0 concrete, 1 brick, 2 plaster | masonry: crater, scab off the back if thinner than 60 mm, dust; ricochet 13–15° |
| 3 drywall | board: punched hole, paper, gypsum dust |
| 4 pine, 5 plywood | timber: splinters along the grain |
| 6 steel, 7 aluminium, 11 brass, 12 lead, 13 copper | plate: dent or petalled hole, sparks on steel; ricochet from 5.5° when thin (`hit.rs:138-140`) |
| 8 tile | whole tile cracks; uses the box's two broad edges (`damage.rs:248-256`) |
| 9 tempered, 10 annealed | craze and shatter, or cracks and shards, **only as `panes`** |
| 14 polymer, 15 rubber, 16 cardboard, 17 cloth, 20 leather, 21 mineral wool, 22 kevlar, 23 shell | own strengths; 18 skin and 19 sole are for people |

- **Sheet or solid** is measured, not declared: a ray through the one struck collider (`hit.rs:166-178`). Far-face damage only if thinner than 0.5 m (316).
- `scene.rs:21-36` ignores `thick`, `cut`, `look`, `core` and `hollow`. A hollow thing must be built from thin boxes with real gaps. A car skin as 0.7–0.8 mm steel boxes works.
- A glass box in `solids` gets a punched hole and never shatters. It can stand in for a laminated windscreen.
- **No fitting id:** asphalt (today `road` is concrete with look `asphalt`), laminated glass, soil/grass, tyre (rubber is a solid block that never deflates). Stone and render can use concrete or plaster, tarpaulin cloth.

**To add one, append a row, never insert:**
1. `spec/materials.json`.
2. `material.rs`: enum, `MATERIALS: [Material; 24]`, `props()`. Without this it **panics on hit**: `damage.rs:119` `Stuff::from_index(mat as u32).expect("material row")`.
3. `sound/src/materials.rs:38-66`, by name; missing means concrete. It is compiled in (`include_str!`, 82), so rebuild the sound module too.
4. `web/src/render/glsl/common.glsl:76-99` `MAT_*` numbers, `grain.glsl:12-21` dust colours, `blockout.glsl`.
5. By name: `blockout.ts:22`, `gi.ts:14` HUE, `world.ts:45-49` CORES, `assets/room/layout.py:62-64`.

The id is also packed as `kind + 16 * mat` in grains (`view.rs:148`), and in events and clouds.

## 5. Merging area files
**Concatenation works for physics.**
- [M] With area solids placed after shop solids and before panes, `World::hash()` (poses and velocities of all bodies) is identical at rest and 1 s after a rifle shot in the shop. The same holds with area solids after all props, or after everything.
- That was solids only; area props and panes were not tested.
- Relative collider order is what counts, so always append.

**If you call `scene::load` twice instead,** `Tag::Prop(i)` (`scene.rs:111`) and `add_pane(w, i, c)` (97) restart at 0 and need an offset.

**Keyed by index:**
- *Props:* `Tag::Prop` index → `bodyMeshes: room.props.map(p => p.mesh)` (`game.ts:42`), `engine.props()` (`engine.ts:89-93`), sound `setProps` (`audio/index.ts:126`), scars, blood.
- *Panes:* view order (`view.rs:188`), glass (`glass.ts:83-90`), sound (`audio/index.ts:149-151`), SHATTER/CRAZE idA (`damage.rs:382,432,437`). Shop panes are 0–10.
- *Solids:* only in sound. `solid_at` returns the index in solids then panes and uses it as the voice id. It shares one key space with `900 + pane` (`score.rs:700`) and `1000 + mat` (210). **Past 900 entries these collide and a surface rings as another.** Raise the offsets or do not send area solids.

**Keyed by position, so street panes at x<-6 count as the shop front:**
- `sun.ts:39` stretches the shop's sun shadow map over them.
- `renderer.ts:362` counts them as window in bounced light.
- `glass.ts:89` (`p.pos[0] < -5.5`) gives them the shop's dirt film.

**Keyed by `cut`:**
- `cut` groups are lowered by the camera (`renderer.ts:432-460`), using shop size. Leave area solids `cut: null`, or they are sliced with the shop wall.
- `cut: 'partition'` also feeds `renderer.ts:420` and `gi.ts:79`.

**Keyed by id string:** I found only the art scripts (`assets/room/art.py`, `check.py`, which needs unique ids).

**Other shop-only parts:**
- `size`, `sun` and `spawns` come from the shop file.
- `world.ts:63` loads only `room/room.glb`, `props.glb` and `room/light/`.
- Sound wall absorption samples solids within 0.15 m of the shell (`room.rs:413-437`), so area walls touching the shop change its ring.

**Already in `room.json`:**
- `pavement`: x -9.0..-6.33, top -0.02.
- `kerb`: x -9.15..-9.0, top -0.02.
- `road`: x -20..-9.15, top -0.15. All three span z ±12, and the drop is 130 mm.
- The area should only extend beyond them, or the shop's must be left out when it loads.
- The door is static solids (`west_leaf_*` at x -6.103) plus `pane_door`; the doorway is z -0.80..0.10. `scene.rs` has no hinges.

## 6. Rewind
- `World` derives Clone (`world.rs:41-86`); `colliders` is a deep copy, 248 B each [M]. Shapes, vertices, planes and the static grid are Arc-shared.
- One save every 0.1 s, 103 kept (`play.rs:11-12`, clone at 87).
- +1500 colliders costs 0.37 MB and about 0.17 ms per save, so about 38 MB over the full history. Putting statics in an `Arc<Vec>` would remove it.

## 7. Learned walker
- **Senses** (`sim/src/person/track.rs:48-70`): pelvis height over the felt floor, tilts, speeds, joint angles, loads on feet, toes, hands and shanks. It has no height map and no look-ahead, and gets this 60 ms late. A kerb is felt only once a foot loads on it.
- **Training floor is always flat:** the gym's plane 0 is y=0 (`sim/src/batch/mod.rs:292`), and `train.rs` uses one flat box. The only stair test drops a limp body (`tests/falls.rs:72`). I found no notes on walking stairs.

[M] Shooter with `brain.bin` and pistol on a bare floor with one step, 6 runs each:

| Step | 0.6 m/s | 1.3 | 1.45 (game walk) | 2.6 (hurry) |
|---|---|---|---|---|
| down 130 mm | 6/6 up | 6/6 | 6/6 | 6/6 |
| down 150 / 170 / 300 mm | – | – / 6/6 / 5/6 | 6/6 / – / – | – |
| up 40 mm | – | 6/6 | – | 6/6 |
| up 60 mm | 3/6 | 6/6 | 6/6 | – |
| up 80 / 100 mm | – | 2/6, 1/6 | – | – |
| **up 130 mm** | **0/6** | **0/6** | **0/6** | **0/6** |
| up 150 mm | – | – | 0/6 | – |

- That is with the player's balance help. Without it, at 1.3 m/s: down 130 6/6, up 50 6/6, up 130 0/6.
- Ramp up 130 mm at 1.45 m/s: 0.15 m and 0.3 m long 0/6, 0.6 m 5/6, **1.2 m 6/6** (also 6/6 at 0.6 and 2.6 m/s).
- So he can leave the pavement but not get back on. Use a collision-only ramp of about 1.2 m or a dropped kerb, or train on steps.
- The +1.0 m yard needs a ramp too. By slope (130 mm over 1.2 m) that is about 9 m; I did not test a climb that long.

## 8. Native time [M]
- `--profile quick` builds in 49 s cold. Default scene (shooter + 4 people, brain and clothes, 281 bodies, 1245 colliders), idle:
  - **64 us per base step, 6.4 ms per picture** of 100 steps with saves included, on a quieter machine.
  - 94–114 us and 9.4–11.4 ms while others were using the cores.
- `view.fill` takes 0.44–0.80 ms. One person alone in the room takes 18–26 us per step.
- I did not measure the browser build.
