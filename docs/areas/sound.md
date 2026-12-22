# The street's sound, and the survey it was built from

## What was built

- **Pockets of air.** The engine knows the shop and, per area, the box in `sound` plus the boxes in `sound.also` (the passage). A side is brick, glass or a hole wherever the solids and panes say so, on a half-metre grid; broken panes become holes. `sound/src/space/outside.rs`. Each of the engine's emitters has a carrier there, `sound/src/space/outside/carrier.rs`: its signal again, in a ring long enough for the houses opposite. With the sound and the ear both in the shop the carriers are silent and the shop answers as it does alone.
- **Doors.** The shop's front panes and the open mouths between pockets. A sound on the far side comes through each door that lets most through, round its edge if it must, and is answered by the space it is made in and by the space the ear is in. Whole shop glass lets about -25 dB through in the middle, a hole what its size lets through. The loudness law counts the glass as part of the source: a shot behind a pane is heard about 14 dB louder than in proportion, or it would be fainter than a step.
- **Echoes outdoors.** Mirror images of the fronts, spread over the depth of sills and reveals; what the fronts scatter, as a tail that thins out along the street and into the sky; and the town behind the roofs, half a second to two seconds later. The ear hears what comes back by its own level: everything 30 ms or more after the sound is lifted a little, and the tail dies away at the rate the loudness law gives it, 1/0.435 as slowly. In pascals (`raw`) neither happens.
- **Askew walls.** `sound.flanks`, the houses along the side street: the ways over up to four of them are followed one by one, each leg checked against the fronts. `sound/src/space/outside/flank.rs`.
- **Ground.** `look` of the solid underfoot (`flags`, `kerb`, `asphalt`, `setts`, `earth`, `yard_concrete`) says how a sole, a case or a brick sounds on it, `sound/src/ground.rs`. Any other look sounds as the shop's floor does.
- **Bed.** A main road some streets away, wind, a blackbird, a wood pigeon and sparrows, `sound/src/bed.rs`. A shot silences the birds for 20 to 60 seconds. Indoors the shop's tone takes over.
- **Numbers.** Panes and props of an area count on from the shop's, as in the simulation. Solids get numbers from 100000 up.
- **The page.** `Sound.setAreas(areas)` after `setRoom`. The ears stay in the air around the shooter's chest, and cross over as it walks through the front (`web/src/audio/ears.ts`).

A new area needs a `sound` block to be heard outdoors. Without one its things have numbers and sizes, and everything sounds in the shop.

Checks, all from the root of the repo:

- `/opt/tr/bin/python sound/street.py` plays the test scores and holds times and levels against geometry (wavs in `/tmp/w/sound/street`).
- `python3 sound/same.py before after [folder]` compares two builds of `render_wav` on the shop alone, bit for bit; `node sound/same.mjs before.wasm after.wasm area.json` does it for the browser's build.
- `cargo test --release` in `sound/`; `bench spec/room.json --area web/areas/street/area.json` for the cost.
- `node tools/score.mjs takes/street.mjs out/name` in `web/` makes a score of a real scene in the street.

# What in the sound engine assumes one room

A survey made on 2026-12-22 at commit 955694b, read only. Line numbers are of that commit. The layout has changed since: `docs/AREAS.md` is right where they differ.

Read-only: I changed nothing in the repo. Results marked [ran] come from there; numbers marked [suggested] are mine, not from the repo. There is no sound/README and no sound doc beyond the CONTRACTS event table.

## 1. How the room makes echo and reverb

**Path**
- `introduce()` in web/src/app/main.ts:149-154 calls setRoom, setProps, setPeople, nameGunSounds. It can run twice per round (main.ts:44 and :59).
- web/src/audio/index.ts:119-123 sends only `{ size, solids, panes, props }`. `open` and `walls`, which Rust can read, never get through.
- ffi.rs:50 → engine.rs:130 `set_room` → room.rs:141 `Room::from_json`.

