# Contracts between the parts

Read `docs/BRIEF.md` first. This file fixes what the parts share so they can be built at the same time. The lead owns it. If you need a change, make the smallest one, mark it in your report, and keep every existing field working.

## Machine and working rules

- 4 vCPUs, 15 GB RAM, no GPU, shared by every agent. Run anything that takes more than about 20 s of CPU through `tools/heavy.sh <cmd>`. It takes one of two slots and lowers priority. Never run two heavy jobs yourself. Never use `make -j` above 2 or Cycles above 2 threads outside a slot.
- Threads with their own machine follow `docs/briefs/README.md` for machine use, helpers and pushing.
- Blender is the `bpy` 5.3 module in `/opt/bl/bin/python`. PyTorch CPU, numpy, scipy and pillow are in `/opt/tr/bin/python`. Rust has the `wasm32-unknown-unknown` target. Node 22 and Playwright with Chromium are installed. Headless WebGL2 works through SwiftShader.
- Reachable: pypi, npm, crates.io, huggingface, polyhaven, ambientcg, download.blender.org, files2.makehumancommunity.org. GitHub repositories other than this one are out of scope. Do not read them.
- Only use assets whose license allows redistribution in this repo (CC0, CC-BY with credit, MIT, Apache). Record each in `assets/LICENSES.md` (name, source URL, license, where used).
- Put raw downloads in `/tmp/dl/<agent>/`, never in the repo. Commit scripts and final runtime assets only. Total runtime assets stay under 150 MB, no single file above 25 MB.
- Commit only your own paths with `tools/commit.sh "message" path...`. It takes a lock. Do not push, rebase, stash, checkout or reset on the lead's machine.
- Judge your work by looking at rendered pictures (Read the PNG) or listening evidence (spectrograms, waveforms), never by the code. Compare with real reference you know or can find. Iterate until you cannot name an obvious flaw, then report what still falls short, plainly.
- Comments only for a non-obvious why.

## Units and axes

Metres, kilograms, seconds, newtons, radians, kelvin. Right-handed, **Y up**. glTF files use the same axes (export from Blender with +Y up).

- A person in rest pose faces **+Z**, their left side is **+X**, soles on y = 0, centred on the pelvis in x and z.
- A gun's local frame has the muzzle toward **+Z**, up **+Y**, its left side **+X**, and its right side (ejection port) **-X**. The origin sits on the bore axis at the breech face with the slide in battery.
- The room is centred on the origin in x and z. Floor top surface is y = 0. x runs along the 12 m length from the storefront at x = -6 to the back wall at x = +6. z runs from -3.75 to +3.75. Ceiling underside is y = 3.2.
- Quaternions are stored x, y, z, w.

## Files and owners

| Path | Owner | Contents |
|---|---|---|
| `sim/src/{math,body,shape,joint,contact,world,events,ffi,view}*.rs` | lead (core) | shared world, solver, exports |
| `sim/src/person/` | body and balance | anatomy, muscles, senses, controller, injuries |
| `sim/src/gun/` | guns | mechanisms |
| `sim/src/ballistics/`, `sim/src/fracture/` | ballistics | bullets, material failure |
| `sim/src/gas.rs`, `sim/src/air.rs`, `sim/src/specks.rs` | air | smoke, dust and flame as small clouds; the room's own air and haze; crumbs that fly and settle |
| `spec/materials.json` | lead | material table, ids are the array index |
| `spec/room.json` + `assets/room/` | room | layout and art, baked light |
| `spec/pistol.json` + `assets/guns/` | guns | part masses, travels, springs, geometry |
| `spec/people/*.json` + `assets/people/` | people art | skeleton, hulls, skins, clothes |
| `web/src/render/` | rendering | everything drawn |
| `web/src/audio/` | sound | everything heard |
| `web/src/app/`, `tools/`, `web/src/sim.ts` | lead | input, camera, timeline, captures |
| `web/public/assets/` | generated | runtime GLB, textures, lightmaps |

## Simulation shape

One `World` owns everything that changes, and `World: Clone`. Rewind and replay are "restore a clone, run the recorded inputs again". So:

- No simulation state may live outside `World`. No wall clock, no unseeded randomness, no hash-map iteration order.
- The renderer and the audio engine are pure readers of world state and events. Anything they cache must be rebuildable when time jumps backward.
- What the player does goes into the world only as `input` of `sim/src/play.rs`, one row each: the hand tool too. Anything new he can do needs a number there, or looking back will not bring it back.
- Base step is 1/6000 s (`DT`). At 1/100 speed each 60 fps frame is one base step. Gun mechanisms may take smaller inner steps.

