"""Small solid-modelling kit on top of bpy. Everything is in gun axes and millimetres:
x left, y up, z toward the muzzle."""
import math
from pathlib import Path

import bpy  # has to come first: it brings bmesh with it
import bmesh
import numpy as np

SLOTS = []


def slot(name):
    if name not in SLOTS:
        SLOTS.append(name)
    return SLOTS.index(name)


# ---------- flat outlines ----------

def outline(points, seg=6):
    """Closed polygon from (u, v) or (u, v, radius) corners."""
    pts = [(p[0], p[1], p[2] if len(p) > 2 else 0.0) for p in points]
    n = len(pts)
    out = []
    for i, (u, v, r) in enumerate(pts):
        if r <= 0:
            out.append((u, v))
            continue
        p = np.array([u, v])
        a = np.array(pts[i - 1][:2]) - p
        b = np.array(pts[(i + 1) % n][:2]) - p
        la, lb = np.linalg.norm(a), np.linalg.norm(b)
        a, b = a / la, b / lb
        half = 0.5 * math.acos(np.clip(a @ b, -1, 1))
        if half > math.pi / 2 - 1e-3:
            continue
        t = min(r / math.tan(half), 0.49 * la, 0.49 * lb)
        r = t * math.tan(half)
        mid = (a + b) / np.linalg.norm(a + b)
        c = p + mid * (r / math.sin(half))
        s, e = p + a * t - c, p + b * t - c
        a0 = math.atan2(s[1], s[0])
        d = math.atan2(e[1], e[0]) - a0
        d = (d + math.pi) % (2 * math.pi) - math.pi
        k = max(2, math.ceil(abs(d) / (math.pi / 2) * seg - 1e-6))
        out += [(c[0] + r * math.cos(a0 + d * j / k), c[1] + r * math.sin(a0 + d * j / k)) for j in range(k + 1)]
    return tidy(out)


def tidy(pts):
    keep = [p for i, p in enumerate(pts) if math.dist(p, pts[i - 1]) > 1e-5]
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(keep, keep[1:] + keep[:1]))
    return keep if area > 0 else keep[::-1]


def spline(pts, n):
    p = np.array([pts[0]] + list(pts) + [pts[-1]], float)
    out = []
    for i in range(1, len(p) - 2):
        for k in range(n):
            t = k / n
            a, b, c, e = p[i - 1], p[i], p[i + 1], p[i + 2]
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - e) * t * t + (3 * b - 3 * c + e - a) * t ** 3))
    out.append(p[-2])
    return out


def section(half, e0, e1, r0, r1, seg=8):
    return outline([(half, e0, r0), (half, e1, r1), (-half, e1, r1), (-half, e0, r0)], seg)


def superellipse(a, w, h, p=4.0):
    c, s = math.cos(a), math.sin(a)
    r = (abs(c / w) ** p + abs(s / h) ** p) ** (-1 / p)
    return r * c, r * s


def arc(cu, cv, r, a0, a1, n=12):
    return [(cu + r * math.cos(a0 + (a1 - a0) * i / n), cv + r * math.sin(a0 + (a1 - a0) * i / n)) for i in range(n + 1)]


def inset(pts, d):
    n = len(pts)
    out = []
    for i in range(n):
        a, p, b = (np.array(pts[j % n]) for j in (i - 1, i, i + 1))
        e0, e1 = p - a, b - p
        e0, e1 = e0 / np.linalg.norm(e0), e1 / np.linalg.norm(e1)
        n0, n1 = np.array([-e0[1], e0[0]]), np.array([-e1[1], e1[0]])
        k = 1 + n0 @ n1
        out.append(p + (n0 + n1) * d / max(k, 0.3))
    # A rounded corner tighter than `d` turns inside out. All its points go where the sides beside it meet.
    turned = [(out[(i + 1) % n] - out[i]) @ (np.array(pts[(i + 1) % n]) - np.array(pts[i])) <= 0 for i in range(n)]
    for i in range(n):
        if turned[i] and not turned[i - 1]:
            run = [i]
            while turned[run[-1] % n]:
                run.append(run[-1] + 1)
            a, b = (np.array(pts[j % n]) - np.array(pts[(j - 1) % n]) for j in (run[0], run[-1] + 1))
            gap = out[run[-1] % n] - out[run[0]]
            t = (gap[0] * b[1] - gap[1] * b[0]) / (a[0] * b[1] - a[1] * b[0])
            corner = out[run[0]] + a * t
            for j in run:
                out[j % n] = corner
    return [tuple(q) for q in out]


