"""Garment patterns cut to one body, wrapped loosely round it, ready to drape.

A Piece is a (rows, cols) grid with three positions per vertex: `flat` (the paper pattern, metres; rest lengths
and UVs come from it), `wrap` (where the sim starts) and, after draping, `pos`. Rows run down, columns run from the
wearer's front centre outward to the back.
"""
from dataclasses import dataclass, field
import numpy as np
from scipy.spatial import cKDTree
import body as B
import fit
from spec_weights import segment_weights


@dataclass
class Piece:
    name: str
    flat: np.ndarray            # (R, C, 2)
    wrap: np.ndarray            # (R, C, 3)
    pos: np.ndarray = None
    pin: np.ndarray = None      # (R, C) 0..1
    info: dict = field(default_factory=dict)

    @property
    def shape(self):
        return self.flat.shape[:2]


@dataclass
class Garment:
    pieces: list
    seams: list                 # [(piece, (r, c) array, piece, (r, c) array)], pairs of equal length


def smooth(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def hull2(p):
    """Convex hull of 2D points, counter-clockwise (monotone chain)."""
    p = np.unique(np.round(p, 6), axis=0)
    def half(q):
        h = []
        for x in q:
            while len(h) > 1 and np.cross(np.append(h[-1] - h[-2], 0), np.append(x - h[-2], 0))[2] <= 0:
                h.pop()
            h.append(x)
        return h
    a, b = half(p), half(p[::-1])
    return np.array(a[:-1] + b[:-1])


def resample(poly, n, closed=False):
    """n points at equal arc length along a polyline."""
    q = np.vstack([poly, poly[:1]]) if closed else np.asarray(poly)
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]
    s = np.linspace(0, d[-1], n, endpoint=not closed)
    return np.stack([np.interp(s, d, q[:, k]) for k in range(q.shape[1])], 1)


def perimeter(poly):
    return np.linalg.norm(poly - np.roll(poly, 1, 0), axis=1).sum()


def supported(v, W, chest, k, width=.034):
    """The chest as a bra under a top shapes it: one round form that cloth hangs from without a corner."""
    trunk = np.flatnonzero((W["torso"] > .5) & (v[:, 2] > chest[2] + .03))
    d, i = cKDTree(v[trunk]).query(v[trunk], k=160)
    w = np.exp(-.5 * (d / (width * k)) ** 2)[..., None]
    q = v[trunk]
    where = np.exp(-(abs((q[:, 1] - chest[1] + .040 * k) / (.105 * k))) ** 4)[:, None]
    out = v.copy()
    out[trunk] = q + ((v[trunk][i] * w).sum(1) / w.sum(1) - q) * where
    return out


def flat_front(v, hip, k, slope):
    """Below the hip joints the middle of a slim man's front falls back toward the thighs, so his trousers hang without a pouch."""
    x, y = v[:, 0] / k, (v[:, 1] - hip) / k
    top = v[(abs(x) < .03) & (abs(y - .03) < .015), 2].max()
    cap = top - np.clip(.01 - y, 0, None) * slope * k
    where = smooth(.085 - abs(x), 0, .040) * smooth(y, -.13, -.09) * (1 - smooth(y, .02, .05)) * (v[:, 2] > 0)
    out = v.copy()
    out[:, 2] -= np.clip(v[:, 2] - cap, 0, None) * where
    return out


