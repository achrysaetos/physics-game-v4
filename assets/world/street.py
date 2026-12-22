"""The street in front of the shop: ground, the fronts on both sides, and what stands about. `build()` returns the same kind of data as the shop's layout."""
import math
import numpy as np
from site_plan import *

BRICK = .215


def ground(R):
    A = dict(look='asphalt'); P = dict(look='flags')
    R.box('st_foot', 'concrete', (KX + KERB, -.17, -END), (FX, FOOT, END), **P)
    kerbs = [[(KX, END), (KX, -END)]]
    mid = (KX + FKX) / 2
    # the road falls from its crown to the channels; where the side street joins, it is level
    R.prism('st_road_e', 'concrete', [(mid, -.40), (mid, CROWN), (KX, ROAD), (KX, -.40)], 'z', -END, END, **A)
    R.prism('st_road_w', 'concrete', [(FKX, -.40), (FKX, ROAD), (mid, CROWN), (mid, -.40)], 'z', -END, END, **A)
    n, s = meets(FKX, -SHALF), meets(FKX, SHALF); far = along(SIDE_END, 0)
    slab(R, 'st_side_road', 'concrete', [(FKX, n[1] - 3), (FKX, s[1] + 3), along(3.2, SHALF), along(SIDE_END, SHALF), along(SIDE_END, -SHALF), along(3.2, -SHALF)], -.40, ROAD, **A)
    for nm, w, sgn in (('n', -1, -1), ('s', 1, 1)):
        c = meets(FKX, w * SHALF); arc = fillet(c, (0, sgn), AXIS, 2.6, 9); inner = fillet(meets(FKX - KERB, w * (SHALF + KERB)), (0, sgn), AXIS, 2.45, 9); b = meets(FAR, w * HALF); m = len(inner) // 2
        slab(R, f'st_foot_{nm}0', 'concrete', [b, (FAR, sgn * END), (FKX - KERB, sgn * END), *inner[:m + 1]], -.17, FOOT, **P)
        slab(R, f'st_foot_{nm}1', 'concrete', [b, *inner[m:], along(SIDE_END, w * (SHALF + KERB)), along(SIDE_END, w * HALF)], -.17, FOOT, **P)
        out = [(FKX, sgn * END), *arc, along(SIDE_END, w * SHALF)]; ins = [(FKX - KERB, sgn * END), *inner, along(SIDE_END, w * (SHALF + KERB))]
        for i in range(len(out) - 1): slab(R, f'st_kerb_{nm}{i:02d}', 'concrete', [out[i], out[i + 1], ins[i + 1], ins[i]], -.30, FOOT, look='kerb')
    R.box('st_kerb', 'concrete', (KX, -.30, -END), (KX + KERB, FOOT, END), look='kerb')


def sash(F, id, u, y, sill='stone', look='sash_white', blind=0, dark=True):
    """A box sash window set 110 mm back: frame, two sashes that pass each other, glass, sill, and a dim room behind."""
    (a, b), (c, e) = u, y; f, s, m = .045, .045, (c + e) / 2; P = dict(look=look)
    F.box(id + '_sill', 'concrete', (a - .06, b + .06), (c - .075, c), (-.20, .05), look=sill, thick=.075)
    for n, uu, yy in (('l', (a, a + f), (c, e)), ('r', (b - f, b), (c, e)), ('h', (a + f, b - f), (e - f, e)), ('b', (a + f, b - f), (c, c + .06))): F.box(f'{id}_{n}', 'pine', uu, yy, (-.20, -.10), **P)
    for n, (y0, y1), d in (('t', (m - .02, e - f), -.135), ('b', (c + .06, m + .02), -.17)):
        for k, uu, yy in (('l', (a + f, a + f + s), (y0, y1)), ('r', (b - f - s, b - f), (y0, y1)), ('u', (a + f + s, b - f - s), (y1 - .04, y1)), ('d', (a + f + s, b - f - s), (y0, y0 + .04))): F.box(f'{id}_{n}{k}', 'pine', uu, yy, (d - .035, d), **P)
        F.pane(f'{id}_{n}g', 'glass_annealed', (a + f + s, b - f - s), (y0 + .04, y1 - .04), d - .018, .004, look='house_glass')
    if blind: F.box(id + '_blind', 'cloth', (a + .03, b - .03), (e - (e - c) * blind, e - .02), (-.262, -.258), look='blind', thick=.004)
    if dark: F.box(id + '_room', 'plaster', (a - .1, b + .1), (c - .1, e + .1), (-1.25, -1.2), look='dim', thick=.05)


