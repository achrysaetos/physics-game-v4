# Places around the shop

The shop is one place. Others load beside it, each as its own package, and never in the normal game until its speed on a real Mac is known. The plan with pictures is "The world around the shop: plan"; the layout is `assets/world/`.

| Id | Place | State |
|---|---|---|
| `street` | both footways, the road, the side street that runs at the sun, the shop's upper floors, its neighbours, two corner buildings, the passage beside the shop | works; what falls short is [below](#what-is-left-in-the-street) |
| `yard` | the walled yard behind the fire door, at the head of the passage; needs `street` | laid out |

## Opening one

`?world=street` in the game's address, or `areas: ['street']` in a take. `web/areas/<id>/` lies outside `public/`: the dev server serves it, and a build only takes it when told to, `AREAS=street npm run build`. Without either, the game downloads, simulates, draws and plays exactly what it did before. **That is the first rule: with no area open, every byte the shop loads, every pose and every picture stays the same.** Check it with `sim/examples/hash.rs`, and with md5 sums of `view=wide&samples=4` stills before and after.

## A package, `web/areas/<id>/`

At most 40 MB for the street and 25 MB for the yard, no file above 25 MB.

| File | What |
|---|---|
| `area.json` | the layout, below. Written by `assets/world/build.py`, never by hand |
| `static.glb` | everything fixed. Nodes are `<cut>__<look>__<cell>`, cells about 8 m wide so that far ones can be coarse or left out. `uv` tiles, `uv1` is the light map, `color` a tint, as in `room.glb`. Nothing in it is see-through or two-sided unless the look's name says `alpha`. Its pictures are 1024 by 1024, five looks at most 2048 |
| `fixed.glb` | the area's fixed things, same names, no `uv1`: light comes from the grid. Their looks begin with `t_`, and `static.glb` leaves those out |
| `props.glb` | one node a prop mesh, as the shop's |
| `tex/<name>_{d,n,o}.webp` | colour, normal, and occlusion/roughness/metal in r/g/b |
| `light/` | `lightmap.exr` and `grid.bin` as the shop's, `light.json` with the grid's `cells`, `origin` and `step` |
| `far/` | what is seen past the built part. `far.json` names a `sky` in two bands, each with the elevations it covers in degrees and the azimuth of the sun in its middle, and `houses`, a mesh whose picture is already lit. All hold the fourth root of radiance / 12 in units of the shop's sky scan, one of which is 11 kilonits |

`area.json` has the fields of `spec/room.json` (`solids`, `panes`, `props`, `spawns`, `look` on solids and panes) and these:

- `replaces`: ids of solids, or how they begin, that this area stands in for. The street takes the shop's own `pavement`, `kerb` and `road`; the yard takes the passage's gate.
- `drops`: `cuts` of an area that is open already whose drawing goes with them: the yard takes the passage's gate away.
- `needs`: areas that have to be open first.
- `cuts`: groups of solids that are lifted out of the camera's way together, each with its box `lo`, `hi`, the height `down` it is cut to, and `with` where it goes with one of the shop's walls.
- `sound`: the air out there, as a box and what each of its six sides is made of; `null` is open air. `also` lists more such boxes, for a passage or a yard beside it; where two touch and one is open, sound goes through. `flanks` lists walls that stand askew past a gap in the box's sides, such as the houses of a side street, each from `a` to `b` on the ground and open towards `out`.

## What it may cost

On an M1 MacBook Air the shop alone just reaches 60 pictures a second at the lowest quality level, and drawing its surfaces takes 13 ms whatever the resolution (measured 2026-12-22). So triangles and draw calls decide. A round in the street has to cost no more than one in the shop:

- the street's buildings and ground have about 80,000 triangles in all, its things 60,000, and under 50 draw calls are in view;
- of the place the shooter is not in, only what shows through the windows and doors is drawn;
- upper windows are plain reflecting surfaces until something hits them.

## How it joins the shop

`web/src/world/area.ts` opens areas and `join`s them. The simulation gets one room: the shop's solids less what is replaced, then each area's; panes and props likewise. So the shop's panes stay 0 to 10 and its props 0 to 166, and an area's follow. The renderer gets `world.room`, the shop as ever, and `world.areas`. Slabs people walk on come first in an area's file, because a crumb looks only at its eight nearest solids in file order.

## Layout, in the shop's axes