class Form:
    """The dress form: one fitted body with fast horizontal sections of trunk and limbs."""

    def __init__(self, pid):
        self.F = fit.fit(pid)
        self.J, self.tips, self.fingers, self.eyes = fit.skeleton(self.F)
        self.v = self.F["v"][:B.N_BODY]
        self.k = self.F["person"]["height"] / 1.80
        self.W = segment_weights()
        if self.F["person"]["sex"] == "f":
            self.v = supported(self.v, self.W, self.J["chest"], self.k)
        if "fly" in self.F["person"]:
            self.v = flat_front(self.v, self.J["thigh_l"][1], self.k, self.F["person"]["fly"])
        t = fit.TRIS
        limb = {k: self.W[k][t].min(1) for k in self.W}
        self.sel = {
            "trunk": np.sum([self.W[k][t] for k in ("torso", "thigh_l", "thigh_r", "clav_l", "clav_r", "neck")], 0).min(1) > 0.55,
            "leg_l": np.sum([self.W[k][t] for k in ("thigh_l", "shank_l", "foot_l", "toes_l")], 0).min(1) > 0.45,
        }

    def cut(self, y, part):
        """Points where triangles of a body part cross height y, as (x, z)."""
        t = fit.TRIS[self.sel[part]]
        v = self.v
        out = []
        for a, b in ((0, 1), (1, 2), (2, 0)):
            p, q = v[t[:, a]], v[t[:, b]]
            m = (p[:, 1] - y) * (q[:, 1] - y) < 0
            f = ((y - p[m, 1]) / (q[m, 1] - p[m, 1]))[:, None]
            out.append((p[m] + (q[m] - p[m]) * f)[:, [0, 2]])
        return np.vstack(out)

    def girth(self, y, part):
        return perimeter(hull2(self.cut(y, part)))


