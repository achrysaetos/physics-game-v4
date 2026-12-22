"""Skin textures in the atlas: photographic MakeHuman diffuse underneath, pores, creases, stubble, veins and dirt on top."""
import numpy as np
import scipy.ndimage as nd
import atlas as A
import faces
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
    beard = smooth(top - up + n * .10, -.12, .20) * smooth(up - low + n * .14, -.25, .35) * smooth(93 - az, 0, 10)
    line = np.interp(az, [0, 16, 30, 44, 58, 68, 76, 88, 100, 125, 150, 180],
                     [2.18, 2.16, 2.26, 2.12, 1.72, 1.50, .98, 1.17, .84, .20, -.42, -.52])
    nape = smooth(az, 105, 150)
    scalp = smooth(up - line + n * .07 + .05 * A.noise(p, 330, 6, 2), -.07 - .04 * nape, .13 + .16 * nape)
    # an ear stands out from the skull beside it, and no hair grows there
    skull = (up > 1.45) & (up < 1.75)
    at = np.arange(72, 125, 4)
    wide = [np.quantile(abs(p[..., 0])[skull & (abs(az - a) < 3)], .9) if (skull & (abs(az - a) < 3)).any() else 1 for a in at]
    ear = smooth(abs(p[..., 0]) - np.interp(az, at, wide), .0010, .0035) * smooth(az, 74, 80) * (1 - smooth(up, 1.5, 1.6))
    scalp *= 1 - ear
    return dict(az=az, up=up, beard=beard, scalp=scalp, line=line)


def lip_mask(skin):
    """Painted lips at every fine vertex."""
    m = np.zeros(len(skin["hi"]))
    im = A.load(MASKS % "lips")[..., 0]
    np.maximum.at(m, skin["hi_t"].ravel(), A.sample(im, skin["hi_mh"][..., 0].ravel() * im.shape[1], skin["hi_mh"][..., 1].ravel() * im.shape[0]))
    return m