## Skeleton (22 segments)

Index order is fixed: `pelvis, abdomen, thorax, chest, neck, head, clav_l, uarm_l, farm_l, hand_l, clav_r, uarm_r, farm_r, hand_r, thigh_l, shank_l, foot_l, toes_l, thigh_r, shank_r, foot_r, toes_r`.

Each segment's joint connects it to its parent at the segment's proximal joint centre. Parents: abdomen→pelvis (about L4/L5), thorax→abdomen (about T12), chest→thorax (about T6), neck→chest (C7), head→neck (atlas), clav→chest (sternoclavicular), uarm→clav (glenohumeral), farm→uarm, hand→farm (wrist), thigh→pelvis (hip centre), shank→thigh, foot→shank (ankle), toes→foot (ball of foot).

**Every segment frame is axis-aligned with the world in rest pose.** So a bone's world transform is just its joint position and its rotation from rest. Rest pose is an A-pose with arms about 45 degrees below horizontal, palms facing in and down, feet parallel, legs hip width.

`spec/people/<id>.json`:

```json
{ "id": "p01", "sex": "m", "height": 1.80, "mass": 82.0,
  "joints": { "pelvis": [x,y,z], "...all 22": [x,y,z] },
  "tips": { "head": [..], "hand_l": [..], "toes_l": [..] },
  "hulls": { "pelvis": [[x,y,z], "at most 24 points, rest-pose world coordinates, wrapped round the clothed surface"] },
  "eyes": [[..],[..]], "grip_l": [..], "grip_r": [..],
  "fingers": { "l": { "thumb": [[base],[mid],[tip-joint],[tip]], "index": [...], "middle": [...], "ring": [...], "little": [...] }, "r": {} } }
```

`web/public/assets/people/<id>.glb`: skinned meshes with a skeleton whose bones are the 22 segments plus `finger_{l,r}_{thumb,index,middle,ring,little}_{0,1,2}`, all with identity rest rotation, at most 4 weights per vertex.

## What the sim shows the outside each frame

`web/src/sim.ts` wraps the WASM memory. Everything is `Float32Array` views that are valid until the next step.

| View | Stride | Fields |
|---|---|---|
| `bodies` | 8 | `def, px,py,pz, qx,qy,qz,qw` for every loose prop, `def` indexes `defs` |
| `people[i].bones` | 7 × 22 | position of the segment's joint centre, rotation from rest |
| `people[i].fingers` | 40 | for thumb, index, middle, ring, little of left, then right: bend in radians of the three joints, then how far the root is swung to the side, about (first bone) x (axis the finger bends about) |
| `people[i].face` | 12 | `lids` 0 open to 1 shut and down to -0.16 for wide eyes, `jaw` 0..1, `grimace` 0..1, `gaze_yaw`, `gaze_pitch`, `pallor` 0..1, then 0..1 each: `brow_knit`, `brow_raise`, `squint`, `snarl`, `mouth_stretch`, for the blend shapes of those names, then `breath`: litres of air in the lungs above rest, about -0.3 to 2.5 |
| `people[i].wounds` | 12 | places that show blood: `segment`, `px,py,pz` in rest space from the segment's joint, `radius` m, `lost` mL so far, `age` s, `seed`, `nx,ny,nz` the way out in rest space, `kind` 0 a bullet's way in, 1 its way out, 2 blood on a palm |
| `guns[i]` | 7 × (1 + parts) | pose of the frame, then of each part in the order of `parts` in the gun's spec. A part with rotation 0,0,0,0 is not there; a magazine outside a gun is a row of its own with nothing but the magazine, and keeps that row, empty, once it is in a gun |
| `rounds` | 9 | `kind, px..qw, heat` for every cartridge and case, in the gun, magazine or on the floor. kind 0 live 9 mm, 1 empty 9 mm, 2 live 5.56, 3 empty 5.56, 4 live 12 ga, 5 empty 12 ga |
| `bullets` | 8 | `px,py,pz, vx,vy,vz, caliber, deform` in flight |
| `shards` | 8 | `def, pose` pieces broken off things; `shardDefs[def]` is described under "Broken things" |
| `marks` | 14 | `kind, body(-1 static), px,py,pz, nx,ny,nz, tx,ty,tz, size, depth, seed` what lies on a surface for good: 6 a blood drop or pool, 7 a blood smear. `size` is a radius, `depth` the thickness of the film. 8 is a rub, where a body or a heavy prop slid or pressed (`sim/src/rub.rs`): `t` the way it went, `size` half its width, `depth` how much came off or on, 0..1, and the whole part of `seed` says what of: `& 3` is 0 dusty floor, 1 plaster, 2 wood, `+ 4` when it only pressed. 10 is the heap of powder that runs out of a sack, `size` its radius, `depth` its height (9 is taken by the cuts the renderer makes from `scars`). Broken material is geometry, in `scars` |
| `folds` | 8 | `def, left_x, left_y, left_z, flap0..3` a cardboard box that has given (`sim/src/carton.rs`): the share left of its width, height and depth, and how far each flap has been bent outwards from where it was, radians. A box as it was made has no row |
| `grains` | 8 | `px,py,pz, size, opacity, kind, heat, seed` spall, splinters and crumbs small enough to be particles |
| `clouds` | 11 | `px,py,pz, xx,yy,zz,xy,xz,yz, area, of` one small cloud of smoke or dust: middle, variances of a Gaussian (m²), how much light it stops (m²), and what it is: -1 smoke, otherwise the material the dust came from |
| `glow` | 11 | `px,py,pz, xx,yy,zz,xy,xz,yz, energy_J, temperature_K` one small piece of hot gas or an ember along its way, and the light it gave since the last frame |
| `light` | 9 per flash | `px,py,pz, dx,dy,dz, energy_J, temperature_K, spread_m` all the glow of one shot since the last frame as one lamp, to light the room by |
| `air` | grid | coarse 3D density of dust and smoke over the room, `nx,ny,nz` cells, one float each, extinction per metre |
| `events` | 16 | see below, everything since the last poll |

