"""Our picture against the path-traced one: against.py out.png view...

Reads /tmp/room/r_<view>.exr (assets/room/scene.py --exr) and /tmp/pic/o/<view>.png (shot.mjs, "debug=linear").
Prints how many stops ours is off, over the picture and by brightness, and draws both with one film and the difference.
"""
import sys
import numpy as np, OpenEXR
from PIL import Image

EV = 9.9                                      # what the renderer was asked for
BLENDER = dict(bench=1.9, windows=.2, floor=.4, brick=.6)      # scene.cameras(); the rest use .85
A = np.array([[.6274, .3293, .0433], [.0691, .9195, .0113], [.0164, .0880, .8956]]); I = np.array([[.856627153, .0951212405, .0482516], [.137318973, .76124199, .101439], [.1118982, .0767994, .8113024]])
O = np.array([[1.12710058, -.11060664, -.01649394], [-.14132976, 1.1578237, -.01649394], [-.14132976, -.11060664, 1.25193641]]); R = np.array([[1.6605, -.5876, -.0728], [-.1246, 1.1329, -.0083], [-.0182, -.1006, 1.1187]])
Y = np.array([.2126, .7152, .0722])


def daylight(t): x = -4.607e9 / t**3 + 2.9678e6 / t**2 + 99.11 / t + .244063; y = -3 * x * x + 2.87 * x - .275; return np.array([x / y, 1, (1 - x - y) / y])


def balance(t):      # as whiteBalance() in gl.ts, and as Blender's view settings do it
    X = np.array([[3.2406, -1.5372, -.4986], [-.9689, 1.8758, .0415], [.0557, -.204, 1.057]]); B = np.array([[.8951, .2664, -.1614], [-.7502, 1.7135, .0367], [.0389, -.0685, 1.0296]])
    return X @ np.linalg.inv(B) @ np.diag((B @ daylight(6504)) / (B @ daylight(t))) @ B @ np.linalg.inv(X)


W = balance(5400)


def film(c):
    c = np.maximum(c @ W.T, 0); v = np.clip(np.log2(np.maximum(c @ A.T @ I.T, 1e-10)), -12.47393, 4.026069); v = (v + 12.47393) / 16.5; v = np.clip((v - .4) * 1.2 + .4, 0, 1); a = v * v; b = a * a
    v = 15.5 * b * a - 40.14 * b * v + 31.96 * b - 6.868 * a * v + .4298 * a + .1191 * v - .00232; v = np.clip(np.maximum(v @ O.T, 0) ** 2.2 @ R.T, 0, 1); return (np.where(v < .0031308, 12.92 * v, 1.055 * np.maximum(v, 1e-9) ** (1 / 2.4) - .055) * 255).astype(np.uint8)


def exr(p): f = OpenEXR.File(p).channels(); return (f['RGB'].pixels if 'RGB' in f else f['RGBA'].pixels[..., :3]).astype(np.float32)


def half(a): h, w = a.shape[:2]; return a[:h // 2 * 2, :w // 2 * 2].reshape(h // 2, 2, w // 2, 2, 3).mean((1, 3))


rows = []
for v in sys.argv[2:]:
    ref = half(exr(f'/tmp/room/r_{v}.exr')); our = np.asarray(Image.open(f'/tmp/pic/o/{v}.png').convert('RGB')).astype(np.float32) / 255; our = half(2 ** (our * 16 - 10) - 2 ** -10) * 1.2 * 2 ** EV / 1000
    a, b = np.maximum(ref @ Y, 1e-4), np.maximum(our @ Y, 1e-4); d = np.log2(b / a); ok = (a > .004) & (b > 1e-3) & (np.abs(ref - [.055, .052, .048]).max(-1) > 1e-3)
    q = np.percentile(a[ok], [0, 25, 50, 75, 92, 100]); parts = [d[ok & (a >= lo) & (a <= hi)] for lo, hi in zip(q, q[1:])]
    c = [(our[ok & (a >= lo) & (a <= hi)].mean(0) / ref[ok & (a >= lo) & (a <= hi)].mean(0)) for lo, hi in zip(q, q[1:])]
    print(f'{v:9} median {np.median(d[ok]):+.2f}  |err| {np.abs(d[ok]).mean():.2f} stops   dark to light:', ' '.join(f'{np.median(p):+.2f}' for p in parts)); print('          r/g', ' '.join(f'{x[0] / x[1]:.2f}' for x in c), '  b/g', ' '.join(f'{x[2] / x[1]:.2f}' for x in c))
    k = 2 ** BLENDER.get(v, .85); m = np.clip(d / 2, -1, 1)[..., None]; heat = np.where(m > 0, [255, 90, 40], [50, 110, 255]) * np.abs(m) * ok[..., None]; rows.append(np.concatenate([film(ref * k), film(our * k), heat.astype(np.uint8)], 1))
w = max(r.shape[1] for r in rows); Image.fromarray(np.concatenate([np.pad(r, ((0, 4), (0, w - r.shape[1]), (0, 0))) for r in rows])).save(sys.argv[1])
