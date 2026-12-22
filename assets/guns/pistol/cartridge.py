"""9 mm round: live, fired case, and the bullet after the barrel."""
import math

import dims as d
import numpy as np
from kit import engrave, lathe, prism, rod

A = d.ammo
N = 72
STAMP = ("OSK", "9x19", "26")


def case_outside():
    return [(0.0, A.rim_r - 0.22), (0.18, A.rim_r), (A.rim_t - 0.1, A.rim_r), (A.rim_t, A.rim_r - 0.1), (A.rim_t + 0.02, A.groove_r + 0.04), (A.rim_t + 0.1, A.groove_r), (A.groove_z - 0.62, A.groove_r), (A.groove_z, A.body_r - 0.03), (A.groove_z + 0.15, A.body_r), (A.case_length - 0.12, A.mouth_r), (A.case_length, A.mouth_r - 0.08)]


def ogive(z):
    """Radius of a round-nosed jacket bullet by position from the case head."""
    z1 = 20.4
    if z <= z1:
        return A.bullet_r
    u = (z - z1) / (A.length - z1)
    return A.bullet_r * max(1 - u ** 2.35, 0) ** 0.62


def bullet_profile(z0):
    zs = [z1 for z1 in (z0, 20.4)] + [20.4 + (A.length - 20.4) * (1 - (1 - i / 26) ** 1.8) for i in range(1, 27)]
    out = [(z, ogive(z)) for z in zs]
    out[-1] = (A.length, 0)
    return out


def stamp():
    """Letters round the primer, read from behind."""
    out = []
    r = 3.52
    for word, mid in zip(STAMP, (0.0, math.radians(180), math.radians(90))):
        if word == "26":
            continue
        step = math.radians(21)
        chars = list(word)
        for i, ch in enumerate(chars):
            a = mid + (i - (len(chars) - 1) / 2) * step
            pos = (-math.sin(a) * r, math.cos(a) * r, 0.0)
            out.append(engrave(ch, 1.75, 0.11, pos, (-math.cos(a), -math.sin(a), 0), (-math.sin(a), math.cos(a), 0)))
    return out


def primer(struck):
    r = A.primer_r
    if struck:
        dent = [(0.42, 0), (0.4, 0.28), (0.3, 0.55), (0.14, 0.78), (0.03, 0.95), (0.0, 1.1), (0.0, r - 0.3), (0.05, r - 0.14), (0.2, r - 0.03)]
    else:
        dent = [(0.1, 0), (0.1, r - 0.42), (0.13, r - 0.24), (0.28, r - 0.03)]
    return lathe("z", dent + [(1.6, r - 0.03), (1.6, 0)], n=40).paint("primer")


def head(s):
    s = s - lathe("z", [(-0.5, A.primer_r + 0.12), (0.04, A.primer_r + 0.12), (0.16, A.primer_r), (1.7, A.primer_r)], n=N)
    return s - stamp()


def live():
    """Closed at the mouth by the bullet, so the case is modelled solid."""
    p = case_outside()
    s = head(lathe("z", p, n=N)).paint("brass")
    crimp = rod("z", (0, 0), A.bullet_r + 0.02, A.case_length - 0.7, 24, n=N)
    s = s - crimp
    b = lathe("z", bullet_profile(A.case_length - 0.65), n=N).paint("copper")
    return s.paint("brass").beside(primer(False), b)


def empty():
    wall = [(3.9, 0), (4.0, 2.6), (4.6, 3.5), (6.5, 4.1), (11, 4.45), (A.case_length - 0.25, A.mouth_r - 0.31), (A.case_length + 0.1, A.mouth_r - 0.2)]
    out = case_outside()
    s = head(lathe("z", out, n=N) - [lathe("z", wall, n=N), rod("z", (0, 0), 0.55, 1.0, 5, n=20)])
    return s.paint("brass").beside(primer(True))


def bullet():
    """Fired: six grooves pressed in by the lands. Origin at the case head like the others."""
    s = lathe("z", [(A.bullet_base, A.bullet_r - 0.45), (A.bullet_base + 0.45, A.bullet_r)] + bullet_profile(A.bullet_base + 0.5)[1:], n=N)
    s = s - lathe("z", [(A.bullet_base - 1, 3.1), (A.bullet_base + 0.35, 3.0)], n=48)
    cuts = []
    for i in range(6):
        a = i * math.pi / 3
        g = prism("z", [(4.35, -0.85), (6, -0.85), (6, 0.85), (4.35, 0.85)], A.bullet_base - 1, 21.6)
        ang = a + 2 * math.pi * (g.v[:, 2] - A.bullet_base) / 250
        x, y = g.v[:, 0].copy(), g.v[:, 1].copy()
        g.v[:, 0] = x * np.cos(ang) - y * np.sin(ang)
        g.v[:, 1] = x * np.sin(ang) + y * np.cos(ang)
        cuts.append(g)
    return (s - cuts).paint("copper")
