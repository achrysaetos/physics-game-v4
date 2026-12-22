"""Sews each draped garment: which patches go where, what is painted on it, and its weights."""
import numpy as np
import atlas as A
import boots as Bt
import clothpaint as C
import garb as G
import sheets as S
import tailor as T
from atlas import unit
from tailor import smooth


def pack(groups, margin=.010):
    """Shelf packing of sheet groups (each keeps its own pattern coordinates) into the smallest square atlas."""
    size = []
    for g in groups:
        f = np.concatenate([s.flat.reshape(-1, 2) for s in g])
        size.append(f.max(0) - f.min(0) + margin)
    order = sorted(range(len(groups)), key=lambda i: -size[i][1])

    def fit(w):
        shelves, at, y = [], {}, margin / 2          # [y, height, x used, right end]
        for i in order:
            gw, gh = size[i]
            if gw + margin / 2 > w:
                return None
            best = None
            for s in shelves:
                if s[2] + gw <= s[3] + 1e-9 and gh <= s[1] + 1e-9 and (best is None or s[1] < best[1]):
                    best = s
            if best is None:
                best = [y, gh, margin / 2, w]
                shelves.append(best)
                y += gh
            at[i] = (best[2], best[0])
            best[2] += gw
            # narrow leftovers under a short piece can hold small ones
            if best[1] - gh > .03:
                shelves.append([best[0] + gh, best[1] - gh, at[i][0], at[i][0] + gw])
        return (at, y) if y <= w else None
    lo, hi = .1, 4.0
    for _ in range(40):
        m = .5 * (lo + hi)
        lo, hi = (lo, m) if fit(m) else (m, hi)
    at, _ = fit(hi)
    S.layout([(g, *at[i]) for i, g in enumerate(groups)], hi)
    return hi


def disc(name, kind, centre, normal, up, r, h, piece, seg=14):
    """A button: rings from the middle out and down to the cloth."""
    x, y = unit(np.cross(up, normal)), unit(up)
    rings = [(0, h * .55), (r * .55, h * .55), (r * .72, h), (r * .93, h * .92), (r, h * .55), (r * .97, -.0004)]
    ns = [(0, 1), (0, 1), (-.25, 1), (.5, 1), (1, .3), (1, 0)]
    a = np.linspace(0, 2 * np.pi, seg + 1)
    P = np.array([centre + q * (np.cos(a)[:, None] * x + np.sin(a)[:, None] * y) + z * normal for q, z in rings])
    N = np.array([unit(m * (np.cos(a)[:, None] * x + np.sin(a)[:, None] * y) + z * normal) for m, z in ns])
    rf = np.array([0, r * .55, r * .72, r * .93, r * 1.05, r * 1.25])
    F = np.stack([rf[:, None] * np.cos(a), rf[:, None] * np.sin(a)], -1)
    e = np.zeros(P.shape[:2] + (4,))
    return S.Sheet(name, kind, P, N, F, e, np.arange(len(rings)), np.arange(seg + 1), False, piece, np.zeros(P.shape[:2]))


def paint_buttons(c, colour, holes=4):
    b = c.of("button")
    if not b.any():
        return
    x, y = c.flat[..., 0], c.flat[..., 1]
    r = np.hypot(x, y)
    col = np.asarray(colour) * (1 + .12 * A.noise(np.stack([x, y, c.id * .1], -1), 300, 7, 2))[..., None]
    for k in range(holes):
        a = np.pi / 4 + k * 2 * np.pi / holes
        h = np.exp(-(((x - .0015 * np.cos(a)) ** 2 + (y - .0015 * np.sin(a)) ** 2) / .00075**2) ** 2)
        col = col * (1 - .85 * h)[..., None]
    c.color[b], c.rough[b] = col[b], .32
    c.height[b] = 0


