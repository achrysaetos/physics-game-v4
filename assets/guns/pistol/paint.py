"""Turns the baked maps into textures: paint.py <work dir> -> base.png, normal.png, orm.png there.
Colours are linear until the end. Heights are in mm and become the normal map."""
import math
import sys

import dims as d
import frame as fr
import numpy as np
from noise import fbm, grain, hairlines, mix, step, value
from PIL import Image

STEEL = np.array([0.60, 0.575, 0.54], np.float32)
WORN = np.array([0.46, 0.445, 0.425], np.float32)
BLACK = np.array([0.062, 0.064, 0.070], np.float32)
CARBON = np.array([0.018, 0.017, 0.016], np.float32)
DUST = np.array([0.30, 0.27, 0.23], np.float32)


class Skin:
    """Texels of one material, and the look being built up on them."""

    def __init__(self, p, n, vis, part, seed):
        self.p, self.n, self.part, self.seed = p, n, part, seed
        self.ao, inside, near = vis.T
        self.edge = 1 - step(0.42, 0.80, inside)
        self.pit = 1 - step(0.45, 0.95, near)
        m = len(p)
        self.col = np.zeros((m, 3), np.float32)
        self.rough = np.full(m, 0.5, np.float32)
        self.metal = np.ones(m, np.float32)
        self.h = np.zeros(m, np.float32)
        self.shade = np.ones(m, np.float32)
        self.blotch = fbm(p * 0.11, 3, seed)
        self.fine = fbm(p * 1.3, 3, seed + 20)
        self.cloud = fbm(p * 0.42, 5, seed + 30)
        self.g = grain(m, seed)

    def base(self, col, rough, metal=1.0, vary=0.12):
        self.col[:] = np.asarray(col, np.float32) * (1 + vary * (self.blotch - 0.5) * 2 + 0.5 * vary * (self.fine - 0.5))[:, None]
        self.rough[:] = rough * (1 + 0.25 * (self.blotch - 0.5) + 0.12 * (self.fine - 0.5))
        self.metal[:] = metal

    def lay(self, t, col=None, rough=None, metal=None):
        t = np.clip(t, 0, 1).astype(np.float32)
        if col is not None:
            self.col = mix(self.col, np.asarray(col, np.float32), t)
        if rough is not None:
            self.rough = mix(self.rough, rough, t)
        if metal is not None:
            self.metal = mix(self.metal, metal, t)

    def soot(self, amount, col=CARBON, rough=0.66):
        """Burnt powder: a film that thins out softly, never in hard spots."""
        t = np.clip(amount * (0.75 + 1.5 * (self.cloud - 0.5) + 0.5 * (self.fine - 0.5)), 0, 0.92)
        self.lay(t, col, rough, 0.35)

    def blast(self, depth=0.004, where=1.0):
        """Skin left by blasting with fine glass bead."""
        self.h += 2.4 * where * depth * (value(self.p * 4.2, self.seed + 1) - 0.5 + 0.7 * (value(self.p * 8.7, self.seed + 2) - 0.5) + 0.12 * self.g)

    def cut(self, axis, pitch, depth, where=1.0):
        """Tool marks as ridges across an axis, uneven as a real cut is."""
        t = self.p @ np.asarray(axis, np.float32)
        drift = value(np.column_stack([t * 0.9, t * 0 + 3.3, t * 0 + self.seed]), self.seed + 3)
        self.h += where * depth * (np.abs(np.sin(math.pi * t / pitch)) - 0.6) * (0.5 + drift)

    def brush(self, along, depth, where=1.0, across=6.0, length=9.0):
        a = np.asarray(along, np.float32)
        a = a / np.linalg.norm(a)
        s = (self.p @ a)[:, None] * a
        q = (self.p - s) * across + s / length
        self.h += 2.0 * where * depth * ((value(q, self.seed + 4) - 0.5) * 1.4 + (value(q * 1.9 + 7, self.seed + 5) - 0.5))

    def wear(self, amount, col=WORN, rough=0.24):
        """Finish rubbed off the edges, broken up by noise."""
        t = self.edge - 0.38 + 0.9 * (self.blotch - 0.5) + 0.35 * (self.cloud - 0.5) + 0.12 * (self.fine - 0.5)
        self.lay(step(0.0, 0.45, t) * amount, col, rough)

    def scratch(self, along, amount, col=WORN, rough=0.2, depth=0.004, **kw):
        t = hairlines(self.p, along, self.seed + 40, **kw)
        self.lay(t * amount, col, rough)
        self.h -= depth * t

    def grime(self, amount, col=CARBON, rough=0.62):
        """Dark dirt that sits in corners and cut letters."""
        t = step(0.25, 0.9, self.pit + 0.5 * (self.fine - 0.5)) * amount
        self.lay(t, col, rough, 0.3)

    def dust(self, amount):
        up = np.clip(0.25 + 0.75 * self.n[:, 1], 0, 1)
        lint = step(0.84, 0.90, value(self.p * 4.6, self.seed + 60)) * step(0.5, 0.62, fbm(self.p * 0.22, 3, self.seed + 61))
        film = step(0.35, 1.0, self.pit) * step(0.35, 0.7, self.fine) * 0.5
        self.lay((film + 0.55 * lint) * up * amount, DUST, 0.9, 0.0)

    def oil(self, amount, where=1.0):
        t = step(0.52, 0.66, fbm(self.p * [0.09, 0.13, 0.05], 4, self.seed + 70)) * amount * where
        self.lay(t, self.col * 0.86, 0.13 + 0.1 * self.fine)

    def prints(self, spots):
        """Finger marks: loops of ridges that only change how the surface shines."""
        for (x, y, z), turn, size in spots:
            q = self.p - np.array([x, y, z], np.float32)
            near = np.abs(q[:, 0]) < 3
            u = (q[:, 2] * math.cos(turn) + q[:, 1] * math.sin(turn)) / size
            v = (-q[:, 2] * math.sin(turn) + q[:, 1] * math.cos(turn)) / (size * 1.35)
            r = np.sqrt(u * u + v * v)
            pad = (1 - step(0.75, 1.05, r + 0.5 * (self.fine - 0.5))) * near
            arch = v * size * 1.35 + 0.16 * (u * size) ** 2 * np.exp(-((v + 0.2) / 0.7) ** 2) + 2.6 * (value(self.p * 0.16, 77) - 0.5)
            ridge = step(-0.2, 0.6, np.sin(2 * math.pi * arch / 0.52)) * step(0.35, 0.62, self.cloud)
            self.rough += pad * (0.055 * ridge + 0.015)
            self.col *= (1 + 0.05 * pad * ridge)[:, None]


