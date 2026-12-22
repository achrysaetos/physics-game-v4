"""One tile of cloth pushed together along u by a tenth, buckling over an uneven body: red and green its slopes, blue its height.

Foppl and von Karman's plate, relaxed in Fourier space, with nothing but the body on one side and a light pull towards it on the other."""
import os
import numpy as np
import scipy.fft as sf
from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../web/public/assets/people/tex")
SIDE = .30          # m
SHORT = .10         # share of the length along u that has to go somewhere
STRETCH = 60.       # N/m, soft enough to relax quickly; what matters is that it is far stiffer than the bending
BEND = 1.2e-5       # N m
RUB = .024          # m, how far friction on the body lets the slack travel
LIE = 2000.         # N/m3, how the cloth around it keeps a ruck from growing without end
BODY = 6e4          # N/m3
STEEP = 1.5         # slope at full red or green


def grid(n):
    f = np.fft.fftfreq(n, SIDE / n) * 2 * np.pi
    return f, np.abs(f[:n // 2 + 1])


def cloud(n, scale, seed):
    """Even noise without anything finer than `scale`, spread one."""
    ky, kx = grid(n)
    a = sf.irfft2(sf.rfft2(np.random.default_rng(seed).normal(size=(n, n))) * np.exp(-(ky[:, None] ** 2 + kx ** 2) * scale ** 2 / 2), s=(n, n))
    return (a - a.mean()) / a.std()


def relax(n, steps, seed):
    ky, kx = grid(n)
    ky = ky[:, None]
    k2 = kx ** 2 + ky ** 2
    near, keep, whole = np.exp(-k2 * RUB ** 2 / 2), k2 < (np.pi * n / SIDE * .6) ** 2, np.maximum(k2, 1e-9) ** 2
    out = lambda a: sf.irfft2(a, s=(n, n))
    body = cloud(n, .018, seed) * .0025
    short, lie = SHORT * np.exp(.55 * cloud(n, .03, seed + 3)), LIE * np.exp(.8 * cloud(n, .03, seed + 2))
    H = sf.rfft2(body + cloud(n, .004, seed + 1) * .0008)
    for t in range(steps):
        hx, xx, yy, xy, h = out(1j * kx * H), out(-kx * kx * H), out(-ky * ky * H), out(-kx * ky * H), out(H)
        airy = -STRETCH * sf.rfft2(xx * yy - xy ** 2) / whole
        airy[0, 0] = 0
        sx = out(-ky * ky * airy) + STRETCH * (out(sf.rfft2(hx ** 2) * near) / 2 - short)
        load = sx * xx + out(-kx * kx * airy) * yy + 2 * out(kx * ky * airy) * xy + BODY * np.maximum(body - h, 0) - lie * np.maximum(h - body, 0)
        dt = 1 / (max(-sx.min(), 1.) * (np.pi / .006) ** 2)
        H = (H + dt * sf.rfft2(load)) * keep / (1 + dt * BEND * k2 ** 2)
    return out(H)


n = 256
h = relax(n, 3000, 3)
su, sv = [(np.roll(h, -1, a) - np.roll(h, 1, a)) / (2 * SIDE / n) for a in (1, 0)]
low, high = np.quantile(h, [.02, .98])
im = np.stack([su / STEEP / 2 + .5, sv / STEEP / 2 + .5, (h - low) / (high - low)], -1)
p = f"{OUT}/crease.webp"
Image.fromarray((np.clip(im, 0, 1) * 255 + .5).astype(np.uint8)).save(p, quality=92, method=6)
print(p, os.path.getsize(p) // 1024, "KB", f"slope {su.std():.2f} {sv.std():.2f}, height {1000 * low:.1f}..{1000 * high:.1f} mm")
