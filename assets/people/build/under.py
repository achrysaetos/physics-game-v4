"""The T-shirt that shows in an open collar: a crew neckband and the cloth just below it, lying on the skin."""
import pickle
import numpy as np
from scipy.spatial import cKDTree
import atlas as A
import fit
import flesh as Fl
import tailor as T
import weights as Wt

SIZE = 1024
SPAN = .40            # metres across the atlas
SHOWN = .038          # half width of the chest an open collar can show, for a 1.80 m man
BAND = .10            # share of the atlas's height that holds the neckband


def neckline(form, front=.024, back=.002, n=360):
    """Where a tilted plane cuts the neck: a closed loop starting at the front, going to the wearer's left."""
    k, y = form.k, form.J["neck"][1]
    v, t = form.v, fit.TRIS[(form.W["neck"] + form.W["torso"] + form.W["head"])[fit.TRIS].min(1) > .55]
    mid = v[(abs(v[:, 0]) < .012 * k) & (form.W["head"] < .2)]
    at = lambda h, sg: (sg * mid[abs(mid[:, 1] - h) < .012 * k][:, 2]).max() * sg
    zf, zb = at(y - front * k, 1), at(y - back * k, -1)
    height = v[:, 1] - (y - back * k + (v[:, 2] - zb) / (zf - zb) * (back - front) * k + .020 * k * (v[:, 0] / (.08 * k)) ** 2)
    pts = []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        p, q = t[:, a], t[:, b]
        m = height[p] * height[q] < 0
        f = (height[p[m]] / (height[p[m]] - height[q[m]]))[:, None]
        pts.append(v[p[m]] + (v[q[m]] - v[p[m]]) * f)
    P = np.vstack(pts)
    P = P[(abs(P[:, 0]) < .11 * k)]
    c = P.mean(0)
    P = P[np.argsort(np.arctan2(P[:, 0] - c[0], P[:, 2] - c[2]) % (2 * np.pi))]
    P = T.resample(P, 4 * n, closed=True)
    F = np.fft.rfft(P - c, axis=0)
    F[9:] = 0
    return T.resample(np.fft.irfft(F, 4 * n, axis=0) + c, n, closed=True), height


def raise_off(P, x, clear=.0022):
    """How far each point must move out to stay clear of the finished skin."""
    sk = pickle.load(open(f"{P.dir}/flesh.pkl", "rb"))
    i = cKDTree(sk["hi"]).query(x)[1]
    d, n = x - sk["hi"][i], sk["hi_n"][i]
    off = (d * n).sum(1)
    beside = np.linalg.norm(d - off[:, None] * n, axis=1)       # past the edge of the skin there is nothing to clear
    return np.where(beside < .003, np.maximum(clear - off, 0), 0)