def upper(F, W, u0, floors, wall, trim='stone', head='flat', seed=1, look='sash_white', mat='brick', thick=.33):
    """Storeys above a shop: rows of windows, a band at each floor, a cornice, a parapet with its coping."""
    rng = np.random.default_rng(seed); a, b = u0, u0 + W
    for k, (y0, y1, n, w, sill, h) in enumerate(floors):
        cs = [a + W * (i + .5) / n for i in range(n)]; hs = [(c - w / 2, c + w / 2) for c in cs]; F.wall(f'up{k}', mat, (a, b), (y0, y1), (hs, (y0 + sill, y0 + sill + h)), thick, wall)
        for i, hh in enumerate(hs):
            sash(F, f'win{k}{i}', hh, (y0 + sill, y0 + sill + h), look=look, sill=trim, blind=rng.choice([0, 0, .25, .45, .9]))
            top = y0 + sill + h
            if head == 'flat': F.box(f'lintel{k}{i}', 'concrete', (hh[0] - .11, hh[1] + .11), (top, top + .21), (-.05, .018), look=trim, thick=.07)
            elif head == 'hood':
                F.box(f'hood{k}{i}', 'concrete', (hh[0] - .16, hh[1] + .16), (top + .13, top + .21), (0, .14), look=trim, thick=.08)
                for j, (p, q) in enumerate(((hh[0] - .13, hh[0]), (hh[1], hh[1] + .13))): F.box(f'arch{k}{i}{j}', 'concrete', (p, q), (y0 + sill, top + .13), (0, .035), look=trim, thick=.035)
                F.box(f'archt{k}{i}', 'concrete', (hh[0], hh[1]), (top, top + .13), (0, .035), look=trim, thick=.035)
        if k: F.box(f'band{k}', 'concrete', (a, b), (y0 - .07, y0 + .07), (0, .045), look=trim, thick=.045)
    y = floors[-1][1]
    F.box('cornice0', 'concrete', (a, b), (y, y + .10), (-thick, .16), look=trim); F.box('cornice1', 'concrete', (a, b), (y + .10, y + .17), (-thick, .26), look=trim)
    F.wall('parapet', mat, (a, b), (y + .17, y + .95), ([], (0, 0)), .22, wall); F.box('coping', 'concrete', (a, b), (y + .95, y + 1.02), (-.27, .05), look=trim)


def frontage(F, W, u0, paint, top=3.45, ends=(.42, .42), project=.13):
    """What every shop front has: a pilaster each side with its console, the fascia between them, and a small cornice."""
    a, b = u0, u0 + W; P = dict(look=paint)
    for n, (p, q) in (('l', (a, a + ends[0])), ('r', (b - ends[1], b))):
        F.box(f'pil_{n}', 'pine', (p + .03, q - .03), (.20, top - .62), (0, project * .7), grain='y', **P); F.box(f'plinth_{n}', 'pine', (p, q), (FOOT, .20), (0, project), **P)
        F.box(f'cap_{n}', 'pine', (p, q), (top - .62, top - .55), (0, project), **P); F.box(f'console_{n}', 'pine', (p + .04, q - .04), (top - .55, top + .02), (0, project + .11), **P)
    F.box('fascia', 'pine', (a + ends[0], b - ends[1]), (top - .53, top - .02), (0, .10), grain='x', look=paint + '_sign'); F.box('fascia_cap', 'pine', (a - .02, b + .02), (top + .02, top + .09), (0, project + .15), grain='x', **P)
    F.box('fascia_lead', 'steel', (a - .02, b + .02), (top + .09, top + .094), (0, project + .16), look='lead', thick=.004)


