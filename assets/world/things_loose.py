"""The loose things people put out: wheeled bins, rubbish sacks, a cafe's blackboard, a table with two chairs and a cup.

Found models, Poly Haven, CC0 1.0: https://polyhaven.com/a/trashbag gives the sacks their shape and pictures.
`things_loose.py measure` works out what the sacks are to the simulation and writes loose.json, which the layout reads.
"""
import json, math, os, sys
from things_kit import *
from things import Make, fixed, loose, FOOT
from layout import bx, cy, align_y

HERE = os.path.dirname(os.path.abspath(__file__)); FILE = os.path.join(HERE, 'loose.json')

UP = A([0, 1.0, 0])


# ---- shapes the kit does not have

def loft(th, look, R, split=(), out=1, shut=True, cap=False, **kw):
    """A skin over rings of equally many points, `split` where it has a sharp edge, `cap` closes the last one. What lies flat is painted flat, the rest unrolled."""
    R = A(R, float); k = R.shape[1]; W = np.concatenate([R, R[:, :1]], 1) if shut else R; leg = lambda V, a: np.linalg.norm(np.diff(V, axis=a), axis=2); u = np.concatenate([[0], np.cumsum(leg(W, 1).mean(0))]); v = np.concatenate([[0], np.cumsum(leg(W, 0).mean(1))])
    P, N, T, U, C = [], [], [], [], []; o = 0; cut = [0, *split, len(W) - 1]
    for i, (a, b) in enumerate(zip(cut, cut[1:])):
        Q = W[a:b + 1]; du = np.concatenate([np.roll(R[a:b + 1], -1, 1) - np.roll(R[a:b + 1], 1, 1), R[a:b + 1, 1:2] - R[a:b + 1, -1:]], 1) if shut else np.gradient(Q, axis=1)
        n = norm(np.cross(np.gradient(Q, axis=0), du)) * out; m, w = Q.shape[:2]; j = (np.arange(m - 1)[:, None] * w + np.arange(w - 1)).ravel(); t = np.concatenate([np.stack([j, j + w, j + w + 1], 1), np.stack([j, j + w + 1, j + 1], 1)]); p, q = Q.reshape(-1, 3), n.reshape(-1, 3); flatly = abs(q[:, 1]).mean() > .7
        f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]); t = t[np.linalg.norm(f, axis=1) > 1e-12]; f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]); bad = (f * q[t].sum(1)).sum(1) < 0; t[bad] = t[bad][:, ::-1]; g = p[:, [0, 2]] if flatly else np.stack([np.tile(u, m), np.repeat(v[a:b + 1], w)], 1)
        if cap and b == len(W) - 1:
            c = R[-1].mean(0); s = norm(q[-w:].mean(0)); e = np.arange(w - 1) + len(p) - w; h = np.stack([e, e + 1, np.full(w - 1, len(p))], 1); h = h[:, ::-1] if np.cross(p[h[0, 1]] - p[h[0, 0]], c - p[h[0, 0]]) @ s < 0 else h
            if flatly: p, q, g, t = np.concatenate([p, [c]]), np.concatenate([q, [s]]), np.concatenate([g, [c[[0, 2]]]]), np.concatenate([t, h])
            else: s = norm(np.gradient(R.mean(1), axis=0)[-1]); P.append(np.concatenate([p[-w:], [c]])); N.append(np.broadcast_to(s, (w + 1, 3))); T.append(h - len(p) + w + o); U.append(flat(P[-1], N[-1])); C.append(np.full(w + 1, len(cut))); o += w + 1
        P.append(p); N.append(q); T.append(t + o); U.append(g); C.append(np.full(len(p), i)); o += len(p)
    C = np.unique(np.concatenate(C), return_inverse=True)[1]; return th.add(look, np.concatenate(P), np.concatenate(N), np.concatenate(T), np.concatenate(U), C, **kw)


def outline(x0, x1, hz, r, n=3, y=0.0, waist=None):
    """A rectangle with round corners, from the front round by the right. `waist` = (x, half width) makes it narrower behind x."""
    a = np.linspace(0, math.pi / 2, n + 1); c, s = np.cos(a) * r, np.sin(a) * r; f = [(x1 - r + p, hz - r + q) for p, q in zip(c, s)]; b = [(x0 + r - q, hz - r + p) for p, q in zip(c, s)]; w = waist or (0.0, hz)
    if waist: b = [(x, z - hz + w[1]) for x, z in b]
    h = [*f, *([(w[0] + .012, hz), (w[0] - .012, w[1])] if waist else []), *b]; h += [(x, -z) for x, z in h[::-1]]; return A([(x, y, z) for x, z in h])


def both(put, lo, hi): put('low', lo); put('high', hi)      # the same shape, coarse for the game and fine to paint from


# ---- wheeled bins. The front looks along +x.

BIN = ((-.190, .255, .208), (-.268, .312, .262))      # floor and mouth: back, front, half width
HINGE, WHEEL = (-.338, 1.002), (-.225, .100, .220)


def section(y, d=0.0, n=3, front=0.0, r=.05, yy=None, arch=True):
    """The body's outline at height `y`, `d` outside it; the back is drawn in where the wheels are."""
    t = y / .985; a, b, h = (p + (q - p) * t for p, q in zip(*BIN)); return outline(a - d, b + d + front, h + d, max(.014, r + d * .6), n, y if yy is None else yy, (-.095, h + d - .050 * float(np.clip((.262 - y) / .020, 0, 1))) if arch else None)


def lid(th, part, look, at, open=0.0, warp=0.0):
    M = qmat(quat('z', open)); H = A([*HINGE, 0]); turn_ = lambda P: (P - H) @ M.T + H
    def ring(d, y, n): P = section(.985, .036 + d, n, .016, yy=y, arch=False); P[:, 1] += warp * P[:, 0] * P[:, 2] / .08; return P
    prof = [(.003, .982), (.0, 1.014), (-.040, 1.024), (-.066, 1.046), (-.16, 1.058)]
    both(lambda w, n: loft(th, look, [turn_(ring(d, y, n)) for d, y in prof], split=(1,), cap=True, where=w, part=part, at=at), 3, 9)
    if open: both(lambda w, n: loft(th, look, [turn_(ring(d, y, n)) for d, y in ((.002, .982), (-.004, 1.008), (-.16, 1.044))], split=(1,), cap=True, out=-1, where=w, part=part, at=at, weight=.5), 3, 9)
    for s in (-1, 1):      # the arms that hold it on the bar
        th.box(look, (.085, .030, .050), turn_(A([HINGE[0] + .034, HINGE[1] + .014, s * .135])) + at, q=quat('z', open), part=part, skip=((0, 1),), same=f'arm{part}', weight=.7)
        th.tube(look, [A([*HINGE, s * .135 - .025]) + at, A([*HINGE, s * .135 + .025]) + at], .024, 8, part=part, same=f'knuckle{part}', weight=.7)
    for i in range(5): th.box(look, (.006, .004, .38), turn_(A([.02 + .045 * (i - 2), 1.0600 - .001 * abs(i - 2), 0])) + at, q=quat('z', open), where='high')
    return turn_


