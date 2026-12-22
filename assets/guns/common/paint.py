"""Turns the baked maps into textures: paint.py <work dir> -> base.png, normal.png, orm.png there.
The gun's own `finish.py` holds a function per material. Colours are linear until the end. Heights
are in mm and join the rounding of the edges in the normal map."""
import multiprocessing
import sys
import warnings

import finish
import numpy as np
from noise import fbm, value
from PIL import Image
from scipy.ndimage import distance_transform_edt
from skin import Skin

RUN = 400_000


def bleed(ok):
    """Index of the nearest painted texel for every texel, to carry colours past the islands."""
    return tuple(distance_transform_edt(~ok, return_distances=False, return_indices=True))


def grains(pos, ok, part):
    """Size of every texel in mm, the longer way."""
    out = np.zeros(ok.shape, np.float32)
    for axis in (0, 1):
        for way in (-1, 1):
            same = ok & np.roll(ok, way, axis) & (np.roll(part, way, axis) == part)
            out[same] = np.maximum(out[same], np.linalg.norm(np.roll(pos, way, axis) - pos, axis=2)[same])
    lone = ok & (out == 0)
    out[lone] = np.median(out[ok])
    return out


def around(a):
    """The eight neighbours of every texel."""
    return np.stack([np.roll(a, (i, j), (0, 1)) for i in (-1, 0, 1) for j in (-1, 0, 1) if i or j])


def calm(bev, ok):
    """Rounded normals without the lone texels where the bake met a hair-thin triangle: each such texel takes what
    most of its neighbours say."""
    beside = around(bev)
    beside[~around(ok)] = np.nan
    with np.errstate(all="ignore"), warnings.catch_warnings():
        warnings.simplefilter("ignore")
        middle = np.nanmedian(beside, axis=0)
    # Whole neighbourhoods that agree with each other but not with the texel. A rounded edge is never that.
    agree = (np.linalg.norm(beside - middle, axis=3) < 0.15).sum(0)
    lone = ok & (agree >= 5) & (np.linalg.norm(bev - middle, axis=2) > 0.25)
    out = bev.copy()
    out[lone] = middle[lone]
    print(int(lone.sum()), "lone texels calmed", flush=True)
    return out


def whole(vis, ok):
    """Convexity and closeness without the false ones along the borders of islands, where the bake looks past the
    surface it stands on. A real edge shows in the texels beside the border too."""
    border = ok & ~around(ok).all(0)
    inner = around(ok & ~border)
    out = vis.copy()
    for k in (1, 2):
        out[..., k][border & inner.any(0) & (~inner | (around(vis[..., k]) > 0.97)).all(0)] = 1
    return out


def slopes(h, pos, nrm, bev, ok, part):
    """x and y over z of the tangent normal, in the axes the renderer builds from the uv: heights plus
    the rounded normal `bev` that stands in for the surface's own `nrm`."""
    step, rise, good = [], [], ok.copy()
    for axis in (1, 0):
        # To the neighbour on either side, or to one of them at the border of an island.
        dp, dh, count = np.zeros_like(pos), np.zeros_like(h), np.zeros(h.shape, np.int8)
        for way in (-1, 1):
            d = np.roll(pos, way, axis) - pos
            size = np.linalg.norm(d, axis=2)
            same = ok & np.roll(ok, way, axis) & (np.roll(part, way, axis) == part)
            near = same & (size > 1e-6) & (size < 3 * np.median(size[same]))
            dp[near] -= way * d[near]
            dh[near] -= way * (np.roll(h, way, axis) - h)[near]
            count += near
        good &= count > 0
        count = np.maximum(count, 1)
        step.append(dp / count[..., None])
        rise.append(dh / count)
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
    for i, along in enumerate((pu, pv)):
        out[..., i][good] = np.clip(scale * ((t * along).sum(1) / up - rise[i][good]), -3, 3)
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
    pos, nrm, bev, vis = m["pos"], m["nrm"], m["bev"], whole(m["vis"], ok)
    grain = grains(pos, ok, ident[..., 0])
    base = np.zeros((size, size, 3), np.float32)
    rough, metal, ao, h = (np.zeros((size, size), np.float32) for _ in range(4))
    # One job a material, cut into runs of texels so that a big one spreads over the cores.
    global job

    def job(todo):
        i, at = todo
        s = Skin(*(a.reshape(-1, 3)[at] for a in (pos, nrm, vis)), ident[..., 0].ravel()[at], 100 + 7 * i, grain.ravel()[at])
        finish.FINISH[slots[i]](s)
        return at, s.col, s.rough, s.metal, s.h, np.clip(s.ao * s.shade, 0, 1) ** 1.1

    todo = []
    for i, name in enumerate(slots):
        at = np.flatnonzero(ok & (ident[..., 1] == i + 1))
        if len(at) and name != "spring":
            print(name, len(at), "texels", flush=True)
            todo += [(i, a) for a in np.array_split(at, -(-len(at) // RUN))]
    with multiprocessing.get_context("fork").Pool(4) as pool:
        for at, *made in pool.imap_unordered(job, todo):
            base.reshape(-1, 3)[at] = made[0]
            for a, b in zip((rough, metal, h, ao), made[1:]):
                a.ravel()[at] = b
    slope, good = slopes(h, pos, nrm, calm(bev, ok), ok, ident[..., 0])
    slope = slope[bleed(good)]
    n = np.dstack([slope[..., 0], slope[..., 1], np.ones_like(h)])
    n /= np.linalg.norm(n, axis=2)[..., None]
    near = bleed(ok)
    base = base[near]
    orm = np.dstack([ao, np.clip(rough, 0.07, 1), np.clip(metal, 0, 1)])[near]
    if "spring" in slots:
        wire(size, base, orm[..., 1], orm[..., 2], orm[..., 0])
        n[int(size * 0.9855):] = [0, 0, 1]
    put = lambda a, f: Image.fromarray((np.clip(a, 0, 1)[::-1] * 255 + 0.5).astype(np.uint8)).save(f"{work}/{f}.png", compress_level=1)
    put(srgb(base), "base")
    put(n * 0.5 + 0.5, "normal")
    put(orm, "orm")


if __name__ == "__main__":
    main()
