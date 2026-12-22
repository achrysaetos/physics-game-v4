"""Head hair, brows and lashes as alpha cards. Strands run along u, root to tip, so u is also the highlight's tangent."""
import pickle
import numpy as np
import scipy.sparse as sp
import scipy.ndimage as nd
from scipy.spatial import cKDTree
import atlas as A
import eyes as E
import faces
import flesh as Fl
import skinpaint as K
from atlas import unit
from tailor import smooth

W, H = 512, 2048
KINDS = dict(dense=(0, 1, 2), lock=(3, 4, 5), wisp=(6, 7), brow=(8, 9), upper=(10,), lower=(11,), solid=(12,))
EDGE = np.r_[0, np.cumsum([128] * 8 + [96] * 2 + [512, 256, 64])]       # top of each band in pixels


def row(band, f):
    """Texture v of a place across a band, 0 to 1."""
    band = np.asarray(band)
    lo, hi = EDGE[band] + 3, EDGE[band + 1] - 3
    return (lo + (hi - lo) * f) / H


def drawn(kind, rng, count):
    """Strands of one band: (where across at the root, clump centre, pull into the clump, end, half width in pixels, brightness)."""
    y0 = np.sort(rng.uniform(.03, .97, count))
    if kind == "dense":
        c = rng.uniform(.1, .9, 5)
        return y0, c, rng.uniform(.0, .35, count), rng.uniform(.62, 1.0, count), rng.uniform(.6, .95, count)
    if kind == "lock":
        c = np.array([.24, .52, .78]) + rng.uniform(-.09, .09, 3)
        return y0, c, rng.uniform(.45, .97, count), 1 - .42 * rng.random(count) ** 1.6, rng.uniform(.55, .9, count)
    if kind == "wisp":
        c = rng.uniform(.2, .8, 3)
        return y0, c, rng.uniform(.0, .8, count), rng.uniform(.5, 1.0, count), rng.uniform(.5, .75, count)
    if kind == "brow":
        return y0, np.array([.3, .7]), rng.uniform(.0, .6, count), rng.uniform(.7, 1.0, count), rng.uniform(.9, 1.35, count)
    k = 40 if kind == "upper" else 24
    c = (np.arange(k) + .5) / k + rng.uniform(-.009, .009, k)
    return y0, c, rng.uniform(.1, .95, count), rng.uniform(.6, 1.0, count) if kind == "upper" else rng.uniform(.45, 1.0, count), rng.uniform(.9, 1.3, count) * (1 if kind == "upper" else .7)


COUNT = dict(dense=62, lock=44, wisp=13, brow=8, upper=118, lower=54)


