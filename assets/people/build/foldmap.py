"""Turns simulated key poses into blend targets for a finished garment mesh, and says how the runtime drives them."""
import numpy as np
import atlas as A
import folds as F
import sheets as S
import tailor as T
import weights as Wt


def carried_collar(form, Wb, g, posed_g, collar, local):
    """The collar follows the skin under it and stays sewn to the moved neckline."""
    c = collar.pieces[0]
    R, t = Wt.pose(form, local)
    def move(v):
        i, w = Wt.top4(Wt.garment(form, Wb, v, "collar", np.full(len(v), ""), rounds=0))
        M, o = F.blend(i, w, R, t)
        return np.einsum("vab,vb->va", M, v) + o
    n = c.shape[1]
    shift = T.resample(T.neckline(posed_g), n) - move(T.resample(T.neckline(g), n))
    return move(c.pos.reshape(-1, 3)).reshape(c.pos.shape) + shift[None]


def wearing(garment, pos):
    """A copy of a garment whose pieces sit somewhere else."""
    return T.Garment([T.Piece(p.name, p.flat, p.wrap, pos[p.name], p.pin, p.info) for p in garment.pieces], garment.seams)


def open_pinches(P, N, base, t, rounds=14):
    """Relaxes the places where the thinned mesh folds back on itself, which would show as torn black slits.

    Vertices that share a place in `base` move as one, so seams stay shut."""
    u, idx = np.unique(np.round(base * 2e4).astype(np.int64), axis=0, return_inverse=True)
    idx = idx.reshape(-1)
    x, q = np.zeros((len(u), 3)), idx[t]
    x[idx] = P
    e = np.unique(np.sort(np.vstack([q[:, [0, 1]], q[:, [1, 2]], q[:, [2, 0]]]), 1), axis=0)
    e = e[e[:, 0] != e[:, 1]]
    deg = np.maximum(np.bincount(e.ravel(), minlength=len(x)), 1)[:, None]
    touched = np.zeros(len(x))
    def around(a, reduce=np.add, start=0.0):
        s = np.full(a.shape, start)
        reduce.at(s, e[:, 0], a[e[:, 1]])
        reduce.at(s, e[:, 1], a[e[:, 0]])
        return s
    for _ in range(rounds):
        f = np.cross(x[q[:, 1]] - x[q[:, 0]], x[q[:, 2]] - x[q[:, 0]])
        vn = np.zeros_like(x)
        for k in range(3):
            np.add.at(vn, q[:, k], f)
        vn, fu = A.unit(vn), A.unit(f)
        low = np.ones(len(x))
        for k in range(3):
            np.minimum.at(low, q[:, k], (fu * vn[q[:, k]]).sum(1))
        w = T.smooth(-low, -.62, .05)
        w = np.maximum(w, .7 * around(w, np.maximum))
        touched = np.maximum(touched, w)
        x += (.65 * w)[:, None] * (around(x) / deg - x)
    f = np.cross(x[q[:, 1]] - x[q[:, 0]], x[q[:, 2]] - x[q[:, 0]])
    vn = np.zeros_like(x)
    for k in range(3):
        np.add.at(vn, q[:, k], f)
    vn = A.unit(vn)
    vn *= np.sign(np.median((vn[idx] * N).sum(1)))
    b = np.clip(1.3 * touched, 0, 1)[idx][:, None]
    return x[idx], A.unit(N * (1 - b) + vn[idx] * b)


def off_wrist(form, v, W):
    """How far cloth may shift: nowhere at the buttoned cuff, which stays put on the wrist however the arm bends, and more with every
    step up the sleeve. (share of the shift from 0 to 1, the most in metres)"""
    out, most = np.ones(len(v)), np.full(len(v), .14)
    for s in "lr":
        a, b = form.J[f"farm_{s}"], form.J[f"hand_{s}"]
        up = (b - v) @ A.unit(b - a)
        arm = W[:, [Wt.IX[f"farm_{s}"], Wt.IX[f"twist_farm_{s}"]]].sum(1)
        out -= T.smooth(arm, .3, .7) * (1 - T.smooth(up, .035 * form.k, .110 * form.k))
        most = np.where(arm > .5, np.clip(.30 * (up - .030 * form.k), 0, .14), most)
    return np.clip(out, 0, 1)[:, None], most[:, None]


