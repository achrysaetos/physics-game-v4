"""Skin: head, neck and hands cut from the fitted body, smoothed, thinned for the game, unwrapped into one atlas."""
import sys
sys.path.insert(0, "/tmp/people/site")
import numpy as np
import scipy.sparse as sp
from scipy.interpolate import PchipInterpolator
import body as B
import fit
import atlas as A
from tailor import smooth

RES = 2048
Q = np.array(fit.FACES)
QUV = np.array(fit.FACES_UV)
VT = B.base()[1] * [1, -1] + [0, 1]            # v down, like the images

BLINK = {"faceunits/eyeBlinkLeft": 1.0, "faceunits/eyeBlinkRight": 1.0}
MORPHS = {
    "lids_shut": BLINK,
    "jaw_open": {"faceunits/jawOpen": 0.85, "faceunits/mouthLowerDownLeft": 0.15, "faceunits/mouthLowerDownRight": 0.15},
    "grimace": {"faceunits/eyeSquintLeft": 0.9, "faceunits/eyeSquintRight": 0.9, "faceunits/browDownLeft": 0.8, "faceunits/browDownRight": 0.8,
                "faceunits/noseSneerLeft": 0.7, "faceunits/noseSneerRight": 0.7, "faceunits/mouthStretchLeft": 0.7, "faceunits/mouthStretchRight": 0.7,
                "faceunits/mouthUpperUpLeft": 0.45, "faceunits/mouthUpperUpRight": 0.45, "faceunits/mouthLowerDownLeft": 0.55,
                "faceunits/mouthLowerDownRight": 0.55, "faceunits/cheekSquintLeft": 0.8, "faceunits/cheekSquintRight": 0.8},
}

# island in MakeHuman UV (found by a texel inside it) -> atlas placement: scale and top-left corner
PLACE = [
    ("head", (.80, .50), 1.44, (.004, .015)), ("hand_l", (.64, .90), 1.90, (.520, .012)), ("hand_r", (.47, .90), 1.90, (.520, .372)),
    ("neck", (.38, .10), 1.27, (.520, .742)), ("wrist_l", (.73, .17), 1.35, (.905, .012)), ("wrist_r", (.03, .17), 1.35, (.905, .140)),
    ("socket_l", (.12, .41), .85, (.905, .270)), ("socket_r", (.045, .41), .85, (.905, .360)), ("mouth", (.84, .93), .54, (.905, .450)),
]


# MakeHuman gives the scalp as much of the head's island as the face. Hair hides the scalp, so squeeze it. (x runs crown to neck, y ear to ear)
STRETCH = [PchipInterpolator([0, .15, .32, .90, 1], [0, .075, .18, .885, 1]), PchipInterpolator([0, .15, .29, .5, .71, .85, 1], [0, .085, .195, .5, .805, .915, 1])]


def catmull(q, n):
    """Sparse Catmull-Clark step for vertices, and the refined quads. Corners keep the order (corner, edge, face, edge)."""
    f = len(q)
    e = np.sort(np.stack([q, np.roll(q, -1, 1)], -1).reshape(-1, 2), 1)
    ue, inv, cnt = np.unique(e, axis=0, return_inverse=True, return_counts=True)
    inv = inv.reshape(f, 4)
    ne = len(ue)
    ones = np.ones
    Fm = sp.csr_matrix((ones(4 * f) / 4, (np.repeat(np.arange(f), 4), q.ravel())), (f, n))
    mid = sp.csr_matrix((ones(2 * ne) / 2, (np.repeat(np.arange(ne), 2), ue.ravel())), (ne, n))
    ef = sp.csr_matrix((ones(4 * f), (inv.ravel(), np.repeat(np.arange(f), 4))), (ne, f))
    inner = (cnt == 2).astype(float)
    Em = sp.diags(1 - 0.5 * inner) @ mid + sp.diags(0.25 * inner) @ ef @ Fm
    vf = sp.csr_matrix((ones(4 * f), (q.ravel(), np.repeat(np.arange(f), 4))), (n, f))
    ve = sp.csr_matrix((ones(2 * ne), (ue.ravel(), np.repeat(np.arange(ne), 2))), (n, ne))
    val = np.maximum(np.asarray(vf.sum(1)).ravel(), 1)
    vale = np.maximum(np.asarray(ve.sum(1)).ravel(), 1)
    rim = np.zeros(n, bool)
    rim[ue[cnt == 1].ravel()] = True
    be = sp.csr_matrix((ones(2 * (cnt == 1).sum()), (ue[cnt == 1].ravel(), np.repeat(np.flatnonzero(cnt == 1), 2))), (n, ne))
    I = sp.identity(n, format="csr")
    Vin = sp.diags(1 / val**2) @ vf @ Fm + sp.diags(2 / (val * vale)) @ ve @ mid + sp.diags((val - 3) / val) @ I
    Vb = 0.5 * I + 0.25 * be @ mid
    Vm = sp.diags((~rim).astype(float)) @ Vin + sp.diags(rim.astype(float)) @ Vb
    S = sp.vstack([Vm, Em, Fm]).tocsr()
    a, b = np.arange(n), n + inv
    c = n + ne + np.arange(f)
    out = np.stack([np.stack([q[:, k], b[:, k], c, b[:, (k + 3) % 4]], 1) for k in range(4)], 1).reshape(-1, 4)
    return S, out


