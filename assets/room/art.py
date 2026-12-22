"""Final geometry of everything fixed. build_room() returns a meshlib.Bag."""
import math, os
import bpy  # puts mathutils on the path
import numpy as np
from scipy.interpolate import CubicSpline
from mathutils.geometry import tessellate_polygon
import layout as LY
from layout import XE, XW, ZN, ZS, PL, BR, TOP, WX0, SHEET, H, _wob
from looks import LOOKS
from meshlib import *

BUILD = '/tmp/room/build'
V = lambda *a: np.array(a, float)
PINE, OLDPINE, PLANED = (1, 1, 1), (.50, .42, .36), (1.10, 1.08, 1.04)
rng = np.random.default_rng(77)


def plane_uv(name, P): o, u, v, W, Hh = LY.PLANES[name]; D = P - V(*o); return np.stack([D @ V(*u) / W, D @ V(*v) / Hh], 1)


def flat_uv(P, ax, rep, off=(0, 0)):
    """Box projection with v running down the wall."""
    a, b = {0: (P[:, 2], -P[:, 1]), 1: (P[:, 0], P[:, 2]), 2: (P[:, 0], -P[:, 1])}[ax]; return np.stack([(a + off[0]) / rep[0], (b + off[1]) / rep[1]], 1)


def timber_uv(Pl, h, ax, g, rs):
    """One face of a board into the timber atlas. Pl is local to the board, h its half size, g the grain axis."""
    o = [i for i in range(3) if i != ax]
    if ax == g:
        a, b = (o if h[o[0]] >= h[o[1]] else o[::-1]); c, r = rs.integers(0, 24), rs.integers(0, 2); ka, kb = min(1, .048 / h[a]), min(1, .024 / h[b])
        return np.stack([(c * .1 + .05 + Pl[:, a] * ka) / 2.4, (1.1 + r * .05 + .025 + Pl[:, b] * kb) / 1.2], 1)
    w = [i for i in o if i != g][0]; r = rs.integers(0, 11); f = rs.choice([-1, 1]); return np.stack([(rs.uniform(0, 2.4) + rs.choice([-1, 1]) * Pl[:, g]) / 2.4, (r * .1 + .05 + f * Pl[:, w] * min(1, .0485 / h[w])) / 1.2], 1)


class Art:
    def __init__(self, layout): self.b = Bag(); self.R = layout; self.S = {s['id']: s for s in layout.solids}; self.done = set()

    def take(self, *ids): self.done.update(ids); return [self.S[i] for i in ids]
    def like(self, pre): r = [s for i, s in self.S.items() if i.startswith(pre) and i not in self.done]; self.done.update(s['id'] for s in r); return r

    def box(self, cut, look, size, pos, q=None, bevel=.002, seg=1, div=(1, 1, 1), skip=(), faces=None, tint=1.0, grain=None, seed=None, weight=1.0, warp=None, fine=None):
        """A rounded box. faces maps (axis, sign) to another look, to (look, tint), or None to leave the face out. fine=(axis, k) gives the light k times the texels along that axis: for thin pieces with daylight on one side and the room on the other."""
        M = np.eye(3) if q is None else LY.qmat(q); pos = V(*pos); h = np.array(size, float) / 2; rs = np.random.default_rng(int(abs(pos @ V(7919, 104729, 1299709)) * 100) % 2**32 if seed is None else seed); faces = faces or {}
        g = int(np.argmax(h)) if grain is None else grain; t = np.array(tint, float) * np.ones(3)
        for ax, sg, P, N, T, shp in rbox(size, bevel, seg, div, skip):
            lk = faces.get((ax, sg), look)
            if lk is None: continue
            lk, tn = lk if isinstance(lk, tuple) else (lk, t)
            if warp is not None: P = P + warp(P)
            m = LOOKS[lk]; W = P @ M.T + pos; o = [i for i in range(3) if i != ax]
            if m['plane']: uv = plane_uv(m['plane'], W)
            elif lk == 'timber': uv = timber_uv(P, h, ax, g, rs)
            elif lk in ('primed', 'cream_painted', 'frame_painted', 'deck_boards', 'plywood', 'ply_edge', 'aluminium', 'railing'):
                gg = g if ax != g else o[0]; w = [i for i in o if i != gg][0]
                if lk == 'ply_edge': w = int(np.argmin(h)) if int(np.argmin(h)) != ax else w; gg = [i for i in o if i != w][0]
                uv = np.stack([(P[:, gg] + rs.uniform(0, 2)) / m['rep'][0], (P[:, w] + (rs.uniform(0, 2) if lk != 'ply_edge' else h[w] + rs.integers(0, 6) * .012)) / m['rep'][1]], 1)
            else: uv = flat_uv(W if q is None else P, ax, m['rep'], rs.uniform(0, 3, 2) if q is not None or lk in ('plaster_edge', 'gypsum', 'galvanised', 'plastic', 'metal_plain', 'mineral_wool') else (0, 0))
            luv = P[:, o] * [fine[1] if fine and i == fine[0] else 1 for i in o]
            self.b.add(cut, lk, W, N @ M.T, uv, T, luv if weight else W[:, [0, 2]], 0, V(*tn), weight)

    def solid(self, s, look, **kw): self.done.add(s['id']); self.box(s['cut'], look, s['size'], s['pos'], None if np.allclose(s['quat'], LY.Q0) else s['quat'], **kw)

    def wood(self, s, tint=PINE, jitter=.09, bevel=.0028, look='timber', **kw):
        r = np.random.default_rng(abs(hash_(s['id']))); t = np.array(tint) * (1 + r.normal(0, jitter)) * (1 + np.array([.0, .3, 1.0]) * r.normal(0, .05)); g = int(np.argmax(np.abs(s['grain']))) if 'grain' in s and s['shape'] == 'box' and np.allclose(s['quat'], LY.Q0) else None
        self.solid(s, look, tint=np.clip(t, .2, 1.3), bevel=bevel, grain=g, seed=abs(hash_(s['id'])), **kw)

    def sweep(self, cut, look, path, r, n=12, tint=1.0, caps=True, weight=1.0, **kw):
        P, N, UV, T, LUV, ch = tube(path, r, n, caps, **kw); m = LOOKS[look]; self.b.add(cut, look, P, N, UV[:, ::-1] / A(m['rep']), T, LUV if weight else P[:, [0, 2]], ch, tint, weight)

    def turn(self, cut, look, profile, pos, q=None, n=32, tint=1.0, weight=1.0, **kw):
        P, N, UV, T, LUV, ch = lathe(profile, n, **kw); M = np.eye(3) if q is None else LY.qmat(q); self.b.add(cut, look, P @ M.T + V(*pos), N @ M.T, UV * [1, -1] / A(LOOKS[look]['rep']), T, LUV, ch, tint, weight)

    def screw_head(self, cut, pos, nrm, r=.0042, tint=(.42, .42, .43)):
        self.turn(cut, 'metal_plain', [(r, -.001), (r, .0002), (r * .6, .0011), (0, .0012)], pos, LY.align_y(nrm), n=10, tint=tint, weight=.4)


def hash_(s):
    h = 2166136261
    for c in s.encode(): h = ((h ^ c) * 16777619) & 0xffffffff
    return h


# ------------------------------------------------------------------ surfaces with relief

def floor(a):
    s, = a.take('floor_slab'); x0, x1, z0, z1 = -6.018, 6.018, -3.768, 3.768
    xs, zs = np.linspace(x0, x1, 13), np.linspace(z0, z1, 9); X, Z = np.meshgrid(xs, zs, indexing='ij'); P = np.stack([X, 0 * X, Z], -1); N, T = grid_mesh(P[:, ::-1]); p = P[:, ::-1].reshape(-1, 3)
    a.b.add(None, 'floor', p, np.broadcast_to(V(0, 1, 0), p.shape), plane_uv('floor', p), T, p[:, [0, 2]], 0, 1.0, 1.35)
    # the strip under the walls carries their section, so a hidden wall still leaves its footprint
    bx0, bx1, bz0, bz1 = WX0, 6.233, -3.983, 3.983
    for lo, hi in (((bx0, bz0), (bx1, z0)), ((bx0, z1), (bx1, bz1)), ((bx0, z0), (x0, z1)), ((x1, z0), (bx1, z1))):
        a.box(None, 'core_brick', (hi[0] - lo[0], .004, hi[1] - lo[1]), ((lo[0] + hi[0]) / 2, -.0022, (lo[1] + hi[1]) / 2), bevel=0, skip=[(1, -1), (0, 1), (0, -1), (2, 1), (2, -1)], weight=.5)
    a.box(None, 'core_concrete', (bx1 - bx0, .146, bz1 - bz0), ((bx0 + bx1) / 2, -.0775, 0), bevel=.003, skip=[(1, 1), (1, -1)], weight=.4)


