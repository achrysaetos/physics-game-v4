"""One garment over another: what the outer one hides, and how the inner one gives way so it never shows through."""
import numpy as np
from scipy.spatial import cKDTree
from atlas import unit
from tailor import smooth


BEHIND = .020


def room(inner, outer, reach=.07, behind=BEHIND):
    """How far in front of each vertex of `inner` the cloth of `outer` lies: negative where it is behind, inf where there is none."""
    import bpy  # noqa: F401, provides mathutils
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    b = BVHTree.FromPolygons(outer["v"].tolist(), outer["t"].tolist())
    hit = [b.ray_cast(Vector(p) - Vector(n) * behind, Vector(n), reach + behind - BEHIND)[3] for p, n in zip(inner["v"], inner["n"])]
    return np.array([np.inf if h is None else h - behind for h in hit])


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


GIVE, RAMP = .028, .045


def outward(v, axis):
    """Away from the upright line through `axis`: unlike a normal, it also says so on the back of a belt loop."""
    return unit((v - axis) * [1, 0, 1])


def under_hem(inner, outer, way, give=GIVE, rim=.11, ramp=RAMP):
    """Trousers under a loose hem: they slim beneath it, into the skin if need be since
    neither shows, and what no movement of the hem can bare is dropped. `way` is outward at each vertex."""
    n = way.astype(np.float32)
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


def beneath(legs, shirt, out=.060):
    """Trousers under a loose hem, and a hand's width below it, bend at the hip as the hem does, so that neither comes through
    the other when someone sits. The knee stays their own."""
    under = covered(legs, shirt)
    share = 1 - smooth(apart(legs["v"], under), .0, out)
    still = np.zeros(shirt["v"].shape, np.float32)
    over = shirt | dict(fold={k: shirt["fold"].get(k, (still, still)) for k in legs["fold"]})
    return ride(legs, share > 0, over, np.ones(len(shirt["v"]), bool), .035, .090, share) | dict(drive=legs["drive"])


# how someone sits, as shares of the key poses: (hip, stoop, thighs apart in degrees)
SITTING = ((.35, 0, 0), (.7, 0, 0), (1, 0, 0), (.7, .5, 10), (.95, .7, 0), (.95, .4, 24))


def posed(form, part, hip, stoop, wide):
    """Vertices and normals of a part on someone who sits."""
    import folds as F
    import weights as Wt
    local = F.KEYS["legs"]["hip"](form, hip) | F.KEYS["top"]["stoop"](form, stoop)
    for s, sign in (("l", 1), ("r", -1)):
        local[f"thigh_{s}"] = F.Z(sign * wide) @ local[f"thigh_{s}"]
    M, t = F.blend(*Wt.top4(part["W"]), *Wt.pose(form, local))
    bend = [(share, part["fold"][k]) for k, share in (("hip", hip), ("stoop", stoop)) if k in part["fold"]]
    v, n = (part[a] + sum(share * f[j] for share, f in bend) for j, a in enumerate("vn"))
    return np.einsum("vab,vb->va", M, v) + t, unit(np.einsum("vab,vb->va", M, n))


def giving_way(form, legs, shirt, out=.10, deepest=.045):
    """Trousers sink by as much as they would come through a loose hem when their wearer sits."""
    who = apart(legs["v"], covered(legs, shirt)) < out
    i = np.flatnonzero(who)
    push = np.zeros(len(legs["v"]))
    for sit in SITTING:
        (v, n), (sv, _) = posed(form, legs, *sit), posed(form, shirt, *sit)
        gap = room(dict(v=v[i], n=n[i]), dict(v=sv, t=shirt["t"]), deepest + .02, deepest)
        push[i] = np.maximum(push[i], np.where(np.isfinite(gap), .005 - gap, 0))
    near = cKDTree(legs["v"]).query(legs["v"][i], k=24, distance_upper_bound=.03)
    most = np.append(push, 0)[near[1]]
    wide = push.copy()
    wide[i] = most.max(1) * (near[0][:, :1] == 0).ravel()
    for _ in range(2):
        w = np.append(wide, 0)[near[1]]
        wide[i] = (w * np.isfinite(near[0])).sum(1) / np.isfinite(near[0]).sum(1)
    d = wide.clip(0, deepest)[:, None].astype(np.float32)
    # what shows on someone standing gives way only as the hip bends
    under = covered(legs, shirt)
    still = smooth(apart(legs["v"], ~under) * under, .004, .040)[:, None].astype(np.float32)
    dp, dn = legs["fold"]["hip"]
    print(f"sitting: {(push > .005).sum()} trouser vertices came through the hem, most {push.max() * 1e3:.0f} mm", flush=True)
    return legs | dict(v=legs["v"] - legs["n"] * d * still, fold=legs["fold"] | dict(hip=(dp - legs["n"] * d * (1 - still) / .85, dn)))


