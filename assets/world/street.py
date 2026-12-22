"""The street in front of the shop: ground, the fronts on both sides, and what stands about. `build()` returns the same kind of data as the shop's layout."""
import math
import numpy as np
from site_plan import *
import things

BRICK = .215


def ground(R):
    # Under everything, wider than anyone can get: nothing that leaves the street falls for ever. The slabs come first in the file because a
    # crumb of broken brick only looks at the eight nearest solids, in file order.
    R.box('st_under', 'concrete', (-44, -.90, -30), (20, -.50, 30), look='earth')
    A = dict(look='asphalt'); P = dict(look='flags')
    mid = (KX + FKX) / 2
    # past the closed ends the ground goes on, plainer, so that nothing pushed beyond the barriers drops out of sight
    for nm, z0, z1 in (('', -END, END), ('_farn', -FAREND, -END), ('_fars', END, FAREND)):
        R.box(f'st_foot{nm}', 'concrete', (KX + KERB, -.17, z0), (FX, FOOT, z1), **P); R.box(f'st_kerb{nm}', 'concrete', (KX, -.30, z0), (KX + KERB, FOOT, z1), look='kerb')
        R.prism(f'st_road_e{nm}', 'concrete', [(mid, -.40), (mid, CROWN), (KX, ROAD), (KX, -.40)], 'z', z0, z1, **A)
        R.prism(f'st_road_w{nm}', 'concrete', [(FKX, -.40), (FKX, ROAD), (mid, CROWN), (mid, -.40)], 'z', z0, z1, **A)
        if nm: R.box(f'st_foot_w{nm}', 'concrete', (FAR, -.17, z0), (FKX - KERB, FOOT, z1), **P); R.box(f'st_kerb_w{nm}', 'concrete', (FKX - KERB, -.30, z0), (FKX, FOOT, z1), look='kerb')
    # where the side street joins, the road is level
    n, s = meets(FKX, -SHALF), meets(FKX, SHALF); far = along(SIDE_END, 0)
    slab(R, 'st_side_road', 'concrete', [(FKX, n[1] - 3), (FKX, s[1] + 3), along(3.2, SHALF), along(SIDE_END, SHALF), along(SIDE_END, -SHALF), along(3.2, -SHALF)], -.40, ROAD, **A)
    for nm, w, sgn in (('n', -1, -1), ('s', 1, 1)):
        c = meets(FKX, w * SHALF); arc = fillet(c, (0, sgn), AXIS, 2.6, 9); inner = fillet(meets(FKX - KERB, w * (SHALF + KERB)), (0, sgn), AXIS, 2.45, 9); b = meets(FAR, w * HALF); m = len(inner) // 2
        slab(R, f'st_foot_{nm}0', 'concrete', [b, (FAR, sgn * END), (FKX - KERB, sgn * END), *inner[:m + 1]], -.17, FOOT, **P)
        slab(R, f'st_foot_{nm}1', 'concrete', [b, *inner[m:], along(SIDE_END, w * (SHALF + KERB)), along(SIDE_END, w * HALF)], -.17, FOOT, **P)
        out = [(FKX, sgn * END), *arc, along(SIDE_END, w * SHALF)]; ins = [(FKX - KERB, sgn * END), *inner, along(SIDE_END, w * (SHALF + KERB))]
        for i in range(len(out) - 1): slab(R, f'st_kerb_{nm}{i:02d}', 'concrete', [out[i], out[i + 1], ins[i + 1], ins[i]], -.30, FOOT, look='kerb')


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


