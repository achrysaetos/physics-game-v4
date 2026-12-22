"""Ways to turn a thing's shape into a Model. Lengths in millimetres unless a mesh is passed on."""
import numpy as np
from scipy.spatial import ConvexHull, cKDTree

import shapes
from model import Model, sheet_points


def solid(name, mesh, material, mass, edge, tight, split=None, faces=(), keep=None, **more):
    """A body cut out of its own mesh. split: "mesh" takes the material of the nearest face (faces: index into the
    materials for each of the mesh's own), or a function of points in mm. keep(centres in mm) drops faces."""
    m = shapes.load(mesh)
    f = m.f if keep is None else m.f[keep(m.v[m.f].mean(1) * 1e3)]
    x, t = shapes.wild(m.v, f, edge * 1e-3, tight * 1e-3)
    mid = x[t].mean(1)
    which = np.zeros(len(t), int)
    if isinstance(split, str):
        which = np.array(faces)[shapes.nearest_material(m, mid)]
    elif split is not None:
        which = split(mid * 1e3).astype(int)
    return Model(name, x, t, which, material if isinstance(material, list) else [material], mass, **more)


def turned(name, polygons, materials, sizes, sides, mass, warp=None, axis=2, **more):
    """Filled outlines (r, height) turned round an axis; each has its own material."""
    x, t, m = shapes.revolve([shapes.fill(np.array(p) * 1e-3, s * 1e-3) for p, s in zip(polygons, sizes)], sides, warp)
    return Model(name, x[:, {2: [0, 1, 2], 1: [1, 2, 0]}[axis]], t, m, materials, mass, turned=axis, **more)


def skin(profile, sides, size):
    """The middle of a thin wall turned round z, as triangles of about `size`: profile (r, z) from the axis outward."""
    p = np.array(profile, float) * 1e-3
    out = [p[:1]]
    for a, b in zip(p[:-1], p[1:]):
        # A thin wall bends sharply next to a corner and hardly at all between: rows lie close there and wide apart here.
        long, u = np.linalg.norm(b - a) * 1e3, np.linspace(0, 1, 200)
        row = np.minimum(1.6 * size, 0.4 * size + 0.35 * long * np.minimum(u, 1 - u))
        rows = np.concatenate([[0], np.cumsum(0.5 * (1 / row[1:] + 1 / row[:-1]))]) * long / 199
        n = max(1, int(np.ceil(rows[-1])))
        out.append(a + (b - a) * np.interp(np.arange(1, n + 1) / n, rows / rows[-1], u)[:, None])
    p = np.vstack(out)
    n = len(p)
    th = 2 * np.pi * (np.arange(sides)[None] + 0.5 * (np.arange(n) % 2)[:, None]) / sides
    v = np.stack([p[:, :1] * np.cos(th), p[:, :1] * np.sin(th), np.broadcast_to(p[:, 1:], (n, sides))], -1).reshape(-1, 3)
    i, j = np.meshgrid(np.arange(n - 1), np.arange(sides), indexing="ij")
    k = (j + 1) % sides
    a, b, c, d = i * sides + j, i * sides + k, (i + 1) * sides + j, (i + 1) * sides + k
    even = (i % 2 == 0)[..., None]
    f = np.concatenate([np.where(even, np.stack([a, c, b], -1), np.stack([a, c, d], -1)).reshape(-1, 3),
                        np.where(even, np.stack([b, c, d], -1), np.stack([a, d, b], -1)).reshape(-1, 3)])
    for row in (0, n - 1):
        if p[row, 0] < 1e-9:
            f = np.where((f >= row * sides) & (f < (row + 1) * sides), row * sides, f)
    f = f[(f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])]
    used, f = np.unique(f, return_inverse=True)
    return v[used], f.reshape(-1, 3)


def sheet(name, v, f, wall, materials, which=None, mass=None, liquid=None, closed=False, outer=False, **more):
    """Sheet metal or plastic round the triangles v, f (metres). wall: mm, one or per vertex. which: material per triangle.
    outer: v lies on the outer face of the wall, not in its middle.
    liquid: (level mm, density kg/l, loss factor, kg)."""
    if outer:
        v = v - 0.5e-3 * np.broadcast_to(wall, len(v))[:, None] * shapes.vertex_normals(v, f)
    x, t = shapes.extrude(v, f, np.asarray(wall) * 1e-3)
    mid = x[t].mean(1)
    if which is None:
        mat = np.zeros(len(t), int)
    else:
        mat = np.asarray(which)[cKDTree(v[f].mean(1)).query(mid)[1]]
    m = Model(name, x, t, mat, materials, mass, sheet=None if closed else (v, f), **more)
    if liquid:
        level, rho, eta, kg = liquid
        p, n, a, _ = sheet_points(v, f)
        n = n * np.sign(np.einsum("ij,ij->i", n, p - (p * a[:, None]).sum(0) / a.sum()))[:, None]
        low = v[:, 1].min() * 1e3
        m.liquid = dict(points=p, normals=n, areas=a, level=level * 1e-3, rho=rho * 1e3, eta=eta, mass=kg,
                        com=np.array([0, 0.5e-3 * (level + low), 0]))
    return m


