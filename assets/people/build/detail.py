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


if __name__ == "__main__":
    for k, v in MAPS.items():
        make(k, v)
