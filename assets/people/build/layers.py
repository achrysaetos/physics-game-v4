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


def under_hem(inner, outer, give=.009, rim=.11):
    """Trousers under a loose hem: they slim beneath it, and what no movement of the hem can bare is dropped."""
    if inner.get("slimmed"):
        return inner
    under = covered(inner, outer, .10)
    inside = apart(inner["v"], ~under) * under
    v = inner["v"] - inner["n"] * (give * smooth(inside, .004, .030))[:, None]
    return only(inner | dict(v=v, slimmed=True), ~(inside > rim)[inner["t"]].all(1))
