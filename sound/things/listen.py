"""listen.py out names…: drops each thing a few times on concrete, writes out/<name>.wav and lists its partials.
listen.py out a+b:contact@speed…: knocks two steel parts of a gun together at a named contact, both free, and lists the shares of the bands.
Compare with a recording through ring.py.

The blow is computed, not assumed: a Hertz contact with the modes of what is struck giving way."""
import os
import sys

import numpy as np
import soundfile as sf
from scipy.signal import butter, sosfiltfilt

import catalogue
import shapes

SR = 48000
BANDS = [(300, 1000), (1000, 2000), (2000, 4000), (4000, 8000), (8000, 12000), (12000, 16000), (16000, 20000)]
# What lands: radius of the edge that touches, mm. Most things have one near a millimetre.
EDGE = {"case9": 0.25, "case556": 0.25, "screw": 0.4, "claw_hammer": 2.0, "sledgehammer": 3.0, "crowbar": 2.0, "tile_loose": 0.5}
# What gives: Young's modulus of the thing's own skin where it is not steel, GPa.
SKIN = {"case": 110, "round": 110, "pistol.magazine": 3, "carbine.magazine": 6, "tile": 50, "coffee_cup": 60, "chunk": 6, "bucket": 1.3,
        "ply": 1, "board": 1, "batten": 1, "stud": 1, "offcut": 1}


def load(name):
    return np.load(f"{shapes.CACHE}/out/{name}.npz")


def skin(name):
    return next((e for k, e in SKIN.items() if name.startswith(k)), 200.0) * 1e9


def spring(radius, e1, e2):
    """Hertz: force per depth^1.5 of a ball on a flat."""
    return 4 / 3 / (0.94 / e1 + 0.94 / e2) * np.sqrt(radius)


def blow(struck, speed, stiff, longest=0.02):
    """Force over time between bodies that close in at `speed`; struck: (result, point, give of the rigid body in 1/kg) of each."""
    modes = [(d["phi"][k], 2 * np.pi * d["hz"]) for d, k, _ in struck]
    give = sum(g for *_, g in struck)
    dt = min(2e-7, 0.05 / max(d["hz"].max() for d, *_ in struck))
    q, v = [np.zeros(len(w)) for _, w in modes], [np.zeros(len(w)) for _, w in modes]
    x, u, force = 0.0, speed, []
    while len(force) * dt < longest:
        deep = x - sum(p @ a for (p, _), a in zip(modes, q))
        f = stiff * deep ** 1.5 if deep > 0 else 0.0
        if deep <= 0 and len(force) > 5 and u <= 0:
            break
        force.append(f)
        u -= f * give * dt
        x += u * dt
        for i, (p, w) in enumerate(modes):
            v[i] += (f * p - w * w * q[i]) * dt
            q[i] += v[i] * dt
    return np.array(force), dt


def ring(d, k, force, dt, seconds):
    t, ts = np.arange(int(seconds * SR)) / SR, np.arange(len(force)) * dt
    y = np.zeros(len(t))
    for m, f in enumerate(d["hz"]):
        if f < 0.45 * SR:
            a = d["phi"][k, m] * d["gain"][m] * np.sum(force * np.exp(-2j * np.pi * f * ts)) * dt
            y += np.abs(a) * np.exp(-np.pi * f * d["eta"][m] * t) * np.sin(2 * np.pi * f * t + np.angle(a))
    return y


def said(y, force, dt, speed):
    top = np.abs(y).max()
    print(f"   {speed:.1f} m/s: {force.sum() * dt * 1e3:.2f} mN s in {len(force) * dt * 1e6:.0f} us, peak {top:.2f} Pa at 1 m = {20 * np.log10(top / 2e-5):.0f} dB")


def drops(name, height=0.9, seconds=1.6, seed=1, count=5):
    d = load(name)
    rng = np.random.default_rng(seed)
    y = np.zeros(int(seconds * SR))
    at, v = 0.05, np.sqrt(2 * 9.81 * height)
    free = np.flatnonzero(d["ids"] < 0)
    print(name)
    for _ in range(count):
        k = int(rng.choice(free))
        arm = np.cross(d["at"][k] - d["com"], d["nrm"][k])
        give = 1 / float(d["mass"]) + arm @ np.linalg.solve(d["inertia"], arm)
        force, dt = blow([(d, k, give)], v, spring(EDGE.get(name, 1.0) * 1e-3, 30e9, skin(name)))
        s = ring(d, k, force, dt, min(seconds - at, 1.2))
        i = int(at * SR)
        y[i:i + len(s)] += s[:len(y) - i]
        said(s, force, dt, v)
        at += 2 * v * 0.4 / 9.81 * rng.uniform(0.7, 1.2) + 0.03
        v *= 0.45
        if at > seconds - 0.1:
            break
    t60 = 2.2 / (d["hz"] * d["eta"])
    print("   " + "  ".join(f"{f:.0f}Hz/{1e3 * t:.0f}ms" for f, t in zip(d["hz"][:12], t60)))
    return y


def clash(what, seconds=0.25):
    pair, how = what.split(":")
    contact, speed = how.split("@")
    names = pair.split("+")
    number = next(s["id"] for s in catalogue.GUNS[names[0].split(".")[0]]["sounds"] if s["name"] == contact)
    struck = []
    for n in names:
        d = load(n)
        struck.append((d, int(np.flatnonzero(d["ids"] == number)[0]), 1 / float(d["mass"])))
    force, dt = blow(struck, float(speed), spring(5e-3, 200e9, 200e9))
    y = np.concatenate([np.zeros(480), sum(ring(d, k, force, dt, seconds) for d, k, _ in struck)])
    print(what)
    said(y, force, dt, float(speed))
    e = np.array([(sosfiltfilt(butter(4, b, "band", fs=SR, output="sos"), y) ** 2).sum() for b in BANDS])
    print("   shares in %: " + "  ".join(f"{a / 1e3:g}-{b / 1e3:g}k {100 * q:.0f}" for (a, b), q in zip(BANDS, e / e.sum())))
    return y


if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name in sys.argv[2:]:
        y = clash(name) if ":" in name else drops(name)
        sf.write(f"{out}/{name}.wav", (y / np.abs(y).max() * 0.7).astype(np.float32), SR)
