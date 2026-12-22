# Make the things that stand in the street

Read `docs/briefs/README.md` first, then `docs/AREAS.md`, `assets/room/README.md` (how the shop's props are made), and `docs/areas/things.md`: a survey of usable CC0 and CC-BY models and scans, each looked at, with real sizes. Base your branch on `claude/project-thread-3xtr8w`. Set up with `tools/setup.sh room`.

**Yours:** `assets/world/things.py` (where each thing stands and the solids or prop it is made of), new files `assets/world/things_*.py` for their shapes and surfaces, `web/areas/street/props.glb`, and texture names starting `t_`. The buildings and the ground belong to "Build out the world around the shop".

**What to make, most visible first:** the builder's skip with its rubble, two parked cars (one modern hatchback, one under a cover), the roadworks (barriers, cones, a sign on a frame, a stack of slabs, a sand bag), bollards, lamp columns, the bus shelter, a telecom cabinet, a litter bin, wheeled bins, rubbish sacks, a blackboard sign, a folding table with two chairs, planters with something alive in them, a bicycle on a stand. Then what a real street has and nobody lists: covers in the footway, a gully, a parking sign, double yellow lines, a dropped coin of chewing gum here and there.

**Rules**

- Everything a bullet can reach is the real material at the real thickness: a car door is two skins of 0.7 mm steel with a gap, its side glass a tempered pane, a tyre rubber, a skip 5 mm plate. The simulation sees boxes and convex hulls only. What a push can move is a prop with a real mass and centre; what it cannot is a solid. A solid is judged thin or thick by its own depth, so hollow things are built from thin boxes.
- Nothing tall may stand in the strip of sun described in `docs/AREAS.md`, or the shop goes dark.
- The surfaces are worn, dirty and British. No real brands, badges, logos, council names, phone numbers or number plates that could exist.
- At most 12 MB for everything, pictures included, and 60,000 triangles: on a real MacBook the game is held back by triangles and draw calls, not by pixels (`docs/AREAS.md`). Record every source in `assets/LICENSES.md`; CC-BY needs author, title, link and "changed".
- Judge each thing in a picture at 1 m and at 6 m, in the street's own light (`assets/world/concept.py` draws the street in Cycles from `area.json`'s layout in about 30 seconds), next to a photograph in your mind. Name the most fake thing and fix it.

**Check** that each prop stands still when the street is left alone, that a car's window breaks, that a round goes through a door and stops in the engine, and that a person can fall against each thing without sinking in.

Hand back to "Build out the world around the shop" by message whenever something usable is ready, the skip and one car first.