def wheelie(th, part, look, at, open=0.0, warp=0.0, seed=1):
    at = A(at, float); r = np.random.default_rng(seed); K = dict(part=part)
    def body(w, n): ys = [0.0, .012, .240, .264, .960] if w == 'low' else [0.0, .006, .012, .1, .240, .252, .264, .4, .6, .8, .960]; loft(th, look, [bulge(section(y, -.010 * max(0, 1 - y / .010), n)) for y in ys] , where=w, at=at, **K); loft(th, look, [section(.0, d, n) for d in (-.010, -.06)], out=-1, cap=True, where=w, at=at, weight=.25, **K)
    def bulge(P): P = P.copy(); k = math.sin(math.pi * min(1, P[0, 1] / .96)) * .007; P[:, 0] += k * np.sign(P[:, 0] - .02) * (abs(P[:, 0] - .02) > .15); P[:, 2] += k * np.sign(P[:, 2]) * (abs(P[:, 2]) > .15); return P
    both(body, 3, 10)
    both(lambda w, n: loft(th, look, [section(*v, arch=False) for v in ((.960, 0, n), (.985, .026, n, .010, .05, .956), (.985, .027, n, .012, .05, .998), (.985, -.004, n, .0, .05, 1.0))], split=(1, 2), where=w, at=at, weight=.8, **K), 3, 10)
    if open: both(lambda w, n: loft(th, look, [section(.985, -.004, n, yy=1.0, arch=False), section(.66, -.004, n, arch=False)], out=-1, where=w, at=at, weight=.45, **K), 3, 10)
    lid(th, part, look, at, open, warp)
    if open:      # the bag that keeps it from closing
        a = math.radians(open); P, N, U, T = found(f'{BAG}/trashbag.gltf'); P = turn(P, P, quat('y', 70))[0]; N = turn(N, N, quat('y', 70))[0]
        def f(P):
            P = P * [1.02, 1.0, 1.0] + [.045, .615, 0]
            for o, n, k in (((*HINGE, 0), (-math.sin(a), math.cos(a), 0), .02), ((.288, 0, 0), (1, 0, 0), .04), ((-.248, 0, 0), (-1, 0, 0), .04), ((0, 0, .240), (0, 0, 1), .04), ((0, 0, -.240), (0, 0, -1), .04)): P = press(P, o, n, k)
            return P
        P, N = bent(P, N, f); T = T[(P[:, 1] > .85)[T].any(1)]; th.add('sack', P, N, T, src=U, where='high', part=part, at=at); V, F = fewer(P, T, 190); p, n, t, u, c = patches(V, F); th.add('sack', p, n, t, u, c, where='low', part=part, at=at, weight=.8)
    # bar, its brackets, axle
    for z in (-.165, 0, .165): th.box(look, (.070, .062, .030), A([-.200, .098, z]) + at, skip=((0, 1),), same=f'lug{part}', weight=.5, **K)
    x, y = HINGE; th.tube(look, [(x, y, -.262) + at, (x, y, .262) + at], .0135, 8, weight=.8, **K)
    for z in (-.245, 0, .245): th.box(look, (.055, .036, .014), A([x + .030, y - .016, z]) + at, skip=((0, 1),), same=f'bracket{part}', weight=.6, **K)
    X, Y, Z = WHEEL; th.tube('axle', [(X, Y, -Z) + at, (X, Y, Z) + at], .011, 6, caps=False, weight=.3, **K)
    for s in (-1, 1):
        q = quat('x', 90 * s); c = A([X, Y, s * Z]) + at; a0 = r.uniform(0, 6)
        th.lathe('wheel', [(.0, .010), (.064, .004), (.069, .022), (.0965, .021), (.100, .014), (.100, -.017), (.05, -.022)][::-1], 14, 30, q=q, at=c, where='low', same=f'wheel{part}', **K)
        th.lathe('wheel', [(.0, .018), (.014, .018), (.016, .012), (.062, .004), (.066, .004), (.069, .021), (.072, .023), (.094, .023), (.0985, .020), (.1002, .012), (.1002, -.017), (.094, -.022), (.05, -.022)][::-1], 48, 30, q=q, at=c, where='high')
        for i in range(8): a = a0 + i * math.pi / 4; th.box('wheel', (.044, .010, .005), c + A([math.cos(a) * .041, math.sin(a) * .041, s * .008]), q=quat('z', math.degrees(a)), where='high')
    # ribs and mouldings, only in the picture
    for i in range(13): z = -.216 + .036 * i; th.box(look, (.024, .036, .0045), A([.322, .940, z]) + at, where='high')
    for s in (-1, 1):
        for x in (-.10, -.06, .10, .14): th.box(look, (.009, .13, .022), A([x, .890, s * .256]) + at, q=quat('x', -3.3 * s), where='high')
        th.box(look, (.30, .010, .010), A([.07, .300, s * .2225]) + at, where='high'); th.box(look, (.010, .60, .010), A([-.085, .60, s * .240]) + at, q=quat('x', 3.3 * s), where='high')
    f = lambda y: .255 + .057 * y / .985 + .0055
    for z in (-.14, .14): th.box(look, (.006, .34, .008), A([f(.50), .50, z]) + at, q=quat('z', -3.3), where='high')
    for y in (.33, .67): th.box(look, (.006, .008, .288), A([f(y), y, 0]) + at, q=quat('z', -3.3), where='high')


SPREAD = dict(green=(0, 0, 0), grey=(0, 0, 1.6))      # they are painted this far apart


def bins():
    th = Thing('bins', 800); wheelie(th, 'green', 'green', SPREAD['green'], warp=.0025, seed=2); wheelie(th, 'grey', 'grey', SPREAD['grey'], open=17.0, seed=5); return th


def home(spread): return lambda g: {k: moved(c, at=-A(spread[k], float)) for k, c in g.items()}


def plastic(l, col, pale, extra=None):
    """Moulded polythene: it chalks in the sun, goes pale where it is bent and scraped, and holds dirt in its grain."""
    up = l.up(.5, .95); film, spots = l.ac('SurfaceImperfections003', 1.15, 'Opacity'), l.ac('SurfaceImperfections015', .62, 'Opacity'); l.col = l.mix(col, [c * 1.6 + .003 for c in col], l.ramp(l.noise(.7, 3, .5, seed=3), .35, .70)); l.rough = l.lerp(.34, .58, l.ramp(film, .05, .45))
    l.over(l.mul(up, .42), pale, .66); l.high = l.m2('ADD', l.mul(l.noise(.0016, 2, .5), .00008), l.mul(l.noise(.34, 1, .4, seed=6), .005))
    if extra: extra(l)
    l.over(l.mul(l.edge(.009), l.ramp(l.noise(.06, 8, .7, seed=9), .40, .60), .60), pale, .72); cut = l.ramp(l.ac('Scratches003', .62, 'Opacity'), .10, .50); l.over(l.mul(cut, .55), [c * 1.5 + .02 for c in pale], .75, high=-.0001); l.scuffs(.30, .55, [c * 1.2 + .015 for c in pale])
    l.over(l.mul(l.ramp(film, .16, .55), l.inv(up), .30), (.150, .135, .112), .85); l.over(l.mul(up, l.ramp(spots, .25, .75), .55), (.215, .195, .165), .90)
    l.grime(.50, (.060, .050, .040), .05); mud = l.mul(l.inv(l.height(.02, .30)), l.ramp(l.m2('ADD', l.mul(spots, .55), l.mul(l.noise(.022, 8, .72, seed=15), .60)), .40, .72)); l.over(l.mul(mud, .70), (.120, .102, .080), .92, high=.0002); l.round = .006


