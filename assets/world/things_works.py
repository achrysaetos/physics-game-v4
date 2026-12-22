"""The roadworks: plastic barriers across both ends of the street, cones round the skip, a sign on its folding frame, sand bags, and a stack of paving slabs."""
import math, os
from things_kit import *
from things import Make, fixed, loose
from site_plan import KX, FKX, ROAD, CROWN, bx

HERE = os.path.dirname(os.path.abspath(__file__)); MID, SPAN = (KX + FKX) / 2, (KX - FKX) / 2


def road(x): return CROWN + (ROAD - CROWN) * abs(np.asarray(x, float) - MID) / SPAN


def corners(shapes):
    """Every corner of a prop's collision shapes, in its own frame."""
    out = []
    for s in shapes:
        if 'hull' in s: out.append(A(s['hull'], float) + A(s.get('pos', (0, 0, 0)))); continue
        h = A(s['box']); P = A([(a, b, c) for a in (-1, 1) for b in (-1, 1) for c in (-1, 1)]) * h; out.append(P @ qmat(s.get('quat', (0, 0, 0, 1))).T + A(s['pos']))
    return np.concatenate(out)


def rest(shapes, x, z, yaw, reach=.2, lay=None):
    """Where a prop stands on the cambered road, half a millimetre clear of it. `reach` is how far from its middle its feet are, `lay` turns it over first."""
    d = reach * abs(math.cos(math.radians(yaw))) + 1e-3; q = qmul(quat('z', math.degrees(math.atan2(road(x + d) - road(x - d), 2 * d))), quat('y', yaw)); q = q if lay is None else qmul(q, lay); P = corners(shapes) @ qmat(q).T; return (x, float((road(P[:, 0] + x) - P[:, 1]).max()) + .0005, z), q


# ---- barriers

TOP, WEB, LOW, BARS = (.748, 1.0), .042, (.112, .392), 11          # the solid top and bottom of the moulding, how thick it is, and the bars between them
FOOT_Z = [(-.262, .0), (-.262, .020), (-.120, .040), (-.060, .066), (.060, .066), (.120, .040), (.262, .020), (.262, .0)]
LEAN = dict(a=1.3, b=-1.0)


def rounded(x0, x1, y0, y1, r, n, only=None):
    """Outline of a rectangle, anticlockwise, with the corners in `only` rounded: 0 lower left, 1 lower right, 2 upper right, 3 upper left."""
    out = []
    for k, (cx, cy, a) in enumerate(((x0 + r, y0 + r, 180), (x1 - r, y0 + r, 270), (x1 - r, y1 - r, 0), (x0 + r, y1 - r, 90))): out += [(cx + r * math.cos(math.radians(a + t)), cy + r * math.sin(math.radians(a + t))) for t in np.linspace(0, 90, n)] if only is None or k in only else [((x0, y0), (x1, y0), (x1, y1), (x0, y1))[k]]
    return out


def plate(th, look, pts, thick, dim=(), **kw):
    """The kit's slab, with those edges that nobody looks at (`dim`) given less of the picture."""
    th.slab(look, pts, thick, **kw); d = th.parts[-1]; d['weight'] = A([1.0, 1.0] + [.45 if i in dim else 1.0 for i in range(len(pts))])


def lean(th, i0, deg, off):
    q = quat('x', deg); p = A([off, .05, 0.0])
    for d in th.parts[i0:]: P, N = turn(d['P'] - p, d['N'], q, p); d['P'], d['N'] = P, N


def barrier(th, s, off):
    kw = dict(part=s); pe = 'pe' + s; h = WEB / 2; i0 = len(th.parts); up, low = rounded(-1, 1, *TOP, .075, 4, (2, 3)), rounded(-1, 1, *LOW, .05, 3, (0, 1)); face = lambda o, z=h: [(x + off, y, z) for x, y in o]
    for o, dn in ((up, (0,)), (low, (0, 1, 2, 3, 4, 5))): plate(th, pe, face(o), WEB, dn, where='low', **kw)
    bars = np.linspace(-.80, .80, BARS); y = (LOW[1] + TOP[0]) / 2; hb = TOP[0] - LOW[1]
    for k in (-1, 1): th.box(pe, (.05, hb, WEB), (off + k * .975, y, 0), skip=((1, 1), (1, -1)), **kw)
    for i, x in enumerate(bars): th.box(pe, (.032, hb + .02, .026), (off + x, y, 0), skip=((1, 1), (1, -1)), same=f'bar{s}{i % 3}', **kw)
    # fine: the same moulding with its plank and foot board sunk in, ribs, and the ring round them
    H = dict(where='high', **kw); bm = lambda a, b, w, d=WEB: th.beam(pe, [(off + a[0], a[1], 0), (off + b[0], b[1], 0)], w, d, up=(0, 0, 1), caps=True, **H)
    th.slab(pe, face(rounded(-.99, .99, TOP[0] + .01, TOP[1] - .01, .066, 7, (2, 3)), h - .007), WEB - .014, **H); th.slab(pe, face(rounded(-.99, .99, LOW[0] + .01, LOW[1] - .01, .042, 7, (0, 1)), h - .006), WEB - .012, **H)
    def ring(o, w):
        o = A(o); n = len(o); q = np.concatenate([o[-1:], o, o[:1]]); c = o.mean(0)
        for a, b in zip(o, np.roll(o, -1, 0)):
            m = norm(A([a[1] - b[1], b[0] - a[0]])); th.slab(pe, [(off + p[0], p[1], h) for p in (a, b, b + m * w, a + m * w)], WEB, **H)
    ring(rounded(-1, 1, *TOP, .075, 9, (2, 3)), .040); ring(rounded(-1, 1, *LOW, .05, 7, (0, 1)), .034)
    for x in bars[1:-1:2]: bm((x + .0, LOW[0] + .02), (x, LOW[1] - .02), .012, WEB - .004)
    # the ends hook into each other: two pins on the left, two claws on the right
    for y in (.30, .84):
        th.box(pe, (.046, .050, .030), (off - 1.021, y, 0), skip=((0, 1),), same='pin' + s, where='low', **kw); th.box(pe, (.044, .016, .030), (off - 1.020, y + .017, 0), **H); th.tube(pe, [(off - 1.030, y - .024, 0), (off - 1.030, y + .024, 0)], .010, 12, **H)
        th.box(pe, (.050, .044, .036), (off + 1.023, y - .004, 0), skip=((0, -1),), same='claw' + s, where='low', **kw); [th.box(pe, (.050, .044, .010), (off + 1.023, y - .004, g * .013), **H) for g in (-1, 1)]; th.box(pe, (.012, .044, .036), (off + 1.004, y - .004, 0), **H); th.box(pe, (.012, .044, .030), (off + 1.042, y - .004, 0), **H)
    lean(th, i0, LEAN[s], off)
    for k in (-1, 1): foot(th, 'foot', off + k * .80, s, 1 if k > 0 else 0)


