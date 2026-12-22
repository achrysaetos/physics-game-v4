"""How each material of the pistol looks: one function per material slot."""
import math

import dims as d
import frame as fr
import numpy as np
from noise import bump, fbm, step, streaks, value
from skin import BLACK, CARBON, DUST, STEEL, WORN

A = d.ammo
DOWN = (0, d.DOWN[1], d.DOWN[0])
ACROSS = (0, d.ACROSS[1], d.ACROSS[0])
BRASS_RUB = [0.50, 0.38, 0.19]


def slide(s):
    p, n = s.p, s.n
    x, y, z = p.T
    r = np.hypot(x, y)
    s.base(BLACK, 0.40)
    facing = n[:, 0] * x + n[:, 1] * np.maximum(y, 0) > 0.4 * np.hypot(x, np.maximum(y, 0))
    out = (np.abs(x) > 11.6) | (y > 9.8) | (z > 110) | (z < -59) | (facing & (r > 10.4))
    side = step(0.90, 0.985, np.abs(n[:, 0])) * out
    # Blasted all over, then the flats drawn once along a belt.
    s.blast(0.0040, 1 - 0.8 * side)
    s.brush((0, 0, 1), 0.0016, side, across=5.0, length=30.0)
    s.lay(side, s.col * 1.06, 0.33)
    s.cut((0, 0, 1), 0.55, 0.0035, ~out * (np.abs(n[:, 2]) < 0.4))
    s.cut((0, 1, 0), 0.40, 0.0025, ~out * (np.abs(n[:, 2]) >= 0.4))
    s.lay(~out * 0.6, s.col * 1.10, 0.32)
    zone = 0.45 + 0.55 * step(96, 111, z) + 0.45 * ((z > -5) & (z < 40) & (x < -2)) + 0.35 * step(-48, -60, z) + 0.3 * step(-6, -13, y)
    s.wear(np.clip(zone, 0, 1) * out * 0.9 + 0.35 * ~out)
    # Holster shine along the shoulders and the nose.
    shoulder = step(0.45, 0.70, np.abs(n[:, 0])) * step(0.95, 0.75, np.abs(n[:, 0])) * out
    s.rub((0, 0, 1), np.clip(shoulder * step(20, 90, z) + 0.8 * out * step(92, 112, z), 0, 1) * 0.35, BLACK * 2.1, 0.24, 0.42, 0.75, across=1.6, length=45)
    s.scratch((0.0, 0.04, 1), 0.40 * side, BLACK * 2.6, 0.26, spacing=3.4, keep=0.74, length=34)
    s.scratch((0, 0.7, 1), 0.30 * out, BLACK * 2.6, 0.28, spacing=5.0, length=9, slope=0.25, keep=0.84)
    # Bright line rubbed along the inside of the rail grooves.
    groove = step(8.8, 9.2, np.abs(x)) * (y < -9.7) * ~out
    s.rub((0, 0, 1), groove * 0.9, WORN, 0.2, 0.36, 0.55, across=2.5, length=50)
    s.rub((0, 0, 1), (y < -12.6) * (np.abs(n[:, 1]) > 0.8) * 0.8, WORN, 0.2, 0.40, 0.60, across=1.2, length=70)
    # Breech face: rubbed clean by case heads, ringed with residue.
    face = (n[:, 2] > 0.8) * (np.abs(z) < 0.4) * (r < 5.6)
    s.h += face * 0.0022 * np.sin(2 * math.pi * r / 0.30)
    s.lay(face * (0.60 + 0.5 * (s.fine - 0.5)), [0.34, 0.325, 0.30], 0.27)
    s.lay(face * step(0.40, 0.75, s.cloud) * 0.45, BRASS_RUB, 0.3)
    s.lay(face * (bump(r, 2.45, 0.35) * 0.85 + 0.25 * bump(r, 3.4, 0.9)), CARBON, 0.7, 0.4)
    # Powder residue thickest round the breech, thinning forward along the walls, and round the muzzle.
    gas = np.exp(-np.maximum(np.abs(z - 4) - 5, 0) / 9) * ~out * (y > -9)
    s.film(gas * 0.80 * (1 - 0.75 * face))
    s.film(step(110.4, 111.4, z) * step(12.5, 7.3, r) * 0.75)
    s.film(0.30 * out * np.exp(-np.maximum(np.hypot(z - 8, 0.8 * (y - 3)) - 14, 0) / 7) * (x < 6), CARBON * 1.5, 0.5, 0.7)
    s.grime(0.55)
    s.oil(0.5, np.where(out, 0.5 * step(-4, -12, y), 1.0))
    s.dust(0.45)
    s.prints([((13.1, -1.5, 62), 0.5, 7.0), ((13.1, 0.5, 6), -0.4, 7.5), ((-13.1, -3.0, 78), 0.9, 6.5), ((-13.1, 1.5, -10), -0.3, 6)])


