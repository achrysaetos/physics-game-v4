"""Frame, its pins and screws, and the grip panels."""
import math

import dims as d
import numpy as np
from slide import hull
from kit import Solid, box, engrave, lathe, outline, prism, rod, stack

HALF = 12.9
DECK = -13.25
FRONT, BACK = 33.4, -18.6  # straps, forward of the magazine's origin line
END = 113.5
NOSE = 102.3
CORE = 12.1


def leaned(s):
    """From (x, forward of the magazine line, down the magazine) to gun axes."""
    o = d.mag.origin

    def f(v):
        e, k = v[:, 1], v[:, 2]
        return np.column_stack([v[:, 0], o[1] + d.DOWN[1] * k + d.ACROSS[1] * e, o[2] + d.DOWN[0] * k + d.ACROSS[0] * e])

    return s.mapped(f)


def section(half, e0, e1, r0, r1, seg=8):
    return outline([(half, e0, r0), (half, e1, r1), (-half, e1, r1), (-half, e0, r0)], seg)


def well(grow=0.35):
    """Room for the magazine, following its taper."""
    rings = []
    for k in [-14, 0, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 27.4, 34, 60, 85, 108.5, 114.5]:
        h = d.half_gap(k - 5.9) + 4.96 + 0.9 + grow
        flare = 1.3 if k > 114 else 0
        ring = section(h + flare, d.E_REAR - 0.9 - grow - flare, d.E_FRONT + 0.9 + grow + flare * 0.6, 3.2, 4.2, 6)
        rings.append(np.array([(x, e, d.level(k, e)) for x, e in ring]))
    return leaned(stack(rings))


def back(k):
    """Rear outline of the grip: backstrap, the hollow for the web of the hand, the tang."""
    web, r = 34.6, 13.0
    if k <= web - 1.4:
        return BACK - 15.4
    if k <= web:
        return BACK - 15.4 + 1.4 - math.sqrt(max(1.4 ** 2 - (k - web + 1.4) ** 2, 0))
    if k >= web + r:
        return BACK
    return BACK - r + math.sqrt(r * r - (web + r - k) ** 2)


def grip_block():
    ks = [2.0, 18, 24, 30, 33.2, 33.6, 34.0, 34.3, 34.5, 34.6] + [34.6 + 13 * (1 - math.cos(a * math.pi / 28)) for a in range(1, 15)] + [52, 60, END - 0.9, END]
    rings = []
    for k in ks:
        half = CORE + (HALF - CORE) * smooth((46 - k) / 18)
        e = back(k)
        in_ = 0.9 if k == END else 0.0
        r = 9.5 + 2.2 * smooth((BACK - e) / 12)
        ring = section(half - in_, e + in_, FRONT - in_, r - in_, 8.5 - in_, 10)
        rings.append(np.column_stack([np.array(ring), np.full(len(ring), k)]))
    return leaned(stack(rings)) & box(-20, 20, -140, DECK, -120, 20)


def strut_sweep(half, lo, hi):
    """Room for a strip along the strut, from lo to hi below its pin, over the hammer's swing."""
    out = []
    for i in range(9):
        a = d.SPEC["hammer"]["max"] * i / 8
        w = d.strut_way(a)
        z, y = d.strut_pin(a)
        c, s = math.cos(w), math.sin(w)
        out += [(d.hammer.pivot[2] + z + c * t + s * o, d.hammer.pivot[1] + y + s * t - c * o) for t in (lo, hi) for o in (-half, half)]
    return hull(out)