def foot(th, look, x, s, i):
    """A hump of black recycled PVC the barrier plugs into. It turns, so that the barriers can be stacked."""
    F = A(FOOT_Z); w = np.interp(abs(F[:, 0]), [0, .10, .262], [.062, .060, .040]); kw = dict(part=s, flip=False); n = len(F); a, b = (np.stack([x + g * w, F[:, 1], F[:, 0]], 1) for g in (-1, 1)); yaw = (4, -7)[i]; q = quat('y', yaw); at = (x - (qmat(q) @ A([x, 0, 0]))[0], 0, -(qmat(q) @ A([x, 0, 0]))[2])
    for j in range(n - 1): e = [a[j], a[j + 1], b[j + 1], b[j]]; m = np.cross(e[1] - e[0], e[3] - e[0]); th.poly(look, e if m[1] + abs(F[j][1]) * 0 >= 0 else e[::-1], None if j not in (0, n - 2) else (0, 0, -1 if j == 0 else 1), q=q, at=at, **{**kw, 'same': f'foot{i}t{j}'})
    for g, e in ((-1, a), (1, b)):
        # the side in convex pieces: arm, hump, arm
        for m, ids in enumerate(((0, 1, 2), (0, 2, 5, 7), (2, 3, 4, 5), (5, 6, 7))): th.poly(look, [e[k] for k in ids], (g, 0, 0), q=q, at=at, **{**kw, 'same': f'foot{i}s{g}{m}'})
    th.box(look, (.074, .068, .052), (x, .086, 0), skip=((1, 1), (1, -1)), q=q, **{**kw, 'same': f'boss{i}'})
    H = dict(where='high', part=s, q=q, at=at); th.tube(look, [(x, .060, 0), (x, .072, 0)], .052, 24, **H)
    for g in (-1, 1): [th.box(look, (.075, .006, .010), tuple(A((x, 0, 0)) + qmat(q) @ A((0, .036 - .010 * j, g * (.135 + .032 * j)))), q=q, where='high', part=s) for j in range(4)]


def barriers(): th = Thing('barrier', 768); barrier(th, 'a', 0.0); barrier(th, 'b', 3.0); return th


def apart(step, tints=None):
    """Puts what was painted side by side back on its own middle; `tints` makes further ones from the same picture."""
    def pose(g):
        out = {k: moved(c, at=(-step * i, 0, 0)) for i, (k, c) in enumerate(g.items())}; return {**out, **{k: {**out[a], 'C': out[a]['C'] * A(t)} for k, (a, t) in (tints or {}).items()}}
    return pose


ORANGE, PALE = (.66, .100, .011), (.70, .235, .090)


def box01(l, v, a, b, e=.0012): return l.mul(l.ramp(v, a - e, a + e), l.ramp(v, b + e, b - e))


def weathered(l, fade, seed):
    """Orange polymer the sun has bleached, whitened along its edges and rubbed by other barriers."""
    f = l.ramp(l.m2('ADD', l.mul(l.noise(.7, 6, .6, seed=seed), .8), l.mul(l.height(.1, 1.0), .35)), .75 - fade, 1.05 - fade * .5); l.over(1.0, l.mix(ORANGE, PALE, f), l.lerp(.42, .66, f)); l.over(l.mul(l.edge(.010, .05, .5), l.ramp(l.noise(.06, 7, .7, seed=seed + 3), .42, .62), .55), (.74, .40, .26), .7)


def rubs(l, amount, seed, dark=(.045, .040, .036)):
    """Long marks along it: black from tyres and rubber feet, pale where the plastic is scraped."""
    k = l.mul(l.ramp(l.noise(.35, 5, .6, seed=seed + 11), .54, .72), l.ramp(l.noise(.030, 5, .7, (.10, 1, 1), warp=.6, seed=seed + 12), .56, .70)); l.over(l.mul(k, amount), dark, .7)
    s = l.ac('Scratches003', .55, 'Color', seed=seed); l.over(l.mul(l.ramp(l.grey(s), .18, .55), l.ramp(l.noise(.3, 5, .6, seed=seed + 14), .42, .62), amount), (.74, .50, .38), .72, high=-.0002)


def pe(l, off, fade, dirt, seed, tilt):
    u, y = l.m2('SUBTRACT', l.axis('x'), off), l.axis('y'); z = l.m2('ABSOLUTE', l.m2('SUBTRACT', l.axis('z'), l.mul(l.m2('SUBTRACT', y, .05), math.tan(math.radians(tilt))))); weathered(l, fade, seed); l.high = l.m2('ADD', l.mul(l.noise(.22, 3, .5, seed=seed), .0022), l.mul(l.noise(.004, 2), .00006)); l.high = l.m2('ADD', l.high, l.mul(l.ramp(z, .0022, .0008), .0011)); rubs(l, .75, seed)
    # the reflecting plank: one long sticker in seven blocks, dull, scratched, lifting at its ends
    on = l.mul(box01(l, u, -.925, .925), box01(l, y, .800, .948), l.ramp(z, .008, .010)); n = l.m2('DIVIDE', l.m2('ADD', u, .925), 1.85 / 14); red = l.ramp(l.m2('FRACT', l.mul(n, .5)), .4985, .5015)
    rim = l.m2('MINIMUM', l.m2('SUBTRACT', .925, l.m2('ABSOLUTE', u)), l.mul(l.m2('MINIMUM', l.m2('SUBTRACT', y, .800), l.m2('SUBTRACT', .948, y)), 2.2)); gone = l.ramp(l.m2('ADD', l.noise(.09, 9, .72, seed=seed + 5), l.mul(l.ramp(rim, .045, .0), .19 + .10 * dirt)), .66, .675); on = l.mul(on, l.inv(gone)); edge = l.mul(on, l.ramp(gone, 0, .02))
    white, crimson = l.mix((.60, .60, .575), (.42, .41, .375), l.noise(.18, 7, .65, seed=seed + 6)), l.mix((.40, .016, .014), (.46, .060, .040), l.noise(.22, 7, .65, seed=seed + 7)); l.over(on, l.mix(crimson, white, red), .36, high=.0004)
    s = l.ac('Scratches004', .7, 'Opacity', seed=seed + 2); l.over(l.mul(on, l.ramp(s, .10, .45), .55), (.33, .30, .27), .7); m = l.ramp(l.noise(.12, 8, .72, (.5, 1, 1), seed=seed + 8), .50, .80); l.over(l.mul(on, m, .35 + .25 * dirt), (.17, .155, .13), .75)
    l.over(l.mul(l.ramp(l.noise(.013, 5, .8, seed=seed + 9), .66, .74), l.ramp(l.noise(.5, 3), .40, .60), .6), (.20, .165, .13), .9)
    l.grime(.45 + .25 * dirt, (.085, .070, .054), dist=.035); l.over(l.mul(l.ramp(l.m2('ADD', l.mul(l.inv(l.height(.06, .52)), .62), l.mul(l.noise(.045, 9, .75, seed=seed + 4), .85)), .60, .98), .45 + .35 * dirt), (.155, .128, .098), .92); l.dust(.30 + .3 * dirt, (.30, .26, .21)); l.round = .0075


