"""Numpy mesh building in contract axes. Every chunk carries positions, normals, uv0 in material units, a tint and a flat lightmap chart in metres."""
import math
import numpy as np

A = np.asarray


def norm(v): return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


PRINTED = {'timber', 'board', 'paint_tin'}      # textures with lettering on them


def unmirror(P, N, UV, T):
    a, b, c = T.T; u1, u2 = UV[b] - UV[a], UV[c] - UV[a]; s = (np.cross(P[b] - P[a], P[c] - P[a]) * N[a]).sum(1) * (u1[:, 0] * u2[:, 1] - u2[:, 0] * u1[:, 1])
    if s.sum() > 0: UV = UV.copy(); UV[:, 0] = UV[:, 0].min() + UV[:, 0].max() - UV[:, 0]
    return UV


class Bag:
    """Mesh chunks keyed by (cut group, look)."""

    def __init__(self): self.g = {}; self.chart = 0; self.solid = {}

    def add(self, cut, look, P, N, UV, T, LUV, chart, tint=1.0, weight=1.0):
        n = len(P); t = np.ones((n, 4), np.float32); t[:, :3] = tint
        if look in PRINTED: UV = unmirror(A(P), A(N), A(UV), A(T))
        self.g.setdefault((cut or 'none', look), []).append((A(P, np.float32), A(N, np.float32), A(UV, np.float32), A(T, np.int64), A(LUV, np.float32), np.broadcast_to(A(chart, np.int64) + self.chart, (n,)), t, np.full(n, weight, np.float32)))
        self.chart += int(np.max(chart)) + 1

    def merged(self):
        out = {}
        for k, cs in self.g.items():
            o = np.cumsum([0] + [len(c[0]) for c in cs]); m = [np.concatenate([c[i] for c in cs]) for i in (0, 1, 2, 4, 5, 6, 7)]
            T = np.concatenate([c[3] + a for c, a in zip(cs, o)]); P, N = m[0], norm(m[1]); bad = np.linalg.norm(N, axis=1) < .5
            if bad.any(): f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]); s = np.zeros_like(N); [np.add.at(s, T[:, i], f) for i in range(3)]; s = norm(s); N[bad] = np.where(np.linalg.norm(s[bad], axis=1, keepdims=True) < .5, [[0, 1, 0]], s[bad])
            out[k] = dict(P=P, N=N, UV=m[2], T=T, LUV=m[3], chart=m[4], C=m[5], W=m[6])
        return out


def _axis(h, b, seg, div):
    inner = np.linspace(-(h - b), h - b, max(1, div) + 1)
    if b <= 0: return inner
    e = np.linspace(0, b, seg + 1)[:-1]
    return np.concatenate([-h + e, inner, (h - e)[::-1]])


FACES = [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)]


def rbox(size, bevel=.002, seg=1, div=(1, 1, 1), skip=()):
    """Rounded box as six charts: yields (axis, sign, P, N, T, grid shape)."""
    h = A(size, float) / 2; b = min(bevel, h.min() * .45)
    for ax, sg in FACES:
        if (ax, sg) in skip: continue
        u, v = [i for i in range(3) if i != ax]; gu, gv = _axis(h[u], b, seg, div[u]), _axis(h[v], b, seg, div[v]); U, V = np.meshgrid(gu, gv, indexing='ij'); P = np.zeros((U.size, 3)); P[:, u], P[:, v], P[:, ax] = U.ravel(), V.ravel(), sg * h[ax]
        flat = np.eye(3)[ax] * sg; I = np.clip(P, -(h - b), h - b); N = norm(P - I) if b > 0 else np.broadcast_to(flat, P.shape); P = I + N * b; nu, nv = len(gu), len(gv); i = (np.arange(nu - 1)[:, None] * nv + np.arange(nv - 1)).ravel(); q = np.stack([i, i + nv, i + nv + 1, i + 1], 1)
        T = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]); a, b_, c = P[T[0]]
        if np.dot(np.cross(b_ - a, c - a), N[T[0]].sum(0)) < 0: T = T[:, ::-1]
        yield ax, sg, P, N, T, (nu, nv)


