"""Writes what the simulation needs to let a person's skin give: where flesh is deep enough to shake, and the skin of hands that close on things.

    node unpack.mjs ../../../web/public/assets/people/p01.glb /tmp/people/soft/p01 && /opt/bl/bin/python give.py p01

Reads the finished GLB like soft.py, and must run again whenever that is rebuilt. Writes people/soft/<id>.flesh, for the simulation and
the renderer both. Format: sim/src/soft/README.md.
"""
import json, os, sys
import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra
from scipy.spatial import cKDTree
import soft as S
import weights as Wt

SPEC = f"{S.HERE}/../../../spec/people"
HOLDS = {"shooter"}                                                 # whose hands are seen from so near that every vertex counts
FOUR = 4


def bones_of(P, s):
    """The bones under the skin of one hand and forearm: ends and radius."""
    J = {k: np.array(v, float) for k, v in P["joints"].items()}
    w, e, k = J[f"hand_{s}"], J[f"farm_{s}"], P["height"] / 1.8
    out = []
    for f, q in P["fingers"][s].items():
        q = np.array(q)
        if f != "thumb":
            out.append((w + .25 * (q[0] - w), q[0], .0045 * k))
        out += [(q[0], q[1], .0052 * k), (q[1], q[2], .0046 * k), (q[2], q[3] + .3 * (q[2] - q[3]), .0036 * k)]
    q = np.array(P["fingers"][s]["index"][0]) - np.array(P["fingers"][s]["little"][0])
    a = S.unit(q - S.unit(w - e) * (q @ S.unit(w - e)))
    out += [(e + a * .012 * k, w + a * .014 * k, .007 * k), (e - a * .014 * k, w - a * .013 * k, .006 * k)]
    return out


def off(x, a, b):
    d = b - a
    t = np.clip((x - a) @ d / (d @ d), 0, 1)
    return np.linalg.norm(x - a - t[:, None] * d, axis=1)


def depth(pid, P, v, dom):
    """How thick the flesh is under every point of the skin, m, and how fast a shake runs through it, m/s."""
    T, c = np.full(len(v), .002), np.full(len(v), 2.2)
    names = np.array(Wt.JOINTS)[dom]
    for s in "lr":
        arm = np.array([n in (f"hand_{s}", f"farm_{s}", f"twist_farm_{s}") or n.startswith(f"finger_{s}") for n in names])
        T[arm] = np.min([off(v[arm], a, b) - r for a, b, r in bones_of(P, s)], 0)
        fore = arm & (names != f"hand_{s}") & ~np.char.startswith(names, "finger")
        c[fore] = 1.8
    head = np.isin(names, ["head", "neck"])
    eye, teeth = np.array(P["eyes"], float), S.mesh(pid, "teeth")["v"].mean(0)
    stout = np.clip(P["mass"] / P["height"] ** 2 / 24, .8, 1.5)
    x = v[head] * [np.sign(eye[1, 0]) or 1, 1, 1]
    x[:, 0] = np.abs(x[:, 0])
    ey, ez, my = eye[:, 1].mean(), eye[:, 2].mean(), teeth[1]
    blob = lambda at, r: np.exp(-(((x - at) / r) ** 2).sum(1) / 2)
    flesh = .015 * blob([.043, my + .30 * (ey - my), ez - .018], [.018, .020, .030]) + .012 * blob([.045, my - .022, ez - .035], [.020, .017, .030]) + .012 * blob([0, my - .062, ez - .045], [.030, .014, .028])
    T[head], c[head] = .002 + flesh * stout, 1.15
    return np.maximum(T, .0015), c


def load(path):
    b = open(path, "rb").read()
    n = int.from_bytes(b[4:8], "little")
    head = json.loads(b[8:8 + n])
    return head, lambda name, kind: np.frombuffer(b, kind, head["places"][name][1], 8 + n + head["places"][name][0])


def worn(pid):
    """The points of the clothes, sleeves pushed up as soft.py has them."""
    (cage, get), (hang, on) = load(f"{S.OUT}/{pid}.cage"), load(f"{S.OUT}/{pid}.hang")
    for k, q in enumerate(hang["sheets"]):
        v = S.mesh(pid, q["mesh"])["v"]
        slip = get(f"{k}.slip", "<f4").reshape(-1, 3)
        node, share = on(f"{k}.node", "<u2").reshape(len(v), -1), on(f"{k}.weight", "u1").reshape(len(v), -1) / 255
        yield v + (slip[np.minimum(node, len(slip) - 1)] * share[..., None]).sum(1)


