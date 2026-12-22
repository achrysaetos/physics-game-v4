"""What the hand moves: fore-end with its bars, the carrier, the bolt with block, pin and claw, and the ejector."""
import math

import dims as d
import furniture
import numpy as np
from kit import box, lathe, outline, pillow, prism, rod, tidy

F, C, B, K, R, T = d.forend, d.carrier, d.bolt, d.lock, d.rail, d.tube
BAR_END = -98.3
LUG = (-89.65, -74.35)  # where the bars hold the carrier
SHELF = -16.4
# The tongue of the carrier draws the block down by a slope that begins here, under its foot.
CAM, FOOT = -33.5, -8.0


def forend():
    wood = furniture.fore_end()
    f0, f1 = furniture.F0, furniture.F1
    sleeve = lathe("z", [(f0 + 0.4, 14.45), (f1 + 1.2, 14.45), (f1 + 1.2, 13.15), (f0 + 0.4, 13.15)], (0, T.y), 96)
    sleeve = sleeve - rod("z", (0, T.y), 13.15, 0, 400, n=96)
    nut = lathe("z", [(f1 + 0.02, 13.2), (f1 + 0.02, 16.2), (f1 + 3.4, 16.2), (f1 + 4.2, 15.4), (f1 + 4.2, 13.2)], (0, T.y), 96) - rod("z", (0, T.y), 13.2, 0, 400, n=96)
    nut = nut - [box(-1.6, 1.6, -40, 40, f1 + 2.2, f1 + 9).turned("z", a).moved(0, T.y, 0) for a in (0.0, math.pi / 3, -math.pi / 3)]
    keep = box(-40, 40, -80, -13.6, 0, 400)
    return wood, (sleeve & keep).paint("steel"), (nut & keep).paint("blued"), bar(1), bar(-1)


def bar(side):
    """Action bar. The right one carries the rail that lifts the shell."""
    lo, hi, z1 = d.BAR_LOW, d.BAR_HIGH, furniture.F0 + 52
    if side > 0:
        top = [(BAR_END, hi, 0.6), (LUG[0] - 5, hi, 2), (LUG[0] - 1, SHELF, 1), (LUG[1] + 1, SHELF, 1), (LUG[1] + 7, hi, 2)]
        rear = BAR_END
    else:
        top = [(R.end, hi), (R.tail, R.high), (R.top, R.high), (R.foot, hi, 3)]
        rear = R.end
    pts = [(rear, lo, 0.6)] + top + [(z1, hi, 1.5), (z1, lo, 1.5)]
    x0, x1 = sorted((side * d.BAR_IN, side * d.BAR_OUT))
    s = prism("x", outline(pts, 4), x0, x1, 0.2)
    lug = box(*sorted((side * 9.0, side * (d.BAR_IN + 0.4))), -20.6, SHELF, *LUG, 0.3)
    return (s + lug).paint("bar")


def carrier():
    """Block under the bolt. Its ears take the bars, its tongue reaches forward under the locking block."""
    z0, z1 = C.z_rear, C.z_front
    s = box(-11.6, 11.6, -14.9, B.belly - 0.05, z0, z1, 0.4)
    keel = prism("z", outline([(-4.6, -13), (-4.6, C.belly, 1), (4.6, C.belly, 1), (4.6, -13)], 4), z0, z1, 0.6)
    ears = [box(*sorted((x * 8.95, x * 11.6)), -20.9, -14, z0, z1, 0.4) for x in (1, -1)]
    tongue = prism("x", tidy([(z1 - 6, B.belly - 0.05), (z1 - 6, FOOT - 0.05), (CAM + K.start, FOOT - 0.05), (CAM + K.end, FOOT - 0.05 - K.drop), (CAM + K.end, B.belly - 0.05)]), -3.6, 3.6, 0.2)
    tie = box(-3.6, 3.6, -14.9, B.belly - 0.04, z1 - 10, CAM + K.end, 0.3)
    s = s + [keel, *ears, tongue, tie]
    cuts = [box(*sorted((x * 8.6, x * 13)), -22, -15.4, LUG[0] - F.slack, LUG[1] + F.slack) for x in (1, -1)]
    # Slope at the rear that sweeps the hammer back.
    cuts.append(prism("x", [(z0 - 1, -22), (z0 + 6, -22), (z0 - 1, -17.5)], -20, 20))
    return (s - cuts).paint("carrier")


