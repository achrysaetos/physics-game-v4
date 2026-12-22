# Gun models

`common/` holds the tools, one directory per gun its shapes and paint. Everything is made from `spec/<gun>.json`, in millimetres and gun axes: x left, y up, z toward the muzzle.

```
bash assets/guns/common/make.sh carbine /tmp/carbine 2048   # poses, shapes, bakes, paint, GLB: about 3 minutes
bash assets/guns/common/make.sh carbine                     # the same with 4096 textures, for the game
PART=gun bash assets/guns/common/make.sh ...                # only the gun, or PART=rounds only its cartridges
```

It needs Blender as a Python module (`pip install bpy`) with `numpy`, `scipy`, `scikit-image`, `manifold3d` and `pillow`.

## What a gun's directory holds

- `dims.py`: the spec in millimetres.
- `parts.py`: which solids make up each node, the point it turns about, what gets more texture (`BOOST`, `FOCUS`), how round the edges are, and the springs. Node names are the `node` of each entry of `parts` in the spec.
- `finish.py`: a function per material that builds its look in layers on every texel (`common/skin.py`).
- `views.py`: from where to look at it.
- The other files draw the shapes with `common/kit.py` (prisms, turned parts, booleans) and `common/sdf.py` (bodies with fillets, such as grips and frames).

## Looking

```
export PYTHONPATH=$PWD/assets/guns/common:$PWD/assets/guns/carbine
python assets/guns/common/look.py furniture.grip receiver.lower -330_60_-60/-10_-10_-60/170 /tmp/a.png   # clay, in seconds
python assets/guns/common/posed.py <poses.json> 0,20 left /tmp/b.png          # the whole gun where the mechanism has it
python assets/guns/common/check.py <poses.json> 4                             # parts that pass through each other
python assets/guns/common/pictures.py carbine /tmp/look port grip             # in the game's renderer
python assets/guns/common/pictures.py carbine /tmp/look.png strip 1ms         # one cycle, a picture for each ms
```

A view is `eye/target/width`, or a name from `look.py` or `views.py`.

## Traps

- Run `check.py` on the first clay model. Parts that move pass through each other more often than one expects. Then cut the room they need.
- Hooks, notches and stops have to meet where the mechanism holds them. Look at a posed picture of the parts by themselves.
- Give booleans 0.05 mm to bite on. Two faces in one plane fail without a word, or leave slivers.
- A triangle thinner than a few micrometres shows as a row of odd bright pixels, and a gap that narrow as a row of dark ones at the closest zoom. `kit.comb` takes such triangles out and closes the gap after the edges are rounded. `finish` calls it for every body.
- A patch in the paint of another surface, with sharp borders and on a flat side, is two levels of one chart laid on each other. `build.Sheet` keeps a chart from growing over itself.
- In Blender, joining two corners of one face that are not neighbours deletes the face without a word. Cut faces into triangles before `remove_doubles`, and look at the baked gun for holes.
- An outline that crosses itself makes a hole in `sdf.polygon`. Draw it before you use it.
- A prism with rounded corners and holes in its sides needs `s.field = sdf.Extruded(outline), np.zeros(3)`. Otherwise the light shows the triangles between the holes.
- Rounding in a distance field also rounds where a body is cut off. Pass a function in place of the silhouette and cut after rounding.
- Pictures inside a GLB are cached by name in the browser, so names carry the file's stem. Normal maps are green-up. Springs carry a shape key `compress`.
- Judge at 2048. Fine patterns need about eight texels per bump, so only 4096 shows them as they will be. One file has to stay under 25 MB.
- A line finer than a texel breaks into dashes and specks. The layers in `common/skin.py` fade what a texel cannot hold; when `finish.py` calls `streaks`, `fbm` or `hairlines` itself, pass `s.grain`, and scale a sine by `held(half its pitch, s.grain)`.
