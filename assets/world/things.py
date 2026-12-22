"""What stands about in the street: lamp columns, bollards, the bus shelter, the skip, barriers, cones. `build(R)` puts it all in place."""
from site_plan import *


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
    skip(R, (-10.9, ROAD, -1.9), 90)      # any nearer and its rim takes the sun off the foot of the shop's windows
    for i, (x, z, y) in enumerate(((-10.2, 12.9, 8), (-12.35, 13.1, -4), (-14.5, 12.8, 5), (-10.3, -12.9, -6), (-12.4, -13.1, 3), (-14.6, -12.7, -8))): barrier(R, f'barrier_{i}', x, z, y)
    for i, (x, z) in enumerate(((-9.6, 1.0), (-11.8, 1.3), (-11.9, -4.4), (-9.7, -4.7))): R.prop(f'cone_{i}', 'cone', 'polymer', 4.3, [0, .16, 0], [bx((.42, .04, .42), (0, .02, 0)), cy(.11, .35, (0, .215, 0)), cy(.05, .34, (0, .57, 0))], (x, ROAD + .01, z), quat('y', 20 * i))


def build(R): furniture(R); loose(R)
