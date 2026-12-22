"""MakeHuman .mhclo assets (eyes, teeth) fitted to a body mesh."""
import os
import numpy as np
import body as B


def load(path, v):
    """Vertices fitted to body `v`, UVs, faces and UV faces."""
    scale, rows, obj, on = np.ones(3), [], None, False
    for line in open(path):
        p = line.split()
        if not p or p[0].startswith("#"):
            continue
        if p[0] == "obj_file":
            obj = p[1]
        elif p[0] in ("x_scale", "y_scale", "z_scale"):
            k = "xyz".index(p[0][0])
            scale[k] = abs(v[int(p[1]), k] - v[int(p[2]), k]) / float(p[3])
        elif p[0] == "verts":
            on = True
        elif on:
            if len(p) == 1 and p[0].isdigit():
                rows.append((int(p[0]),) * 3 + (1.0, 0.0, 0.0, 0.0, 0.0, 0.0))
            elif len(p) == 9:
                rows.append(tuple(int(q) for q in p[:3]) + tuple(float(q) for q in p[3:]))
            else:
                on = False
    r = np.array(rows)
    i, w, o = r[:, :3].astype(int), r[:, 3:6], r[:, 6:]
    x = (v[i] * w[..., None]).sum(1) + o * scale
    _, vt, f, ft, _ = B._load_obj(os.path.join(os.path.dirname(path), obj))
    return x, vt, f, ft