def split_uv(uv):
    """Corner UVs (F, 4, 2) of the refined quads."""
    m = 0.5 * (uv + np.roll(uv, -1, 1))
    c = uv.mean(1)
    return np.stack([np.stack([uv[:, k], m[:, k], c, m[:, (k + 3) % 4]], 1) for k in range(4)], 1).reshape(-1, 4, 2)


def islands(faces):
    parent = np.arange(len(VT))
    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    for g in QUV[faces]:
        for a in g[1:]:
            parent[root(a)] = root(g[0])
    return np.array([root(g[0]) for g in QUV[faces]])


def select(form, neck_drop, sleeve=0.080):
    """Faces that show: head, neck down to the collar opening, hands and a cuff's depth of wrist."""
    v, W, J = form.v, form.W, form.J
    c = v[Q].mean(1)
    keep = (W["head"][Q].mean(1) + W["neck"][Q].mean(1) > .3) | ((c[:, 1] > J["neck"][1] - neck_drop) & (abs(c[:, 0]) < .13 * form.k))
    for s in "lr":
        keep |= (W[f"hand_{s}"][Q].mean(1) > .3) | ((W[f"farm_{s}"][Q].mean(1) > .3) & (np.linalg.norm(c - J[f"hand_{s}"], axis=1) < sleeve))
    return np.flatnonzero(keep)


def pack(faces):
    """Atlas UV per face corner."""
    lab = islands(faces)
    uv = VT[QUV[faces]]
    out = np.zeros_like(uv)
    for name, at, s, corner in PLACE:
        # the island whose face centre is nearest the probe point
        l = lab[np.argmin(np.linalg.norm(uv.mean(1) - at, axis=1))]
        m = lab == l
        t = uv[m] - uv[m].reshape(-1, 2).min(0)
        if name == "head":
            size = t.reshape(-1, 2).max(0)
            t = np.stack([STRETCH[k](t[..., k] / size[k]) * size[k] for k in (0, 1)], -1)
        out[m] = t * s + corner
    return out


def tri(q):
    return np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])


def tri_corners(a):
    """(F, 4, ...) corner data to (2F, 3, ...) in the order of tri()."""
    return np.concatenate([a[:, [0, 1, 2]], a[:, [0, 2, 3]]])


def normals(v, t):
    n = np.zeros_like(v)
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    for k in range(3):
        np.add.at(n, t[:, k], fn)
    return A.unit(n)


def thin(v, quads, uv, budget, protect):
    """Quadric decimation in Blender. Returns vertices, triangles, corner UVs. `protect` 0..1 keeps detail."""
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True)
    m = bpy.data.meshes.new("m")
    m.from_pydata((v * 100).tolist(), [], quads.tolist())
    m.uv_layers.new(name="UVMap").data.foreach_set("uv", uv.reshape(-1).astype(np.float32))
    o = bpy.data.objects.new("m", m)
    bpy.context.scene.collection.objects.link(o)
    g = o.vertex_groups.new(name="keep")
    for level in np.unique(np.round(protect, 1)):
        g.add(np.flatnonzero(np.round(protect, 1) == level).tolist(), float(level), "REPLACE")
    d = o.modifiers.new("d", "DECIMATE")
    d.ratio = budget / (2 * len(quads))
    d.use_collapse_triangulate = True
    d.vertex_group = "keep"
    d.invert_vertex_group = True
    d.vertex_group_factor = 6
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    e.calc_loop_triangles()
    x = np.empty(len(e.vertices) * 3, np.float32)
    e.vertices.foreach_get("co", x)
    t = np.empty(len(e.loop_triangles) * 3, np.int32)
    e.loop_triangles.foreach_get("vertices", t)
    lp = np.empty(len(e.loop_triangles) * 3, np.int32)
    e.loop_triangles.foreach_get("loops", lp)
    u = np.empty(len(e.loops) * 2, np.float32)
    e.uv_layers[0].data.foreach_get("uv", u)
    return x.reshape(-1, 3).astype(float) / 100, t.reshape(-1, 3), u.reshape(-1, 2)[lp].reshape(-1, 3, 2).astype(float)


