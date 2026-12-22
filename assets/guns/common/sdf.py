"""Rounded, filleted bodies: a side silhouette with a width at every point of it, meshed from a distance field."""
import math

import bpy  # has to come first
import numpy as np
from kit import Solid
from manifold3d import Manifold, Mesh
from skimage.measure import marching_cubes


def polygon(pts, u, v):
    """Signed distance to a closed outline, negative inside."""
    p = np.asarray(pts, np.float32)
    best = np.full(u.shape, 1e9, np.float32)
    inside = np.zeros(u.shape, bool)
    for a, b in zip(p, np.roll(p, -1, 0)):
        e = b - a
        du, dv = u - a[0], v - a[1]
        t = np.clip((du * e[0] + dv * e[1]) / max(float(e @ e), 1e-12), 0, 1)
        np.minimum(best, (du - t * e[0]) ** 2 + (dv - t * e[1]) ** 2, out=best)
        if a[1] != b[1]:
            inside ^= ((a[1] > v) != (b[1] > v)) & (du < e[0] * dv / e[1])
    d = np.sqrt(best)
    return np.where(inside, -d, d)


def stroke(path, u, v):
    """Distance to an open line of points, and how far along it (0..1) the nearest one is."""
    p = np.asarray(path, np.float32)
    leg = np.linalg.norm(np.diff(p, axis=0), axis=1)
    at = np.concatenate([[0], np.cumsum(leg)]) / leg.sum()
    best, where = np.full(u.shape, 1e9, np.float32), np.zeros(u.shape, np.float32)
    for a, b, t0, t1 in zip(p, p[1:], at, at[1:]):
        e = b - a
        t = np.clip(((u - a[0]) * e[0] + (v - a[1]) * e[1]) / max(float(e @ e), 1e-12), 0, 1)
        d = (u - a[0] - t * e[0]) ** 2 + (v - a[1] - t * e[1]) ** 2
        near = d < best
        best = np.where(near, d, best)
        where = np.where(near, t0 + (t1 - t0) * t, where)
    return np.sqrt(best), where


def join(a, b, r):
    """Union with a fillet of radius r in the inside corner."""
    return np.maximum(r, np.minimum(a, b)) - np.hypot(np.maximum(r - a, 0), np.maximum(r - b, 0))


def meet(a, b, r):
    """Intersection with its edge rounded to radius r."""
    return np.minimum(-r, np.maximum(a, b)) + np.hypot(np.maximum(a + r, 0), np.maximum(b + r, 0))


