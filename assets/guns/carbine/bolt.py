"""Carrier, bolt with its claw and ejector, firing pin, buffer and its spring."""
import math

import dims as d
import numpy as np
from barrel import wedge
from kit import box, coil, lathe, outline, prism, rod, tube_along

C, B, U = d.carrier, d.bolt, d.buffer
PIN_Z = -45.0  # cam pin along the bolt
UP = math.pi / 2
LOCKED = UP + d.TURN  # where the cam pin points with the lugs behind those of the barrel


def carrier():
    r = C.r
    s = lathe("z", [(C.z_rear, r - 1.0), (C.z_rear + 0.9, r - 0.05), (C.z_front - 0.7, r - 0.05), (C.z_front, r - 0.8)], n=120)
    cuts = [lathe("z", [(-67.5, 0), (-67, 8.05), (C.z_front - 1.2, 8.05), (C.z_front + 0.1, 8.9)], n=72)]
    cuts.append(rod("z", (0, 0), 2.3, -110, -60, n=32))
    cuts.append(rod("z", (0, 0), 3.7, -77.6, -60, n=40))
    cuts.append(lathe("z", [(C.z_rear - 1, 9.0), (C.z_rear + 0.8, 8.2), (-134, 8.2)], n=64))
    # Belly: a flat that rides on the hammer, grooves for the lips of the magazine, a slot the hammer comes up through.
    cuts.append(box(-5.5, 5.5, -14, C.belly, -180, 0))
    for x in (1, -1):
        cuts.append(box(*sorted((x * 5.4, x * 10.5)), -14, -7.4, -180, 0))
    cuts.append(prism("x", [(C.z_hammer, -14), (C.z_hammer, 8.6), (-126, 8.6), (-134, 0.5), (-134, -14)], -5.2, 5.2))
    cuts.append(box(-5.2, 5.2, -14, -4.5, -166, -133))
    # Relief between the four bands that run in the receiver.
    for a in (38, 142, 200, -20):
        c = box(r - 0.9, r + 4, -4.6, 4.6, -160, -92, 0.0)
        cuts.append(c.turned("z", math.radians(a)))
    for a in (0, 180, 40, 140):
        c = box(r - 0.75, r + 4, -3.2, 3.2, -41, -26)
        cuts.append(c.turned("z", math.radians(a)))
    # Scallops down the right side, seen in the port, where a thumb can push it home.
    for i in range(9):
        z = -53.0 - 3.3 * i
        cuts.append(rod("y", (-r - 0.35, z), 1.35, -8.0, 8.5, n=24))
    # The way of the cam pin, open at the top.
    for back, a in cam_way():
        cuts.append(pin_hole(PIN_Z + back, a))
    s = s - cuts
    # Key that takes the push of the piston.
    key = prism("z", outline([(4.5, 9.0), (4.5, 24.2, 0.8), (-4.5, 24.2, 0.8), (-4.5, 9.0)], 3), -34, d.carrier.strike_z, 0.4) - prism("x", [(-20.3, 0), (-20.3, 14.4), (-19.0, 15.6), (0, 15.6), (0, 0)], -8, 8)
    key = key - [prism("x", [(-40, 26), (-40, 17.5), (-34, 17.5), (-26, 26)], -8, 8), rod("z", (0, 0), 9.4, -40, 0, n=48)]
    return (s + key).paint("carrier")


def cam_way(n=10):
    out = [(-0.6, LOCKED), (d.cam.start * 0.5, LOCKED)]
    for i in range(n + 1):
        u = i / n
        out.append((d.cam.start + (d.cam.end - d.cam.start) * u, LOCKED - d.TURN * u))
    return out + [(d.cam.stop + 0.4, UP)]


def pin_hole(z, a, r=3.35):
    """Round cutter through the wall of the carrier, square to it at angle a."""
    return rod("x", (z, 0), r, 6, 16, n=28).turned("z", a)


