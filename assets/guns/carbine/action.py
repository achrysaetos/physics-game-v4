"""Hammer, trigger group, safety, catches, charging handle and port cover."""
import math

import dims as d
from kit import arc, box, coil, outline, pillow, prism, rod, spline, tidy, tube_along
from receiver import LOW, WALL, oval


def hammer():
    """Drawn fallen. (z, y) from the pivot, its face toward the carrier."""
    f = -d.hammer.face_offset
    long = d.hammer.length
    # Shank up the front, head reaching back, under the head the gap for the disconnector, whose tooth holds the tail below it.
    side = outline([(2.4, -2.0), (2.9, 11.0, 6), (2.4, 20.4, 3), (f, 23.0, 2), (f, long, 1.2), (f - 9.5, long - 1.0, 4), (f - 10.5, 29.5, 2), (-10.9, 26.0, 2), (-4.7, 18.4, 1.4),
                    (-8.34, 13.82, 0.25), (-10.18, 15.51, 0.5), (-12.07, 13.17, 1.0), (-7.4, 7.0, 4), (-4.0, 1.0)], 6)
    s = prism("x", side, -4.3, 4.3, 0.4) + rod("x", (0, 0), 4.15, -7.8, 7.8, 0.35, 48)
    # Round that keeps the nose of the trigger down, ending in the edge it holds.
    r, turn = d.hammer.hook_r, d.SPEC["hammer"]["cock"]
    edge = math.atan2(-0.93, -0.37) - turn
    foot = [(0.0, 0.0), (r * math.cos(edge - 0.42) * 0.87, r * math.sin(edge - 0.42) * 0.87), (r * math.cos(edge) * 0.86, r * math.sin(edge) * 0.86)]
    foot += arc(0, 0, r, edge, math.radians(-118.0), 14) + [(-1.6, -5.6), (1.0, -3.9)]
    s = s + prism("x", tidy(foot), -4.3, 4.3, 0.2)
    # Corner taken off where the arm of the bolt catch lies in front of it.
    return (s - [rod("x", (0, 0), 2.0, -12, 12, n=32), box(1.6, 6, 14.0, 30, -1.2, 6)]).paint("small")


def trigger():
    """Blade below, a nose to the hammer in front, a tail under the safety behind."""
    face = spline([(3.6, -3.4), (4.4, -10.0), (1.6, -17.5), (-1.6, -24.0), (-2.2, -28.5), (-0.9, -32.0)], 6)
    back = spline([(-6.4, -32.0), (-7.0, -27.0), (-6.3, -21.0), (-3.6, -14.0), (-2.6, -8.0), (-4.6, -3.4)], 6)
    tip = arc(-3.6, -32.3, 2.6, 0.05, -math.pi, 8)
    blade = pillow(tidy([tuple(q) for q in face] + tip + [tuple(q) for q in back]), -3.8, 3.8, 1.2)
    nose = d.trigger.bar_r
    top = -0.93 * d.hammer.hook_r + d.hammer.pivot[1] - d.trigger.pivot[1] + d.hammer.hook_depth
    body = prism("x", outline([(nose, top, 0.15), (nose - 0.3, top - 1.7, 0.5), (8.0, -4.5, 3), (-9.0, -4.5, 2), (-20.5, -4.0, 1), (-21.0, -1.6, 0.8), (-12.0, -1.6, 2), (-7.0, 4.2, 3), (6.0, 4.4, 3), (13.4, -0.7, 3)], 5), -4.2, 4.2, 0.3)
    s = blade + [body, rod("x", (0, 0), 4.5, -7.8, 7.8, 0.3, 48)]
    s = s - [rod("x", (0, 0), 2.0, -12, 12, n=32), box(-2.7, 2.7, -3.1, 10, -30, 6.2)]
    return s.paint("small")


def disconnector():
    """Its tooth points forward over the tail of the hammer when the trigger is held."""
    low = 11.0
    side = outline([(-4.4, -2.7, 1.2), (4.4, -2.7, 1.2), (4.2, 2.8, 2), (0.6, 5.8, 3), (0.1, low - 0.1, 0.7), (2.45, low + 0.2, 0.2), (2.7, low + 0.8, 0.4), (0.9, low + 2.0, 0.6), (-3.4, low + 1.2, 1.4), (-4.2, 4.0, 4)], 5)
    return (prism("x", side, -2.5, 2.5, 0.2) - rod("x", (0, 0), 2.0, -9, 9, n=28)).paint("small")