def paint(form, skin, tex, tone=None, beard=0.55, hair=(0.10, 0.07, 0.05), dirt=0.35, age=0.4, size=Fl.RES, freckle=0.0, scalp_dark=1.0, brow=1.0, vein=1.0, seed=1):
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
        # the photograph's own hair and shaved scalp must not show round the hairline that is drawn here
        below = G["line"] - G["up"]
        edge = smooth(below, .95, .50) * smooth(below, -.45, -.25) * smooth(G["az"], 38, 55) * head
        low = nd.gaussian_filter(col, (14, 14, 0))
        plain = np.asarray(tone) * .94 * (col / np.maximum(low, 1e-4)) ** .3
        col = col * (1 - edge[..., None]) + plain * edge[..., None]
        # backs of hands match the face; palms carry little pigment on anyone
        r, inside = tone[0], np.zeros(p.shape[:2])
        for s in "lr":
            inside += (hand & ((p[..., 0] > 0) == (s == "l"))) * smooth(n @ hand_normal(form, s), -.45, .15)
        flesh = hand & mask & (nails < .1)
        gain = lambda want, on: np.log(np.asarray(want) / np.median(col[flesh & on], 0))
        out, pale = gain(np.asarray(tone) * (.86 if r > .25 else 1.0), inside < .1), gain((.19 + .44 * r) * np.array([1, .63, .485]), inside > .9)
        col *= np.exp(np.where(hand[..., None], out + (pale - out) * inside[..., None], 0))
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
                    for off in np.array([-3.1, -2.2, -1.2, -.3, .6, 1.5, 2.5, 3.4]) * 1e-3 * (1 if j == 1 else .7):
                        wob = A.noise(p, 260, 31, 2) * .0006
                        k -= np.exp(-((along - off + wob) / .00034) ** 2) * (.65 + .7 * A.noise(p, 190, 34 + int(off * 1e4), 2))
                    curl += k * np.exp(-(r / .0085) ** 4) * back * near * 1.1
                    k = -np.exp(-((along - .0004) / .0005) ** 2) - .6 * np.exp(-((along + .0014) / .0004) ** 2)
                    curl += k * np.exp(-(r / .012) ** 4) * (1 - back) * near * .8
    red += .45 * np.clip(knuck, 0, 1) + .40 * np.clip(ends, 0, 1)
    red = np.clip(red + (.16 + .10 * hand) * blotch, -.4, 1.2)
    col *= np.exp(np.stack([-.03 * red, -.30 * red, -.24 * red], -1))
    melanin = A.noise(p, 28, seed + 3, 4) + .6 * np.clip(A.noise(p, 420, seed + 9, 2) - .55, 0, 1) * 3 * (.4 + freckle * 3)
    col *= np.exp(-np.stack([.05 * melanin, .085 * melanin, .13 * melanin], -1))
    rng = np.random.default_rng(seed + 90)
    for _ in range(9):
        a_, h_ = np.radians(rng.uniform(-75, 75)), rng.uniform(-1.6, 2.0)
        spot = np.array([np.sin(a_), 0, np.cos(a_)]) * .085 + [0, L["mouth"][1] + h_ * (L["eye"][1] - L["mouth"][1]), L["axis"][2]]
        off = p - spot
        off = off - A.unit(spot - L["axis"] * [1, 0, 1] - [0, spot[1], 0]) * (off @ A.unit(spot - L["axis"] * [1, 0, 1] - [0, spot[1], 0]))[..., None]
        m = head * np.clip(1.5 - np.linalg.norm(off, axis=-1) / rng.uniform(.0006, .0014), 0, 1)
        col *= np.exp(-m[..., None] * np.array([.5, .9, 1.2]) * rng.uniform(.5, 1.2))
    vessel = np.exp(-(A.noise(p, 300, seed + 91, 3) / .05) ** 2) * np.clip(red - .25, 0, .6) * head
    col *= np.exp(-vessel[..., None] * np.array([.05, .45, .35]))
    # veins and tendons on the back of the hand
    veins, tendons, knobs = (np.zeros(p.shape[:2]) for _ in range(3))
    for s in "lr":
        near = hand & ((p[..., 0] > 0) == (s == "l"))
        palm, q = hand_normal(form, s), form.fingers[s]
        back = smooth(-(n @ palm), .3, .8)
        veins += vein_net(p, J[f"hand_{s}"], q, palm, seed + (s == "l")) * back * near
        for name in ("index", "middle", "ring", "little"):
            a_, b_ = J[f"hand_{s}"], q[name][0]
            t_ = np.clip(((p - a_) @ (b_ - a_)) / ((b_ - a_) @ (b_ - a_)), 0, 1)
            aside = (np.linalg.norm(p - a_ - t_[..., None] * (b_ - a_), axis=-1) ** 2 - near_depth(p, a_, b_, t_, palm) ** 2).clip(0)
            tendons += np.exp(-aside / .0021**2) * back * near * smooth(t_, .22, .55) * (1 - .55 * smooth(t_, .90, 1.0))
            off = p - b_
            off = off - (off @ palm)[..., None] * palm
            along = off @ A.unit(q[name][1] - b_)
            r = np.linalg.norm(off, axis=-1)
            knobs += np.exp(-(r / .0075) ** 2) * back * near
            # loose skin over the knuckle lies in short uneven folds
            for o in np.arange(-5, 6.1, 1.25) * 1e-3:
                curl -= .55 * np.exp(-((along - o + .0010 * A.noise(p, 190, 36, 3)) / .00036) ** 2) * np.clip(.35 + 1.3 * A.noise(p, 230, 60 + int(o * 1e4), 2), 0, 1) * np.exp(-(r / .0090) ** 4) * back * near
    col *= np.exp(-np.stack([.17 * veins, .055 * veins, .02 * veins], -1) * vein)
    # pores and the fine net of skin lines
    cell = A.cells(p, 1 / .00085, seed + 40)
    pore = np.clip(1 - cell[..., 0] / .42, 0, 1) ** 1.5
    zone = head * (np.exp(-(((abs(p[..., 0]) - .018) / .03) ** 2 + ((p[..., 1] - L["eye"][1] + .035) / .028) ** 2)) * .9 + .35)
    net = A.cells(p * [1, 1, 1] + A.noise(p, 500, 8, 1)[..., None] * .0002, 1 / .0011, seed + 50)
    crease = np.exp(-((net[..., 1] - net[..., 0]) / .10) ** 2)
    height = -28e-6 * pore * zone - 11e-6 * crease * (1 + 2.4 * hand) + 5e-6 * A.noise(p, 2600, 3, 2)
    height += np.clip(fine, -.35, .2) * (1.1e-4 + 1.8e-4 * age) * (1 - G["scalp"]) * (1 - .7 * G["beard"])
    height += 2.6e-4 * np.clip(curl, -1.4, 0) + 5.2e-4 * vein * nd.gaussian_filter(veins, 1.5) + 9e-4 * nd.gaussian_filter(tendons, 2) + 1.1e-3 * nd.gaussian_filter(knobs, 2)
    # wrinkles that come with age: forehead, crow's feet
    wave = np.zeros(p.shape[:2])
    for j, (at, amp, x0, half) in enumerate(((1.50, .7, .004, .042), (1.66, 1.0, -.003, .050), (1.83, .8, .002, .046), (1.97, .45, -.008, .034))):
        off = (G["up"] - at - .05 * A.noise(p * [1, .3, 1], 42, 12 + j, 3) - .10 * (p[..., 0] / .05) ** 2) * (L["eye"][1] - L["mouth"][1])
        wave += amp * np.exp(-np.sqrt((off / .0013) ** 2 + .3)) * smooth(1 - abs(p[..., 0] - x0) / half, 0, .5) * (.65 + .6 * A.noise(p, 70, 33 + j, 2))
    wave = np.clip(wave, 0, 1) * head
    height -= 2.6e-4 * age * wave
    # creases under the eyes and from the nose to the corner of the mouth
    ex, ey = abs(p[..., 0]) - .031 * form.k, p[..., 1] - L["eye"][1]
    er, et = np.hypot(ex, ey * 1.25), np.arctan2(-ey, ex)
    bags = np.zeros(p.shape[:2])
    for at, amp in ((.0170, 1.0), (.0205, .6), (.0145, .5)):
        bags += amp * np.exp(-((er - at + .0008 * A.noise(p, 90, 51, 2)) / .0007) ** 2) * smooth(et, .35, .9) * (1 - smooth(et, 2.0, 2.7))
    height -= 1.3e-4 * age * bags * head
    out = np.stack([abs(p[..., 0]) - .049 * form.k, p[..., 1] - L["eye"][1]], -1)
    rr, th = np.linalg.norm(out, axis=-1), np.arctan2(out[..., 1], out[..., 0])
    crow = np.clip(np.cos(th * 11 + .8 * A.noise(p, 120, 14, 2)) - .5, 0, 1) * 2 * smooth(rr, .002, .008) * (1 - smooth(rr, .016, .026)) * (abs(th) < .9) * head
    height -= 2.0e-4 * age * crow
    col *= np.exp(-age * (.10 * crow + .22 * wave + .10 * bags * head)[..., None] * [.8, 1.1, 1.2])
    col *= np.exp(-.10 * pore * zone - .05 * crease * hand)[..., None]
    # lips: vertical folds, a little more colour
    ll = np.clip(lips, 0, 1)
    fold = np.sin((p[..., 0] + .0006 * A.noise(p, 700, 15, 2)) / .0013 * 2 * np.pi)
    height += ll * 3.5e-5 * fold
    col *= np.exp(-ll[..., None] * (np.array([.16, .10, .10]) + np.array([.02, .06, .05]) * fold[..., None]))
    # stubble: cut hairs in follicles, plus the shade of the roots under the skin
    hr = np.asarray(hair, float)
    def follicles(density, r, seed2, field):
        c = A.cells(p, density, seed2)
        lean = np.clip(1 - c[..., 0] / r, 0, 1) ** .7
        return lean * (c[..., 2] < field)
    b = G["beard"] * beard * (1 - ll) * (1 - mouth)
    dots = follicles(1 / .00105, .31, seed + 60, np.clip(b * 1.1, 0, .85)) + follicles(1 / .0014, .25, seed + 61, np.clip(b * 1.3, 0, .9))
    dots = np.clip(dots, 0, 1)
    col = col * np.exp(-b[..., None] * np.array([.34, .27, .19]) * 1.25)
    col = col * (1 - .80 * dots[..., None]) + hr * .80 * dots[..., None]
    height += 6e-5 * dots
    sc = G["scalp"] * scalp_dark
    roots = follicles(1 / .0011, .40, seed + 70, sc) * sc
    comb = 1 + .35 * A.noise(p * [1, .35, 1], 900, seed + 71, 2)
    # darker than the hair itself, which keeps most of the light from it
    root = np.clip(hr * .35 * comb[..., None] + .006 * col, 0, .5)
    col = col * (1 - .99 * sc[..., None]) + root * .99 * sc[..., None]
    col = col * (1 - .5 * roots[..., None]) + hr * roots[..., None] * .5
    # shade of the brow's roots
    for sg, e in ((1, form.eyes[0]), (-1, form.eyes[1])):
        x_, k_ = p[..., 0] * sg - abs(e[0]), form.k
        mid = np.interp(x_, np.array([-.0165, -.003, .0135, .0255]) * k_, np.array([.0165, .0200, .0215, .0150]) * k_) + e[1]
        half = np.interp(x_, np.array([-.019, -.0165, -.010, .006, .0255, .029]) * k_, [0, .0036, .0044, .0032, .0010, 0])
        w_ = np.exp(-((p[..., 1] - mid) / np.maximum(half, 1e-5)) ** 2 * 1.2) * (half > 2e-5) * smooth(half, 0, .0012) * (n[..., 2] > 0) * head * brow
        w_ = .68 * w_ * np.clip(.75 + .5 * A.noise(p * [1, .6, 1], 700, 61, 2), 0, 1.2)
        col = col * (1 - w_[..., None]) + hr * 1.2 * w_[..., None]
    nl, rim, relief, shade = plates(p, form, hand, nails, seed)
    bed = np.exp(np.log(np.maximum(col, 1e-4)) * .45 + np.log(np.array([1, .60, .50]) * (.21 + .42 * np.median(col[head & mask][:, 0]))) * .55)
    col = col * (1 - nl[..., None]) + bed * shade * nl[..., None]
    col *= np.exp(-rim[..., None] * np.array([.35, .62, .65]))
    height += relief
    grime = dirt * (np.clip(-curl, 0, 1) * .8 + rim * 2.2 + .35 * crease * hand * (A.noise(p, 40, 21, 3) > .1) + .5 * hand * np.clip(A.noise(p, 35, 22, 4) - .25, 0, 1))
    col = col * np.exp(-np.clip(grime, 0, 1.4)[..., None] * np.array([1.0, 1.15, 1.25]))
    dust = dirt * hand * np.clip(A.noise(p, 70, 23, 4) - .1, 0, 1) * .35
    col = col * (1 - dust[..., None]) + np.array([.50, .47, .42]) * dust[..., None]
    # the mouth and sockets are only seen in shade
    col = col * (1 - .55 * mouth[..., None])
    rough = .56 - .13 * zone * smooth(G["up"], .2, 1.4) + .05 * A.noise(p, 300, 24, 2) + .06 * hand + .10 * dust / .35 - .20 * ll - .27 * nl - .30 * mouth
    rough += .10 * b - .16 * np.clip(lids, 0, 1)
    # what shows between the hairs is more hair, without the gloss of skin
    rough += (1 - rough) * np.clip(sc, 0, 1)
    ao = 1 - .5 * mouth
    return dict(color=A.srgb(col), height=height, rough=np.clip(rough, .22, 1), ao=ao, crease=np.max(list(faces.lines(p, form, seed).values()), 0) * head, mask=mask, pos=p, n=n, G=G)