def barrel(s):
    p, n = s.p, s.n
    x, y, z = p.T
    r = np.hypot(x, y)
    s.base(STEEL, 0.24)
    tube = (z > 33.6) & (r > 6)
    hood = (z < 33.6) & (y > -4) & (r > 5.6)
    bore = r < 5.55
    s.cut((0, 0, 1), 0.24, 0.0010, tube)
    s.brush((0, 0, 1), 0.0016, hood, across=5.0, length=25)
    s.brush((1, 0, 0), 0.0012, tube, across=5.0, length=20)
    s.cut((0, 0, 1), 0.6, 0.0035, (y < -5) & (z > 9) & (z < 33))
    # Rubbed by the slide: a bright band at the nose, streaks on the hood, a smile where the roof drags.
    s.lay(tube * step(101, 105, z) * 0.8, STEEL * 1.12, 0.12)
    s.rub((0, 0, 1), hood * 0.65, STEEL * 1.18, 0.10, 0.42, 0.70, across=1.4, length=60)
    s.scratch((0, 0.02, 1), 0.55 * hood, STEEL * 0.62, 0.3, spacing=1.6, keep=0.62, length=30, width=0.06)
    s.scratch((0, 0.02, 1), 0.45 * tube, STEEL * 0.62, 0.25, spacing=2.2, keep=0.66, length=60)
    s.lay(tube * (y > 2) * bump(z, 46 + 0.5 * x * x, 5.0) * step(0.4, 0.6, s.cloud) * 0.5, STEEL * 1.15, 0.11)
    ramp = (z < 9) & (y < -4.0) & (n[:, 2] < 0.1) & (y > -15)
    s.lay(ramp * 0.9, STEEL * 1.05, 0.10)
    s.h = np.where(ramp, 0.15 * s.h, s.h)
    # Residue: rear of the hood, chamber mouth, bore, crown.
    s.film(np.exp(-np.maximum(z - 1.0, 0) / 5.0) * (y > -7) * ~bore * 0.62, CARBON * 2.0, 0.46, 0.6)
    s.lay(bore * (z > 20) * (0.45 + 0.4 * s.fine), [0.12, 0.105, 0.09], 0.36)
    a = np.arctan2(y, x)
    s.lay(bore * (z > 20) * step(0.55, 0.7, value(np.column_stack([a * 3, z * 0.05, z * 0]), 31)) * 0.35, [0.45, 0.27, 0.17], 0.3)
    rays = fbm(np.column_stack([np.cos(a) * 3.5, np.sin(a) * 3.5, r * 0.25]), 4, 33)
    s.lay((z > 112.0) * step(7.1, 4.4, r) * step(0.30, 0.62, rays) * 0.85, CARBON * 1.4, 0.6, 0.5)
    # Straw tint where the chamber runs hot.
    s.lay(hood * 0.25 * step(30, 8, z), [0.55, 0.47, 0.34])
    s.wear(0.4, STEEL * 1.15, 0.13)
    s.grime(0.5)
    s.oil(0.3)
    s.dust(0.3)


def strap(p):
    """Checkering cut in the front and back straps: cover 0..1 and height 0..1 of the points."""
    o = d.mag.origin
    dy, dz = p[:, 1] - o[1], p[:, 2] - o[2]
    e, k = d.ACROSS[1] * dy + d.ACROSS[0] * dz, d.DOWN[1] * dy + d.DOWN[0] * dz
    flat = np.minimum(8.2 - np.abs(p[:, 0]), np.minimum(k - 60, 107 - k))
    on = ((e > fr.FRONT - 1.2) & (e < fr.FRONT + 2.5)) | ((e < fr.BACK + 0.4) & (k > 62))
    pitch = 1.02
    a, b = (p[:, 0] + 0.62 * k) / pitch, (-p[:, 0] + 0.62 * k) / pitch
    ta, tb = 1 - np.abs(2 * (a % 1) - 1), 1 - np.abs(2 * (b % 1) - 1)
    return on * step(0.0, 0.12, flat), np.minimum(np.minimum(ta, tb), 0.8) / 0.8, on * np.exp(-((flat + 0.22) / 0.2) ** 2)


