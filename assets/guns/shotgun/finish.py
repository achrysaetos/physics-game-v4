"""How each material of the shotgun looks: one function per material slot."""
import math
from pathlib import Path

import cartridge as ct
import dims as d
import furniture as fu
import numpy as np
from metals import polymer
from noise import bump, fbm, hairlines, step, streaks, value
from PIL import Image, ImageDraw, ImageFont
from skin import CARBON, DUST, STEEL, WORN

BLUE = np.array([0.066, 0.072, 0.094], np.float32)
PLUM = np.array([0.105, 0.080, 0.078], np.float32)  # blueing that has gone thin turns brown
PHOSPHATE = np.array([0.118, 0.117, 0.113], np.float32)
ANODIZE = np.array([0.062, 0.061, 0.062], np.float32)
WALNUT = np.array([0.120, 0.050, 0.021], np.float32)
BRASS = np.array([0.80, 0.565, 0.235], np.float32)
RED = np.array([0.400, 0.010, 0.012], np.float32)
TUBE = d.tube.y
FINEST = 2.6  # lines to a mm that the texels of a gun this long can still show


def thin(s, amount, reach=0.0):
    """Blueing worn off: brown first, then the steel under it."""
    a = np.clip(amount, 0, 1)
    s.wear(a * 0.75, PLUM * 1.5, 0.30, reach + 0.16)
    s.wear(a, STEEL * 0.95, 0.20, reach)


