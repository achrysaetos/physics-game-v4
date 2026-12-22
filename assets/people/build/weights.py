"""Skin weights for the runtime skeleton: 22 segments, fingers, eyes and eight helpers that spread roll and knee bend."""
import numpy as np
import scipy.sparse as sp
from scipy.spatial import cKDTree
import body as B
import fit
from tailor import smooth
from spec_weights import segment_weights

FING = ("thumb", "index", "middle", "ring", "little")
HELP = [f"{n}_{s}" for s in "lr" for n in ("twist_uarm", "twist_farm", "twist_thigh", "bend_shank")]
JOINTS = list(fit.SEGMENTS) + [f"finger_{s}_{f}_{k}" for s in "lr" for f in FING for k in range(3)] + ["eye_l", "eye_r"] + HELP
IX = {n: i for i, n in enumerate(JOINTS)}


def rest_points(form):
    """Rest position of every joint."""
    P = {n: np.asarray(form.J[n], float) for n in fit.SEGMENTS}
    for s in "lr":
        for f in FING:
            for k in range(3):
                P[f"finger_{s}_{f}_{k}"] = np.asarray(form.fingers[s][f][k])
        P[f"twist_uarm_{s}"], P[f"twist_farm_{s}"] = P[f"uarm_{s}"], P[f"farm_{s}"]
        P[f"twist_thigh_{s}"], P[f"bend_shank_{s}"] = P[f"thigh_{s}"], P[f"shank_{s}"]
    P["eye_l"], P["eye_r"] = (np.asarray(e) for e in form.eyes)
    return np.array([P[n] for n in JOINTS])


def parents():
    out = []
    for n in JOINTS:
        if n in fit.SEGMENTS:
            p = fit.PARENT.get(n)
        elif n.startswith("finger"):
            s, f, k = n.split("_")[1:]
            p = f"hand_{s}" if k == "0" else f"finger_{s}_{f}_{int(k) - 1}"
        elif n.startswith("eye"):
            p = "head"
        else:
            p = {"twist_uarm": "clav", "twist_farm": "uarm", "twist_thigh": "pelvis", "bend_shank": "thigh"}[n[:-2]]
            p += "" if p == "pelvis" else n[-2:]
        out.append(-1 if p is None else IX[p])
    return out


def unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def limb(v, a, b):
    """Position of points along a bone: 0 at joint a, 1 at joint b."""
    d = b - a
    return (v - a) @ d / (d @ d)


