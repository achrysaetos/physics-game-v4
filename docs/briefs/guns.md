# Guns: finish the pistol's model, then the carbine and the pump shotgun

Caches: `pistol`. Paths: `sim/crates/gunmech/`, `spec/pistol.json`, `spec/carbine.json`, `spec/shotgun.json`, `assets/guns/`, `web/public/assets/guns/`.

1. **Finish the pistol.** The mechanism works (see `sim/crates/gunmech`). The model has all its parts and a half-finished paint and export: `assets/guns/pistol/` with working renders in `/tmp/pistol/r`. Finish to photograph quality at the ejection port and at arm's length: bead-blasted and brushed steel, wear on edges, checkered grips, machining marks, oil, dust in corners, rounded trigger-guard bow (it reads as a flat polygon now), smooth bore (its rim is faceted now), readable part silhouettes. Brass cases with an invented head stamp, extractor scratches, soot, struck primer. All moving parts separate, names equal to the mechanism's part list. Check it in the game's renderer too: `web/tools/shot.mjs`, see `web/src/render/dev`.
   Prove with a strip of one cycle at 1 ms and 0.17 ms steps posed from the mechanism.
2. **Only then the carbine**: gas-operated, short-stroke piston or direct gas, rotating bolt in a carrier, 5.56 mm, 30-round magazine, buffer spring, hammer, disconnector, last-round bolt hold-open, charging handle, safety, iron sights plus a small red dot. Port pressure, dwell and gas system volume decide the bolt speed.
3. **The pump shotgun** now has a thread of its own: `docs/briefs/shotgun.md`.
   Same standard of simulation for each: every part has mass, travel and springs, every round is a body, all outcomes from forces, exact momentum balance, deterministic, `Clone`, events for sound with a `sounds` table, jams that arise from short strokes and loose holds. Same interface as `Pistol` (make it a trait if that helps), so the shooter's hands can use any of them: grip points for both hands, forces on slide, charging handle, pump and loading port.
   Original designs without brand marks, plausible at game level, no manufacturing drawings.

## Where the carbine stands (paused 2026-12-22)

Cal agreed to pause it until walking, getting up, hit reactions and hands are right. What is there works and is merged with the rest:

- The mechanism with its tests, its sounds, the model with every moving part, live and fired cartridges, the red dot's glass, and textures at 4096. Strips of one cycle: `/mnt/project-files/proof/carbine/`.
- The game page reads its parts and sounds, but loads only the pistol's model: `this.guns` in `web/src/sim/game.ts` has to list the carbine once somebody holds one.

Left to do:

- Nobody holds it yet. The grip points are in `spec/carbine.json`.
- Bake it once more (`bash assets/guns/common/make.sh carbine /tmp/carbine 4096`, about ten minutes). `carbine.glb` is older than two repairs in `kit.py`. Chamfers wider than the rounding of their corner may show a small fold (trigger, disconnector, bolt catch, latch of the charging handle, rear corners of the upper receiver), and a face with many corners may be missing.
- The strip at 0.17 ms stops as the case tips out of the port. Let it run from frame 36 to 155 in `assets/guns/carbine/views.py` to show the case leave.
- No fresh reviewer has judged it.
