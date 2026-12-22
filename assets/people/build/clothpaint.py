"""Fabric in the garment atlas: weave, dye, seams, stitches, wear along the folds and dirt."""
import numpy as np
import scipy.ndimage as nd
from PIL import Image
import atlas as A
import sheets as S
from tailor import smooth

PH = "/tmp/dl/people/ph"
RES = 2048


class Canvas:
    """Rasterised garment attributes plus the layers being painted."""

    def __init__(self, sheets, width, ao, size=RES):
        self.sheets, self.width, self.size, self.texel = sheets, width, size, width / size
        extra = []
        for s, a in zip(sheets, ao):
            extra.append(np.stack([a, *curvature(s)], -1))
        uv, at = S.high(sheets, width, extra)
        R, m = A.raster(uv, at, size)
        self.mask = m
        R = A.grow(R, m, 14)
        self.p, self.n, self.flat, self.edge = R[..., :3], A.unit(R[..., 3:6]), R[..., 6:8], R[..., 8:12]
        self.inner, self.id, self.ao = R[..., 12], np.round(R[..., 13]).astype(int), np.clip(R[..., 14], 0, 1)
        self.ridge, self.fine = R[..., 15], R[..., 16]
        self.color = np.ones(m.shape + (3,), np.float32) * .5
        self.height = np.zeros(m.shape, np.float32)
        self.rough = np.full(m.shape, .88, np.float32)

    def of(self, *names):
        """Mask of the sheets whose name or kind starts with any of these."""
        k = [i for i, s in enumerate(self.sheets) if any(s.name.startswith(n) or s.kind == n for n in names)]
        return np.isin(self.id, k)

    def side(self):
        """+1 on left pieces, -1 on right ones."""
        sg = np.array([-1 if s.name.endswith("_r") else 1 for s in self.sheets])
        return sg[np.clip(self.id, 0, len(sg) - 1)]

    def tile(self, asset, metres, turn=0.0):
        """A CC0 fabric photograph laid on the pattern, as colour relative to its mean."""
        px = max(int(round(metres / self.texel)), 8)
        im = A.linear(np.asarray(Image.open(f"{PH}/{asset}/Diffuse.jpg").convert("RGB").resize((px, px), Image.LANCZOS), np.float32) / 255)
        x, y = self.flat[..., 0] / metres * px, -self.flat[..., 1] / metres * px
        if turn:
            x, y = x * np.cos(turn) - y * np.sin(turn), x * np.sin(turn) + y * np.cos(turn)
        return A.sample(im, x, y) / im.mean((0, 1))

    def stitch(self, d, s, where, colour, pitch=.0034, width=.0008, lift=.00022, dash=.72):
        """A row of thread along d = 0, s metres along the seam."""
        ph = (s / pitch) % 1.0
        on = smooth(dash / 2 + .06 - abs(ph - .5), 0, .10)
        line = np.exp(-(d / (width * .62)) ** 2)
        a = (np.clip(line * 1.15, 0, 1) * on * where)[..., None]
        self.color = self.color * (1 - a) + np.asarray(colour) * a
        self.height += lift * a[..., 0] - .00016 * np.exp(-(d / (width * 1.6)) ** 2) * where
        return a[..., 0]

    def pucker(self, d, s, where, amp=.00030, pitch=.0085, reach=.011, seed=1):
        """Fabric gathered by a seam: short ripples across it that fade out."""
        q = np.stack([s / pitch, d * 9, 0 * d], -1)
        w = A.noise(q, 1.0, 50 + seed, 2)
        self.height += amp * w * np.exp(-(d / reach) ** 2) * where
        return w * np.exp(-(d / (reach * .8)) ** 2) * where

    def ridge_line(self, d, where, step=.0007, soft=.0009, groove=.0003):
        """A folded edge: the cloth on the positive side of d lies on top."""
        self.height += step * smooth(d, -soft, soft) * np.exp(-np.maximum(d, 0) / .012) * where - groove * np.exp(-(d / .0009) ** 2) * where
        self.color *= (1 - .45 * np.exp(-((d + .0006) / .0009) ** 2) * where)[..., None]

    def crumple(self, amp, seed, where=1.0, pitch=.034, lean=(1.0, 1.5)):
        """Small creases of worn cloth: broken, warped ridges at three sizes, finer than the simulation holds. `lean` stretches them across or along."""
        q = np.stack([self.flat[..., 0] * lean[0], self.flat[..., 1] * lean[1], self.id * .61], -1).astype(np.float32)
        h = np.zeros(self.mask.shape, np.float32)
        for k, (size, a) in enumerate(((1.0, 1.0), (.47, .42), (.22, .15))):
            f = 1 / (pitch * size)
            w = q + pitch * size * .30 * np.stack([A.noise(q, f * .8, seed + 31 * k + j, 2) for j in range(3)], -1)
            n = A.noise(w, f, seed + 7 * k, 2)
            h += a * (np.exp(-np.sqrt(n * n + .006) / .34) - .55) * np.clip(.55 + 1.3 * A.noise(q, 7, seed + 90 + k, 2), 0, 1.4)
        self.height += amp * h * where
        return h

    def wiped(self, seed, across=9.0, along=6.0):
        """Where hands and walls left dust: soft broad patches, thin at the edges, caught on the raised yarns."""
        q = np.stack([self.flat[..., 0] * across, self.flat[..., 1] * along, self.id * 1.3], -1)
        broad = np.clip(A.noise(q, 1.0, seed, 3) + .10, 0, 1)
        drag = .72 + .55 * A.noise(q * [6, 1.6, 1], 1.0, seed + 1, 4, .6)
        yarn = .75 + .6 * A.noise(np.stack([self.flat[..., 0], self.flat[..., 1], self.id * .37], -1), 620, seed + 2, 2)
        return np.clip(broad * drag * yarn, 0, 1)

    def dust(self, amount, colour, seed=5, rough=.95):
        a = np.clip(amount, 0, 1)[..., None]
        self.color = self.color * (1 - a) + np.asarray(colour) * a
        self.rough = self.rough * (1 - a[..., 0]) + rough * a[..., 0]