def targets(form, Wb, kind, d, cloth, sew, grid, n, W, tris):
    """{key: (offsets, normal offsets)} in rest space for a finished mesh.

    d: garments by name; cloth: what Person.cloth says; sew: garments to sheets; grid: grid point of every mesh vertex; W: its joint weights; tris: its triangles."""
    main = d["legs" if kind == "legs" else "shirt"]
    i, w = Wt.top4(W)
    base = S.grid_points(sew(d))[0][grid]
    loose, most = (1.0, .14) if kind == "legs" else off_wrist(form, base, W)
    hem = 0 if kind == "legs" else np.clip(W[:, [Wt.IX[f"{n}_{s}"] for s in "lr" for n in ("thigh", "twist_thigh")]].sum(1, keepdims=True) / .85, 0, 1)
    out = {}
    for key, pose in F.KEYS[kind].items():
        g = wearing(main, F.posed(form, Wb, kind, key, *cloth))
        e = dict(d)
        e["legs" if kind == "legs" else "shirt"] = g
        local = pose(form, 1.0)
        if "collar" in d:
            e["collar"] = wearing(d["collar"], {"collar": carried_collar(form, Wb, main, g, d["collar"], local)})
        P, N = (a[grid] for a in S.grid_points(sew(e)))
        P, N = open_pinches(P, N, base, tris)
        M, t = F.blend(i, w, *Wt.pose(form, local))
        dp = np.linalg.solve(M, (P - t)[..., None])[..., 0] - base
        l = np.linalg.norm(dp, axis=1, keepdims=True)
        dp *= np.minimum(1, most / np.maximum(l, 1e-9))
        dn = A.unit(np.linalg.solve(M, N[..., None])[..., 0]) - n
        # a hem lying on the thighs stays there when the trunk bends too
        rest = loose * (1 - hem) if key == "stoop" else loose
        dp, dn = dp * rest, dn * rest
        print(f"{kind} {key}: moves 50% {np.median(l) * 1e3:.1f} mm, 99% {np.quantile(l, .99) * 1e3:.0f} mm", flush=True)
        out[key] = (dp.astype(np.float32), dn.astype(np.float32))
    return out


SHARP = 2.2


def drive(form, kind):
    """How the runtime turns bone rotations into target weights; see the README."""
    r = lambda a: np.round(np.asarray(a, float), 5).tolist()
    keys = list(F.KEYS[kind])
    J = form.J
    rest = lambda a, b: A.unit(J[f"{b}_l"] - J[f"{a}_l"])
    hinge = lambda target, parent, child, d, axis, deg: dict(target=keys.index(target), parent=parent, child=child, rest=r(d), toward=r(np.cross(axis, d)), full=round(float(np.radians(deg)), 5))
    hip = [hinge("hip", "pelvis", "thigh", rest("thigh", "shank"), [-1.0, 0, 0], 90)] if "hip" in keys else []
    if kind == "legs":
        return dict(hinge=hip + [hinge("knee", "thigh", "shank", rest("shank", "foot"), [1.0, 0, 0], 100)])
    e = A.unit(np.cross(J["farm_l"] - J["uarm_l"], J["hand_l"] - J["farm_l"]))
    D = np.array([rest("uarm", "farm")] + [A.unit(np.array(F.REACH[k])) for k in keys if k in F.REACH])
    M = np.linalg.inv(np.exp(SHARP * (D @ D.T - 1)))[1:]
    return dict(hinge=[hinge("elbow", "uarm", "farm", rest("farm", "hand"), e, 100), hinge("stoop", "pelvis", "chest", [0, 1.0, 0], [1.0, 0, 0], 56)] + hip,
                reach=dict(targets=[keys.index(k) for k in keys if k in F.REACH], parent="chest", child="uarm", sharp=SHARP, keys=r(D), mix=r(M)))
