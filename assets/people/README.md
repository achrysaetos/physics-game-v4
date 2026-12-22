# People

Rest-pose bodies, clothes and skins. `spec/people/<id>.json` is what the simulation reads. `web/public/assets/people/<id>.glb` is what the renderer draws. Both come out of `assets/people/build/` from the same fitted body, so joints match to the millimetre.

**After rebuilding a GLB, run `build/soft.py` and then `build/give.py` for that person too**, or the clothes stay stiff. `sim/src/soft/README.md` says how. For p04, whose vest hides most of his sweater, do that first and then run `hidden.py p04 top vest .008 .08` and `leaveout.mjs p04 top`: what nobody sees is left out, so it cannot come through the vest when he moves.

## Bones in the GLB

- The 22 segments of the contract, `finger_{l,r}_{thumb,index,middle,ring,little}_{0,1,2}`, `eye_{l,r}`, and eight helper joints below. All have identity rest rotation. The parent chain is only a convenience, because the runtime sets world transforms.
- `eye_l` and `eye_r` turn about the points in `eyes`.
- At most four weights per vertex.

## Helper joints

The simulation bends and rolls each limb at one point. Skin and sleeves spread that roll along the limb. The runtime must pose these eight joints every frame. If it does not, the limbs shear.

| Joint | Sits at | Parent `P` | Child `C` | Rolls about |
|---|---|---|---|---|
| `twist_uarm_{l,r}` | `joints.uarm_*` | `clav_*` | `uarm_*` | rest direction from `uarm_*` to `farm_*` |
| `twist_farm_{l,r}` | `joints.farm_*` | `uarm_*` | `farm_*` | rest direction from `farm_*` to `hand_*` |
| `twist_thigh_{l,r}` | `joints.thigh_*` | `pelvis` | `thigh_*` | rest direction from `thigh_*` to `shank_*` |
| `bend_shank_{l,r}` | `joints.shank_*` | `thigh_*` | `shank_*` | not used |

`P` and `C` are world rotations from rest, as in `people[i].bones`. The position of a helper is the world position of joint `C`.

```ts
const rel = P.clone().invert().multiply(C);            // child relative to parent
// twist_*: keep the whole swing, take half the roll
const d = rel.x * a.x + rel.y * a.y + rel.z * a.z;     // a: unit roll axis in rest space
const roll = new Quaternion(a.x * d, a.y * d, a.z * d, rel.w).normalize();
if (roll.w < 0) roll.set(-roll.x, -roll.y, -roll.z, -roll.w);
const swing = rel.clone().multiply(roll.clone().invert());
const helper = P.clone().multiply(swing).multiply(new Quaternion().slerp(roll, 0.5));
// bend_shank_*: half the knee
const knee = P.clone().multiply(new Quaternion().slerp(rel, 0.5));
```

## Cloth folds that follow the joints

Shirts and trousers carry blend targets named `fold_<key>`. Each one is the garment simulated on the body with one joint bent, minus what skinning already does, stored in rest space. The runtime adds them before skinning.

- A vertex takes the weights of its own side: `x > 0` in rest pose uses the left limb's weights, `x < 0` the right limb's.
- `mesh.extras.drive` says how joint directions become weights. `target` is an index into the targets, `reach_m` the metres that a stored 1.0 stands for.
- `drive.hinge` entries: turn `rest` by the parent's rotation and by the child's. The weight is the angle between them, measured toward `toward`, over `full`, clamped to 0..1.15.
- `drive.reach` (upper arms): take the child's direction in the parent's frame and mirror it to the left side. Compute `exp(sharp * (dot(direction, keys[i]) - 1))` for every key, multiply by `mix`, and clamp each weight to 0..1.1.
- `web/src/render/people.ts` (`foldWeights`) and `glsl/surface.vert.glsl` (`FOLDS`) are the reference.

| Garment | Keys |
|---|---|
| Shirt, sweater | `down`, `fwd`, `up` (upper arm), `elbow`, `stoop` (trunk) |
| Shirt or sweater worn outside the trousers | the same, and `hip` |
| Trousers | `hip`, `knee` |

A hem that hangs free takes part of its weights from the thighs, so it rides up with them. Trousers under it are drawn in by 3 cm and lose their own folds there, because nothing of them shows. Just below the hem they bend at the hip as the hem does. `layers.giving_way` then sits the person down in six ways, measures where the trousers come through the shirt, and sinks them by that much: at rest where the shirt hides them, and only as the hip bends where they show.

A vest is stiff. It follows the trunk without targets, and the cloth under it keeps still.

