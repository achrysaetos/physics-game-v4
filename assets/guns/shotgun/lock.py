"""Lifter with its dog, the two shell latches, and the lock: hammer, sear, trigger, link, action release, safety."""
import math

import dims as d
from kit import arc, box, lathe, outline, pillow, prism, rod, spline, tidy

L, G, H, S, T, A = d.lifter, d.dog, d.hammer, d.sear, d.trigger, d.action_lock
TUBE = d.tube.y


def lifter():
    """Stamped trough that closes the loading port, on two arms from a pin behind the hammer."""
    z0, z1, top, under = L.rear, L.front, L.trough, L.under
    r = 11.4
    cy = top + r
    a = math.radians(41)
    inner = [(r * math.cos(t), cy + r * math.sin(t)) for t in [math.pi + a + (math.pi - 2 * a) * i / 28 for i in range(29)]]
    x1, y1 = r * math.cos(a), cy - r * math.sin(a)
    outer = [(x1 + 1.2, y1 + 0.2), (8.6, -42.0), (7.0, -44.2), (4.6, under), (-4.6, under), (-7.0, -44.2), (-8.6, -42.0), (-x1 - 1.2, y1 + 0.2)]
    s = prism("z", tidy(inner + outer), z0, z1, 0.25)
    # Ramp at its front edge, a notch in the middle of it, corners rounded for the thumb.
    cuts = [prism("x", [(z1 - 6, top), (z1 + 1, top - 1.85), (z1 + 1, top + 8), (z1 - 6, top + 8)], -7.5, 7.5)]
    cuts.append(prism("y", outline([(-2.6, z1 + 4), (-2.6, z1 - 7.5, 2.5), (2.6, z1 - 7.5, 2.5), (2.6, z1 + 4)], 8), -60, 0))
    for x in (1, -1):
        cuts.append(prism("x", [(z1 + 1, -36), (z1 - 9, -36), (z1 + 1, -43.4)], *sorted((x * 6.4, x * 14))))
    x0, x1 = d.LEAF
    side = outline([(-150, -26.4, 3), (-153.6, -26.4, 3.5), (-153.6, -33.6, 3.5), (-150, -33.6, 3), (-122, -36.8, 8), (-96, -42.6, 8), (-78, under, 4), (z0 + 9, under, 0.6), (z0 + 9, -40.5, 2), (-76, -37.8, 6), (-96, -34.2, 8), (-108, -32.0, 8), (-120, -29.6, 8)], 6)
    arms = [prism("x", side, *sorted((x * x0, x * x1)), 0.15) for x in (1, -1)]
    ties = [box(*sorted((x * 7.0, x * x1)), under, under + 1.7, z0, z0 + 9, 0.2) for x in (1, -1)]
    p = (G.pivot[2], G.pivot[1])
    ear = [box(-15.4, -x0, -36.2, -33.5, -133.0, -122.0, 0.2)]
    ear.append(prism("x", outline([(-133, -36.2, 0.5), (-133, -30), (-129.6, p[1] + 1, 2), (p[0] - 1.6, p[1] + 3.0, 2.4), (p[0] + 1.6, p[1] + 3.0, 2.4), (-122.8, p[1] + 1, 2), (-122, -30), (-122, -36.2, 0.5)], 5), -15.4, -14.5, 0.1))
    ear.append(rod("x", p, 1.1, -14.6, -12.8, 0.1, 24))
    s = (s - cuts) + [*arms, *ties, *ear]
    return (s - rod("x", (L.pivot[2], L.pivot[1]), 1.95, -20, 20, n=32)).paint("stamped")


def dog():
    """Hangs from the ear of the lifter. The rail of the right bar goes under it one way and lifts it the other."""
    z, y = G.pivot[2], G.pivot[1]
    tz, ty = z + G.length * math.sin(G_LEAN), y - G.length * math.cos(G_LEAN)
    r = G.tip_r
    side = tidy(arc(z, y, 2.4, 0.2, math.pi + 0.1, 14) + [(z - 2.2, y - 3), (tz - 1.0, ty + 3)] + arc(tz, ty, r, math.pi, 2 * math.pi, 10) + [(tz + 1.0, ty + 3), (z + 2.3, y - 3)])
    return (prism("x", side, -14.35, -12.75, 0.1) - rod("x", (z, y), 1.15, -20, -5, n=24)).paint("stamped")


G_LEAN = d.SPEC["dog"]["lean"]


