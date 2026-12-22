"""Tiling map of bead-blasted metal for the renderer's detail slot: detail.py <out.webp>
Red is brightness (half is neutral), green and blue the lean of the surface."""
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

N = 512
rng = np.random.default_rng(5)
h = np.zeros((N, N))
# Craters of beads of a few sizes, wrapped at the borders.
yy, xx = np.mgrid[0:N, 0:N]
for r, count, depth in ((7, 900, 1.0), (4.5, 2600, 0.6), (3, 5200, 0.35)):
    k = int(r) + 1
    gy, gx = np.mgrid[-k:k + 1, -k:k + 1]
    for _ in range(count):
        y, x = rng.random(2) * N
        d = np.hypot(gy - y % 1, gx - x % 1) / r
        i = (int(y) + gy) % N, (int(x) + gx) % N
        h[i] = np.minimum(h[i], h[i] * 0.45 - depth * np.clip(1 - d * d, 0, 1))
h = gaussian_filter(h, 0.8, mode="wrap")
# A few hair scratches.
for _ in range(26):
    y, x, a, n = rng.random() * N, rng.random() * N, rng.normal(0, 0.5), int(rng.uniform(60, 260))
    for t in np.arange(0, n, 0.5):
        i = int(y + t * np.sin(a)) % N, int(x + t * np.cos(a)) % N
        h[i] = min(h[i], -0.55)
h = gaussian_filter(h, 0.5, mode="wrap")
gx = 0.5 * (np.roll(h, -1, 1) - np.roll(h, 1, 1))
gy = 0.5 * (np.roll(h, -1, 0) - np.roll(h, 1, 0))
s = 0.5 / np.percentile(np.hypot(gx, gy), 99.5)
v = (h - h.mean()) / h.std()
out = np.dstack([0.5 + 0.05 * v, 0.5 - gx * s, 0.5 - gy * s])
Image.fromarray((np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8)).save(sys.argv[1], quality=92, method=6)
