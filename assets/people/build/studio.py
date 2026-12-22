"""Render helpers: project frame (Y up) meshes in Blender, sky plus low sun, long lens."""
import math
import bpy, numpy as np
from mathutils import Matrix, Vector


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device = "CPU"
    s.render.threads_mode = "FIXED"
    s.render.threads = 2
    s.cycles.use_denoising = True
    s.cycles.use_adaptive_sampling = True
    s.view_settings.view_transform = "AgX"
    return s


def to_blender(p):
    p = np.asarray(p, float)
    return np.stack([p[..., 0], -p[..., 2], p[..., 1]], -1)


def mesh(name, verts, faces, mat=None, smooth=True, uv=None):
    m = bpy.data.meshes.new(name)
    m.from_pydata(to_blender(verts).tolist(), [], [list(map(int, f)) for f in faces])
    if uv is not None:
        l = m.uv_layers.new(name="UVMap")
        l.data.foreach_set("uv", np.asarray(uv, np.float32).ravel())
    if smooth:
        m.polygons.foreach_set("use_smooth", [True] * len(m.polygons))
    o = bpy.data.objects.new(name, m)
    bpy.context.scene.collection.objects.link(o)
    if mat:
        m.materials.append(mat)
    return o


def flat(name, color, alpha=1.0, rough=0.6, emit=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Alpha"].default_value = alpha
    if emit:
        b.inputs["Emission Color"].default_value = (*color, 1)
        b.inputs["Emission Strength"].default_value = emit
    return m


def light(sun_az=60, sun_el=22, strength=3.5, sky=0.55):
    """Low warm sun, `sun_az` degrees from the +Z the person faces toward their left."""
    w = bpy.data.worlds.new("sky")
    bpy.context.scene.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.62, 0.74, 1.0, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = sky
    l = bpy.data.lights.new("sun", "SUN")
    l.energy = strength
    l.angle = math.radians(0.6)
    l.color = (1.0, 0.86, 0.68)
    o = bpy.data.objects.new("sun", l)
    a, e = math.radians(sun_az), math.radians(sun_el)
    d = to_blender([math.sin(a) * math.cos(e), math.sin(e), math.cos(a) * math.cos(e)])
    o.rotation_euler = Vector(d).to_track_quat("Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(o)
    return o


def ground(color=(0.32, 0.31, 0.30), size=12):
    return mesh("ground", np.array([[-size, 0, -size], [-size, 0, size], [size, 0, size], [size, 0, -size]], float),
                [[0, 1, 2, 3]], flat("ground", color, rough=0.9), smooth=False)


def camera(target, az, el, dist, lens=85, ortho=None):
    """Camera `az` degrees round from +Z (front) toward the person's left, `el` up."""
    s = bpy.context.scene
    c = bpy.data.objects.get("cam")
    if not c:
        c = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
        s.collection.objects.link(c)
        s.camera = c
    a, e = math.radians(az), math.radians(el)
    t = np.asarray(target, float)
    pos = t + dist * np.array([math.sin(a) * math.cos(e), math.sin(e), math.cos(a) * math.cos(e)])
    c.location = to_blender(pos)
    c.rotation_euler = (Vector(to_blender(t)) - Vector(to_blender(pos))).to_track_quat("-Z", "Y").to_euler()
    c.data.lens = lens
    c.data.clip_start = 0.01
    if ortho:
        c.data.type = "ORTHO"
        c.data.ortho_scale = ortho
    else:
        c.data.type = "PERSP"
    return c


def shoot(path, w, h, samples=32):
    s = bpy.context.scene
    s.render.resolution_x, s.render.resolution_y = w, h
    s.cycles.samples = samples
    s.render.filepath = path
    s.render.image_settings.file_format = "PNG"
    bpy.ops.render.render(write_still=True)


def sheet(paths, out, cols):
    from PIL import Image
    ims = [Image.open(p).convert("RGB") for p in paths]
    w, h = ims[0].size
    rows = (len(ims) + cols - 1) // cols
    S = Image.new("RGB", (w * cols, h * rows))
    for i, im in enumerate(ims):
        S.paste(im, ((i % cols) * w, (i // cols) * h))
    S.save(out)