def strands(path, colour, grey=0.0, seed=1, curl=0.0, density=1.0):
    """Draws the card atlas: single hairs that gather into points, colour bled outward, alpha the coverage."""
    rng = np.random.default_rng(seed)
    ss = 2
    w, h = W * ss, H * ss
    a, shade, white = (np.zeros((h, w), np.float32) for _ in range(3))
    x = np.arange(w)
    u = x / w
    for kind, bands in KINDS.items():
        if kind == "solid":
            r = slice(EDGE[bands[0]] * ss, EDGE[bands[0] + 1] * ss)
            a[r], shade[r] = 1, np.clip(nd.gaussian_filter(rng.normal(.62, 1.1, shade[r].shape), (.8, 60)), .3, 1.2)
            continue
        head = bands[0] < 8
        for b in bands:
            y0, cl, pull, end, wide = drawn(kind, rng, int(COUNT[kind] * (density if head else 1)))
            tint = rng.uniform(.82, 1.2, len(cl))
            for i in rng.permutation(len(y0)):
                j = np.argmin(abs(cl - y0[i]))
                y = y0[i] + (cl[j] + rng.normal(0, .02) - y0[i]) * pull[i] * smooth(u, .08, 1.02) ** .8
                y = y + .030 * rng.normal() * u * u * (1 if kind not in ("upper", "lower") else .25) + .008 * np.sin(u * rng.uniform(3, 8) + rng.uniform(0, 6)) * head
                if curl:
                    y = y + curl * np.sin(u * rng.uniform(22, 34) + rng.uniform(0, 6))
                begin = rng.uniform(0, .30) if head else 0          # hairs root at different depths, so no card shows a straight cut edge
                taper = np.clip((end[i] - u) / (.5 if head else .85), 0, 1) ** .55
                lum = np.clip(rng.normal(1, .22), .5, 1.6) * tint[j]
                g = float(rng.random() < grey)
                lo, hi = EDGE[b] * ss, EDGE[b + 1] * ss
                yy = lo + 6 + y * (hi - lo - 12)
                r0 = wide[i] * ss * taper
                for k in range(-3, 4):
                    r = np.round(yy).astype(int) + k
                    cov = np.clip(r0 + .5 - abs(r - yy), 0, 1) * (u < end[i]) * (u >= begin)
                    ok = (r >= lo) & (r < hi) & (cov > .03)
                    rr, xx, cc = r[ok], x[ok], cov[ok]
                    # round hairs: lit along the middle
                    l = lum * (1.08 - .30 * abs(r - yy)[ok] / ss)
                    shade[rr, xx] = shade[rr, xx] * (1 - cc) + l * cc
                    white[rr, xx] = white[rr, xx] * (1 - cc) + g * cc
                    a[rr, xx] = np.maximum(a[rr, xx], cc)
    half = lambda q: q.reshape(H, ss, W, ss).mean((1, 3))
    al = half(a)
    sh, wh = half(shade * a) / np.maximum(al, 1e-4), half(white * a) / np.maximum(al, 1e-4)
    for s in (2, 8, 30):
        g = nd.gaussian_filter(al, s)
        m = (al < .12) & (g > 1e-3)
        sh, wh = np.where(m, nd.gaussian_filter(sh * al, s) / np.maximum(g, 1e-3), sh), np.where(m, nd.gaussian_filter(wh * al, s) / np.maximum(g, 1e-3), wh)
    u = ((np.arange(W) + .5) / W)[None, :, None]
    col = np.asarray(colour) * np.clip(sh, .35, 1.7)[..., None] * (.50 + .62 * smooth(u, 0, .75))
    col = col * (1 - wh[..., None]) + np.array([.34, .33, .32]) * wh[..., None] * np.clip(sh, .6, 1.3)[..., None]
    A.save(path, np.concatenate([A.srgb(np.clip(col, 0, 1)), np.clip(al * 1.15, 0, 1)[..., None]], -1))
    return path


def cards(root, normal, grow, length, width, lift, band, rng, rows=3, droop=.35, roll=30, spread=.0, sink=.0010):
    """One bent strip per root. Returns vertices, shading normals, uv, triangles."""
    n = len(root)
    s = np.linspace(0, 1, rows + 1)
    p = root - normal * sink
    P = [p]
    d0 = unit(normal * np.sin(lift)[:, None] + grow * np.cos(lift)[:, None])
    step = (length / rows)[:, None]
    d = d0
    for k in range(rows):
        p = p + d * step
        P.append(p)
        f = droop * (k + 1) / rows
        d = unit(d + (grow - d) * f)
    P = np.stack(P, 1)
    side = unit(np.cross(d0, normal))
    a = np.radians(rng.normal(0, roll, n))[:, None]
    side = side * np.cos(a) + np.cross(d0, side) * np.sin(a)
    w = width[:, None, None] * .5 * (1 + spread * s[None, :, None])
    L, R = P - side[:, None] * w, P + side[:, None] * w
    V = np.stack([L, R], 2).reshape(-1, 3)                      # n, rows + 1, 2
    face = unit(np.cross(side[:, None] + 0 * P, np.gradient(P, axis=1)))
    face *= np.sign((face * normal[:, None]).sum(-1, keepdims=True) + 1e-9)
    N = unit(normal[:, None] * .85 + face * .22)
    N = np.repeat(N[:, :, None], 2, 2).reshape(-1, 3)
    uv = np.stack([np.broadcast_to(s[None, :, None], (n, rows + 1, 2)), row(band[:, None, None], np.arange(2)[None, None] + np.zeros((n, rows + 1, 2)))], -1)
    fl = rng.random(n) < .5
    uv[fl] = uv[fl][:, :, ::-1]
    i = np.arange(n * (rows + 1) * 2).reshape(n, rows + 1, 2)
    q = np.stack([i[:, :-1, 0], i[:, :-1, 1], i[:, 1:, 1], i[:, 1:, 0]], -1).reshape(-1, 4)
    return V, N, uv.reshape(-1, 2), np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])


