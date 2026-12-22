"""Boot and belt sheets, and the leather, rubber and lace paint."""
import numpy as np
import atlas as A
import boots as Bt
import clothpaint as C
import drape as D
import sheets as S
from atlas import unit
from tailor import smooth


def closed_normals(P, flip):
    """Normals of a grid whose first and last columns coincide."""
    R, Q = P.shape[:2]
    i = np.arange(R * (Q - 1)).reshape(R, Q - 1)
    ids = np.concatenate([i, i[:, :1]], 1)
    q = D.quads(ids, flip)
    n = D.vertex_normals(P[:, :-1].reshape(-1, 3), np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]))
    return n[ids]


def sheet(name, kind, P, flat, rows, cols, piece, flip=None, N=None):
    if N is None:
        N = closed_normals(P, False)
        c = P.mean((0, 1))
        if ((P - c) * N).sum() < 0:
            N = -N
    a = np.cross(P[1:, :-1] - P[:-1, :-1], P[:-1, 1:] - P[:-1, :-1])
    f = float((a * N[:-1, :-1]).sum()) < 0
    return S.Sheet(name, kind, P, N, flat, S.edges_of(flat), np.asarray(rows), np.asarray(cols), f, piece, np.zeros(P.shape[:2]))


def boot_sheets(form, side):
    """Upper with a rolled collar, sole wall, tread and laces for one foot. Returns (sheets, groups)."""
    sx = 1 if side == "l" else -1
    U, W = Bt.upper(form), Bt.sole(form)
    m = np.array([sx, 1, 1])
    R, Q = U.shape[:2]
    n = closed_normals(U, False)
    n *= np.sign(((U - U.mean((0, 1))) * n).sum())
    # collar: 5 mm of padded edge rolling in, then the lining
    t = unit(U[-1] - U[-3])
    roll = np.array([U[-1] + t * .0022 - n[-1] * .0012, U[-1] + t * .0028 - n[-1] * .0035, U[-1] - n[-1] * .0060, U[-6] - n[-6] * .0055, U[-16] - n[-16] * .005])
    rn = np.array([unit(t + n[-1]), t, -n[-1], -n[-6], -n[-16]])
    P, N = np.concatenate([U, roll]), np.concatenate([n, unit(rn)])
    per = np.linalg.norm(np.diff(U[R // 3], axis=0), axis=1)
    x = np.r_[0, np.cumsum(per)]
    h = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=-1).mean(1))]
    F = np.stack(np.meshgrid(x - x[-1] / 2, -h[::-1] + 0 * h, indexing="xy"), -1)
    F[..., 1] = h[:, None]
    up = sheet(f"upper_{side}", "upper", P * m, F * [sx, 1], np.unique(np.r_[np.arange(0, R, 4), R - 1, np.arange(R, R + 5)]), np.unique(np.r_[np.arange(0, Q, 3), Q - 1]), side, N=N * m)
    up.inner[R + 2:] = 1
    up.edge[..., 2] = np.linspace(0, 1, R + 5)[:, None] * 0 + np.r_[np.linspace(0, 1, R), np.full(5, 1.0)][:, None]      # loft parameter
    b = Bt.bottom(W)
    wn = closed_normals(W, False)
    wn *= np.sign(((W - W.mean((0, 1))) * wn * [1, .2, 1]).sum())
    h = np.r_[0, np.cumsum(np.linalg.norm(np.diff(W, axis=0), axis=-1).mean(1))]
    F = np.stack([np.tile(x - x[-1] / 2, (len(W), 1)), -np.tile(h[:, None], (1, Q))], -1)
    keep = np.unique(np.r_[np.arange(0, Q, 3), Q - 1])
    wall = sheet(f"wall_{side}", "wall", W * m, F * [sx, 1], np.arange(len(W)), keep, side, N=wn * m)
    F = np.stack([b[..., 0], b[..., 2]], -1)
    bn = np.zeros_like(b)
    bn[..., 1] = -1
    tread = sheet(f"tread_{side}", "tread", b * m, F * m[[0, 1]], np.arange(len(b)), keep, side, N=bn)
    groups = [[up], [wall], [tread]]
    lace = []
    for j, (path, r, u) in enumerate(Bt.laces(U, n, seed=3 if side == "l" else 8)):
        p, q = Bt.tube(path, r, up=u)
        l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
        F = np.stack(np.meshgrid(np.linspace(0, 2 * np.pi * r, p.shape[1]), -l), -1)
        k = sheet(f"lace{j}_{side}", "lace", p * m, F, np.arange(len(p)), np.arange(p.shape[1]), side, N=q * m)
        lace.append(k)
        groups.append([k])
    return [up, wall, tread] + lace, groups


