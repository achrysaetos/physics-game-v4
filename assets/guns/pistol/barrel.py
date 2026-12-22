"""Barrel, guide rod and recoil spring."""
import math

import dims as d
import numpy as np
from kit import box, engrave, lathe, lift, outline, prism, rod, stack, tidy, tube_along
from slide import block_outline

B = d.barrel
LUG_FRONT = 33.44


def pin_path(n=12):
    """Slide stop pin as the barrel sees it over its travel."""
    out = []
    for i in range(n + 1):
        z, y, t = d.barrel_pose(-(B.travel + 0.25) * i / n)
        dz, dy = d.stop.pivot[2] - z, d.stop.pivot[1] - y
        out.append((dz * math.cos(t) + dy * math.sin(t), -dz * math.sin(t) + dy * math.cos(t)))
    return out


def capsule(p, q, r, n=10):
    a = math.atan2(q[1] - p[1], q[0] - p[0])
    end = lambda c, a0: [(c[0] + r * math.cos(a0 + math.pi * i / n), c[1] + r * math.sin(a0 + math.pi * i / n)) for i in range(n + 1)]
    return tidy(end(q, a - math.pi / 2) + end(p, a + math.pi / 2))


def barrel():
    m = B.length
    s = lathe("z", [(20, B.r_body), (101, B.r_body), (104.5, B.r_muzzle), (m - 0.9, B.r_muzzle), (m, B.r_muzzle - 0.9)], n=120)
    block = prism("z", block_outline(), 3.0, LUG_FRONT, 0.3)
    keel = prism("z", [(8.4, -3.0), (8.4, -4.2), (5.2, -8.9), (-5.2, -8.9), (-8.4, -4.2), (-8.4, -3.0)], 3.0, 21.4)
    lower = prism("z", outline([(8.0, 0), (8.0, -3.6), (5.6, -7.0, 1), (-5.6, -7.0, 1), (-8.0, -3.6), (-8.0, 0)], 3), 20, 31.0, 0.3)
    hood = prism("z", outline([(-4.0, 5.0), (4.0, 5.0), (4.0, 8.6, 0.8), (3.2, 9.2, 0.6), (-3.2, 9.2, 0.6), (-4.0, 8.6, 0.8)], 3), 0.08, 5.0, 0.25, 0)
    foot = prism("x", outline([(-0.6, -5), (-0.6, -20.4, 1.2), (21.2, -20.4, 1.2), (21.2, -5)], 4), -4.6, 4.6, 0.3)
    s = s + [block, keel, lower, hood, foot]

    c = d.chamber
    cuts = [lathe("z", [(-2, 5.35), (3.02, 5.35), (3.9, 5.06), (c.depth_z, c.r_front), (c.depth_z + 0.02, 4.62), (c.depth_z + 2.2, 4.52), (24, 4.52)], n=96)]
    cuts.append(rifled(21, m + 1))
    # Crown sunk below the face, so a knock on the muzzle never reaches the rifling.
    cuts.append(lathe("z", [(m - 1.35, 4.34), (m - 1.0, 4.7), (m - 0.98, 5.4), (m - 0.3, 5.45), (m + 0.02, 5.8), (m + 1, 5.8)], n=120))
    # Feed ramp: a round cutter run up the line the mechanism uses.
    dz, dy = c.ramp_z1 - c.ramp_z0, c.ramp_y1 - c.ramp_y0
    n = math.hypot(dz, dy)
    r = 5.7
    a = math.atan2(dy, dz)
    cutter = rod("z", (0, 0), r, -14, n + 1.6, n=72).turned("x", -a)
    cutter = cutter.moved(0, c.ramp_y0 + r * dz / n, c.ramp_z0 - r * dy / n)
    cuts.append(cutter & box(-9, 9, -30, 0, -20, c.ramp_z1 + 0.4))
    path = pin_path()
    for p, q in zip(path, path[1:]):
        cuts.append(prism("x", capsule(p, q, 2.62), -6, 6))
    cuts.append(prism("x", [(path[-1][0], path[-1][1] - 2.62), (40, path[-1][1] - 2.62), (40, path[-1][1] + 2.62), (path[-1][0], path[-1][1] + 2.62)], -6, 6))
    # Room for the claw at the right of the chamber.
    cuts.append(box(-9.5, -3.9, d.claw.y - 3.1, d.claw.y + 3.1, 2.5, 4.4))
    s = s - cuts
    s = s - engrave("9 x 19", 3.3, 0.16, (-6.62, 6.72, 18.5), (0, 0, 1), (0.665, 0.746, 0))
    return s.paint("steel")


def rifled(z0, z1, grooves=6):
    n = 18 * grooves
    rings = []
    for z in np.linspace(z0, z1, 36):
        turn = 2 * math.pi * z / 250
        ring = []
        for i in range(n):
            u = (i % 18) / 18
            r = 4.5 if 0.08 < u < 0.6 else 4.38
            a = 2 * math.pi * i / n + turn
            ring.append((r * math.cos(a), r * math.sin(a)))
        rings.append(lift("z", ring, z))
    return stack(rings)


def guide_rod():
    g = d.rod
    y = d.spring.y
    s = lathe("z", [(g.z0, 5.7), (g.z0 + 0.4, 6.1), (d.spring.z_seat - 0.3, 6.1), (d.spring.z_seat, 5.8), (d.spring.z_seat + 0.02, 3.3), (27, g.r), (g.z1 - 0.8, g.r), (g.z1, g.r - 0.8)], (0, y), 48)
    s = s - lathe("z", [(g.z1 - 1.6, 1.2), (g.z1 + 0.1, 1.5)], (0, y), 32)
    return s.paint("pin")


def coil(length, turns, mean, wire, ends=1.25, n=26, ring=8, wobble=0.0):
    """Wire path of a closed-end spring standing along +z from 0."""
    pts = []
    total = int(turns * n)
    dead = ends * wire * 2 * 1.02
    for i in range(total + 1):
        u = i / n
        if u < ends:
            z = u * 2 * wire * 1.02
        elif u > turns - ends:
            z = length - 2 * wire - (turns - u) * 2 * wire * 1.02
        else:
            z = dead + (length - 2 * wire - 2 * dead) * (u - ends) / (turns - 2 * ends)
        a = 2 * math.pi * u
        pts.append((mean * math.cos(a), mean * math.sin(a), z + wire))
    return pts


def recoil_spring(squeeze=0.0):
    s = d.spring
    full = s.z_front - s.z_seat
    path = coil(full - squeeze * d.slide.travel, 17, s.r - s.wire / 2, s.wire / 2)
    return tube_along(path, s.wire / 2, 8).moved(0, s.y, s.z_seat).paint("spring")
