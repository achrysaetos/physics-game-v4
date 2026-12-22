"""Builds a gun or its rounds, unwraps them and writes what the painter needs.
build.py <gun|rounds> <texture size> <work dir>

Work dir gets model.blend, and maps.npz with one entry per texel: position in the node's own
frame (mm), normal, part, material, and three visibility terms."""
import json
import math
import sys
import time
from pathlib import Path

import bpy
import numpy as np
import kit
import look
import parts
import posed
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from noise import step
from scipy.spatial import cKDTree

WIRE = ("spring",)
STRIP = 0.985  # the atlas above this holds a patch of wire shared by every coil


def rounds():
    return {n: posed.merged([make()], n, bevel=0.05, segments=1) for n, make in parts.ROUND.values()}


def layer(me):
    uv = np.empty(len(me.loops) * 2)
    me.uv_layers.active.data.foreach_get("uv", uv)
    return uv.reshape(-1, 2)


def store(me, uv):
    me.uv_layers.active.data.foreach_set("uv", uv.ravel())


def corners(me):
    vi = np.empty(len(me.loops), int)
    me.loops.foreach_get("vertex_index", vi)
    start = np.empty(len(me.polygons), int)
    me.polygons.foreach_get("loop_start", start)
    total = np.empty(len(me.polygons), int)
    me.polygons.foreach_get("loop_total", total)
    return vi, start, total, np.repeat(np.arange(len(total)), total)


def wire_mask(me):
    slots = [m.name for m in me.materials]
    idx = np.empty(len(me.polygons), int)
    me.polygons.foreach_get("material_index", idx)
    return np.isin(idx, [i for i, n in enumerate(slots) if n in WIRE])


def exposure(gun, frames):
    """How much each face of each node can be seen from outside, 0..1, over a few poses of the gun."""
    n = 40
    i = np.arange(n) + 0.5
    phi = np.arccos(1 - 2 * i / n)
    th = math.pi * (1 + 5 ** 0.5) * i
    dirs = np.column_stack([np.cos(th) * np.sin(phi), np.sin(th) * np.sin(phi), np.cos(phi)])
    out = {k: np.zeros(len(o.data.polygons)) for k, o in gun.ob.items()}
    chosen = {k: sample(o.data) for k, o in gun.ob.items()}
    for f in frames:
        gun.pose(f, hold=True)
        bpy.context.view_layer.update()
        obs = [o for o in gun.ob.values() if not o.hide_render] + gun.rounds
        v, p = [], []
        for o in obs:
            base = len(v)
            v += [o.matrix_world @ q.co for q in o.data.vertices]
            p += [tuple(a + base for a in q.vertices) for q in o.data.polygons]
        tree = BVHTree.FromPolygons(v, p)
        for k, o in gun.ob.items():
            if o.hide_render or k in parts.SQUEEZED:
                continue
            m = o.matrix_world
            r = m.to_3x3()
            for q in (o.data.polygons[int(i)] for i in chosen[k]):
                at, nn = m @ q.center, r @ q.normal
                hits = free = 0
                for w in dirs:
                    c = nn.x * w[0] + nn.y * w[1] + nn.z * w[2]
                    if c < 0.15:
                        continue
                    hits += 1
                    w = Vector(w)
                    if tree.ray_cast(at + nn * 0.02, w, 400)[0] is None:
                        free += 1
                out[k][q.index] = max(out[k][q.index], free / max(hits, 1))
    for k, o in gun.ob.items():
        at, n, _ = shape(o.data)
        out[k] = out[k][chosen[k]][cKDTree(np.hstack([at, 4 * n])[chosen[k]]).query(np.hstack([at, 4 * n]))[1]]
    return out


def shape(me):
    """Centre, normal and area of every face."""
    n = len(me.polygons)
    at, nn, area = np.empty(n * 3), np.empty(n * 3), np.empty(n)
    me.polygons.foreach_get("center", at)
    me.polygons.foreach_get("normal", nn)
    me.polygons.foreach_get("area", area)
    return at.reshape(-1, 3), nn.reshape(-1, 3), area


