"""Single source of truth for the shop: every fixed part, pane and loose prop.

Contract axes (metres, Y up). `build()` returns plain data. The art build, the
collision file, the checks and the bakes all read it, so they cannot disagree.
Run this file to write spec/room.json.
"""
import functools, json, math, os, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))

L, H, W = 12.0, 3.2, 7.5
XW, XE, ZN, ZS = -6.0, 6.0, -3.75, 3.75
PL, BR = 0.018, 0.215          # plaster, one-brick wall
TOP = 3.4295                   # top of the deck above the joists
WX0 = XW - 0.33                # outer face of the storefront masonry
COURSE = 0.075                 # brick course with its joint
SHEET = 0.0125

SUN_AZ, SUN_EL = 9.0, 10.5     # degrees: heading north of +X, height above horizon
SUN_LUX, SUN_K = 52000, 4300


def sun_dir():
    a, e = math.radians(SUN_AZ), math.radians(SUN_EL)
    return np.array([math.cos(e) * math.cos(a), -math.sin(e), -math.cos(e) * math.sin(a)])


LONG = {'x': (1, 0, 0), 'y': (0, 1, 0), 'z': (0, 0, 1)}


def quat(axis, deg):
    ax = np.array(LONG[axis] if isinstance(axis, str) else axis, float); ax /= np.linalg.norm(ax)
    h = math.radians(deg) / 2
    return np.array([*(ax * math.sin(h)), math.cos(h)])


def qmul(a, b):
    ax, ay, az, aw = a; bx, by, bz, bw = b
    return np.array([aw*bx+ax*bw+ay*bz-az*by, aw*by-ax*bz+ay*bw+az*bx,
                     aw*bz+ax*by-ay*bx+az*bw, aw*bw-ax*bx-ay*by-az*bz])


