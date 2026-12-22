"""5.56 mm round: live, fired case, and the bullet after the barrel."""
import math

import numpy as np
from kit import lathe, prism, rod
from rounds import A, N, head, primer

STAMP = ("OSK", "5.56")


def case_outside():
    return [(0.0, A.rim_r - 0.2), (0.16, A.rim_r), (A.rim_t - 0.1, A.rim_r), (A.rim_t, A.rim_r - 0.1), (A.rim_t + 0.02, A.groove_r + 0.04), (A.rim_t + 0.1, A.groove_r), (A.groove_z - 0.75, A.groove_r), (A.groove_z, A.body_r - 0.03), (A.groove_z + 0.15, A.body_r),
            (A.shoulder_z - 0.35, A.shoulder_r + 0.02), (A.shoulder_z + 0.1, A.shoulder_r - 0.1), (A.neck_z - 0.25, A.mouth_r + 0.12), (A.neck_z + 0.25, A.mouth_r), (A.case_length - 0.12, A.mouth_r), (A.case_length, A.mouth_r - 0.07)]


def ogive(z):
    """Radius of a slender jacket bullet by position from the case head."""
    z1 = 45.2
    if z <= z1:
        return A.bullet_r
    u = (z - z1) / (A.length - z1)
    return A.bullet_r * (1 - u ** 1.75) * 0.88 + A.bullet_r * 0.12 * max(1 - u ** 6, 0) ** 0.5


def bullet_profile(z0):
    zs = [z0, 45.2] + [45.2 + (A.length - 45.2) * (1 - (1 - i / 26) ** 1.5) for i in range(1, 27)]
    out = [(z, ogive(z)) for z in zs]
    out[-1] = (A.length, 0)
    return out


def cannelure(s):
    """Knurled groove the mouth of the case is pressed into."""
    ring = lathe("z", [(44.3, 4), (44.3, A.bullet_r - 0.11), (45.5, A.bullet_r - 0.11), (45.5, 4)], n=N) - rod("z", (0, 0), A.bullet_r - 0.11, 40, 50, n=N)
    return s - ring


def silhouette(spent):
    """Outline of the whole round, to look for overlaps."""
    return case_outside() + ([] if spent else bullet_profile(A.case_length + 0.05))


def live():
    s = head(lathe("z", case_outside(), n=N), STAMP).paint("brass")
    s = s - rod("z", (0, 0), A.bullet_r + 0.02, A.case_length - 0.9, 60, n=N)
    b = cannelure(lathe("z", bullet_profile(A.case_length - 0.85), n=N)).paint("copper")
    return s.paint("brass").beside(primer(False), b)


def empty():
    wall = [(4.3, 0), (4.4, 2.4), (5.2, 3.4), (8.0, 4.0), (16, 4.32), (A.shoulder_z - 0.4, A.shoulder_r - 0.33), (A.shoulder_z + 0.1, A.shoulder_r - 0.45), (A.neck_z - 0.2, A.mouth_r - 0.2), (A.neck_z + 0.2, A.mouth_r - 0.33), (A.case_length - 0.25, A.mouth_r - 0.33), (A.case_length + 0.1, A.mouth_r - 0.24)]
    s = head(lathe("z", case_outside(), n=N) - [lathe("z", wall, n=N), rod("z", (0, 0), 0.6, 1.0, 6, n=20)], STAMP)
    return s.paint("brass").beside(primer(True))


def bullet():
    """Fired: six grooves pressed in by the lands, a tapered tail. Origin at the case head like the others."""
    b = A.bullet_base
    s = lathe("z", [(b, A.bullet_r - 0.5), (b + 3.2, A.bullet_r - 0.02)] + bullet_profile(b + 3.4)[0:], n=N)
    cuts = []
    for i in range(6):
        g = prism("z", [(2.76, -0.5), (4, -0.5), (4, 0.5), (2.76, 0.5)], b - 1, 46.4)
        ang = i * math.pi / 3 + 2 * math.pi * (g.v[:, 2] - b) / 178
        x, y = g.v[:, 0].copy(), g.v[:, 1].copy()
        g.v[:, 0], g.v[:, 1] = x * np.cos(ang) - y * np.sin(ang), x * np.sin(ang) + y * np.cos(ang)
        cuts.append(g)
    return (cannelure(s) - cuts).paint("copper")
