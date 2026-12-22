# Notes for drawing the street: every place in the renderer that assumes one room

A survey made on 2026-12-22 at commit 955694b, read only. Line numbers are of that commit. The layout has changed since: `docs/AREAS.md` is right where they differ.

Repo HEAD 955694b, read only, nothing modified. Paths are relative to `web/src/render/` unless absolute.

- **Tags:** [M] measured, [C] calculated from the code's own formulas, [E] estimate.
- **P** = the point (-15, 0, 12).
- **Limits:** all timings are SwiftShader; no real GPU was measured. Sampler counts were taken with art off, except surface, which was counted from the source.

## 0. A site plan already exists and changes some answers

`assets/world/{site_plan,street,yard}.py` is untracked and not mine. I ran its `build()` without writing files. [M]

- **Street:** 1650 solids, 195 panes, 10 props. Extent x -33.96..2.07, y -0.40..12.75, z -17.4..17.0, which is larger than the brief's -26..-6.
- **Street cut names:** `opposite_n` 577, `opposite_s` 406, `terrace_n` 294, `terrace_s` 167, `ceiling` 119, `west` 12, null 75.
- **Yard:** 33 solids, 0 panes, 8 props. Cuts `yard_n`, `yard_e`, `yard_s`, `east`. The passage z ..6.4 leads there.
- **Sun:** a side street of half-width 5.1 m from (-18.3, 3.17) runs straight at the sun. I cast 800 rays from the shop-front panes toward the sun; the street blocks 0.1 % (`bollard0`), the yard 0 %. The baked shop light stays valid. No car is in the plan yet.
  - A car of 1.45 m at x≈-10.2 would shade only the lowest 20-45 cm of the panes. [C]
  - Anything in the corridor must stay under y=3.1 at x=-20 and 5.5 at x=-33. The corridor is z -1.1..5.5 at x=-20 and -0.2..6.4 at x=-26. [C]
- **Consequence:** 10 m houses opposite shade the shop row up to y≈7.75. Direct sun exists only in an 11 m wide beam plus the upper facades. See 3a. [C]

## 1. Every one-room assumption

Today's shots at (-15,0,5) and (-8,1,0) show only dark backdrop west of the shop. [M]

### View, frame, cuts

| Place | P today | Smallest change |
|---|---|---|
| near/far, view.ts:60-64 `for x of [-0.6,0.6]…` × room.size | Focus at P clipped in 72 of 128 poses; at (-12,1,0) in 24 of 128 [C] | Union with loaded area boxes, plus `near = max(near, 0.25*reach)` when an area is loaded |
| Depth precision (32F, not reversed; gl.ts:74, renderer.ts:285) | n/a | Union alone: step up to 1.1 mm at the focus (near 0.06, far up to 68). With near ≥ reach/4: ≤0.008 mm at focus, 0.75 mm at far [C]. No reversed Z needed |
| uRoom, view.ts:83 | Shop size | Keep as is; it means "the shop" |
| cuts() `auto()`, renderer.ts:435-444 | Walls cut only by which side of the shop the camera is on, so the shop front vanishes behind a shooter in the street whenever the camera is west | Side rule only while the focus is inside the shop, otherwise the segment test in 3e |
| **Uncut height**, renderer.ts:443 `lerp(H + 1, H - 0.001, …)` | "Uncut" means a plane at y=4.2. The plan's upper floors (cut `ceiling`/`west`, up to 12.75) are always sliced at 4.2 m | Replace `H + 1` with `this.tall`: 4.2 without an area, about 13.5 with |
| Ceiling, renderer.ts:441 `smoothstep(cam.y, H-0.5, H+0.1)`, low = -1 | Upper floors over the shop vanish when the camera is above 3.3 m, even seen from the street | Same focus-inside condition |
| between(), renderer.ts:419-431 | Only knows `partition` | Generalise, 3e |
| uStands/uStandsIn, renderer.ts:462-463, view.ts:27 | Wall heights of this picture | Unchanged; fix unwalled |
| unwalled(), globals.glsl:25-29 `(p.x < -h.x && p.y > uStands.x) \|\| …` | Unbounded outward. Above 0.16 m, scars, shards and chips vanish when the camera is west or south | Bound the outer side: `p.x > -h.x - 0.4 && abs(p.z) < h.y + 0.4`, and so on. Shop points beyond that band exist today, so gate by a uniform |
| WALLED, surfaces.ts:130, surface.frag:125-127 | As above for every slotted batch except Prop | None once unwalled is bounded |
| cutPlanes, surfaces.ts:98-101 and :155 | Six fixed names; `opposite_n` gives an undefined uniform and a crash | Lazily filled record |
| CutGroup, frame.ts:166; cutOf, world.ts:42 | Type is a union of 6; cutOf accepts any string | Widen the type to string for areas |
| Pick, pick.frag.glsl:9, renderer.ts:756-767 | Works on geometry; sky returns null, and `web/src/app/main.ts`:142 keeps the old aim | Return the ray point at about 60 m on sky |