def number(l, digits, y, x0=.255, tall=.13, at=(0, 0, 0)):
    """A house number that somebody put on the front with a brush and what was left of the gloss."""
    w = f'{TMP}/bin_{digits}.png'; write(w, [(digits, .5, .88, .52, .085)], (1.0, 1.0), 400, 4, .45); front = l.ramp(l.N('ShaderNodeSeparateXYZ', l.g.outputs['Normal'], out=0), .85, .95)
    v = l.N('ShaderNodeCombineXYZ', l.m2('ADD', l.m2('DIVIDE', l.m2('ADD', at[2], l.axis('z')), tall), .5), l.m2('ADD', l.m2('DIVIDE', l.m2('SUBTRACT', l.axis('y'), y), tall), .5), 0.0); import bpy
    g = bpy.data.images.load(w); g.colorspace_settings.name = 'Non-Color'; t = l.N('ShaderNodeSeparateColor', l.N('ShaderNodeTexImage', v, image=g, extension='CLIP', out=0), out=None).outputs[0]; l.over(l.mul(t, front, l.ramp(l.noise(.015, 6, .7, seed=2), .30, .42)), (.55, .53, .47), .42, high=.0002)


def tyre_hub(l):
    r = l.N.vec('LENGTH', l.N.vec('MULTIPLY', l.co, (1, 1, 1)), out=1); l.over(1.0, l.mix((.018, .018, .018), (.040, .038, .036), l.noise(.05, 6)), .72); l.high = l.mul(l.noise(.004, 4), .0003); l.over(l.ramp(l.noise(.035, 8, .7, seed=3), .40, .66), (.12, .105, .085), .93); l.grime(.7, (.075, .064, .052), .03); l.round = .002


# ---- single strokes, for whatever is written by hand

GLYPH = {      # strokes on a square whose foot is 0 and whose small letters are 1 high
    'a': ['.72,.80 .45,1.0 .12,.75 .10,.30 .35,.0 .62,.18 .72,.60', '.74,.98 .72,.40 .80,.05 .95,.05'], 'b': ['.10,1.75 .10,.05', '.12,.60 .40,.98 .72,.75 .70,.25 .42,.0 .12,.18'], 'c': ['.72,.82 .45,1.0 .12,.72 .12,.28 .42,.0 .74,.18'], 'd': ['.72,.70 .42,.98 .10,.66 .12,.24 .40,.0 .72,.30', '.74,1.80 .73,.35 .82,.02'],
    'e': ['.12,.52 .70,.60 .60,.95 .32,.98 .10,.62 .16,.20 .45,.0 .76,.16'], 'f': ['.72,1.62 .52,1.78 .34,1.50 .32,.0', '.05,.95 .62,1.0'], 'g': ['.72,.80 .45,1.0 .12,.75 .12,.34 .40,.08 .70,.34', '.74,.95 .72,-.30 .45,-.62 .12,-.45'], 'h': ['.12,1.80 .10,.0', '.12,.55 .42,.98 .68,.78 .70,.0'], 'i': ['.15,.95 .15,.0', '.16,1.36 .17,1.42'],
    'k': ['.12,1.80 .10,.0', '.68,.95 .14,.45', '.30,.58 .74,.0'], 'l': ['.14,1.80 .13,.18 .30,.0'], 'm': ['.10,.95 .10,.0', '.12,.60 .32,.98 .48,.75 .48,.0', '.50,.60 .72,.98 .90,.75 .92,.0'], 'n': ['.10,.95 .10,.0', '.12,.55 .42,.98 .68,.78 .70,.0'], 'o': ['.45,1.0 .12,.72 .14,.24 .45,.0 .78,.30 .76,.74 .42,1.0'], 'p': ['.10,.95 .08,-.65', '.12,.65 .42,1.0 .74,.72 .70,.22 .40,.0 .12,.22'],
    'r': ['.12,.95 .12,.0', '.13,.55 .34,.92 .62,.92'], 's': ['.66,.84 .42,1.0 .16,.82 .28,.56 .62,.42 .66,.16 .40,.0 .10,.14'], 't': ['.32,1.45 .30,.22 .46,.0 .66,.08', '.05,.98 .64,1.02'], 'u': ['.10,.95 .12,.28 .38,.0 .66,.30', '.70,.95 .70,.0'], 'v': ['.06,.95 .38,.0 .72,.98'], 'w': ['.05,.95 .26,.0 .48,.80 .70,.0 .94,.98'], 'y': ['.10,.95 .16,.42 .42,.28 .68,.55', '.74,.95 .66,-.10 .42,-.60 .10,-.50'],
    'S': ['.86,1.52 .52,1.80 .16,1.55 .22,1.12 .68,.80 .86,.42 .52,.0 .08,.22'], 'T': ['.02,1.72 .92,1.76', '.48,1.74 .46,.0'], 'O': ['.50,1.78 .10,1.30 .12,.40 .50,.0 .92,.45 .90,1.35 .48,1.78'], 'H': ['.10,1.75 .10,.0', '.85,1.76 .84,.0', '.10,.90 .85,.92'], '+': ['.10,.55 .78,.57', '.44,.92 .43,.20'], '.': ['.12,.03 .16,.05'], '-': ['.10,.55 .60,.57'], ',': ['.16,.05 .08,-.22'],
    '0': ['.45,1.55 .10,1.15 .12,.35 .45,.0 .80,.40 .78,1.18 .42,1.55'], '1': ['.10,1.22 .38,1.58 .36,.0'], '2': ['.10,1.22 .42,1.58 .72,1.22 .52,.70 .08,.04 .80,.06'], '3': ['.10,1.40 .46,1.58 .70,1.22 .36,.85 .74,.48 .46,.0 .06,.16'], '4': ['.60,1.58 .06,.52 .84,.54', '.62,1.0 .60,.0'], '5': ['.74,1.56 .20,1.54 .14,.92 .52,.98 .76,.52 .46,.0 .06,.14'], '6': ['.66,1.52 .24,1.05 .12,.40 .44,.0 .76,.36 .50,.80 .14,.50'], '7': ['.06,1.54 .78,1.56 .32,.0'], '8': ['.44,.84 .14,1.20 .46,1.58 .74,1.22 .44,.84 .10,.40 .44,.0 .80,.40 .44,.84'], '9': ['.74,1.18 .42,.78 .12,1.16 .42,1.56 .74,1.22 .66,.40 .40,.0']}
WIDE = dict(zip('il.,m1w', (.42, .46, .36, .36, 1.08, .56, 1.04)))


def curve(p, n=14):
    """A smooth line through points."""
    p = A(p, float)
    if len(p) < 3: return p[0] + (p[-1] - p[0]) * np.linspace(0, 1, n)[:, None]
    q = np.concatenate([[2 * p[0] - p[1]], p, [2 * p[-1] - p[-2]]]); t = np.linspace(0, 1, n, endpoint=False)[:, None]; return np.concatenate([.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3) for a, b, c, d in zip(q, q[1:], q[2:], q[3:])] + [p[-1:]])


def drift(n, step, draw): x = np.arange(0, n + step, step); return np.interp(np.arange(n), x, draw(len(x)))