def margin_grid(dx, x0, x1, y0, y1):
    xs, ys = np.arange(x0, x1 + dx / 2, dx), np.arange(y0, y1 + dx / 2, dx); return xs, ys, LY.north_plaster(xs[:, None], ys[None])


def north(a):
    a.take('north_brick', 'north_render'); zf = ZN - PL
    # brick, displaced by the height the painter derived from the scan
    hb = np.load(f'{BUILD}/brick_h.npy').astype(float); o, u, v, W, Hh = LY.PLANES['brick_n']; dx = .016
    xs, ys, F = margin_grid(.04, XW, XE, 0, H + .02)
    X, Y = np.meshgrid(np.arange(-5.0, 3.2, dx), np.arange(0, 3.44, dx), indexing='ij'); px = np.clip(((X - o[0]) / W * hb.shape[1]).astype(int), 0, hb.shape[1] - 1); py = np.clip(((o[1] - Y) / Hh * hb.shape[0]).astype(int), 0, hb.shape[0] - 1)
    d = np.clip(hb[py, px], -.011, .004); P = np.stack([X, Y, zf + d], -1); N, T = grid_mesh(P); fx = np.clip((X - XW) / .04, 0, F.shape[0] - 1.001); fy = np.clip(Y / .04, 0, F.shape[1] - 1.001); i, j = fx.astype(int), fy.astype(int); fx, fy = fx - i, fy - j
    M = (F[i, j] * (1 - fx) + F[i + 1, j] * fx) * (1 - fy) + (F[i, j + 1] * (1 - fx) + F[i + 1, j + 1] * fx) * fy; ren = (X > LY.RENDER[0] + .03) & (X < LY.RENDER[1] - .03) & (Y < LY.RENDER[3] - .03); hide = ((M > .03) | ren).ravel(); T = T[~hide[T].all(1)]; T = T[~(P.reshape(-1, 3)[T][:, :, 1].min(1) > 3.42)]
    use = np.unique(T); re = np.full(hide.size, -1); re[use] = np.arange(len(use)); p = P.reshape(-1, 3)[use]; a.b.add('north', 'brick_n', p, N[use], plane_uv('brick_n', p), re[T], p[:, [0, 1]], 0, 1.0, 1.15)
    a.box('north', 'ext_brick', (12.563, TOP, .02), ((WX0 + 6.233) / 2, TOP / 2, -3.973), skip=[(2, 1), (0, 1), (0, -1), (1, 1), (1, -1)], bevel=0, weight=.3)
    a.box('north', 'core_brick', (12.563, .01, BR), ((WX0 + 6.233) / 2, TOP - .005, zf - BR / 2), skip=[(2, 1), (2, -1), (1, -1), (0, 1), (0, -1)], bevel=0, weight=.5)

    # old plaster: exact outline, then a crumbling edge falling back to the brick
    for s in a.like('north_plaster_'): pass
    xs, ys, F = margin_grid(.0125, XW, XE, 0, 3.2125); ren = np.minimum.reduce([xs[:, None] - LY.RENDER[0] + 0 * ys, LY.RENDER[1] - xs[:, None] + 0 * ys, LY.RENDER[3] - ys[None] + 0 * xs[:, None]]); F = np.minimum(F, -ren)
    F = F + .006 * np.random.default_rng(4).standard_normal(F.shape) * (np.abs(F) < .05); loops = contours(F, XW, 0, .0125); area = lambda l: .5 * np.sum(l[:, 0] * np.roll(l[:, 1], -1) - np.roll(l[:, 0], -1) * l[:, 1])
    def crumble(l):
        """Twice the corners, each moved a little, so that a break reads as grit and not as cut paper."""
        n2 = np.roll(l, -1, 0) - l; k = (np.linalg.norm(n2, axis=1) < .03) & (np.minimum.reduce([l[:, 0] - XW, XE - l[:, 0], l[:, 1], 3.2125 - l[:, 1], np.abs(l[:, 0] - LY.RENDER[0]), np.abs(l[:, 0] - LY.RENDER[1]), np.abs(l[:, 1] - LY.RENDER[3])]) > .02); q = norm(np.c_[-n2[:, 1], n2[:, 0]]); soft = (np.roll(l, 1, 0) + 2 * l + np.roll(l, -1, 0)) / 4
        a_ = np.where(k[:, None], soft + jr.normal(0, .0011, l.shape), l); return np.stack([a_, l + n2 / 2 + q * jr.normal(0, .0019, len(l))[:, None] * k[:, None]], 1).reshape(-1, 2)
    jr = np.random.default_rng(18); loops = [crumble(l) for l in loops if abs(area(l)) > .0012]; loops = [np.clip(l, (XW, 0), (XE, 3.2125)) for l in loops]; outer = [l for l in loops if area(l) > 0]; holes = [l for l in loops if area(l) < 0]
    if sum(area(l) for l in outer) < 0 or not outer: raise SystemExit('contour orientation')
    def inside(p, l): x, y = l[:, 0], l[:, 1]; x2, y2 = np.roll(x, -1), np.roll(y, -1); c = (y > p[1]) != (y2 > p[1]); return np.sum(c & (p[0] < (x2 - x) * (p[1] - y) / np.where(y2 == y, 1e-9, y2 - y) + x)) % 2 == 1
    r = np.random.default_rng(8)
    for l in outer:
        hs = [h_ for h_ in holes if inside(h_[0], l)]; rings = [l] + hs; allp = np.concatenate(rings); tri = np.array(tessellate_polygon([[(*q, 0) for q in g] for g in rings])); P = np.stack([allp[:, 0], allp[:, 1], np.full(len(allp), ZN)], 1); e0, e1 = P[tri[:, 1]] - P[tri[:, 0]], P[tri[:, 2]] - P[tri[:, 0]]; fl = np.cross(e0, e1)[:, 2] < 0; tri[fl] = tri[fl][:, ::-1]
        a.b.add('north', 'plaster_n', P, np.broadcast_to(V(0, 0, 1), P.shape), plane_uv('plaster_n', P), tri, P[:, :2], 0, 1.0, 1.0)
        for g in rings:
            if len(g) < 6: continue
            t = norm(np.roll(g, -1, 0) - np.roll(g, 1, 0)); nr = np.stack([t[:, 1], -t[:, 0]], 1); m = len(g); on = (np.abs(g[:, 0] - XW) < 1e-6) | (np.abs(g[:, 0] - XE) < 1e-6) | (g[:, 1] < 1e-6) | (g[:, 1] > 3.212); straight = (np.abs(g[:, 0] - LY.RENDER[0]) < .02) | (np.abs(g[:, 0] - LY.RENDER[1]) < .02) | (np.abs(g[:, 1] - LY.RENDER[3]) < .02)
            nz = lambda k: np.convolve(np.pad(r.standard_normal(m), k, mode='wrap'), np.ones(2 * k + 1) / (2 * k + 1), 'valid') * math.sqrt(2 * k + 1); rough = np.where(on | straight, 0, 1.0); ring = [np.c_[g, np.full(m, ZN)]]
            lip = np.clip(nz(9) - .3, 0, 1.6)      # here and there the brown coat stands out from under the skim
            for dep, out, k, more in ((.0016, .0010, 1, 0), (.0036, .0022, 1, .55), (.0125, .0080, 3, .9), (.0185, .0130, 5, 1)): w = np.clip(out + .0026 * nz(k) + .017 * more * lip, 0, .045) * rough; ring.append(np.c_[g + nr * w[:, None], ZN - dep - .0012 * np.clip(nz(1), -1, 1) * rough * (dep < .018)])
            P = np.stack([np.concatenate([q, q[:1]]) for q in ring], 0); coat = np.repeat(A([(1.22, 1.21, 1.18), (1.16, 1.12, 1.05), (.80, .70, .58), (.74, .64, .52), (.70, .60, .48)]), m + 1, 0) * (1 + .10 * r.standard_normal((5 * (m + 1), 1))); N, T = grid_mesh(P); p = P.reshape(-1, 3); s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(P[0], axis=0), axis=1))]); luv = np.stack([np.tile(s, 5), np.repeat(np.arange(5) * .006, m + 1)], 1)
            if N[:, 2].sum() < 0: N, T = -N, T[:, ::-1]
            # long outlines become several charts so they pack
            q = np.floor(s / .45).astype(int); cs = q[T % (m + 1)].min(1)
            for c in np.unique(cs):
                tt = T[cs == c]; us = np.unique(tt); re = np.full(len(p), -1); re[us] = np.arange(len(us)); a.b.add('north', 'plaster_edge', p[us], N[us], luv[us] / .5, re[tt], luv[us] - luv[us].min(0), 0, coat[us], .8)

    x0, x1, y0, y1 = LY.RENDER; a.box('north', 'render', (x1 - x0, y1 - y0, PL), ((x0 + x1) / 2, (y0 + y1) / 2, ZN - PL / 2), bevel=.003, skip=[(2, -1), (1, -1)], faces={(0, 1): 'plaster_edge', (0, -1): 'plaster_edge', (1, 1): 'plaster_edge'})
    tiling(a)


