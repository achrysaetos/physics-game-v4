"""The street's buildings and ground as they are drawn: mouldings, panels and pipes in place of plain blocks, and the dirt that rain, tyres and feet have left.

street_art.py          writes web/areas/street/static.glb
"""
import json, math, os, sys
import bpy
import numpy as np
import site_plan as SP
import street
from site_plan import FOOT, ROAD, CROWN, KX, FKX, FAR, FX, KERB, YARD, AXIS, OVER, SIDE, SHALF
from meshlib import norm, tube
from mesh import Mesh, basis, delaunay_2d_cdt, Vector
from street_looks import LOOKS, SIGNS, GRAIN_V, FIXED

OUT = os.path.join(SP.SHOP.REPO, 'web', 'areas', 'street')
WALLS = {'stock_brick', 'red_brick', 'dark_red_brick', 'painted_brick', 'ext_brick', 'stucco'}
PALE = {'painted_brick', 'stucco', 'trim_white'}
GROUND = {'felt', 'asphalt', 'flags', 'kerb', 'setts', 'yard_concrete', 'earth'}


# ------------------------------------------------------------------ dirt
def _hash(i, seed):
    h = (i[..., 0] * 73856093 ^ i[..., 1] * 19349663 ^ i[..., 2] * 83492791 ^ seed * 2654435761) & 0xffffffff
    h = ((h ^ (h >> 13)) * 1274126177) & 0xffffffff; return ((h ^ (h >> 16)) & 0xffff) / 65535.0


def noise(P, size, seed=0):
    """Smooth noise from 0 to 1 that changes over `size` metres."""
    q = P / np.asarray(size, float); i = np.floor(q).astype(np.int64); f = q - i; f = f * f * (3 - 2 * f); out = 0
    for c in range(8): d = np.array([c & 1, c >> 1 & 1, c >> 2 & 1]); out = out + _hash(i + d, seed) * np.prod(np.where(d, f, 1 - f), -1)
    return out


def ease(x, a, b): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)