def person(pid):
    P, m = json.load(open(f"{SPEC}/{pid}.json")), S.mesh(pid, "skin")
    u, first, inv = np.unique(np.round(m["v"] / 1e-6).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    inv = inv.ravel()
    v, J, W = m["v"][first], m["j"][first], m["w"][first]
    t = inv[m["t"]]
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 2] != t[:, 0])]
    e = np.unique(np.sort(np.vstack([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
    g = coo_matrix((np.linalg.norm(v[e[:, 0]] - v[e[:, 1]], axis=1), e.T), (len(v),) * 2).tocsr()
    g = g + g.T
    dom = J[np.arange(len(J)), W.argmax(1)]
    T, c = depth(pid, P, v, dom)
    names = np.array(Wt.JOINTS)[dom]
    thick = T.copy()
    # the skin on the back of a hand and around the wrist lies loose on what is under it
    loose = np.array([q[:4] in ("hand", "farm", "twis") and q[-2:] in ("_l", "_r") for q in names])
    T = np.where(loose, np.maximum(T, .0085), T)
    head = np.isin(names, ["head", "neck"])
    # skin under clothes stays under them
    wear = np.vstack(list(worn(pid)))
    free = np.where(np.isin(names, ["head", "neck"]), 1, S.smooth(cKDTree(wear).query(v)[0], .008, .028))
    # nodes about `h` apart along the skin wherever there is something to shake
    h = np.where(head, .021, .014 if pid in HOLDS else .024) * P["height"] / 1.8
    deep = (T > np.where(head, .0055, .007)) & (free > .05)
    nodes, near = [], np.where(deep, np.inf, 0)
    while near.max() > .9:
        i = int(np.argmax(np.where(np.isinf(near), T * 1e3 + 10, near)))
        nodes.append(i)
        d = dijkstra(g, indices=i, limit=.05)
        near = np.where(deep, np.minimum(near, d / h), 0)
    nodes = np.array(sorted(nodes, key=lambda i: (not head[i], not head[i] and v[i, 0] < 0, v[i, 1])))       # head, left arm, right arm
    far = dijkstra(g, indices=nodes, limit=.06)
    at = {n: k for k, n in enumerate(nodes)}
    a, b = np.nonzero(far[:, nodes] < 1.75 * np.minimum(h[nodes][:, None], h[nodes][None]))
    pair = np.stack([a, b], 1)[a < b]
    deg = np.maximum(np.bincount(pair.ravel(), minlength=len(nodes)), 4)
    a, b = pair.T
    run = 1.6 * np.minimum(c[nodes][a], c[nodes][b])                # skin carries a wave farther than what is under it
    pull = (run / far[a, nodes[b]]) ** 2 * 8 / (deg[a] + deg[b])
    way = np.pi / 2 * c[nodes] / T[nodes]
    # every point of the skin goes with the nodes around it, less where the bone is near
    kin = .001 + np.where(np.isfinite(far), far, 9.).T
    o = np.argsort(kin, 1)[:, :FOUR]
    d = np.take_along_axis(kin, o, 1)
    w = np.maximum(1 - (d / (1.9 * h[:, None])) ** 2, 0) ** 2
    whole = w.sum(1, keepdims=True)
    share = w / np.maximum(whole, 1e-9) * np.minimum(whole / .25, 1) * (S.smooth(T, .002, .006) * free)[:, None]
    n, arrays = len(nodes), {}
    hand = np.zeros(len(v), bool)
    if pid in HOLDS:
        for s in "lr":
            wrist = np.array(P["joints"][f"hand_{s}"])
            hand |= np.array([q == f"hand_{s}" or q.startswith(f"finger_{s}") for q in names]) | ((names == f"farm_{s}") & (np.linalg.norm(v - wrist, axis=1) < .03))
    hide = np.flatnonzero(hand)
    hide = hide[np.argsort(v[hide, 0] < 0, kind="stable")]
    new = np.full(len(v), -1)
    new[hide] = np.arange(len(hide))
    ht = new[t[(new[t] >= 0).all(1)]]
    byte = lambda x: np.floor(x * 255 + .5).astype(np.uint8)
    arrays |= {"rest": v[nodes], "bone": J[nodes], "weight": W[nodes], "pull": way ** 2, "loss": 2 * .26 * way, "most": .4 * T[nodes], "pair": pair, "stiff": pull,
               "hide.rest": v[hide], "hide.bone": J[hide].astype(np.uint8), "hide.weight": byte(W[hide]), "hide.node": o[hide].astype(np.uint16), "hide.share": byte(share[hide]), "hide.deep": np.minimum(thick[hide] * free[hide] / 1e-4, 255).astype(np.uint8), "hide.tri": ht.astype(np.uint16)}
    # for the renderer: which drawn vertices go with nodes, and those; a hand's own skin has a node to itself
    N, H = o[inv], byte(share[inv])
    mine = new[inv] >= 0
    N[mine], H[mine] = 0, 0
    N[mine, 0], H[mine, 0] = n + new[inv][mine], 255
    some = np.flatnonzero(H.any(1))
    arrays |= {"skin.at": some.astype(np.uint16), "skin.node": N[some].astype(np.uint16), "skin.share": H[some]}
    kind = {"bone": np.uint32, "pair": np.uint32}
    arrays = {k: x if x.dtype in (np.uint8, np.uint16) else x.astype(kind.get(k, np.float32)) for k, x in arrays.items()}
    left = int((v[hide, 0] > 0).sum())
    head_ = dict(person=pid, flesh=dict(count=n, head=int(head[nodes].sum()), pairs=len(pair), hide=len(hide), left=left, triangles=len(ht)),
                 vertices=len(m["v"]))
    S.write(f"{S.OUT}/{pid}.flesh", head_, arrays)
    print(f"{pid}: {n} nodes ({head[nodes].sum()} on the head), {len(pair)} edges, {len(hide)} points of hands, {np.quantile(way, [0, .5, 1]).round() / 6.28} Hz, longest {far[a, nodes[b]].max()*1e3:.0f} mm, "
          f"{os.path.getsize(f'{S.OUT}/{pid}.flesh') // 1024} KB")


if __name__ == "__main__":
    for pid in sys.argv[1:] or [f[:-5] for f in sorted(os.listdir(SPEC))]:
        person(pid)
