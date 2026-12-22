"""Head hair, brows and lashes as alpha cards. Strands run along u, root to tip, so u is also the highlight's tangent."""
import pickle
import numpy as np
import scipy.ndimage as nd
from scipy.spatial import cKDTree
import atlas as A
import eyes as E
import flesh as Fl
import skinpaint as K
from atlas import unit
from tailor import smooth

BANDS = 12          # 0-7 head hair, 8-9 brows, 10 upper lashes, 11 lower lashes
SIZE = 1024


def strands(path, colour, grey=0.0, seed=1, curl=0.0, density=1.0):
    """Draws the card atlas: colour bled outward, alpha the coverage."""
    rng = np.random.default_rng(seed)
    ss = 2
    W, H = SIZE * ss, SIZE * ss
    bh = H // BANDS
    a, shade = np.zeros((H, W), np.float32), np.zeros((H, W), np.float32)
    white = np.zeros((H, W), np.float32)
    x = np.arange(W)
    for b in range(BANDS):
        head = b < 8
        n = int((165 if head else 34 if b < 10 else 40 if b == 10 else 20) * density)
        cl = rng.uniform(.18, .82, 3 + b % 3)
        for i in range(n):
            y0 = rng.uniform(.02, .98)
            c = cl[np.argmin(abs(cl - y0))]
            pull = rng.uniform(.0, .42) if head else rng.uniform(0, .25)
            u = x / W
            end = rng.uniform(.45, .99) if head else rng.uniform(.5, .98)
            if b >= 10:
                # lashes lean together into small points
                k = 13 if b == 10 else 9
                c = (np.floor(y0 * k) + .5) / k
                pull, end = .8, rng.uniform(.55, .97)
            y = y0 + (c - y0) * pull * u**1.4 + .020 * np.sin(u * rng.uniform(3, 9) + rng.uniform(0, 6)) * rng.uniform(0, 1)
            if curl:
                y = y + curl * np.sin(u * rng.uniform(22, 34) + rng.uniform(0, 6))
            w = (rng.uniform(.7, 1.25) if head else rng.uniform(.9, 1.5) if b != 11 else rng.uniform(.6, 1.0)) * ss * .62
            taper = np.clip((end - u) / (.45 if head else .75), 0, 1) ** .6
            lum = rng.uniform(.55, 1.45)
            g = rng.random() < grey
            m = u < end
            yy = b * bh + 3 + y * (bh - 6)
            for k in range(-3, 4):
                r = np.round(yy).astype(int) + k
                cov = np.clip(w * taper + .5 - abs(r - yy), 0, 1) * m
                ok = (r >= b * bh) & (r < (b + 1) * bh)
                rr, xx, cc = r[ok], x[ok], cov[ok]
                over = cc > .05
                rr, xx, cc = rr[over], xx[over], cc[over]
                shade[rr, xx] = shade[rr, xx] * (1 - cc) + lum * cc
                white[rr, xx] = white[rr, xx] * (1 - cc) + g * cc
                a[rr, xx] = np.maximum(a[rr, xx], cc)
    def half(q):
        return q.reshape(SIZE, ss, SIZE, ss).mean((1, 3))
    al = half(a)
    sh, wh = half(shade * a) / np.maximum(al, 1e-4), half(white * a) / np.maximum(al, 1e-4)
    blur = lambda q: nd.gaussian_filter(q * al, 3) / np.maximum(nd.gaussian_filter(al, 3), 1e-4)
    m = al < .15
    sh, wh = np.where(m, np.where(blur(sh) > 0, blur(sh), 1), sh), np.where(m, blur(wh), wh)
    u = np.linspace(0, 1, SIZE)[None, :, None]
    col = np.asarray(colour) * np.clip(sh, .3, 1.6)[..., None] * (.55 + .60 * smooth(u, 0, .7))
    col = col * (1 - wh[..., None]) + np.array([.38, .37, .36]) * wh[..., None] * np.clip(sh, .6, 1.3)[..., None]
    A.save(path, np.concatenate([A.srgb(np.clip(col, 0, 1)), np.clip(al * 1.25, 0, 1)[..., None]], -1))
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
    N = unit(normal[:, None] * .75 + face * .45)
    N = np.repeat(N[:, :, None], 2, 2).reshape(-1, 3)
    b = band[:, None, None]
    uv = np.stack([np.broadcast_to(s[None, :, None], (n, rows + 1, 2)), (b + np.where(np.arange(2)[None, None] == 0, .04, .96) + np.zeros((n, rows + 1, 2))) / BANDS], -1)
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
    # length on top, at the front, on the sides, at the nape (m); lift (degrees) top and sides; sweep of the top to one side
    "short": dict(top=.032, front=.036, side=.0115, nape=.006, lift=(30, 17), sweep=.55, count=2500, width=.0110),
    "crop": dict(top=.017, front=.020, side=.009, nape=.006, lift=(38, 18), sweep=.1, count=3200, width=.0080),
    "swept": dict(top=.055, front=.068, side=.022, nape=.016, lift=(26, 12), sweep=.7, count=2600, width=.0115),
    "back": dict(top=.085, front=.095, side=.075, nape=.060, lift=(10, 7), sweep=0, count=2300, width=.0140, back=True),
    "thin": dict(top=.026, front=.026, side=.016, nape=.010, lift=(18, 12), sweep=.3, count=2300, width=.0085),
}


