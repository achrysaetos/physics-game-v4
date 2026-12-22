"""What a face can do: named shapes, each at full strength at weight 1 and made to be mixed, and the creases that open with them."""
import numpy as np
import atlas as A
import body as B
import eyes as E
from tailor import smooth

CREASE = .0013          # deepest crease, metres


def both(**units):
    """Left and right alike."""
    return {f"faceunits/{k}{s}": w for k, w in units.items() for s in ("Left", "Right")}


UNITS = {
    "lids_shut": both(eyeBlink=1.0),
    "jaw_open": {"faceunits/jawOpen": .85, **both(mouthLowerDown=.15)},
    "grimace": both(eyeSquint=1.05, browDown=1.3, noseSneer=1.1, mouthStretch=1.1, mouthUpperUp=.85, mouthLowerDown=.95, cheekSquint=1.0),
    "brow_knit": both(browDown=1.35, noseSneer=.12),
    "brow_raise": {"faceunits/browInnerUp": 1.45},
    "squint": both(eyeSquint=1.1, cheekSquint=1.1, eyeBlink=.10),
    "snarl": both(noseSneer=1.35, mouthUpperUp=1.35, cheekSquint=.4),
    "mouth_stretch": both(mouthStretch=1.5, mouthFrown=.55, mouthLowerDown=.75, mouthPress=.25),
    "lids_wide": both(eyeWide=1.3),
}
# how far each group of creases opens with each shape
OPENS = {
    "grimace": dict(glabella=.9, crow=.8, bag=.7, nose=.7, cheek=.9, corner=.6),
    "brow_knit": dict(glabella=1.0, bridge=.6),
    "brow_raise": dict(forehead=1.0, glabella=.35),
    "squint": dict(crow=1.0, bag=1.0),
    "snarl": dict(nose=1.0, cheek=1.0, bridge=.5),
    "mouth_stretch": dict(corner=1.0, cheek=.55),
}


def marks(form):
    """Places on this face the drawing hangs from."""
    import skinpaint as K
    L, k = K.landmarks(form), form.k
    return dict(eye=L["eye"][1], mouth=L["mouth"][1], pupil=abs(form.eyes[:, 0]).mean(), unit=(L["eye"][1] - L["mouth"][1]) / .071, k=k, top=L["top"])


def pull(name, v, form):
    """What the measured shapes leave out: brows that also draw together."""
    m = marks(form)
    x, y = abs(v[:, 0]) / m["unit"], (v[:, 1] - m["eye"]) / m["unit"]
    inner = np.exp(-((x - .013) / .011) ** 2 - ((y - .019) / .013) ** 2) * (v[:, 2] > form.eyes[0, 2] - .01)
    side = np.sign(v[:, 0]) * smooth(x, .001, .009)
    d = np.zeros_like(v)
    if name in ("brow_knit", "grimace"):
        d[:, 0], d[:, 1], d[:, 2] = -.0042 * inner * side, -.0016 * inner, .0012 * inner
    if name == "brow_raise":
        d[:, 0], d[:, 1] = -.0028 * inner * side, .0022 * inner
    return d * m["unit"]


def shaped(name, v, S, used, form):
    """Skin vertices `v` (subdivided by `S` from body vertices `used`) with one shape on at full strength."""
    to = v + S @ (B.offsets(UNITS[name], len(form.F["v"]))[:B.N_BODY][used] * form.k)
    return E.clear_lids(to + pull(name, v, form), v, form.F["balls"])


