"""Upper and lower receiver with their pins."""
import math

import dims as d
import numpy as np
import sdf
from kit import box, engrave, lathe, lift, outline, prism, rod, spline, stack

WALL = 15.8  # outside of the upper
REAR = -178.0
FRONT = 19.6
SPLIT = -12.5
LOW, WELL = 12.4, 14.7  # outside of the lower, behind and round the magazine
SUNK = 0.7
WELL_IN = d.HALF + 1.3 + 0.3
WELL_Z = (-79.6, -16.0)
RAIL_TOP = 34.0


def rail(z0, z1, first=None):
    """Sight rail with cross slots every 10 mm."""
    side = [(7.9, 25.5), (7.9, 28.2), (10.6, 30.4), (10.6, 31.4), (8.0, RAIL_TOP)]
    s = prism("z", [*side, *[(-x, y) for x, y in side[::-1]]], z0, z1, 0.4)
    at = z0 + 7.0 if first is None else first
    cuts = []
    while at < z1 - 3:
        cuts.append(box(-12, 12, 31.0, 36, at - 2.65, at + 2.65))
        at += 10.0
    return s - cuts


def barrel_seat():
    """Room for the ring of the barrel and its flange in the front of both halves."""
    return [rod("z", (0, 0), 14.4, 5.4, FRONT + 1, n=96), rod("z", (0, 0), 13.05, d.chamber.ext_z - 0.1, FRONT + 1, n=96)]


def wedge(z, x):
    """Deflector: a forged ramp that climbs from the wall to a flat pad, its flanks leaning in, its face to the port upright."""
    x0 = WALL - 2
    ramp = prism("y", outline([(-x0, z), (-x0, z - 34), (-WALL, z - 31, 8), (-x, z - 11, 5), (-x, z, 1.6)], 8), -14, 16)
    side = prism("x", outline([(z - 34, -0.6), (z - 13, -5.6, 6), (z, -5.6, 1.4), (z, 9.4, 1.4), (z - 13, 9.4, 6), (z - 34, 4.2)], 8), -x - 1, -x0 + 1)
    lean = prism("z", outline([(-x0, 11.4), (-x0, -7.6), (-x, -3.0, 2.6), (-x, 6.6, 2.6)], 8), z - 40, z + 1)
    return ramp & side & lean


def upper():
    side = outline([(WALL, SPLIT, 0.5), (WALL, 9.0, 7.0), (11.8, 27.6, 3.0), (-11.8, 27.6, 3.0), (-WALL, 9.0, 7.0), (-WALL, SPLIT, 0.5)], 14)
    s = prism("z", side, REAR, FRONT, 0.6)
    s = s + [rail(REAR + 1, FRONT, -170.0)]
    # Deflector behind the port, and the ears of the cover's hinge.
    dz = d.port.deflector_z
    out = d.port.deflector_x
    s = s + wedge(dz - 0.2, -out)
    cx, cy, cz = d.cover.pivot
    ears = [rod("z", (cx, cy), 1.9, a, b, 0.3, 28) for a, b in ((cz - 43.5, cz - 37.3), (cz + 35.4, cz + 39.5))]
    s = s + ears
    # Bushing the piston rod runs in, which also seats its spring.
    s = s + lathe("z", [(FRONT - 1, 6.6), (29.4, 6.6), (30, 6.0)], (0, d.gas.y), 48)

    cuts = [rod("z", (0, 0), 12.95, REAR - 1, d.chamber.ext_z, n=96)]
    # Way of the charging handle and the carrier's key.
    cuts.append(prism("z", outline([(7.3, 6), (7.3, 26.6, 0.8), (-7.3, 26.6, 0.8), (-7.3, 6)], 3), REAR - 1, 7.5))
    cuts.append(rod("z", (0, d.gas.y), 3.45, 5, 40, n=40))
    cuts += barrel_seat()
    cuts.append(rod("z", (cx, cy), 1.0, cz - 43.1, cz + 39.1, n=20))
    cuts.append(box(9, 14.6, SPLIT - 1, -7.2, d.stop.z - 0.7, d.stop.z + 6.8))
    # Bed of the cover's hinge, and room for the cam pin while the bolt is locked.
    cuts.append(rod("z", (cx, cy), 2.0, cz - 37.3, cz + 35.4, n=32))
    cuts.append(rod("z", (0, 0), 14.1, -49.5, -40.5, n=72) & box(-10.5, 0, 5, 20, -50, -40))
    # Open below for the magazine and the hammer.
    cuts.append(box(-WELL_IN, WELL_IN, -14, -5.5, WELL_Z[0] - 5, WELL_Z[1]))
    cuts.append(box(-8.4, 8.4, -14, -5.5, -174, WELL_Z[0]))
    p = d.port
    cuts.append(prism("x", outline([(p.z_rear, p.y_low, 2.5), (p.z_front, p.y_low, 2.5), (p.z_front, p.y_high, 2.5), (p.z_rear, p.y_high, 2.5)], 6), -30, -8))
    # Long reliefs in the sides: a slim one behind on both, a tall one with slanted ends where the left has no port.
    for x in (1, -1):
        cuts.append(prism("x", outline([(-168, 0.5, 2.6), (-121, 0.5, 2.6), (-121, 5.7, 2.6), (-168, 5.7, 2.6)], 8), *sorted((x * (WALL - 0.9), x * 20))))
    cuts.append(prism("x", outline([(-104, -5.8, 2.4), (6, -5.8, 2.4), (12, 5.8, 2.4), (-98, 5.8, 2.4)], 8), WALL - 0.8, 20))
    # Tooth for the latch of the charging handle.
    cuts.append(box(7, 20, 17.5, 40, REAR - 1, REAR + 3.2) - box(7, 14.6, 17.5, 26.4, REAR + 1.2, REAR + 4))
    cuts.append(rod("x", (2.0, -19.0), 3, -20, 20, n=20))
    return (s - cuts).paint("receiver")