def head_hair(P, sk, st, rng):
    f = P.form
    L = K.landmarks(f)
    v, n, t = sk["hi"], sk["hi_n"], sk["hi_t"]
    G = K.regions(v, f)
    w = np.clip(G["scalp"] - .12, 0, 1) * (v[:, 1] > f.J["neck"][1] + .02)
    if "recede" in st:
        crown = np.exp(-(((v[:, 0]) / .055) ** 2 + ((v[:, 2] - L["axis"][2] - st.get("bald_z", -.01)) / .07) ** 2)) * (n[:, 1] > .5)
        w = w * (1 - st["recede"] * crown)
    p, m = scatter(v, n, t, w, st["count"], rng, .0021)
    d = p - L["axis"]
    az = np.degrees(np.arctan2(abs(p[:, 0]), d[:, 2]))
    up = smooth(m[:, 1], .35, .85)                      # 1 on top of the head
    low = smooth(L["eye"][1] + .02 - p[:, 1], -.02, .09)
    front = up * smooth(d[:, 2], .015, .075)
    ln = st["side"] * (1 - low) + st["nape"] * low
    ln = ln * (1 - up) + (st["top"] * (1 - front) + st["front"] * front) * up
    ln = ln * rng.uniform(.72, 1.18, len(p)) * (1 - .30 * smooth(.95 - G_at(G, v, p), 0, .8))
    # growth: out of a whorl at the crown, forward on top, down and back on the sides
    jit = rng.normal(0, .20, (len(p), 3))
    sx = np.sign(p[:, 0])
    wob = np.stack([A.noise(p, 38, 5 + k, 2) for k in range(3)], 1) * .55
    if st.get("back"):
        gt = np.tile([0, -.15, -1.0], (len(p), 1))
        gs = np.stack([0 * sx, np.full(len(p), -.35), np.full(len(p), -1.0)], 1)
        gs = np.where((d[:, 2] < -.03)[:, None], [[0, .25, -.6]], gs)
    else:
        gt = np.stack([np.full(len(p), st["sweep"]), 0 * sx, 1.0 - .9 * smooth(-d[:, 2], .02, .07)], 1)
        gs = np.stack([.0 * sx, np.full(len(p), -1.0), -.45 * smooth(az, 60, 100) * (1 - smooth(az, 140, 165))], 1)
    g = gt * up[:, None] + gs * (1 - up)[:, None] + jit + wob
    g = unit(g - m * (g * m).sum(1, keepdims=True))
    lift = np.radians(st["lift"][0] * up + st["lift"][1] * (1 - up)) * rng.uniform(.6, 1.5, len(p))
    if not st.get("back"):
        # hair at the front hairline stands up and falls to the side
        lift = lift * (1 + .7 * front)
    return cards(p, m, g, ln, np.full(len(p), st["width"]) * rng.uniform(.75, 1.2, len(p)), lift, rng.integers(0, 8, len(p)), rng,
                 rows=2 if st["top"] < .03 else 3, droop=.5)


def G_at(G, v, p):
    return G["scalp"][cKDTree(v).query(p)[1]]


def brows(P, sk, rng, count=110, thick=1.0, length=.0085):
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
        half = np.interp(a, [0, .2, .6, 1], [.0032, .0042, .0032, .0010]) * thick
        y = y + rng.uniform(-1, 1, count) * half
        i = front[tree.query(np.stack([sg * x, y], 1))[1]]
        p, m = v[i], n[i]
        g = np.stack([sg * np.interp(a, [0, .25, 1], [.15, .8, 1.0]), np.interp(a, [0, .25, .6, 1], [1.0, .55, .05, -.45]), 0 * a], 1)
        g += rng.normal(0, .16, g.shape)
        g = unit(g - m * (g * m).sum(1, keepdims=True))
        out.append(cards(p, m, g, length * rng.uniform(.75, 1.15, count), np.full(count, .0042), np.radians(rng.uniform(8, 20, count)), rng.integers(8, 10, count), rng, rows=1, roll=8, sink=.0002))
    return out


def lashes(P, upper=.0085, lower=.0040):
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
            uv = np.stack([np.broadcast_to([0, .4, .72, 1.0], (n, 4)), np.repeat(((band + .03 + .94 * a) / BANDS)[:, None], 4, 1)], -1)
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
    br = merge(brows(P, sk, rng, **lk.get("brows", {})))
    la, src = lashes(P)
    la = merge(la)
    v, n, u, t = merge([br, la])
    # brows ride on the nearest skin, lashes on the lid margin itself
    skin = P.get("skin")[0]
    near = cKDTree(skin["v"]).query(br[0])[1]
    F = P.form.F
    morph = {}
    for name, units in Fl.MORPHS.items():
        to = P.form.v + B.offsets(units, len(F["v"]))[:B.N_BODY] * P.form.k
        d = E.clear_lids(to, P.form.v, F["balls"]) - P.form.v
        morph[name] = np.vstack([skin["morph"][name][near], d[src]])
    out.append(dict(name="brows", v=v, n=n, uv=u, t=t, W=np.tile(head, (len(v), 1)), morph=morph, **base))
    print(f"hair {sum(len(d['t']) for d in out)} triangles", flush=True)
    return out