def write(path, lines, size, k, seed=0, dry=0.0, more=()):
    """Draws words stroke by stroke with an unsteady hand. `lines`: (words, x middle, y foot from the top, height of a small letter, thickness), in the units of `size`; `more`: further strokes, (points, thickness)."""
    from PIL import Image
    r = np.random.default_rng(seed); W, H = int(size[0] * k), int(size[1] * k); a = np.zeros((H, W), np.float32); S = []
    for words, xm, yf, h, thick in lines:
        x, out = 0.0, []
        for c in words:
            if c == ' ': x += .62; continue
            j = r.normal(0, .035, 4); g = 1 + r.normal(0, .05)
            for s in GLYPH[c]: p = A([[float(v) for v in q.split(',')] for q in s.split()]); p = p * [g * .88, g] + r.normal(0, .022, p.shape) + [x + j[0], j[1]]; out.append(p + np.stack([p[:, 1] * .10, 0 * p[:, 0]], 1))
            x += WIDE.get(c, .92 if c.islower() or not c.isalpha() else 1.06) * g
        t = r.normal(0, .012); S += [(np.stack([xm + (p[:, 0] - x / 2) * h, yf - p[:, 1] * h + (p[:, 0] - x / 2) * h * t], 1), thick) for p in out]
    for p, wide in [*S, *more]:
        q = curve(p, 26) * k; L = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]); q = np.stack([np.interp(np.arange(0, L[-1] + 1, .8), L, q[:, i]) for i in (0, 1)], 1); w = wide * k / 2 * (1 + .22 * drift(len(q), 40, r.standard_normal)); e = np.linspace(0, 1, len(q)); force = (1 - dry * e ** 2) * drift(len(q), 25, lambda n: r.uniform(.70, 1.0, n))
        for (x, y), rad, f in zip(q, np.maximum(w, .8), force):
            x0, x1, y0, y1 = int(max(0, x - rad - 2)), int(min(W, x + rad + 3)), int(max(0, y - rad - 2)), int(min(H, y + rad + 3))
            if x1 <= x0 or y1 <= y0: continue
            yy, xx = np.mgrid[y0:y1, x0:x1]; a[y0:y1, x0:x1] = np.maximum(a[y0:y1, x0:x1], f * np.clip(rad + .5 - np.hypot(xx - x, yy - y), 0, 1))
    os.makedirs(TMP, exist_ok=True); Image.fromarray((a * 255).astype(np.uint8)).convert('RGB').save(path); return a



# ---- rubbish sacks, all three bent out of one found model. They lie against each other along planes, so that nothing runs into anything.

BAG = f'{ST}/models/trashbag'
SACKS = dict(a=(0, 0, 0), b=(.03, 0, -.47), c=(.46, 0, .06)); RENT = A([-.02, .30, .215])      # where they stand, and where the first one is torn, on the found model


def press(P, at, n, soft=.03):
    """What lies beyond a plane is pushed back to it, and flattens there."""
    n = norm(A(n, float)); s = (P - A(at)) @ n; return P - n * np.where(s > -soft, s + soft * np.exp(-np.clip(s + soft, 0, 9) / soft), 0)[:, None]


def slump(k):
    """How the found sack becomes one of the three: a function of points in metres, on the ground at `SACKS[k]`."""
    m = A(dict(a=(1.9, 6.0, .4), b=(4.4, 4.6, 2.2), c=(.7, 7.3, 5.1))[k]); size, yaw, sag = dict(a=((1.0, 1.02, 1.04), 35, .10), b=((1.02, .92, 1.10), 197, .16), c=((1.10, .84, 1.06), 292, .22))[k]
    def f(P):
        P = P * A(size); y = P[:, 1]; P = P + .020 * np.stack([np.sin(y * m[1] + m[0]) + np.sin(P[:, 2] * 7 + m[2]), 0 * y, np.sin(y * m[1] * .8 + m[2]) + np.sin(P[:, 0] * 6 + m[0])], 1); P = P * np.stack([1 + sag * np.exp(-(y / .17) ** 2), 1 + 0 * y, 1 + sag * np.exp(-(y / .17) ** 2)], 1); P = turn(P, P, quat('y', yaw))[0]; y = P[:, 1:2]
        P = turn(P + y ** 2 * A(dict(a=(-.20, 0, .12), b=(.25, -.10, .30), c=(.35, -.45, .25))[k]), P, dict(a=quat('x', 0), b=quat('x', 14), c=quat('z', 17))[k])[0] + [0, dict(a=0, b=.030, c=.035)[k], 0]; P = press(P + A(SACKS[k]), (0, 0, 0), (0, -1, 0), .05)
        for who, at, n in (('a', (0, 0, -.226), (0, 0, -1)), ('b', (0, 0, -.2285), (0, 0, 1)), ('a', (.216, 0, 0), (1, 0, -.12)), ('c', (.2185, 0, 0), (-1, 0, .12)), ('c', (0, 0, -.222), (.1, 0, -1)), ('b', (0, 0, -.2245), (-.1, 0, 1))): P = press(P, at, n, .05) if who == k else P
        return P - A(SACKS[k])
    return f


def found(path):
    """A model's triangles in the game's axes: points, normals, its own picture coordinates, corners."""
    import bpy
    old = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=path); o = next(o for o in set(bpy.data.objects) - old if o.type == 'MESH'); me = o.data; me.calc_loop_triangles(); M = A(o.matrix_world); n = len(me.loops); g = lambda c, a, w, k=n: (lambda b: (c.foreach_get(a, b), b.reshape(-1, w))[1])(np.zeros(k * w, np.float32))
    V = g(me.vertices, 'co', 3, len(me.vertices)); i = np.zeros(n, np.int32); me.loops.foreach_get('vertex_index', i); P, N, U = V[i] @ M[:3, :3].T + M[:3, 3], g(me.corner_normals, 'vector', 3) @ M[:3, :3].T, g(me.uv_layers[0].data, 'uv', 2); T = A([t.loops[:] for t in me.loop_triangles]); z = lambda v: np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1).astype(float)
    for x in set(bpy.data.objects) - old: bpy.data.objects.remove(x)
    return z(P), norm(z(N)), U, T


def bent(P, N, f, e=1e-4):
    """Moves points by `f`, and their normals with them."""
    a = norm(np.cross(N, np.where(abs(N[:, 1:2]) < .9, UP, A([1.0, 0, 0])))); b = np.cross(N, a); Q = f(P); return Q, norm(np.cross(f(P + a * e) - Q, f(P + b * e) - Q))


def fewer(P, T, n):
    """The same skin with about `n` triangles."""
    import bpy
    K_, i = np.unique(np.round(P, 5), axis=0, return_inverse=True); me = bpy.data.meshes.new('f'); t = i.ravel()[T]; t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]; me.from_pydata(K_.tolist(), [], t.tolist()); o = bpy.data.objects.new('f', me); bpy.context.scene.collection.objects.link(o); m = o.modifiers.new('d', 'DECIMATE'); m.ratio = n / len(t); m.use_collapse_triangulate = True
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); e.calc_loop_triangles(); V, F = A([v.co[:] for v in e.vertices]), A([x.vertices[:] for x in e.loop_triangles]); bpy.data.objects.remove(o); return V, F


def patches(V, F, far=.50):
    """Splits a skin into pieces flat enough to be painted from one side each, with normals that run on across the cuts."""
    f = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]); N = np.zeros_like(V); [np.add.at(N, F[:, k], f) for k in range(3)]; N, a, n = norm(N), np.linalg.norm(f, axis=1), norm(f); edges = {}
    for j, t in enumerate(F): [edges.setdefault(frozenset((t[k], t[(k + 1) % 3])), []).append(j) for k in range(3)]
    near = [[x for k in range(3) for x in edges[frozenset((t[k], t[(k + 1) % 3]))] if x != j] for j, t in enumerate(F)]; own = np.full(len(F), -1); c = 0
    for lim, least in ((far, 5), (far * .55, 1)):
        for s in np.argsort(-a):
            if own[s] >= 0: continue
            mean = f[s].copy(); got = [s]; own[s] = c; q = list(near[s])
            while q:
                j = max(q, key=lambda j: n[j] @ mean); q.remove(j)
                if own[j] < 0 and n[j] @ norm(mean) > lim: own[j] = c; got.append(j); mean += f[j]; q += [x for x in near[j] if own[x] < 0]
            if len(got) < least: own[got] = -1
            else: c += 1
    P, NN, T, U, C = [], [], [], [], []; o = 0
    for k in range(c):
        t = F[own == k]; i, r = np.unique(t, return_inverse=True); m = norm(f[own == k].sum(0)); u = norm(np.cross(UP if abs(m[1]) < .9 else A([0, 0, -1.0]), m)); P.append(V[i]); NN.append(N[i]); T.append(r.reshape(-1, 3) + o); U.append(np.stack([V[i] @ u, -(V[i] @ np.cross(m, u))], 1)); C.append(np.full(len(i), k)); o += len(i)
    return tuple(np.concatenate(x) for x in (P, NN, T, U, C))


