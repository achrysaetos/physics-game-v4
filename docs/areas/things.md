# Notes for the street: models, surfaces and skies that may be used, and real sizes

A survey made on 2026-12-22 at commit 955694b, read only. Line numbers are of that commit. The layout has changed since: `docs/AREAS.md` is right where they differ.

# Street and yard material scout: raw data

Repo only read. Downloads and scripts are in `/tmp/dl/street/`, contact sheets in `/tmp/dl/street/sheets_scout/`. `assets/world/` is untracked in the repo and is not mine.

## 0. Read first

**1. Do not close the view opposite the shop.**
- `assets/room/layout.py:21` has `SUN_AZ, SUN_EL = 9.0, 10.5`. Going west from the shop front, the sun ray climbs 0.1876 m per metre and drifts +0.158 m in z.
- It is only 3.75 m up at x=-26. It reaches 10 m at x=-45 (ray landing at y=2.6) to x=-59 (landing at y=0).
- 10 m buildings straight opposite would shade the shop and contradict the baked light.
- Keep this z range clear of anything taller than the ray:

| x | clear z |
|---|---|
| -20 | -1.5..+6.0 |
| -26 | -0.6..+6.9 |
| -59 | +4.6..+12.2 |

- A side street running west with building lines at about z=-2 and z=+12.5 satisfies this.
- `urban_street_04` shows the same layout: a T-junction with a straight street running west to a church spire, within about 2.5 deg of -x.
- A 1.41 m car at x=-10.75 shades the shop front up to about y=0.37. A 2.0 m van there shades up to about y=0.96.

**2. Stale docs.** `docs/CONTRACTS.md` still says sun elevation about 17 deg and 62000 lux. `layout.py:21-22` says 10.5 deg and `SUN_LUX, SUN_K = 52000, 4300`.

**3. Existing stubs to replace,** `layout.py:498-500`:
- pavement x -9.0..WX0, top -.02
- kerb -9.15..-9.0
- road -20..-9.15, top -.15
- all z -12..12

`assets/room/looks.py:52` uses large_square_pattern_01 at 3.6 m. It shows 1 m slabs with wide mossy gaps, which is not British paving.

**4. Best find:** a badge-free modern hatchback with separate doors, glass and wheels (section 1B).

**5. Not verified**
- Live Sketchfab licence pages: the site returns 403 from here. The Objaverse licence is the uploader's claim in the 2022 metadata.
- Four large scans were not downloaded (end of section 1B).
- Dimensions in section 4 are from knowledge, not looked up.

## 1A. Models, Poly Haven
All CC0. Page `https://polyhaven.com/a/<id>`, files `https://api.polyhaven.com/files/<id>`. Triangles are from the 1k glTF unless marked API. Size is W x H x D in metres.

**Street**

| id | tris | size | honest look, use |
|---|---|---|---|
| covered_car | 12592 | 1.79x1.41x4.38 | only vehicle there; already used; once, not twice |
| trashbag | 4482 | 0.53x0.57x0.46 | very right; already in repo |
| modular_street_seating | 25156 set (seat 408, double legs 3488) | bench 1.84 long, seat 0.45 high | timber and black steel, right |
| outdoor_table_chair_set_01 | 9828 (table 2324, chair 3752) | table 0.69x0.73x0.69 | folding bistro set, right for a cafe |
| standing_chalkboard_01 | 2372 | 0.92x1.51x0.76 | blank A-board; scale about 0.7 |
| planter_box_01 / 02 / 03 | 8094 / 10944 / 13112 | 0.91x0.42x0.41 / 1.25x0.45x0.47 / 0.91x0.86x0.66 | weathered troughs, empty; good |
| utility_box_01 / 02 | 4404 / 6268 | 0.52x1.12x0.43 / 0.92x1.12x0.43 | shape fine; paint out US-style DANGER stickers and numbers, make dark green |
| rollershutter_door | 552 each, plain and graffiti | 1.08x2.40x0.30 | closed shop or yard door; slats only in the normal map |
| rollershutter_window_01 / 02 / 03 | 552 / 560 / 560 | 2.10x1.85 / 1.60x1.56 / 0.98x1.55 | same |
| street_lamp_01 | 30610 | 0.70x3.87x0.39 | black gas lantern; heritage lamp only |
| street_lamp_02 | 20338 | 0.39x1.68x0.81 | wall lantern for a pub or corner |
| security_camera_01 / 02 | 13571 / 12477 | 0.17x0.29x0.55 / 0.14x0.15x0.34 | paint out "FocusSpy" and the oval badge |
| shrub_03 / shrub_04 | 16955 / 47813 (API) | sets | single plants in planters |

