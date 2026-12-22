"""Receiver, trigger plate with its guard, magazine tube with its cap, and the small things fixed to them."""
import math

import dims as d
import numpy as np
import sdf
from kit import box, engrave, lathe, outline, pillow, prism, rod, tidy

C, T, P, L = d.chamber, d.tube, d.port, d.loading
END = d.REAR + 6.5  # inside of the rear wall


def outside():
    """Cross-section of the receiver, seen along the bore."""
    p = [(14.4, d.BELLY, 0.6), (d.WIDE, d.BELLY + 2.6, 2.5), (d.WIDE, 11.0, 9), (10.6, 17.2, 7), (4.0, d.TOP, 4)]
    return outline(p + [(-x, y, r) for x, y, r in p[::-1]], 10)


def body():
    out = outside()
    s = prism("z", out, d.REAR, d.FRONT, 0.15, 1.0)
    cuts = []
    # Bolt way under the roof, wider on the side of the port, and the room below for shells and bars.
    way = [(d.GUIDE, -16), (d.GUIDE, C.roof - 0.4, 3.4), (-d.ROOM, C.roof - 0.4, 3.4), (-d.ROOM, -16)]
    cuts.append(prism("z", outline(way, 5), END, C.funnel_z + 0.1))
    front = [(END, -14.6), (END, -30.0), (-168.3, -30.0), (-168.3, -45.5), (T.mouth_z, -45.5), (T.mouth_z, T.y + T.r), (C.funnel_z, -C.r_funnel), (C.funnel_z, -12.0), (END, -12.0)]
    cuts.append(prism("x", front, -d.ROOM, d.ROOM))
    # Seat of the barrel, with a groove in the roof for the hood that reaches back over the bolt.
    cuts.append(rod("z", (0, 0), 13.95, C.funnel_z - 0.1, 20, n=96))
    cuts.append(prism("z", outline([(7.6, 5), (7.6, 15.45, 1), (-7.6, 15.45, 1), (-7.6, 5)], 3), -48.0, 20))
    # Seat of the tube, and slots for the bars.
    cuts.append(rod("z", (0, T.y), 12.96, -20, 20, n=96))
    for x in (1, -1):
        cuts.append(box(*sorted((x * 11.6, x * 14.7)), d.BAR_LOW - 0.35, d.BAR_HIGH + 0.4, -20, 20))
        # Room for the arms of the latches when a shell pushes them aside.
        cuts.append(box(*sorted((x * 13, x * 16.1)), T.y - 4.1, T.y + 4.0, -98, -6.6))
    # Room for the dog of the lifter.
    cuts.append(prism("x", outline([(-146, -37, 2), (-146, 4, 3), (-108, 4, 3), (-108, -37, 2)], 4), -15.65, -12))
    cuts += ejection() + loading()
    # Trigger plate from below, and the lever that locks the action beside it.
    cuts.append(prism("y", outline([(10.95, -75.7, 0.6), (10.95, -168.3, 0.6), (-10.95, -168.3, 0.6), (-10.95, -75.7, 0.6)], 3), -50, -40))
    cuts.append(prism("y", outline([(10, -97.6), (14.7, -97.6, 1), (14.7, -105.0, 1), (10, -105.0)], 3), -50, -40))
    # Slope under the front, so that a hand on the fore-end does not meet an edge.
    cuts.append(prism("x", [(d.FRONT - 7.0, d.BELLY - 1), (d.FRONT + 1, d.BELLY - 1), (d.FRONT + 1, d.BELLY + 3.4)], -20, 20))
    # Matted groove along the top to look over.
    cuts.append(prism("z", [(-2.6, 20), (-2.6, d.TOP - 0.1), (-2.2, d.TOP - 0.55), (2.2, d.TOP - 0.55), (2.6, d.TOP - 0.1), (2.6, 20)], d.REAR - 1, d.FRONT + 1))
    cuts += [rod("y", (0, z), 2.35, 14.2, 20, n=36) for z in SCREWS]
    for z, y in PINS:
        cuts.append(rod("x", (z, y), 2.35, -20, -d.ROOM - 0.4, n=36))
        cuts.append(rod("x", (z, y), 2.35, d.ROOM + 0.4, 20, n=36))
    cuts += engraving()
    s = s - cuts
    s.field = sdf.Extruded(out), np.zeros(3)
    return s.paint("blued")


