"""Soft armour vest over a finished shirt: front and back panels, side straps and shoulder straps on one smooth form."""
import numpy as np
import scipy.ndimage as nd
from scipy.spatial import cKDTree
import atlas as A
import clothes as Cl
import clothpaint as C
import layers
import sheets as S
import tailor as T
from atlas import unit
from tailor import smooth

COLS = 256
STRAP, HALF = .094, .027        # middle of a shoulder strap from the spine, and half its width, for a neck of standard height


class Form:
    """The clothed trunk with its hollows bridged, as (round the body, height) and as (over the shoulder, x)."""

    def __init__(self, form, shirt):
        self.k, self.y1 = form.k, form.J["neck"][1]
        P = np.vstack([p.pos.reshape(-1, 3) for p in shirt.pieces if p.name.startswith(("front", "back"))])
        self.y0 = form.J["pelvis"][1] + .10 * self.k
        self.ys = np.arange(self.y0, self.y1 - .02 * self.k, .010)
        rings = []
        for y in self.ys:
            q = P[abs(P[:, 1] - y) < .014]
            q = np.vstack([q, q * [-1, 1, 1]])[:, [0, 2]]
            h = T.hull2(q)
            c = np.array([0, .5 * (h[:, 1].min() + h[:, 1].max())])
            a = np.arctan2(h[:, 0], h[:, 1] - c[1])
            h = h[np.argsort(a)]
            h = T.resample(h, 4 * COLS, closed=True)
            i = np.argmin(abs(h[:, 0]) - 1e3 * (h[:, 1] > c[1]))
            rings.append(T.resample(np.roll(h, -i, 0), COLS, closed=True))
        R = np.array(rings)
        if R[0, COLS // 4, 0] < 0:
            R = np.concatenate([R[:, :1], R[:, :0:-1]], 1)
        # the side straps pull in the cloth that bags out under the arm
        waist = abs(self.ys - self.y1 + .40 * self.k) < .02
        taut = R[waist].mean(0) * [1.03, 1]
        arm = (abs(np.sin(np.arange(COLS) / COLS * 2 * np.pi)) ** 3)[None, :, None] * smooth(self.ys - self.y1, -.42 * self.k, -.36 * self.k)[:, None, None]
        R = np.where(abs(R) > abs(taut), R + (taut - R) * arm * [1, 0], R)
        R = nd.gaussian_filter1d(nd.gaussian_filter1d(R, 2.0, axis=0, mode="nearest"), 3, axis=1, mode="wrap")
        self.R = R
        self.L = np.linalg.norm(np.diff(np.concatenate([R, R[:, :1]], 1), axis=1), axis=-1).sum(1)
        # over the shoulders: the outline seen from the side, for a few distances from the neck
        self.cy, self.xs = self.y1 - .16 * self.k, np.linspace(.055, .130, 7) * self.k
        self.phi = np.linspace(-.35, np.pi + .35, 121)
        arcs = []
        for x in self.xs:
            q = P[(abs(abs(P[:, 0]) - x) < .010) & (P[:, 1] > self.cy - .10 * self.k)][:, [2, 1]]
            self.cz = q[:, 0].mean() if not arcs else self.cz
            h = T.hull2(q) - [self.cz, self.cy]
            u = np.stack([np.cos(self.phi), np.sin(self.phi)], 1)
            e = np.roll(h, -1, 0) - h
            m = np.stack([e[:, 1], -e[:, 0]], 1)
            m *= np.sign((m * h).sum(1, keepdims=True))
            m = unit(m)
            arcs.append(((m * h).sum(1)[None] / np.maximum(u @ m.T, 1e-3)).min(1))
        self.arc = nd.gaussian_filter(np.array(arcs), (.8, 2.5), mode="nearest")

    def round(self, xy):
        """xy: metres along the ring from the middle of the chest (+ to the left), height above the neck joint."""
        r = np.clip((xy[..., 1] + self.y1 - self.ys[0]) / .010, 0, len(self.ys) - 1)
        L = np.interp(r, np.arange(len(self.ys)), self.L)
        c = xy[..., 0] / L * COLS
        at = lambda c, r: np.stack([nd.map_coordinates(np.pad(self.R[..., j], ((0, 0), (0, 4)), mode="wrap"), [r, c % COLS], order=1, mode="nearest") for j in (0, 1)], -1)
        p = at(c, r)
        P = np.stack([p[..., 0], xy[..., 1] + self.y1, p[..., 1]], -1)
        du, dv = at(c + 1.5, r) - at(c - 1.5, r), at(c, np.clip(r + 1, 0, len(self.ys) - 1)) - at(c, np.clip(r - 1, 0, len(self.ys) - 1))
        tu = np.stack([du[..., 0], 0 * r, du[..., 1]], -1)
        tv = np.stack([dv[..., 0], np.full(r.shape, .02), dv[..., 1]], -1)
        n = unit(np.cross(tv, tu))
        o = unit(P - [0, 0, self.R[..., 1].mean()]) * [1, 0, 1]
        return P, n * np.sign((n * o).sum(-1, keepdims=True))

    def over(self, side):
        """Surface for strap coordinates: metres from the strap's middle, angle over the shoulder in units of .1 rad."""
        def f(xy):
            x = np.clip(xy[..., 0] + STRAP * self.k, self.xs[0], self.xs[-1])
            a = -xy[..., 1] * 10
            i, j = (x - self.xs[0]) / (self.xs[1] - self.xs[0]), (a - self.phi[0]) / (self.phi[1] - self.phi[0])
            at = lambda i, j: nd.map_coordinates(self.arc, [np.clip(i, 0, 6), np.clip(j, 0, 120)], order=1, mode="nearest")
            r = at(i, j)
            pt = lambda x, a, r: np.stack([x, self.cy + r * np.sin(a), self.cz + r * np.cos(a)], -1)
            P = pt(x, a, r)
            h = self.phi[1] - self.phi[0]
            ta = pt(x, a + h, at(i, j + 1)) - pt(x, a - h, at(i, j - 1))
            tx = np.stack([np.ones_like(x), 0 * x, 0 * x], -1)
            n = unit(np.cross(ta, tx))
            o = P - [0, self.cy, self.cz]
            n = n * np.sign((n * o).sum(-1, keepdims=True))
            return P * [side, 1, 1], n * [side, 1, 1]
        return f


def panel(top, scoop, neck, low, k, step=.006):
    """Pattern grid of one panel: straight sides, arm scoops, a dipped neckline. Heights are from the neck joint."""
    ys = np.arange(low, top + 1e-6, step)[::-1] * k
    arm = -.235 * k
    half = np.where(ys < arm, .172 * k, (.172 - scoop * smooth(ys, arm, arm + .10 * k)) * k)
    u = np.linspace(-1, 1, 65)
    x = half[:, None] * u
    dip = neck * k * np.sqrt(np.clip(1 - (u / .56) ** 2, 0, 1))
    fall = smooth(-ys, -top * k, -(top - .12) * k)
    y = ys[:, None] - dip * (1 - fall)[:, None]
    # rounded lower corners
    y = y + .030 * k * np.clip((abs(u) - .80) / .20, 0, 1) ** 2 * smooth(-ys, -(low + .08) * k, -low * k)[:, None]
    return np.stack([x, y], -1)


def strap_top(a):
    """Height of a strap's outer face over the shirt, by angle over the shoulder: its ends lie on the panels."""
    return .0085 + .0165 * smooth(abs(a - 1.52), .62, .95)


def turn_out(collar, form, shirt, fold):
    """Lays the falling half of a shirt collar over the shoulder straps."""
    F, k = Form(form, shirt), form.k
    p = collar.pos
    x, a = abs(p[..., 0]), np.arctan2(p[..., 1] - F.cy, p[..., 2] - F.cz)
    r = np.hypot(p[..., 1] - F.cy, p[..., 2] - F.cz)
    on, _ = F.over(1)(np.stack([x - STRAP * k, -a / 10], -1))
    rest = np.hypot(on[..., 1] - F.cy, on[..., 2] - F.cz) + strap_top(a) + .0035
    fall = smooth(-collar.flat[..., 1], fold, fold + .014)
    inner = (STRAP - HALF) * k
    lift = np.clip(rest - r, 0, None) * fall * smooth(x, inner - .012, inner) * (p[..., 1] > F.cy)
    lift = np.maximum(lift, nd.gaussian_filter(nd.maximum_filter(lift, 9), 5))
    out = np.stack([0 * a, np.sin(a), np.cos(a)], -1)
    face = lambda q: unit(np.cross(np.gradient(q, axis=1), np.gradient(q, axis=0)))
    q = p + out * lift[..., None]
    turn = nd.gaussian_filter(face(q) - face(p), (1.5, 1.5, 0))
    sign = np.sign((face(p) * collar.nrm).sum(-1, keepdims=True))
    collar.pos, collar.nrm = q.astype(p.dtype), unit(collar.nrm + turn * sign).astype(p.dtype)


def sheets(form, shirt):
    F, k = Form(form, shirt), form.k
    out = []
    # side straps first, then the panels that close over them
    ys = np.arange(-.412, -.258, .007)[::-1] * k
    half = float(np.interp((ys.mean() + F.y1 - F.ys[0]) / .01, np.arange(len(F.ys)), F.L)) / 2
    for s, sg in (("l", 1), ("r", -1)):
        x = np.linspace(.125 * k, half - .125 * k, 45) * sg
        xy = np.stack(np.meshgrid(x, ys), -1)
        out.append(S.patch(f"side_{s}", "side", F.round, xy, .0085, "vest", (4, 4), rim=.002))
    for name, args in (("front", dict(top=-.085, scoop=.058, neck=.034, low=-.425)), ("back", dict(top=-.030, scoop=.052, neck=.022, low=-.430))):
        xy = panel(k=k, **args)
        at = F.round if name == "front" else (lambda q: F.round(np.stack([q[..., 0] + np.interp(q[..., 1] + F.y1, F.ys, F.L) / 2, q[..., 1]], -1)))
        u = np.linspace(-1, 1, xy.shape[1])
        v = np.linspace(0, 1, xy.shape[0])[:, None]
        edge = np.minimum((1 - abs(u))[None] * .16, np.minimum(v, 1 - v) * .42)
        out.append(S.patch(f"panel_{name}", "panel", at, xy, .0125 + .0085 * smooth(edge, 0, .022), "vest", (4, 4), rim=.003))
    for s, sg in (("l", 1), ("r", -1)):
        a = np.linspace(.30, 2.78, 56)
        half = HALF * k * (1 + .12 * smooth(abs(a - 1.5), .8, 1.3))
        xy = np.stack([half[:, None] * np.linspace(-1, 1, 13) * sg, np.repeat(-a[:, None] / 10, 13, 1)], -1)
        st = S.patch(f"strap_{s}", "strap", F.over(sg), xy, strap_top(a)[:, None], "vest", (4, 3), rim=.002)
        r = np.linalg.norm(st.pos[:, 7] - [sg * STRAP * k, F.cy, F.cz], axis=1).mean()
        st.flat = st.flat * [1, 10 * r]
        st.edge = S.edges_of(st.flat) - .0012
        out.append(st)
    return out


def paint(c, dye=(.020, .021, .023), webbing=(.026, .027, .029), dirt=.3, seed=3):
    """Coarse nylon with bound edges, rows of webbing on the lower front and back, hook-and-loop on the chest and straps."""
    dl, dr, dt, db = np.moveaxis(c.edge, -1, 0)
    x, y = c.flat[..., 0], c.flat[..., 1]
    q = np.stack([x, y, c.id * .37], -1)
    out = 1 - c.inner
    lum = np.clip(c.tile("rough_linen", .16).mean(-1), .5, 1.6)
    e = np.minimum(np.minimum(dl, dr), np.minimum(dt, db))
    al = np.where(np.minimum(dl, dr) < np.minimum(dt, db), dt, dl)
    pan, side, strap = (c.of(n).astype(np.float32) for n in ("panel", "side", "strap"))
    col = np.asarray(dye) * (lum ** .8 * (1 + .10 * A.noise(q, 9, seed, 4)))[..., None]
    c.height += .00010 * (lum - 1) + .0022 * A.noise(q, 11, seed + 1, 2) * pan * smooth(e, .01, .05)
    # binding tape round the panels
    tape = pan * smooth(.0125 - e, -.0004, .0004)
    c.height += .0008 * tape - .0006 * np.exp(-((e - .0130) / .0010) ** 2) * pan
    weave = np.sin((al + .5 * e) / .0011 * 2 * np.pi)
    col = col * (1 - tape)[..., None] + np.asarray(webbing) * (1 + .10 * weave)[..., None] * tape[..., None]
    c.height += .00008 * weave * tape
    # webbing: 25 mm bands every 38 mm, tacked down every 38 mm so loops stand between
    yb = (y + 10.0) % .038
    zone = pan * smooth(e, .020, .0208) * (y < -.275)
    web = zone * smooth(.0125 - abs(yb - .019), -.0003, .0003)
    tack = np.exp(-((((x + 10.019) % .038) - .019) / .0016) ** 2)
    c.height += web * (.0013 + .0011 * (1 - tack))
    rib = np.sin(x / .0013 * 2 * np.pi)
    col = col * (1 - web)[..., None] + np.asarray(webbing) * (1 + .12 * rib)[..., None] * web[..., None]
    c.height += .00006 * rib * web
    col *= (1 - .55 * zone * np.exp(-((abs(yb - .019) - .0132) / .0010) ** 2))[..., None]
    # loop fields for name tapes and the strap closures
    fuzz = A.noise(q, 900, seed + 5, 2)
    front = c.of("panel_front")
    loop = np.maximum(front * smooth(.0275 - abs(y + .205), -.0006, .0006) * smooth(.088 - abs(x), -.0006, .0006),
                      strap * smooth(.050 - np.minimum(dt, db), -.0006, .0006) * smooth(e, .004, .0046))
    col = col * (1 - loop)[..., None] + np.asarray(dye) * .72 * (1 + .25 * fuzz)[..., None] * loop[..., None]
    c.height += loop * (.0009 + .00016 * fuzz)
    c.color = col.astype(np.float32)
    c.rough[:] = .80 + .12 * loop
    thread = np.asarray(webbing) * 1.9
    for d, a, w in ((e - .0095, al, pan), (e - .0045, al, strap + side), (abs(abs(y + .205) - .0275) + .0016, x, front * (abs(x) < .088))):
        c.stitch(d, a, w * out, thread, pitch=.0032, width=.0006, lift=.00016)
    c.stitch(((x + 10.019) % .038) - .019, yb, web * (abs(yb - .019) < .0105), thread, pitch=.0024, width=.0007, lift=.0002)
    pale = np.exp(-(e / .0018) ** 2) * (pan + side + strap)
    c.color = c.color * (1 + .8 * pale * np.clip(A.noise(q, 60, seed + 6, 3) + .3, 0, 1))[..., None]
    wipe = c.wiped(seed + 8) * .6
    c.dust(dirt * (wipe * (.4 + .6 * smooth(-y, .15, .5)) + .4 * pale) * out, (.34, .31, .27))
    return c


def carry(P, v, t, top, rounds=60):
    """Weights: what the shirt beneath does, evened out as a stiff panel would."""
    import weights as Wt
    d, i = cKDTree(top["v"]).query(v, k=8)
    W = (top["W"][i] * (1 / np.maximum(d, 1e-3))[..., None]).sum(1)
    keep = [Wt.IX[n] for n in ("pelvis", "abdomen", "thorax", "chest", "clav_l", "clav_r", "neck")]
    m = np.zeros(W.shape[1])
    m[keep] = 1
    W = W * m
    W[:, Wt.IX["chest"]] += 1e-6
    return Wt.relax(v, t, W / W.sum(1, keepdims=True), rounds)


def build(P, shirt, top, around, **paint_kw):
    """The finished vest as a mesh part, and what it hides of the shirt: (part, fold share of each shirt vertex, shirt triangles kept)."""
    sh = sheets(P.form, shirt)
    groups = [[s] for s in sh]
    width = Cl.pack(groups, .008)
    low = S.low(sh, width)
    c = C.Canvas(sh, width, P.ambient(sh, around + [(low["v"], low["t"])]), 1024)
    paint(c, **paint_kw)
    d = C.finish(c, low)
    m = d["mesh"]
    part = dict(name="vest", material="cloth_vest", v=m["P"], n=m["N"], uv=m["UV"], t=m["T"], W=carry(P, m["P"], m["T"], top), images=P.images("vest", d), extras=dict(sheen=.10))
    print(f"vest: {len(m['T'])} triangles, {width / c.size * 1e3:.2f} mm a pixel", flush=True)
    return part, *layers.hidden(top, part)