def body(form):
    """(N_BODY, joints) weights for the bare body in rest pose."""
    v, J, k = form.v, form.J, form.k
    W = {n: w.copy() for n, w in segment_weights().items()}
    out = np.zeros((len(v), len(JOINTS)))
    y = v[:, 1]
    waist = J["thigh_l"][1] + .108 * k
    # the trunk bends in three places, softly, and the belt line stays with the pelvis
    s1 = smooth(y, waist - .005, waist + .115 * k)
    s2 = smooth(y, J["thorax"][1] - .035 * k, J["thorax"][1] + .075 * k)
    s3 = smooth(y, J["chest"][1] - .050 * k, J["chest"][1] + .055 * k)
    for n, w in (("pelvis", 1 - s1), ("abdomen", s1 * (1 - s2)), ("thorax", s2 * (1 - s3)), ("chest", s3)):
        out[:, IX[n]] = W["torso"] * w
    out[:, IX["neck"]], out[:, IX["head"]] = W["neck"], W["head"]
    rig = B.rig_weights()
    for s in "lr":
        S = s.upper()
        for n in ("clav", "foot", "toes"):
            out[:, IX[f"{n}_{s}"]] = W[f"{n}_{s}"]
        A, E, H = J[f"uarm_{s}"], J[f"farm_{s}"], J[f"hand_{s}"]
        t = limb(v, A, E)
        g = smooth(t, .08, .72)
        w = W[f"uarm_{s}"]
        out[:, IX[f"uarm_{s}"]], out[:, IX[f"twist_uarm_{s}"]] = w * g, w * (1 - g)
        g = smooth(limb(v, E, H), .12, .88)
        w = W[f"farm_{s}"]
        out[:, IX[f"farm_{s}"]], out[:, IX[f"twist_farm_{s}"]] = w * g, w * (1 - g)
        T, K, F = J[f"thigh_{s}"], J[f"shank_{s}"], J[f"foot_{s}"]
        g = smooth(limb(v, T, K), .05, .75)
        w = W[f"thigh_{s}"]
        out[:, IX[f"thigh_{s}"]], out[:, IX[f"twist_thigh_{s}"]] = w * g, w * (1 - g)
        # knee: a band that follows half the bend, wider in front where the kneecap rides
        w = W[f"thigh_{s}"] + W[f"shank_{s}"]
        d = limb(v, K, F) * np.linalg.norm(F - K)
        front = smooth(v[:, 2] - K[2], -.01, .04)
        half = .040 * k * (1 + .5 * front)
        down = smooth(d, 0, 2 * half)                   # bend_shank to shank
        upw = 1 - smooth(-d, 0, 2 * half)               # thigh to bend_shank
        knee = (abs(d) < .2) & (w > .5)
        th = out[:, IX[f"thigh_{s}"]] + out[:, IX[f"twist_thigh_{s}"]]
        r = np.divide(out[:, IX[f"twist_thigh_{s}"]], th, out=np.zeros_like(th), where=th > 1e-6)
        a, b = w * (1 - upw), w * down
        m = w * upw * (1 - down)
        out[:, IX[f"shank_{s}"]] = np.where(knee, b, W[f"shank_{s}"])
        out[:, IX[f"bend_shank_{s}"]] = np.where(knee, m, 0)
        out[:, IX[f"thigh_{s}"]] = np.where(knee, a * (1 - r), out[:, IX[f"thigh_{s}"]])
        out[:, IX[f"twist_thigh_{s}"]] = np.where(knee, a * r, out[:, IX[f"twist_thigh_{s}"]])
        # fingers from the MakeHuman hand, palm and metacarpals stay with the hand
        fing = np.zeros(len(v))
        for i, f in enumerate(FING):
            for j in range(3):
                q = rig[f"finger{i + 1}-{j + 1}.{S}"]
                x = np.zeros(len(v))
                for vi, wt in q:
                    if vi < len(v):
                        x[vi] = wt
                out[:, IX[f"finger_{s}_{f}_{j}"]] = x
                fing += x
        out[:, IX[f"hand_{s}"]] = np.maximum(W[f"hand_{s}"] - fing, 0)
        knuckles(v, out, J[f"hand_{s}"], form.fingers[s], s, k)
    return out / np.maximum(out.sum(1, keepdims=True), 1e-9)


def knuckles(v, W, wrist, fingers, s, k):
    """Shares the back of the hand out to the four fingers, so that they fold at the knuckles and not where they part."""
    four = FING[1:]
    q = {f: np.asarray(fingers[f], float) for f in four}
    hand = IX[f"hand_{s}"]
    old = np.stack([sum(W[:, IX[f"finger_{s}_{f}_{j}"]] for j in range(3)) for f in four], 1)
    near = (W[:, hand] + old.sum(1) > .01) & (np.linalg.norm(v - wrist, axis=1) < .16 * k)
    x = v[near]
    over = unit(np.cross(q["index"][0] - wrist, q["little"][0] - wrist))
    along, aside = [], []
    for f in four:
        a, b, c = wrist, q[f][0], q[f][1]
        u = unit(c - b)
        s_ = (x - b) @ u
        # before the knuckle the ray runs to the wrist, past it along the finger
        lat = unit(np.cross(over, np.where(s_[:, None] > 0, u, unit(b - a))))
        along.append(s_)
        aside.append(np.abs(((x - b) * lat).sum(1)))
    along, aside = np.stack(along, 1), np.stack(aside, 1)
    whose = np.exp(-(aside / (.0052 * k)) ** 2 / 2) + 1e-12
    whose /= whose.sum(1, keepdims=True)
    known = old[near].sum(1, keepdims=True)
    whose = whose * (1 - known) + old[near]
    bent = smooth(along, -.009 * k, .010 * k) * (1 - smooth(aside, .012 * k, .024 * k) * (1 - known))
    free = W[near, hand] + known[:, 0]                                  # what the thumb and the wrist leave
    share = np.maximum(whose * bent * free[:, None], old[near] * bent)
    share /= np.maximum(share.sum(1) / np.maximum(free, 1e-9), 1)[:, None]
    at = np.flatnonzero(near)
    for i, f in enumerate(four):
        js = [IX[f"finger_{s}_{f}_{j}"] for j in range(3)]
        W[at, js[0]] = np.maximum(share[:, i] - W[at, js[1]] - W[at, js[2]], 0)
    W[at, hand] = np.maximum(free - sum(W[at, IX[f"finger_{s}_{f}_{j}"]] for f in four for j in range(3)), 0)


