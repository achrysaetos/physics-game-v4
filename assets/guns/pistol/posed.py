"""Put the model's nodes where the mechanism has them.
posed.py <poses.json> <frame,...> <view,...> <out.png> [node,...]  draws clay pictures of the assembled gun."""
import json
import sys

import bpy
import cartridge
import kit
import look
import parts
from mathutils import Matrix, Quaternion, Vector


def matrix(p):
    x, y, z, qx, qy, qz, qw = p
    return look.TO_WORLD @ Matrix.LocRotScale(Vector((1000 * x, 1000 * y, 1000 * z)), Quaternion((qw, qx, qy, qz)), None)


def merged(solids, name, **kw):
    """One finished object from the separate solids of a node."""
    obs = [kit.finish(s, f"{name}.{i}", **kw) for i, s in enumerate(solids)]
    if len(obs) > 1:
        with bpy.context.temp_override(active_object=obs[0], object=obs[0], selected_objects=obs, selected_editable_objects=obs):
            bpy.ops.object.join()
    obs[0].name = obs[0].data.name = name
    obs[0].data.validate()
    return obs[0]


def compress(ob, solid):
    """Shape key with every vertex of the squeezed spring. Springs skip `finish`, so counts agree."""
    ob.shape_key_add(name="Basis")
    k = ob.shape_key_add(name="compress")
    k.data.foreach_set("co", solid.v.ravel())


def node(name):
    solids = parts.node(name)
    if name not in parts.SQUEEZED:
        return merged(solids, name)
    ob = kit.to_object(solids[0], name)
    ob.data.shade_smooth()
    o = parts.ORIGIN[name]
    compress(ob, parts.SQUEEZED[name]().moved(-o[0], -o[1], -o[2]))
    return ob


ROUND = {"live": cartridge.live, "case": cartridge.empty, "bullet": cartridge.bullet}


class Gun:
    def __init__(self, names=None):
        self.ob = {n: node(n) for n in (names or parts.NODES)}
        self.shape = {k: merged([f()], k, bevel=0.05, segments=1) for k, f in ROUND.items()}
        for o in self.shape.values():
            o.hide_render = True
        self.rounds = []

    def pose(self, f, hold=False):
        """`hold` keeps the frame still instead of letting the hand give."""
        base = Matrix() if hold else look.TO_WORLD.inverted() @ matrix(f["gun"])
        put = lambda ob, p: setattr(ob, "matrix_world", look.TO_WORLD @ base @ look.TO_WORLD.inverted() @ matrix(p))
        for n, ob in self.ob.items():
            p = (0, 0, 0, 0, 0, 0, 1) if n == "frame" else f["parts"].get(n)
            ob.hide_render = p is None
            if p:
                put(ob, p)
        for n, s in zip(("recoil_spring", "mag_spring"), f["springs"]):
            if n in self.ob:
                self.ob[n].data.shape_keys.key_blocks["compress"].slider_min = -1
                self.ob[n].data.shape_keys.key_blocks["compress"].value = s
        for o in self.rounds:
            bpy.data.objects.remove(o)
        self.rounds = []
        for spent, p in f["rounds"]:
            self._round("case" if spent else "live", p, put)
        if f.get("bullet"):
            b = f["bullet"]
            self._round("bullet", (*b, 0, 0, 0, 1), put)

    def _round(self, kind, p, put):
        o = bpy.data.objects.new(kind, self.shape[kind].data)
        bpy.context.scene.collection.objects.link(o)
        put(o, p)
        self.rounds.append(o)


if __name__ == "__main__":
    src, frames, views, out, *rest = sys.argv[1:]
    look.fresh()
    sc = look.studio()
    fs = json.load(open(src))["frames"]
    names = rest[0].split(",") if rest else None
    if names and names[0].startswith("-"):
        names = [n for n in parts.NODES if n not in [names[0][1:], *names[1:]]]
    gun = Gun(names)
    look.clay()
    for i in map(int, frames.split(",")):
        gun.pose(fs[i], hold=True)
        for v in views.split(","):
            look.camera(v, sc)
            sc.render.filepath = out.replace(".png", f"_{i}_{v}.png")
            bpy.ops.render.render(write_still=True)