# ---------- one function per finish ----------

def slide(s):
    p, n = s.p, s.n
    x, y, z = p.T
    s.base(BLACK, 0.36)
    facing = n[:, 0] * x + n[:, 1] * np.maximum(y, 0) > 0.4 * np.hypot(x, np.maximum(y, 0))
    out = (np.abs(x) > 11.6) | (y > 9.8) | (z > 110) | (z < -59) | (facing & (np.hypot(x, y) > 10.4))
    side = step(0.86, 0.97, np.abs(n[:, 0])) * out
    s.blast(0.0045, 1 - 0.75 * side)
    s.brush((0, 0, 1), 0.0022, side, across=7.0, length=14.0)
    s.rough += 0.10 * (1 - side) * out
    s.cut((0, 0, 1), 0.62, 0.006, ~out * (np.abs(n[:, 2]) < 0.4))
    s.lay(~out * 0.5, s.col * 1.15, 0.30)
    zone = 0.35 + 0.65 * step(88, 111, z) + 0.45 * ((z > -5) & (z < 40) & (x < -5)) + 0.4 * step(-48, -60, z)
    s.wear(np.clip(zone, 0, 1) * out + 0.35 * ~out)
    s.scratch((0.0, 0.05, 1), 0.55 * side, spacing=1.7, keep=0.66)
    s.scratch((0, 0.6, 1), 0.35 * out, spacing=2.4, length=11, wander=0.15, keep=0.80)
    # Bright line rubbed along the inside of the rail grooves.
    s.lay(step(8.8, 9.2, np.abs(x)) * (y < -9.7) * ~out * step(0.35, 0.6, s.fine) * 0.8, WORN, 0.2)
    # Breech face: rubbed clean by case heads, ringed with residue.
    r = np.hypot(x, y)
    face = (n[:, 2] > 0.8) * (np.abs(z) < 0.4) * (r < 5.6)
    s.h += face * 0.003 * np.sin(2 * math.pi * r / 0.34)
    s.lay(face * (0.55 + 0.3 * s.fine), [0.40, 0.375, 0.33], 0.26)
    s.lay(face * step(0.5, 0.7, value(p * [0.7, 0.7, 0.1], 5)) * 0.45, [0.55, 0.40, 0.18], 0.3)
    s.lay(face * np.exp(-((r - 2.5) / 0.5) ** 2) * 0.75, CARBON, 0.7, 0.4)
    # Powder residue ahead of the breech and round the muzzle.
    soot = np.exp(-np.maximum(np.abs(z - 6) - 10, 0) / 6) * ~out * (y > -9)
    s.soot(soot * 0.75)
    s.soot(step(110.6, 111.4, z) * step(11.5, 7.5, r) * 0.9)
    s.grime(0.6)
    s.oil(0.55, np.where(out, step(-6, -13, y), 1.0))
    s.dust(0.45)
    s.prints([((13.1, -1.5, 62), 0.5, 7.0), ((13.1, 0.5, 6), -0.4, 7.5), ((-13.1, -3.0, 78), 0.9, 6.5), ((-13.1, 1.5, -10), -0.3, 6)])


