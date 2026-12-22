"""Iron sights on the rail and a small red dot between them."""
import math

import dims as d
from kit import box, lathe, outline, pillow, prism, rod
from receiver import RAIL_TOP

LINE = d.SIGHT_Y
S = {k: 1000 * v[2] for k, v in d.SPEC["grips"]["sights"].items()}


def clamp(z0, z1, top, half=9.0):
    """Foot that grips the rail: a block on it, a jaw under each edge and a cross bolt on the right."""
    side = [(half, top), (12.6, 32.6), (12.6, 29.0), (10.9, 27.6), (9.0, 29.4), (10.75, 30.9), (10.75, 31.5), (8.2, RAIL_TOP + 0.05)]
    s = prism("z", outline([*side, *[(-x, y) for x, y in side[::-1]]], 3), z0, z1, 0.5)
    mid = (z0 + z1) / 2
    s = s + box(-5, 5, 31.3, RAIL_TOP + 1, mid - 2.4, mid + 2.4)
    nut = prism("x", [(mid + 3.6 * math.cos(i * math.pi / 3), 31.4 + 3.6 * math.sin(i * math.pi / 3)) for i in range(6)], -15.4, -12.0, 0.4)
    bolt = lathe("x", [(12.0, 3.0), (13.6, 3.0), (14.2, 2.4)], (mid, 31.4), 32)
    bolt = bolt - box(13.5, 16, 31.0, 31.8, mid - 4, mid + 4)
    return s, nut + rod("x", (mid, 31.4), 1.6, -16.2, -12, 0.3, 24), bolt


def rear():
    z = S["rear"]
    foot, nut, bolt = clamp(z - 9, z + 8, 40.0)
    tower = prism("z", outline([(9.0, 39), (8.6, 58, 5), (-8.6, 58, 5), (-9.0, 39)], 6), z - 3.6, z + 3.6, 0.7) - prism("z", outline([(4.6, 43, 2), (4.6, 54, 2), (-4.6, 54, 2), (-4.6, 43, 2)], 5), z - 9, z + 9)
    # Ears round the ring, open at the top.
    ears = [prism("x", outline([(z - 4.6, 52), (z - 3.4, 70.6, 2.5), (z + 3.4, 70.6, 2.5), (z + 4.6, 52)], 6), *sorted((x * 7.0, x * 9.2)), 0.5) for x in (1, -1)]
    ring = lathe("z", [(z - 1.6, 4.0), (z - 1.1, 4.5), (z + 1.1, 4.5), (z + 1.6, 4.0)], (0, LINE), 48)
    stem = box(-1.8, 1.8, 56, LINE - 3, z - 1.3, z + 1.3, 0.2)
    hole = lathe("z", [(z - 3, 4.0), (z - 0.4, 2.5), (z + 0.4, 2.5), (z + 3, 4.0)], (0, LINE), 40)
    drum = lathe("x", [(-13.4, 3.9), (-12.9, 4.4), (-9.6, 4.4), (-9.6, 2), (-8.0, 2)], (z, 55.5), 40)
    notch = [rod("x", (z + 4.6 * math.cos(2 * math.pi * i / 14), 55.5 + 4.6 * math.sin(2 * math.pi * i / 14)), 0.55, -14, -9.7, n=12) for i in range(14)]
    return ((foot + [tower, *ears]).paint("sight"), ((ring + stem) - hole).paint("small"), (drum - notch).paint("small"), nut.paint("small"), bolt.paint("small"))


def front():
    z = S["front"]
    foot, nut, bolt = clamp(z - 9, z + 8, 40.0)
    ears = []
    for x in (1, -1):
        side = prism("x", outline([(z - 7.5, 38), (z - 4.2, 69.5, 3), (z + 3.2, 69.5, 3), (z + 6.5, 38)], 7), *sorted((x * 6.6, x * 9.0)), 0.5)
        side = side - prism("x", outline([(z - 3.6, 45, 1.6), (z - 2.4, 60, 1.6), (z + 1.6, 60, 1.6), (z + 2.8, 45, 1.6)][::-1], 5), -12, 12)
        ears.append(side)
    deck = box(-7.5, 7.5, 38, 49, z - 4.4, z + 4.4, 0.6)
    post = lathe("y", [(48.5, 3.0), (51.6, 3.0), (52.0, 2.6), (52.0, 1.25), (LINE - 6.5, 1.25), (LINE - 6, 0.95), (LINE, 0.95)], (0, z), 32)
    notch = [box(2.3, 4, 49.6, 53, -0.5, 0.5).turned("y", math.pi / 2 * i).moved(0, 0, z) for i in range(4)]
    return ((foot + [*ears, deck]).paint("sight"), (post - notch).paint("small"), nut.paint("small"), bolt.paint("small"))