def trousers(form, boot=None, waist_y=0.108, hip_ease=0.045, thigh_ease=0.040, knee=0.44, hem=0.42, length_extra=0.030,
             hem_y=0.045, crotch=-0.010, cols=81, rise_rows=36, leg_rows=109):
    """Two leg pieces. Column 0 is the front inseam and fly edge, the last column the back inseam and seat seam."""
    J, k = form.J, form.k
    hip_y = J["thigh_l"][1]
    yw = hip_y + waist_y * k
    # crotch: lowest trunk point near the midline
    near = form.v[(abs(form.v[:, 0]) < 0.006) & (form.v[:, 1] < hip_y) & (form.v[:, 1] > hip_y - 0.2)]
    yc = near[:, 1].min() - crotch * k
    waist = form.girth(yw, "trunk")
    hip = max(form.girth(y, "trunk") for y in np.linspace(yc + 0.03, hip_y + 0.02, 8)) + hip_ease * k
    thigh = form.girth(yc - 0.02, "leg_l") + thigh_ease * k
    knee_y, ankle_y = J["shank_l"][1], J["foot_l"][1]
    # pattern widths of the closed leg by height
    hs = np.array([hem_y, ankle_y + 0.10 * k, knee_y, yc - 0.13 * k, yc])
    ws = np.array([hem * k, (hem * 0.45 + knee * 0.55) * k, knee * k, thigh - 0.085 * k, thigh])
    leg_y = np.linspace(yc, hem_y, leg_rows)
    leg_w = np.interp(leg_y, hs, ws)
    leg_w = np.convolve(np.pad(leg_w, 6, mode="edge"), np.ones(13) / 13, "valid")
    rise_y = np.linspace(yw, yc, rise_rows, endpoint=False)
    up = (rise_y - yc) / (yw - yc)
    body_half = np.array([form.girth(y, "trunk") / 2 for y in rise_y])
    half = np.interp(up, [0, .25, .45, 1], [hip / 2, hip / 2, hip / 2, waist / 2 + 0.004])
    half = np.maximum(half, body_half + 0.004 * k)
    ext = thigh - hip / 2                     # total crotch extension, a third of it in front
    curve = np.clip(1 - up / 0.42, 0, 1) ** 2.2
    ef, eb = 0.33 * ext, 0.67 * ext
    seat = 0.030 * k * up                     # slope of the seat seam
    R, C = rise_rows + leg_rows, cols
    nf = int(round(C * 0.47))
    flat, wrap = np.zeros((R, C, 2)), np.zeros((R, C, 3))
    ys = np.r_[rise_y, leg_y]
    stretch = 1 + length_extra * k / (yc - hem_y)
    py = np.where(ys >= yc, ys, yc - (yc - ys) * stretch)
    for r in range(R):
        if r < rise_rows:
            wf, wb = 0.48 * half[r] + ef * curve[r], 0.52 * half[r] + eb * curve[r]
        else:
            w = leg_w[r - rise_rows]
            a = smooth(ys[r], knee_y, yc)
            wf = w * (0.47 * (1 - a) + a * (0.48 * hip / 2 + ef) / thigh)
            wb = w - wf
        x = np.r_[np.linspace(-wf, 0, nf, endpoint=False), np.linspace(0, wb, C - nf)]
        flat[r, :, 0] = x
        flat[r, :, 1] = py[r]
        if r < rise_rows:
            flat[r, :, 1] += seat[r] * smooth(x, 0, wb)
    # wrap: half sections above, closed sections below; the ends dive along the crotch curve
    side = np.array([1.0, 0.0])
    def closed(y, w):
        P = form.cut(y, "leg_l")
        if boot is not None:
            near_ = boot[abs(boot[:, 1] - y) < 0.006]
            P = np.vstack([P, near_[:, [0, 2]]]) if len(near_) else P
        c = 0.5 * (P.max(0) + P.min(0))
        h = resample(hull2(P), 200, closed=True)
        h = h + (h - c) / np.linalg.norm(h - c, axis=1, keepdims=True) * 0.012
        h = c + (h - c) * max(1.0, w / perimeter(h))
        a = np.unwrap(np.arctan2(h[:, 0] - c[0], h[:, 1] - c[1]))
        i = np.argmin(abs((a - (-np.pi / 2 + 0.0) + np.pi) % (2 * np.pi) - np.pi))
        h = np.roll(h, -i, 0)
        if (h[20, 1] - h[0, 1]) < 0:            # first go to the front (+z)
            h = np.r_[h[:1], h[1:][::-1]]
        return h
    for r in range(R):
        s = (flat[r, :, 0] - flat[r, 0, 0]) / (flat[r, -1, 0] - flat[r, 0, 0])
        if r >= rise_rows:
            h = closed(max(ys[r], ankle_y - 0.02), leg_w[r - rise_rows])
            h = np.vstack([h, h[:1]])
        else:
            P = form.cut(ys[r], "trunk")
            h = hull2(P)
            c = np.array([0.0, 0.5 * (h[:, 1].max() + h[:, 1].min())])
            h = c + (h - c) * (1 + (0.007 + 0.006 * smooth(yw - ys[r], .02, .10)) / 0.15)
            h = resample(h, 400, closed=True)
            h = h[h[:, 0] >= 0]
            h = h[np.argsort(-np.arctan2(h[:, 1] - c[1], h[:, 0]))]
            h = np.vstack([[0, h[0, 1]], h, [0, h[-1, 1]]])
        d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(h, axis=0), axis=1))]
        q = np.stack([np.interp(s * d[-1], d, h[:, m]) for m in range(2)], 1)
        wrap[r] = np.stack([q[:, 0], np.full(C, ys[r]), q[:, 1]], 1)
    # crotch: the last rise rows turn from half a trunk into a whole thigh, their ends meeting under the body
    under = wrap[rise_rows].copy()
    for r in range(rise_rows):
        f = curve[r] ** 0.8
        wrap[r, :, [0, 2]] = ((1 - f) * wrap[r] + f * under)[:, [0, 2]].T
        wrap[r, [0, -1], 0] = 0.0
    pin = np.zeros((R, C))
    pin[:4] = 1
    L = Piece("leg_l", flat, wrap, pin=pin, info=dict(rise_rows=rise_rows, front_cols=nf, yc=yc, yw=yw))
    M = np.array([-1.0, 1, 1])
    Rr = Piece("leg_r", flat * [-1, 1] , wrap * M, pin=pin.copy(), info=dict(L.info))
    rr = np.arange(R)
    a = lambda c, rows: np.stack([rows, np.full(len(rows), c)], 1)
    up_, dn = rr[:rise_rows + 1], rr[rise_rows:]
    seams = [("leg_l", a(0, up_), "leg_r", a(0, up_)), ("leg_l", a(C - 1, up_), "leg_r", a(C - 1, up_)),
             ("leg_l", a(0, dn), "leg_l", a(C - 1, dn)), ("leg_r", a(0, dn), "leg_r", a(C - 1, dn))]
    return Garment([L, Rr], seams)