def locate_uv(p, uv):
    """Triangle and barycentrics of atlas points p. The atlas keeps lips and lids apart where space does not."""
    flat = np.concatenate([uv.reshape(-1, 2), np.zeros((3 * len(uv), 1))], 1)
    return locate(np.c_[p, np.zeros(len(p))], flat, np.arange(len(flat)).reshape(-1, 3))


def locate(p, v, t):
    """Nearest triangle and barycentrics of points p on mesh (v, t)."""
    import bpy  # noqa: F401, provides mathutils
    from mathutils.bvhtree import BVHTree
    bvh = BVHTree.FromPolygons(v.tolist(), t.tolist())
    idx, at = np.zeros(len(p), int), np.zeros((len(p), 3))
    for i, q in enumerate(p):
        loc, _, k, _ = bvh.find_nearest(q)
        idx[i], at[i] = k, loc
    a, b, c = (v[t[idx, k]] for k in range(3))
    n = np.cross(b - a, c - a)
    d = np.maximum((n * n).sum(1), 1e-18)
    wa = (np.cross(c - b, at - b) * n).sum(1) / d
    wb = (np.cross(a - c, at - c) * n).sum(1) / d
    w = np.clip(np.stack([wa, wb, 1 - wa - wb], 1), 0, 1)
    return idx, w / w.sum(1, keepdims=True)


def build(form, neck_drop=0.075, budget=26000):
    """Everything about the skin except its paint."""
    faces = select(form, neck_drop)
    q0, uv0 = Q[faces], pack(faces)
    mhuv = VT[QUV[faces]]
    used, q = np.unique(q0, return_inverse=True)
    q = q.reshape(q0.shape)
    v = form.v[used].copy()
    # the forearm slims inside the cuff, which slides over it when the wrist bends
    nv = normals(form.v, tri(Q))[used]
    for s in "lr":
        a, b = form.J[f"hand_{s}"], form.J[f"farm_{s}"]
        up = (v - a) @ A.unit(b - a) * (form.W[f"farm_{s}"][used] + form.W[f"hand_{s}"][used] > .5)
        v -= nv * (.0055 * smooth(up, .018, .045))[:, None]
    # and the shoulders give way where a collar covers them
    k = form.k
    v -= nv * (.0065 * smooth(abs(v[:, 0]), .060 * k, .078 * k) * smooth(form.J["neck"][1] + .055 * k - v[:, 1], 0, .02) * (form.W["head"][used] < .5) * (abs(v[:, 0]) < .2 * k))[:, None]
    S1, q1 = catmull(q, len(v))
    S2, q2 = catmull(q1, S1.shape[0])
    uv1, uv2 = split_uv(uv0), split_uv(split_uv(uv0))
    mh2 = split_uv(split_uv(mhuv))
    S = S2 @ S1
    hi, mid = S @ v, S1 @ v
    # detail matters on the face and the fingers
    W = form.W
    ball, J = form.eyes, form.J
    face = np.exp(-((mid - (ball.mean(0) + [0, -.045, 0.01])) ** 2).sum(1) / .055**2)
    hands = S1 @ (W["hand_l"] + W["hand_r"])[used]
    ears = np.exp(-((abs(mid) - [.076 * form.k, ball[0, 1] - .012, J["head"][2] + .012]) ** 2).sum(1) / .026**2)
    keep = np.clip(0.15 + 0.80 * face + 0.45 * hands + 0.5 * ears, 0, 1)
    lv, lt, luv = thin(mid, q1, uv1, budget, keep)
    t1 = tri(q1)
    first = np.zeros((len(lv), 2))
    first[lt.ravel()] = luv.reshape(-1, 2)
    idx, w = locate_uv(first, tri_corners(uv1))
    pull = lambda a: (a[t1[idx]] * w[..., None]).sum(1) if a.ndim == 2 else (a[t1[idx]] * w).sum(1)
    t2 = tri(q2)
    nh = normals(hi, t2)
    nm = normals(mid, t1)
    import eyes as E
    morph = {}
    for name, units in MORPHS.items():
        to = mid + S1 @ (B.offsets(units, len(form.F["v"]))[:B.N_BODY][used] * form.k)
        morph[name] = pull(E.clear_lids(to, mid, form.F["balls"]) - mid)
    body_idx = dict(used=used, S1=S1, idx=idx, w=w, t1=t1)
    return dict(hi=hi, hi_n=nh, hi_t=t2, hi_uv=tri_corners(uv2), hi_mh=tri_corners(mh2), v=lv, t=lt, uv=luv, n=A.unit(pull(nm)),
                morph=morph, map=body_idx, faces=faces)


def from_body(skin, a):
    """Carry a per-body-vertex attribute onto the low skin mesh."""
    m = skin["map"]
    b = m["S1"] @ a[m["used"]]
    k = b[m["t1"][m["idx"]]]
    return (k * (m["w"][..., None] if k.ndim == 3 else m["w"])).sum(1)