class Dirt:
    def __init__(self, R):
        E = dict(sill=(.9, 1.0), cornice0=(.55, .8), coping=(1.3, .75), fascia_cap=(.35, .5), hood=(.35, .5), band=(.5, .6)); g = {}
        for id, (F, u, y, d) in R.fronts.items():
            for k, (L, a) in E.items():
                if id.rstrip('0123456789').endswith(k.rstrip('0123456789')) and (k[-1] not in '0' or id.endswith(k)): g.setdefault(id.split('_')[0], (F, []))[1].append((u[0], u[1], y[0], L, a, k == 'sill'))
        self.g = [(F, np.array([l[:5] for l in ls]), np.array([l[5] for l in ls])) for F, ls in g.values()]

    def streaks(self, P):
        """How much water has run down here from the ledge above."""
        s = np.zeros(len(P))
        for F, L, sill in self.g:
            D = P - F.o; u, d = D @ F.r, D @ F.n; k = np.flatnonzero((abs(d) < .30) & (u > L[:, 0].min() - .2) & (u < L[:, 1].max() + .2))
            if not len(k): continue
            uu, y = u[k][:, None], P[k, 1][:, None]; fall = (L[:, 2] - y) / L[:, 3]; on = (fall > -.02) & (fall < 1) & (uu > L[:, 0] - .03) & (uu < L[:, 1] + .03)
            comb = noise(np.stack([u[k], np.zeros(len(k)), np.full(len(k), F.o @ [3.1, 0, 1.7])], 1), .16, 5)[:, None]; end = np.exp(-np.minimum(abs(uu - L[:, 0]), abs(uu - L[:, 1])) / .07)
            w = on * L[:, 4] * (1 - np.clip(fall, 0, 1)) ** 1.3 * np.clip(np.where(sill, .30 + .7 * end, .25) + 1.1 * (comb - .45), 0, 1); s[k] = np.maximum(s[k], w.max(1))
        return s

    def __call__(self, P, N, look):
        up = N[:, 1] > .7; t = np.ones((len(P), 3)); big = noise(P, 2.7, 1) * .6 + noise(P, .9, 2) * .4
        if look in GROUND: return self.ground(P, look, big)
        y = P[:, 1] - (YARD if look == 'gate_boards' else FOOT); soot = np.array([.60, .56, .50]); far = np.clip(big * 1.7 - .45, 0, 1)
        if look in WALLS or look in ('stone', 'trim_white'):
            pale = look in PALE; run = self.streaks(P); under = ease(P[:, 1], 7.6, 9.3) * (P[:, 1] < 9.6); a = .34 * far + (.62 if pale else .50) * run + .22 * under; t *= 1 - a[:, None] * (1 - soot)
            foot = np.exp(-np.maximum(y, 0) / .16) * (.55 + .45 * noise(P, .35, 3)); t *= 1 - foot[:, None] * np.array([.42, .38, .44]); t *= (.90 + .2 * noise(P, 5.5, 8))[:, None]
            if look == 'stone' or look == 'trim_white': t *= np.where(up, .72, 1.0)[:, None]
        elif look.startswith('paint') or look in ('gate_paint', 'column_paint', 'bollard', 'gate_boards', 'cast_iron', 'shelter'):
            c = np.mean(LOOKS[look]['color']); foot = np.exp(-np.maximum(y, 0) / .12) * (.4 + .6 * noise(P, .25, 3)); dust = foot + .35 * (up * 1.0); t += (dust * np.clip(.10 / max(c, .02) - .45, -.35, 3.0))[:, None] * np.array([1, .95, .86]); t *= (.92 + .16 * noise(P, .8, 4))[:, None]
        elif look == 'slates': t *= (.75 + .5 * big)[:, None]
        elif look == 'terracotta': t *= (1 - .6 * ease(P[:, 1], 12.45, 12.75))[:, None]
        elif look.startswith('stall'): t *= 1 - (np.exp(-np.maximum(y - .1, 0) / .07) * .35)[:, None] * np.array([.8, .9, 1])
        elif look in ('shutter', 'sash_white'): t *= (1 - .35 * far - .3 * np.exp(-np.maximum(y, 0) / .15))[:, None]
        return t

    def ground(self, P, look, big):
        x, z = P[:, 0], P[:, 2]; t = np.ones((len(P), 3)) * (.86 + .28 * big)[:, None]
        if look == 'asphalt':
            s = (P[:, [0, 2]] - SIDE) @ OVER; lane = np.minimum.reduce([abs(abs(x - c) - .78) for c in (-14.0, -10.9)]); mid = np.minimum(abs(x + 14.0), abs(x + 10.9)); near = (x > FKX); gutter = np.minimum(abs(x - KX), np.where(abs(s) > SHALF, abs(x - FKX), 9))
            t *= (1 - .16 * near * np.exp(-(lane / .22) ** 2) * (.6 + .4 * noise(P, .5, 6)))[:, None]; t *= (1 - .30 * near * np.exp(-(mid / .30) ** 2) * ease(noise(P, .7, 7), .5, .8))[:, None]
            t *= 1 + (near * np.exp(-gutter / .16) * noise(P, .4, 9))[:, None] * np.array([.55, .42, .20]); t *= (1 - .12 * ~near * np.exp(-((abs(s) - .8) / .25) ** 2))[:, None]
        if look == 'flags':
            wall = np.where(x > -12, FX - x, x - FAR); t *= (1 - .32 * np.exp(-np.maximum(wall, 0) / .13) * (.5 + .5 * noise(P, .4, 9)))[:, None]; t *= (1 - .10 * ease(noise(P, 1.6, 12), .55, .8))[:, None]
        if look == 'setts': m = np.minimum(z - SP.PASS[0], SP.PASS[1] - z); t *= 1 - (np.exp(-np.maximum(m, 0) / .22) * (.4 + .6 * noise(P, .5, 9)))[:, None] * np.array([.35, .22, .45])
        return t


