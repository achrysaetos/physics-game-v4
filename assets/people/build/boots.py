"""Six-inch lace-up work boot lofted round one person's foot. Left boot; the right is its mirror."""
import numpy as np
import tailor as T
from tailor import Piece, smooth
from atlas import unit

TOP = 0.158          # collar height above the floor for a 1.80 m man
WELT = [(0, .036), (.28, .034), (.46, .027), (1, .0255)]    # top of the sole along the foot: a heel block and a thinner forefoot


def spline(t, pts):
    """Catmull-Rom through (t, value) pairs, vectorised."""
    P = np.array(pts, float)
    x, y = P[:, 0], P[:, 1:]
    m = np.gradient(y, x, axis=0)
    t = np.clip(t, x[0], x[-1])
    i = np.clip(np.searchsorted(x, t, "right") - 1, 0, len(x) - 2)
    h = (x[i + 1] - x[i])[:, None]
    u = ((t - x[i])[:, None]) / h
    return ((2 * u**3 - 3 * u**2 + 1) * y[i] + (u**3 - 2 * u**2 + u) * h * m[i]
            + (-2 * u**3 + 3 * u**2) * y[i + 1] + (u**3 - u**2) * h * m[i + 1])


def measure(form):
    v, J = form.v, form.J
    q = v[(form.W["foot_l"] + form.W["toes_l"] > .5) & (v[:, 1] < 0.09)]
    a = J["foot_l"]
    return dict(back=q[:, 2].min(), tip=q[:, 2].max(), x=J["foot_l"][0], ball=J["toes_l"],
                medial=q[:, 0].min(), lateral=q[:, 0].max(), ankle=a)


def outline(m, t, grow):
    """Medial and lateral x limits of the sole plan at t, 0 the back of the heel and 1 the toe."""
    w = (m["lateral"] - m["medial"]) + 2 * grow - 0.004
    # shoe-last plan: round heel, waisted medial side, widest at 0.70, blunt toe leaning slightly inward
    u, q = np.clip(t / .17, 0, 1), np.clip((1 - t) / .25, 0, 1)
    ends = (1 - (1 - u) ** 2.2) ** .5 * (1 - (1 - q) ** 2.4) ** .5
    med = ends * spline(t, [(0, .30), (.12, .315), (.25, .345), (.42, .345), (.58, .395), (.70, .445), (.84, .445), (1, .40)])[:, 0]
    lat = ends * spline(t, [(0, .30), (.12, .32), (.25, .355), (.42, .43), (.58, .515), (.70, .54), (.84, .49), (1, .36)])[:, 0]
    c = m["x"] + (0.004 + 0.012 * smooth(t, .2, .75) - 0.006 * smooth(t, .75, 1))
    return c - med * w, c + lat * w


def welt(t):
    return spline(t, WELT)[:, 0]


def ring_params(cols):
    """Angles with the seam at the middle of the heel: 0 heel, 0.5 toe, lateral side first."""
    return np.linspace(0, 1, cols)


def upper(form, rows=72, cols=128):
    """(rows, cols) grid from the welt up to the collar; columns run heel, lateral, toe, medial, heel."""
    m, k = measure(form), form.k
    s = np.linspace(0, 1, rows)
    zt, zb = m["tip"] + 0.008, m["back"] - 0.006
    za = m["ankle"][2]
    top = TOP * k
    # front line: up over the toe box, along the vamp, up the tongue
    front = spline(s, [(0, zt, WELT[-1][1]), (.07, zt + .001, .037), (.15, zt - .004, .052), (.24, zt - .019, .0665),
                       (.36, zt - .052, .0765), (.50, zt - .092, .093), (.64, za + .098, .114), (.78, za + .074, .135),
                       (.90, za + .066, .150), (1, za + .062, top + 0.004)])
    back = spline(s, [(0, zb, WELT[0][1]), (.15, zb - .004, .047), (.35, zb - .003, .066), (.60, zb + .006, .095),
                      (.80, zb + .010, .125), (1, zb + .006, top)])
    a = ring_params(cols) * 2 * np.pi
    t = 0.5 - 0.5 * np.cos(a)
    # push samples toward toe and heel where curvature is high
    lateral = np.sin(a) >= 0
    P = np.zeros((rows, cols, 3))
    amp = spline(s, [(0, 1.0), (.10, 1.015), (.22, .985), (.36, .92), (.5, .85), (.64, .79), (.78, .76), (.9, .775), (1, .80)])[:, 0]
    for r in range(rows):
        zf, yf = front[r]
        zk, yk = back[r]
        z = zk + (zf - zk) * t
        y = yk + (yf - yk) * t
        y += (welt(t) - (WELT[0][1] + (WELT[-1][1] - WELT[0][1]) * t)) * (1 - smooth(s[r], 0, .3))
        # the ring sags between heel and vamp early on, so the sides stay steep
        sag = spline(np.array([s[r]]), [(0, 0), (.2, .006), (.4, .010), (.7, .006), (1, .006)])[0, 0]
        y = y - sag * np.sin(np.pi * t)
        med, lat = outline(m, t, 0.006)
        c0 = 0.5 * (med + lat)
        x0 = np.where(lateral, lat, med)
        half = 0.5 * (lat - med)
        # shaft: ellipse round the ankle
        f = smooth(s[r], .30, .86)
        eh = (0.0415 + 0.004 * smooth(s[r], .85, 1)) * k
        ce = m["ankle"][0] + 0.004
        x1 = ce + np.where(lateral, 1, -1) * eh * np.sqrt(np.clip(1 - (2 * t - 1) ** 2, 0, 1)) ** 0.9
        x = (1 - f) * (c0 + (x0 - c0) * amp[r]) + f * x1
        P[r] = np.stack([x, y, z], 1)
    # soften the loft across rings
    for _ in range(3):
        P[1:-1] = 0.25 * P[:-2] + 0.5 * P[1:-1] + 0.25 * P[2:]
    P[:, -1] = P[:, 0]
    return P