### Surfaces

| Place | P today | Smallest change |
|---|---|---|
| strayStreet, surface.frag:74-83, :132 | STATIC west of x≈-6.33 is discarded unless seen through the front | `#ifndef AREA`. With the street loaded, the shop's own ground west of -6.33 must always be discarded (uniform) |
| Shop's own street solids (`spec/room.json`, `room.glb` nodes none__pavement, none__asphalt, none__concrete_cast, part of none__plastic and none__metal_plain) | x -20..-6.33, z ±12: overlaps the area ground | Covered by the uniform above |
| STATIC cap rule, surface.frag:133-135 `vPos.x > -0.5*uRoom.x - 0.5 && (ng.y > 0.7 && vPos.y > uRoom.y - 0.02 …)` | P is not hit. Facade cladding at x≥-6.5, and yard faces pointing +x, ±z beyond 3.74, or up above 3.18, are painted as a flat slice | `#ifndef AREA` |
| CLASS_CUT light, lighting.frag:94-99 (`met` uses uRoom) | Slices outside get the dim "drawing" light | Acceptable |
| leans(), world.ts:105-117 `gap < 0.08` | No lower bound: a street prop over 0.6 m tall has a west gap of about -9, counts as leaning on the west wall, and is cut to 16 cm | `gap > -0.1 && gap < 0.08` |
| roomCaps, blockout.ts:44-77 | Boxes only, ignores quat, uses size/2 ends; unknown cuts are treated as east | New caps function for areas (rotated boxes and hulls; the plan has 71 hulls) |
| roomChunks, blockout.ts:81-93 | Generic, works for any spec | None |
| Flash silhouette key, world.ts:91 `cut\|floor(at.x/4)\|sided` | Groups by x only, so a 34 m long street collapses into few pieces | Add `floor(at.z/4)` for areas |
| lod.ts:24 (max error 0.05); simplify renderer.ts:680-695, BROAD 2.2 at :88 | Works by bounding sphere; large meshes stay near level 0 | Chunk the area GLB to 4-6 m |
| press.ts:25 key `t.name \|\| t.uuid` | GLTFLoader names textures by relative uri, so an area's `tex/beam_d.webp` silently gets the shop's picture | Prefix names with the area folder |
| loadBake, art.ts:35-44 | Returns map and grid only, drops cells/origin/step from light.json | Return the index too |
| lightMapScale 1000, world.ts:86 | Per batch | None |

### Light

