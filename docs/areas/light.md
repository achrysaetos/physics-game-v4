# The street's light and picture

What is drawn when an area is open, for whoever works on it next. The brief is `docs/briefs/street-light.md`.

## The rule

Everything outdoors stands behind `build.outside`, which shaders see as `OUTSIDE`. With no area open the shaders are the same to the letter. `node tools/same.mjs note file=F` on a worktree of the branch to compare with, then `node tools/same.mjs check file=F` here, must say "the same: 30 sums". One browser at a time: a page with the street takes 6.5 GB of the machine's memory.

## Files that belong to it (`web/src/render`)

| File | What it does |
|---|---|
| `outside.ts` | what is open, where the lens stands, which houses are lowered |
| `area.ts`, `looks.ts` | the area's meshes, with their pictures in arrays, one draw a house |
| `backdrop.ts` | the sky's two bands and the houses beyond, `far/far.json` |
| `skylight.ts`, `glsl/sky.glsl` | the clear sky, the picture of the sky, the sun's disc |
| `beam.ts` | the sun's second map |
| `panes.ts`, `glsl/streetpane.*` | windows of the houses and cars |
| `glsl/outside.glsl` | `outdoors`, `unwalled`, `astray`, `grazed` |

## Hooks in files of others

`gl.ts`, `surfaces.ts` (`looks`, `unseen`, `extra`, `press` can be read), `press.ts` (`layers`: packs arrays), `renderer.ts`, `view.ts`, `gi.ts` (`setBeside`, `bakedAtlas`), `art.ts` (`loadBake` returns `at`), `reflections.ts` (`setStreet`, `StreetProbe`), `marks.ts`, `scars.ts`, `flash.ts`, `glass.ts`, `world.ts`, `world/area.ts` (`corners`), `app/main.ts`, `app/studio.ts`, `dev/main.ts`, `dev/mock.ts`; in `glsl`: `light`, `lighting.frag`, `composite.frag`, `occlude.frag`, `probes`, `hold`, `surface.frag`, `shadow.frag`, `pane.frag`, `shardglass.frag`, `raft.frag`.

## What it costs

Ten people, 1280 x 800, the whole frame, steady: views of the street 350 to 460 draws and 0.85 to 1.2 million triangles; the shop with nothing open 600 and 1.06 million seen wide, 425 and 1.66 million close to a man. Graphics memory with packed pictures: 1.5 GB with the street, 1.2 GB without. Not timed on a real graphics card.

## Still to do in the street's own files

1. The road of the side street is painted across instead of along: its tar joints run from kerb to kerb and shine as white stripes against the sun. Turn the asphalt a quarter there.
2. `light/light.json` is missing beside `grid.bin`, and so is `lightmap.exr`, so the baked light is not read yet.
3. In `far/houses.webp` the front `w3` has a black strip down its right edge, seen at the north and south ends of the street.
4. `far.py`: the even colours are pointed at by their left edge (1, 12, 24, 36). Point at 6, 18, 30, 42. `backdrop.ts` moves them until then, and does no harm after.
5. Ground past the built street is one plain colour, with no footways.
6. Walls between houses are missing in the mesh; the renderer fills them with plain brick.

## Finer points left

- Panes with `film: true` are drawn as ordinary cracked glass.
- The far ground is darker than the near ground towards the sun.
- A lens very close to a house lowers that house.
- Only the first open area has its own grid of baked light. The yard will need a second.
- `drops` in the yard's `area.json` is not read by the renderer.