## Broken things

A hit makes one **scar** for good and any number of loose **shards**. The simulation describes each once, as a list of floats (`view::scar` and `view::def` in `sim/src/view.rs`). `web/src/sim/engine.ts` reads them into `ScarView` and `ShardDef` (`web/src/render/frame.ts`). A frame is 12 numbers: origin, u, v, n. A mesh is in the frame of its hit: x along u, y along v, z out of the face.

| List | In order |
|---|---|
| scar | material, prop or -1 for the room, entry frame, core, 1 when it goes through, number of cuts, the cuts, mesh |
| core | seed, mean radius of the break, radius of the bullet's pit, lead 0..1, powder 0..1, raggedness m, number of strata, then `look, depth it ends at` for each, from the face down |
| cut | frame, how deep the break goes behind that face, number of corners, `u, v` for each. The entry face comes first. The far face comes last when the scar goes through. Any others are faces round a corner that broke off too |
| mesh | vertices, positions, normals, layers, amounts, number of `sky` values, those, indices |
| def | material, then 0 and a mesh, or 1 and a raft of tempered glass (centre u, v, thickness, die pitch, strike u, v, seed, outline). After a mesh comes 0, or 1 and where it broke off: prop or -1, the frame of the hit there, the piece's own axes in that frame |

- `sky` has one value a vertex: three bytes, 127 is zero, for the way light still gets in, as long as the share of it that does.
- A **layer** says what a vertex shows. The list is `failure::Layer`, `LAYER` in `frame.ts` and the defines in `layers.glsl`, and the three must agree. `crushed` in wood is fibre pressed flat and black. `dent` is bent metal, where the renderer works out what paint is left and where the bullet splashed. `stretched` is plastic, skin or rubber drawn thin.
- A **look** is a row of `spec/materials.json`, or 24 the base coat under finishing plaster, 25 tile adhesive, 26 cement powder.
- Scars, and pieces that still wear their old face, take their texture, tint and baked light from the surface that is **drawn** there (`skin.ts`). It may lie up to 70 mm behind the simulation's solid and up to 30 mm in front of it, or 80 mm for a loose prop.
- A shard of window glass has the frame of its pane, moved to the hole, as the place it broke off. It goes on showing the dirt that was painted there.
- A sack is a prop whose id starts with `cement_bag` (paper, runs out by the hole) or `rubble_bag` (polythene).

What a scar adds to the G-buffer: `oIndirect.a` is 2 + the normal of the face it was made in, on a 15 × 15 octahedral grid, so that baked light can be turned to the broken face. `params.y` of an ordinary surface is the share of the sun that its own relief takes away.

## Events

`[kind, dt, idA, idB, matA, matB, px,py,pz, nx,ny,nz, p0,p1,p2,p3]`, where `dt` is seconds after the start of the polled interval.