SCREWS = (-186.0, -166.0, -84.0, -64.0)
PINS = ((-86.0, -39.0), (-160.0, -36.5))


def ejection():
    z0, z1, y0, y1 = P.z_rear, P.z_front, P.y_low, P.y_high
    hole = lambda g, r: outline([(z0 - g, y0 - g, r), (z1 + g, y0 - g, r), (z1 + g, y1 + g * 0.4, r), (z0 - g, y1 + g * 0.4, r)], 8)
    # The rim outside is broken by a second, wider and shallow cut.
    return [prism("x", hole(0, 4.0), -20, -11), prism("x", hole(0.6, 4.6), -20, -d.WIDE + 0.42)]


def loading():
    z0, z1, w = L.z_rear, T.mouth_z, 12.5
    side = [(z0 - 2.6, -55), (z1 - 6.6 - 5, -55), (z1 - 5, d.BELLY), (z1, T.y - T.r), (z1, -40), (z0 - 2.6, -40)]
    room = prism("x", side, -w, w)
    # Shallow hollow round the front, where the thumb follows the shell.
    dish = lathe("z", [(-44, 0), (-44, 12.0), (-10, 14.6), (0, 14.0), (6.5, 9.0), (9, 0)], (0, -59.0), 72)
    return [room, dish]


def engraving():
    left = lambda words, size, z, y: engrave(words, size, 0.14, (d.WIDE, y, z), (0, 0, -1), (0, 1, 0))
    return [left("MODEL 12-6   12 GA   2\u00be IN", 3.6, -46.0, -9.0), left("S 048213", 3.4, -138.0, -38.5)]


def screws():
    out = []
    for z in SCREWS:
        s = lathe("y", [(14.3, 0), (14.3, 2.25), (d.TOP - 0.95, 2.25), (d.TOP - 0.7, 2.0), (d.TOP - 0.7, 0)], (0, z), 36)
        a = 0.35 + z * 0.7
        c, t = math.cos(a), math.sin(a)
        slot = [(3 * c - 0.3 * t, z + 3 * t + 0.3 * c), (-3 * c - 0.3 * t, z - 3 * t + 0.3 * c), (-3 * c + 0.3 * t, z - 3 * t - 0.3 * c), (3 * c + 0.3 * t, z + 3 * t - 0.3 * c)]
        out.append((s - prism("y", slot, d.TOP - 1.5, 20)).paint("small"))
    return out


def pins():
    """The two pins that hold the trigger plate, only their ends."""
    out = []
    for z, y in PINS:
        for x in (1, -1):
            out.append(lathe("x", [(x * (d.ROOM + 0.5), 0), (x * (d.ROOM + 0.5), 2.25), (x * (d.WIDE - 0.05), 2.25), (x * (d.WIDE + 0.3), 1.75), (x * (d.WIDE + 0.4), 0)], (z, y), 36).paint("pin"))
    return out


HOUSE = 10.9
CAVE = 7.4


