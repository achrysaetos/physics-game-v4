# Draw the street outside the shop

Read `docs/briefs/README.md` first, then `docs/AREAS.md`, `docs/briefs/picture.md`, and `docs/areas/light.md`: a survey of every place in the renderer that assumes there is only the shop, with the smallest change for each and a plan. Base your branch on `claude/project-thread-3xtr8w`, not on nd38os: the street's layout is there. Set up with `tools/setup.sh render`.

**Yours:** everything drawn of an open area. New code in new files (`web/src/render/area.ts`, `outside.ts`, `glsl/outside.glsl`, `glsl/sky.glsl`), with small hooks in the existing ones, which belong to "Make the picture photorealistic". Tell that thread which files you hook into before you start, and keep merging nd38os, because it works in the same files.

**First rule:** with no area open the picture is byte for byte what it was. Hash a set of stills before you start and after every step.

**In this order, each ending in pictures you have looked at:**

1. `takes/street.mjs` and `render.html?world=street` open the street. Draw its solids from `area.json` with plain colours (`roomChunks`), its props likewise, until `static.glb` and `props.glb` arrive on 3xtr8w; from then on load those, with the plain ones as the fallback. Push this step at once: the other threads look at their work through it.
2. The sun's own map for the street, and street things and people casting into the shop through its windows.
3. Bounced light: the area's light map and its 1 m grid. Before the bake exists, a sky term with the houses' shade.
4. Sky, far houses, reflections, and exposure when the camera is outdoors.
5. Cut-aways: a house between the camera and the shooter is lifted, by the boxes in `cuts`.
6. Bullet holes, chips, shards, blood and smoke outdoors, and 195 street panes that break as the shop's do without costing much while whole.

**Good enough** means: a still from the footway looking down the side street, one of the shop front in the sun, one through the shop's windows and one of a gunfight in the road all stand beside the shop's own pictures without looking like another game, and beside a photograph of such a street without an obvious fault. Measure draw calls, triangles and memory with and without the street and report them.

Hand back to "Build out the world around the shop" by message, whenever a step is usable.