def frame():
    side = [(-45, DECK, 0), (-45, -40, 0), (-24, -40, 0), (-20.4, -54.5, 5), (-5, -63.4, 17), (2, -63.4, 0), (2, -35.0, 0), (26, -35.0, 9), (46, -28.6, 12), (54, -25.6, 8), (NOSE, -25.6, 2.5), (NOSE, DECK, 0)]
    w = [(HALF, DECK, 0.3), (HALF, -23.6, 2.2), (11.3, -45, 16), (5.6, -60, 12), (5.6, -62.3, 0), (4.5, -63.4, 0)]
    front = outline(w + [(-x, y, r) for x, y, r in w[::-1]], 8)
    body = prism("x", outline(side, 10), -HALF, HALF) & prism("z", front, -70, 110)
    guard_out = outline([(-22, -40), (-19.4, -52.5, 5), (-5, -63.4, 17), (45.4, -63.4, 13), (48.2, -24, 0), (-14, -24)], 12)
    guard = prism("x", guard_out, -5.6, 5.6, 1.1)
    hole = outline([(-9.2, -35.2, 3), (-9.2, -60.0, 15), (42.2, -60.0, 11), (44.3, -29.6, 5), (27, -35.2, 9)], 12)
    s = body + [grip_block(), guard]
    s = s - prism("x", hole, -20, 20)
    s = s - prism("x", outline([(-61.2, 9), (-61.2, -15.5, 1.5), (-65.5, -21.6, 10), (-95, -26.6), (-95, 9)], 8), -20, 20)

    # Rails the slide runs on.
    rails = []
    for x in (1, -1):
        for lo, hi, top in ((-60.4, -10.2, -8.8), (24.5, 57, -9.9)):
            a, b = sorted((x * 7.5, x * 9.35))
            rails.append(box(a, b, DECK - 1.2, top, lo, hi, 0.0))
            a, b = sorted((x * 9.0, x * 11.15))
            rails.append(box(a, b, -11.7, -10.1, lo, hi, 0.0))
    s = s + rails

    cuts = [well()]
    # Hammer, strut and mainspring.
    cuts.append(prism("x", outline([(-48.5, 5), (-48.5, -36, 2), (-60, -45.5, 2), (-65.8, -38, 2), (-66.6, -32.7, 2), (-73.0, -29.0, 2), (-90, -24.5), (-90, 5)], 4), -4.3, 4.3))
    cuts.append(prism("x", strut_sweep(3.75, 8.5, 52), -3.75, 3.75))
    cuts.append(prism("x", strut_sweep(3.1, -3.1, 14), -2.9, 2.9))
    # Sear, and the tab the bar pulls.
    z, y = d.sear.pivot[2], d.sear.pivot[1]
    cuts.append(prism("x", outline([(z - 3.2, y - 3.6, 1.5), (z + 4, y - 3.6, 1.5), (-50.0, y - 0.6, 1), (-50.0, -30, 1), (z - 3.2, -30, 1)], 4), -4.1, 4.1))
    cuts.append(prism("x", outline([(z - 3.0, y - 3.0, 1.5), (z + 3.4, y - 3.0, 1.5), (z + 9.0, -22, 1), (z - 2.0, -22, 1)], 4), -10.2, -3))
    # Barrel foot, guide rod and spring.
    cuts.append(box(-4.95, 4.95, -23.8, 5, -7.2, 22.0))
    cuts.append(rod("z", (0, d.spring.y), 6.75, 22.0, 110, n=56))
    cuts.append(box(-6.75, 6.75, d.spring.y, 5, 22.0, 110))
    # Trigger, its bar, and the way for the bar's pin.
    cuts.append(box(-5.2, 5.2, -40, -22, 9.6, 25.6))
    cuts.append(prism("x", outline([(29.0, -24.6, 4), (29.0, -14.2, 1), (4, -14.2, 4), (-34, -14.2), (-62, -14.2), (-62, -30.8), (-50.5, -30.8, 2), (-47, -28.4, 3), (4, -24.0, 6)][::-1], 5), -14, -10.6))
    cuts.append(prism("x", outline([(11.6, -34.4, 3), (22.4, -34.4, 3), (30.0, -14.2, 3), (12.6, -14.2, 1)], 5), -11, -7.9))
    cuts.append(rod("x", (d.trigger.pivot[2], d.trigger.pivot[1]), 4.4, -11, -4, n=36))
    cuts.append(box(-11, -4, -31, -16.0, -62.5, -49.8))
    cuts.append(box(-14, -10.6, -17, -12.6, -62.5, -49))
    cuts.append(rod("y", (-10.8, d.disc.z), 1.45, -22, -12.6, n=20))
    # Slide stop: pin, catch, follower tab.
    p = d.stop.pivot
    cuts.append(rod("x", (p[2], p[1]), 2.55, -8.5, 15, n=40))
    cuts.append(box(9.7, 15, -19, -10, d.stop.catch_z - 0.4, d.stop.catch_z + 5.8))
    cuts.append(box(5.4, 13.3, -21.6, -14.4, d.stop.tab_z - 2.0, d.stop.tab_z + 2.0))
    # Magazine catch.
    c = d.catch
    cuts.append(rod("x", (c.z, c.y), 3.95, 10.0, 20, n=44))
    cuts.append(rod("x", (c.z, c.y), 2.6, -20, 12, n=32))
    cuts.append(box(-6.2, 6.2, c.y - 3.9, c.y + 2.6, -25, c.z + 0.8))
    for (z, y), r, lo, hi in PINS:
        cuts.append(rod("x", (z, y), r + 0.04, lo - 0.3, hi + 0.3, n=32))
    # Lever and hammer pins.
    k = d.decock.pivot
    cuts.append(rod("x", (k[2], k[1]), 2.7, 9, 20, n=36))
    # Accessory slots under the nose.
    for x in (1, -1):
        cuts.append(prism("z", outline([(x * 14, -18.4), (x * 14, -22.0), (x * 11.2, -20.9, 0.3), (x * 11.2, -19.5, 0.3)][::x], 2), 58, 104))
    cuts.append(prism("x", outline([(72, -27), (72, -23.6, 0.5), (77.2, -23.6, 0.5), (77.2, -27)], 3), -20, 20))
    # Grip lines on the straps.
    for i in range(-5, 6):
        x = 1.45 * i
        for e, up in ((FRONT, 1), (BACK, -1)):
            drop = 0.0 if abs(x) < 3.2 else (8.5 if up > 0 else 9.5) - math.sqrt((8.5 if up > 0 else 9.5) ** 2 - (abs(x) - (CORE - (8.5 if up > 0 else 9.5))) ** 2) if abs(x) > CORE - (8.5 if up > 0 else 9.5) else 0.0
            y = e - up * drop
            g = prism("z", [(x - 0.42, y + up * 0.2), (x, y - up * 0.42), (x + 0.42, y + up * 0.2)][::up], 46, 106)
            cuts.append(leaned(g))
    cuts.append(engrave("K 20417", 3.7, 0.16, (-HALF, -16.0, 47), (0, 0, 1), (0, 1, 0)))
    cuts.append(box(7.0, 12, -15, -5, d.stop.catch_z - 0.4, d.stop.catch_z + 5.8))
    s = s - cuts
    return s.paint("frame")


