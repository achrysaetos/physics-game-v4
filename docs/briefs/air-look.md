# Air: smoke, dust and the flash

Caches: `room render people pistol`. Paths: `sim/src/air.rs`, `sim/src/wisps.rs`, `sim/src/specks.rs`, the parts of `web/src/render/` that draw them (`air.ts`, `flash.ts`, `glsl/air*`, the flash, thread and grain shaders). The thread "Make the picture photorealistic" owns everything else in `web/src/render/` and is on glass and blood; tell it before you touch a shared pass.

Fresh reviewers looked at the captures. What they found, with cropped pictures in `/mnt/project-files/review/r1/`:

1. **The thread of smoke behind a case is a bent wire** (`port/smoke1.png`, `smoke2.png`): straight rods of one width meeting at sharp corners, with beads, hanging for hundreds of milliseconds. The simulation now sheds less smoke at speed, but it is still drawn as rods between points. Real film shows a faint soft wisp at the mouth of the case that shears, curls, spreads and thins; often nothing at all against a bright background.
2. **The flash is cream foam and the smoke is cotton wool** (`port/flash.png`): an opaque plume longer than the frame with a round glowing ball in the middle on every shot, turning into solid white puffs within 3 ms. Real high-speed film of a 9 mm in daylight: a short bright jet, a dark gap where the gas is overexpanded, a faint ragged orange-pink secondary flame that is mostly transparent, then thin grey gas that lets the background through. Smokeless powder leaves milligrams of smoke, so work the density out from mass and extinction, never by eye.
3. **Soot-like black speckle between the fingers in the light of the flash** (`port/flashhand.png`).
4. **Plaster dust is separate blobs of cotton wool** beside the board, on the shooter's side only (`wall/bothsides.jpg`). Real drywall hit by a pistol round: a small fast cone of fine dust backwards along the path, a larger and slower cone with paper and crumbs out of the far side, then a haze that hangs in the sunbeam, drifts and falls. The far side must get its share.
5. The same test on concrete (grey dust and chips at a shallow angle), brick, wood, tile, and the blast lifting dust off the floor.

Measure where you can: mass of smoke per round, mass of gypsum in the hole, extinction per gram, falling speed by grain size. Every puff must come from the simulation, so the same shot twice gives the same smoke. No two flashes match.

Captures: `cd web && node tools/capture.mjs takes/port.mjs OUT n=1` (ejection port), `takes/wall.mjs` (drywall), `takes/panic.mjs` (whole room). `tools/play.mjs` for the app. Keep the cost down: the simulation's share is measured by `node web/tools/speed.mjs`, and the picture must run on a MacBook Air.