def sacks():
    """One sack, painted as it was found, and the place of the tear once whole and once torn. `heap` makes the three of them."""
    th = Thing('sacks', 416); P, N, U, T = found(f'{BAG}/trashbag.gltf'); V, F = fewer(P, T, 540); p, n, t, u, c = patches(V, F); there = np.linalg.norm(p[t].mean(1) - RENT, axis=1) < .085; low = norm(np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]))[:, 1] < -.8; under = [bool(low[c[t[:, 0]] == k].mean() > .5) for k in range(c.max() + 1)]
    for part, look, on, x in (('rest', 'sack', ~there, 0), ('whole', 'sack', there, 0), ('torn', 'torn', there, 2.0)): i, r = np.unique(t[on], return_inverse=True); k, d = np.unique(c[i], return_inverse=True); th.add(look, p[i], n[i], r.reshape(-1, 3), u[i], d, where='low', part=part, at=(x, 0, 0), weight=[.25 if under[j] else 1.0 for j in k])
    for look, x in (('sack', 0), ('torn', 2.0)): th.add(look, P, N, T, src=U, where='high', at=(x, 0, 0))
    return th


def heap(g):
    out = {}
    for k in SACKS: c = join([g['rest'], moved(g['torn'], at=(-2.0, 0, 0)) if k == 'a' else g['whole']]); P, N = bent(c['P'], c['N'], slump(k)); out[k] = {**c, 'P': P, 'N': N}
    return out


def polythene(l):
    """Thin black polythene: what is in it shows where it is stretched, and rain has left its dust on it."""
    l.base = l.N('ShaderNodeNormalMap', 1.0, l.found(f'{BAG}/textures/trashbag_nor_gl_1k.jpg', True), uv_map='SRC'); a = l.N('ShaderNodeSeparateColor', l.found(f'{BAG}/textures/trashbag_arm_1k.jpg', True), out=None).outputs[1]; l.col = l.tone(l.found(f'{BAG}/textures/trashbag_diff_1k.jpg'), (.80, .78, .78), .35, (.010, .010, .011)); l.rough = l.ramp(a, .02, .60, .15, .44)
    l.high = l.mul(l.noise(.010, 3, .5, warp=1.0), .0004); spots = l.ac('SurfaceImperfections015', .45, 'Opacity'); l.over(l.mul(l.up(.35, .95), l.ramp(spots, .30, .80), .30), (.19, .175, .15), .80); l.over(l.mul(l.inv(l.height(.0, .13)), l.ramp(l.noise(.03, 8, .7, seed=5), .40, .70), .60), (.105, .092, .074), .88)


def torn(l, at=RENT + [2.0, 0, 0], size=(.030, .055, .030)):
    """A split with newspaper in it. The film has drawn back from it in a thin pale lip."""
    polythene(l); d = l.N.vec('LENGTH', l.N.vec('MULTIPLY', l.N.vec('SUBTRACT', l.co, (at[0], -at[2], at[1])), tuple(1 / size[i] for i in (0, 2, 1))), out=1); d = l.m2('ADD', d, l.mul(l.m2('SUBTRACT', l.noise(.020, 5, .6, seed=3), .5), .85)); hole = l.ramp(d, .98, .90); lip = l.mul(l.ramp(d, 1.28, 1.05), l.inv(hole)); l.over(l.mul(lip, .6), (.060, .060, .062), .22, high=.0012)
    print_ = l.mul(l.ramp(l.noise(.0065, 1, .3, (.12, 1, .12), seed=8), .52, .58), l.ramp(l.noise(.004, 2, .5, seed=9), .42, .5)); l.over(hole, l.mix(l.mix((.52, .50, .45), (.36, .34, .30), l.noise(.02, 4)), (.13, .13, .13), l.mul(print_, .75)), .88, high=-.003); l.over(l.mul(hole, l.ramp(d, .60, .95)), (.03, .03, .03), .8)


# ---- the cafe's blackboard. It is read from along the footway, so its leaves face along x of its own frame.

LEAF, SLOPE, WIDTH = 1.02, 13.5, .60


def leaf(s):
    """Turns a leaf's own frame, x out of it, y up it, into the board's."""
    q = quat('z', s * SLOPE); M = qmat(q); o = A([s * (LEAF * math.sin(math.radians(SLOPE)) + .0125), .0030, 0]); return q, lambda x, y, z: o + M @ A([s * x, y, z])


def board():
    th = Thing('board', 608); t = .021
    for s in (-1, 1):
        q, at = leaf(s); K = dict(q=q); r = np.random.default_rng(8 + s)
        for z in (-1, 1): th.box('stile', (t, LEAF, .044), at(0, LEAF / 2, z * (WIDTH / 2 - .022)), skip=((1, 1),), fw={(0, -s): .7, (2, -z): .6}, **K)
        for y, h in ((LEAF - .032, .062), (.125, .052)): th.box('rail', (t - .001, h, WIDTH - .088), at(0, y, 0), skip=((2, 1), (2, -1)), fw={(0, -s): .7}, **K)
        lo, hi = .125 + .026, LEAF - .063; th.box(f'slate{s}', (.008, hi - lo, WIDTH - .088), at(-.0015, (lo + hi) / 2, 0), skip=((1, 1), (1, -1), (2, 1), (2, -1)), fw={(0, s): 1.32, (0, -s): .38}, **K)
        for z in (-1, 1):
            for y in (LEAF - .032, .125):      # a pair of screws in each corner, and the filled hole where one was moved
                for d in (-.014, .014): th.lathe('screw', [(0, .0005), (.0032, .0005), (.0042, -.0004), (.0042, -.003)], 12, q=qmul(q, quat('z', -90 * s)), at=at(t / 2 - .0002, y + d, z * (WIDTH / 2 - .022 + r.uniform(-.003, .003))), where='high')
    top = .0030 + LEAF * math.cos(math.radians(SLOPE))
    for z in (-.19, .19): th.box('hinge', (.052, .0035, .046), (0, top + .0035, z), skip=((1, -1),), same='hinge'); th.tube('hinge', [(0, top + .006, z - .023), (0, top + .006, z + .023)], .0045, 10, where='high')
    for z in (-1, 1):      # a cord stops it from sliding flat
        a, b = (leaf(s)[1](-.004, .36, z * .262) for s in (-1, 1)); u = np.linspace(0, 1, 5)[:, None]; th.tube('cord', a + (b - a) * u - UP * .045 * 4 * u * (1 - u), .0032, 4, caps=False, same='cord')
    return th


CHALK = {-1: dict(lines=[('Soup of the day', .256, .150, .034, .0058), ('leek + potato', .250, .285, .040, .0062), ('with bread', .256, .365, .027, .0042), ('tea 1.80', .262, .560, .056, .0078), ('coffee 2.20', .250, .690, .036, .0056)], more=[([(.05, .185), (.17, .178), (.30, .186), (.46, .176)], .005), ([(.09, .425), (.20, .432), (.30, .424), (.43, .430)], .0035)]),
    1: dict(lines=[('Open', .250, .165, .066, .0090), ('hot rolls', .256, .310, .040, .0062), ('egg or bacon', .256, .392, .030, .0048), ('3.50', .250, .485, .046, .0066), ('cakes made here', .256, .640, .029, .0046)], more=[([(.10, .212), (.22, .205), (.36, .213), (.42, .206)], .0055), ([(.08, .550), (.25, .556), (.43, .548)], .0035)])}


