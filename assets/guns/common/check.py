"""Look for parts that pass through each other: check.py <poses.json> [every]
Prints, for each pair, the largest shared volume over the frames and the thickness of that overlap."""
import json
import sys

import cartridge
import kit
import look
import numpy as np
import parts
from mathutils import Matrix, Quaternion, Vector

SKIP = set(parts.SQUEEZED) | {"glass"}


def posed(s, p):
    x, y, z, qx, qy, qz, qw = p
    m = np.array(Matrix.LocRotScale(Vector((1000 * x, 1000 * y, 1000 * z)), Quaternion((qw, qx, qy, qz)), None))
    return kit.Solid(s.v @ m[:3, :3].T + m[:3, 3], s.f, s.m)


def apart(a, b):
    (a0, a1), (b0, b1) = a.bounds(), b.bounds()
    return (np.minimum(a1, b1) - np.maximum(a0, b0) < 0.02).any()


def shared(a, b):
    try:
        s = a & b
    except RuntimeError:
        return 0.0, 0.0, None
    lo, hi = s.bounds()
    return s.volume(), float((hi - lo).min()), (lo + hi) / 2


def main():
    src, every = sys.argv[1], int((sys.argv[2:] or [3])[0])
    look.fresh()
    frames = json.load(open(src))["frames"][::every]
    solid = {}
    for n in parts.NODES:
        if n in SKIP:
            continue
        solid[n] = [s for s in parts.node(n) if not s.open_edges() and "spring" not in {kit.SLOTS[m] for m in s.m}]
    cart = {0: cartridge.live(), 1: cartridge.empty()}
    hull = {k: kit.lathe("z", [(z, r) for z, r in cartridge.case_outside()] + (cartridge.bullet_profile(cartridge.A.case_length + 0.05) if k == 0 else []), n=48) for k in cart}
    worst = {}
    for f in frames:
        now = [(n, posed(s, f["parts"].get(n) or (0, 0, 0, 0, 0, 0, 1))) for n, ss in solid.items() if n == "frame" or f["parts"].get(n) for s in ss]
        now += [(f"round{i}", posed(hull[c & 1], p)) for i, (c, p) in enumerate(f["rounds"][:4])]
        for i, (a, sa) in enumerate(now):
            for b, sb in now[i + 1:]:
                if a == b or apart(sa, sb):
                    continue
                v, t, at = shared(sa, sb)
                k = (a.rstrip("0123456789"), b.rstrip("0123456789"))
                if v > worst.get(k, (0,))[0]:
                    worst[k] = (v, t, at.round(1).tolist(), round(1000 * f["t"], 1))
    for k, (v, t, at, ms) in sorted(worst.items(), key=lambda x: -x[1][1]):
        if t > 0.03:
            print(f"{k[0]:13}{k[1]:13} {v:8.3f} mm3  {t:5.2f} mm thick at {at}  t={ms} ms")


if __name__ == "__main__":
    main()