**The room is one shoebox**
- room.rs:148-149: `lo = [-size[0]/2, 0.0, -size[2]/2]`, `hi = [size[0]/2, size[1], size[2]/2]`. No origin offset is possible.
- **Six wall absorptions:** `wall_absorption` (room.rs:413) takes 14x14 samples per face, each using the nearest solid or pane within 0.15 m, else a fallback name (room.rs:169-173). They are baked once, so broken panes do not change them.
- **Blockers:** room.rs:200-208 keeps only solids and panes whose centre is more than 0.15 m inside the box.

**Early echoes** (space.rs:199-373 `Emitter::taps`)
- **Image sources:** shoebox lattice, order 3 for muzzles and 2 otherwise, plus y/z flutter up to 9 or 5 (space.rs:257-319).
- **Blockers:** one reflection off at most 6 blocker faces (space.rs:321-351).
- **Obstruction:** `Room::obstruct` (room.rs:272) gives mass law plus edge diffraction.
- **Limits:** keep the strongest 44 or 14 taps (space.rs:354). Path time is cut at `REACH = 0.2` s (space.rs:16, 240, 282).

**Tail**
- 32-line FDN (space.rs:536-679). It is sized by mean free path; decay comes from `rt60` (room.rs:240, Eyring).
- Per-emitter send is at space.rs:365-371 (`312.0 * t60 / room.volume`).
- Shop: V 288 m3, RT 1.04 s at 500 Hz [ran].

**Already correct at any distance:** 1/r and ISO 9613 air loss per band (space.rs:219-221, materials.rs:112). Values are 0.0008, 0.0038, 0.0167 and 0.16 dB/m at 170, 700, 2800 and 10000 Hz [ran].

**Listener**
- `earPosition(camera, size)` (index.ts:77-88) puts the ear on the line from the focus back to the camera, `off = min(depth, max(0.35, 0.9*seen))`.
- It is clamped to the shop box with a 0.25 m pad (index.ts:85-87), then again in Rust (space.rs:207, pad 0.05).

**Source or listener at x=-15 today**
- **Source:** clamped twice, at engine.rs:241 `self.room.clamp_inside(pos, 0.01)` and space.rs:208. It sounds from x=-5.99.
  - Shot at x=-15, ear at x=-1.5: first arrival 17.3 ms, against 16.8 ms for a shot really at -5.99. The true value would be about 43 ms [ran].
- **Listener:** clamped to x=-5.75. Shot at -15 with ear at -12: arrival 5.0 ms, sounding about 0.25 m away, with full shop reverb [ran].
- **`Room::flight` (room.rs:314) is not clamped:**
  - From (-15,1.4,0) it returns 0 going west and 21 going east. From (-8,1.4,0) it returns 0 going west [ran].
  - So a shot fired west in the street has no supersonic crack (score.rs:466-467 `src < far`).
  - Ricochet whines shrink to the 0.02 s minimum (score.rs:656).
- **Breaking any shopfront pane (indices 0-9) changes nothing:** max sample difference is exactly 0 [ran]. Those panes sit at x=-6.12, outside the box, so they are not blockers. Only `partition_glass` (index 10) is.
- **`"open": true` exists** (room.rs:143, space.rs:249-255) but is unreachable from TS. It gives direct sound plus one ground image mirrored about literal y=0 (`-src[1]`), no facades and no tail.
- **Room tone** (engine.rs:466-502) is always "street through the shop glass" from x=lo[0], plus 50 Hz mains hum, wherever the ear is.

## 2. Materials

**Lookup**
- Ids are the row index of spec/materials.json, compiled into sound.wasm by `include_str!` (materials.rs:82). There are 24 rows, 0-23.
- Acoustic data is a hard-coded `TABLE` by name (materials.rs:38-66): `(name, Family, E Pa, eta, nu, grain m, absorb[125..8k])`. Density comes from the JSON.

**What a new material needs**
1. Append the row at the end of spec/materials.json. Existing ids, and so existing event hashes, stay the same.
2. Add a `TABLE` row. Otherwise it silently becomes concrete (materials.rs:75), and test `every_material_has_acoustic_data` (sound/tests/engine.rs:41) fails.
3. Rebuild with sound/build.sh; `web/public/assets/audio/sound.wasm` is committed. A stale wasm clamps id 24 to the last row, `shell` (hull plastic) (materials.rs:90-92) [ran].
4. Check the name-specific branches:
   - score.rs:144 and :214: every Stone except "tile" is crushed and dry.
   - score.rs:566-571: bullet hardness.
   - score.rs:292-293 and :353: foot, flesh and sole.
   - score.rs:553, :579, :633, :645; room.rs:204; objects.rs:88-114.