def slate(l, s):
    """Blackboard paint with today's words on it and the grey of all the days before, wiped with a damp cloth in arcs."""
    import bpy
    q, at = leaf(s); lo, hi = .151, LEAF - .063; W, H = WIDTH - .088, hi - lo; o = at(0, hi, 0); up = qmat(q) @ UP; x = l.m2('DIVIDE', l.m2('ADD', l.mul(l.axis('z'), s), W / 2), W); dot = l.N.vec('DOT_PRODUCT', l.N.vec('SUBTRACT', l.co, (o[0], -o[2], o[1])), (up[0], -up[2], up[1]), out=1); y = l.m2('DIVIDE', l.mul(dot, -1.0), H); v = l.N('ShaderNodeCombineXYZ', x, l.m2('SUBTRACT', 1.0, y), 0.0); C = CHALK[s]
    def words(name, lines, more, seed, dry): p = f'{TMP}/chalk_{name}{s}.png'; write(p, lines, (W, H), 2200, seed, dry, more); g = bpy.data.images.load(p); g.colorspace_settings.name = 'Non-Color'; return l.N('ShaderNodeSeparateColor', l.N('ShaderNodeTexImage', v, image=g, extension='CLIP', out=0), out=None).outputs[0]
    old = words('old', [(a, x + .012, y + .055, h * 1.1, t * 1.8) for a, x, y, h, t in CHALK[-s]['lines']], [], 31 + s, .2); now = words('now', C['lines'], C['more'], 12 + s, .35); front = l.ramp(l.N.vec('DOT_PRODUCT', l.g.outputs['Normal'], tuple(A([s * math.cos(math.radians(SLOPE)), 0, math.sin(math.radians(SLOPE))])), out=1), .5, .6)
    l.over(1.0, l.mix((.0135, .0150, .0145), (.024, .026, .025), l.noise(.30, 5, .6)), l.lerp(.62, .82, l.noise(.08, 7))); l.high = l.mul(l.noise(.003, 3, .6), .00012); grain = l.ramp(l.noise(.0011, 3, .75, seed=4), .36, .58)
    arcs = l.N('ShaderNodeTexWave', l.N.vec('ADD', l.N.vec('SCALE', v), (.25, .4, 0)), 1.1, 11.0, 6.0, 1.3, .7, out=1, wave_type='RINGS', rings_direction='Z'); wiped = l.mul(l.ramp(arcs, .25, .95), l.ramp(l.noise(.17, 5, .6, seed=6), .32, .70)); chalk = (.60, .59, .55)
    l.over(l.mul(front, wiped, .115), chalk, .95); l.over(l.mul(front, old, l.ramp(l.noise(.05, 6, .7, seed=7), .35, .65), .085), chalk, .95); rubbed = l.inv(l.mul(l.ramp(l.noise(.085, 3, .5, seed=23 + s), .56, .66), .80)); l.over(l.mul(front, now, l.lerp(.30, 1.0, grain), rubbed, .92), chalk, .97, high=.0002)
    l.over(l.mul(front, l.ramp(y, .955, 1.0), l.ramp(l.noise(.03, 6), .35, .6), .5), chalk, .97); l.over(l.mul(l.inv(front), .7), (.17, .12, .075), .8); l.over(l.mul(l.cavity(.03), .4), (.05, .045, .04), .9); l.round = .001


def timber(l, along='y', tone=(1.0, .86, .68), varnish=.55):
    """Pine that was varnished once: honey where the coat still holds, grey and dirty at the feet, handled dark at the top."""
    if along == 'z': l.co = l.N('ShaderNodeVectorRotate', l.co, None, None, math.pi / 2, rotation_type='X_AXIS')
    c = l.tone(l.ph('kitchen_wood', .62, blend=.05), (1.75, 1.42, 1.06), .15, (.20, .155, .11)); g = l.grey(l.ph('kitchen_wood', .62, blend=.05)); l.col = l.mix(c, (*tone, 1), 1.0, 'MULTIPLY'); l.rough = .46
    l.high = l.mul(g, .0010); bare = l.ramp(l.m2('ADD', l.mul(l.edge(.006), .35), l.m2('ADD', l.mul(l.noise(.16, 6, .6, seed=3), .6), l.mul(l.noise(.02, 8, .7, seed=4), .35))), .62 + (varnish - .5) * .3, .74 + (varnish - .5) * .3); l.over(l.mul(bare, .8), l.tone(l.ph('kitchen_wood', .62, blend=.05), (1.15, 1.08, 1.0), .1), .84, high=-.0001)


def foot_dirt(l, top=.22, much=.8): l.over(l.mul(l.inv(l.N('ShaderNodeMapRange', l.N('ShaderNodeSeparateXYZ', l.N('ShaderNodeTexCoord', out=3), out=2), 0.0, top, 0.0, 1.0)), l.ramp(l.noise(.03, 8, .7, seed=15), .28, .62), much), (.070, .058, .045), .9)


# ---- the cafe's table and chairs, folding, with a cup that nobody has fetched

SAGE = (.088, .125, .098)


def chair(th, part, at):
    K = dict(part=part, at=at); Z = (0, 0, 1)
    long = [(.225, .004), (.120, .118), (.015, .232), (-.090, .345), (-.160, .438), (-.200, .545), (-.245, .690), (-.292, .842)]; short = [(-.262, .004), (-.165, .092), (-.060, .186), (.050, .295), (.182, .424)]
    for s in (-1, 1):
        th.beam('steel', [(x, y, s * .2035) for x, y in long], .022, .006, up=Z, same=f'long{s}', **K); th.beam('steel', [(x, y, s * .1880) for x, y in short], .022, .006, up=Z, same=f'short{s}', **K); th.beam('steel', [(-.172, .4300, s * .1800), (.205, .4330, s * .1800)], .006, .022, faces=(1, 2, 3), same='seatrail', **K)
        for x, y, z in ((.0065, .2415, .2072), (.170, .4265, .1920), (-.146, .4225, .2072), (-.215, .604, .2072), (-.273, .790, .2072)): th.lathe('bolt', [(0, .0042), (.004, .0036), (.0065, .0008), (.0065, -.001)], 12, q=quat('x', 90 * s), at=A([x, y, s * z]) + at, where='high', part=part)
        for x, y, a in ((.225, .010, -43), (-.262, .010, 47)): th.box('rubber', (.026, .020, .010), A([x, y, s * (.2035 if x > 0 else .1880)]) + at, q=quat('z', a), where='high', part=part)
    for x, y, z in ((.150, .0860, .2005), (-.200, .0600, .1850)): th.tube('steel', [(x, y, -z), (x, y, z)], .0055, 6, caps=False, weight=.7, **K)
    r = np.random.default_rng(4)
    for i in range(8):
        u = i / 7; x = -.158 + .368 * u; y = .4500 + .010 * (2 * u - 1) ** 2 - .012 * max(0, u - .8) / .2; a = -.12 * (2 * u - 1) * 2 + (.35 if i == 7 else 0); th.beam('slat', [(x, y + r.uniform(-.001, .001), -.200), (x + r.uniform(-.001, .001), y, .200)], .038, .013, up=(math.sin(a), math.cos(a), 0), fw={2: .5}, same=f'slat{i % 4}', **K)
    for i in range(4):
        y = .632 + .060 * i; x = np.interp(y, [p[1] for p in long], [p[0] for p in long]) + .0165; th.beam('slat', [(x + d + .002, y, z) for d, z in ((0, -.200), (-.010, -.07), (-.010, .07), (0, .200))], .046, .011, up=(1, .32, 0), fw={2: .8}, same=f'back{i % 2}', **K)