Where garments meet, `layers.py` settles it after all parts exist: cuffs move with the wrist and the heel of the hand but not with the thumb, and are widened where one of seven wrist angles would push the hand through (`layers.roomy`), cloth under a vest strap moves with the strap, and skin beside the neck and trousers under a hem sink out of sight.

## Faces

Skin, brows and teeth carry the same nine blend targets. Each is at full strength at weight 1, and they are made to be mixed. `faces.py` defines them.

| Target | What moves | Reads as |
|---|---|---|
| `lids_shut` | upper lids to the lower | blink, unconscious |
| `lids_wide` | upper lids up | alarm |
| `jaw_open` | jaw and lower teeth | breath, slack |
| `brow_knit` | inner brows down and together | pain, effort |
| `brow_raise` | inner brows up and together | fear, grief |
| `squint` | lower lids and cheeks up | pain, glare |
| `snarl` | upper lip up, nose wrinkled, teeth bare | pain, effort |
| `mouth_stretch` | corners back and down | fear, effort |
| `grimace` | most of the above at once | pain, for a runtime with one slot to spare |

- The targets differ from person to person (`OWN` in `faces.py`), so the same weights hurt differently: p01 bares clenched teeth, p02 lifts the inner brows and lets the mouth corners drop, p03 presses the lips shut, p04 does it all on the right side, p05 folds the whole face up, and the shooter sets the jaw. Hardly any of it is even left and right.
- Offsets are shares of `mesh.extras.reach_m`, normal offsets are shares of 2.
- Skin creases as the shapes come on. The blue channel of the skin's roughness picture holds how deep each fold is, forehead to mouth. The vertex attributes `_CREASE0` to `_CREASE2` hold how far each target opens the folds near that vertex, four targets to an attribute in target order. `surface.frag.glsl` (`vWrinkle`) turns both into relief.
- Pain that convinces: `brow_knit` 1, `squint` 0.9, `snarl` 0.6, `mouth_stretch` 0.7, `jaw_open` 0.35, `lids_shut` 0.25.

## Looking at people

`poses.json` holds `stand`, `aim`, `armup`, `clutch`, `slump`, `prone`, `fold`, `crawl` and `supine` for everyone in `spec/people`. Rebuild it with `poses.py` after a skeleton changes. From `web/`:

```
node tools/shot.mjs out.png "pose=aim&at=-3.4,1.2,-90&ev=12&cam=0,1.5,0.05,10,3,1.6,20" 1280 800
```

`at` is `x,z,yaw` in the room. `cam` is `x,y,z,azimuth,elevation,distance,fov` about the posed person. Azimuth 0 is in front of them and 90 is on their left. `-3.4,1.2,-90` stands in full sun, where skin and pale cloth need `ev` near 12. `4.8,0.1,-90` stands in shade at the default exposure. `face=` replaces the look on the face: lids, jaw, grimace, gaze yaw, gaze pitch, pallor, then whatever else the renderer drives.

## Extra fields in `spec/people/<id>.json`

| Field | Meaning |
|---|---|
| `sole` | Height of the bare heel above the floor. A 1.80 m man stands 1.828 m tall in boots. |
| `palm_{l,r}` | Unit vector out of the palm in rest pose |
| `grip_{l,r}` | Middle of a 34 mm thick grip held in that hand |
| `grip_axis_{l,r}` | Unit vector along such a grip, from the little finger toward the thumb |
| `finger_axes` | Unit curl axis of each finger. A positive turn closes the hand. |
| `flex_axes` | Unit bend axes of elbows and knees. A positive turn bends the joint. |

## Rebuild

`assets/people/build/persons.py` lists who the people are, and `looks.py` what they wear. `people.py <id>` builds one person in about ten minutes on four cores. Name stages to repeat only those, such as `people.py p01 hair glb`. Afterwards `cover.py <id>` measures the finished clothes and `spec.py <id>` wraps the collision hulls round them. `soft.py <id>` then rebuilds the cages of the moving cloth from the finished file; its first lines give the command. A cuff that slips off the hand while the cloth is simulated stops the build: change that sleeve's `extra`, `cuff` or the garment's `seed` in `looks.py`. `detail.py` makes the tiling close-ups in `web/public/assets/people/tex`. `glb.py` stores colour as WebP and `pack.mjs` compresses the numbers, which makes a file 8 MB instead of 13. The scripts read raw downloads from `/tmp/dl/people` (`PEOPLE_DL`). Sources and licenses are in `assets/LICENSES.md`.