def curvature(s):
    """Signed bend of the cloth at two scales: positive on ridges."""
    out = []
    for sig in (3.5, 1.4):
        p = nd.gaussian_filter(s.pos, (sig, sig, 0), mode="nearest")
        lap = nd.convolve1d(p, [1, -2, 1], axis=0, mode="nearest") + nd.convolve1d(p, [1, -2, 1], axis=1, mode="nearest")
        h = np.median(np.linalg.norm(np.diff(s.pos, axis=1), axis=-1)) + 1e-6
        out.append(-(lap * s.nrm).sum(-1) / h**2)
    return out


def curve(points):
    """Distance to and position along a polyline in pattern space, as a function of (..., 2) coordinates."""
    P = np.array(points, float)
    L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]
    def f(q):
        best, at = np.full(q.shape[:-1], 1e9, np.float32), np.zeros(q.shape[:-1], np.float32)
        for i in range(len(P) - 1):
            d = P[i + 1] - P[i]
            l = np.linalg.norm(d)
            t = np.clip(((q - P[i]) @ d) / l**2, 0, 1)
            r = q - P[i] - t[..., None] * d
            m = np.hypot(r[..., 0], r[..., 1]) * np.sign(d[0] * r[..., 1] - d[1] * r[..., 0] + 1e-12)
            c = abs(m) < abs(best)
            best, at = np.where(c, m, best), np.where(c, L[i] + t * l, at)
        return best, at
    return f


def mix(a, b, t):
    return np.asarray(a) * (1 - t[..., None]) + np.asarray(b) * t[..., None]