def lower():
    g = sdf.Plane((-196, 16), (-84, -2), 0.4)
    z, y = g.z, g.y
    nose = sdf.polygon(outline([(10.5, -4), (10.5, -23.5, 8), (-3, -26.5, 8), (-14, -37, 8), (-20, -37), (-20, -4)], 14), z, y)
    well = sdf.polygon(outline([(-12.4, -4), (-10.6, -73.0, 2.5), (-86.0, -69.5, 2.5), (-86.0, -62.0, 4), (-95.0, -58.5, 6), (-95.0, -4)], 12), z, y)
    house = sdf.polygon(outline([(-88, -4), (-88, -48.8), (-124, -48.8, 5), (-133, -44.0, 5), (-172, -44.0, 9), (-187.4, -27, 14), (-187.4, -4)], 14), z, y)
    path = outline([(-83.0, -60), (-86.0, -78.4, 6), (-136, -78.4, 10), (-150, -56)], 20)
    away, along = sdf.stroke(path, z, y)
    flare = 0.9 * sdf.smooth((-62 - y) / 9)
    s = g.solid([(house, LOW, 2.6, 0), (nose, 13.0, 3.4, 5.0), (well, WELL + flare, 3.6, 6.0), (away - 2.0, 5.6, 1.8, 4.0)])
    # Ring that holds the buffer tube.
    tower = prism("z", outline([(17.2, 0), *[(17.2 * math.cos(a), 17.2 * math.sin(a)) for a in np.linspace(0, math.pi, 40)][1:-1], (-17.2, 0), (-12.2, -24, 5), (12.2, -24, 5)], 8), -187.4, REAR - 0.4, 0.8)
    s = s + tower
    # Ears of the bolt catch.
    bx, by, bz = d.stop.pivot
    ear = prism("z", outline([(12, by - 6, 0), (bx + 0.6, by - 4.5, 2.4), (bx + 2.6, by, 2.6), (bx + 1.0, by + 3.4, 1.6), (12, by + 4.4, 0)], 5), bz - 9.0, bz + 9.6, 0.7)
    s = s + ear

    cuts = [box(-30, 30, SPLIT, 40, REAR - 0.4, 40)]
    cuts.append(well_room())
    cuts.append(box(-8.4, 8.4, -40.6, 0, -174, WELL_Z[0] + 1))
    # Pocket for the trigger, deeper under its nose, and the slot its blade comes out of.
    cuts.append(box(-8.4, 8.4, -44.9, -38, -127.5, WELL_Z[0] + 1))
    cuts.append(box(-4.7, 4.7, -46.7, -38, -101, -85.4))
    cuts.append(box(-4.3, 4.3, -52, -38, -113.5, -97.5))
    cuts += barrel_seat()
    k = d.safety.pivot
    cuts.append(rod("x", (k[2], k[1]), 4.95, -20, 20, n=56))
    # Bolt catch: its arm through the wall and the room its paddle swings in.
    cuts.append(box(1.8, 30, by - 3.0, 0, bz - 0.5, bz + 5.0))
    cuts.append(box(WELL + 0.2, 30, by - 14, 0, bz - 6.2, bz + 6.8))
    cuts.append(box(12.3, 30, by - 11.5, by - 1.5, bz - 5.0, bz + 5.2))
    # Magazine catch: button well on the right, arm on the left.
    c = d.catch
    cuts.append(prism("x", oval(c.z, c.y, 5.1, 7.0), -30, -LOW + 1.0))
    cuts.append(rod("x", (c.z, c.y), 2.6, -20, 20, n=32))
    cuts.append(prism("x", outline([(c.z - 4.6, c.y - 4.3, 3), (c.z + 28.5, c.y - 4.3, 3), (c.z + 28.5, c.y + 4.3, 3), (c.z - 4.6, c.y + 4.3, 3)], 8), 11.3, 30))
    cuts.append(box(5, 13, c.y - 3.4, c.y + 3.4, c.z + 15.5, c.z + 26.5))
    for (pz, py), r in PINS:
        cuts.append(rod("x", (pz, py), r + 0.05, -20, 20, n=36))
    # Bore of the ring, threads of the tube fill it.
    cuts.append(rod("z", (0, 0), 14.1, -190, -170, n=72))
    cuts.append(rod("y", (0, -150), 3.4, -50, -30, n=30))
    # A sunk field on both sides of the well, with the lettering in the left one.
    field = outline([(-19.5, -19.0, 2.5), (-17.4, -66.0, 2.5), (-55.0, -64.4, 2.5), (-55.0, -42.0, 4), (-70.5, -27.0, 4), (-70.5, -19.0, 2.5)], 8)
    for side in (1, -1):
        cuts.append(prism("x", field, *sorted((side * (WELL - SUNK), side * 30))))
    for words, size, pz, py in (("OSK  MODEL 41", 5.0, -44, -26.0), ("CAL. 5.56 x 45", 3.0, -44, -32.4), ("C 004 173", 3.6, -36.5, -58.5)):
        cuts.append(engrave(words, size, 0.18, (WELL - SUNK, py, pz), (0, 0, -1), (0, 1, 0)))
    # The safety's lever points at one word and uncovers the other.
    for word, pz, py in (("SAFE", k[2] - 28.5, k[1]), ("FIRE", k[2] - 11.5, k[1] - 3.4)):
        cuts.append(engrave(word, 3.0, 0.18, (LOW, py, pz), (0, 0, -1), (0, 1, 0)))
    s = s - cuts
    return s.paint("receiver")


