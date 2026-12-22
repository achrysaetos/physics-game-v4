"""Meshes: the game's own surfaces turned into tetrahedra, sheet metal by extrusion, turned parts by revolution."""
import hashlib
import json
import os
import struct
import sys
import types

import numpy as np
from scipy.spatial import Delaunay, cKDTree

CACHE = os.environ.get("THINGS_CACHE", "/tmp/things")


class Mesh:
    def __init__(self, v, f, m, names):
        self.v, self.f, self.m, self.names = v, f, m, names

    def tri(self):
        """Corner points, unit normals and areas of the faces that have an area."""
        p = self.v[self.f]
        c = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
        a = np.linalg.norm(c, axis=1)
        ok = a > 1e-14
        return p[ok], c[ok] / a[ok, None], a[ok] / 2, self.m[ok]


def load(name):
    b = open(f"{CACHE}/mesh/{name}.bin", "rb").read()
    nv, nf = struct.unpack("<II", b[:8])
    o = 8 + 12 * nv
    v = np.frombuffer(b, "<f4", 3 * nv, 8).reshape(-1, 3).astype(float)
    f = np.frombuffer(b, "<u4", 3 * nf, o).reshape(-1, 3).astype(np.int64)
    m = np.frombuffer(b, "<u4", nf, o + 12 * nf).astype(np.int64)
    return Mesh(v, f, m, json.load(open(f"{CACHE}/mesh/{name}.json")))


def wild(v, f, edge, tight, stop=20.0):
    """fTetWild: edge = target length and tight = how far the surface may move, both in metres."""
    key = hashlib.sha1(v.tobytes() + f.tobytes() + repr((edge, tight, stop)).encode()).hexdigest()[:16]
    path = f"{CACHE}/tets/{key}.npz"
    if not os.path.exists(path):
        # The package imports pyvista for an accessor that is not used here.
        sys.modules.setdefault("pyvista", types.ModuleType("pyvista")).PolyData = None
        from pytetwild import tetrahedralize
        diag = np.linalg.norm(np.ptp(v, axis=0))
        x, t = tetrahedralize(v, f.astype(np.int32), edge_length_abs=edge, epsilon=tight / diag, stop_energy=stop, num_threads=2)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        np.savez_compressed(path, x=x, t=t)
    d = np.load(path)
    return d["x"], d["t"].astype(np.int64)


def coarser(v, f, cell, least):
    """The faces of connected shells of more than `least` area, their corners pulled together within cells of the given size."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    spot = np.unique(np.round(v / 5e-5).astype(np.int64), axis=0, return_inverse=True)[1].ravel()[f]
    n = spot.max() + 1
    ends = np.concatenate([spot[:, [0, 1]], spot[:, [1, 2]]])
    shell = connected_components(coo_matrix((np.ones(len(ends)), ends.T), shape=(n, n)), directed=False)[1][spot[:, 0]]
    p = v[f]
    area = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1) / 2
    f = f[np.bincount(shell, area)[shell] > least]
    _, k = np.unique(np.round(v / cell).astype(np.int64), axis=0, return_inverse=True)
    k = k.ravel()
    size = np.maximum(np.bincount(k), 1)
    x = np.stack([np.bincount(k, v[:, i]) / size for i in range(3)], 1)
    f = k[f]
    f = f[(f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])]
    used, f = np.unique(f, return_inverse=True)
    return x[used], f.reshape(-1, 3)


def volumes(x, t):
    a, b, c, d = (x[t[:, i]] for i in range(4))
    return np.abs(np.einsum("ij,ij->i", np.cross(b - a, c - a), d - a)) / 6


def nearest_material(mesh, points):
    """Which material's face lies closest to each point."""
    p, _, a, m = mesh.tri()
    rng = np.random.default_rng(0)
    i = np.concatenate([np.arange(len(p)), rng.choice(len(p), 200000, p=a / a.sum())])
    u = rng.random((len(i), 2))
    u = np.where(u.sum(1, keepdims=True) > 1, 1 - u, u)
    q = p[i, 0] + u[:, :1] * (p[i, 1] - p[i, 0]) + u[:, 1:] * (p[i, 2] - p[i, 0])
    return m[i[cKDTree(q).query(points)[1]]]


def prisms(low, high):
    """Three tets per prism. Diagonals start at the lowest node number, so neighbours agree; collapsed tets drop out."""
    p = np.hstack([low, high])
    turn = np.array([[0, 1, 2, 3, 4, 5], [1, 2, 0, 4, 5, 3], [2, 0, 1, 5, 3, 4],
                     [3, 5, 4, 0, 2, 1], [4, 3, 5, 1, 0, 2], [5, 4, 3, 2, 1, 0]])
    p = np.take_along_axis(p, turn[np.argmin(p, 1)], 1)
    first = np.minimum(p[:, 1], p[:, 5]) < np.minimum(p[:, 2], p[:, 4])
    a = p[:, [0, 1, 2, 5, 0, 1, 5, 4, 0, 4, 5, 3]]
    b = p[:, [0, 1, 2, 4, 0, 4, 2, 5, 0, 4, 5, 3]]
    t = np.where(first[:, None], a, b).reshape(-1, 4)
    s = np.sort(t, 1)
    return t[(s[:, 1:] != s[:, :-1]).all(1)]