def frame(s):
    p, n = s.p, s.n
    x, y, z = p.T
    s.base([0.47, 0.458, 0.437], 0.40, vary=0.03)
    inner = (s.ao < 0.42) & (np.abs(x) < 12.2)
    s.blast(0.0050)
    s.cut((0, 0, 1), 0.6, 0.0035, inner & (np.abs(n[:, 2]) < 0.5))
    s.lay(inner * 0.4, [0.36, 0.345, 0.32], 0.32)
    cover, point, border = strap(p)
    s.h += cover * 0.20 * (point - 1) - 0.10 * border
    s.shade *= 1 - cover * 0.5 * (1 - point) ** 1.5
    s.lay(cover * step(0.85, 1.0, point) * 0.7, STEEL * 1.1, 0.2)
    s.lay(cover * (1 - point) * 0.45, CARBON * 6, 0.55, 0.6)
    s.wear(0.6, STEEL * 1.08, 0.20)
    s.scratch((0, 0.10, 1), 0.30, STEEL * 1.10, 0.20, spacing=4.2, keep=0.76, length=30)
    s.scratch((0, 1.0, 0.5), 0.30, STEEL * 0.72, 0.36, spacing=5.0, length=9, keep=0.82)
    # Hand polish on the straps, the tang and under the guard.
    s.lay(step(-46, -66, z) * (y < -26) * 0.55, None, 0.27)
    s.lay(step(-58, -62, y) * 0.35, None, 0.30)
    # The slide rides on the rails.
    s.rub((0, 0, 1), (y > -13) * (np.abs(x) > 7) * 0.9, STEEL * 1.15, 0.12, 0.30, 0.55, across=1.5, length=60)
    s.grime(0.7)
    s.film(0.30 * inner + 0.18 * step(-22, -13, y), CARBON * 3, 0.5, 0.7)
    s.oil(0.45, np.where(y > -20, 1.0, 0.35))
    s.dust(0.55)
    s.prints([((-12.9, -30, -8), 0.8, 7.0), ((12.9, -19, 60), 0.2, 6.5)], 1.2)


def small(s):
    x, y, z = s.p.T
    s.base(BLACK * 0.85, 0.42)
    s.blast(0.003)
    s.wear(0.75)
    s.scratch((0, 0.2, 1), 0.35, BLACK * 2.6, 0.26, spacing=2.4, length=10, keep=0.74)
    name = s.named
    # Trigger face shines from the finger, the hammer's face and track from use.
    s.lay(name("trigger") * step(0.3, 0.8, s.n[:, 2]) * step(-10, -18, y) * 0.65, BLACK * 1.7, 0.18)
    s.lay(name("hammer") * (s.n[:, 2] > 0.7) * bump(y, 27, 3.0) * bump(x, 0, 3.0) * 1.2, WORN, 0.2)
    s.rub((1, 0, 0), name("hammer") * (np.hypot(y, z) < 8.3) * (np.abs(s.n[:, 0]) < 0.3), WORN, 0.16, 0.2, 0.5, across=0.5)
    s.lay(name("ejector") * step(-6, 0, z) * 0.6, WORN, 0.2)
    s.lay(name("ejector") * (z > -0.6) * 0.5, BRASS_RUB, 0.3)
    s.rub((0, 0, 1), name("trigger_bar") * (np.abs(s.n[:, 0]) > 0.8) * 0.6, WORN, 0.22, 0.52, 0.72, across=1.1, length=40)
    claw = name("extractor") * step(17, 22, z)
    s.lay(claw * (x > 1.4) * 0.7, WORN, 0.22)
    s.lay(claw * (x > 2.4) * step(0.45, 0.6, s.fine) * 0.5, BRASS_RUB, 0.28)
    s.film(claw * 0.45)
    s.brush((0, 0, 1), 0.0016, name("extractor") * (np.abs(s.n[:, 0]) > 0.8), across=5, length=20)
    s.lay((name("slide_stop") | name("decocker") | name("mag_catch")) * step(0.6, 0.9, s.n[:, 0]) * step(15.8, 16.8, x + 13.5 * name("decocker")) * 0.4, BLACK * 2.0, 0.25)
    s.grime(0.6)
    s.oil(0.45)
    s.dust(0.5)