def bolt():
    z0 = B.z_rear
    s = prism("z", outline([(11.7, -12, 3), (11.7, 12, 4.2), (-11.7, 12, 4.2), (-11.7, -12, 3)], 8), z0, -5.6, 0.8, 0.1)
    s = s + lathe("z", [(-6.4, 11.4), (-0.35, 11.15), (0, 10.8)], n=96)
    s = s & lathe("z", [(z0, 30), (-4.6, 30), (-4.2, 12.7), (0.0, 11.2)], n=112)
    cuts = [rod("z", (0, 0), 1.3, -12, 2, n=28), rod("z", (0, 0), 2.15, -72, -9, n=36), rod("z", (0, 0), 2.8, z0 - 1, -70, n=36)]
    # Way of the block and of the tongue under it.
    cuts.append(box(-5.75, 5.75, -8.4, 14, K.z - 5.15, K.z + 5.2))
    cuts.append(box(-3.9, 3.9, -14, -7.9, -101, -26.0))
    cuts.append(box(-5.75, 5.75, -14, -7.9, K.z - 5.15, K.z + 5.2))
    # Way of the ejector, bed of the claw.
    e = d.ejector.tip
    cuts.append(box(6.9, 13, e[1] - 2.0, e[1] + 2.0, -101, 2))
    cuts.append(box(-14, -8.5, -3.55, 3.55, -31.5, 4))
    cuts.append(rod("x", (-60.0, 5.6), 1.35, -13, -9.5, n=28))
    # Long relief on both sides, so that it runs on narrow lands.
    for x in (1, -1):
        cuts.append(prism("x", outline([(-94, -8.4, 1.4), (-40, -8.4, 1.4), (-40, -5.2, 1.4), (-94, -5.2, 1.4)], 5), *sorted((x * 11.2, x * 14))))
    s = s - cuts
    pin = rod("x", (-60.0, 5.6), 1.3, -11.6, -9.4, 0.15, 28)
    hinge = rod("y", (d.claw.pivot[0] + 0.3, d.claw.pivot[2]), 1.0, -5.2, 5.2, 0.1, 20)
    return s.paint("bolt"), pin.paint("pin"), hinge.paint("pin")


def block():
    """Slides up into the hood of the barrel. The firing pin goes through it."""
    z = K.z
    s = prism("x", outline([(z - 4.95, -4.7, 0.3), (z - 4.95, 15.0, 0.5), (z + 5.0, 15.0, 0.9), (z + 5.0, -4.7, 0.3)], 4), -5.6, 5.6, 0.3)
    rise = K.drop
    foot = prism("x", tidy([(CAM + K.start - K.end, FOOT + rise + 0.6), (CAM + K.start - K.end, FOOT + rise), (CAM, FOOT), (z + 4.95, FOOT), (z + 4.95, FOOT + rise + 0.6)]), -5.4, 5.4)
    slot = prism("z", outline([(-2.25, -2.35, 2.2), (2.25, -2.35, 2.2), (2.25, 5.75, 2.2), (-2.25, 5.75, 2.2)], 8), z - 8, z + 8)
    return ((s + foot) - slot).paint("bolt")


def firing_pin():
    """Its tip at 0."""
    n = d.pin.length
    return lathe("z", [(-n, 0), (-n, 1.9), (-n + 0.5, 2.4), (-74, 2.4), (-73, 1.95), (-13.4, 1.95), (-12.2, 1.15), (-0.7, 1.05), (-0.15, 0.7), (0, 0)], n=36).paint("pin")


def extractor():
    """Bar in the right side of the bolt, its claw round the rim ahead of the face."""
    e = d.claw
    tip, back, front = e.x_free, e.hook_z, e.hook_z + e.hook_len
    plan = [(-11.65, -31.0), (-11.65, -9.0), (-13.0, -5.0), (-13.0, front - 1.3), (-12.0, front), (tip - 0.5, front), (tip, front - 0.7), (tip, back), (-11.3, back), (-11.45, back - 0.4), (-11.45, -0.6), (-10.6, -1.2), (-10.2, -4.0), (-8.9, -6.0), (-8.9, -31.0)]
    s = prism("y", plan[::-1], -3.35, 3.35, 0.2)
    s = s - [rod("z", (0, 0), d.ammo.groove_r - 0.02, 0.5, 10, n=72), rod("y", (e.pivot[0] + 0.3, e.pivot[2]), 1.05, -9, 9, n=20)]
    grip = [prism("x", [(-29.4 + 1.5 * i - 0.3, -4), (-29.4 + 1.5 * i - 0.3, 4), (-29.4 + 1.5 * i + 0.3, 4), (-29.4 + 1.5 * i + 0.3, -4)], -14, -11.35) for i in range(3)]
    return (s - grip).paint("bolt")


def ejector():
    """Blade along the left wall, its nose in the way of a rim."""
    x, y, z = d.ejector.tip
    r = d.ejector.r
    nose = prism("y", tidy([(x - r + 0.5, z), (x + r - 0.2, z), (11.9, z - 3), (11.9, z - 70), (10.7, z - 70), (10.7, z - 16), (x - r, z - 9), (x - r, z - 0.5)]), y - r, y + r, 0.25)
    return nose.paint("bolt")