def frontage(F, W, u0, paint, top=3.45, ends=(.42, .42), project=.13, drop=.53):
    """What every shop front has: a pilaster each side with its console, the fascia between them, and a small cornice."""
    a, b = u0, u0 + W; P = dict(look=paint)
    for n, (p, q) in (('l', (a, a + ends[0])), ('r', (b - ends[1], b))):
        F.box(f'pil_{n}', 'pine', (p + .03, q - .03), (.20, top - .62), (0, project * .7), grain='y', **P); F.box(f'plinth_{n}', 'pine', (p, q), (FOOT, .20), (0, project), **P)
        F.box(f'cap_{n}', 'pine', (p, q), (top - .62, top - .55), (0, project), **P); F.box(f'console_{n}', 'pine', (p + .04, q - .04), (top - .55, top + .02), (0, project + .11), **P)
    F.box('fascia', 'pine', (a + ends[0], b - ends[1]), (top - drop, top + .02), (0, .10), grain='x', look=paint + '_sign'); F.box('fascia_cap', 'pine', (a - .02, b + .02), (top + .02, top + .09), (0, project + .15), grain='x', **P)
    F.box('fascia_lead', 'steel', (a - .02, b + .02), (top + .09, top + .094), (0, project + .16), look='lead', thick=.004)


def shutter(F, id, u, y, d=-.06):
    F.box(id + '_curtain', 'steel', u, (y[0], y[1]), (d - .0009, d), look='shutter', thick=.0009, core='core_steel'); F.box(id + '_rail', 'aluminium', u, (y[0], y[0] + .07), (d - .02, d + .015), look='aluminium', thick=.003)
    for n, e in (('l', u[0]), ('r', u[1])): F.box(f'{id}_guide{n}', 'steel', (e - .035, e + .035), y, (d - .03, d + .03), look='galvanised', thick=.003)
    F.box(id + '_box', 'steel', (u[0] - .04, u[1] + .04), (y[1] - .01, y[1] + .31), (-.16, .16), look='shutter_box', thick=.0012)


def shopfront(F, id, u, y1, door, paint, stall='stall_tiles', riser=.55, bars=2, inner=True, glass='shop_plate', lean=(0, 0)):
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
        # the room behind, closed on every side, or one looks through the window and out through the wall. `lean` moves the back of its sides in, where the house stands askew
        D, (l, r) = -3.2, lean; back = [(a + l, D), (b - r, D)]; plan = [(a, -.24), (b, -.24), back[1], back[0]]
        for n, q, yy, look in (('floor', plan, (-.10, .02), 'floorboards'), ('ceil', [(a, 0), (b, 0), *plan[2:]], (3.05, 3.1), 'inner_wall'), ('back', [*back, (b - r, D - .05), (a + l, D - .05)], (.02, 3.1), 'inner_wall'),
                               ('side0', [(a - .05, -.24), plan[0], plan[3], (a + l - .05, D)], (.02, 3.05), 'inner_wall'), ('side1', [plan[1], (b + .05, -.24), (b - r + .05, D), plan[2]], (.02, 3.05), 'inner_wall')):
            (mat, t), us, ds = ('pine', None) if look == 'floorboards' else ('plaster', .05), *zip(*q)
            if l or r: F.R.fronts[f'{F.name}_{id}_{n}'] = (F, (min(us), max(us)), yy, (min(ds), max(ds))); F.R.prism(f'{F.name}_{id}_{n}', mat, [tuple(F.at(u, 0, d)[[0, 2]]) for u, d in q], 'y', *yy, cut=F.cut, look=look, thick=t)
            else: F.box(f'{id}_{n}', mat, (min(us), max(us)), yy, (min(ds), max(ds)), look=look, thick=t)


def downpipe(F, u, y, id='downpipe'):
    """A cast pipe that stands clear of the pilasters, with its hopper under the cornice."""
    F.box(id, 'steel', (u - .045, u + .045), y, (.13, .22), look='cast_iron', thick=.004)
    if y[1] > 6: F.box(id + '_hopper', 'steel', (u - .12, u + .12), (y[1], y[1] + .22), (.02, .23), look='cast_iron', thick=.004)


HIGH = [(3.45, 6.55, 0, 0, .70, 1.85), (6.55, 9.15, 0, 0, .62, 1.45)]
def floors(n, w=(1.05, 1.0)): return [(y0, y1, n, w[k], s, h) for k, (y0, y1, _, _, s, h) in enumerate(HIGH)]


