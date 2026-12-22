"""Quick clay pictures while modelling: look.py <module>.<function> ... <view> <out.png>"""
import importlib
import math
import sys

import bpy
from mathutils import Matrix, Vector

import kit

TO_WORLD = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))


def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def studio(size=(900, 580), samples=8, threads=4):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = samples
    sc.cycles.use_denoising = True
    sc.render.threads_mode = "FIXED"
    sc.render.threads = threads
    sc.render.resolution_x, sc.render.resolution_y = size
    sc.view_settings.view_transform = "AgX"
    w = bpy.data.worlds.new("w")
    sc.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.75, 0.78, 0.82, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.8

    def area(at, to, size, power):
        li = bpy.data.lights.new("a", "AREA")
        li.size = size
        li.energy = power
        ob = bpy.data.objects.new("a", li)
        ob.matrix_world = aim(at, to)
        sc.collection.objects.link(ob)

    area((-500, 500, 300), (0, -20, 20), 350, 4.0e6)
    area((600, 350, 100), (0, -20, 20), 300, 2.2e6)
    area((0, 200, -600), (0, 0, 0), 250, 1.6e6)
    return sc


def aim(at, to, up=(0, 1, 0)):
    at, to = TO_WORLD.to_3x3() @ Vector(at), TO_WORLD.to_3x3() @ Vector(to)
    z = (at - to).normalized()
    u = TO_WORLD.to_3x3() @ Vector(up)
    x = u.cross(z).normalized()
    y = z.cross(x)
    m = Matrix((x, y, z)).transposed().to_4x4()
    m.translation = at
    return m


VIEWS = {
    "right": ((-600, 60, 30), (0, -5, 25), 200),
    "left": ((600, 60, 30), (0, -5, 25), 200),
    "port": ((-150, 90, 60), (-4, 0, 12), 62),
    "under": ((-120, -300, -60), (0, 0, 20), 190),
    "under2": ((-60, -200, 90), (0, -4, 0), 75),
    "front": ((-110, 40, 330), (0, -6, 100), 70),
    "rear": ((-110, 90, -330), (0, -4, -50), 70),
    "top": ((-80, 400, 20), (0, 0, 25), 190),
    "catch": ((420, -190, 190), (4, -44, -8), 60),
    "tang": ((-260, 150, -330), (0, -20, -62), 62),
    "tangl": ((330, -20, -260), (0, -30, -60), 62),
    "guard": ((-300, -170, 260), (0, -40, 14), 90),
    "well": ((-60, -420, -140), (0, -116, -64), 62),
    "lips": ((-60, 170, 150), (0, -10, -28), 48),
    "muzzle": ((-120, 20, 330), (0, -8, 100), 60),
    "breech": ((-130, 160, 90), (-2, -3, 2), 48),
    "gunr": ((-900, 60, 60), (0, -48, 18), 240),
    "gunl": ((900, 60, 60), (0, -48, 18), 240),
}


def camera(view, sc):
    """`view` is a name, or eye/target/width in gun axes and mm, such as -300_100_20/0_0_10/150."""
    at, to, width = VIEWS.get(view) or [[float(v) for v in p.split("_")] for p in view.split("/")]
    width = width[0] if isinstance(width, list) else width
    c = bpy.data.cameras.new("c")
    c.clip_start = 1
    c.clip_end = 5000
    dist = math.dist(at, to)
    c.sensor_width = 36
    c.lens = 36 * dist / width
    ob = bpy.data.objects.new("c", c)
    ob.matrix_world = aim(at, to)
    sc.collection.objects.link(ob)
    sc.camera = ob
    return ob


CLAY = {"slide": (0.09, 0.1, 0.11, 0.42, 1), "small": (0.16, 0.16, 0.17, 0.35, 1), "pin": (0.45, 0.45, 0.46, 0.3, 1), "steel": (0.5, 0.49, 0.47, 0.3, 1), "sight": (0.05, 0.05, 0.05, 0.5, 0.6),
        "frame": (0.36, 0.35, 0.34, 0.45, 1), "grip": (0.05, 0.05, 0.05, 0.6, 0), "white": (0.8, 0.8, 0.75, 0.5, 0), "polymer": (0.03, 0.03, 0.03, 0.5, 0), "follower": (0.42, 0.13, 0.03, 0.5, 0), "spring": (0.3, 0.3, 0.32, 0.3, 1),
        "receiver": (0.16, 0.16, 0.165, 0.45, 1), "blued": (0.12, 0.125, 0.14, 0.3, 1), "walnut": (0.17, 0.075, 0.03, 0.42, 0), "plate": (0.03, 0.03, 0.03, 0.5, 0), "hull": (0.45, 0.02, 0.02, 0.4, 0), "furniture": (0.16, 0.13, 0.09, 0.6, 0), "optic": (0.03, 0.03, 0.03, 0.4, 0.8), "rubber": (0.02, 0.02, 0.02, 0.7, 0), "carrier": (0.2, 0.2, 0.2, 0.3, 1), "bolt": (0.4, 0.39, 0.38, 0.3, 1), "brass": (0.75, 0.52, 0.22, 0.25, 1), "copper": (0.72, 0.36, 0.2, 0.25, 1), "magazine": (0.07, 0.075, 0.08, 0.3, 1)}


def clay():
    for m in bpy.data.materials:
        r, g, b, ro, me = CLAY.get(m.name, (0.4, 0.4, 0.4, 0.4, 1))
        m.use_nodes = True
        n = m.node_tree.nodes["Principled BSDF"]
        n.inputs["Base Color"].default_value = (r, g, b, 1)
        n.inputs["Roughness"].default_value = ro
        n.inputs["Metallic"].default_value = me


def show(ob):
    ob.matrix_world = TO_WORLD


if __name__ == "__main__":
    *what, view, out = sys.argv[1:]
    fresh()
    sc = studio()
    for w in what:
        mod, fn = w.split(".")
        made = getattr(importlib.import_module(mod), fn)()
        for i, s in enumerate(made if isinstance(made, tuple) else (made,)):
            for t in s if isinstance(s, list) else (s,):
                ob = kit.finish(t, f"{fn}{i}")
                show(ob)
                print(w, i, "faces", len(ob.data.polygons), "volume", round(t.volume()), "bounds", *t.bounds(), flush=True)
    clay()
    for v in view.split(","):
        camera(v, sc)
        sc.render.filepath = out.replace(".png", f"_{v.replace('/', '-')}.png")
        bpy.ops.render.render(write_still=True)
