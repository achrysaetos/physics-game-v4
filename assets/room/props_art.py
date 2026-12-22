"""Final geometry of the loose props: scans from scans.py, the rest modelled here. library() gives a Bag per mesh name."""
import json, math, os
import bpy, bmesh
import numpy as np
from mathutils import Matrix, Vector
from scipy import ndimage as ndi
import layout as LY
from art import Art, V, PINE, PLANED, hash_
from looks import L, LOOKS
from meshlib import *

HERE = os.path.dirname(os.path.abspath(__file__)); CACHE = '/tmp/room/build/scans'
ALPHA = json.load(open(os.path.join(HERE, 'scan_shapes.json')))['alpha']
SCAN_MAT = {'drill': 'polymer', 'radio': 'polymer', 'cement_bag': 'plaster', 'rubble_bag': 'plaster', 'gloves': 'cloth', 'clipboard': 'pine', 'broom': 'pine', 'stepladder': 'pine', 'tape_measure': 'polymer'}
LOOKS.update({
    'bench_top': L('bench_top', 'pine', 'core_endgrain', rep=(1.8, .7)), 'bench_edge': L('bench_edge', 'pine', 'core_endgrain', rep=(1.8, .42)), 'labels': L('labels', 'cardboard', 'core_cardboard'), 'paint_tin': L('paint_tin', 'steel', 'core_steel', rep=(.4964, .172)),
    'cloth_sheet': L('cloth_dirt', 'cloth', 'cloth', rep=(3.2, 2.4), double=True), 'ceramic': L('grime', 'tile', 'core_tile', rep=(.4, .4), rough=.28), 'chip_paint': L('plaster_n', 'plaster', 'core_plaster', rep=(12, 3.2125)),
})
LABEL = {'thinset': (0, 0, .5, .5), 'compound': (.5, 0, .5, .5), 'tilebox': (0, .5, .5, .25), 'screws': (0, .75, .5, .25), 'cup': (.5, .5, .5, .25), 'level': (.5, .75, .5, .125)}


class Prop(Art):
    def __init__(self): self.b = Bag()

    def loft(self, look, path, W, H, power=2.6, n=16, tint=1.0, up=(0, 1, 0), caps=True):
        """Superellipse section swept along a path. W across, H along `up`."""
        p = A(path, float); m = len(p); W, H = np.broadcast_to(A(W, float), m), np.broadcast_to(A(H, float), m); t = norm(np.gradient(p, axis=0)); u = V(*up); s = norm(np.cross(t, u)); w = np.cross(s, t); a = np.linspace(0, 2 * math.pi, n + 1); ca, sa = np.cos(a), np.sin(a); e = 2 / power
        x, y = np.sign(ca) * np.abs(ca) ** e, np.sign(sa) * np.abs(sa) ** e; P = p[:, None] + s[:, None] * (x[None, :, None] * W[:, None, None] / 2) + w[:, None] * (y[None, :, None] * H[:, None, None] / 2); N, T = grid_mesh(P); Lg = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]); per = (W.mean() + H.mean()) * 1.6
        UV = np.stack([np.broadcast_to(Lg[:, None], x.shape and (m, n + 1)), np.broadcast_to(a / (2 * math.pi) * per, (m, n + 1))], -1).reshape(-1, 2); q = P.reshape(-1, 3); c = np.repeat(p, n + 1, 0)
        N = N.reshape(P.shape); N[:, 0] = N[:, -1] = norm(N[:, 0] + N[:, -1]); N = N.reshape(-1, 3)
        if ((q - c) * N).sum() < 0: N, T = -N, T[:, ::-1]
        r = np.random.default_rng(int(abs(p.sum()) * 1e4) % 99991)
        if look == 'timber': f = lambda uv: np.stack([(uv[:, 0] + r.uniform(0, 2)) / 2.4, (r.integers(0, 11) * .1 + .02 + uv[:, 1] % .06) / 1.2], 1)
        else: o = r.uniform(0, 1, 2); f = lambda uv: (uv + o) / A(LOOKS[look]['rep'])
        self.b.add(None, look, q, N, f(UV), T, UV, 0, tint)
        if caps:
            for k, sg in ((0, -1), (m - 1, 1)):
                c_ = P[k, :-1]; C = np.concatenate([[p[k]], c_]); F = np.array([(0, 1 + i, 1 + (i + 1) % n) for i in range(n)]); nn = t[k] * sg
                if np.cross(C[1] - C[0], C[2] - C[0]) @ nn < 0: F = F[:, ::-1]
                d = C - p[k]; uv = np.stack([d @ s[k], d @ w[k]], 1); self.b.add(None, look, C, np.broadcast_to(nn, C.shape), f(uv), F, uv, 0, tint)

    def label(self, name, P00, ex, ey, off=.0002, bend=None, seg=1, tint=1.0):
        """A printed patch: P00 top left, ex along the print, ey down it, both in metres."""
        x, y, w, h = LABEL[name]; P00, ex, ey = V(*P00), V(*ex), V(*ey); u, v = np.meshgrid(np.linspace(0, 1, seg + 1), [0, 1], indexing='ij'); n = norm(np.cross(ey, ex)); P = P00 + ex * u.reshape(-1, 1) + ey * v.reshape(-1, 1) + n * off; N = np.broadcast_to(n, P.shape)
        if bend: P, N = bend(u.ravel(), v.ravel())
        i = np.arange(seg) * 2; T = np.concatenate([np.stack([i, i + 1, i + 3], 1), np.stack([i, i + 3, i + 2], 1)])
        if np.cross(P[T[0, 1]] - P[T[0, 0]], P[T[0, 2]] - P[T[0, 0]]) @ N[0] < 0: T = T[:, ::-1]
        self.b.add(None, 'labels', P, N, np.stack([x + u.ravel() * w, y + v.ravel() * h], 1), T, np.stack([u.ravel() * np.linalg.norm(ex), v.ravel() * np.linalg.norm(ey)], 1), 0, tint)


def scan(name, shape=None):
    d = np.load(f'{CACHE}/{name}.npz'); p = Prop()
    for k in d['keys']:
        LOOKS[f'p_{k}'] = L(f'p_{k}', SCAN_MAT.get(name, 'steel'), 'core_steel', alpha=str(k) in ALPHA, rough=.68 if name == 'rubble_bag' else 1.0); P, N = d[f'{k}/P'], d[f'{k}/N']; P, N = bend(P, N, shape) if shape else (P, N); p.b.add(None, f'p_{k}', P, N, d[f'{k}/UV'], d[f'{k}/T'], P[:, [0, 2]], 0, (.62, .72, .74) if name == 'cement_bag' else 1.0)
    if name in EXTRA: EXTRA[name](p)
    return p.b