def tiling(a):
    tiles, rh = LY.tile_rows(); r = np.random.default_rng(12); ends = {}
    for (row, x0, x1), s in zip(tiles, a.like('tile_0') + a.like('tile_1') + a.like('tile_2')):
        ends[row] = max(ends.get(row, 0), x1); w, hh, t = s['size']; tilt = r.normal(0, .0021, 2); cx, cy, cz = s['pos'] + V(r.normal(0, .00025), r.normal(0, .00025), r.normal(0, .00022)); cu, cv = r.integers(0, 4), r.integers(0, 4)
        flip = r.choice([-1, 1]); full = w > .19; tint = np.clip(1 + r.normal(0, .09), .7, 1.3) * V(1 + r.normal(0, .06), 1, 1 + r.normal(0, .05))
        for ax, sg, P, N, T, shp in rbox((w, hh, t), .0016, 2, (1, 1, 1), skip=[(2, -1)]):
            P = P.copy(); P[:, 2] += P[:, 0] * tilt[0] + P[:, 1] * tilt[1]; lk = 'tile' if ax == 2 or full else 'tile_body'; uv = np.stack([(cu * .2 + .1 + flip * P[:, 0] * (.0995 / .099)) / .8, (cv * .1 + .05 - P[:, 1] * (.0495 / .049)) / .4], 1) if lk == 'tile' else P[:, [2, 1]] / .25
            a.b.add('north', lk, P + (cx, cy, cz), N, uv, T, P[:, [i for i in range(3) if i != ax]], 0, tint if lk == 'tile' else 1.0, .9)
    a.like('adhesive_'); s, = a.take('tile_trim'); a.solid(s, 'aluminium', bevel=.0006)
    grid = 13; lim = 1.95
    for row, e in ends.items():     # grouted part, then bare joints with adhesive behind and spacers still in
        y0, y1 = .006 + row * rh, .006 + (row + 1) * rh; g1 = min(e, lim + .10 * math.sin(row * 1.7)) if row < grid else .5
        if g1 > .55: a.box('north', 'grout', (g1 - .5, rh + .0004, .0102), ((g1 + .5) / 2, (y0 + y1) / 2, ZN + .0051), bevel=0, skip=[(2, -1), (1, 1), (1, -1), (0, -1)], weight=.7)
        if e > g1 + .02: a.box('north', 'adhesive', (e - g1, rh, .0042), ((g1 + e) / 2, (y0 + y1) / 2, ZN + .0021), bevel=0, skip=[(2, -1), (1, -1)], weight=.5)
    for row, x0, x1 in tiles:
        if x1 > lim + .12 or row >= grid:
            a.box('north', 'plastic', (.0019, .012, .008), (x1, .006 + (row + 1) * rh - .006, ZN + .0118), bevel=.0003, tint=(.80, .80, .78), weight=.2); a.box('north', 'plastic', (.014, .0019, .008), (x1, .006 + (row + 1) * rh, ZN + .0118), bevel=.0003, tint=(.80, .80, .78), weight=.2)
    # combed adhesive past the last tile of each row
    dy, dx = .0026, .012; X, Y = np.meshgrid(np.arange(.56, 2.80, dx), np.arange(.004, 1.93, dy), indexing='ij'); row = np.clip(((Y - .006) / rh).astype(int), 0, 18); E = np.array([ends[k] for k in range(19)])[row]; rag = .32 + .05 * np.array([_wob(k * .9, 21) for k in range(19)])[row] + .02 * np.sin(Y * 60 + 3 * np.sin(Y * 23)); m = np.clip((E + rag - X) / .02, 0, 1) * np.clip((X - E + .03) / .012, 0, 1) * np.clip((2.40 + .02 * np.sin(Y * 37) - X) / .02, 0, 1)
    lane = (Y + .05 * np.sin(X * 2.1 + 1) + .02 * np.sin(X * 7)) / .235; k = np.floor(lane).astype(int); f = lane - k; q = np.random.default_rng(15).uniform(-1, 1, (40, 4))[k]      # one sweep of a notched trowel after another, each an arc from its own elbow
    cx, rad = 1.65 + .5 * q[..., 0], .75 + .22 * q[..., 1]; c = np.hypot(X - cx, Y - (k + .5) * .235 + np.where(k % 2, 1, -1) * rad); ph = (c / .0105 + .12 * np.sin(X * 23 + 5 * q[..., 2])) % 1; ridge = np.clip(1.15 - np.abs(ph - .5) * 3.2, 0, 1) ** .7; lap = np.exp(-(np.minimum(f, 1 - f) * .235 / .006) ** 2)
    lump = 1 + .18 * np.sin(X * 57 + Y * 31) * np.sin(X * 23 - Y * 71); press = np.clip(.95 + .5 * np.sin(X * 5.1 + 3 * q[..., 3]), .35, 1); z = np.where(m > 0, .0006 + (.0010 + .0050 * np.maximum(ridge * press, .8 * lap) * lump) * m, -.004)
    P = np.stack([X, Y, ZN + z], -1); N, T = grid_mesh(P); keep = (m.ravel() > 0)[T].any(1); T = T[keep]; us = np.unique(T); re = np.full(m.size, -1); re[us] = np.arange(len(us)); p = P.reshape(-1, 3)[us]; a.b.add('north', 'adhesive', p, N[us], p[:, [0, 1]] * [1, -1], re[T], p[:, [0, 1]], 0, 1.0, 1.0)


def column(a):
    s, = a.take('column'); c, h, ch = V(-1.2, -.9), .2, .018; n = 26; ys = np.linspace(0, H, 150); r = np.random.default_rng(5); pts = []; per = []
    e = np.r_[0, np.linspace(ch * .5, 2 * h - ch * .5, n), 2 * h]
    for f, (nx, nz, tx, tz) in enumerate(((0, 1, 1, 0), (1, 0, 0, -1), (0, -1, -1, 0), (-1, 0, 0, 1))):
        for t in e[:-1]:
            q = t - h; k = max(0, abs(q) - (h - ch)); off = h - k * .5; pts.append((c[0] + nx * off + tx * q * (1 - (.5 * k / h if k else 0)), c[1] + nz * off + tz * q * (1 - (.5 * k / h if k else 0)))); per.append(f * .4 + t)
    pts.append(pts[0]); per.append(1.6); B = np.array(pts); per = np.array(per); X, Y = np.meshgrid(per, ys, indexing='ij'); P = np.stack([np.broadcast_to(B[:, None, 0], X.shape), Y, np.broadcast_to(B[:, None, 1], X.shape)], -1).copy()
    lx = np.abs((X % .4) - .2); rnd = np.random.default_rng(9); g = rnd.standard_normal((90, 220))
    gx, gy = X / 1.6 * 80, Y / .035; i, j = gx.astype(int) % 88, gy.astype(int) % 218; fx, fy = gx % 1, gy % 1; nz = (g[i, j] * (1 - fx) + g[i + 1, j] * fx) * (1 - fy) + (g[i, j + 1] * (1 - fx) + g[i + 1, j + 1] * fx) * fy; nz[-1] = nz[0]
    chip = np.clip(nz - .75 + .6 * np.exp(-((Y - .45) / .4) ** 2) - (.2 - lx) / .02, 0, 1.2) * .011; d = np.stack([P[..., 0] - c[0], 0 * Y, P[..., 2] - c[1]], -1); P -= norm(d) * chip[..., None]
    N, T = grid_mesh(P)
    N = N.reshape(P.shape); N[0] = N[-1] = norm(N[0] + N[-1]); N = N.reshape(-1, 3); p = P.reshape(-1, 3)
    if (N * (p - V(c[0], 0, c[1]))).sum() < 0: N, T = -N, T[:, ::-1]
    uv = np.stack([X.ravel() / 1.6, (H - Y.ravel()) / H], 1); a.b.add(None, 'column', p, N, uv, T, np.stack([X.ravel(), Y.ravel()], 1), 0, 1.0, 1.0); a.box(None, 'core_concrete', (.37, .002, .37), (c[0], H - .001, c[1]), tint=(.80, .70, .58), bevel=0, skip=[(1, -1), (0, 1), (0, -1), (2, 1), (2, -1)], weight=.4)
    for dx in (-.145, .145):
        for dz in (-.145, .145): a.turn(None, 'metal_plain', [(0, .0004), (.0100, .0004), (.0104, 0)], (c[0] + dx, H - .0002, c[1] + dz), n=14, tint=(.30, .20, .14), weight=.05)


