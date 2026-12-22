# What in the art pipeline is made for the shop

A survey made on 2026-12-22 at commit 955694b, read only. Line numbers are of that commit. The layout has changed since: `docs/AREAS.md` is right where they differ.

Read-only: I changed nothing in the repo. "Measured" means run today with other agents on the machine, so CPU-seconds are more reliable than wall time.
- During my 18:03 run the kernel killed a process for lack of memory. My outputs all finished, so it may have been another agent's.
- `assets/world/{site_plan,street,yard,concept,fetch}.py` (untracked) appeared while I worked. Sections 3, 5 and 6 use them.

## Most important
1. **Only 0.88 MB of the 150 MB is left** (149,116,360 bytes used). Running the existing `assets/people/build/pack.mjs` on `room.glb` and `props.glb` saves 8.24 MB with no loss (`room.glb` unpacked and compared: every attribute and index equal).
2. **Hidden faces ruin the light map.** `street.build()` drawn naively has 5,728 m² of box faces and gets 20 texels/m. The room gets 66.6.
3. **Wall textures will not line up on turned fronts.** `Art.box` gives every turned box its own local UV and a random offset (art.py:55). 534 of the street's solids are turned.
4. **Two street solids cut the sun that enters the shop.** Of the sun rays through the shop windows, `own_fascia` blocks 3.0 % and `skip_rimside1` 0.7 %. The side street itself is clear.

## 1. Solid to mesh
**Path**
- `layout.build()` (687) returns `Room` with solids, panes and props.
- `art.build_room()` (351) has hand-written functions that claim solids by id with `take`/`like` (37-38) and draw them. Anything unclaimed stops the build: `raise SystemExit(f'not drawn: {left}')` (354).
- `Bag.merged()` (meshlib:31) → `lightmap.unwrap` → `export.room`.
- There is no automatic path from solid to mesh.

**Rules**

| Topic | Where | What happens |
|---|---|---|
| Bevel | meshlib:51-60 `rbox` | Six separate charts, `b = min(bevel, h.min()*.45)`, rounded normals. Default 2 mm, `seg=1`. `div` subdivides, `skip` drops faces |
| Chips, edge wear | – | Not automatic; wear is painted. Real geometry only on the column corners (art:166-168), plaster edges (120-130), brick relief from `/tmp/room/build/brick_h.npy` (100-105) |
| Unique UV | art:17, 49 | If `look.plane`: `plane_uv` projects world position on `LY.PLANES` |
| Tiling UV | art:20, 55 | `flat_uv` in world metres / `rep`. Turned boxes and 7 named looks use local position plus a random offset |
| Grain UV | art:51-54 | Hard-coded list of 8 look names |
| Timber | art:25-31 | Hard-coded atlas, 11 boards of 2.4 × 0.1 m |
| Lettering | meshlib:11 `PRINTED` | Un-mirrored |
| Tint | meshlib:26, export:40, 58 | Vertex colour / `TINT_MAX` 1.6, 8 bit, clips above 1.6. `wood()` jitters by hash of id (60-62) |
| Cut groups, joining | meshlib:28, export:63 | Bag key `(cut or 'none', look)`; one node `cut__look` with one primitive |
| Quantisation | export:38-45 | Welds; float32 position and uv0, int16 normal, uint16 uv1, uint8 colour |
| Meshopt | – | Not used for room or props. The loader already decodes it (web/src/render/art.ts:7) |
| LOD | web/src/render/lod.ts:20 `coarsen` | Made at load in the browser. Level is picked from the bounding sphere of the whole node (renderer.ts:679-692) |

A street-wide node always contains the camera and would never coarsen. Split street nodes into cells of about 8 m.

**Reusable as is**
- layout: `sun_dir`, `quat`, `qmul`, `qmat`, `align_y` (25-58), class `Room` (84), `bx`, `cy`, `_wob`, `_r`, `dump`.
- art: class `Art` (34-71; a foreign layout object works), `hash_`, `timber_uv`, `flat_uv`.
- All of meshlib; `lightmap.charts` and `unwrap`; `export.Glb`; `props_art.Prop` with `loft` (22-39).

