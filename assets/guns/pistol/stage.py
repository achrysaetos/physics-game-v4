"""Cycles pictures of the exported GLBs, posed by the mechanism.
stage.py <gun.glb> <rounds.glb> <out dir> <width> <samples> <shot> ...
Shots are the keys of SHOTS, or strip:<poses>:<first>:<last>:<every> for a run of frames."""
import json
import math
import sys
from pathlib import Path

import bpy
import look
import numpy as np
from mathutils import Matrix, Quaternion, Vector

POSES = "/tmp/pistol"
TURN = look.TO_WORLD
M = 0.001


def pose(p):
    x, y, z, qx, qy, qz, qw = p
    return TURN @ Matrix.LocRotScale(Vector((x, y, z)), Quaternion((qw, qx, qy, qz)), None) @ TURN.inverted()


def load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    return {o.name.split(".")[0]: o for o in set(bpy.data.objects) - before if o.type == "MESH"}


class Stage:
    def __init__(self, gun, rounds, width, samples):
        look.fresh()
        self.gun, self.cart = load(gun), load(rounds)
        for o in [*self.gun.values(), *self.cart.values()]:
            o.rotation_mode = "QUATERNION"
            o.parent = None
        for o in self.cart.values():
            o.hide_render = True
        self.loose = []
        sc = self.sc = bpy.context.scene
        sc.render.engine = "CYCLES"
        sc.cycles.device = "CPU"
        sc.cycles.samples = samples
        sc.cycles.use_adaptive_sampling = True
        sc.cycles.adaptive_threshold = 0.02
        sc.cycles.use_denoising = True
        sc.cycles.max_bounces = 6
        sc.cycles.sample_clamp_indirect = 6
        sc.render.threads_mode = "FIXED"
        sc.render.threads = 2
        sc.render.resolution_x, sc.render.resolution_y = width, width * 2 // 3
        sc.view_settings.view_transform = "AgX"
        sc.view_settings.look = "AgX - Medium High Contrast"
        self.light()

    def light(self):
        w = bpy.data.worlds.new("w")
        self.sc.world = w
        w.use_nodes = True
        n, l = w.node_tree.nodes, w.node_tree.links
        t = n.new("ShaderNodeTexCoord")
        s = n.new("ShaderNodeSeparateXYZ")
        r = n.new("ShaderNodeValToRGB")
        r.color_ramp.elements[0].color = (0.05, 0.047, 0.043, 1)
        r.color_ramp.elements[1].color = (0.42, 0.46, 0.52, 1)
        r.color_ramp.elements[0].position, r.color_ramp.elements[1].position = 0.30, 0.75
        m = n.new("ShaderNodeMapRange")
        m.inputs[1].default_value, m.inputs[2].default_value = -1, 1
        l.new(t.outputs["Generated"], s.inputs[0])
        l.new(s.outputs[2], m.inputs[0])
        l.new(m.outputs[0], r.inputs[0])
        l.new(r.outputs[0], n["Background"].inputs[0])
        self.lamp((-0.55, 0.75, 0.35), 0.55, 0.30, 16)
        self.lamp((0.60, 0.55, 0.10), 0.45, 0.25, 11)
        self.lamp((-0.35, 0.10, -0.70), 0.35, 0.12, 6)
        self.lamp((-0.1, 0.25, 0.85), 0.30, 0.10, 6)

    def lamp(self, at, a, b, power):
        li = bpy.data.lights.new("a", "AREA")
        li.shape = "RECTANGLE"
        li.size, li.size_y, li.energy = a, b, power
        o = bpy.data.objects.new("a", li)
        o.matrix_world = look.aim(at, (0, -0.02, 0.02))
        self.sc.collection.objects.link(o)

    def camera(self, at, to, width, fstop=11.0, up=(0, 1, 0)):
        for o in [o for o in bpy.data.objects if o.type == "CAMERA"]:
            bpy.data.objects.remove(o)
        at, to = np.array(at) * M, np.array(to) * M
        c = bpy.data.cameras.new("c")
        c.clip_start, c.clip_end = 0.002, 20
        dist = float(np.linalg.norm(at - to))
        c.lens = 36 * dist / (width * M)
        c.dof.use_dof = True
        c.dof.focus_distance = dist
        # Aperture chosen so the blur matches a macro lens at the real distance.
        c.dof.aperture_fstop = fstop * c.lens / 50
        o = bpy.data.objects.new("c", c)
        o.matrix_world = look.aim(tuple(at), tuple(to), up)
        self.sc.collection.objects.link(o)
        self.sc.camera = o

    def put(self, f, hold=True, only=None):
        base = Matrix() if hold else pose(f["gun"])
        for n, o in self.gun.items():
            p = (0, 0, 0, 0, 0, 0, 1) if n == "frame" else f["parts"].get(n)
            o.hide_render = p is None or (only is not None and n not in only)
            if p:
                o.matrix_world = base @ pose(p)
        for n, s in zip(("recoil_spring", "mag_spring"), f["springs"]):
            k = self.gun[n].data.shape_keys.key_blocks["compress"]
            k.slider_min = -1
            k.value = s
        self.clear()
        for spent, p in f["rounds"]:
            self.add("round_9mm_empty" if spent else "round_9mm_live", base @ pose(p))
        if f.get("bullet"):
            self.add("round_9mm_bullet", base @ pose((*f["bullet"], 0, 0, 0, 1)))

    def clear(self):
        for o in self.loose:
            bpy.data.objects.remove(o)
        self.loose = []

    def add(self, kind, m):
        o = bpy.data.objects.new(kind, self.cart[kind].data)
        self.sc.collection.objects.link(o)
        o.matrix_world = m
        self.loose.append(o)

    def bench(self, y):
        """Grey bench top for things shown out of the gun, at height y in mm."""
        me = bpy.data.meshes.new("bench")
        s = 0.6
        me.from_pydata([(-s, -s, y * M), (s, -s, y * M), (s, s, y * M), (-s, s, y * M)], [], [(0, 1, 2, 3)])
        o = bpy.data.objects.new("bench", me)
        m = bpy.data.materials.new("bench")
        m.use_nodes = True
        n, l = m.node_tree.nodes, m.node_tree.links
        b = n["Principled BSDF"]
        t = n.new("ShaderNodeTexNoise")
        t.inputs["Scale"].default_value = 900
        r = n.new("ShaderNodeValToRGB")
        r.color_ramp.elements[0].color, r.color_ramp.elements[1].color = (0.05, 0.05, 0.05, 1), (0.13, 0.13, 0.125, 1)
        c = n.new("ShaderNodeTexCoord")
        l.new(c.outputs["Object"], t.inputs["Vector"])
        l.new(t.outputs[0], r.inputs[0])
        l.new(r.outputs[0], b.inputs["Base Color"])
        b.inputs["Roughness"].default_value = 0.6
        me.materials.append(m)
        self.sc.collection.objects.link(o)
        return o

    def shoot(self, path):
        self.sc.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)


