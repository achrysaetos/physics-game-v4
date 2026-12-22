"""Walnut: the stock with its rubber pad, and the grooved fore-end."""
import math

import dims as d
import numpy as np
import sdf
from kit import box, lathe, outline, prism, rod, spline, tidy
from receiver import outside

PAD = 17.0  # thickness of the recoil pad
WOOD = d.BUTT + PAD
FACE = d.REAR


def line(points, z):
    """Smooth curve y(z) through points, for a line of the stock."""
    p = np.array(sorted(points))
    fine = np.array(sorted(map(tuple, spline(p, 12))))
    return np.interp(z, fine[:, 0], fine[:, 1]).astype(np.float32)


# Top and bottom of the stock seen from the side, and its half width on the way.
COMB = [(d.BUTT - 6, -43.5), (-470, -40.5), (-420, -34.0), (-360, -26.6), (-312, -21.6), (-298, -21.4), (-286, -24.2), (-268, -27.2), (-250, -23.6), (-236, -13.8), (-222, -0.6), (-211, 11.4), (FACE + 1, 18.6), (FACE + 14, 20.0)]
UNDER = [(d.BUTT - 6, -161), (-470, -152.5), (-420, -138.0), (-370, -122.0), (-330, -109.8), (-308, -105.0)]
HALF = [(d.BUTT - 6, 20.6), (-470, 20.6), (-420, 19.6), (-360, 18.4), (-320, 17.4), (-290, 16.6), (-262, 16.2), (-240, 16.0), (-222, 16.6), (FACE, 17.6), (FACE + 14, 17.8)]


def side_line():
    """Outline from the receiver along the comb to the butt, back along the belly and up the pistol grip."""
    top = spline(sorted(COMB, reverse=True), 8)
    under = spline(sorted(UNDER), 8)
    grip = spline([(-304, -104.0), (-292, -103.6), (-279.5, -104.8), (-270.0, -106.6), (-262.0, -104.0), (-255.5, -96.0), (-245.0, -80.0), (-233.0, -64.0), (-222.0, -54.6), (-211.0, -50.0), (FACE + 1, -48.3), (FACE + 14, -48.0)], 8)
    return tidy([tuple(p) for p in top] + [tuple(p) for p in under] + [tuple(p) for p in grip])


def stock():
    g = sdf.Plane((d.BUTT - 8, FACE + 6), (-172, 24), 0.5)
    z, y = g.z, g.y
    side = sdf.polygon(side_line(), z, y)
    half = line(HALF, z)
    low = sdf.smooth((-y - 40) / 90) * sdf.smooth((-z - 330) / 120)
    half = half - 5.0 * low  # the toe is narrower than the heel
    grip = np.exp(-((z + 246) / 26) ** 2 - ((y + 62) / 34) ** 2)
    half = half + 1.0 * grip
    # Round in the wrist, flatter along the butt, square where it meets the receiver.
    near = sdf.smooth((z - FACE + 34) / 34)
    edge = (13.0 - 4.5 * sdf.smooth((-z - 330) / 80)) * (1 - near) + 1.6 * near
    comb = sdf.smooth((y - line(COMB, z) + 30) / 30) * sdf.smooth((-z - 296) / 30)
    half = half - 3.6 * comb  # and thinner under the cheek
    steel, past = outside(), np.maximum(FACE - 5 - z, 0)

    def cut(a):
        # Where it meets the receiver it has the receiver's section, a hair proud of it.
        fit = sdf.polygon(steel, np.full(y.shape, a, np.float32), y) - 0.3 - past * (0.4 + 0.04 * past)
        wood = sdf.meet(side, a - half, np.minimum(edge, half - 1.0))
        return sdf.meet(sdf.meet(sdf.meet(wood, fit, 1.5), z - FACE + 0.05, 0.35), WOOD - z, 0.3)

    s = g.solid([(cut, half, 0, 0)], slack=0.06)
    # Hollow for the bolt that holds it, seen only when the pad is off.
    return (s - rod("z", (0, -78), 8.0, WOOD - 1, -330, n=40)).paint("walnut")