def barrel(s):
    p, n = s.p, s.n
    x, y, z = p.T
    r = np.hypot(x, y)
    s.base(STEEL, 0.25, vary=0.06)
    round_ = (z > 33.6) & (r > 6)
    hood = (z < 33.6) & (y > -4) & (r > 5.6)
    bore = r < 5.55
    s.cut((0, 0, 1), 0.27, 0.0016, round_)
    s.brush((1, 0, 0), 0.0016, round_, across=5.0, length=20)
    s.brush((0, 0, 1), 0.0022, hood, across=6.0, length=12)
    s.cut((0, 0, 1), 0.7, 0.006, (y < -5) & (z > 9) & (z < 33))
    # Rubbed by the slide: bright band at the nose, streaks along the hood.
    s.lay(round_ * step(101, 105, z) * 0.7, STEEL * 1.08, 0.13)
    s.scratch((0, 0.03, 1), 0.7 * hood, STEEL * 1.12, 0.1, spacing=1.0, keep=0.55)
    s.scratch((0, 0.02, 1), 0.5 * round_, STEEL * 0.72, 0.2, spacing=1.3, keep=0.62, length=40)
    ramp = (z < 9) & (y < -4.0) & (n[:, 2] < 0.1) & (y > -15)
    s.lay(ramp * 0.9, STEEL * 1.02, 0.10)
    s.h = np.where(ramp, 0.15 * s.h, s.h)
    # Residue: rear of the hood, chamber mouth, bore, crown.
    s.soot(step(7, -0.5, z) * (y > -5) * 0.8, CARBON * 1.6, 0.52)
    s.lay(bore * (z > 20) * (0.35 + 0.4 * s.fine), [0.10, 0.085, 0.07], 0.42)
    s.lay(bore * (z > 20) * step(0.55, 0.7, value(np.column_stack([np.arctan2(y, x) * 3, z * 0.05, z * 0]), 31)) * 0.4, [0.5, 0.28, 0.17], 0.3)
    a = np.arctan2(y, x)
    rays = value(np.column_stack([np.cos(a) * 5, np.sin(a) * 5, r * 0.3]), 33)
    s.lay((z > 112.9) * step(7.0, 4.6, r) * (0.35 + 0.6 * rays), CARBON, 0.65, 0.4)
    # Straw tint where the chamber runs hot.
    s.lay(hood * 0.18, [0.60, 0.50, 0.36])
    s.wear(0.3, STEEL * 1.1, 0.14)
    s.grime(0.55)
    s.oil(0.35)
    s.dust(0.35)


