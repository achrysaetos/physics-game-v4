"""Brass, copper and the other surfaces that look the same on every gun."""
import math

import cartridge
import numpy as np
from noise import fbm, held, step, value
from rounds import A
from skin import CARBON, STEEL

OUT = np.array(cartridge.case_outside()).T  # radius of the case along it


def brass(s):
    x, y, z = s.p.T
    fired = s.like("empty")
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    s.base([0.78, 0.545, 0.235], 0.20)
    s.lay(step(0.42, 0.75, s.broad) * 0.30, [0.62, 0.39, 0.15], 0.27)
    wall = np.abs(s.n[:, 2]) < 0.5
    outer = wall & (r > np.interp(z, *OUT) - 0.12)
    ring = np.column_stack([np.cos(a) * 34, np.sin(a) * 34, z * 0.10])
    s.h += outer * 0.0026 * ((value(ring, 90) - 0.5) + (value(ring * [2.2, 2.2, 1.4], 91) - 0.5))
    head = (s.n[:, 2] < -0.6) & (z < 0.5)
    s.h += head * 0.0018 * held(0.12, s.grain) * np.sin(2 * math.pi * r / 0.24) * (0.4 + value(np.column_stack([r * 2, r * 0, r * 0]), 92))
    s.lay((z < A.groove_z + 0.1) * (z > A.rim_t - 0.1) * 0.5, [0.55, 0.36, 0.14], 0.33)
    s.scratch((0, 0.0, 1), 0.45 * outer, [0.90, 0.68, 0.36], 0.12, spacing=0.9, length=9, keep=0.62, depth=0.0015, width=0.04)
    s.scratch((1, 0.4, 0.2), 0.35, [0.55, 0.36, 0.13], 0.3, spacing=2.2, length=5, keep=0.78, depth=0.002)
    s.grime(0.7, [0.10, 0.065, 0.03], 0.5)
    flame = fbm(np.column_stack([np.cos(a) * 1.6, np.sin(a) * 1.6, z * 0.10]), 4, 95)
    reach = 3.0 + 16 * np.clip(flame - 0.30, 0, 1)
    soot = np.clip((z - A.case_length + reach) / reach, 0, 1) ** 1.3 * (0.7 + 0.6 * (s.cloud - 0.5)) * outer * fired
    s.lay(soot * 0.80, [0.050, 0.040, 0.030], 0.55, 0.45)
    s.lay(fired * (step(A.case_length - 1.2, A.case_length, z)) * 0.5, [0.03, 0.026, 0.022], 0.7, 0.3)
    inside = fired & (r < np.interp(z, *OUT) - 0.12) & (z > 0.9) & ~head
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
    fired = s.like("empty")
    s.lay(fired * step(1.7, 2.15, r) * 0.7, [0.05, 0.045, 0.04], 0.6, 0.4)
    s.lay(fired * step(1.0, 0.4, r) * 0.35, [0.45, 0.42, 0.38], 0.32)
    s.grime(0.8)


def copper(s):
    x, y, z = s.p.T
    fired = s.like("bullet")
    s.base([0.76, 0.395, 0.235], 0.21)
    s.lay(step(0.42, 0.75, s.broad) * 0.3, [0.55, 0.25, 0.14], 0.3)
    s.brush((0, 0, 1), 0.0018, 1.0, across=5, length=8)
    s.scratch((0.2, 0, 1), 0.3, [0.88, 0.55, 0.38], 0.14, spacing=1.6, length=8, keep=0.7, depth=0.001)
    s.lay(fired * (z < A.bullet_base + 0.2) * 0.85, [0.16, 0.155, 0.16], 0.55)
    s.lay(fired * step(0.45, 0.75, value(np.column_stack([np.arctan2(y, x) * 4, z * 0.15, z * 0]), 97)) * 0.45, [0.14, 0.09, 0.07], 0.5)
    s.grime(0.5)


def pin(s):
    s.base(STEEL * 0.92, 0.22)
    s.brush((0.3, 1, 0.2), 0.0012, across=4)
    s.wear(0.4, STEEL * 1.1, 0.15)
    s.film(0.25, CARBON * 5, 0.42, 0.7)
    s.grime(0.8)
    s.oil(0.3)
    s.dust(0.4)


def white(s):
    s.base([0.66, 0.67, 0.58], 0.42, 0.0, 0.05)
    s.lay(step(0.5, 0.8, s.fine) * 0.25, [0.35, 0.33, 0.28], 0.6)


def polymer(s, col=(0.020, 0.020, 0.021)):
    s.base(col, 0.52, 0.0, 0.05)
    s.blast(0.010)
    s.lay(step(0.3, 0.9, s.edge) * 0.4, np.asarray(col) * 1.9, 0.38)
    s.scratch((1, 0.1, 0.4), 0.3, np.asarray(col) * 2.4, 0.5, spacing=3.0, length=8, keep=0.74)
    s.metal[:] = 0
    s.grime(0.3)
    s.dust(0.6)