def sole(form, cols=128):
    """Sole wall rows from welt to ground; the underside is closed by `bottom`."""
    m = measure(form)
    a = ring_params(cols) * 2 * np.pi
    t = 0.5 - 0.5 * np.cos(a)
    lateral = np.sin(a) >= 0
    top = welt(t)
    # (share of the welt height, metres added, how far it stands out)
    prof = [(1, .004, -.002), (1, .0045, .0030), (1, .0015, .0042), (1, -.0030, .0042), (1, -.0042, .0026),
            (.55, 0, .0022), (.28, 0, .0030), (0, .0025, .0030), (0, 0, .0012)]
    rows = []
    for f, d, g in prof:
        y = f * top + d
        L0, L1 = m["back"] - 0.006 - g, m["tip"] + 0.008 + g
        zz = L0 + (L1 - L0) * t
        med, lat = outline(m, t, 0.006)
        c0 = 0.5 * (med + lat)
        x = np.where(lateral, lat, med)
        x = c0 + (x - c0) * (1 + 2 * g / 0.1)
        spring = 0.013 * np.clip((zz - m["ball"][2]) / (m["tip"] - m["ball"][2]), 0, 1.1) ** 2
        # the arch clears the ground between the heel block and the ball
        arch = 0.0095 * T.smooth(t, .285, .305) * (1 - T.smooth(t, .42, .47)) * np.clip(1 - y / .012, 0, 1)
        rows.append(np.stack([x, y + arch + spring * (1 if f < 1 else .55), zz], 1))
    P = np.array(rows)
    P[:, -1] = P[:, 0]
    return P


def solid(form):
    """The boot as one closed solid (vertices, triangles), for keeping cloth out. Room is left over the laces and the bow."""
    U = upper(form)
    n = np.cross(np.gradient(U, axis=1), np.gradient(U, axis=0))
    n = unit(n)
    n *= np.sign(((U - U.mean((0, 1))) * n).sum())
    mid = (U.shape[1] - 1) // 2
    across = np.linalg.norm(U - U[:, mid:mid + 1], axis=-1)
    U = U + n * (LACED * smooth(across, .042, .018) * smooth(np.linspace(0, 1, len(U)), .36, .48)[:, None])[..., None]
    P = np.vstack([sole(form)[::-1], U[1:]])[:, :-1]
    R, C = P.shape[:2]
    i = np.arange(R * C).reshape(R, C)
    j = np.roll(i, -1, 1)
    t = np.vstack([np.stack([i[:-1], j[:-1], j[1:]], -1).reshape(-1, 3), np.stack([i[:-1], j[1:], i[1:]], -1).reshape(-1, 3)])
    v = np.vstack([P.reshape(-1, 3), P[0].mean(0), P[-1].mean(0)])
    a, b = R * C, R * C + 1
    t = np.vstack([t, np.stack([np.full(C, a), j[0], i[0]], 1), np.stack([np.full(C, b), i[-1], j[-1]], 1)])
    return v, t


LACED = .0085                            # how proud of the tongue the laces and bow stand
EYELETS = np.linspace(.44, .90, 6)       # rows of eyelets, as the loft parameter


