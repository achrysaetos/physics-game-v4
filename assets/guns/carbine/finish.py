"""How each material of the carbine looks: one function per material slot."""
import math

import dims as d
import furniture as fu
import numpy as np
from metals import brass, copper, polymer, primer
from noise import bump, fbm, held, step, streaks, value
from skin import CARBON, DUST, STEEL, WORN

ANODIZE = np.array([0.070, 0.069, 0.071], np.float32)  # hard coat over aluminium, a shade warm
BARE = np.array([0.62, 0.615, 0.60], np.float32)
NITRIDE = np.array([0.105, 0.105, 0.109], np.float32)
EARTH = np.array([0.158, 0.118, 0.074], np.float32)
PEBBLE = 0.80  # pebbles per mm
BRASS_RUB = [0.50, 0.38, 0.19]


def bright(s, amount, reach=0.0):
    """Hard coat worn off corners: first a grey polish, then in the worst spots bare aluminium."""
    s.wear(np.clip(amount, 0, 1) * 0.85, ANODIZE * 2.6, 0.30, reach + 0.14)
    s.wear(np.clip(amount, 0, 1) ** 1.5 * 0.9, BARE, 0.24, reach - 0.04)


def receiver(s):
    x, y, z = s.p.T
    n = s.n
    s.base(ANODIZE, 0.47, vary=0.05)
    frame = s.named("frame")
    inner = (s.ao < 0.40) & frame & (np.abs(x) < 14.2)
    s.blast(0.0052, np.where(inner, 0.4, 1.0))
    s.cut((0, 0, 1), 0.7, 0.0045, inner & (np.abs(n[:, 2]) < 0.4))
    # The two halves and the hand guard took the dye a little differently.
    s.col *= np.where(frame & (y < -12.5) & (z > -190), 0.92, 1.0)[:, None]
    s.col *= np.where(frame & (z > 19.8), 1.05, 1.0)[:, None]
    zone = np.full(len(x), 0.62)
    zone += 0.40 * (z > 285) + 0.35 * ((y < -66) & (z > -90) & (z < -8))  # nose, mouth of the well
    zone += 0.35 * ((x < -14) & (z > -112) & (z < -78) & (y > -12) & (y < 14))  # deflector
    zone += 0.25 * (y > 30.5) + 0.2 * s.named("handle") + 0.2 * s.named("handle_latch") + 0.2 * (z < -188)
    bright(s, zone)
    # Fired cases leave brass on the deflector.
    hit = frame * np.exp(-(((y - 2.0) / 5.0) ** 2 + ((z + 84.5) / 4.0) ** 2)) * (x < -16.5)
    s.lay(hit * step(0.40, 0.66, s.fine) * 0.55, BRASS_RUB, 0.30, 1.0)
    s.scratch((0, 0.08, 1), 0.34, ANODIZE * 2.2, 0.34, spacing=5.0, keep=0.76, length=28)
    s.scratch((0, 1.0, 0.35), 0.30, ANODIZE * 2.4, 0.36, spacing=6.5, keep=0.82, length=9)
    # Sling hook and gear rub along the left side; the safety's lever has drawn its arc.
    down, back = d.safety.pivot[1] - y, d.safety.pivot[2] - z
    r, turn = np.hypot(down, back), np.arctan2(back, down)
    swept = step(-0.25, 0.10, turn) * (1 - step(1.40, 1.75, turn)) * step(8, 11, r) * (1 - step(20.2, 21.0, r))
    arcs = streaks(np.column_stack([r * 0, turn * 14, r]), (0, 1, 0), 71, 1.6, 40, s.grain)
    s.lay(frame * (x > 12.2) * swept * step(0.50, 0.66, arcs) * 0.35, ANODIZE * 2.0, 0.30)
    # Magazines have scraped the well, the buffer and the carrier their ways.
    s.rub((0, 1, 0), inner * (y < -13) * (z < -14) * 0.6, BARE * 0.7, 0.26, 0.50, 0.72, across=1.3, length=60)
    s.rub((0, 0, 1), inner * (np.hypot(x, y) < 13.1) * (y > -13) * 0.7, BARE * 0.55, 0.24, 0.48, 0.70, across=1.5, length=80)
    s.rub((0, 0, 1), (s.named("handle") * (np.abs(x) < 7.2) * (z > -178) + s.named("buffer")) * 0.6, BARE * 0.6, 0.25, 0.50, 0.74, across=1.4, length=60)
    s.scratch((1, 0, 0.3), 0.35 * s.named("handle") * (z < -178), ANODIZE * 2.4, 0.32, spacing=2.2, length=7, keep=0.75)
    # The stock's lock has drawn a line under the tube.
    s.rub((0, 0, 1), frame * (z < -200) * (np.abs(n[:, 1]) > 0.7) * 0.75, BARE * 0.55, 0.25, 0.42, 0.66, across=1.1, length=60)
    # Powder residue inside, round the port and forward of the gas block's vents.
    s.film(inner * 0.45 * (z > -120), CARBON * 1.6, 0.52, 0.6)
    s.film(0.35 * frame * (x < -12) * np.exp(-np.maximum(np.hypot(z + 46, 1.6 * (y - 2)) - 36, 0) / 7), CARBON * 1.8, 0.55, 0.6)
    s.film(0.55 * frame * (z > 205) * (y > 8) * np.exp(-((z - 226) / 16) ** 2) * (np.abs(x) > 10), CARBON * 1.6, 0.6, 0.5)
    s.grime(0.6)
    s.oil(0.42, np.where(inner, 1.0, 0.45))
    s.dust(0.55)
    s.prints([((14.7, -40, -40), 0.5, 7.5), ((-14.7, -52, -46), -0.4, 7.0), ((15.8, 8, -120), 0.2, 7.0), ((22.3, 3, 150), 0.7, 7.5), ((-22.3, -2, 190), -0.6, 7.5)], 1.1)


