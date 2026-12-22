"""Plain stand-ins for the groups of things that are not made yet. Each goes when its module comes."""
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


def barrier(R, id, x, z, yaw):
    """Plastic pedestrian barrier, 2 x 1 m, on two feet."""
    q = quat('y', yaw); s = []
    for y, h in ((.90, .20), (.28, .16)): s.append(bx((1.96, h, .035), (0, y, 0)))
    for sx in (-1, -.33, .33, 1): s.append(bx((.05, .86, .035), (sx * .955, .53, 0)))
    for sx in (-1, 1): s.append(bx((.10, .06, .52), (sx * .80, .03, 0)))
    R.prop(id, 'barrier', 'polymer', 11.5, [0, .48, 0], s, (x, ROAD + .0005, z), q)


def loose(R):
    for i, (x, z, y) in enumerate(((-10.2, 12.9, 8), (-12.35, 13.1, -4), (-14.5, 12.8, 5), (-10.3, -12.9, -6), (-12.4, -13.1, 3), (-14.6, -12.7, -8))): barrier(R, f'barrier_{i}', x, z, y)
    for i, (x, z) in enumerate(((-9.6, 1.0), (-11.8, 1.3), (-11.9, -4.4), (-9.7, -4.7))): R.prop(f'cone_{i}', 'cone', 'polymer', 4.3, [0, .16, 0], [bx((.42, .04, .42), (0, .02, 0)), cy(.11, .35, (0, .215, 0)), cy(.05, .34, (0, .57, 0))], (x, ROAD + .01, z), quat('y', 20 * i))