def scatter(v, n, t, weight, count, rng, gap):
    """Blue-noise-ish points on triangles, denser where `weight` (per vertex) is high."""
    ar = np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1) * weight[t].mean(1)
    k = rng.choice(len(t), count * 6, p=ar / ar.sum())
    b = rng.dirichlet([1, 1, 1], len(k))
    p = (v[t[k]] * b[..., None]).sum(1)
    m = unit((n[t[k]] * b[..., None]).sum(1))
    # greedy thinning
    keep, tree = [], cKDTree(p)
    dead = np.zeros(len(p), bool)
    for i in range(len(p)):
        if not dead[i]:
            keep.append(i)
            dead[tree.query_ball_point(p[i], gap)] = True
            if len(keep) >= count:
                break
    return p[keep], m[keep]


STYLES = {
    # length on top, at the front, on the sides, at the nape (m); lift (degrees) top and sides; sweep of the front to one side;
    # cards in the undercoat, in the locks and among the loose hairs; card width; how strongly neighbours gather into locks
    "short": dict(top=.032, front=.037, side=.0125, nape=.006, lift=(25, 20), sweep=.75, count=(1700, 1500, 500), width=.0074, gather=.6),
    "crop": dict(top=.015, front=.018, side=.008, nape=.005, lift=(40, 20), sweep=.1, count=(2900, 1300, 500), width=.0056, gather=.25),
    "swept": dict(top=.055, front=.068, side=.022, nape=.016, lift=(28, 13), sweep=.9, count=(1300, 1500, 500), width=.0088, gather=.55),
    "back": dict(top=.085, front=.095, side=.080, nape=.060, lift=(10, 7), sweep=0, count=(800, 620, 140), width=.0120, gather=.5, back=True),
    "buzz": dict(top=.0065, front=.0060, side=.0035, nape=.0025, lift=(58, 50), sweep=.1, count=(3000, 0, 700), width=.0042, gather=.1),
    "thin": dict(top=.026, front=.026, side=.016, nape=.010, lift=(18, 12), sweep=.3, count=(900, 900, 700), width=.0070, gather=.4),
}


def growth(p, m, d, L, st, up, k):
    """Direction the hair grows along the scalp: out of a whorl behind the crown, the front combed to one side."""
    if st.get("back"):
        sx = 0 * p[:, 0]
        gt = np.stack([sx, sx - .15, sx - 1.0], 1)
        gs = np.where((d[:, 2] < -.03)[:, None], [[0, .25, -.6]], np.stack([sx, sx - .35, sx - 1.0], 1))
        g = gt * up[:, None] + gs * (1 - up)[:, None]
    else:
        whorl = np.array([.012 * k, L["top"], L["axis"][2] - .058 * k])
        r = p - whorl
        g = unit(r - m * (r * m).sum(1, keepdims=True))
        far = np.linalg.norm(r, axis=1)
        turn = np.radians(65) * np.exp(-far / (.045 * k)) + np.radians(9)
        g = g * np.cos(turn)[:, None] + np.cross(m, g) * np.sin(turn)[:, None]
        g[:, 0] += st["sweep"] * up * smooth(d[:, 2], -.02, .06)
        # over the ears it lies back, at the nape towards the middle
        ear = smooth(abs(p[:, 0]), .05 * k, .068 * k) * (1 - up)
        g += ear[:, None] * np.array([0, -.35, -.55])
        nape = smooth(-d[:, 2], .03, .07) * (1 - up)
        g[:, 0] -= .35 * nape * np.sign(p[:, 0]) * smooth(abs(p[:, 0]), .0, .04)
    g += np.stack([A.noise(p, 34, 5 + j, 2) for j in range(3)], 1) * .38
    return unit(g - m * (g * m).sum(1, keepdims=True))