def frame(s):
    p, n = s.p, s.n
    _, y, z = p.T
    s.base([0.50, 0.482, 0.455], 0.36, vary=0.05)
    inner = s.ao < 0.42
    s.blast(0.0050)
    s.brush((0, 0.0, 1), 0.0012, np.abs(n[:, 0]) > 0.95)
    s.cut((0, 0, 1), 0.8, 0.005, inner & (np.abs(n[:, 2]) < 0.5))
    s.lay(inner * 0.35, [0.30, 0.285, 0.26], 0.30)
    s.wear(0.55, STEEL * 1.12, 0.20)
    s.scratch((0, 0.12, 1), 0.45, STEEL * 1.15, 0.16, spacing=2.4, keep=0.74)
    s.scratch((0, 1.0, 0.5), 0.35, STEEL * 0.6, 0.35, spacing=2.8, length=9, keep=0.80)
    # Hand polish on the straps and the tang.
    s.lay(step(-40, -62, z) * (y < -26) * 0.4, None, 0.26)
    s.grime(0.8)
    s.soot(0.32 * (inner | (y > -14)), CARBON * 3, 0.55)
    s.oil(0.5, np.where(y > -20, 1.0, 0.45))
    s.dust(0.8)


def small(s):
    x, y, z = s.p.T
    s.base(BLACK * 0.9, 0.40)
    s.blast(0.003)
    s.wear(0.85)
    s.scratch((0, 0.2, 1), 0.5, spacing=1.3, length=10, keep=0.70)
    name = lambda k: s.part == PART.get(k, 255)
    # Trigger face shines from the finger, the hammer's face and track from use.
    s.lay(name("trigger") * step(0.3, 0.8, s.n[:, 2]) * step(-10, -18, y) * 0.65, BLACK * 1.8, 0.17)
    s.lay(name("hammer") * (s.n[:, 2] > 0.7) * np.exp(-((y - 27) / 3.0) ** 2 - (x / 3.0) ** 2) * 1.2, WORN, 0.2)
    s.lay(name("hammer") * (np.hypot(y, z) < 8.3) * (np.abs(s.n[:, 0]) < 0.3) * 0.8, WORN, 0.16)
    s.lay(name("ejector") * step(-6, 0, z) * 0.6, WORN, 0.2)
    s.lay(name("ejector") * (z > -0.6) * 0.5, [0.55, 0.42, 0.2], 0.3)
    rub = value(np.column_stack([z * 0.05, y * 1.7, x * 0.1]), 87)
    s.lay(name("trigger_bar") * (np.abs(s.n[:, 0]) > 0.8) * step(0.58, 0.85, rub + 0.3 * (s.fine - 0.5)) * 0.5, WORN, 0.2)
    claw = name("extractor") * (z > 18)
    s.lay(claw * (x > 1.4) * 0.6, WORN, 0.22)
    s.soot(claw * 0.4)
    s.brush((0, 0, 1), 0.0025, name("extractor") * (np.abs(s.n[:, 0]) > 0.8))
    s.grime(0.6)
    s.oil(0.45)
    s.dust(0.7)


def pin(s):
    s.base(STEEL * 0.92, 0.22, vary=0.08)
    s.brush((0.3, 1, 0.2), 0.0016, across=4)
    s.wear(0.4, STEEL * 1.1, 0.15)
    s.soot(0.3, CARBON * 5, 0.45)
    s.grime(0.8)
    s.oil(0.3)
    s.dust(0.6)