def blued(s):
    x, y, z = s.p.T
    n = s.n
    frame, bar = s.named("frame"), s.named("barrel")
    s.base(BLUE, 0.235, vary=0.05)
    r, rt = np.hypot(x, y), np.hypot(x, y - TUBE)
    box = frame & (z < d.FRONT + 0.1)
    inner = (box & (s.ao < 0.45) & (np.abs(x) < 16.2) & (y < 15.6)) | (r < 12.9) & bar & (np.abs(z) < 60)
    round_ = ~box
    # Polished lengthwise before it was blued.
    s.brush((0, 0, 1), 0.0016, ~inner, across=1.2, length=34, finest=FINEST)
    s.blast(0.0045, (box & (n[:, 1] > 0.9) & (np.abs(x) < 2.3)) * 1.0)
    s.rough += 0.20 * (box & (n[:, 1] > 0.85) & (np.abs(x) < 2.3) & (y > 17))
    s.cut((0, 0, 1), 0.8, 0.0050, inner & (np.abs(n[:, 2]) < 0.5))
    s.rough += 0.12 * inner
    # Where it is carried, gripped and laid down the blue has gone thin.
    carry = box * ~inner * (np.exp(-((z + 28) / 46) ** 2) * step(-26, -46, y) + 0.7 * np.exp(-(((z + 185) / 20) ** 2)) * step(-20, -46, y))
    s.lay(carry * step(0.34, 0.62, s.broad) * 0.55, PLUM * 1.3, 0.27)
    s.lay(carry * step(0.46, 0.70, s.broad + 0.25 * (s.fine - 0.5)) * 0.45, STEEL * 0.62, 0.24)
    zone = np.full(len(x), 0.62)
    zone += 0.3 * (z > 440) + 0.25 * carry + 0.2 * (y < -45)
    thin(s, zone)
    # Hulls have knocked the rim of the port bright, shells the rim of the loading port.
    port = box * (x < -d.WIDE + 1.2) * np.exp(-np.maximum(np.hypot(np.maximum(np.abs(z + 46) - 42.5, 0), np.maximum(np.abs(y - 0.4) - 14.6, 0)) - 0.6, 0) / 0.5)
    s.lay(port * step(0.30, 0.62, s.fine) * 0.55, STEEL, 0.2)
    low = box * (y < d.BELLY + 5.5) * np.exp(-np.maximum(np.abs(np.abs(x) - 12.5) - 0.8, 0) / 0.6) * step(-76, -70, z) * step(-4, -12, z)
    s.lay(low * step(0.25, 0.6, s.fine) * 0.7, STEEL, 0.2)
    # The fore-end's sleeve has drawn its lines on the tube, the bars and the bolt theirs inside.
    way = frame & (z > 16) & (z < 400) & (rt < 13.2)
    s.rub((0, 0, 1), way * step(300, 292, z) * (0.35 + 0.65 * (np.abs(n[:, 0]) > 0.72)) * 0.85, STEEL * 0.95, 0.17, 0.46, 0.68, across=0.9, length=90, finest=FINEST)
    s.rub((0, 0, 1), inner * box * 0.75, STEEL * 0.8, 0.22, 0.44, 0.68, across=0.9, length=70, finest=FINEST)
    s.scratch((0, 0.05, 1), 0.30 * ~inner, PLUM * 2.0, 0.24, spacing=4.2, keep=0.78, length=34, width=0.13)
    s.scratch((0, 1.0, 0.5), 0.26 * ~inner, STEEL * 0.6, 0.22, spacing=7.5, keep=0.84, length=9, width=0.12)
    s.scratch((0, 0.0, 1), 0.35 * bar * round_ * (z > 14), PLUM * 1.9, 0.24, spacing=4.0, keep=0.80, length=46, width=0.13)
    # Chamber and bore.
    s.lay(bar * (r < 11.6) * (z > 0) * (z < 74) * 0.85, STEEL * 0.92, 0.15)
    s.lay(bar * (r < 9.6) * (z > 74) * 0.75, [0.20, 0.19, 0.18], 0.24)
    s.film(bar * (z > 460) * (r < 10.6) * 0.55, CARBON * 1.6, 0.6, 0.3)
    s.film(inner * 0.35, CARBON * 1.8, 0.45, 0.6)
    s.film(0.30 * box * (x < -14) * np.exp(-np.maximum(np.hypot(z + 46, 1.8 * y) - 44, 0) / 6), CARBON * 1.8, 0.5, 0.6)
    # A little rust has started where sweat was not wiped off.
    rust = step(0.60, 0.72, fbm(s.p * 0.55, 5, 310)) * step(0.52, 0.66, s.broad) * ~inner * step(0.35, 0.7, s.pit + 0.6 * carry)
    s.lay(rust * 0.55, [0.115, 0.050, 0.024], 0.72, 0.25)
    s.h += 0.006 * rust * s.fine
    s.grime(0.6)
    s.oil(0.40, np.where(inner, 1.0, 0.6))
    s.dust(0.45)
    s.prints([((17.0, -24, -52), 0.5, 7.5), ((17.0, -30, -98), -0.4, 7.5), ((-17.0, -26, -110), 0.3, 7.5), ((-17.0, -34, -28), -0.3, 7.0), ((-17.0, 3, -118), 0.8, 7.0)], 1.0)


def steel(s):
    """Sleeve of the fore-end, bare."""
    s.base(STEEL * 0.8, 0.28)
    s.brush((1, 0, 0), 0.0015, across=1.2, finest=FINEST)
    s.rub((0, 0, 1), 0.6, STEEL * 1.1, 0.17, across=1.2, length=60, finest=FINEST)
    s.grime(0.6)
    s.oil(0.6)


def bar(s):
    """Action bars: drawn steel, streaked bright by the slots they run in."""
    x, y, z = s.p.T
    s.base(STEEL * 0.62, 0.32)
    s.brush((0, 0, 1), 0.0016, across=1.2, length=40, finest=FINEST)
    s.lay(step(0.35, 0.7, s.broad) * 0.35, STEEL * 0.42, 0.38)
    s.rub((0, 0, 1), 0.85, STEEL * 1.12, 0.15, 0.40, 0.66, across=1.2, length=96, finest=FINEST)
    s.wear(0.9, STEEL * 1.15, 0.15, 0.05)
    s.film(0.22 * step(20, -60, z), CARBON * 1.8, 0.42, 0.6)
    s.grime(0.6)
    s.oil(0.7)
    s.dust(0.35)