def row_at(s, metres, from_bottom=False):
    e = s.edge[:, s.edge.shape[1] // 2, 3 if from_bottom else 2]
    return int(np.argmin(abs(e - metres)))


def jeans(form, g, knee=False, pocket=dict(width=.150, height=.155, tip=.022, taper=.014), wide=.036, loops=True):
    """Sheets of a pair of five-pocket trousers and what the painter needs to know about the cut."""
    k, g = form.k, S.calmed(g)
    base = S.from_garment(g, "leg")
    info = dict(g.pieces[0].info, k=k, yk=form.J["shank_l"][1], half=abs(base["leg_l"].flat[0, -1, 0]))
    out, groups = [], []
    for s in "lr":
        sg = 1 if s == "l" else -1
        look = S.Lookup(base[f"leg_{s}"])
        yw = info["yw"]
        leg = S.band(base[f"leg_{s}"], row_at(base[f"leg_{s}"], wide * k), .0016)
        leg = S.hem(leg, .0030, .028)
        group = [leg]
        xy = S.outline_patch(sg * .148 * k, yw - .128 * k, pocket["width"] * k, pocket["height"] * k, pocket["tip"], slant=-sg * .010, taper=pocket["taper"])
        u, v = np.meshgrid(np.linspace(-1, 1, xy.shape[1]), np.linspace(0, 1, xy.shape[0]))
        leg.covered.append(S.ring_of(xy))
        bulge = .0016 + .0022 * (1 - u**2) * smooth(v, 0, .25) * (1 - .6 * v)
        pk = S.patch(f"pocket_{s}", "pocket", look, xy, bulge, f"leg_{s}", (5, 5))
        parts = [group, [pk]]
        if knee:
            # doubled front from mid thigh to shin
            f = base[f"leg_{s}"].flat
            top, low = info["yk"] + .20 * k, info["yk"] - .17 * k
            ys = np.arange(top, low, -.0035)
            x0 = np.interp(-ys, -f[:, 0, 1], f[:, 0, 0]) + sg * .013
            x1 = -sg * .010 + 0 * ys
            u = np.linspace(0, 1, 61)
            xy = np.stack([x0[:, None] * (1 - u) + x1[:, None] * u, np.repeat(ys[:, None], 61, 1)], -1)
            leg.covered.append(S.ring_of(xy))
            parts.append([S.patch(f"knee_{s}", "pocket", look, xy, .0011, f"leg_{s}", (5, 6))])
        for j, x in enumerate((-.118, -.004, .172) if loops else ()):
            xy = S.outline_patch(sg * x * k, yw - .0005, .0115, .048 * k, step=.003)
            v = np.linspace(0, 1, len(xy))[:, None]
            lift = .0026 + .0058 * smooth(v, .06, .16) * (1 - smooth(v, .84, .96))
            parts.append([S.patch(f"loop{j}_{s}", "loop", look, xy, lift, f"leg_{s}", (2, 9))])
        groups += parts
    sheets = [s for q in groups for s in q]
    return sheets, groups, info


def shirt(form, d, button=(.42, .38, .32), pockets=("l",), placket=True, cuff_lift=.0015):
    g, k = d["shirt"], form.k
    P = {p.name: p for p in g.pieces}
    base = S.from_garment(g, "body")
    info = dict(k=k, yoke=-.105 * k)
    groups, sheets = [], []
    fr = S.Lookup(base["front_l"], base["front_r"])
    q = {}
    for n in ("front_l", "front_r", "back_l", "back_r"):
        q[n] = base[n]
    groups += [[q["front_l"], q["front_r"]], [q["back_l"], q["back_r"]]]
    for s in "lr":
        sl = base[f"sleeve_{s}"]
        sl.kind = "sleeve"
        rows = P[f"sleeve_{s}"].info["cuff_rows"]
        if rows:
            R = len(sl.pos)
            info["cuff"] = sl.edge[R - 1 - 2 * rows, 0, 3]
            sl = S.band(sl, R - 1 - 2 * rows, cuff_lift)
            sl = S.hem(sl, .0024, .020)
        else:
            sl = S.hem(sl, .0018, .018)
        groups.append([sl])
        if rows:
            # cuff button on the outside of the wrist
            c = int(sl.pos.shape[1] * .80)
            r = len(sl.pos) - 4 - rows
            groups.append([disc(f"button_cuff_{s}", "button", sl.pos[r, c] + sl.nrm[r, c] * .0003, sl.nrm[r, c], unit(sl.pos[r - 8, c] - sl.pos[r, c]), .0052, .0021, f"sleeve_{s}")])
    f0 = base["front_l"].flat
    rs = P["front_l"].info.get("rs", P["front_l"].info["rn"])
    top_y, split_y = f0[2 * P["front_l"].info["rn"], 0, 1], f0[2 * rs, 0, 1]
    if placket:
        ys = np.arange(top_y - .001, f0[-1, 0, 1] + .012, -.0035)
        edge = np.interp(-ys, -f0[2 * P["front_l"].info["rn"]:, 0, 1], f0[2 * P["front_l"].info["rn"]:, 0, 0])
        shift = (edge + .0165) * smooth(ys, split_y - .012, split_y + .004)
        u = np.linspace(-.0165, .0165, 11)
        xy = np.stack([u[None] + shift[:, None], np.repeat(ys[:, None], 11, 1)], -1)
        pl = S.patch("placket_l", "placket", fr, xy, .0014, "front_l", (4, 5))
        groups.append([pl])
        for j, y in enumerate(np.arange(split_y - .010, f0[-1, 0, 1] + .03, -.088 * k)):
            p, n = fr(np.array([[0.0, y], [0, y + .02]]))
            groups.append([disc(f"button{j}", "button", p[0] + n[0] * .0016, n[0], unit(p[1] - p[0]), .0055, .0022, "front_l")])
    for s in pockets:
        sg = 1 if s == "l" else -1
        xy = S.outline_patch(sg * .098 * k, -.175 * k, .118 * k, .135 * k, .018)
        u, v = np.meshgrid(np.linspace(-1, 1, xy.shape[1]), np.linspace(0, 1, xy.shape[0]))
        base[f"front_{s}"].covered.append(S.ring_of(xy))
        groups.append([S.patch(f"pocket_{s}", "pocket", fr, xy, .0018 + .0018 * (1 - u**2) * smooth(v, 0, .3) * (1 - .6 * v), f"front_{s}", (5, 5))])
        p, n = fr(np.array([[sg * .098 * k, -.186 * k], [sg * .098 * k, -.17 * k]]))
        groups.append([disc(f"button_p{s}", "button", p[0] + n[0] * .0042, n[0], unit(p[1] - p[0]), .0055, .0022, f"front_{s}")])
    if "collar" in d:
        cg = d["collar"]
        info["fold"] = cg.pieces[0].flat[0, 0, 1] - cg.pieces[0].flat[cg.pieces[0].info["fold"], 0, 1]
        co = S.from_garment(cg, "collar")["collar"]
        co = S.hem(co, .0016, .012)
        co = S.hem(co.T(), .0016, .008).T()
        co = S.hem(co.T().R(), .0016, .008).R().T()
        co.piece = "collar"
        groups.append([co])
    sheets = [s for q in groups for s in q]
    return sheets, groups, info


def cuff_mask(c, info):
    """Sleeve cuffs become their own region for the painter."""
    if "cuff" in info:
        return c.of("sleeve") & (c.edge[..., 3] < info["cuff"])
    return np.zeros(c.mask.shape, bool)


def belt(form, legs, drop=.0185, height=.036, thick=.0036, tail=.135):
    """Belt ring, its free end and a frame buckle. `legs` are the finished leg sheets."""
    def ring(d):
        out = []
        for n in ("leg_l", "leg_r"):
            s = legs[n]
            r = row_at(s, d)
            out.append(s.pos[r] + s.nrm[r] * .0004)
        return np.vstack([out[0], out[1][::-1][1:-1]])
    N = 192
    def smoothed(p):
        q = T.resample(p, N, closed=True)
        c = q.mean(0)
        F = np.fft.rfft(q - c, axis=0)
        F[9:] = 0
        z = np.fft.irfft(F, N, axis=0)
        o = unit((z) * [1, 0, 1])
        gap = ((q - c - z) * o).sum(1)
        g = np.convolve(np.pad(gap, 6, mode="wrap"), np.ones(13) / 13, "valid")
        return c + z + o * (np.maximum(g, 0) + .0012)[:, None]
    a, b = smoothed(ring(max(drop - height / 2, .0005))), smoothed(ring(drop + height / 2))
    return a, b


def belt_sheets(form, legs, tail=.13, thick=.0036, **kw):
    a, b = belt(form, legs, thick=thick, **kw)
    N = len(a)
    a, b = np.vstack([a, a[:1]]), np.vstack([b, b[:1]])
    out = []
    axis = unit(a - b)
    tang = unit(np.roll(a[:-1], -1, 0) - np.roll(a[:-1], 1, 0))
    tang = np.vstack([tang, tang[:1]])
    nrm = unit(np.cross(axis, tang))
    mid = .5 * (a + b)
    nrm *= np.sign((nrm * ((mid - mid.mean(0)) * [1, 0, 1])).sum(1, keepdims=True))
    L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(mid, axis=0), axis=1))]
    H = np.linalg.norm(a - b, axis=1).mean()
    prof = [(1.0, 0, 0, .0), (1.0, .55, 1, .3), (.965, 1.0, .5, 1), (.90, 1.0, 0, 1), (.5, 1.0, 0, 1), (.10, 1.0, 0, 1), (.035, 1.0, -.5, 1), (0, .55, -1, .3), (0, 0, -1, 0)]
    def strip(name, i0, i1, lift, end=None):
        cols = np.arange(i0, i1 + 1)
        P, M, F = [], [], []
        run = 0
        for r, (h, t, nu, nn) in enumerate(prof):
            w = np.ones(len(cols))
            if end is not None:
                # the tip is cut to a rounded point
                d = np.clip((L[cols] - L[cols[-1]] + end) / end, 0, 1)
                w = np.sqrt(np.clip(1 - .86 * d**4, .02, 1))
            c = (h - .5) * w + .5
            P.append(b[cols] + (a[cols] - b[cols]) * c[:, None] + nrm[cols] * (lift + thick * t)[:, None])
            M.append(unit(axis[cols] * nu + nrm[cols] * nn))
            F.append(np.stack([L[cols], np.full(len(cols), (h - .5) * H + (.5 - t) * thick * np.sign(h - .5) * 1.0)], 1))
        P, M, F = map(np.array, (P, M, F))
        e = S.edges_of(F)
        n = np.cross(P[4, 1] - P[4, 0], P[5, 0] - P[4, 0])
        keep = np.unique(np.r_[np.arange(0, len(cols), 3), len(cols) - 1])
        return S.Sheet(name, "belt", P, M, F, e, np.arange(len(prof)), keep, float(n @ M[4, 0]) > 0, "belt", np.zeros(P.shape[:2]))
    half = N // 2
    z = lambda n: np.zeros(n)
    out.append(strip("belt_l", 0, half, z(half + 1)))
    out.append(strip("belt_r", half, N, z(N - half + 1)))
    j = int(np.searchsorted(L, tail))
    out.append(strip("belt_tail", 0, j, np.full(j + 1, .0050), end=.022))
    frame = dict(o=mid[0], n=nrm[0], t=tang[0], a=axis[0], H=H, thick=thick)
    return out, frame