# ------------------------------------------------------------------ which way a picture runs
# The road's picture runs across it. In the side street its middle comes to the middle of the picture, as in the main road.
BYWAY = (np.array([OVER[0], 0, OVER[1]]), np.array([AXIS[0], 0, AXIS[1]]), ((KX + FKX) / 2 - SIDE @ OVER, 0))


def turned(s, n):
    """Paving in the side street lies along it, and so does its road; a kerb's own picture follows the kerb."""
    if s['id'] == 'st_side_road' and n[1] > .5: return BYWAY
    if s['id'].startswith(('st_foot_n1', 'st_foot_s1')): t = np.array([AXIS[0], 0, AXIS[1]]); return t, np.array([OVER[0], 0, OVER[1]])
    if s['look'] == 'kerb':
        if s['shape'] == 'box': t = np.array([0, 0, 1.0])
        else: P = np.array(s['points']); t = norm(P[2] - P[0]) if len(P) == 8 else np.array([0, 0, 1.0]); t = norm(P[np.argmax(P[:, 1])] - P[np.argmax(P[:, 1])] + (P[2] - P[0]))
        b = norm(np.cross(t, n)); return t, b * (1 if abs(n[1]) < .5 or True else 1)


# ------------------------------------------------------------------ joinery and stone
class Art(Mesh):
    def at(self, id): return self.R.fronts[id]

    def run(self, s, look, prof, step=1.2, tint=1.0):
        """A moulding: a profile of (out from the wall, up) drawn along a front, both ends closed. Goes in place of the box `s`."""
        F, u, y, d = self.at(s['id']); self.claimed.add(s['id']); pr = np.array(prof, float); a, b = u; n = max(1, math.ceil((b - a) / step)); us = np.linspace(a, b, n + 1); seg = np.diff(pr, axis=0); ln = np.linalg.norm(seg, axis=1); nr = np.stack([seg[:, 1], -seg[:, 0]], 1) / ln[:, None]; arc = np.concatenate([[0], np.cumsum(ln)])
        for k in range(len(seg)):
            ends = []
            for j, o in ((k, k - 1), (k + 1, k + 1)): m = nr[k] + nr[o] if 0 <= o < len(seg) and nr[k] @ nr[o] > .75 else nr[k]; ends.append(m / np.linalg.norm(m))
            P = np.concatenate([[F.at(x, *pr[j][::-1]) for x in us] for j in (k, k + 1)]); N = np.concatenate([np.tile(F.r * 0 + F.n * m[0] + np.array([0, m[1], 0]), (n + 1, 1)) for m in ends]); i = np.arange(n); T = np.concatenate([np.stack([i, i + 1, i + n + 2], 1), np.stack([i, i + n + 2, i + n + 1], 1)])
            if np.cross(P[T[0, 1]] - P[T[0, 0]], P[T[0, 2]] - P[T[0, 0]]) @ N[0] < 0: T = T[:, ::-1]
            uv = np.stack([np.tile(us, 2), np.repeat([arc[k], arc[k + 1]], n + 1)], 1); self.add(s['cut'], look, P, N, -uv[:, ::1] / np.array(self.L[look]['rep']) * [-1, 1], T, uv, 0, tint)
        V, f = [Vector(p) for p in pr], None; v, _, f, *_ = delaunay_2d_cdt(V, [(i, (i + 1) % len(V)) for i in range(len(V))], [], 1, 1e-6); q = np.array([tuple(p) for p in v]); T = np.array([t for t in f if len(t) == 3], int)
        for x, g in ((a, -1), (b, 1)):
            P = np.array([F.at(x, p[1], p[0]) for p in q]); t = T if np.cross(P[T[0, 1]] - P[T[0, 0]], P[T[0, 2]] - P[T[0, 0]]) @ (F.r * g) > 0 else T[:, ::-1]
            self.add(s['cut'], look, P, np.tile(F.r * g, (len(P), 1)), q / np.array(self.L[look]['rep']), t, q, 0, tint)

    def panel(self, s, look, margin, depth=.010, slope=.014, tint=1.0):
        """A framed panel: the front of a box with its middle set back behind a sloping bead."""
        F, u, y, d = self.at(s['id']); D = d[1]; mu, mt, mb = margin; a, b, c, e = u[0] + mu, u[1] - mu, y[0] + mb, y[1] - mt; self.queue(s, tint, keep=lambda n: n @ F.n < .9); t, dn = F.r, np.array([0, -1.0, 0]); o = F.at(0, 0, D)
        import shapely
        g = (dn, np.cross(dn, F.n)); self.flat(s['cut'], look, shapely.difference(shapely.box(u[0], -y[1], u[1], -y[0]), shapely.box(a, -e, b, -c)), o, F.n, t, dn, g, tint); self.flat(s['cut'], look, shapely.box(a + slope, -e + slope, b - slope, -c - slope), F.at(0, 0, D - depth), F.n, t, dn, g, tint)
        ring = [((a, c), (b, c)), ((b, c), (b, e)), ((b, e), (a, e)), ((a, e), (a, c))]; ins = lambda p: (p[0] + (slope if p[0] == a else -slope), p[1] + (slope if p[1] == c else -slope))
        for p, q in ring:
            P = np.array([F.at(*p, D), F.at(*q, D), F.at(*ins(q), D - depth), F.at(*ins(p), D - depth)]); n = norm(np.cross(P[1] - P[0], P[2] - P[0])); n = n if n @ F.n > 0 else -n; T = np.array([[0, 1, 2], [0, 2, 3]]); T = T if np.cross(P[1] - P[0], P[2] - P[0]) @ n > 0 else T[:, ::-1]
            L = np.linalg.norm(P[1] - P[0]); uv = np.array([[0, 0], [L, 0], [L - slope, .017], [slope, .017]]); self.add(s['cut'], look, P, np.tile(n, (4, 1)), uv / np.array(self.L[look]['rep']), T, uv, 0, tint)


