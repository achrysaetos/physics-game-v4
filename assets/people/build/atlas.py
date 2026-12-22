"""Texture-space work shared by skin, cloth and leather: rasterising, noise, normal maps, saving."""
import ctypes, os
import numpy as np
from PIL import Image
import drape as D

F32 = D.F32
_f, _i, _u8 = ctypes.c_float, ctypes.c_int, ctypes.c_uint8


def lib():
    return D.lib("raster")


def raster(uv, attrs, size):
    """uv (T, 3, 2) in 0..1 with v down, attrs (T, 3, K). Returns (H, W, K) and a bool mask."""
    w, h = (size, size) if np.isscalar(size) else size
    k = attrs.shape[-1]
    out, mask = np.zeros((h, w, k), np.float32), np.zeros((h, w), np.uint8)
    p, a = F32(uv * [w, h]), F32(attrs)
    lib().raster(len(p), D.ptr(p), D.ptr(a), k, w, h, D.ptr(out), D.ptr(mask, _u8))
    return out, mask.astype(bool)


def grow(img, mask, steps=16):
    a = F32(img if img.ndim == 3 else img[..., None]).copy()
    m = mask.astype(np.uint8).copy()
    h, w, k = a.shape
    lib().dilate(w, h, k, D.ptr(a), D.ptr(m, _u8), steps)
    return a if img.ndim == 3 else a[..., 0]


def noise(p, freq, seed=1, octaves=1, gain=0.5):
    q = F32(np.asarray(p).reshape(-1, 3))
    tot, amp = np.zeros(len(q), np.float32), 1.0
    o = np.empty(len(q), np.float32)
    for k in range(octaves):
        lib().noise3(ctypes.c_long(len(q)), D.ptr(q), _f(freq * 2**k), ctypes.c_uint32(seed + 17 * k), D.ptr(o))
        tot += amp * o
        amp *= gain
    return tot.reshape(np.shape(p)[:-1])


def cells(p, freq, seed=1, jitter=1.0):
    q = F32(np.asarray(p).reshape(-1, 3))
    o = np.empty((len(q), 3), np.float32)
    lib().cells3(ctypes.c_long(len(q)), D.ptr(q), _f(freq), ctypes.c_uint32(seed), _f(jitter), D.ptr(o))
    return o.reshape(np.shape(p)[:-1] + (3,))


def unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-9)


def tangents(P, N, uv, tri):
    """Per-vertex glTF tangents (x, y, z, w) for vertices already split at UV seams."""
    T, Bt = np.zeros_like(P), np.zeros_like(P)
    a, b, c = tri.T
    e1, e2 = P[b] - P[a], P[c] - P[a]
    d1, d2 = uv[b] - uv[a], uv[c] - uv[a]
    r = d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]
    r = np.where(abs(r) < 1e-14, 1e-14, r)[:, None]
    # v points down in the image, glTF bitangents point up it
    t = (e1 * d2[:, 1:] - e2 * d1[:, 1:]) / r
    s = -(e2 * d1[:, :1] - e1 * d2[:, :1]) / r
    ar = np.linalg.norm(np.cross(e1, e2), axis=1, keepdims=True)
    t, s = unit(t) * ar, unit(s) * ar
    for k in range(3):
        np.add.at(T, tri[:, k], t)
        np.add.at(Bt, tri[:, k], s)
    T = unit(T - N * (T * N).sum(1, keepdims=True))
    w = np.where((np.cross(N, T) * Bt).sum(1) < 0, -1.0, 1.0)
    return np.c_[T, w]


def slopes(height, mm_per_px):
    """dh/dx (right), dh/dy (down) of a height map in metres."""
    m = mm_per_px * 1e-3
    gx = np.zeros_like(height)
    gy = np.zeros_like(height)
    gx[:, 1:-1] = (height[:, 2:] - height[:, :-2]) / (2 * m)
    gy[1:-1] = (height[2:] - height[:-2]) / (2 * m)
    return gx, gy


def encode_normal(n):
    return np.clip(unit(n) * 0.5 + 0.5, 0, 1)


def srgb(x):
    x = np.clip(x, 0, 1)
    return np.where(x <= 0.0031308, 12.92 * x, 1.055 * np.maximum(x, 1e-9) ** (1 / 2.4) - 0.055)


def linear(x):
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)


def load(path, lin=False, size=None):
    im = Image.open(path)
    im = im.convert("RGBA" if im.mode == "RGBA" else "RGB")
    if size:
        im = im.resize((size, size), Image.LANCZOS)
    a = np.asarray(im, np.float32) / 255
    return linear(a) if lin else a


def save(path, a, quality=90):
    a = (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)
    im = Image.fromarray(a if a.ndim == 3 else a, "RGB" if a.ndim == 3 and a.shape[2] == 3 else "RGBA" if a.ndim == 3 else "L")
    im.save(path, **(dict(quality=quality, subsampling=0) if path.endswith("jpg") else {}))


def sample(img, x, y, wrap=True):
    """Bicubic (Catmull-Rom) lookup at pixel coordinates."""
    h, w = img.shape[:2]
    x, y = x - 0.5, y - 0.5
    X, Y = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = (x - X).astype(np.float32), (y - Y).astype(np.float32)
    def wt(f):
        return (-.5 * f + f * f - .5 * f**3, 1 - 2.5 * f * f + 1.5 * f**3, .5 * f + 2 * f * f - 1.5 * f**3, -.5 * f * f + .5 * f**3)
    wx, wy = wt(fx), wt(fy)
    ix = (lambda q: q % w) if wrap else (lambda q: np.clip(q, 0, w - 1))
    iy = (lambda q: q % h) if wrap else (lambda q: np.clip(q, 0, h - 1))
    out = 0
    for j in range(4):
        row = 0
        for i in range(4):
            s = img[iy(Y + j - 1), ix(X + i - 1)]
            k = wx[i][..., None] if img.ndim == 3 else wx[i]
            row = row + s * k
        out = out + row * (wy[j][..., None] if img.ndim == 3 else wy[j])
    return out
