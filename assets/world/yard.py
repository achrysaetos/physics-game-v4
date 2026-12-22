"""The yard behind the shop's fire door, at the head of the passage."""
import math
import numpy as np
from site_plan import *


META = dict(replaces=['ps_gate'], drops=['gate'], needs=['street'])      # `drops`: cut groups of an open area that are no longer drawn


def build():
    R = Room(); z1 = PASS[1]
    # beside the head of the passage, which stays
    R.box('yd_floor', 'concrete', (BX + .6, .80, YN), (YX, YARD, z1), look='yard_concrete'); R.box('yd_floor_back', 'concrete', (BX, .80, YN), (BX + .6, YARD, PASS[0]), look='yard_concrete')
    W = dict(look='stock_brick')
    R.box('yd_north', 'brick', (BX, YARD, YN - .22), (YX + .22, 3.45, YN), cut='yard_n', **W); R.box('yd_north_cope', 'concrete', (BX, 3.45, YN - .26), (YX + .26, 3.52, YN + .04), cut='yard_n', look='stone')
    for i, (a, b) in enumerate(((YN, 1.6), (4.9, 9.0))): R.box(f'yd_east{i}', 'brick', (YX, YARD, a), (YX + .22, 3.65, b), cut='yard_e', **W); R.box(f'yd_east_cope{i}', 'concrete', (YX - .04, 3.65, a), (YX + .26, 3.72, b), cut='yard_e', look='stone')
    # a pair of steel gates in the east wall
    for i, (a, b) in enumerate(((1.62, 3.24), (3.26, 4.88))):
        R.box(f'yd_gate{i}', 'steel', (YX + .08, YARD + .05, a), (YX + .0812, 3.35, b), cut='yard_e', look='gate_sheet', thick=.0012)
        for k, y in enumerate((1.12, 2.2, 3.3)): R.box(f'yd_gate_rail{i}{k}', 'steel', (YX + .03, y - .025, a), (YX + .08, y + .025, b), cut='yard_e', look='gate_paint', thick=.003)
        for k, z in enumerate((a, b - .05)): R.box(f'yd_gate_stile{i}{k}', 'steel', (YX + .03, YARD + .05, z), (YX + .08, 3.35, z + .05), cut='yard_e', look='gate_paint', thick=.003)
    # back of the neighbour to the south, with a lean-to of corrugated sheet
    S = Face(R, 'yd_s', (YX, z1), (0, -1), 'yard_s'); S.wall('wall', 'brick', (0, YX - FX - 8.4), (YARD, 6.2), ([(2.2, 3.2), (5.4, 6.4)], (4.0, 5.3)), .22, 'stock_brick')
    for x in (9.0, 11.0, 13.0): R.box(f'yd_post{x:.0f}', 'pine', (x - .05, YARD, z1 - 1.7), (x + .05, 3.05, z1 - 1.6), cut='yard_s', look='old_timber')
    R.box('yd_lean_beam', 'pine', (8.9, 3.05, z1 - 1.7), (13.1, 3.2, z1 - 1.6), cut='yard_s', look='old_timber')
    R.prism('yd_lean_roof', 'steel', [(3.20, z1 - 1.95), (3.204, z1 - 1.95), (3.604, z1), (3.60, z1)], 'x', 8.8, 13.2, cut='yard_s', look='corrugated', thick=.0007)
    # back wall of the shop as seen from here, above its own brick: gutter and pipe
    R.box('yd_gutter', 'steel', (BX, 3.36, SN), (BX + .12, 3.46, SS), cut='east', look='cast_iron', thick=.003); R.tube('yd_pipe', 'steel', (BX + .07, YARD, SS - .3), (BX + .07, 3.4, SS - .3), .038, .004, cut='east', look='cast_iron')
    R.box('yd_step', 'concrete', (BX, YARD, -3.6), (BX + .5, YARD + .02, -2.3), look='stone')
    for i, (x, z, yaw) in enumerate(((7.2, .2, 4), (7.25, 1.0, -3), (7.2, 1.85, 6))): bin240(R, f'bin_{i}', x, z, 90 + yaw, 'bin_green' if i else 'bin_blue')
    for i in range(5): pallet(R, f'pallet_{i}', 14.6, YARD + i * .1445, -3.6, 3 * (-1) ** i)
    return R


def bin240(R, id, x, z, yaw, look):
    s = [bx((.50, .03, .60), (0, .12, .02)), bx((.02, .86, .62), (-.27, .56, .02)), bx((.02, .86, .62), (.27, .56, .02)), bx((.54, .86, .02), (0, .56, .33)), bx((.54, .86, .02), (0, .56, -.29)), bx((.58, .04, .73), (0, 1.03, .02)), cy(.10, .05, (-.24, .10, -.30), quat('z', 90)), cy(.10, .05, (.24, .10, -.30), quat('z', 90))]
    R.prop(id, look, 'polymer', 13.0, [0, .5, 0], s, (x, YARD + .001, z), quat('y', yaw))


def pallet(R, id, x, y, z, yaw):
    s = [bx((.10, .022, 1.0), (-.55 + i * .183, .133, 0)) for i in range(7)] + [bx((1.2, .10, .045), (0, .072, k)) for k in (-.47, 0, .47)] + [bx((.10, .022, 1.0), (k, .011, 0)) for k in (-.5, 0, .5)]
    R.prop(id, 'pallet', 'pine', 18.0, [0, .072, 0], s, (x, y + .0005, z), quat('y', yaw))