| Kind | Name | p0..p3 |
|---|---|---|
| 1 | impact | impulse N·s, normal speed m/s, smaller mass kg, where on the lighter body: -1 to 1 along its longest axis from its centre of mass |
| 2 | slide | normal force N, slip speed m/s, change of force since the report before N, duration s (240 per second for a contact that slips, and for soles, cloth and flesh while the force on them changes) |
| 3 | roll | normal force N, rolling speed m/s, radius m, duration s |
| 4 | muzzle | gun kind, muzzle pressure Pa, powder gas mass kg, bullet speed m/s |
| 5 | gun_part | part index, energy J, relative speed m/s, contact id from the gun spec's `sounds` |
| 6 | bullet_hit | energy lost J, speed in m/s, speed out m/s (0 stopped), outcome 0 stop 1 through 2 ricochet 3 breakup |
| 7 | bullet_pass | closest distance to listener m, speed m/s, 0, 0 (not sent: the sound engine works out the crack from the muzzle) |
| 8 | craze | pane id in idA, area m², 0, 0 |
| 9 | shatter | pane id in idA, area m², pieces, 0 |
| 10 | wound | segment index, energy J, depth m, 1 if it left the body |
| 11 | breath | flow L/s signed (+ out), effort 0..1, pain 0..1, wetness 0..1 |
| 12 | cloth | rubbing speed m/s, area m², tension 0..1, 0 sleeves and shirt or 1 trousers |
| 13 | crack | stress energy J, length m, 0, 0 (sent by the box of screws, once for each fold that gives; wood, plaster and tile giving way: not sent yet) |

`matA`, `matB` index `spec/materials.json`.

## Room layout (the room agent details it and writes `spec/room.json`)

A long shop unit, 12 × 7.5 × 3.2 m, seen half-way through a renovation.

- **West end, x = -6:** storefront. Masonry piers, two large dusty windows and a glazed shop door. Sun is low in the west-south-west, elevation about 17 degrees, and rakes the length of the room across the floor and onto the partition and back wall.
- **North wall, z = -3.75:** old masonry, plaster partly hacked off. Toward x = 0.5 to 3 a stretch newly tiled, edge of the tiling unfinished with adhesive ribs showing.
- **North-east corner:** raised landing 1.02 m high, 2.2 m (x) by 1.6 m (z), with a painted steel fire door in the east wall at landing level, a stair of 6 risers of 170 mm going down toward the west along the north wall, and a steel railing on the open side.
- **East wall, x = 6, south of the landing:** plastered and part-painted. This is the wall the man in the brief ends against.
- **Concrete column:** 0.40 × 0.40 at about x = -1.2, z = -0.9.
- **Stud partition:** in the plane x = 1.6 from the south wall (z = 3.75) to about z = 1.0, with a framed door opening 0.9 m wide. Timber studs 45 × 95 at 400 centres, 12.5 mm drywall on both faces of one bay, one face of the next, none on the last, so the inside of the wall is on show (cables, boxes, some mineral wool).
- **Glass partition:** one 10 mm tempered pane about 2.0 × 2.4 m in an aluminium channel, in the plane x = -3.0 from the south side.
- **Workbench:** timber, about 1.8 × 0.7 × 0.9 m near x = 5.0, z = 1.5, covered in loose hardware: open box of screws at the edge nearest the clear lane, tins, clamp, hammer, tape, drill, offcuts.
- **Clear lane:** from the shooter's start (-4.6, 0, 0.1) facing +X to the first person's start (4.8, 0, 0.1) facing -X, at least 1.2 m wide, nothing in it.
- Elsewhere: sawhorses with a sheet of ply, stacked drywall sheets, buckets, a stepladder, dust sheet, cable reel, a work lamp (off).

`spec/room.json`:

```json
{ "size": [12, 3.2, 7.5],
  "sun": { "dir": "unit vector the light travels along", "lux": 62000, "kelvin": 4300 },
  "solids": [ { "id": "", "mat": "concrete", "shape": "box|hull", "size": [], "pos": [centre], "quat": [], "points": [], "thick": "sheet thickness if a sheet", "cut": "west|east|north|south|ceiling|partition|null", "grain": [x,y,z] } ],
  "panes":  [ { "id": "", "mat": "glass_tempered|glass_annealed", "pos": [], "quat": [], "size": [w,h,t], "held": [-w, +w, bottom, top: which edges sit in a frame, all four if left out] } ],
  "props":  [ { "id": "", "mesh": "node name in props.glb", "mat": "", "mass": 0, "com": [], "shapes": [ { "box": [hx,hy,hz], "pos": [], "quat": [] }, { "cyl": [r, half_height] }, { "hull": [[...]] } ], "pos": [], "quat": [] } ],
  "spawns": { "shooter": { "pos": [], "yaw": 0 }, "people": [ { "pos": [], "yaw": 0 } ] } }
```

Fixed things are `solids`. Anything a person could knock over or pick up is a `prop` with true mass and is loose in the sim, down to single screws (give the screws collision as one small cylinder each).
