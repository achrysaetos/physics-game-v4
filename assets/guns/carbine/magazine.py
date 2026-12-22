"""Curved magazine of thirty rounds: body, floor plate, follower and spring."""
import math

import dims as d
import numpy as np
from kit import Solid, box, outline, prism, rod, section, stack, superellipse, tube_along

WALL = 1.25
R = d.ammo.body_r
A = d.ammo
END = d.END
TOP = 4.5  # how far the lips stand above the line the rounds under them lie on


def bent(s):
    """From (x, forward of the head line, depth down the tube) to gun axes."""

    def f(v):
        out = np.empty_like(v)
        out[:, 0] = v[:, 0]
        for i, (e, k) in enumerate(v[:, 1:]):
            out[i, 2], out[i, 1] = d.in_tube(e, k)
        return out

    return s.mapped(f)


def depths(k0, k1, every=5.0):
    n = max(1, math.ceil((k1 - k0) / every))
    return [k0 + (k1 - k0) * i / n for i in range(n + 1)]


def tube(off, k0, k1, r0=2.6, r1=3.6, ease=0.0):
    rings = [np.array([(x, e, k) for x, e in section(d.HALF + off, d.E_REAR - off, d.E_FRONT + off, r0 + off, r1 + off, 6)]) for k in depths(k0, k1)]
    if ease:
        rings[-1] = np.array([(x, e, k1) for x, e in section(d.HALF + off + ease, d.E_REAR - off - ease, d.E_FRONT + off + ease, r0 + off, r1 + off, 6)])
    return bent(stack(rings))


def on_round(s):
    """From (x, up, along) of the round under the lips to gun axes."""
    return s.moved(0, d.mag.top_y, d.mag.head_z)


def body():
    s = tube(WALL, -TOP, END + 1.0)
    # Stouter below the well, where the hand takes it.
    s = s + tube(WALL + 1.1, 66.5, END + 1.0, 2.6, 3.6)
    inside = [tube(0.0, -TOP - 1, END, 0.8, 3.6)]
    s = s - inside
    # Lips: the wall closes over the top rounds.
    lips = []
    for x in (1, -1):
        bore = rod("z", (x * d.mag.half_width, 0), R + 0.12, -3, 70, n=64)
        roof = box(*sorted((x * 5.9, x * (d.HALF + WALL))), 0.6, TOP, d.E_REAR - WALL, d.mag.lip_front, 0.25)
        lips.append(on_round(roof - bore))
    s = s + lips
    cuts = []
    # The front is cut away so a round can climb out.
    f = d.mag.lip_front
    cuts.append(on_round(prism("x", outline([(f, 12), (f, 0.0, 2.5), (f + 5.5, -d.mag.front_wall_drop, 3), (80, -d.mag.front_wall_drop + 0.4), (80, 12)], 5), -15, 15)))
    # Rear wall: open for the bolt's lugs, and at the left for the finger of the bolt catch.
    cuts.append(on_round(box(-6.6, 6.6, -1.4, 12, -6, 2.4)))
    cuts.append(on_round(box(1.6, 8.7, -14.5, 12, -6, 0.5)))
    cuts.append(on_round(box(1.6, 12, -5.0, 12, -6, 0.6)))
    # Notch for the catch.
    z, y = d.catch.z + 21.0, d.catch.y
    cuts.append(box(d.HALF - 0.6, 30, y - 3.7, y + 3.4, z - 5.2, z + 5.2))
    # Ribs across the lower half, pressed out in a chequer on both faces.
    for side in (1, -1):
        w = d.HALF + WALL + 1.1
        lo, hi = sorted((side * (w - 0.55), side * (w + 4)))
        for i in range(9):
            k = 70.0 + 11.4 * i
            for e0, e1 in ((4.5, 27.5), (30.5, 53.5)):
                cuts.append(on_side(prism("x", outline([(e0, k, 1.6), (e1, k, 1.6), (e1, k + 7.6, 1.6), (e0, k + 7.6, 1.6)], 4), lo, hi)))
        w = d.HALF + WALL
        lo, hi = sorted((side * (w - 0.35), side * (w + 0.9)))
        for e0, e1 in ((8.0, 14.0), (22.0, 28.0), (36.0, 42.0)):
            cuts.append(on_side(prism("x", outline([(e0, 4.0, 2.4), (e1, 4.0, 2.4), (e1, 58.0, 2.4), (e0, 58.0, 2.4)], 5), lo, hi)))
    # Grooves over the front and back edges for the fingers.
    for i in range(8):
        k = 75.7 + 11.4 * i
        for e in (d.E_REAR - WALL - 1.1, d.E_FRONT + WALL + 1.1):
            cuts.append(on_side(rod("x", (e, k), 1.0, -20, 20, n=16)))
    return (s - cuts).paint("furniture")


