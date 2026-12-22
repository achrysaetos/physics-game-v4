"""Turns an area's solids into the mesh that is drawn: only the faces that can be seen, walls in one piece, dirt where rain and tyres leave it.

A solid is drawn as what it is, a box or a hull, unless the area's own art claims it first and draws something finer in its place (`Mesh.claimed`).
"""
import math
import numpy as np
import shapely
from scipy.spatial import ConvexHull
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import delaunay_2d_cdt
import site_plan as SP
from meshlib import Bag, norm, rbox, tube

UP = np.array([0, 1.0, 0])
WHOLE = {'brick', 'plaster', 'concrete', 'tile'}      # surfaces that run on from one solid to the next


def faces(s):
    """(normal, corners in order) of every side of a solid."""
    if s['shape'] == 'box':
        M, h, c = SP.qmat(s['quat']), np.array(s['size']) / 2, np.array(s['pos']); out = []
        for a in range(3):
            u, v = [i for i in range(3) if i != a]
            for g in (-1, 1):
                q = np.zeros((4, 3)); q[:, a] = g * h[a]; q[:, u] = np.array([-1, 1, 1, -1]) * h[u]; q[:, v] = np.array([-1, -1, 1, 1]) * h[v]; n = np.eye(3)[a] * g
                if np.cross(q[1] - q[0], q[2] - q[0]) @ n < 0: q = q[::-1]
                out.append((M @ n, q @ M.T + c))
        return out
    P = np.array(s['points']) + s['pos']; H = ConvexHull(P); g = {}
    for e, t in zip(H.equations, H.simplices): g.setdefault(tuple(np.round(e, 4)), set()).update(t.tolist())
    out = []
    for e, ids in g.items():
        n = np.array(e[:3]); n /= np.linalg.norm(n); q = P[sorted(ids)]; c = q.mean(0); a = norm(q[0] - c); b = np.cross(n, a); out.append((n, q[np.argsort(np.arctan2((q - c) @ b, (q - c) @ a))]))
    return out


class Convex:
    def __init__(self, s):
        self.s, self.id, self.cut = s, s['id'], s['cut']; self.faces = faces(s); V = np.concatenate([q for _, q in self.faces]); self.lo, self.hi = V.min(0), V.max(0)
        self.edges = np.concatenate([np.stack([q, np.roll(q, -1, 0)], 1) for _, q in self.faces]); self.V = V

    def slice(self, n, d, o, t, b):
        """Where the plane n.p = d goes through the body, as a polygon in the plane's own coordinates."""
        a, e = self.edges[:, 0], self.edges[:, 1]; x, y = a @ n - d, e @ n - d; m = (x > 0) != (y > 0)
        if m.sum() < 3: return None
        k = (x[m] / (x[m] - y[m]))[:, None]; p = a[m] + (e[m] - a[m]) * k - o; return shapely.convex_hull(shapely.multipoints(np.stack([p @ t, p @ b], 1)))


def basis(n):
    """Along and down a wall; east and south on the ground."""
    if abs(n[1]) > .7: t = norm(np.array([1.0, 0, 0]) - n * n[0]); b = np.cross(t, n); return t, b * np.sign(b[2] or 1)
    t = norm(np.cross(UP, n)); return t, norm(np.cross(t, n)) * -np.sign(np.cross(t, n)[1] or 1)


def parts(g): return [p for p in (shapely.get_parts(g) if g is not None else []) if p.geom_type == 'Polygon' and p.area > 2e-5]