def safety():
    """Drum through the lower, a lever on the left that points back when safe, a pointer on the right."""
    s = rod("x", (0, 0), 4.85, -LOW - 1.2, LOW + 0.4, 0.3, 56)
    # Flat that comes to lie over the tail of the trigger when it is turned to fire.
    s = s - box(-4.7, 4.7, -10, 10, -6, -1.5)
    arm = prism("x", outline([(5.4, 5.4, 5.3), (5.4, -5.4, 5.3), (-8, -3.9, 5), (-20.6, -3.3, 2.6), (-20.6, 3.3, 2.6), (-8, 3.9, 5)], 8), LOW + 0.3, LOW + 2.9, 0.45)
    shelf = pillow(outline([(-20.6, -3.3, 2.6), (-20.6, 3.3, 2.6), (-9.0, 3.6, 3), (-9.0, -3.7, 3)][::-1], 8), LOW + 2.0, LOW + 6.4, 1.0)
    ribs = [prism("x", [(-19.4 + 1.6 * i - 0.55, 5), (-19.4 + 1.6 * i - 0.3, 2.3), (-19.4 + 1.6 * i + 0.3, 2.3), (-19.4 + 1.6 * i + 0.55, 5)], LOW + 3.2, LOW + 9) for i in range(6)]
    ribs += [prism("x", [(-19.4 + 1.6 * i - 0.55, -5), (-19.4 + 1.6 * i + 0.55, -5), (-19.4 + 1.6 * i + 0.3, -2.3), (-19.4 + 1.6 * i - 0.3, -2.3)], LOW + 3.2, LOW + 9) for i in range(6)]
    slot = box(-LOW - 3, -LOW - 0.6, -0.55, 0.55, -4.6, 1.2)
    return ((s + [arm, shelf]) - [*ribs, slot]).paint("small")


def bolt_catch():
    """Rocker on a pin along z: an arm in under the bolt, a paddle up and one down outside. Its rear face is at z = 0."""
    b = d.stop
    tip = b.x - b.pivot[0]
    top = b.low - b.pivot[1]
    arm = prism("z", outline([(tip + 0.6, top - 0.3, 0.8), (tip - 4.8, top - 0.7, 0.5), (tip - 4.8, top - 3.6, 0.8), (tip + 1.4, top - 5.0, 2), (-3.6, -1.6, 2), (0, -1.9), (0.0, 1.9), (-3.2, 2.4, 2)], 5), 0.0, 4.3, 0.25)
    # Finger that reaches forward over the follower.
    finger = box(tip - 2.4, tip + 0.6, top - 4.2, top - 1.1, 3.5, 6.15, 0.3)
    up = prism("z", outline([(-1.9, 0), (-2.1, 3.0, 1), (-1.6, 12.8, 0.9), (1.4, 13.4, 1.4), (1.6, 4.0, 3), (2.2, 0)], 5), -5.4, 5.6, 1.0)
    down = prism("z", outline([(-1.9, 0), (2.2, 0), (1.2, -9.4, 1.4), (-1.6, -9.6, 0.9), (-2.4, -4.0, 2)][::-1], 5), -4.0, 4.2, 0.8)
    hub = rod("z", (0, 0), 2.4, -6.0, 6.4, 0.3, 36)
    ribs = [prism("z", [(1.0, y - 0.6), (1.6 + 1, y - 0.6), (2.6, y + 0.6), (1.0, y + 0.3)], -10, 10) for y in (5.4, 7.0, 8.6, 10.2, 11.8)]
    s = arm + [finger, up, down, hub]
    return (s - [*ribs, rod("z", (0, 0), 1.25, -20, 20, n=24)]).paint("small")


def mag_catch():
    """Button on the right, a stem through the lower, an arm on the left with the tooth."""
    head = pillow(oval(0, 0, 4.8, 6.7), -LOW - 4.4, -LOW + 0.7, 0.9)
    grooves = [prism("x", [(-8, y - 0.35), (8, y - 0.35), (8, y + 0.35), (-8, y + 0.35)], -LOW - 6, -LOW - 3.8) for y in (-4.2, -2.8, -1.4, 0, 1.4, 2.8, 4.2)]
    stem = rod("x", (0, 0), 2.4, -LOW, 14.2, 0.3, 32)
    arm = prism("x", outline([(-4.2, -3.9, 2.8), (28.0, -3.9, 2.8), (28.0, 3.9, 2.8), (-4.2, 3.9, 2.8)], 8), 11.6, 14.3, 0.4)
    tooth = box(9.0, 12.4, -3.0, 3.0, 16.2, 25.8, 0.3)
    return ((head - grooves) + [stem, arm, tooth]).paint("small")