def bolt(s):
    """Bright all over, its flanks lined by the receiver."""
    x, y, z = s.p.T
    r = np.hypot(x, y)
    main, claw = s.named("bolt"), s.named("extractor")
    s.base(STEEL * 0.86, 0.23, vary=0.04)
    s.brush((0, 0, 1), 0.0013, np.abs(s.n[:, 2]) < 0.6, across=1.2, length=30, finest=FINEST)
    s.lay(step(0.40, 0.75, s.broad) * 0.25, STEEL * 0.66, 0.30)
    side = main * (np.abs(s.n[:, 0]) > 0.75)
    s.rub((0, 0, 1), side * 0.8, STEEL * 1.12, 0.12, 0.42, 0.66, across=1.2, length=76, finest=FINEST)
    s.scratch((0, 0.03, 1), 0.55 * main, STEEL * 0.45, 0.32, spacing=1.7, keep=0.66, length=48)
    s.scratch((0, 0.05, 1), 0.45 * main, STEEL * 1.2, 0.12, spacing=2.3, keep=0.66, length=36)
    face = main * (s.n[:, 2] > 0.7) * (z > -1.0)
    s.h += face * 0.0024 * np.sin(2 * math.pi * r / 0.34)
    s.lay(face * step(0.40, 0.72, s.cloud) * 0.45, [0.50, 0.38, 0.19], 0.28)
    s.lay(face * (bump(r, 4.4, 0.35) * 0.8 + 0.4 * bump(r, 6.0, 1.3)), CARBON, 0.65, 0.4)
    # Dark claw and blade in the bright bolt.
    s.lay((claw | s.named("ejector")) * 0.75, [0.16, 0.158, 0.155], 0.32)
    s.lay(claw * step(20, 26, z) * 0.7, STEEL, 0.17)
    s.film(np.clip(0.42 * step(-30, -2, z + 24 * claw) + 0.2 * (s.ao < 0.5), 0, 0.7), CARBON * 1.9, 0.42, 0.6)
    s.wear(0.7, STEEL * 1.15, 0.14)
    s.grime(0.75)
    s.oil(0.6)
    s.dust(0.2)


def carrier(s):
    s.base(PHOSPHATE, 0.44)
    s.blast(0.0050)
    s.rub((0, 0, 1), 0.9, STEEL * 0.95, 0.18, 0.44, 0.70, across=1.2, length=60, finest=FINEST)
    s.wear(0.8, STEEL, 0.18, 0.04)
    s.film(0.25, CARBON * 2, 0.45, 0.6)
    s.grime(0.6)
    s.oil(0.7)


def stamped(s):
    """Sheet steel, grey phosphate over the marks of the press. Shells and thumbs have worn the lifter."""
    x, y, z = s.p.T
    s.base(PHOSPHATE * 1.25, 0.42)
    s.blast(0.0040)
    s.brush((0, 0, 1), 0.0010, across=1.2, length=30, finest=FINEST)
    lift = s.named("lifter")
    near = lift * step(76, 84, z)
    s.rub((0, 0, 1), near * (s.n[:, 1] > 0.3) * 0.95, STEEL * 1.05, 0.16, 0.32, 0.58, across=1.0, length=50, finest=FINEST)
    under = near * (s.n[:, 1] < -0.6)
    s.lay(under * step(0.30, 0.62, s.broad) * 0.55, STEEL * 0.75, 0.22)
    s.rub((0, 0, 1), under * 0.8, STEEL, 0.17, 0.42, 0.66, across=1.2, length=40, finest=FINEST)
    s.lay(under * step(0.5, 0.75, s.fine) * step(0.45, 0.65, s.cloud) * 0.25, [0.50, 0.38, 0.19], 0.3)
    hooks = s.like("latch") | s.like("stop")
    s.lay(hooks * step(80, 86, z) * 0.7, STEEL * 1.05, 0.16)
    s.wear(0.85, STEEL, 0.18, 0.03)
    s.scratch((0, 0.1, 1), 0.4, STEEL * 0.95, 0.2, spacing=2.2, length=26, keep=0.7)
    s.grime(0.6)
    s.oil(0.45)
    s.dust(0.45)