**Yard**

| id | tris | size | honest look, use |
|---|---|---|---|
| exterior_aircon_unit | 9493, clean or rusted | 0.80x0.93x0.37 | no brand; right |
| industrial_wall_lamp | 4446 | 0.27x0.43x0.14 | caged bulkhead; right |
| modular_pipes | 94856 whole metal and PVC set; 1 m straight 144 | 0.10 dia | close to a 110 mm UK soil pipe; use single parts |
| modular_metal_gutter | 16490 set (1 m pipe 894, hopper 1856) | pipe 0.16 dia, gutter 0.39 wide | too fat for the UK; scale 0.5-0.6 or model |
| modular_electric_cables | 42078 set (parts 12-3330) | parts 0.05-0.6 | surface cables, single parts |
| barrel_03 / Barrel_02 | 1473 / 2688 | 0.63x0.93 / 0.49x0.88 | plain blue drum / plastic keg; good |
| plastic_crate_02 | 5840 | 0.51x0.25x0.41 | plain yellow; best crate; alpha BLEND |
| plastic_crate_03 | 21740 | 0.48x0.27x0.26 | plain faded red, heavy |
| hand_truck | 13220 | 0.59x1.40x0.69 | red sack truck; good |
| old_tyre | 2880 | 0.60x0.60x0.16 | good |
| small_lpg_tank | 15042 | 0.41x0.64 | worn red, faint "Gas" |
| propane_tank | 5238 | 0.34x0.55 | paint out invented logo |
| modular_chainlink_fence | panel 3028, double 3054, gate 4554, post 1134 | panel 0.93x2.37, double 1.91x2.37 | barbed-wire arms; mesh is alpha BLEND |
| metal_trash_can | 4048 + lid 1548 | 0.61x0.91x0.55 | old galvanised dustbin |
| plastic_monobloc_chair_01 | 3356 | 0.64x0.88x0.63 | right |
| garden_hose_wall_mounted_01 | 11684 | 0.47x0.56x0.24 | fine |
| ladder_sectioned_01 | 29140 | 0.66x2.13 | fine, heavy |
| industrial_pastic_container (id is spelled so) / plastic_container | 7118 / 4070 | 0.35x0.41x0.63 / 0.90x0.43x0.63 | fine |
| weed_plant_02 / nettle_plant / fern_02 / dandelion_01 | 17062 / 46195 / 6232 / 64099 (API) | sets | weeds at the wall foot; take single plants |
| concrete_road_barrier_02 | 23822 | 1.57x1.11x0.44 | acceptable |

**Reject**
- fire_hydrant: UK hydrants are under covers.
- water_manhole_cover: US "WATER" lettering.
- modular_urban_apartments_facade and modular_factory_facade: American brick.
- modular_fire_escape: New York type.
- modular_electricity_poles, korean_public_payphone_01, fire_alarm, security_light, power_box_01: wrong country.
- Barrel_01: explosive sign, looks like a game prop.
- tree_small_02 (4.65 M) and jacaranda (312 k): too heavy, and not London plane.

**Poly Haven has none of these:** wheelie bin, bicycle, bollard, traffic sign or light, cone, pallet, skip, satellite dish, post box, awning, house door, sash window, scaffold, bare car or van. ambientCG's 34 models are food, a stick and a stump.

## 1B. Models, Objaverse 1.0 on Hugging Face
- Metadata licence `by` = CC-BY 4.0: credit author and link.
- File: `https://huggingface.co/datasets/allenai/objaverse/resolve/main/glbs/000-<shard>/<uid>.glb`. Eight of these URLs were tested, all 200.
- Credit link: `https://sketchfab.com/3d-models/<uid>`.
- I rendered every row. Textures are 1024 px maximum. Scales are arbitrary, so set the size given.

**Use**