PINS = [((q.pivot[2], q.pivot[1]), r, lo, hi) for q, r, lo, hi in ((d.trigger, 1.55, -12.7, 12.7), (d.hammer, 2.0, -10.3, 12.6), (d.sear, 1.5, -10.6, 10.6))]


def pins():
    out = []
    for (z, y), r, lo, hi in PINS:
        out.append(lathe("x", [(lo - 0.15, 0), (lo - 0.15, r * 0.4), (lo, r - 0.25), (lo + 0.25, r), (hi - 0.25, r), (hi, r - 0.25), (hi + 0.15, r * 0.4), (hi + 0.15, 0)], (z, y), 32).paint("pin"))
    return out


# ---------- grip panels ----------

SCREWS = ((10.0, 46.0), (6.0, 99.5))


def panel_edge(u, v):
    """(e, k) of the panel's plan for u, v in 0..1: front to back, top to bottom."""
    e = -9.6 + 36.6 * u
    # Upper edge follows the levers, close to level in the gun.
    top = 30.2 + (12.0 - e) * 0.29 - 1.4 * math.cos((u - 0.5) * 3)
    k = top + (108.5 - top) * v
    e += 1.6 * math.sin(math.pi * v) * (1 - u) * -1.0
    return e, k


def panel(side):
    """Outer face as a height field over the frame, thick in the middle, thin at the rims."""
    nu, nv = 40, 78
    r = 6.0
    pts = np.zeros((nv + 1, nu + 1, 3))
    rim = np.zeros((nv + 1, nu + 1))
    for j in range(nv + 1):
        for i in range(nu + 1):
            u, v = i / nu, j / nv
            # Round the plan's corners by pulling the grid onto a rounded rectangle.
            w, h = 36.6, 77.0
            x, y = (u - 0.5) * w, (v - 0.5) * h
            x, y = rounded(x, y, w / 2, h / 2, r)
            u2, v2 = x / w + 0.5, y / h + 0.5
            e, k = panel_edge(u2, v2)
            m = edge_distance(x, y, w / 2, h / 2, r)
            t = 1.35 + 2.75 * smooth(m / 11.0) + 0.55 * math.exp(-((v2 - 0.42) / 0.28) ** 2) * smooth(m / 14)
            t -= 0.55 * (1 - min(m / 0.55, 1)) ** 2
            pts[j, i] = (CORE + t, e, k)
            rim[j, i] = m
    n = (nu + 1) * (nv + 1)
    idx = lambda j, i: j * (nu + 1) + i
    top = pts.reshape(-1, 3)
    faces = [(idx(j, i), idx(j, i + 1), idx(j + 1, i + 1), idx(j + 1, i)) for j in range(nv) for i in range(nu)]
    loop = [idx(0, i) for i in range(nu + 1)] + [idx(j, nu) for j in range(1, nv + 1)] + [idx(nv, i) for i in range(nu - 1, -1, -1)] + [idx(j, 0) for j in range(nv - 1, 0, -1)]
    low = top[loop].copy()
    low[:, 0] = CORE + 0.02
    v = np.concatenate([top, low])
    m = len(loop)
    for a in range(m):
        b = (a + 1) % m
        faces.append((loop[b], loop[a], n + a, n + b))
    faces.append(tuple(n + a for a in range(m))[::-1])
    s = Solid(v, faces)
    if s.volume() < 0:
        s = Solid(v, [f[::-1] for f in faces])
    for e, k in SCREWS:
        hole = lathe("x", [(CORE - 1, 3.35), (30, 3.35)], n=40)
        s = s - turned_in(hole, e, k)
    s = leaned(s).paint("grip")
    return s if side > 0 else s.mirrored()


