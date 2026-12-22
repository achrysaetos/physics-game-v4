"""Turns draped grids into sewn garments: hems with thickness, cuffs, pockets, belts, then the low mesh and its maps.

A Sheet is a dense (R, C) grid. Selected rows and columns survive in the low mesh; the rest only shape the normal map.
"""
from dataclasses import dataclass, field, replace
import numpy as np
import scipy.interpolate as si
import atlas as A
import drape as D
from atlas import unit


@dataclass
class Sheet:
    name: str
    kind: str
    pos: np.ndarray             # (R, C, 3)
    nrm: np.ndarray             # (R, C, 3) outward
    flat: np.ndarray            # (R, C, 2) metres on the pattern, x right, y up
    edge: np.ndarray            # (R, C, 4) metres to the left, right, top and bottom edge; negative past a turned hem
    rows: np.ndarray            # kept in the low mesh
    cols: np.ndarray
    flip: bool
    piece: str = ""             # garment piece it lies on, for skin weights
    inner: np.ndarray = None    # (R, C) 1 where the inside of the cloth shows
    at: tuple = (0.0, 0.0)      # atlas offset in metres, set by layout()
    covered: list = field(default_factory=list)   # pattern outlines of patches sewn on top; the cloth beneath is cut away

    def T(self):
        """The same sheet with rows and columns swapped, so every edge tool can work on rows."""
        s = lambda a: np.swapaxes(a, 0, 1)
        return Sheet(self.name, self.kind, s(self.pos), s(self.nrm), s(self.flat), s(self.edge)[..., [2, 3, 0, 1]], self.cols, self.rows,
                     not self.flip, self.piece, s(self.inner), self.at, self.covered)

    def R(self):
        """Rows reversed."""
        n = len(self.pos) - 1
        return Sheet(self.name, self.kind, self.pos[::-1], self.nrm[::-1], self.flat[::-1], self.edge[::-1][..., [0, 1, 3, 2]], np.sort(n - self.rows),
                     self.cols, not self.flip, self.piece, self.inner[::-1], self.at, self.covered)


def up2(a):
    """Doubles a grid with Catmull-Rom interpolation along both axes."""
    for ax in (0, 1):
        a = np.moveaxis(a, ax, 0)
        p = np.concatenate([2 * a[:1] - a[1:2], a, 2 * a[-1:] - a[-2:-1]])
        mid = (-p[:-3] + 9 * p[1:-2] + 9 * p[2:-1] - p[3:]) / 16
        out = np.empty((2 * len(a) - 1,) + a.shape[1:])
        out[::2], out[1::2] = a, mid
        a = np.moveaxis(out, 0, ax)
    return a


def edges_of(flat):
    d = lambda a: np.linalg.norm(a, axis=-1)
    R, C = flat.shape[:2]
    x = np.concatenate([np.zeros((R, 1)), np.cumsum(d(np.diff(flat, axis=1)), 1)], 1)
    y = np.concatenate([np.zeros((1, C)), np.cumsum(d(np.diff(flat, axis=0)), 0)], 0)
    return np.stack([x, x[:, -1:] - x, y, y[-1:] - y], -1)


def from_garment(g, kind, keep=2):
    """Sheets of every piece, sharing normals across seams."""
    if kind != "collar":      # that one is meant to be folded sharply
        g = calmed(g)
    x, q, ids = D.garment_mesh(g)
    n = D.vertex_normals(x, np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]))
    out = {}
    for p in g.pieces:
        pos, nrm, flat = up2(p.pos), unit(up2(n[ids[p.name]])), up2(p.flat)
        R, C = pos.shape[:2]
        k = 2 * keep
        out[p.name] = Sheet(p.name, kind, pos, nrm, flat, edges_of(flat), np.unique(np.r_[np.arange(0, R, k), R - 1]),
                            np.unique(np.r_[np.arange(0, C, k), C - 1]), D.inside_out(p), p.name, np.zeros((R, C)))
    return out