| uid | shard | author, title | tris / MB | set size to | look |
|---|---|---|---|---|---|
| 055ff8a21b8d4d279debca089e2fafcd | 125 | DanielZhabotinsky, Modern Hatchback | 10101 / 3.3 | units are inches, x0.0254 = 3.84x1.72x1.44 | **best find.** White 5-door, blank plates, no logos seen. Separate wheels, doors, tailgate, hood, bumpers, lights; each door has its own GLASS and INTERIOR mesh. GLASS is BLEND. Author says it borrows design features from a real small car, so change grille and lamps a little |
| 7fd6e15785fa4aa9bfd6e31eb7c97ba6 | 107 | DanielZhabotinsky, Generic sedan 2010 | 12862 / 1.4 | inches, 4.36x1.71x1.44 | badge-free saloon; body one mesh, wheels, glass and interior separate; untextured. Second parked car |
| f4440ba1c72f42bb887110ada7dcf3ca | 080 | ChubbyPanda, Public Bin | 3952 / 2.0 | 1.07 high | green 240 L wheelie bin; best ready one; small mark on side |
| 27ae2319ba184d2588ba015f08058cbc | 005 | karlwirbelwind, [CC0] Garbage Bin | 7782 / 3.4 | 1.07 high | two wheelie bins, one open. Title says CC0, metadata says BY: credit it |
| 9044ac8d545747e3959278fbe36fce8b | 107 | dk_artist, Garbage Bin | 85632 / 12.4 | 1.07 high | best EN 840 shape; decimate; remove moulded logo and "01 29" |
| 2b359b9b474a421b9532dea5342bff25 | 134 | FameProductions, Street bin | 1760 / 3.3 | about 1.3 high | black and gold LITTER bin; very British |
| 9b9db79ae21c4e118423efae658e7fb7 | 031 | FameProductions, Street Bollard | 1504 / 2.4 | 1.0 high | black and gold cast iron; right |
| f475b7954bae4acdb00183171744aece | 143 | kaimoisch, Concrete Bollard Scan | 4092 / 2.8 | 0.9-1.0 high | real scan, granite aggregate |
| cefd7b719af84692bf25fb8a8d57b506 | 134 | FameProductions, Junction box | 2074 / 3.6 | 1.2-1.4 high | green peeling telecom cabinet, no lettering |
| f7a5ebb93942402bb94225399d58b15e | 025 | FameProductions, Bike Rail | 560 / 3.5 | 0.75 high | Sheffield stand |
| 85e13761e92345418f83d11a23157faa | 129 | FameProductions, Traffic Cone | 748 / 2.8 | 0.75 high | right |
| 2f9aa03ede3a46a0888e76fed382667f | 131 | sousinho, Old rubbish Skip | 1900 / 2.6 | about 1.8x3.4x1.2 (supplied about 2x too large) | yellow UK builder's skip |
| 2a09091d4e7b4539abe03f6a50762409 | 154 | rocz3d, Fence Barricade 03 | 2104 / 1.2 | 2.13x0.50x0.90 as supplied | steel crowd barrier |
| d30bd5cc3eeb4052904fd85988402868 | 142 | maestronoov, Pallet | 2160 / 2.3 | 1.2 long | textured; good |
| 08d23d386ea54399bf56e5f01a392674 | 039 | zachiar, Rusty Bicycle | 4970 / 5.0 | about 1.75 long | chained wreck |
| 467c6873188044ee85066fa3cea957f5 | 100 | andyvargas, Bicycle | 10900 / 1.0 | cm, 1.64 long | clean fixie, no brand, slightly stylised |
| 82818c1deeb24b2fbe84ba6cc20f79ef | 023 | FameProductions, Street lamp post | 3062 / 4.3 | about 3.9 high | gas-lantern column, 10x lighter than street_lamp_01 |
| d671d93577b546b3bc8eda586ee75b31 | 099 | step, Gas Bottles Set | 4788 / 9.9 | tallest about 1.3 | red, blue, grey; check lettering |

**With work, or background only**