def on_side(s):
    """Something made along x, its outline (forward, depth), into the bent tube."""
    return bent(Solid(s.v[:, [0, 2, 1]], [f[::-1] for f in s.f], s.m))


def base():
    ring = lambda g, k: np.array([(x, e, k) for x, e in section(d.HALF + WALL + g, d.E_REAR - WALL - g, d.E_FRONT + WALL + g, 4.5, 6.0, 8)])
    s = bent(stack([ring(1.6, END + 0.2), ring(2.4, END + 1.2), ring(2.6, END + 6.5), ring(1.0, END + 8.2)]))
    s = s - [on_side(prism("x", outline([(20, END + 3.0, 1), (38, END + 3.0, 1), (38, END + 4.6, 0.7), (20, END + 4.6, 0.7)], 3), a, b)) for a, b in ((-30, -d.HALF - WALL - 1.9), (d.HALF + WALL + 1.9, 30))]
    return s.paint("rubber")


def follower_at():
    """(y, z) of the follower's own zero when the magazine is empty."""
    z, y, _ = d.place(-d.mag.follower_empty_rise)
    return y, z


def follower():
    """In its own axes: a line of round heads at 0, up, along the round."""
    top = section(d.HALF - 0.45, 0.4, d.E_FRONT - 1.2, 2.2, 3.0, 5)
    low = [(x * 0.94, e) for x, e in section(d.HALF - 0.45, 3.0, d.E_FRONT - 4.0, 2.2, 3.0, 5)]
    rings = [np.array([(x, y, e) for x, e in (top if y > -14 else low)]) for y in (-22.0, -14.1, -13.9, -R + 3.4)]
    s = stack(rings)
    s = s if s.volume() > 0 else type(s)(s.v, [f[::-1] for f in s.f])
    # Lug that lifts the bolt catch, close along the back wall.
    s = s + box(4.6, 7.8, -9.0, -2.0, -0.4, 1.5, 0.15)
    # One round's bed on the left, a raised shoulder on the right for the round beside it, a shelf for the bolt catch behind.
    s = s - rod("z", (d.mag.half_width, 0), R + 0.1, -5, 70, n=64)
    s = s - box(-0.2, 20, -R + 1.2, 10, -5, 70)
    s = s - box(-20, -7.4, -R + 1.0, 10, -5, 70)
    s = s - prism("x", [(36, 6), (70, 6), (70, -9)], -20, 20)
    s = s - box(-7.0, 7.0, -30, -9.5, 7.0, 49.0)
    return s.paint("follower")


def spring(squeeze=0.0, turns=11, n=40, wire=0.7):
    """Oval coils along the bent tube, from its floor to the follower."""
    slack = END - 12.0
    long = slack - squeeze * d.mag.spring_travel
    pts = []
    total = turns * n
    for i in range(total + 1):
        s = i / total
        x, e = superellipse(2 * math.pi * i / n, d.HALF - 1.6, 24.5)
        k = END - wire - (long - 2 * wire) * (0.25 * s + 0.75 * smoother(s))
        z, y = d.in_tube(e + 28.5, k)
        pts.append((x, y, z))
    return tube_along(pts, wire, 8).paint("spring")


def smoother(s, a=0.09):
    return min(max((s - a) / (1 - 2 * a), 0.0), 1.0)