| Place | P today | Smallest change |
|---|---|---|
| SunShadow.fit, sun.ts:35-65 | Map uv (2.08,-0.88), depth -0.58: outside | Leave the shop map; second map, 3a |
| Shop map near plane | Travel -7.80, about x=-8 at ground: a person at x=-7 casts into the shop, one at x=-9 does not | 3a "pancake" |
| sunSoft outside the map, light.glsl:83 `vec2(p.x < OUTDOORS ? 1.0 : 0.0, 0.0)` | 1.0: full sun, no shadow | Street map |
| sunHard outside, light.glsl:72 `return 0.0` | 0: chips, smoke, motes, glass shards and lens get no sun | Street map |
| sunGlass / sunGlassSoft, light.glsl:53-68 `… * g.b` | P n/a. Points west of the glass but inside the map xy are dimmed by the pane they have not passed | Never apply on the street map |
| Shop-tuned constants, light.glsl:55 0.0002, :73 0.0004, :85 cap 12.0, :90 and :100 0.0016 | 3 and 5.9 mm at the 14.76 m depth; 0.0016 = 1.6 mm texel | Per-map uniforms; shop values unchanged |
| OUTDOORS -6.35, light.glsl:20, used at :60, :83, lighting.frag:115 | One plane; the yard (x>6.2) counts as indoors | `area(p)` helper by boxes |
| giCoord, light.glsl:29-35; gi.ts:9-11 (24×7×15, 2/m, min -5.75,0.12,-3.5) | Clamps to probe (0,0,14): 0.67/0.51/0.36 klx up, against 8.98 klx outdoors | 3b |
| Solid ambient, lighting.frag:115 `uSkyE * 0.55 * PI * (0.6 + 0.4*n.y)` | Flat sky, no occlusion by houses, no ground bounce | 3b |
| Readers of the clamped grid: ao.frag:24, occlude.frag:16, airmedium.glsl:18, chips.frag:72, cullet.glsl:27, dice.glsl:38, shardglass.frag:18-21, lens.frag:21-22, raft.frag:63, clear.frag:20-21, pane.frag:31-32 | Window-corner light of the shop | Fixed by giCoord. airGlow uses giTexel directly |
| Flash bounce, lighting.frag:118 (`uFlashGi`) | Shop's bounce at the clamped probe | Return 0 outside, plus one analytic ground bounce |
| setShell / patches, gi.ts:53-116, renderer.ts:373 | Shop only (1024 patches, 16 slabs) | None |
| flash.ts:18-19 far 20 m, :52 clear `0xffffff` = 1.0 m | Where the cube sees sky, anything more than 1 m from the flash is unlit (smoke, dust) | Clear to 1e3 |
| ao radius, renderer.ts:229 `uRadius: u(0.42)` | Works; no contact shade at building scale | None; the area lightmap holds it |

### Reflections, glass, air

| Place | P today | Smallest change |
|---|---|---|
| probeRadiance, probes.glsl:3, :12, :15-22; renderer.ts:360-361 | Clamped to (-5.99,.01,3.74); a mix of all six shop probes (.36 .30 .12 .08 .10 .04) | 3c |
| WHERE, reflections.ts:7; capture far 25 at :36 | Six points in the shop | Per-area list; far 80 |
| ssr.frag:22 reach 3.5 m | Fine | None |
| Panes: front test glass.ts:89 `p.pos[0] < -5.5` | Every one of the 195 street panes counts as "shop front": shop film with uv out of range (glass.glsl:5), sun = 1 (pane.frag:42), panorama painted (pane.frag:73) | Film id per pane; front = shop-front id; other panes take the street map |
| renderer.ts:362 and sun.ts:39 `p.pos[0] < -room.size[0]/2` | Area panes appended to room.panes would stretch the shop's sun map and shell | Keep area panes in their own list |
| Panorama, pane.frag:17-22, :73 | Azimuth picture 1024×512 (2.8 px/degree, screen has 69) | Off when the street is loaded; the G-buffer supplies the street |
| Air box, air.ts:77-80, air.frag:11-14 | No haze outside the box; the sun beam stops at the front | None for v1 |
| Air grid 48×13×30, `web/src/sim/game.ts`:9 | Shop only | None. Smoke clouds are drawn anywhere, but lit wrongly today (see light rows) |
| Motes, motes.vert:13-16 | Wrap inside the shop box | None |

### Marks, debris, rehearsal, tone