def off_ears(v, L, k):
    """0 on the ears, which stand wider than the head above them, else 1."""
    over = abs(v[:, 1] - L["eye"][1] - .062 * k) < .006
    return 1 - smooth(abs(v[:, 0]) - abs(v[over, 0]).max(), -.001, .002) * (v[:, 1] < L["eye"][1] + .056 * k)


def head_hair(P, sk, st, rng):
    f = P.form
    L = K.landmarks(f)
    v, n, t = sk["hi"], sk["hi_n"], sk["hi_t"]
    G = K.regions(v, f)
    dens = G["scalp"] * (v[:, 1] > f.J["neck"][1] + .02)
    dens = dens * off_ears(v, L, f.k)
    if "recede" in st:
        crown = np.exp(-(((v[:, 0]) / .055) ** 2 + ((v[:, 2] - L["axis"][2] - st.get("bald_z", -.01)) / .07) ** 2)) * (n[:, 1] > .5)
        dens = dens * (1 - st["recede"] * crown)
    rim = cKDTree(v)
    scalp = (rim, v, n)
    out = []
    locks = scatter(v, n, t, np.clip(dens - .1, 0, 1), 420, rng, .0085 * f.k)[0]
    knots = cKDTree(locks)
    for kind, count, gap in zip(("dense", "lock", "wisp"), st["count"], (.0024, .0021, .003)):
        if not count:
            continue
        # the undercoat stops short of the hairline and only loose hairs reach past it
        w = np.clip(dens - {"dense": .45, "lock": .22, "wisp": .03}[kind], 0, 1) ** (.6 if kind == "wisp" else 1)
        p, m = scatter(v, n, t, w, count, rng, gap)
        d = p - L["axis"]
        up = smooth(m[:, 1], .30, .85)                      # 1 on top of the head
        low = smooth(L["eye"][1] + .02 - p[:, 1], -.02, .09)
        front = up * smooth(d[:, 2], .015, .075)
        ln = st["side"] * (1 - low) + st["nape"] * low
        ln = ln * (1 - up) + (st["top"] * (1 - front) + st["front"] * front) * up
        ln = ln * rng.uniform(.72, 1.2, len(p)) * (.45 + .55 * smooth(dens[rim.query(p)[1]], .05, .95))
        if kind == "dense":
            ln = ln * .82
        g = growth(p, m, d, L, st, up, f.k)
        # neighbours lean together into locks
        to = locks[knots.query(p)[1]] - p
        g = g + st["gather"] * to / np.maximum(ln, .012)[:, None] * (1.0 if kind == "lock" else .5) + rng.normal(0, .10 if kind != "wisp" else .28, g.shape)
        g = unit(g - m * (g * m).sum(1, keepdims=True))
        lift = np.radians(st["lift"][0] * up + st["lift"][1] * (1 - up)) * rng.uniform(.65, 1.4, len(p))
        lift *= {"dense": .75, "lock": 1.0, "wisp": 1.35}[kind]
        if not st.get("back"):
            lift = lift * (1 + .7 * front)
        if st.get("back"):
            out.append(combed(p, m, scalp, L["axis"] + np.array([0, .040, -.098]) * f.k, ln, st, kind, rng))
            continue
        rows = 3 if st["top"] > .02 and kind != "dense" else 2
        out.append(cards(p, m, g, ln, np.full(len(p), st["width"]) * rng.uniform(.75, 1.2, len(p)) * (1.15 if kind == "dense" else 1), lift,
                         rng.choice(KINDS[kind], len(p)), rng, rows=rows, droop=.8, roll=np.where(up > .5, 22, 9) if kind != "wisp" else 45, sink=.0004))
    if "bun" in st:
        out.append(bun(L["axis"] + np.array([0, .040, -.098]) * f.k, st["bun"] * f.k, rng))
    return merge(out)