def black(l, amount=.5, tex=.5):
    """Recycled PVC and rubber: grey rather than black, scuffed, with the road's dust on it."""
    l.over(1.0, l.mix((.020, .019, .018), (.048, .045, .042), l.noise(.10, 8, .7, seed=3)), .72); l.high = l.m2('ADD', l.mul(l.grey(l.ac('Rubber004', tex, 'Displacement')), .0008), l.mul(l.noise(.012, 6, .7), .0010)); l.over(l.mul(l.edge(.007, .05, .45), l.ramp(l.noise(.03, 7, .7, seed=5), .40, .60), .6), (.13, .12, .11), .85); l.scuffs(.4, .4, (.15, .14, .13))
    l.over(l.mul(l.ramp(l.m2('ADD', l.mul(l.cavity(.05), .5), l.noise(.06, 9, .72, seed=6)), .48, .82), amount), (.165, .142, .115), .95); l.dust(amount, (.23, .20, .165)); l.round = .005


def barrier_shapes(s):
    q = quat('x', LEAN[s]); M = qmat(q); at = lambda x, y: tuple(M @ (A([x, y, 0]) - A([0, .05, 0])) + A([0, .05, 0])); b = lambda w, h, d, x, y: bx((w, h, d), at(x, y), q); y = (LOW[1] + TOP[0]) / 2; hb = TOP[0] - LOW[1]
    F = lambda x: dict(hull=[(x + g * w, y, z) for z, y, w in ((-.262, 0, .040), (-.262, .020, .040), (-.060, .066, .060), (.060, .066, .060), (.262, .020, .040), (.262, 0, .040)) for g in (-1, 1)], pos=(0, 0, 0), mat='rubber')
    return [b(2.0, TOP[1] - TOP[0], WEB, 0, sum(TOP) / 2), b(2.0, LOW[1] - LOW[0], WEB, 0, sum(LOW) / 2), *(b(.05, hb - .002, WEB, k * .975, y) for k in (-1, 1)), *(b(.032, hb - .002, .026, k * .32, y) for k in (-1, 1)), F(-.80), F(.80)]


# ---- cones

SQ, CUT, TIP = .205, .078, .745                                    # half the base's width, its cut corners, how high it is
cone_r = lambda y: .142 - .160 * (y - .062)
OCT = [(SQ, -SQ + CUT), (SQ, SQ - CUT), (SQ - CUT, SQ), (-SQ + CUT, SQ), (-SQ, SQ - CUT), (-SQ, -SQ + CUT), (-SQ + CUT, -SQ), (SQ - CUT, -SQ)]


def beaten(P, N, s):
    """The second cone has been driven over: its tip is squeezed, its side creased, a corner of its base curls up."""
    if s != 'b': return P, N
    P = P.copy(); x, y, z = P.T; t = np.clip((y - .05) / .7, 0, 1); a = np.arctan2(z, x); d = np.abs((a - 2.2 + math.pi) % (2 * math.pi) - math.pi); g = .017 * np.exp(-(d / .55) ** 2 - ((y - .43 - .05 * d) / .055) ** 2) + .010 * np.exp(-(d / .8) ** 2 - ((y - .24) / .05) ** 2); r = np.hypot(x, z) + 1e-9; k = np.where(y > .06, np.clip(1 - g / r, .3, 1), 1); P[:, 0] = x * k * (1 + .16 * t ** 2) + .012 * t ** 2; P[:, 2] = z * k * (1 - .22 * t ** 2); c = np.clip((x + z) / (2 * SQ) - .45, 0, 1); P[:, 1] = y + .05 * c * (y < .06); return P, N


def cone(th, s, off):
    kw = dict(part=s); i0 = len(th.parts); lo, hi = dict(where='low', **kw), dict(where='high', **kw); q = A(OCT); inner = lambda k, y: [(x * k, y, z * k) for x, z in q]; skin = 'skin' + s; base = 'base'
    th.poly(base, inner(.90, .036), (0, 1, 0), **kw)
    for j in range(8): a, b = q[j], q[(j + 1) % 8]; m = (*norm(a + b),); m = (m[0], 0, m[1]); th.poly(base, [(a[0], 0, a[1]), (b[0], 0, b[1]), (b[0], .027, b[1]), (a[0], .027, a[1])], m, **kw); th.poly(base, [(a[0], .027, a[1]), (b[0], .027, b[1]), (b[0] * .9, .036, b[1] * .9), (a[0] * .9, .036, a[1] * .9)], (m[0] * .4, .9, m[2] * .4), **kw)
    if s == 'b': th.poly(base, inner(1.0, 0.0), (0, -1, 0), weight=.6, **kw)
    rings = [.062, .735] if s == 'a' else [.062, .19, .27, .35, .43, .51, .62, .735]
    th.lathe(skin, [(.166, .034), (.160, .050), (cone_r(.062), .062)], 16, **lo); th.lathe(skin, [(cone_r(y), y) for y in rings], 16, **lo); th.lathe(skin, [(cone_r(.735), .735), (.026, TIP), (.0, TIP - .002)], 16, 80, **lo)
    f = lambda a, b, d=0.0, n=30: [(cone_r(y) + d, y) for y in np.linspace(a, b, n)]
    th.lathe(skin, [(.170, .034), (.168, .046), (.162, .051), (.150, .054), (.144, .062), *f(.066, .300, 0, 22), (cone_r(.303) - .003, .3035), *f(.306, .540, -.0035, 22), (cone_r(.541) + .0015, .5415), *f(.546, .728, .001, 14), (.032, .738), (.027, .743), (.021, .744), (.017, .738), (.0155, .60), (0, .60)], 64, 60, **hi)
    for d in th.parts[i0:]: d['P'], d['N'] = beaten(d['P'], d['N'], s); d['P'] = d['P'] + [off, 0, 0]


