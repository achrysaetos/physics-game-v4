"""Hammer, sear, trigger and the levers on the frame."""
import math

import dims as d
import numpy as np
from barrel import coil
from frame import leaned
from kit import Solid, arc, box, inset, lathe, lift, outline, prism, rod, stack, tidy, tube_along
from slide import hull


def hammer():
    """Drawn fallen, face upright at the slide's rear. (z, y) from the pivot."""
    h = d.hammer
    pz, py = h.pivot[2], h.pivot[1]
    f = -h.face_offset
    side = outline([(f, 6.0, 2), (f, 33.5, 1.2), (f - 3.0, 35.0, 1.0), (f - 9.5, 33.5, 1.0), (f - 16.0, 28.0, 1.8), (f - 14.0, 24.5, 1.2), (f - 7.4, 25.5, 4.0), (f - 4.9, 14.0, 6.0), (f - 4.6, 3.0, 3.0), (2.5, -2.0)], 6)
    s = prism("x", side, -3.9, 3.9, 0.35)
    hub = rod("x", (0, 0), 8.0, -3.9, 3.9, 0.3, 64)
    s = s + hub
    # Hooks for the sear, cut into the hub.
    cuts = []
    for at, deep in ((d.SPEC["hammer"]["cock"], h.hook_depth), (d.SPEC["hammer"]["half"], h.half_depth)):
        a = math.radians(-45) - at
        c, t = (math.cos(a), math.sin(a)), (-math.sin(a), math.cos(a))
        p = [(c[0] * r + t[0] * w, c[1] * r + t[1] * w) for r, w in ((8.0 - deep, 0), (9.5, 0), (9.5, -2.6), (8.02, -2.6))]
        cuts.append(prism("x", p, -5, 5))
    cuts.append(rod("x", (0, 0), 2.05, -6, 6, n=32))
    # Lightening hole through the spur, and its grip lines.
    cuts.append(rod("x", (f - 5.6, 29.0), 2.1, -6, 6, 0, 36))
    for i in range(6):
        t = i / 5
        z, y = f - 9.6 - 5.4 * t, 33.7 - 5.0 * t
        cuts.append(prism("x", [(z - 0.35, y + 0.35), (z + 0.05, y - 0.45), (z + 0.45, y + 0.15), (z + 0.3, y + 1.4), (z - 0.6, y + 1.2)], -5, 5))
    # Slot for the strut's eye, open toward the mainspring over the hammer's swing.
    at = d.strut_pin(0)
    reach = []
    for i in range(7):
        a = d.SPEC["hammer"]["max"] * i / 6
        w = d.strut_way(a) - a
        reach += [(at[0] + 12 * math.cos(w) + 3.3 * o * math.sin(w), at[1] + 12 * math.sin(w) - 3.3 * o * math.cos(w)) for o in (-1, 1)]
    cuts.append(prism("x", hull(arc(at[0], at[1], 3.3, 0, 6.2, 20) + reach), -1.85, 1.85))
    s = s - cuts + rod("x", at, 0.95, -3.0, 3.0, n=20)
    return s.moved(0, py, pz).paint("small")


def strut():
    """Mainspring guide, its eye on the hammer's pin and its rod pointing down along -y here."""
    s = rod("x", (0, 0), 2.6, -1.6, 1.6, 0.2, 32) + rod("y", (0, 0), 1.45, -44, 0, 0.3, 24) + lathe("y", [(-11.5, 2.2), (-11.1, 3.3), (-10.0, 3.3), (-9.4, 2.0)], n=32)
    s = s - rod("x", (0, 0), 1.0, -4, 4, n=20)
    path = [(x, -11.6 - z, y) for x, y, z in coil(32, 12, 2.7, 0.58, n=14)]
    return s.paint("pin"), tube_along(path, 0.58, 6).paint("spring")


def sear():
    r = d.sear
    pz, py = r.pivot[2], r.pivot[1]
    tip = (d.hammer.pivot[2] + 5.7 - pz, d.hammer.pivot[1] - 5.7 - py)
    s = prism("x", outline([(-2.6, -2.4, 1), (3.2, -2.4, 1), (tip[0] + 0.3, tip[1] - 2.2, 0.8), (tip[0] + 0.45, tip[1] + 0.25), (tip[0] - 0.35, tip[1] - 0.05), (2.0, 3.0, 2), (-2.6, 2.6, 1)], 4), -3.8, 3.8, 0.2)
    tab = prism("x", outline([(-2, -1.8, 0.6), (2.4, -1.8, 0.6), (4.4, 9.5, 0.8), (1.6, 10.2, 0.8)], 3), -9.4, -4.3, 0.2) + prism("x", outline([(-2, -1.8, 0.6), (2.6, -1.8, 0.6), (3.4, 3.4, 0.6), (-1, 3.4, 0.6)], 3), -6, -3)
    return ((s + tab) - rod("x", (0, 0), 1.55, -12, 6, n=24)).moved(0, py, pz).paint("small")