def sample(me, most=2500):
    """The big faces and a spread of the small ones, which can take their neighbours' answer."""
    _, _, area = shape(me)
    if len(area) <= most:
        return np.arange(len(area))
    big = np.argsort(-area)
    return np.sort(np.concatenate([big[:most // 2], big[most // 2::max(1, 2 * len(area) // most)]]))


def across(a):
    """Two directions square to `a` and to each other."""
    ref = np.where(np.abs(a[..., 2:3]) < 0.8, [0, 0, 1.0], [0, 1.0, 0])
    u = np.cross(ref, a)
    u /= np.linalg.norm(u, axis=-1)[..., None]
    return u, np.cross(a, u)


class Sheet:
    """What a chart covers once it is laid flat, in squares of a tenth of a millimetre."""

    def __init__(self, co, axis):
        q = np.column_stack([co @ d for d in across(axis)]) / 0.1
        self.q = q - q.min(0) + 1
        w, h = self.q.max(0).astype(int) + 2
        self.held = np.zeros((h, w), bool)

    def lay(self, tris):
        """Put a face down unless it would lie on one that is there already."""
        new = []
        for a, b, c in self.q[tris]:
            (x0, y0), (x1, y1) = np.minimum(np.minimum(a, b), c).astype(int), np.maximum(np.maximum(a, b), c).astype(int) + 1
            d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
            if d < 1e-3:
                continue
            x, y = np.arange(x0, x1) + 0.5 - a[0], np.arange(y0, y1)[:, None] + 0.5 - a[1]
            i, j = (x * (c[1] - a[1]) - (c[0] - a[0]) * y) / d, ((b[0] - a[0]) * y - x * (b[1] - a[1])) / d
            new.append(((y0, y1, x0, x1), (i > 0) & (j > 0) & (i + j < 1)))
        if sum((self.held[y0:y1, x0:x1] & m).sum() for (y0, y1, x0, x1), m in new) > 1:
            return False
        for (y0, y1, x0, x1), m in new:
            self.held[y0:y1, x0:x1] |= m
        return True


def charts(me, limit=52.0):
    """Chart number of every face. A chart grows from its biggest face over neighbours that look
    the same way, so a flat keeps its broken edges, but never over itself: two levels that look the same
    way would share their paint. Scraps join the neighbour they share most with."""
    nf = len(me.polygons)
    _, nrm, area = shape(me)
    wire = wire_mask(me)
    by_edge = {}
    for q in me.polygons:
        for k in q.edge_keys:
            by_edge.setdefault(k, []).append(q.index)
    co = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    near = [[] for _ in range(nf)]
    for (a, b), fs in by_edge.items():
        if len(fs) == 2:
            w = float(np.linalg.norm(co[a] - co[b]))
            near[fs[0]].append((fs[1], w))
            near[fs[1]].append((fs[0], w))
    me.calc_loop_triangles()
    tris, owner = np.empty(len(me.loop_triangles) * 3, int), np.empty(len(me.loop_triangles), int)
    me.loop_triangles.foreach_get("vertices", tris)
    me.loop_triangles.foreach_get("polygon_index", owner)
    order = np.argsort(owner, kind="stable")
    tris, ends = tris.reshape(-1, 3)[order], np.searchsorted(owner[order], np.arange(nf + 1))
    chart = np.full(nf, -1)
    axis = []
    cos = math.cos(math.radians(limit))
    for seed in np.argsort(-area):
        if chart[seed] >= 0 or wire[seed]:
            continue
        c, ax = len(axis), nrm[seed]
        axis.append(ax)
        chart[seed] = c
        sheet = Sheet(co, ax)
        sheet.lay(tris[ends[seed]:ends[seed + 1]])
        todo = [seed]
        while todo:
            for g, _ in near[todo.pop()]:
                if chart[g] < 0 and not wire[g] and nrm[g] @ ax > cos and sheet.lay(tris[ends[g]:ends[g + 1]]):
                    chart[g] = c
                    todo.append(g)
    for _ in range(4):
        size = np.bincount(chart[~wire], area[~wire], minlength=len(axis))
        for f in np.flatnonzero(~wire & (size[np.maximum(chart, 0)] < 0.6)):
            share = {}
            for g, w in near[f]:
                if chart[g] != chart[f] and size[chart[g]] > size[chart[f]] and nrm[f] @ axis[chart[g]] > 0.12:
                    share[chart[g]] = share.get(chart[g], 0) + w
            if share:
                chart[f] = max(share, key=share.get)
    return chart, np.array(axis)


def project(o, weight):
    """Lay every chart flat along its own direction, scaled by how much it matters."""
    me = o.data
    chart, axis = charts(me)
    vi, _, _, face = corners(me)
    co = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    p = co.reshape(-1, 3)[vi]
    c = chart[face]
    area = shape(me)[2]
    k = np.zeros(len(axis))
    ok = chart >= 0
    np.maximum.at(k, chart[ok], (weight * (area > 0.02))[ok])
    mean = np.bincount(chart[ok], (weight * area)[ok], minlength=len(axis)) / np.maximum(np.bincount(chart[ok], area[ok], minlength=len(axis)), 1e-9)
    k = np.maximum(mean, 0.85 * k)
    u, v = across(axis[c])
    uv = np.column_stack([(p * u).sum(1), (p * v).sum(1)]) * k[c][:, None]
    # Apart from each other, so the packer sees separate islands.
    uv[:, 0] += 400.0 * c
    uv[c < 0] = 0
    store(me, uv * 1e-3)
    return len(axis)


def focus(o):
    """Finer texture near the places people zoom in on, for whatever is on show there."""
    at = shape(o.data)[0] + np.array(parts.rest(o.name)[0])
    out = np.ones(len(at))
    for spot, near, far, gain in parts.FOCUS:
        r = np.linalg.norm(at - np.array(spot), axis=1)
        out = np.maximum(out, 1 + (gain - 1) * np.clip((far - r) / (far - near), 0, 1))
    return out


def unwrap(obs, seen, size):
    todo = []
    for name, o in obs.items():
        me = o.data
        if not me.uv_layers:
            me.uv_layers.new(name="UVMap")
        w = wire_mask(me)
        if w.all():
            continue
        s = np.ones(len(me.polygons)) if seen is None else np.clip(0.12 + 2.6 * seen[name], 0.12, 1.0) * parts.BOOST.get(name, 1.0) * focus(o)
        n = project(o, s)
        me.polygons.foreach_set("select", ~w)
        me.update()
        todo.append(o)
        print(name, n, "charts")
    bpy.ops.object.select_all(action="DESELECT")
    for o in todo:
        o.select_set(True)
    bpy.context.view_layer.objects.active = todo[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="ANY", scale=True, margin_method="FRACTION", margin=3.0 / size, shape_method="CONCAVE", udim_source="CLOSEST_UDIM")
    bpy.ops.object.mode_set(mode="OBJECT")
    for name, o in obs.items():
        me = o.data
        uv = layer(me)
        w = wire_mask(me)
        _, _, _, face = corners(me)
        uv = uv * STRIP
        if w.any():
            uv = np.where(w[face][:, None], wire_uv(me), uv)
        store(me, uv)


def wire_uv(me, ring=8):
    """Coils run back and forth along the strip at the top of the atlas."""
    vi, *_ = corners(me)
    i = vi - vi.min()
    k, a = i // ring, i % ring
    run = 60
    t = np.abs((k / run) % 2 - 1)
    around = np.abs(a / (ring / 2) - 1)
    return np.column_stack([0.01 + 0.98 * t, STRIP + (1 - STRIP) * (0.3 + 0.55 * around)])


def emit(nodes, links, colour):
    e = nodes.new("ShaderNodeEmission")
    links.new(colour, e.inputs[0])
    links.new(e.outputs[0], nodes["Material Output"].inputs[0])


APART = 256.0


def together(obs):
    """One mesh of every node, side by side so none shades another. Baking object by object
    costs a pass over the whole picture for each."""
    copies = []
    for i, o in enumerate(obs.values()):
        if wire_mask(o.data).all():
            continue
        c = bpy.data.objects.new("bake", o.data.copy())
        bpy.context.scene.collection.objects.link(c)
        c.data.shape_keys and c.shape_key_clear()
        n = len(c.data.vertices)
        v = np.empty(n * 3)
        c.data.vertices.foreach_get("co", v)
        v[::3] += APART * (i + 1)
        c.data.vertices.foreach_set("co", v)
        c.data.attributes.new("part", "FLOAT", "POINT").data.foreach_set("value", np.full(n, i + 1.0))
        copies.append(c)
    with bpy.context.temp_override(active_object=copies[0], object=copies[0], selected_objects=copies, selected_editable_objects=copies):
        bpy.ops.object.join()
    return copies[0]


def bake(obs, size, samples):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.render.threads_mode = "FIXED"
    sc.render.threads = 4
    sc.cycles.use_denoising = False
    sc.render.bake.use_clear = False
    sc.render.bake.margin = 0
    sc.render.bake.target = "IMAGE_TEXTURES"
    names = list(obs)
    whole = together(obs)
    for o in bpy.data.objects:
        o.hide_render = o is not whole
        o.select_set(o is whole)
    bpy.context.view_layer.objects.active = whole
    slots = list(kit.SLOTS)

    def run(tag, spp, build):
        im = bpy.data.images.new(tag, size, size, alpha=False, float_buffer=True, is_data=True)
        for m in bpy.data.materials:
            m.use_nodes = True
            nt = m.node_tree
            nt.nodes.clear()
            nt.nodes.new("ShaderNodeOutputMaterial").name = "Material Output"
            t = nt.nodes.new("ShaderNodeTexImage")
            t.image = im
            build(nt.nodes, nt.links, m)
            nt.nodes.active = t
        sc.cycles.samples = spp
        t0 = time.time()
        bpy.ops.object.bake(type="EMIT")
        px = np.empty(size * size * 4, np.float32)
        im.pixels.foreach_get(px)
        bpy.data.images.remove(im)
        print("baked", tag, round(time.time() - t0, 1), "s", flush=True)
        return px.reshape(size, size, 4)[..., :3].copy()

    def pos(n, l, m):
        emit(n, l, n.new("ShaderNodeTexCoord").outputs["Object"])

    def nrm(n, l, m):
        emit(n, l, n.new("ShaderNodeNewGeometry").outputs["Normal"])

    def bev(n, l, m):
        b = n.new("ShaderNodeBevel")
        b.samples = 8
        b.inputs["Radius"].default_value = parts.ROUNDING.get(m.name, 0.22)
        emit(n, l, b.outputs[0])

    def ident(n, l, m):
        c = n.new("ShaderNodeCombineXYZ")
        a = n.new("ShaderNodeAttribute")
        a.attribute_name = "part"
        l.new(a.outputs["Fac"], c.inputs[0])
        c.inputs[1].default_value = slots.index(m.name) + 1
        c.inputs[2].default_value = 1
        emit(n, l, c.outputs[0])

    def seen(n, l, m):
        c = n.new("ShaderNodeCombineXYZ")
        for i, (dist, inside) in enumerate(((9.0, False), (0.45, True), (1.1, False))):
            a = n.new("ShaderNodeAmbientOcclusion")
            a.samples = 4
            a.inside = inside
            a.only_local = False
            a.inputs["Distance"].default_value = dist
            l.new(a.outputs["AO"], c.inputs[i])
        emit(n, l, c.outputs[0])

    out = {"pos": run("pos", 1, pos), "nrm": run("nrm", 1, nrm), "bev": run("bev", samples, bev), "id": np.rint(run("id", 1, ident)).astype(np.uint8), "vis": run("vis", samples, seen).astype(np.float32)}
    out["pos"][..., 0] -= APART * out["id"][..., 0]
    bpy.data.objects.remove(whole)
    return out, names, slots


def follow(maps, names):
    """Where a node came from a distance field, take the field's own normal texel by texel, so the
    triangles that stand for it leave no trace."""
    for name, field, moved in [(k, *f) for k, fs in kit.FIELDS.items() for f in fs]:
        sel = maps["id"][..., 0] == names.index(name) + 1
        n = maps["nrm"][sel]
        n /= np.maximum(np.linalg.norm(n, axis=1), 1e-6)[:, None]
        d, want = field.sample(maps["pos"][sel] - moved)
        # In a crease of the field its slope is off by more than a facet can be.
        ours = (np.abs(d) < 0.03) * step(0.90, 0.97, (want * n).sum(1))
        maps["bev"][sel] += (ours[:, None] * (want - n)).astype(np.float32)


def main():
    what, size, work = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    look.fresh()
    if what == "gun":
        gun = posed.Gun()
        poses = [json.load(open(Path(work).parent / f"{k}.json"))["frames"] for k, _ in parts.SEEN]
        seen = exposure(gun, [fs[i] for fs, (_, i) in zip(poses, parts.SEEN)])
        for o in gun.rounds:
            bpy.data.objects.remove(o)
        obs = gun.ob
        for k, least in parts.ALONE.items():
            seen[k] = np.maximum(seen[k], least)
    else:
        obs, seen = rounds(), None
    print("faces", {k: len(o.data.polygons) for k, o in obs.items()}, flush=True)
    unwrap(obs, seen, size)
    maps, names, slots = bake(obs, size, 12 if size <= 2048 else 6)
    follow(maps, names)
    for o in obs.values():
        o.matrix_world.identity()
        o.hide_render = False
    np.savez(f"{work}/maps.npz", names=names, slots=slots, **maps)
    bpy.ops.wm.save_as_mainfile(filepath=f"{work}/model.blend")
    print("cover", (maps["id"][..., 2] > 0).mean())


if __name__ == "__main__":
    main()