def steel(s):
    """Barrel: nitrided, its ring polished by the lugs."""
    x, y, z = s.p.T
    r = np.hypot(x, y)
    s.base(NITRIDE, 0.40, vary=0.03)
    tube = (z > 12) & (r > 6)
    block = tube & (z > 218) & (z < 257)
    s.cut((0, 0, 1), 0.9, 0.0022, tube & ~block)
    s.blast(0.004, block)
    ring = z < 9.6
    s.cut((0, 0, 1), 0.4, 0.0018, ring)
    s.lay(ring * 0.75, STEEL * 0.72, 0.28)
    lugs = ring & (z < -4.8) & (r < 11)
    s.rub((0, 0, 1), lugs * 0.9, STEEL * 1.1, 0.14, 0.32, 0.60, across=0.8, length=20)
    s.lay((s.n[:, 2] > 0.8) * (r > 7) * (r < 10.2) * (z < -4) * 0.8, STEEL * 1.12, 0.13)
    # Ramps, polished by bullets, with a wash of copper.
    ramp = ring & (y < -4.6) & (s.n[:, 1] > 0.25) & (z < 3.2)
    s.lay(ramp * 0.9, STEEL * 1.02, 0.12)
    s.lay(ramp * step(0.45, 0.65, s.cloud) * 0.45, [0.50, 0.29, 0.17], 0.2)
    s.h = np.where(ramp, 0.2 * s.h, s.h)
    chamber = (r < 5.6) & (z > 3)
    s.lay(chamber * (z < 48) * 0.85, STEEL * 0.95, 0.16)
    bore = (r < 3.0) & (z > 46)
    s.lay(bore * 0.6, [0.12, 0.105, 0.09], 0.34)
    # Heat: straw to violet toward the chamber and at the gas block.
    warm = tube * (np.exp(-((z - 60) / 55) ** 2) * 0.5 + 0.6 * np.exp(-((z - 262) / 22) ** 2))
    s.lay(warm * step(0.25, 0.75, s.broad) * 0.55, [0.150, 0.115, 0.095], 0.33)
    s.film(ring * 0.40, CARBON * 2.2, 0.48, 0.6)
    s.film(block * 0.5 * np.exp(-((z - 222) / 9) ** 2) * (y > 12), CARBON * 1.5, 0.62, 0.4)
    s.wear(0.55, STEEL * 1.05, 0.2)
    s.scratch((0, 0.03, 1), 0.30 * tube, NITRIDE * 2.0, 0.32, depth=0.0, spacing=3.4, keep=0.80, length=24)
    s.grime(0.55)
    s.oil(0.35, ring)
    s.dust(0.45)