def cones(): th = Thing('cone', 384); cone(th, 'a', 0.0); cone(th, 'b', 1.5); return th


def skin(l, off, fade, dirt, seed):
    y = l.axis('y'); weathered(l, fade, seed); l.over(1.0, l.mix(l.col, (.60, .045, .012), .45)); l.high = l.mul(l.noise(.10, 3, .5, seed=seed), .0016); rubs(l, .6 + .4 * dirt, seed)
    on = box01(l, y, .3045, .5405, .0008); w = l.mix((.60, .60, .58), (.40, .385, .345), l.noise(.09, 8, .7, seed=seed + 6)); tear = l.ramp(l.m2('ADD', l.noise(.05, 9, .72, seed=seed + 5), l.mul(l.max(l.ramp(y, .325, .305), l.ramp(y, .520, .540)), .10)), .69, .70); on = l.mul(on, l.inv(tear)); l.over(on, w, .38)
    s = l.ac('Scratches004', .45, 'Opacity', seed=seed + 2); l.over(l.mul(on, l.ramp(s, .08, .40), .7), (.28, .25, .22), .7)
    # hands, tyres and the road: black smears round the widest parts, dust in every fold
    l.over(l.mul(l.ramp(l.noise(.16, 7, .68, (1, .6, 1), seed=seed + 8), .52, .74), .25 + .45 * dirt), (.105, .088, .070), .82); t = l.mul(l.ramp(l.noise(.05, 6, .7, (1, 1.8, 1), warp=.8, seed=seed + 9), .60, .72), l.ramp(l.noise(.3, 4, seed=seed), .45, .62)); l.over(l.mul(t, .75), (.030, .027, .024), .7)
    l.grime(.55 + .2 * dirt, (.075, .062, .048), dist=.03); l.over(l.mul(l.ramp(l.m2('ADD', l.mul(l.inv(l.height(.04, .30)), .6), l.mul(l.noise(.035, 9, .75, seed=seed + 4), .85)), .66, 1.0), .5 + .3 * dirt), (.150, .124, .095), .92); l.round = .003


def cone_shapes(): a = np.arange(12) * math.pi / 6; return [dict(hull=[(x, y, z) for y in (0, .030) for x, z in OCT], pos=(0, 0, 0), mat='rubber'), dict(hull=[(r * math.cos(t), y, r * math.sin(t)) for y, r in ((.0305, .147), (.735, .034)) for t in a] + [(0, TIP, 0)], pos=(0, 0, 0))]


def tipped():
    """The turn that lays a cone down on the edge of its base and its tip."""
    P = corners(cone_shapes()); lo = lambda a: (P @ qmat(quat('x', a)).T)[:, 1]; b = P[:, 1] < .04; x, y = 60.0, 120.0
    for _ in range(40): m = (x + y) / 2; h = lo(m); x, y = (m, y) if h[~b].min() > h[b].min() else (x, m)
    return quat('x', x)


CONES = ((-9.6, 1.0, 25, 'a', 0), (-11.8, 1.3, 140, 'c', 0), (-11.9, -4.4, -52, 'b', 1), (-9.7, -4.7, 260, 'a', 0))


# ---- the sign

TILT, DEEP, SW, SH, S0 = 12.0, .30, 1.05, .75, .215                # how far the front leans back, half its spread, the plate's size, how far up the front legs it starts
C, S = math.cos(math.radians(TILT)), math.sin(math.radians(TILT)); on = lambda x, s, d=0.0: (x, s * C + d * S, DEEP - s * S + d * C)      # a point `s` up the front and `d` before it
HINGE = on(0, .925, -.030); REAR = (.0125, -DEEP)


def rear(t): return HINGE[1] + (REAR[0] - HINGE[1]) * t, HINGE[2] + (REAR[1] - HINGE[2]) * t


def sign():
    th = Thing('sign', 416); o = [(x, y + S0) for x, y in rounded(-SW / 2, SW / 2, 0, SH, .04, 3)]; b = .025; g = 'galv'; nf = (0, S, C)
    th.poly('face', [on(x, s) for x, s in o], nf); th.poly('back', [on(x, s, -.003) for x, s in o], (0, -S, -C), weight=.8)
    for p, q in zip(o, o[1:] + o[:1]): m = norm(A([q[1] - p[1], p[0] - q[0]])); th.poly('back', [on(*p), on(*q), on(*q, -.003), on(*p, -.003)], A(on(m[0], m[1])) - A(on(0, 0)), weight=.6)
    Z = -.003 - b / 2
    for k in (-1, 1):
        th.beam(g, [on(k * .40, .0, Z), on(k * .40, .95, Z)], b, b, up=(0, 0, 1), caps=False, weight=.8, same='leg'); r0, r1 = rear(-.02), rear(1.0); th.beam(g, [(k * .372, *r0), (k * .372, *r1)], b, b, up=(0, 0, 1), caps=False, weight=.8, same='back leg')
        s = .36; a, t = on(k * .384, s, Z), rear(.66); th.beam(g, [a, (k * .387, *t)], .004, .020, faces=(0, 1, 3), caps=False, weight=.8, same='stay')
        th.tube(g, [on(k * .425, .925, Z - .004), on(k * .345, .925, Z - .004)], .006, 8, where='high'); th.tube(g, [on(k * .396, s, Z), on(k * .372, s, Z)], .008, 8, where='high')
        for s in (.30, .86): th.tube('bolt', [on(k * .40, s, -.001), on(k * .40, s, .0045)], [.009, .0075], 10, where='high'); th.tube('bolt', [on(k * .40, s, Z - b / 2), on(k * .40, s, Z - b / 2 - .007)], .008, 6, where='high')
    for y, z, nm in ((b / 2, DEEP - .0155, 'bar0'), (b / 2, -DEEP, 'bar1')): th.beam(g, [(-.4125, y, z), (.4125, y, z)], b, b, weight=.8, same=nm)
    th.beam(g, [on(-.388, .60, Z), on(.388, .60, Z)], b, b, up=(0, 1, 0), caps=False, faces=(0, 2, 3), weight=.8)
    return th