def hull(points):
    """Convex outline."""
    p = sorted(set((round(x, 5), round(y, 5)) for x, y in points))

    def half(q):
        out = []
        for a in q:
            while len(out) > 1 and (out[-1][0] - out[-2][0]) * (a[1] - out[-2][1]) - (out[-1][1] - out[-2][1]) * (a[0] - out[-2][0]) <= 0:
                out.pop()
            out.append(a)
        return out[:-1]

    return half(p) + half(p[::-1])


# ---------- solids ----------

AXES = {"x": ((0, 0, 1), (0, 1, 0), (-1, 0, 0)), "y": ((1, 0, 0), (0, 0, 1), (0, -1, 0)), "z": ((1, 0, 0), (0, 1, 0), (0, 0, 1))}


class Solid:
    """Mesh with a material slot per face. `field` is what its outside came from (`sdf.Shaded`), with how far it has been moved."""

    def __init__(self, verts, faces, mats=None, field=None):
        self.v = np.asarray(verts, float).reshape(-1, 3)
        self.f = [tuple(f) for f in faces]
        self.m = list(mats) if mats is not None else [0] * len(self.f)
        self.field = field

    def paint(self, name):
        return Solid(self.v, self.f, [slot(name)] * len(self.f), self.field)

    def moved(self, x=0, y=0, z=0):
        by = np.array([x, y, z], float)
        return Solid(self.v + by, self.f, self.m, self.field and (self.field[0], self.field[1] + by))

    def turned(self, axis, angle, about=(0, 0, 0)):
        k = "xyz".index(axis)
        i, j = (k + 1) % 3, (k + 2) % 3
        r = np.eye(3)
        r[i, i] = r[j, j] = math.cos(angle)
        r[i, j], r[j, i] = -math.sin(angle), math.sin(angle)
        c = np.array(about, float)
        return Solid((self.v - c) @ r.T + c, self.f, self.m)

    def mirrored(self):
        return Solid(self.v * np.array([-1, 1, 1]), [f[::-1] for f in self.f], self.m)

    def mapped(self, fn):
        return Solid(fn(self.v), self.f, self.m)

    def _with(self, others, op):
        others = [o for o in others if o is not None]
        if not others:
            return self
        base = to_object(self)
        temps = [base]
        for i, o in enumerate(others):
            if o.open_edges():
                raise RuntimeError(f"{op}: operand {i} has {o.open_edges()} open edges, bounds {o.bounds()}")
            ob = to_object(o)
            temps.append(ob)
            mod = base.modifiers.new("b", "BOOLEAN")
            mod.operation = op
            mod.solver = "MANIFOLD"
            mod.object = ob
        dg = bpy.context.evaluated_depsgraph_get()
        out = from_mesh(base.evaluated_get(dg).to_mesh())
        for ob in temps:
            me = ob.data
            bpy.data.objects.remove(ob)
            bpy.data.meshes.remove(me)
        if len(out.f) == 0:
            raise RuntimeError(f"{op} left nothing")
        out.field = self.field
        return out

    def __add__(self, o):
        return self._with(o if isinstance(o, list) else [o], "UNION")

    def __sub__(self, o):
        return self._with(o if isinstance(o, list) else [o], "DIFFERENCE")

    def __and__(self, o):
        return self._with([o], "INTERSECT")

    def beside(self, *others):
        """Put meshes together without a boolean, for bodies that only touch."""
        v, f, m = [self.v], list(self.f), list(self.m)
        n = len(self.v)
        for o in others:
            v.append(o.v)
            f += [tuple(i + n for i in g) for g in o.f]
            m += o.m
            n += len(o.v)
        return Solid(np.concatenate(v), f, m)

    def volume(self):
        vol = 0.0
        for f in self.f:
            a = self.v[f[0]]
            for i in range(1, len(f) - 1):
                vol += a @ np.cross(self.v[f[i]], self.v[f[i + 1]])
        return vol / 6

    def open_edges(self):
        a = np.concatenate([np.array(f) for f in self.f])
        b = np.concatenate([np.roll(np.array(f), -1) for f in self.f])
        keys = np.minimum(a, b) * len(self.v) + np.maximum(a, b)
        return int((np.unique(keys, return_counts=True)[1] != 2).sum())

    def bounds(self):
        return self.v.min(0).round(3), self.v.max(0).round(3)


