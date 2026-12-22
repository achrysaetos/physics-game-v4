# How the things in the street are made

`things.py` stands everything in the street. Each group is a module `things_<group>.py` with `MAKE`, how its things are shaped and painted, and `build(R)`, which places them. `things_skip.py` and `things_rubble.py` are the examples to copy from.

| Step | Command, in `assets/world` with `/opt/bl/bin/python` |
|---|---|
| Paint a thing (about a minute; `QUICK=2` paints at half size in 20 s, `THREADS=2`) | `things_bake.py name...` |
| See it in the street's own sun, in Cycles | `things_look.py out.png w=760 h=520 spp=12 ev=-1.8 name[:x,z,yaw]... @yaw,tilt,distance,height[,fov]` |
| Check the layout without writing it | `-c "import build; build.spec('street')"` |
| Write `area.json` | `build.py street` |
| Lay all pictures on the shared sheets; write `fixed.glb`, `props.glb`, `tex/t_*` | `things_export.py` (needs every thing painted on this machine) |
| Work out the solids of a found model again: `car.json`, `cover.json`, `loose.json` | `things_car.py measure`, `things_cover.py measure`, `things_loose.py measure` |
| Let the skip's rubble fall in again: `rubble.json` | `things_rubble.py drop` |
| Find where loose things come to rest, to start them from there | in `sim`: `cargo run --release --example settle ../web/areas/street/area.json 4 id...` |
| Check them all: still, breakable, not to be sunk into | in `sim`: `cargo test --release --test street` |

`ONLY=things_x,things_y` loads just those groups.

## A thing

- **Two meshes, one picture.** `shape()` returns a `Thing(name, px)` from `things_kit.py`. Chunks are added with `box`, `tube`, `lathe`, `poly`, `slab`, `beam`, or `add` for any mesh. `where='both'` is in the game and in what is painted from, `'low'` only in the game, `'high'` only in what is painted from: bolts, welds, seams, ribs, grooves, anything under 2 cm. The paint is baked from the high one to the low one, so both must lie within `near` metres (default .02) of each other.
- **Axes** are the game's: metres, Y up, x along the thing, origin on the ground below its middle.
- **`px`** is the edge of the thing's own square picture. Small things 256 to 512, big ones up to 1024. Aim for 250 to 500 pixels a metre on what is seen from a metre away; the bake prints it. `same='key'` lets equal chunks share one place in the picture, `weight` gives a chart more or less, `skip` and `faces` leave out what nobody sees.
- **`part='name'`** keeps chunks apart, so that one bake can hold several things that are placed one by one (`fixed(..., part=)`, `loose(..., part=)`), such as three sacks.
- **`pose`** in `Make.bake` turns baked parts into others that share their picture, as the bricks of the heap do. Occlusion that no picture can hold goes into the corner colours there (`openness`).
- **Paint** is a function of a `Look`: `l.col`, `l.rough`, `l.metal`, `l.high` (relief in metres), `l.round` (radius of the edges). Layers: `over`, `chipped` (paint on steel or anything else), `rust`, `grime`, `dust`, `scuffs`; patterns: `noise`, `ph` and `ac` (scans in `/tmp/dl/street` and `/tmp/dl/room`), `edge`, `cavity`, `up`, `height`, `axis`. Light in the pictures is only what `finish` bakes as occlusion.
- **Collision** is boxes and convex hulls of the real material at the real thickness, within 10 mm of what is drawn, or bullet marks float. `fixed` for what nobody can push over, `loose` for the rest, with its real mass in kilograms and its real middle of mass.
- **Glass** is a pane (`R.pane`), never part of the mesh, so that it breaks.

## What it may cost

60,000 triangles and 12 MB for everything. Everything opaque shares at most three sheets of 2048 pixels and everything cut out one of 1024, whose bake gives `d` a fourth channel. No part smaller than 2 cm as geometry, unless its outline is what one knows the thing by.