def denim(c, info, dark=(.0145, .0215, .040), light=(.100, .143, .205), thread=(.40, .205, .060), wear=.5, seed=1, asset="denim_fabric_04", tile_m=.27, dirt=.4, whisker=.22, twill=1.0):
    """Five-pocket jeans. `info` has waist and crotch heights on the pattern, the knee line and scale k."""
    k, yw, yc, yk = info["k"], info["yw"], info["yc"], info["yk"]
    leg = c.of("leg").astype(np.float32)
    sg = c.side()
    x, y = c.flat[..., 0] * sg, c.flat[..., 1]          # x < 0 front, x > 0 back, 0 the outseam
    dl, dr, dt, db = np.moveaxis(c.edge, -1, 0)
    below = smooth(yc - y, -.004, .004)
    q = np.stack([c.flat[..., 0], c.flat[..., 1], c.id * .37], -1)
    # dye loss: thighs, knees, seat, then every ridge
    # the front crease line of the leg runs midway between inseam and outseam
    mid = x + dl * .5
    f = .9 * np.exp(-((mid) / .050) ** 2) * smooth(-x, .0, .05) * np.exp(-((y - (yk + yc) / 2 - .02) / .17) ** 2)
    f += .8 * np.exp(-((mid) / .055) ** 2) * smooth(-x, .0, .05) * np.exp(-((y - yk) / .085) ** 2)
    f += .75 * np.exp(-(((x - .13 * k) / .085) ** 2 + ((y - yc - .07 * k) / .10) ** 2)) * (x > 0)
    f *= leg * (.75 + .5 * A.noise(q, 14, seed, 4))
    whisk = np.zeros_like(x)
    for j, (a, b, sl) in enumerate(((.055, .010, .30), (.040, -.018, .24), (.050, -.046, .16), (.035, -.074, .05))):
        yy = yc + .085 * k + b + sl * (-x - .10) + .014 * A.noise(q, 13, seed + j, 3)
        whisk += np.clip(.6 + 1.2 * A.noise(q, 30, seed + 20 + j, 2), 0, 1) * np.exp(-((y - yy) / .0065) ** 2) * smooth(-x, .015, .05) * (1 - smooth(-x, .12, .20)) * leg
    f += whisker * whisk
    # only the crests that rub lose dye; the hollows keep theirs rather than going darker
    f += .20 * np.clip(c.fine / 130, 0, 1) * leg
    small = c.crumple(.00075, seed + 300, leg * (1 - c.inner), pitch=.046, lean=(1.0, 1.35))
    f += .16 * np.clip(small, -.6, 1) * leg
    band = c.of("band").astype(np.float32)
    f += .15 + .18 * A.noise(q, 5, seed + 8, 3)
    streak = twill * A.noise(np.stack([c.flat[..., 0] * 900, c.flat[..., 1] * 28, c.id * 1.7], -1), 1.0, seed + 11, 2)
    f += .045 * streak
    edge_wear = np.zeros_like(x)
    c._seams = []
    # seams
    def seam(d, s, w, rows=(), step=.0009, amp=.00034, pk=.0085, sd=1):
        nonlocal edge_wear
        c.ridge_line(d, w, step=step)
        pu = c.pucker(d - .004, s, w, amp=amp, pitch=pk, seed=sd)
        edge_wear += (.55 * np.clip(pu, 0, 1) * 1.6 + .30 * np.exp(-((d - .0008) / .0011) ** 2)) * w
        c._seams.append((d, s, w, rows))
    up = 1 - below
    seam(-x, y, leg * smooth(yw - y, .034, .036), rows=(.0016,), step=.0011, sd=2)
    seam(dl, dt, leg * below, rows=(.0018, .0085), sd=3)
    seam(dr, dt, leg * below, rows=(), step=.0003, sd=4)
    seam(dr, dt, leg * up * smooth(yw - y, .034, .036), rows=(.0018, .0085) if True else (), sd=5)
    # yoke on the back, pocket mouth on the front
    hip = info["half"]
    yoke = curve([(-.004, yw - .078 * k), (.10, yw - .088 * k), (.21, yw - .104 * k), (.32, yw - .120 * k)])
    d, s = yoke(np.stack([x, y], -1))
    w = leg * (x > 0)
    seam(-d, s, w, rows=(.0018, .0085), sd=6)
    t = np.linspace(0, 1, 16)
    px, py = -.118 * k + .118 * k * np.sin(t * np.pi / 2) ** .8, yw - .036 * k - .062 * k * (1 - np.cos(t * np.pi / 2)) ** .75
    mouth = curve(np.stack([px, py], 1))
    d, s = mouth(np.stack([x, y], -1))
    w = leg * (x < .001) * (y < yw - .034 * k) * (y > yw - .115 * k) * (x > -.135 * k)
    seam(-d, s, w, rows=(.0020, .0085), step=.0019, sd=7)
    # fly on the wearer's left
    fly = curve([(0, 0), (0, -.10 * k), (.004, -.128 * k), (.016, -.148 * k), (.036, -.160 * k)][::-1])
    left = leg * (sg > 0) * (y > yc + .02)
    d, s = fly(np.stack([.036 * k - dl, y - yw + .036 * k], -1))
    c._seams.append((abs(d) if False else d, s, left * (dl < .05 * k), (0.0, -.0062)))
    c.pucker(d, s, left * (dl < .05 * k), amp=.0002)
    c.ridge_line(-dl + .0005, leg * up * (sg < 0), step=.0010)
    seam(dl, dt, leg * up * (y < yc + .05 * k), rows=(.0018, .0085), sd=9)
    # hem: rope-twisted roll
    q2 = np.stack([(dl + db * 1.1) / .017, 0 * dl, c.id * 2.0], -1)
    rope = A.noise(q2, 1.0, seed + 30, 2)
    w = leg * smooth(.020 - db, 0, .003)
    c.height += .00055 * rope * w
    edge_wear += (.9 * np.clip(rope, 0, 1) + .45 * np.exp(-(db / .003) ** 2)) * w
    c._seams.append((db - .0125, dl, leg, (0.0,)))
    c.ridge_line(-(db - .0145), leg * (db > .008), step=.0008)
    # waistband, belt loops, back pockets
    for name, rows in (("waist", (.0022, .0338)),):
        c._seams.append((dt - .0022, dl, leg * (dt < .034), (0.0,)))
        c._seams.append((dt - .0325, dl, leg * (dt < .0345), (0.0,)))
        edge_wear += (.8 * np.exp(-(dt / .0022) ** 2) + .4 * np.exp(-((dt - .034) / .0015) ** 2)) * leg
    pk = c.of("pocket").astype(np.float32)
    e = np.minimum(np.minimum(dl, dr), db)
    al = np.where((dl <= dr) & (dl <= db), dt, np.where(dr <= db, dt, dl))
    c._seams.append((e - .0020, al, pk * (dt > .004), (0.0,)))
    c._seams.append((e - .0085, al, pk * (dt > .012) * (e < .02), (0.0,)))
    c._seams.append((dt - .0025, dl, pk, (0.0,)))
    c._seams.append((dt - .0125, dl, pk, (0.0,)))
    c.pucker(e - .005, al, pk, amp=.0003)
    edge_wear += (.7 * np.exp(-(e / .0022) ** 2) + .8 * np.exp(-(dt / .0025) ** 2)) * pk
    f += pk * (.42 + .15 * A.noise(q, 30, seed + 40, 3))
    lp = c.of("loop").astype(np.float32)
    for g in (dl, dr):
        c._seams.append((g - .0020, dt, lp, (0.0,)))
    edge_wear += .8 * np.exp(-(np.minimum(dl, dr) / .0015) ** 2) * lp
    f += .25 * lp
    f = np.clip(f * wear * 1.5 + .75 * wear * edge_wear, 0, 1)
    f = np.clip(f * (1 + .16 * streak), 0, 1) ** 1.05
    tile = c.tile(asset, tile_m)
    lum = tile.mean(-1)
    # white weft shows more where the dye has gone
    col = mix(np.array(dark), np.array(light), f) * (np.clip(lum, .25, 2.2) ** (.55 + .25 * (1 - f)))[..., None]
    grime = dirt * leg * (.7 * np.clip(A.noise(q, 7, seed + 50, 4) + .10, 0, 1) * (.5 + smooth(yk + .10 - y, 0, .5)) + .4 * smooth(.09 - db, 0, .09))
    col = col * np.exp(-grime[..., None] * [.35, .55, .95]) + grime[..., None] * np.array([.018, .014, .009])
    inside = c.inner[..., None]
    col = col * (1 - inside) + np.array([.090, .110, .140]) * np.clip(lum, .5, 1.6)[..., None] * inside
    c.color = col.astype(np.float32)
    c.height += .00007 * (lum - 1)
    c.rough[:] = .90 - .06 * f
    for d, s, w, rows in c._seams:
        for r in rows:
            c.stitch(d - r, s, w * (1 - c.inner), np.asarray(thread) * (.8 + .4 * A.noise(q, 60, 3, 1))[..., None], pitch=.0036)
    # plaster hand-wipes on the thighs and scuffs on the knees
    wipe = c.wiped(seed + 60)
    area = np.exp(-(((mid + .02) / .07) ** 2 + ((y - yk - .15) / .16) ** 2)) + .9 * np.exp(-((mid / .06) ** 2 + ((y - yk) / .06) ** 2))
    c.dust(dirt * leg * wipe * area * (x < .02) * .55, (.34, .32, .28))
    c.dust(dirt * leg * flecks(q, seed + 70), (.62, .60, .56), rough=.6)
    return c