def calmed(g, passes=40):
    """The garment with every fold rounded until the thinned mesh can follow it. Sharper folds would show as jagged black slits.

    A fold is too sharp where the normals of a neighbourhood as wide as the thinned mesh cancel out."""
    x, q, ids = D.garment_mesh(g)
    t = np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
    ends = np.vstack([q[:, [0, 1]], q[:, [1, 2]], q[:, [2, 3]], q[:, [3, 0]]])
    ends = np.vstack([ends, ends[:, ::-1]])
    many = np.maximum(np.bincount(ends[:, 0], minlength=len(x)), 1)[:, None]
    around = lambda a: np.stack([np.bincount(ends[:, 0], a[ends[:, 1], i], len(x)) for i in range(a.shape[1])], 1) / many
    for _ in range(passes):
        n = D.vertex_normals(x, t)
        much = np.clip((.90 - np.linalg.norm(around(around(n)), axis=1)) / .24, 0, 1)[:, None]
        if much.max() < .05:
            break
        x = x + .6 * np.maximum(much, around(much)) * (around(x) - x)
    return replace(g, pieces=[replace(p, pos=x[ids[p.name]]) for p in g.pieces])


def _insert(s, at, pos, nrm, flat, edge, inner=0.0):
    """Adds rows before index `at`, all kept in the low mesh."""
    m = len(pos)
    ins = lambda a, b: np.concatenate([a[:at], b, a[at:]])
    rows = np.r_[s.rows[s.rows < at], np.arange(at, at + m), s.rows[s.rows >= at] + m]
    return Sheet(s.name, s.kind, ins(s.pos, pos), ins(s.nrm, nrm), ins(s.flat, flat), ins(s.edge, edge), rows, s.cols, s.flip, s.piece,
                 ins(s.inner, np.full(pos.shape[:2], inner)), s.at, s.covered)


def hem(s, thick=0.0016, depth=0.022):
    """Turns the bottom edge under."""
    p, n, f, e = s.pos, s.nrm, s.flat, s.edge
    t = unit(p[-1] - p[-3])
    t = unit(t - n[-1] * (t * n[-1]).sum(-1, keepdims=True))
    fd = unit(f[-1] - f[-3])
    P, N, F, E = [], [], [], []
    step = np.linalg.norm(p[-1] - p[-2], axis=-1).mean()
    def add(q, m, run):
        P.append(q), N.append(unit(m)), F.append(f[-1] + fd * run)
        k = e[-1].copy()
        k[:, 2] += run
        k[:, 3] = -run
        E.append(k)
    add(p[-1] + t * thick * .45 - n[-1] * thick * .5, t, thick * .8)
    add(p[-1] + t * thick * .1 - n[-1] * thick, -n[-1] + .3 * t, thick * 1.5)
    j = max(int(depth / step / 2), 1)
    for k in (j, 2 * j):
        k = min(k, len(p) - 1)
        add(p[-1 - k] - n[-1 - k] * thick * 1.15, -n[-1 - k], thick * 1.5 + k * step)
    return _insert(s, len(p), np.array(P), np.array(N), np.array(F), np.array(E), 1.0)


def band(s, row, lift):
    """Raises every row from `row` on by `lift`, with a wall: a cuff or waistband sewn onto the cloth above it."""
    p, n, f = s.pos.copy(), s.nrm, s.flat.copy()
    p[row:] += n[row:] * lift
    fd = unit(f[row] - f[row - 1])
    base = s.pos[row] - 0 * n[row]
    out = Sheet(s.name, s.kind, p, n.copy(), f, s.edge, s.rows, s.cols, s.flip, s.piece, s.inner, s.at, s.covered)
    f[row:] += fd * lift
    up = unit(s.pos[row - 1] - s.pos[row])
    out.nrm[row] = unit(n[row] + up)
    out = _insert(out, row, base[None], unit(n[row] + .6 * up)[None], (f[row] - fd * lift)[None], s.edge[row][None])
    if row + 1 not in out.rows:
        out.rows = np.sort(np.r_[out.rows, row + 1])
    return out