def plates(p, form, hand, nails, seed):
    """Fingernails measured finger by finger: (plate, groove round it, height, colour over the nail bed)."""
    nl, rim, relief = (np.zeros(p.shape[:2]) for _ in range(3))
    shade = np.ones(p.shape)
    white = np.array([1.10, 1.42, 1.50])
    for s in "lr":
        near = hand & ((p[..., 0] > 0) == (s == "l"))
        for name, q in form.fingers[s].items():
            on = near & (nails > .5) & (np.linalg.norm(p - q[3], axis=-1) < .022)
            if on.sum() < 40:
                continue
            a = A.unit(q[3] - q[2])
            c = p[on].mean(0)
            _, _, V = np.linalg.svd((p[on] - c)[:4000], full_matrices=False)
            side = A.unit(np.cross(a, V[2]))
            # along: 0 at the cuticle, 1 at the tip; across: -1 to 1
            u, w = (p - c) @ a, (p - c) @ side
            u0, u1 = np.percentile(u[on], (2, 98))
            half = np.percentile(abs(w[on]), 97)
            t, x = (u - u0) / (u1 - u0), w / half
            box = near & (np.linalg.norm(p - c, axis=-1) < .020) & (((p - c) @ V[2]) * np.sign(((q[3] - c) @ V[2])) < .004)
            # a rounded cuticle, straight sides, a gently curved free edge
            low, high = .16 * x**2 + .10 * x**4, 1 - .10 * x**2
            d = np.minimum(np.minimum((t - low) * (u1 - u0), (high - t) * (u1 - u0)), (1 - abs(x)) * half) * box - .01 * ~box
            m = smooth(d, -.00012, .00022)
            nl = np.maximum(nl, m)
            fold = np.exp(-((d + .00030) / .00034) ** 2) * box * (1 - smooth(t, .86, .97))
            rim = np.maximum(rim, fold)
            moon = (1 - smooth(((t - low) / (.24 if name == "thumb" else .13)) ** 2 + (x / .75) ** 2, .7, 1.2)) * m
            edge = smooth((t - high) * (u1 - u0), -.00125 - .0003 * A.noise(p, 300, seed + 5, 2), -.00085)
            ridge = A.noise(np.stack([w * 1.0, u * .04, np.full(w.shape, q[3][1])], -1), 2600, seed + 4, 2)
            tint = 1 + .10 * moon[..., None] * [1, 1.5, 1.6] + edge[..., None] * (white - 1) * .8 - .06 * smooth(abs(x), .55, 1)[..., None] * [1, 1.3, 1.3]
            shade = np.where((m > 0)[..., None], tint * (1 + .035 * ridge[..., None]), shade)
            relief += box * (m * (1.1e-4 + 6e-6 * ridge) - 2.4e-4 * fold + 1.5e-4 * np.exp(-((d + .0011) / .0006) ** 2) * (1 - smooth(t, .80, .95)) - 1.2e-4 * np.exp(-((t - high) * (u1 - u0) / .0002) ** 2) * m)
    return nl, rim, relief, shade


