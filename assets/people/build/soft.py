"""Writes what the simulation needs to move a person's clothes: a coarse cage over each garment and how the drawn mesh hangs on it.

    node unpack.mjs ../../../web/public/assets/people/p01.glb /tmp/people/soft/p01 && /opt/bl/bin/python soft.py p01

Reads the finished GLB, so it must run again whenever that is rebuilt. Formats: sim/src/soft/README.md.
"""
import json, os, re, struct, sys
import numpy as np
from scipy.sparse import coo_matrix, csr_matrix
from scipy.sparse.csgraph import connected_components, dijkstra
from scipy.spatial import cKDTree
import body as B
import fit
import layers
import looks
import tailor as T
import weights as Wt

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = f"{HERE}/../../../web/public/assets/people/soft"
RAW = "/tmp/people/soft"
HABIT = .1
HAND = {i for i, b in enumerate(Wt.JOINTS) if 22 <= i < 52 or b.startswith("hand")}
# areal density kg/m2, bending rigidity N m
FABRIC = {"shirting": (.16, 1.1e-5), "twill": (.24, 2.2e-5), "denim": (.42, 6e-5), "canvas": (.34, 7e-5), "jersey": (.18, 6e-6), "fleece": (.32, 3e-5)}
REACH = 8           # cage nodes a drawn vertex hangs on
TARGETS = 8
# Sleeves end at the wrist: the drawn cloth goes with the forearm where the art has it follow the hand. The page does the same (`skinned` in web/src/render/world.ts).
WRIST = np.array([Wt.IX["farm_" + (re.search("_([lr])", b)[1])] if i in HAND else i for i, b in enumerate(Wt.JOINTS)])


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def mesh(pid, name):
    """One mesh of the unpacked GLB, or None."""
    d = f"{RAW}/{pid}"
    m = next((m for m in json.load(open(f"{d}/list.json"))["meshes"] if m["name"] == name), None)
    if not m:
        return None
    f = lambda k, w, t=np.float32: np.fromfile(f"{d}/{name}.{k}", t).reshape(-1, w)
    reach = m["drive"]["reach_m"] if m["drive"] else 1
    return dict(v=f("v", 3).astype(float), n=f("n", 3), j=f("j", 4).astype(int), w=f("w", 4).astype(float), t=f("t", 3, np.uint32).astype(int),
                folds=[f(f"p{k}", 3).astype(float) * reach for k in range(len(m["targets"]))], drive=m["drive"], material=m["material"])


def cloud(v, t, w, folds=(), h=.003, clear=.001):
    """Points spread over a surface, with everything that says where they go when the body moves."""
    P = v[t]
    n = unit(np.cross(P[:, 1] - P[:, 0], P[:, 2] - P[:, 0]))
    k = np.clip(np.ceil(np.maximum(np.linalg.norm(P[:, 1] - P[:, 0], axis=1), np.linalg.norm(P[:, 2] - P[:, 0], axis=1)) / h), 1, 12).astype(int)
    tri, at = [], []
    for m in np.unique(k):
        q = np.flatnonzero(k == m)
        for i in range(m):
            for j in range(m - i):
                a, b = (i + 1 / 3) / m, (j + 1 / 3) / m
                tri.append(q)
                at.append(np.tile([1 - a - b, a, b], (len(q), 1)))
    tri, at = np.concatenate(tri), np.vstack(at)
    mix = lambda x: np.einsum("nk,nk...->n...", at, x[t[tri]])
    off = np.zeros((len(tri), TARGETS, 3), np.float32)
    for k, f in enumerate(folds):
        off[:, k] = mix(f)
    return Cloud(mix(v), n[tri], mix(w).astype(np.float32), off, np.full(len(tri), len(folds) > 0), np.full(len(tri), clear) if np.isscalar(clear) else mix(clear))


class Cloud:
    def __init__(self, *parts):
        self.p, self.n, self.w, self.folds, self.dressed, self.clear = parts

    def __add__(self, o):
        return self if o is None else Cloud(*(np.concatenate(x) for x in zip(vars(self).values(), vars(o).values())))