| uid | shard | note |
|---|---|---|
| f318b6e1cceb4473a1c35dc9196fd1a4 (spogna, EUR pallet scan) | 053 | 497466 tris, 16.7 MB; decimate, check stamps |
| fdce9ba3485c4ff8a010616c69995a0a (LadyLionStudios, British bins) | 123 | 1512 tris after deleting its sky-dome mesh |
| b3fe7a97e1a241d6b77496a9efda65c8 (francoisespagnet, No entry) | 092 | 878 tris; pictogram right, square post not UK |
| 5df877728aa54fd4b35d54bfe2f5c39b (FameProductions, Red Post Box) | 082 | 940 tris; no cypher seen; see section 5 |
| 78be7bf672ad4ccc8ec28637307d4ac2 (ministephen, UK Terraced Shop) | 056 | 19975 tris, 256 px textures, invented name; shape reference |
| 3d3bffd55f1541e38200c2455e4875ae (LadyLionStudios, GB floor deco) | 144 | photos of real UK covers; reference only |
| c07ae5e9ed614152a72acbed1026ffb9 (sebbe613, White Van) | 136 | 7344 tris; recognisable real van with maker's badge on wheel caps; reshape or avoid |

**Real UK scans, not downloaded or seen (35-41 MB each)**
- artfletch, about 1 M tris each:
  - Brick Lane Bollard, a299f73e6d004d70a14301197fa868f5, shard 114
  - Bollard Thurloe Place, 16769baddb234f378315da4df45e7a76, shard 021
  - Manhole Cover With Wooden Setts, 3aafae2302ee45c6b592cc2544cf41d9, shard 016
- LadyLionStudios Sidewalk Curb, db5a1e839a0640b08b64163f4f650bd0, shard 035, 330783 tris.

**Reject**
- 59323ba9910343a5affcfd647863c178: real council name and logo.
- c4008123...: dish with a broadcaster's logo.
- 2eede235..., 3664f42a...: royal cypher.
- 8ab0dd71..., d1bf6285...: phone boxes with crown.
- f2d30a742e3243b5b702512246376ee8, aa6990763bd145ec954a0c41e9beb3f0: US dumpsters.
- fba6b5a8afdd4eb0a43be29aabceb3d6: US bins.
- 9f1bc274c8c941d091e2331aa07b5f5b: US frame scaffold.

## 2. Textures
All CC0.
- PH = `https://polyhaven.com/a/<id>`
- AC = `https://ambientcg.com/a/<id>`, download `https://ambientcg.com/get?file=<id>_2K-JPG.zip`
- "Use at" is the tile width that gives true UK coursing. I measured it by FFT on the diffuse map; several declared sizes are wrong.

**Brick**

| id | src | declared | use at | look, use |
|---|---|---|---|---|
| yellow_brick | PH | 2.0 m, 26 courses | **2.0** | London stock, true to size; best |
| yellow_bricks | PH | 2.0, 11 | 0.83 | pale limewashed stock |
| brick_4 | PH | 0.5, about 14 | 1.05 | red with header courses, lime pointing; very English |
| brick_wall_09 | PH | 2.01, 30 | 2.25 | soft pink-red, even |
| red_brick | PH | 1.4, 20 | 1.5 | red stretcher bond; rear or 20th century |
| medieval_red_brick | PH | 2.0, 30 | 2.25 | old red |
| red_brick_03 | PH | 1.0, 14 | 1.05 | dark red |
| brick_wall_02 | PH | 2.0, 20 | 1.5 | reclaimed, flush mortar |
| brick_wall_11 | PH | 4.0, 48 | 3.6 | dark brown stock |
| factory_brick / church_bricks_03 | PH | 1.5, 16 / 1.2, 36 | 1.2 / 2.7 | variants |
| Bricks101 / Bricks097 | AC | none | 1.8 / 2.4x1.2 | clean red / sooty red |
| Bricks012 / 026 / 074 | AC | 074: 3.0 m | 1.35 / 1.13 / 3.45 | variants |
| plaster_brick_01 | PH | 2.7 | 2.7 | brick with green mossy render; yard wall |
| painted_worn_brick / painted_brick | PH | 1.8 | 1.5 / 1.65 | painted cream / blue |
| whitewashed_brick | PH | 2.0, 28 | 2.1 | white |
| PaintedBricks004 (001 blue, 003 green, 005 black) | AC | 004: 1.55 | not measured | pale grey |

**Render, stone, block**