def chimney(R, id, x, z, y, cut, pots=4):
    """A stack on a party wall, near enough to the front to be seen over the parapet from the road."""
    R.box(f'{id}_stack', 'brick', (x - .55, y, z - .3), (x + .55, 12.75, z + .3), cut=cut, look='stock_brick'); R.box(f'{id}_stack_cap', 'brick', (x - .60, 12.75, z - .35), (x + .60, 12.97, z + .35), cut=cut, look='stock_brick')
    for k in range(pots): R.tube(f'{id}_pot{k}', 'tile', (x - .4 + k * .8 / (pots - 1), 12.97, z), (x - .4 + k * .8 / (pots - 1), 13.36 + .07 * (k % 2), z), .10, .02, cut=cut, look='terracotta')


def aerial(R, id, x, z, y, cut):
    """For the television: a mast strapped to the stack, a boom that points over the roofs, and its rods."""
    P = dict(cut=cut, look='aluminium'); t = y + 1.55; n = lambda k: R.tube(f'{id}_rod{k}', 'aluminium', (x - .55 + k * .15, t, z + .02 - (.17 - .008 * k)), (x - .55 + k * .15, t, z + .02 + (.17 - .008 * k)), .005, .001, **P)
    R.tube(f'{id}_mast', 'steel', (x, y - .9, z + .33), (x, t + .05, z + .33), .016, .002, cut=cut, look='galvanised'); R.tube(f'{id}_arm', 'steel', (x, t - .03, z + .33), (x, t - .03, z), .012, .002, cut=cut, look='galvanised'); R.tube(f'{id}_boom', 'aluminium', (x - .65, t, z + .02), (x + .75, t, z + .02), .008, .001, **P)
    for k in range(9): n(k)


def terrace(R):
    """Our side. The shop keeps its own ground floor; this adds what stands over it, and its neighbours."""
    F = Face(R, 'own', (FX, SN), (-1, 0), 'own_front'); w = SS - SN
    # a fascia any deeper would cut the sun off the top of the shop's windows
    frontage(F, w, 0, 'paint_own', ends=(.36, .36), drop=.47); U = Face(R, 'own', (FX, SN), (-1, 0), 'own_upper')
    upper(U, w, 0, floors(3), 'stock_brick', seed=3)
    downpipe(F, w - .115, (.05, 3.3)); downpipe(U, w - .115, (3.56, 8.72), 'uppipe')
    N = Face(R, 'north', (FX, SN - 6.6), (-1, 0), 'north')
    frontage(N, 6.6, 0, 'paint_green'); N.wall('gf', 'brick', (0, 6.6), (FOOT, 3.45), ([(.42, 6.18)], (FOOT, 2.92)), .33, 'red_brick')
    shutter(N, 'sh0', (.455, 4.745), (0, 2.62)); shutter(N, 'sh1', (4.955, 6.145), (0, 2.62)); N.box('post', 'steel', (4.78, 4.92), (0, 2.92), (-.12, -.02), look='galvanised', thick=.004)
    N.box('sill', 'concrete', (.42, 6.18), (FOOT, 0), (-.30, .012), look='stone', thick=.02)
    N.box('dark', 'plaster', (.42, 6.18), (0, 2.92), (-.34, -.30), look='dim'); upper(N, 6.6, 0, floors(2, (1.25, 1.15)), 'painted_brick', head='hood', trim='trim_white', seed=8); downpipe(N, .115, (.05, 8.72))
    N2 = Face(R, 'north2', (FX, SN - 13.4), (-1, 0), 'north2')
    frontage(N2, 6.8, 0, 'paint_blue'); N2.wall('gf', 'brick', (0, 6.8), (FOOT, 3.45), ([(.42, 6.38)], (FOOT, 2.92)), .33, 'red_brick'); shopfront(N2, 'sf', (.42, 6.38), 2.92, 2.9, 'paint_blue'); upper(N2, 6.8, 0, floors(3), 'red_brick', seed=5)
    S = Face(R, 'south', (FX, PASS[1]), (-1, 0), 'south')
    frontage(S, 7.0, 0, 'paint_cream'); S.wall('gf', 'brick', (0, 7.0), (FOOT, 3.45), ([(.42, 6.58)], (FOOT, 2.92)), .33, 'stock_brick'); shopfront(S, 'sf', (.42, 6.58), 2.92, 1.7, 'paint_cream', stall='stall_green'); upper(S, 7.0, 0, floors(3), 'stock_brick', seed=11); downpipe(S, 6.885, (.05, 8.72))
    # party and flank walls, and roofs
    for nm, z0, z1, cut, look in (('own', SN, SS, 'own_upper', 'stock_brick'), ('north', SN - 6.6, SN, 'north', 'painted_brick'), ('north2', SN - 13.4, SN - 6.6, 'north2', 'red_brick'), ('south', PASS[1], PASS[1] + 7.0, 'south', 'stock_brick')):
        yb = 3.45 if nm == 'own' else FOOT; back = FX + 8.4
        for i, (a, b) in enumerate(((z0, z0 + .22), (z1 - .22, z1))): R.box(f'{nm}_flank{i}', 'brick', (FX + .33, yb, a), (back, 10.0, b), cut=cut, look='stock_brick')
        R.box(f'{nm}_rear', 'brick', (back - .22, yb, z0 + .22), (back, 9.2, z1 - .22), cut=cut, look='stock_brick'); mid = (FX + back) / 2
        for i, (x0, x1) in enumerate(((FX + .33, mid), (back, mid))): R.prism(f'{nm}_roof{i}', 'tile', [(x0, 9.12), (x0, 9.20), (mid, 11.1), (mid, 11.02)], 'z', z0 + .1, z1 - .1, cut=cut, look='slates', thick=.06)
        chimney(R, nm, FX + 1.7, z0 + .5, 9.5, cut); chimney(R, nm + '_rearstack', FX + 6.2, z0 + .5, 9.5, cut)
        if nm != 'north2': aerial(R, nm + '_aerial', FX + 1.3, z0 + .5, 13.1, cut)