def smooth(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


class Plane:
    """Grid over the side view: z forward, y up, in mm."""

    def __init__(self, z, y, cell):
        self.cell = cell
        self.z0, self.y0 = z[0], y[0]
        self.z, self.y = np.meshgrid(np.arange(z[0], z[1] + cell, cell, np.float32), np.arange(y[0], y[1] + cell, cell, np.float32), indexing="ij")

    def solid(self, bodies, slack=0.012):
        """Bodies melted together. Each is (silhouette, half width, radius of its edges, radius of the
        fillet where it meets the ones before it), numbers or values on the grid. In place of a silhouette
        stands a function from the distance to the middle plane to the body's field there, for shapes a
        silhouette cannot say; its edge radius is not used."""
        n = int(math.ceil(max(float(np.max(b[1])) for b in bodies) / self.cell)) + 2
        x = np.arange(-n, n + 1, dtype=np.float32) * self.cell

        def at(a):
            out = None
            for shape, half, edge, fillet in bodies:
                one = shape(a) if callable(shape) else meet(shape, a - half, edge)
                out = one if out is None else join(out, one, fillet)
            return out

        half = [at(float(a)) for a in x[n:]]
        d = np.stack(half[:0:-1] + half)
        origin = (x[0], self.z0, self.y0)
        s = mesh(d, origin, self.cell, (0, 2, 1), slack)
        s.field = Field(d, origin, self.cell, (0, 2, 1)), np.zeros(3)
        return s


class Shaded:
    """A surface known better than by the triangles that stand for it. `sample` gives the distance to it and
    its normal, for the normals of what is left of it after the cuts."""

    broken = False  # whether the edges between its faces are rounded already

    def shade(self, ob, moved):
        """Shade what remains of the surface by what is known of it."""
        me = ob.data
        n = len(me.loops)
        co, vi, now = np.empty(len(me.vertices) * 3), np.empty(n, int), np.empty(n * 3)
        me.vertices.foreach_get("co", co)
        me.loops.foreach_get("vertex_index", vi)
        me.corner_normals.foreach_get("vector", now)
        now = now.reshape(-1, 3)
        d, want = self.sample(co.reshape(-1, 3) - moved)
        face = np.empty(len(me.polygons) * 3)
        me.polygons.foreach_get("normal", face)
        total = np.empty(len(me.polygons), int)
        me.polygons.foreach_get("loop_total", total)
        face = np.repeat(face.reshape(-1, 3), total, axis=0)
        ours = (np.abs(d[vi]) < 0.05) & ((want[vi] * face).sum(1) > 0.8)
        me.normals_split_custom_set(np.where(ours[:, None], want[vi], now).tolist())


class Extruded(Shaded):
    """The sides of a prism along z whose outline has rounded corners between flats."""

    def __init__(self, pts):
        self.p = np.array(pts)
        leg = np.roll(self.p, -1, 0) - self.p
        long = np.linalg.norm(leg, axis=1)
        out = np.column_stack([leg[:, 1], -leg[:, 0]]) / long[:, None]
        before, was = np.roll(out, 1, 0), np.roll(long, 1)
        # A flat keeps its normal up to where its corner begins.
        n = np.where((was > 2 * long)[:, None], before, np.where((long > 2 * was)[:, None], out, before + out))
        self.n = n / np.linalg.norm(n, axis=1)[:, None]

    def sample(self, p):
        q = p[:, :2]
        best, normal = np.full(len(q), 1e9), np.zeros((len(q), 3))
        for a, b, na, nb in zip(self.p, np.roll(self.p, -1, 0), self.n, np.roll(self.n, -1, 0)):
            e = b - a
            t = np.clip((q - a) @ e / (e @ e), 0, 1)[:, None]
            d = np.linalg.norm(q - a - t * e, axis=1)
            near = d < best
            best = np.where(near, d, best)
            normal[:, :2] = np.where(near[:, None], na + (nb - na) * t, normal[:, :2])
        return best, normal / np.linalg.norm(normal, axis=1)[:, None]


class Field(Shaded):
    """Keeps the distance field of a body."""

    broken = True

    def __init__(self, d, origin, cell, order):
        self.d, self.origin, self.cell, self.order = d, np.array(origin), cell, np.argsort(order)

    def _at(self, g):
        i = np.clip(np.floor(g).astype(int), 0, np.array(self.d.shape) - 2)
        f = g - i
        out = 0.0
        for a in (0, 1):
            for b in (0, 1):
                for c in (0, 1):
                    w = np.abs(1 - a - f[:, 0]) * np.abs(1 - b - f[:, 1]) * np.abs(1 - c - f[:, 2])
                    out = out + w * self.d[i[:, 0] + a, i[:, 1] + b, i[:, 2] + c]
        return out

    def sample(self, p):
        """Distance and outward normal at points in gun axes."""
        g = (p[:, self.order] - self.origin) / self.cell
        n = np.stack([self._at(g + s) - self._at(g - s) for s in 0.75 * np.eye(3)], 1)
        n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]
        return self._at(g), n[:, np.argsort(self.order)]


def mesh(d, origin, cell, order, slack):
    """Solid where the field is negative. `order` says which grid axis holds x, y and z."""
    d = np.pad(np.where(np.abs(d) < 1e-4, 1e-4, d), 1, constant_values=cell)
    v, f, _, _ = marching_cubes(d, 0.0)
    v = ((v - 1) * cell + np.array(origin))[:, list(order)]
    a, b, c = (v[f[:, i]] for i in range(3))
    if np.einsum("ij,ij->i", a, np.cross(b, c)).sum() < 0:
        f = f[:, ::-1]
    return thin(v, f, slack)


def thin(v, f, slack):
    """Fewer triangles, never further than `slack` from the first ones."""
    m = Manifold(Mesh(v.astype(np.float32), f.astype(np.uint32)))
    out = m.simplify(slack).to_mesh()
    return Solid(np.asarray(out.vert_properties)[:, :3], np.asarray(out.tri_verts).tolist())