def box(d0, d1, y0, y1): return lambda ps: [(d0 + (d1 - d0) * a, y0 + (y1 - y0) * b) for a, b in ps]


def mouldings(m):
    for id, (F, u, y, d) in list(m.R.fronts.items()):
        s = m.by[id].s; look = s['look']; y0, y1 = y; end = id.split('_', 1)[1]; Y = lambda t: y0 + (y1 - y0) * t
        if end == 'cornice0': m.run(s, look, [(0, y0), (.02, y0), (.022, y0 + .018), (.05, y0 + .026), (.085, y0 + .046), (.115, y0 + .078), (.155, y0 + .088), (.16, y1), (0, y1)])
        elif end == 'cornice1': m.run(s, look, [(0, y0), (.215, y0), (.215, y0 + .012), (.235, y0 + .018), (.252, y0 + .040), (.26, y0 + .052), (.26, y1 - .004), (.0, y1), (d[0], y1)])
        elif end == 'coping': m.run(s, look, [(d[0], y0), (d[1], y0), (d[1], y0 + .045), (d[1] - .012, y0 + .056), (d[0] + .012, y1), (d[0], y1 - .012)])
        elif end.startswith('band'): m.run(s, look, [(0, y0), (.028, y0), (.030, Y(.12)), (.041, Y(.2)), (.045, Y(.35)), (.045, Y(.68)), (.034, Y(.84)), (.020, Y(.95)), (0, y1)])
        elif end == 'fascia_cap': e = d[1]; m.run(s, look, [(0, y0), (e * .60, y0), (e * .62, y0 + .012), (e * .74, y0 + .020), (e * .88, y0 + .038), (e * .97, y0 + .050), (e, y0 + .054), (e, y1), (0, y1)])
        elif end.startswith('hood'): m.run(s, look, [(0, y0), (.055, y0), (.062, Y(.22)), (.09, Y(.42)), (.125, Y(.52)), (.14, Y(.58)), (.14, Y(.88)), (0, y1)])
        elif end.endswith('_sill'): m.run(s, look, [(d[0], y0), (.020, y0), (.022, y0 + .010), (.030, y0 + .010), (.032, y0), (.046, y0), (.05, y0 + .006), (.05, y0 + .050), (.044, y0 + .058), (d[0], y1)])
        elif end.startswith('console'): m.run(s, look, [(d[1] * a, Y(b)) for a, b in ((0, 0), (.16, .0), (.27, .03), (.33, .09), (.33, .15), (.27, .22), (.26, .34), (.31, .46), (.44, .56), (.64, .63), (.84, .69), (.97, .77), (1, .85), (1, .93), (.93, .955), (.93, 1), (0, 1))], 9)
        elif end.startswith('pil_'): m.panel(s, look, (.055, .10, .10))
        elif end.startswith('arch'): m.queue(s)
        elif '_cill' in end: m.run(s, look, [(d[0], y0), (d[1] - .018, y0), (d[1], y0 + .012), (d[1], y1 - .020), (d[1] - .008, y1 - .009), (d[0], y1)])
        elif look in ('dim', 'blind'): m.queue(s, keep=lambda n: n @ F.n > .9, sure=True)
        elif end.startswith('sf_') and end[3:] in (faces := dict(side0=F.r, side1=-np.asarray(F.r), floor=(0, 1, 0), ceil=(0, -1, 0), back=F.n)): m.queue(s, keep=lambda n: n @ np.asarray(faces[end[3:]]) > .9, sure=True)
        elif end in ('downpipe', 'uppipe'): m.claimed.add(id); pipe(m, F, s['cut'], ((u[0] + u[1]) / 2, (d[0] + d[1]) / 2), y, foot=y0 < 1)
        elif end.endswith('_hopper'): c, e = (u[0] + u[1]) / 2, y1 - y0; m.run(s, look, [(d[0], y0), (.13, y0), (.135, y0 + .02), (.20, y0 + e * .55), (.23, y0 + e * .62), (.23, y1), (d[0], y1)], 9)


