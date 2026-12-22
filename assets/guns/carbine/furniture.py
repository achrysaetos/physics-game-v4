"""Hand guard, grip, buffer tube and stock."""
import math

import dims as d
import numpy as np
import sdf
from kit import box, hull, inset, lathe, outline, prism, rod, spline, tidy
from receiver import rail

Z0, Z1 = 20.0, 300.0
FACETS = ((0, 22.3, 0.0), (180, 22.3, 0.0), (-40.8, 0, 0.0), (-139.2, 0, 0.0), (-90, 0, 0.0), (35.6, 0, 0.0), (144.4, 0, 0.0))
WEB = d.SPEC["frame"]["web"]
TILT = math.atan2(-d.SPEC["frame"]["grip_axis"][2], -d.SPEC["frame"]["grip_axis"][1])
GRIP_AT = (1000 * WEB[2], 1000 * WEB[1])


def skin():
    """Outside of the hand guard, seen along the bore."""
    p = [(11.5, -26.5, 4), (22.3, -14.0, 6), (22.3, 13.5, 6), (12.6, 27.2, 3)]
    return outline(p + [(-x, y, r) for x, y, r in p[::-1]], 8)


def slot(z, long, wide):
    a = long / 2 - wide / 2
    return hull([(z + s * a + wide / 2 * math.cos(t), wide / 2 * math.sin(t)) for s in (-1, 1) for t in np.linspace(0, 2 * math.pi, 24, endpoint=False)])


def hand_guard():
    out = skin()
    s = prism("z", out, Z0, Z1, 0.5, 1.4)
    s = s + rail(Z0, Z1 - 1.5, Z0 + 5.0)
    cuts = [prism("z", inset(out, 2.6), Z0 - 1, Z1 + 1), prism("z", inset(out, 1.6), Z1 - 2.5, Z1 + 1)]
    # Groove in the roof for the piston, wider over the gas block.
    cuts.append(rod("z", (0, d.gas.y), 6.7, Z0 - 1, 217, n=56))
    cuts.append(rod("z", (0, d.gas.y), 8.6, 215, Z1 + 1, n=64))
    # Slots along the facets. Their rims are broken by a wider, shallower cut.
    for angle, mid, _ in FACETS:
        a = math.radians(angle)
        reach = mid or facet(out, a)[0]
        slide = 0.0 if mid else facet(out, a)[1]
        upper = angle in (35.6, 144.4)
        for k in range(7 if upper else 6):
            z = (47.0 + 38.0 * k) if not upper else (38.0 + 38.0 * k)
            if z > Z1 - 20:
                continue
            long, wide = (28.0, 8.2) if not upper else (22.0, 4.6)
            for grow, lo, hi in ((0.0, -6.0, 6.0), (0.55, -0.55, 6.0)):
                pts = slot(z, long + 2 * grow, wide + 2 * grow)
                c = prism("x", [(q, v + slide) for q, v in pts], reach + lo, reach + hi)
                cuts.append(c.turned("z", a))
    # Nose cut back below, as a bevel, and two clamp screws in the rear.
    cuts.append(prism("x", [(Z1 - 9, -30), (Z1 + 5, -30), (Z1 + 5, -8)], -30, 30))
    for z in (28.0, 36.5):
        cuts.append(rod("y", (0, z), 2.7, -40, -24, n=32))
    s = s - cuts
    return s.paint("receiver")


def facet(out, a):
    """How far out the outline reaches along angle a, and where the middle of that flat lies."""
    n, t = (math.cos(a), math.sin(a)), (-math.sin(a), math.cos(a))
    far = max(x * n[0] + y * n[1] for x, y in out)
    on = [x * t[0] + y * t[1] for x, y in out if x * n[0] + y * n[1] > far - 0.03]
    return far, (min(on) + max(on)) / 2


def guard_screws():
    out = []
    for z, a in ((28.0, 0.3), (36.5, 1.0)):
        head = lathe("y", [(-26.4, 0), (-26.4, 2.0), (-26.0, 2.5), (-23.9, 2.5), (-23.9, 0)], (0, z), 40)
        out.append((head - prism("y", [(1.25 * math.cos(a + i * math.pi / 3), z + 1.25 * math.sin(a + i * math.pi / 3)) for i in range(6)], -27, -24.8)).paint("small"))
    return out


def grip_plane(z, y):
    """(e, k): forward of the back line of the grip, and down along it."""
    c, s = math.cos(TILT), math.sin(TILT)
    dz, dy = z - GRIP_AT[0], y - GRIP_AT[1]
    return dz * c - dy * s, -dz * s - dy * c


def grip_point(e, k):
    c, s = math.cos(TILT), math.sin(TILT)
    return GRIP_AT[0] + e * c - k * s, GRIP_AT[1] - e * s - k * c


def grip():
    g = sdf.Plane((-232, -122), (-146, -40), 0.4)
    z, y = g.z, g.y
    e, k = grip_plane(z, y)
    # Back: a hollow for the web, a swell for the palm, a flared heel. Front: a rest under the guard and one finger ridge.
    back = [(-1.0, -40), (0.0, -16), (0.7, -4), (0.4, 4), (-1.2, 16), (-3.2, 34), (-3.0, 54), (-0.8, 72), (-1.4, 84), (-3.2, 93)]
    front = [(36.5, 96), (35.6, 84), (34.2, 66), (35.4, 50), (36.6, 38), (35.6, 27), (35.4, 16), (35.6, 4), (36.2, -8), (37.2, -20), (38.5, -40)]
    line = tidy([grip_point(*q) for q in spline(back, 6) + spline(front, 6)])
    shape = sdf.polygon(line, z, y)
    shape = sdf.meet(sdf.meet(shape, y + 43.6, 0.4), k - 95.0, 3.0)
    mid = sdf.smooth((e + 2) / 16) * (1 - sdf.smooth((e - 20) / 18))
    half = 11.8 + 3.0 * mid + 0.9 * np.exp(-((k - 52) / 24) ** 2) - 1.2 * np.exp(-((k - 14) / 12) ** 2) * (1 - mid)
    edge = 9.0 - 1.5 * sdf.smooth((k - 80) / 15)
    s = g.solid([(shape, np.maximum(half, 6.0), np.minimum(edge, half - 1.0), 0)])
    # Hollow, closed by a plug in the heel.
    room = [grip_point(*q) for q in ((6, 62), (28, 62), (28, 120), (6, 120))]
    return (s - prism("x", tidy(room), -9.0, 9.0)).paint("furniture")