def table(th, part, at):
    K = dict(part=part, at=at); both(lambda w, n: th.lathe('top', [(.2950, .6880), (.3000, .6900), (.3000, .7010), (.2960, .7075), (.2870, .7100)], n, 70, where=w, **K), 32, 96); both(lambda w, n: th.lathe('top', [(.2870, .7100), (0, .7100)], n, where=w, **K), 32, 96); both(lambda w, n: th.lathe('steel', [(0, .7060), (.2935, .7060), (.2950, .6880)], n, 30, weight=.35, where=w, **K), 32, 96)
    for s in (-1, 1):
        for e, z in ((1, .205), (-1, .188)): th.tube('steel', [(e * .235, .006, s * z), (-e * .175, .690, s * z)], .0085, 7, caps=False, same=f'tleg{e}', **K); th.lathe('rubber', [(.0125, .000), (.0125, .018), (.009, .022)], 7, same='tfoot', part=part, at=A([e * .238, 0, s * z]) + at)
        th.beam('steel', [(-.215, .6980, s * .1965), (.215, .6980, s * .1965)], .034, .012, faces=(1, 2, 3), weight=.6, same='bearer', **K); th.lathe('bolt', [(0, .006), (.005, .005), (.009, .0010), (.009, -.002)], 12, q=quat('x', 90 * s), at=A([.030, .348, s * .2145]) + at, where='high', part=part)
    for e, z in ((1, .205), (-1, .188)): th.tube('steel', [(e * .217, .036, -z), (e * .217, .036, z)], .0070, 6, caps=False, weight=.7, **K)


def cup(th, part, at):
    K = dict(part=part, at=at); lo, hi = [(.0240, .0085), (.0290, .0130), (.0385, .0330), (.0425, .0660), (.0395, .0662), (.0350, .0480)], [(.0240, .0085), (.0250, .0110), (.0290, .0130), (.0345, .0215), (.0385, .0330), (.0410, .0480), (.0425, .0655), (.0418, .0668), (.0405, .0668), (.0395, .0655), (.0350, .0480)]
    both(lambda w, n: th.lathe('china', lo if w == 'low' else hi, n, 60, where=w, **K), 18, 54); th.lathe('tea', [(.0352, .0480), (0, .0480)], 18, **K); s = [(.040, .0005), (.045, .0030), (.0740, .0160), (.0735, .0175), (.050, .0095), (.030, .0082), (0, .0082)]; both(lambda w, n: th.lathe('china', s if w == 'high' else [s[i] for i in (0, 2, 3, 5, 6)], n, 60, where=w, **K), 22, 66)
    th.tube('china', curve([(.0385, .056, 0), (.055, .0590, 0), (.0640, .048, 0), (.057, .034, 0), (.0370, .029, 0)], 2), .0038, 6, caps=False, **K); a = math.radians(140); d = A([math.cos(a), 0, math.sin(a)]); n = A([-d[2], 0, d[0]]); th.beam('spoon', [d * .052 + n * .070 + UP * .0190, d * .056 + n * .01 + UP * .0150, d * .058 - n * .030 + UP * .0135], .008, .0018, where='both', faces=(0,), caps=False, **K)


CAFE = dict(table=(0, 0, 0), chair=(1.5, 0, 0), cup=(0, 0, 1.0))


def cafe(): th = Thing('cafe', 512); table(th, 'table', CAFE['table']); chair(th, 'chair', CAFE['chair']); cup(th, 'cup', CAFE['cup']); return th


def powder(l, col=SAGE, wear=.45):
    """Powder coat out in every weather: dull, knocked off the edges, and brown where the wet stands."""
    l.chipped(col, .42, wear, edge=.005, fade=.10); l.over(l.mul(l.up(.4, .95), .22), [c * 1.7 + .02 for c in col], .62); l.grime(.55, (.060, .052, .042), .03); foot_dirt(l, .16, .7); l.round = .0015


def tabletop(l):
    """The same coat with rings left by cups and glasses, and wiped so often that it shines in the middle."""
    powder(l, SAGE, .35); r = l.N.vec('LENGTH', l.N.vec('MULTIPLY', l.co, (1, 1, 0)), out=1)
    for x, z, a in ((.10, .05, .040), (-.06, -.12, .036), (.02, -.17, .033), (-.17, .06, .041)): d = l.N.vec('LENGTH', l.N.vec('MULTIPLY', l.N.vec('SUBTRACT', l.co, (x, -z, 0)), (1, 1, 0)), out=1); l.over(l.mul(l.ramp(l.m2('ABSOLUTE', l.m2('SUBTRACT', d, a)), .0032, .0012), l.ramp(l.noise(.05, 5, .6, seed=x * 9), .42, .62), l.up(.8, .9), .45), (.16, .12, .08), .5)
    l.rough = l.lerp(l.rough, .30, l.mul(l.ramp(r, .27, .12), .5)); l.over(l.mul(l.up(.8, .95), l.ramp(l.ac('SurfaceImperfections015', .5, 'Opacity'), .40, .90), .35), (.24, .22, .19), .8); l.scuffs(.35, .5, (.30, .33, .30))


def slats(l): timber(l, 'z', (.86, .74, .60), .42); l.over(l.mul(l.up(.6, .95), .35), (.21, .185, .155), .82); l.grime(.4, (.045, .036, .028), .02); l.round = .002


def china(l): l.over(1.0, l.mix((.66, .64, .59), (.58, .55, .49), l.noise(.05, 4)), .16); l.over(l.mul(l.ramp(l.noise(.014, 5, .6, (1, .25, 1), seed=3), .58, .70), .5), (.26, .16, .075), .4); l.over(l.mul(l.cavity(.01), .35), (.2, .15, .1)); l.round = .001


GREEN, GREY = (.0065, .0300, .0175), (.0150, .0155, .0165)


SMALL = dict(rubber=lambda l: (l.over(1.0, (.022, .022, .022), .75), foot_dirt(l, .05), setattr(l, 'round', .0015)), bolt=lambda l: (l.over(1.0, (.30, .29, .27), .40, .9), l.rust(l.ramp(l.noise(.010, 5, .6, seed=3), .52, .64)), setattr(l, 'round', .0008)))


LOOKS = dict(green=lambda l: plastic(l, GREEN, (.070, .115, .085)), grey=lambda l: plastic(l, GREY, (.105, .105, .102), lambda l: number(l, '9', .50, at=SPREAD['grey'])), wheel=tyre_hub, axle=lambda l: (l.over(1.0, (.25, .24, .23), .5, .8), l.rust(l.ramp(l.noise(.03), .4, .6)), l.grime(.8)), sack=polythene, torn=torn)
BOARD = dict(stile=lambda l: (timber(l), foot_dirt(l)), rail=lambda l: timber(l, 'z'), cord=lambda l: l.over(1.0, l.mix((.30, .26, .20), (.16, .135, .10), l.noise(.02)), .95), hinge=lambda l: (l.over(1.0, (.05, .047, .043), .5, .8), l.rust(l.ramp(l.noise(.02), .45, .6))), screw=SMALL['bolt'], **{'slate-1': lambda l: slate(l, -1), 'slate1': lambda l: slate(l, 1)})
TABLE = dict(steel=powder, top=tabletop, slat=slats, china=china, tea=lambda l: l.over(1.0, (.085, .032, .010), .06), spoon=lambda l: l.over(1.0, (.55, .54, .51), .22, 1.0), **SMALL)