| Place | P today | Smallest change |
|---|---|---|
| MarkTable, marks.ts:5-8 (PER_METRE 4, MIN -6.5,-0.25,-4.25, N 52×15×34); :60-64; marks.glsl:24-28 | Marks silently dropped: no bullet hole, no ground blood. The `holes` hash at :54 still changes, so the still sun map is redrawn | Constructor takes min/n/perMetre; one table per area. At 0.5 m cells: 56×26×70 = 3920×26 texture |
| Scars, scars.ts:56, :106-117 | Weld uses the shop's factory; host() raycasts every static batch | Use the host batch's factory; test bounds first |
| Shards, shards.ts:64 | WALLED only | None after unwalled |
| Rafts, blood.ts, people, taa, dof, motion, overlay, occluders | Agnostic, apart from light lookups | None |
| Backdrop, lighting.frag:88 `uBackdrop * (0.55 + 0.9 * vUv.y)`, renderer.ts:233 | Near black | Sky, 3d |
| rehearse, renderer.ts:553-579, rehearse.ts:29-66 | Props and defines of the shop only | Same call for area batches; new defines compile at load |
| photograph, renderer.ts:591-616 | `this.fixed`, planes at 100 | Only the capture list and far plane change |
| Meter, meter.frag:21, :24 `clamp(…, -1.3, 0.5)` | Black surroundings ignored; at most 1.3 stops darker | Outdoors, sunlit 0.3-albedo wall ≈4.6 stops over mid grey, shade ≈1.5 at EV 9.9 [C]. Lower limit about -3.5 when the focus is outside |
| hold.glsl:6 REST, tone.frag:34-52 held() | Agnostic, but tuned on shop pictures | Check by eye |
| setWorld key, renderer.ts:349 (JSON of room, people, guns) | A changed world object reloads everything | Deliver as `renderer.addArea()`, not a new WorldDefs |

## 2. Texture units (minimum 16)

| Shader | Bound | Free | Samplers |
|---|---|---|---|
| surface, room static, full art | 8 | 8 | uMap uNormalMap uOrm uLightMap uDetail uCutMap uMarks uMarkGrid (from source) |
| surface, person | 7 fragment + up to 5 vertex | 9 | uMap uNormalMap uOrm uDetail uCrease uBlood uWounds; vertex: uBones, uMorph or uFolds, uSoft* (from source) |
| lighting | 11 | 5 | uGi uFlashGi gDepth gAlbedo gNormal gIndirect gParams uAo uOcclusion uSun uFlashDistance |
| composite | 11 | 5 | uGi uFlashGi uProbes gAlbedo gNormal gParams gDepth gMotion uLit uSsr uAir |
| pane | 10 | 6 | uSunDepth uSunGlass uGi uFlashGi uProbes uFilmFront uFilmInner gDepth uStreet uFlashDistance |
| air | 7 | 9 | uSunDepth uSunGlass uGi uAirGrid uDrift uFlashDistance gDepth |
| sun-mask | 5 | 11 | uSunDepth uSunGlass gDepth gAlbedo gNormal |
| ssr | 4 | 12 | gDepth gNormal gParams uLit |
| veil pass | 2 | 14 | uVeil gDepth |
| clouds (veil particles) | 6 | 10 | uSunDepth uSunGlass uGi uFlashGi uFlashDistance gDepth |

- Others: raft 7, chips 7, tone 7, glass shard 6, taa/gi-patch/occlude/motes 5, all else ≤4. [M]
- After the proposal: pane 11, air 8, sun-mask 6, clouds 7, lighting 12, composite 11. All fit.

## 3. Proposal

### (a) Sun
Keep the shop map as it is and add one second map, fitted to the beam.

**Second map**