def grip_floor():
    pts = [grip_point(*q) for q in ((6.1, 88.0), (27.9, 88.0), (27.9, 94.4), (6.1, 94.4))]
    s = prism("x", tidy(pts), -8.95, 8.95, 0.4)
    return s.paint("rubber")


TUBE_END = -356.0


def tube():
    """Buffer tube with its lock ring. Under it a rib with the stops of the stock."""
    s = lathe("z", [(TUBE_END, 13.2), (TUBE_END + 0.8, 14.4), (-192.8, 14.4), (-192.8, 14.1), (-179.5, 14.1)], n=96)
    s = s + prism("x", outline([(TUBE_END + 1, -12), (TUBE_END + 1, -20.4, 1.5), (-206, -20.4, 3), (-200, -12)], 5), -5.0, 5.0, 0.6)
    cuts = [lathe("z", [(TUBE_END + 2.2, 12.62), (-170, 12.62)], n=72), rod("z", (0, 0), 3.0, -360, -340, n=30)]
    for i in range(6):
        cuts.append(rod("y", (0, -226 - 17.0 * i), 3.1, -24, -16.6, n=36))
    return (s - cuts).paint("receiver")


def lock_ring():
    s = lathe("z", [(-193.4, 16.6), (-193.0, 17.0), (-188.4, 17.0), (-188.0, 16.6)], n=96) - rod("z", (0, 0), 14.2, -195, -186, n=72)
    notch = [box(15.6, 19, -1.9, 1.9, -194, -190.4).turned("z", 2 * math.pi * i / 8) for i in range(8)]
    return (s - notch).paint("small")


BUTT = d.grips["butt"][2]


def stock():
    """Sleeve on the tube, cheek line on top, a brace down to the toe with a window through it."""
    g = sdf.Plane((BUTT + 2, -276), (-88, 28), 0.5)
    z, y = g.z, g.y
    b = BUTT + 6.5
    whole = sdf.polygon(outline([(b, 21.5, 3), (-318, 21.5, 14), (-290, 18.5, 3), (-290, -22.5, 4), (-318, -25.5, 20), (-352, -33.0, 26), (-398, -66.0, 24), (b, -80.5, 3)], 18), z, y)
    window = sdf.polygon(outline([(b + 15, -22.5, 5), (-352, -22.5, 5), (-404, -57.0, 5), (b + 15, -61.5, 5)], 12), z, y)
    whole = sdf.meet(whole, -window, 1.5)
    # Full width round the tube, slim in the brace, wide again at the butt.
    at_tube = 1 - sdf.smooth((np.abs(y) - 13.0) / 15.0)
    at_butt = 1 - sdf.smooth((z - b - 4) / 26)
    half = 9.0 + 9.6 * np.maximum(at_tube, 0.62 * at_butt)
    edge = 2.4 + 9.0 * at_tube * sdf.smooth((np.abs(y) - 2) / 10)
    s = g.solid([(whole, half, np.minimum(edge, half - 1.0), 0)])
    cuts = [rod("z", (0, 0), 14.75, TUBE_END - 1.0, -270, n=96), box(-5.4, 5.4, -21.0, -12, TUBE_END - 1, -270)]
    # Lever of the stock's lock, and a sling slot.
    cuts.append(prism("x", outline([(-336, -40), (-336, -24.5, 2), (-300, -21.0, 2), (-300, -40)], 4), -6.4, 6.4))
    cuts.append(prism("x", [(q, v - 5) for q, v in slot(-398, 24, 5.5)], -40, 40) & box(-40, 40, -40, 40, -420, TUBE_END - 6))
    return (s - cuts).paint("furniture")


def stock_lever():
    s = prism("x", outline([(-333, -29.5, 1.5), (-333, -24.6, 1.5), (-306, -21.6, 1), (-301.5, -21.6, 1), (-301.5, -25.5, 2), (-312, -29.0, 6)], 5), -5.9, 5.9, 0.8)
    ribs = [prism("x", [(-331 + 2.6 * i, -31), (-330.2 + 2.6 * i, -28.8), (-329.2 + 2.6 * i, -28.8), (-328.4 + 2.6 * i, -31)], -7, 7) for i in range(5)]
    return (s - ribs).paint("rubber")


def pad():
    """Butt pad with cross grooves."""
    b = BUTT
    s = prism("z", outline([(12.6, -80, 9), (14.6, 21, 11), (-14.6, 21, 11), (-12.6, -80, 9)], 12), b, b + 7.2, 1.6, 0.2)
    cuts = []
    for i in range(16):
        y = -72 + 5.6 * i
        cuts.append(prism("x", [(b - 1, y - 1.0), (b + 1.5, y - 0.45), (b + 1.5, y + 0.45), (b - 1, y + 1.0)], -20, 20))
    return (s - cuts).paint("rubber")