def opposite(R):
    for nm, w, sgn, wall, trim, paint, mat in (('oppn', -1, -1, 'stucco', 'trim_white', 'paint_red', 'plaster'), ('opps', 1, 1, 'dark_red_brick', 'stone', 'paint_black', 'brick')):
        b = meets(FAR, w * HALF); cut = f'opposite_{nm[-1]}'; L = END + 3 - abs(b[1])
        F = Face(R, nm, (FAR, b[1] if sgn < 0 else b[1] + L), (1, 0), cut)
        n = round(L / 2.6); hs = [(3.45, 6.75), (6.75, 9.5)]
        F.wall('gf', 'brick', (0, L), (FOOT, 3.45), ([(.42, L - .42)], (FOOT, 2.92)), .33, wall); frontage(F, L, 0, paint); shopfront(F, 'sf', (.42, L - .42), 2.92, L * .45, paint, stall='stall_oxblood' if sgn > 0 else 'stall_tiles', lean=(0, .45) if sgn > 0 else (0, 0))
        upper(F, L, 0, [(y0, y1, n, 1.1, .75, 1.9 - .3 * k) for k, (y0, y1) in enumerate(hs)], wall, trim=trim, head='hood' if sgn < 0 else 'flat', seed=20 + w, mat='brick')
        # the flank along the side street
        T = SIDE_END; G = Face(R, nm + 'f', along(T, w * HALF) if w < 0 else b, -OVER * w, cut); m = T - (b - SIDE) @ AXIS
        G.wall('gf', 'brick', (0, m), (FOOT, 3.45), ([(m * f - .55, m * f + .55) for f in (.2, .42, .64, .86)], (.95, 2.55)), .33, wall)
        for i, f in enumerate((.2, .42, .64, .86)): sash(G, f'gw{i}', (m * f - .55, m * f + .55), (.95, 2.55), sill=trim, blind=.4)
        upper(G, m, 0, [(y0, y1, 5, 1.05, .75, 1.8 - .3 * k) for k, (y0, y1) in enumerate(hs)], wall, trim=trim, head='hood' if sgn < 0 else 'flat', seed=30 + w)
        downpipe(F, L - .115 if sgn > 0 else .115, (.05, 9.0))
        for k, z in enumerate((sgn * (END + 2.6), sgn * (abs(b[1]) + L * .42))): chimney(R, f'{nm}{k}', FAR - 1.7, z, 9.6, cut, 5)
        aerial(R, f'{nm}_aerial', FAR - 1.3, sgn * (END + 2.6), 13.1, cut)
        # closed at the back and on top, or the low sun shines right through the house
        P = [b + (0, sgn * .33) - AXIS * -.33, np.array([FAR - .33, sgn * (END + 3)]), np.array([along(T, 0)[0], sgn * (END + 3)]), along(T, w * (HALF + .33))]
        R.prism(f'{nm}_roof', 'concrete', [tuple(p) for p in P], 'y', 9.5, 9.66, cut=cut, look='felt')
        for i, (p, q) in enumerate(((P[1], P[2]), (P[2], P[3]))): o = (q - p) / np.linalg.norm(q - p); o = np.array([-o[1], o[0]]) * (.22 if (P[0] - p) @ np.array([-o[1], o[0]]) > 0 else -.22); R.prism(f'{nm}_back{i}', 'brick', [tuple(p), tuple(q), tuple(q + o), tuple(p + o)], 'y', FOOT, 9.5, cut=cut, look='stock_brick')