# which body parts may drive each piece of clothing
ALLOW = {
    "leg": ("pelvis", "abdomen", "thigh", "shank", "foot", "twist_thigh", "bend_shank"),
    "waist": ("pelvis", "abdomen"),
    "trunk": ("pelvis", "abdomen", "thorax", "chest", "clav", "uarm", "twist_uarm"),
    "sleeve": ("clav", "chest", "thorax", "uarm", "twist_uarm", "twist_farm", "farm"),
    "collar": ("chest", "clav", "neck"),
    "boot": ("foot", "toes", "shank"),
}


def garment(form, Wb, v, part, side, rounds=8, faces=None, k=10):
    """Weights for cloth vertices from the nearest skin. `side` is an array of 'l', 'r' or '' per vertex."""
    if part == "loose":
        # a trunk that hangs free below the waist: the hem goes with the thighs under it
        s = np.full(len(v), "")
        hem = .85 * smooth(form.J["thigh_l"][1] + .03 * form.k - v[:, 1], 0, .10 * form.k)[:, None]
        left = smooth(v[:, 0], -.06, .06)[:, None]
        legs = left * garment(form, Wb, v, "leg", s + "l", 0) + (1 - left) * garment(form, Wb, v, "leg", s + "r", 0)
        W = (1 - hem) * garment(form, Wb, v, "trunk", side, 0) + hem * legs
        return relax(v, faces, W, rounds) if rounds and faces is not None else W
    out = np.zeros((len(v), len(JOINTS)))
    tot = Wb
    for sd in np.unique(side):
        ok = np.array([any(n == a or n == f"{a}_{sd}" or (sd == "" and n[:-2] == a) for a in ALLOW[part]) for n in JOINTS])
        share = tot[:, ok].sum(1)
        src = np.flatnonzero(share > .55)
        if part == "leg":
            src = src[(form.v[src, 0] * (1 if sd == "l" else -1)) > -.02]
        m = np.flatnonzero(side == sd)
        d, i = cKDTree(form.v[src]).query(v[m], k=k)
        w = 1 / (d + .012) ** 2
        W = (tot[src][:, ok][i] * w[..., None]).sum(1)
        full = np.zeros((len(m), len(JOINTS)))
        full[:, ok] = W
        out[m] = full / np.maximum(full.sum(1, keepdims=True), 1e-9)
    if rounds and faces is not None:
        out = relax(v, faces, out, rounds)
    return out