- The front of the terrace is x = -6.33. Footway to the kerb at -9.15, road to -15.65, far footway to the building line at -18.3. The built street runs z -14 to 14, bare ground to 26.
- The side street leaves the far side at z = 3.17 and runs along the sun's own heading. The sun stands 10.5 degrees up and the houses are 10 m tall, so **only the strip in line with the side street is sunlit at ground level**: about z -3.9 to 6.4 at the shop front. Whatever stands in that strip shades the shop's windows and breaks its baked light. Seen from the windows the clear space is y 2.2 to 4.55, z -1.9 to 4.7 at x = -15; y 3.1 to 5.5, z -1.1 to 5.5 at x = -20; y 4.3 to 6.6, z -0.1 to 6.4 at x = -26, and below that anything lower than the line from its top to the foot of the glass at y 0.54.
- The junction is a raised crossing: footway -0.02, channel -0.045, crown 0. The walking body falls over a step up of 80 mm or more and manages 40 always. Anything it has to climb needs a slope no steeper than about 1 in 9.
- The passage climbs from the street to y = 1.0, level with the landing inside the fire door.
- The shop's doors are solids that do not open yet, so for now a round with an area starts outside.

## Building it

From `assets/world`, with Blender's Python: `build.py street` writes the layout, `street_art.py` the shapes and `static.glb`, `sky.py` the sky, `far.py 24` the far houses, `light.py street` the baked light (all of these need the mesh of `street_art.py`, and `far.py` and `light.py` the sky). `view.py 24 960 front down north` renders it with the shop behind its windows; look at those before looking at the game. The yard has `build.py yard`, `yard_art.py`, `light.py yard`.

## Looking at it and testing it

- Films: `node tools/capture.mjs takes/stroll.mjs OUT` (an ordinary minute), `takes/roadside.mjs` (a gunfight; its arguments say who is hit and which pane), `takes/street.mjs` with `at=marks` (bullets into brick, tile, glass, road and a man). Stills: `tools/shot.mjs` with `page=world=street`.
- People, falls, litter: `cargo test --test outdoors --test street` in `sim`; `examples/street.rs walk` measures every course.
- Sound: `cargo test --test street` and `street.py` in `sound`.
- The shop unchanged: `examples/same.rs` for the simulation, `web/tools/same.mjs note` before and `check` after for the pictures, `sound/same.mjs` for the sound.

## What is left in the street

- The shop's front door and fire door do not open, so nobody goes in or out.
- Past the built street the ground is one plain colour, and the brickwork's paint repeats where a long wall is seen at once.
- People who run now and then trip along the kerb's edge and in the tight way round the skip. A limb can press 35 mm into a bollard for a moment.
- Broken tempered glass makes a round outdoors about twice as dear to simulate as one in the shop.
- Only the first area has its own light grid, and `drops` is not read yet; the yard needs both (`areas/light.md`).
- **The pavement before the shop has no light in its map, so its shade is black.** The shop's own view of a pavement (group `street` in
  `assets/room/art.py`) lay over it in the last bake. `light.py` leaves that out now. `light.py street map` puts it right in about 26 minutes. Quicker,
  but not yet run to its end: `light.py street again=-9.3,-0.4,-12.3,-6.25,0.12,12.9`, then `light.py street map finish`; it needs `/tmp/world/street/map.npz`
  of that bake, so on a new machine take the whole way (`build.py street`, `street_art.py`, `light.py street map`).
- No film of the street has been made. `web/takes/roadside.mjs` (a round fired, its camera now goes with the man who is hit) and `stroll.mjs` (people
  walk past) are written for it; the second has never been run, nor has the new camera.
- With the shop's final build joined in, its simulation and sound are the same bit for bit. Its pictures were last compared two builds earlier (12bb3b5).
- A ray cast between something breaking and the next search for contacts misses what has just come loose. A cure (`World::ray` asks every solid while the
  grids are old) and a few smaller corrections from the last review are half done, not tested as a whole and not joined: `ray-fix-untested.patch` in the
  project's files, folder `world`.
- At 1/100 speed the slap back from the houses comes at 51 ms instead of 55 to 67.
- Its speed on a Mac has not been measured.

## Who does what

| Part | Paths |
|---|---|
| Layout, buildings, ground, their surfaces and light, joining, handing over | thread "Build out the world around the shop": `assets/world/`, `web/src/world/`, `web/areas/*/area.json`, `static.glb`, `tex/`, `light/`, `far/` |
| Drawing it: sun, sky, bounced light, reflections, cut-aways, marks, glass outdoors | brief `docs/briefs/street-light.md` |
| Things in it: vehicles, skip, shelter, lamps, bins, barriers | brief `docs/briefs/street-things.md` |
| How it sounds | the world thread, agreed with the sound thread |
