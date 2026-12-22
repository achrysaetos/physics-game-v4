# Picture: renderer and room light

Caches: `room render`. Paths: `web/src/render/`, `assets/room/`, `spec/room.json` (only corrections), `web/public/assets/room/`, `web/public/assets/sky/`.

The renderer draws the real room and people and is already close to the path-traced reference. The room agent was finishing the bake (`assets/room/bake.py`, `bake_check.py`: light map, probe grid, six reflection probes; only `reflect_bench.exr` exists). Finish both halves as one.

1. Finish the bake, confirm it against path-traced references from the four reference cameras, and remove leaks (a blue-white line along the wall edge behind the bench was one).
2. Then rounds of: take the captures, name the most fake thing, fix it. Known list:
   - brightness and colour against the reference: ours is yellower and flatter; sunlit skin and denim clip to white; shade is a little thin
   - penumbra edges on people show a stipple pattern; needs a clean soft edge
   - no haze shafts visible from the wide cameras yet; dust should show in the beams, subtly
   - the void around the cut-away room should be a quiet dark surround, wall tops and cut faces clean
   - muzzle flash: test as a light that throws every shadow in the room on the walls, one frame at full speed and across frames at 1/100, plume close up from the side
   - bullet hole through drywall with sunlight passing, seen from both sides; crazed and collapsing glass; blood on cloth, on the floor and smeared; case smoke; pistol close-up at the ejection port
   - bodies on the floor: contact shadow and bounce so they sit, not float
   - helper joints from `assets/people/README.md`, wrinkle maps when the people thread adds them
3. Speed on the real target, a MacBook Air (Apple M-series, retina). Make the frame cost visible (GPU timer queries where available, passes, draws, texture memory) and add quality tiers that adapt resolution first. Budget 11 ms GPU and 3 ms CPU with ten people, 500 cases and broken glass in view.
4. No pops: nothing may appear or change in a single frame without a physical cause (shader compiles, texture uploads, level of detail, cutaway fades). Warm everything up before the first picture.
Put comparison sheets in `/mnt/project-files/proof/picture/`.