def dense(m):
    w = np.zeros((len(m["v"]), len(Wt.JOINTS)))
    np.add.at(w, (np.arange(len(w))[:, None], m["j"]), m["w"])
    return w


class Sheet:
    """A garment's main surface with its seams welded: positions, triangles, and distances along the cloth."""

    def __init__(self, m):
        u, first, inv = np.unique(np.round(m["v"] / 2e-5).astype(np.int64), axis=0, return_index=True, return_inverse=True)
        inv = inv.ravel()
        t = inv[m["t"]]
        t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 2] != t[:, 0])]
        e = np.vstack([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
        part = connected_components(coo_matrix((np.ones(len(e)), e.T), (len(u),) * 2), False)[1]
        main = np.bincount(part).argmax()
        keep = np.flatnonzero(part == main)
        new = np.full(len(u), -1)
        new[keep] = np.arange(len(keep))
        self.source = first[keep]                                   # a drawn vertex for every welded one
        self.of = new[inv]                                          # welded vertex of every drawn one, -1 off the main piece
        self.part = part[inv]
        self.v = m["v"][self.source]
        self.t = new[t[part[t[:, 0]] == main]]
        q = np.sort(np.vstack([self.t[:, [0, 1]], self.t[:, [1, 2]], self.t[:, [2, 0]]]), 1)
        uq, c = np.unique(q, axis=0, return_counts=True)
        self.rim = np.unique(uq[c == 1])
        self.e = uq
        self.graph = self.lengths(uq)

    def lengths(self, e):
        """Edges plus the short cut across every pair of triangles, so that paths need not zigzag."""
        v, side = self.v, {}
        i, j, d = [e[:, 0]], [e[:, 1]], [np.linalg.norm(v[e[:, 0]] - v[e[:, 1]], axis=1)]
        extra = []
        for a, b, c in self.t:
            for p, q, r in ((a, b, c), (b, c, a), (c, a, b)):
                k = (min(p, q), max(p, q))
                if k in side:
                    extra.append((k[0], k[1], side[k], r))
                side[k] = r
        x = np.array(extra)
        o, ax = v[x[:, 0]], unit(v[x[:, 1]] - v[x[:, 0]])
        flat = []
        for k in (2, 3):
            r = v[x[:, k]] - o
            s = (r * ax).sum(1)
            flat.append((s, np.linalg.norm(r - s[:, None] * ax, axis=1)))
        i.append(x[:, 2]); j.append(x[:, 3]); d.append(np.hypot(flat[0][0] - flat[1][0], flat[0][1] + flat[1][1]))
        i, j, d = map(np.concatenate, (i, j, d))
        g = coo_matrix((d, (np.minimum(i, j), np.maximum(i, j))), (len(v),) * 2)
        # duplicate entries would be added up; keep the shortest
        o = np.lexsort((g.data, g.col, g.row))
        r, c, d = g.row[o], g.col[o], g.data[o]
        first = np.r_[True, (r[1:] != r[:-1]) | (c[1:] != c[:-1])]
        g = csr_matrix((np.maximum(d[first], 1e-7), (r[first], c[first])), (len(v),) * 2)
        return (g + g.T).tocsr()

    def normals(self, rounds=0):
        v, t = self.v, self.t
        f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
        n = np.zeros_like(v)
        for k in range(3):
            np.add.at(n, t[:, k], f)
        return self.blur(unit(n), rounds, True)

    def blur(self, x, rounds, unitary=False):
        A = csr_matrix((np.ones(len(self.e)), self.e.T), (len(self.v),) * 2)
        A = A + A.T
        deg = np.maximum(np.asarray(A.sum(1)).ravel(), 1)
        for _ in range(rounds):
            y = A @ x
            x = .5 * x + .5 * (y / deg[:, None] if x.ndim > 1 else y / deg)
            if unitary:
                x = unit(x)
        return x


def scatter(s, h):
    """Nodes about h(v) apart, the rims first so that every hem and cuff has its own row."""
    g = s.graph.tocoo()
    m = csr_matrix((g.data * 2 / (h[g.row] + h[g.col]), (g.row, g.col)), g.shape)
    near = np.full(len(s.v), np.inf)
    nodes = []
    def add(i):
        nodes.append(i)
        r = dijkstra(m, indices=i, limit=near.max() if np.isfinite(near.max()) else np.inf)
        np.minimum(near, r, out=near)
    add(s.rim[np.argmin(s.v[s.rim, 1])])
    while near[s.rim].max() > .85:
        add(s.rim[np.argmax(near[s.rim])])
    rim = len(nodes)
    while near.max() > .80:
        add(int(np.argmax(near)))
    nodes = np.array(nodes)
    for _ in range(4):
        _, _, src = dijkstra(m, indices=nodes, min_only=True, return_predecessors=True)
        for k in range(rim, len(nodes)):
            q = np.flatnonzero(src == nodes[k])
            q = q[~np.isin(q, s.rim)]
            if len(q):
                nodes[k] = q[np.argmin(np.linalg.norm(s.v[q] - s.v[q].mean(0), axis=1))]
    return nodes, rim, m


def girth(P, N, x, n, r=.055):
    """Axis and radius of the cylinder that fits a cloud of surface points around x with outward normal n."""
    u = unit(np.cross(n, [0, 1, 0] if abs(n[1]) < .8 else [1, 0, 0]))
    w = np.cross(n, u)
    ok = (N @ n) > .2
    d = (P - x)[ok]
    if len(d) < 30:
        return np.array([0, 1., 0]), .15
    a, b, z = d @ u, d @ w, d @ n
    M = np.stack([a * a, 2 * a * b, b * b, a, b, np.ones_like(a)], 1)
    c = np.linalg.lstsq(M, z, rcond=None)[0]
    val, vec = np.linalg.eigh(-2 * np.array([[c[0], c[1]], [c[1], c[2]]]))
    axis = vec[0, 0] * u + vec[1, 0] * w                            # along the least curved way
    return unit(axis), float(1 / np.clip(val[1], 1 / .30, 1 / .025))


def cage(pid, name, m, solid, cover, tucked, fabric):
    s = Sheet(m)
    bones = np.array(Wt.JOINTS)
    J, W = WRIST[m["j"]][s.source], m["w"][s.source]
    arm = np.isin(bones[J], [b for b in bones if b.startswith(("uarm", "farm", "hand", "twist_uarm", "twist_farm"))])
    sleeve = (W * arm).sum(1)
    P, N = solid.p, solid.n
    tree = cKDTree(P)
    # what lies behind a point of cloth faces the way the cloth does: not the inside of a pocket
    def behind(x, n, k=48):
        d, i = tree.query(x, k)
        ok = np.einsum("nkj,nj->nk", N[i], n) > .2
        j = np.where(ok.any(1), ok.argmax(1), 0)[:, None]
        return np.take_along_axis(d, j, 1)[:, 0], np.take_along_axis(i, j, 1)[:, 0]
    d, i = behind(s.v, s.normals(6))
    gap = np.maximum(((s.v - P[i]) * N[i]).sum(1), 0)
    gap = np.where(gap > .5 * d, d, gap)
    rho, bend = FABRIC[fabric]
    lo, hi = s.v[s.rim].min(0), s.v[s.rim].max(0)
    # the hem or the ankles, the neck or the belt
    y = s.v[:, 1]
    span = y[s.rim]
    # whoever is looked at from nearest gets the finest cage
    fine = .72 if pid == "shooter" else 1.
    base = .024 * sleeve + (.034 if name == "top" else .036) * (1 - sleeve)
    slack = s.blur(gap, 8)
    h = fine * base * (1.45 - .45 * smooth(slack, .004, .012))
    if name == "top" and not tucked:
        h = np.minimum(h, fine * .028 + .1 * np.maximum(y - y.min() - .06, 0))
    nodes, rim, metric = scatter(s, h)
    n = len(nodes)
    _, _, src = dijkstra(metric, indices=nodes, min_only=True, return_predecessors=True)
    label = np.full(len(s.v), -1)
    label[nodes] = np.arange(n)
    label = label[src]
    tri = label[s.t]
    tri = tri[(tri[:, 0] != tri[:, 1]) & (tri[:, 1] != tri[:, 2]) & (tri[:, 2] != tri[:, 0])]
    tri = tri[np.unique(np.sort(tri, 1), axis=0, return_index=True)[1]]
    pairs = np.unique(np.sort(label[s.e], 1), axis=0)
    pairs = pairs[pairs[:, 0] != pairs[:, 1]]
    far = dijkstra(s.graph, indices=nodes, limit=.16)
    chord = np.linalg.norm(s.v[nodes[pairs[:, 0]]] - s.v[nodes[pairs[:, 1]]], axis=1)
    length = np.maximum(chord, .985 * far[pairs[:, 0], nodes[pairs[:, 1]]])
    normal = s.normals(6)[nodes]
    # what is behind each node
    axis, radius, facing = np.zeros((n, 3)), np.zeros(n), np.zeros((n, 3))
    x = s.v[nodes]
    joints = json.load(open(f"{HERE}/../../../spec/people/{pid}.json"))["joints"]
    seat = push_up(x, sleeve[nodes], gap[nodes], s.v[s.rim], pairs, joints, tree, P, N) if name == "top" else x.copy()
    slid = np.linalg.norm(seat - x, axis=1) > .001
    _, inn = behind(seat, normal)
    for k in range(n):
        q = tree.query_ball_point(P[inn[k]], .055)
        q = np.array(q)[::max(1, len(q) // 400)]
        nk = N[inn[k]] if gap[nodes[k]] < .003 else unit(seat[k] - P[inn[k]])
        facing[k] = nk
        axis[k], radius[k] = girth(P[q], N[q], P[inn[k]], N[inn[k]])
        normal[k] = unit(nk + .3 * normal[k])
    room = gap[nodes]
    # the drawn cloth between nodes dips lower than they do; a node stops where the lowest of its patch would touch
    over, clear = solid.dressed[inn], solid.clear[inn]
    dip = np.array([np.quantile(gap[label == k], .05 if clear[k] > .002 else .3) for k in range(n)])
    room = np.maximum(room - np.maximum(dip - clear, 0), 0)
    # what holds it: the collar or the belt, a vest over it, trousers over a tucked tail, and friction where it lies on the skin
    rims = s.v[s.rim]
    top_y = np.quantile(rims[:, 1], .5) if name == "legs" else None
    if name == "legs":
        belt = y[s.rim].max()
        pinned = y[nodes] > belt - .045
    else:
        neck = s.rim[y[s.rim] > y[s.rim].max() - .07]
        pinned = dijkstra(s.graph, indices=neck, min_only=True, limit=.05)[nodes] < .03
        if tucked:
            pinned |= (y[nodes] < y.min() + .10) & (sleeve[nodes] < .5)
    if cover is not None:
        c, ci = cKDTree(cover.p).query(x)
        pinned |= (c < .03) & (((cover.p[ci] - x) * normal).sum(1) > -.004) & (sleeve[nodes] < .3)
    hold = 1 - smooth(s.blur(gap, 3)[nodes], .0045, .012)
    # cloth that lies tight on the skin goes with it
    cuff = (sleeve[nodes] > .5) & (dijkstra(s.graph, indices=s.rim, min_only=True, limit=.09)[nodes] < .07)
    pinned |= (hold > .9) & ~cuff
    # a buttoned or knitted band stays as `layers.cuffed` put it round the wrist; only the sleeve above it moves
    pinned |= cuff & (dijkstra(s.graph, indices=s.rim, min_only=True, limit=.12)[nodes] < .105)
    pinned &= ~slid
    # the ones that move come first, then the ones they pull on, then those nobody asks about
    a, b = pairs.T
    beside = np.zeros(n, bool)
    beside[a[~pinned[b]]] = beside[b[~pinned[a]]] = True
    order = np.lexsort((np.arange(n), np.where(~pinned, 0, np.where(beside, 1, 2))))
    free, held = int((~pinned).sum()), int((~pinned | beside).sum())
    new = np.argsort(order)
    pairs, tri = np.sort(new[pairs], 1), new[tri]
    live = pairs[:, 0] < free
    pairs, length, chord = pairs[live], length[live], chord[live]
    o = np.lexsort(pairs.T[::-1])
    pairs, length, chord = pairs[o], length[o], chord[o]
    nodes, far, x, seat, slid, inn, facing, normal, axis, radius, room, hold, over, cuff = (q[order] for q in (nodes, far, x, seat, slid, inn, facing, normal, axis, radius, room, hold, over, cuff))
    chord = np.minimum(chord, np.linalg.norm(seat[pairs[:, 0]] - seat[pairs[:, 1]], axis=1))
    # tension left by the cloth that hangs below, and the stiffness against bending at the cage's own scale
    low = s.rim[(y[s.rim] < y[s.rim].max() - .25)]
    hang = np.minimum(dijkstra(s.graph, indices=low, min_only=True), 1.)[nodes]
    c2 = 9.81 * hang + .3
    deg = np.maximum(np.bincount(pairs.ravel(), minlength=n), 4)
    a, b = pairs.T
    pull = (.5 * (c2[a] + c2[b]) + bend / rho * (np.pi / (2 * length)) ** 2) * 8 / (deg[a] + deg[b]) / length ** 2
    # the shape it hangs in is only a habit; what keeps cloth together is its length
    pull *= np.where(cuff[a] & cuff[b] & (name == "top"), 1, HABIT)
    pull = np.minimum(pull, 3000)                                   # what steps of 3 ms can follow
    folds = np.zeros((TARGETS, n, 3))
    for k, f in enumerate(m["folds"]):
        folds[k] = f[s.source][nodes]
    hangs = bind(m, s, nodes, far)
    bone, weight = Wt.top4(solid.w[inn])
    own = np.argsort(-W[nodes], 1)
    by, by_weight = np.take_along_axis(J[nodes], own, 1), np.take_along_axis(W[nodes], own, 1)
    by[slid], by_weight[slid] = bone[slid], weight[slid]
    bone[cuff], weight[cuff] = by[cuff], by_weight[cuff]
    hold[cuff] = np.clip(hold[cuff], .12, .2)
    moved = np.flatnonzero(over)
    print(f"{pid} {name}: {len(s.v)} vertices, {n} nodes ({rim} on rims, {free} free, {held - free} beside them), {len(pairs)} edges, spacing {np.median(length)*100:.1f} cm, "
          f"gap {np.quantile(gap[nodes], [.1, .5, .9]).round(3)}, room {np.quantile(room, [.1, .5, .9]).round(3)}, wave {np.sqrt(np.quantile(c2, [.1, .9])).round(1)} m/s, degree {deg.min()}..{deg.max()}", flush=True)
    return dict(name=name, drive=m["drive"], count=n, free=free, held=held, edges=len(pairs), rho=rho, vertices=len(m["v"]),
                arrays=dict(rest=x, slip=seat - x, normal=normal, axis=axis, radius=radius, room=room,
                            back=P[inn], back_normal=facing, back_bone=bone, back_weight=weight, back_moved=moved, back_folds=solid.folds[inn[moved]].reshape(-1, 3),
                            grip=(2 * np.pi * 9) ** 2 * hold + (2 * np.pi * .7) ** 2, loss=70 * hold + 2.5, tri=tri,
                            bone=np.take_along_axis(J[nodes], own, 1), weight=np.take_along_axis(W[nodes], own, 1), by=by, by_weight=by_weight, folds=folds.reshape(-1, 3), pair=pairs, length=length, chord=chord, pull=pull)), hangs, dict(sheet=s, nodes=nodes, tri=tri)


OVER = .006                                                         # m that a loose top is drawn in front of what it covers
ENDS = .010                                                         # m past the wrist: a bent wrist drives a longer cuff into the hand
SNUG = .009                                                         # m a cuff stands off the wrist at most


def push_up(x, sleeve, gap, rim, pairs, joints, tree, P, N):
    """Where sleeves that were sewn over half the hand sit once they are pushed up to the wrist, in folds along the forearm."""
    x = x.copy()
    for side in "lr":
        elbow, wrist = (np.array(joints[f"{k}_{side}"]) for k in ("farm", "hand"))
        a, long = unit(wrist - elbow), np.linalg.norm(wrist - elbow)
        end = rim[(rim[:, 0] > 0) == (wrist[0] > 0)]
        reach = np.quantile((end[((end - elbow) @ a) > .6 * long] - wrist) @ a, .9) if (((end - elbow) @ a) > .6 * long).any() else 0
        if reach < ENDS + .004:
            continue
        on = np.flatnonzero((sleeve > .5) & ((x[:, 0] > 0) == (wrist[0] > 0)) & ((x - elbow) @ a > .1 * long))
        up = (reach - ENDS) * smooth((x[on] - elbow) @ a / long, .1, 1.)
        y = x[on] - a * up[:, None]
        # a cuff sewn for the width of the hand closes round the wrist, as evenly as cloth does
        out = y - elbow - np.outer((y - elbow) @ a, a)
        out = unit(out)
        off = lambda y: ((y - P[(i := tree.query(y)[1])]) * N[i]).sum(1)
        move = np.zeros(len(x))
        move[on] = np.minimum(gap[on], SNUG + .03 * (1 - up / up.max())) - off(y)
        b, c = pairs.T
        count = np.maximum(np.bincount(pairs.ravel(), minlength=len(x)), 1)
        for _ in range(6):
            move = .5 * move + .5 * (np.bincount(b, move[c], len(x)) + np.bincount(c, move[b], len(x))) / count
        y = y + out * move[on][:, None]
        x[on] = y + out * np.maximum(.004 - off(y), 0)[:, None]
        print(f"   sleeve {side} pushed up {(reach - ENDS) * 1e3:.0f} mm")
    return x


def bind(m, s, nodes, far):
    """Weights of the REACH nearest nodes for every drawn vertex, which reproduce any even stretch or slope of the cage."""
    n = s.normals(3)
    D = np.where(np.isfinite(far), far, 9.).T                       # welded vertex x node
    o = np.argsort(D, 1)[:, :REACH + 1]
    d = np.take_along_axis(D, o, 1)
    r = np.maximum(d[:, -1:], d[:, 3:4] * 1.2)
    w = np.maximum(1 - (d[:, :-1] / r) ** 2, 0) ** 3 + 1e-9
    o = o[:, :-1]
    u = unit(np.cross(n, np.where(np.abs(n[:, 1:2]) < .8, [[0, 1., 0]], [[1., 0, 0]])))
    k = np.cross(n, u)
    e = s.v[nodes[o]] - s.v[:, None]
    q = np.stack([(e * u[:, None]).sum(-1), (e * k[:, None]).sum(-1)], -1)
    q *= (d[:, :-1] / np.maximum(np.linalg.norm(q, axis=-1), 1e-6))[..., None].clip(0, 2)
    A = np.concatenate([np.ones(q.shape[:2] + (1,)), q / .03], -1)
    M = np.einsum("vi,via,vib->vab", w, A, A) + np.diag([0, 2e-2, 2e-2])
    c = np.linalg.solve(M, np.tile([[1.], [0], [0]], (len(M), 1, 1)))[..., 0]
    w = np.maximum(w * np.einsum("via,va->vi", A, c), 0)
    w /= w.sum(1, keepdims=True)
    main = s.of >= 0
    O, W = np.zeros((len(s.of), REACH), int), np.zeros((len(s.of), REACH))
    O[main], W[main] = o[s.of[main]], w[s.of[main]]
    tree = cKDTree(s.v)
    for p in np.unique(s.part[~main]):
        q = np.flatnonzero(s.part == p)
        # buttons and loops ride as one piece, pockets and plackets follow the cloth under them
        small = np.ptp(m["v"][q], axis=0).max() < .03
        i = tree.query(m["v"][q].mean(0) if small else m["v"][q])[1]
        O[q], W[q] = o[i], w[i]
    W8 = np.floor(W * 255 + .5).astype(int)
    W8[np.arange(len(W8)), W8.argmax(1)] += 255 - W8.sum(1)
    return O.astype(np.uint16), W8.astype(np.uint8)


def write(path, head, arrays):
    """b'SOFT', header length, header as JSON with the place of every array, arrays on 16-byte marks."""
    at, blob, places = 0, [], {}
    for k, a in arrays.items():
        a = np.ascontiguousarray(a)
        b = a.tobytes()
        places[k] = [at, a.size]
        b += bytes(-len(b) % 16)
        blob.append(b)
        at += len(b)
    h = json.dumps(head | {"places": places}, separators=(",", ":")).encode()
    h += b" " * (-(len(h) + 8) % 16)
    open(path, "wb").write(b"SOFT" + struct.pack("<I", len(h)) + h + b"".join(blob))


def person(pid):
    form = T.Form(pid)
    names = [n for n in json.load(open(f"{RAW}/{pid}/list.json"))["bones"]]
    assert names == Wt.JOINTS
    skin = cloud(form.v[:B.N_BODY], fit.TRIS, Wt.body(form))
    part = lambda n, clear, folds=False: (lambda m: m and cloud(m["v"], m["t"], dense(m), m["folds"] if folds else (), clear=clear))(mesh(pid, n))
    legs, top = mesh(pid, "legs"), mesh(pid, "top")
    drape = {n: looks.LOOKS[pid][n]["drape"] for n in ("top", "legs")}
    off = .007
    if not drape["top"].get("tucked", True):
        # `layers.under_hem` drew the trousers in where the hem hides them; the shirt still lies on them where they were
        under = layers.covered(legs | dict(n=layers.outward(legs["v"], form.J["pelvis"])), top, .10 + layers.GIVE)
        off = .007 + layers.GIVE * smooth(layers.apart(legs["v"], ~under) * under, .002, layers.RAMP)
    out = [cage(pid, "top", top, skin + part("under", .001) + part("legs", off, True), part("vest", 0), drape["top"].get("tucked", True), drape["top"].get("fabric", "shirting")),
           cage(pid, "legs", legs, skin + part("boots", .006), part("top", 0), False, drape["legs"].get("fabric", "denim"))]
    os.makedirs(OUT, exist_ok=True)
    head, arrays, hangs, hung = dict(person=pid, sheets=[]), {}, dict(person=pid, sheets=[]), {}
    kind = dict(bone=np.uint32, by=np.uint32, back_bone=np.uint32, back_moved=np.uint32, pair=np.uint32, tri=np.uint32)
    for k, (g, (o, w), _) in enumerate(out):
        a = g.pop("arrays")
        head["sheets"].append(g)
        arrays |= {f"{k}.{n}": x.astype(kind.get(n, np.float32)) for n, x in a.items()}
        hangs["sheets"].append(dict(mesh=g["name"], over=OVER if g["name"] == "top" and not drape["top"].get("tucked", True) else 0, count=g["count"], vertices=g["vertices"]))
        hung |= {f"{k}.node": o, f"{k}.weight": w}
    write(f"{OUT}/{pid}.cage", head, arrays)
    write(f"{OUT}/{pid}.hang", hangs, hung)
    print(pid, *(f"{os.path.getsize(f'{OUT}/{pid}.{e}') // 1024} KB {e}" for e in ("cage", "hang")))
    return out


if __name__ == "__main__":
    for pid in sys.argv[1:] or looks.LOOKS:
        person(pid)