def vertex_normals(v, f):
    p = v[f]
    n = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-30)
    out, size = np.zeros_like(v), np.zeros(len(v))
    for i in range(3):
        a, b = p[:, (i + 1) % 3] - p[:, i], p[:, (i + 2) % 3] - p[:, i]
        ang = np.arccos(np.clip((a * b).sum(1) / np.maximum(np.linalg.norm(a, axis=1) * np.linalg.norm(b, axis=1), 1e-30), -1, 1))
        np.add.at(out, f[:, i], n * ang[:, None])
        np.add.at(size, f[:, i], ang)
    length = np.linalg.norm(out, axis=1)
    # At a fold the offset must be longer than the wall for the wall to keep its thickness.
    return out / np.maximum(length, 1e-30)[:, None] * np.minimum(size / np.maximum(length, 1e-30), 2.0)[:, None]


def extrude(v, f, wall, centre=0.0):
    """A sheet of the given wall (scalar or per vertex) around the triangles; centre=0.5 puts it all inside the normals."""
    n = vertex_normals(v, f)
    w = np.broadcast_to(np.asarray(wall, float), len(v))[:, None]
    low, high = v - n * w * (0.5 + centre), v + n * w * (0.5 - centre)
    return np.vstack([low, high]), prisms(f, f + len(v))


def fill(outline, size):
    """Triangles inside a polygon in the r-z plane, given counter-clockwise."""
    p, q = outline, np.roll(outline, -1, 0)
    edge = []
    for a, b in zip(p, q):
        n = max(1, int(np.ceil(np.linalg.norm(b - a) / size)))
        edge.append(a + (b - a) * (np.arange(n) / n)[:, None])
    edge = np.vstack(edge)
    lo, hi = edge.min(0), edge.max(0)
    gx, gy = np.meshgrid(np.arange(lo[0], hi[0], size), np.arange(lo[1], hi[1], size * 0.866))
    gx = gx + 0.5 * size * (np.arange(gx.shape[0]) % 2)[:, None]
    g = np.stack([gx.ravel(), gy.ravel()], 1)
    g = g[within(outline, g)]
    g = g[cKDTree(edge).query(g)[0] > 0.6 * size]
    x = np.vstack([edge, g])
    t = Delaunay(x).simplices
    t = t[within(outline, x[t].mean(1))]
    u, w = x[t[:, 1]] - x[t[:, 0]], x[t[:, 2]] - x[t[:, 0]]
    return x, t[np.abs(u[:, 0] * w[:, 1] - u[:, 1] * w[:, 0]) > 5e-5 * size * size]


def within(poly, p):
    a, b = poly, np.roll(poly, -1, 0)
    hit = np.zeros(len(p), bool)
    for (x0, y0), (x1, y1) in zip(a, b):
        if y0 != y1:
            c = (y0 > p[:, 1]) != (y1 > p[:, 1])
            hit ^= c & (p[:, 0] < (x1 - x0) * (p[:, 1] - y0) / (y1 - y0) + x0)
    return hit


def revolve(sections, sides, warp=None):
    """Turns filled polygons (r, axis) round the axis, which becomes z. Returns nodes, tets and the section of each tet."""
    xs, ts, ms, base = [], [], [], 0
    for m, (x, t) in enumerate(sections):
        on = x[:, 0] < 1e-9
        n = len(x)
        ring = np.arange(n)[:, None] + n * np.arange(sides)[None]
        ring[on] = ring[on, :1]
        th = 2 * np.pi * np.arange(sides) / sides
        p = np.stack([x[:, None, 0] * np.cos(th), x[:, None, 0] * np.sin(th), np.broadcast_to(x[:, 1:], (n, sides))], -1)
        xs.append(p.transpose(1, 0, 2).reshape(-1, 3))
        for s in range(sides):
            q = prisms(base + ring[t, s], base + ring[t, (s + 1) % sides])
            ts.append(q)
            ms.append(np.full(len(q), m))
        base += n * sides
    x, t, m = weld(np.vstack(xs), np.vstack(ts), np.concatenate(ms))
    x = warp(x) if warp else x
    ok = volumes(x, t) > 0
    return x, t[ok], m[ok]


def weld(x, t, m, tol=1e-8):
    _, i, inv = np.unique(np.round(x / tol).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    t = inv.ravel()[t]
    used, t = np.unique(t, return_inverse=True)
    return x[i][used], t.reshape(-1, 4), m