def frames(name):
    return json.load(open(f"{POSES}/{name}.json"))["frames"]


def upright(kind, x, z, turn=0.0, y=0.0):
    return kind, TURN @ Matrix.Translation((x * M, y * M, z * M)) @ Matrix.Rotation(-math.pi / 2, 4, "X") @ Matrix.Rotation(turn, 4, "Z") @ TURN.inverted()


def lying(kind, x, z, heading, r=4.96, roll=0.0):
    return kind, TURN @ Matrix.Translation((x * M, r * M, z * M)) @ Matrix.Rotation(heading, 4, "Y") @ Matrix.Rotation(roll, 4, "Z") @ TURN.inverted()


def shot_case(s):
    s.put(frames("cycle")[0], only=())
    s.clear()
    b = s.bench(0)
    for k, m in (upright("round_9mm_live", -9, 2), lying("round_9mm_empty", 8, 22, math.radians(-155), roll=0.6), lying("round_9mm_live", 24, 4, math.radians(158), roll=1.2), upright("round_9mm_empty", -22, 18), lying("round_9mm_bullet", -6, 26, math.radians(60), 4.5)):
        s.add(k, m)
    s.camera((-30, 62, 130), (1, 7, 12), 62, 16)
    return b


def shot_magazine(s):
    f = frames("cycle")[0]
    s.put(f, only=("magazine", "follower", "mag_spring"))
    keep = [o for o in s.loose[1:]]
    bpy.data.objects.remove(s.loose[0])
    s.loose = keep
    s.camera((-210, 40, 190), (0, -62, -52), 178, 16)


SHOTS = {
    "right": ("cycle", 0, ((-900, 70, 120), (0, -46, 18), 232, 22)),
    "left": ("cycle", 0, ((900, 90, 60), (0, -46, 18), 232, 22)),
    "port_closed": ("cycle", 0, ((-150, 105, 85), (-5, 1, 10), 62, 16)),
    "port_half": ("cycle", 9, ((-150, 110, 60), (-5, 0, -6), 66, 16)),
    "port_locked": ("last", 62, ((-140, 175, 70), (-3, -6, -18), 70, 16)),
    "port_down": ("last", 62, ((-55, 150, 45), (0, -8, -25), 44, 16)),
    "muzzle": ("cycle", 0, ((-130, 40, 300), (0, -10, 100), 66, 16)),
    "rear": ("cycle", 0, ((130, 90, -270), (0, -14, -52), 84, 16)),
    "grip": ("cycle", 0, ((330, -30, -40), (0, -70, -42), 96, 16)),
    "under": ("cycle", 0, ((-160, -190, 160), (0, -42, 5), 120, 16)),
}


def main():
    gun, rounds, out, width, samples, *what = sys.argv[1:]
    s = Stage(gun, rounds, int(width), int(samples))
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    for w in what:
        if w == "case":
            b = shot_case(s)
            s.shoot(out / "case.png")
            bpy.data.objects.remove(b)
        elif w == "magazine":
            shot_magazine(s)
            s.shoot(out / "magazine.png")
        elif w.startswith("strip:"):
            _, name, a, b, every = w.split(":")
            s.camera((-300, 190, 150), (-8, 8, -4), 165, 22)
            for i, f in list(enumerate(frames(name)))[int(a):int(b):int(every)]:
                s.put(f)
                s.shoot(out / f"{name}_{i:02d}.png")
        else:
            name, i, cam = SHOTS[w]
            s.put(frames(name)[i])
            s.camera(*cam)
            s.shoot(out / f"{w}.png")
        print("shot", w, flush=True)


main()