def small(s):
    x, y, z = s.p.T
    s.base(BLUE * 1.15, 0.33)
    s.blast(0.0030)
    lever = s.named("action_lock") * step(24, 28, z) * (s.n[:, 0] > 0.4)
    s.lay(lever * step(0.32, 0.65, s.broad) * 0.55, STEEL * 0.7, 0.22)
    s.lay(s.named("safety") * (np.abs(s.n[:, 0]) > 0.6) * step(0.35, 0.7, s.broad) * 0.5, STEEL * 0.75, 0.22)
    s.lay(s.named("hammer") * (s.n[:, 2] > 0.7) * (y > 26) * 0.75, STEEL * 1.05, 0.17)
    s.wear(0.85, STEEL * 0.95, 0.2)
    s.scratch((0, 0.3, 1), 0.35, PLUM * 2, 0.26, spacing=2.4, length=10, keep=0.74)
    s.grime(0.7)
    s.oil(0.4)
    s.dust(0.5)


def trigger(s):
    """Blued once. The finger has polished its face."""
    x, y, z = s.p.T
    s.base(BLUE * 1.2, 0.26)
    s.brush((0, 1, 0), 0.0012, across=1.2, length=14, finest=FINEST)
    s.lay(step(0.1, 0.8, s.n[:, 2]) * step(-8, -16, y) * 0.8, STEEL * 0.95, 0.16)
    s.wear(0.8, STEEL, 0.18, 0.05)
    s.grime(0.6)
    s.dust(0.4)


def pin(s):
    s.base(STEEL * 0.72, 0.28)
    s.brush((0.3, 1, 0.2), 0.0014, across=1.2, finest=FINEST)
    s.lay(step(0.45, 0.7, s.cloud) * 0.5, PLUM * 1.8, 0.34)
    s.wear(0.6, STEEL * 1.1, 0.16)
    s.grime(0.85)
    s.dust(0.4)


def plate(s):
    """Trigger plate: black hard coat on a blasted casting."""
    x, y, z = s.p.T
    s.base(ANODIZE, 0.46, vary=0.05)
    s.blast(0.0068)
    bow = step(-64, -70, y)
    s.wear(0.55 + 0.35 * bow, ANODIZE * 2.8, 0.30, 0.14)
    s.wear(0.55 + 0.4 * bow, [0.62, 0.615, 0.60], 0.24, -0.05)
    s.scratch((0, 0.1, 1), 0.4, ANODIZE * 2.6, 0.34, spacing=3.4, keep=0.74, length=20)
    s.scratch((1, 0.2, 0.3), 0.35 * bow, ANODIZE * 3, 0.34, spacing=2.6, keep=0.76, length=8)
    s.grime(0.6)
    s.dust(0.7)
    s.prints([((10.6, -55, -118), 0.3, 6.5), ((-10.6, -56, -112), -0.5, 6.5)], 1.0)


# ---------- wood ----------

FALL = 0.13  # the grain runs down toward the butt


def grain(s):
    """How far through the year rings each point lies, and the fibres along them."""
    x, y, z = s.p.T
    v = y - FALL * (z + 200)
    q = np.column_stack([x, v, z])
    sway = 9.0 * (fbm(np.column_stack([x * 0.012, v * 0.016, z * 0.0048]), 3, 201) - 0.5) + 2.2 * (fbm(np.column_stack([x * 0.05, v * 0.05, z * 0.012]), 3, 202) - 0.5)
    ring = np.hypot(x * 0.9 + 16 + 1.6 * sway, 0.55 * (v + 150) + 3.4 * sway) / 3.4
    fibre = streaks(q, (0, 0, 1), 203, 2.4, 34.0)
    return q, ring, fibre