def pipe(m, F, cut, c, y, foot=True, r=.043, look='cast_iron'):
    """A cast rainwater pipe: lengths with a collar at each joint, held off the wall by ears, a shoe at the foot."""
    def sweep(P, r, n=10, caps=True): p, N, UV, T, LUV, ch = tube(P, r, n, caps); m.add(cut, look, p, N, UV[:, ::-1] / np.array(m.L[look]['rep']), T, LUV, ch)
    sweep([F.at(c[0], y[0] + .10 * foot, c[1]), F.at(c[0], y[1], c[1])], r - .006, caps=False)
    if foot: sweep([F.at(c[0], y[0] + .14, c[1]), F.at(c[0], y[0] + .06, c[1] + .012), F.at(c[0], y[0], c[1] + .05)], r - .004)
    for k in np.arange(y[0] + .3, y[1], 1.45): sweep([F.at(c[0], k, c[1]), F.at(c[0], k + .075, c[1])], r); sweep([F.at(c[0] - .075, k + .04, c[1] - .03), F.at(c[0] + .075, k + .04, c[1] - .03)], .009, 6)


def details(m):
    """Small ironmongery that shows only close to: door handles, letter plates."""
    for id, (F, u, y, d) in list(m.R.fronts.items()):
        if id.endswith('_leafr'):
            cut = m.by[id].cut; x = (u[0] + u[1]) / 2
            for a, b, r in (((x, .82, d[1] + .045), (x, 1.28, d[1] + .045), .011), ((x, .88, d[1]), (x, .88, d[1] + .045), .008), ((x, 1.22, d[1]), (x, 1.22, d[1] + .045), .008)): P, N, UV, T, LUV, ch = tube([F.at(*a), F.at(*b)], r, 8); m.add(cut, 'galvanised', P, N, UV[:, ::-1] / np.array(m.L['galvanised']['rep']), T, LUV, ch, .9)