def plate():
    """Trigger plate: walls that carry the pins of the lock, two posts in front, the bow of the guard below."""
    g = sdf.Plane((-172, -70), (-97, -40), 0.4)
    z, y = g.z, g.y
    top = sdf.polygon(outline([(-75.9, -38), (-75.9, -56.5, 5), (-84.0, -63.4, 6), (-150, -63.4, 6), (-166.5, -58.0, 6), (-168.1, -38)], 10), z, y)
    bow = sdf.polygon(outline([(-79.4, -54), (-80.4, -72, 40), (-83.4, -86.0, 9), (-92, -92.7, 9), (-141, -92.7, 30), (-156.6, -80.0, 20), (-163.0, -66.0, 14), (-164.0, -54)], 12), z, y)
    hole = sdf.polygon(outline([(-85.6, -65.6, 4), (-86.6, -80, 30), (-91.6, -88.7, 8), (-143, -88.7, 16), (-152.6, -78.0, 10), (-155.0, -65.6, 5)], 12), z, y)
    half = 6.2 - 1.0 * sdf.smooth((-y - 78) / 10)
    s = g.solid([(top, d.WIDE - 6.4, 2.6, 0), (sdf.meet(bow, -hole, 1.6), half, 1.7, 5.0)], slack=0.025)
    # Above the guard it goes straight up into the receiver.
    s = s & box(-30, 30, -100, -47.0, -180, -60)
    side = outline([(-75.9, -47.4), (-75.9, -37, 1), (-84, -34.5, 3), (-138, -34.5, 3), (-143.5, -25.6, 2), (-157, -25.6, 2), (-164, -34, 3), (-168.1, -40, 2), (-168.1, -47.4)], 5)
    s = s + prism("x", tidy(side), -HOUSE, HOUSE, 0.3)
    cuts = [prism("x", outline([(-79.5, -20), (-79.5, -60.9, 2), (-158, -60.9, 2), (-158, -20)], 4), -CAVE, CAVE)]
    # Slot of the trigger, hole of the safety.
    cuts.append(prism("y", outline([(4.2, -128.0, 1.5), (4.2, -147.5, 1.5), (-4.2, -147.5, 1.5), (-4.2, -128.0, 1.5)], 4), -70, -50))
    cuts.append(rod("x", (d.safety.at[2], d.safety.at[1]), 3.75, -20, 20, n=48))
    s = s - cuts
    a, b = d.PRONG
    posts = [prism("z", outline([(x * a, -46), (x * b, -46), (x * b, L.post, 1.2), (x * a, L.post, 1.2)], 4), L.z_rear - 3.0, L.z_rear, 0.3) for x in (1, -1)]
    sill = box(-HOUSE, HOUSE, -47.4, L.floor - 0.2, L.z_rear - 3.0, L.z_rear, 0.4)
    axles = [rod("x", (p[2], p[1]), r, -w, w, 0.2, 32).paint("pin") for p, r, w in ((d.hammer.pivot, 2.4, 10.95), (d.sear.pivot, 1.9, 10.8), (d.trigger.pivot, 1.9, 10.8), (d.lifter.pivot, 1.9, 12.4))]
    return (s + [*posts, sill]).paint("plate"), *axles


def tube():
    """Magazine tube and the cap that closes it and holds the barrel."""
    end = 420.0
    s = lathe("z", [(T.mouth_z, T.r + 0.35), (T.mouth_z + 0.3, 12.9), (end, 12.9), (end, T.r + 0.02), (T.mouth_z + 0.6, T.r)], (0, T.y), 96)
    s = ring(s, T.r)
    cap = lathe("z", [(424.4, 13.2), (425.0, 14.6), (437.4, 14.6), (439.4, 13.6), (441.0, 11.0), (441.8, 6.0), (442.0, 0)], (0, T.y), 96)
    cap = cap + rod("z", (0, T.y), 11.7, 405, 425, n=64)
    cap = cap - [rod("z", (15.25 * math.cos(a), T.y + 15.25 * math.sin(a)), 1.25, 426.6, 436.0, n=16) for a in np.linspace(0, 2 * math.pi, 28, endpoint=False)]
    stud = rod("z", (0, T.y), 3.2, 441, 446, 0.5, 32) + pillow(outline([(445, T.y - 3.4, 2), (455, T.y - 3.4, 3.3), (455, T.y + 3.4, 3.3), (445, T.y + 3.4, 2)], 6), -2.2, 2.2, 0.6)
    stud = stud - rod("x", (451, T.y), 1.7, -5, 5, n=28)
    return s.paint("blued"), cap.paint("blued"), stud.paint("small")


def ring(s, r):
    return s - rod("z", (0, T.y), r, T.mouth_z - 5, 500, n=96)