def walnut(s):
    """Oiled black walnut: year rings, dark streaks, pores, dents, and the polish of hands."""
    x, y, z = s.p.T
    s.base(WALNUT, 0.36, 0.0, 0.06)
    q, ring, fibre = grain(s)
    phase = ring % 1.0
    late = step(0.35, 0.95, phase) * (1 - step(0.95, 1.0, phase))
    s.lay(late * (0.40 + 0.5 * (fibre - 0.4)), WALNUT * [0.52, 0.47, 0.44], 0.38)
    s.lay(step(0.52, 0.72, fibre) * 0.45, WALNUT * [1.45, 1.52, 1.55], 0.34)
    s.lay(step(0.50, 0.30, fibre) * 0.45, WALNUT * [0.58, 0.52, 0.50], 0.38)
    # Broad smoky bands, and a purple cast here and there.
    smoke = fbm(np.column_stack([ring * 0.45, x * 0.01, z * 0.004]), 4, 205)
    s.lay(step(0.50, 0.68, smoke) * 0.60, WALNUT * [0.42, 0.38, 0.42], 0.38)
    s.lay(step(0.48, 0.32, smoke) * 0.35, WALNUT * [1.5, 1.5, 1.4], 0.34)
    # Curl under the finish: light and dark across the grain.
    curl = value(np.column_stack([x * 0.03, y * 0.05, z * 0.17]), 206) - 0.5
    s.col *= (1 + 0.16 * curl * step(0.42, 0.62, fbm(s.p * 0.02, 2, 207)))[:, None]
    # Pores: short dark grooves that the oil never filled.
    a = (0, FALL, 1)
    pore = np.maximum(hairlines(s.p, s.n, a, 210, spacing=0.95, length=5.5, slope=0.05, keep=0.40, width=0.13), hairlines(s.p, s.n, a, 211, spacing=0.80, length=3.6, slope=0.05, keep=0.50, width=0.11))
    pore = pore * (0.45 + 0.55 * step(0.25, 0.75, late + 0.3 * s.cloud))
    s.lay(pore * 0.75, WALNUT * 0.24, 0.62)
    s.h -= 0.035 * pore
    s.h += 0.010 * (fibre - 0.5)
    fore = s.named("forend")
    grip = ~fore & checkered(s)
    # Hands darken and polish the wrist, the grip and the fore-end.
    hand = np.where(fore, 0.8, np.exp(-((z + 246) / 46) ** 2))
    s.lay(hand * step(0.30, 0.65, s.broad) * 0.40, s.col * 0.62, 0.27)
    # Corners rubbed thin, and pale dry wood where something hard has nicked them.
    dry = np.array([0.245, 0.140, 0.075], np.float32)
    s.wear(0.30 + 0.15 * (z < -455), WALNUT * [1.5, 1.6, 1.7], 0.44, -0.02)
    s.wear(0.60, dry, 0.62, -0.34)
    off = ~grip
    s.scratch((0, 0.35, 1), 0.42 * off, dry * 0.85, 0.60, spacing=9.0, length=20, keep=0.84, width=0.15, depth=0.03)
    s.scratch((0, 1, 0.3), 0.36 * off, dry * 0.75, 0.60, spacing=11.0, length=10, keep=0.86, width=0.15, depth=0.03)
    # Strokes that marked the finish and did not go through it.
    s.scratch((0, 0.2, 1), 0.30 * off, s.col * 1.35, 0.46, spacing=3.4, length=14, keep=0.78, width=0.12, depth=0.006)
    # Oil gone dull in clouds.
    s.rough += 0.10 * step(0.45, 0.70, s.cloud) * (1 - 0.7 * hand)
    s.metal[:] = 0
    s.grime(0.85, WALNUT * 0.16, 0.66)
    s.metal[:] = 0
    s.dust(0.55)
    s.metal[:] = 0