# ------------------------------------------------------------------ masonry and storefront

def masonry(a):
    zs1 = ZS + PL + BR; xe1 = XE + PL + BR
    a.take('south_brick'); a.box('south', 'ext_brick', (12.563, TOP, BR), ((WX0 + xe1) / 2, TOP / 2, ZS + PL + BR / 2), bevel=0, faces={(1, 1): 'core_brick', (1, -1): None}, weight=.35)
    yv = (H + .0128 + TOP) / 2; hv = TOP - H - .0128      # brick in the ceiling void, seen when the ceiling is lifted off
    a.box('south', 'ext_brick', (12.562, hv, .002), ((WX0 + xe1) / 2, yv, ZS + PL - .0008), bevel=0, skip=[f for f in FACES if f != (2, -1)], weight=.4); a.box('east', 'ext_brick', (.002, hv, 7.52), (XE + PL - .0008, yv, 0), bevel=0, skip=[f for f in FACES if f != (0, -1)], weight=.4); a.box('north', 'ext_brick', (12.562, hv, .002), ((WX0 + xe1) / 2, yv, ZN - PL + .0008), bevel=0, skip=[f for f in FACES if f != (2, 1)], weight=.4)
    pl = a.like('south_plaster_')
    for i, s in enumerate(pl): a.solid(s, 'plaster_s', bevel=.0012, faces={(0, 1): 'plaster_edge', (0, -1): 'plaster_edge', (1, 1): 'plaster_edge', (2, 1): None, (1, -1): None})
    for s in a.like('east_brick_'): a.solid(s, 'ext_brick', bevel=0, faces={(1, 1): 'core_brick', (1, -1): None if s['pos'][1] - s['size'][1] / 2 < .1 else 'plaster_edge', (2, 1): 'plaster_edge', (2, -1): 'plaster_edge'}, weight=.35)
    for s in a.like('east_plaster_'): a.solid(s, 'plaster_e', bevel=.0015, faces={(0, 1): None, (1, 1): 'plaster_edge', (1, -1): None if s['pos'][1] - s['size'][1] / 2 < .1 else 'plaster_edge', (2, 1): 'plaster_edge', (2, -1): 'plaster_edge'})
    painted = ('plaster_edge', (1.10, 1.13, 1.13))      # the reveals have the wall's paint on them
    for s in a.like('west_pier_plaster_') + a.like('west_head_plaster') + a.like('west_stall_plaster_'): a.solid(s, 'plaster_w', bevel=.004, faces={(0, -1): None, (1, 1): 'plaster_edge', (1, -1): painted if s['id'] == 'west_head_plaster' else None, (2, 1): painted, (2, -1): painted}, tint=1.0)
    for s in a.like('west_pier_'): a.solid(s, 'ext_brick', bevel=.003, faces={(0, 1): None, (1, 1): None, (1, -1): None, (2, 1): painted, (2, -1): painted}, weight=.5, tint=1.0, fine=(0, 2))
    for s in a.like('west_stall_'): a.solid(s, 'ext_brick', bevel=.003, faces={(0, 1): None, (1, -1): None, (2, 1): None, (2, -1): None}, weight=.4)
    a.solid(*a.take('west_parapet'), look='ext_brick', bevel=.002, faces={(1, 1): 'core_brick', (1, -1): None}, weight=.4); a.solid(*a.take('west_lintel'), look='concrete_cast', bevel=.006, weight=.4)
    for s in a.like('west_sill_') + a.take('west_door_step'): a.solid(s, 'concrete_cast', bevel=.006, seg=2, weight=.6, fine=(0, 4 if 'step' in s['id'] else 1))
    for s in a.like('west_board_'): a.solid(s, 'cream_painted', bevel=.006, seg=2, grain=2)
    for s in a.like('west_frame_'): a.wood(s, look='cream_painted', bevel=.004, jitter=.03, faces={(0, -1): 'frame_painted'}, fine=(0, 3))
    for s in a.like('west_door_') + a.like('west_leaf_stile') + a.like('west_leaf_top') + a.like('west_leaf_mid') + a.like('west_leaf_bottom') + a.like('west_leaf_panel'): a.wood(s, look='cream_painted' if 'leaf' not in s['id'] else 'frame_painted', bevel=.0035 if 'leaf' not in s['id'] else .0014, jitter=.03, faces={(0, -1): 'frame_painted'}, fine=(0, 4))
    # stops outside the leaf and a brush along its foot keep the draught out, and the daylight
    for size, pos in (((.014, 2.05, .016), (-6.1345, 1.045, -.792)), ((.014, 2.05, .016), (-6.1345, 1.045, .092)), ((.014, .016, .868), (-6.1345, 2.062, -.35))): a.box('west', 'frame_painted', size, pos, bevel=.002, weight=.5, fine=(0, 4))
    a.box('west', 'aluminium', (.0045, .024, .884), (-6.0787, .052, -.35), bevel=.0012, grain=2, weight=.6); a.box('west', 'plastic', (.0042, .021, .880), (-6.0787, .0305, -.35), bevel=0, tint=(.035, .034, .032), weight=.6)
    for z in (-.74, -.35, .04): a.screw_head('west', (-6.0764, .053, z), (1, 0, 0), .0030)
    # glazing beads either side of every pane, putty outside
    for p in a.R.panes:
        if p.get('look') != 'shop_glass': continue
        w, hh, t = p['size']; x, y, z = p['pos']; inn = 'frame_painted' if p['id'] == 'pane_door' else 'cream_painted'
        for sx, lk in ((1, inn), (-1, 'frame_painted')):
            for dy, dz, sy, sz in ((0, -w / 2 + .006, hh - .024, .012), (0, w / 2 - .006, hh - .024, .012), (-hh / 2 + .006, 0, .012, w), (hh / 2 - .006, 0, .012, w)): a.box('west', lk, (.012, sy, sz), (x + sx * (.003 + .0062), y + dy, z + dz), bevel=.0045, seg=1, weight=.6)
    # door furniture
    s, = a.take('west_leaf_handle'); br = (.62, .44, .20); z = s['pos'][2]
    a.box('west', 'metal_plain', (.004, .30, .05), (-6.079, 1.10, z), bevel=.0015, tint=br); a.sweep('west', 'metal_plain', [(-6.079, 1.19, z), (-6.045, 1.19, z), (-6.036, 1.17, z), (-6.034, 1.10, z), (-6.036, 1.03, z), (-6.045, 1.01, z), (-6.079, 1.01, z)], .0085, tint=br, n=12)
    a.turn('west', 'metal_plain', [(0, .006), (.009, .006), (.012, .003), (.012, 0)], (-6.0775, 1.225, z), LY.align_y((1, 0, 0)), n=20, tint=br)
    k0 = LY.align_y((1, 0, 0)); a.turn('west', 'metal_plain', [(0, .004), (.0165, .004), (.0185, .002), (.0185, 0)], (-6.0808, 1.34, z), k0, n=24, tint=br); a.box('west', 'plastic', (.0004, .009, .0018), (-6.0766, 1.34, z), bevel=0, tint=(.02, .02, .02), weight=.1)
    a.box('west', 'metal_plain', (.0024, .058, .026), (-6.0796, .885, z), bevel=.0009, tint=V(*br) * .9); a.turn('west', 'plastic', [(0, 0), (.0033, 0)], (-6.0783, .891, z), k0, n=12, tint=(.02, .02, .02), weight=.1); a.box('west', 'plastic', (.0002, .013, .0030), (-6.0784, .884, z), bevel=0, tint=(.02, .02, .02), weight=.1)
    # letter plate: a frame, a flap hung in it that never quite closes, two screws
    a.box('west', 'metal_plain', (.0022, .076, .300), (-6.0800, .80, -.35), bevel=.0009, tint=br)
    a.box('west', 'metal_plain', (.0024, .046, .236), (-6.0768, .7985, -.35), q=LY.quat((0, 0, 1), 3.2), bevel=.0010, tint=V(*br) * .92); a.sweep('west', 'metal_plain', [(-6.0782, .8235, -.472), (-6.0782, .8235, -.228)], .0033, n=10, tint=br)
    for z1 in (-.488, -.212): a.turn('west', 'metal_plain', [(0, .0019), (.0024, .0017), (.0043, .0004), (.0043, 0)], (-6.0789, .80, z1), LY.align_y((1, 0, 0)), n=14, tint=V(*br) * .8)
    for y in (.30, 1.05, 1.86): a.sweep('west', 'metal_plain', [(-6.0745, y - .05, -.7985), (-6.0745, y + .05, -.7985)], .0062, tint=(.35, .31, .22), n=12)
    # a turned-off neon frame bracket and a strip of tape left on the glass bar
    for z0, z1, y in ((.9, 1.05, 2.345), (2.5, 2.62, 2.345)): a.box('west', 'plastic', (.0004, .024, z1 - z0), (-6.0747, y, (z0 + z1) / 2), bevel=0, tint=(.66, .52, .28), weight=.4)


