# The room

One source of truth, `layout.py`, makes `spec/room.json`, the meshes, the painted surfaces and the baked light.
Contract axes throughout: metres, Y up, x = -6 storefront to +6 back wall, z = -3.75 north to +3.75 south, quaternions x, y, z, w.

## Files at run time

All under `web/public/assets/room/`.

| File | Holds |
|---|---|
| `room.glb` | Every fixed thing. One node per cut group and look. Images are external, in `tex/`. |
| `props.glb` | One node per prop mesh, named as `props[].mesh` in `spec/room.json`, at the origin in the prop's own frame. |
| `tex/<name>_d.webp` | Base colour, sRGB. |
| `tex/<name>_n.webp` | Tangent space normal, OpenGL (+Y is towards smaller v, which is up in the picture). |
| `tex/<name>_o.webp` | R occlusion, G roughness, B metalness. |
| `tex/detail_<name>.webp` | Close-up detail that tiles. R is a brightness ratio halved, G and B a tangent normal xy. |
| `tex/glass_w_d.webp`, `tex/glass_p_d.webp` | Dirt on the storefront glass and on the glass partition. RGB is its colour, A its coverage. |
| `light/light.json` | Index of the baked light: units, sun, grid shape. |
| `light/lightmap.exr` | Light map, 2048 square, half float RGB, DWAA. |
| `light/grid.bin` | Irradiance grid, little-endian float32. |

## Nodes in room.glb

A node is called `<cut>__<look>`. Its `extras` are:

- `cut`: `west`, `east`, `north`, `south`, `ceiling`, `partition` or `none`. Same value as in the spec. Nodes named `street__<look>` carry `cut: west`: the strip of footway, kerb and drain cover seen through the front windows. The renderer hides them when a loaded area replaces `pavement`.
- `look`: the finish, for example `plaster_e`.
- `mat`: id in `spec/materials.json`.
- `core`: what a cut through it shows. See [Cut faces](#cut-faces).

A solid keeps the same `cut`, `mat`, `look` and `core` in `spec/room.json`.
The panes of glass are not in the file. The renderer makes them from `spec/room.json`, because they break.

Vertex attributes:

| Attribute | Type | Meaning |
|---|---|---|
| `POSITION` | float32 | World metres. Every node sits at the origin. |
| `NORMAL` | int16 normalised | |
| `TEXCOORD_0` | float32 | Surface textures, v down. |
| `TEXCOORD_1` | uint16 normalised | Light map, v down. Only in `room.glb`. |
| `COLOR_0` | uint8 normalised | Linear tint divided by 1.6. `baseColorFactor` is 1.6, which undoes it. |

There are no tangents. Some charts are mirrored, so build the tangent frame from derivatives or with MikkTSpace and keep its sign.

## Materials

The material name is the look. `looks.py` is the full table.
Base colour is `texture × COLOR_0 × baseColorFactor`.

`extras.detail`, where present, is `[map, repeatU, repeatV, strength]`. With `d = texture(detail_<map>, uv0 × repeat)`:

```glsl
base.rgb *= 1.0 + (d.r * 2.0 - 1.0) * strength;
normal.xy += (d.gb * 2.0 - 1.0) * strength;    // before normalising
```

Large surfaces (`floor`, `brick_n`, `plaster_n`, `plaster_s`, `plaster_e`, `plaster_w`, `render`, `drywall_w`, `drywall_e`, `fire_door`) carry one picture that covers the whole surface once. They do not tile.

## Cut faces

Lay the core picture over the cut in metres:

| `core` | Picture | Metres per repeat |
|---|---|---|
| `core_concrete` | `tex/core_concrete_*` | 0.6 × 0.6 |
| `core_brick` | `tex/core_brick_*` | 0.9 × 0.45 |
| `core_plaster` | `tex/core_plaster_*` | 0.5 × 0.5 |
| `core_gypsum` | `tex/core_gypsum_*` | 0.25 × 0.25 |
| `core_endgrain` | `tex/core_endgrain_*` | 0.4 × 0.1 |
| `core_plywood` | `tex/ply_edge_*` | 0.5 × 0.072 |
| `core_mineral_wool` | `tex/mineral_wool_*` | 0.6 × 0.6 |
| `core_steel` | `tex/aluminium_*` | 0.5 × 0.5 |
| `core_aluminium` | `tex/aluminium_*` | 0.5 × 0.5 |
| `core_tile` | `tex/core_gypsum_*` | 0.25 × 0.25 |
| `core_polymer` | `tex/grime_*` | 0.4 × 0.4 |
| `core_cardboard` | `tex/cardboard_*` | 0.5 × 0.5 |
| `cloth` | none, too thin | |

## Baked light

Units are absolute. Irradiance is in kilolux and radiance in kilonits (kcd/m²), linear Rec. 709.
`light.json` gives the sun's direction of travel, its illuminance on a face that points at it, and its colour at luminance 1.
A white diffuse surface under irradiance `E` has radiance `E / π`.

The light map and the grid hold skylight plus every bounce, the bounces of the sun included.
They leave out light that comes straight from the sun. Add that with the shadow map:

```glsl
radiance = albedo / PI * (texture(lightmap, uv1).rgb + sunKilolux * sunColour * max(dot(n, -sunDir), 0.0) * shadow);
```

The sun reaches the room through dirty glass. Multiply it by one minus the coverage of the pane it crosses, and by the clear glass's transmission of about 0.9.
Loose props are not in the bake, because they move. Shade the floor under them at run time.
The tops of the walls hold the light they get with the ceiling lifted off.

### Light map

`lightmap.exr` belongs to `TEXCOORD_1`. Use bilinear filtering and no mipmaps. Each chart has a two texel gutter.
Rows run top first, as in the other pictures. three.js `EXRLoader` hands EXR rows bottom first with `flipY` off, so sample at `1.0 - uv1.y` when you use it.

The map stores flat irradiance. To let normal maps respond, scale it by the grid: `E = map × grid(p, bumped normal) / grid(p, flat normal)`, with the ratio held between 0.5 and 2.

### Grid

`grid.bin` has 24 × 7 × 15 probes, 0.5 m apart, the first at (-5.75, 0.12, -3.5).
Order: z slowest, then y, then x, then nine coefficients, then R, G, B. That is `value[(((iz * 7 + iy) * 24 + ix) * 9 + k) * 3 + c]`.

The nine coefficients give irradiance directly, for a surface with normal `(x, y, z)`:

```
E = c0 + c1 x + c2 y + c3 z + c4 xy + c5 yz + c6 zx + c7 (x² - z²) + c8 (3y² - 1)
```

The first four alone are the best linear fit. Probes that fall inside a solid copy their neighbours.

The renderer photographs its own reflection probes when it starts. The street outside is `web/public/assets/sky/street.webp`, made by `web/tools/street.py`.

## Rebuild

Blender steps run with `/opt/bl/bin/python`, painting with `/opt/tr/bin/python`. Put anything longer than 20 s through `tools/heavy.sh`.

| Step | Command | Takes |
|---|---|---|
| Download the scans | `python3 fetch.py` | 4 min |
| Loose screws | `settle.py` | 10 s |
| `spec/room.json` | `layout.py` | 1 s |
| Checks on the spec | `check.py`, `check.py --sun map.png` | 5 s |
| Scanned props | `scans.py` | 1 min |
| Textures | `paint.py`, or `paint.py <name>…` | 15 min |
| `room.glb`, `props.glb` | `export.py` | 6 s |
| Light | `bake.py grid map`, or `bake.py map --fast` for a first look at new shapes | 25 min on 4 cores, 2 min |
| Stills | `scene.py <samples> <width> <camera>…` | 1 to 10 min each |

After a change of layout, run `layout.py`, `check.py`, `export.py` and `bake.py`. The light map belongs to the exact `room.glb` that was exported with it.

What lies flat on the floor and casts no shadow worth having (crumbs, splinters, a cable) is added with weight 0. It then borrows the floor's light, takes no room in the light map, and can change without a new bake.

## Small tools that shapes and paint share

- `layout.py`: `clip` cuts the outline of a board against a neighbour, for a joint that is really cut to fit. `lie` rests a tool on two points of its own shape. What leans or lies must touch, or a slow camera finds the gap.
- `meshlib.py`: `lathe` finds the outside of a turned part by itself, in whichever order its points come. Pass `inner=True` for the inside of something, such as the bore of a tape roll.
- `texlib.py`: `scrawl` writes hand lettering stroke by stroke with uneven capitals. A font on a wall reads as print, so use it for pencil and marker.
- `scans.py`: `british` and `blue_bar` repaint two scans. The committed pictures already have it. They run again only when the scan is made again from its download.
- `props_art.py`: `EXTRA` adds parts to a scanned prop, such as the cords of the stepladder. The dust sheet is solved once and kept in `/tmp/room/build/drape.npz`. Delete that file after you change what it hangs on.
- `layout.py`: `slump` bends one scanned sack into several shapes, listed in `SACKS`. Its collision hull goes through the same bend, so sight and touch agree. Use it before you place the same scan twice.
- `texlib.py`: `save` leaves the roughness map of a glossy finish free of dither and stores it without loss. Noise of one step in a mirror-like surface shows as square patches in its reflections.
- `R.pane(held=[...])` names the edges of a pane that stand in a frame. Glass falls away from the others when it breaks.

## Looking at it

`look.py` takes pictures in the game's own renderer through `node tools/shot.mjs --serve <port>`: the whole room, each wall, close-ups, and every material before and after a bullet (`web/takes/breaks.mjs`).
Judge there, not in the texture files.

To see the damage, play the bullets without a browser and hand the moment to the shot server. It reads files only below `/tmp/render`.

```sh
cd web
node tools/moment.mjs takes/breaks.mjs /tmp/render/breaks                 # 6 s
/opt/tr/bin/python ../assets/room/look.py OUT hits close file=/tmp/render/breaks/5200.bin
```

Two traps:

- `samples=4` leaves bright dashes on thin bright edges. Look again at `samples=16` before you call it a fault.
- A mark that turns up every metre comes from a `detail_*` map, not from the surface's own picture. Those maps must hold no landmarks. `details()` in `paint.py` scrambles the scans for that reason.

The far plane of the camera ends at the kerb, 7.6 m from the front wall's middle. Behind that the windows show the picture of the street, so geometry further out is never seen in the default room.

The parts that reviewers catch first are joints and edges: a board that stops short of its post, a plaster edge without thickness, tools that stand on nothing. Look along every joint at 20 cm.

A floor or wall reads as fake when its scan carries cloudy patches 5 to 30 cm wide. `Surf.calm` takes them out, `Surf.trowel` and `Surf.roller` put back the marks a hand leaves.