def kerbs(m):
    """The kerb with its arris worn round, straight lengths and corners alike."""
    for c in m.C:
        s = c.s
        if s['look'] != 'kerb' or s['id'] in m.claimed: continue
        if s['shape'] == 'box': lo, hi = c.lo, c.hi; road = hi[0] if s['id'].startswith('st_kerb_w') else lo[0]; back = lo[0] if road == hi[0] else hi[0]; out, ins = np.array([[road, z] for z in np.linspace(lo[2], hi[2], 24)]), np.array([[back, z] for z in np.linspace(lo[2], hi[2], 24)])
        else: P = np.array(s['points']) + s['pos']; k = len(P) // 2; q = P[:4][:, [0, 2]] if k == 4 and abs(P[0, 1] - P[3, 1]) < 1e-6 else P[P[:, 1] > -.1][:, [0, 2]]; out, ins = q[[0, 1]], q[[3, 2]]
        m.claimed.add(s['id']); w = norm(ins - out); L = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff((out + ins) / 2, axis=0), axis=1))]); off = float(abs(out[0] @ [7.1, 3.3])) % 3; pr = [(0, ROAD - .02), (0, FOOT - .014), (.004, FOOT - .005), (.014, FOOT), (SP.KERB, FOOT)]; ln = np.concatenate([[0], np.cumsum([math.dist(a, b) for a, b in zip(pr, pr[1:])])]); n = len(out)
        P = np.array([[*(o + d * a) , y] for a, y in pr for o, d in zip(out, w)])[:, [0, 2, 1]]; nn = [(-1, 0), (-.92, .38), (-.38, .92), (0, 1), (0, 1)]; N = np.array([[d[0] * a, y, d[1] * a] for a, y in nn for d in w]); uv = np.array([[l, v] for v in ln for l in L]); i = (np.arange(len(pr) - 1)[:, None] * n + np.arange(n - 1)).ravel(); T = np.concatenate([np.stack([i, i + 1, i + n + 1], 1), np.stack([i, i + n + 1, i + n], 1)])
        if np.cross(P[T[0, 1]] - P[T[0, 0]], P[T[0, 2]] - P[T[0, 0]]) @ N[T[0, 0]] < 0: T = T[:, ::-1]
        m.add(s['cut'], 'kerb', P, N, (uv + [off, 0]) / np.array(m.L['kerb']['rep']), T, uv, 0)


def beyond(m):
    """The ground past the built part, out to the houses at the far ends. Nothing stands on it, so it is only drawn."""
    import shapely
    e, s = np.array([1.0, 0, 0]), np.array([0, 0, 1.0]); mid = (KX + FKX) / 2; t, o = np.array([AXIS[0], 0, AXIS[1]]), np.array([OVER[0], 0, OVER[1]]); c = np.array([SIDE[0], 0, SIDE[1]])
    def lay(look, x0, x1, z0, z1, y0, y1=None): y1 = y0 if y1 is None else y1; n = norm(np.array([y0 - y1, x1 - x0, 0])); a = norm(np.array([x1 - x0, y1 - y0, 0])); L = math.hypot(x1 - x0, y1 - y0); m.flat(None, look, shapely.box(0, z0, L, z1), np.array([x0, y0, 0]), n, a, s, (e, s), fine=9)
    for z0, z1 in ((-67, -SP.FAREND), (SP.FAREND, 65)):
        lay('flags', KX + KERB, FX, z0, z1, FOOT); lay('flags', FAR, FKX - KERB, z0, z1, FOOT); lay('kerb', KX, KX + KERB, z0, z1, FOOT); lay('kerb', FKX - KERB, FKX, z0, z1, FOOT); lay('asphalt', mid, KX, z0, z1, CROWN, ROAD); lay('asphalt', FKX, mid, z0, z1, ROAD, CROWN)
    T = SP.SIDE_END; k = SHALF + KERB
    for look, a, b, y in (('asphalt', -SHALF, SHALF, ROAD), ('kerb', SHALF, k, FOOT), ('kerb', -k, -SHALF, FOOT), ('flags', k, SP.HALF, FOOT), ('flags', -SP.HALF, -k, FOOT)): uvt, off = (BYWAY[:2], BYWAY[2]) if look == 'asphalt' else ((t, o), (0, 0)); m.flat(None, look, shapely.box(T, a, 78, b), c + [0, y, 0], np.array([0, 1.0, 0]), t, o, uvt, off=off, fine=9)