def turned_in(s, e, k):
    """A thing made along x at (z, y) = 0 moved to panel coordinates (x, e, k)."""
    return Solid(np.column_stack([s.v[:, 0], s.v[:, 1] + e, s.v[:, 2] + k]), s.f, s.m)


def screws(side):
    out = []
    for (e, k), a in zip(SCREWS, (0.5, 1.9)):
        top = CORE + 2.7
        head = lathe("x", [(CORE - 1, 2.0), (CORE + 0.4, 2.0), (CORE + 0.41, 3.15), (top - 0.6, 3.15), (top, 2.7)], n=44)
        socket = prism("x", [(1.45 * math.cos(a + i * math.pi / 3), 1.45 * math.sin(a + i * math.pi / 3)) for i in range(6)], top - 1.5, top + 1)
        s = leaned(turned_in(head - socket, e, k)).paint("pin")
        out.append(s if side > 0 else s.mirrored())
    return out


def smooth(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


def rounded(x, y, a, b, r):
    """Pull a point of the box a, b onto the box with corners of radius r."""
    cx, cy = abs(x) - (a - r), abs(y) - (b - r)
    if cx <= 0 or cy <= 0:
        return x, y
    m = max(cx, cy)
    h = math.hypot(cx, cy)
    return math.copysign(a - r + cx * m / h, x), math.copysign(b - r + cy * m / h, y)


def edge_distance(x, y, a, b, r):
    cx, cy = abs(x) - (a - r), abs(y) - (b - r)
    if cx > 0 and cy > 0:
        return r - math.hypot(cx, cy)
    return min(a - abs(x), b - abs(y))


def grips():
    return [panel(1), panel(-1)]


def fixings():
    return pins() + screws(1) + screws(-1)
