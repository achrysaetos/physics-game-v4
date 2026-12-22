"""One garment over another: what the outer one hides, and how the inner one gives way so it never shows through."""
import numpy as np
from scipy.spatial import cKDTree
from tailor import smooth


def covered(inner, outer, reach=.07):
    """Which vertices of `inner` have `outer` in front of them."""
    import bpy  # noqa: F401, provides mathutils
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    b = BVHTree.FromPolygons(outer["v"].tolist(), outer["t"].tolist())
    # from just inside, so cloth that already pokes through counts as covered
    return np.array([b.ray_cast(Vector(p) - Vector(n) * .012, Vector(n), reach)[0] is not None for p, n in zip(inner["v"], inner["n"])])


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


def under_hem(inner, outer, give=.020, rim=.11, ramp=.054):
    """Trousers under a loose hem: they slim beneath it, into the skin if need be since
    neither shows, and what no movement of the hem can bare is dropped."""
    under = covered(inner, outer, .10)
    inside = apart(inner["v"], ~under) * under
    s = smooth(inside, .002, ramp)[:, None].astype(np.float32)
    out = inner | dict(v=inner["v"] - inner["n"] * give * s)
    if "fold" in inner:
        out["fold"] = {k: (dp * (1 - s), dn * (1 - s)) for k, (dp, dn) in inner["fold"].items()}
    return only(out, ~(inside > rim)[inner["t"]].all(1))


def ride(part, who, on, near=.008, far=.030):
    """Where vertices `who` lie close over vertices `on` they move as those do, so a collar never sinks into the shirt."""
    who, on = np.flatnonzero(who), np.flatnonzero(on)
    d, i = cKDTree(part["v"][on]).query(part["v"][who], k=6)
    w = 1 / (d + .002) ** 2
    w = (w / w.sum(1, keepdims=True))[..., None]
    s = 1 - smooth(d[:, :1], near, far)
    def carry(a):
        out = a.copy()
        out[who] = (1 - s) * a[who] + s * (a[on][i] * w).sum(1)
        return out
    return part | dict(W=carry(part["W"]), fold={k: (carry(dp), carry(dn)) for k, (dp, dn) in part["fold"].items()})