def paint(c, leather=(.082, .042, .021), rubber=(.024, .022, .020), lace=(.105, .072, .040), belt=(.050, .026, .014), thread=(.55, .44, .26), dirt=.6, seed=4, gloss=.5):
    dl, dr, dt, db = np.moveaxis(c.edge, -1, 0)
    q = np.stack([c.flat[..., 0], c.flat[..., 1], c.id * .29], -1)
    up, wall, tread, lc, bl = (c.of(n) for n in ("upper", "wall", "tread", "lace", "belt"))
    tile = c.tile("brown_leather", .40).mean(-1)
    sm = c.tile("fabric_leather_01", .40).mean(-1)
    col = np.zeros(c.color.shape, np.float32)
    # upper: `dt` is the loft parameter 0 welt .. 1 collar, x = 0 at the toe
    P = c.p
    xf = c.flat[..., 0] * c.side()
    ax = abs(c.flat[..., 0])
    s = dt
    y = c.flat[..., 1]
    grain = A.cells(q, 1 / .0016, seed)
    pit = np.exp(-((grain[..., 1] - grain[..., 0]) / .14) ** 2)
    tone = .16 * A.noise(q, 9, seed, 4) + .10 * A.noise(q, 60, seed + 1, 3)
    body = np.asarray(leather) * np.exp(tone)[..., None] * (np.clip(tile, .3, 2) ** .12)[..., None]
    h = -.00006 * pit + .00010 * (sm - 1)
    # creases where the toes bend: a few broken wrinkles across the vamp, each its own length and depth
    v = np.exp(-(((s - .255) / .060) ** 2)) * smooth(.115 - ax, 0, .06)
    wx = c.flat[..., 0]
    lines = np.zeros_like(s)
    for j, (at, x0, half, deep, bow) in enumerate(((.200, .012, .036, .7, .020), (.226, -.014, .048, 1.0, .030), (.247, .022, .034, .6, -.012), (.268, .000, .060, 1.0, .026), (.296, -.020, .040, .7, .008), (.318, .016, .046, .5, .030))):
        u = (wx - x0) / half
        d = (s - at - bow * u * u - .010 * A.noise(q, 34, seed + 40 + j, 3)) * .205
        lines += deep * np.clip(1 - u * u, 0, 1) * np.exp(-np.sqrt((d / .0011) ** 2 + .15) * 1.4)
    fine = np.clip(1 - abs(A.noise(q * [1, 1, 1], 150, seed + 2, 3)) / .18, 0, 1) * v
    crease = up * np.clip(lines, 0, 1)
    h += up * (.0010 * v * A.noise(np.stack([q[..., 0] * .4, q[..., 1], q[..., 2]], -1), 70, seed + 3, 2) - .0011 * crease - .00016 * fine)
    body = body * (1 - .45 * crease - .10 * fine)[..., None]
    seams = []
    pale = np.zeros_like(s)
    def seam(d, al, w, rows=(.0022, .0052), step=.0013):
        nonlocal pale, h
        h = h + step * smooth(d, -.0007, .0007) * np.exp(-np.maximum(d, 0) / .02) * w
        pale += np.exp(-((d - .0008) / .0011) ** 2) * w
        c.color  # stitches are laid after the base coat
        seams.append((d, al, w, rows))
    # toe cap, vamp-to-quarter, eyestay, counter
    toe = .072 - 1.05 * (y - .0) ** 1.0 * .25
    seam(ax - toe + .0, y, up * (s < .5) * (ax < .16), rows=(.0024, .0052))
    qd = ax - (.128 + .10 * smooth(s, .02, .34) * -.55)
    seam(qd, y, up * (s < .345), rows=(.0024, .0052))
    stay = ax - .0265
    seam(-stay * -1.0, y, up * (s > .36) * (ax < .06) * 1.0, rows=(.0024,), step=-.0009)
    ctr = (dl + 0) if False else (abs(c.flat[..., 0]).max() - ax)
    seam(-(ctr - .062 - .03 * smooth(s, .1, .7)), y, up * (s < .72) * (ctr < .12), rows=(.0024, .0052))
    # opening with the tongue behind it
    gap = up * (s > .37) * smooth(.0095 - ax, -.0008, .0008)
    h -= .0030 * gap * smooth(s, .37, .39)
    body = body * (1 - .42 * gap * (1 - .6 * smooth(.006 - ax, 0, .004)))[..., None]
    collar = up * smooth(s, .925, .94)
    h += .0012 * collar
    seams.append((s * .21 - .925 * .21, xf, up, (0.0,)))
    # eyelets
    metal = np.zeros_like(s)
    for e in Bt.EYELETS:
        d = np.hypot(ax - .0170, (s - e) * .205)
        ring = np.exp(-((d - .0034) / .0011) ** 2) * up
        metal = np.maximum(metal, ring)
        h += .0007 * ring - .0012 * (d < .0024) * up
        body = body * (1 - .9 * smooth(.0026 - d, 0, .0008) * up)[..., None]
    # scuffs: toe and edges lose finish
    scuff = np.clip(A.noise(np.stack([c.flat[..., 0] * 60, y * 85, c.id * .3], -1), 1.0, seed + 5, 5, .65) + .55 * smooth(.09 - ax, 0, .08) * smooth(.30 - s, 0, .2) - .34, 0, 1)
    pale += .9 * scuff
    pale = np.clip(pale, 0, 1)
    body = body * (1 - .55 * pale)[..., None] + (.55 * pale)[..., None] * np.array([.24, .165, .11])
    rough = .52 + .16 * (1 - gloss) + .22 * pale + .06 * A.noise(q, 40, seed + 6, 2)
    dust = dirt * up * np.clip(.75 * smooth(.16 - s, 0, .16) + .55 * A.noise(q, 16, seed + 7, 4) + .5 * crease + .25 * pit * smooth(.4 - s, 0, .3), 0, 1) * .75
    lin = up * c.inner
    body = body * (1 - lin)[..., None] + np.array([.10, .075, .05]) * lin[..., None]
    col = np.where(up[..., None], body, col)
    # sole wall: welt with stitches, then ribbed rubber; tread: lugs
    rb = np.asarray(rubber) * np.exp(.25 * A.noise(q, 22, seed + 8, 3))[..., None]
    welt = wall * (dt < .013)
    col = np.where((welt > 0)[..., None], np.asarray(leather) * .62 * np.exp(tone)[..., None], col)
    seams.append((dt - .0070, dl, wall.astype(float), (0.0,)))
    low = c.edge[..., 3]      # height above the ground edge of the wall
    lugs = wall * smooth(.0125 - low, 0, .0008)
    h -= .0018 * lugs * smooth(np.sin(dl / .0150 * 2 * np.pi), .45, .62)
    h -= .0008 * wall * np.exp(-((low - .0145) / .0006) ** 2)
    rb = rb * (1 - .55 * lugs * smooth(np.sin(dl / .0150 * 2 * np.pi), .45, .62))[..., None]
    col = np.where(wall[..., None] * ~(welt > 0)[..., None], rb, col)
    scr = np.clip(A.noise(q, 70, seed + 9, 3) - .1, 0, 1)
    col = col * (1 + .8 * wall * (dt > .013) * scr)[..., None]
    fx, fz = c.flat[..., 0], c.flat[..., 1]
    e = c.edge
    lug = smooth(np.sin(fz / .0145 * 2 * np.pi + 2.2 * np.sign(np.sin(fz * 0)) + 0), -.2, .1) * smooth(abs(np.sin(fx / .034 * np.pi + .4)), .10, .22)
    h += .0035 * tread * lug
    col = np.where(tread[..., None], rb * (.55 + .45 * lug)[..., None], col)
    mud = dirt * (tread * (1 - lug) * .8 + tread * .35 * np.clip(A.noise(q, 30, seed + 12, 3) + .3, 0, 1) + wall * (dt > .013) * np.clip(.35 + .5 * A.noise(q, 18, seed + 10, 3), 0, 1) * .8 + welt * .35 * np.clip(A.noise(q, 50, seed + 11, 2) + .4, 0, 1))
    rough = np.where(wall | tread, .72, rough)
    # laces: a braid
    br = np.sin((c.flat[..., 0] * 1.0 + c.flat[..., 1]) / .0019 * 2 * np.pi) * np.sin((c.flat[..., 0] - c.flat[..., 1]) / .0019 * 2 * np.pi)
    col = np.where(lc[..., None], np.asarray(lace) * (1 + .30 * br + .15 * A.noise(q, 40, 3, 2))[..., None], col)
    h += .00016 * lc * br
    rough = np.where(lc, .85, rough)
    # belt: smooth bridle leather with creased edges
    b = np.asarray(belt) * np.exp(.8 * tone)[..., None] * (np.clip(sm, .4, 1.8) ** .5)[..., None]
    ey = np.minimum(dt, db)
    bw = np.exp(-(ey / .0032) ** 2)
    b = b * (1 + .9 * bw * (.6 + .5 * A.noise(q, 90, 5, 2)))[..., None]
    col = np.where(bl[..., None], b, col)
    h += bl * (-.0004 * np.exp(-((ey - .0062) / .0006) ** 2) + .00006 * (sm - 1))
    seams.append((ey - .0085, dl, bl.astype(float) * 0, (0.0,)))
    rough = np.where(bl, .46 + .2 * bw, rough)
    c.color, c.height = col.astype(np.float32), h.astype(np.float32)
    c.rough = rough.astype(np.float32)
    c.metal = np.clip(metal * 1.4, 0, 1)
    c.color = c.color * (1 - c.metal[..., None]) + np.array([.52, .40, .22]) * c.metal[..., None]
    c.rough = c.rough * (1 - c.metal) + .35 * c.metal
    for d, al, w, rows in seams:
        for r in rows:
            c.stitch(d - r, al, w * (1 - c.inner), np.asarray(thread) * .8, pitch=.0040, width=.0008, lift=.0003)
    c.dust(dust, (.42, .37, .30), rough=.95)
    c.dust(mud * .8, (.36, .32, .26), rough=.97)
    c.metal *= 1 - np.clip(dust + mud, 0, 1)
    return c