MAKE = dict(bins=Make(bins, LOOKS, dict(ground=0.0, near=.012, pose=home(SPREAD))), sacks=Make(sacks, LOOKS, dict(ground=0.0, near=.020, pose=heap)), board=Make(board, BOARD, dict(ground=0.0, near=.004)), cafe=Make(cafe, TABLE, dict(ground=0.0, near=.006, pose=home(CAFE))))


def bin_shapes(open=0.0, full=.45):
    """Walls of 4 mm, a floor, a lid on its hinge, two wheels, and rubbish up to `full` metres."""
    wall = .004; at = lambda y, d: [p + (q - p) * y / .985 + k * d for p, q, k in zip(*BIN, (1, -1, -1))]; Y = (.004, .985); out = []
    for s in (0, 1): out.append(dict(hull=[(x, y, z * at(y, d)[2]) for y in Y for d in (0, wall) for x in (at(y, d)[s],) for z in (-1, 1)], pos=(0, 0, 0)))
    for s in (-1, 1): out.append(dict(hull=[(at(y, wall)[k], y, s * at(y, d)[2]) for y in Y for d in (0, wall) for k in (0, 1)], pos=(0, 0, 0)))
    out.append(bx((.43, .006, .40), (.032, .003, 0))); a, b = at(.02, .006), at(full, .006); out.append(dict(hull=[(x, y, z) for y, e in ((.02, a), (full, b)) for x in e[:2] for z in (-e[2], e[2])], pos=(0, 0, 0), mat='cloth'))
    q = quat('z', open); H = A([*HINGE, 0]); out.append(bx((.66, .012, .56), tuple(qmat(q) @ (A([.022, 1.030, 0]) - H) + H), q))
    return [*out, *({**cy(WHEEL[1], .045, (WHEEL[0], WHEEL[1], s * WHEEL[2]), quat('x', 90)), 'mat': 'rubber'} for s in (-1, 1))]


def bar(a, b, w, h=None):
    """A leg or a rail between two points, `w` across and `h` the other way."""
    a, b = A(a, float), A(b, float); return bx((w, float(np.linalg.norm(b - a)), h or w), tuple((a + b) / 2), align_y(b - a))


def board_shapes():
    out = []
    for s in (-1, 1):
        q, at = leaf(s); put = lambda size, y, z, **kw: out.append({**bx(size, tuple(at(0, y, z)), q), **kw})
        for z in (-1, 1): put((.021, LEAF, .044), LEAF / 2, z * (WIDTH / 2 - .022))
        for y, h in ((LEAF - .032, .062), (.125, .052)): put((.020, h, WIDTH - .088), y, 0)
        put((.008, LEAF - .214, WIDTH - .088), (LEAF + .088) / 2, 0, mat='plywood')
    return out


def pads(at): return [{**bx((.026, .014, .014), (x, .007, z)), 'mat': 'rubber'} for x, z in at]


def table_shapes():
    out = [cy(.300, .003, (0, .7085, 0)), *pads([(e * .236, s * z) for s in (-1, 1) for e, z in ((1, .205), (-1, .188))])]
    for s in (-1, 1): out += [bar((e * .234, .012, s * z), (-e * .175, .690, s * z), .015) for e, z in ((1, .205), (-1, .188))] + [bx((.43, .034, .012), (0, .690, s * .1965))]
    return out + [bar((e * .217, .036, -z), (e * .217, .036, z), .014) for e, z in ((1, .205), (-1, .188))]


def chair_shapes():
    out = [{**bx((.40, .013, .40), (.026, .452, 0)), 'mat': 'pine'}, {**bx((.011, .226, .40), (-.236, .722, 0), quat('z', 17)), 'mat': 'pine'}, *pads([(x, s * z) for s in (-1, 1) for x, z in ((.222, .2035), (-.259, .188))])]
    for s in (-1, 1): out += [bar((x0, y0, s * z), (x1, y1, s * z), .020, .006) for x0, y0, x1, y1, z in ((.215, .016, -.160, .438, .2035), (-.160, .438, -.292, .842, .2035), (-.248, .016, .182, .424, .1880))]
    return out + [bar((.150, .086, -.2005), (.150, .086, .2005), .011), bar((-.200, .060, -.185), (-.200, .060, .185), .011)]


def cup_shapes(): return [cy(.074, .010, (0, .006, 0)), cy(.036, .056, (0, .039, 0))]


def measure():
    """What a sack is to the simulation: the outline of its two halves, cut at the height where it is widest."""
    from scipy.spatial import ConvexHull
    P, _, _, _ = found(f'{BAG}/trashbag.gltf'); out = {}
    for k in SACKS:
        Q = slump(k)(P); out[k] = []
        for lo, hi in ((-1, .24), (.20, .46), (.40, 9)):
            q = Q[(Q[:, 1] >= lo) & (Q[:, 1] <= hi)]
            if np.ptp(q, 0).min() < .02: continue
            r = np.random.default_rng(3); D = norm(np.concatenate([np.eye(3), -np.eye(3), r.standard_normal((26, 3))])); i = np.unique([(q @ d).argmax() for d in D]); q = q[i]; out[k].append(q[ConvexHull(q).vertices].round(4).tolist())
    json.dump(out, open(FILE, 'w')); print({k: [len(h) for h in v] for k, v in out.items()})


def cafe_set(R):
    x, z = -7.12, 11.0; loose(R, 'cafe_table', 'cafe', 'steel', 7.5, [0, .5, 0], table_shapes(), (x, FOOT + .0005, z), yaw=24, part='table')
    for i, (a, b, yaw) in enumerate(((-.02, .60, 97), (.10, -.80, -64))): loose(R, f'cafe_chair{i}', 'cafe', 'steel', 5.0, [0, .4, 0], chair_shapes(), (x + a, FOOT + .0005, z + b), yaw=yaw, part='chair')
    loose(R, 'cafe_cup', 'cafe', 'tile', .42, [0, .03, 0], cup_shapes(), (x - .10, FOOT + .7110, z - .06), yaw=200, part='cup')


# Where the sacks came to rest against each other: sim/examples/settle.rs, started from SACKS turned by 25 degrees round (-8.55, -5.75).
HEAP = dict(a=((-8.55056, -.03860, -5.75059), (.018721, .216343, -.011246, .976073)), b=((-8.71692, -.05863, -6.17601), (-.180604, .207911, .065516, .959095)), c=((-8.11742, -.07013, -5.88873), (-.008330, .217165, -.106776, .970242)))


def build(R):
    for part, at, yaw, mass, k in (('green', (-6.80, FOOT + .0005, -8.12), 176, 19.0, {}), ('grey', (-6.83, FOOT + .0005, -7.38), 187, 25.0, dict(open=17.0, full=.86))): loose(R, f'bin_{part}', 'bins', 'polymer', mass, [0, .5, 0], bin_shapes(**k), at, yaw=yaw, part=part)
    for k, h in json.load(open(FILE)).items(): loose(R, f'sack_{k}', 'sacks', 'cloth', dict(a=6.5, b=5.0, c=4.2)[k], [0, .2, 0], [dict(hull=p, pos=(0, 0, 0)) for p in h], HEAP[k][0], q=HEAP[k][1], part=k)
    loose(R, 'board', 'board', 'pine', 9.5, [0, .5, 0], board_shapes(), (-8.2, FOOT + .0005, 7.6), yaw=78)
    cafe_set(R)


if __name__ == '__main__' and 'measure' in sys.argv: blender(); measure()
