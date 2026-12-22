"""MakeHuman hm08 body (CC0 data shipped in the anny wheel) as plain numpy.

Frame is the project's: metres, Y up, faces +Z, left side +X.
"""
import gzip, json, os
import numpy as np

DL = os.environ.get("PEOPLE_DL", "/tmp/dl/people")
MH = f"{DL}/anny/anny/data/mpfb2"
N_BODY = 13380


def _load_obj(path):
    v, vt, f, ft, groups, g = [], [], [], [], [], None
    for line in open(path):
        p = line.split()
        if not p:
            continue
        if p[0] == "v":
            v.append([float(x) for x in p[1:4]])
        elif p[0] == "vt":
            vt.append([float(x) for x in p[1:3]])
        elif p[0] == "g":
            g = p[1]
        elif p[0] == "f":
            c = [q.split("/") for q in p[1:]]
            f.append([int(q[0]) - 1 for q in c])
            ft.append([int(q[1]) - 1 for q in c])
            groups.append(g)
    return np.array(v) * 0.1, np.array(vt), f, ft, groups


_cache = {}


def base():
    if "base" not in _cache:
        _cache["base"] = _load_obj(f"{MH}/3dobjs/base.obj")
        _cache["groups"] = json.load(open(f"{MH}/mesh_metadata/basemesh_vertex_groups.json"))
        _cache["rig"] = json.load(open(f"{MH}/rigs/standard/rig.default.json"))
        _cache["weights"] = json.load(open(f"{MH}/rigs/standard/weights.default.json"))["weights"]
    return _cache["base"]


def group(name):
    base()
    return np.concatenate([np.arange(a, b + 1) for a, b in _cache["groups"][name]])


def target(rel):
    key = "t:" + rel
    if key not in _cache:
        if rel.startswith("faceunits/"):
            path, opener = f"{DL}/anny/anny/data/faceunits01/targets/{rel}.target", open
        else:
            path, opener = f"{MH}/targets/{rel}.target.gz", gzip.open
        rows = [l.split() for l in opener(path, "rt") if l.strip() and l[0] != "#"]
        idx = np.array([int(r[0]) for r in rows], int)
        off = np.array([[float(x) for x in r[1:4]] for r in rows]).reshape(-1, 3) * 0.1
        _cache[key] = (idx, off)
    return _cache[key]


def offsets(details, n):
    """Summed vertex offsets of {target: amount}."""
    d = np.zeros((n, 3))
    for rel, w in details.items():
        i, o = target(rel)
        d[i] += o * w
    return d


def _split(value, low, mid, high):
    """Weights of the three stops of a MakeHuman 0..1 slider."""
    if value < 0.5:
        return {low: 1 - value * 2, mid: value * 2}
    return {mid: 2 - value * 2, high: value * 2 - 1}


def shape(p):
    """Rest mesh of a phenotype: dict of sliders plus `details` {target path: amount}."""
    v = base()[0].copy()

    def add(rel, w):
        if w:
            i, o = target(rel)
            v[i] += o * w

    gender = {"male": p["gender"], "female": 1 - p["gender"]}
    a = p["age"]
    age = {"young": 2 - 2 * a, "old": 2 * a - 1} if a >= 0.5 else {"child": 1 - (a - .1875) / .3125, "young": (a - .1875) / .3125}
    muscle = p["muscle"] if isinstance(p["muscle"], dict) else _split(p["muscle"], "minmuscle", "averagemuscle", "maxmuscle")
    weight = _split(p["weight"], "minweight", "averageweight", "maxweight")
    height = _split(p["height"], "minheight", "", "maxheight")
    prop = _split(p["proportions"], "uncommonproportions", "", "idealproportions")
    for g, wg in gender.items():
        for ag, wa in age.items():
            for r, wr in p["race"].items():
                add(f"macrodetails/{r}-{g}-{ag}", wg * wa * wr)
            for m, wm in muscle.items():
                for w, ww in weight.items():
                    k = wg * wa * wm * ww
                    add(f"macrodetails/universal-{g}-{ag}-{m}-{w}", k)
                    for h, wh in height.items():
                        if h:
                            add(f"macrodetails/height/{g}-{ag}-{m}-{w}-{h}", k * wh)
                    for q, wq in prop.items():
                        if q:
                            add(f"macrodetails/proportions/{g}-{ag}-{m}-{w}-{q}", k * wq)
                    if g == "female" and "cup" in p:
                        cup = _split(p["cup"], "mincup", "", "maxcup")
                        for c, wc in cup.items():
                            if c:
                                add(f"breast/{g}-{ag}-{m}-{w}-{c}-averagefirmness", k * wc)
    for rel, w in p.get("details", {}).items():
        if not len(target(rel)[0]):
            raise KeyError(rel)
        add(rel, w)
    return v


def _strategy(s, v):
    if s["strategy"] == "CUBE":
        return v[group(s["cube_name"])].mean(0)
    if s["strategy"] == "MEAN":
        return v[s["vertex_indices"]].mean(0)
    return v[s["vertex_index"]]


def rig(v):
    """{bone: (parent, head, tail)} of the 163-bone MakeHuman rig fitted to v."""
    base()
    return {n: (b["parent"], _strategy(b["head"], v), _strategy(b["tail"], v)) for n, b in _cache["rig"].items()}


def rig_weights():
    base()
    return _cache["weights"]


def rot(axis, ang):
    axis = np.asarray(axis, float) / np.linalg.norm(axis)
    K = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + np.sin(ang) * K + (1 - np.cos(ang)) * K @ K


def between(a, b):
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    c = np.cross(a, b)
    s = np.linalg.norm(c)
    return np.eye(3) if s < 1e-9 else rot(c, np.arctan2(s, a @ b))


def pose(v, rotations):
    """Linear blend skinning of every vertex, helpers included, by world-space bone rotations."""
    r = rig(v)
    done = {}

    def xf(n):
        if n not in done:
            parent, head, _ = r[n]
            R, t = xf(parent) if parent else (np.eye(3), np.zeros(3))
            L = rotations.get(n, np.eye(3))
            R2 = L @ R
            p = R @ head + t
            done[n] = (R2, p - R2 @ head)
        return done[n]

    acc, tot = np.zeros_like(v), np.zeros(len(v))
    for n, pairs in rig_weights().items():
        if not pairs or n not in r:
            continue
        i = np.array([q[0] for q in pairs])
        w = np.array([q[1] for q in pairs])
        R, t = xf(n)
        acc[i] += w[:, None] * (v[i] @ R.T + t)
        tot[i] += w
    ok = tot > 1e-6
    out = v.copy()
    out[ok] = acc[ok] / tot[ok, None]
    # joint cubes carry no weights in the file: move each with the bone that starts there
    for n, b in _cache["rig"].items():
        for end in ("head", "tail"):
            s = b[end]
            if s["strategy"] == "CUBE":
                i = group(s["cube_name"])
                if not ok[i].any():
                    R, t = xf(n)
                    out[i] = v[i] @ R.T + t
                    if end == "head":
                        ok[i] = True
    return out


def body_faces():
    v, vt, f, ft, _ = base()
    keep = [k for k, q in enumerate(f) if max(q) < N_BODY]
    return [f[k] for k in keep], [ft[k] for k in keep]


def tris(faces):
    out = []
    for q in faces:
        for k in range(1, len(q) - 1):
            out.append([q[0], q[k], q[k + 1]])
    return np.array(out)


def volume(v, t):
    a, b, c = v[t[:, 0]], v[t[:, 1]], v[t[:, 2]]
    return np.einsum("ij,ij->i", a, np.cross(b, c)).sum() / 6