def to_mesh(s, name="m"):
    me = bpy.data.meshes.new(name)
    me.from_pydata(s.v.tolist(), [], s.f)
    me.polygons.foreach_set("material_index", s.m)
    me.update()
    return me


def to_object(s, name="o"):
    me = to_mesh(s, name)
    for m in SLOTS:
        me.materials.append(bpy.data.materials.get(m) or bpy.data.materials.new(m))
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def from_mesh(me):
    v = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", v)
    return Solid(v.reshape(-1, 3), [tuple(p.vertices) for p in me.polygons], [p.material_index for p in me.polygons])


def stack(rings, close=True):
    """Skin of equal-length rings, first and last closed by caps. Rings run counter-clockwise
    seen from the side the stack grows toward."""
    n = len(rings[0])
    assert all(len(r) == n for r in rings), [len(r) for r in rings]
    v = np.concatenate([np.asarray(r, float) for r in rings])
    f = []
    for k in range(len(rings) - 1):
        for i in range(n):
            j = (i + 1) % n
            f.append((k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i))
    if close:
        f.append(tuple(range(n))[::-1])
        f.append(tuple((len(rings) - 1) * n + i for i in range(n)))
    return Solid(v, f)


def lift(axis, pts, w):
    """Outline coordinates to space: (x, y) for z, (z, y) for x, (x, z) for y."""
    p = np.asarray(pts, float)
    w = np.full(len(p), w) if np.isscalar(w) else w
    if axis == "z":
        return np.column_stack([p[:, 0], p[:, 1], w])
    if axis == "x":
        return np.column_stack([w, p[:, 1], p[:, 0]])
    return np.column_stack([p[:, 0], w, p[:, 1]])


def prism(axis, pts, lo, hi, c=0.0, c1=None):
    """Extrusion. `c` and `c1` chamfer the edges at the low and the high end."""
    pts = tidy(list(pts))
    c1 = c if c1 is None else c1
    rings = []
    if c > 0:
        rings.append(lift(axis, inset(pts, c), lo))
    rings.append(lift(axis, pts, lo + c))
    rings.append(lift(axis, pts, hi - c1))
    if c1 > 0:
        rings.append(lift(axis, inset(pts, c1), hi))
    s = stack(rings)
    return s if s.volume() > 0 else Solid(s.v, [f[::-1] for f in s.f], s.m)


def box(x0, x1, y0, y1, z0, z1, c=0.0):
    if c <= 0:
        return prism("z", [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], z0, z1)
    return prism("z", outline([(x0, y0, c), (x1, y0, c), (x1, y1, c), (x0, y1, c)], 2), z0, z1, c)


def lathe(axis, profile, at=(0, 0), n=64):
    """Solid of revolution from (position along the axis, radius) pairs. A radius of 0 at an end closes it."""
    ring = [(math.cos(2 * math.pi * i / n), math.sin(2 * math.pi * i / n)) for i in range(n)]
    v, f, rows = [], [], []
    for t, r in profile:
        if r <= 0:
            rows.append([len(v)])
            v.append(lift(axis, [at], t)[0])
        else:
            rows.append(list(range(len(v), len(v) + n)))
            v += list(lift(axis, [(at[0] + r * a, at[1] + r * b) for a, b in ring], t))
    for a, b in zip(rows, rows[1:]):
        for i in range(n):
            j = (i + 1) % n
            if len(a) == 1 and len(b) > 1:
                f.append((a[0], b[j], b[i]))
            elif len(b) == 1 and len(a) > 1:
                f.append((a[i], a[j], b[0]))
            elif len(a) > 1:
                f.append((a[i], a[j], b[j], b[i]))
    if len(rows[0]) > 1:
        f.append(tuple(rows[0][::-1]))
    if len(rows[-1]) > 1:
        f.append(tuple(rows[-1]))
    s = Solid(v, f)
    return s if s.volume() > 0 else Solid(s.v, [g[::-1] for g in s.f])