H = d.handle


def handle():
    """Trough over the carrier with wings behind the receiver. In its own axes, y from its middle line."""
    trough = prism("z", outline([(6.95, -4.8, 0.5), (6.95, 4.0, 0.6), (-6.95, 4.0, 0.6), (-6.95, -4.8, 0.5)], 3), -182, -0.4, 0.3)
    trough = trough - [prism("z", outline([(4.85, -10), (4.85, 2.5, 0.4), (-4.85, 2.5, 0.4), (-4.85, -10)], 3), -176, -2.8), rod("z", (0, d.gas.y - H.y), 3.4, -4, 1, n=36), box(-3.4, 3.4, -9, d.gas.y - H.y, -4, 1)]
    plan = outline([(-7.0, -178.6), (-21.6, -182.5, 3.5), (-23.6, -204.0, 4), (-15.0, -209.0, 3), (0, -210.5), (12.4, -209.4, 1), (12.4, -178.6)], 6)
    wings = prism("y", plan, -4.0, 4.4, 0.9)
    # Finger hook under the front of the wing, and grip lines on its end.
    lines = [prism("y", [(-26, -186.4 - 2.3 * i), (-23.2, -186.4 - 2.3 * i), (-22.2, -187.0 - 2.3 * i), (-23.2, -187.7 - 2.3 * i), (-26, -187.7 - 2.3 * i)], -9, 9) for i in range(6)]
    top = prism("x", [(-212, 4.4 + 3), (-212, 2.6), (-206, 4.4), (-206, 7.4)], -30, 30)
    s = (trough + wings) - [*lines, top, rod("y", (H.latch_x, H.z_latch), 1.65, -9, 9, n=28)]
    return s.paint("receiver")


def handle_latch():
    """Left wing: pulled back, its hook swings out of the receiver. From its pivot, z along the gun."""
    plan = outline([(-0.4, 8.6), (0.2, 20.2, 0.3), (2.6, 20.2, 0.5), (2.4, 17.0, 0.8), (3.0, 16.4, 0.5), (8.6, 16.2, 3.5), (10.6, -5.0, 4), (2.0, -10.0, 3), (-0.4, -10.0)][::-1], 6)
    s = prism("y", plan, -3.8, 4.2, 0.8)
    lines = [prism("y", [(13, 12.4 - 2.3 * i), (13, 11.1 - 2.3 * i), (10.2, 11.1 - 2.3 * i), (9.2, 11.8 - 2.3 * i), (10.2, 12.4 - 2.3 * i)], -9, 9) for i in range(6)]
    pin = rod("y", (0, 0), 1.6, -3.9, 4.35, 0.2, 28)
    return (s - [*lines, rod("y", (0, 0), 1.7, -9, 9, n=28)]).paint("receiver"), pin.paint("pin")


def cover():
    """Drawn shut. From the hinge line, x to the left."""
    x0 = -WALL - 0.12 - d.cover.pivot[0]
    top = d.cover.height + 0.6
    plate = prism("x", outline([(-36.7, 1.2, 0.6), (35.0, 1.2, 0.6), (35.0, top, 3.2), (-36.7, top, 3.2)], 8), x0 - 1.25, x0, 0.35)
    rib = pillow(outline([(-34.5, 6.0, 3), (30.5, 6.0, 3), (30.5, 16.4, 3), (-34.5, 16.4, 3)], 8), x0 - 1.95, x0 - 0.6, 0.65)
    hollow = prism("x", outline([(-33.2, 7.2, 2.4), (29.2, 7.2, 2.4), (29.2, 15.2, 2.4), (-33.2, 15.2, 2.4)], 8), x0 - 0.75, x0 + 1)
    hinge = [rod("z", (0, 0), 1.75, a, b, 0.2, 28) for a, b in ((-36.7, -20.0), (9.0, 35.0))]
    web = [box(x0 - 1.2, x0, -0.6, 2.2, a, b) for a, b in ((-36.7, -20.0), (9.0, 35.0))]
    latch = box(x0 - 0.4, x0 + 2.2, 9.6, 13.4, -4.0, 4.0, 0.5)
    s = (plate + [rib, *hinge, *web]) - [hollow, rod("z", (0, 0), 0.95, -60, 60, n=20)]
    axle = rod("z", (0, 0), 0.9, -43.0, 39.0, 0.15, 20)
    wire = tube_along([(x, y, z - 19.0) for x, y, z in coil(27.0, 9, 1.35, 0.36, n=16)], 0.36, 8)
    return (s + latch).paint("small"), axle.paint("pin"), wire.paint("small")