def words(l):
    """ROAD CLOSED in white on red inside a white line, by its place on the plate."""
    from PIL import Image, ImageDraw, ImageFont
    import bpy
    p = f'{TMP}/works_sign.png'; k = 1600; W, H = int(SW * k), int(SH * k); im = Image.new('L', (W, H)); d = ImageDraw.Draw(im); e = lambda v: int(v * k); os.makedirs(TMP, exist_ok=True)
    d.rounded_rectangle([e(.020), e(.020), W - e(.020), H - e(.020)], e(.028), fill=255); d.rounded_rectangle([e(.036), e(.036), W - e(.036), H - e(.036)], e(.016), fill=0); size = .226; wide = ImageFont.truetype(FACE, 1000).getlength('CLOSED') / 1000; f = ImageFont.truetype(FACE, e(min(size, (SW - .165 - .040) / wide)))
    for t, y in (('ROAD', .238), ('CLOSED', .512)):
        w = sum(d.textlength(c, font=f) for c in t) + e(.008) * (len(t) - 1); x = (W - w) / 2
        for c in t: d.text((x, e(y)), c, font=f, fill=255, anchor='lm'); x += d.textlength(c, font=f) + e(.008)
    im.convert('RGB').save(p); g = bpy.data.images.load(p); g.colorspace_settings.name = 'Non-Color'; v = l.N('ShaderNodeCombineXYZ', l.m2('ADD', l.m2('DIVIDE', l.axis('x'), SW), .5), l.m2('DIVIDE', l.m2('SUBTRACT', l.m2('DIVIDE', l.axis('y'), C), S0), SH), 0.0)
    return l.N('ShaderNodeSeparateColor', l.N('ShaderNodeTexImage', v, image=g, out=0), out=None).outputs[0]


FACE = next((p for p in ('/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf',) if os.path.exists(p)), FONT)


def face(l):
    t = words(l); red = l.mix((.42, .013, .012), (.50, .060, .035), l.ramp(l.noise(.6, 6, .6, seed=2), .35, .75)); l.over(1.0, l.mix(red, (.66, .66, .63), t), l.lerp(.30, .46, l.noise(.2, 7, .7))); l.high = l.mul(l.noise(.35, 1, .4, seed=3), .004)
    # knocks along the rim down to grey metal, scratches from being stacked with others, dried splashes
    x, y = l.m2('ABSOLUTE', l.axis('x')), l.m2('DIVIDE', l.axis('y'), C); rim = l.m2('MINIMUM', l.m2('SUBTRACT', SW / 2, x), l.m2('MINIMUM', l.m2('SUBTRACT', y, S0), l.m2('SUBTRACT', S0 + SH, y))); k = l.ramp(l.m2('ADD', l.noise(.03, 9, .74, seed=4), l.mul(l.ramp(rim, .022, .0), .22)), .72, .735); l.over(k, (.30, .29, .27), .5, .6, high=-.0003)
    s = l.ac('Scratches003', .8, 'Color', seed=3); l.over(l.mul(l.ramp(l.grey(s), .15, .50), .55), (.52, .46, .42), .6); s = l.ac('Scratches004', 1.1, 'Opacity', seed=1); l.over(l.mul(l.ramp(s, .1, .5), .5), (.24, .20, .18), .6)
    l.over(l.mul(l.ramp(l.noise(.11, 9, .74, (1, .45, 1), seed=6), .50, .78), .45), (.150, .125, .100), .85); l.over(l.mul(l.ramp(l.noise(.010, 4, .8, seed=7), .66, .72), l.ramp(l.m2('ADD', l.mul(l.inv(l.height(.2, .75)), .4), l.noise(.25, 4)), .50, .75), .8), (.20, .165, .125), .95)
    l.over(l.mul(l.ramp(l.m2('ADD', l.mul(l.inv(l.height(.20, .42)), .5), l.mul(l.noise(.05, 9, .75, seed=8), .85)), .62, 1.0), .75), (.160, .134, .104), .92); l.round = .0015


def galv(l, dull=.5):
    """Zinc gone grey and white, brown where it has been knocked through."""
    c = l.mix((.20, .205, .205), (.36, .365, .36), l.ramp(l.noise(.05, 8, .75, seed=2), .3, .7)); l.over(1.0, c, l.lerp(.45, .72, l.noise(.08, 8, .7)), dull); l.high = l.mul(l.noise(.01, 5, .7), .0003); l.over(l.mul(l.ramp(l.noise(.10, 8, .72, seed=5), .54, .72), .55), (.44, .44, .42), .85, .1)
    l.rust(l.mul(l.ramp(l.m2('ADD', l.noise(.05, 9, .74, seed=6), l.mul(l.edge(.006), .12)), .70, .76), .9)); l.scuffs(.4, .5, (.40, .30, .16)); l.grime(.65, dist=.03, foot=.22); l.round = .0025


def reverse(l):
    l.over(1.0, l.mix((.165, .168, .165), (.235, .238, .232), l.noise(.4, 7, .65)), .52, .15); l.high = l.mul(l.noise(.35, 1, .4, seed=3), -.006); l.scuffs(.6, .8, (.40, .40, .38)); s = l.ac('Leaking002', .9, 'Opacity', seed=1); l.over(l.mul(l.ramp(s, .1, .7), .45), (.095, .080, .062), .8)
    x, y = l.axis('x'), l.m2('DIVIDE', l.axis('y'), C); on = l.mul(box01(l, x, -.19, -.05), box01(l, y, .71, .79)); torn = l.mul(on, l.ramp(l.noise(.05, 8, .75, seed=4), .44, .46)); l.over(torn, (.44, .42, .36), .85, 0.0, high=.0002); l.grime(.55, dist=.05, foot=.40); l.dust(.3); l.round = .0015


def sign_shapes():
    b = .025; q = quat('x', -TILT); Z = -.003 - b / 2; r0, r1 = A(rear(0.03)), A(rear(1.0)); d = r1 - r0; L = math.hypot(*d); m = (r0 + r1) / 2; qr = quat('x', math.degrees(math.atan2(d[1], d[0])) - 90)
    return [bx((SW, SH, .003), on(0, S0 + SH / 2, -.0015), q), *(bx((b, .90, b), on(k * .40, .49, Z), q) for k in (-1, 1)), *(bx((b, L - .06, b), (k * .372, *m), qr) for k in (-1, 1)), bx((.825, b, b), (0, b / 2, DEEP - .0155)), bx((.825, b, b), (0, b / 2, -DEEP))]


# ---- sand bags

