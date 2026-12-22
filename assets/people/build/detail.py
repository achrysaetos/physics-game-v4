"""Tiling fabric close-ups for the runtime: red is brightness (0.5 neutral), green and blue the normal's x and y."""
import os
import numpy as np
import scipy.ndimage as nd
from PIL import Image

PH = "/tmp/dl/people/ph"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../web/public/assets/people/tex")
MAPS = {"denim": "denim_fabric_04", "flannel": "jersey_melange", "fleece": "knitted_fleece", "canvas": "rough_linen"}


def make(name, asset, size=1024):
    d = np.asarray(Image.open(f"{PH}/{asset}/Diffuse.jpg").convert("L").resize((size, size), Image.LANCZOS), np.float32) / 255
    n = np.asarray(Image.open(f"{PH}/{asset}/nor_gl.jpg").convert("RGB").resize((size, size), Image.LANCZOS), np.float32) / 255
    # the garment atlas already holds everything coarser than about 1.5 mm
    d = d / nd.gaussian_filter(d, size * .0055, mode="wrap")
    xy = n[..., :2] - np.stack([nd.gaussian_filter(n[..., k], size * .0055, mode="wrap") for k in (0, 1)], -1) + .5
    a = np.concatenate([(d * .5)[..., None], xy], -1)
    os.makedirs(OUT, exist_ok=True)
    p = f"{OUT}/detail_{name}.webp"
    Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(p, quality=82, method=6)
    print(p, os.path.getsize(p) // 1024, "KB")


def skin(size=1024, cells=30, seed=5):
    """The net of fine skin lines with pores where they cross; one tile is about 24 mm."""
    rng = np.random.default_rng(seed)
    g = (np.arange(size) + .5) / size * cells
    y, x = np.meshgrid(g, g, indexing="ij")
    jit = rng.uniform(.08, .92, (cells, cells, 2))
    size_ = rng.uniform(.0, 1, (cells, cells))
    iy, ix = y.astype(int), x.astype(int)
    d1, d2, who = np.full(x.shape, 9.0), np.full(x.shape, 9.0), np.zeros(x.shape)
    for a in (-2, -1, 0, 1, 2):
        for b in (-2, -1, 0, 1, 2):
            cy, cx = iy + a, ix + b
            j = jit[cy % cells, cx % cells]
            d = np.hypot((cy + j[..., 0] - y), (cx + j[..., 1] - x) * .8)
            near = d < d1
            d2 = np.where(near, d1, np.minimum(d2, d))
            who = np.where(near, size_[cy % cells, cx % cells], who)
            d1 = np.minimum(d1, d)
    line = np.exp(-((d2 - d1) / .13) ** 2)
    pore = np.clip(1 - d1 / (.16 + .16 * who), 0, 1) ** .8 * (who > .45)
    rough = nd.gaussian_filter(rng.normal(0, 1, x.shape), 2.0, mode="wrap") * 4
    h = -.75 * line - .9 * pore + .22 * rough
    h = nd.gaussian_filter(h, 1.6, mode="wrap")
    gy, gx = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / 2, (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / 2
    a = np.stack([.5 * (1 - .10 * line - .34 * pore + .03 * rough), .5 - gx * 2.6, .5 + gy * 2.6], -1)
    p = f"{OUT}/detail_skin.webp"
    Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(p, quality=84, method=6)
    print(p, os.path.getsize(p) // 1024, "KB", (a[..., 1:] - .5).std())


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    skin()
    for k, v in MAPS.items():
        make(k, v)
