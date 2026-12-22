# People

Rest-pose bodies, clothes and skins. `spec/people/<id>.json` is what the simulation reads. `web/public/assets/people/<id>.glb` is what the renderer draws. Both come out of `assets/people/build/` from the same fitted body, so joints match to the millimetre.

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

`assets/people/build/persons.py` lists who the people are. The scripts read raw downloads from `/tmp/dl/people` (`PEOPLE_DL`). Sources and licenses are in `assets/LICENSES.md`.