def sight(s):
    s.base(BLACK * 0.55, 0.55)
    s.blast(0.004)
    s.cut((0, 1, 0), 0.45, 0.012, (s.n[:, 2] < -0.6) & (s.p[:, 2] < -40))
    s.wear(0.55)
    s.grime(0.4)
    s.dust(1.0)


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
    s.base([0.020, 0.0205, 0.022], 0.46, 0.0, 0.10)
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
    worn = step(0.45, 0.7, fbm(s.p * 0.07, 3, 83))
    depth = 0.27 - 0.05 * worn
    s.h += field * depth * (point - 1) - 0.14 * np.exp(-((inside + 0.15) / 0.22) ** 2)
    s.shade *= 1 - field * 0.55 * (1 - point) ** 1.5
    tops = field * step(0.86, 1.0, point)
    s.lay(tops * (0.35 + 0.4 * worn), [0.075, 0.077, 0.080], 0.34)
    s.lay((1 - field) * 0.7, None, 0.33)
    s.brush((0, 1, 0.33), 0.002, 1 - field, across=4)
    # Skin oil and lint in the grooves.
    lint = field * (1 - point) * step(0.52, 0.72, fbm(s.p * 0.28, 4, 85))
    s.lay(lint * 0.25, DUST * 0.6, 0.9)
    s.wear(0.35, [0.085, 0.086, 0.088], 0.4)
    s.dust(0.6)


def magazine(s):
    x, y, z = s.p.T
    s.base([0.050, 0.054, 0.064], 0.24)
    s.brush((0, d.DOWN[1], d.DOWN[0]), 0.0018, 1.0, across=5, length=16)
    s.wear(0.8, WORN, 0.18)
    axis = (0, d.DOWN[1], d.DOWN[0])
    s.scratch(axis, 0.75, WORN, 0.16, spacing=1.0, length=34, keep=0.50)
    # Rubbed bands where the tube runs against the well, and on the feed lips.
    band = np.exp(-((np.abs(x) - 9.9) / 0.35) ** 2)
    a = np.asarray(axis, np.float32)
    t = s.p @ a
    streak = value(np.column_stack([t * 0.05, (s.p @ np.float32([0, d.ACROSS[1], d.ACROSS[0]])) * 1.6, x * 0.2]), 86)
    s.lay(band * step(0.55, 0.85, streak + 0.35 * (s.fine - 0.5)) * 0.45, WORN * 0.9, 0.17)
    s.lay(step(-9, -3, y) * step(0.25, 0.7, s.cloud) * 0.55, WORN, 0.16)
    e = (y) * d.ACROSS[1] + (z) * d.ACROSS[0]
    seam = np.exp(-(x / 0.55) ** 2) * (e < d.E_REAR - 0.5)
    s.h += seam * 0.03 * (0.6 + 0.4 * np.sin(2 * math.pi * y / 1.1))
    s.lay(seam * 0.35, [0.16, 0.15, 0.15], 0.4)
    s.grime(0.4)
    s.oil(0.4)
    s.dust(0.5)


def polymer(s, col=(0.018, 0.018, 0.019)):
    s.base(col, 0.52, 0.0, 0.10)
    s.blast(0.012)
    s.lay(step(0.3, 0.9, s.edge) * 0.4, np.asarray(col) * 1.9, 0.38)
    s.scratch((1, 0.1, 0.4), 0.3, np.asarray(col) * 2.4, 0.5, spacing=2.0, length=8, keep=0.72)
    s.grime(0.3)
    s.dust(0.8)


def follower(s):
    polymer(s, (0.33, 0.085, 0.018))
    s.lay(step(0.45, 0.8, s.fine) * 0.35, [0.10, 0.045, 0.02], 0.45)