def bottom(wall, rings=6):
    """Closes the sole: rows from the ground edge in to the centre line."""
    e = wall[-1]
    C = len(e)
    mid = e.copy()
    lat = np.arange(C)
    m = (C - 1) - lat
    mid = .5 * (e + e[m])
    f = np.linspace(0, 1, rings)[:, None, None]
    return e[None] * (1 - f) + mid[None] * f


def tube(path, r, seg=6, flat=.7, up=None):
    """Swept oval cord as a (points, seg + 1) grid with normals."""
    path = np.asarray(path, float)
    d = np.gradient(path, axis=0)
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    up = np.asarray(up, float) if up is not None else np.tile([0, 1.0, 0], (len(path), 1))
    s = np.cross(d, up)
    s /= np.maximum(np.linalg.norm(s, axis=1, keepdims=True), 1e-9)
    n = np.cross(s, d)
    a = np.linspace(0, 2 * np.pi, seg + 1)
    c, z = np.cos(a)[None, :, None], np.sin(a)[None, :, None]
    P = path[:, None] + r * (c * s[:, None] + flat * z * n[:, None])
    N = c * s[:, None] + z / flat * n[:, None]
    return P, N / np.linalg.norm(N, axis=-1, keepdims=True)


def hermite(p0, p1, t0, t1, n):
    u = np.linspace(0, 1, n)[:, None]
    return (2 * u**3 - 3 * u**2 + 1) * p0 + (u**3 - 2 * u**2 + u) * t0 + (-2 * u**3 + 3 * u**2) * p1 + (u**3 - u**2) * t1


def laces(U, N, seed=1):
    """Crossed laces and a bow over the lofted upper (positions U, normals N), as [(path, radius, up)]."""
    R, C = U.shape[:2]
    mid = (C - 1) // 2
    rng = np.random.default_rng(seed)
    # columns 17 mm either side of the front line at each eyelet row
    eye = []
    for s in EYELETS:
        r = int(round(s * (R - 1)))
        out = []
        for sg in (1, -1):
            c = mid
            while np.linalg.norm(U[r, c] - U[r, mid]) < .0165:
                c -= sg
            out.append((U[r, c], N[r, c]))
        eye.append((r, out))
    cords = []
    for i in range(len(eye) - 1):
        for k, (a, b) in enumerate((((0, 0), (1, 1)), ((0, 1), (1, 0)))):
            p0, n0 = eye[i + a[0]][1][a[1]]
            p1, n1 = eye[i + b[0]][1][b[1]]
            top = .5 * (N[eye[i][0], mid] + N[eye[i + 1][0], mid])
            lift = .0032 if k else .0014
            q = hermite(p0 - n0 * .0012, p1 - n1 * .0012, (p1 - p0) * .8 + n0 * .010, (p1 - p0) * .8 - n1 * .010, 7)
            q[1:-1] += top * lift + rng.normal(0, .0004, (5, 3))
            cords.append((q, .0021, np.tile(top, (7, 1))))
    # the bow sits on the last pair
    (pl, nl), (pr, nr) = eye[-1][1]
    r = eye[-1][0]
    t = N[r, mid]
    o = U[r, mid] + t * .0055
    x = pl - pr
    x /= np.linalg.norm(x)
    dn = -np.cross(x, t) if np.cross(x, t)[1] > 0 else np.cross(x, t)
    for p, n in ((pl, nl), (pr, nr)):
        cords.append((hermite(p - n * .001, o, (o - p) + n * .008, (o - p), 6), .0021, np.tile(t, (6, 1))))
    a = np.linspace(0, 2 * np.pi, 9)[:, None]
    cords.append((o + .0033 * np.cos(a) * dn + .0028 * np.sin(a) * t, .0022, np.tile(x, (9, 1))))
    for sg in (1, -1):
        L = .032 + .006 * rng.random()
        out = x * sg * .85 + dn * .55
        tip = o + out * L - t * .006
        side = dn * .010
        p = np.vstack([hermite(o, tip, (out + dn * -.5) * L * 1.2 + t * .008, side * 1.6, 9), hermite(tip, o + dn * .002, side * 1.6, -(out - dn * .35) * L * 1.2 + t * .006, 9)[1:]])
        cords.append((p, .0020, np.tile(t, (len(p), 1))))
        end = o + dn * (.050 + .01 * rng.random()) + x * sg * .022 - t * .002
        q = hermite(o, end, x * sg * .03 + t * .008, dn * .05 - t * .01, 10)
        cords.append((q, .0020, np.tile(t, (len(q), 1))))
    return cords