def tin(name, profile, wall, materials="steel", size=4.0, sides=48, bands=None, **more):
    """A vessel turned round y: profile (r, y) of its wall from the middle of the bottom upward; it is closed if it ends on the axis.
    bands: function of the height in mm giving (material index, wall)."""
    v, f = skin(profile, sides, size)
    v = v[:, [1, 2, 0]]
    which = None
    if bands:
        which = np.array([bands(y)[0] for y in v[f].mean(1)[:, 1] * 1e3])
        wall = np.array([bands(y)[1] for y in v[:, 1] * 1e3])
    return sheet(name, v, f, wall, materials if isinstance(materials, list) else [materials], which, closed=profile[-1][0] == 0, turned=1, **more)


def patches(quads, size):
    """Flat or warped four-cornered pieces that share their edges, as triangles. Corners in mm, all wound the same way outward."""
    vs, fs, base = [], [], 0
    for q in quads:
        q = np.array(q, float) * 1e-3
        steps = lambda a, b: max(1, int(np.ceil(np.linalg.norm(q[a] - q[b]) / size / 1e-3)))
        nu, nv = max(steps(0, 1), steps(3, 2)), max(steps(0, 3), steps(1, 2))
        u, w = np.meshgrid(np.linspace(0, 1, nu + 1), np.linspace(0, 1, nv + 1), indexing="ij")
        u, w = u[..., None], w[..., None]
        vs.append(((1 - u) * (1 - w) * q[0] + u * (1 - w) * q[1] + u * w * q[2] + (1 - u) * w * q[3]).reshape(-1, 3))
        i, j = np.meshgrid(np.arange(nu), np.arange(nv), indexing="ij")
        a, b, c, d = (base + (i + di) * (nv + 1) + j + dj for di, dj in ((0, 0), (1, 0), (1, 1), (0, 1)))
        odd = ((i + j) % 2 == 1)[..., None]
        fs += [np.where(odd, np.stack([a, b, c], -1), np.stack([a, b, d], -1)).reshape(-1, 3),
               np.where(odd, np.stack([a, c, d], -1), np.stack([b, c, d], -1)).reshape(-1, 3)]
        base += (nu + 1) * (nv + 1)
    v, f = np.vstack(vs), np.vstack(fs)
    _, i, inv = np.unique(np.round(v * 1e7).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    return v[i], inv.ravel()[f]


def box(lo, hi, open_top=False):
    """The six (or five) sides of a box, for patches()."""
    (a, b, c), (d, e, g) = lo, hi
    q = [[(a, b, c), (d, b, c), (d, b, g), (a, b, g)], [(a, b, g), (d, b, g), (d, e, g), (a, e, g)], [(d, b, c), (a, b, c), (a, e, c), (d, e, c)],
         [(d, b, g), (d, b, c), (d, e, c), (d, e, g)], [(a, b, c), (a, b, g), (a, e, g), (a, e, c)]]
    return q if open_top else q + [[(a, e, g), (d, e, g), (d, e, c), (a, e, c)]]


def slab(name, outline, length, layers, size, material, mass, along=1, taper=1.0, **more):
    """A flat outline drawn out along an axis: boards, tiles, studs. outline: (a, b) on the other two axes in their cyclic
    order; along axis `along` it runs from length[0] to length[1]; taper: size of the far end."""
    x2, t2 = shapes.fill(np.array(outline, float) * 1e-3, size * 1e-3)
    n = len(x2)
    u, w = x2[t2[:, 1]] - x2[t2[:, 0]], x2[t2[:, 2]] - x2[t2[:, 0]]
    flip = u[:, 0] * w[:, 1] - u[:, 1] * w[:, 0] < 0
    t2[flip] = t2[flip][:, [0, 2, 1]]
    h = np.linspace(length[0], length[1], layers + 1) * 1e-3
    k = np.linspace(1, taper, layers + 1)
    x = np.vstack([np.column_stack([x2 * s, np.full(n, y)]) for s, y in zip(k, h)])
    back = [None] * 3
    back[(along + 1) % 3], back[(along + 2) % 3], back[along] = 0, 1, 2
    t = np.vstack([shapes.prisms(t2 + i * n, t2 + (i + 1) * n) for i in range(layers)])
    return Model(name, x[:, back], t, np.zeros(len(t), int), [material], mass, **more)


def rect(a0, a1, b0, b1):
    return [(a0, b0), (a1, b0), (a1, b1), (a0, b1)]


def hull2(points):
    p = np.asarray(points)
    return p[ConvexHull(p).vertices]


def plate(name, outline, size, zones, materials, mass=None, holes=(), **more):
    """A flat thing in the x-z plane. zones(a, b in mm) -> (material index, thickness mm), taken per triangle and averaged at corners."""
    x2, t2 = shapes.fill(np.array(outline, float) * 1e-3, size * 1e-3)
    mid = x2[t2].mean(1) * 1e3
    t2 = t2[~np.any([shapes.within(np.array(h, float), mid) for h in holes], 0)] if holes else t2
    used, t2 = np.unique(t2, return_inverse=True)
    x2, t2 = x2[used], t2.reshape(-1, 3)
    mid = x2[t2].mean(1) * 1e3
    z = [zones(a, b) for a, b in mid]
    which, thick = np.array([q[0] for q in z]), np.array([q[1] for q in z], float)
    at = np.bincount(t2.ravel(), np.repeat(thick, 3), len(x2)) / np.bincount(t2.ravel(), minlength=len(x2))
    v = np.column_stack([x2[:, 0], np.zeros(len(x2)), x2[:, 1]])
    return sheet(name, v, t2, at, materials, which, mass, **more)


def loft(mesh, origin, axis, side, stations, sides, near=0.55):
    """The outline of a tube measured from its mesh in cross sections: (points on the outside, triangles, station of each point).
    Where the tube is cut away the triangles are left out. origin, stations in mm; axis runs down the tube, side across it."""
    m = shapes.load(mesh)
    u, s = np.array(axis, float), np.array(side, float)
    w = np.cross(u, s)
    p = (m.v - np.array(origin) * 1e-3) @ np.column_stack([s, w, u])
    tri = p[m.f]
    pts, ok, centre = [], [], None
    full = None
    for h in np.array(stations, float)[::-1] * 1e-3:
        d = tri[:, :, 2] - h
        cut = (d.min(1) < 0) & (d.max(1) > 0)
        q, e = tri[cut], d[cut]
        seg = []
        for i in range(3):
            j = (i + 1) % 3
            hit = e[:, i] * e[:, j] < 0
            k = np.where(hit, e[:, i] / np.where(hit, e[:, i] - e[:, j], 1), np.nan)
            seg.append(np.where(hit[:, None], q[:, i, :2] + (q[:, j, :2] - q[:, i, :2]) * k[:, None], np.nan))
        seg = np.stack(seg, 1)
        two = np.sort(np.where(np.isnan(seg[..., 0]), 9, np.arange(3)[None]), 1)[:, :2]
        good = two[:, 1] < 3
        a, b = seg[good, two[good, 0]], seg[good, two[good, 1]]
        lo, hi = np.minimum(a, b).min(0), np.maximum(a, b).max(0)
        if centre is None or full is None:
            centre, span = 0.5 * (lo + hi), 0.5 * (hi - lo)
        elif np.all(hi - lo > 1.9 * span):
            centre = 0.5 * (lo + hi)
        phi = 2 * np.pi * np.arange(sides) / sides
        ray = np.stack([span[0] * np.cos(phi), span[1] * np.sin(phi)], 1)
        ray /= np.linalg.norm(ray, axis=1, keepdims=True)
        r = np.zeros(sides)
        for i, c in enumerate(ray):
            nrm = np.array([-c[1], c[0]])
            ca, cb = (a - centre) @ nrm, (b - centre) @ nrm
            hit = ca * cb < 0
            x = a[hit] + (b[hit] - a[hit]) * (ca[hit] / (ca[hit] - cb[hit]))[:, None]
            far = (x - centre) @ c
            r[i] = far.max() if (far > 0).any() else 0
        if full is None:
            full = r
        here = r > near * full
        r = np.where(here, r, full)
        xy = centre + ray * r[:, None]
        pts.append(np.outer(xy[:, 0], s) + np.outer(xy[:, 1], w) + h * u + np.array(origin) * 1e-3)
        ok.append(here)
    n = len(pts)
    v, ok = np.vstack(pts), np.concatenate(ok)
    i, j = np.meshgrid(np.arange(n - 1), np.arange(sides), indexing="ij")
    k = (j + 1) % sides
    a, b, c, d = i * sides + j, i * sides + k, (i + 1) * sides + j, (i + 1) * sides + k
    f = np.concatenate([np.stack([a, c, b], -1).reshape(-1, 3), np.stack([b, c, d], -1).reshape(-1, 3)])
    return v, f[ok[f].all(1)], np.arange(sides)


def lid(v, ring, rings=3):
    """Closes the tube end whose points are `ring` with shrinking copies of it; returns the added points and triangles."""
    c = v[ring].mean(0)
    n, vs, fs, last = len(ring), [], [], np.asarray(ring)
    base = len(v)
    for k in range(1, rings):
        vs.append(c + (v[ring] - c) * (1 - k / rings))
        new = base + np.arange(n)
        fs += [np.stack([last, np.roll(last, -1), new], 1), np.stack([np.roll(last, -1), np.roll(new, -1), new], 1)]
        base, last = base + n, new
    vs.append(c[None])
    fs.append(np.stack([last, np.roll(last, -1), np.full(n, base)], 1))
    return np.vstack(vs), np.vstack(fs)