def device(s):
    x, y, z = s.p.T
    r = np.hypot(x, y)
    s.base(NITRIDE * 0.9, 0.46, vary=0.03)
    s.cut((0, 0, 1), 0.9, 0.0022, r > 10)
    s.wear(0.8, STEEL, 0.22)
    # Every shot blows through these ports.
    front = step(368, 380, z)
    s.film(np.clip(0.30 * front + 0.75 * (r < 9.4) * front + 0.5 * (s.ao < 0.7) * front, 0, 0.9), CARBON * 1.3, 0.72, 0.2)
    rays = fbm(np.column_stack([np.arctan2(y, x) * 3, z * 0.05, z * 0]), 4, 61)
    s.film(front * (r > 10) * step(0.45, 0.75, rays) * 0.3, [0.055, 0.048, 0.040], 0.72, 0.3)
    s.grime(0.7)
    s.dust(0.5)


def carrier(s):
    """Phosphate gone dark with oil, polished where it runs."""
    x, y, z = s.p.T
    r = np.hypot(x, y)
    s.base([0.125, 0.123, 0.121], 0.44)
    s.blast(0.0058)
    side = (r > 12.2) * (y < 13)
    s.rub((0, 0, 1), side * 0.80, STEEL * 0.62, 0.27, 0.42, 0.72, across=1.8, length=70)
    s.rub((0, 0, 1), (s.n[:, 1] < -0.7) * (np.abs(x) < 5.6) * 0.95, STEEL * 1.05, 0.15, 0.30, 0.55, across=1.4, length=60)
    s.lay((y > 14) * (s.n[:, 2] > 0.7) * bump(y, 21, 5) * 0.9, STEEL, 0.2)
    s.scratch((0, 0.05, 1), 0.45 * side, STEEL * 0.95, 0.22, spacing=1.8, keep=0.66, length=40)
    s.film(np.clip(0.55 * np.exp(-np.maximum(-z - 26, 0) / 22) + 0.3 * (s.ao < 0.5), 0, 0.8), CARBON * 2.2, 0.42, 0.6)
    s.wear(0.7, STEEL * 1.05, 0.18)
    s.grime(0.65)
    s.oil(0.75)
    s.dust(0.2)


def bolt(s):
    x, y, z = s.p.T
    r = np.hypot(x, y)
    s.base([0.20, 0.196, 0.19], 0.36)
    s.cut((0, 0, 1), 0.26, 0.0016, np.abs(s.n[:, 2]) < 0.5)
    main = s.named("bolt")
    lugs = main * (z > -5.4) * (r > 7.0)
    s.lay(lugs * 0.40, STEEL * 0.75, 0.30)
    s.rub((0, 0, 1), lugs * 0.6, STEEL * 0.95, 0.24, 0.40, 0.72, across=0.9, length=16)
    s.lay(lugs * (s.n[:, 2] < -0.7) * 0.8, STEEL * 1.05, 0.18)
    # Face: ringed by the primer's gas, rubbed with brass by the heads.
    face = main * (s.n[:, 2] > 0.7) * (np.abs(z) < 0.3) * (r < 5.2)
    s.h += face * 0.0020 * held(0.14, s.grain) * np.sin(2 * math.pi * r / 0.28)
    s.lay(face * 0.7, [0.36, 0.345, 0.32], 0.26)
    s.lay(face * step(0.40, 0.72, s.cloud) * 0.55, BRASS_RUB, 0.28)
    s.lay(face * (bump(r, 2.35, 0.3) * 0.8 + 0.3 * bump(r, 3.3, 0.8)), CARBON, 0.7, 0.4)
    s.rub((0, 0, 1), main * (r > 7.5) * (z < -20) * 0.65, STEEL * 0.85, 0.24, 0.42, 0.70, across=1.4, length=30)
    claw = s.named("extractor")
    s.lay(claw * step(9, 14, z) * 0.45, STEEL, 0.2)
    s.lay(claw * step(13.5, 15.5, z) * step(0.4, 0.6, s.fine) * 0.45, BRASS_RUB, 0.28)
    s.film(0.42 * step(-26, -4, z + 14 * claw), CARBON * 1.8, 0.45, 0.6)
    s.wear(0.6, STEEL * 1.15, 0.14)
    s.grime(0.75)
    s.oil(0.6)
    s.dust(0.15)