def flecks(q, seed):
    """A few dried specks of plaster and paint, bunched together and of every size."""
    out = np.zeros(q.shape[:-1])
    bunch = np.clip(A.noise(q, 6, seed + 1, 2) - .12, 0, 1) * 2.5
    warp = q + .0012 * np.stack([A.noise(q, 260, seed + 2 + k, 2) for k in range(3)], -1)
    for f, r in ((60, .045), (130, .10), (260, .16)):
        d = A.cells(warp, f, seed + f)
        size = r * (.4 + d[..., 2] % .37 * 2.7)
        out = np.maximum(out, smooth(size - d[..., 0], 0, .03) * (d[..., 2] < .20 * bunch))
    return out * .9


def yarn_stripes(t, seq):
    """Colour of a repeating thread sequence [(threads, colour)] at t metres, 25 threads a centimetre."""
    n = np.array([a for a, _ in seq], float) / 2500
    e = np.r_[0, np.cumsum(n)]
    u = np.mod(t, e[-1])
    out = np.zeros(t.shape + (3,), np.float32)
    for i, (_, col) in enumerate(seq):
        w = smooth(u, e[i] - .0003, e[i] + .0003) * (1 - smooth(u, e[i + 1] - .0003, e[i + 1] + .0003))
        out += w[..., None] * np.asarray(col)
    w0 = 1 - smooth(u, 0, .0003) + smooth(u, e[-1] - .0003, e[-1])
    out += (np.clip(w0, 0, 1) * .5)[..., None] * (np.asarray(seq[0][1]) + np.asarray(seq[-1][1])) * .5
    return out