def bend(P, N, shape):
    """A mesh with every point moved by `shape`, its normals turned with it."""
    a = norm(np.cross(N, np.where(np.abs(N[:, :1]) < .7, [[1., 0, 0]], [[0, 1., 0]]))); b = np.cross(N, a); h = 1e-4; at = lambda q: shape(q)
    return at(P), norm(np.cross(at(P + h * a) - at(P - h * a), at(P + h * b) - at(P - h * b)))


def cords(p):
    """The cords that keep a stepladder from opening further, knotted through its sides."""
    t = np.linspace(0, 1, 16)
    for sz, sag in ((-1, .030), (1, .042)):
        p.sweep(None, 'cloth', np.stack([-.303 + .597 * t, .42 + .012 * t - sag * 4 * t * (1 - t), sz * (.2235 - .012 * t)], 1), .0036, n=7, tint=(.86, .78, .62))
        for x, y, z in ((-.303, .42, .2265), (.294, .432, .2125)): p.turn(None, 'cloth', [(0, .0075), (.0055, .005), (.0078, 0), (.0055, -.005), (0, -.0075)], (x, y, sz * z), n=8, tint=(.80, .72, .56))


EXTRA = {'stepladder': cords}
MADE = {}


def made(f): MADE[f.__name__] = f; return f


def knocked(P, T):
    """The bench top as years have left it: its long corners rounded and dented, its four corners blunt."""
    r = np.random.default_rng(63); P = P.copy()
    for s in (-1, 1):
        top, low = np.hypot(T - P[:, 1], .35 - s * P[:, 2]), np.hypot(P[:, 1] - T + .045, .35 - s * P[:, 2]); d, u = np.full(len(P), .0012), np.zeros(len(P))
        for x, w, a in zip(r.uniform(-.88, .88, 40), r.uniform(.005, .015, 40), .0008 + .0038 * r.random(40) ** 3): d = d + a * np.exp(-((P[:, 0] - x) / w) ** 2)
        for x, w, a in zip(r.uniform(-.88, .88, 12), r.uniform(.006, .015, 12), r.uniform(.0008, .0025, 12)): u = u + a * np.exp(-((P[:, 0] - x) / w) ** 2)
        a, b = d * np.exp(-(top / .008) ** 2), u * np.exp(-(low / .007) ** 2); P[:, 1] += -.7 * a + .7 * b; P[:, 2] -= s * .8 * (a + b)
        for e in (-1, 1):
            q = np.hypot(.9 - e * P[:, 0], .35 - s * P[:, 2]); c = r.uniform(.004, .009) * np.exp(-(q / .012) ** 2) * (.6 + .4 * np.exp(-(T - P[:, 1]) / .02)); P[:, 0] -= e * .7 * c; P[:, 2] -= s * .7 * c
    return P