# ------------------------------------------------------------------ ceiling

def ceiling(a):
    zb = -.9
    for s in a.like('beam_'): a.solid(s, 'beam', bevel=.0015, grain=0, weight=.7)
    for sx in (-1, 1):      # root fillets so the section does not read as three boxes
        for yy, sg in ((3.2078, 1), (3.3954, -1)): a.sweep('ceiling', 'beam', [(XW, yy + sg * .004, zb + sx * .0065), (XE, yy + sg * .004, zb + sx * .0065)], .0055, n=8, weight=.2, caps=False)
    for s in a.like('ledger_') + a.like('joist_'): a.wood(s, OLDPINE, .12, .004, weight=.55)
    a.solid(*a.take('ceiling_subfloor'), look='plywood', bevel=0, weight=.03)
    for s in a.like('deck_'): r = np.random.default_rng(hash_(s['id'])); a.solid(s, 'deck_boards', bevel=.0015, grain=0, seed=hash_(s['id']), tint=np.clip(1 + r.normal(0, .14), .6, 1.4), faces={(2, 1): None, (2, -1): None}, weight=.4)
    for s in a.like('ceiling_sheet_'): a.solid(s, 'board', bevel=.0008, faces={(0, 1): 'gypsum', (0, -1): 'gypsum', (2, 1): 'gypsum', (2, -1): 'gypsum'}, weight=.6)
    r = np.random.default_rng(3)
    # lighting cable clipped along the joists, looped to dead ends; a pendant left on its flex
    for x0, z0, z1 in ((-3.6225, -3.6, -1.1), (-1.6225, -.7, 3.5), (.7775, -.7, 2.9), (3.9775, -.7, 3.4)):
        n = 28; zz = np.linspace(z0, z1, n); a.sweep('ceiling', 'plastic', [(x0 - .026, 3.30 + .006 * math.sin(k * 2.1) + r.normal(0, .001), z) for k, z in enumerate(zz)], .0042, n=8, tint=(.68, .68, .66), weight=.2)
        for z in zz[2::4]: a.box('ceiling', 'plastic', (.008, .012, .008), (x0 - .027, 3.30 + .002, z), bevel=.001, tint=(.75, .75, .73), weight=.1)
    for x, z, ln in ((-3.6, .9, .62), (.4, 1.9, .30), (3.6, .6, .22)):
        k = np.linspace(0, 1, 12); a.sweep('ceiling', 'plastic', [(x + .02 * math.sin(t * 5) * (1 - t), 3.22 - ln * t, z + .012 * math.sin(t * 7)) for t in k], .0032, n=8, tint=(.66, .66, .64), weight=.3); y = 3.22 - ln
        a.turn('ceiling', 'plastic', [(.004, .012), (.012, .008), (.019, -.012), (.0195, -.045), (.017, -.047), (.0165, -.030)], (x, y, z), n=20, tint=(.72, .71, .67), weight=.6)
        if x < 0: a.turn('ceiling', 'plastic', [(.013, 0), (.0132, -.02), (.018, -.032), (.0285, -.055), (.030, -.066), (.026, -.083), (.014, -.093), (0, -.0955)], (x, y - .040, z), n=24, tint=(.88, .87, .83), weight=.6, smooth_deg=60)


# ------------------------------------------------------------------ stud partition

def lumps(p):
    """Smooth random numbers of about unit size, one lattice step per unit of p."""
    G = np.random.default_rng(77).standard_normal((37, 41, 43)); i = np.floor(p).astype(int); f = p - i; f = f * f * (3 - 2 * f); o = 0
    for d in np.ndindex(2, 2, 2): j = i + d; o = o + np.prod(np.where(d, f, 1 - f), 1) * G[j[:, 0] % 37, j[:, 1] % 41, j[:, 2] % 43]
    return o


def partition(a):
    x, t = 1.6, .0475
    for s in a.like('part_stud') + a.like('part_sole') + a.like('part_head') + a.like('part_jack') + a.like('part_cripple') + a.like('part_nog'):
        n = max(1, int(np.max(s['size']) / .35)); dv = [1, 1, 1]; dv[int(np.argmax(s['size']))] = n; a.wood(s, div=tuple(dv))
    for s in a.like('part_lining'): a.wood(s, PLANED, .03, .0012)
    for s in a.like('part_sheet_'):
        w = s['id'].startswith('part_sheet_w'); f = {(1, 1): 'gypsum', (1, -1): 'gypsum', (2, 1): 'gypsum', (2, -1): 'gypsum'}; a.solid(s, 'drywall_w' if w else 'drywall_e', bevel=.0009, faces={**f, (0, 1 if w else -1): 'board'}, div=(1, 2, 2))
    r = np.random.default_rng(6)
    for s in a.like('part_wool_'):
        ph = r.uniform(0, 6, 4); wob = lambda P: np.stack([.006 * np.sin(P[:, 1] * 17 + ph[0]) * np.sin(P[:, 2] * 23 + ph[1]) + .0025 * np.sin(P[:, 1] * 37 + P[:, 2] * 29), .004 * np.sin(P[:, 2] * 31 + ph[2]), .003 * np.sin(P[:, 1] * 27 + ph[3])], 1) * [1, 1, 1]
        c0 = s['pos']; tuft = lambda P: norm(P * (4, .05, .3) + 1e-6) * (.0026 * lumps((P + c0) / .034))[:, None]
        a.solid(s, 'mineral_wool', bevel=.014, seg=2, div=(5, 96, 32), warp=lambda P: wob(P) + tuft(P), weight=.7)
    # galvanised back box with knockouts, cable down the bay through drilled noggins, dead cores
    for s in a.like('part_backbox_'): a.solid(s, 'galvanised', bevel=.0008, weight=.5)
    bx0, by, bz, bh = 1.5525, 1.26, 1.23, .0375; knock = [(.0002, -.0002), (.0002, .0004), (.0086, .0004), (.0092, .0002), (.0098, .0006), (.0106, .0006), (.0112, 0)]
    for p, n in (((bx0 + .024, by, bz - bh), (0, 0, -1)), ((bx0 + .024, by, bz + bh), (0, 0, 1)), ((bx0 + .047, by, bz - .017), (1, 0, 0)), ((bx0 + .047, by, bz + .017), (1, 0, 0)), ((bx0 + .0457, by, bz - .017), (-1, 0, 0)), ((bx0 + .0457, by, bz + .017), (-1, 0, 0))): a.turn('partition', 'galvanised', knock, p, LY.align_y(n), n=18, weight=.2); a.turn('partition', 'plastic', [(.0089, .00074), (.0105, .00074)], p, LY.align_y(n), n=18, weight=0.0, tint=(.05, .05, .052))
    for sz in (-1, 1):      # lugs that take the plate's screws, and the grommets the cables come through
        a.box('partition', 'galvanised', (.0012, .011, .012), (bx0 + .0035, by, bz + sz * (bh - .0072)), bevel=.0003, weight=.2, tint=.95); a.turn('partition', 'plastic', [(0, .0002), (.0019, .0002), (.0019, -.0002)], (bx0 + .0029, by, bz + sz * (bh - .0092)), LY.align_y((-1, 0, 0)), n=10, tint=(.03, .03, .032), weight=.05)
        a.screw_head('partition', (bx0 + .0455, by - .020, bz + sz * .012), (-1, 0, 0), .0042, (.55, .5, .35))
    grom = [(.0046, .0030), (.0070, .0030), (.0088, .0022), (.0104, .0012), (.0104, 0)]; a.turn('partition', 'plastic', grom, (1.5875, by + .0376, 1.2265), n=18, tint=(.045, .045, .048), weight=.2); a.turn('partition', 'plastic', grom, (bx0 + .030, by, bz + bh), LY.align_y((0, 0, 1)), n=18, tint=(.045, .045, .048), weight=.2)
    k = np.linspace(0, 1, 26); path = [(x - .012 + .010 * math.sin(q * 9), 3.17 - q * (3.17 - 1.31), 1.16 + .02 * math.sin(q * 6 + 1) + .05 * q) for q in k] + [(x - .0118, 1.308, 1.2255), (x - .0130, 1.290, 1.2268), (x - .032, 1.264, 1.232), (x - .075, 1.250, 1.236), (x - .088, 1.238, 1.240)]
    a.sweep('partition', 'plastic', path, .0046, n=10, tint=(.66, .66, .64), weight=.3); e = V(*path[-1])
    for j, c in enumerate(((.24, .11, .06), (.03, .08, .30), (.33, .36, .05))): a.sweep('partition', 'plastic', [e, e + V(-.012, -.004 + .004 * j, .006 * (j - 1)), e + V(-.030, -.014 + .008 * j, .013 * (j - 1)), e + V(-.043, -.030 + .013 * j, .016 * (j - 1))], .0016, n=8, tint=c, weight=.1)
    path = [(x + .020 - .022 * q ** 8, 3.17 - q * 1.86, 1.30 + .012 * math.sin(q * 11) * (1 - q ** 4)) for q in k] + [(x - .008, 1.286, 1.2985), (x - .0145, 1.271, 1.291), (x - .0172, 1.262, 1.279), (x - .0175, 1.260, 1.262), (x - .024, 1.257, 1.250), (x - .046, 1.250, 1.243), (x - .070, 1.236, 1.246)]; a.sweep('partition', 'plastic', path, .0046, n=10, tint=(.66, .66, .64), weight=.3)
    path = [(x + .010, 2.75 + .01 * math.sin(q * 8), 1.045 + q * .74) for q in np.linspace(0, 1, 14)]; a.sweep('partition', 'plastic', path, .0046, n=10, tint=(.12, .12, .125), weight=.3)
    for z in (1.0225, 1.4225, 1.8225, 2.2225):          # skew nails at the plates, dark heads
        for y in (.075, 3.13):
            for sz in (-1, 1): a.screw_head('partition', (x + .02 * sz, y, z + sz * .0229), (0, 0, sz), .0032, (.25, .24, .23))
    for y in np.arange(.10, 2.4, .30): a.screw_head('partition', (1.5398, y + r.normal(0, .01), 1.4290), (-1, 0, 0), .0038, (.10, .10, .105))
    for z in (1.0225, 1.4225, 1.8225, 2.2225): a.box('partition', 'galvanised', (.045, .0015, .038), (x, .0458, z + .043), bevel=.0004, weight=.2)