def oval(z, y, a, b, n=48):
    return [(z + a * math.cos(2 * math.pi * i / n), y + b * math.sin(2 * math.pi * i / n)) for i in range(n)]


def well_room():
    """Room for the magazine, its mouth widened."""
    plan = lambda g: lift("y", outline([(WELL_IN + g, WELL_Z[0] - g, 2.0 + g), (WELL_IN + g, WELL_Z[1] + g, 2.4 + g), (-WELL_IN - g, WELL_Z[1] + g, 2.4 + g), (-WELL_IN - g, WELL_Z[0] - g, 2.0 + g)], 6), 0)
    rings = []
    for at, g in ((-90, 2.2), (-71.5, 2.2), (-67.0, 0), (5, 0)):
        r = plan(g)
        r[:, 1] = at
        rings.append(r)
    s = stack(rings)
    return s if s.volume() > 0 else type(s)(s.v, [f[::-1] for f in s.f])


PINS = [((d.hammer.pivot[2], d.hammer.pivot[1]), 1.95), ((d.trigger.pivot[2], d.trigger.pivot[1]), 1.95), ((-164.0, -21.5), 3.1), ((2.0, -19.0), 3.1)]


def pins():
    out = []
    for i, ((z, y), r) in enumerate(PINS):
        half = (WELL + 0.05, LOW + 0.05, LOW + 0.7, 13.7)[i]
        end = [(0.0, 0.0), (0.0, r - 0.5), (0.12, r - 0.14), (0.3, r)]
        if i > 1:
            end = [(0.5, 0.0), (0.5, r - 1.5), (0.0, r - 1.2), (0.0, r + 0.5), (0.2, r + 0.75), (0.7, r + 0.75), (0.72, r)]
        s = lathe("x", [(-half + h, w) for h, w in end] + [(half - h, w) for h, w in end[::-1]], (z, y), 56)
        out.append(s.paint("pin" if i < 2 else "small"))
    bx, by, bz = d.stop.pivot
    out.append(rod("z", (bx, by), 1.2, bz - 8.4, bz + 9.0, 0.25, 24).paint("pin"))
    return out
