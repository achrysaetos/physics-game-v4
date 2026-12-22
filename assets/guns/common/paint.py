"""Turns the baked maps into textures: paint.py <work dir> -> base.png, normal.png, orm.png there.
The gun's own `finish.py` holds a function per material. Colours are linear until the end. Heights
are in mm and join the rounding of the edges in the normal map."""
import sys

import finish
import numpy as np
from noise import fbm, value
from PIL import Image
from skin import Skin


def fill(img, ok, rounds=6):
    """Bleed values past the islands, first by neighbours, then from coarser copies."""
    img, ok = img.copy(), ok.copy()
    k = img.shape[2]
    for _ in range(rounds):
        acc = np.zeros_like(img)
        cnt = np.zeros(ok.shape, np.float32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (-1, -1), (1, -1), (-1, 1)):
            m = np.roll(ok, (dy, dx), (0, 1))
            acc += np.roll(img, (dy, dx), (0, 1)) * m[..., None]
            cnt += m
        new = ~ok & (cnt > 0)
        img[new] = acc[new] / cnt[new][:, None]
        ok |= new
    if ok.all():
        return img
    n = ok.shape[0] // 2
    w = ok.reshape(n, 2, n, 2).sum((1, 3))
    small = (img * ok[..., None]).reshape(n, 2, n, 2, k).sum((1, 3)) / np.maximum(w, 1)[..., None]
    if n > 4:
        small = fill(small, w > 0, 1)
    up = small.repeat(2, 0).repeat(2, 1)
    img[~ok] = up[~ok]
    return img


def slopes(h, pos, nrm, bev, ok, part):
    """x and y over z of the tangent normal, in the axes the renderer builds from the uv: heights plus
    the rounded normal `bev` that stands in for the surface's own `nrm`."""
    step, good = [], ok.copy()
    for axis in (1, 0):
        f, b = np.roll(ok, -1, axis), np.roll(ok, 1, axis)
        dp = np.roll(pos, -1, axis) - np.roll(pos, 1, axis)
        size = np.linalg.norm(dp, axis=2)
        same = ok & f & b & (np.roll(part, -1, axis) == np.roll(part, 1, axis))
        texel = np.median(size[same])
        good &= same & (size > 1e-6) & (size < 6 * texel)
        step.append(dp * 0.5)
    out = np.zeros(h.shape + (2,), np.float32)
    n = nrm[good]
    n = n / np.maximum(np.linalg.norm(n, axis=1), 1e-6)[:, None]
    pu, pv = (s[good] - n * (s[good] * n).sum(1)[:, None] for s in step)
    # Ways in which u and v grow fastest, scaled as the shader does so the longer one has length 1.
    gu, gv = np.cross(pv, n), np.cross(n, pu)
    m = np.maximum(np.maximum(np.linalg.norm(gu, axis=1), np.linalg.norm(gv, axis=1)), 1e-9)
    t = bev[good]
    t = t / np.maximum(np.linalg.norm(t, axis=1), 1e-6)[:, None]
    up = np.maximum((t * n).sum(1), 0.25)
    det = np.abs((np.cross(pu, pv) * n).sum(1))
    scale = m / np.maximum(det, 1e-9)
    for i, (axis, along) in enumerate(((1, pu), (0, pv))):
        dh = (np.roll(h, -1, axis) - np.roll(h, 1, axis))[good] * 0.5
        out[..., i][good] = np.clip(scale * ((t * along).sum(1) / up - dh), -3, 3)
    return out, good


def srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)


def wire(size, base, rough, metal, ao):
    """Strip shared by all coils: across it runs round the wire, along it down the wire."""
    y0 = int(size * 0.9855)
    h = size - y0
    v, u = np.mgrid[0:h, 0:size].astype(np.float32)
    q = np.column_stack([(u * 60 / size).ravel(), (v / h * 3).ravel(), np.zeros(h * size, np.float32)])
    t = fbm(q, 4, 120).reshape(h, size)
    line = value(q * [0.25, 9, 1], 121).reshape(h, size)
    base[y0:] = np.array([0.34, 0.33, 0.32]) * (0.75 + 0.4 * t + 0.15 * line)[..., None]
    rough[y0:] = 0.24 + 0.16 * t
    metal[y0:] = 1
    ao[y0:] = 0.9


def main():
    work = sys.argv[1]
    m = np.load(f"{work}/maps.npz", allow_pickle=False)
    names, slots = [str(x) for x in m["names"]], [str(x) for x in m["slots"]]
    ident = m["id"]
    ok = ident[..., 2] > 0
    size = ok.shape[0]
    Skin.PART = {n: i + 1 for i, n in enumerate(names)}
    pos, nrm, bev, vis = m["pos"], m["nrm"], m["bev"], m["vis"]
    base = np.zeros((size, size, 3), np.float32)
    rough, metal, ao, h = (np.zeros((size, size), np.float32) for _ in range(4))
    for i, name in enumerate(slots):
        sel = ok & (ident[..., 1] == i + 1)
        if not sel.any() or name == "spring":
            continue
        s = Skin(pos[sel], nrm[sel], vis[sel], ident[..., 0][sel], 100 + 7 * i)
        finish.FINISH[name](s)
        base[sel], rough[sel], metal[sel], h[sel] = s.col, s.rough, s.metal, s.h
        ao[sel] = np.clip(s.ao * s.shade, 0, 1) ** 1.1
        print(name, int(sel.sum()), "texels", flush=True)
    slope, good = slopes(h, pos, nrm, bev, ok, ident[..., 0])
    slope = fill(slope, good)
    n = np.dstack([slope[..., 0], slope[..., 1], np.ones_like(h)])
    n /= np.linalg.norm(n, axis=2)[..., None]
    base = fill(base, ok)
    orm = fill(np.dstack([ao, np.clip(rough, 0.07, 1), np.clip(metal, 0, 1)]), ok)
    if "spring" in slots:
        wire(size, base, orm[..., 1], orm[..., 2], orm[..., 0])
        n[int(size * 0.9855):] = [0, 0, 1]
    put = lambda a, f: Image.fromarray((np.clip(a, 0, 1)[::-1] * 255 + 0.5).astype(np.uint8)).save(f"{work}/{f}.png", compress_level=1)
    put(srgb(base), "base")
    put(n * 0.5 + 0.5, "normal")
    put(orm, "orm")


if __name__ == "__main__":
    main()