class Lookup:
    """Surface point and normal at pattern coordinates."""

    def __init__(self, *sheets):
        f = np.vstack([s.flat.reshape(-1, 2) for s in sheets])
        d = np.vstack([np.concatenate([s.pos, s.nrm], -1).reshape(-1, 6) for s in sheets])
        self.f = si.LinearNDInterpolator(f, d)
        self.near = si.NearestNDInterpolator(f, d)

    def __call__(self, xy):
        o = self.f(xy)
        bad = np.isnan(o[..., 0])
        if bad.any():
            o[bad] = self.near(xy[bad])
        return o[..., :3], unit(o[..., 3:])


def patch(name, kind, look, xy, lift, piece, keep=(4, 4), rim=0.0006, flip=False):
    """Cloth laid on cloth. xy (R, C, 2) are pattern coordinates, `lift` metres above it (scalar or (R, C))."""
    R, C = xy.shape[:2]
    p, n = look(xy)
    lift = np.broadcast_to(np.asarray(lift, float), (R, C))
    pos = p + n * lift[..., None]
    # a smoother shape than the cloth beneath, as two more layers are stiffer
    for _ in range(3):
        pos[1:-1, 1:-1] = .5 * pos[1:-1, 1:-1] + .125 * (pos[:-2, 1:-1] + pos[2:, 1:-1] + pos[1:-1, :-2] + pos[1:-1, 2:])
    sink = np.maximum(lift * .85 - ((pos - p) * n).sum(-1), 0)
    pos += n * sink[..., None]
    du, dv = np.gradient(pos, axis=1), np.gradient(pos, axis=0)
    nn = unit(np.cross(dv, du))
    nn = nn * np.sign((nn * n).sum(-1, keepdims=True))
    f = np.concatenate([xy[:1], xy, xy[-1:]])
    f = np.concatenate([f[:, :1], f, f[:, -1:]], 1).copy()
    P = np.pad(pos, ((1, 1), (1, 1), (0, 0)), mode="edge")
    N = np.pad(nn, ((1, 1), (1, 1), (0, 0)), mode="edge")
    L = np.pad(lift, 1, mode="edge")
    G = np.pad(n, ((1, 1), (1, 1), (0, 0)), mode="edge")
    out = np.zeros_like(P)
    out[0], out[-1] = P[1] - P[2], P[-2] - P[-3]
    out[:, 0] += P[:, 1] - P[:, 2]
    out[:, -1] += P[:, -2] - P[:, -3]
    ring = np.ones(P.shape[:2], bool)
    ring[1:-1, 1:-1] = False
    o = unit(out[ring])
    P[ring] += o * rim - G[ring] * (L[ring] + .0004)[:, None]
    N[ring] = unit(o + .35 * N[ring])
    # the outermost cloth row leans over the edge
    inner = np.zeros_like(ring)
    inner[1:-1, 1:-1] = True
    inner[2:-2, 2:-2] = False
    N[inner] = unit(N[inner] + .45 * unit(out_dir(P))[inner])
    w = 0.0012
    f[0] += unit(xy[0] - xy[1])[np.r_[0, np.arange(C), C - 1]] * w
    f[-1] += unit(xy[-1] - xy[-2])[np.r_[0, np.arange(C), C - 1]] * w
    f[:, 0] += unit(xy[:, 0] - xy[:, 1])[np.r_[0, np.arange(R), R - 1]] * w
    f[:, -1] += unit(xy[:, -1] - xy[:, -2])[np.r_[0, np.arange(R), R - 1]] * w
    rows = np.unique(np.r_[0, np.arange(1, R + 1, keep[0]), R, R + 1])
    cols = np.unique(np.r_[0, np.arange(1, C + 1, keep[1]), C, C + 1])
    a = np.cross(P[2, 1] - P[1, 1], P[1, 2] - P[1, 1])
    return Sheet(name, kind, P, N, f, edges_of(f) - w, rows, cols, float(a @ N[1, 1]) < 0, piece, np.zeros(P.shape[:2]))