| id | src | declared | use at | look, use |
|---|---|---|---|---|
| white_stucco | PH | 2.0 | 2.0 | clean stucco |
| painted_plaster_wall | PH | 2.0 | 2.0 | slightly dirty; in repo |
| white_stucco_02 | PH | 1.8 | 1.8 | pitted |
| concrete_wall_001 | PH | 1.5 | about 0.95 | horizontal joints; channelled ground-floor stucco |
| worn_mossy_plasterwall | PH | 1.8 | 1.8 | yard |
| sandstone_blocks_08 | PH | 3.0 | 1.5 | honey ashlar, like Bath stone |
| seaworn_sandstone_brick | PH | 1.69 | 1.69 | 211 mm courses |
| Travertine009 | AC | 1.2 | 1.2 | plain pale stone for sills |
| concrete_block_wall | PH | 2.0, 8 courses | 1.8 | 225 mm block; yard |

**Ground**

| id | src | declared | use at | look, use |
|---|---|---|---|---|
| **large_floor_tiles_02** | PH | 3.0 | **1.8** | 600x600 dirty grey slabs; best footway |
| large_grey_tiles | PH | 3.0 | 1.8-2.0 | York stone flags, mossy joints |
| concrete_pavement | PH | 1.8 | 2.7 | 900x450 staggered |
| concrete_tiles_02 / brick_pavement_04 | PH | 1.8 / 2.0 | as declared | 600x300 grey / dark block paving |
| TactilePaving002 / 006 | AC | none | set to 400 mm units | white blister; tint buff or red |
| **tarred_gravel** | PH | 2.2 | 2.2 | dark with pale chippings, UK hot rolled asphalt; best road |
| clean_asphalt | PH | 2.1 | 2.1 | new patches and trenches |
| asphalt_02 | PH | 3.0 | 3.0 | long open crack |
| aerial_asphalt_01 | PH | 30 | 30 | large-scale tyre-mark variation |
| Road013C / 012B / 015C | AC | none | about 7.5 (from sister maps) | reinstatement patches / plain / cracked; no lines |
| AsphaltDamage001 / AsphaltDamageSet002 | AC | 1.2 / atlas | as is | decals |

- asphalt_04 (in repo) is too pale for a UK road (mean 134,129,126 against 64,60,54 for tarred_gravel).
- Avoid Road001-007 (baked lines) and Road008-011 (American yellow centre lines).
- Kerb: no tiling scan exists. Use Granite002B or Granite005B (AC), or granular_concrete (in repo), with modelled joints.

**Roof, metal, wood, rubber**

| id | src | declared | use at | look, use |
|---|---|---|---|---|
| **grey_roof_tiles_02** | PH | 1.5, 11 courses | 2.2 | Welsh slate at 200 mm gauge; best |
| roof_slates_03 | PH | 3.0, 29 | 5.8 | alternative |
| **painted_metal_shutter** | PH | 2.0, 31 slats | 2.33 | grey, 75 mm laths |
| rusty_metal_shutter / worn_shutter | PH | 1.9 / 1.37 | 2.25 / 2.2 | rusty / black |
| worn_corrugated_iron / corrugated_iron_03 | PH | 1.8 / 2.0 | 1.22 / 4.6 | 76 mm pitch |
| box_profile_metal_sheet | PH | 2.0 | 2.0 | yard roof |
| PaintedWood007A / 008A / 009A / 003 | AC | none | grain only | navy / pale blue / green / red shopfront wood |
| black_painted_planks | PH | 1.6 | 1.6 | vertical boards, yard gate |
| PaintedMetal010 / 011 / 012 | AC | none | by eye | white with rust |
| PaintedMetal006 | AC | none | by eye | green |
| green_metal_rust | PH | 1.0 | 1.0 | skip, yard door |
| Rust001 | AC | decal | by eye | rust climbing from a bottom edge |
| Rubber004 | AC | 0.75 | 0.75 | tyres, seals |

PaintedMetal015, 017 and 018 carry lettering: no.

**Covers, decals, fence**