def vein_net(p, wrist, fingers, palm, seed):
    """Veins on the back of a hand, 0 to 1: one rises from between each pair of knuckles into an arch, and the arch drains to
    both sides of the wrist. Every hand has its own."""
    rng = np.random.default_rng(seed + 400)
    mid = (fingers["middle"][0] + fingers["ring"][0]) / 2
    side = A.unit(np.cross(palm, mid - wrist))
    side *= np.sign((fingers["little"][0] - fingers["index"][0]) @ side)
    half = abs((fingers["little"][0] - fingers["index"][0]) @ side) / 2
    def at(u, w):
        return wrist + u * (mid - wrist) + w * half * (.62 + .38 * u) * side
    j = lambda: rng.uniform(-.06, .06)
    arch = [(.60 + j(), -.98), (.66 + j(), -.62 + j()), (.58 + j(), -.20 + j()), (.62 + j(), .30 + j()), (.54 + j(), .82 + j())]
    lines = [(arch, .85)]
    lines += [([(1.06, w), (.90 + j(), w * .97 + j()), arch[i]], .7) for w, i in ((-.66, 1), (.0 + j(), 2), (.66, 3 if rng.random() < .5 else 4))]
    lines += [([arch[0], (.38 + j(), -.95), (.12, -.80 + j()), (-.25, -.62)], 1.0),
              ([arch[2 if rng.random() < .5 else 1], (.36 + j(), -.38 + j()), (.12, -.80)], .7),
              ([arch[4], (.30 + j(), .72 + j()), (.02, .78), (-.25, .70)], .9),
              ([arch[3], (.42 + j(), .12 + j()), (.22 + j(), .30 + j()), (.0, .74)], .6)]
    wave = p + .0022 * np.stack([A.noise(p, 70, seed + 410 + i, 2) for i in range(3)], -1)
    flat = np.stack([(wave - wrist) @ side, (wave - wrist) @ np.cross(side, palm)], -1)
    out = np.zeros(p.shape[:-1])
    for pts, size in lines:
        q = np.array([[(at(*x) - wrist) @ side, (at(*x) - wrist) @ np.cross(side, palm)] for x in pts])
        # rounded corners
        for _ in range(2):
            q = np.concatenate([q[:1], np.stack([.75 * q[:-1] + .25 * q[1:], .25 * q[:-1] + .75 * q[1:]], 1).reshape(-1, 2), q[-1:]])
        d = np.full(p.shape[:-1], 9.0)
        for a, b in zip(q[:-1], q[1:]):
            t = (((flat - a) @ (b - a)) / max((b - a) @ (b - a), 1e-12)).clip(0, 1)
            d = np.minimum(d, np.linalg.norm(flat - a - t[..., None] * (b - a), axis=-1))
        out = np.maximum(out, size * np.exp(-(d / (.00125 * (.7 + .4 * size))) ** 2))
    return out * (.75 + .5 * A.noise(p, 60, seed + 420, 2))


def near_depth(p, a, b, t, normal):
    """How far p stands off the segment a-b along the hand's normal, so a tendon is measured across the skin only."""
    return (p - a - t[..., None] * (b - a)) @ normal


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