def lines(p, form, seed=0):
    """{group: crease depth 0..1} at rest positions, and the soft region over which the group opens."""
    m = marks(form)
    u = m["unit"]
    wob = lambda f, s: A.noise(p, f, seed + s, 2)
    X, Y = p[..., 0] / u, (p[..., 1] - m["eye"]) / u
    x, front = abs(X), smooth(p[..., 2], form.eyes[0, 2] - .035, form.eyes[0, 2] - .012)
    ridge = lambda d, w: np.exp(-np.sqrt((d / w) ** 2 + .15) + .387)
    fade = lambda a, lo, hi, e: smooth(a, lo - e, lo + e) * (1 - smooth(a, hi - e, hi + e))
    out = {}
    d = 0
    for j, (at, amp, half) in enumerate(((.0335, .5, .026), (.0415, .85, .040), (.0500, .75, .043), (.0590, .45, .034))):
        arch = at + .0035 * np.cos(X / .030) - .0035 + .0005 * wob(45, 3 + j)
        d = np.maximum(d, amp * ridge(Y - arch, .00085) * fade(X + .004 * np.sin(j * 2.1), -half, half, .008) * (.75 + .5 * wob(110, 13 + j)))
    out["forehead"] = d
    d = 0
    for x0, lean, amp in ((-.0062, .10, 1.0), (.0072, .16, .85), (.0008, .05, .35)):
        d = np.maximum(d, amp * ridge(X - x0 - np.sign(x0) * lean * (Y - .014) - .0006 * wob(130, 21), .0010) * fade(Y, .008, .026 if amp > .5 else .020, .004))
    out["glabella"] = d
    d = 0
    for at, amp in ((.0035, 1.0), (.0075, .7)):
        d = np.maximum(d, amp * ridge(Y - at - .10 * x - .0005 * wob(150, 25), .0008) * (1 - smooth(x, .006, .011)))
    out["bridge"] = d
    d = 0
    for at, amp in ((-.0045, .7), (-.0090, 1.0), (-.0140, .8)):
        d = np.maximum(d, amp * ridge(Y - at + .75 * (x - .006) - .0006 * wob(140, 27), .0008) * fade(x, .0045, .0145, .003))
    out["nose"] = d
    ex, ey = x - m["pupil"] / u - .0175, Y + .001
    r, th = np.hypot(ex, ey), np.arctan2(ey, ex)
    fan = np.exp(-np.sqrt((np.sin((th + .10) * 5.2 + .30 * wob(60, 31)) * r / 5.2 / .0008) ** 2 + .15) + .387)
    out["crow"] = fan * fade(r, .006, .018, .005) * smooth(1.0 - abs(th + .10), 0, .5) * (.28 + .15 * wob(120, 32))
    ex, ey = x - m["pupil"] / u, Y
    r, th = np.hypot(ex, ey * 1.15), np.arctan2(-ey, ex)
    d = 0
    for at, amp in ((.0150, .8), (.0180, 1.0), (.0215, .6)):
        d = np.maximum(d, amp * ridge(r - at - .0007 * wob(90, 33), .0008) * fade(th, .45, 2.5, .3))
    out["bag"] = d
    # from the wing of the nose past the corner of the mouth
    my = (p[..., 1] - m["mouth"]) / u
    path = np.interp(my, [-.016, -.004, .008, .020, .031, .037], [.0385, .0362, .0325, .0270, .0205, .0180])
    out["cheek"] = ridge(x - path - .0007 * wob(80, 35), .0017) * fade(my, -.010, .033, .005)
    d = 0
    for at, amp in ((.0085, 1.0), (.0130, .8), (.0180, .5)):
        d = np.maximum(d, amp * ridge(np.hypot(x - .0245, (my + .002) * .75) - at - .0006 * wob(100, 37), .0009) * smooth(x, .027, .031) * fade(my, -.017, .013, .004))
    out["corner"] = d
    return {k: np.clip(q, 0, 1) * front for k, q in out.items()}


def where(p, form):
    """{group: 0..1} at mesh vertices: the part of the face whose creases open together."""
    m = marks(form)
    u = m["unit"]
    x, Y, my = abs(p[:, 0]) / u, (p[:, 1] - m["eye"]) / u, (p[:, 1] - m["mouth"]) / u
    front = smooth(p[:, 2], form.eyes[0, 2] - .045, form.eyes[0, 2] - .020)
    e = m["pupil"] / u
    band = lambda a, lo, hi, w=.004: smooth(a, lo - w, lo + w) * (1 - smooth(a, hi - w, hi + w))
    g = dict(forehead=smooth(Y, .024, .032), glabella=band(Y, .005, .029) * (1 - smooth(x, .012, .016)), bridge=band(Y, -.001, .010, .003) * (1 - smooth(x, .009, .013)),
             nose=band(Y, -.024, .001, .003) * (1 - smooth(x, .014, .018)), crow=smooth(x, e + .013, e + .018) * band(Y, -.022, .020),
             bag=band(Y, -.027, -.009, .003) * band(x, .016, e + .015), cheek=band(my, -.013, .040) * band(x, .014, .043), corner=band(my, -.020, .016) * band(x, .030, .052))
    return {k: a * front for k, a in g.items()}


def opening(name, p, form):
    """How far shape `name` opens the creases at each vertex."""
    g = where(p, form)
    out = np.zeros(len(p))
    for k, w in OPENS.get(name, {}).items():
        out = np.maximum(out, w * g[k])
    return out
