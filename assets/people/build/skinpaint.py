"""Skin textures in the atlas: photographic MakeHuman diffuse underneath, pores, creases, stubble, veins and dirt on top."""
import numpy as np
import scipy.ndimage as nd
import atlas as A
import flesh as Fl
from tailor import smooth

MASKS = Fl.B.MH + "/textures/mpfb_%s.jpg"


def landmarks(form):
    v = form.v
    e = form.eyes.mean(0)
    J = form.J
    # lip centre through the painted lip mask, sampled at each body corner
    mask = A.load(MASKS % "lips")[..., 0]
    uv = Fl.VT[Fl.QUV].reshape(-1, 2)
    on = A.sample(mask, uv[:, 0] * mask.shape[1], uv[:, 1] * mask.shape[0]) > .5
    lip = v[np.unique(Fl.Q.reshape(-1)[on])]
    front = lip[lip[:, 2] > np.median(lip[:, 2])]
    m = np.array([0, front[:, 1].mean(), 0])
    face = v[(abs(v[:, 0]) < .012) & (v[:, 2] > e[2] - .01) & (form.W["head"] > .9)]
    chin = face[face[:, 1] < m[1] - .025]
    chin_y = chin[np.argmax(chin[:, 2]), 1]
    return dict(eye=e, mouth=np.array([0, m[1], 0]), chin=chin_y, axis=np.array([0, J["head"][1], J["head"][2] + .012]), top=form.tips["head"][1])


def regions(p, form):
    """Soft masks from rest-pose position: beard, scalp hair, knuckles, finger ends and so on."""
    L = landmarks(form)
    k = form.k
    d = p - L["axis"]
    az = np.degrees(np.arctan2(abs(p[..., 0]), d[..., 2]))          # 0 at the nose, 90 at the ear
    up = (p[..., 1] - L["mouth"][1]) / (L["eye"][1] - L["mouth"][1])   # 0 mouth, 1 eyes
    top = np.interp(az, [0, 10, 18, 30, 45, 62, 74, 84], [.42, .40, .26, -.02, .10, .28, .80, 1.05])
    low = np.interp(az, [0, 40, 70, 90], [-1.25, -1.15, -.70, .1])
    n = A.noise(p, 90, 5, 3)
    beard = smooth(top - up + n * .05, -.06, .10) * smooth(up - low + n * .10, -.15, .22) * smooth(93 - az, 0, 8)
    line = np.interp(az, [0, 16, 30, 44, 58, 68, 76, 88, 100, 125, 150, 180],
                     [2.18, 2.16, 2.26, 2.12, 1.72, 1.50, .98, 1.32, .92, .20, -.42, -.52])
    scalp = smooth(up - line + n * .07, -.05, .10)
    return dict(az=az, up=up, beard=beard, scalp=scalp)