def cloth(seed, bar=None):
    """A woven sack with 15 kg of sand in it, tied at the neck, laid down by Blender's cloth: rings from its sewn end to the tail, in contract axes."""
    f = f'{TMP}/works_bag{seed}.npy'
    if os.path.exists(f): return np.load(f)
    import bpy
    from mathutils import noise as NS, Vector
    n, m = 70, 80; s = np.linspace(0, .69, n); a = np.arange(m) * 2 * math.pi / m; NECK = .565; w = .175; P, G = np.zeros((n, m, 3)), np.zeros((n, m)); r = np.random.default_rng(seed); ph = r.uniform(0, 6.28, 4)
    for i, t in enumerate(s):
        open_ = np.clip(abs(t - NECK) / (.13 if t < NECK else .10), 0, 1) ** .8; end = np.clip(t / .13, 0, 1) ** .5; b = (.004 + .058 * end) * open_ + .014 * (1 - open_); ww = (w * (1 - .10 * end)) * open_ + .020 * (1 - open_); k = 1 + (1 - open_) * .30 * np.sin(9 * a + ph[0]) + (1 - open_) * .14 * np.sin(15 * a + ph[1])
        if t > NECK: b = .014 - .011 * open_; ww = .020 + .070 * open_
        P[i] = np.stack([ww * np.cos(a) * k, .066 + (bar or 0) + b * np.sin(a) * k, np.full(m, t - .30)], 1); G[i] = 1.0 if abs(t - NECK) < .006 else 0
    ids = np.arange(n * m).reshape(n, m); Q = [(ids[i, j], ids[i, (j + 1) % m], ids[i + 1, (j + 1) % m], ids[i + 1, j]) for i in range(n - 1) for j in range(m)] + [tuple(ids[i, [j, j + 1, m - j - 1, m - j]][::d]) for i, d in ((0, 1), (n - 1, -1)) for j in range(1, m // 2 - 1)]
    z = lambda V: np.stack([V[..., 0], -V[..., 2], V[..., 1]], -1).reshape(-1, 3); me = bpy.data.meshes.new('bag'); me.from_pydata((z(P) + r.normal(0, .0006, (n * m, 3))).tolist(), [], [tuple(int(v) for v in q) for q in Q]); o = bpy.data.objects.new('bag', me); sc = bpy.context.scene; sc.collection.objects.link(o); bpy.context.view_layer.objects.active = o
    pin = o.vertex_groups.new(name='pin'); pin.add([int(v) for v in ids[(G > 0).any(1)].ravel()], .6, 'REPLACE'); things = [o]
    c = o.modifiers.new('c', 'CLOTH'); k = c.settings; k.quality = 6; k.mass = .00006; k.tension_stiffness = k.compression_stiffness = 25; k.shear_stiffness = 6; k.bending_stiffness = .02; k.air_damping = 2; k.use_pressure = True; k.uniform_pressure_force = .35; k.fluid_density = 2.2; full = o.vertex_groups.new(name='full'); full.add([int(v) for v in ids[s < NECK - .02].ravel()], 1.0, 'REPLACE'); k.vertex_group_pressure = 'full'; c.collision_settings.distance_min = .003; c.collision_settings.collision_quality = 2; c.point_cache.frame_end = 60
    h = bar or 0; Z = [-2, -.6, -h / 2 - .003, -h / 2, h / 2, h / 2 + .003, .6, 2] if bar else [-2, 2]; H = [0, 0, 0, h, h, 0, 0, 0]; e = bpy.data.meshes.new('g'); e.from_pydata([(x, -v, H[i] if bar else 0) for x in (-2, 2) for i, v in enumerate(Z)], [], [(i, i + 1, i + 1 + len(Z), i + len(Z)) for i in range(len(Z) - 1)]); g = bpy.data.objects.new('g', e); sc.collection.objects.link(g); g.modifiers.new('k', 'COLLISION'); g.collision.thickness_outer = .002; g.collision.cloth_friction = 30; things.append(g)
    for t in range(1, 61): sc.frame_set(t)
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); V = np.empty(n * m * 3, np.float32); e.vertices.foreach_get('co', V); V = V.reshape(-1, 3); P = np.stack([V[:, 0], V[:, 2], -V[:, 1]], 1).reshape(n, m, 3).astype(float)
    for g in things: bpy.data.objects.remove(g, do_unlink=True)
    os.makedirs(TMP, exist_ok=True); np.save(f, P); return P


def sacks():
    """Two of them: one across the bar at the back of the sign, one flat on the road. The game's mesh is every few rings of the same cloth, smoothed."""
    from scipy.ndimage import gaussian_filter1d as blur
    from meshlib import grid_mesh
    th = Thing('sandbag', 288)
    for s, seed, bar in (('a', 1, .025), ('b', 2, None)):
        P = cloth(seed, bar) + [0 if s == 'a' else 1.2, 0, 0]; n, m = P.shape[:2]; per = np.linalg.norm(np.diff(np.concatenate([P, P[:, :1]], 1), axis=1), axis=2).sum(1); L = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(P.mean(1), axis=0), axis=1))])
        def skin(Q, look, rows, cols, where):
            R = np.concatenate([Q[rows][:, cols], Q[rows][:, cols[:1]]], 1); N, T = grid_mesh(R); N = N.reshape(R.shape); N[:, 0] = N[:, -1] = norm(N[:, 0] + N[:, -1]); V = R.reshape(-1, 3); N = N.reshape(-1, 3); out = np.sign((N * (R - R.mean(1, keepdims=True)).reshape(-1, 3)).sum()); N = N * out; f = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]]); T = np.where(((f * N[T[:, 0]]).sum(1) < 0)[:, None], T[:, ::-1], T); k = len(cols) + 1
            th.add(look, V, N, T, UV=np.stack([np.tile(np.linspace(-.5, .5, k), len(rows)) * np.repeat(per[rows], k) * .92, np.repeat(L[rows], k)], 1), where=where, part=s)
        P = np.concatenate([P[:1], blur(blur(P, .7, axis=0, mode='nearest'), .7, axis=1, mode='wrap')[1:]]); skin(P, 'sack', np.arange(n), np.arange(m), 'high'); Q = blur(blur(P, 2.0, axis=0, mode='nearest'), 3.0, axis=1, mode='wrap'); Q = np.concatenate([P[:1], Q[1:]]); skin(Q, 'sack', RINGS, np.round(np.arange(12) * m / 12).astype(int), 'low')
        k = int(round(.565 / .69 * (n - 1))); c = P[k]; o = c.mean(0); u = c[:: 4] - o; th.tube('string', np.concatenate([o + u * 1.10, (o + u * 1.10)[:3] + [[0, .002, .004]]]), .0028, 6, where='high', part=s)
    return th