def passage(R):
    """The way up beside the shop: one metre in twelve and a half, about 1 in 12, to a boarded gate that stays shut until the yard is there."""
    z0, z1 = PASS; R.prism('ps_floor', 'brick', [(FX, -.5), (FX, FOOT), (BX, YARD), (BX, -.5)], 'z', z0, z1, look='setts')
    R.box('ps_head', 'concrete', (BX, -.5, z0), (BX + .6, YARD, z1), look='yard_concrete'); G = dict(cut='gate')
    for i, z in enumerate((z0 + .06, z1 - .06)): R.box(f'ps_gate_post{i}', 'pine', (BX + .10, YARD, z - .06), (BX + .22, YARD + 2.25, z + .06), look='gate_paint', **G)
    n = 16; w = (z1 - z0 - .26) / n
    for i in range(n): R.box(f'ps_gate_board{i:02d}', 'pine', (BX + .10, YARD + .05, z0 + .13 + i * w + .002), (BX + .122, YARD + 2.1, z0 + .13 + (i + 1) * w - .002), look='gate_boards', **G)
    for i, y in enumerate((.35, 1.1, 1.85)): R.box(f'ps_gate_ledge{i}', 'pine', (BX + .122, YARD + y - .06, z0 + .13), (BX + .16, YARD + y + .06, z1 - .13), look='gate_boards', **G)


def spawns():
    """Where people stand when a round opens out here: the shooter outside the shop door, looking down the side street."""
    f = lambda x, z, tx, tz: dict(yaw=math.atan2(tx - x, tz - z)); me = (-8.05, -.35); at = lambda x, z, y, t=me: dict(pos=[x, y, z], **f(x, z, *t))
    return dict(shooter=at(*me, FOOT, (-20, 2.2)), people=[at(-13.4, 1.4, CROWN), at(-16.9, -6.4, FOOT), at(-7.7, 5.4, FOOT, (-12, 6)), at(-12.6, -4.9, CROWN, (-10.9, -3)), at(-16.8, 7.4, FOOT, (-9, 8))])


META = dict(replaces=['pavement', 'kerb', 'road'], sound=dict(lo=[FAR, ROAD, -END], hi=[FX, 10.0, END], faces=['brick', 'brick', 'concrete', None, None, None], relief=.3,
    also=[dict(lo=[FX, FOOT, PASS[0]], hi=[BX + .10, 10.0, PASS[1]], faces=[None, 'pine', 'brick', None, 'brick', 'brick'])],
    flanks=[dict(a=meets(FAR, w * HALF), b=along(SIDE_END, w * HALF), out=-w * OVER, top=10.0, mat='brick') for w in (-1, 1)]))      # the houses along the side street, which runs askew


def build():
    R = Room(); ground(R); passage(R); terrace(R); opposite(R); things.build(R); return R