def combed(p, m, scalp, knot, length, st, kind, rng, rows=5):
    """Long hair drawn back over the head to a knot: every strip keeps to the scalp and ends where the knot begins."""
    tree, v, n = scalp
    count = len(p)
    layer = {"dense": .0012, "lock": .0030, "wisp": .0042}[kind] * rng.uniform(.6, 1.5, count)
    far = np.linalg.norm(knot - p, axis=1)
    ln = np.minimum(length * 1.25, np.maximum(far - .6 * st.get("bun", 0), .012))
    P, N = [p - m * .0006], [m]
    drift = rng.normal(0, .06 if kind != "wisp" else .16, p.shape)
    q, nn = p, m
    for j in range(rows):
        g = unit(knot - q)
        g = unit(g - nn * (g * nn).sum(1, keepdims=True) + drift)
        q = q + g * (ln / rows)[:, None]
        i = tree.query(q, k=6)[1]
        nn = unit(n[i].mean(1))
        base = v[i].mean(1)
        off = ((q - base) * nn).sum(1)
        want = layer * min(1, (j + 1) / 2)
        q = q + nn * (want - off)[:, None]
        P.append(q), N.append(nn)
    P, N = np.stack(P, 1), np.stack(N, 1)
    side = unit(np.cross(np.gradient(P, axis=1), N))
    w = (st["width"] * (.8 if kind != "wisp" else .5) * rng.uniform(.7, 1.2, count))[:, None, None] * .5
    s = np.linspace(0, 1, rows + 1)
    w = w * (1 - .45 * s)[None, :, None]
    b = rng.choice(KINDS["dense" if kind == "dense" else kind], count)
    V = np.stack([P - side * w, P + side * w], 2).reshape(-1, 3)
    uv = np.stack([np.broadcast_to((.04 + .80 * s)[None, :, None], (count, rows + 1, 2)), row(b[:, None, None], np.arange(2)[None, None] + np.zeros((count, rows + 1, 2)))], -1)
    N = unit(N + .35 * unit(np.gradient(N, axis=1) + 1e-9) * rng.normal(0, .4, (count, 1, 1)))
    i = np.arange(count * (rows + 1) * 2).reshape(count, rows + 1, 2)
    f = np.stack([i[:, :-1, 0], i[:, :-1, 1], i[:, 1:, 1], i[:, 1:, 0]], -1).reshape(-1, 4)
    return V, np.repeat(N[:, :, None], 2, 2).reshape(-1, 3), uv.reshape(-1, 2), np.vstack([f[:, [0, 1, 2]], f[:, [0, 2, 3]]])


def bun(c, r, rng, count=480):
    """A knot of long hair: flat strands wound over a slightly squashed ball."""
    p = unit(rng.normal(0, 1, (count, 3)))
    axis = unit(np.array([0, .45, -1.0]))
    turn = unit(np.cross(axis, p))
    g = unit(turn + .35 * np.cross(p, turn) * np.sign(rng.normal(0, 1, (count, 1))) + rng.normal(0, .12, p.shape))
    squash = np.array([1.0, .92, .80])
    layer = rng.uniform(.93, 1.05, count)
    # each strip follows the ball for a third of a turn
    rows, s = 5, np.linspace(-.5, .5, 6)
    ln = rng.uniform(1.4, 2.4, count)
    ahead = unit(g - p * (g * p).sum(1, keepdims=True))
    P = np.stack([np.cos(q * ln)[:, None] * p + np.sin(q * ln)[:, None] * ahead for q in s], 1)
    side = unit(np.cross(np.gradient(P, axis=1), P))
    N = unit(P / squash)
    P = c + P * squash * r * layer[:, None, None]
    w = rng.uniform(.0045, .0080, count)[:, None, None]
    V = np.stack([P - side * w, P + side * w], 2).reshape(-1, 3)
    b = rng.choice(KINDS["dense"], count)
    u = np.broadcast_to(np.linspace(.12, .72, rows + 1)[None, :, None], (count, rows + 1, 2))
    uv = np.stack([u, row(b[:, None, None], np.arange(2)[None, None] + np.zeros((count, rows + 1, 2)))], -1)
    i = np.arange(count * (rows + 1) * 2).reshape(count, rows + 1, 2)
    q = np.stack([i[:, :-1, 0], i[:, :-1, 1], i[:, 1:, 1], i[:, 1:, 0]], -1).reshape(-1, 4)
    strips = V, np.repeat(N[:, :, None], 2, 2).reshape(-1, 3), uv.reshape(-1, 2), np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
    # a closed ball inside, so that light never shows between the strands
    m, n = 11, 20
    th, ph = np.meshgrid(np.linspace(0, np.pi, m), np.linspace(0, 2 * np.pi, n), indexing="ij")
    d = np.stack([np.sin(th) * np.cos(ph), np.sin(th) * np.sin(ph), np.cos(th)], -1).reshape(-1, 3)
    uv = np.stack([.1 + .6 * ph / (2 * np.pi), row(np.full(ph.shape, KINDS["solid"][0]), th / np.pi)], -1).reshape(-1, 2)
    i = np.arange(m * n).reshape(m, n)
    q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
    ball = c + d * squash * r * .95, unit(d / squash), uv, np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
    return *(np.concatenate(x) for x in zip(strips[:3], ball[:3])), np.vstack([strips[3], ball[3] + len(V)])