def build(P, colour=(.3, .3, .29), rib=.019, thick=.0021):
    form = P.form
    line, height = neckline(form)
    # cloth below the band: the skin of the upper chest and shoulders, smoothed until it bridges the hollows
    v, q = form.v, Fl.Q
    torso = form.W["neck"] + form.W["torso"] + form.W["clav_l"] + form.W["clav_r"]
    c = v[q].mean(1)
    k = form.k
    out = Fl.normals(v, fit.TRIS)[q].mean(1)
    keep = (torso[q].min(1) > .6) & (height[q].min(1) < .004) & (c[:, 1] > form.J["neck"][1] - .22 * k) & (abs(c[:, 0]) < SHOWN * k) & (out[:, 2] > .15)
    used, qi = np.unique(q[keep], return_inverse=True)
    S1, q1 = Fl.catmull(qi.reshape(-1, 4), len(used))
    base = S1 @ v[used]
    t = Fl.tri(q1)
    n = Fl.normals(base, t)
    x = base + n * .003
    e = np.unique(np.sort(np.vstack([q1[:, [0, 1]], q1[:, [1, 2]], q1[:, [2, 3]], q1[:, [3, 0]]]), 1), axis=0)
    deg = np.bincount(e.ravel(), minlength=len(x))[:, None]
    for _ in range(30):
        s = np.zeros_like(x)
        np.add.at(s, e[:, 0], x[e[:, 1]])
        np.add.at(s, e[:, 1], x[e[:, 0]])
        x = .5 * x + .5 * s / deg
        x += n * np.maximum(.0028 - ((x - base) * n).sum(1), 0)[:, None]
    hi = S1 @ height[used]
    over = hi > -.002          # tuck the raw edge under the band
    x[over] -= n[over] * .0016
    x += n * (raise_off(P, x) - .0075 * T.smooth(abs(x[:, 0]), .020 * k, (SHOWN - .004) * k))[:, None]
    W = [S1 @ P.Wb[used]]
    V, N, T_ = [x], [Fl.normals(x, t)], [t]
    U = [np.stack([.5 + x[:, 0] / SPAN, np.clip((form.J["neck"][1] + .02 - x[:, 1]) / SPAN, 0, 1) * (1 - BAND)], 1)]
    # neckband: a flat ribbed tube standing on the line
    # only the arc inside the open collar: the shirt covers the rest and would be pierced by it
    m = np.flatnonzero((abs(line[:, 0]) < SHOWN * k) & (line[:, 2] > line[:, 2].mean()))
    L = line[np.r_[m[m > len(line) // 2], m[m <= len(line) // 2]]]
    o = A.unit((L - line.mean(0)) * [1, 0, 1])
    up = A.unit(np.array([0, 1.0, 0]) - o * .42)
    out = A.unit(np.cross(np.gradient(L, axis=0), up))
    out *= np.sign((out * o).sum(1, keepdims=True))
    h = rib * k
    prof = [(-.36, .15, (-.2, 1)), (-.12, .5, (-.3, 1)), (0, 1.25, (-.3, 1)), (.18, 1.5, (0, 1)), (.75, 1.45, (.05, 1)), (.95, 1.1, (.6, .8)), (1.0, .55, (1, 0)), (.93, .1, (.6, -.8)), (.4, 0, (0, -1))]
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(L, axis=0), axis=1))]
    G = np.array([L + up * a * h + out * (b * thick + .0008) for a, b, _ in prof])
    M = np.array([A.unit(up * a + out * b) for _, _, (a, b) in prof])
    R, C = G.shape[:2]
    i = np.arange(R * C).reshape(R, C)
    f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
    tb = Fl.tri(f)
    g, m = G.reshape(-1, 3), M.reshape(-1, 3)
    if np.einsum("ij,ij->i", np.cross(g[tb[:, 1]] - g[tb[:, 0]], g[tb[:, 2]] - g[tb[:, 0]]), m[tb[:, 0]]).mean() < 0:
        tb = tb[:, ::-1]
    U.append(np.stack([np.tile(run / run[-1], R), np.repeat(1 - BAND + BAND * (.04 + .92 * np.arange(R) / (R - 1)), C)], 1))
    lift = raise_off(P, g, .0006).reshape(R, C).max(0)
    G += out * T.smooth(lift, 0, .001)[None, :, None] * lift[None, :, None]
    G -= out * (.006 * T.smooth(abs(L[:, 0]), .026 * k, SHOWN * k))[None, :, None]
    g = G.reshape(-1, 3)
    idx, w = Fl.locate(g, v, fit.TRIS)
    W.append((P.Wb[fit.TRIS[idx]] * w[..., None]).sum(1))
    V.append(g), N.append(m), T_.append(tb + len(x))
    im = P.images("under", paint(colour, run[-1]), (90, 88, 80))
    return dict(name="under", material="cloth_tee", v=np.vstack(V), n=np.vstack(N), uv=np.vstack(U), t=np.vstack(T_), W=np.vstack(W), images=im, extras=dict(sheen=.25))


def paint(colour, length, dirt=.35):
    yy, xx = np.meshgrid((np.arange(SIZE) + .5) / SIZE, (np.arange(SIZE) + .5) / SIZE, indexing="ij")
    band = yy > 1 - BAND
    q = np.stack([xx * SPAN, yy * SPAN, 0 * xx], -1).astype(np.float32)
    knit = A.noise(q * [1, .35, 1], 1500, 3, 2)
    f = 1 / .05
    n = A.noise(q + .02 * np.stack([A.noise(q, f, 5 + j, 2) for j in range(3)], -1), f, 9, 2)
    h = 7e-4 * np.exp(-np.sqrt(n * n + .004) / .2) + 2e-5 * knit
    phase = xx * length / .0024 * 2 * np.pi
    h = np.where(band, 2.8e-4 * np.sin(phase), h)
    d = SPAN / SIZE
    dx = np.where(band, length / SIZE, d)
    gx, gy = np.gradient(h, axis=1) / dx, np.gradient(h, axis=0) / d
    col = np.asarray(colour) * (1 + .10 * knit + .05 * A.noise(q, 30, 11, 3))[..., None]
    col *= np.where(band, .90 + .10 * np.sin(phase), 1)[..., None]
    col *= np.exp(-dirt * np.clip(A.noise(q, 14, 13, 3), 0, 1)[..., None] * [.4, .55, .8])
    ao = np.where(band, .82 + .18 * np.sin(phase), 1 - .35 * T.smooth(yy, 1 - BAND - .02, 1 - BAND))
    return dict(color=A.srgb(col), normal=A.encode_normal(np.stack([-gx, gy, np.ones_like(gx)], -1)), orm=np.stack([ao, np.full_like(ao, .92), 0 * ao], -1))
