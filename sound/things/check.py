"""check.py [bar plate ring sphere converge]: the solver against closed forms, and against itself on finer meshes."""
import sys

import numpy as np

import catalogue
import fem
import radiate
from build import rect, slab, turned
from model import MATERIALS

STEEL = MATERIALS["steel"]
RHO, E, NU = STEEL[0], 205e9, 0.29


def against(what, got, want):
    got, want = np.array(got), np.array(want)
    print(f"{what}\n   solved  {' '.join(f'{g:9.1f}' for g in got)}\n   closed  {' '.join(f'{g:9.1f}' for g in want)}"
          f"\n   error % {' '.join(f'{g:9.2f}' for g in 100 * (got / want - 1))}", flush=True)


def bar():
    a, l = 6e-3, 0.3
    m = slab("bar", rect(-3, 3, -3, 3), (0, 300), 50, 3, "steel", None, 1, count=12).solve()
    c = np.sqrt(E / RHO)
    k = np.array([4.73004, 7.85320, 10.99561])
    bend = k ** 2 / (2 * np.pi * l ** 2) * c * a / np.sqrt(12)
    twist = np.sqrt(E / (2 * (1 + NU)) / RHO) * np.sqrt(0.1406 / (1 / 6)) / (2 * l)
    against("free steel bar 300 x 6 x 6: three bending pairs, one twist", [*m.hz[[0, 2, 4]], m.hz[np.argmin(np.abs(m.hz - twist))]], [*bend, twist])


def plate():
    """Free square plate; Leissa's values are for Poisson 0.3."""
    a, h = 0.2, 2e-3
    m = slab("plate", rect(-100, 100, -100, 100), (0, 2), 1, 11, (RHO, fem.isotropic(E, 0.3), 0), None, 1, count=8).solve()
    d = E * h ** 3 / 12 / (1 - 0.09)
    lam = np.array([13.489, 19.789, 24.432, 35.024, 35.024, 61.526])
    against("free steel plate 200 x 200 x 2", m.hz[:6], lam / (2 * np.pi * a * a) * np.sqrt(d / (RHO * h)))


def ring():
    r, h, w = 50e-3, 3e-3, 3e-3
    m = turned("ring", [[(48.5, 0), (51.5, 0), (51.5, 3), (48.5, 3)]], ["steel"], [3.1], 60, None, count=16).solve()
    n = np.array([2, 3, 4])
    want = n * (n * n - 1) / np.sqrt(n * n + 1) * np.sqrt(E * h * h / 12 / RHO) / r ** 2 / (2 * np.pi)
    # In-plane pairs are those that hardly move along the axis.
    flat = [f for k, f in enumerate(m.hz) if (m.u[:, 2, k] ** 2).mean() < 0.02 * (m.u[:, :, k] ** 2).sum(1).mean()]
    against("free steel ring, 100 mm, 3 x 3: in its plane, 2, 3, 4 waves", flat[0:6:2], want)


def sphere():
    a, n = 0.02, 4000
    x = radiate.sphere(n) * a
    normal, area = x / a, np.full(n, 4 * np.pi * a * a / n)

    def full(lo, h, count):
        g = np.stack(np.meshgrid(*[lo[i] + h * np.arange(count[i]) for i in range(3)], indexing="ij"), -1)
        return np.linalg.norm(g, axis=-1) < a

    b = radiate.Body(x, normal, area, full, np.sqrt(area.sum() / 850), 0.0)
    u = np.zeros((n, 3, 2))
    u[:, :, 0], u[:, 2, 1] = normal, 1
    v = b.velocity(u)
    ka = np.array([0.02, 0.1, 0.5, 1, 2, 4])
    got, want, face = [], [], []
    for q in ka:
        k = q / a
        f = k * radiate.C / (2 * np.pi)
        got.append(b.gain(v, f))
        want.append([radiate.Z * k * a * a / np.sqrt(1 + q * q), 2 * np.pi * f * radiate.RHO / k ** 2 * q ** 3 / np.sqrt(q ** 4 + 4) / np.sqrt(3)])
    got, want = np.array(got), np.array(want)
    print("sphere of 20 mm at ka", ka)
    against("  breathing, Pa at 1 m per m/s x 1000", got[:, 0] * 1e3, want[:, 0] * 1e3)
    against("  shaking to and fro, x 1000", got[:, 1] * 1e3, want[:, 1] * 1e3)
    m = 1500
    i = np.arange(m) + 0.5
    r, th = a * np.sqrt(i / m), np.pi * (1 + 5 ** 0.5) * i
    p = np.stack([r * np.cos(th), r * np.sin(th), 0 * r], 1)
    q = np.linspace(0, 2 * np.pi, 200)
    rim = np.stack([a * np.cos(q), a * np.sin(q), 0 * q], 1)
    s = radiate.Sheet(p, np.tile([0, 0, 1.0], (m, 1)), np.full(m, np.pi * a * a / m), np.stack([rim[:-1], rim[1:]], 1), 1000)
    got, want = [], []
    for q in (0.05, 0.1, 0.2):
        k = q / a
        f = k * radiate.C / (2 * np.pi)
        got.append(s.gain(np.ones((len(s.x), 1)), f)[0] * 1e6)
        want.append(1e6 * k * 2 * np.pi * f * radiate.RHO * 8 / 3 * a ** 3 / (4 * np.pi) / np.sqrt(3))
    against("  thin disc shaking, small against the wave, x 1e6", got, want)


def converge():
    def show(name, makers):
        rows = []
        for tag, make in makers:
            m = make()
            m.count, m.liquid = 12, None
            m.solve()
            rows.append(m.hz[:12])
            print(f"   {name} {tag:14} {len(m.x):6} nodes  " + " ".join(f"{f:8.0f}" for f in rows[-1]), flush=True)
        d = 100 * (rows[-2] / rows[-1] - 1)
        print(f"   {name}: the mesh in use is off by at most {np.abs(d).max():.2f} % from the finest, first mode {d[0]:.2f} %", flush=True)

    from catalogue import CASE9, MASS, case, pistol_magazine, small_tin, solid
    pick = sys.argv[2:]
    todo = {
        "case9": [(f"{s} mm/{n}", lambda s=s, n=n: case("case9", "pistol", CASE9, s, n)) for s, n in ((1.0, 24), (0.6, 36), (0.42, 52))],
        "screw": [(f"{e} mm", lambda e=e, t=t: solid("screw", "props.screw", "steel", MASS["screw"], e, t)) for e, t in ((2, 0.1), (1.2, 0.06), (0.8, 0.04))],
        "pistol.barrel": [(f"{e} mm", lambda e=e, t=t: solid("b", "pistol.barrel", "steel", 0.105, e, t)) for e, t in ((8, 0.35), (5, 0.2), (3.2, 0.12))],
        "pistol.slide": [(f"{e} mm", lambda e=e, t=t: solid("s", "pistol.slide", "steel", 0.44, e, t)) for e, t in ((12, 0.5), (7, 0.25), (4.5, 0.16))],
        "small_tin": [(f"{e} mm/{n}", lambda e=e, n=n: small_tin(e, n)) for e, n in ((4.6, 44), (3.2, 60), (2.4, 80))],
        "pistol.magazine": [(f"44 x {k} round", lambda k=k: pistol_magazine(k)) for k in (1.0, 1.5, 2.2)],
    }
    for name, makers in todo.items():
        if not pick or name in pick:
            show(name, makers)


if __name__ == "__main__":
    for name in ([sys.argv[1]] if len(sys.argv) > 1 else ["bar", "plate", "ring", "sphere", "converge"]):
        globals()[name]()