@made
def bench():
    p = Prop(); T = .9; r = np.random.default_rng(3); worn = lambda row, u, down: np.stack([u, (row + down) / .42], 1)
    for i in range(3):      # top planks share one painted, scarred image
        z = (i - 1) * .2335
        for ax, sg, P, N, F, shp in rbox((1.8, .045, .2325), .004, 2, (4 if i == 1 else 150, 1, 1)):
            P = P + (0, T - .0225 + (.0004 * (i - 1)), z); o = [k for k in range(3) if k != ax]; lk = 'bench_top' if ax == 1 else 'bench_edge' if ax == 2 and i != 1 and sg == i - 1 else 'timber'
            if ax == 1: uv = np.stack([P[:, 0] / 1.8 + .5, (P[:, 2] + .35) / .7], 1)
            elif ax == 0: uv = np.stack([(r.integers(0, 24) * .1 + .05 + (P[:, 2] - z) * .4) / 2.4, (1.125 + (P[:, 1] - T + .0225)) / 1.2], 1)
            else: uv = worn(0 if i == 0 else .045, P[:, 0] / 1.8 + .5, T - P[:, 1]) if lk == 'bench_edge' else np.stack([(P[:, 0] + 1) / 2.4, (.35 + P[:, 1] - T + .0225) / 1.2], 1)
            if i != 1:
                Q = knocked(P, T); G = Q.reshape(*shp, 3); n = np.cross(np.gradient(G, axis=0), np.gradient(G, axis=1)).reshape(-1, 3); n *= np.sign((n * N).sum(1, keepdims=True)); hurt = np.clip(np.linalg.norm(Q - P, axis=1) / .0006, 0, 1)[:, None]; N = norm(N * (1 - hurt) + norm(n) * hurt); P = Q
            tint = 1.0 if lk != 'timber' else np.array((.50, .44, .38)) * (1 + .25 * np.sin(P[:, 2] * 40 + i))[:, None]; p.b.add(None, lk, P, N, uv, F, P[:, o], 0, tint)
    for k, s in enumerate(LY_shapes('bench')[2:]):
        b, at = np.array(s['box']) * 2, V(*s['pos']); long = int(np.argmax(b)); o = 0
        for ax, sg, P, N, F, _ in rbox(b, .003, 1):
            if ax == long: p.box(None, 'timber', b, at, bevel=.003, tint=(.42, .36, .30), faces={(a, g): None for a in range(3) for g in (-1, 1) if (a, g) != (ax, sg)}); continue
            W = P + at; across = 3 - ax - long; down = b[across] / 2 - P[:, across]; o += 1
            if long == 1: row, u = (.28, .35)[(k + o) % 2], ((k * 3 + o) // 2 % 2) * .5 + W[:, 1] / 1.8
            elif across == 1: row, u = (.09 if sg < 0 else .185), (W[:, 0] / 1.8 + .5 if long == 0 else W[:, 2] / 1.8 + .25 + .4 * (at[0] > 0))
            else: row, u = .10 + .085 * (sg > 0), W[:, long] / 1.8 + .5
            p.b.add(None, 'bench_edge', W, N, worn(row, u, down), F, W[:, [i for i in range(3) if i != ax]], 0, 1 + r.normal(0, .05))
    p.box(None, 'plywood', (1.62, .018, .56), (0, .24, 0), bevel=.001, grain=0, tint=.62, faces={(0, 1): 'ply_edge', (0, -1): 'ply_edge', (2, 1): 'ply_edge', (2, -1): 'ply_edge'})
    for sx in (-1, 1):
        for sz in (-1, 1):
            for dy in (-.022, .022): p.turn(None, 'metal_plain', [(0, .006), (.007, .0055), (.0105, .003), (.0115, 0)], (sx * .765 + .0, .8075 + dy, sz * .3151), LY.align_y((0, 0, sz)), n=14, tint=(.34, .31, .28))
        for z in (-.2335, 0, .2335):
            for dz in (-.06, .06): p.screw_head(None, (sx * .80, T + .0004 * round(z / .2335), z + dz), (0, 1, 0), .0048, (.20, .18, .16))
    return p.b


def LY_shapes(mesh): return next(q for q in LAY.props if q['mesh'] == mesh)['shapes']


@made
def sawhorse():
    p = Prop(); r = np.random.default_rng(5)
    for i, s in enumerate(LY_shapes('sawhorse')): p.box(None, 'timber', np.array(s['box']) * 2, s['pos'], s.get('quat'), bevel=.0025, tint=np.array((.86, .82, .76)) * (1 + r.normal(0, .06)))
    for sx in (-1, 1):
        for sz in (-1, 1):
            for d in (0, .03): p.screw_head(None, (sx * .052 + sx * d * .28, .735 - d, sz * .405), LY.qmat(LY.quat('z', sx * 17)) @ V(sx, 0, 0), .0042, (.5, .44, .25))
    return p.b


@made
def ply_sheet():
    p = Prop(); e = {k: 'ply_edge' for k in ((0, 1), (0, -1), (2, 1), (2, -1))}; r = 2.44, 1.22
    for ax, sg, P, N, T, _ in rbox((2.44, .018, 1.22), .0008, 1, (6, 1, 3)):
        o = [k for k in range(3) if k != ax]; uv = np.stack([P[:, 0] / 2.44 + .5, P[:, 2] / 1.22 + .5], 1) if ax == 1 else np.stack([P[:, o[0] if o[0] != 1 else o[1]] / .5, (P[:, 1] + .009) / .072], 1); p.b.add(None, 'plywood' if ax == 1 else 'ply_edge', P, N, uv, T, P[:, o], 0)
    return p.b


@made
def offcut_ply(): p = Prop(); p.box(None, 'plywood', (.42, .018, .19), (0, .009, 0), bevel=.0008, grain=0, seed=4, faces={k: 'ply_edge' for k in ((0, 1), (0, -1), (2, 1), (2, -1))}); return p.b


@made
def batten(): p = Prop(); p.box(None, 'timber', (.045, .045, 1.15), (0, .0225, 0), bevel=.003, tint=.9); return p.b


@made
def stud_long(): p = Prop(); p.box(None, 'timber', (2.4, .045, .095), (0, .0225, 0), bevel=.003, div=(6, 1, 1)); return p.b


def sheet(size, pos, front):
    """A plasterboard sheet: printed back, ivory face, paper folded round the long edges, bare core at the cut ends."""
    p = Prop(); th = int(np.argmin(size)); lng = int(np.argmax(size)); wd = 3 - th - lng
    for ax, sg, P, N, T, _ in rbox(size, .0008, 1, (4, 2, 4)):
        o = [k for k in range(3) if k != ax]; a, b = P[:, lng] / 2.4 + .5, P[:, wd] / 1.2 + .5
        if ax == th: uv = np.stack([a, b * .5 + (0 if sg == front else .5)], 1); lk = 'board'
        elif ax == wd: uv = np.stack([a, .004 + (P[:, th] / SH) * .004 + 0 * b], 1); lk = 'board'
        else: uv = P[:, [wd, th]] / .25; lk = 'gypsum'
        p.b.add(None, lk, P + V(*pos), N, uv, T, P[:, o], 0)
    return p.b


SH = LY.SHEET


@made
def board_flat(): return sheet((2.4, SH, 1.2), (0, SH / 2, 0), 1)
@made
def board_upright(): return sheet((1.2, 2.4, SH), (0, 1.2, -SH / 2), -1)


def bucket(p, r0, r1, h, tint, fill, label, fill_look='adhesive', fill_tint=1.0, smear=.0):
    t = .0022; p.turn(None, 'plastic', [(0, .004), (r0 - .012, .004), (r0 - .006, 0), (r0, .004), (r0 + (r1 - r0) * .80, h * .80), (r1 + .003, h * .805), (r1 + .003, h * .835), (r1 - .0015, h * .84), (r1 - .001, h * .90), (r1 + .0045, h * .905), (r1 + .0045, h * .925), (r1, h * .93), (r1 + .001, h - .004), (r1 + .0035, h - .002), (r1 + .002, h), (r1 - t, h - .001), (r1 - t - .001, h * .9), (r0 - t, .010), (0, .009)], (0, 0, 0), n=44, tint=tint)
    a = np.linspace(-.92, .92, 22); R = r1 + .010; y0 = h * .86; dr = .045      # bail handle resting on the rim side
    p.sweep(None, 'metal_plain', [(R * math.sin(q * math.pi / 2), y0 - math.cos(q * math.pi / 2) * .0 - .055 * math.cos(q * math.pi / 2), R * math.cos(q * math.pi / 2) * 1.0) for q in a], .0019, n=8, tint=(.45, .45, .44))
    if label:
        w = math.pi * .62; rr = lambda v: r0 + (r1 - r0) * (.70 - .52 * v) + .0006
        def bend(u, v): th = math.pi * 1.5 + (.5 - u) * w; return np.stack([rr(v) * np.cos(th), h * (.70 - .52 * v), rr(v) * np.sin(th)], 1), np.stack([np.cos(th), 0 * th, np.sin(th)], 1)
        p.label(label, (0, 0, 0), (.25, 0, 0), (0, -.14, 0), bend=bend, seg=20)
    n = 40; x = np.linspace(0, 1, 16); th = np.linspace(0, 2 * math.pi, n + 1); Rr, Th = np.meshgrid(x, th, indexing='ij'); rf = r0 + (r1 - r0) * fill / h - t; yy = fill + .006 * np.sin(3 * Th + 9 * Rr) * Rr * (1 - Rr) * 4 * smear + .010 * Rr ** 6 * smear + .007 * np.sin(Rr * 14 - Th * 2) * smear * Rr; P = np.stack([rf * Rr * np.cos(Th), yy, rf * Rr * np.sin(Th)], -1); N, T = grid_mesh(P)
    if N[:, 1].sum() < 0: N, T = -N, T[:, ::-1]
    q = P.reshape(-1, 3); p.b.add(None, fill_look, q, N, q[:, [0, 2]] / A(LOOKS[fill_look]['rep']), T, q[:, [0, 2]], 0, fill_tint)


@made
def bucket_adhesive(): p = Prop(); bucket(p, .118, .1345, .300, (.70, .69, .64), .215, 'thinset', smear=1.0); p.loft('timber', [(.045, .23, .02), (.07, .33, .035), (.085, .395, .045)], .024, .024, tint=(.8, .74, .66)); return p.b
@made
def bucket_mix(): p = Prop(); bucket(p, .125, .1495, .285, (.032, .033, .035), .070, None, 'plastic', (.30, .29, .27), .0); return p.b
@made
def bucket_compound(): p = Prop(); bucket(p, .120, .1345, .250, (.68, .69, .68), .19, 'compound', 'adhesive', (1.35, 1.35, 1.38), .8); return p.b


@made
def tile_box():
    p = Prop(); p.box(None, 'cardboard', (.215, .110, .21), (0, .055, 0), bevel=.0022, seg=2); p.box(None, 'plastic', (.0482, .1114, .2120), (0, .055, 0), bevel=.002, tint=(.58, .44, .26))
    for sx in (-1, 1): p.label('tilebox', (.09, .098, -.1052) if sx < 0 else (-.09, .098, .1052), (-.18, 0, 0) if sx < 0 else (.18, 0, 0), (0, -.085, 0))
    p.label('tilebox', (-.1077, .096, -.09), (0, 0, .18), (0, -.085, 0)); return p.b


def tile_piece(poly):
    """A glazed tile or a broken bit of one: glaze above, biscuit on the sides and below."""
    p = Prop(); q = A(poly, float); n = len(q); y0, y1 = 0, .008; c = q.mean(0); inn = q + norm(c - q) * .0012; tri = np.array([(0, i + 1, i) for i in range(1, n - 1)])
    up = np.c_[inn[:, 0], np.full(n, y1), inn[:, 1]]; g = np.cross(up[tri[0][1]] - up[tri[0][0]], up[tri[0][2]] - up[tri[0][0]]); tri = tri if g[1] > 0 else tri[:, ::-1]; p.b.add(None, 'tile', up, np.broadcast_to(V(0, 1, 0), up.shape), np.stack([.125 + q[:, 0] / .8, .125 + q[:, 1] / .4], 1), tri, q, 0)
    dn = np.c_[q[:, 0], np.full(n, y0), q[:, 1]]; p.b.add(None, 'tile_body', dn, np.broadcast_to(V(0, -1, 0), dn.shape), q / .25, tri[:, ::-1], q, 0)
    for i in range(n):
        j = (i + 1) % n; e = norm(q[j] - q[i]); nr = V(e[1], 0, -e[0]); nr = nr if nr[[0, 2]] @ (q[i] - c) > 0 else -nr; P = A([up[i], up[j], [q[i][0], y1 - .0012, q[i][1]], [q[j][0], y1 - .0012, q[j][1]], dn[i], dn[j]]); N = A([(0, 1, 0), (0, 1, 0), nr, nr, nr, nr], float); T = A([(0, 1, 3), (0, 3, 2), (2, 3, 5), (2, 5, 4)]); T = T if np.cross(P[3] - P[2], P[5] - P[2]) @ nr > 0 else T[:, ::-1]; p.b.add(None, 'tile_body', P, N, np.stack([P[:, 0] + P[:, 2], P[:, 1]], 1) / .25, T, np.stack([P[:, 0], P[:, 1]], 1), 0)
    return p.b


@made
def tile_loose(): return tile_piece([(-.099, -.049), (.099, -.049), (.099, .049), (-.099, .049)])
@made
def tile_half(): return tile_piece([(-.0525, -.049), (.050, -.049), (.0525, .049), (-.0525, .049)])
@made
def tile_shard(): return tile_piece([(-.035, -.030), (.022, -.028), (.035, .004), (.006, .030), (-.030, .018)])
@made
def tile_shard2(): return tile_piece([(-.0275, -.012), (.004, -.025), (.0275, .006), (-.010, .025)])


@made
def notched_trowel():
    p = Prop(); st = (.55, .55, .54); p.box(None, 'metal_plain', (.28, .0012, .114), (0, .0006, .004), bevel=.0003, tint=st)
    for i in range(12): p.box(None, 'metal_plain', (.0115, .0012, .009), (-.128 + i * .0233, .0006, -.0570), bevel=.0002, tint=st)
    for i in range(5): p.box(None, 'metal_plain', (.009, .0012, .0115), (-.1445, .0006, -.040 + i * .022), bevel=.0002, tint=st)
    p.box(None, 'metal_plain', (.17, .004, .016), (0, .003, 0), bevel=.001, tint=st)
    for x in (-.060, .060): p.loft('metal_plain', [(x, .004, 0), (x * 1.02, .030, 0), (x * .95, .055, 0)], .008, .008, 2, 10, st, up=(1, 0, 0))
    p.loft('timber', [(-.064, .055, 0), (-.055, .055, 0), (-.03, .057, 0), (.0, .058, 0), (.03, .057, 0), (.055, .055, 0), (.064, .055, 0)], (.016, .024, .028, .031, .029, .025, .017), (.016, .024, .029, .032, .030, .025, .017), 2, 18, (.72, .50, .34)); p.box(None, 'adhesive', (.12, .003, .05), (.04, .0025, -.020), bevel=.0014); return p.b


def welded(P, T):
    """Smooth normals of a mesh that shares its corners."""
    f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]); N = np.zeros_like(P); [np.add.at(N, T[:, i], f) for i in range(3)]; return norm(N)