def checkered(s, pitch=1.55, deep=0.26):
    """Two panels of cut diamonds on the grip, with a double border. Returns where they are."""
    x, y, z = s.p.T
    side = np.abs(s.n[:, 0]) > 0.25
    e, k = z + 243.0, y + 66.0
    c, t = math.cos(0.62), math.sin(0.62)
    along, across = -e * t - k * c, e * c - k * t  # down the grip, and forward across it
    edge = np.minimum(np.minimum(along + 29 - 0.30 * across, 33 - along + 0.25 * across), 15.5 - np.abs(across + 0.5) - 0.0035 * (along - 2) ** 2)
    field = side * step(0.9, 1.3, edge)
    h = 0.0
    for a in (0.32, -0.32):
        u = (along * math.sin(a + 0.85) + across * math.cos(a + 0.85) if a > 0 else along * math.sin(a - 0.85) + across * math.cos(a - 0.85)) / pitch
        h = np.maximum(h, np.abs((u % 1.0) - 0.5) * 2)
    tip = 1 - h  # 1 on the points of the diamonds, 0 in the grooves
    s.h -= field * deep * np.clip(1 - 1.15 * tip, 0, 1)
    s.shade *= 1 - 0.34 * field * step(0.55, 0.05, tip)
    s.lay(field * step(0.45, 0.0, tip) * 0.75, WALNUT * 0.26, 0.62)
    s.lay(field * step(0.62, 0.95, tip) * (0.20 + 0.5 * step(0.4, 0.7, s.broad)), WALNUT * 1.5, 0.30)
    for at in (0.55, -0.75):
        line = side * bump(edge, at, 0.22)
        s.h -= 0.20 * line
        s.lay(line * 0.7, WALNUT * 0.25, 0.6)
    return side & (edge > -1.2)


def rubber(s):
    s.base([0.052, 0.030, 0.021], 0.62, 0.0, 0.06)
    s.blast(0.014)
    s.lay(step(0.3, 0.9, s.edge) * 0.4, [0.095, 0.062, 0.046], 0.5)
    s.lay(step(0.55, 0.72, s.cloud) * 0.3, DUST * 0.45, 0.85)
    s.metal[:] = 0
    s.grime(0.4)
    s.metal[:] = 0
    s.dust(0.9)
    s.metal[:] = 0


def spacer(s):
    polymer(s, (0.014, 0.014, 0.014))
    s.metal[:] = 0


def follower(s):
    polymer(s, (0.52, 0.115, 0.010))
    s.rub((0, 0, 1), 0.5, [0.62, 0.20, 0.04], 0.3, 0.4, 0.65, across=0.8, length=30)
    s.lay(step(0.5, 0.75, s.cloud) * 0.3, [0.12, 0.05, 0.02], 0.5)
    s.metal[:] = 0


def bead(s):
    s.base(BRASS, 0.18)
    s.lay(step(0.42, 0.7, s.cloud) * 0.45, [0.42, 0.26, 0.10], 0.32)
    s.grime(0.6)


def red(s):
    s.base([0.55, 0.012, 0.010], 0.42, 0.0, 0.05)
    s.lay(step(0.55, 0.8, s.fine) * 0.3, [0.10, 0.03, 0.03], 0.6)
    s.metal[:] = 0


# ---------- shells ----------

PX = 24  # pixels of lettering per mm
FONT = Path(__file__).parents[1] / "common/roboto-condensed-bold.ttf"


def lettering():
    """Print on the hull, unrolled: across is round the shell, up is along it."""
    r = ct.WALL
    im = Image.new("L", (round(2 * math.pi * r * PX), 40 * PX), 0)
    dr = ImageDraw.Draw(im)
    w = im.width

    def put(words, size, at, up):
        f = ImageFont.truetype(str(FONT), round(size * PX))
        a, b, c, e = dr.textbbox((0, 0), words, font=f)
        t = Image.new("L", (c - a, e - b), 0)
        ImageDraw.Draw(t).text((-a, -b), words, font=f, fill=255)
        t = t.rotate(90, expand=True)
        im.paste(t, (round(at * w - t.width / 2), round(im.height - up * PX - t.height)))

    for k in (0.0, 0.5):
        put("00 BUCK", 6.4, 0.17 + k, 4.0)
        put("9 PELLETS", 3.4, 0.285 + k, 4.2)
        put("12 GA   2\u00be IN", 3.4, 0.36 + k, 4.2)
        dr.rectangle([round((0.085 + k) * w), im.height - round(35 * PX), round((0.085 + k) * w) + round(0.5 * PX), im.height - round(3.2 * PX)], fill=255)
        dr.rectangle([round((0.415 + k) * w), im.height - round(35 * PX), round((0.415 + k) * w) + round(0.5 * PX), im.height - round(3.2 * PX)], fill=255)
    return np.asarray(im, np.float32) / 255