def relax(v, faces, W, rounds, amount=.6):
    """Smooths weights over the mesh, joining vertices that share a place."""
    _, ids = np.unique(np.round(v * 2e4).astype(np.int64), axis=0, return_inverse=True)
    ids = ids.reshape(-1)
    n = ids.max() + 1
    f = ids[faces]
    e = np.vstack([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
    M = sp.coo_matrix((np.ones(2 * len(e)), (np.r_[e[:, 0], e[:, 1]], np.r_[e[:, 1], e[:, 0]])), (n, n)).tocsr()
    M.data[:] = 1
    M = sp.diags(1 / np.maximum(np.asarray(M.sum(1)).ravel(), 1)) @ M
    X = np.zeros((n, W.shape[1]))
    X[ids] = W
    for _ in range(rounds):
        X = (1 - amount) * X + amount * (M @ X)
    return X[ids]


def top4(W):
    """(N, 4) joint indices and weights that sum to one."""
    i = np.argsort(-W, axis=1)[:, :4]
    w = np.take_along_axis(W, i, 1)
    w[w < .004] = 0
    w /= w.sum(1, keepdims=True)
    i[w == 0] = 0
    return i.astype(np.uint8), w.astype(np.float32)


# --- posing, the same arithmetic as the runtime ---------------------------------------------------------------------

def quat(R):
    from scipy.spatial.transform import Rotation
    q = Rotation.from_matrix(R).as_quat()
    return q if q[3] >= 0 else -q


def mat(q):
    from scipy.spatial.transform import Rotation
    return Rotation.from_quat(q).as_matrix()


def pose(form, local, curl=None, root=np.zeros(3)):
    """World matrices of every joint. `local` {segment: rotation relative to its parent, rest axes}; `curl` {side: [5]}."""
    P = rest_points(form)
    par = parents()
    R, t = np.zeros((len(JOINTS), 3, 3)), np.zeros((len(JOINTS), 3))
    CURL = dict(thumb=(.35, .65, .95), index=(1.25, 1.65, 1.05), middle=(1.4, 1.7, 1.1), ring=(1.45, 1.7, 1.1), little=(1.45, 1.65, 1.1))
    for i, n in enumerate(JOINTS):
        p = par[i]
        L = local.get(n, np.eye(3))
        if n.startswith("finger"):
            _, s, f, k = n.split("_")
            c = (curl or {}).get(s, [.15] * 5)[FING.index(f)]
            L = local.get(n, B.rot(form.axes[s][f], c * CURL[f][int(k)]))
        if n in HELP:
            continue
        R[i] = L if p < 0 else R[p] @ L
        t[i] = P[i] + root if p < 0 else t[p] + R[p] @ (P[i] - P[p])
    for n in HELP:
        i, s = IX[n], n[-1]
        a, c, to = {"twist_uarm": ("clav", "uarm", "farm"), "twist_farm": ("uarm", "farm", "hand"), "twist_thigh": ("pelvis", "thigh", "shank"),
                    "bend_shank": ("thigh", "shank", None)}[n[:-2]]
        a, c = IX[a if a == "pelvis" else f"{a}_{s}"], IX[f"{c}_{s}"]
        rel = quat(R[a].T @ R[c])
        from scipy.spatial.transform import Rotation as Ro
        if to:
            ax = P[IX[f"{to}_{s}"]] - P[c]
            ax /= np.linalg.norm(ax)
            d = rel[:3] @ ax
            roll = np.r_[ax * d, rel[3]]
            roll /= np.linalg.norm(roll)
            roll = roll if roll[3] >= 0 else -roll
            swing = mat(rel) @ mat(roll).T
            half = Ro.from_rotvec(Ro.from_quat(roll).as_rotvec() * .5).as_matrix()
            R[i] = R[a] @ swing @ half
        else:
            R[i] = R[a] @ Ro.from_rotvec(Ro.from_quat(rel).as_rotvec() * .5).as_matrix()
        t[i] = t[c]
    return R, t - np.einsum("nij,nj->ni", R, P)


def skin(v, n, idx, w, R, t):
    out, on = np.zeros_like(v), np.zeros_like(v)
    for k in range(4):
        out += w[:, k:k + 1] * (np.einsum("nij,nj->ni", R[idx[:, k]], v) + t[idx[:, k]])
        on += w[:, k:k + 1] * np.einsum("nij,nj->ni", R[idx[:, k]], n)
    return out, on / np.maximum(np.linalg.norm(on, axis=1, keepdims=True), 1e-9)
