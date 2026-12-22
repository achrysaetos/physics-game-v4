"""12 gauge shell: loaded with its fold crimp, fired and open, and the wad that leaves the barrel."""
import math

import dims as d
import numpy as np
from kit import Solid, box, engrave, lathe, outline, prism, rod, stack

A = d.ammo
N = 96
STAMP = ("12 GA", "OSK")
HEAD = 16.0  # height of the brass
WALL = 10.1  # outside of the plastic
CUP = 4.3  # brass cup that holds the primer


def case_outside():
    """Radius of the brass along the shell."""
    return [(0.0, A.rim_r - 0.35), (0.12, A.rim_r - 0.1), (0.35, A.rim_r), (A.rim_t - 0.3, A.rim_r), (A.rim_t, A.rim_r - 0.2), (A.rim_t + 0.05, 10.45), (A.rim_t + 0.4, A.body_r), (HEAD - 0.5, A.body_r), (HEAD - 0.1, A.body_r - 0.04), (HEAD, A.body_r - 0.12)]


def silhouette(spent):
    """Outline of the whole round, to look for overlaps."""
    long = A.case_length if spent else A.length
    return [(0, 0)] + case_outside() + [(HEAD + 0.05, WALL), (long - 1.5, WALL), (long, WALL - 1.5), (long, 0)]


def brass(struck):
    p = [(0, 0)] + case_outside() + [(HEAD, WALL - 0.1), (4.0, WALL - 0.1), (4.0, 0)]
    s = lathe("z", p, n=N)
    # Turned recess round the primer, and the letters.
    s = s - lathe("z", [(-0.5, CUP + 0.12), (0.18, CUP + 0.12), (0.18, CUP), (3.0, CUP), (3.0, 0), (-0.5, 0)], n=N)
    return (s - stamp()).paint("brass").beside(*primer(struck))


def stamp(r=7.55, size=2.9):
    out = []
    for word, mid in zip(STAMP, (0.0, math.pi)):
        chars = list(word)
        for i, ch in enumerate(chars):
            if ch == " ":
                continue
            a = mid + (i - (len(chars) - 1) / 2) * math.radians(16.5)
            pos = (-math.sin(a) * r, math.cos(a) * r, 0.0)
            out.append(engrave(ch, size, 0.13, pos, (-math.cos(a), -math.sin(a), 0), (-math.sin(a), math.cos(a), 0)))
    return out


def primer(struck):
    r = A.primer_r
    cup = lathe("z", [(0.1, r + 0.03), (0.02, r + 0.25), (0.02, CUP - 0.3), (0.12, CUP - 0.06), (2.8, CUP - 0.06), (2.8, r + 0.03)], n=48) - rod("z", (0, 0), r + 0.03, -1, 4, n=48)
    if struck:
        dent = [(0.62, 0), (0.6, 0.45), (0.46, 0.85), (0.22, 1.2), (0.06, 1.5), (0.02, 1.75), (0.02, r - 0.35), (0.08, r - 0.12), (0.24, r)]
    else:
        dent = [(0.12, 0), (0.12, r - 0.5), (0.15, r - 0.25), (0.3, r)]
    return cup.paint("cup"), lathe("z", dent + [(2.6, r), (2.6, 0)], n=48).paint("primer")


def ring(r, z, n=N, turn=0.0):
    """Points round the axis; `r` and `z` may change on the way round."""
    a = 2 * math.pi * np.arange(n) / n - turn
    r, z = (np.broadcast_to(np.asarray(v, float), a.shape) for v in (r, z))
    return np.column_stack([r * np.cos(a), r * np.sin(a), z])