def rod(axis, at, r, lo, hi, c=0.0, n=48):
    p = [(lo, r)] if c <= 0 else [(lo, r - c), (lo + c, r)]
    p += [(hi, r)] if c <= 0 else [(hi - c, r), (hi, r - c)]
    return lathe(axis, p, at, n)


def tube_along(path, r, n=12, close=False):
    """Round wire along a 3D path."""
    p = np.asarray(path, float)
    t = np.gradient(p, axis=0)
    t /= np.linalg.norm(t, axis=1)[:, None]
    u = np.cross(t[0], [0.3, 1, 0.2])
    u /= np.linalg.norm(u)
    rings = []
    for q, d in zip(p, t):
        u = u - d * (u @ d)
        u /= np.linalg.norm(u)
        w = np.cross(d, u)
        a = np.arange(n) * 2 * math.pi / n
        rings.append(q + r * (np.cos(a)[:, None] * u + np.sin(a)[:, None] * w))
    return stack(rings, True)


def pillow(pts, lo, hi, r, steps=4):
    """Prism along x with both rims rounded."""
    rings = []
    turn = [k * math.pi / 2 / steps for k in range(steps + 1)]
    for a in turn:
        rings.append(lift("x", inset(pts, r * (1 - math.sin(a))) if a < math.pi / 2 else pts, lo + r * (1 - math.cos(a))))
    for a in turn[::-1]:
        rings.append(lift("x", inset(pts, r * (1 - math.sin(a))) if a < math.pi / 2 else pts, hi - r * (1 - math.cos(a))))
    s = stack(rings)
    return s if s.volume() > 0 else Solid(s.v, [f[::-1] for f in s.f])


def coil(length, turns, mean, wire, ends=1.25, n=26):
    """Wire path of a closed-end spring standing along +z from 0."""
    pts = []
    total = int(turns * n)
    dead = ends * wire * 2 * 1.02
    for i in range(total + 1):
        u = i / n
        if u < ends:
            z = u * 2 * wire * 1.02
        elif u > turns - ends:
            z = length - 2 * wire - (turns - u) * 2 * wire * 1.02
        else:
            z = dead + (length - 2 * wire - 2 * dead) * (u - ends) / (turns - 2 * ends)
        a = 2 * math.pi * u
        pts.append((mean * math.cos(a), mean * math.sin(a), z + wire))
    return pts


def _font():
    return bpy.data.fonts.load(str(Path(__file__).with_name("roboto-condensed-bold.ttf")), check_existing=True)


def text(s, size, depth):
    """Raised text in the x-y plane, centred, its base at z = 0 and top at `depth`."""
    cu = bpy.data.curves.new("t", "FONT")
    cu.body = s
    cu.size = size
    cu.align_x = "CENTER"
    cu.align_y = "CENTER"
    cu.extrude = depth / 2
    cu.resolution_u = 4
    cu.font = _font()
    ob = bpy.data.objects.new("t", cu)
    bpy.context.scene.collection.objects.link(ob)
    me = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    tmp = bpy.data.meshes.new("t")
    bm.to_mesh(tmp)
    bm.free()
    out = from_mesh(tmp).moved(0, 0, depth / 2)
    out.m = [0] * len(out.f)
    bpy.data.objects.remove(ob)
    bpy.data.curves.remove(cu)
    bpy.data.meshes.remove(tmp)
    return out


# ---------- finishing ----------

HAIR = 0.005  # mm; a triangle flatter than this only shows as a row of odd pixels


def height(f):
    """Of a triangle, over its longest side."""
    return 2 * f.calc_area() / max(e.calc_length() for e in f.edges)