def pin(s):
    s.base(STEEL * 0.92, 0.22)
    s.brush((0.3, 1, 0.2), 0.0012, across=4)
    s.wear(0.4, STEEL * 1.1, 0.15)
    s.film(0.25, CARBON * 5, 0.42, 0.7)
    s.grime(0.8)
    s.oil(0.3)
    s.dust(0.4)


def sight(s):
    s.base(BLACK * 0.55, 0.55)
    s.blast(0.004)
    s.cut((0, 1, 0), 0.45, 0.012, (s.n[:, 2] < -0.6) & (s.p[:, 2] < -40))
    s.wear(0.55)
    s.grime(0.4)
    s.dust(0.8)


def white(s):
    s.base([0.66, 0.67, 0.58], 0.42, 0.0, 0.05)
    s.lay(step(0.5, 0.8, s.fine) * 0.25, [0.35, 0.33, 0.28], 0.6)


def panel_coordinates(p):
    """Undo frame.panel_edge: distance to the panel's rim, and (e, k), in mm."""
    o = d.mag.origin
    dy, dz = p[:, 1] - o[1], p[:, 2] - o[2]
    e = d.ACROSS[1] * dy + d.ACROSS[0] * dz
    k = d.DOWN[1] * dy + d.DOWN[0] * dz
    u = (e + 9.6) / 36.6
    for _ in range(4):
        flat = -9.6 + 36.6 * u
        top = 30.2 + (12.0 - flat) * 0.29 - 1.4 * np.cos((u - 0.5) * 3)
        v = np.clip((k - top) / (108.5 - top), 0, 1)
        u = np.clip((e + 1.6 * np.sin(math.pi * v) * (1 - u) + 9.6) / 36.6, 0, 1)
    ax, ay = np.abs((u - 0.5) * 36.6), np.abs((v - 0.5) * 77.0)
    cx, cy = ax - (18.3 - 6), ay - (38.5 - 6)
    corner = 6 - np.hypot(np.maximum(cx, 0), np.maximum(cy, 0))
    return np.where((cx > 0) & (cy > 0), corner, np.minimum(18.3 - ax, 38.5 - ay)), e, k


def grip(s):
    """Laminate in black and dark grey, cut through in contours where the panel curves, chequered inside a border."""
    x = np.abs(s.p[:, 0])
    rim, e, k = panel_coordinates(s.p)
    s.base([0.022, 0.0225, 0.024], 0.48, 0.0, 0.05)
    sheet = (x + 0.10 * (value(s.p * 0.25, 81) - 0.5)) / 0.42
    band = step(0.42, 0.5, np.abs(sheet % 2 - 1))
    s.lay(band * 0.8, [0.037, 0.038, 0.041], 0.50)
    weave = np.sin(2 * math.pi * e / 0.55) * np.sin(2 * math.pi * k / 0.55)
    s.col *= (1 + 0.10 * weave)[:, None]
    s.h += 0.0025 * weave
    holes = np.minimum(np.hypot(e - fr.SCREWS[0][0], k - fr.SCREWS[0][1]), np.hypot(e - fr.SCREWS[1][0], k - fr.SCREWS[1][1]))
    inside = np.minimum(rim - 5.2, holes - 5.6)
    field = step(0.0, 0.12, inside)
    pitch, c = 1.27, (math.cos(0.52), math.sin(0.52))
    a, b = (e * c[0] + k * c[1]) / pitch, (-e * c[0] + k * c[1]) / pitch
    ta, tb = 1 - np.abs(2 * (a % 1) - 1), 1 - np.abs(2 * (b % 1) - 1)
    point = np.minimum(np.minimum(ta, tb), 0.80) / 0.80
    # The palm and the finger tips have rounded the points off.
    worn = np.clip(bump(k, 62, 26) * bump(e, 0, 14) + 0.5 * (s.broad - 0.5), 0, 1)
    depth = 0.27 - 0.07 * worn
    s.h += field * depth * (np.minimum(point, 1 - 0.18 * worn) - 1) - 0.14 * np.exp(-((inside + 0.15) / 0.22) ** 2)
    s.shade *= 1 - field * 0.55 * (1 - point) ** 1.5
    tops = field * step(0.80, 1.0, point)
    s.lay(tops * (0.20 + 0.5 * worn), [0.060, 0.061, 0.063], 0.36)
    s.lay((1 - field) * 0.7, None, 0.36)
    s.brush((0, 1, 0.33), 0.0014, 1 - field, across=4)
    # Skin oil and lint low in the grooves.
    s.lay(field * (1 - point) * (0.10 + 0.25 * step(0.50, 0.70, s.cloud)), DUST * 0.5, 0.85)
    s.wear(0.35, [0.075, 0.076, 0.078], 0.4)
    s.metal[:] = 0
    s.dust(0.5)