def beard(P, sk, rng, length=.006, count=1600, width=.0050):
    """Beard and moustache over the painted stubble. Rides on the skin like the brows, so the jaw carries it."""
    f = P.form
    L = K.landmarks(f)
    v, n, t = sk["hi"], sk["hi_n"], sk["hi_t"]
    G = K.regions(v, f)
    w = np.clip(G["beard"] - .25, 0, 1) * smooth(v[:, 1] - f.J["neck"][1], .030, .055) * np.clip(1 - 1.2 * K.lip_mask(sk), 0, 1) * off_ears(v, L, f.k)
    p, m = scatter(v, n, t, w, count, rng, .0016)
    d = p - L["axis"]
    lip = np.exp(-((p[:, 1] - L["mouth"][1] - .012) / .010) ** 2) * (d[:, 2] > .06)
    g = np.stack([np.sign(p[:, 0]) * (.25 + 1.1 * lip) * smooth(abs(p[:, 0]), 0, .006), -np.ones(len(p)), .15 * np.ones(len(p))], 1) + rng.normal(0, .22, p.shape)
    g = unit(g - m * (g * m).sum(1, keepdims=True))
    ln = length * rng.uniform(.6, 1.25, len(p)) * (.45 + .55 * smooth(G["beard"][cKDTree(v).query(p)[1]], .3, .95)) * (1 - .35 * lip)
    mix = rng.random(len(p))
    band = np.where(mix < .55, rng.choice(KINDS["dense"], len(p)), np.where(mix < .85, rng.choice(KINDS["lock"], len(p)), rng.choice(KINDS["wisp"], len(p))))
    return cards(p, m, g, ln, width * rng.uniform(.7, 1.2, len(p)), np.radians(rng.uniform(14, 34, len(p))), band, rng, rows=2, droop=.6, roll=16, sink=.0003)


def brows(P, sk, rng, count=300, thick=1.0, length=.0088):
    """Short cards along the brow ridge, combed up at the inner end and outward along the tail."""
    f, k = P.form, P.form.k
    v, n = sk["hi"], sk["hi_n"]
    front = np.flatnonzero((v[:, 2] > f.eyes[0, 2] - .03) & (n[:, 2] > .1) & (v[:, 1] > f.eyes[0, 1]) & (v[:, 1] < f.eyes[0, 1] + .06))
    tree = cKDTree(v[front][:, :2])
    out = []
    for s, e in enumerate(f.eyes):
        sg = 1 if s == 0 else -1
        a = rng.uniform(0, 1, count) ** .9
        ex, ey = abs(e[0]), e[1]
        x = np.interp(a, [0, .35, .7, 1], [ex - .0165 * k, ex - .003 * k, ex + .0135 * k, ex + .0255 * k])
        y = np.interp(a, [0, .35, .7, 1], [.0165, .0200, .0215, .0150]) * k + ey
        half = np.interp(a, [0, .2, .6, 1], [.0036, .0044, .0032, .0008]) * thick
        y = y + rng.uniform(-1, 1, count) * half
        i = front[tree.query(np.stack([sg * x, y], 1))[1]]
        p, m = v[i], n[i]
        g = np.stack([sg * np.interp(a, [0, .25, 1], [.15, .8, 1.0]), np.interp(a, [0, .25, .6, 1], [1.0, .55, .05, -.45]), 0 * a], 1)
        g += rng.normal(0, .16, g.shape)
        g = unit(g - m * (g * m).sum(1, keepdims=True))
        out.append(cards(p, m, g, length * rng.uniform(.75, 1.15, count), np.full(count, .0026), np.radians(rng.uniform(6, 18, count)), rng.choice(KINDS["brow"], count), rng, rows=2, roll=14, sink=.0002))
    return out