def soft(s):
    if s['look'].startswith('t_'): return 0
    top = s['pos'][1]; h = min(s['size']) if s['shape'] == 'box' else 0
    if s['look'].startswith('paint') and top < 3.4 and '_sign' not in s['look']: return min(.004, h * .3)
    if s['look'] in ('gate_boards', 'gate_paint'): return .004
    if s['id'].endswith(('_step',)): return .008
    return 0


NAMES = dict(own='hardware', north='shoes', north2='launderette', south='cafe', oppn='cleaning')
BILLS = [('north_sh0_curtain', 'sale', 1.2, 1.25, 3), ('north_sh0_curtain', 'music', 1.66, 1.22, -2), ('north_sh0_curtain', 'music', 2.10, 1.27, 1), ('north_sh1_curtain', 'lost', .62, 1.45, -1)]


def signs(m):
    """Painted boards let into the fascias, and bills pasted on the shutters."""
    import shapely
    if not SIGNS: return
    def lay(F, cut, k, u, y, d, w, h, turn=0):
        a, b, c, e, *_ = SIGNS[k]; q = np.array([(-w / 2, h / 2), (w / 2, h / 2), (w / 2, -h / 2), (-w / 2, -h / 2)]); t = math.radians(turn); q = q @ np.array([[math.cos(t), math.sin(t)], [-math.sin(t), math.cos(t)]]); P = np.array([F.at(u + x, y + v, d) for x, v in q]); m.add(cut, 'signs', P, np.tile(F.n, (4, 1)), np.array([(a, b), (c, b), (c, e), (a, e)]), np.array([[0, 2, 1], [0, 3, 2]]), q, 0)
    for nm, k in NAMES.items():
        id = f'{nm}_fascia'; s = m.by[id].s; F, u, y, d = m.at(id); w, h = SIGNS[k][4:]; f = min(1, (y[1] - y[0] - .03) / h, (u[1] - u[0] - .1) / w); w, h = w * f, h * f; c, e = sum(u) / 2, sum(y) / 2; lay(F, s['cut'], k, c, e, d[1], w, h)
        m.queue(s, keep=lambda n: n @ F.n < .9); dn = np.array([0, -1.0, 0]); m.flat(s['cut'], s['look'], shapely.difference(shapely.box(u[0], -y[1], u[1], -y[0]), shapely.box(c - w / 2, -e - h / 2, c + w / 2, -e + h / 2)), F.at(0, 0, d[1]), F.n, F.r, dn, (F.r, dn))
    for id, k, u, y, t in BILLS: s = m.by[id].s; F, *_, d = m.at(id); w, h = SIGNS[k][4:]; lay(F, s['cut'], k, u, y, d[1] + .0015, w, h, t)


def weigh(P, N):
    """Light changes fast near the ground and in doorways, slowly on upper walls and open road."""
    x, y, z = P.mean(0); big = np.ptp(P, 0).max()
    if (y > 3.4 and FX + .5 < x) or x > FX + 8.3 and y > 3.4 or (x < FAR - .5 and y > 9.3) or abs(z) > 16.6 or x < -32.5: return .12 if big < 30 else .05      # roofs and backs, seen only from far above
    return .30 if y > 9 else .5 if y > 3.6 else .55 if big > 5 and abs(N[0, 1]) > .9 else .8