def bezier(p, n=60):
    p = np.array(p, float)
    t = np.linspace(0, 1, n)[:, None]
    return (1 - t) ** 3 * p[0] + 3 * t * (1 - t) ** 2 * p[1] + 3 * t * t * (1 - t) * p[2] + t**3 * p[3]


class Trunk:
    """Smooth lookups on the torso: front and back depth by (x, y), and the shoulder ridge."""

    def __init__(self, form, lo, hi, step=0.01):
        self.y = np.arange(lo, hi, step)
        self.x = np.linspace(0, 0.30, 61)
        self.f, self.b, self.w, self.poly = [], [], [], []
        for y in self.y:
            h = hull2(np.vstack([(c := form.cut(y, "trunk")), c * [-1, 1]]))
            h = resample(h, 240, closed=True)
            self.poly.append(h)
            m = h[:, 1].mean()
            fr, bk = h[h[:, 1] >= m], h[h[:, 1] < m]
            fr, bk = fr[np.argsort(fr[:, 0])], bk[np.argsort(bk[:, 0])]
            self.w.append(h[:, 0].max())
            self.f.append(np.interp(self.x, fr[:, 0], fr[:, 1]))
            self.b.append(np.interp(self.x, bk[:, 0], bk[:, 1]))
        self.f, self.b, self.w = map(np.array, (self.f, self.b, self.w))
        v = form.v
        on = sum(form.W[k] for k in ("torso", "clav_l", "neck", "uarm_l")) > .6
        self.rx = np.linspace(0.05, 0.24, 20)
        r = []
        for x in self.rx:
            q = v[on & (abs(v[:, 0] - x) < 0.012) & (v[:, 1] > form.J["chest"][1])]
            k = np.argmax(q[:, 1])
            r.append(q[k, 1:])
        r = np.array(r)
        self.ry, self.rz = r[:, 0], np.convolve(np.pad(r[:, 1], 2, mode="edge"), np.ones(5) / 5, "valid")

    def depth(self, x, y, front):
        t = self.f if front else self.b
        i = np.clip(np.searchsorted(self.y, y) - 1, 0, len(self.y) - 2)
        u = np.clip((y - self.y[i]) / (self.y[i + 1] - self.y[i]), 0, 1)
        return (1 - u) * np.interp(x, self.x, t[i]) + u * np.interp(x, self.x, t[i + 1])

    def half(self, y, front, n):
        """n points from the midline to the side seam along the section at height y."""
        i = int(np.clip(round((y - self.y[0]) / (self.y[1] - self.y[0])), 0, len(self.y) - 1))
        h = self.poly[i]
        h = h[h[:, 0] >= 0]
        side = h[np.argmax(h[:, 0]), 1]
        c = np.array([0, 0.5 * (h[:, 1].max() + h[:, 1].min())])
        a = np.arctan2(h[:, 1] - c[1], h[:, 0])
        h = h[np.argsort(-a if front else a)]
        h = h[(h[:, 1] >= side - 1e-6) if front else (h[:, 1] <= side + 1e-6)]
        return resample(np.vstack([[0, h[0, 1]], h]), n)