def shutter(F, id, u, y, d=-.06):
    F.box(id + '_curtain', 'steel', u, (y[0], y[1]), (d - .0009, d), look='shutter', thick=.0009, core='core_steel'); F.box(id + '_rail', 'aluminium', u, (y[0], y[0] + .07), (d - .02, d + .015), look='aluminium', thick=.003)
    for n, e in (('l', u[0]), ('r', u[1])): F.box(f'{id}_guide{n}', 'steel', (e - .035, e + .035), y, (d - .03, d + .03), look='galvanised', thick=.003)
    F.box(id + '_box', 'steel', (u[0] - .04, u[1] + .04), (y[1] - .01, y[1] + .28), (-.16, .16), look='shutter_box', thick=.0012)


def shopfront(F, id, u, y1, door, paint, stall='stall_tiles', riser=.55, bars=2, inner=True, glass='shop_plate'):
    """Window, door and stall riser between two pilasters. `door` is where the 0.95 m doorway starts, or None."""
    a, b = u; f = .06; P = dict(look=paint); cells = [(a, b)] if door is None else [(p, q) for p, q in ((a, door), (door + .95, b)) if q - p > .3]
    for i, (p, q) in enumerate(cells):
        F.box(f'{id}_riser{i}', 'brick', (p, q), (FOOT, riser), (-.24, -.012), look='ext_brick'); F.box(f'{id}_tiles{i}', 'tile', (p, q), (.10, riser), (-.012, 0), look=stall, thick=.012); F.box(f'{id}_skirt{i}', 'concrete', (p, q), (FOOT, .10), (-.012, .012), look='stone', thick=.024)
        F.box(f'{id}_cill{i}', 'pine', (p, q), (riser, riser + .06), (-.20, .06), grain='x', **P); F.box(f'{id}_head{i}', 'pine', (p, q), (y1 - f, y1), (-.12, -.02), grain='x', **P)
        n = max(1, round((q - p) / 1.35)) if bars else 1
        for k in range(n + 1): c = p + (q - p) * k / n; c = min(max(c, p + f / 2), q - f / 2); F.box(f'{id}_mull{i}{k}', 'pine', (c - f / 2, c + f / 2), (riser + .06, y1 - f), (-.12, -.02), grain='y', **P)
        for k in range(n):
            c0, c1 = p + (q - p) * k / n + (f if k == 0 else f / 2), p + (q - p) * (k + 1) / n - (f if k == n - 1 else f / 2)
            F.box(f'{id}_tran{i}{k}', 'pine', (c0, c1), (2.24, 2.30), (-.12, -.02), grain='x', **P)
            F.pane(f'{id}_g{i}{k}', 'glass_annealed', (c0, c1), (riser + .06, 2.24), -.07, .010, look=glass); F.pane(f'{id}_t{i}{k}', 'glass_annealed', (c0, c1), (2.30, y1 - f), -.07, .006, look=glass)
    if door is not None:
        p, q = door, door + .95; s = .09; d0, d1 = -.13, -.085
        F.box(f'{id}_step', 'concrete', (p, q), (FOOT, .02), (-.30, .02), look='stone')
        for n, uu in (('l', (p, p + .05)), ('r', (q - .05, q))): F.box(f'{id}_jamb{n}', 'pine', uu, (.02, y1), (-.14, -.02), grain='y', **P)
        F.box(f'{id}_dtran', 'pine', (p + .05, q - .05), (2.10, 2.17), (-.14, -.02), **P); F.pane(f'{id}_dt', 'glass_annealed', (p + .05, q - .05), (2.17, y1), -.07, .006, look=glass)
        a_, b_ = p + .053, q - .053
        for n, uu, yy in (('l', (a_, a_ + s), (.03, 2.095)), ('r', (b_ - s, b_), (.03, 2.095)), ('t', (a_ + s, b_ - s), (2.095 - s, 2.095)), ('b', (a_ + s, b_ - s), (.03, .28))): F.box(f'{id}_leaf{n}', 'pine', uu, yy, (d0, d1), **P)
        F.pane(f'{id}_dg', 'glass_tempered', (a_ + s, b_ - s), (.28, 2.095 - s), -.108, .006, look=glass)
    if inner:
        F.box(f'{id}_floor', 'pine', (a, b), (-.10, .02), (-3.2, -.24), look='floorboards'); F.box(f'{id}_back', 'plaster', (a, b), (.02, 3.1), (-3.25, -3.2), look='inner_wall', thick=.05); F.box(f'{id}_ceil', 'plaster', (a, b), (3.05, 3.1), (-3.2, 0), look='inner_wall', thick=.05)