def build(R=None):
    R = R or street.build(); m = Art(R, LOOKS, Dirt(R), turned, weigh=weigh, stained=lambda l: (.04, .10) if l in WALLS else (.055, .16) if l in GROUND else None, upright=GRAIN_V, fixed=FIXED); mouldings(m); signs(m); kerbs(m); details(m); beyond(m); rs = np.random.default_rng(5)
    m.rest(tint=lambda s: 1 + rs.normal(0, .05) if s['look'] == 'gate_boards' else 1.0, soft=soft, plain=lambda s: s['look'].startswith('t_') or s['id'] == 'st_under'); return m.flush()


# ------------------------------------------------------------------ writing
def nodes(groups):
    """Looks that share a picture become one drawing, told apart by their tint, and the ground is split into cells of about ten metres."""
    out, names = {}, {}
    for (cut, look), g in groups.items():
        l = LOOKS[look]; key = (l['tex'], l['mat'], l['core'], l['rep'], l['detail'], l['n'], l['rough'], bool(l.get('double')), bool(l.get('alpha'))); name = names.setdefault(key, look); c = np.array(l['color']); C = g['C'].copy(); C[:, :3] *= c; P = g['P'][g['T']].mean(1); k = np.zeros(len(P), int)
        if cut == 'none':
            for a, lo, hi, n in ((0, -33, FX, 3), (2, -17, 17, 3)): k = k * 10 + np.clip(((P[:, a] - lo) / (hi - lo) * n).astype(int), 0, n - 1)
            k[(abs(P[:, 2]) > 17) | (P[:, 0] < -33)] = 99
        for q in np.unique(k): used, inv = np.unique(g['T'][k == q], return_inverse=True); out.setdefault((cut, name, int(q)), []).append((g, used, inv.reshape(-1, 3), C))
    return out, names


def write(groups, uv1, path, tex='tex/'):
    import export
    out, names = nodes(groups); G = export.Glb(); saved = dict(export.LOOKS); export.LOOKS.clear(); export.LOOKS.update({n: {**LOOKS[n], 'color': (1, 1, 1)} for n in names.values()}); at = {id(g): k for k, g in groups.items()}
    for (cut, name, q), ps in sorted(out.items()):
        o = np.cumsum([0] + [len(u) for _, u, _, _ in ps]); d = {f: np.concatenate([g[f][u] for g, u, _, _ in ps]) for f in ('P', 'N', 'UV')}; d['C'] = np.concatenate([C[u] for _, u, _, C in ps]); d['T'] = np.concatenate([t + a for (_, _, t, _), a in zip(ps, o)]); u1 = np.concatenate([uv1[at[id(g)]][u] for g, u, _, _ in ps]); l = LOOKS[name]
        G.node(f'{cut}__{name}__{q}', [G.primitive(d, name, u1)], dict(cut=cut, look=name, mat=l['mat'], core=l['core']))
    for i in G.j['images']: i['uri'] = tex + i['uri'][4:]
    G.write(path); export.LOOKS.clear(); export.LOOKS.update(saved); return G


if __name__ == '__main__':
    import time; t = time.time(); g = build().merged(); import lightmap; uv1, density = lightmap.unwrap(g); n = sum(len(x['T']) for x in g.values()); print(f'{time.time() - t:.0f} s, {n} triangles, light map {density:.1f} texels a metre at weight 1'); by = {}
    for (c, l), x in g.items(): by[l] = by.get(l, 0) + len(x['T'])
    print(sorted(by.items(), key=lambda k: -k[1])); write(g, uv1, os.path.join(OUT, 'static.glb')); import pickle; os.makedirs('/tmp/world', exist_ok=True); pickle.dump((g, uv1, density), open('/tmp/world/street.pkl', 'wb'))