DOT = (S["dot"] - 21.0, S["dot"] + 21.0)
WIN = (11.4, 9.4)  # half width and half height of the window


def window(grow, seg=8):
    a, b = WIN[0] + grow, WIN[1] + grow
    return outline([(a, LINE - b, 3.4 + grow), (a, LINE + b, 3.4 + grow), (-a, LINE + b, 3.4 + grow), (-a, LINE - b, 3.4 + grow)], seg)


def dot():
    """Closed box with a window front and rear, on a riser."""
    z0, z1 = DOT
    foot, nut, bolt = clamp(z0 + 9, z1 - 9, 41.0, 10.0)
    riser = prism("z", outline([(10.0, 40), (9.4, 53), (-9.4, 53), (-10.0, 40)], 4), z0 + 7, z1 - 7, 0.8) - [prism("x", outline([(z0 + 14, 43.5, 2), (z1 - 14, 43.5, 2), (z1 - 17, 49, 2), (z0 + 17, 49, 2)], 5), -20, 20)]
    shell = outline([(14.6, 52.0, 3.0), (15.4, LINE - 4, 8), (14.8, LINE + 13.0, 5.0), (-14.8, LINE + 13.0, 5.0), (-15.4, LINE - 4, 8), (-14.6, 52.0, 3.0)], 10)
    body = prism("z", shell, z0, z1, 1.1)
    # Hoods lean forward over the glass.
    body = body - [prism("x", [(z1 - 5.0, 40), (z1 + 9, 40), (z1 + 9, LINE + 20)], -30, 30), prism("x", [(z0 + 3.0, 40), (z0 - 9, 40), (z0 - 9, LINE + 26)], -30, 30)]
    body = body - [prism("z", window(0), z0 - 1, z1 + 1), prism("z", window(0.8), z0 + 5.2, z1 - 5.2)]
    # Pockets that thin the walls, and a seat for the cap of the cell.
    for x in (1, -1):
        body = body - prism("x", outline([(z0 + 9.5, LINE + 1.5, 2), (z1 - 11, LINE + 1.5, 2), (z1 - 9.5, LINE + 7.5, 2), (z0 + 9.5, LINE + 7.5, 2)], 5), *sorted((x * 14.3, x * 30)))
    cap = lathe("x", [(-18.6, 6.6), (-18.1, 7.2), (-14.0, 7.2)], (S["dot"] - 5, LINE - 7.2), 56)
    knurl = [rod("x", (S["dot"] - 5 + 7.5 * math.cos(2 * math.pi * i / 22), LINE - 7.2 + 7.5 * math.sin(2 * math.pi * i / 22)), 0.55, -18.2, -15.2, n=10) for i in range(22)]
    cap = cap - [*knurl, box(-20, -17.7, LINE - 7.9, LINE - 6.5, S["dot"] - 11, S["dot"] + 1)]
    keys = [pillow([(S["dot"] + dz + 3.6 * math.cos(t), LINE - 6.6 + 3.6 * math.sin(t)) for t in arc_angles(32)], 14.2, 16.6, 0.8) for dz in (-6.5, 4.0)]
    lamp = prism("z", outline([(3.0, LINE - 10.6), (2.2, LINE - 7.4, 0.8), (-2.2, LINE - 7.4, 0.8), (-3.0, LINE - 10.6)], 3), z0 + 9, z0 + 14, 0.4)
    screws = [lathe("y", [(LINE + 12.4, 2.3), (LINE + 13.3, 2.3), (LINE + 13.5, 2.0)], (x, S["dot"] + 9), 28) - box(x - 0.4, x + 0.4, LINE + 13.0, LINE + 15, S["dot"] + 5, S["dot"] + 13) for x in (7.5,)]
    out = [(body + [riser, foot, lamp]).paint("optic"), cap.paint("optic"), nut.paint("small"), bolt.paint("small")]
    return tuple(out + [k.paint("rubber") for k in keys] + [s.paint("small") for s in screws])


def arc_angles(n):
    return [2 * math.pi * i / n for i in range(n)]


def glass():
    """Panes of the red dot, a node of their own so they can be drawn as glass."""
    z0, z1 = DOT
    lean = 0.16
    front = prism("z", window(0.5), -0.8, 0.8).moved(0, -LINE).turned("x", -lean).moved(0, LINE, z1 - 7.5)
    back = prism("z", window(0.5), -0.6, 0.6).moved(0, 0, z0 + 6.4)
    return front.paint("glass"), back.paint("glass")