def glass(a):
    for s in a.like('glass_channel'): a.solid(s, 'aluminium', bevel=.0008, grain=2 if '_f_' in s['id'] else 1, weight=.6)
    x = -3.0
    for z in (1.735, 2.4, 3.1): a.box(None, 'plastic', (.0165, .004, .10), (x, .0425, z + .05), bevel=.001, tint=(.05, .05, .052), weight=.2)
    a.box(None, 'plastic', (.0162, .008, 1.98), (x, .0375, 2.735), bevel=.002, tint=(.05, .05, .052), weight=.3); a.box(None, 'plastic', (.0162, 2.36, .006), (x, 1.23, 3.7105), bevel=.002, tint=(.05, .05, .052), weight=.3)


# ------------------------------------------------------------------ landing, stair, railing, fire door

def prism_board(a, s, tint, g):
    """Closed stringer: a convex outline in x, y with eased edges and grain along the slope."""
    P = s['points'] + s['pos']; z0, z1 = P[:, 2].min(), P[:, 2].max(); q = P[np.isclose(P[:, 2], z0)][:, :2]; c = q.mean(0); q = q[np.argsort(np.arctan2(*(q - c).T[::-1]))]; b = .003; n = len(q); e = norm(np.roll(q, -1, 0) - q); inn = np.stack([-e[:, 1], e[:, 0]], 1); o = []
    for i in range(n): o.append(q[i] + b * np.linalg.solve(np.stack([inn[i - 1], inn[i]]), [1, 1]))
    o = np.array(o); d = norm(V(*g)[:2]); prp = V(-d[1], d[0]); rs = np.random.default_rng(hash_(s['id'])); uvf = lambda p, off, r: np.stack([((p @ d) + off) / 2.4, (r * .1 + .05 + ((p @ prp) - (q @ prp).mean()) * .0485 / (np.ptp(q @ prp) / 2)) / 1.2], 1)
    for sg, z in ((1, z1), (-1, z0)):
        P3 = np.c_[o, np.full(n, z)]; f = np.array([(0, i, i + 1) for i in range(1, n - 1)]); f = f if sg > 0 else f[:, ::-1]; a.b.add(None, 'timber', P3, np.broadcast_to(V(0, 0, sg), P3.shape), uvf(o, rs.uniform(0, 2), rs.integers(0, 11)), f, o, 0, tint)
    for i in range(n):
        j = (i + 1) % n; nr = V(-inn[i][0], -inn[i][1], 0); pr = []; nn = []
        for (pa, pb, z, m) in ((o[i], o[j], z1, V(0, 0, 1)), (q[i], q[j], z1 - b, nr), (q[i], q[j], z0 + b, nr), (o[i], o[j], z0, V(0, 0, -1))): pr += [(*pa, z), (*pb, z)]; nn += [m, m]
        pr, nn = np.array(pr), np.array(nn); f = np.array([(2 * k + u, 2 * k + v_, 2 * k + w_) for k in range(3) for u, v_, w_ in ((0, 2, 3), (0, 3, 1))]); l = np.linalg.norm(q[j] - q[i]); luv = np.stack([np.tile([0, l], 4), np.repeat([0, b, .045 - b, .045], 2)], 1)
        if np.cross(pr[f[2]][1] - pr[f[2]][0], pr[f[2]][2] - pr[f[2]][0]) @ nr < 0: f = f[:, ::-1]
        r_ = rs.integers(0, 11); a.b.add(None, 'timber', pr, nn, np.stack([(luv[:, 0] + rs.uniform(0, 2)) / 2.4, (r_ * .1 + .03 + luv[:, 1]) / 1.2], 1), f, luv, 0, tint)