def tube(path, r, n=12, caps=True, r_end=None):
    """Swept circle. Returns P, N, UV (around, along in metres), T, LUV, chart."""
    p = A(path, float); m = len(p); t = norm(np.gradient(p, axis=0)); up = A([0, 1, 0]) if abs(t[0][1]) < .9 else A([1, 0, 0]); s = norm(np.cross(t[0], up)); S = []
    for k in range(m): s = norm(s - t[k] * np.dot(s, t[k])); S.append(s)
    S = A(S); B = np.cross(t, S); rr = np.linspace(r, r_end if r_end else r, m) if np.ndim(r) == 0 else A(r); a = np.linspace(0, 2 * math.pi, n + 1); L = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    N = (np.cos(a)[None, :, None] * S[:, None] + np.sin(a)[None, :, None] * B[:, None]); P = p[:, None] + N * rr[:, None, None]; UV = np.stack([np.broadcast_to(a / (2 * math.pi), (m, n + 1)) * 2 * math.pi * rr.mean(), np.broadcast_to(L[:, None], (m, n + 1))], -1)
    i = (np.arange(m - 1)[:, None] * (n + 1) + np.arange(n)).ravel(); T = np.concatenate([np.stack([i, i + n + 1, i + n + 2], 1), np.stack([i, i + n + 2, i + 1], 1)])
    a_, b_, c_ = P.reshape(-1, 3)[T[0]]
    if np.dot(np.cross(b_ - a_, c_ - a_), N.reshape(-1, 3)[T[0][0]]) < 0: T = T[:, ::-1]
    P, N, UV = P.reshape(-1, 3), N.reshape(-1, 3), UV.reshape(-1, 2); LUV, ch = UV.copy(), np.zeros(len(P), int)
    if caps:
        for k, sg in ((0, -1), (m - 1, 1)):
            o = len(P); d = np.concatenate([[[0, 0]], np.stack([np.cos(a[:-1]), np.sin(a[:-1])], 1) * rr[k]]); q = p[k] + d[:, :1] * S[k] + d[:, 1:] * B[k]; f = np.stack([np.zeros(n, int), 1 + np.arange(n), 1 + (np.arange(n) + 1) % n], 1)
            if np.dot(np.cross(q[f[0][1]] - q[0], q[f[0][2]] - q[0]), t[k] * sg) < 0: f = f[:, ::-1]
            P = np.concatenate([P, q]); N = np.concatenate([N, np.broadcast_to(t[k] * sg, q.shape)]); UV = np.concatenate([UV, d]); LUV = np.concatenate([LUV, d]); T = np.concatenate([T, f + o]); ch = np.concatenate([ch, np.full(len(q), ch.max() + 1)])
    return P, N, UV, T, LUV, ch