def latch(l, side):
    """Springy arm, pinned at its rear. A hook at its front stands before the rim of a shell, with a slope behind it."""
    z0, z1 = l.z - l.thick - l.bevel, l.z
    zp, h = l.pivot[2], l.half_width
    tip = abs(l.x_free)
    front = z1 - 0.2
    plan = [(13.3, zp + 4.0), (14.3, zp + 4.0), (14.3, zp + 9), (13.0, z1 + 1.4), (11.8, z1 + 1.4), (11.6, z1), (tip + 0.3, z1), (tip, front), (tip, z1 - l.thick), (11.55, z0), (11.9, z0 - 8), (13.3, zp + 9)]
    s = prism("y", tidy([(side * x, z) for x, z in plan]), TUBE - h, TUBE + h, 0.15)
    heel = rod("y", (side * 13.8, zp + 5.0), 0.95, TUBE - h, TUBE + h, 0.1, 24)
    slot = pillow(outline([(zp + 18, TUBE - 1.5, 1.45), (z1 - 30, TUBE - 1.5, 1.45), (z1 - 30, TUBE + 1.5, 1.45), (zp + 18, TUBE + 1.5, 1.45)], 6), 8, 18, 0.1)
    return (s + heel - (slot if side > 0 else slot.mirrored())).paint("stamped")


def shell_latch():
    return latch(d.latch, 1)


def shell_stop():
    return latch(d.stop, -1)


HALF = 4.0  # half width of the hammer
# Where the nose of the sear stands under the hammer, seen from its pivot: square to the sear's own arm.
_a = (S.pivot[2] - H.pivot[2], S.pivot[1] - H.pivot[1])
HOLD = math.atan2(_a[1], _a[0]) + math.acos(H.hook_r / math.hypot(*_a))
SIDE = (4.5, 6.0, 7.2)  # the trigger's arm and the link run beside it


def hammer():
    """Drawn fallen, from its pivot."""
    f, long, r = -H.face_offset, H.length, H.hook_r
    turn = d.SPEC["hammer"]["cock"]
    edge = HOLD - turn
    rim, floor = r + 0.45, r - 0.45
    pt = lambda q, a: (q * math.cos(a), q * math.sin(a))
    top = [(f - 1.2, 12), (f, 21), (f, long - 0.6), (f - 0.6, long), (f - 9.0, long - 0.8), (f - 10.6, long - 3.0), (f - 10.8, 31), (-13.6, 20), (-11.6, 10)]
    notch = [pt(floor, edge - 0.55), pt(floor, edge - 0.30), pt(floor, edge - 0.12), pt(floor, edge), pt(rim, edge)]
    low = arc(0, 0, rim, edge + 0.01, HOLD + 0.12, 14)
    s = prism("x", tidy(top + notch + low + [(4.4, -4.4), (4.8, 2.0), (2.0, 7.0)]), -HALF, HALF, 0.25)
    s = s + rod("x", (0, 0), 4.6, -5.0, 5.0, 0.3, 48)
    relief = [box(*sorted((x * (HALF - 0.9), x * 9)), 18, 36, -13, f - 2.2, 0.4) for x in (1, -1)]
    return (s - [*relief, rod("x", (0, 0), 2.45, -12, 12, n=36)]).paint("small")


def sear():
    """Nose in the notch of the hammer, a hooked arm on the left that the link pushes. From its pivot."""
    p = lambda q, a: (H.pivot[2] - S.pivot[2] + q * math.cos(a), H.pivot[1] - S.pivot[1] + q * math.sin(a))
    a, r = HOLD, H.hook_r - 0.43
    nose = [p(r, a - 0.02), p(r, a - 0.16), (6.0, 2.6), (1.0, 3.6), (-2.6, 0.0), (0.0, -3.0), (6.0, -2.6), p(r + 4.4, a - 0.02)]
    s = prism("x", tidy(nose), -HALF, HALF, 0.1) + rod("x", (0, 0), 3.6, -7.1, 7.1, 0.25, 40)
    t, lip = S.tab_r, 2.2
    arm = prism("x", tidy([(3.2, 0), (6.6, 6), (6.4, t + 5.2), (-0.4, t + 5.2), (-0.4, t + lip - 1.1), (3.0, t + lip - 1.1), (2.4, 6), (-2.4, 2.0)]), 5.2, 7.1, 0.15)
    return (s + arm - rod("x", (0, 0), 1.95, -20, 20, n=32)).paint("small")