def lashes(P, upper=.0082, lower=.0048):
    """One curved strip per lid, rooted on the margin. Also returns each vertex's body vertex for the lid morph."""
    f, out, src = P.form, [], []
    for s in "lr":
        ring = E.lid_rings()[s]
        c, r = f.F["balls"][s]
        half = len(ring) // 2
        for ids, L, sg, band in ((ring[:half + 1], upper, 1, 10), (np.r_[ring[half:], ring[:1]], lower, -1, 11)):
            p = f.v[ids]
            m = unit(p - c)
            n = len(ids)
            a = np.linspace(0, 1, n)
            ln = L * (.55 + .45 * np.sin(np.pi * np.clip(a * .9 + .05, 0, 1)))
            out_ = unit(m + np.array([0, .05 * sg, .35]))
            u = np.array([0, float(sg), 0])
            P_ = np.stack([p + m * .0002, p + (out_ * .55 + u * .02) * ln[:, None], p + (out_ * .86 + u * .28) * ln[:, None], p + (out_ * .98 + u * .62) * ln[:, None]], 1)
            N = np.repeat(unit(m + u * .6)[:, None], 4, 1)
            uv = np.stack([np.broadcast_to([0, .4, .72, 1.0], (n, 4)), np.repeat(row(band, a)[:, None], 4, 1)], -1)
            i = np.arange(n * 4).reshape(n, 4)
            q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
            out.append((P_.reshape(-1, 3), N.reshape(-1, 3), uv.reshape(-1, 2), np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])))
            src.append(np.repeat(ids, 4))
    return out, np.concatenate(src)


def merge(parts):
    V, N, U, T, off = [], [], [], [], 0
    for v, n, u, t in parts:
        V.append(v), N.append(n), U.append(u), T.append(t + off)
        off += len(v)
    return np.vstack(V), np.vstack(N), np.vstack(U), np.vstack(T)


def build(P):
    import weights as Wt
    import body as B
    lk = P.look["hair"]
    rng = np.random.default_rng(lk.get("seed", 11))
    sk = pickle.load(open(f"{P.dir}/flesh.pkl", "rb"))
    img = strands(f"{P.dir}/hair.png", lk["colour"], lk.get("grey", 0), lk.get("seed", 11), lk.get("curl", 0))
    head = np.zeros(len(Wt.JOINTS))
    head[Wt.IX["head"]] = 1
    base = dict(material="hair", images=dict(color=img), rough=lk.get("rough", .5), alpha="MASK", double=True, cutoff=.4)
    out = []
    if lk.get("style"):
        st = STYLES[lk["style"]] | lk.get("tune", {})
        v, n, u, t = head_hair(P, sk, st, rng)
        out.append(dict(name="hair", v=v, n=n, uv=u, t=t, W=np.tile(head, (len(v), 1)), **base))
    br = merge(brows(P, sk, rng, **lk.get("brows", {})) + ([beard(P, sk, rng, **lk["beard"])] if "beard" in lk else []))
    la, src = lashes(P)
    la = merge(la)
    v, n, u, t = merge([br, la])
    # brows ride on the nearest skin, lashes on the lid margin itself
    skin = P.get("skin")[0]
    near = cKDTree(skin["v"]).query(br[0])[1]
    every = np.arange(len(P.form.v))
    morph = {}
    for name in faces.UNITS:
        d = faces.shaped(name, P.form.v, sp.identity(len(every), format="csr"), every, P.form) - P.form.v
        p, q = skin["morph"][name]
        morph[name] = np.vstack([p[near], d[src]]), np.vstack([q[near], 0 * d[src]])
    out.append(dict(name="brows", v=v, n=n, uv=u, t=t, W=np.tile(head, (len(v), 1)), morph=morph, **base))
    print(f"hair {sum(len(d['t']) for d in out)} triangles", flush=True)
    return out