HIGH = [(3.45, 6.55, 0, 0, .70, 1.85), (6.55, 9.15, 0, 0, .62, 1.45)]
def floors(n, w=(1.05, 1.0)): return [(y0, y1, n, w[k], s, h) for k, (y0, y1, _, _, s, h) in enumerate(HIGH)]


def terrace(R):
    """Our side. The shop keeps its own ground floor; this adds what stands over it, and its neighbours."""
    F = Face(R, 'own', (FX, SN), (-1, 0), 'west'); w = SS - SN
    frontage(F, w, 0, 'paint_own', ends=(.36, .36)); U = Face(R, 'own', (FX, SN), (-1, 0), 'ceiling')
    upper(U, w, 0, floors(3), 'stock_brick', seed=3)
    F.box('downpipe', 'steel', (w - .16, w - .07), (.05, 3.3), (.13, .22), look='cast_iron', thick=.004)
    N = Face(R, 'north', (FX, SN - 6.6), (-1, 0), 'terrace_n')
    frontage(N, 6.6, 0, 'paint_green'); N.wall('gf', 'brick', (0, 6.6), (FOOT, 3.45), ([(.42, 6.18)], (0, 2.92)), .33, 'red_brick')
    shutter(N, 'sh0', (.50, 4.72), (0, 2.62)); shutter(N, 'sh1', (4.98, 6.10), (0, 2.62)); N.box('post', 'steel', (4.78, 4.92), (0, 2.92), (-.12, -.02), look='galvanised', thick=.004)
    N.box('dark', 'plaster', (.42, 6.18), (0, 2.92), (-.34, -.30), look='dim'); upper(N, 6.6, 0, floors(2, (1.25, 1.15)), 'painted_brick', head='hood', trim='trim_white', seed=8)
    N2 = Face(R, 'north2', (FX, SN - 13.4), (-1, 0), 'terrace_n')
    frontage(N2, 6.8, 0, 'paint_blue'); N2.wall('gf', 'brick', (0, 6.8), (FOOT, 3.45), ([(.42, 6.38)], (0, 2.92)), .33, 'red_brick'); shopfront(N2, 'sf', (.42, 6.38), 2.92, 2.9, 'paint_blue'); upper(N2, 6.8, 0, floors(3), 'red_brick', seed=5)
    S = Face(R, 'south', (FX, PASS[1]), (-1, 0), 'terrace_s')
    frontage(S, 7.0, 0, 'paint_cream'); S.wall('gf', 'brick', (0, 7.0), (FOOT, 3.45), ([(.42, 6.58)], (0, 2.92)), .33, 'stock_brick'); shopfront(S, 'sf', (.42, 6.58), 2.92, 1.7, 'paint_cream', stall='stall_green'); upper(S, 7.0, 0, floors(3), 'stock_brick', seed=11)
    # party and flank walls, and roofs
    for nm, z0, z1, cut, look in (('own', SN, SS, 'ceiling', 'stock_brick'), ('north', SN - 6.6, SN, 'terrace_n', 'painted_brick'), ('north2', SN - 13.4, SN - 6.6, 'terrace_n', 'red_brick'), ('south', PASS[1], PASS[1] + 7.0, 'terrace_s', 'stock_brick')):
        yb = 3.45 if nm == 'own' else FOOT; back = FX + 8.4
        for i, (a, b) in enumerate(((z0, z0 + .22), (z1 - .22, z1))): R.box(f'{nm}_flank{i}', 'brick', (FX + .33, yb, a), (back, 10.0, b), cut=cut, look='stock_brick')
        R.box(f'{nm}_rear', 'brick', (back - .22, yb, z0 + .22), (back, 9.2, z1 - .22), cut=cut, look='stock_brick'); mid = (FX + back) / 2
        for i, (x0, x1) in enumerate(((FX + .33, mid), (back, mid))): R.prism(f'{nm}_roof{i}', 'tile', [(x0, 9.12), (x0, 9.20), (mid, 11.1), (mid, 11.02)], 'z', z0 + .1, z1 - .1, cut=cut, look='slates', thick=.06)
        for i, c in enumerate((z0 + .5, )):
            R.box(f'{nm}_stack', 'brick', (mid - .55, 10.2, c - .3), (mid + .55, 12.3, c + .3), cut=cut, look='red_brick')
            for k in range(4): R.tube(f'{nm}_pot{k}', 'tile', (mid - .4 + k * .27, 12.3, c), (mid - .4 + k * .27, 12.75, c), .10, .02, cut=cut, look='terracotta')