RINGS = np.array([0, 4, 11, 20, 30, 40, 49, 54, 57, 61, 65, 69])


def sack(l):
    """White woven polypropylene that has lain in the road: grey, damp at the bottom, sand coming through the weave."""
    y = l.axis('y'); l.over(1.0, l.mix((.50, .485, .43), (.36, .335, .275), l.ramp(l.noise(.20, 7, .65, seed=2), .30, .72)), .62); w = l.ph('rough_linen', .34, 'disp'); l.high = l.mul(l.grey(w), .0010); l.over(l.mul(l.ramp(l.grey(l.ph('rough_linen', .34)), .55, .25), .35), (.20, .175, .13))
    l.over(l.mul(l.ramp(l.noise(.07, 8, .72, seed=4), .50, .76), .6), (.25, .195, .125), .9); l.over(l.mul(l.ramp(l.m2('ADD', l.mul(l.inv(l.height(.0, .07)), .6), l.mul(l.noise(.04, 8, .72, seed=5), .8)), .55, 1.0), .8), (.115, .092, .066), .95); l.grime(.7, (.10, .080, .055), dist=.035); l.scuffs(.3, .4, (.09, .08, .07)); l.round = .002


def bag_shapes(s):
    """Lobes of sand as the cloth left them, with the bar of the sign between them where one lies across it."""
    return [dict(hull=h, pos=(0, 0, 0)) for h in LOBES[s]]


LOBES = dict(a=[], b=[])


# ---- the stack of slabs

SLAB, THICK, BEAR = .450, .050, .075                               # square paving slabs, and the timbers they lie on
KINDS = dict(a=[(0, 0), (.413, 0), (.45, .031), (.45, .45), (0, .45)], b=[(0, 0), (.45, 0), (.45, .45), (0, .45)], c=[(.018, 0), (.45, 0), (.45, .428), (.434, .45), (0, .45), (0, .026)],
             half=[(0, 0), (.45, 0), (.45, .262), (.205, .301), (0, .243)], rest=[(.45, .276), (.45, .45), (0, .45), (0, .258)])


def pile():
    """(kind, middle, turn) of every slab: eight in one pile, four and a broken one in the other, and the piece that came off it stood against them."""
    r = np.random.default_rng(12); out = [('a', (-.243, BEAR + 7 * (THICK + .0012), .004), -3.5)]; out += [('b', (.246, BEAR + 3 * (THICK + .0012), -.006), 2.0)]
    for i in range(7): out.append(('cbcacbc'[i], (-.238 + r.uniform(-.008, .008), BEAR + i * (THICK + .0012), r.uniform(-.010, .010)), 90 * int(r.integers(4)) + r.uniform(-1.3, 1.3)))
    for i in range(3): out.append(('bcb'[i], (.240 + r.uniform(-.007, .007), BEAR + i * (THICK + .0012), r.uniform(-.010, .010)), 90 * int(r.integers(4)) + r.uniform(-1.3, 1.3)))
    q = [quat('y', a) for _, _, a in out]; out = [(k, A(c) + [0, THICK, 0], q_) for (k, c, _), q_ in zip(out, q)]
    return out + [('half', A([.236, BEAR + 4 * (THICK + .0012) + THICK, .030]), quat('y', 187)), ('rest', A([.584, .1085, -.05]), qmul(quat('y', 5), qmul(quat('z', -69), quat('y', 90))))]


def outline(k): p = A(KINDS[k]); c = A([.225, .225]) if k not in ('half', 'rest') else (p.min(0) + p.max(0)) / 2; return np.stack([p[:, 0] - c[0], 0 * p[:, 0], c[1] - p[:, 1]], 1)
def slab_at(k, c, q): P = outline(k); return np.concatenate([P, P - [0, THICK, 0]]) @ qmat(q).T + c
def timbers(): return [((.96, BEAR, .073), (.012, BEAR / 2, -.140), 1.6), ((.93, BEAR, .075), (-.006, BEAR / 2, .137), -2.2)]


PILE_AT = (-9.98, 1.93); PILE_YAW = -5.0
def bedded(P): t = quat('z', math.degrees(math.atan2(road(PILE_AT[0] + .4) - road(PILE_AT[0] - .4), .8))); return A(P) @ qmat(t).T


def slabs():
    th = Thing('slabs', 352)
    for i, (k, c, q) in enumerate(pile()):
        P = outline(k) @ qmat(q).T + c; up = qmat(q)[:, 1]; n = len(P); hidden = k not in ('half', 'rest') and i > 1; kw = dict(part=f's{i}'); th.poly('slab', P, up, same='top ' + k, weight=.4 if k == 'c' else 1.0, **kw)
        if k == 'rest': th.poly('slab', P - up * THICK, -up, weight=.6, **kw)
        for j in range(n):
            a, b = P[j], P[(j + 1) % n]; raw = (k == 'half' and j in (2, 3)) or (k == 'rest' and j == 3); m = norm(np.cross(b - a, up)); th.poly('broken' if raw else 'slab', [a, b, b - up * THICK, a - up * THICK], m, same=f'side {k}{j}', **kw)
            if raw: rough(th, a, b, up, m, i + j)
    for i, (sz, at, yaw) in enumerate(timbers()): th.box('timber', sz, at, quat('y', yaw), skip=((1, -1), (1, 1)), part=f't{i}', same=None, weight=.7)
    return th


def rough(th, a, b, up, m, seed):
    """The torn face of a broken slab, stones standing out of it."""
    from meshlib import grid_mesh
    r = np.random.default_rng(seed); n, k = int(np.linalg.norm(b - a) / .008), 9; u, v = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, k), indexing='ij'); d = r.normal(0, .0045, (n, k)); d = (d + np.roll(d, 1, 0) + np.roll(d, 1, 1)) * .7; d += np.interp(u, np.linspace(0, 1, 9), r.uniform(-.006, .004, 9)); P = a + (b - a) * u[..., None] - up * THICK * v[..., None] + m * d[..., None]; N, T = grid_mesh(P); V = P.reshape(-1, 3); N = N * np.sign((N @ m).sum()); f = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]]); T = np.where((f @ m < 0)[:, None], T[:, ::-1], T); th.add('broken', V, N, T, where='high')