def chunk(d):
    """A piece broken out of the wall: sanded plaster with its skim coat and paint on one face, or a lump of brick. The hull in the layout is what it was before its edges crumbled, so it always lies inside."""
    s, t = d['dims']; r = np.random.default_rng(hash_(d['id'])); brick = d['mat'] == 'brick'; ring = A(d['shapes'][0]['hull'], float)[::2][:, [0, 2]]; n = len(ring); per = np.linalg.norm(np.roll(ring, -1, 0) - ring, axis=1); M = int(np.clip(per.sum() / .007, 16, 60)); R = 5 if s > .05 else 4 if s > .03 else 3
    at = np.linspace(0, per.sum(), M, endpoint=False); L = np.concatenate([[0], np.cumsum(per)]); q = np.concatenate([ring, ring[:1]]); O = np.stack([np.interp(at, L, q[:, k]) for k in (0, 1)], 1); c = O.mean(0); rad = np.linalg.norm(O - c, axis=1, keepdims=True); D = (O - c) / rad
    wave = lambda hi, fall: (lambda w: (w - w.min()) / max(np.ptp(w), 1e-9))(sum(np.cos(2 * math.pi * k * at / at[-1] + r.uniform(0, 6.28)) * r.normal(0, 1) / k ** fall for k in range(2, hi)))      # how far the break bites in, 0 to 1
    bite = .16 * wave(6, .6) * s; lean = .12 * rad[:, 0] + (.35 * wave(5, .5) if not brick else .30 * wave(4, .3)) * t
    crag = sum(ndi.gaussian_filter(r.standard_normal((R + 3, M)), (g * .6, g), mode=('nearest', 'wrap')) * g * w_ for g, w_ in ((3.0, 1.0), (1.3, .8), (.6, .5))); crag = (crag - crag.min()) / np.ptp(crag) * (.011 if brick else .0075) * min(1, s / .05)      # the break itself, rough in every direction
    rows = [(0, .10), (.0, 0)] + [(k / R, 0) for k in range(1, R)] + [(1 - (.0025 / t if not brick else .06), 0), (1, .0)]; P = []
    for k, (f, inn) in enumerate(rows): rough = (.0016 if k < len(rows) - 2 else .0006) * r.standard_normal(M) * min(1, s / .04) * (2 if brick else 1); y = np.full(M, f * t) + (.12 * t * r.standard_normal(M) / R if 1 < k < len(rows) - 2 else 0); P.append(np.stack([*(c + D * (rad - bite[:, None] - (lean * f)[:, None] - (np.abs(rough) + crag[k] + (.005 * ((2 * f - 1) ** 4) * min(1, s / .04) if brick else 0))[:, None] - inn * rad)).T, y.clip(0, t)], 1)[:, [0, 2, 1]])
    top = P[-1]; K = len(rows); P = np.concatenate(P); a = np.arange(M); b = (a + 1) % M; T = np.concatenate([np.concatenate([np.stack([k * M + a, (k + 1) * M + b, k * M + b], 1), np.stack([k * M + a, (k + 1) * M + a, (k + 1) * M + b], 1)]) for k in range(K - 1)])
    if np.cross(P[T[M * 2, 1]] - P[T[M * 2, 0]], P[T[M * 2, 2]] - P[T[M * 2, 0]]) @ np.array([D[0, 0], 0, D[0, 1]]) < 0: T = T[:, ::-1]
    # the painted face: it has flaked back from the break here and there
    flake = (.0010 + .006 * wave(M // 2, .5) ** 2) * min(1, s / .05); w1 = np.concatenate([top] + [np.stack([c[0] + (top[:, 0] - c[0]) * g - D[:, 0] * flake * (g > .5), np.full(M, t) + (0 if g > .9 else r.normal(0, .0003)), c[1] + (top[:, 2] - c[1]) * g - D[:, 1] * flake * (g > .5)], 1) for g in (1 - 1e-3, .55)] + [np.array([[c[0], t, c[1]]])])
    F = lambda i: np.concatenate([np.stack([i * M + a, i * M + b, (i + 1) * M + b], 1), np.stack([i * M + a, (i + 1) * M + b, (i + 1) * M + a], 1)]); fan = np.stack([2 * M + a, 2 * M + b, np.full(M, 3 * M)], 1); rim, face = F(0), np.concatenate([F(1), fan])
    if np.cross(w1[fan[0, 1]] - w1[fan[0, 0]], w1[fan[0, 2]] - w1[fan[0, 0]])[1] < 0: rim, face = rim[:, ::-1], face[:, ::-1]
    down = not brick and r.random() < (.45 if s > .03 else .3); p = Prop(); turn = lambda P_, T_: (P_ * [1, -1, 1] + [0, t, 0], T_[:, ::-1]) if down else (P_, T_)
    if down:        # the back of it: keyed into the bricks, so it is lumpy
        base = P[:M]; back = np.concatenate([base] + [np.stack([c[0] + (base[:, 0] - c[0]) * g, np.abs(r.normal(0, .0016, M)) * min(1, s / .05), c[1] + (base[:, 2] - c[1]) * g], 1) for g in (.72, .4)] + [np.array([[c[0], .001, c[1]]])]); bT = np.concatenate([F(0), F(1), fan])
        if np.cross(back[bT[0, 1]] - back[bT[0, 0]], back[bT[0, 2]] - back[bT[0, 0]])[1] > 0: bT = bT[:, ::-1]
        T = np.concatenate([T, bT[:, :] + len(P)]); P = np.concatenate([P, back])
    body = A((1, .97, .95)) * r.uniform(.8, 1.05) if brick else A((.86, .81, .73)) * r.uniform(.86, 1.06); skim = A((1.12, 1.11, 1.08)); lk = 'core_brick' if brick else 'plaster_edge'; o = r.uniform(0, 1, 2)
    def put(P_, T_, look, uv, tint): P_, T_ = turn(P_, T_); p.b.add(None, look, P_, welded(P_, T_), uv, T_, P_[:, [0, 2]], 0, tint)
    if brick: put(P, T, lk, np.stack([(.115 + (P[:, 0] + .6 * P[:, 1]) * .8) / .9, (.0335 + (P[:, 2] + .5 * P[:, 1]) * .42) / .45], 1), body)
    else: put(P, T, lk, np.stack([P[:, 0] + .7 * P[:, 1], P[:, 2] + .7 * P[:, 1]], 1) / .5 + o, np.where((P[:, 1:2] > t - .0030), skim, body))
    if not down:
        flat = np.stack([w1[:, 0] + .1, w1[:, 2]], 1)
        if brick: put(w1, np.concatenate([rim, face]), lk, np.stack([(.115 + w1[:, 0] * .8) / .9, (.0335 + w1[:, 2] * .42) / .45], 1), body * .92)
        else:
            put(w1, rim, lk, flat / .5 + o, skim); green = r.random() < .5; bare = r.random() < .2
            put(w1, face, 'plaster_edge' if bare else 'chip_paint', flat / .5 + o if bare else np.stack([(.62 + r.uniform(-.2, .25) + w1[:, 0]) / 12, ((2.55 + r.uniform(-.15, .2) if green else r.uniform(.5, 1.6)) + w1[:, 2]) / 3.2125], 1), skim * .97 if bare else 1.0)
    return p.b


@made
def screw_box():
    p = Prop(); S = LY_shapes('screw_box')
    for i, s in enumerate(S): p.box(None, 'cardboard', np.array(s['box']) * 2, s['pos'], s.get('quat'), bevel=.0004, seed=i, tint=1.15)
    b = S[2]['box']; z = S[2]['pos'][2] - b[2]; p.label('screws', (.072, .070, z), (-.144, 0, 0), (0, -.066, 0)); z = S[1]['pos'][2] + b[2]; p.label('screws', (-.072, .070, z), (.144, 0, 0), (0, -.066, 0)); return p.b


@made
def screw():
    """5 x 50 countersunk wood screw, head up +Y, thread modelled."""
    p = Prop(); h = .025; r = .0025; tin = (.72, .58, .30); n, m = 11, 62; y = np.linspace(h - .0045, -h + .0002, m); th = np.linspace(0, 2 * math.pi, n + 1); Y, Th = np.meshgrid(y, th, indexing='ij'); core = np.where(y > .006, .00185, .00155) * np.clip((y + h) / .006, .06, 1); full = .0024 * np.clip((y + h) / .007, .10, 1); ph = (Y / .0027 + Th / (2 * math.pi)) % 1; thread = np.clip(1 - np.abs(ph - .5) / .20, 0, 1) * (Y < .006); R = core[:, None] + (full - core)[:, None] * thread
    P = np.stack([R * np.cos(Th), Y, R * np.sin(Th)], -1); N, T = grid_mesh(P); N = N.reshape(P.shape); N[:, 0] = N[:, -1] = norm(N[:, 0] + N[:, -1]); N = N.reshape(-1, 3); q = P.reshape(-1, 3)
    if (N[:, [0, 2]] * q[:, [0, 2]]).sum() < 0: N, T = -N, T[:, ::-1]
    p.b.add(None, 'metal_plain', q, N, np.stack([Th.ravel() * .002, Y.ravel()], 1) / .4, T, np.stack([Th.ravel() * .002, Y.ravel()], 1), 0, tin); p.turn(None, 'metal_plain', [(.0018, -.0040), (.0038, -.0010), (.0040, -.0004), (.0039, 0), (.0021, 0), (.0009, -.0016), (0, -.0018)], (0, h, 0), n=16, tint=tin)
    for a in (0, 90): p.box(None, 'metal_plain', (.0046, .0003, .0008), (0, h - .00005, 0), LY.quat('y', a), bevel=0, tint=(.05, .04, .03))
    return p.b


@made
def claw_hammer():
    p = Prop(); st = (.40, .40, .40); br = (.60, .60, .60); y = .012; x = .128
    p.loft('metal_plain', [(x, y, .066), (x, y, .063), (x, y, .050), (x, y, .046), (x, y, .036), (x, y, .026)], (.0265, .0290, .0290, .0245, .0205, .024), (.0235, .0240, .0240, .0225, .0190, .0225), 2.2, 24, br, up=(0, 1, 0))
    p.loft('metal_plain', [(x, y, .028), (x, y, .016), (x, y, -.012), (x, y, -.018)], (.026, .0315, .0315, .027), (.0232, .0240, .0240, .0225), 5, 24, st)
    for s in (-1, 1): k = np.linspace(0, 1, 9); p.loft('metal_plain', [(x + s * (.0062 + .0030 * q) , y, -.014 - .050 * q) if False else (x - .026 * q ** 2.2 + 0 * s, y + s * (.0062 + .0016 * q), -.014 - .052 * q) for q in k], .0215 - .0150 * k, .0088 - .0046 * k, 4, 14, st)
    X = [.112, .09, .05, 0, -.05, -.10, -.14, -.158]; p.loft('timber', [(v, .0118, 0) for v in X], (.0215, .0215, .023, .026, .028, .030, .030, .024), (.0165, .0160, .0165, .0185, .0195, .0205, .0205, .016), 2.6, 20, (.92, .80, .62)); p.loft('metal_plain', [(.146, .012, 0), (.1435, .012, 0)], .020, .014, 3, 16, (.5, .42, .30)); return p.b


@made
def f_clamp():
    p = Prop(); st = (.52, .52, .51); blk = (.035, .036, .038); y = .016; p.box(None, 'metal_plain', (.36, .008, .020), (0, y, 0), bevel=.0012, tint=st)
    for i in range(38): p.box(None, 'metal_plain', (.0012, .0082, .0205), (-.165 + i * .0085, y, 0), bevel=0, tint=(.30, .30, .29), skip=[(0, 1), (0, -1)])
    p.loft('metal_plain', [(.172, y, -.016), (.172, y, .0), (.172, y, .045), (.172, y, .088), (.172, y, .103)], (.022, .023, .020, .017, .019), (.021, .022, .018, .015, .017), 4, 18, blk); p.loft('metal_plain', [(.06, y, -.016), (.06, y, .0), (.06, y, .045), (.06, y, .086), (.06, y, .100)], (.026, .027, .023, .022, .023), (.024, .025, .021, .022, .023), 4, 18, blk)
    p.sweep(None, 'metal_plain', [(.150, y, .090), (.10, y, .090), (.02, y, .090)], .0055, n=14, tint=st); p.turn(None, 'plastic', [(0, .006), (.0125, .005), (.0135, 0), (.0125, -.004), (0, -.005)], (.152, y, .090), LY.align_y((1, 0, 0)), n=20, tint=(.55, .10, .05))
    X = np.linspace(.024, -.078, 9); p.loft('timber', [(x, y, .090) for x in X], (.018, .024, .027, .0275, .0275, .0275, .027, .024, .014), (.018, .024, .027, .0275, .0275, .0275, .027, .024, .014), 2.3, 20, (.95, .56, .34)); return p.b


@made
def paint_tin():
    p = Prop(); p.turn(None, 'paint_tin', [(.0775, .006), (.0775, .160)], (0, 0, 0), n=48, smooth_deg=30); m = (.62, .62, .61)
    p.turn(None, 'metal_plain', [(0, .003), (.074, .003), (.0755, 0), (.0785, .0008), (.0788, .005), (.0775, .007)], (0, 0, 0), n=48, tint=m); p.turn(None, 'metal_plain', [(.0775, .159), (.0788, .162), (.0788, .1695), (.0765, .1715), (.070, .1715), (.0675, .1690), (.0665, .1650), (.064, .1640), (0, .1640)], (0, 0, 0), n=48, tint=m); a = np.linspace(-.98, .98, 26)
    p.sweep(None, 'metal_plain', [(.0815 * math.sin(q * math.pi / 2), .128 - .070 * math.cos(q * math.pi / 2), .0815 * math.cos(q * math.pi / 2)) for q in a], .0016, n=8, tint=m)
    for s in (-1, 1): p.turn(None, 'metal_plain', [(0, .0055), (.005, .005), (.009, .002), (.010, 0)], (s * .0772, .128, 0), LY.align_y((s, 0, 0)), n=16, tint=m)
    p.turn(None, 'ceramic', [(.0, .1652), (.046, .1650), (.053, .1646), (.056, .1641)], (.004, 0, -.003), n=30, tint=(.75, .73, .67)); return p.b


@made
def masking_tape():
    p = Prop(); t = (.70, .57, .33); p.turn(None, 'plastic', [(.0385, .0006), (.0515, .0004), (.052, .001), (.052, .024), (.0515, .0246), (.0385, .0244)], (0, 0, 0), n=48, tint=t, smooth_deg=50); p.turn(None, 'cardboard', [(.0385, .0246), (.0382, .0248), (.0372, .0248), (.0370, .0244), (.0370, .0006), (.0372, .0002), (.0385, .0002)], (0, 0, 0), n=48, inner=True, tint=1.2); p.box(None, 'plastic', (.022, .0238, .0004), (.0410, .0125, .0342), LY.quat('y', 62), bevel=0, tint=t); return p.b


@made
def spirit_level():
    p = Prop(); al = (.66, .50, .05); p.box(None, 'plastic', (.594, .0032, .022), (0, .0484, 0), bevel=.0008, tint=al); p.box(None, 'plastic', (.594, .0032, .022), (0, .0016, 0), bevel=.0008, tint=al)
    for a, b in ((-.297, -.262), (-.202, -.045), (.045, .202), (.262, .297)): p.box(None, 'plastic', (b - a, .0445, .0055), ((a + b) / 2, .025, 0), bevel=.0006, tint=al)
    for x in (-.232, .232, 0): p.box(None, 'plastic', (.060 if x else .090, .0445, .0125), (x, .025, 0), bevel=.003, seg=2, tint=(.03, .031, .033))
    for x, d in ((-.232, (0, 1, 0)), (.232, (0, 1, 0)), (0, (1, 0, 0))): p.sweep(None, 'ceramic', [V(x, .025, .0) - V(*d) * .017, V(x, .025, .0) + V(*d) * .017], .0072, n=16, tint=(.34, .60, .07)); [p.sweep(None, 'plastic', [V(x, .025, 0) + V(*d) * (s - .0004), V(x, .025, 0) + V(*d) * (s + .0004)], .0074, n=16, tint=(.02, .02, .02), caps=False) for s in (-.0055, .0055)]
    for s in (-1, 1): p.box(None, 'plastic', (.006, .050, .0222), (s * .297, .025, 0), bevel=.0014, seg=2, tint=(.03, .031, .033))
    p.label('level', (-.19, .041, .0028), (.13, 0, 0), (0, -.032, 0)); return p.b


@made
def pencil():
    p = Prop(); r = .0036; c = (.52, .045, .035); X = lambda x: (x, r, 0); p.loft('plastic', [X(-.082), X(.062)], .0072, .0072, 2, 6, c); p.loft('timber', [X(.062), X(.0755)], (.0070, .0024), (.0070, .0024), 2, 12, (1.25, 1.15, 1.0)); p.loft('plastic', [X(.0755), X(.082), X(.086)], (.0024, .0009, .0004), (.0024, .0009, .0004), 2, 8, (.04, .04, .042)); p.loft('plastic', [X(-.086), X(-.082)], .0070, .0070, 2, 8, (.03, .03, .03)); return p.b


@made
def coffee_cup():
    p = Prop(); w = (.70, .69, .64); p.turn(None, 'ceramic', [(0, .003), (.027, .003), (.030, 0), (.034, .0015), (.0385, .010), (.0405, .030), (.0408, .070), (.0408, .0925), (.0400, .0948), (.0385, .0935), (.0372, .070), (.0366, .020), (.030, .009), (0, .008)], (0, 0, 0), n=44, tint=w, smooth_deg=60); k = np.linspace(-1.62, 1.62, 20); p.loft('ceramic', [(.0395 + .030 * math.cos(a), .049 + .0285 * math.sin(a), 0) for a in k], .0125, .0085, 2.4, 14, w, up=(0, 0, 1), caps=False)
    p.turn(None, 'ceramic', [(0, .058), (.034, .058), (.0372, .0590)], (0, 0, 0), n=40, inner=True, tint=(.055, .028, .013))
    def bend(u, v): th = math.pi * 1.0 + (.5 - u) * 2.0; return np.stack([.0411 * np.cos(th), .082 - .050 * v, .0411 * np.sin(th)], 1), np.stack([np.cos(th), 0 * th, np.sin(th)], 1)
    p.label('cup', (0, 0, 0), (.08, 0, 0), (0, -.05, 0), bend=bend, seg=16); return p.b


@made
def cable_reel():
    p = Prop(); q = LY.quat('x', 90); blk, org = (.030, .031, .033), (.62, .17, .025); C = V(0, .150, 0)
    for s in (-1, 1): p.turn(None, 'plastic', [(0, .010), (.030, .010), (.034, .006), (.060, .005), (.064, .008), (.120, .008), (.124, .004), (.132, .005), (.1345, .001), (.1335, -.004), (.060, -.003), (.056, -.002)] if s > 0 else [(0, .006), (.120, .006), (.126, .003), (.1345, .003), (.1345, -.002), (.056, -.003)], C + V(0, 0, s * .062), LY.quat('x', 90 * s), n=48, tint=org)
    a = np.linspace(0, 2 * math.pi * 17, 17 * 22); z = .050 * (2 / math.pi) * np.arcsin(np.sin(a / (2 * math.pi) * math.pi / 8.5)); rr = .108 + .0045 * np.sin(a * .37) ; p.sweep(None, 'plastic', np.stack([rr * np.cos(a), .150 + rr * np.sin(a), z], 1), .0050, n=8, tint=(.035, .036, .038)); p.sweep(None, 'plastic', [(0, .150, -.054), (0, .150, .054)], .104, n=36, tint=(.035, .036, .038))
    for s in (-1, 1): p.sweep(None, 'metal_plain', [(-.145, .010, s * .088), (-.125, .012, s * .090), (-.02, .150, s * .092), (0, .262, s * .088), (.0, .300, s * .070), (0, .306, s * .045)], .0082, n=12, tint=blk); p.sweep(None, 'metal_plain', [(-.02, .150, s * .092), (.10, .030, s * .090), (.145, .010, s * .088)], .0082, n=12, tint=blk)
    for x in (-.145, .145): p.sweep(None, 'metal_plain', [(x, .010, -.098), (x, .010, .098)], .0095, n=12, tint=blk)
    p.sweep(None, 'plastic', [(0, .306, -.055), (0, .306, .055)], .0145, n=16, tint=blk); p.sweep(None, 'plastic', [(0, .150, .070), (0, .150, .078)], .040, n=30, tint=(.05, .05, .052))
    for k in range(4): b = k * math.pi / 2 + .6; p.box(None, 'plastic', (.030, .030, .006), (.022 * math.cos(b) * 1.0, .150 + .022 * math.sin(b), .0785), bevel=.002, tint=(.10, .10, .102)) if k in (0, 2) else None
    return p.b


@made
def draped_counter():
    """A dust sheet dropped over the old counter by Blender's cloth solver, cached."""
    f = '/tmp/room/build/drape.npz'
    if not os.path.exists(f): drape(f)
    d = np.load(f); nx, ny = 136, 102; G = d['P'].reshape(nx, ny, 3)
    # a crease that runs across the threads comes out of the solver as a saw: ease it, then draw it on a finer weave whose quads are split along the crease
    for a in (.5, -.52) * 5: E = np.pad(G, ((1, 1), (1, 1), (0, 0)), mode='reflect', reflect_type='odd'); G = G + a * ((E[2:, 1:-1] + E[:-2, 1:-1] + E[1:-1, 2:] + E[1:-1, :-2]) / 4 - G)
    m, n = 2 * nx - 1, 2 * ny - 1; g = np.stack(np.meshgrid(np.arange(m) / 2, np.arange(n) / 2, indexing='ij')); G = np.stack([ndi.map_coordinates(G[..., k], g, order=3, mode='nearest') for k in range(3)], -1); G[..., 1] = np.maximum(G[..., 1], .001); P = G.reshape(-1, 3); UV = np.stack([g[0].ravel() / (nx - 1), g[1].ravel() / (ny - 1)], 1)
    i = (np.arange(m - 1)[:, None] * n + np.arange(n - 1)).ravel(); a, b, c, e = i, i + n, i + n + 1, i + 1; short = np.linalg.norm(P[a] - P[c], axis=1) < np.linalg.norm(P[b] - P[e], axis=1); T = np.concatenate([np.where(short[:, None], np.stack([a, b, c], 1), np.stack([a, b, e], 1)), np.where(short[:, None], np.stack([a, c, e], 1), np.stack([b, c, e], 1))])
    me = bpy.data.meshes.new('d'); me.from_pydata(P.tolist(), [], T.tolist()); uv = me.uv_layers.new(name='u'); uv.data.foreach_set('uv', UV[T.ravel()].ravel()); o = bpy.data.objects.new('d', me); bpy.context.scene.collection.objects.link(o); q = o.modifiers.new('d', 'DECIMATE'); q.ratio = .42; o = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    P = np.empty(len(o.vertices) * 3); o.vertices.foreach_get('co', P); P = P.reshape(-1, 3); T = np.empty(len(o.polygons) * 3, int); o.polygons.foreach_get('vertices', T); T = T.reshape(-1, 3); w = np.empty(len(T) * 6); o.uv_layers[0].data.foreach_get('uv', w); UV = np.zeros((len(P), 2)); UV[T.ravel()] = w.reshape(-1, 2); N = welded(P, T)
    if N[:, 1].mean() < 0: N, T = -N, T[:, ::-1]
    p = Prop(); p.b.add(None, 'cloth_sheet', P, N, UV, T, UV * [2.46, 1.94], 0)
    # the counter itself, which shows where the sheet hangs short
    p.box(None, 'frame_painted', (1.24, .79, .47), (0, .475, 0), bevel=.002); p.box(None, 'plastic', (1.18, .08, .42), (0, .04, 0), bevel=0, tint=(.10, .09, .08)); p.box(None, 'timber', (1.28, .026, .53), (0, .884, 0), bevel=.004, grain=0, tint=(.52, .40, .30))
    for sz in (-1, 1):
        for x, y, w, h in [(0, .835, 1.26, .07), (0, .125, 1.26, .09)] + [(x, .475, .07, .65) for x in (-.595, -.2, .2, .595)]: p.box(None, 'frame_painted', (w, h, .014), (x, y, sz * .242), bevel=.003)
    return p.b


def drape(f, nx=136, ny=102):
    bpy.ops.wm.read_factory_settings(use_empty=True); s = bpy.context.scene; u, v = np.meshgrid(np.linspace(0, 1, nx), np.linspace(0, 1, ny), indexing='ij'); r = np.random.default_rng(2); X = np.stack([-.83 + u * 2.46, -1.26 + v * 1.94, 1.02 + .03 * np.sin(u * 9 + 1) * np.sin(v * 8) + .05 * u], -1).reshape(-1, 3)      # it starts clear of both walls
    c, k = math.cos(.045), math.sin(.045); X[:, :2] = X[:, :2] @ np.array([[c, k], [-k, c]]); i = (np.arange(nx - 1)[:, None] * ny + np.arange(ny - 1)).ravel(); q = np.stack([i, i + ny, i + ny + 1, i + 1], 1); me = bpy.data.meshes.new('c'); me.from_pydata(X.tolist(), [], q.tolist()); o = bpy.data.objects.new('c', me); s.collection.objects.link(o)
    def coll(loc, dim, fr):
        bpy.ops.mesh.primitive_cube_add(size=1, location=loc); b = bpy.context.object; b.scale = dim; bpy.ops.object.transform_apply(scale=True); m = b.modifiers.new('b', 'BEVEL'); m.width = .012; m.segments = 2; b.modifiers.new('x', 'COLLISION'); b.collision.thickness_outer = .004; b.collision.cloth_friction = fr
    coll((0, 0, .455), (1.30, .56, .91), 22); coll((0, 0, -.25), (6, 6, .5), 30); coll((-.35, .02, .955), (.34, .30, .10), 20); coll((-1.13, 0, 1), (.4, 5, 2), 4); coll((0, .97, 1), (5, .4, 2), 4); m = o.modifiers.new('cl', 'CLOTH'); t = m.settings; t.quality = 8; t.mass = .22; t.tension_stiffness = 22; t.compression_stiffness = 22; t.shear_stiffness = 6; t.bending_stiffness = .16; t.air_damping = 1.2; m.collision_settings.use_self_collision = True; m.collision_settings.self_distance_min = .004; m.collision_settings.distance_min = .004; m.collision_settings.collision_quality = 3; n = 95; m.point_cache.frame_end = n; s.frame_end = n
    for fr in range(1, n + 1): s.frame_set(fr)
    ev = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); P = np.empty(len(ev.vertices) * 3); ev.vertices.foreach_get('co', P); P = P.reshape(-1, 3); P = np.stack([P[:, 0], P[:, 2], -P[:, 1]], 1); print('drape', P.min(0), P.max(0)); np.savez(f, P=P, UV=np.stack([u.ravel(), v.ravel()], 1), T=np.concatenate([q[:, :3], q[:, [0, 2, 3]]]))


LAY = LY.build()


def library():
    out = {}
    for d in LAY.props:
        m = d['mesh']
        if m in out: continue
        if m in MADE: out[m] = MADE[m]()
        elif m.startswith('chunk_'): out[m] = chunk(d)
        elif m.startswith('offcut_'): p = Prop(); s = d['dims']; p.box(None, 'timber', s, (0, s[1] / 2, 0), bevel=.0015, grain=0, seed=hash_(m)); out[m] = p.b
        elif m in LY.SACKS: out[m] = scan('rubble_bag', lambda P, k=LY.SACKS[m]: LY.slump(P, *k)) if any(LY.SACKS[m][2:]) else scan(m)
        else: out[m] = scan(m)
    return out


def place(mats, lib=None):
    """Puts every prop at its starting pose in the Cycles scene, sharing meshes."""
    import scene as SC
    lib = lib or library(); objs = {}
    for d in LAY.props:
        if d['mesh'] not in objs:
            objs[d['mesh']] = []
            for (_, look), g in lib[d['mesh']].merged().items():
                if look not in mats: mats[look] = SC.material(look, LOOKS[look])
                o = SC.mesh(f"{d['mesh']}|{look}", g, mats[look]); objs[d['mesh']].append(o.data); bpy.data.objects.remove(o)
        for me in objs[d['mesh']]: o = bpy.data.objects.new(d['id'], me); bpy.context.scene.collection.objects.link(o); o.matrix_world = SC.pose(d['pos'], d['quat']); o['cut'] = 'none'; o['prop'] = 1
    car = scan('parked_car').merged()
    for (_, look), g in car.items():
        mats.setdefault(look, SC.material(look, LOOKS[look])); g = dict(g); g['P'] = g['P'] + V(-10.75, -.15, -2.6); o = SC.mesh('parked_car', g, mats[look]); o['cut'] = 'none'