def printed(a, z):
    """Ink 0..1 at angle `a` and height `z` of the hull."""
    im = lettering()
    h, w = im.shape
    u = (a / (2 * math.pi) % 1.0) * w - 0.5
    v = h - (z - ct.HEAD) * PX - 0.5
    i, j = np.floor(u).astype(int), np.floor(v).astype(int)
    f, g = u - i, v - j
    at = lambda p, q: im[np.clip(q, 0, h - 1), p % w] * ((q >= 0) & (q < h))
    return (at(i, j) * (1 - f) + at(i + 1, j) * f) * (1 - g) + (at(i, j + 1) * (1 - f) + at(i + 1, j + 1) * f) * g


def hull(s):
    """Ribbed red plastic with white print. Fired, its mouth is burnt and its folds are pale."""
    x, y, z = s.p.T
    fired = s.like("empty")
    long = np.where(fired, d.ammo.case_length, d.ammo.length)
    r, a = np.hypot(x, y), np.arctan2(y, x)
    inside = fired & (r < ct.WALL - 0.45) & (z < long - 0.2)
    wall = (np.abs(s.n[:, 2]) < 0.4) & ~inside
    s.base(RED, 0.33, 0.0, 0.05)
    flat = wall * step(ct.HEAD + 0.6, ct.HEAD + 1.6, z) * step(d.ammo.length - 2.6, d.ammo.length - 4.6, z)
    rib = np.cos(60 * a)
    s.h += flat * 0.050 * rib
    s.shade *= 1 - 0.10 * flat * step(0.0, -1.0, rib)
    # Light goes a little way into the plastic, more where it is thin.
    s.lay(step(0.35, 0.9, s.edge) * 0.35, RED * [1.35, 3.0, 2.6], 0.36)
    ink = printed(a, z) * flat
    worn = step(0.30, 0.46, s.fine * 0.6 + s.cloud * 0.4 + 0.10 * rib)
    s.lay(ink * (0.55 + 0.42 * worn), [0.66, 0.64, 0.60], 0.42)
    s.scratch((0, 0.05, 1), 0.45 * wall, RED * [1.5, 5.0, 5.0], 0.5, spacing=1.6, length=16, keep=0.70, depth=0.004)
    s.scratch((0.6, 1, 0.1), 0.35 * wall, RED * [1.5, 6.0, 6.0], 0.5, spacing=3.0, length=6, keep=0.76, depth=0.004)
    # Folds of the crimp are stressed pale.
    top = (z > d.ammo.length - 4.5) & ~fired
    s.lay(top * step(0.25, 0.75, s.edge) * 0.35, [0.55, 0.12, 0.10], 0.42)
    crease = np.exp(-((((a * 3 / math.pi) % 1.0) - 0.5) / 0.05) ** 2)
    s.lay(fired * step(long - 9, long - 4, z) * crease * 0.65, [0.56, 0.16, 0.13], 0.5)
    turn = fired * bump(z, long - 10.8, 0.5) + fired * bump(z, long - 1.9, 0.4)
    s.lay(turn * step(0.35, 0.6, s.cloud) * 0.45, [0.52, 0.12, 0.10], 0.5)
    # Powder: black inside, brown licks round the mouth.
    s.lay(inside * (0.93 + 0.06 * s.fine), [0.022, 0.016, 0.014], 0.62)
    lick = fbm(np.column_stack([np.cos(a) * 2.2, np.sin(a) * 2.2, z * 0.12]), 4, 330)
    reach = 1.5 + 9 * np.clip(lick - 0.35, 0, 1)
    s.lay(fired * ~inside * np.clip((z - long + reach) / reach, 0, 1) ** 1.2 * 0.85, [0.030, 0.018, 0.015], 0.6)
    s.lay(fired * wall * step(0.52, 0.72, s.cloud) * 0.25, RED * 0.35, 0.45)
    s.metal[:] = 0
    s.grime(0.45, RED * 0.12, 0.5)
    s.metal[:] = 0