def out_dir(P):
    o = np.zeros_like(P)
    o[1] += P[1] - P[2]
    o[-2] += P[-2] - P[-3]
    o[:, 1] += P[:, 1] - P[:, 2]
    o[:, -2] += P[:, -2] - P[:, -3]
    return o


def outline_patch(xc, top, width, height, tip=0.0, slant=0.0, step=0.0035, taper=0.0):
    """Pattern grid of a pocket: `tip` metres of point at the bottom, `taper` narrower there."""
    C = 2 * int(round(width / step / 2)) + 1
    R = 2 * int(round(height / step / 2)) + 1
    u, v = np.meshgrid(np.linspace(-.5, .5, C), np.linspace(0, 1, R))
    h = height - tip * (abs(u) * 2)
    x = xc + u * (width - taper * v)
    return np.stack([x, top - v * h + slant * u], -1)


def layout(places, width):
    """Assigns atlas offsets. `places` [(sheets, x, y)] in metres from the atlas's top left; returns metres across."""
    for group, x, y in places:
        f = np.concatenate([s.flat.reshape(-1, 2) for s in group])
        for s in group:
            s.at = (x - f[:, 0].min(), y + f[:, 1].max())
    return width


def uv_of(s, width):
    return np.stack([(s.flat[..., 0] + s.at[0]) / width, (s.at[1] - s.flat[..., 1]) / width], -1)


def uncovered(s, faces):
    """Faces of the low grid that no patch hides. Patches hide what lies 7 mm inside their outline."""
    if not s.covered:
        return faces
    f = s.flat[np.ix_(s.rows, s.cols)].reshape(-1, 2)
    hid = np.zeros(len(f), bool)
    for ring in s.covered:
        c = ring.mean(0)
        d = ring - c
        l = np.linalg.norm(d, axis=1, keepdims=True)
        hid |= inside(f, c + d / l * np.maximum(l - .007, 0))
    return faces[~hid[faces].all(1)]


def inside(p, ring):
    a, b = ring, np.roll(ring, -1, 0)
    x, y = p[:, :1], p[:, 1:]
    span = (a[:, 1] > y) != (b[:, 1] > y)
    dy = np.where(b[:, 1] == a[:, 1], 1e-12, b[:, 1] - a[:, 1])
    return (span & (x < a[:, 0] + (y - a[:, 1]) / dy * (b[:, 0] - a[:, 0]))).sum(1) % 2 == 1


def ring_of(xy):
    return np.vstack([xy[0], xy[1:, -1], xy[-1, ::-1][1:], xy[::-1, 0][1:-1]])


def grid_faces(R, C, flip):
    i = np.arange(R * C).reshape(R, C)
    a, b, c, d = i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]
    q = np.stack([a, b, c, d], -1).reshape(-1, 4)
    return q[:, ::-1] if flip else q


def high(sheets, width, extra=None):
    """Corner data of every dense triangle: uv and [pos 3, nrm 3, flat 2, edge 4, inner 1, sheet id 1, + extra per sheet]."""
    U, V = [], []
    for k, s in enumerate(sheets):
        q = grid_faces(*s.pos.shape[:2], s.flip)
        t = np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
        a = [s.pos, s.nrm, s.flat, s.edge, s.inner[..., None], np.full(s.inner.shape + (1,), k)]
        if extra is not None:
            a.append(extra[k])
        U.append(uv_of(s, width).reshape(-1, 2)[t])
        V.append(np.concatenate(a, -1).reshape(-1, sum(x.shape[-1] for x in a))[t])
    return np.concatenate(U), np.concatenate(V)