def paint(form, skin, tex, tone=None, beard=0.55, hair=(0.10, 0.07, 0.05), dirt=0.35, age=0.4, size=Fl.RES, freckle=0.0, scalp_dark=0.8, seed=1):
    """Returns base colour (sRGB), tangent-space-ready height in metres, roughness, and the raster it was painted on."""
    t = skin["hi_t"]
    attrs = np.concatenate([skin["hi"][t], skin["hi_n"][t], skin["hi_mh"]], -1)
    R, mask = A.raster(skin["hi_uv"], attrs, size)
    R = A.grow(R, mask, 12)
    p, n, mh = R[..., :3], A.unit(R[..., 3:6]), R[..., 6:8]
    src = A.load(tex, lin=True)[..., :3]
    h, w = src.shape[:2]
    col = np.maximum(A.sample(src, mh[..., 0] * w, mh[..., 1] * h), 1e-4)
    msk = lambda name: A.sample(A.load(MASKS % name)[..., 0], mh[..., 0] * 2048, mh[..., 1] * 2048)
    lips, nails, lids, mouth = msk("lips"), msk("fingernails"), msk("eyelids"), msk("inside-mouth")
    G = regions(p, form)
    J = form.J
    # photographic detail, separated so it can drive relief
    lum = col.mean(-1)

    fine = np.log(lum) - nd.gaussian_filter(np.log(lum), 5)
    head = (p[..., 1] > J["neck"][1] - .02) & (abs(p[..., 0]) < .13)
    hand = ~head & (p[..., 1] < J["neck"][1] - .13)
    if tone is not None:
        # move the mean of the face to a chosen tone without losing local variation
        f = head & mask & (G["az"] < 50) & (G["up"] > 0) & (G["up"] < 1.6)
        col *= np.asarray(tone) / np.median(col[f], 0)
    # low-frequency colour: blood under thin skin, melanin on top
    blotch = A.noise(p, 55, seed, 4)
    red = np.zeros(p.shape[:2])
    L = landmarks(form)
    for c, r, a in (((.045, L["eye"][1] - .040, None), .020, .5), ((0, L["eye"][1] - .042, None), .013, .55), ((.080, L["eye"][1] - .015, None), .022, .6)):
        dd = (abs(p[..., 0]) - c[0]) ** 2 + (p[..., 1] - c[1]) ** 2
        red += a * np.exp(-dd / r**2) * head
    ends = np.zeros(p.shape[:2])
    knuck = np.zeros(p.shape[:2])
    curl = np.zeros(p.shape[:2])
    for s in "lr":
        palm = hand_normal(form, s)
        near = hand & ((p[..., 0] > 0) == (s == "l"))
        back = smooth(-(n @ palm), .15, .7)
        for name, q in form.fingers[s].items():
            ends += np.exp(-(np.linalg.norm(p - q[3], axis=-1) / .011) ** 2) * near
            ax = A.unit(q[3] - q[0])
            for j, wdt in ((0, .011), (1, .0085), (2, .0065)):
                along = (p - q[j]) @ A.unit(q[min(j + 1, 3)] - q[j])
                r = np.linalg.norm(p - q[j], axis=-1)
                g = np.exp(-(r / wdt) ** 2) * near
                knuck += g * back
                # skin folds across the back of a finger joint, and flexion creases on the palm side
                if j:
                    k = np.zeros_like(r)
                    for off in np.array([-2.2, -1.2, -.3, .6, 1.5, 2.5]) * 1e-3 * (1 if j == 1 else .7):
                        wob = A.noise(p, 260, 31, 2) * .0006
                        k -= np.exp(-((along - off + wob) / .00028) ** 2)
                    curl += k * np.exp(-(r / .0085) ** 4) * back * near * 1.0
                    k = -np.exp(-((along - .0004) / .0005) ** 2) - .6 * np.exp(-((along + .0014) / .0004) ** 2)
                    curl += k * np.exp(-(r / .012) ** 4) * (1 - back) * near * .8
    red += .45 * np.clip(knuck, 0, 1) + .40 * np.clip(ends, 0, 1)
    red = np.clip(red + .16 * blotch, -.4, 1.2)
    col *= np.exp(np.stack([-.03 * red, -.30 * red, -.24 * red], -1))
    melanin = A.noise(p, 28, seed + 3, 4) + .6 * np.clip(A.noise(p, 420, seed + 9, 2) - .55, 0, 1) * 3 * (.4 + freckle * 3)
    col *= np.exp(-np.stack([.05 * melanin, .085 * melanin, .13 * melanin], -1))
    # veins and tendons on the back of the hand
    veins = np.zeros(p.shape[:2])
    c = A.noise(np.stack([p[..., 0], p[..., 1] * .45, p[..., 2]], -1), 60, 77, 3)
    for s in "lr":
        near = hand & ((p[..., 0] > 0) == (s == "l"))
        back = smooth(-(n @ hand_normal(form, s)), .3, .8)
        veins += np.exp(-(c / .055) ** 2) * back * near * smooth(np.linalg.norm(p - J[f"hand_{s}"], axis=-1), .0, .02) * (1 - smooth(np.linalg.norm(p - J[f"hand_{s}"], axis=-1), .075, .095))
    col *= np.exp(-np.stack([.10 * veins, .03 * veins, .01 * veins], -1))
    # pores and the fine net of skin lines
    cell = A.cells(p, 1 / .00085, seed + 40)
    pore = np.clip(1 - cell[..., 0] / .42, 0, 1) ** 1.5
    zone = head * (np.exp(-(((abs(p[..., 0]) - .018) / .03) ** 2 + ((p[..., 1] - L["eye"][1] + .035) / .028) ** 2)) * .9 + .35)
    net = A.cells(p * [1, 1, 1] + A.noise(p, 500, 8, 1)[..., None] * .0002, 1 / .0011, seed + 50)
    crease = np.exp(-((net[..., 1] - net[..., 0]) / .10) ** 2)
    height = -28e-6 * pore * zone - 11e-6 * crease * (1 + .9 * hand) + 5e-6 * A.noise(p, 2600, 3, 2)
    height += np.clip(fine, -.35, .2) * (1.1e-4 + 1.8e-4 * age) * (1 - G["scalp"]) * (1 - .7 * G["beard"])
    height += 2.4e-4 * np.clip(curl, -1.4, 0) + 3.2e-4 * nd.gaussian_filter(veins, 2)
    # wrinkles that come with age: forehead, crow's feet
    fore = head * smooth(G["up"], 1.35, 1.5) * (1 - smooth(G["up"], 2.0, 2.2)) * (1 - smooth(G["az"], 28, 48))
    wave = np.sin((p[..., 1] + .0035 * A.noise(p * [.6, 1, 1], 45, 12, 2) + .10 * p[..., 0] ** 2 / .05) / .0098 * 2 * np.pi)
    height -= 2.6e-4 * age * fore * np.clip(wave - .55, 0, 1) / .45 * (.6 + .4 * A.noise(p, 60, 13, 1))
    out = np.stack([abs(p[..., 0]) - .049 * form.k, p[..., 1] - L["eye"][1]], -1)
    rr, th = np.linalg.norm(out, axis=-1), np.arctan2(out[..., 1], out[..., 0])
    crow = np.clip(np.cos(th * 11 + .8 * A.noise(p, 120, 14, 2)) - .5, 0, 1) * 2 * smooth(rr, .002, .008) * (1 - smooth(rr, .016, .026)) * (abs(th) < .9) * head
    height -= 2.0e-4 * age * crow
    col *= np.exp(-.10 * age * (crow + fore * np.clip(wave - .6, 0, 1)))[..., None]
    col *= np.exp(-.10 * pore * zone - .05 * crease * hand)[..., None]
    # lips: vertical folds, a little more colour
    ll = np.clip(lips, 0, 1)
    fold = np.sin((p[..., 0] + .0006 * A.noise(p, 700, 15, 2)) / .0013 * 2 * np.pi)
    height += ll * 3.5e-5 * fold
    col *= np.exp(-ll[..., None] * np.array([.00, .10, .06]) * (1 + .4 * fold[..., None]))
    # stubble: cut hairs in follicles, plus the shade of the roots under the skin
    hr = np.asarray(hair, float)
    def follicles(density, r, seed2, field):
        c = A.cells(p, density, seed2)
        lean = np.clip(1 - c[..., 0] / r, 0, 1) ** .7
        return lean * (c[..., 2] < field)
    b = G["beard"] * beard * (1 - ll) * (1 - mouth)
    dots = follicles(1 / .00125, .27, seed + 60, np.clip(b * 1.7, 0, 1)) + follicles(1 / .0017, .20, seed + 61, np.clip(b * 1.7, 0, 1))
    dots = np.clip(dots, 0, 1)
    col = col * np.exp(-b[..., None] * np.array([.34, .26, .16]) * .85)
    col = col * (1 - .80 * dots[..., None]) + hr * .8 * dots[..., None] * .80
    height += 6e-5 * dots
    sc = G["scalp"] * scalp_dark
    roots = follicles(1 / .0011, .40, seed + 70, sc) * sc
    root = np.clip(hr * 1.6 + .25 * col, 0, .5)
    col = col * (1 - .80 * sc[..., None]) + root * .80 * sc[..., None]
    col = col * (1 - .7 * roots[..., None]) + hr * roots[..., None] * .7
    # nails: smooth, pinker, pale free edge, dirt under it
    nl = np.clip(nails * 1.2, 0, 1)
    col = col * (1 - .55 * nl[..., None]) + np.array([.60, .36, .29]) * (np.median(col[hand & mask].mean(-1)) / .30) * nl[..., None] * .55
    rim = np.clip(nd.gaussian_filter(nl, 3.0) - nl, 0, 1) * hand
    grime = dirt * (np.clip(-curl, 0, 1) * .8 + rim * 2.2 + .35 * crease * hand * (A.noise(p, 40, 21, 3) > .1) + .5 * hand * np.clip(A.noise(p, 35, 22, 4) - .25, 0, 1))
    col = col * np.exp(-np.clip(grime, 0, 1.4)[..., None] * np.array([1.0, 1.15, 1.25]))
    dust = dirt * hand * np.clip(A.noise(p, 70, 23, 4) - .1, 0, 1) * .35
    col = col * (1 - dust[..., None]) + np.array([.50, .47, .42]) * dust[..., None]
    # the mouth and sockets are only seen in shade
    col = col * (1 - .55 * mouth[..., None])
    rough = .56 - .13 * zone * smooth(G["up"], .2, 1.4) + .05 * A.noise(p, 300, 24, 2) + .06 * hand + .10 * dust / .35 - .20 * ll - .22 * nl - .30 * mouth
    rough += .10 * b + .15 * G["scalp"] - .16 * np.clip(lids, 0, 1)
    ao = 1 - .5 * mouth
    return dict(color=A.srgb(col), height=height, rough=np.clip(rough, .22, .85), ao=ao, mask=mask, pos=p, n=n, G=G)