def opposite(R):
    for nm, w, sgn, wall, trim, paint, mat in (('oppn', -1, -1, 'stucco', 'trim_white', 'paint_red', 'plaster'), ('opps', 1, 1, 'dark_red_brick', 'stone', 'paint_black', 'brick')):
        b = meets(FAR, w * HALF); cut = f'opposite_{nm[-1]}'; L = END + 3 - abs(b[1])
        F = Face(R, nm, (FAR, b[1] if sgn < 0 else b[1] + L), (1, 0), cut)
        n = round(L / 2.6); hs = [(3.45, 6.75), (6.75, 9.5)]
        F.wall('gf', 'brick', (0, L), (FOOT, 3.45), ([(.42, L - .42)], (0, 2.92)), .33, wall); frontage(F, L, 0, paint); shopfront(F, 'sf', (.42, L - .42), 2.92, L * .45, paint, stall='stall_oxblood' if sgn > 0 else 'stall_tiles')
        upper(F, L, 0, [(y0, y1, n, 1.1, .75, 1.9 - .3 * k) for k, (y0, y1) in enumerate(hs)], wall, trim=trim, head='hood' if sgn < 0 else 'flat', seed=20 + w, mat='brick')
        # the flank along the side street
        T = SIDE_END; G = Face(R, nm + 'f', along(T, w * HALF) if w < 0 else b, -OVER * w, cut); m = T - (b - SIDE) @ AXIS
        G.wall('gf', 'brick', (0, m), (FOOT, 3.45), ([(m * f - .55, m * f + .55) for f in (.2, .42, .64, .86)], (.95, 2.55)), .33, wall)
        for i, f in enumerate((.2, .42, .64, .86)): sash(G, f'gw{i}', (m * f - .55, m * f + .55), (.95, 2.55), sill=trim, blind=.4)
        upper(G, m, 0, [(y0, y1, 5, 1.05, .75, 1.8 - .3 * k) for k, (y0, y1) in enumerate(hs)], wall, trim=trim, head='hood' if sgn < 0 else 'flat', seed=30 + w)


def steel_box(R, id, look, size, pos, yaw=0, t=.005, mat='steel', **kw): R.obox(id, mat, size, pos, quat('y', yaw), look=look, thick=t, **kw)


def furniture(R):
    """What stands in the street and does not move when leaned on."""
    for i, z in enumerate((-12.6, -4.6, 7.2)):
        R.tube(f'lamp{i}_base', 'steel', (-8.72, FOOT, z), (-8.72, 1.1, z), .07, .005, look='column_paint'); R.tube(f'lamp{i}_pole', 'steel', (-8.72, 1.1, z), (-8.72, 5.6, z), .044, .004, look='column_paint')
        R.tube(f'lamp{i}_arm', 'steel', (-8.72, 5.6, z), (-9.55, 5.85, z), .025, .003, look='column_paint'); R.box(f'lamp{i}_head', 'aluminium', (-10.05, 5.80, z - .13), (-9.45, 5.89, z + .13), look='column_paint', thick=.004)
    for i, z in enumerate((-2.6, -1.0, .6, 2.2, 3.8)): R.tube(f'bollard{i}', 'steel', (-8.62, FOOT, z), (-8.62, .98, z), .06, .006, look='bollard')
    # bus shelter on the far footway
    for i, z in enumerate((-11.4, -9.7, -8.0)): R.box(f'shelter_post{i}', 'aluminium', (-17.75, FOOT, z - .03), (-17.69, 2.45, z + .03), look='shelter', thick=.004); R.box(f'shelter_arm{i}', 'aluminium', (-17.75, 2.45, z - .03), (-16.35, 2.53, z + .03), look='shelter', thick=.004)
    R.box('shelter_roof', 'aluminium', (-17.8, 2.53, -11.5), (-16.3, 2.56, -7.9), look='shelter', thick=.003); R.box('shelter_seat', 'aluminium', (-17.6, .50, -11.0), (-17.32, .54, -8.4), look='shelter', thick=.004)
    for i, (a, b) in enumerate(((-11.36, -9.74), (-9.66, -8.04))): R.pane(f'shelter_glass{i}', 'glass_tempered', (-17.72, 1.32, (a + b) / 2), b - a, 1.9, .008, look='shelter_glass')
    R.pane('shelter_end', 'glass_tempered', (-17.0, 1.32, -11.42), 1.25, 1.9, .008, q=quat('y', 0), look='shelter_glass')


