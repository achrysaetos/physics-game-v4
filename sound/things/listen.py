"""listen.py [out folder] names…: drops each thing a few times on concrete, writes a WAV and lists its partials.
Compare them with a recording through ring.py.

The blow is computed, not assumed: a Hertz contact between the point that lands and the floor, with the body's own modes giving way."""
import os
import sys

import numpy as np
import soundfile as sf

import shapes

SR = 48000
# What lands: radius of the edge that touches, mm. Most things have one near a millimetre.
EDGE = {"case9": 0.25, "case556": 0.25, "screw": 0.4, "claw_hammer": 2.0, "sledgehammer": 3.0, "crowbar": 2.0, "tile_loose": 0.5}
# What gives: Young's modulus of the thing's own skin where it is not steel, GPa.
SKIN = {"case9": 110, "case556": 110, "round9": 110, "round556": 110, "pistol.magazine": 3, "carbine.magazine": 6, "tile_loose": 50, "coffee_cup": 60}


def load(name):
    return np.load(f"{shapes.CACHE}/out/{name}.npz")


def blow(d, k, speed, radius, e_floor=30e9, e_thing=200e9):
    """Drives the modes through point k for one landing at `speed`; returns impulse, contact time and each mode's complex push (N s)."""
    es = 1 / ((1 - 0.2 ** 2) / e_floor + (1 - 0.3 ** 2) / e_thing)
    stiff = 4 / 3 * es * np.sqrt(radius)
    n, r = d["nrm"][k], d["at"][k] - d["com"]
    arm = np.cross(r, n)
    give = 1 / float(d["mass"]) + arm @ np.linalg.solve(d["inertia"], arm)
    phi, w = d["phi"][k], 2 * np.pi * d["hz"]
    dt = min(2e-7, 0.05 / d["hz"].max())
    q, v = np.zeros(len(w)), np.zeros(len(w))
    x, u, t, force = 0.0, speed, 0.0, []
    while t < 0.02:
        deep = x - phi @ q
        f = stiff * deep ** 1.5 if deep > 0 else 0.0
        if deep <= 0 and t > 5 * dt and u <= 0:
            break
        force.append(f)
        u -= f * give * dt
        x += u * dt
        v += (f * phi - w * w * q) * dt
        q += v * dt
        t += dt
    force = np.array(force)
    ts = np.arange(len(force)) * dt
    push = np.array([np.sum(force * np.exp(-1j * a * ts)) * dt for a in w])
    return force.sum() * dt, ts[-1] if len(ts) else 0, push, -u / speed


def skin(name):
    soft = name.startswith(("ply", "board", "batten", "stud", "offcut")) and 1.0 or name.startswith("chunk") and 6.0 or name.startswith("bucket") and 1.3
    return SKIN.get(name, soft or 200.0) * 1e9


def ring(d, k, push, seconds):
    t = np.arange(int(seconds * SR)) / SR
    y = np.zeros(len(t))
    for m, f in enumerate(d["hz"]):
        if f < 0.45 * SR:
            a = d["phi"][k, m] * d["gain"][m] * push[m]
            y += np.abs(a) * np.exp(-np.pi * f * d["eta"][m] * t) * np.sin(2 * np.pi * f * t + np.angle(a))
    return y


def drops(name, height=0.9, seconds=1.6, seed=1, count=5):
    d = load(name)
    rng = np.random.default_rng(seed)
    y = np.zeros(int(seconds * SR))
    at, v = 0.05, np.sqrt(2 * 9.81 * height)
    free = np.flatnonzero(d["ids"] < 0)
    said = []
    for _ in range(count):
        k = int(rng.choice(free))
        j, tc, push, back = blow(d, k, v, EDGE.get(name, 1.0) * 1e-3, e_thing=skin(name))
        s = ring(d, k, push, min(seconds - at, 1.2))
        i = int(at * SR)
        y[i:i + len(s)] += s[:len(y) - i]
        said.append((at, k, v, j, tc, np.abs(s).max()))
        at += 2 * v * 0.4 / 9.81 * rng.uniform(0.7, 1.2) + 0.03
        v *= 0.45
        if at > seconds - 0.1:
            break
    return d, y, said


if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name in sys.argv[2:]:
        d, y, said = drops(name)
        top = np.abs(y).max()
        sf.write(f"{out}/{name}.wav", (y / top * 0.7).astype(np.float32), SR)
        print(f"{name}: loudest {top:.2f} Pa at 1 m = {20 * np.log10(top / 2e-5):.0f} dB peak")
        for at, k, v, j, tc, p in said[:3]:
            print(f"   {at:.2f} s point {k:2} at {v:.1f} m/s: J {j * 1e3:.2f} mN s, contact {tc * 1e6:.0f} us, peak {p:.2f} Pa")
        t60 = 2.2 / (d["hz"] * d["eta"])
        print("   " + "  ".join(f"{f:.0f}Hz/{1e3 * t:.0f}ms" for f, t in zip(d["hz"][:12], t60)))
