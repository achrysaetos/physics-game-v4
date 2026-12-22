"""Writes spec/people/<id>.json. Run with /opt/tr/bin/python (needs scipy)."""
import json, os, sys
import numpy as np
from scipy.spatial import ConvexHull
sys.path.insert(0, os.path.dirname(__file__))
import body as B
import fit
from persons import SOLE

OUT = os.path.join(os.path.dirname(__file__), "../../../spec/people")
# cloth, boot leather or hair between skin and the outside, metres
COVER = dict(pelvis=.010, abdomen=.012, thorax=.012, chest=.011, neck=.004, head=.006, clav=.010, uarm=.012,
             farm=.010, hand=.0, thigh=.009, shank=.013)
TORSO = ["pelvis", "abdomen", "thorax", "chest"]


def segment_of_bone(n):
    side = {"L": "_l", "R": "_r"}.get(n.split(".")[-1], "") if "." in n else ""
    stem = n.split(".")[0]
    for keys, seg in ((("neck",), "neck"), (("clavicle", "shoulder"), "clav"), (("upperarm",), "uarm"),
                      (("lowerarm",), "farm"), (("wrist", "metacarpal", "finger"), "hand"), (("upperleg",), "thigh"),
                      (("lowerleg",), "shank"), (("foot",), "foot"), (("toe",), "toes"),
                      (("root", "spine", "pelvis", "breast"), "torso")):
        if stem.startswith(keys):
            return seg + (side if seg not in ("neck", "torso") else "")
    return "head"


def segment_weights():
    """{segment: weight per body vertex}; the four trunk segments are lumped as `torso`."""
    W = {}
    for n, pairs in B.rig_weights().items():
        w = W.setdefault(segment_of_bone(n), np.zeros(B.N_BODY))
        for i, x in pairs:
            if i < B.N_BODY:
                w[i] += x
    tot = sum(W.values())
    return {k: w / np.maximum(tot, 1e-9) for k, w in W.items()}


def normals(v, t):
    n = np.zeros_like(v)
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    for k in range(3):
        np.add.at(n, t[:, k], fn)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def simplify(points, n=24, keep=()):
    """At most n of `points` (plus nothing new) whose hull stays closest to the full hull."""
    P = np.asarray(points)
    P = P[ConvexHull(P).vertices]
    chosen = [np.asarray(k) for k in keep]
    if len(chosen) < 5:
        corners = np.array([[x, y, z] for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)])
        for d in np.vstack([np.eye(3), -np.eye(3), corners]):
            q = P[np.argmax(P @ d)]
            if not any(np.allclose(q, c) for c in chosen):
                chosen.append(q)
    while len(chosen) < n:
        eq = ConvexHull(np.array(chosen)).equations
        out = (P @ eq[:, :3].T + eq[:, 3]).max(1)
        k = int(np.argmax(out))
        if out[k] < 1e-4:
            break
        chosen.append(P[k])
    C = np.array(chosen)
    return C[np.sort(ConvexHull(C).vertices)]


def sole_outline(foot, sx, grow=0.010, n=32):
    """Plan outline of the boot sole: the bare foot's outline seen from above, grown by the upper and welt."""
    P = foot[:, [0, 2]]
    P = P[ConvexHull(P).vertices]
    c = P.mean(0)
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    D = np.stack([np.cos(a), np.sin(a)], 1)
    s = (P @ D.T).max(0) + grow
    pts = []
    for k in range(n):
        m = np.array([D[k], D[(k + 1) % n]])
        pts.append(np.linalg.solve(m, [s[k], s[(k + 1) % n]]))
    return np.array(pts)


def foot_hulls(b, J, s, sx, H):
    k = H / 1.80
    below = b[(b[:, 0] * sx > 0) & (b[:, 1] < J[f"foot_{s}"][1] + 0.02 * k)]
    low = below[below[:, 1] < SOLE + 0.05]
    out = sole_outline(low, sx)
    zj = J[f"toes_{s}"][2]
    ztip = out[:, 1].max()

    def ring(y, inset):
        c = out.mean(0)
        d = out - c
        q = c + d * (1 - inset / np.linalg.norm(d, axis=1, keepdims=True))
        lift = 0.016 * np.clip((q[:, 1] - zj) / (ztip - zj), 0, 1) ** 2  # toe spring
        return np.stack([q[:, 0], y + lift, q[:, 1]], 1)

    bottom, top = ring(0.0, 0.004), ring(SOLE + 0.012, 0.0)
    upper = below + normals_cache["n"][(b[:, 0] * sx > 0) & (b[:, 1] < J[f"foot_{s}"][1] + 0.02 * k)] * 0.007
    toe_top = upper[upper[:, 2] > zj - 0.01]
    box = toe_top + [0, 0.006, 0]
    back = lambda q, e=0.008: q[q[:, 2] < zj + e]
    front = lambda q, e=0.008: q[q[:, 2] > zj - e]

    def cut(q):
        """The ring's own crossing points at the ball of the foot."""
        r = []
        for i in range(len(q)):
            a, c = q[i], q[(i + 1) % len(q)]
            if (a[2] - zj) * (c[2] - zj) < 0:
                r.append(a + (c - a) * (zj - a[2]) / (c[2] - a[2]))
        return np.array(r)

    B0 = np.vstack([back(bottom), cut(bottom)])
    F0 = np.vstack([front(bottom), cut(bottom)])
    pick = lambda q, n: q[np.unique(np.linspace(0, len(q) - 1, n).round().astype(int))]
    order = lambda q: q[np.argsort(np.arctan2(q[:, 0] - q[:, 0].mean(), q[:, 2] - q[:, 2].mean()))]
    rear = simplify(np.vstack([B0, back(top), back(upper)]), 24, keep=list(pick(order(B0), 9)))
    toes = simplify(np.vstack([F0, front(top), front(box)]), 24, keep=list(pick(order(F0), 8)))
    return rear, toes