| use | ids (AC unless noted) |
|---|---|
| Covers | ManholeCover007 (clean); ManholeCover011, 0.9 m (blur small text); Grate002 gully (faint text, one leaf) |
| Covers, do not use as is | ManholeCover001, 002, 003, 005, 006, 008, 009, Grate001: real maker, gas-company or DIN text |
| Road paint | RoadLines003, 004 (worn white); RoadLines020A/B/C (yellow, clean to worn: take one bar). RoadLines019 letters are not the UK alphabet |
| Leaves | ScatteredLeaves003-007 (006 sparse, best); LeafSet021, 028 (maple), 015 (beech), 030 (oak) |
| Dirt | ChewingGum001, 002 (excellent for UK paving); Leaking001, 002, 005 (dirt runs); 003, 004 (green algae); 006 (one pipe streak) |
| Moss | Moss001 (0.45 m), 002-004; concrete_moss (PH, 3.0 m) |
| Stickers, tape | GraffitiSet001 (16 invented tags, 1.2 m); Tape001 yellow-black; Tape002 red-white |
| Chain link | Fence003 clean, 004 torn, 006 rusty; Fence007, 008 square mesh |

**None exists:** tarpaulin (use rough_linen plus modelled folds), posters or printed stickers, shop signage, sash-window facade (Facade001-025 are office towers), tiling kerb.

## 3. HDRIs
Poly Haven, CC0. Sun elevation measured from the files.

| id | sun elev | verdict |
|---|---|---|
| **urban_street_04** | 29.3 deg | keep. London, partly cloudy |
| red_church | 16.0 | lowest sun, clear sky; closest in height |
| german_town_street | 18.8 | thin cloud, open road |
| wide_street_02 | 19.9 | cleanest clear-sky donor |
| pretville_street / greenwich_park | 21.3 / 23.4 | second choice |
| docklands_02 / crosswalk | 34.6 / 38.5 | too high |
| urban_street_01, 02, 03 | overcast | shape reference; 01 shows real double yellows and black bollards |

- The photo's sun is 29.3 deg and the scene's is 10.5. Shadows on its ground and facades will not match. Use it for sky and distance only, and cover its near buildings with real geometry.
- **What the new street should agree with, seen looking west:**
  - Right (-z): white stucco terrace, 4-5 storeys, porches, iron balconies, rounded corner bay, channelled ground floor.
  - Left (+z): brown brick villa with white dressings and trees, then white houses and a red-brick mansion block with stone bands.
  - Also black swan-neck lamp posts, tall chimney stacks with pots, white parking-bay marks.

## 4. To model by script
S = standard or regulation I am sure of. T = typical size. mm unless noted.

