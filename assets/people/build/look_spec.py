"""Skeleton and hulls drawn over the body: look_spec.py <id> <out.png>"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
import numpy as np, bpy, bmesh
import studio as S, fit, body as B

pid, out = sys.argv[1], sys.argv[2]
d = json.load(open(os.path.join(os.path.dirname(__file__), f"../../../spec/people/{pid}.json")))
F = fit.fit(pid)
sc = S.reset()
sc.cycles.transparent_max_bounces = 40
S.light(30, 40, 2.5, 0.8)
S.ground()
skin = S.flat("skin", (.75, .55, .45), 0.16)
bone = S.flat("bone", (1, .1, .02), emit=.6)
bone2 = S.flat("bone2", (.05, .3, 1), emit=.6)


def ball(p, r, m):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=r, location=S.to_blender(p), segments=12, ring_count=8)
    bpy.context.object.data.materials.append(m)


def stick(a, b, r, m):
    a, b = np.array(a), np.array(b)
    x = S.to_blender(a), S.to_blender(b)
    from mathutils import Vector
    v = Vector(x[1] - x[0])
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=v.length, location=(x[0] + x[1]) / 2, vertices=8,
                                        rotation=v.to_track_quat("Z", "Y").to_euler())
    bpy.context.object.data.materials.append(m)


body = S.mesh("body", F["v"][:B.N_BODY], fit.FACES, skin)
J = d["joints"]
sk = []
for n, p in J.items():
    ball(p, .012, bone)
    if n in fit.PARENT:
        stick(J[fit.PARENT[n]], p, .004, bone)
for n, p in d["tips"].items():
    ball(p, .007, bone2)
    stick(J[n], p, .003, bone2)
for s in "lr":
    ball(d[f"grip_{s}"], .008, bone2)
    g = np.array(d[f"grip_{s}"])
    stick(g, g + .05 * np.array(d[f"palm_{s}"]), .002, bone2)
    for f in d["fingers"][s].values():
        for a, b in zip(f, f[1:]):
            stick(a, b, .0025, bone)
            ball(a, .005, bone)
for e in d["eyes"]:
    ball(e, .012, bone2)
paths = []
view = [([0, .93, 0], 0, 0), ([0, .93, 0], 90, 0)]
for i, (t, az, el) in enumerate(view):
    S.camera(t, az, el, 8, ortho=2.05)
    S.shoot(f"/tmp/people/_s{i}.png", 760, 760, 16)
    paths.append(f"/tmp/people/_s{i}.png")
S.camera(np.array(J["hand_l"]) + [.04, -.05, .03], 60, 10, 4, ortho=.42)
S.shoot("/tmp/people/_s2.png", 760, 760, 16)
paths.append("/tmp/people/_s2.png")
rng = np.random.default_rng(4)
for n, h in d["hulls"].items():
    bm = bmesh.new()
    for p in S.to_blender(h):
        bm.verts.new(p)
    bmesh.ops.convex_hull(bm, input=bm.verts)
    m = bpy.data.meshes.new(n)
    bm.to_mesh(m)
    o = bpy.data.objects.new(n, m)
    sc.collection.objects.link(o)
    import colorsys
    m.materials.append(S.flat(n, colorsys.hsv_to_rgb(rng.random(), .65, .8), 0.62))
for o in list(bpy.data.objects):
    if o.data and o.type == "MESH" and o.data.materials and o.data.materials[0] in (bone, bone2):
        o.hide_render = True
for i, (t, az, el) in enumerate(view + [([J["foot_l"][0], .08, .05], 60, 12)]):
    S.camera(t, az, el, 8, ortho=2.05 if i < 2 else .5)
    S.shoot(f"/tmp/people/_h{i}.png", 760, 760, 16)
    paths.append(f"/tmp/people/_h{i}.png")
S.sheet(paths, out, 3)