def trigger():
    """Blade below, an arm up beside the hammer behind, a tail over the safety. From its pivot."""
    pad = spline([(5.2, -5.0), (4.0, -11.0), (1.2, -17.5), (0.45, -23.5), (1.3, -27.6), (3.0, -30.0)], 6)
    back = spline([(-0.6, -31.0), (-2.9, -27.6), (-3.6, -23.0), (-3.0, -17.0), (-1.6, -11.0), (-3.0, -5.0)], 6)
    blade = pillow(tidy([tuple(q) for q in pad] + [(1.6, -31.4)] + [tuple(q) for q in back]), -3.7, 3.7, 1.3)
    b = T.bar_r
    body = prism("x", outline([(5.4, -6, 1), (5.4, 1.5, 2.5), (0, 4.6, 3), (-6, 3.6, 2), (-18, 4.0, 1), (-18, 1.0, 1), (-7, -1.2, 2), (-4, -6, 1)], 5), -3.7, 3.7, 0.25)
    arm = prism("x", outline([(2.4, 0), (1.9, b + 1.9, 1.9), (-1.9, b + 1.9, 1.9), (-3.0, 0)], 6), SIDE[0], SIDE[1], 0.1)
    s = blade + [body, arm, rod("x", (0, 0), 3.9, -7.0, 7.0, 0.25, 40), rod("x", (0, b), 1.25, SIDE[0], SIDE[2] + 0.05, 0.1, 24)]
    return (s - rod("x", (0, 0), 1.95, -20, 20, n=32)).paint("trigger")


def link():
    """From the pin of the trigger's arm to the hook of the sear."""
    reach = S.pivot[2] - T.pivot[2] - 0.4 - d.disc.gap
    top = S.pivot[1] + S.tab_r + 2.2 - 1.1 + d.disc.overlap - (T.pivot[1] + T.bar_r)
    side = outline([(-2.4, -2.2, 2), (3, -2.2, 1), (reach - 8, top - 3.6, 2), (reach, top - 3.6, 0.3), (reach, top, 0.3), (reach - 7, top, 2), (3.0, 5.4, 2), (-2.4, 5.4, 2)], 5)
    slot = prism("x", outline([(-1.35, -1.35, 1.3), (1.35, -1.35, 1.3), (1.35, d.disc.max + 1.35, 1.3), (-1.35, d.disc.max + 1.35, 1.3)], 6), -20, 20)
    return (prism("x", side, SIDE[1] + 0.05, SIDE[2], 0.1) - slot).paint("small")


def action_lock():
    """Lever under the left edge of the receiver: a finger up behind the bar, a tab for the finger that opens the action."""
    z0 = -98.9
    arm = prism("x", outline([(-133.4, -47.7, 2.5), (-133.4, -53.2, 3), (-108, -54.4, 6), (-103.5, -60.0, 3), (-91.8, -60.0, 3), (-91.4, -50.6, 2.5), (-94.5, -47.7, 1)], 6), 11.05, 12.7, 0.3)
    tab = pillow(outline([(-104.0, -59.6, 3), (-92.2, -59.6, 3), (-92.0, -51.0, 2.5), (-104.0, -51.0, 2.5)], 6), 11.2, 14.4, 0.8)
    ribs = [prism("y", [(13.7, z - 0.45), (13.7, z + 0.45), (16, z + 1.0), (16, z - 1.0)], -70, -40) for z in (-101.4, -99.4, -97.4, -95.4)]
    finger = prism("x", outline([(-103.6, -52), (-103.6, -30, 2), (z0 - 2.4, d.BAR_LOW + A.over, 0.8), (z0, d.BAR_LOW + A.over, 0.3), (z0, -52)], 4), 12.5, 14.25, 0.15)
    foot = box(11.4, 14.25, -54, -50.0, -103.6, z0, 0.2)
    pin = rod("x", (A.pivot[2], A.pivot[1]), 1.6, 10.6, 13.1, 0.2, 28)
    return ((arm + tab - ribs) + [finger, foot]).paint("small"), pin.paint("pin")


def safety():
    """Button through the guard, drawn safe: its left end with the red ring is in."""
    z, y = d.safety.at[2], d.safety.at[1]
    s = lathe("x", [(-16.2, 0), (-16.2, 2.9), (-15.6, 3.6), (8.2, 3.6), (8.2, 3.35), (10.0, 3.35), (10.0, 3.6), (10.2, 3.6), (10.6, 3.2), (10.6, 0)], (z, y), 48)
    dish = [lathe("x", [(x * 17, 0), (x * 17, 2.6), (e, 0)], (z, y), 32) for x, e in ((-1, -15.5),)]
    ring = lathe("x", [(8.25, 3.3), (8.25, 3.52), (9.95, 3.52), (9.95, 3.3)], (z, y), 48) - rod("x", (z, y), 3.3, 0, 20, n=48)
    return (s - dish).paint("small"), ring.paint("red")
