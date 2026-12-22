"""Magazine body with its base, follower and spring."""
import math

import dims as d
import numpy as np
from frame import leaned, section
from kit import box, outline, prism, rod, stack, tube_along

WALL = d.mag.wall
R = 4.96
FLOOR = 113.0  # where the spring stands, down the tube
LIP_K = d.depth_at(d.mag.top_y)
SQUEEZE = 90.0


def on_round(s):
    """From (x, up, along) of the round under the lips to gun axes."""
    return s.turned("x", -d.TILT).moved(0, d.mag.top_y, d.mag.head_z)


def shell(off, k0, k1):
    """Tube of the magazine grown by `off` from the space the rounds take."""
    rings = []
    ks = [k for k in (k0, 0, LIP_K, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27.6, 34, 60, 85) if k0 <= k <= k1] + [k1]
    for k in ks:
        h = d.half_gap(k - LIP_K) + R + off
        ring = section(h, d.E_REAR - off, d.E_FRONT + off, 2.4 + off, 3.4 + off, 5)
        rings.append(levelled(ring, k))
    return leaned(stack(rings))


def levelled(ring, k):
    return np.array([(x, e, d.level(k, e)) for x, e in ring])


def body():
    above = on_round(box(-20, 20, 0, 40, -60, 60))
    s = (shell(WALL, -4, FLOOR + 1.6) - above) + on_round(rod("z", (0, 0), R + WALL + 0.1, -1.1, 26, n=72))
    s = s - [shell(0.02, -5, FLOOR) - above, on_round(rod("z", (0, 0), R + 0.22, -0.15, 30, n=72))]
    cuts = [on_round(box(-3.55, 3.55, 0, 9, -3, 40))]
    # The front is cut away so a round can climb out.
    cuts.append(on_round(prism("x", outline([(d.mag.lip_front, 12), (d.mag.lip_front, 1.2, 2.5), (d.mag.lip_front + 4.5, -d.mag.front_wall_drop, 3), (50, -d.mag.front_wall_drop + 0.4), (50, 12)], 5), -15, 15)))
    # Way for the ejector, and for the slide stop's tab.
    cuts.append(on_round(box(2.0, 8, 2.6, 9, -3, 3.4)))
    cuts.append(box(4.6, 15, -24.6, -8, -16.5, -2))
    # Window for the catch.
    k = d.depth_at(d.catch.y, d.E_FRONT)
    cuts.append(leaned(box(-6.0, 2.7, d.E_FRONT - 3, d.E_FRONT + 5, k - 2.1, k + 2.9)))
    # Lips taper off under the slide.
    cuts.append(box(-20, 20, -5.8, 5, -90, 0))
    # Holes to count rounds by.
    for k in (44, 62, 80, 98):
        for x in (4.3, -4.3):
            cuts.append(leaned(rod("y", (x, k + (0 if x > 0 else 9)), 1.7, -6, 3, n=28)))
    # Pressed panels in the sides.
    for x in (1, -1):
        w = d.mag.half_width + R + WALL
        lo, hi = (w - 0.32, w + 2) if x > 0 else (-w - 2, -w + 0.32)
        cuts.append(leaned(box(lo, hi, 6.5, 13.0, 31, 104, 0.0)))
        cuts.append(leaned(box(lo, hi, 17.0, 23.5, 31, 104, 0.0)))
    s = s - cuts
    return s.paint("magazine")


def base():
    s = leaned(prism("z", section(11.9, -2.6, 33.6, 7.5, 7.0, 8), FLOOR + 1.3, FLOOR + 8.2, 0.0, 1.3))
    lip = leaned(prism("z", section(12.6, 24, 36.2, 3, 7.0, 6), FLOOR + 3.6, FLOOR + 8.2, 0.9, 1.3))
    s = s + lip
    s = s - [leaned(rod("z", (0, 14), 2.6, FLOOR + 7.4, FLOOR + 12, n=36)), leaned(prism("z", outline([(-11, 6, 1), (11, 6, 1), (11, 7, 0.3), (-11, 7, 0.3)], 2), FLOOR + 7.8, FLOOR + 12))]
    return s.paint("polymer")


def follower_at():
    """(y, z) of the follower's point under the round's head when the magazine is empty."""
    n = (-math.sin(d.TILT), math.cos(d.TILT))
    up = -d.mag.follower_empty_rise
    return d.mag.top_y - n[1] * d.ammo.rim_r + d.DOWN[1] * up, d.mag.head_z - n[0] * d.ammo.rim_r + d.DOWN[0] * up


def follower():
    """In its own axes: x, up from the line the round lies on, along the round."""
    rings = []
    top = LIP_K - d.mag.follower_empty_rise + R / abs(math.cos(d.TILT)) - 0.3
    for k in (top, top + 0.7, top + 3, top + 6, top + 9, top + 12, top + 15.5):
        h = d.half_gap(k - LIP_K) + R - 0.28 - (0.6 if k == top else 0)
        ring = section(h, d.E_REAR + 0.3, d.E_FRONT - 0.9, 2.2, 3.0, 5)
        rings.append(levelled(ring, k))
    s = leaned(stack(rings))
    hollow = []
    for k in (top + 3.0, top + 6, top + 9, top + 12, top + 17):
        h = d.half_gap(k - LIP_K) + R - 1.5
        ring = section(h, d.E_REAR + 1.6, d.E_FRONT - 2.2, 1.6, 2.2, 5)
        hollow.append(levelled(ring, k))
    s = s - leaned(stack(hollow))
    y, z = follower_at()
    s = s.moved(0, -y, -z).turned("x", d.TILT)
    # Level seat for the round, a trough along it, and the shelf that lifts the slide stop.
    s = s - box(-20, 20, 0, 20, -20, 60)
    s = s - rod("z", (0, d.ammo.rim_r - 0.35), d.ammo.rim_r, -5, 40, n=72)
    s = s - box(4.4, 20, d.mag.stop_shelf, 20, 22.5, 60)
    return s.paint("follower")


def spring(squeeze=0.0, turns=10, n=40, wire=0.62):
    """Oval coils standing on the floor, narrower toward the top."""
    long = 104.0 - SQUEEZE * squeeze
    pts = []
    total = turns * n
    for i in range(total + 1):
        s = i / total
        free = FLOOR - 104.0 * s
        w = min(8.6, d.half_gap(free - LIP_K) + R - 1.9)
        a = 2 * math.pi * i / n
        x, e = superellipse(a, w, 12.0)
        k = FLOOR - wire - (long - 2 * wire) * (0.35 * s + 0.65 * smoother(s))
        pts.append((x, e + 14.6, k))
    s = tube_along(pts, wire, 8)
    return leaned(s).paint("spring")


def smoother(s):
    a = 0.1
    if s < a:
        return 0.0
    if s > 1 - a:
        return 1.0
    return (s - a) / (1 - 2 * a)


def superellipse(a, w, h, p=4.0):
    c, s = math.cos(a), math.sin(a)
    r = (abs(c / w) ** p + abs(s / h) ** p) ** (-1 / p)
    return r * c, r * s


def mag_spring():
    return spring(0.0)