def small(s):
    x, y, z = s.p.T
    s.base(NITRIDE * 0.95, 0.42)
    s.blast(0.0032)
    s.wear(0.75, WORN, 0.22)
    s.scratch((0, 0.3, 1), 0.35, NITRIDE * 2.6, 0.26, spacing=2.4, length=10, keep=0.74)
    s.lay(s.named("trigger") * step(0.2, 0.8, s.n[:, 2]) * step(-8, -18, y) * 0.6, NITRIDE * 1.9, 0.18)
    s.lay((s.named("safety") + s.named("bolt_catch")) * step(0.5, 0.9, s.n[:, 0]) * step(0.30, 0.75, s.broad) * 0.30, NITRIDE * 1.9, 0.28)
    s.lay(s.named("mag_catch") * step(-0.5, -0.9, s.n[:, 0]) * 0.4, NITRIDE * 2.2, 0.24)
    # Inside of the port's cover: soot, thickest over the chamber, and the odd line where a case has brushed it.
    shut = s.named("cover") * (s.n[:, 0] > 0.6)
    s.scratch((0, 0.15, 1), 0.5 * shut, WORN, 0.3, spacing=1.6, length=9, keep=0.80)
    s.film(shut * (0.30 + 0.45 * step(-20, 24, z)), CARBON * 1.8, 0.55, 0.5)
    s.lay(s.named("hammer") * (s.n[:, 2] > 0.7) * (y > 24) * 0.6, WORN * 1.2, 0.2)
    s.grime(0.6)
    s.oil(0.4)
    s.dust(0.55)


def pin(s):
    """Phosphated pins, their ends rubbed bright round the rim by the punch that drove them."""
    s.base(NITRIDE * 1.25, 0.40)
    s.blast(0.004)
    s.wear(0.9, STEEL * 0.8, 0.22, 0.12)
    s.lay((np.abs(s.n[:, 0]) > 0.8) * step(0.45, 0.70, s.fine) * 0.4, STEEL * 0.7, 0.26)
    s.grime(0.7)
    s.dust(0.4)


def sight(s):
    s.base(ANODIZE * 0.75, 0.52)
    s.blast(0.0045)
    bright(s, np.full(len(s.p), 0.5))
    s.grime(0.45)
    s.dust(0.8)


def optic(s):
    x, y, z = s.p.T
    s.base(ANODIZE * 0.62, 0.50)
    s.blast(0.0036)
    inside = (np.abs(x) < 12.5) & (np.abs(y - d.SIGHT_Y) < 10.6)
    s.cut((0, 0, 1), 0.5, 0.02, inside)
    s.lay(inside * 1.0, [0.012, 0.012, 0.012], 0.75, 0.0)
    bright(s, np.where(inside, 0, 0.5))
    s.scratch((0, 0.1, 1), 0.25 * ~inside, ANODIZE * 2.2, 0.36, spacing=5, keep=0.8, length=14)
    s.grime(0.4)
    s.dust(0.8)


def rubber(s):
    s.base([0.026, 0.0258, 0.0255], 0.66, 0.0, 0.05)
    s.blast(0.016)
    s.lay(step(0.3, 0.9, s.edge) * 0.35, [0.050, 0.049, 0.047], 0.55)
    s.lay(step(0.55, 0.80, s.cloud) * 0.10, DUST * 0.5, 0.80)
    s.metal[:] = 0
    s.grime(0.3)
    s.dust(0.9)