def landing(a):
    g = a.S['stair_stringer_0']['grain']
    for s in a.like('stair_stringer_'): prism_board(a, s, V(*PLANED) * .97, g)
    for s in a.like('stair_tread_'): a.wood(s, PLANED, .05, .006, seg=2)
    for s in a.like('stair_riser_'): a.solid(s, 'plywood', bevel=.001, grain=2, faces={(1, 1): 'ply_edge', (1, -1): 'ply_edge'})
    for s in a.like('landing_deck_') + a.take('landing_nosing'): a.solid(s, 'plywood', bevel=.0015, grain=0, tint=.88, faces={(0, 1): 'ply_edge', (0, -1): 'ply_edge', (2, 1): 'ply_edge', (2, -1): 'ply_edge'}, weight=1.1)
    b, = a.take('landing_brace'); prism_board(a, b, V(*PINE) * .93, b['grain'])
    for s in a.like('landing_'): a.wood(s, bevel=.003)
    r = np.random.default_rng(14); top = 1.02
    for x in (3.85, 4.42, 4.94, 5.04, 5.5, 5.94):
        for z in np.arange(-3.6, -2.2, .28): a.screw_head(None, (x + r.normal(0, .004), top + .0001, z + r.normal(0, .01)), (0, 1, 0), .0045, (.55, .47, .25))
    for x0 in (3.812 + .0475, 5.955 - .0475, 4.859 + .0475):      # nail plates hold the rim down on its posts, two screws the brace at either end
        a.box(None, 'galvanised', (.062, .150, .0015), (x0, .853, -2.1492), LY.quat('z', r.normal(0, 1.2)), bevel=.0004, weight=.5)
        for y in (-.060, -.036, .036, .060):
            for x in (-.020, 0, .020): a.screw_head(None, (x0 + x + r.normal(0, .0008), .853 + y, -2.1484), (0, 0, 1), .0040, (.24, .23, .22))
    for x, y in ((3.935, .135), (3.962, .205), (4.800, .805), (4.745, .825)): a.screw_head(None, (x, y, -2.15), (0, 0, 1), .0048, (.55, .47, .25))
    # railing with welds, base plates bolted down
    for s in a.like('rail_post_') + a.like('rail_top') + a.like('rail_mid') + a.like('rail_low'): p0, p1, rr = s['tube']; k = np.linspace(0, 1, max(2, int(np.linalg.norm(V(*p1) - V(*p0)) / .25)))[:, None]; a.sweep(None, 'railing', V(*p0) * (1 - k) + V(*p1) * k, rr, n=20 if rr > .02 else 14, tint=1 + r.normal(0, .03), caps='post' not in s['id'])
    posts = {s['id'][-1]: s['tube'] for s in a.R.solids if s['id'].startswith('rail_post_')}
    for p0, p1, rr in posts.values():
        a.turn(None, 'railing', [(0, .021), (.008, .0195), (.015, .015), (.0195, .008), (.0212, 0)], p1, n=20, weight=.4); a.turn(None, 'railing', [(rr + .006, 0), (rr + .0045, .003), (rr, .0065)], V(*p0), n=20, weight=.3)
    for s in a.R.solids:
        if s['id'].startswith(('rail_top', 'rail_mid', 'rail_low')):
            p0, p1, rr = s['tube']; d = norm(V(*p1) - V(*p0)); hub = .0212 if rr > .02 else .0200
            for p, o in ((V(*p0), d), (V(*p1), -d)):
                if rr > .02: a.turn(None, 'railing', [(rr * math.sin(t), rr * math.cos(t)) for t in np.linspace(0, math.pi, 13)], p, n=20, weight=.4)
                a.turn(None, 'railing', [(rr + .0034, 0), (rr + .0030, .0022), (rr + .0014, .0040), (rr, .0046)], p + o * hub, LY.align_y(o), n=16, weight=.2)
    for s in a.like('rail_plate_'):
        a.solid(s, 'railing', bevel=.0015); x, y, z = s['pos']
        for sx in (-1, 1):
            for sz in (-1, 1): a.turn(None, 'metal_plain', [(0, .0085), (.0045, .0085), (.0062, .007), (.0065, .0015), (.0095, .0012), (.0095, 0)], (x + sx * .034, y + .003, z + sz * .024), n=6, tint=(.42, .40, .36), weight=.2)
    # fire door
    for s in a.like('fire_frame_'): a.solid(s, 'railing', bevel=.003, seg=2, tint=(1.15, 1.25, 1.4), fine=(0, 3))
    for w, h_, y, z in ((.006, 2.03, 2.04, -3.4165), (.006, 2.03, 2.04, -2.4835), (.94, .006, 3.0515, -2.95), (.94, .012, 1.030, -2.95)): a.box('east', 'plastic', (.012, h_, w), (6.034, y, z), bevel=0, tint=(.035, .035, .037), weight=.3)      # smoke seal, which also keeps the daylight out
    a.solid(*a.take('fire_threshold'), look='galvanised', bevel=.002, fine=(0, 4)); a.take('fire_core')
    a.solid(*a.take('fire_skin_in'), look='fire_door', bevel=.0006, weight=1.2, tint=1.0); a.solid(*a.take('fire_skin_out'), look='railing', bevel=.0006, weight=.2)
    x0, z0, z1, y0, y1 = 6.004, -3.415, -2.485, 1.032, 3.05
    for z in (z0, z1): a.box('east', 'railing', (.046, y1 - y0, .0012), (6.029, (y0 + y1) / 2, z + (.0006 if z < -3 else -.0006)), bevel=.0003, weight=.3, tint=(1.15, 1.25, 1.4), fine=(0, 10))
    pb, m0, m1 = a.take('fire_pushbar', 'fire_pushbar_m0', 'fire_pushbar_m1'); py = pb['pos'][1]; steel = (.62, .62, .61)
    a.box('east', 'metal_plain', (.026, .046, pb['size'][2] + .02), (5.945, py, pb['pos'][2]), bevel=.009, seg=3, tint=steel, div=(1, 1, 3)); a.box('east', 'plastic', (.030, .062, pb['size'][2] + .02), (5.984, py, pb['pos'][2]), bevel=.004, seg=2, tint=(.11, .115, .12))
    for m in (m0, m1): a.box('east', 'plastic', m['size'], m['pos'], bevel=.012, seg=3, tint=(.10, .105, .11)); a.screw_head('east', m['pos'] + V(-m['size'][0] / 2 - .0002, .035, 0), (-1, 0, 0)); a.screw_head('east', m['pos'] + V(-m['size'][0] / 2 - .0002, -.035, 0), (-1, 0, 0))
    c, = a.take('fire_closer'); a.box('east', 'aluminium', c['size'], c['pos'], bevel=.006, seg=2, grain=2); cx, cy, cz = c['pos']; al = (.60, .60, .60)
    a.sweep('east', 'metal_plain', [(cx, cy + .029, cz + .05), (cx, cy + .047, cz + .05)], .009, tint=al, n=14); a.box('east', 'metal_plain', (.020, .006, .26), (cx - .045, cy + .046, cz + .165), LY.quat('y', -22), bevel=.0015, tint=al); a.box('east', 'metal_plain', (.016, .006, .20), (cx - .045, cy + .054, cz + .195), LY.quat('y', 24), bevel=.0015, tint=al)
    a.box('east', 'metal_plain', (.03, .02, .06), (5.975, 3.078, cz + .125), bevel=.002, tint=al)
    for y in (1.30, 2.05, 2.82):
        a.sweep('east', 'metal_plain', [(5.997, y - .05, z1 + .003), (5.997, y + .05, z1 + .003)], .0075, tint=(.50, .49, .46), n=14)
        for dy in (-.017, .017): a.sweep('east', 'metal_plain', [(5.997, y + dy - .0004, z1 + .003), (5.997, y + dy + .0004, z1 + .003)], .0079, tint=(.05, .05, .05), n=14, weight=.1)


# ------------------------------------------------------------------ small fittings, litter and the street

def crumbs(a, look, at, size, seed, tint=1.0):
    """Grains and chips lying on the floor at `at` (x, z), lit by the floor's own light map."""
    r = np.random.default_rng(seed); at = np.asarray(at, float); ok = (np.abs(at[:, 0]) < 5.99) & (np.abs(at[:, 1]) < 3.74) & (np.maximum(np.abs(at[:, 0] + 1.2), np.abs(at[:, 1] + .9)) > .205); at, size = at[ok], np.broadcast_to(size, len(ok))[ok]; n = len(at); K = 5
    an = (np.arange(K)[None] + r.uniform(-.3, .3, (n, K))) * 2 * math.pi / K + r.uniform(0, 6.28, (n, 1)); rad = size[:, None] / 2 * r.uniform(.6, 1.0, (n, K)); sq = r.uniform(.55, 1, (n, 1)); hi = size[:, None] * r.uniform(.22, .55, (n, 1)); ring = lambda k, y: np.stack([np.cos(an) * rad * k, np.broadcast_to(y, rad.shape), np.sin(an) * rad * sq * k], -1)
    P = np.concatenate([ring(1.05, -.0002), ring(.85, hi * r.uniform(.2, .85, (n, K))), np.stack([np.cos(an[:, 0]) * rad[:, 0] * .3, hi[:, 0], np.sin(an[:, 0]) * rad[:, 0] * .3], -1)[:, None]], 1)
    i = np.arange(K); j = (i + 1) % K; T = np.concatenate([np.stack([i, i + K, j + K], 1), np.stack([i, j + K, j], 1), np.stack([i + K, np.full(K, 2 * K), j + K], 1)]); V3 = P[:, T].reshape(-1, 3); f = np.repeat(np.cross(P[:, T[:, 1]] - P[:, T[:, 0]], P[:, T[:, 2]] - P[:, T[:, 0]]), 3, 1).reshape(-1, 3)
    N = np.zeros_like(P); idx = np.broadcast_to(T.reshape(-1), (n, 3 * len(T))); [np.add.at(N[..., c], (np.arange(n)[:, None], idx), f.reshape(n, -1, 3)[..., c]) for c in range(3)]; q = P + np.stack([at[:, 0], 0 * size, at[:, 1]], 1)[:, None]; m = P.shape[1]
    a.b.add(None, look, q.reshape(-1, 3), norm(N).reshape(-1, 3), ((P[..., [0, 2]] + r.uniform(0, 1, (n, 1, 2))) / A(LOOKS[look]['rep'])).reshape(-1, 2), (T[None] + (np.arange(n) * m)[:, None, None]).reshape(-1, 3), q.reshape(-1, 3)[:, [0, 2]], 0, np.repeat(tint * (1 + .12 * r.standard_normal((n, 1))) * np.ones(3), m, 0), 0.0)