def bolt():
    r = B.lug_r
    s = lathe("z", [(B.tail_z, 3.0), (B.tail_z + 0.5, 3.5), (-57, 3.5), (-56, 7.8), (-20.4, 7.8), (-19.6, 9.0), (-13.8, 9.0), (-13.2, 8.4), (-12.9, 7.0), (-6.5, 7.0), (-5.0, 7.3), (-4.9, r - 0.35), (-4.55, r), (B.lip - 0.5, r), (B.lip, r - 0.5)], n=120)
    cuts = [lathe("z", [(0, 0), (0, B.recess_r - 0.15), (0.12, B.recess_r), (B.lip - 0.75, B.recess_r), (B.lip + 0.05, B.recess_r + 0.85)], n=72)]
    cuts.append(rod("z", (0, 0), 0.92, -12, 1, n=24))
    cuts.append(rod("z", (0, 0), 1.85, -70, -9, n=28))
    for k in range(8):
        cuts.append(prism("z", wedge((k + 0.5) * math.pi / 4, 7.25, 13, 1.98), -5.6, 4))
    # Bed of the claw, open to the front, and the hole of the ejector.
    e = d.claw
    cuts.append(box(-14, -6.0, e.y - 2.75, e.y + 2.75, -19.2, 4))
    cuts.append(box(-14, -3.9, e.y - 2.75, e.y + 2.75, -4.0, 4))
    cuts.append(rod("z", (d.ejector.x, d.ejector.y), 1.42, -16.0, 1, n=24))
    # Rings turned in the body.
    for z in (-27.0, -29.4, -31.8):
        ring = lathe("z", [(z - 0.45, 9), (z - 0.45, 7.8), (z - 0.2, 7.35), (z + 0.2, 7.35), (z + 0.45, 7.8), (z + 0.45, 9)], n=72) - rod("z", (0, 0), 7.3, z - 2, z + 2, n=60)
        cuts.append(ring)
    s = s - cuts
    pin = lathe("x", [(4.0, 3.2), (11.0, 3.2), (11.0, 3.0), (13.3, 3.0), (13.7, 2.5)], (PIN_Z, 0), 36).turned("z", LOCKED)
    cross = rod("y", (e.pivot[0] - 0.4, e.pivot[2]), 0.95, -4.9, 5.1, 0.1, 20)
    return s.paint("bolt"), pin.paint("pin"), cross.paint("pin")


def extractor():
    """Bar let into the right of the bolt. Its claw reaches round the rim ahead of the face."""
    e = d.claw
    tip, back, front = e.x_free, e.hook_z, e.hook_z + e.hook_len
    plan = [(-9.35, -18.8), (-9.35, front - 0.9), (-8.4, front + 0.05), (tip - 0.9, front + 0.05), (tip, front - 0.75), (tip, back), (-5.35, back), (-5.7, back - 0.4), (-5.9, -3.2), (-6.25, -4.4), (-6.25, -18.8)]
    s = prism("y", plan[::-1], e.y - 2.6, e.y + 2.6, 0.2)
    # Behind the lugs of the barrel no wider than the neck of the bolt, between them no wider than a lug.
    s = s & (rod("z", (0, 0), 9.45, -30, -13.25, n=96) + [rod("z", (0, 0), 7.1, -14, 10, n=96), prism("z", [(-9.4, -1.35), (-4.0, -1.35), (-4.0, 1.35), (-9.4, 1.35)], -4.85, 10, 0.3)])
    s = s - [rod("z", (0, 0), d.ammo.groove_r - 0.05, -2, 10, n=64), rod("y", (e.pivot[0] - 0.4, e.pivot[2]), 1.0, -6, 7, n=20)]
    groove = [prism("x", [(-17.6 + 1.4 * i - 0.3, -4), (-17.6 + 1.4 * i - 0.3, 4), (-17.6 + 1.4 * i + 0.3, 4), (-17.6 + 1.4 * i + 0.3, -4)], -12, -9.1) for i in range(3)]
    return (s - groove).paint("bolt")


def ejector():
    """Plunger, its tip at 0."""
    return lathe("z", [(-15.2, 1.0), (-15.0, 1.3), (-6.2, 1.3), (-6.0, 1.05), (-3.6, 1.05), (-3.4, 1.3), (-0.3, 1.3), (0, 1.0)], n=28).paint("pin")


def firing_pin():
    n = d.pin.length
    return lathe("z", [(-n, 1.4), (-n + 0.4, 1.8), (-76, 1.8), (-75.6, 3.2), (-73.4, 3.2), (-73, 1.7), (-11.4, 1.7), (-10.4, 0.82), (-0.6, 0.72), (-0.15, 0.5), (0, 0)], n=36).paint("pin")


def buffer():
    z = U.z_front
    end = z - U.length
    s = lathe("z", [(end + 5, 8.6), (end + 5.8, 9.3), (z - 5.0, 9.3), (z - 4.6, 12.0), (z - 0.7, 12.0), (z, 11.2)], n=72)
    flats = [box(11.0, 14, -8, 8, z - 5.5, z + 1).turned("z", 2 * math.pi * i / 3) for i in range(3)]
    bump = lathe("z", [(end, 6.8), (end + 1.2, 8.2), (end + 5.6, 8.2)], n=48)
    roll = rod("x", (end + 9, 0), 1.2, -9.4, 9.4, n=20)
    return (s - flats).paint("receiver"), bump.paint("rubber"), roll.paint("pin")


S = d.bspring
STAND = U.z_front - 4.8 - S.z_seat  # from the end of the tube to the flange of the buffer


def buffer_spring(squeeze=0.0):
    path = coil(STAND - squeeze * U.travel, S.coils / 1000, 10.8, S.wire / 2, n=20)
    return tube_along(path, S.wire / 2, 8).paint("spring")