def hand_normal(form, s):
    from spec import hand_frame
    return hand_frame(form.J, form.fingers, s)[0]


def tangent_normals(low, hi_n, height, size, mask, corner=None):
    """Tangent-space normals of the smooth surface plus relief, for the low mesh `low` {v, t, uv (T,3,2), n}."""
    # split vertices so tangents are per (vertex, uv)
    P, N, UV, T, src = split(low)
    tan = A.tangents(P, N, UV, T)
    B_ = np.cross(N, tan[:, :3]) * tan[:, 3:]
    at = np.concatenate([N[T], tan[T][..., :3], B_[T], P[T]], -1)
    R, m = A.raster(UV[T], at, size)
    R = A.grow(R, m, 12)
    N_, T_, Bt = A.unit(R[..., :3]), R[..., 3:6], R[..., 6:9]
    Pw = R[..., 9:12]
    # metres per texel along u and v
    du = np.linalg.norm(np.roll(Pw, -1, 1) - np.roll(Pw, 1, 1), axis=-1) / 2
    dv = np.linalg.norm(np.roll(Pw, -1, 0) - np.roll(Pw, 1, 0), axis=-1) / 2
    med = np.median(du[m])
    du = np.clip(nd.median_filter(du, 5), med * .3, med * 3)
    dv = np.clip(nd.median_filter(dv, 5), med * .3, med * 3)
    gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * du)
    gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * dv)
    x = (hi_n * T_).sum(-1) - gx
    y = (hi_n * Bt).sum(-1) + gy
    z = np.maximum((hi_n * N_).sum(-1), .15)
    return A.encode_normal(np.stack([x, y, z], -1)), dict(P=P, N=N, UV=UV, T=T, tan=tan, src=src, texel=med)


def split(low):
    """Vertices duplicated where corner UVs differ."""
    key = np.concatenate([low["t"].reshape(-1, 1), np.round(low["uv"].reshape(-1, 2) * 65536)], 1).astype(np.int64)
    u, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    src = u[:, 0]
    return low["v"][src], low["n"][src], low["uv"].reshape(-1, 2)[first], inv.reshape(-1, 3), src