def low(sheets, width):
    """The runtime mesh: v, n, uv per vertex, t, and which sheet each vertex came from."""
    V, N, U, T, S, off = [], [], [], [], [], 0
    for k, s in enumerate(sheets):
        g = np.ix_(s.rows, s.cols)
        R, C = len(s.rows), len(s.cols)
        p = s.pos[g]
        i = uncovered(s, grid_faces(R, C, s.flip))
        # split along the shorter diagonal
        P = p.reshape(-1, 3)
        d1 = np.linalg.norm(P[i[:, 0]] - P[i[:, 2]], axis=1)
        d2 = np.linalg.norm(P[i[:, 1]] - P[i[:, 3]], axis=1)
        a, b = i[d1 <= d2], i[d1 > d2]
        T.append(np.vstack([a[:, [0, 1, 2]], a[:, [0, 2, 3]], b[:, [0, 1, 3]], b[:, [1, 2, 3]]]) + off)
        V.append(P), N.append(s.nrm[g].reshape(-1, 3)), U.append(uv_of(s, width)[g].reshape(-1, 2))
        S.append(np.full(len(P), k))
        off += len(P)
    V, N, U, T, S = np.vstack(V), np.vstack(N), np.vstack(U), np.vstack(T), np.concatenate(S)
    # weld vertices that agree in place, uv and normal
    key = np.round(np.c_[V * 2e4, U * 2e4, N * 50]).astype(np.int64)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    T = inv.reshape(-1)[T]
    ar = np.linalg.norm(np.cross(V[first][T[:, 1]] - V[first][T[:, 0]], V[first][T[:, 2]] - V[first][T[:, 0]]), axis=1)
    return dict(v=V[first], n=N[first], uv=U[first], t=T[ar > 1e-10], sheet=S[first], grid=first)


def grid_points(sheets):
    """Places and normals of every grid point `low` starts from; index with its `grid` to pose a mesh again."""
    g = [np.ix_(s.rows, s.cols) for s in sheets]
    return np.vstack([s.pos[i].reshape(-1, 3) for s, i in zip(sheets, g)]), np.vstack([s.nrm[i].reshape(-1, 3) for s, i in zip(sheets, g)])


def occlusion(points, normals, meshes, reach=0.05, rays=40, seed=1):
    """Share of the hemisphere open within `reach`, cosine weighted, against every (v, t) in meshes."""
    import bpy  # noqa: F401, provides mathutils
    from mathutils.bvhtree import BVHTree
    V, T, off = [], [], 0
    for v, t in meshes:
        V.append(v), T.append(t + off)
        off += len(v)
    bvh = BVHTree.FromPolygons(np.vstack(V).tolist(), np.vstack(T).tolist())
    rng = np.random.default_rng(seed)
    u = (np.arange(rays) + .5) / rays
    ph = np.pi * (1 + 5**.5) * np.arange(rays)
    L = np.stack([np.sqrt(u) * np.cos(ph), np.sqrt(u) * np.sin(ph), np.sqrt(1 - u)], 1)
    h = np.where(abs(normals[:, :1]) < .8, [[1., 0, 0]], [[0, 1., 0]])
    a = unit(np.cross(normals, h))
    b = np.cross(normals, a)
    out = np.empty(len(points), np.float32)
    org = points + normals * .0012
    spin = rng.random(len(points)) * 6.28
    for i in range(len(points)):
        c, s = np.cos(spin[i]), np.sin(spin[i])
        l = L[:, :1] * c * a[i] + L[:, :1] * s * b[i] - L[:, 1:2] * s * a[i] + L[:, 1:2] * c * b[i] + L[:, 2:] * normals[i]
        o = org[i].tolist()
        acc = 0.0
        for d in l.tolist():
            _, m, _, hit = bvh.ray_cast(o, d, reach)
            # the coarse mesh cuts corners, so its own back close above a point is not cover
            if hit is None or (hit < .012 and m[0] * d[0] + m[1] * d[1] + m[2] * d[2] > 0):
                acc += 1.0
            else:
                acc += hit / reach * .85
        out[i] = acc / rays
    return out
