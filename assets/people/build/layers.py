"""One garment over another: what the outer one hides, and how the inner one gives way so it never shows through."""
import numpy as np
from scipy.spatial import cKDTree
from tailor import smooth


BEHIND = .020


def room(inner, outer, reach=.07):
    """How far in front of each vertex of `inner` the cloth of `outer` lies: negative where it is behind, inf where there is none."""
    import bpy  # noqa: F401, provides mathutils
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    b = BVHTree.FromPolygons(outer["v"].tolist(), outer["t"].tolist())
    hit = [b.ray_cast(Vector(p) - Vector(n) * BEHIND, Vector(n), reach)[3] for p, n in zip(inner["v"], inner["n"])]
    return np.array([np.inf if h is None else h - BEHIND for h in hit])


def covered(inner, outer, reach=.07):
    return np.isfinite(room(inner, outer, reach))


def apart(v, where):
    """Distance from every vertex to the nearest one picked by `where`."""
    return cKDTree(v[where]).query(v)[0] if where.any() else np.full(len(v), 9.0)


def hidden(inner, outer, rim=.030):
    """For each inner vertex: 0 under the outer layer, rising to 1 a hand's width clear of it, and which triangles must stay."""
    under = covered(inner, outer)
    free = np.where(under, 0, smooth(apart(inner["v"], under), .0, .055))
    deep = under & (apart(inner["v"], ~under) > rim)
    return free, ~deep[inner["t"]].all(1)


def only(part, keep):
    """A mesh part with just the triangles kept, and no vertices left over."""
    used, t = np.unique(part["t"][keep], return_inverse=True)
    out = part | {k: part[k][used] for k in ("v", "n", "uv", "W")} | dict(t=t.reshape(-1, 3))
    if "fold" in part:
        out["fold"] = {k: (a[used], b[used]) for k, (a, b) in part["fold"].items()}
    return out


def under_hem(inner, outer, give=.020, rim=.11, ramp=.054, way=None):
    """Trousers under a loose hem: they slim beneath it, into the skin if need be since
    neither shows, and what no movement of the hem can bare is dropped. `way` is outward, if not each vertex's normal."""
    n = inner["n"] if way is None else way.astype(np.float32)
    gap = room(inner | dict(n=n), outer, .10)
    under = np.isfinite(gap)
    inside = apart(inner["v"], ~under) * under
    s = smooth(inside, .002, ramp)[:, None].astype(np.float32)
    push = np.maximum(give * s[:, 0], np.where(under, .004 - gap, 0).clip(0))
    out = inner | dict(v=inner["v"] - n * push[:, None].astype(np.float32))
    if "fold" in inner:
        out["fold"] = {k: (dp * (1 - s), dn * (1 - s)) for k, (dp, dn) in inner["fold"].items()}
    return only(out, ~(inside > rim)[inner["t"]].all(1))


def ride(part, who, shirt, on, near=.008, far=.030, share=None):
    """Where vertices `who` of a part lie close to vertices `on` of the shirt they move as those do, so neither sinks into the other."""
    who, on = np.flatnonzero(who), np.flatnonzero(on)
    d, i = cKDTree(shirt["v"][on]).query(part["v"][who], k=6)
    w = 1 / (d + .002) ** 2
    w = (w / w.sum(1, keepdims=True))[..., None]
    s = (1 - smooth(d[:, :1], near, far)) * (1 if share is None else share[who][:, None])
    def carry(a, b):
        out = a.copy()
        out[who] = (1 - s) * a[who] + s * (b[on][i] * w).sum(1)
        return out
    still = np.zeros(part["v"].shape, np.float32)
    mine = part.get("fold") or {k: (still, still) for k in shirt["fold"]}
    fold = {k: tuple(carry(a, b) for a, b in zip(mine[k], shirt["fold"][k])) for k in mine}
    return part | dict(W=carry(part["W"], shirt["W"]), fold=fold, drive=shirt["drive"])


def pinned(inner, outer, near=.014, far=.045, share=None):
    """Cloth held under a strap, or lying on skin, moves with it and comes free a few centimetres past its edge."""
    still = np.zeros(outer["v"].shape, np.float32)
    stiff = outer | dict(fold={k: (still, still) for k in inner["fold"]}, drive=inner["drive"])
    return ride(inner, np.ones(len(inner["v"]), bool), stiff, np.ones(len(outer["v"]), bool), near, far, share)


def cuffed(shirt, skin, wrists):
    """Cuffs move with the wrist and the heel of the hand, which would otherwise come through them when the hand bends back."""
    at = np.min([np.linalg.norm(shirt["v"] - w, axis=1) for w in wrists], 0)
    return pinned(shirt, skin, .012, .040, 1 - smooth(at, .050, .160))


def shrunk(skin, shirt, above, give=.012):
    """Skin round the neck sinks away beneath the shirt and moves with it, so that no bend brings it through."""
    under = covered(skin, shirt) & (skin["v"][:, 1] > above) & (abs(skin["v"][:, 0]) < .22)
    s = (smooth(apart(skin["v"], ~under), .006, .034) * under)[:, None].astype(np.float32)
    held = ride(skin, under, shirt, np.ones(len(shirt["v"]), bool), .030, .060)["W"]
    return skin | dict(v=skin["v"] - skin["n"] * give * s, W=skin["W"] * (1 - s) + held * s)