def stacked(g):
    """Every slab gets its own shade, and the dark of the gaps between them."""
    r = np.random.default_rng(4); L = [slab_at(k, c, q) for k, c, q in pile()]; F = []
    for P in L: n = len(P) // 2; F += [P[:n], P[n:]] + [np.stack([P[j], P[(j + 1) % n], P[n + (j + 1) % n], P[n + j]]) for j in range(n)]
    for (w, h, d), at, yaw in timbers(): B = A([(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]) * [w / 2, h / 2, d / 2] @ qmat(quat('y', yaw)).T + at; F += [B[[0, 1, 3, 2]], B[[4, 5, 7, 6]], B[[0, 1, 5, 4]], B[[2, 3, 7, 6]]]
    T = tree(F + [[(-2, 0, -2), (2, 0, -2), (2, 0, 2), (-2, 0, 2)]]); out = []
    for k, c in g.items():
        m = c['P'].mean(0); o = openness(c['P'] + (m - c['P']) * .04 + c['N'] * .002, c['N'], T, 96, .5) if k[0] == 't' or int(k[1:]) > 11 else np.ones(len(c['P'])); t = r.uniform(.80, 1.08) * A([1, r.uniform(.975, 1.0), r.uniform(.93, 1.0)]); out.append({**c, 'P': bedded(c['P']), 'N': bedded(c['N']), 'C': c['C'] * t * np.clip(.35 + .8 * o, 0, 1)[:, None]})
    return {'': join(out)}


def concrete(l, wear=.5):
    c = l.mix((.200, .196, .184), (.335, .330, .310), l.ramp(l.noise(.17, 8, .66, seed=2), .30, .72)); g = l.grey(l.ph('granular_concrete', .7)); l.over(1.0, l.mix(c, (.42, .41, .385), l.mul(l.ramp(g, .30, .62), .45)), .90); l.high = l.m2('ADD', l.mul(l.noise(.004, 6, .75), .0006), l.mul(l.ramp(l.noise(.007, 2, .5, seed=5), .70, .78), -.0012))
    l.over(l.mul(l.edge(.007, .05, .5), l.ramp(l.noise(.022, 8, .74, seed=3), .42, .60), .8), (.44, .43, .405), .95, high=-.0012); l.over(l.mul(l.ramp(l.noise(.10, 8, .72, seed=4), .54, .76), .55), (.105, .098, .082), .85); l.over(l.mul(l.up(), l.ramp(l.noise(.075, 9, .76, seed=8), .60, .66), .7), (.46, .44, .40), .95, high=.0009)
    l.over(l.mul(l.ramp(l.noise(.06, 8, .74, seed=9), .56, .72), l.ramp(l.noise(.35, 4, seed=10), .45, .62), .55), (.075, .083, .045), .95); l.grime(.55, (.062, .054, .042), dist=.03); l.dust(.35, (.34, .31, .265)); l.round = .003


def broken(l): g = l.grey(l.ph('granular_concrete', .30)); l.over(1.0, l.mix((.22, .205, .18), (.46, .44, .40), l.ramp(l.noise(.012, 6, .8, seed=2), .34, .66)), .95); l.over(l.ramp(l.noise(.011, 1, .3, seed=7), .60, .64), (.16, .135, .11), .7, high=.0015); l.high = l.m2('ADD', l.high, l.mul(l.noise(.008, 7, .75), .004)); l.grime(.35, dist=.02); l.round = .001


def timber(l): c = l.mix((.150, .128, .098), (.300, .262, .205), l.ramp(l.grey(l.ph('raw_plank_wall', .9)), .03, .30)); l.over(1.0, c, .88); l.over(l.mul(l.ramp(l.noise(.2, 6, .6), .45, .7), .6), (.20, .195, .18)); l.high = l.mul(l.noise(.010, 6, .6, (.05, 1, 1)), .0010); l.grime(.7, dist=.05, foot=.05); l.round = .003


def slab_solids(put):
    for i, (k, c, q) in enumerate(pile()): put(f'slab{i:02d}', 'concrete', bedded(slab_at(k, c, q)))
    for i, (sz, at, yaw) in enumerate(timbers()): put(f'timber{i}', 'pine', bedded(A([(x, y, z) for x in (-.5, .5) for y in (-.5, .5) for z in (-.5, .5)]) * sz @ qmat(quat('y', yaw)).T + at))


BARRIERS = ((-10.2, 12.9, 8, 'a'), (-12.35, 13.1, -4, 'b'), (-14.5, 12.8, 185, 'c'), (-10.3, -12.9, 174, 'b'), (-12.4, -13.1, 3, 'c'), (-14.6, -12.7, -8, 'a'))


LOOKS = dict(slab=concrete, broken=broken, timber=timber, sack=sack, string=lambda l: (l.over(1.0, (.05, .09, .16), .6), l.grime(.6, dist=.02)), face=face, back=reverse, galv=galv, bolt=lambda l: galv(l, .3), base=black, skina=lambda l: skin(l, 0.0, .30, .35, 11), skinb=lambda l: skin(l, 1.5, .55, .95, 17), pea=lambda l: pe(l, 0.0, .28, .25, 1, LEAN['a']), peb=lambda l: pe(l, 3.0, .62, .8, 6, LEAN['b']), foot=black)
MAKE = dict(barrier=Make(barriers, LOOKS, dict(ground=0.0, pose=apart(3.0, dict(c=('b', (.86, .80, .80)))))),
    cone=Make(cones, LOOKS, dict(ground=0.0, near=.015, pose=apart(1.5, dict(c=('a', (.80, .74, .72)))))), sign=Make(sign, LOOKS, dict(ground=0.0, near=.012)), sandbag=Make(sacks, LOOKS, dict(ground=0.0, near=.022, pose=apart(1.2))), slabs=Make(slabs, LOOKS, dict(ground=0.0, near=.012, pose=stacked)))


def build(R):
    for i, (x, z, yaw, s) in enumerate(BARRIERS): sh = barrier_shapes('b' if s == 'c' else s); at, q = rest(sh, x, z, yaw, .8); loose(R, f'barrier_{i}', 'barrier', 'polymer', 11.5, [0, .47, 0], sh, at, q, part=s)
    lay = tipped()
    for i, (x, z, yaw, s, down) in enumerate(CONES): sh = cone_shapes(); at, q = rest(sh, x, z, yaw, .2, lay if down else None); loose(R, f'cone_{i}', 'cone', 'polymer', 4.0, [0, .108, 0], sh, at, q, part=s)
    sh = sign_shapes(); at, q = rest(sh, -11.9, 12.1, 184, .4); loose(R, 'works_sign', 'sign', 'steel', 13.6, [0, .52, .10], sh, at, q)
    fixed(R, 'slabs', 'slabs', (PILE_AT[0], float(road(PILE_AT[0])), PILE_AT[1]), PILE_YAW, slab_solids)