def comb(bm):
    """Triangles for the faces of more than four corners, and as few as can be that are thin as a hair. Where a corner lies
    on the long side of such a triangle, that side turns to run from the corner into the face beyond. The hairs that
    resist are closed: their corner moves onto their long side and they are left out."""
    # Triangles first: a face loses itself when two of its corners that are not neighbours become one.
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4], quad_method="BEAUTY", ngon_method="BEAUTY")
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=HAIR)
    hairs = lambda: [f for f in bm.faces if len(f.verts) == 3 and height(f) < HAIR]
    flat = [f for f in bm.faces if len(f.verts) == 4 and any(l.calc_angle() > 3.1 for l in f.loops)]
    for _ in range(8):
        beside = {g for f in hairs() for e in f.edges for g in e.link_faces if len(g.verts) == 4}
        bmesh.ops.triangulate(bm, faces=list(beside.union(flat)), quad_method="BEAUTY", ngon_method="BEAUTY")
        flat, turned = [], 0
        for f in hairs():
            if not f.is_valid or height(f) >= HAIR:
                continue
            side = max(f.edges, key=lambda e: e.calc_length())
            beyond = [g for g in side.link_faces if g is not f]
            if len(beyond) != 1 or len(beyond[0].verts) != 3:
                continue
            (b,), (d,) = ([v for v in g.verts if v not in side.verts] for g in (f, beyond[0]))
            n, thin = beyond[0].normal.copy(), min(height(f), height(beyond[0]))
            new = [(v.co - b.co).cross(d.co - b.co) for v in side.verts]
            tall = [c.length / max((v.co - b.co).length, (d.co - b.co).length, (v.co - d.co).length) for c, v in zip(new, side.verts)]
            if min(tall) <= thin or new[0].dot(n) * new[1].dot(n) >= 0 or any(e.other_vert(b) is d for e in b.link_edges):
                continue
            turned += bmesh.utils.edge_rotate(side) is not None
        bm.normal_update()
        if not turned:
            break
    shut = hairs()
    for _ in range(8):  # one corner's move opens its neighbour a little
        for f in shut:
            a, c = max(f.edges, key=lambda e: e.calc_length()).verts
            b, way = next(v for v in f.verts if v not in (a, c)), c.co - a.co
            b.co = a.co + way * ((b.co - a.co).dot(way) / max(way.length_squared, 1e-18))
    bmesh.ops.delete(bm, geom=shut, context="FACES")


FIELDS = {}  # what the bodies made so far came from, a list for every node


def finish(s, name, bevel=0.25, angle=40, segments=2, sharp=32):
    """Object with broken edges and normals that keep the flats flat."""
    ob = to_object(s, name)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=2e-3)
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-3)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(0.4), verts=bm.verts, edges=bm.edges, delimit={"MATERIAL"})
    bm.to_mesh(ob.data)
    bm.free()
    if bevel > 0 and not (s.field and s.field[0].broken):
        m = ob.modifiers.new("bevel", "BEVEL")
        m.width = bevel
        m.segments = segments
        m.limit_method = "ANGLE"
        m.angle_limit = math.radians(angle)
        m.use_clamp_overlap = True
        m.miter_outer = "MITER_ARC"
        m.harden_normals = False
    settle(ob)
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    for _ in range(2):  # closing a hair can leave its neighbour thin
        comb(bm)
    bm.to_mesh(ob.data)
    bm.free()
    me = ob.data
    me.shade_smooth()
    me.set_sharp_from_angle(angle=math.radians(sharp))
    m = ob.modifiers.new("normals", "WEIGHTED_NORMAL")
    m.keep_sharp = True
    m.weight = 50
    settle(ob)
    if s.field:
        s.field[0].shade(ob, s.field[1])
        FIELDS.setdefault(name.split(".")[0], []).append(s.field)
    return ob


def settle(ob):
    """Apply every modifier."""
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg), preserve_all_data_layers=True, depsgraph=dg)
    old = ob.data
    ob.modifiers.clear()
    ob.data = me
    me.name = ob.name
    bpy.data.meshes.remove(old)


def place(s, at, xdir, ydir):
    """Move something made in the x-y plane so its x and y run along the given directions."""
    x, y = np.array(xdir, float), np.array(ydir, float)
    x /= np.linalg.norm(x)
    y /= np.linalg.norm(y)
    m = np.column_stack([x, y, np.cross(x, y)])
    return Solid(s.v @ m.T + np.array(at, float), s.f, s.m)


def engrave(s, size, depth, at, xdir, ydir):
    """Cutter for text sunk `depth` into the surface at `at`."""
    return place(text(s, size, depth + 0.3).moved(0, 0, -depth), at, xdir, ydir)