normals_cache = {}


def hulls(F, J):
    v = F["v"][:B.N_BODY]
    k = F["person"]["height"] / 1.80
    n = normals(v, fit.TRIS)
    normals_cache["n"] = n
    W = segment_weights()
    P = {}
    for seg in fit.SEGMENTS:
        stem = seg.split("_")[0]
        if stem in ("foot", "toes") or seg in TORSO:
            continue
        m = W[seg] > 0.45
        P[seg] = v[m] + n[m] * COVER[stem]
        if stem == "clav":
            # the girdle is the acromion, scapula spine and collar bone; the rest of the MakeHuman zone is chest wall
            sx = 1 if seg.endswith("l") else -1
            q = P[seg]
            P[seg] = q[(q[:, 1] > J["chest"][1] + 0.02 * k)]
    trunk = W["torso"] + W["clav_l"] + W["clav_r"]
    q = v + n * COVER["chest"]
    cuts = [J["pelvis"][1] - 0.12 * k, J["abdomen"][1], J["thorax"][1], J["chest"][1], J["neck"][1] + 0.01 * k]
    for i, seg in enumerate(TORSO):
        m = (trunk > 0.5) & (v[:, 1] > cuts[i] - 0.012 * k) & (v[:, 1] < cuts[i + 1] + 0.012 * k)
        if seg == "chest":
            m &= abs(v[:, 0]) < abs(J["uarm_l"][0]) - 0.035 * k
        if seg == "pelvis":
            hips = (W["thigh_l"] + W["thigh_r"] + W["torso"] > 0.5) & (v[:, 1] > J["pelvis"][1] - 0.02 * k) & (v[:, 1] < cuts[1])
            m |= hips
        P[seg] = q[m]
    H = {seg: simplify(p) for seg, p in P.items()}
    for s, sx in (("l", 1), ("r", -1)):
        H[f"foot_{s}"], H[f"toes_{s}"] = foot_hulls(v, J, s, sx, F["person"]["height"])
        t = H[f"thigh_{s}"]
        t[:, 0] = sx * np.maximum(t[:, 0] * sx, 0.004)
    return {seg: H[seg] for seg in fit.SEGMENTS}


def hand_frame(J, fingers, s):
    """Palm normal (out of the palm), grip axis (little finger side to thumb side) and curl axis of each finger."""
    w = J[f"hand_{s}"]
    f = fingers[s]
    across = f["index"][0] - f["little"][0]
    across /= np.linalg.norm(across)
    along = f["middle"][0] - w
    n = np.cross(along, across)
    n /= np.linalg.norm(n)
    if n @ (f["middle"][3] - f["middle"][0]) < 0:
        n = -n
    axes = {}
    for name, q in f.items():
        d = q[3] - q[0]
        if name == "thumb":
            ax = np.cross(d, (f["little"][0] - q[0]) + 0.0 * n)
        else:
            ax = np.cross(d, n)
        axes[name] = ax / np.linalg.norm(ax)
    grip = w + 0.72 * along + n * 0.030
    return n, across, grip, axes


def write(pid):
    F = fit.fit(pid)
    J, tips, fingers, eyes = fit.skeleton(F)
    H = hulls(F, J)
    r3 = lambda a: np.asarray(a).round(4).tolist()
    p = F["person"]
    d = dict(id=pid, sex=p["sex"], height=p["height"], mass=p["mass"], sole=SOLE,
             joints={n: r3(J[n]) for n in fit.SEGMENTS}, tips={n: r3(x) for n, x in tips.items()},
             hulls={n: r3(H[n]) for n in fit.SEGMENTS}, eyes=r3(eyes))
    for s in "lr":
        n, across, grip, axes = hand_frame(J, fingers, s)
        d[f"grip_{s}"] = r3(grip)
        d[f"palm_{s}"] = r3(n)
        d[f"grip_axis_{s}"] = r3(across)
        d.setdefault("fingers", {})[s] = {k: r3(q) for k, q in fingers[s].items()}
        d.setdefault("finger_axes", {})[s] = {k: r3(q) for k, q in axes.items()}
        up, fo = J[f"farm_{s}"] - J[f"uarm_{s}"], J[f"hand_{s}"] - J[f"farm_{s}"]
        e = np.cross(up, fo)
        d.setdefault("flex_axes", {})[f"farm_{s}"] = r3(e / np.linalg.norm(e))
        d["flex_axes"][f"shank_{s}"] = [1.0, 0.0, 0.0]
    os.makedirs(OUT, exist_ok=True)
    lines = ",\n".join(f" {json.dumps(k)}: " + ("{\n" + ",\n".join(f"  {json.dumps(a)}: {json.dumps(b)}" for a, b in x.items()) + "\n }"
                       if k in ("joints", "hulls") else json.dumps(x)) for k, x in d.items())
    open(f"{OUT}/{pid}.json", "w").write("{\n" + lines + "\n}\n")
    vol = sum(ConvexHull(h).volume for h in H.values())
    print(pid, "points", max(len(h) for h in H.values()), "hull litres", round(vol * 1000, 1),
          "flesh litres", round(F["measured"][1], 1), "sole y", H["foot_l"][:, 1].min().round(4))


if __name__ == "__main__":
    for pid in sys.argv[1:] or fit.PEOPLE:
        write(pid)