def buckle(fr, width=.044, wire=.0021):
    """Frame, centre bar roller and prong as swept tubes."""
    H = fr["H"] / 2 + .0045
    W = width / 2
    def tube(path, r, closed, flat=.62, seg=8):
        path = np.array(path)
        d = unit(np.roll(path, -1, 0) - np.roll(path, 1, 0)) if closed else unit(np.gradient(path, axis=0))
        n = np.array([0, 0, 1.0])
        s = unit(np.cross(d, n))
        a = np.linspace(0, 2 * np.pi, seg + 1)
        P = path[:, None] + r * np.cos(a)[None, :, None] * s[:, None] + r * flat * np.sin(a)[None, :, None] * n
        M = unit(np.cos(a)[None, :, None] * s[:, None] + np.sin(a)[None, :, None] / flat * n)
        if closed:
            P, M = np.vstack([P, P[:1]]), np.vstack([M, M[:1]])
        return P, M
    c = .006
    t = np.linspace(0, np.pi / 2, 5)
    pts = []
    for sx, sy, a0 in ((1, 1, 0), (-1, 1, 1), (-1, -1, 2), (1, -1, 3)):
        for u in t:
            u = u + a0 * np.pi / 2
            pts.append((sx * (W - c) + c * np.cos(u), sy * (H - c) + c * np.sin(u), 0))
    parts = [tube(pts, wire, True)]
    prong = [(-W + .003, 0, .0018), (-W + .010, 0, .0034), (0, 0, .0036), (W - .004, 0, .0032), (W + .002, 0, .0016)]
    parts.append(tube(prong, .0017, False, .8))
    B = np.stack([fr["t"], fr["a"], fr["n"]], 1)
    o = fr["o"] + fr["t"] * .006 + fr["n"] * (fr["thick"] * 1.9)
    V, N, U, Tt, off = [], [], [], [], 0
    for P, M in parts:
        R, Q = P.shape[:2]
        V.append(P.reshape(-1, 3) @ B.T + o), N.append(M.reshape(-1, 3) @ B.T)
        U.append(np.stack(np.meshgrid(np.linspace(0, 1, Q), np.linspace(0, 1, R)), -1).reshape(-1, 2))
        f = S.grid_faces(R, Q, False)
        Tt.append(np.vstack([f[:, [0, 1, 2]], f[:, [0, 2, 3]]]) + off)
        off += R * Q
    V, N, U, t = np.vstack(V), np.vstack(N), np.vstack(U), np.vstack(Tt)
    g = np.einsum("ij,ij->i", np.cross(V[t[:, 1]] - V[t[:, 0]], V[t[:, 2]] - V[t[:, 0]]), N[t[:, 0]])
    t = np.where(g[:, None] < 0, t[:, ::-1], t)
    return dict(v=V, n=N, uv=U, t=t)