- An unknown name in a solid becomes id 0, concrete (materials.rs:85).

**Suggested rows [suggested]**
- `("asphalt", Stone, 5e9, 0.10, 0.35, 3e-3, [0.02,0.03,0.03,0.04,0.05,0.07,0.09])`, density 2350.
- `("paving", Stone, 30e9, 0.02, 0.2, 0.7e-3, concrete's absorb)`, density 2300.

**Footsteps now**
- spec/room.json already has solids `pavement`, `kerb` and `road` (24 m in z, x -6.33 to -20.0), all `concrete`.
- A sole impact goes to `thud` (score.rs:290-342), which uses only `soft(&other)` and `other.family == Stone` (score.rs:328). There is no per-floor pitch, grit or hardness.
- Asphalt, slab, concrete, brick and tile would all use the same recipe. The random draw differs because the mat id is in the event hash (score.rs:95-99).
- `rub` for soles ignores the floor completely (score.rs:352-369).
- E and grain matter only for hard objects: cases, guns, debris (score.rs:141-145, 371-372).
- **Fix:** a small per-`other_mat` tweak at score.rs:326-331 (`bright`, shower count, band). Keep the rng draw order for existing materials.

## 3. What a street needs, and the smallest interface

### Tested idea: an area is a second `Room` with explicit bounds and missing faces

A list of planes is not needed. The existing lattice gives slap echo if an open face has mirror gain 0.

[ran] Scratch patch of about 10 lines, box x -22..-6.33, y -0.15..10, z ±16, with roof and z ends open and the tail off. Pistol shot at (-8,1.45,0.1):

| Time after shot | Peak level |
|---|---|
| 0-10 ms | 0 dB |
| 50-70 ms | -56 dB |
| 70-80 ms | -24 dB (slap) |
| 160-170 ms | -36 dB (second return) |
| after 200 ms | under -80 dB |

- It used 12 taps against 44 in the shop, and about 0.2 % CPU against 0.9 % for one shot. This was one shot only, not a busy scene.
- Slap delay is about 2 x distance to the far facade / 344: 81 ms at 14 m, 116 ms at 20 m.

### Data an area hands over

An optional `"sound"` block beside solids, panes and props:

```ts
interface AreaSound {
  lo: Vec3; hi: Vec3;            // air box in world metres: [-22,-0.15,-16], [-6.33,10,16]
  /** x lo, x hi, ground, top, z lo, z hi. null = open air, no reflection. */
  faces: [string|null, string|null, string|null, string|null, string|null, string|null];
  /** Facade depth variation, m. Splits each slap into a few arrivals so it is not one clean ping. */
  relief?: number;               // [suggested] 0.3
}
sound.setArea(slot: number, area: AreaSpec | null, bodies: ArrayLike<number>): void
```

- Tail is off when `faces[3]` is null. No separate openness number is needed.
- Openings to the shop need no data. They are the shop panes that touch its box face, plus their broken flags. The fire door will need an open/shut state later; today it is fixed solids.

### Where it goes in the code

1. **room.rs:141-149:** read optional `lo`, `hi` and null walls. `mirror()` (room.rs:263) must return exactly 0 for a missing face, because its current floor is `.max(0.02).sqrt()` = 0.14.
2. **engine.rs:23:** add `outside: Vec<Room>` and `fn space_of(p)`. Choose the space per point wherever `self.room` is used for position:
   - engine.rs:241 (clamp)
   - engine.rs:415 (Scene)
   - score.rs:208, :383, :592, :600, :615, :628 (`solid_at`)
   - score.rs:466, :656 (`flight`)
   - score.rs:699, :709 (panes)