def shirting(c, info, warp=None, weft=None, dye=(.30, .33, .36), thread=(.55, .53, .48), asset="stretch_poplin", tile_m=.29, wear=.4, seed=2, dirt=.4, napped=False):
    """Woven work shirt: yarn-dyed check when warp and weft are given, else a plain dye."""
    k = info["k"]
    dl, dr, dt, db = np.moveaxis(c.edge, -1, 0)
    sg = c.side()
    x, y = c.flat[..., 0], c.flat[..., 1]
    q = np.stack([x, y, c.id * .37], -1)
    body, sleeve, coll, cuff = (c.of(n).astype(np.float32) for n in ("body", "sleeve", "collar", "cuffs"))
    placket, pocket = c.of("placket").astype(np.float32), c.of("pocket").astype(np.float32)
    warpx, wefty = x + .0009 * A.noise(q, 9, seed, 2), y + .0009 * A.noise(q, 9, seed + 1, 2)
    if warp is not None:
        # every piece is cut from a different place on the cloth, so checks do not meet at the seams
        shift = np.array([.013, .031, .047, .022, .058, .007, .039, .052, .017, .044, .028, .003])[c.id % 12]
        front = c.of("front", "back", "placket", "pocket")
        shift = np.where(front, .005, shift)
        a, b = yarn_stripes(warpx * np.where(front, 1, sg) + shift, warp), yarn_stripes(wefty + shift * .7, weft or warp)
        base = .5 * (a + b) - .06 * abs(a - b)
    else:
        base = np.ones(x.shape + (3,)) * np.asarray(dye)
    tile = c.tile(asset, tile_m)
    lum = np.clip(tile.mean(-1), .4, 1.8)
    fuzz = A.noise(q, 420, seed + 3, 2)
    small = c.crumple(.00062, seed + 300, (1 - c.inner) * (1 - .75 * np.clip(coll + cuff + placket, 0, 1)))
    f = wear * (.30 * np.clip(c.fine / 160, -1, 1) + .30 * A.noise(q, 6, seed + 4, 4) + .22 * small)
    seams = []
    pale = np.zeros_like(x)
    def seam(d, s, w, rows=(), step=.0006, amp=.00026, sd=1):
        nonlocal pale
        c.ridge_line(d, w, step=step, soft=.0007, groove=.0002)
        pu = c.pucker(d - .003, s, w, amp=amp, pitch=.0075, reach=.009, seed=sd)
        pale += (.45 * np.clip(pu, 0, 1) + .25 * np.exp(-((d - .0006) / .001) ** 2)) * w
        seams.append((d, s, w, rows))
    out = 1 - c.inner
    seam(dr, dt, body * out, rows=(.0014, .0068), sd=2)                      # armhole and side
    seam(np.where(dl < dr, dl, dr), dt, sleeve * out * (1 - cuff), rows=(.0014,), step=.0004, sd=3)
    seam(dt, dl, sleeve * out, rows=(), step=-.0003, sd=4)
    seam(dt, dl, body * out * c.of("back"), rows=(.0014,), sd=5)
    # yoke across the shoulder blades
    yk = info["yoke"]
    d = (yk + .012 * np.cos(x / .16 * 1.2)) - y
    seam(-d, abs(x), body * c.of("back"), rows=(.0014,), step=.0007, sd=6)
    # front yoke seam a hand's width below the shoulder line is left out: modern shirts roll it to the back
    e = np.minimum(np.minimum(dl, dr), db)
    al = np.where(np.minimum(dl, dr) <= db, dt, dl)
    seams.append((e - .0016, al, pocket * (dt > .003), (0.0,)))
    seams.append((dt - .021, dl, pocket, (0.0,)))
    c.pucker(e, al, pocket, amp=.0002)
    pale += (.5 * np.exp(-(e / .0016) ** 2) + .5 * np.exp(-(dt / .0016) ** 2)) * pocket
    g = np.minimum(dl, dr)
    seams.append((g - .0050, dt, placket, (0.0,)))
    c.pucker(g - .003, dt, placket, amp=.0002, reach=.006)
    pale += .4 * np.exp(-(g / .0012) ** 2) * placket
    # collar: rows run from the seam up the stand, over the fold and down the fall
    ec = np.minimum(np.minimum(dl, dr), db)
    ac = np.where(np.minimum(dl, dr) <= db, dt, dl)
    fold = info.get("fold", .030)
    seams.append((ec - .0055, ac, coll * (dt > fold + .002) * out, (0.0,)))
    c.pucker(ec - .003, ac, coll * out, amp=.00022, reach=.007)
    pale += (.75 * np.exp(-(ec / .0016) ** 2) + .7 * np.exp(-((dt - fold) / .0022) ** 2) * (1 + .4 * fuzz)) * coll
    ce = np.minimum(db, info.get("cuff", .06) - db)
    seams.append((ce - .0050, dl, cuff * out, (0.0,)))
    c.pucker(ce - .003, dl, cuff * out, amp=.00022, reach=.007)
    pale += .7 * np.exp(-(db / .0016) ** 2) * cuff
    f = np.clip(f + .5 * wear * pale, -.5, 1)
    sat = base.mean(-1, keepdims=True)
    col = base * (lum ** .5)[..., None] * (1 + .05 * fuzz)[..., None]
    col = col * np.exp(.55 * np.minimum(f, 0))[..., None]
    fade = np.clip(f, 0, 1)[..., None]
    col = col * (1 - .28 * fade) + (.70 * sat + .085) * .28 * fade
    if napped:
        nap = A.noise(q, 230, seed + 9, 3)
        col = col * (1 + .13 * nap)[..., None]
        c.height += .00005 * nap
    grime = dirt * (.55 * np.clip(A.noise(q, 8, seed + 50, 4), 0, 1) + .7 * cuff * smooth(.02 - db, 0, .02) + .5 * coll * np.exp(-((dt - fold) / .006) ** 2))
    col = col * np.exp(-grime[..., None] * [.30, .42, .62])
    c.color = col.astype(np.float32)
    c.height += .00005 * (lum - 1)
    c.rough[:] = .88
    for d, s, w, rows in seams:
        for r in rows:
            c.stitch(d - r, s, w, np.asarray(thread), pitch=.0026, width=.0005, lift=.00012)
    wipe = c.wiped(seed + 60)
    c.dust(dirt * .18 * wipe * smooth(-y, .1, .45) * out, (.36, .34, .30))
    return c


