"""The slide with its sights, extractor and firing pin."""
import math

import dims as d
from kit import arc, box, engrave, hull, inset, lathe, outline, prism, rod

S = d.slide
W = S.width / 2
TOP = S.y_top
BOT = S.y_bottom
UNDER = -5.1  # underside of the breech block beside the pickup rail
TUNNEL = 7.9  # roof over the barrel ahead of the port


def block_outline(grow=0.0, drop=0.0):
    """Section of the barrel's chamber block, also the shape its way through the slide takes."""
    p = outline([(8.5, -4.0, 1.5), (8.5, 4.6, 2.0), (4.4, 9.2, 1.6), (-4.4, 9.2, 1.6), (-8.5, 4.6, 2.0), (-8.5, -4.0, 1.5)], 5)
    p = inset(p, -grow) if grow else p
    return [(x, y - drop) for x, y in p]


def slide():
    outer = outline([(W, BOT, 0.5), (W, 4.2, 5.0), (6.0, TOP, 2.2), (-6.0, TOP, 2.2), (-W, 4.2, 5.0), (-W, BOT, 0.5)], 20)
    body = prism("z", outer, S.z_rear, S.z_front, 0.7, 1.6)
    # Nose tab that carries the front of the recoil spring.
    tab = rod("z", (0, d.spring.y), 6.4, 103.0, S.z_front, 0.8)
    body = body + [tab, box(-5.2, 5.2, d.spring.y, -6.0, 103.0, S.z_front - 0.8)]

    cuts = []
    # Ways for the barrel block at rest and, ahead of the port, once it has dropped.
    cuts.append(prism("z", hull(block_outline(0.15) + [(-8.65, -20), (8.65, -20)]), 0.0, 33.5))
    cuts.append(prism("z", hull(block_outline(0.15, 9.35 - TUNNEL) + [(-8.65, -20), (8.65, -20)]), 33.4, 103.0))
    # Bushing, relieved below for the barrel's tilt.
    cuts.append(lathe("z", [(100, 7.36), (S.z_front - 0.7, 7.36), (S.z_front + 0.1, 8.1)], n=72))
    cuts.append(prism("z", arc(0, -1.45, 6.95, 0, 2 * math.pi, 64)[:-1], 100, S.z_front + 1))
    cuts.append(lathe("z", [(98, 3.35), (S.z_front - 0.5, 3.35), (S.z_front + 0.1, 4.0)], (0, d.spring.y), 40))
    # Space between the walls under the breech block, and the rail that strips rounds.
    cuts.append(box(-9.6, 9.6, -20, UNDER, S.z_rear - 1, 0.1))
    cuts.append(box(-9.6, 9.6, -20, -8.3, -1, 103.0))
    # Rail grooves.
    for x0, x1 in ((9.0, 11.35), (-11.35, -9.0)):
        cuts.append(box(x0, x1, -11.9, -9.9, S.z_rear - 1, 103.0))
    # Port. The front edge is cut back at a slope, as a cutter leaves it.
    z0, z1 = d.port.z_rear, d.port.z_front
    cuts.append(box(-20, d.port.x_top, d.port.y_low, 20, 0.0, z1))
    cuts.append(box(-20, -8.0, d.port.y_low, 20, z0, 3))
    cuts.append(prism("x", [(z1 - 0.1, 9.0), (z1 - 0.1, 30), (z1 + 8, 30)], -20, d.port.x_top))
    # Notch for the slide stop, and the slot its catch rides in.
    n = d.stop
    cuts.append(prism("x", outline([(n.notch_z, -14), (n.notch_z + n.notch_len, -14), (n.notch_z + n.notch_len, -10.9, 1.2), (n.notch_z, -10.9, 0.3)], 4), 8.8, 15))
    # Cocking serrations.
    for i in range(11):
        z = -55.5 + 2.15 * i
        groove = [(z - 0.62, 0), (z - 0.18, -0.8), (z + 0.42, -0.8), (z + 0.62, 0)]
        for side in (1, -1):
            g = prism("y", [(side * (W + b + 0.02), a) for a, b in groove] + [(side * (W + 1), groove[-1][0]), (side * (W + 1), groove[0][0])], -10.6, 14)
            cuts.append(g.turned("x", -0.17, (0, -2, z)))
    # A shorter set on the slimmed nose, and the maker's line on the left.
    for i in range(6):
        z = 82.0 + 2.15 * i
        for side in (1, -1):
            w = W - 1.1
            g = prism("y", [(side * (w + b + 0.02), z + a) for a, b in ((-0.62, 0), (-0.18, -0.8), (0.42, -0.8), (0.62, 0))] + [(side * (w + 1), z + 0.62), (side * (w + 1), z - 0.62)], -11.4, -4.2)
            cuts.append(g.turned("x", -0.17, (0, -8, z)))
    for words, size, z, y in (("OSK  MODEL 26", 4.4, 14.0, -2.6), ("CAL. 9 x 19", 2.5, 14.0, -6.6)):
        cuts.append(engrave(words, size, 0.16, (W, y, z), (0, 0, -1), (0, 1, 0)))
    # Glare lines along the top.
    for x in (-3.2, -1.6, 0, 1.6, 3.2):
        for lo, hi in ((36.5, 96), (-40, -3.5)):
            if lo < 0 or x > -9:
                cuts.append(prism("z", [(x - 0.36, TOP + 0.2), (x, TOP - 0.38), (x + 0.36, TOP + 0.2)], lo, hi))
    # Flats that slim the nose, running out in a radius.
    for side in (1, -1):
        cuts.append(prism("y", outline([(side * (W - 1.1), 47, 0), (side * (W + 6), 47 - 9, 0), (side * (W + 6), 120, 0), (side * (W - 1.1), 120, 0)], 6), -20, -3.4))
    # Firing pin tunnel and its plate.
    cuts.append(lathe("z", [(-61, 2.15), (-57.6, 2.15), (-57.5, 3.1), (-6, 3.1), (-5, 1.0), (1, 1.0)], n=32))
    ring = outline([(-4.6, -7.0, 0.8), (4.6, -7.0, 0.8), (4.6, 5.4, 0.8), (-4.6, 5.4, 0.8)], 3)
    cuts.append(prism("z", ring, -61, -59.65) - prism("z", inset(ring, 0.18), -62, -58))
    # Extractor bed.
    y = d.claw.y
    cuts.append(box(-20, -8.9, y - 2.95, y + 2.95, -28.6, 0.4))
    cuts.append(box(-20, -4.0, y - 2.95, y + 2.95, -4.6, 0.4))
    cuts.append(rod("y", (-10.9, d.claw.pivot[2]), 1.05, -20, 20, n=24))
    # Recess that wraps the case head.
    cuts.append(rod("z", (0, 0), 5.35, -0.02, 6, n=64) & box(-6, 6, -8.4, 6, -1, 6))
    s = body - cuts

    # Guide lips round the case head at the left and over the ejector slot.
    lip = (prism("z", block_outline(0.05), -1, 1.5, 0.4) & box(5.5, 9, -5.5, 5.5, -2, 3))
    s = s + lip
    rail = box(-3.2, 2.35, -8.3, UNDER + 1, -42.5, 0.0) - rod("z", (0, 0), 5.0, 0, 1)
    lug = prism("x", outline([(S.z_rear, UNDER + 1), (S.z_rear, S.channel_y, 1.5), (-42, S.channel_y, 1.0), (-40, -8.3), (-40, UNDER + 1)], 3), -3.9, 3.9)
    s = s + [rail, lug]
    s = s - box(2.35, 4.75, -12, -4.9, -51, 3)
    return s.paint("slide")