def skip(R, at, yaw):
    """A six-yard builder's skip: 5 mm plate, open on top, sloped ends."""
    q = quat('y', yaw); M = qmat(q); L0, L1, W, H, t = 2.55, 3.35, 1.7, 1.22, .005; o = np.array(at, float)
    def put(id, size, c, r=None, **kw): R.obox(f'skip_{id}', 'steel', size, o + M @ np.array(c), qmul(q, r) if r is not None else q, look='skip_paint', thick=t, **kw)
    put('floor', (L0, t, W), (0, .10, 0)); an = math.degrees(math.atan2((L1 - L0) / 2, H - .1)); sl = math.hypot((L1 - L0) / 2, H - .1)
    for s in (-1, 1):
        put(f'end{s}', (t, sl, W), (s * (L0 + L1) / 4, (H + .1) / 2, 0), quat('z', -s * an)); put(f'rim{s}', (.08, .08, W + .1), (s * L1 / 2, H, 0)); put(f'rimside{s}', (L1, .08, .08), (0, H, s * W / 2)); put(f'runner{s}', (L0 - .2, .10, .12), (0, .05, s * .55))
        pts = [(-L0 / 2, .1), (L0 / 2, .1), (L1 / 2, H), (-L1 / 2, H)]; P = [o + M @ np.array([x, y, s * W / 2 + z]) for x, y in pts for z in (-t / 2, t / 2)]; R.hull(f'skip_side{s}', 'steel', P, look='skip_paint', thick=t)
        for k in (-.8, 0, .8): put(f'rib{s}{k}', (.07, H - .2, .05), (k, H / 2 + .05, s * (W / 2 + .025)))
        for k in (-1, 1): R.tube(f'skip_lug{s}{k}', 'steel', (o + M @ np.array([k * .75, .95, s * (W / 2 + .05)])).tolist(), (o + M @ np.array([k * .75, .95, s * (W / 2 + .17)])).tolist(), .035, .03, look='skip_paint')


def barrier(R, id, x, z, yaw):
    """Plastic pedestrian barrier, 2 x 1 m, on two feet."""
    q = quat('y', yaw); s = []
    for y, h in ((.90, .20), (.28, .16)): s.append(bx((1.96, h, .035), (0, y, 0)))
    for sx in (-1, -.33, .33, 1): s.append(bx((.05, .86, .035), (sx * .955, .53, 0)))
    for sx in (-1, 1): s.append(bx((.10, .06, .52), (sx * .80, .03, 0)))
    R.prop(id, 'barrier', 'polymer', 11.5, [0, .48, 0], s, (x, ROAD + .0005, z), q)


def loose(R):
    skip(R, (-10.55, ROAD, -1.9), 90)
    for i, (x, z, y) in enumerate(((-10.2, 12.9, 8), (-12.35, 13.1, -4), (-14.5, 12.8, 5), (-10.3, -12.9, -6), (-12.4, -13.1, 3), (-14.6, -12.7, -8))): barrier(R, f'barrier_{i}', x, z, y)
    for i, (x, z) in enumerate(((-9.6, 1.0), (-11.8, 1.3), (-11.9, -4.4), (-9.7, -4.7))): R.prop(f'cone_{i}', 'cone', 'polymer', 4.3, [0, .16, 0], [bx((.42, .04, .42), (0, .02, 0)), cy(.11, .35, (0, .215, 0)), cy(.05, .34, (0, .57, 0))], (x, ROAD + .01, z), quat('y', 20 * i))


def build():
    R = Room(); ground(R); terrace(R); opposite(R); furniture(R); loose(R); return R