def pinned(inner, outer, near=.014, far=.045, share=None):
    """Cloth held under a strap, or lying on skin, moves with it and comes free a few centimetres past its edge."""
    still = np.zeros(outer["v"].shape, np.float32)
    stiff = outer | dict(fold={k: (still, still) for k in inner["fold"]}, drive=inner["drive"])
    return ride(inner, np.ones(len(inner["v"]), bool), stiff, np.ones(len(outer["v"]), bool), near, far, share)


def cuffed(shirt, skin, wrists):
    """Cuffs move with the wrist and the heel of the hand, which would otherwise come through them when the hand bends back.
    Fingers and thumb do not pull at them."""
    import weights as Wt
    W = skin["W"].copy()
    for s in "lr":
        fingers = [i for name, i in Wt.IX.items() if name.startswith(f"finger_{s}")]
        W[:, Wt.IX[f"hand_{s}"]] += W[:, fingers].sum(1)
        W[:, fingers] = 0
    at = np.min([np.linalg.norm(shirt["v"] - w, axis=1) for w in wrists], 0)
    share = 1 - smooth(at, .050, .160)
    out = pinned(shirt, skin | dict(W=W), .022, .060, share)
    even = Wt.relax(out["v"], out["t"], out["W"], 10)
    near = (share > 0)[:, None]
    return out | dict(W=np.where(near, even, out["W"]).astype(out["W"].dtype))


# turns of the left wrist in degrees about the rest axes; the first is a hand that holds a pistol
WRIST = ((20, 33, 50), (22, 30, 30), (45, 0, 0), (-45, 0, 0), (0, 0, 28), (0, 0, -28), (35, 0, -25))


def roomy(form, shirt, skin, rounds=3):
    """Cuffs widened where a bent wrist would push the hand through them."""
    import folds as F
    import weights as Wt
    from scipy.spatial.transform import Rotation as Ro
    wrists = [form.J[f"hand_{s}"] for s in "lr"]
    near = [np.flatnonzero(np.min([np.linalg.norm(p["v"] - w, axis=1) for w in wrists], 0) < r) for p, r in ((skin, .10), (shirt, .12))]
    v = shirt["v"].copy()
    tree = cKDTree(skin["v"][near[0]])
    d, i = tree.query(v[near[1]], k=12, distance_upper_bound=.03)
    d2, k = cKDTree(v[near[1]]).query(v[near[1]], k=16, distance_upper_bound=.014)
    out = skin["n"][near[0]][i[:, 0].clip(0, len(near[0]) - 1)]
    for _ in range(rounds):
        push = np.zeros(len(near[0]))
        for x, y, z in WRIST:
            local = {f"hand_{s}": Ro.from_rotvec([x, y * m, z * m], degrees=True).as_matrix() for s, m in (("l", 1), ("r", -1))}
            pose = Wt.pose(form, local)
            M, t = F.blend(*Wt.top4(skin["W"][near[0]]), *pose)
            kv, kn = np.einsum("vab,vb->va", M, skin["v"][near[0]]) + t, np.einsum("vab,vb->va", M, skin["n"][near[0]])
            M, t = F.blend(*Wt.top4(shirt["W"]), *pose)
            gap = room(dict(v=kv, n=unit(kn)), dict(v=np.einsum("vab,vb->va", M, v) + t, t=shirt["t"]), .032, .015)
            push = np.maximum(push, np.where(np.isfinite(gap), .0012 - gap, 0))
        most = np.append(push, 0)[np.where(np.isfinite(d), i, len(push))].max(1)
        most = np.append(most, 0)[k].sum(1) / np.isfinite(d2).sum(1)
        v[near[1]] += (out * most[:, None]).astype(v.dtype)
        print(f"cuffs: {(push > .0012).sum()} places where a bent wrist comes through, most {push.max() * 1e3:.1f} mm", flush=True)
    return shirt | dict(v=v)


def shrunk(skin, shirt, above, give=.012):
    """Skin round the neck sinks away beneath the shirt and moves with it, so that no bend brings it through."""
    under = covered(skin, shirt) & (skin["v"][:, 1] > above) & (abs(skin["v"][:, 0]) < .22)
    s = (smooth(apart(skin["v"], ~under), .006, .034) * under)[:, None].astype(np.float32)
    held = ride(skin, under, shirt, np.ones(len(shirt["v"]), bool), .030, .060)["W"]
    return skin | dict(v=skin["v"] - skin["n"] * give * s, W=skin["W"] * (1 - s) + held * s)