def shirt(form, ease=0.13, length=0.76, neck=(0.078, 0.085, 0.020), shoulder=0.225, slope=0.048, armhole=0.255,
          waist=None, tuck=None, sleeve=dict(bicep=0.43, elbow=0.37, wrist=0.30, cuff=0.245, cuff_h=0.065, extra=0.030),
          short=None, step=0.0068, gap=0.014, split=0.0, rib=None):
    """Front and back halves with set-in sleeves. `tuck` is the height the hem is held at under a belt;
    `short` is a sleeve length (T-shirt) instead of a cuff; `waist` takes in the side seams (metres of girth);
    `split` leaves the front open that far below the neckline; `rib` (height, girth) gathers the hem into a band."""
    J, k = form.J, form.k
    chest = max(form.girth(y, "trunk") for y in np.linspace(J["chest"][1] - 0.02 * k, J["chest"][1] + 0.05 * k, 6))
    q = (chest + ease * k) / 4
    nw, nf, nb = (a * k for a in neck)
    sw, sd, ad, L = shoulder * k, slope * k, armhole * k, length * k
    even = lambda x: 2 * int(round(x / 2))    # every second row and column survives in the low mesh
    C = even(q / step) + 1
    Ra = even(ad * 1.02 / step)
    R = Ra + even((L - ad) / step)
    Tr = Trunk(form, J["pelvis"][1] - 0.18 * k, J["neck"][1] + 0.06 * k)
    y0 = np.interp(nw, Tr.rx, Tr.ry) + gap
    pieces, seams, neck_rows = [], [], {}
    taper = np.zeros(R - Ra + 1) if waist is None else (waist / 4) * np.sin(np.linspace(0, 1, R - Ra + 1) * np.pi) ** 2
    if tuck is not None:
        # the fullness is taken in toward the belt, as when the sides are folded back before tucking
        below = np.linspace(-ad, -L, R - Ra + 1)
        taper = taper + max(q - (form.girth(tuck, "trunk") + 0.075 * k) / 4, 0) * smooth(-below, ad + 0.04 * k, L)
    if rib is not None:
        below = np.linspace(-ad, -L, R - Ra + 1)
        taper = taper + (q - rib[1] * k / 4) * smooth(-below, L - rib[0] * k - step, L - rib[0] * k + step)
    for name, depth, front in (("front", nf, True), ("back", nb, False)):
        w = q + (0.004 if front else -0.004)
        # neckline then centre line
        nk = bezier([(nw, 0), (nw - 0.004, -depth * 0.62), (nw * 0.55, -depth), (0, -depth)])
        left = np.vstack([nk, [[0, -ad]]])
        d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(left, axis=0), axis=1))]
        rn = int(round(Ra * d[len(nk) - 1] / d[-1]))     # row where the neckline reaches the midline
        a = np.vstack([resample(nk, rn + 1), resample(left[len(nk) - 1:], Ra - rn + 1)[1:]])
        inset = 0.030 * k if front else 0.018 * k
        arm = bezier([(sw, -sd), (sw - inset, -sd - 0.42 * ad), (sw - inset, -ad + 0.02), (w, -ad)], 120)
        b = resample(arm, Ra + 1)
        if front and split:
            # the open edges start a little apart and spread under their own weight
            a[:, 0] += 0.010 * k * smooth(a[:, 1], -depth - split * k, -depth)
        ys = np.linspace(-ad, -L, R - Ra + 1)[1:]
        a = np.vstack([a, np.stack([0 * ys, ys], 1)])
        b = np.vstack([b, np.stack([w - taper[1:], ys], 1)])
        t = np.linspace(0, 1, C)[None, :, None]
        flat = a[:, None] * (1 - t) + b[:, None] * t
        # wrap
        P = np.zeros((R + 1, C, 3))
        sgn = 1 if front else -1
        sw3 = J["uarm_l"][0] + 0.012 * k
        ya, za = y0 - ad * 0.97, J["uarm_l"][2] - 0.005
        ytip = np.interp(sw3, Tr.rx, Tr.ry) + gap
        xside = np.interp(ya, Tr.y, Tr.w) + gap
        phi = np.linspace(0, np.pi, Ra + 1)
        hole = np.stack([sw3 + (xside - sw3) * smooth(phi, .4, 2.6), 0.5 * (ytip + ya) + 0.5 * (ytip - ya) * np.cos(phi),
                         np.interp(phi, [0, np.pi], [np.interp(sw3, Tr.rx, Tr.rz), za]) + sgn * 0.078 * k * np.sin(phi) ** 0.9], 1)
        for r in range(R + 1):
            if r <= Ra:
                x = a[r, 0] + (hole[r, 0] - a[r, 0]) * np.linspace(0, 1, C)
                yl = y0 + a[r, 1] * (y0 - ya) / ad
                y = yl + (hole[r, 1] - yl) * np.linspace(0, 1, C) ** 1.0
                ridge_y, ridge_z = np.interp(x, Tr.rx, Tr.ry), np.interp(x, Tr.rx, Tr.rz)
                near = smooth(ridge_y + gap - y, 0.0, 0.07 * k)
                z = np.array([Tr.depth(xx, min(yy, ry - 0.012), front) for xx, yy, ry in zip(x, y, ridge_y)]) + sgn * gap
                z = ridge_z * (1 - near) + z * near
                e = np.linspace(0, 1, C) ** 3
                z = z * (1 - e) + hole[r, 2] * e
                P[r] = np.stack([x, y, z], 1)
            else:
                f = (r - Ra) / (R - Ra)
                yb = tuck if tuck is not None else ya - (L - ad)
                y = ya + (yb - ya) * f
                h = Tr.half(y, front, C)
                c = np.array([0, 0.5 * (Tr.half(y, True, 2)[0, 1] + Tr.half(y, False, 2)[0, 1])])
                n = h - c
                h = h + n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9) * gap
                h[0, 0] = 0
                P[r] = np.stack([h[:, 0], np.full(C, y), h[:, 1]], 1)
        for _ in range(12):
            P[1:-1, 1:-1] = 0.5 * P[1:-1, 1:-1] + 0.125 * (P[:-2, 1:-1] + P[2:, 1:-1] + P[1:-1, :-2] + P[1:-1, 2:])
        pin = np.zeros((R + 1, C))
        if tuck is not None:
            pin[-3:] = 1
            for r in (-1, -2, -3):
                h = Tr.half(tuck + 0.006 * (-r - 1), front, C)
                c = np.array([0, h[:, 1].mean()])
                n = h - c
                h = h + n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9) * 0.003
                h[0, 0] = 0
                P[r] = np.stack([h[:, 0], np.full(C, tuck + 0.006 * (-r - 1)), h[:, 1]], 1)
        neck_rows[name] = rn
        pieces.append(Piece(f"{name}_l", flat, P, pin=pin, info=dict(rn=rn, Ra=Ra)))
        pieces.append(Piece(f"{name}_r", flat * [-1, 1], P * [-1, 1, 1], pin=pin.copy(), info=dict(rn=rn, Ra=Ra)))
    P = {p.name: p for p in pieces}
    rows = np.arange(R + 1)
    col = lambda c, rr: np.stack([rr, np.full(len(rr), c)], 1)
    for s in "lr":
        top = np.stack([np.zeros(C, int), np.arange(C)], 1)
        seams.append((f"front_{s}", top, f"back_{s}", top))
        seams.append((f"front_{s}", col(C - 1, rows[Ra:]), f"back_{s}", col(C - 1, rows[Ra:])))
    for n in ("front", "back"):
        rr = rows[neck_rows[n]:]
        if n == "front" and split:
            rr = rr[P["front_l"].flat[rr, 0, 1] < -nf - split * k]
            for p in "lr":
                P[f"front_{p}"].info["rs"] = int(rr[0])
        seams.append((f"{n}_l", col(0, rr), f"{n}_r", col(0, rr)))
    # sleeve: columns underarm, front, shoulder tip, back, underarm
    Cs = 2 * Ra + 1
    loop3 = np.vstack([P["front_l"].wrap[:Ra + 1, -1][::-1], P["back_l"].wrap[1:Ra + 1, -1]])
    hole_len = sum(np.linalg.norm(np.diff(P[n].flat[:Ra + 1, -1], axis=0), axis=1).sum() for n in ("front_l", "back_l"))
    A, E, H = J["uarm_l"], J["farm_l"], J["hand_l"]
    tip = loop3[Ra]
    Ltop = np.linalg.norm(E - tip) + np.linalg.norm(H - E) + (sleeve["extra"] + 0.01) * k
    bw = sleeve["bicep"] * k
    # cap height that makes the cap as long as the armhole
    u = np.linspace(-0.5, 0.5, Cs)
    capf = lambda h: np.stack([u * bw, h * (0.5 + 0.5 * np.cos(2 * np.pi * u))], 1)
    lo, hi = 0.0, 0.30
    for _ in range(40):
        mid = 0.5 * (lo + hi)
        l = np.linalg.norm(np.diff(capf(mid), axis=0), axis=1).sum()
        lo, hi = (mid, hi) if l < hole_len else (lo, mid)
    cap = resample(capf(mid), Cs)
    hem = -(Ltop - mid) if short is None else -(short * k - mid)
    Rs = even((mid * 0.6 - hem) / step)
    cuff_rows = 0 if short is not None else even(sleeve["cuff_h"] * k / step)
    v = np.linspace(0, 1, Rs + 1)
    flat = np.zeros((Rs + 1, Cs, 2))
    # girth by distance down the arm
    ye, yw = -(np.linalg.norm(E - tip) - mid), -(Ltop - mid)
    yc = yw + sleeve["cuff_h"] * k
    for r in range(Rs + 1):
        y = cap[:, 1] * (1 - v[r]) + hem * v[r]
        g = np.interp(-y, [-0.0, -ye, -yc], [bw, sleeve["elbow"] * k, sleeve["wrist"] * k])
        if cuff_rows and r > Rs - cuff_rows:
            g[:] = sleeve["cuff"] * k
            y[:] = hem + (Rs - r) * step
        x = cap[:, 0] / bw * g
        flat[r] = np.stack([x, y], 1)
    if cuff_rows:
        # rows above the cuff share the remaining length evenly
        yy0 = flat[Rs - cuff_rows + 1, :, 1] + step
        for r in range(Rs - cuff_rows + 1):
            f = r / (Rs - cuff_rows)
            y = cap[:, 1] * (1 - f) + yy0 * f
            g = np.interp(-y, [-0.0, -ye, -yc], [bw, sleeve["elbow"] * k, sleeve["wrist"] * k])
            flat[r] = np.stack([cap[:, 0] / bw * g, y], 1)
    # wrap round the bent arm
    d1, d2 = E - A, H - E
    n1, n2 = np.linalg.norm(d1), np.linalg.norm(d2)
    d1, d2 = d1 / n1, d2 / n2
    wrap = np.zeros((Rs + 1, Cs, 3))
    start = loop3.mean(0)
    s0 = (start - A) @ d1
    total = (n1 + n2 + 0.005 * k) if short is None else (short * k + (tip - A) @ d1 - 0.03 * k)
    for r in range(Rs + 1):
        s = s0 + (total - s0) * v[r]
        if s < n1:
            c = A + d1 * s
        else:
            c = E + d2 * (s - n1)
        b = smooth(s, n1 - 0.06, n1 + 0.06)
        ax = d1 * (1 - b) + d2 * b
        ax /= np.linalg.norm(ax)
        up = np.array([0, 1.0, 0]) - ax * ax[1]
        up /= np.linalg.norm(up)
        fw = np.cross(ax, up)
        fw = fw if fw[2] > 0 else -fw
        rad = max(np.ptp(flat[r, :, 0]) / (2 * np.pi), 0.036 * k)
        th = u * 2 * np.pi          # 0 at the shoulder side, +-pi at the underarm; front is u < 0
        ring = c + rad * (np.cos(th)[:, None] * up + np.sin(-th)[:, None] * fw)
        b = smooth(v[r], 0, 0.30)
        wrap[r] = (loop3 + (c - start)) * (1 - b) + ring * b
    pin = np.zeros((Rs + 1, Cs))
    info = dict(cuff_rows=cuff_rows, cap=mid)
    pieces.append(Piece("sleeve_l", flat, wrap, pin=pin, info=info))
    pieces.append(Piece("sleeve_r", flat * [-1, 1], wrap * [-1, 1, 1], pin=pin.copy(), info=dict(info)))
    rs = np.arange(Rs + 1)
    for s in "lr":
        j = np.arange(Ra + 1)
        seams.append((f"front_{s}", col(C - 1, j), f"sleeve_{s}", np.stack([0 * j, Ra - j], 1)))
        seams.append((f"back_{s}", col(C - 1, j), f"sleeve_{s}", np.stack([0 * j, Ra + j], 1)))
        seams.append((f"sleeve_{s}", col(0, rs), f"sleeve_{s}", col(Cs - 1, rs)))
    return Garment(pieces, seams)