def furniture(s):
    """Glass-filled polymer in dark earth: grip with a pebbled field, stock and magazine smooth from the mould."""
    x, y, z = s.p.T
    s.base(EARTH, 0.56, 0.0, 0.06)
    # Fibres near the skin show as faint flecks.
    fleck = streaks(s.p, (0.2, 0.4, 1), 83, 5.0, 3.0, s.grain)
    s.lay(step(0.66, 0.80, fleck) * 0.14, EARTH * 1.35, 0.5)
    s.blast(0.011)
    frame = s.named("frame")
    e, k = fu.grip_plane(z, y)
    hold = frame & (z > -240) & (y < -40)
    # A pebbled field all round between two slanted lines, framed by a groove.
    slant = 0.35 * (e - 16)
    rim = np.where(hold, np.minimum(k - 15 + slant, 84 - k - 0.4 * slant), -9.0)
    s.h -= hold * 0.28 * bump(rim, 0.0, 0.45)
    s.shade *= 1 - 0.35 * hold * bump(rim, 0.0, 0.45)
    field = step(0.7, 1.3, rim)
    c, t = PEBBLE * math.cos(fu.TILT), PEBBLE * math.sin(fu.TILT)
    peb = pebbles(s.p @ np.array([[PEBBLE, 0, 0], [0, c, -t], [0, t, c]], np.float32).T)
    s.h += field * 0.12 * (peb - 1)
    s.shade *= 1 - field * 0.22 * (1 - peb)
    s.lay(field * step(0.75, 1.0, peb) * (0.15 + 0.35 * step(0.4, 0.7, s.broad)), EARTH * 1.12, 0.42)
    s.lay(field * (1 - peb) * 0.25, EARTH * 0.45, 0.75)
    # Edges burnished paler, long scuffs, and grey rub-off from the aluminium.
    s.wear(0.65, EARTH * 1.45, 0.42, 0.05)
    s.scratch((0, 0.4, 1), 0.5, EARTH * 1.6, 0.6, spacing=4.0, length=14, keep=0.74, width=0.07)
    s.scratch((0, 1, 0.1), 0.45 * s.named("magazine"), EARTH * 1.5, 0.5, spacing=2.4, length=50, keep=0.62)
    s.rub((0, 1, 0.05), s.named("magazine") * (y > -62) * (np.abs(s.n[:, 0]) > 0.7) * 0.4, [0.075, 0.070, 0.064], 0.42, 0.55, 0.78, across=1.0, length=50)
    s.lay(step(0.56, 0.74, s.cloud) * 0.22, EARTH * 0.62, 0.62)
    s.metal[:] = 0
    s.grime(0.6, EARTH * 0.22, 0.75)
    s.metal[:] = 0
    s.dust(0.75)


def pebbles(q):
    """Height 0..1 of round bumps scattered one to a cell."""
    c = np.floor(q)
    near = np.full(len(q), 9.0, np.float32)
    for i in (-1, 0, 1):
        for j in (-1, 0, 1):
            for l in (-1, 0, 1):
                o = c + [i, j, l]
                seat = o + 0.5 + 0.34 * np.stack([np.sin(o @ [127.1, 311.7, 74.7]), np.sin(o @ [269.5, 183.3, 246.1]), np.sin(o @ [113.5, 271.9, 124.6])], 1)
                near = np.minimum(near, ((q - seat) ** 2).sum(1))
    return np.clip(1.0 - (near / 0.42) ** 1.4, 0, 1).astype(np.float32)


def follower(s):
    x, y, z = s.p.T
    polymer(s, (0.060, 0.095, 0.050))
    s.rub((0, 0, 1), (s.n[:, 1] > 0.5) * 0.6, [0.10, 0.14, 0.085], 0.28, 0.35, 0.6, across=0.7, length=30)
    s.metal[:] = 0


def glass(s):
    """Coated pane, painted for the pass that draws it: colour is the tint, roughness the smear."""
    s.base([0.30, 0.05, 0.05], 0.06, 0.0, 0.02)


FINISH = {f.__name__: f for f in (receiver, steel, device, carrier, bolt, small, pin, sight, optic, rubber, furniture, follower, glass, brass, primer, copper)}