def trigger():
    """Curved finger piece on a hub, with an arm up the right side to the bar."""
    t = d.trigger
    pz, py = t.pivot[2], t.pivot[1]
    face = spline([(4.4, -2.0), (6.2, -7.0), (5.6, -12.5), (3.4, -18.0), (2.5, -21.8), (3.1, -25.0), (4.9, -27.4)], 6)
    back = spline([(2.0, -30.0), (-0.9, -27.0), (-2.7, -22.5), (-2.6, -16.5), (-1.7, -11.0), (-2.4, -6.0), (-4.4, -2.0)], 6)
    tip = arc(3.4, -28.5, 1.9, 0.6, -2.3, 8)
    blade = rounded(tidy([tuple(q) for q in face] + tip + [tuple(q) for q in back]), -4.8, 4.8, 1.3)
    arm = prism("x", outline([(-3.3, -3.3, 3.2), (3.3, -3.3, 3.2), (2.7, t.bar_r + 2.7, 2.65), (-2.7, t.bar_r + 2.7, 2.65)], 8), -10.7, -8.1, 0.25)
    s = blade + [rod("x", (0, 0), 4.5, -4.8, 4.8, 0.3, 48), rod("x", (0, 0), 3.9, -10.0, 0, 0.2, 40), arm, rod("x", (0, t.bar_r), 1.5, -13.0, -8.4, 0.3, 28)]
    s = s - rod("x", (0, 0), 1.6, -12, 8, n=28)
    return s.moved(0, py, pz).paint("small")


def rounded(pts, lo, hi, r, steps=4):
    """Prism along x with both rims rounded."""
    rings = []
    turn = [k * math.pi / 2 / steps for k in range(steps + 1)]
    for a in turn:
        rings.append(lift("x", inset(pts, r * (1 - math.sin(a))) if a < math.pi / 2 else pts, lo + r * (1 - math.cos(a))))
    for a in turn[::-1]:
        rings.append(lift("x", inset(pts, r * (1 - math.sin(a))) if a < math.pi / 2 else pts, hi - r * (1 - math.cos(a))))
    s = stack(rings)
    return s if s.volume() > 0 else Solid(s.v, [f[::-1] for f in s.f])


def spline(pts, n):
    p = np.array([pts[0]] + list(pts) + [pts[-1]], float)
    out = []
    for i in range(1, len(p) - 2):
        for k in range(n):
            t = k / n
            a, b, c, e = p[i - 1], p[i], p[i + 1], p[i + 2]
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - e) * t * t + (3 * b - 3 * c + e - a) * t ** 3))
    out.append(p[-2])
    return out


def trigger_bar():
    """Flat bar along the right side, from the trigger to the sear. (z, y) from its front pin."""
    z0, y0 = d.trigger.pivot[2], d.trigger.pivot[1] + d.trigger.bar_r
    rear = -76.0
    side = outline([(3.2, 0, 3.1), (3.2, 3.2, 3.1), (-3.2, 3.2, 3), (-14, 1.6, 4), (-50, 1.6, 3), (-54, 3.6, 1.5), (-60, 3.6, 1.5), (rear - 1.5, 2.0, 1), (rear - 1.5, -4.0, 0.8), (rear + 1.8, -4.0, 0.6), (rear + 2.2, -1.4, 1), (-54, -2.0, 3), (-14, -2.0, 4), (-3.2, -3.2, 3), (3.2, -3.2, 3.1)], 5)
    s = prism("x", side, -0.9, 0.9, 0.2)
    s = s - rod("x", (0, 0), 1.6, -3, 3, n=24)
    hook = box(-0.9, 5.2, -4.0, 1.6, rear - 1.5, rear + 1.4, 0.3)
    return (s + hook).moved(-11.8, y0, z0).paint("small")


def disconnector():
    k = d.disc
    s = rod("y", (-10.8, k.z), 1.35, d.slide.y_bottom - 3.35, d.slide.y_bottom, 0.45, 24)
    return s.paint("pin")


def eject():
    x, y, z = d.ejector.tip
    s = prism("x", outline([(z, y - 0.75), (z, y + 1.0, 0.3), (z - 8, y + 1.0, 1.5), (z - 14, -13.2), (-43.4, -13.2), (-42.2, y - 0.75, 1.0)], 3), x - 0.85, x + 0.85, 0.12)
    return s.paint("small")