def neckline(g):
    """The draped neck edge as one polyline from the right front, round the back, to the left front."""
    P = {p.name: p for p in g.pieces}
    f = lambda n: P[n].pos[:P[n].info["rn"] + 1, 0]
    return np.vstack([f("front_r")[::-1], f("back_r")[1:], f("back_l")[::-1][1:], f("front_l")[1:]])


def collar(form, g, stand=0.030, leaf=0.044, point=0.068, cols=97, step=0.0052, lean=0.35):
    """Stand and fall sewn to a draped neckline. Row 0 is the seam, the fold is at info['fold']."""
    k = form.k
    line = resample(neckline(g), cols)
    n = np.linalg.norm(np.diff(line, axis=0), axis=1).sum()
    u = np.linspace(-1, 1, cols)
    fall = leaf * k + (point - leaf) * k * smooth(abs(u), .62, 1.0)
    rs, rl = int(round(stand * k / step)), int(round(point * k / step))
    R = rs + rl + 1
    c = np.array([0, 0, line[:, 2].mean()])
    o = (line - c) * [1, 0, 1]
    o /= np.linalg.norm(o, axis=1, keepdims=True)
    flat, wrap = np.zeros((R, cols, 2)), np.zeros((R, cols, 3))
    up = np.array([0, 1.0, 0]) - o * lean * (1 - .6 * smooth(abs(u), .5, 1))[:, None]
    up /= np.linalg.norm(up, axis=1, keepdims=True)
    side = np.sign(u)[:, None] * np.array([1.0, 0, 0]) * smooth(abs(u), .6, 1)[:, None]
    top = line + up * stand * k
    for r in range(R):
        if r <= rs:
            f = r / rs
            flat[r] = np.stack([u * n / 2 * (1 - .02 * f), np.full(cols, -f * stand * k)], 1)
            wrap[r] = line + up * f * stand * k + o * 0.001
        else:
            f = (r - rs) / rl
            flat[r] = np.stack([u * n / 2 * (.98 + .09 * f) + np.sign(u) * .010 * k * f * smooth(abs(u), .8, 1), -stand * k - f * fall], 1)
            d = o * .60 - np.array([0, .80, 0]) + side * .35
            wrap[r] = top + o * min(.0035, f * fall.min()) + d / np.linalg.norm(d, axis=1, keepdims=True) * (f * fall)[:, None]
    pin = np.zeros((R, cols))
    pin[:2] = 1
    return Garment([Piece("collar", flat, wrap, pin=pin, info=dict(fold=rs))], [])