def magazine(s):
    x, y, z = s.p.T
    s.base([0.066, 0.069, 0.076], 0.30)
    s.brush(DOWN, 0.0012, 1.0, across=4, length=40)
    s.wear(0.8, WORN, 0.18)
    e = y * d.ACROSS[1] + z * d.ACROSS[0]
    t = s.p @ np.asarray(DOWN, np.float32)
    sides = np.abs(s.n[:, 0]) > 0.8
    # Every trip up the well draws the same lines down the sides.
    s.scratch(DOWN, 0.45 * sides, [0.17, 0.168, 0.165], 0.22, spacing=1.7, length=90, keep=0.50, width=0.07)
    s.rub(DOWN, sides * (bump(e, d.E_REAR + 1.0, 1.4) + bump(e, d.E_FRONT - 3.5, 1.2) + 0.25) * 0.6, WORN * 0.8, 0.2, 0.46, 0.70, across=1.4, length=70)
    # Feed lips, bright where rounds and the slide pass.
    s.rub((0, 0, 1), step(-10, -5, y) * 0.95, WORN * 1.1, 0.16, 0.30, 0.55, across=0.8, length=30)
    s.lay(step(-10, -5, y) * step(0.50, 0.70, s.cloud) * 0.35, BRASS_RUB, 0.28)
    seam = np.exp(-(x / 0.55) ** 2) * (e < d.E_REAR - 0.5)
    s.h += seam * 0.03 * (0.6 + 0.4 * np.sin(2 * math.pi * t / 1.1))
    s.lay(seam * 0.35, [0.16, 0.15, 0.15], 0.4)
    s.grime(0.45)
    s.oil(0.4)
    s.dust(0.4)


def polymer(s, col=(0.020, 0.020, 0.021)):
    s.base(col, 0.52, 0.0, 0.05)
    s.blast(0.010)
    s.lay(step(0.3, 0.9, s.edge) * 0.4, np.asarray(col) * 1.9, 0.38)
    s.scratch((1, 0.1, 0.4), 0.3, np.asarray(col) * 2.4, 0.5, spacing=3.0, length=8, keep=0.74)
    s.metal[:] = 0
    s.grime(0.3)
    s.dust(0.6)


def follower(s):
    x, y, z = s.p.T
    polymer(s, (0.30, 0.075, 0.018))
    # Rounds polish a track down the trough and leave their dirt either side of it.
    s.rub((0, 0, 1), (s.n[:, 1] > 0.5) * 0.6, [0.33, 0.10, 0.035], 0.26, 0.35, 0.6, across=0.7, length=30)
    s.lay((s.n[:, 1] > 0.3) * step(0.40, 0.70, streaks(s.p, (0, 0, 1), 88, 0.9, 20)) * 0.45, [0.09, 0.040, 0.02], 0.45)
    s.metal[:] = 0