def crew(form, g, height=.021, thick=.0024):
    """Ribbed neckband that carries on from the draped neck edge and leans up the neck."""
    line = T.resample(T.neckline(g), 120, closed=True)
    line = np.vstack([line, line[:1]])
    P = {p.name: p for p in g.pieces}
    c = line[:-1].mean(0)
    o = unit((line - c) * [1, 0, 1])
    t = unit(-o * .75 + np.array([0, 1.0, 0]))
    # flatter on the chest and nape than at the sides of the neck
    n = unit(np.cross(np.gradient(line, axis=0), t))
    n = n * np.sign((n * o).sum(1, keepdims=True))
    h = height * form.k
    prof = [(-.0015, .0002, (.2, 1)), (0, .0016, (-.4, 1)), (.33 * h, .0026, (0, 1)), (.70 * h, .0024, (0, 1)), (.95 * h, .0014, (.6, .8)), (h, 0, (1, 0)),
            (.95 * h, -.0014, (.6, -.8)), (.5 * h, -.0012, (0, -1)), (-.2 * h, -.0010, (0, -1))]
    pos = np.array([line + t * a + n * b for a, b, _ in prof])
    nrm = np.array([unit(t * u + n * v) for _, _, (u, v) in prof])
    L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(pos, axis=0), axis=-1).mean(1))]
    F = np.stack([np.tile(L, (len(prof), 1)), np.tile(run[:, None], (1, len(L)))], -1)
    a = np.cross(pos[2, 0] - pos[1, 0], pos[1, 1] - pos[1, 0])
    e = S.edges_of(F)
    inner = np.zeros(pos.shape[:2])
    return S.Sheet("collar_rib", "rib", pos, nrm, F, e, np.arange(len(prof)), np.arange(0, 121, 2), float(a @ nrm[1, 0]) < 0, "collar", inner)


def sweater(form, d, cuff_lift=.0008, **_):
    """Crew-neck sweatshirt: ribbed neck, cuffs and hem."""
    g, k = d["shirt"], form.k
    P = {p.name: p for p in g.pieces}
    base = S.from_garment(g, "body")
    info = dict(k=k, yoke=0, rib=d.get("rib", .055) * k)
    for n in ("front_l", "front_r", "back_l", "back_r"):
        base[n] = S.hem(base[n], .0030, .020)
    groups = [[base["front_l"], base["front_r"]], [base["back_l"], base["back_r"]]]
    for s in "lr":
        sl = base[f"sleeve_{s}"]
        sl.kind = "sleeve"
        R, rows = len(sl.pos), P[f"sleeve_{s}"].info["cuff_rows"]
        info["cuff"] = sl.edge[R - 1 - 2 * rows, 0, 3]
        groups.append([S.hem(sl, .0030, .020)])
    groups.append([crew(form, g)])
    return [s for q in groups for s in q], groups, info