def pad():
    """Recoil pad: a thin black plate, then brown rubber with windows through it."""
    g = sdf.Plane((d.BUTT - 1, WOOD + 2), (-172, -30), 0.4)
    z, y = g.z, g.y
    side = sdf.polygon(side_line(), z, y)
    low = sdf.smooth((-y - 40) / 90)
    comb = sdf.smooth((y - line(COMB, z) + 30) / 30)
    half = line(HALF, z) - 5.0 * low - 3.6 * comb - 0.05
    # The face that goes to the shoulder is a little hollow.
    face = d.BUTT + 2.6 * (1 - ((y - d.grips["butt"][1]) / 62) ** 2) - z
    body = lambda a: sdf.meet(sdf.meet(sdf.meet(side, a - half, 9.0), face, 2.6), z - WOOD + 2.4, 0.15)
    s = g.solid([(body, half, 0, 0)], slack=0.03)
    windows = []
    for i in range(9):
        y0 = -58.0 - 9.6 * i
        windows.append(prism("x", outline([(WOOD - 9.6, y0 - 2.9, 1.8), (WOOD - 4.6, y0 - 2.9, 1.8), (WOOD - 4.6, y0 + 2.9, 1.8), (WOOD - 9.6, y0 + 2.9, 1.8)], 5), -30, 30))
    grid = [prism("x", [(d.BUTT - 3, y - 0.5), (d.BUTT + 3.3 - 2.6 * ((y + 98) / 62) ** 2, y), (d.BUTT - 3, y + 0.5)], -9.5, 9.5) for y in np.arange(-146, -50, 3.0)]
    plate = g.solid([(lambda a: sdf.meet(sdf.meet(sdf.meet(side, a - half, 9.0), z - WOOD + 0.05, 0.1), WOOD - 2.3 - z, 0.1), half, 0, 0)], slack=0.03)
    return (s - windows - grid).paint("rubber"), plate.paint("spacer")


F0, F1 = 112.0, 298.0
R = 22.2
RINGS, PITCH = 13, 10.4


def fore_end():
    """Turned from one piece, with rings for the hand, and hollowed for the tube, the bars and the barrel."""
    p = [(F0, 17.2), (F0 + 0.8, 18.6), (F0 + 3, 20.0), (F0 + 9, 21.4), (F0 + 16, R)]
    start = (F0 + F1) / 2 - RINGS * PITCH / 2
    for i in range(RINGS):
        a = start + i * PITCH
        # A round groove with soft shoulders between two bands.
        p += [(a + 1.9, R), (a + 2.6, R - 0.28)]
        p += [(a + PITCH / 2 + 2.6 * math.sin(t), R - 0.45 - 1.75 * math.cos(t)) for t in np.linspace(-1.35, 1.35, 7)]
        p += [(a + PITCH - 2.6, R - 0.28), (a + PITCH - 1.9, R)]
    p += [(F1 - 16, R), (F1 - 8, 21.2), (F1 - 3, 19.4), (F1 - 0.8, 17.9), (F1, 16.6)]
    s = lathe("z", p, (0, d.tube.y), 96)
    # Flattened below and at the sides, as a hand likes it.
    cuts = [rod("z", (0, d.tube.y), 14.55, F0 - 1, F1 + 1, n=96), rod("z", (0, 0), 15.2, F0 - 1, F1 + 1, n=120)]
    cuts.append(box(-30, 30, -13.2, 20, F0 - 1, F1 + 1))
    for x in (1, -1):
        cuts.append(box(*sorted((x * 12.2, x * 14.9)), d.BAR_LOW - 0.4, d.BAR_HIGH + 0.4, F0 - 1, F0 + 60))
    return (s - cuts).paint("walnut")
