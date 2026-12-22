"""Asserts the contract on every spec file, and lists hull pairs that already overlap in rest pose."""
import glob, json, os, sys
import numpy as np
from scipy.spatial import ConvexHull
from scipy.optimize import linprog
sys.path.insert(0, os.path.dirname(__file__))
from fit import SEGMENTS, PARENT, FINGERS

for path in sorted(glob.glob(os.path.join(os.path.dirname(__file__), "../../../spec/people/*.json"))):
    d = json.load(open(path))
    J = {k: np.array(v) for k, v in d["joints"].items()}
    assert list(J) == SEGMENTS == list(d["hulls"]), path
    H = {k: np.array(h) for k, h in d["hulls"].items()}
    assert all(len(h) <= 24 for h in H.values())
    lo = min(h[:, 1].min() for h in H.values())
    assert abs(lo) < 1e-6, lo
    assert abs(J["pelvis"][0]) < 1e-6 and abs(J["pelvis"][2]) < 1e-6
    for s in "lr":
        assert set(d["fingers"][s]) == set(FINGERS) and all(len(q) == 4 for q in d["fingers"][s].values())
    for k, q in J.items():
        if k.endswith("_l"):
            assert np.allclose(q * [-1, 1, 1], J[k[:-1] + "r"], atol=2e-3), k
    eq = {k: ConvexHull(h).equations for k, h in H.items()}
    for k, q in J.items():
        # every joint must lie inside its own hull or its parent's
        e = [eq[k]] + ([eq[PARENT[k]]] if k in PARENT else [])
        assert min((x[:, :3] @ q + x[:, 3]).max() for x in e) < 0.012, (path, k)
    over = []
    for i, a in enumerate(SEGMENTS):
        for b in SEGMENTS[i + 1:]:
            if PARENT.get(a) == b or PARENT.get(b) == a:
                continue
            A = np.vstack([eq[a], eq[b]])
            r = linprog([0, 0, 0, -1], A_ub=np.c_[A[:, :3], np.ones(len(A))], b_ub=-A[:, 3], bounds=[(None, None)] * 4)
            if r.status == 0 and r.x[3] > 0.001:
                over.append(f"{a}/{b} {1000 * r.x[3]:.0f}mm")
    print(d["id"], "ok; non-adjacent overlaps (inscribed ball):", ", ".join(over) or "none")