class Mesh:
    def __init__(self, R, looks, dirt=None, turn=None, fine=1.2, weigh=None, stained=lambda look: (.03, .09), upright=(), fixed=()):
        """`dirt(P, N, look)` tints every point, `turn(solid, n)` may give another (t, b) for the picture on a face and where it starts, `weigh(P, N)` its share of the light map."""
        self.R, self.L, self.dirt, self.turn, self.fine, self.weigh, self.stained = R, looks, dirt or (lambda P, N, l: np.ones((len(P), 3))), turn or (lambda s, n: None), fine, weigh or (lambda P, N: 1.0), stained; self.upright, self.fixed = upright, fixed
        self.bag = Bag(); self.C = [Convex(s) for s in R.solids]; self.by = {c.id: c for c in self.C}; self.claimed = set(); self.lo = np.array([c.lo for c in self.C]); self.hi = np.array([c.hi for c in self.C])
        self.planes = {}; V, T, n = [], [], 0
        for c in self.C:
            for _, q in c.faces: V += [Vector(p) for p in q]; T.append(tuple(range(n, n + len(q)))); n += len(q)
        self.tree = BVHTree.FromPolygons(V, T, all_triangles=False)

    def claim(self, *ids): self.claimed.update(ids); return [self.by[i].s for i in ids]
    def like(self, end): r = [c.s for c in self.C if c.id.endswith(end) and c.id not in self.claimed]; self.claimed.update(s['id'] for s in r); return r

    # ---- what can be seen
    def bare(self, c, n, q):
        """The part of a side that no other solid stands against."""
        t, b = basis(n); o = q[0]; p = shapely.make_valid(shapely.polygons(np.stack([(q - o) @ t, (q - o) @ b], 1))); lo, hi = q.min(0) - .004, q.max(0) + .004; d = q[0] @ n + .0016
        for k in np.flatnonzero((self.lo <= hi).all(1) & (self.hi >= lo).all(1)):
            e = self.C[k]
            if e is c or e.cut not in (None, c.cut): continue
            h = e.slice(n, d, o, t, b)
            if h is not None and h.area > 1e-6: p = shapely.MultiPolygon(parts(shapely.difference(p, h, grid_size=1e-5)))
            if p.is_empty: break
        return parts(p), o, t, b

    def seen(self, ps, o, t, b, n, rays=20, least=.012):
        """Whether open air is in sight of a piece of surface: rays that leave it without meeting anything."""
        rs = np.random.default_rng(len(self.claimed)); hit = k = 0; g = shapely.union_all(ps); x0, y0, x1, y1 = g.bounds; q = rs.uniform((x0, y0), (x1, y1), (400, 2)); q = q[shapely.contains_xy(g, *q.T)][:9]
        if len(q) < 3: q = np.array([p.representative_point().coords[0] for p in ps])
        for x, y in q:
            p = Vector(o + t * x + b * y + n * .003)
            for d in norm(rs.normal(size=(rays, 3))):
                if d @ n < 0: d = -d
                k += 1; hit += self.tree.ray_cast(p, Vector(d + n * .02), 200)[0] is None
            if hit > least * k * 2 and hit >= 2: return True
        return hit >= least * k

    # ---- drawing
    def add(self, cut, look, P, N, UV, T, LUV, chart=0, tint=1.0, weight=None):
        if len(T) == 0: return
        P, N = np.asarray(P, float), np.asarray(N, float); self.bag.add(cut, look, P, N, UV, T, LUV, chart, self.dirt(P, N, look) * tint, self.weigh(P, N) if weight is None else weight)

    def uv(self, look, P, t, b, off=(0, 0)): rep = self.L[look]['rep']; return np.stack([(P @ t + off[0]) / rep[0], (P @ b + off[1]) / rep[1]], 1)

    def flat(self, cut, look, poly, o, n, t, b, uvt=None, tint=1.0, off=(0, 0), fine=None):
        """One flat piece with holes, with extra points where its dirt changes, so that the tint can follow."""
        poly = shapely.simplify(shapely.set_precision(poly, 1e-5), 2e-4); step = fine or self.fine
        if poly.is_empty: return
        if poly.geom_type != 'Polygon': [self.flat(cut, look, p, o, n, t, b, uvt, tint, off, fine) for p in parts(poly)]; return
        rings = [np.array(r.coords)[:-1] for r in (poly.exterior, *poly.interiors)]; at = lambda q: o + q[:, :1] * t + q[:, 1:] * b; val = lambda q: self.dirt(at(q), np.broadcast_to(n, (len(q), 3)), look) @ [.3, .5, .2]
        x0, y0, x1, y1 = poly.bounds; big = max(x1 - x0, y1 - y0); inner = np.zeros((0, 2)); line = rings
        if big > .5 and self.stained(look) and step < 5:
            tol, least = self.stained(look)      # cells split in four while a straight blend between their corners would be wrong by more than two in a hundred
            nx, ny = max(1, math.ceil((x1 - x0) / step)), max(1, math.ceil((y1 - y0) / step)); gx, gy = np.meshgrid(x0 + (np.arange(nx) + .5) * (x1 - x0) / nx, y0 + (np.arange(ny) + .5) * (y1 - y0) / ny); cells = np.stack([gx.ravel(), gy.ravel()], 1); hw = np.array([(x1 - x0) / nx, (y1 - y0) / ny]) / 2; pts = []
            for lvl in range(6):
                cor = np.stack([cells + hw * s for s in ((-1, -1), (1, -1), (1, 1), (-1, 1))], 1); pts.append(cor.reshape(-1, 2)); near = shapely.intersects(poly, shapely.box(*(cells - hw).T, *(cells + hw).T)); cells, cor = cells[near], cor[near]
                if min(hw) < least or not len(cells): break
                f = val(cor.reshape(-1, 2)).reshape(-1, 4); m = val(cells); e = [val(cells + hw * s) for s in ((-1, 0), (1, 0), (0, -1), (0, 1))]
                err = np.max([abs(m - f.mean(1)), abs(e[0] - (f[:, 0] + f[:, 3]) / 2), abs(e[1] - (f[:, 1] + f[:, 2]) / 2), abs(e[2] - (f[:, 0] + f[:, 1]) / 2), abs(e[3] - (f[:, 2] + f[:, 3]) / 2)], 0)
                cells = cells[err > tol]
                if not len(cells): break
                cells = np.concatenate([cells + hw * s / 2 for s in ((-1, -1), (1, -1), (1, 1), (-1, 1))]); hw = hw / 2
            p = np.unique(np.round(np.concatenate(pts), 4), axis=0); inner = p[shapely.contains_properly(shapely.buffer(poly, -.03), shapely.points(p))]; line = self.split(rings, val, step, tol, least)
        V = np.concatenate([*line, inner]); E, k = [], 0
        for r in line: E += [(k + i, k + (i + 1) % len(r)) for i in range(len(r))]; k += len(r)
        v, _, f, *_ = delaunay_2d_cdt([Vector(p) for p in V], E, [], 1, 1e-6); q = np.array([tuple(p) for p in v]); T = np.array(f, int); T = T[shapely.contains_xy(poly, *q[T].mean(1).T)]
        if not len(T): return
        P = at(q); a = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]); T = T[np.linalg.norm(a, axis=1) > 1e-8]
        if np.cross(P[T[0, 1]] - P[T[0, 0]], P[T[0, 2]] - P[T[0, 0]]) @ n < 0: T = T[:, ::-1]
        used, inv = np.unique(T, return_inverse=True); P, q, T = P[used], q[used], inv.reshape(-1, 3); ut, ub = uvt or (t, b); self.add(cut, look, P, np.broadcast_to(n, P.shape), self.uv(look, P, ut, ub, off), T, q, 0, tint)

    def split(self, rings, val, step, tol, least):
        """Points along the edges wherever the dirt bends."""
        E = [(k, i, a, c - a) for k, r in enumerate(rings) for i, (a, c) in enumerate(zip(r, np.roll(r, -1, 0)))]; todo = np.array([(e, j / n, (j + 1) / n) for e, (_, _, _, d) in enumerate(E) for n in (max(1, math.ceil(math.hypot(*d) / step)),) for j in range(n)]); A, D = np.array([e[2] for e in E]), np.array([e[3] for e in E]); L = np.linalg.norm(D, axis=1); done = []
        while len(todo):
            e, s0, s1 = todo[:, 0].astype(int), todo[:, 1], todo[:, 2]; at = lambda s: A[e] + D[e] * s[:, None]; n = len(e); f = val(np.concatenate([at(s0), at((s0 + s1) / 2), at(s1)])); bad = (abs(f[n:2 * n] - (f[:n] + f[2 * n:]) / 2) > tol) & ((s1 - s0) * L[e] > 2 * least); done.append(todo[~bad]); q = todo[bad]; m = (q[:, 1] + q[:, 2]) / 2; todo = np.concatenate([np.stack([q[:, 0], q[:, 1], m], 1), np.stack([q[:, 0], m, q[:, 2]], 1)])
        q = np.concatenate(done); q = q[np.lexsort((q[:, 1], q[:, 0]))]; e = q[:, 0].astype(int); P = A[e] + D[e] * q[:, 1:2]; ring = np.array([k for k, *_ in E])[e]; return [P[ring == k] for k in range(len(rings))]

    def round_(self, s, look, r, n, tint=1.0, caps=True):
        """An upright or leaning pipe as a smooth cylinder."""
        p0, p1, _ = s['tube']; P, N, UV, T, LUV, ch = tube([p0, p1], r, n, caps); self.add(s['cut'], look, P, N, UV[:, ::-1] / np.array(self.L[look]['rep']), T, LUV, ch, tint)

    def soft(self, s, look, bevel, tint=1.0, seed=0):
        """A box with its edges broken, for joinery one can stand next to. Sides that are hidden are left out."""
        c = self.by[s['id']]; hide = set()
        for k, (n, q) in enumerate(c.faces):
            left = self.bare(c, n, q); whole = np.linalg.norm(np.cross(q[1] - q[0], q[2] - q[1]))
            if sum(p.area for p in left[0]) < .04 * whole or not self.seen(*left, n): hide.add((k // 2, 1 if k % 2 else -1))
        M = SP.qmat(s['quat']); g = int(np.argmax(s['size'])); rs = np.random.default_rng(seed); rep = self.L[look]['rep']; h = np.array(s['size']) / 2
        for ax, sg, P, N, T, _ in rbox(s['size'], bevel, 1, (1, 1, 1), hide):
            o = [i for i in range(3) if i != ax]; gg = g if ax != g else o[0]; w = [i for i in o if i != gg][0]; off = rs.uniform(0, 3, 2); gg, w = (w, gg) if look in self.upright else (gg, w); self.add(s['cut'], look, P @ M.T + s['pos'], N @ M.T, np.stack([(P[:, gg] + off[0]) / rep[0], (P[:, w] + off[1]) / rep[1]], 1), T, P[:, o], 0, tint)

    def queue(self, s, tint=1.0, keep=lambda n: True, look=None, sure=False):
        """The visible sides of a solid, put aside until `flush` joins those that lie in one plane."""
        c = self.by[s['id']]; self.claimed.add(c.id); look = look or s['look']; whole = s['mat'] in WHOLE or look in self.fixed
        for n, q in c.faces:
            if not keep(n): continue
            ps, o, t, b = self.bare(c, n, q)
            if not ps or not (sure or self.seen(ps, o, t, b, n)): continue
            uvt = self.turn(s, n); off = (0, 0) if whole else np.random.default_rng(len(self.claimed)).uniform(0, 3, 2)
            if uvt and len(uvt) == 3: *uvt, off = uvt
            if not whole and uvt is None and s['shape'] == 'box': g = SP.qmat(s['quat'])[:, int(np.argmax(s['size']))]; uvt = (g, np.cross(g, n)) if abs(g @ n) < .5 else None
            key = (s['cut'], look, *np.round(n, 3), round(float(q[0] @ n), 3), *(np.round(uvt[0], 3) if uvt else ()), *(() if whole else (c.id,)))
            if look in self.upright and uvt: uvt = (uvt[1], uvt[0])
            for p in ps: self.planes.setdefault(key, []).append((shapely.transform(p, lambda z, d=np.array([o @ t, o @ b]): z + d), n * (q[0] @ n), n, t, b, uvt, tint, off))

    def rest(self, tint=lambda s: 1.0, soft=lambda s: 0, plain=lambda s: False):
        """Everything nobody has claimed. `soft(s)` gives a bevel, `plain(s)` says a solid is never seen."""
        for c in self.C:
            s = c.s
            if c.id in self.claimed or plain(s): continue
            if 'tube' in s: self.round_(s, s['look'], s['tube'][2], 14, tint(s))
            elif soft(s): self.soft(s, s['look'], soft(s), tint(s), len(self.claimed) + 1)
            else: self.queue(s, tint(s))

    def flush(self):
        for (cut, look, *_), ps in self.planes.items():
            _, o, n, t, b, uvt, tn, off = ps[0]; one = shapely.union_all([shapely.buffer(p[0], 2e-4, join_style='mitre') for p in ps], grid_size=1e-5); one = shapely.buffer(one, -2e-4, join_style='mitre')
            for p in parts(one): self.flat(cut, look, p, o, n, t, b, uvt, tn, off)
        self.planes = {}; return self.bag