def slide_stop():
    """Lever on the left, its pin through the frame, a tab in for the follower."""
    s = d.stop
    pz, py = s.pivot[2], s.pivot[1]
    x0, x1 = 13.15, 15.0
    rim = [(pz, py + 4.6, 4.4), (pz + 4.8, py + 4.6, 4.4), (pz + 4.8, py - 4.8, 4.4), (pz - 4.8, py - 4.8, 3), (s.thumb_z + 9, py - 3.6, 3), (s.thumb_z - 5, py - 3.4, 1.4), (s.thumb_z - 5, py + 1.4, 1.4),
           (s.thumb_z + 6.5, py + 2.2, 2.0), (s.catch_z - 1.6, py + 2.6, 0.8), (-3.0, py + 2.6, 2.0), (4, py + 2.0, 6)]
    plate = prism("x", outline(rim, 6), x0, x1, 0.3)
    shelf = prism("x", outline([(s.thumb_z - 5, py - 3.4, 1.4), (s.thumb_z - 5, py + 1.4, 1.4), (s.thumb_z + 5.0, py + 2.0, 2), (s.thumb_z + 6.0, py - 3.5, 2)][::-1], 5), x1 - 0.4, x1 + 2.3, 0.5)
    ribs = [prism("x", [(s.thumb_z - 4 + 1.35 * i, py + 3), (s.thumb_z - 3.6 + 1.35 * i, py + 1.0), (s.thumb_z - 3.0 + 1.35 * i, py + 1.0), (s.thumb_z - 2.6 + 1.35 * i, py + 3)], x1 + 0.3, x1 + 4) for i in range(6)]
    catch = prism("x", outline([(s.catch_z, py + 1), (s.catch_z, s.catch_y, 0.2), (s.catch_z + 3.8, s.catch_y, 0.9), (s.catch_z + 3.8, py + 1)], 3), 9.9, x0 + 0.4, 0.15)
    axle = rod("x", (pz, py), 2.5, -7.7, x1 - 0.2, 0.4, 40)
    tab = prism("x", outline([(s.tab_z - 1.7, s.tab_y + 0.0, 0.3), (s.tab_z + 1.7, s.tab_y, 0.3), (s.tab_z + 1.7, py - 1.8, 0.4), (s.tab_z - 1.7, py - 1.8, 0.4)], 2), 5.6, x0 + 0.4, 0.15)
    boss = rod("x", (pz, py), 3.6, x1 - 0.3, x1 + 0.7, 0.35, 40)
    out = plate + [shelf, catch, axle, tab, boss]
    return (out - ribs).paint("small")


def decocker():
    k = d.decock
    _, y, z = k.pivot
    arm = prism("x", outline([(z + 4.6, y + 4.2, 4), (z + 4.6, y - 4.4, 4), (z - 5, y - 4.4, 3), (z - 13, y - 2.6, 3), (z - 23.5, y - 2.4, 1.8), (z - 23.5, y + 1.8, 1.8), (z - 12, y + 2.8, 2), (z - 3, y + 4.2, 3)], 6), 13.2, 14.9, 0.3)
    pad = prism("x", outline([(z - 23.5, y - 2.4, 1.8), (z - 23.5, y + 1.8, 1.8), (z - 13.5, y + 2.6, 2), (z - 12.5, y - 2.5, 2)][::-1], 5), 14.6, 17.4, 0.5)
    ribs = [prism("x", [(z - 22.4 + 1.4 * i, y + 4), (z - 22.0 + 1.4 * i, y + 1.6), (z - 21.4 + 1.4 * i, y + 1.6), (z - 21.0 + 1.4 * i, y + 4)], 15.2, 20) for i in range(6)]
    axle = rod("x", (z, y), 2.6, 11.1, 15.0, 0.3, 36)
    boss = rod("x", (z, y), 3.4, 14.6, 15.6, 0.3, 36)
    return ((arm + [pad, axle, boss]) - ribs - box(15.2, 16.8, y - 0.45, y + 0.45, z - 2.2, z + 2.2)).paint("small")


def mag_catch():
    c = d.catch
    button = lathe("x", [(12.2, 3.7), (15.9, 3.7), (16.6, 3.0)], (c.z, c.y), 44)
    grooves = [lathe("x", [(16.1, r - 0.28), (16.3, r + 0.0), (17, r + 0.35)], (c.z, c.y), 40) - lathe("x", [(15, r - 0.3), (18, r - 0.3)], (c.z, c.y), 40) for r in (1.2, 2.2)]
    stem = rod("x", (c.z, c.y), 2.5, -12.4, 12.4, 0.3, 32)
    k = d.depth_at(c.y, d.E_FRONT)
    tooth = leaned(box(-5.5, 2.2, d.E_FRONT + 0.12, d.E_FRONT + 6, k - 1.9, k + 1.9, 0.3))
    return ((button - grooves) + [stem, tooth]).paint("small")