def live():
    """Six folds that meet in the middle, pressed into a shallow dish."""
    top, n = A.length, 144
    a = 2 * math.pi * np.arange(n) / n
    rings = [ring(WALL - 0.3, 5.0, n), ring(WALL, 5.3, n), ring(WALL, top - 2.2, n)]
    rings += [ring(WALL - 1.55 * (1 - math.cos(t)), top - 1.55 * (1 - math.sin(t)), n) for t in np.linspace(0.12, math.pi / 2, 7)]
    for r in (8.0, 7.6, 7.2, 6.8, 6.2, 5.5, 4.8, 4.1, 3.4, 2.7, 2.0, 1.4, 0.9, 0.5):
        u = min(1.0, (8.4 - r) / 1.5)
        dish = 1.75 * u * u * (3 - 2 * u)
        # Each fold lies a little over the next: a slow rise and a sharp drop, turned a little toward the middle.
        q = (a * 3 / math.pi) % 1.0
        near = np.minimum(q, 1 - q) * r * math.pi / 3
        lap = (0.42 * q - 0.16) * min(1.0, r / 2.5) - 0.55 * np.exp(-(near / 0.30) ** 2) * min(1.0, r / 1.2)
        rings.append(ring(r, top - dish + lap * u, n, 0.37 * (1 - r / 8.4)))
    return stack(rings).paint("hull").beside(brass(False))


def empty():
    """Fired: the folds stand open and wavy, the inside is burnt."""
    top, n = A.case_length, 144
    a = 2 * math.pi * np.arange(n) / n
    folds = np.cos(6 * a)
    crease = np.exp(-(((a * 3 / math.pi) % 1.0 - 0.5) / 0.07) ** 2)

    def wall(z, inset):
        u = np.clip((z - top + 11.0) / 11.0, 0, 1) ** 1.6
        r = WALL - inset + u * (0.16 * folds - 0.34 * crease + 0.10 * np.sin(2 * a + 0.8) - 0.12)
        rim = u * (0.35 * np.sin(3 * a + 0.4) + 0.25 * folds - 0.35)
        return ring(r, z + rim, n)

    up = [5.3, 30, top - 11, top - 9.5, top - 8, top - 6.5, top - 5, top - 3.5, top - 2, top - 0.8, top - 0.2]
    rings = [ring(WALL - 0.3, 5.0, n), *[wall(z, 0.0) for z in up], wall(top, 0.22), wall(top, 0.55), *[wall(z, 0.75) for z in up[:3:-1]], wall(30, 0.75), ring(9.3, 15.0, n), ring(8.6, 12.5, n), ring(6.5, 11.4, n), ring(3.4, 11.0, n), ring(3.2, 8.0, n)]
    return stack(rings).paint("hull").beside(brass(True))


def wad():
    """Its base at 0: gas seal, cushion, and the cup with its four petals thrown open."""
    s = lathe("z", [(0, 9.25), (0, 8.7), (3.6, 7.6), (3.8, 0), (5.2, 0), (5.2, 8.6), (3.2, 9.2)], n=72)
    legs = [prism("x", outline([(5.0, x * 5.4 - 0.9), (9.0, x * 6.9 - 0.9, 3), (13.4, x * 5.4 - 0.9), (13.4, x * 5.4 + 0.9), (9.0, x * 6.9 + 0.9, 3), (5.0, x * 5.4 + 0.9)], 6), -5.0, 5.0, 0.2) for x in (1, -1)]
    floor = lathe("z", [(13.0, 0), (13.0, 8.4), (13.6, 9.0), (18.0, 9.0), (18.0, 8.0), (15.0, 7.6), (15.0, 0)], n=72)
    s = s + [*legs, floor]
    return s.beside(*[petal(i) for i in range(4)]).paint("wad")


def petal(i, long=23.0, wide=0.68):
    rings = []
    y, z, lean = 8.5, 17.6, 0.0
    m = 14
    for k in range(m + 1):
        u = k / m
        half = wide * (1 - 0.18 * u ** 6)
        t = np.linspace(-half, half, 10)
        out, into = [(9.0 * np.sin(t), 9.0 * np.cos(t) - 8.5), (8.0 * np.sin(t[::-1]), 8.0 * np.cos(t[::-1]) - 8.5)]
        x, h = np.concatenate([out[0], into[0]]), np.concatenate([out[1], into[1]]) * (1 - 0.3 * u)
        rings.append(np.column_stack([x, y + h * math.cos(lean), z - h * math.sin(lean)]))
        y, z = y + long / m * math.sin(lean), z + long / m * math.cos(lean)
        lean += (0.075 + 0.02 * math.sin(2.1 * i)) * (1.25 - u)
    s = stack(rings)
    s = s if s.volume() > 0 else Solid(s.v, [f[::-1] for f in s.f])
    return s.turned("z", i * math.pi / 2 + 0.3)
