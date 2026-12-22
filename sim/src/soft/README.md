# Moving clothes, flesh and hands

A garment is drawn from a fine mesh skinned to the bones. Here a coarse cage of the same garment is simulated, 2 cm between nodes, and the fine mesh follows the cage. The cage is part of `World`, so a rewind brings back the same cloth and a replay shows it again.

It lives in the simulation and not in a shader for three reasons. Going back must show the same thing twice on every graphics card. The cloth has to touch the hulls, boxes and floor that only the simulation knows. And it has to keep its own time: a step of the cloth belongs to a tick of the game, not to a picture.

## What is simulated

- **Rest shape.** The skinned mesh with its fold targets is where the cloth hangs when nothing moves. Every node is a point mass that is free to leave that place.
- **Between steps** a node goes along with its skinned place and moves against it at its own speed. So cloth never sinks into a limb that is speeding up, and there is no jump when the next step comes, however slow the film runs.
- **Forces.** Gravity beyond what the rest shape already carries (the tension that carries it lets go as the body falls away under it, so a hem falls with the man; a sleeve hangs from elbow and shoulder, so it lies on top of an arm that is held out and hangs below it), drag of the air on the face of the cloth, springs that make neighbours move alike (tension and bending, at a tenth of what a flat sheet would have), and a pull back to the skinned place where the garment is tight.
- **Length.** One pass over all edges a step. No edge may get longer than its cloth. An edge pushed together below 95 % gives way, and the rest of that shortening is drawn as creases.
- **Contact.** First with the patch of body behind the node, as a cylinder. Cloth that has slid or lifted off its patch by more than 18 mm is also kept out of the hulls of the segments nearby, and all cloth out of the boxes around it. A top that hangs over the trousers is kept outside of the nearest part of them (`Hems`, `Trousers`), wherever it has slid to and however far a thigh swings. Things held at the pelvis, such as spare magazines, press the cloth inward.
- **Creases.** The cage says how much the cloth is pushed together at every node, and which way. The fragment shader draws creases from `tex/crease.webp`, which `assets/people/build/crease.py` computes as the buckling of a sheet that is pushed together.

## When it steps

Body and cloth are looked at every 10 ticks. The cloth takes a step when the body under it, or the cloth itself, has left the straight line it was on by 4 mm, and at the latest after 60 ticks. That makes 100 steps a second for someone who stands and up to 600 in a fall. After 0.3 s of stillness a person's clothes go to sleep and cost nothing until the body moves again.

## What it costs

On a 2.3 GHz Xeon, in the browser, for everybody together. `BARE=1 node tools/speed.mjs` gives the same scene without clothes.

| Scene | First version | Now |
|---|---|---|
| Five people standing | 18 ms a picture | nothing once they are still, 1.5 ms until then |
| Five people under fire | about 40 ms | 2 to 3.5 ms |
| Ten people falling at once | about 40 ms | 5 to 8 ms for the first second and a half, then less, nothing after 5 s |

- `cargo run --profile quick --example softpace panic` (or `quiet`, `floor`) prints how often everybody's clothes step.
- `cargo run --profile quick --example softbench` times the solver alone.
- `cargo test --profile quick --test soft` checks rewind, jumps and rest.
- `examples/soft.rs` draws clothes in motion within seconds. Its first lines say how.

Most of the time goes into reading memory, so what a step needs of a node is kept in one small record (`Thread`), and edges are sorted into fours that share no node (`Knot`), eight fours apart from the next that touches the same one.

## Flesh and hands

- **Belly and thighs** each swing on their bone as one lump (`PLUMP` in `mod.rs`). The cloth over them goes along.
- **Cheeks and forearms** are nodes of their own (`flesh.rs`) that a knock rouses and that are at rest again about a tenth of a second later.
- **Hands** meet the real metal of the gun, magazine and round, read from its distance field. Skin is pressed flat where it lies on steel, wells up beside it and creases over a bent joint (`hide.rs`). The renderer only asks for it when the camera is near enough (`fine`).
- `assets/people/build/give.py` writes `people/soft/<id>.flesh`. Run it after `soft.py`.

## Files

`assets/people/build/soft.py` writes the first two files for each person from the finished GLB. **Run it again whenever a GLB is rebuilt**, or the renderer finds another number of vertices and draws that garment stiff:

```sh
cd assets/people/build
node unpack.mjs ../../../web/public/assets/people/p01.glb /tmp/people/soft/p01
/opt/bl/bin/python soft.py p01
```

All start with `SOFT`, the length of the header as a 32-bit number, and a JSON header. `places` in the header gives the byte offset and the number of values of every array after it.

- `people/soft/<id>.cage` is what the simulation reads (`cage.rs`). For sheet `k`: rest places, normals, bones and weights of the nodes, the bones that hold each (`by`), the body behind it (`back*`, `radius`, `room`, `axis`), stiffness (`grip`, `loss`), edges (`pair`, `length`, `chord`, `pull`), triangles and fold offsets. Nodes come in order: `free` ones move, those up to `held` are skin that free ones pull on, the rest only carry the drawn mesh.
- `people/soft/<id>.hang` is what the renderer reads (`web/src/render/soft/hang.ts`): eight nodes and eight weights for every drawn vertex.

The view `SOFT` has for each person the number of nodes and then four words a node: offset in rest space, crease, turn, crease, as eight 16-bit fractions.

## Still fake

- The inside of a shirt can come out at the belly of someone lying bent, and in the hollow of the knee. The renderer lets an inside give way to any outside close behind it, which hides most of it; now and then a small dark crack is left.
- No skin is modelled under a shirt that rides up.
- Clothes of two people do not touch each other.
- Boots sometimes show through the hem of trousers when the ankle bends. The skin of a forearm is drawn 12 mm farther away inside of its sleeve (`sleeved` in `web/src/render/world.ts`), because the cage cuts across a thin wrist.
- A bullet does not tug at the cloth where it goes through.