3. **ffi.rs:** new `sound_set_area(h, slot)`. Do not call `set_room` again when an area loads: it clears `room.broken` (room.rs:214) [ran], and TS will not resend because of `this.gone` (index.ts:150).
4. **space.rs:199 `taps`, when source and listener are in different spaces:**
   - Take the best one or two openings, with `q` the point on the opening nearest the straight line.
   - Run the listener's lattice with source `q`, extra path `|src-q|`, and gain 1 if broken or mass law if whole.
   - Whole 6 mm glass by the engine's own law is -21, -33, -45 and -56 dB at 170, 700, 2800 and 10000 Hz. The brick pier is -53 dB at 170 Hz.
5. **Tail across the opening** (scale `send`, space.rs:365-371):
   - Shop heard outside: power x Sτ/(8πr²). All front glass is 12.4 m²; fully broken that is -12.6 dB at 3 m and -18.6 dB at 6 m.
   - Street source heard inside: power into the shop tail x Sτcosθ/(4πr²).
6. **engine.rs:466 `tone`:** with the ear outside, drop the hum, raise the street level and widen it. Keep the rng draws unchanged.
7. **index.ts:77-88 `earPosition`:** clamp to the box that holds the focus point, not the ear point. A camera behind the shop would otherwise put the ear inside or above the shop while the shooter is in the street.
8. **web/src/app/studio.ts:118 and sound/src/bin/render_wav.rs:** the offline score must carry areas too.

### Limits to plan for

- **REACH = 0.2 s** cuts the second return on a 20 m street (232 ms). Make it per space (about 0.45 s outside, [suggested]). It also sets emitter life (engine.rs:440), ring clearing (space.rs:131) and TimeMap keep (engine.rs:98), so the shop must keep 0.2.
- **Slow motion:** `RING = 1<<17` frames is 2.73 s heard. The slap survives at x0.05 (-28 dB) and is gone at x0.01 [ran]. By arithmetic it is also gone at x0.02 (54 ms of simulated time). There is no tail outside to hide this. `1<<20` for the 3 muzzle emitters only costs about 48 MB.
- **Ground image:** pavement at -0.02 inside a box floor at -0.15 gives footsteps a false 0.26 m path difference, a notch near 660 Hz. For area points, mirror about the top of the solid under the source.

## 4. Messages and fields that break or mislead

| Field | Problem | Where |
|---|---|---|
| all events, px..pz | clamped into the shop box | engine.rs:241, space.rs:208 |
| 6 bullet_hit, py | read as height above y=0; chips land at y=0.02. In the yard (ground +1.0) chips fall 1 m too far, land late and sound from underground. Street error is only 0.15 m. Already wrong on the shop landing (1.02) | score.rs:562, 667-679 |
| 9 shatter | fall height and shard position assume floor 0 (`.max(0.02)`, y 0.05) | score.rs:721-724 |
| 8/9 idA, `set_pane`, `input.panes[i]` | bare index into shop panes (0-10). An area pane must be numbered after them and split by space, or it hits the wrong pane or none | score.rs:699-709, engine.rs:154, index.ts:149 |
| 1/2/3 with id 0 (static) | no solid id: sound looks up the nearest solid of the same material within 0.12 m. Area solids are unknown and get default sizes | room.rs:342-352, score.rs:807 |
| fixed body keys | solids+panes index (860 now) shares numbers with `900+pane` and `1000+mat`. Appending area solids to the shop list collides, and shifts pane keys, which changes their pitch. Use a separate key range per area | score.rs:208-210, 700 |
| `set_prop(id, index)` | index beyond shop props returns 1 and logs "refused" | ffi.rs:73-78, index.ts:126 |
| `set_people(n)` | counts everyone as absorption in the shop, including people in the street | index.ts:132, room.rs:245 |
| `set_listener` | clamped to the shop in TS and in Rust | index.ts:85-87, space.rs:207 |
| 4 muzzle | no crack when fired west outdoors; crack point cut off at the shop wall when fired out through the front | score.rs:466-467 |
| `reset` | clears `broken` for the shop room only; must include areas | engine.rs:226 |

- **No change needed:** kinds 5, 10, 11 and 12 (only the position clamp affects them). Kinds 7 and 13 are not sent.
- **Shop unchanged with no area loaded:** this holds if `outside` is empty, `set_room` is untouched, materials are only appended, and REACH and RING keep their shop behaviour. No existing test checks it: sound/tests/engine.rs has no golden output. Render one `render_wav` take before and after, and compare the files.