def brass(s):
    x, y, z = s.p.T
    fired = s.part == PART.get("round_9mm_empty", 255)
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    s.base([0.80, 0.555, 0.235], 0.20, vary=0.05)
    s.lay(step(0.45, 0.8, s.blotch) * 0.35, [0.62, 0.38, 0.14], 0.28)
    wall = np.abs(s.n[:, 2]) < 0.5
    outer = wall & (r > 4.55)
    ring = np.column_stack([np.cos(a) * 34, np.sin(a) * 34, z * 0.10])
    s.h += outer * 0.0030 * ((value(ring, 90) - 0.5) + (value(ring * [2.2, 2.2, 1.4], 91) - 0.5))
    head = (s.n[:, 2] < -0.6) & (z < 0.5)
    s.h += head * 0.0022 * np.sin(2 * math.pi * r / 0.24) * (0.4 + value(np.column_stack([r * 2, r * 0, r * 0]), 92))
    s.lay((z < A.groove_z + 0.1) * (z > A.rim_t - 0.1) * 0.5, [0.55, 0.36, 0.14], 0.33)
    s.scratch((0, 0.0, 1), 0.45 * outer, [0.90, 0.68, 0.36], 0.12, spacing=0.8, length=9, keep=0.62, depth=0.0015)
    s.scratch((1, 0.4, 0.2), 0.35, [0.55, 0.36, 0.13], 0.3, spacing=1.6, length=5, keep=0.78, depth=0.002)
    s.grime(0.7, [0.10, 0.065, 0.03], 0.5)
    flame = value(np.column_stack([np.cos(a) * 2.2, np.sin(a) * 2.2, z * 0.12]), 95)
    soot = step(A.case_length - 7.5 * flame - 1.6, A.case_length - 0.2, z) * outer * fired
    s.lay(soot * 0.85, [0.045, 0.036, 0.028], 0.60, 0.4)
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
    s.base([0.66, 0.62, 0.55], 0.20, vary=0.06)
    s.h += 0.0008 * np.sin(2 * math.pi * r / 0.2)
    fired = s.part == PART.get("round_9mm_empty", 255)
    s.lay(fired * step(1.7, 2.15, r) * 0.7, [0.05, 0.045, 0.04], 0.6, 0.4)
    s.lay(fired * step(1.0, 0.4, r) * 0.35, [0.45, 0.42, 0.38], 0.32)
    s.grime(0.8)


def copper(s):
    x, y, z = s.p.T
    fired = s.part == PART.get("round_9mm_bullet", 255)
    s.base([0.76, 0.395, 0.235], 0.21, vary=0.06)
    s.lay(step(0.45, 0.8, s.blotch) * 0.3, [0.55, 0.25, 0.14], 0.3)
    s.brush((0, 0, 1), 0.0024, 1.0, across=5, length=8)
    s.scratch((0.2, 0, 1), 0.3, [0.88, 0.55, 0.38], 0.14, spacing=1.2, length=8, keep=0.7, depth=0.001)
    s.lay(fired * (z < d.ammo.bullet_base + 0.2) * 0.85, [0.16, 0.155, 0.16], 0.55)
    s.lay(fired * step(0.45, 0.75, value(np.column_stack([np.arctan2(y, x) * 4, z * 0.15, z * 0]), 97)) * 0.45, [0.14, 0.09, 0.07], 0.5)
    s.grime(0.5)


A = d.ammo
PART = {}
FINISH = {f.__name__: f for f in (slide, barrel, frame, small, pin, sight, white, grip, magazine, polymer, follower, brass, primer, copper)}
FINISH["steel"] = barrel


def fill(img, ok, rounds=6):
    """Bleed colours past the islands, first by neighbours, then from coarser copies."""
    img, ok = img.copy(), ok.copy()
    for _ in range(rounds):
        acc = np.zeros_like(img)
        cnt = np.zeros(ok.shape, np.float32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (-1, -1), (1, -1), (-1, 1)):
            m = np.roll(ok, (dy, dx), (0, 1))
            acc += np.roll(img, (dy, dx), (0, 1)) * m[..., None]
            cnt += m
        new = ~ok & (cnt > 0)
        img[new] = acc[new] / cnt[new][:, None]
        ok |= new
    if ok.all():
        return img
    n = ok.shape[0] // 2
    w = ok.reshape(n, 2, n, 2).sum((1, 3))
    small_ = (img * ok[..., None]).reshape(n, 2, n, 2, 3).sum((1, 3)) / np.maximum(w, 1)[..., None]
    if n > 4:
        small_ = fill(small_, w > 0, 1)
    up = small_.repeat(2, 0).repeat(2, 1)
    img[~ok] = up[~ok]
    return img