def brass(s):
    """Thin plated head, scuffed lengthwise by the tube and the chamber."""
    x, y, z = s.p.T
    fired = s.like("empty")
    r = np.hypot(x, y)
    s.base(BRASS, 0.20)
    s.lay(step(0.42, 0.75, s.broad) * 0.32, [0.62, 0.40, 0.15], 0.27)
    outer = (np.abs(s.n[:, 2]) < 0.5) & (r > 9)
    s.brush((1, 0, 0), 0.0010, outer, across=4, length=10)
    s.scratch((0, 0.0, 1), 0.5 * outer, [0.94, 0.74, 0.40], 0.12, spacing=0.8, length=11, keep=0.60, depth=0.0015, width=0.05)
    s.scratch((1, 0.4, 0.1), 0.35, [0.50, 0.33, 0.12], 0.3, spacing=2.2, length=6, keep=0.76, depth=0.002)
    head = (s.n[:, 2] < -0.6) & (z < 0.6)
    s.h += head * 0.0016 * np.sin(2 * math.pi * r / 0.30)
    s.lay(step(0.60, 0.74, fbm(s.p * 0.8, 4, 340)) * 0.35, [0.30, 0.17, 0.07], 0.42)
    s.grime(0.8, [0.09, 0.055, 0.025], 0.5)
    # The claw has bitten the rim, the ejector has struck the head.
    s.lay(fired * (z < 2.0) * (x < -8.5) * np.exp(-(y / 2.4) ** 2) * 0.8, [0.95, 0.76, 0.42], 0.13)
    hit = np.exp(-(((x - 8.8) ** 2 + (y + 5.5) ** 2) / 1.2)) * fired * head
    s.lay(hit * 0.9, [0.95, 0.76, 0.42], 0.13)
    s.h -= 0.07 * hit
    s.lay(fired * outer * step(d.ammo.rim_t + 2.5, d.ammo.rim_t, z) * 0.35, [0.10, 0.07, 0.04], 0.5)


def cup(s):
    """Battery cup of the primer, plated steel."""
    s.base([0.66, 0.60, 0.47], 0.22)
    s.lay(s.like("empty") * step(0.4, 0.7, s.cloud) * 0.4, [0.12, 0.10, 0.08], 0.45, 0.5)
    s.grime(0.9)


def primer(s):
    r = np.hypot(s.p[:, 0], s.p[:, 1])
    s.base([0.70, 0.665, 0.60], 0.20)
    s.h += 0.0008 * np.sin(2 * math.pi * r / 0.24)
    fired = s.like("empty")
    s.lay(fired * step(2.5, 3.1, r) * 0.7, [0.05, 0.045, 0.04], 0.6, 0.4)
    s.lay(fired * step(1.5, 0.6, r) * 0.35, [0.42, 0.39, 0.35], 0.3)
    s.grime(0.8)


def wad(s):
    """Milky plastic, blackened behind and dented by the pellets."""
    x, y, z = s.p.T
    s.base([0.62, 0.63, 0.60], 0.42, 0.0, 0.04)
    s.lay(step(0.45, 0.8, s.fine) * 0.2, [0.45, 0.45, 0.42], 0.5)
    s.lay(np.clip(step(7, 0, z) * (0.75 + 0.5 * (s.cloud - 0.5)), 0, 0.95), [0.030, 0.026, 0.023], 0.65)
    s.lay(step(0.50, 0.72, streaks(s.p, (0, 0, 1), 350, 1.2, 18.0)) * 0.45, [0.10, 0.095, 0.09], 0.55)
    s.metal[:] = 0
    s.grime(0.6)
    s.metal[:] = 0


FINISH = {f.__name__: f for f in (blued, steel, bar, bolt, carrier, stamped, small, trigger, pin, plate, walnut, rubber, spacer, follower, bead, red, hull, brass, cup, primer, wad)}