| Region [C] | Size right × up × depth, m | Texel at 4096×2048 | at 4096×4096 |
|---|---|---|---|
| Whole street box | 31.9 × 15.7 × 32.5 | 7.8 × 7.6 mm | 7.8 × 3.8 |
| Beam, street, y≤4.5 | 11.0 × 9.5 × 27.6 | 2.7 × 4.7 | 2.7 × 2.3 |
| Beam, street to y=10 | 11.0 × 14.9 × 28.6 | 2.7 × 7.3 | 2.7 × 3.6 |
| Beam, street + yard to x=15.6, y≤5 | 11.0 × 14.1 × 49.4 | 2.7 × 6.9 | 2.7 × 3.4 |

- Take the last row, 4096×4096 D16 (depth step 0.75 mm). It serves street, passage and yard with one map. The shop map is 1.6 × 1.3 mm.
- Outside its xy: shade, except above the roof-shadow line (y > 10 - (x+18.3)·0.1877 east of the opposite houses), which is lit. This line is approximate; check it on the upper facades.
- If the site plan drops the side street, this fit fails and the whole-box row applies.
- `SunShadow` becomes a class with (width, height, fitBox). Cached statics already work per instance (sun.ts:78-90).
- Choose by position: inside the shop box use the shop map, otherwise the street map without sunGlass. The street map's slack is its own texel, not 0.0016.

**Street things casting into the shop**

- Flatten casters onto the shop map's near plane. In the sun variant at surface.vert.glsl:210 (and raft.vert:24) add `gl_Position.z = max(gl_Position.z, -gl_Position.w);`.
- Drop the near plane from the sun camera's culling (sun.ts:101-109).
- The shop map's xy, depth range and constants stay identical, and all street people, cars and buildings in `batches` fall through the windows.
- Error: blocker distance is short for casters west of x≈-8, so their edges are somewhat too sharp (person at x=-10, floor at x=0: about 20 %). sunSoft already caps the distance at 12 m (light.glsl:85).
- The shop has geometry upstream of that plane today (road to x=-20), so gate the line with a uniform or define when no area is loaded.
- Alternative: extend depth to x=-34. Depth becomes 41 m, D16 step 0.63 mm, and 0.0004/0.0002 grow to 16.4/8.2 mm, so they must become uniforms. More exact edges, more change.

**Cascade or atlas:** not needed. One atlas would force a re-layout of the shop map and break byte identity.

### (b) Irradiance outside
- Same atlas texture, more rows. The shop is 168×45 (24·7 wide, 15·3 high).
- A street grid of 28×6×34 at 1 m, min (-33.5, 0.3, -16.5), is also exactly 168 wide and 102 high: atlas 168×147 RGBA16F, 0.2 MB. `grid.bin` is 617 KB. The brief's 24×6×34 fits too (144 wide, 529 KB).
- `giCoord`/`giTexel` get the grid index: `uGiMin[3]`, `uGiCells[3]`, `uGiRow[3]`, `uGiPerMetre[3]`. Blend ±0.25 m through door and window planes.
- No new sampler. Without an area the texture stays 168×45 and the index is 0.
- Direct readers to update: airmedium.glsl:18, gigrid.frag, giseen.frag. The solver passes must stay on grid 0. Upload is in gi.ts:121-132 `expose()`.
- Do not build a second ProbeGi: its constructor overwrites shared uGiMin/uGiCells/uGiPerMetre/uGiWall.
- lighting.frag:115 then uses the grid for the street; the old fallback stays for no-area.

### (c) Reflections outside
- Same probe atlas with more rows: 6 → 14, 768×1792, +6.3 MB. `6.0` at probes.glsl:12 becomes a uniform; `uProbePos[6]` and `w[6]` become 14.
- Loop only over the area's range (≤8 per pixel). Eight street probes about 8 m apart, for example (-12.4,1.6,{-12,-4,4,12}), (-7.7,1.6,{-8,0,8}), (-24,1.6,4.2).
- Box projection with the street's box and an open top: a ray leaving by the top uses its direction only.
- Sky needs no sampler in composite: the captures run lighting.frag, which draws it.
- Capture is 6 faces × 14 probes, so do one face per frame at load. Retake the shop's six as well, since its windows now show the real street.