def litter(a):
    r = np.random.default_rng(21); foot = lambda n, x0, x1, z, away, reach: np.stack([r.uniform(x0, x1, n), z + away * r.exponential(reach, n)], 1); grain = lambda n, mid, most, spread=.5: np.clip(r.lognormal(math.log(mid), spread, n), .0012, most)
    body, skim = A((1.02, .97, .88)), A((1.22, 1.20, 1.15)); ch = [p for p in a.R.props if p['id'].startswith('chunk')]
    crumbs(a, 'plaster_edge', foot(520, -4.7, .75, -3.757, 1, .11), grain(520, .0032, .016, .6), 22, body); crumbs(a, 'plaster_edge', foot(160, -4.7, .75, -3.75, 1, .20), grain(160, .0036, .012), 23, skim); crumbs(a, 'core_brick', foot(70, -4.5, .75, -3.757, 1, .12), grain(70, .0045, .017), 24, .95)
    near = np.concatenate([[p['pos'][0], p['pos'][2]] + (lambda an, d: np.stack([np.cos(an), np.sin(an)], 1) * d[:, None])(r.uniform(0, 6.28, 7), p['dims'][0] * .75 + r.exponential(.03, 7)) for p in ch]); crumbs(a, 'plaster_edge', near, grain(len(near), .0040, .012), 25, body)
    for cx in (-3.92, 3.18): crumbs(a, 'plaster_edge', np.stack([cx + r.normal(0, .10, 70), 3.72 - r.exponential(.05, 70)], 1), grain(70, .0034, .011), 26 + int(cx > 0), body * 1.05)
    side = lambda n, z0, z1: np.stack([1.6 + r.choice([-1, 1], n) * (.062 + r.exponential(.05, n)), r.uniform(z0, z1, n)], 1); crumbs(a, 'gypsum', side(110, .9, 2.45), grain(110, .0030, .010), 28, .97); crumbs(a, 'gypsum', side(40, 3.45, 3.7), grain(40, .0030, .010), 29, .97)
    crumbs(a, 'core_concrete', np.stack([-1.2 + r.choice([-1, 1], 40) * (.205 + r.exponential(.02, 40)), -.9 + r.uniform(-.22, .22, 40)], 1), grain(40, .0028, .008), 30, .9)
    crumbs(a, 'tile_body', np.stack([r.uniform(.95, 2.3, 60), -3.75 + r.exponential(.16, 60)], 1), grain(60, .0036, .012), 31, .95)
    # the lamp's lead, run off the reel and round the end of the partition
    k = A([(1.02, 1.47), (1.10, 1.22), (.98, .98), (1.16, .74), (1.52, .66), (1.90, .78), (2.14, 1.05), (2.38, 1.12), (2.52, .94), (2.42, .80), (2.30, .92), (2.46, 1.16), (2.76, 1.24), (2.98, 1.36)]); s = np.linspace(0, len(k) - 1, 150); i = np.arange(len(k)); lay = np.stack([CubicSpline(i, k[:, 0])(s), CubicSpline(i, k[:, 1])(s)], 1)
    over = np.exp(-(np.linalg.norm(lay - A([2.445, 1.115]), axis=1) / .03) ** 2) * (s > 10.5); a.sweep(None, 'plastic', np.stack([lay[:, 0], .0040 + .0085 * over + .10 * np.clip(.35 - s, 0, None), lay[:, 1]], 1), .0041, n=8, tint=(.62, .20, .035), weight=0.0)
    # splinters under the saw cuts and by the studs
    for (x0, x1, z0, z1, n, sd) in ((-.45, -.30, 1.8, 2.8, 26, 32), (.62, .82, 1.8, 2.75, 30, 33), (1.35, 1.85, .95, 2.3, 24, 34)):
        for _ in range(n): x, z = r.uniform(x0, x1), r.uniform(z0, z1); l = min(.03, r.lognormal(math.log(.008), .5)); a.box(None, 'timber', (l, .0008, l * r.uniform(.12, .4)), (x, .0006, z), LY.quat('y', r.uniform(0, 360)), bevel=0, skip=[(1, -1)], weight=0.0, tint=A(PLANED) * r.uniform(.85, 1.1))



def fittings(a):
    a.solid(*a.take('skirting_old'), look='cream_painted', bevel=.006, seg=2, grain=0, tint=.92)
    for i in ('skirting_new_e', 'skirting_new_s'): s, = a.take(i); a.solid(s, 'primed', bevel=.005, seg=2)
    white, slot = (.74, .73, .69), (.03, .03, .032)
    for s in a.like('socket_'):
        e = s['cut'] == 'east'; c = s['pos']; out = lambda u, y, d: c + (V(-d, y, u) if e else V(u, y, -d)); q = lambda u, y, w, hh, d, off, tnt, b=.0008, turn=0, **k: a.box(s['cut'], 'plastic', (d, hh, w) if e else (w, hh, d), out(u, y, off), LY.quat((0, 0, -1) if e else (1, 0, 0), turn) if turn else None, bevel=b, tint=tnt, weight=.6, **k)
        q(0, 0, .146, .086, .0095, .0002, white, .0036, seg=3)      # its face stands 5 mm off the middle of the solid
        for u in (-.036, .036): q(u, .020, .0065, .009, .0006, .0049, slot, 0); q(u - .011, -.004, .007, .0045, .0006, .0049, slot, 0); q(u + .011, -.004, .007, .0045, .0006, .0049, slot, 0)
        for u, on in ((-.012, 1), (.012, -1)): q(u, .026, .0136, .0186, .0004, .0050, slot, 0); q(u, .026, .0118, .0168, .0050, .0052, white, .0010, on * 7.0); q(u, .0312, .0070, .0016, .0004, .0079 - .0006 * on, (.42, .035, .025), 0, on * 7.0)
        for u in (-.0602, .0602): a.turn(s['cut'], 'plastic', [(0, 0), (.0049, 0)], out(u, 0, .0050), LY.align_y((-1, 0, 0) if e else (0, 0, -1)), n=14, tint=slot, weight=.3); a.turn(s['cut'], 'metal_plain', [(0, .0012), (.0026, .0011), (.0037, .0003), (.0037, -.001)], out(u, 0, .0050), LY.align_y((-1, 0, 0) if e else (0, 0, -1)), n=14, tint=(.62, .56, .36), weight=.4)
    # chases: conduit and a sunk box with tails
    for cx, yb in ((-3.92, .40), (3.18, .33)):
        a.box('south', 'plaster_edge', (.046, 3.2125 - yb, .002), (cx, (3.2125 + yb) / 2, ZS + .0175), bevel=0, skip=[(2, 1), (0, 1), (0, -1), (1, 1), (1, -1)]); a.sweep('south', 'plastic', [(cx + .002 * math.sin(k), y, ZS + .0085) for k, y in enumerate(np.linspace(yb + .11, 3.20, 12))], .0080, n=14, tint=(.68, .68, .65), weight=.5)
        for y in np.arange(yb + .4, 3.1, .6): a.box('south', 'plastic', (.030, .012, .012), (cx, y, ZS + .010), bevel=.002, tint=(.68, .68, .65), weight=.2)
        a.box('south', 'galvanised', (.040, .075, .016), (cx, yb + .06, ZS + .009), bevel=.001, faces={(2, -1): None}, weight=.4); a.box('south', 'galvanised', (.040, .075, .0012), (cx, yb + .06, ZS + .0165), bevel=0, weight=.4)
        for j, c in enumerate(((.24, .11, .06), (.03, .08, .30), (.33, .36, .05))): a.sweep('south', 'plastic', [(cx + .004 * (j - 1), yb + .11, ZS + .010), (cx + .008 * (j - 1), yb + .075, ZS + .002), (cx + .012 * (j - 1), yb + .05, ZS - .016), (cx + .013 * (j - 1), yb + .022 + .008 * j, ZS - .020)], .0017, n=8, tint=c, weight=.1)
    a.box('east', 'plastic', (.0003, .024, 1.9), (5.99975, .148, 2.9), bevel=0, tint=(.68, .54, .30), weight=.4)      # masking tape along the cut-in


def street(a):
    """The footway up to its kerb. From there on the windows show the picture of a street, web/public/assets/sky/street.webp. The street package draws its own footway instead of this group."""
    G = 'street'; s, k, _ = a.take('pavement', 'kerb', 'road'); r = np.random.default_rng(41)
    a.box(G, 'pavement', s['size'], s['pos'], bevel=.004, skip=[(1, -1), (0, 1), (2, 1), (2, -1)], weight=.12)
    for z in np.arange(-12, 12, .915): a.box(G, 'concrete_cast', (.15, .28, .908), (-9.075, -.16, z + .457), bevel=.012, seg=2, skip=[(1, -1)], weight=.12, tint=.9 + .15 * r.random())
    a.turn(G, 'metal_plain', [(0, .004), (.055, .004), (.06, .003), (.065, 0)], (-7.4, -.0202, 1.6), n=24, tint=(.16, .15, .14), weight=.05)


def build_room(layout=None):
    a = Art(layout or LY.build()); floor(a); north(a); column(a); masonry(a); ceiling(a); partition(a); glass(a); landing(a); fittings(a); litter(a); street(a)
    left = [i for i in a.S if i not in a.done]
    if left: raise SystemExit(f'not drawn: {left}')
    return a.b
