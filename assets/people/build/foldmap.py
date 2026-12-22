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


def targets(form, Wb, kind, d, cloth, sew, grid, n, W):
    """{key: (offsets, normal offsets)} in rest space for a finished mesh.

    d: garments by name; cloth: what Person.cloth says; sew: garments to sheets; grid: grid point of every mesh vertex; W: its joint weights."""
    main = d["shirt" if kind == "top" else "legs"]
    i, w = Wt.top4(W)
    base = S.grid_points(sew(d))[0][grid]
    out = {}
    for key, pose in F.KEYS[kind].items():
        g = wearing(main, F.posed(form, Wb, kind, key, *cloth))
        e = dict(d)
        e["shirt" if kind == "top" else "legs"] = g
        local = pose(form, 1.0)
        if "collar" in d:
            e["collar"] = wearing(d["collar"], {"collar": carried_collar(form, Wb, main, g, d["collar"], local)})
        P, N = (a[grid] for a in S.grid_points(sew(e)))
        M, t = F.blend(i, w, *Wt.pose(form, local))
        dp = np.linalg.solve(M, (P - t)[..., None])[..., 0] - base
        l = np.linalg.norm(dp, axis=1, keepdims=True)
        dp *= np.minimum(1, .14 / np.maximum(l, 1e-9))
        dn = A.unit(np.linalg.solve(M, N[..., None])[..., 0]) - n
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
    if kind == "legs":
        return dict(hinge=[hinge("hip", "pelvis", "thigh", rest("thigh", "shank"), [-1.0, 0, 0], 90), hinge("knee", "thigh", "shank", rest("shank", "foot"), [1.0, 0, 0], 100)])
    e = A.unit(np.cross(J["farm_l"] - J["uarm_l"], J["hand_l"] - J["farm_l"]))
    D = np.array([rest("uarm", "farm")] + [A.unit(np.array(F.REACH[k])) for k in keys if k in F.REACH])
    M = np.linalg.inv(np.exp(SHARP * (D @ D.T - 1)))[1:]
    return dict(hinge=[hinge("elbow", "uarm", "farm", rest("farm", "hand"), e, 100), hinge("stoop", "pelvis", "chest", [0, 1.0, 0], [1.0, 0, 0], 56)],
                reach=dict(targets=[keys.index(k) for k in keys if k in F.REACH], parent="chest", child="uarm", sharp=SHARP, keys=r(D), mix=r(M)))