def fleece(c, info, dye=(.045, .047, .052), heather=.35, wear=.4, dirt=.4, seed=6, asset="jogging_melange", tile_m=.27):
    """Sweatshirt fleece with ribbed bands; melange yarn, pilling and rubbed seams."""
    dl, dr, dt, db = np.moveaxis(c.edge, -1, 0)
    x, y = c.flat[..., 0], c.flat[..., 1]
    q = np.stack([x, y, c.id * .37], -1)
    body, sleeve, neck = (c.of(n).astype(np.float32) for n in ("body", "sleeve", "rib"))
    out = 1 - c.inner
    lum = np.clip(c.tile(asset, tile_m).mean(-1), .4, 1.9)
    cuff = sleeve * smooth(info["cuff"] - db, -.001, .001)
    hem = body * smooth(info["rib"] - db, -.001, .001)
    rib = np.clip(cuff + hem + neck, 0, 1)
    f = wear * (.45 * np.clip(c.ridge / 45, -1, 1) + .4 * A.noise(q, 6, seed, 4))
    pill = A.cells(q, 160, seed + 1)
    pills = np.exp(-(pill[..., 0] / .20) ** 2) * (pill[..., 2] > .62) * np.clip(A.noise(q, 10, seed + 2, 3) + .15, 0, 1) * (1 - rib)
    fuzz = A.noise(q, 520, seed + 3, 2)
    c.height += .00035 * pills + .00006 * fuzz
    pitch = .0033
    wave = np.sin(x / pitch * 2 * np.pi)
    c.height += rib * .00045 * wave
    seams = []
    for d, s, w, st in ((dr, dt, body * out, .0004), (np.where(dl < dr, dl, dr), dt, sleeve * out, .0003), (dt, dl, sleeve * out, -.0002), (dt, dl, body * out * c.of("back"), .0003)):
        c.ridge_line(d, w, step=st, soft=.0009, groove=.0003)
        c.pucker(d - .003, s, w, amp=.0002, pitch=.009, seed=3)
        seams += [(d - .0022, s, w), (d - .0070, s, w)]
    for d, s, w in ((info["cuff"] - db, dl, sleeve * out), (info["rib"] - db, dl, body * out)):
        c.height -= .0006 * np.exp(-(d / .0014) ** 2) * w
        c.pucker(d - .004, s, w * (d > -.002), amp=.0005, pitch=.011, reach=.016, seed=5)
    base = np.asarray(dye) * (np.clip(lum, .4, 1.8) ** (.6 + heather))[..., None] * (1 + .10 * fuzz)[..., None]
    base = base * (1 - rib * .22 * (.5 - .5 * wave))[..., None]
    base = base * np.exp(.5 * np.minimum(f, 0))[..., None]
    up = np.clip(f + .35 * pills + .5 * wear * rib * np.exp(-(db / .002) ** 2), 0, 1)[..., None]
    base = base * (1 - .35 * up) + (.65 * base.mean(-1, keepdims=True) + .055) * .35 * up
    c.color = base.astype(np.float32)
    c.rough[:] = .94
    for d, s, w in seams:
        c.stitch(d, s, w, np.asarray(dye) * 1.25, pitch=.0030, width=.0007, lift=.00018, dash=.8)
    wipe = c.wiped(seed + 60)
    c.dust(dirt * wipe * out * (.5 + .5 * smooth(-y, .1, .5)), (.45, .43, .39))
    c.dust(dirt * out * flecks(q, seed + 70), (.60, .58, .54))
    return c


def finish(c, low, normal_strength=1.0):
    """Images for the material: base colour (sRGB), tangent normals, ORM."""
    import skinpaint as K
    nm, mesh = K.tangent_normals(dict(v=low["v"], n=low["n"], t=low["t"], uv=low["uv"][low["t"]]), c.n, c.height * normal_strength, c.size, c.mask)
    return dict(color=A.srgb(np.clip(c.color, 0, 1)), normal=nm, orm=np.stack([c.ao, np.clip(c.rough, .05, 1), np.zeros_like(c.ao)], -1), mesh=mesh)