def brass(s):
    x, y, z = s.p.T
    fired = s.named("round_9mm_empty")
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    s.base([0.78, 0.545, 0.235], 0.20)
    s.lay(step(0.42, 0.75, s.broad) * 0.30, [0.62, 0.39, 0.15], 0.27)
    wall = np.abs(s.n[:, 2]) < 0.5
    outer = wall & (r > 4.55)
    ring = np.column_stack([np.cos(a) * 34, np.sin(a) * 34, z * 0.10])
    s.h += outer * 0.0026 * ((value(ring, 90) - 0.5) + (value(ring * [2.2, 2.2, 1.4], 91) - 0.5))
    head = (s.n[:, 2] < -0.6) & (z < 0.5)
    s.h += head * 0.0018 * np.sin(2 * math.pi * r / 0.24) * (0.4 + value(np.column_stack([r * 2, r * 0, r * 0]), 92))
    s.lay((z < A.groove_z + 0.1) * (z > A.rim_t - 0.1) * 0.5, [0.55, 0.36, 0.14], 0.33)
    s.scratch((0, 0.0, 1), 0.45 * outer, [0.90, 0.68, 0.36], 0.12, spacing=0.9, length=9, keep=0.62, depth=0.0015, width=0.04)
    s.scratch((1, 0.4, 0.2), 0.35, [0.55, 0.36, 0.13], 0.3, spacing=2.2, length=5, keep=0.78, depth=0.002)
    s.grime(0.7, [0.10, 0.065, 0.03], 0.5)
    flame = fbm(np.column_stack([np.cos(a) * 1.6, np.sin(a) * 1.6, z * 0.10]), 4, 95)
    soot = step(A.case_length - 13 * (flame - 0.22), A.case_length - 0.2, z) * outer * fired
    s.lay(soot * 0.80, [0.050, 0.040, 0.030], 0.55, 0.45)
    s.lay(fired * (step(A.case_length - 1.2, A.case_length, z)) * 0.5, [0.03, 0.026, 0.022], 0.7, 0.3)
    inside = fired & (r < 4.6) & (z > 0.9) & ~head
    s.lay(inside * (0.90 + 0.1 * s.fine), [0.030, 0.025, 0.020], 0.72, 0.2)
    s.lay(fired * outer * step(0.45, 0.8, s.fine) * 0.25, [0.42, 0.27, 0.11], 0.35)
    # Bright nick from the claw, scuff from the ejector and the port.
    s.lay(fired * (z < 1.4) * (x < -3.6) * np.exp(-(y / 1.3) ** 2) * 0.8, [0.93, 0.72, 0.40], 0.13)
    s.lay(fired * head * np.exp(-(((x - 3.6) ** 2 + (y + 2.6) ** 2) / 0.5)) * 0.9, [0.93, 0.72, 0.40], 0.14)
    s.h -= fired * head * 0.05 * np.exp(-(((x - 3.6) ** 2 + (y + 2.6) ** 2) / 0.25))


def primer(s):
    r = np.hypot(s.p[:, 0], s.p[:, 1])
    s.base([0.66, 0.62, 0.55], 0.20)
    s.h += 0.0008 * np.sin(2 * math.pi * r / 0.2)
    fired = s.named("round_9mm_empty")
    s.lay(fired * step(1.7, 2.15, r) * 0.7, [0.05, 0.045, 0.04], 0.6, 0.4)
    s.lay(fired * step(1.0, 0.4, r) * 0.35, [0.45, 0.42, 0.38], 0.32)
    s.grime(0.8)


def copper(s):
    x, y, z = s.p.T
    fired = s.named("round_9mm_bullet")
    s.base([0.76, 0.395, 0.235], 0.21)
    s.lay(step(0.42, 0.75, s.broad) * 0.3, [0.55, 0.25, 0.14], 0.3)
    s.brush((0, 0, 1), 0.0018, 1.0, across=5, length=8)
    s.scratch((0.2, 0, 1), 0.3, [0.88, 0.55, 0.38], 0.14, spacing=1.6, length=8, keep=0.7, depth=0.001)
    s.lay(fired * (z < A.bullet_base + 0.2) * 0.85, [0.16, 0.155, 0.16], 0.55)
    s.lay(fired * step(0.45, 0.75, value(np.column_stack([np.arctan2(y, x) * 4, z * 0.15, z * 0]), 97)) * 0.45, [0.14, 0.09, 0.07], 0.5)
    s.grime(0.5)


FINISH = {f.__name__: f for f in (slide, frame, small, pin, sight, white, grip, magazine, polymer, follower, brass, primer, copper)}
FINISH["steel"] = barrel