def sights():
    base = TOP - 0.7
    rear = prism("x", outline([(-52, base), (-42.5, base), (-42.5, 14.5, 1.0), (-45.5, 17.4, 0.6), (-51.2, 17.4, 0.3)], 3), -9.2, 9.2, 0.8)
    rear = rear - [prism("z", outline([(-1.75, 13.6, 0.2), (1.75, 13.6, 0.2), (1.9, 19), (-1.9, 19)], 2), -60, -40)]
    rear = rear - [rod("z", (x, 15.4), 1.0, -60, -51.0, n=28) for x in (-4.6, 4.6)]
    front = prism("x", outline([(97.5, base), (107.5, base), (107.5, 13.2, 1), (104.5, 17.0, 0.8), (101.2, 17.0, 0.3)], 3), -1.7, 1.7, 0.2)
    front = front - rod("z", (0, 15.2), 0.95, 95, 100.9, n=28)
    dots = [rod("z", (x, 15.4), 0.98, -51.4, -51.2, n=28) for x in (-4.6, 4.6)]
    return rear.paint("sight"), front.paint("sight"), [s.paint("white") for s in dots]


def extractor():
    """Bar in the slide's right side. Its claw reaches round the rim ahead of the breech face."""
    e = d.claw
    y0, y1 = e.y - 2.6, e.y + 2.6
    tip, back, front = e.x_free, e.hook_z, e.hook_z + e.hook_len
    plan = [(-W + 0.05, -28.2), (-W + 0.05, -1.5), (-W + 0.9, 2.2), (-9.4, front + 0.4), (tip - 1.2, front + 0.35), (tip, front - 0.7), (tip, back), (-6.4, back),
            (-6.9, back - 0.5), (-7.2, -3.8), (-9.1, -4.4), (-9.1, e.pivot[2]), (-9.6, -28.2)]
    s = prism("y", plan[::-1], y0, y1, 0.25)
    # The claw's edge follows the bottom of the case groove.
    s = s - rod("z", (0, 0), d.ammo.groove_r - 0.05, -10, 10, n=72)
    s = s - rod("y", (-10.9, e.pivot[2]), 1.03, y0 - 6, y1 + 6, n=24)
    pin = rod("y", (-10.9, e.pivot[2]), 1.0, y0 - 6, 5.9, 0.2, 24)
    return s.paint("small"), pin.paint("pin")


def firing_pin():
    p = d.pin
    z1 = 0.0
    z0 = z1 - p.length
    return lathe("z", [(z0, 1.5), (z0 + 0.4, 1.95), (z0 + 4, 1.95), (z0 + 4.4, 2.9), (-8, 2.9), (-7, 0.8), (-0.8, 0.8), (-0.25, 0.6), (0, 0)], n=32).paint("pin")
