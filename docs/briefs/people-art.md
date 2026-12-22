# People: finish the bodies, faces and clothes

Caches: `people`. Paths: `assets/people/`, `spec/people/`, `web/public/assets/people/`.

p01 is skinned, dressed (plaid shirt, belt, jeans, boots) and looks good in the renderer at room distance. The generator is `assets/people/build/people.py`; each stage caches in `/tmp/people/out`.

Finish p01 to final quality before the others. What looks fake today, in order:
- hair reads as a cap; needs strand cards with broken silhouette, hairline and sideburns, and stubble
- face too smooth and doll-like: pores, colour variation, asymmetry, eyelids with thickness, wet line, lashes, ears
- shirt collar opens a gap to the neck when the head turns; sleeve cuffs flare like bells; jeans lack side seams, fly, pocket openings and knee folds; trouser hems have loose yellow threads sticking out
- jeans blow out to white in full sun: check albedo (denim is 0.05 to 0.25)
- fingers and hands need tendons, creases and nail detail for close-ups on a pistol
- cloth in deep poses (sitting, arm up, arm across) needs believable folds: consider pose-dependent wrinkle normal maps driven by joint angles, document the driving rule for the renderer

Then the poses that matter in this game: slumped against a wall, face down with one arm under, folded over at the waist, crawling, two-handed pistol stance, hand pressed to the shoulder.
Then `shooter` (different face, hair, jacket or work shirt and gloves optional), p02 to p05: different ages, skin tones, builds, clothes, hair; one wears a soft armour vest over the shirt. Convex hulls in `spec/people` must follow the clothed surface so a body rests on its real shape.
Budget: 60 to 90k triangles and about 12 MB each.
Judge in the game's own renderer (`web/tools/shot.mjs`, `web/src/render/dev`), in full sun, in shade and in the flash, and in Cycles against photographs.
