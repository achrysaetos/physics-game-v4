# Guns: finish the pistol's model, then the carbine and the pump shotgun

Caches: `pistol`. Paths: `sim/crates/gunmech/`, `spec/pistol.json`, `spec/carbine.json`, `spec/shotgun.json`, `assets/guns/`, `web/public/assets/guns/`.

1. **Finish the pistol.** The mechanism works (see `sim/crates/gunmech`). The model has all its parts and a half-finished paint and export: `assets/guns/pistol/` with working renders in `/tmp/pistol/r`. Finish to photograph quality at the ejection port and at arm's length: bead-blasted and brushed steel, wear on edges, checkered grips, machining marks, oil, dust in corners, rounded trigger-guard bow (it reads as a flat polygon now), smooth bore (its rim is faceted now), readable part silhouettes. Brass cases with an invented head stamp, extractor scratches, soot, struck primer. All moving parts separate, names equal to the mechanism's part list. Check it in the game's renderer too: `web/tools/shot.mjs`, see `web/src/render/dev`.
   Prove with a strip of one cycle at 1 ms and 0.17 ms steps posed from the mechanism.
2. **Only then the carbine**: gas-operated, short-stroke piston or direct gas, rotating bolt in a carrier, 5.56 mm, 30-round magazine, buffer spring, hammer, disconnector, last-round bolt hold-open, charging handle, safety, iron sights plus a small red dot. Port pressure, dwell and gas system volume decide the bolt speed.
3. **The pump shotgun** now has a thread of its own: `docs/briefs/shotgun.md`.
   Same standard of simulation for each: every part has mass, travel and springs, every round is a body, all outcomes from forces, exact momentum balance, deterministic, `Clone`, events for sound with a `sounds` table, jams that arise from short strokes and loose holds. Same interface as `Pistol` (make it a trait if that helps), so the shooter's hands can use any of them: grip points for both hands, forces on slide, charging handle, pump and loading port.
   Original designs without brand marks, plausible at game level, no manufacturing drawings.

## Where the pistol stands (2026-12-22, evening)

Finished as an object and as a mechanism. A shot costs 36 % of what it did before the deep rounds moved as one body, with the same firing and the same jams over 480 magazines. What is known:

- `KICKS=10 cargo test --release --test kicks pistol` finds 1 case in 7,800 (seed 1282, a round knocked loose while it feeds) that leaves at 25 m/s where the test allows 20. A contact that appears at once is eased apart, and here that pushes on after the two rounds have begun to part (`deepen` in `events.rs`). The normal test run is clean.
- The guns are now a small part of a busy frame. More speed has to come from elsewhere.

## Where the carbine stands (2026-12-22, evening)

Finished as an object: the mechanism with its tests, its sounds, the model with every moving part, live and fired cartridges, the red dot's glass, and textures at 4096, baked with the repaired tools. Strips of one cycle at 1 ms and 0.17 ms: `/mnt/project-files/proof/carbine/`. The views it was judged by are in `assets/guns/carbine/views.py`.

- The game page reads its parts and sounds, but loads only the pistol's model: `this.guns` in `web/src/sim/game.ts` has to list the carbine once somebody holds one.
- Nobody holds it yet. That waits for the pistol's hands. The grip points are in `spec/carbine.json`.
- A texel on it is about 0.2 mm, twice the pistol's, so at the closest zoom its edges are softer than the pistol's.
- The muzzle brake shows soft bands of reflection where a real one has sharp cuts.
