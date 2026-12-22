"""Barrel with its locking ring, gas block and muzzle brake, and the piston over it."""
import math

import dims as d
import numpy as np
from kit import box, coil, hull, lathe, lift, outline, prism, rod, stack, tube_along

B, C, G, P = d.barrel, d.chamber, d.gas, d.piston
RING = 12.85  # outside of the locking ring
TIP = B.length + B.device


def barrel():
    s = lathe("z", [(C.ext_z, RING - 0.5), (C.ext_z + 0.5, RING), (5.5, RING), (5.5, 14.2), (9.5, 14.2), (9.5, 12.4), (12, 11.8), (64, 11.8), (72, 9.3), (258, 9.3), (263, B.r_muzzle), (B.length - 14, B.r_muzzle), (B.length - 14, 7.2), (B.length, 7.2)], n=96)
    s = s + gas_block()
    cuts = [rifled(C.z_end - 0.5, B.length + 1)]
    cuts.append(lathe("z", [(C.ext_z - 1, C.cavity_r), (C.face_z, C.cavity_r), (C.face_z + 0.02, C.r_mouth + 1.3), (C.face_z + 1.3, C.r_mouth), (C.shoulder_z0, C.r_shoulder), (C.shoulder_z1, C.r_neck), (C.z_end, C.r_neck), (C.z_end + 1.2, 2.84)], n=80))
    s = s - cuts
    # Lugs at the mouth of the ring. The bolt's own turn in behind them.
    lugs = [prism("z", wedge(k * math.pi / 4, 7.35, C.cavity_r + 0.8, 1.72), C.ext_z + 0.1, -5.05, 0.35) for k in range(8)]
    s = s + lugs
    # Two ramps through the lower edge of the ring, one for each column of rounds.
    dz, dy = C.face_z - C.ramp_z0, -C.r_mouth - C.ramp_y0
    n = math.hypot(dz, dy)
    a = math.atan2(dy, dz)
    ramps = []
    for side in (1, -1):
        cut = rod("z", (0, 0), 5.0, -9, n + 0.4, n=56).turned("x", -a).turned("y", -side * 0.13)
        ramps.append(cut.moved(side * 3.6, C.ramp_y0 + 5.0 * dz / n, C.ramp_z0 - 5.0 * dy / n))
    keep = box(-14, 14, -20, -2.0, C.ext_z - 3, C.face_z + 0.2)
    s = s - [r & keep for r in ramps]
    return s.paint("steel")


def wedge(a, r0, r1, half):
    """Block with parallel sides standing out along angle a."""
    c, t = (math.cos(a), math.sin(a)), (-math.sin(a), math.cos(a))
    return [(c[0] * r + t[0] * w, c[1] * r + t[1] * w) for r, w in ((r0, -half), (r1, -half), (r1, half), (r0, half))]


def gas_block():
    y = G.y
    side = outline(hull([(12.6 * math.cos(a), 12.6 * math.sin(a)) for a in np.linspace(0, 2 * math.pi, 48)] + [(8.0 * math.cos(a), y + 8.0 * math.sin(a)) for a in np.linspace(0, 2 * math.pi, 40)]))
    s = prism("z", side, 219.0, 256.0, 0.8)
    s = s + lathe("z", [(255, 7.2), (262, 7.2), (263, 6.2)], (0, y), 6)
    cuts = [rod("z", (0, y), 6.08, 210, 246, n=56)]
    v = P.z_front - G.vent
    for x in (1, -1):
        for i in range(3):
            cuts.append(rod("x", (v + 0.2 - 3.0 * i, y), 1.15, *sorted((x * 4, x * 20)), n=20))
    cuts.append(rod("x", (238, -10.2), 1.6, -20, 20, n=24))
    cuts.append(rod("x", (228, -10.2), 1.6, -20, 20, n=24))
    # Flats milled down the sides.
    for x in (1, -1):
        cuts.append(box(*sorted((x * 11.6, x * 20)), 2, 40, 210, 260))
    return s - cuts


def brake():
    """Muzzle brake: three slanted ports a side, small holes above, prongs at the front."""
    z0 = B.length - 13.5
    s = lathe("z", [(z0, 10.2), (z0 + 0.7, 10.9), (z0 + 9, 10.9), (z0 + 9.4, 10.3), (z0 + 12, 10.3), (z0 + 12.6, 10.9), (TIP - 1.0, 10.9), (TIP, 10.0)], n=84)
    cuts = [rod("z", (0, 0), 7.2, z0 - 1, B.length, n=48), rod("z", (0, 0), 3.5, 0, TIP + 1, n=48), rod("z", (0, 0), 7.4, B.length + 4, TIP - 5, n=48), lathe("z", [(TIP - 5.2, 3.5), (TIP - 1.6, 5.2), (TIP + 0.5, 6.2)], n=48)]
    for i in range(3):
        z = B.length + 10.5 + 11.0 * i
        for x in (1, -1):
            cuts.append(prism("x", [(z - 2.6, -7.0), (z + 2.2, -7.0), (z + 4.0, 7.0), (z - 0.8, 7.0)], *sorted((x * 4, x * 20))))
        if i:
            cuts.append(rod("y", (0, z - 4), 1.3, 4, 20, n=20))
    for x in (1, -1):
        cuts.append(box(*sorted((x * 9.7, x * 20)), -8, 8, z0 + 1.5, z0 + 8))
    return (s - cuts).paint("device")


def rifled(z0, z1, grooves=6):
    n = 12 * grooves
    rings = []
    for z in np.linspace(z0, z1, 60):
        turn = 2 * math.pi * z / (1000 * d.SPEC["barrel"]["twist"])
        ring = []
        for i in range(n):
            r = 2.84 if 0.08 < (i % 12) / 12 < 0.6 else 2.76
            a = 2 * math.pi * i / n + turn
            ring.append((r * math.cos(a), r * math.sin(a)))
        rings.append(lift("z", ring, z))
    return stack(rings)


COLLAR = 100.0
SPRING = COLLAR - P.z_spring


def piston():
    """Rod with its head at the gas block. In its own axes, z along the gun."""
    head = [(P.z_front, 4.6), (P.z_front - 0.8, 5.9), (P.z_front - 3.4, 5.9), (P.z_front - 3.5, 5.3), (P.z_front - 4.6, 5.3), (P.z_front - 4.7, 5.9), (P.z_front - 7.4, 5.9), (P.z_front - 7.5, 5.3), (P.z_front - 8.6, 5.3), (P.z_front - 8.7, 5.9), (P.z_front - 13, 5.9), (P.z_front - 15, 4.0)]
    shaft = [(COLLAR + 5.5, 4.0), (COLLAR + 5, 5.8), (COLLAR + 0.3, 5.8), (COLLAR, 5.5), (COLLAR - 0.02, 3.2), (12, 3.2), (9, 2.6), (P.z_rear + 0.5, 2.6), (P.z_rear, 2.1)]
    return lathe("z", (head + shaft)[::-1], n=56).paint("pin")


def piston_spring(squeeze=0.0):
    path = coil(SPRING - squeeze * P.travel, 15, 4.55, 0.55, n=20)
    return tube_along(path, 0.55, 8).paint("spring")
