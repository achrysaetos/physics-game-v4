"""Measures finished clothes for the collision hulls: cover.py [id ...] updates worn.json, which spec.py reads.

`cover` is the clearance from skin to cloth per segment (a body rests on cloth pressed flat, so the median, capped),
`solid` the points of stiff gear such as a vest."""
import json, os, pickle, sys
import numpy as np
from scipy.spatial import cKDTree
sys.path.insert(0, os.path.dirname(__file__))
import body as B
import fit
import spec
import weights as Wt
from persons import PEOPLE

OUT = os.path.join(os.path.dirname(__file__), "worn.json")
HELPER = {"twist_uarm": "uarm", "twist_farm": "farm", "twist_thigh": "thigh", "bend_shank": "shank"}
SEG = [HELPER.get(j[:-2], j[:-2]) + j[-2:] if j[-2:] in ("_l", "_r") else j for j in Wt.JOINTS]
MOST = .012


def measure(pid):
    v = fit.fit(pid)["v"][:B.N_BODY]
    n, tree = spec.normals(v, fit.TRIS), cKDTree(v)
    gaps, solid = {}, {}
    for stage in ("top", "legs"):
        for m in pickle.load(open(f"/tmp/people/out/{pid}/{stage}.pkl", "rb")):
            seg = np.array([SEG[i] for i in m["W"].argmax(1)])
            if m["name"] == "vest":
                for s in spec.TORSO:
                    q = m["v"][seg == s]
                    if len(q) > 12:
                        solid[s] = spec.simplify(q, 40).round(4).tolist()
                continue
            i = tree.query(m["v"])[1]
            g = ((m["v"] - v[i]) * n[i]).sum(1)
            for s in np.unique(seg):
                stem = s.split("_")[0]
                if stem in spec.COVER:
                    gaps.setdefault(stem, []).append(g[seg == s])
    cover = {s: round(float(np.clip(np.median(np.concatenate(q)) + .001, .003, MOST)), 4) for s, q in sorted(gaps.items()) if sum(map(len, q)) > 60}
    return dict(cover=cover, solid=solid)


if __name__ == "__main__":
    d = json.load(open(OUT)) if os.path.exists(OUT) else {}
    for pid in sys.argv[1:] or PEOPLE:
        d[pid] = measure(pid)
        print(pid, d[pid]["cover"], "stiff:", ", ".join(d[pid]["solid"]) or "none")
    open(OUT, "w").write("{\n" + ",\n".join(f" {json.dumps(k)}: {json.dumps(d[k])}" for k in sorted(d)) + "\n}\n")
