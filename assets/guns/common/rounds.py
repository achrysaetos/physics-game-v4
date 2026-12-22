"""What the heads of brass cartridges share, sized by the gun's own `dims.ammo`."""
import math

import dims as d
from kit import engrave, lathe

A = d.ammo
N = 72


def stamp(words, r=3.52, size=1.75):
    """Letters round the primer, read from behind."""
    out = []
    for word, mid in zip(words, (0.0, math.pi)):
        step = math.radians(21)
        chars = list(word)
        for i, ch in enumerate(chars):
            a = mid + (i - (len(chars) - 1) / 2) * step
            pos = (-math.sin(a) * r, math.cos(a) * r, 0.0)
            out.append(engrave(ch, size, 0.11, pos, (-math.cos(a), -math.sin(a), 0), (-math.sin(a), math.cos(a), 0)))
    return out


def primer(struck):
    r = A.primer_r
    if struck:
        dent = [(0.42, 0), (0.4, 0.28), (0.3, 0.55), (0.14, 0.78), (0.03, 0.95), (0.0, 1.1), (0.0, r - 0.3), (0.05, r - 0.14), (0.2, r - 0.03)]
    else:
        dent = [(0.1, 0), (0.1, r - 0.42), (0.13, r - 0.24), (0.28, r - 0.03)]
    return lathe("z", dent + [(1.6, r - 0.03), (1.6, 0)], n=40).paint("primer")


def head(s, words):
    s = s - lathe("z", [(-0.5, A.primer_r + 0.12), (0.04, A.primer_r + 0.12), (0.16, A.primer_r), (1.7, A.primer_r)], n=N)
    return s - stamp(words)