def slopes(h, pos, ok, part):
    """Tangent normal from height, using the size of each texel on the surface."""
    out = np.zeros(h.shape + (2,), np.float32)
    for k, axis in enumerate((1, 0)):
        f, b = np.roll(ok, -1, axis), np.roll(ok, 1, axis)
        dp = np.linalg.norm(np.roll(pos, -1, axis) - np.roll(pos, 1, axis), axis=2)
        same = ok & f & b & (np.roll(part, -1, axis) == np.roll(part, 1, axis))
        dh = np.roll(h, -1, axis) - np.roll(h, 1, axis)
        texel = np.median(dp[same])
        good = same & (dp > 1e-6) & (dp < 6 * texel)
        out[..., k][good] = np.clip(-dh[good] / dp[good], -1.6, 1.6)
    return out


def srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)


def wire(size, base, rough, metal, ao):
    """Strip shared by all coils: across it runs round the wire, along it down the wire."""
    y0 = int(size * 0.9855)
    h = size - y0
    v, u = np.mgrid[0:h, 0:size].astype(np.float32)
    q = np.column_stack([(u * 60 / size).ravel(), (v / h * 3).ravel(), np.zeros(h * size, np.float32)])
    t = fbm(q, 4, 120).reshape(h, size)
    line = value(q * [0.25, 9, 1], 121).reshape(h, size)
    base[y0:] = np.array([0.34, 0.33, 0.32]) * (0.75 + 0.4 * t + 0.15 * line)[..., None]
    rough[y0:] = 0.24 + 0.16 * t
    metal[y0:] = 1
    ao[y0:] = 0.9


def main():
    work = sys.argv[1]
    m = np.load(f"{work}/maps.npz", allow_pickle=False)
    names, slots = [str(x) for x in m["names"]], [str(x) for x in m["slots"]]
    ident = m["id"]
    ok = ident[..., 2] > 0
    size = ok.shape[0]
    PART.update({n: i + 1 for i, n in enumerate(names)})
    pos, nrm, vis = m["pos"], m["nrm"], m["vis"]
    base = np.zeros((size, size, 3), np.float32)
    rough, metal, ao, h = (np.zeros((size, size), np.float32) for _ in range(4))
    for i, name in enumerate(slots):
        sel = ok & (ident[..., 1] == i + 1)
        if not sel.any() or name not in FINISH:
            continue
        s = Skin(pos[sel], nrm[sel], vis[sel], ident[..., 0][sel], 100 + 7 * i)
        FINISH[name](s)
        base[sel], rough[sel], metal[sel], h[sel] = s.col, s.rough, s.metal, s.h
        ao[sel] = np.clip(s.ao * s.shade, 0, 1) ** 1.1
        print(name, int(sel.sum()), "texels", flush=True)
    slope = slopes(h, pos, ok, ident[..., 0])
    n = np.dstack([slope[..., 0], slope[..., 1], np.ones_like(h)])
    n /= np.linalg.norm(n, axis=2)[..., None]
    base = fill(base, ok)
    orm = fill(np.dstack([ao, np.clip(rough, 0.07, 1), np.clip(metal, 0, 1)]), ok)
    n = np.where(ok[..., None], n, [0, 0, 1])
    if "spring" in slots:
        wire(size, base, orm[..., 1], orm[..., 2], orm[..., 0])
    put = lambda a, f: Image.fromarray((np.clip(a, 0, 1)[::-1] * 255 + 0.5).astype(np.uint8)).save(f"{work}/{f}.png", compress_level=1)
    put(srgb(base), "base")
    put(n * 0.5 + 0.5, "normal")
    put(orm, "orm")


if __name__ == "__main__":
    main()