**Shop's numbers baked in**
- layout: `walls`, `window`, `shop_door`, `structure`, `partition`, `glass_partition`, `landing`, `exterior`, `props`, `bench_items`, `spawns`, `north_plaster`, `tile_rows`, `PLANES`; `spec()` writes size, sun and spawns (707-709).
- art: every function from `floor` (82) to `street` (344). `prism_board` (269) is nearly general, but fixed to timber and cut None.
- props_art: `LAY` (311), `library` (314), `place` (326; parked car at -10.75, -.15, -2.6), `CACHE`, `ALPHA`.
- `check.py` runs on import, reads only `room.json`, and tests the lane and floor sun.

**Missing or risky**
- No general mesher for convex hulls. The street has 37 (road, footways, kerbs, roofs).
- `Face.wall` cuts a wall into rows; bevelled pieces will show seams. Use `bevel=0`.
- `art.rng` (14) is one shared generator, used only for the kerb tint (346). `build_room()` twice in one process gives different meshes (hash ccd1afbca590, then ba6601e9f87b). Move it inside `street()`; the first build stays identical.

## 2. Looks
**Fields** (looks:9-10): `tex, mat, core, plane, rep, detail=(map, metres per repeat, strength), n, color, rough`, plus `double`, `alpha`.
- Detail repeats across uv0 are size / metres (`detail_repeat`, 63).
- The four detail maps are painted at paint:717. The renderer has the same four names hard-coded (world.ts:72).

**New tiling look**
1. Scan id in `fetch.py` (5, 15) and `assets/LICENSES.md`.
2. `@job` painter: `Surf(W, H, ppm, seed)` … `S.save(name, q)`. Writes `_d` at q, `_n` at q+4, `_o` at q-6, WebP (texlib:146-153).
3. A `LOOKS` row with `rep=(W, H)` equal to the `Surf`.
4. If it has grain or needs a random offset, add the name to the tuples at art:51 or 55.
5. New core: `layout.CORE` (62), `looks.CORES` (56) **and** `CORES` in world.ts:46-51. New detail map: also world.ts:72.
6. `mat` must be one of the 24 in `spec/materials.json`. There is no asphalt, stone, stucco, soil or plant.
7. Paint, export, bake (albedo enters the bounce).

**New unique look:** the same, plus a `PLANES` row (origin, u, v, W, H), `plane=` in the look, and `S, X, Y = plane(name, ppm, seed)` (paint:133).

**Texture faults a street would show**
- `ext_brick` paints 2.4 m but `rep` says 3.15 (paint:542, looks:18). Bricks come out 31 % too big, with a seam. The shop's own front uses it.
- Most "tiling" sets do not tile, because `S.n` noise and `hexed` are not periodic. Edge jump against normal neighbour difference (1 = no seam), u / v:

| Set | u / v |
|---|---|
| asphalt | 1.1 / 1.1 |
| pavement | 3.2 / 2.6 |
| ext_brick | 4.3 / 3.8 |
| railing | 5.3 / 2.4 |
| cream_painted | 8.0 / 3.5 |
| beam | 33 / 19 |

- Fixing these changes the shop's files, so make new street looks with a wrapping noise.

## 3. Bake
**How it works**
- **Packing** (lightmap:5-24): one rectangle per chart, tallest first on shelves, 2048², 2-texel gutter, density found by bisection. Weight scales a chart's sides.
- **Density now:** 5,834 charts, 66.6 texels/m at weight 1; floor 90, outside brick 20-33, pavement 8.0, asphalt 5.3.
- **World** (scene:93-101): `urban_street_04.hdr`, radiance clipped at 12 to remove its sun, scaled to 9 klx horizontal, turned so its sun azimuth matches.
- **Sun** (scene:104): 52 klx, 4300 K, 0.53°. That is 9.5 klx on the ground and 50.5 klx on a west wall.
- **Direct sun excluded** (bake:59-62): `SC.sun(not direct)`. The sky pass bakes DIRECT with the sun off; the bounce pass bakes INDIRECT with it on.
- **Samples:** sky 48, bounce 128, 10 bounces, clamp 60, 4 threads.
- **Finish:** `smooth` on flat neighbours, `spread` 6 texels, OpenImageDenoise without guides, EXR half float DWAA.
- **Grid** (115-129): 24×7×15 probes at 0.5 m, 32 directions each, 512 + 2000 samples, 9 coefficients.
- README is stale where it says wall tops hold light "with the ceiling lifted off". Commit 2080f0f removed that pass.

**Already right for outdoors:** sun bounce onto facades needs no change. Rough block-out test, klx, sky + bounce:

| Surface | Sky | Bounce |
|---|---|---|
| Pavement by the shop | 5.1 | 1.4 |
| Shop front | 7.3 | 2.1 |
| Neighbours' fronts | 7.1 | 0.9 |
| Opposite fronts | 2.3 | 1.0 |

**Must change**
- `static_scene()` (65) takes groups, panes and neighbours. Add the shop as an unselected object: it blocks and bounces but is not baked.
  - Leave out `none__pavement`, `none__asphalt` and `none__concrete_cast` (kerb only).
  - The yellow line and the manhole are inside the mixed nodes `none__plastic` and `none__metal_plain`.
- `inside()` (103) handles boxes and one hull, by the id `'column'`. It needs all hulls.
- `smooth()` (84) has its reach fixed for 66 texels/m: `(.024 * hop * 2.9)`. Use about `1.6 / density`, or it does almost nothing at 20-37 texels/m.
- `pane_mesh` (scene:84-90) knows only `glass_w` and `glass_p`.
- `mesh()` marks upward faces above 3.2 m as `Top`, and they glow in stills (scene:80, 59). Turn off outdoors; the bake is not affected.
- **Grid:** 0.5 m over 20 × 10 × 32 m is 51,200 probes and 5.5 MB. Use 1 m: 6,400 probes, 0.69 MB. The renderer has `GI_CELLS = [24, 7, 15]` fixed (gi.ts:9).
- **Hidden faces:** drop faces against other solids, house backs and interiors. With 200 m² facade at weight 1, ground at 0.5 and small parts, expect about 75 texels/m on facades and 37 on ground.
- **Sky:** the HDRI holds its own houses up to about 30° either side of a road toward the sun. Only 9 % of its horizontal light comes from below 20°, so building over it costs little. `street.webp` is 1024 px wide, too soft for a sky seen directly.

**Sun corridor** that must stay open (from the window glass, y / z):

| x | y | z |
|---|---|---|
| -15 | 2.20..4.55 | -1.88..4.69 |
| -20 | 3.14..5.49 | -1.09..5.49 |
| -26 | 4.27..6.62 | -0.14..6.44 |

A 9.5 m house at x=-20.65 shades our side up to about 6.8 m. Only the corridor is sunlit at ground level.

## 4. Time

| Step | Room | Street estimate |
|---|---|---|
| Fetch | 4 min (README) | same order |
| Layout, mesh, unwrap | 1.4 + 3.6 + 0.2 s measured | under 10 s; 300k triangles of boxes took 1.6 s |
| Export, pack | 6 s (README), about 1 s each | same |
| Scans | 1 min (README) | 1 min |
| Paint | 15 min (README), one thread | 10-12 min on one core, 4-5 min as 3 processes |
| Grid | 3 min 56 s | 4-5 min at 1 m on free cores, 12 at the recorded rate; 40-100 min at 0.5 m |
| Map 2048² | 16 min 54 s | 4-5 min free, 12 recorded, plus 65 s smoothing |

- Room bake times are from `/tmp/room/bake.log`, on 2 threads. README says 15 min for grid and map on 4 cores.
- **Painter rates measured:** 8.5-13 s per megapixel for layered surfaces, 1.2-8.5 s for a 1024² set.
- **Memory:** the floor painter at half size peaked at 1.2 GB, so about 5 GB at full size. Keep surfaces under 5 Mpx if running in parallel.
- **Outdoor bake cost measured:** 2.4 µs CPU per sky sample, 1.8 µs per bounce sample.
- **Whole street build: about 15 min on four free cores, 30-40 min on a shared machine.**

## 5. File plan
Python imports are flat, so no area file may be called `layout`, `art`, `looks`, `paint`, `scene`, `bake`, `export`, `check` or `scans`. `assets/world/fetch.py` already shares its name with the room's.

```
assets/world/site_plan.py            shared axes, Face (exists)
assets/world/area.py                 Area(id, layout, out, tmp, tex_dirs, grid, atlas, glass, neighbours)
assets/world/build.py <area> [spec|paint|mesh|bake|check]
assets/world/street/street_layout.py    from street.py
assets/world/street/street_looks.py     PLANES.update, LOOKS.update (as props_art:14 does)
assets/world/street/street_paint.py     own JOBS; imports plane, tone, enamel, paint_coat, pane_dirt …
assets/world/street/street_art.py       build(layout) -> Bag, own rng
assets/world/street/street_props.py
-> spec/street.json, web/public/assets/street/{street,props}.glb, tex/, light/
```