| item | dimensions |
|---|---|
| Kerb | S precast 125x255x915. Upstand 100-125 (T); dropped 25 for vehicles, 0-6 for pedestrians. Old granite 150 wide or 300x200 (T). The present 0.15 wide with 0.13 upstand suits granite |
| Footway | 2.0 m or more wide, crossfall 1:40; the layout's 2.67 m is fine. Slabs S 600x900, 600x750, 600x600, 600x450 at 50 or 63 thick; 450x450x70; 400x400x65 |
| Tactile | S 400x400, blisters 25 dia x 5 high at 64-67 centres. Buff uncontrolled, red controlled |
| Carriageway | T lane 3.0-3.65 m, two-way 6.0-7.3 m, residential 5.5 m, bay 2.0 x 5-6 m |
| Yellow lines | S TSRGD 1017 single, 1018.1 double. 50, 75 or 100 wide, gap = line width, T-bar at end. About 250 from kerb (T) |
| White lines, up to 40 mph | S 1008 centre: 2 m mark, 4 m gap. 1004 warning: 4 m, 2 m. 1005 lane: 1 m, 5 m. All 100 wide. 1003 give way: two rows 200 wide, 600 marks, 300 gaps, 300 apart |
| Zebra, Belisha | S stripes 500-715; amber globe 275-335 dia, underside 2.1-3.1 m; black and white post |
| Covers | S EN 124 B125 footway, D400 road. T openings 600x450, 600x600, 450x450, 300x300; stop-tap 150x150; gully 450x450 every 30-40 m; coal plate 300-350 dia |
| Lamp column | T 5-6 m (main road 8-10); shaft 76 dia; base 114-140 dia to 1.2-1.5 m with door; 0.8 m from kerb |
| Sign | T post 76 dia, plate underside 2.1-2.3 m, roundel 600 |
| Bollard, cycle stand | T 1.0 m high, 100-200 dia, 1.2-1.5 m centres, 0.45 m from kerb. Stand 750 high, 48-50 tube |
| Overhangs | T 2.3-2.4 m or more above footway, 0.45-0.5 m back from kerb |
| Brick | S 215x102.5x65 + 10 joint = 225x75. Old stock about 222x108x66, 4 courses = 305 (T). Flemish bond before about 1914. Walls 215, 328 |
| Storeys | T ground 3.4-3.6 m, upper 2.7-3.0, parapet 0.6-1.0; three storeys about 10 m |
| Shopfront | T plot 5-7 m; stall riser 450-600; transom 2.1-2.4 m; fascia 380-600 with underside at 2.6-3.0 m; pilasters 225-450; door 900-1000x2100 |
| Sash window | T 900-1100 x 1500-1800 first floor, 1200-1500 above; stile 45-50, meeting rail 35-40, bottom rail 75-100, glazing bar 19-22; glass 3-4; reveal about 100; stone sill 75-100 projecting 50 |
| Slate, drainage | S slate 500x250 at 200-210 gauge. T downpipe 68 PVC, 75 or 100 iron; gutter 112; soil pipe 110 |
| Roller shutter | T 75 laths, steel 0.7-0.9; box 250-400 square; guides 65-100 |
| Wheelie bins | EN 840 class. 240 L 1070h x 580w x 740d, 13-15 kg. 140 L 1055x480x550, about 10 kg. 1100 L 1370w x 1070-1115d x 1380-1470h, 55-65 kg plastic or 120-130 steel, 200 castors |
| Skip | T 6 cu yd about 3.4x1.7x1.2 m |
| Pallets | S EUR 1200x800x144: 11 boards 22 thick, 9 blocks, 78 nails, about 25 kg. UK 1200x1000x about 150 (T) |
| Scaffold | S tube 48.3x4.0, 4.37 kg/m; boards 225x38. Lift 2.0 m (T) |
| Site items | T fence panel 3.5x2.0 m; cone 750 or 450 |
| Hatchback | T small 4.0-4.1x1.75x1.45 m, wheelbase 2.5-2.6, 1100-1200 kg. Mid 4.3x1.8x1.45, wheelbase 2.62-2.65, about 1300 kg. Tyre 205/55R16 = 632 dia |
| Van | T medium 5.0-5.3x1.95-1.99x1.95-2.0 m, wheelbase 2.93-3.3, 1800-2000 kg. Large 5.5-6.0x2.0-2.05x2.5-2.7 |
| Car panels and glass | T skin 0.7-0.8 steel, inner 0.6-0.7, door beam 1.5-2.5; bumper PP 2.5-3; lamp PC 2.5-3. Windscreen laminated 2.1+0.76+2.1; side 3.2-4 and rear 3.2-3.5 tempered |
| Number plate | S 520x111; letters 79x50, stroke 14, spacing 11, group gap 33; white front, yellow rear |
| Other | T bus shelter 2.6-3.9x1.3-1.6x2.4-2.5 m, glass 8-10 tempered; dish 430 or 600 |

**Must be made, no usable source:**
- Buildings: shopfronts, sash windows, house doors, awnings, chimney stacks and pots, UK gutters.
- Street: UK lamp column, UK sign posts, unlettered covers, street tree (London plane).
- Other: van, 1100 L bin, tube scaffold, satellite dish, all posters and signs.

## 5. Real names and rights
- **Leave out or make plain:**
  - pillar box with cypher or lettering, red phone box, transport roundel
  - car badges, gas-cylinder and beer brands
  - council, estate-agent or utility names
  - real postcodes and phone numbers
- **Number plates:** use a first pair containing I or Q, which is never issued.
- **Paint out if used:**
  - Poly Haven: plastic_crate_01 "GALLER STORAGE"; plastic_jerrycan "The Old Man"; propane_tank logo; security_camera_01 "FocusSpy"; security_camera_02 badge; portable_generator "EN2500"; compost_bags "Garden Haven"; wooden_crate_02 "W EC"; utility_box_01/02 DANGER stickers.
  - Objaverse: 9044ac8d logo and digits; c07ae5e9 wheel-cap badge.
- **Record:** every CC-BY item needs author, title, link and "changed" in `assets/LICENSES.md`. Already listed there: covered_car, trashbag, urban_street_04, asphalt_04, large_square_pattern_01, painted_plaster_wall, granular_concrete.