def qmat(q):
    x, y, z, w = q
    return np.array([[1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
                     [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
                     [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)]])


def align_y(d):
    """Rotation taking +Y onto the direction d."""
    d = np.asarray(d, float); d = d / np.linalg.norm(d)
    c = np.cross([0, 1, 0], d); s = np.linalg.norm(c)
    if s < 1e-9:
        return np.array([0, 0, 0, 1.0]) if d[1] > 0 else np.array([1.0, 0, 0, 0])
    return quat(c, math.degrees(math.atan2(s, d[1])))


Q0 = np.array([0, 0, 0, 1.0])
CORE = {'concrete': 'core_concrete', 'brick': 'core_brick', 'plaster': 'core_plaster', 'drywall': 'core_gypsum',
        'pine': 'core_endgrain', 'plywood': 'core_plywood', 'steel': 'core_steel', 'aluminium': 'core_aluminium',
        'tile': 'core_tile', 'mineral_wool': 'core_mineral_wool', 'polymer': 'core_polymer', 'rubber': 'core_polymer', 'brass': 'core_steel'}


# Unique textures are laid on these planes: origin of the top-left pixel, direction of u, direction of v (down the image), size in metres.
PLANES = {
    'floor': ((WX0, 0, ZN - PL - BR), (1, 0, 0), (0, 0, 1), 12.563, 7.966),
    'plaster_n': ((XW, 3.2125, ZN), (1, 0, 0), (0, -1, 0), 12.0, 3.2125),
    'brick_n': ((-5.2, 3.2125, ZN), (1, 0, 0), (0, -1, 0), 8.5, 3.2125),
    'render': ((.40, 2.30, ZN), (1, 0, 0), (0, -1, 0), 2.70, 2.30),
    'plaster_s': ((XE, 3.2125, ZS), (-1, 0, 0), (0, -1, 0), 12.0, 3.2125),
    'plaster_e': ((XE, 3.2125, ZN), (0, 0, 1), (0, -1, 0), 7.5, 3.2125),
    'plaster_w': ((XW, 3.2125, ZS), (0, 0, -1), (0, -1, 0), 7.5, 3.2125),
    'drywall_w': ((1.54, 3.2125, 1.0), (0, 0, 1), (0, -1, 0), 2.75, 3.2125),
    'drywall_e': ((1.66, 3.2125, ZS), (0, 0, -1), (0, -1, 0), 2.75, 3.2125),
    'fire_door': ((6.004, 3.105, -3.47), (0, 0, 1), (0, -1, 0), 1.04, 2.085),
    'glass_w': ((-6.1225, 2.95, ZS), (0, 0, -1), (0, -1, 0), 7.5, 2.95),
    'glass_p': ((-3.0, 2.45, 1.70), (0, 0, 1), (0, -1, 0), 2.06, 2.45),
}


class Room:
    def __init__(self):
        self.solids, self.panes, self.props = [], [], []

    def box(self, id, mat, lo, hi, cut=None, look=None, thick=None, grain=None, **extra):
        lo, hi = np.minimum(lo, hi).astype(float), np.maximum(lo, hi).astype(float)
        s = dict(id=id, mat=mat, shape='box', size=hi - lo, pos=(lo + hi) / 2, quat=Q0, points=[], cut=cut,
                 look=look or mat, core=extra.pop('core', CORE[mat]))
        if thick: s['thick'] = thick
        if grain: s['grain'] = LONG[grain]
        elif mat == 'pine': s['grain'] = [float(i == int(np.argmax(hi - lo))) for i in range(3)]
        s.update(extra); self.solids.append(s); return s

    def obox(self, id, mat, size, pos, q, cut=None, look=None, thick=None, grain=None, **extra):
        s = dict(id=id, mat=mat, shape='box', size=np.array(size, float), pos=np.array(pos, float), quat=q,
                 points=[], cut=cut, look=look or mat, core=extra.pop('core', CORE[mat]))
        if thick: s['thick'] = thick
        if grain is not None: s['grain'] = grain
        s.update(extra); self.solids.append(s); return s

    def hull(self, id, mat, pts, cut=None, look=None, thick=None, grain=None, **extra):
        pts = np.array(pts, float); c = pts.mean(0)
        s = dict(id=id, mat=mat, shape='hull', size=[], pos=c, quat=Q0, points=pts - c, cut=cut,
                 look=look or mat, core=extra.pop('core', CORE[mat]))
        if thick: s['thick'] = thick
        if grain is not None: s['grain'] = grain
        s.update(extra); self.solids.append(s); return s

    def prism(self, id, mat, poly, axis, a, b, **kw):
        """Extrude a convex 2D polygon along an axis. poly holds the other two coordinates in x,y,z order."""
        i = 'xyz'.index(axis); o = [k for k in range(3) if k != i]; pts = []
        for t in (a, b):
            for p in poly:
                v = [0, 0, 0]; v[i] = t; v[o[0]], v[o[1]] = p; pts.append(v)
        return self.hull(id, mat, pts, **kw)

    def tube(self, id, mat, p0, p1, r, wall, n=10, **kw):
        p0, p1 = np.array(p0, float), np.array(p1, float); R = qmat(align_y(p1 - p0)); pts = []
        for p in (p0, p1):
            for k in range(n):
                t = 2 * math.pi * (k + .5) / n
                pts.append(p + R @ np.array([r * math.cos(t), 0, r * math.sin(t)]))
        return self.hull(id, mat, pts, tube=[p0.tolist(), p1.tolist(), r], hollow=wall, **kw)

    def pane(self, id, mat, pos, w, h, t, q=None, **extra):
        self.panes.append(dict(id=id, mat=mat, pos=np.array(pos, float), quat=quat('y', 90) if q is None else q,
                               size=[w, h, t], **extra))

    def prop(self, id, mesh, mat, mass, com, shapes, pos, q=Q0, **extra):
        self.props.append(dict(id=id, mesh=mesh, mat=mat, mass=mass, com=com, shapes=shapes,
                               pos=np.array(pos, float), quat=q, **extra))


def clip(poly, ax, sg, lim):
    """What is left of a convex outline where sg * coordinate >= sg * lim."""
    out = []
    for a, b in zip(poly, poly[1:] + poly[:1]):
        da, db = sg * (a[ax] - lim), sg * (b[ax] - lim)
        if da >= 0: out.append(a)
        if (da < 0) != (db < 0): out.append(a + (b - a) * da / (da - db))
    return out


def lie(down, com, high, pos, yaw):
    """Pose of a thing at rest on y = pos[1]: `down` is its side that faces the floor, `high` how high its middle `com` then is."""
    r = align_y(-np.array(down, float)); r = np.array([*-r[:3], r[3]]); at = np.array(pos, float); at[1] += high - (qmat(r) @ np.array(com, float))[1]
    return at, qmul(quat('y', yaw), r)


def bx(size, pos, q=None):
    d = {'box': [s / 2 for s in size], 'pos': list(pos)}
    if q is not None: d['quat'] = list(q)
    return d


def cy(r, h, pos, q=None):
    d = {'cyl': [r, h / 2], 'pos': list(pos)}
    if q is not None: d['quat'] = list(q)
    return d


# ---------------------------------------------------------------- walls

@functools.lru_cache(None)
def _wave(seed):
    r = np.random.default_rng(seed); return [(1.7 * k + r.uniform(0, 1.3), r.uniform(0, 6.28), k ** -0.8) for k in range(1, 7)]


def _wob(t, seed): return sum(np.sin(t * f + p) * a for f, p, a in _wave(seed)) / 2.2


def north_plaster(x, y):
    """Signed margin (metres, positive = old plaster still on the wall) on the north wall. Takes arrays."""
    top = 2.62 + 0.20 * _wob(x * 1.35, 3) + 0.05 * _wob(x * 6, 4) - 0.35 * np.exp(-((x + 2.6) / 0.55) ** 2)
    left = -4.62 + 0.20 * _wob(y * 1.9, 5) + 0.045 * _wob(y * 8, 6) + 0.25 * (y / 3.2)
    right = 3.06 + 0.05 * _wob(y * 7, 7)
    m = np.maximum(np.maximum(y - top, left - x), x - right)
    for cx, cyy, rx, ry, s in ((-2.05, 1.46, .34, .23, 11), (-3.62, 0.62, .26, .36, 12), (-0.55, 0.34, .30, .22, 13),
                               (-3.35, 1.98, .15, .12, 14), (0.18, 1.72, .13, .20, 15)):
        dx, dy = (x - cx) / rx, (y - cyy) / ry; a = np.arctan2(dy, dx)
        m = np.maximum(m, (1 + 0.30 * _wob(a * 1.0 + s, s) - np.hypot(dx, dy)) * min(rx, ry))
    return m


RENDER = (0.45, 3.02, 0.0, 2.25)      # new cement render that backs the tiling: x0, x1, y0, y1


def tile_rows():
    """The tiling: (row, x0, x1) of each metro tile, bottom up, the far edge left stepped."""
    pitch, row_h, x0 = 0.200, 0.100, 0.50
    ends = [2.40, 2.40, 2.40, 2.40, 2.40, 2.30, 2.40, 2.30, 2.40, 2.30, 2.20, 2.30, 2.20, 2.10, 2.00, 1.90, 1.60, 1.30, 0.90]
    out = []
    for r, end in enumerate(ends):
        x = x0 - (pitch / 2 if r % 2 else 0)
        while x < end - 1e-6:
            a, b = max(x, x0), min(x + pitch, end) if r < 5 else x + pitch
            if b <= end + 0.051 and b - a > 0.03: out.append((r, a, b))
            x += pitch
    return out, row_h


def walls(R):
    zn0, zs1 = ZN - PL - BR, ZS + PL + BR
    xe1 = XE + PL + BR
    R.box('floor_slab', 'concrete', (WX0, -0.15, zn0), (xe1, 0, zs1), look='floor')

    # north
    R.box('north_brick', 'brick', (WX0, 0, zn0), (xe1, TOP, ZN - PL), cut='north', look='brick_old')
    rows = int(round(H / COURSE)) + 1; xs = np.arange(XW + 0.0125, XE, 0.025); runs = {}
    for r in range(rows):
        y0, y1 = r * COURSE, min((r + 1) * COURSE, 3.2125)
        if y1 - y0 < 0.005: continue
        ym = (y0 + y1) / 2; on = []
        for x in xs:
            rend = RENDER[0] < x < RENDER[1] and ym < RENDER[3]
            on.append(north_plaster(x, ym) > 0 and not rend)
        a = None
        for i, o in enumerate(on + [False]):
            if o and a is None: a = i
            if not o and a is not None:
                k = (round(XW + a * .025, 4), round(XW + i * .025, 4))
                if k in runs and abs(runs[k][-1][1] - y0) < 1e-6: runs[k][-1][1] = y1
                else: runs.setdefault(k, []).append([y0, y1])
                a = None
    n = 0
    for (a, b), ys in sorted(runs.items()):
        for y0, y1 in ys:
            R.box(f'north_plaster_{n:03d}', 'plaster', (a, y0, ZN - PL), (b, y1, ZN), cut='north', look='plaster_old',
                  thick=PL, part='north_plaster'); n += 1
    x0, x1, y0, y1 = RENDER
    R.box('north_render', 'plaster', (x0, y0, ZN - PL), (x1, y1, ZN), cut='north', look='render', thick=PL)
    tiles, rh = tile_rows(); g = 0.001
    for i, (r, a, b) in enumerate(tiles):
        y = 0.006 + r * rh
        R.box(f'tile_{i:03d}', 'tile', (a + g, y + g, ZN + .004), (b - g, y + rh - g, ZN + .012), cut='north', look='tile',
              thick=.008)
    byrow = {}
    for r, a, b in tiles: byrow[r] = max(byrow.get(r, 0), b)
    for r, e in byrow.items():
        y = 0.006 + r * rh
        R.box(f'adhesive_{r:02d}', 'plaster', (0.5, y, ZN), (e, y + rh, ZN + .004), cut='north', look='adhesive', thick=.004)
        R.box(f'adhesive_ribs_{r:02d}', 'plaster', (e, y, ZN), (min(e + .32 + .05 * _wob(r * .9, 21), 2.76), y + rh, ZN + .003),
              cut='north', look='adhesive', thick=.003, part='ribs')
    R.box('tile_trim', 'aluminium', (0.488, 0.006, ZN), (0.4995, 1.906, ZN + .0125), cut='north', look='aluminium', thick=.0015)

    # south: chases for new wiring are cut through the plaster
    R.box('south_brick', 'brick', (WX0, 0, ZS + PL), (xe1, TOP, zs1), cut='south', look='brick_old')
    ch = [(-3.92, .043, .40), (3.18, .043, .33)]
    x = XW; k = 0
    for cx, w, yb in ch:
        R.box(f'south_plaster_{k}', 'plaster', (x, 0, ZS), (cx - w / 2, 3.2125, ZS + PL), cut='south', look='plaster_painted', thick=PL); k += 1
        R.box(f'south_plaster_{k}', 'plaster', (cx - w / 2, 0, ZS), (cx + w / 2, yb, ZS + PL), cut='south', look='plaster_painted', thick=PL); k += 1
        x = cx + w / 2
    R.box(f'south_plaster_{k}', 'plaster', (x, 0, ZS), (XE, 3.2125, ZS + PL), cut='south', look='plaster_painted', thick=PL)

    # east, with the fire door opening at landing level
    dz0, dz1, dy0, dy1 = -3.47, -2.43, 1.02, 3.105
    for nm, mat, xa, xb, look, th in (('brick', 'brick', XE + PL, xe1, 'brick_old', None),
                                      ('plaster', 'plaster', XE, XE + PL, 'plaster_new', PL)):
        top = TOP if mat == 'brick' else 3.2125
        z0, z1 = ZN - (PL if mat == 'brick' else 0), ZS + (PL if mat == 'brick' else 0)
        for i, (lo, hi) in enumerate((((xa, 0, z0), (xb, dy0, dz1)), ((xa, dy0, z0), (xb, top, dz0)),
                                      ((xa, dy1, dz0), (xb, top, dz1)), ((xa, 0, dz1), (xb, top, z1)))):
            R.box(f'east_{nm}_{i}', mat, lo, hi, cut='east', look=look, thick=th)

    # storefront masonry: north corner pier, two slim piers by the door, south corner pier, stall risers, lintel
    xi = XW - PL
    openings = [(-3.35, -1.15), (-0.85, 0.15), (0.45, 3.35)]
    edges = [ZN - PL, -3.35, -1.15, -0.85, 0.15, 0.45, 3.35, ZS + PL]
    for i in range(0, 8, 2):
        a, b = edges[i], edges[i + 1]
        R.box(f'west_pier_{i//2}', 'brick', (WX0, 0, a), (xi, 2.95, b), cut='west', look='brick_front')
        R.box(f'west_pier_plaster_{i//2}', 'plaster', (xi, 0, max(a, ZN)), (XW, 2.95, min(b, ZS)), cut='west', look='plaster_painted', thick=PL)
    R.box('west_lintel', 'concrete', (WX0, 2.95, ZN - PL), (xi, 3.20, ZS + PL), cut='west', look='concrete_cast')
    R.box('west_parapet', 'brick', (WX0, 3.20, ZN - PL), (xi, TOP, ZS + PL), cut='west', look='brick_front')
    R.box('west_head_plaster', 'plaster', (xi, 2.95, ZN), (XW, 3.2125, ZS), cut='west', look='plaster_painted', thick=PL)
    for nm, (a, b) in (('n', openings[0]), ('s', openings[2])):
        R.box(f'west_stall_{nm}', 'brick', (WX0, 0, a), (xi, .45, b), cut='west', look='brick_front')
        R.box(f'west_stall_plaster_{nm}', 'plaster', (xi, 0, a), (XW, .45, b), cut='west', look='plaster_painted', thick=PL)
        R.box(f'west_board_{nm}', 'pine', (-6.17, .45, a), (-5.955, .475, b), cut='west', look='pine_painted')
        R.box(f'west_sill_{nm}', 'concrete', (WX0 - .04, .45, a), (-6.17, .49, b), cut='west', look='concrete_cast')
    window(R, 's', .45, 3.35, .475, 2.95, 1.90, 2.345)
    window(R, 'n', -3.35, -1.15, .475, 2.95, -2.25, 2.345)
    shop_door(R)

    # skirting: the old run survives in the front bay, a new run is started by the back
    R.box('skirting_old', 'pine', (-5.98, 0, ZS - .018), (-3.03, .145, ZS), cut='south', look='pine_painted')
    R.box('skirting_new_e', 'pine', (XE - .018, .004, 2.02), (XE, .124, ZS), cut='east', look='pine_primed')
    R.box('skirting_new_s', 'pine', (4.05, .004, ZS - .018), (XE - .018, .124, ZS), cut='south', look='pine_primed')
    for nm, p, cut in (('e1', (XE, .45, -.62), 'east'), ('e2', (XE, 1.18, 2.55), 'east'), ('s1', (-5.1, .33, ZS), 'south')):
        s = np.array((.010, .086, .146) if cut == 'east' else (.146, .086, .010))
        c = np.array(p) - (np.array((.005, 0, 0)) if cut == 'east' else np.array((0, 0, .005)))
        R.box(f'socket_{nm}', 'polymer', c - s / 2, c + s / 2, cut=cut, look='socket')


def window(R, nm, z0, z1, y0, y1, zm, yt):
    x0, x1 = -6.170, -6.075; xg = -6.1225; f = .062; m = .050
    bar = lambda n, a, b, c, d: R.box(f'west_frame_{nm}_{n}', 'pine', (x0, c, a), (x1, d, b), cut='west', look='frame_painted')
    bar('sill', z0, z1, y0, y0 + f); bar('head', z0, z1, y1 - f, y1)
    bar('jamb0', z0, z0 + f, y0 + f, y1 - f); bar('jamb1', z1 - f, z1, y0 + f, y1 - f)
    bar('mull0', zm - m / 2, zm + m / 2, y0 + f, yt - m / 2); bar('mull1', zm - m / 2, zm + m / 2, yt + m / 2, y1 - f)
    bar('transom', z0 + f, z1 - f, yt - m / 2, yt + m / 2)
    cells = [(z0 + f, zm - m / 2), (zm + m / 2, z1 - f)]
    for i, (a, b) in enumerate(cells):
        for j, (c, d) in enumerate(((y0 + f, yt - m / 2), (yt + m / 2, y1 - f))):
            R.pane(f'pane_{nm}{i}{"lt"[j]}', 'glass_annealed', (xg, (c + d) / 2, (a + b) / 2), b - a, d - c, .006, cut='west',
                   look='shop_glass')


def shop_door(R):
    x0, x1 = -6.170, -6.075; z0, z1 = -.85, .15; f = .05
    P = dict(cut='west', look='frame_painted')
    R.box('west_door_step', 'concrete', (WX0, 0, z0), (-6.018, .02, z1), cut='west', look='concrete_cast')
    R.box('west_door_jamb0', 'pine', (x0, .02, z0), (x1, 2.95, z0 + f), **P)
    R.box('west_door_jamb1', 'pine', (x0, .02, z1 - f), (x1, 2.95, z1), **P)
    R.box('west_door_transom', 'pine', (x0, 2.07, z0 + f), (x1, 2.13, z1 - f), **P)
    R.box('west_door_head', 'pine', (x0, 2.888, z0 + f), (x1, 2.95, z1 - f), **P)
    R.pane('pane_door_t', 'glass_annealed', (-6.1225, 2.509, (z0 + z1) / 2), z1 - z0 - 2 * f, .758, .006, cut='west', look='shop_glass')
    a, b, c, d = z0 + f + .003, z1 - f - .003, .028, 2.066; s = .125; dx0, dx1 = -6.125, -6.081
    P = dict(cut='west', look='door_painted')
    R.box('west_leaf_stile0', 'pine', (dx0, c, a), (dx1, d, a + s), **P)
    R.box('west_leaf_stile1', 'pine', (dx0, c, b - s), (dx1, d, b), **P)
    R.box('west_leaf_top', 'pine', (dx0, d - s, a + s), (dx1, d, b - s), **P)
    R.box('west_leaf_mid', 'pine', (dx0, .74, a + s), (dx1, .86, b - s), **P)
    R.box('west_leaf_bottom', 'pine', (dx0, c, a + s), (dx1, .25, b - s), **P)
    R.box('west_leaf_panel', 'pine', (-6.112, .25, a + s), (-6.094, .74, b - s), grain='y', **P)
    R.box('west_leaf_handle', 'brass', (-6.081, .99, b - .070), (-6.030, 1.21, b - .030), cut='west', look='brass_worn')
    R.pane('pane_door', 'glass_tempered', (-6.103, (.86 + d - s) / 2, (a + b) / 2), b - a - 2 * s, d - s - .86, .006, cut='west', look='shop_glass')


# ---------------------------------------------------------------- structure

def structure(R):
    c, h, ch = (-1.2, -0.9), .2, .018
    oct_ = [(c[0] + sx * (h - (ch if k else 0)), c[1] + sz * (h - (0 if k else ch)))
            for sx, sz, order in ((1, 1, (0, 1)), (-1, 1, (1, 0)), (-1, -1, (0, 1)), (1, -1, (1, 0))) for k in order]
    R.prism('column', 'concrete', oct_, 'y', 0, H, look='column')

    C = dict(cut='ceiling')
    zb = -0.9; yf0, tf, d = 3.2, .0078, .2032; w = .0667; tw = .0028
    R.box('beam_flange_lo', 'steel', (XW, yf0, zb - w), (XE, yf0 + tf, zb + w), look='beam', thick=tf, **C)
    R.box('beam_flange_hi', 'steel', (XW, yf0 + d - tf, zb - w), (XE, yf0 + d, zb + w), look='beam', thick=tf, **C)
    R.box('beam_web', 'steel', (XW, yf0 + tf, zb - tw), (XE, yf0 + d - tf, zb + tw), look='beam', thick=2 * tw, **C)
    jb, jt = 3.2125, 3.4075; led = .045
    R.box('ledger_n', 'pine', (XW, jb, ZN - PL), (XE, jt, ZN - PL + led), look='pine_joist', **C)
    R.box('ledger_s', 'pine', (XW, jb, ZS + PL - led), (XE, jt, ZS + PL), look='pine_joist', **C)
    zn, zs = ZN - PL + led, ZS + PL - led
    for i in range(31):
        x = np.clip(-6 + i * .4, -5.9775, 5.9775)
        a, b = x - .0225, x + .0225
        R.box(f'joist_n{i:02d}', 'pine', (a, jb, zn), (b, jt, zb - w - .003), look='pine_joist', **C)
        R.box(f'joist_n{i:02d}_end', 'pine', (a, jb, zb - w - .003), (b, 3.392, zb - tw - .004), look='pine_joist', grain='z', **C)
        R.box(f'joist_s{i:02d}', 'pine', (a, jb, zb + w + .003), (b, jt, zs), look='pine_joist', **C)
        R.box(f'joist_s{i:02d}_end', 'pine', (a, jb, zb + tw + .004), (b, 3.392, zb + w + .003), look='pine_joist', grain='z', **C)
    # boards over the joists, running along the room, staggered butt joints
    bw = .143; z = ZN - PL; k = 0; rng = np.random.default_rng(5)
    while z < ZS + PL - 1e-6:
        z1 = min(z + bw, ZS + PL); x = XW; cutp = -6 + .4 * rng.integers(4, 10)
        while x < XE - 1e-6:
            xn = min(cutp, XE)
            R.box(f'deck_{k:03d}', 'pine', (x, jt, z + .0008), (xn - .001, TOP, z1 - .0008), look='deck_boards', grain='x', **C); k += 1
            x = xn; cutp += .4 * rng.integers(7, 12)
        z = z1
    R.box('ceiling_subfloor', 'plywood', (WX0, TOP, ZN - PL - BR), (XE + PL + BR, TOP + .018, ZS + PL + BR), look='plywood', thick=.018, **C)
    # plasterboard lining started over the back north corner: sheets 1.2 x 2.4 across the joists
    for i, (x0, x1, z0, z1) in enumerate(((1.6, 4.0, -3.748, -2.548), (4.0, 5.998, -3.748, -2.548), (2.4, 4.8, -2.545, -1.345), (4.8, 5.998, -2.545, -1.345))):
        R.box(f'ceiling_sheet_{i}', 'drywall', (x0 + .0015, H, z0), (x1 - .0015, H + SHEET, z1), look='drywall_ceiling', thick=SHEET, **C)


def partition(R):
    x, t, C = 1.6, .0475, dict(cut='partition')
    a, b = x - t, x + t; s = .045; y0, y1 = s, 3.1675
    yo, zo0, zo1 = 2.082, 2.468, 3.432      # rough opening
    R.box('part_sole_n', 'pine', (a, 0, 1.0), (b, s, zo0), look='pine_stud', **C)
    R.box('part_sole_s', 'pine', (a, 0, zo1), (b, s, ZS), look='pine_stud', **C)
    R.box('part_head', 'pine', (a, y1, 1.0), (b, 3.2125, ZS), look='pine_stud', **C)
    studs = {'a': 1.0225, 'b': 1.4225, 'c': 1.8225, 'd': 2.2225, 'k0': 2.4005, 'k1': 3.4995, 'w': 3.7275}
    for k, z in studs.items():
        R.box(f'part_stud_{k}', 'pine', (a, y0, z - s / 2), (b, y1, z + s / 2), look='pine_stud', **C)
    R.box('part_jack_0', 'pine', (a, y0, 2.423), (b, yo, zo0), look='pine_stud', **C)
    R.box('part_jack_1', 'pine', (a, y0, zo1), (b, yo, 3.477), look='pine_stud', **C)
    R.box('part_header_0', 'pine', (a, yo, 2.423), (a + s, yo + .145, 3.477), look='pine_stud', **C)
    R.box('part_header_1', 'pine', (b - s, yo, 2.423), (b, yo + .145, 3.477), look='pine_stud', **C)
    for i, z in enumerate((2.6225, 3.0225)):
        R.box(f'part_cripple_{i}', 'pine', (a, yo + .145, z - s / 2), (b, y1, z + s / 2), look='pine_stud', **C)
    zs = [1.0225, 1.4225, 1.8225, 2.2225, 2.4005]
    for i in range(4):
        for j, y in enumerate((1.20, 2.39)):
            yy = y + (.05 if i % 2 else 0) - (.02 if j else 0)
            R.box(f'part_nog_{i}{j}', 'pine', (a, yy - s / 2, zs[i] + s / 2), (b, yy + s / 2, zs[i + 1] - s / 2), look='pine_stud', **C)
    w0, w1, e0, e1 = a - SHEET, a, b, b + SHEET
    zj = 2.4660
    sh = lambda n, xa, xb, za, zb, ya, yb, look: R.box(f'part_sheet_{n}', 'drywall', (xa, ya, za), (xb, yb, zb), look=look, thick=SHEET, **C)
    sh('w0', w0, w1, 1.4225, zj, .010, 2.410, 'drywall_skimmed'); sh('w1', w0, w1, 1.4225, zj, 2.413, H, 'drywall_skimmed')
    sh('w2', w0, w1, zj + .003, 3.431, yo, H, 'drywall_skimmed')
    sh('w3', w0, w1, 3.434, 3.748, .010, 2.410, 'drywall_skimmed'); sh('w4', w0, w1, 3.434, 3.748, 2.413, H, 'drywall_skimmed')
    sh('e0', e0, e1, 1.8225, zj, .010, 2.410, 'drywall_raw'); sh('e1', e0, e1, 1.8225, zj, 2.413, H, 'drywall_raw')
    sh('e3', e0, e1, 3.434, 3.748, .010, 2.410, 'drywall_raw')
    # the door lining is in, its architraves are not
    P = dict(cut='partition', look='pine_clear')
    R.box('part_lining_0', 'pine', (w0, 0, zo0), (e1, 2.05, 2.50), **P)
    R.box('part_lining_1', 'pine', (w0, 0, 3.40), (e1, 2.05, zo1), **P)
    R.box('part_lining_h', 'pine', (w0, 2.05, zo0), (e1, yo, zo1), **P)
    for n, z0, z1, ya, yb in (('0', 1.447, 1.798, .047, 1.172), ('1', 1.847, 2.198, .047, 1.172), ('2', 1.847, 2.198, 1.229, 2.342)):
        R.box(f'part_wool_{n}', 'mineral_wool', (a + .002, ya, z0), (b - .002, yb, z1), look='mineral_wool', **C)
    # flush metal back box screwed to the open noggin
    bz, by, bw, bd, tk = 1.23, 1.255, .075, .047, .0012
    yb0 = 1.2225
    for n, lo, hi in (('back', (a + bd - tk, yb0, bz - bw / 2), (a + bd, yb0 + bw, bz + bw / 2)),
                      ('lo', (a, yb0, bz - bw / 2), (a + bd - tk, yb0 + tk, bz + bw / 2)),
                      ('hi', (a, yb0 + bw - tk, bz - bw / 2), (a + bd - tk, yb0 + bw, bz + bw / 2)),
                      ('s0', (a, yb0 + tk, bz - bw / 2), (a + bd - tk, yb0 + bw - tk, bz - bw / 2 + tk)),
                      ('s1', (a, yb0 + tk, bz + bw / 2 - tk), (a + bd - tk, yb0 + bw - tk, bz + bw / 2))):
        R.box(f'part_backbox_{n}', 'steel', lo, hi, look='galvanised', thick=tk, **C)


def glass_partition(R):
    x, z0, z1 = -3.0, 1.73, 3.73
    R.pane('partition_glass', 'glass_tempered', (x, .015 + 1.2, (z0 + z1) / 2), 2.0, 2.4, .010, look='clear_glass', held=[True, False, True, False])
    g, t, h = .0085, .003, .040
    A = dict(look='aluminium', thick=t)
    R.box('glass_channel_f_base', 'aluminium', (x - g - t, 0, z0 - .01), (x + g + t, t, ZS), **A)
    R.box('glass_channel_f_l', 'aluminium', (x - g - t, t, z0 - .01), (x - g, h, ZS), **A)
    R.box('glass_channel_f_r', 'aluminium', (x + g, t, z0 - .01), (x + g + t, h, ZS), **A)
    R.box('glass_channel_w_base', 'aluminium', (x - g - t, h, ZS - t), (x + g + t, 2.43, ZS), **A)
    R.box('glass_channel_w_l', 'aluminium', (x - g - t, h, ZS - h), (x - g, 2.43, ZS - t), **A)
    R.box('glass_channel_w_r', 'aluminium', (x + g, h, ZS - h), (x + g + t, 2.43, ZS - t), **A)


def landing(R):
    x0, x1, z0, z1, top = 3.8, 6.0, -3.75, -2.15, 1.02
    rise, going = .17, .25; sx = x0 - 5 * going
    zi, zo = z0 + .004, -2.65
    # boundary of the closed stringer, 50 mm above the nosing line
    f = lambda x: rise + (x - (sx - .02)) * rise / going + .05
    dep = .24 / math.cos(math.atan(rise / going))
    lo0 = sx - .05
    poly = [(lo0, 0), (lo0, f(lo0)), (x0, f(x0)), (x0, f(x0) - dep), (lo0 + (dep - f(lo0)) * going / rise, 0)]
    slope = [going, rise, 0]; slope = (np.array(slope) / np.linalg.norm(slope)).tolist()
    R.prism('stair_stringer_0', 'pine', poly, 'z', zi, zi + .045, look='pine_stair', grain=slope)
    R.prism('stair_stringer_1', 'pine', poly, 'z', zo - .045, zo, look='pine_stair', grain=slope)
    a, b = zi + .045, zo - .045
    for k in range(1, 7):
        xr = sx + (k - 1) * going
        ya = (k - 1) * rise; yb = k * rise - (.032 if k < 6 else .022)
        R.box(f'stair_riser_{k}', 'plywood', (xr, ya, a), (xr + .012, yb, b), look='plywood', thick=.012, grain='z')
        if k < 6:
            xb = xr + going
            R.box(f'stair_tread_{k}', 'pine', (xr - .020, k * rise - .032, a), (xb, k * rise, b), look='pine_tread', grain='z')
    fy1 = top - .022; fy0 = fy1 - .145; s = .045
    P = dict(look='pine_stud')
    xb = x0 + .012
    R.box('landing_rim_w', 'pine', (xb, fy0, z0 + s), (xb + s, fy1, z1 - s), grain='z', **P)
    R.box('landing_rim_e', 'pine', (x1 - s, fy0, z0 + s), (x1, fy1, z1 - s), grain='z', **P)
    R.box('landing_rim_n', 'pine', (xb, fy0, z0), (x1, fy1, z0 + s), grain='x', **P)
    R.box('landing_rim_s', 'pine', (xb, fy0, z1 - s), (x1, fy1, z1), grain='x', **P)
    for i, x in enumerate(np.arange(xb + .4, x1 - .25, .4)):
        R.box(f'landing_joist_{i}', 'pine', (x - s / 2, fy0, z0 + s), (x + s / 2, fy1, z1 - s), grain='z', **P)
    pw = .095
    for i, x in enumerate((xb, (xb + x1 - pw) / 2, x1 - pw)):
        for j, z in enumerate((z0, z1 - pw)):
            R.box(f'landing_post_{i}{j}', 'pine', (x, 0, z), (x + pw, fy0, z + pw), grain='y', look='pine_post')
    R.box('landing_nosing', 'plywood', (x0 - .02, fy1, a), (x0 - .0005, top, b), look='plywood_deck', thick=.022, grain='z')
    R.box('landing_deck_0', 'plywood', (x0, fy1, z0 + .003), (4.99, top, z1 + .012), look='plywood_deck', thick=.022, grain='x')
    R.box('landing_deck_1', 'plywood', (4.993, fy1, z0 + .003), (x1 - .002, top, z1 + .012), look='plywood_deck', thick=.022, grain='x')
    # diagonal brace on the open side, cut to fit between the corner post, the rim and the middle post
    px0, px1 = xb + pw, (xb + x1 - pw) / 2; d = np.array([.91, fy0 - .13]); d = d / np.linalg.norm(d); c = np.array([px0, .16]); n = np.array([-d[1], d[0]])
    band = [c + d * k + n * w for k, w in ((-1, -.0475), (2, -.0475), (2, .0475), (-1, .0475))]
    for ax, sg, lim in ((0, 1, px0), (0, -1, px1), (1, -1, fy0)): band = clip(band, ax, sg, lim)
    R.prism('landing_brace', 'pine', band, 'z', z1 - s, z1, look='pine_stud', grain=[*d, 0])

    rr, wl = .0212, .0026; zr = z1 - .045; xr = x0 + .045; zs = zo + .035
    T = dict(look='railing')
    posts = {'a': (2.50, zs, 0, 1.03), 'b': (xr, zs + .012, top, top + 1.0), 'c': (xr, zr, top, top + 1.0), 'd': (4.90, zr, top, top + 1.0),
             'e': (5.95, zr, top, top + 1.0)}
    for k, (x, z, y0_, y1_) in posts.items():
        R.tube(f'rail_post_{k}', 'steel', (x, y0_ + .006, z), (x, y1_ - rr, z), rr, wl, **T)
        R.box(f'rail_plate_{k}', 'steel', (x - .045, y0_, z - .035), (x + .045, y0_ + .006, z + .035), look='railing', thick=.006)
    yt = top + 1.0 - rr
    B, Cc, E = np.array([xr, yt, zs + .012]), np.array([xr, yt, zr]), np.array([5.95, yt, zr])
    R.tube('rail_top_w', 'steel', B, Cc, rr, wl, **T); R.tube('rail_top_s', 'steel', Cc, E, rr, wl, **T)
    for n, dy in (('mid', .46), ('low', .84)):
        o = np.array([0, dy, 0])
        R.tube(f'rail_{n}_w', 'steel', B - o, Cc - o, .0134, .0023, **T); R.tube(f'rail_{n}_s', 'steel', Cc - o, E - o, .0134, .0023, **T)
    A0, B0 = np.array([2.50, 1.03 - rr, zs]), np.array([xr, 1.93, zs + .012])
    R.tube('rail_top_stair', 'steel', A0, B0, rr, wl, **T)
    R.tube('rail_mid_stair', 'steel', A0 - [0, .44, 0], B0 - [0, .44, 0], .0134, .0023, **T)

    # fire door: folded steel frame, two skins, mineral core
    dz0, dz1, y0, y1 = -3.47, -2.43, top, 3.105; f = .052; E_ = dict(cut='east')
    fx0, fx1 = 5.985, 6.115
    R.box('fire_frame_0', 'steel', (fx0, y0, dz0), (fx1, y1, dz0 + f), look='door_frame_steel', **E_)
    R.box('fire_frame_1', 'steel', (fx0, y0, dz1 - f), (fx1, y1, dz1), look='door_frame_steel', **E_)
    R.box('fire_frame_h', 'steel', (fx0, y1 - f, dz0 + f), (fx1, y1, dz1 - f), look='door_frame_steel', **E_)
    R.box('fire_threshold', 'steel', (6.0, y0, dz0 + f), (6.12, y0 + .008, dz1 - f), look='galvanised', **E_)
    a, b, c, d = dz0 + f + .003, dz1 - f - .003, y0 + .012, y1 - f - .003; sk = .0012; lx0, lx1 = 6.004, 6.052
    R.box('fire_skin_in', 'steel', (lx0, c, a), (lx0 + sk, d, b), look='fire_door', thick=sk, **E_)
    R.box('fire_core', 'mineral_wool', (lx0 + sk, c + sk, a + sk), (lx1 - sk, d - sk, b - sk), look='mineral_wool', **E_)
    R.box('fire_skin_out', 'steel', (lx1 - sk, c, a), (lx1, d, b), look='fire_door', thick=sk, **E_)
    R.box('fire_pushbar', 'steel', (5.925, 2.02, a + .1005), (5.968, 2.075, b - .1005), look='chrome_worn', part='pushbar', **E_)
    R.box('fire_pushbar_m0', 'steel', (5.925, 1.99, a + .05), (lx0, 2.105, a + .10), look='pushbar_housing', **E_)
    R.box('fire_pushbar_m1', 'steel', (5.925, 1.99, b - .10), (lx0, 2.105, b - .05), look='pushbar_housing', **E_)
    R.box('fire_closer', 'aluminium', (5.955, 2.965, a + .07), (lx0, 3.025, a + .30), look='closer', part='closer', **E_)


def exterior(R):
    R.box('pavement', 'concrete', (-9.0, -.17, -12), (WX0, -.02, 12), look='pavement')
    R.box('kerb', 'concrete', (-9.15, -.30, -12), (-9.0, -.02, 12), look='kerb')
    R.box('road', 'concrete', (-20, -.30, -12), (-9.15, -.15, 12), look='asphalt')


# ---------------------------------------------------------------- loose things

SCANNED = json.load(open(os.path.join(HERE, 'scan_shapes.json')))['shapes']


# The one scan of a full sack, settled in three ways: how high it still is, how wide its foot, where the neck leans (m), how far it is twisted (degrees).
SACKS = {'rubble_bag': (1, 1, 0, 0, 0), 'rubble_bag_low': (.70, 1.17, .085, .030, 38), 'rubble_bag_lean': (.88, 1.06, -.120, .055, -52)}


def slump(P, low, wide, dx, dz, turn, h=.53):
    """Moves points of the scanned sack the way its filling does when it settles: down, outward at the foot, the empty neck to one side."""
    P = np.asarray(P, float); t = np.clip(P[..., 1] / h, 0, 1.2); a = np.radians(turn) * t; c, s = np.cos(a), np.sin(a); w = 1 + (wide - 1) * np.cos(t * 1.9)
    return np.stack([(P[..., 0] * c + P[..., 2] * s) * w + dx * t ** 2, P[..., 1] * low, (P[..., 2] * c - P[..., 0] * s) * w + dz * t ** 2], -1)


def sack_shapes(kind):
    out = []
    for b in SCANNED['rubble_bag']:
        k = SACKS[kind]; y = b['pos'][1]; mid, x, z, top = slump([b['pos'], [b['box'][0], y, 0], [0, y, b['box'][2]], [0, y + b['box'][1], 0]], *k[:4], 0) if any(k[2:]) else (None,) * 4
        out.append(b if mid is None else {'box': [round(float(v), 4) for v in (x[0] - k[2] * min(y / .53, 1.2) ** 2, b['box'][1] * k[0], z[2] - k[3] * min(y / .53, 1.2) ** 2)], 'pos': [round(float(v), 4) for v in mid]})
    return out


def props(R):
    rng = np.random.default_rng(11)
    Y = lambda d: quat('y', d)

    # workbench: 95 mm legs, 45 mm top of three boards, shelf
    T = .9
    sh = [bx((1.8, .045, .70), (0, T - .0225, 0)), bx((1.62, .018, .56), (0, .24, 0))]
    for sx in (-1, 1):
        for sz in (-1, 1): sh.append(bx((.07, T - .045, .07), (sx * .80, (T - .045) / 2, sz * .28)))
        sh.append(bx((.045, .095, .49), (sx * .80, T - .045 - .0475, 0)))
    for sz in (-1, 1): sh.append(bx((1.53, .095, .045), (0, T - .045 - .0475, sz * .2925)))
    R.prop('bench', 'bench', 'pine', 52.0, [0, .62, 0], sh, (5.0, 0, 1.5))
    bench_items(R, rng, 5.0, T, 1.5)

    # sawhorses with a sheet of ply, square to the room but not quite
    for i, x in enumerate((-1.32, .22)):
        h = .762; s = [bx((.045, .095, 1.02), (0, h - .0475, 0))]
        for sx in (-1, 1):
            for sz in (-1, 1):
                q = qmul(quat('z', sx * 17), quat('x', -sz * 8))
                top = np.array([sx * .034, h - .02, sz * .40]); d = qmat(q) @ np.array([0, -1, 0]); ln = (top[1] - .0085) / -d[1]
                s.append(bx((.022, ln, .070), top + d * ln / 2, q))
        s.append(bx((.36, .070, .018), (0, .26, .485))); s.append(bx((.36, .070, .018), (0, .26, -.485)))
        R.prop(f'sawhorse_{i}', 'sawhorse', 'pine', 6.4, [0, .47, 0], s, (x, 0, 2.36), Y(3.0 if i else -2.0))
    R.prop('ply_sheet', 'ply_sheet', 'plywood', 31.6, [0, 0, 0], [bx((2.44, .018, 1.22), (0, 0, 0))], (-.55, .762 + .009 + .0003, 2.36), Y(-1.4))
    py = .762 + .018 + .0004
    blade = [[x, y, z] for x, z in ((-.0422, .1337), (.0507, .1221), (-.0127, .5401), (-.0138, .5462), (-.0450, .5450), (-.0501, .5305)) for y in (.0197, .0214)]
    R.prop('handsaw', 'handsaw', 'steel', .62, [0, .014, .12], SCANNED['handsaw'][:2] + [{'hull': blade}], *lie((.0433, -.998, .0433), (.0066, .0205, .2298), .0136, (.02, py, 2.22), 78))      # on its handle and its toe
    R.prop('gloves', 'gloves', 'cloth', .11, [0, .03, .02], SCANNED['gloves'], (.42, py, 2.55), Y(-35))
    R.prop('clipboard', 'clipboard', 'pine', .32, [0, .006, 0], SCANNED['clipboard'], (-1.05, py, 2.24), Y(24))
    R.prop('offcut_ply', 'offcut_ply', 'plywood', .85, [0, .009, 0], [bx((.42, .018, .19), (0, .009, 0))], (-1.35, py, 2.62), Y(17))
    R.prop('thermos', 'thermos', 'steel', .95, [.008, .14, 0], SCANNED['thermos'], (-1.55, py, 2.05), Y(40))

    # drywall sheets, flat on battens and two leaning on the south wall
    for i, x in enumerate((2.75, 3.6, 4.45)):
        R.prop(f'batten_{i}', 'batten', 'pine', 1.25, [0, .0225, 0], [bx((.045, .045, 1.15), (0, .0225, 0))], (x, 0, 3.02))
    y = .045
    for i in range(7):
        R.prop(f'board_{i}', 'board_flat', 'drywall', 25.2, [0, SHEET / 2, 0], [bx((2.4, SHEET, 1.2), (0, SHEET / 2, 0))],
               (3.60 + rng.uniform(-.012, .012), y + .0002 * (i + 1) + i * SHEET, 3.02 + rng.uniform(-.008, .008)), Y(rng.uniform(-.35, .35)))
    th = 6.5; c_, s_ = math.cos(math.radians(th)), math.sin(math.radians(th))
    for i in range(2):
        off = i * (SHEET + .0008) / c_
        # foot on the floor, top edge against the plaster
        zf = ZS - .001 - off - 2.4 * s_
        R.prop(f'board_lean_{i}', 'board_upright', 'drywall', 25.2, [0, 1.2, -SHEET / 2], [bx((1.2, 2.4, SHEET), (0, 1.2, -SHEET / 2))],
               (-2.05 + i * .11, .0003, zf), quat('x', th))
    # studs waiting on the floor along the front of the south wall
    for i, (z, y_, dx, yaw) in enumerate(((3.63, 0, 0, .1), (3.52, 0, .06, -.15), (3.41, 0, -.05, .1), (3.58, .0453, .08, -.2), (3.455, .0453, -.03, .4))):
        R.prop(f'stud_{i}', 'stud_long', 'pine', 5.2, [0, .0225, 0], [bx((2.4, .045, .095), (0, .0225, 0))], (-4.55 + dx, y_ + .0003, z), Y(yaw))

    # tiling corner
    R.prop('stepladder', 'stepladder', 'pine', 9.2, [0, .62, 0], ladder_shapes(), (-.35, .0008, -2.95), Y(6))
    R.prop('adhesive_bucket', 'bucket_adhesive', 'polymer', 11.5, [0, .13, 0], [cy(.135, .30, (0, .150, 0))], (1.78, 0, -2.92), Y(20))
    R.prop('mix_bucket', 'bucket_mix', 'polymer', 2.6, [0, .11, 0], [cy(.150, .285, (0, .1425, 0))], (.62, 0, -2.86), Y(-50))
    for i, (x, z, y_, yaw) in enumerate(((1.18, -3.36, 0, 4), (1.19, -3.35, .1125, -5), (1.62, -3.40, 0, 91))):
        R.prop(f'tile_box_{i}', 'tile_box', 'cardboard', 16.5, [0, .055, 0], [bx((.215, .110, .21), (0, .055, 0))], (x, y_ + .0003, z), Y(yaw))
    for i, (x, z, yaw, m) in enumerate(((1.45, -3.02, 31, 'tile_loose'), (1.52, -2.90, -14, 'tile_half'), (1.36, -2.78, 65, 'tile_shard'), (1.20, -2.9, 12, 'tile_shard2'))):
        sz = {'tile_loose': (.198, .008, .098), 'tile_half': (.105, .008, .098), 'tile_shard': (.07, .008, .06), 'tile_shard2': (.055, .008, .05)}[m]
        R.prop(m, m, 'tile', round(sz[0] * sz[1] * sz[2] * 2300, 4), [0, .004, 0], [bx(sz, (0, .004, 0))], (x, .0002, z), Y(yaw))
    R.prop('notched_trowel', 'notched_trowel', 'steel', .42, [0, .02, 0], [bx((.28, .0012, .13), (0, .0006, 0)), bx((.13, .032, .032), (0, .055, 0))], (2.05, .0002, -2.72), Y(-28))

    # rubble from the hacked-off wall: mostly plaster, lying as it fell and kicked towards the wall since
    made = 0
    while made < 34:
        i = made; brick = i % 7 == 3
        s = float(np.clip(rng.lognormal(math.log(.040), .60), .018, .15)); s = float(np.clip(s, .030, .055)) if brick else s; t = s * .75 if brick else min(PL, s * .6)
        x = rng.uniform(-4.3, .25); z = -3.72 + s * .8 + abs(rng.normal(0, .23)); a0 = rng.uniform(0, 6.28); n = rng.integers(6, 9); wide = rng.uniform(.5, .95); yaw = rng.uniform(0, 6.28)
        pts = []
        for k in range(n):
            an = a0 + 6.283 * (k + rng.uniform(-.3, .3)) / n; r_ = s * rng.uniform(.62, 1.0) / 1.2; u, v = r_ * math.cos(an), r_ * wide * math.sin(an); u, v = u * math.cos(yaw) - v * math.sin(yaw), u * math.sin(yaw) + v * math.cos(yaw)
            for yy in (0, t): pts.append([u * (1 - .12 * (yy > 0)), yy, v * (1 - .12 * (yy > 0))])
        if min(math.hypot(x + 4.05, z + 3.28), math.hypot(x + 3.45, z + 3.36), math.hypot(x + 2.62, z + 3.45)) < .36: continue
        if any(math.hypot(x - c['pos'][0], z - c['pos'][2]) < (s + c['dims'][0]) * .85 for c in R.props if c['id'].startswith('chunk')): continue
        if -.95 < x < .2: continue
        made += 1
        R.prop(f'chunk_{i:02d}', f'chunk_{i:02d}', 'brick' if brick else 'plaster', round((1900 if brick else 1300) * 2.4 * wide * (s / 1.2 * .82) ** 2 * t, 5), [0, t / 2, 0], [{'hull': pts}],
               (x, .0002, min(z, -2.45)), Q0, look='chunk', dims=[s, t])
    for i, (kind, x, z, yaw) in enumerate((('rubble_bag', -4.05, -3.28, 25), ('rubble_bag_lean', -3.462, -3.362, 190))):
        R.prop(f'rubble_bag_{i}', kind, 'plaster', 24.0, [0, .20 * SACKS[kind][0], 0], sack_shapes(kind), (x, .0003, z), Y(yaw))
    for i, (x, z, y_, yaw) in enumerate(((5.15, -2.95, 0, 4), (5.18, -2.93, .1672, -7), (4.55, -3.05, 0, 96))):
        R.prop(f'cement_bag_{i}', 'cement_bag', 'plaster', 25.0, [0, .078, 0], SCANNED['cement_bag'], (x, y_ + .0006, z), Y(yaw))
    h = math.radians(19)      # stood on its head, the end of the handle against the bricks
    R.prop('sledgehammer', 'sledgehammer', 'steel', 5.4, [0, .85, 0], SCANNED['sledgehammer'], (-2.62, 1.0056 * math.cos(h) + .0452 * math.sin(h) + .0003, -3.765 + .0211 * math.cos(h)), quat('x', 180 - 19))
    R.prop('broom', 'broom', 'pine', 1.1, [0, .32, 0], SCANNED['broom'], (.62, .0120, 3.4325), quat('x', 12))

    # draped shop counter in the front corner
    R.prop('draped_counter', 'draped_counter', 'cloth', 62.0, [0, .46, 0], [bx((1.34, .93, .60), (0, .465, 0))], (-5.05, 0, -2.95), Y(3))
    # back area
    R.prop('work_lamp', 'work_lamp', 'steel', 3.9, [0, .75, 0], lamp_shapes(), (3.05, 0, 1.42), Y(-150))
    R.prop('cable_reel', 'cable_reel', 'polymer', 5.4, [0, .15, 0], [cy(.135, .19, (0, .150, 0), quat('x', 90)), bx((.30, .02, .20), (0, .01, 0)), bx((.03, .03, .13), (0, .3055, 0)), bx((.018, .15, .018), (0, .22, .087)), bx((.018, .15, .018), (0, .22, -.087))], (.92, .0003, 1.42), Y(28))
    R.prop('toolbox', 'toolbox', 'steel', 7.5, [0, .10, 0], SCANNED['toolbox'], (4.72, .2495, 1.50), Y(8))
    R.prop('radio', 'radio', 'polymer', 3.8, [0, .13, 0], SCANNED['radio'], (5.36, .2495, 1.46), Y(-6))
    R.prop('extinguisher', 'extinguisher', 'steel', 6.8, [0, .25, 0], SCANNED['extinguisher'], (5.55, 1.0203, -2.42), Y(-90))
    R.prop('stool', 'stool', 'steel', 5.6, [0, .30, 0],
           [cy(.160, .030, (0, .443, 0))] + [bx((.018, .438, .018), (.178 * math.cos(a), .219, .178 * math.sin(a)), align_y((-.08 * math.cos(a), .43, -.08 * math.sin(a)))) for a in np.radians((20, 100, 200, 280))],
           (3.62, .0015, 2.05), Y(12))
    claw = [[.2591, .0404, .0926], [.2591, .0, .0922], [.2017, .0305, -.0218], [.2017, .0105, -.0218], [.2181, .0305, -.0240], [.2181, .0105, -.0240], [.1988, .0205, -.0303], [.2193, .0205, -.0329], [.2534, .0255, -.0025], [.2534, .0155, -.0025]]
    R.prop('crowbar', 'crowbar', 'steel', 1.9, [0, .012, .01], SCANNED['crowbar'][:2] + [{'hull': claw}], *lie((.012, -.995, -.095), (-.0279, .0205, 0), .0153, (-1.75, .0002, -2.62), 64))
    R.prop('compound_bucket', 'bucket_compound', 'polymer', 14.0, [0, .12, 0], [cy(.135, .25, (0, .125, 0))], (1.05, 0, 2.12), Y(80))
    R.prop('dustpan', 'dustpan', 'steel', .55, [0, .03, .03], SCANNED['dustpan'], (-3.12, .0003, -2.45), Y(200))
    # three more sacks of what came off the wall: two in front of the first, one by the door to go out
    for i, (kind, x, z, yaw) in enumerate((('rubble_bag_low', -3.96, -2.72, 118), ('rubble_bag', -3.46, -2.86, 285), ('rubble_bag_lean', -5.62, -1.62, 60))): R.prop(f'rubble_bag_{i + 2}', kind, 'plaster', 24.0, [0, .20 * SACKS[kind][0], 0], sack_shapes(kind), (x, .0003, z), Y(yaw))


def ladder_shapes():
    """Open wooden stepladder, 1.33 m, steps toward -X in its own frame. Measured on the scan."""
    s = []
    for sz in (-1, 1):
        for p, q, w in (((-.43, .012, .225), (-.030, 1.29, .205), .075), ((.455, .012, .225), (.030, 1.19, .205), .035)):
            a, b = np.array(p) * (1, 1, sz), np.array(q) * (1, 1, sz); s.append(bx((w, np.linalg.norm(b - a), .022), (a + b) / 2, align_y(b - a)))
    for k in range(1, 5):
        y = k * .235; x = -.43 + .40 * y / 1.29; s.append(bx((.11, .020, .42), (x, y, 0)))
    s.append(bx((.17, .022, .48), (.02, 1.322, 0)))
    return s


def lamp_shapes():
    s = [cy(.014, 1.10, (0, .87, 0)), bx((.25, .19, .16), (0, 1.565, .02))]
    for k in np.radians((-17, 101, 223)):
        p, q = np.array([0, .60, 0]), np.array([.41 * math.cos(k), .0085, .41 * math.sin(k)]); s.append(cy(.0095, float(np.linalg.norm(p - q)), (p + q) / 2, align_y(p - q)))
    return s


SCREW = dict(tip=.00214, head=.0040, len=.050, drag=.0003)     # a line laid along head and thread is this far from the axis at the two ends; threads drag as they roll


def bench_items(R, rng, bxx, T, bzz):
    Y = lambda d: quat('y', d); e = .0003
    # open box of screws, 60 mm from the lane-side edge
    bw, bd, bh, t = .150, .105, .075, .0022
    fl = lambda s, p, q: bx(s, p, q)
    sh = [bx((bw, t, bd), (0, t / 2, 0)), bx((bw, bh, t), (0, bh / 2, bd / 2 - t / 2)), bx((bw, bh, t), (0, bh / 2, -bd / 2 + t / 2)),
          bx((t, bh, bd - 2 * t), (bw / 2 - t / 2, bh / 2, 0)), bx((t, bh, bd - 2 * t), (-bw / 2 + t / 2, bh / 2, 0))]
    for sx, an in ((1, -118), (-1, 104)):
        q = quat('z', an); d = qmat(q) @ np.array([0, 1, 0]); sh.append(bx((t, .050, bd - .004), np.array([sx * (bw / 2 - t / 2), bh, 0]) + d * .0255, q))
    for sz, an in ((1, 112), (-1, -126)):
        q = quat('x', an); d = qmat(q) @ np.array([0, 1, 0]); sh.append(bx((bw - .004, .050, t), np.array([0, bh, sz * (bd / 2 - t / 2)]) + d * .0255, q))
    bp = np.array([4.76, T + e, 1.215]); bq = Y(7)
    R.prop('screw_box', 'screw_box', 'cardboard', .042, [0, .035, 0], sh, bp, bq, carton=True)
    M = qmat(bq); m = .0042; r, ln = (SCREW['tip'] + SCREW['head']) / 2, SCREW['len']
    scr = lambda p, q: R.prop(f'screw_{len([1 for p_ in R.props if p_["mesh"] == "screw"]):02d}', 'screw', 'steel', m, [0, .004, 0], [{'cyl': [r, ln / 2], 'tip': SCREW['tip'], 'drag': SCREW['drag']}], p, q)
    poses = os.path.join(HERE, 'screws.json')
    if os.path.exists(poses):
        for p, q in json.load(open(poses)): scr(np.array(p), np.array(q))
    else:
        n = 0; layer = 0
        while n < 46:
            for k in range(23):
                lx = -bw / 2 + .012 + r + (k % 11) * .0118; lz = (-.0252 if k < 11 else .0252)
                if k == 22 or n >= 46: break
                p = np.array([lx, t + r + .0006 + layer * (2 * r + .0008), lz])
                scr(bp + M @ p, qmul(bq, quat('x', 90 if (k + layer) % 2 else -90))); n += 1
            layer += 1
        for x, z, a in ((4.62, 1.25, 20), (4.66, 1.29, 75), (4.585, 1.21, -35), (4.89, 1.27, 10), (4.92, 1.22, 48), (4.87, 1.33, -60), (4.64, 1.33, 5),
                        (4.95, 1.29, 88), (4.55, 1.30, 52), (4.98, 1.20, -20), (4.70, 1.35, 30), (4.80, 1.36, -10), (4.52, 1.22, 80), (4.93, 1.36, 15)):
            scr(np.array([x, T + r + e, z]), qmul(Y(a), quat('z', 90)))
    R.prop('drill', 'drill', 'polymer', 1.55, [-.01, .10, 0], SCANNED['drill'], (5.23, T + e, 1.40), Y(-28))
    R.prop('claw_hammer', 'claw_hammer', 'steel', .68, [.105, .012, 0], [bx((.26, .022, .030), (-.03, .011, 0)), bx((.032, .024, .128), (.128, .012, .0))], (4.40, T + e, 1.37), Y(68))
    R.prop('f_clamp', 'f_clamp', 'steel', 1.05, [.05, .016, 0], [bx((.36, .008, .020), (0, .016, 0)), bx((.022, .022, .105), (.172, .016, .050)), bx((.026, .026, .100), (.06, .016, .050)), cy(.0138, .102, (-.027, .016, .090), quat('z', 90)), cy(.0055, .15, (.075, .016, .090), quat('z', 90))],
           (5.40, T + e, 1.73), Y(176))
    R.prop('paint_tin', 'paint_tin', 'steel', 3.6, [0, .085, 0], [cy(.079, .172, (0, .086, 0))], (5.76, T + e, 1.36), Y(35))
    R.prop('small_tin', 'small_tin', 'steel', .78, [0, .06, 0], SCANNED['small_tin'], (5.58, T + e, 1.31), Y(-20))
    R.prop('rusty_can', 'rusty_can', 'steel', .24, [0, .06, 0], SCANNED['rusty_can'], (5.79, T + e, 1.60), Y(110))
    R.prop('pliers', 'pliers', 'steel', .24, [0, .009, -.01], SCANNED['pliers'], (5.42, T + e, 1.52), Y(40))
    R.prop('spray_can', 'spray_can', 'steel', .31, [0, .10, 0], SCANNED['spray_can'], (5.60, T + e, 1.70), Y(15))
    R.prop('tape_measure', 'tape_measure', 'polymer', .34, [0, .034, 0], SCANNED['tape_measure'], (5.07, T + e, 1.335), Y(24))
    R.prop('masking_tape', 'masking_tape', 'cloth', .11, [0, .0125, 0], [cy(.052, .025, (0, .0125, 0))], (4.22, T + e, 1.71), Q0)
    R.prop('spirit_level', 'spirit_level', 'aluminium', .52, [0, .025, 0], [bx((.60, .050, .022), (0, .025, 0))], (4.74, T + e, 1.775), Y(-2.5))
    R.prop('pencil', 'pencil', 'pine', .005, [0, .0036, 0], [cy(.0036, .172, (0, .0036, 0), quat('z', 90))], (4.93, T + e, 1.50), Y(-24))
    R.prop('coffee_cup', 'coffee_cup', 'tile', .42, [0, .042, 0], [cy(.041, .095, (0, .0475, 0)), bx((.030, .062, .010), (.055, .049, 0))], (4.205, T + e, 1.27), Y(-35))
    for i, (x, z, yaw, s) in enumerate(((4.42, 1.63, 12, (.21, .045, .095)), (5.06, 1.66, -38, (.12, .045, .070)), (4.62, 1.60, 80, (.09, .022, .045)), (5.10, 1.565, 5, (.055, .045, .045)))):
        R.prop(f'offcut_{i}', f'offcut_{i}', 'pine', round(s[0] * s[1] * s[2] * 510, 4), [0, s[1] / 2, 0], [bx(s, (0, s[1] / 2, 0))], (x, T + e, z), Y(yaw), dims=list(s))
    R.prop('screwdriver', 'screwdriver', 'steel', .11, [-.02, .013, 0], SCANNED['screwdriver'], (4.87, T + e, 1.62), Y(166))


def spawns():
    f = -math.pi / 2
    return {'shooter': {'pos': [-4.6, 0, 0.1], 'yaw': round(math.pi / 2, 6)},
            'people': [{'pos': [4.8, 0, 0.1], 'yaw': round(f, 6)}, {'pos': [2.25, 0, 2.05], 'yaw': round(f, 6)},
                       {'pos': [4.75, 1.02, -2.85], 'yaw': round(f, 6)}, {'pos': [1.45, 0, -2.2], 'yaw': round(f + .5, 6)},
                       {'pos': [2.9, 0, -0.4], 'yaw': round(f, 6)}]}


def build():
    R = Room()
    walls(R); structure(R); partition(R); glass_partition(R); landing(R); exterior(R); props(R)
    return R


def _r(v):
    if isinstance(v, np.ndarray): v = v.tolist()
    if isinstance(v, (list, tuple)): return [_r(x) for x in v]
    if isinstance(v, dict): return {k: _r(x) for k, x in v.items()}
    if isinstance(v, (float, np.floating)): return round(float(v), 6) + 0.0
    if isinstance(v, np.integer): return int(v)
    return v


def spec(R):
    keep_s = ('id', 'mat', 'shape', 'size', 'pos', 'quat', 'points', 'thick', 'cut', 'grain', 'hollow', 'look', 'core')
    keep_n = ('id', 'mat', 'pos', 'quat', 'size', 'held', 'cut')
    keep_p = ('id', 'mesh', 'mat', 'mass', 'com', 'shapes', 'pos', 'quat', 'carton')
    pick = lambda d, ks: {k: _r(d[k]) for k in ks if k in d}
    return {'size': [L, H, W], 'sun': {'dir': _r(sun_dir()), 'lux': SUN_LUX, 'kelvin': SUN_K},
            'solids': [pick(s, keep_s) for s in R.solids], 'panes': [pick(s, keep_n) for s in R.panes],
            'props': [pick(s, keep_p) for s in R.props], 'spawns': spawns()}


def dump(j):
    rows = lambda k: ',\n'.join('  ' + json.dumps(x, separators=(',', ':')) for x in j[k])
    head = ',\n'.join(f' "{k}": {json.dumps(j[k])}' for k in ('size', 'sun', 'spawns'))
    return '{\n' + head + ',\n' + ',\n'.join(f' "{k}": [\n{rows(k)}\n ]' for k in ('solids', 'panes', 'props')) + '\n}\n'


if __name__ == '__main__':
    R = build(); j = spec(R); p = os.path.join(REPO, 'spec', 'room.json')
    open(p, 'w').write(dump(j)); json.load(open(p))
    print(p, os.path.getsize(p) // 1024, 'KB', len(j['solids']), 'solids', len(j['panes']), 'panes', len(j['props']), 'props')