**Smallest edits to `assets/room/*`** (defaults keep the shop's output identical)

| File | Edit |
|---|---|
| layout:702 | `spec(R, size=None, spawn=None)` |
| art:14 | `rng` into `street()` |
| art:51, 55 | Name tuples become module sets that areas extend; add a `frame` argument so turned walls use face coordinates; add `Art.hull()` |
| lightmap:16 | `unwrap(groups, size=SIZE)` |
| export:25, 61, 67 | Texture prefix (`../room/tex/` for shared sets); `room(groups, uv1, out, name)`; `props(lib, out, lay)`; split nodes by cell |
| texlib:7-8, 22 | `scan()` searches a list of roots. `save()` already reads `OUT` at call time |
| paint:646, 716 | Use `texlib.OUT`; the star import copied the old value |
| scene:26, 80, 84, 143 | Texture folder list, `top=` limit, glass table, `build(layout=…)` |
| bake:65, 94, 103, 115 | `static_scene(groups, panes, near)`, samples, `inside(P, solids)`, reach from density. `OUT`, `TMP`, `CELLS`, `ORIGIN`, `STEP` can be set from outside |
| props_art:50, 82, 314, 326 | `lay` and `cache` parameters |
| scans:71 | `main(scans, dl, cache, tex, out)` |
| check | Wrap in `main(path, shop=True)` |
| fetch | None; setting `DL` from outside works |

Never re-export or re-bake the shop.

## 6. Sizes
**How the 150 MB is counted.** CONTRACTS.md:12: "Total runtime assets stay under 150 MB, no single file above 25 MB."
- In practice it is decimal bytes of everything in `web/public/assets`, including `sim.wasm` and `brain.bin`.
- This agrees with docs/briefs/shotgun.md:28: 154.7 MB with the 5.5 MB shotgun, which is not on this branch.
- BRIEF.md has no size limit, so the lead can raise it or count areas separately.

| Part | MB |
|---|---|
| Room textures (227 files; base 20.3 with detail maps, normal 12.9, ORM 7.4) | 42.06 |
| `room.glb` 11.24 + `props.glb` 7.14 | 18.38 |
| Room light | 4.32 |
| People (GLB 46.49, soft 5.56, tex 1.22) | 53.27 |
| Guns | 23.34 |
| `brain.bin` 4.71, `sim.wasm` 2.65, audio about 0.35, sky 0.04 | 7.75 |
| **Total, 264 files** | **149.12** |

**Ten largest, MB:** carbine.glb 12.14, room.glb 11.24, pistol.glb 8.37, p01 8.33, p05 8.29, p02 7.73, p04 7.52, shooter 7.45, p03 7.17, props.glb 7.14.

**Formats:** room WebP quality 80-88 (`_n` +4, `_o` -6); people WebP 90 embedded; guns AVIF 4:4:4 embedded; light EXR half DWAA.

**Pack test, MB**

| File | Now | Lossless | `POSITION=17 TEXCOORD_0=16` (props 16 / 15) |
|---|---|---|---|
| room.glb | 11.24 | 5.70 | 4.71 (worst position error 0.12 mm) |
| props.glb | 7.14 | 4.44 | 3.62 |

**Re-encoding, 4 pictures sampled:** WebP 75 is 23-48 % smaller, at 31-36 dB against today's files. AVIF gives little over WebP at equal error.

**Street package, estimate**

| Part | Same settings, MB | Lean, MB |
|---|---|---|
| 40 tiling sets, about 8 of them at 2048² | 25-32 | 14-18 |
| 200 m² unique facade (341 px/m; lean 256 px/m at q75) | 5-18 | 2-7 |
| Mesh, 300k triangles | 8.9 | 3.7-4.5 packed |
| Light map + 1 m grid | 4.7 | 4.7 |
| Props | 4-6 | 3 |
| **Total** | **48-70** | **27-37** |

- Your layout names 43 looks, 39 of them not in `LOOKS`. One enamel set tinted per vertex could serve the six `paint_*` looks.
- 700 m² of ground cannot be unique: at 341 px/m it is 81 megapixels. Tile it and add decals.
- Packing the shop frees 8-10 MB. Even a lean street then goes past 150, so the limit must rise or the room, people or guns must be re-encoded.
