"""Eyeballs, corneas, wet lid lines and lashes, and lids that touch the ball."""
import numpy as np
import body as B
import fit
import flesh as Fl
import atlas as A

IRIS = 0.0060
LOWER = 0.0019        # the ball sits this far below MakeHuman's, so the upper lid crops the iris and the lower just meets it


def lid_rings():
    """Ordered lid margin (body vertex ids) for each eye, starting at the outer corner and running over the top."""
    if "lids" in B._cache:
        return B._cache["lids"]
    lab = Fl.islands(np.arange(len(Fl.Q)))
    mid = Fl.VT[Fl.QUV].mean(1)
    at = lambda p: lab == lab[np.argmin(np.linalg.norm(mid - p, axis=1))]
    head, out = at((.80, .50)), {}
    for s, p in (("l", (.12, .41)), ("r", (.045, .41))):
        m = np.intersect1d(Fl.Q[head], Fl.Q[at(p)])
        v = B.base()[0][m]
        c = v.mean(0)
        a = np.arctan2(v[:, 1] - c[1], (v[:, 0] - c[0]) * (1 if s == "l" else -1))
        m = m[np.argsort(a)]
        out[s] = np.roll(m, -np.argmax(abs(B.base()[0][m][:, 0])))
    B._cache["lids"] = out
    return out


def fit_ball(v, s, centre):
    """Eyeball centre and radius that the lid margin lies on."""
    p = v[lid_rings()[s]]
    c = centre + np.array([0, -LOWER, 0])
    best = None
    for z in np.linspace(-.004, .006, 41):
        q = c + [0, 0, z]
        d = np.linalg.norm(p - q, axis=1)
        r = d.mean()
        e = d.std() + 0.05 * abs(r - .0138)
        if best is None or e < best[0]:
            best = (e, q, r - .0003)
    return best[1], best[2]


def seat_lids(v, balls):
    """Moves lid skin onto the balls, fading out over the lids. Returns the changed body vertices."""
    v = v.copy()
    for s, (c, r) in balls.items():
        m = lid_rings()[s]
        d = v[m] - c
        l = np.linalg.norm(d, axis=1, keepdims=True)
        fix = d / l * (r + .0003 - l)
        near = np.flatnonzero(np.linalg.norm(v[:B.N_BODY] - c, axis=1) < .035)
        k = np.exp(-(np.linalg.norm(v[near][:, None] - v[m][None], axis=2) / .0045) ** 2)
        w = np.minimum(k.max(1), 1)
        move = (k[..., None] * fix[None]).sum(1) / np.maximum(k.sum(1), 1e-9)[:, None] * w[:, None]
        v[near] += move
    return v


def bulge(theta, r):
    """Distance of the cornea's surface from the ball's centre at angle theta off the gaze axis."""
    tl = np.arcsin(IRIS / r)
    f = np.clip(1 - (theta / (tl * 1.12)) ** 2, 0, 1)
    return r + 0.00005 + 0.00135 * f ** 0.8


def clear_lids(v, rest, balls):
    """Pushes shut lids off the ball and the cornea."""
    v = v.copy()
    for s, (c, r) in balls.items():
        d = v - c
        l = np.linalg.norm(d, axis=1)
        th = np.arccos(np.clip(d[:, 2] / np.maximum(l, 1e-9), -1, 1))
        want = bulge(th, r) + .0004
        m = (np.linalg.norm(rest - c, axis=1) < .024) & (d[:, 2] > 0.002) & (l < want) & (l > .6 * r)
        v[m] = c + d[m] / l[m, None] * want[m, None]
    return v


def grid_tris(R, C, off=0):
    i = np.arange(R * C).reshape(R, C) + off
    a, b, c, d = i[:-1, :-1].ravel(), i[1:, :-1].ravel(), i[1:, 1:].ravel(), i[:-1, 1:].ravel()
    return np.vstack([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])


def ball(c, r, seg=36):
    """Sclera to limbus, then an iris set behind the cornea. UV is the front view, iris radius 0.25 of the tile."""
    tl = np.arcsin(IRIS / r)
    th = np.r_[np.radians(100), np.radians(75), np.linspace(np.radians(58), tl * 1.18, 6), tl * 1.05]
    rings = [np.stack([r * np.sin(t), r * np.cos(t)]) for t in th]
    zl = r * np.cos(tl)
    # limbus rolls in, iris is a shallow cone rising to the pupil's rim, pupil is a pit
    for rad, z in ((IRIS * .985, zl - .0002), (IRIS * .95, zl - .0008), (IRIS * .72, zl - .0007), (IRIS * .5, zl - .00055), (IRIS * .36, zl - .0004), (IRIS * .30, zl - .0007), (0.0, zl - .0012)):
        rings.append(np.array([rad, z]))
    R = np.array(rings)
    a = np.linspace(0, 2 * np.pi, seg + 1)
    P = np.stack([R[:, :1] * np.cos(a), R[:, :1] * np.sin(a), np.repeat(R[:, 1:], seg + 1, 1)], -1)
    flat = np.where(R[:, 1] > 0, R[:, 0], r + (0 - R[:, 1]))
    uv = np.stack([.5 + .25 * np.minimum(flat / IRIS, 1.98)[:, None] * np.cos(a), .5 - .25 * np.minimum(flat / IRIS, 1.98)[:, None] * np.sin(a)], -1)
    # outer sclera is compressed into the tile's margin
    t = grid_tris(len(R), seg + 1)
    v = P.reshape(-1, 3) + c
    return v, t, uv.reshape(-1, 2)


def cornea(c, r, seg=28, rows=8):
    tl = np.arcsin(IRIS / r) * 1.16
    th = np.linspace(tl, 0, rows)
    a = np.linspace(0, 2 * np.pi, seg + 1)
    d = bulge(th, r)
    P = np.stack([(d * np.sin(th))[:, None] * np.cos(a), (d * np.sin(th))[:, None] * np.sin(a), np.repeat((d * np.cos(th))[:, None], seg + 1, 1)], -1)
    uv = np.stack([.5 + .5 * (th / tl)[:, None] * np.cos(a), .5 - .5 * (th / tl)[:, None] * np.sin(a)], -1)
    return P.reshape(-1, 3) + c, grid_tris(rows, seg + 1), uv.reshape(-1, 2)


def wet_line(margin, c, r, width=.0007):
    """Tear film where the lower lid meets the ball: a small concave fillet along the given margin points (N, 3)."""
    d = A.unit(margin - c)
    up = np.array([0, 1.0, 0]) - d * d[:, 1:2]
    up = A.unit(up)
    a = c + d * (r + .00065)
    b = c + A.unit(d + up * (width * .45 / r)) * (r + .00018)
    e = c + A.unit(d + up * (width * 1.3 / r)) * (r + .00005)
    P = np.stack([a, b, e])
    n = len(margin)
    uv = np.stack([np.tile(np.linspace(0, 1, n), (3, 1)), np.repeat(np.linspace(0, 1, 3)[:, None], n, 1)], -1)
    t = grid_tris(3, n)
    return P.reshape(-1, 3), t, uv.reshape(-1, 2)