### (d) Beyond the built street
Camera [C]:

- Sky is visible only below tilt 0.113 rad, and never more than 4.8° above the horizon.
- Ground needed beyond the focus:

| Tilt, rad | .15 | .2 | .3 | .45 | .62 | 1.0 | 1.45 |
|---|---|---|---|---|---|---|---|
| Height 7.6 m | 131 m | 55 | 26 | 14 | 10 | 6 | 4 |
| Height 4.6 m | 90 m | 38 | 18 | – | 7 | – | – |

- Blur at infinity: 2.1 px at 7.6 m, 3.4 at 4.6 m, 12 at 1 m, capped at 40 up close.

Proposal:

1. **Sky** at lighting.frag:88. For v.y>0 use a strip of 8192×512 covering -6..+16.5° (22.7 px/degree). `street.webp` is too soft for this. Move `outside()` out of pane.frag into a shared chunk. +1 sampler in lighting.
2. **Far set:** low-poly, pre-lit continuation of the street to z≈±60, 2-4k triangles, one 2k×1k texture, no shadow casting. The plan's ground stops at z=±14 and its facades at about ±17, so the edge shows from most yaws at tilt <0.45.
3. **Closed ends** (bend or T-junction). A 10 m front fills the 4.8° up to about 95 m away.
4. **For v.y<0 with nothing drawn,** blend horizon haze into today's backdrop. That is a fallback; steep tilts should never see it.
5. **Roofs:** the plan has them on both sides (to 12.75 m), and they are seen from above at steep tilts.

### (e) Cut-away
- Replace the side test for area groups with `between()` generalised: segment camera → each keep point (chest, head, aim) against the group's AABB, grown by about 0.35 × picture height. The smooth amount drives the plane from the building top to 0.16 m.
- `options.keep` = [chest, head] already arrives from `web/src/app/main.ts`:135-137; add the aim point.
- Sight line height 10 m toward the camera: 3.0 m at tilt .2, 4.1 at .3, 5.8 at .45, 8.1 at .62, 16.6 at 1.0. A 10 m house within 10 m of the shooter hides him at any tilt below about 0.75. [C]
- **Shop, focus inside:** today's rule unchanged.
- **Shop, focus outside:** the same segment test per wall. Facade cladding keeps cut `west` and follows the shop's plane and `uWestCut`.
- **Split** `opposite_n/s` and `terrace_n/s` per house if each side should not vanish whole; as planned, one group is up to 17 m long.
- **Uncut planes** need the height fix in section 1 (renderer.ts:443).
- Cut planes act only on the seen pass; sun and flash variants take `vertexOnly` defines (surfaces.ts:129), so cut houses still cast shadows.

## 4. Who edits what

Non-merge commits per file, recent share in brackets: renderer.ts 36 (16 of the last 25), world.ts 21 (8), dev/main.ts 18, surfaces.ts 16 (5), lighting.frag 16 (5), dev/mock.ts 16, tone.frag 15 (7), surface.frag 15 (5), frame.ts 14 (3), air.ts 12 (3), surface.vert 11 (4), light.glsl 10, common.glsl 8, gl.ts 8, sun.ts 6 (2). Quiet: view, marks, flash, rehearse 4 each, glass 5, plus reflections, gi, probes.glsl, blockout, art, press, lod.

| Branch `claude/project-thread-…` | Area |
|---|---|
| v2lf2g | Picture and lighting: meter, hold, tone, lighting, ao, globals, renderer |
| sg67x3 | Air: tone, airborne, around, veil, clouds, motes |
| gib6er | People art: world, surface.frag/vert, sunmask |
| owahe9 | Soft bodies: soft/, surface.vert/frag, world |
| bz8gsv, ih9u2k | Shotgun and guns: layers, grain, world, lod |

- `docs/briefs/picture.md` gives `web/src/render/` to the picture thread. `docs/briefs/README.md` asks for small edits in others' files, reported in the hand-back.