def lathe(profile, n=32, smooth_deg=40, inner=False):
    """Revolve (radius, height) points about Y. Corners sharper than smooth_deg split. Same tuple as tube.
    The side away from the axis and from the solid is the outside, in whichever order the points come; a lone disc faces up. With inner it is the other side: the bore of a roll, coffee in a mug."""
    pr = A(profile, float); vol = (((pr[1:, 0] + pr[:-1, 0]) / 2) ** 2 * np.diff(pr[:, 1])).sum()
    if (vol < 0 or abs(vol) < 1e-12 and pr[-1, 0] > pr[0, 0]) != inner: pr = pr[::-1]
    segs = [[0]]
    for i in range(1, len(pr) - 1):
        a, b = norm(pr[i] - pr[i - 1]), norm(pr[i + 1] - pr[i]); segs[-1].append(i)
        if np.degrees(np.arccos(np.clip(a @ b, -1, 1))) > smooth_deg: segs.append([i])
    segs[-1].append(len(pr) - 1); out = [[] for _ in range(6)]; o = 0; th = np.linspace(0, 2 * math.pi, n + 1)
    for c, s in enumerate(segs):
        q = pr[s]; d = norm(np.gradient(q, axis=0)); nr = np.stack([d[:, 1], -d[:, 0]], 1); m = len(q); rm = max(q[:, 0].mean(), 1e-4)
        P = np.stack([q[:, None, 0] * np.cos(th), np.broadcast_to(q[:, None, 1], (m, n + 1)), q[:, None, 0] * np.sin(th)], -1).reshape(-1, 3); N = np.stack([nr[:, None, 0] * np.cos(th), np.broadcast_to(nr[:, None, 1], (m, n + 1)), nr[:, None, 0] * np.sin(th)], -1).reshape(-1, 3)
        flat = abs(d[:, 1]).max() < .2; UV = P[:, [0, 2]] if flat else np.stack([np.broadcast_to(th / (2 * math.pi), (m, n + 1)) * 2 * math.pi * rm, np.broadcast_to(q[:, None, 1], (m, n + 1))], -1).reshape(-1, 2)
        i = (np.arange(m - 1)[:, None] * (n + 1) + np.arange(n)).ravel(); T = np.concatenate([np.stack([i, i + n + 1, i + n + 2], 1), np.stack([i, i + n + 2, i + 1], 1)]); g = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]); k = np.argmax(np.linalg.norm(g, axis=1)); keep = np.linalg.norm(g, axis=1) > 1e-14
        if g[k] @ N[T[k]].sum(0) < 0: T = T[:, ::-1]
        for l, v in zip(out, (P, N, UV, T[keep] + o, UV.copy(), np.full(len(P), c))): l.append(v)
        o += len(P)
    return tuple(np.concatenate(x) for x in out)


def grid_mesh(P):
    """Smooth surface from an (nu, nv, 3) array of points. Returns N, T."""
    du, dv = np.gradient(P, axis=0), np.gradient(P, axis=1); N = norm(np.cross(du, dv)).reshape(-1, 3); nu, nv = P.shape[:2]; i = (np.arange(nu - 1)[:, None] * nv + np.arange(nv - 1)).ravel(); q = np.stack([i, i + nv, i + nv + 1, i + 1], 1)
    return N, np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])


def contours(F, x0, y0, dx):
    """Marching squares on F(ix, iy) > 0. Returns closed loops with the inside on the left."""
    F = np.pad(F, 1, constant_values=-1e-3); seg = {}
    def cross(i, j, k, l): a, b = F[i, j], F[k, l]; t = a / (a - b); return (round(i + (k - i) * t, 6), round(j + (l - j) * t, 6))
    nx, ny = F.shape; act = np.argwhere((np.maximum.reduce([F[:-1, :-1], F[1:, :-1], F[1:, 1:], F[:-1, 1:]]) > 0) & (np.minimum.reduce([F[:-1, :-1], F[1:, :-1], F[1:, 1:], F[:-1, 1:]]) <= 0))
    for i, j in act:
        c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]; s = [F[p] > 0 for p in c]; ent, ex = [], []
        for k in range(4):
            a, b = c[k], c[(k + 1) % 4]
            if s[k] != s[(k + 1) % 4]: (ex if s[k] else ent).append(cross(*a, *b))
        if len(ent) == 2: ex = ex[::-1] if F[i:i + 2, j:j + 2].mean() > 0 else ex
        for a, b in zip(ex, ent): seg.setdefault(a, []).append(b)
    loops = []
    while seg:
        a = next(iter(seg)); lp = [a]
        while True:
            nx_ = seg.get(lp[-1])
            if not nx_: break
            b = nx_.pop()
            if not nx_: del seg[lp[-1]]
            if b == a: break
            lp.append(b)
        if len(lp) > 5: loops.append(np.array([(x0 + (p[0] - 1) * dx, y0 + (p[1] - 1) * dx) for p in lp]))
    return loops


def pack(sizes, W):
    """Skyline-free shelf packing of (w, h) pixel rects into width W, tallest first. Returns offsets and height used."""
    s = A(sizes); order = np.lexsort((-s[:, 0], -s[:, 1])); out = np.zeros_like(s); x = y = sh = 0
    for i in order:
        w, h = s[i]
        if x + w > W: x, y, sh = 0, y + sh, 0
        out[i] = (x, y); x += w; sh = max(sh, h)
    return out, y + sh