**New files:**
- `area.ts`: load, batches, caps, cut boxes, own SurfaceFactory and MarkTable.
- `outside.ts`: street sun map, grid rows, probe list, sky uniforms.
- `glsl/outside.glsl`, `glsl/sky.glsl`.

**Key trick:** one `SurfaceFactory` per area (surfaces.ts:98), with its own `shared` record. Uniforms are by reference, so area surfaces get their own marks grid and cut planes with only the `AREA` define in the shader.

**Hooks in existing files:**
- renderer.ts: after :381 (load), :443 and :454-463 (cuts), :478 (view), :509 (sun), :593 (photograph).
- view.ts:60; sun.ts:35 and :101; gi.ts:121; marks.ts:5-8; reflections.ts:7; glass.ts:89; world.ts:113; surfaces.ts:101; press.ts:25; art.ts:35; flash.ts:52; frame.ts:166.
- GLSL: light.glsl:22-35, :70-83; globals.glsl:25; probes.glsl:3 and :12; surface.frag:74 and :133; surface.vert:210; lighting.frag:88 and :115; pane.frag:42 and :73.

**Identity check:** shots are repeatable. `view=wide&samples=4`, with and without `debug=linear`, gave the same md5 twice each [M]. Hash a set of shots before and after each hook.

## 5. Cost

**Today**

| | Value |
|---|---|
| `wide`, 1440×900 | 456 draw calls, 691k triangles [M] |
| `wide`, 400×260 | 456 calls, 443k; `west` 405 / 495k; empty scene 372 / 232k [M] |
| Sun pass | instanced 387k, skinned 298k, static 216k (static cached) [M] |
| Pass times, ms, SwiftShader 400×250 | surfaces 297, sun map 251, sun shadow 50, air 48, lens 48, composite 32, AA 29, occlusion 26, lighting 25 [M] |
| GPU memory, unpacked (no BC7 here) | 3056 MB at 400×260, 3197 MB at 1440×900 [M] |
| Textures packed | about 0.72 GB of BC7 against 2.88 GB raw [E] |
| Other | lightmap 33.6 MB, sun depth 2×16.8 MB, buffers 45 MB |
| Geometry | room.glb 379k triangles / 73 primitives; props.glb 212k / 146 |
| Disk | about 144 MB of a 150 MB contract limit, 25 MB a file. **About 6 MB left; the street will not fit without a new limit or smaller files** |

**Street, 300k triangles and 40 textures** [E]

| | Added |
|---|---|
| 40 textures BC7 + mips | 140 MB (half 2k, half 1k); 224 MB if all 2k. Unpacked 559 / 895 MB |
| Lightmap 2048² RGBA16F | 33.6 MB. It covers about 940 m² at the shop's 66.6 texels/m before packing loss, so use fewer texels per metre on upper floors |
| Sun map 4096², D16 ×2 | 67 MB, plus 16.8 MB if the R8 colour target is kept at that size |
| Probe rows, GI rows, sky strip | 6.3 + 0.15 + about 5.6 MB (BC7) |
| Geometry with LOD indices | about 15 MB |
| **Total** | **about 270-370 MB packed** |
| G-buffer draws | +80-150 if chunked to 4-6 m and merged by material |
| Triangles seen | ≤300k, less by culling and LOD only if chunked |
| Sun map per frame | Statics cached: 0. People and moving props drawn once more in the second map; cull those indoors |
| Flash cube | Silhouette pieces × 6 faces while a flash is lit; cull beyond 20 m |
| Panes | 195 more, sorted and uploaded every frame (glass.ts:78-91). Make house windows opaque reflective surfaces; keep real panes only where they can break |

**Order that keeps each step checkable:**
1. View, cutPlanes, press key, leans, unwalled and the uncut height, all with no visible change.
2. AREA define plus the area factory with flat light.
3. Street sun map and pancake.
4. GI rows and lightmap.
5. Sky, far set, probes.
6. Cut-away.
