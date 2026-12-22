"""One thing: its mesh, what it is made of, how it moves the air, and the numbers the engine needs."""
import numpy as np
from scipy.linalg import eigh
from scipy.spatial import ConvexHull, cKDTree

import fem
import radiate
import shapes

# name: density, stiffness, loss factor of the material alone
def _iso(rho, e, nu, eta):
    return rho, fem.isotropic(e, nu), eta


MATERIALS = {
    "steel": _iso(7850, 205e9, 0.29, 2.5e-4),
    "brass": _iso(8530, 110e9, 0.345, 3.8e-4),
    "aluminium": _iso(2700, 70e9, 0.33, 4e-4),
    "lead": _iso(11300, 16e9, 0.44, 0.03),
    "nylon": _iso(1370, 7.5e9, 0.38, 0.02),
    "abs": _iso(1050, 2.3e9, 0.38, 0.018),
    "acetate": _iso(1250, 2.0e9, 0.38, 0.03),
    "polypropylene": _iso(905, 1.4e9, 0.42, 0.06),
    "polyethylene": _iso(950, 0.9e9, 0.44, 0.07),
    "rubber": _iso(1150, 0.02e9, 0.48, 0.15),
    "tile": _iso(2300, 45e9, 0.2, 4e-3),
    "stoneware": _iso(2300, 55e9, 0.22, 2.5e-3),
    "gypsum": _iso(700, 2.4e9, 0.25, 0.025),
    "plaster": _iso(1300, 5e9, 0.2, 0.018),
    "cardboard": _iso(690, 1.0e9, 0.2, 0.07),
}


def timber(grain, kind="pine"):
    rho, el, er, et, glr, glt, grt, eta = {
        "pine": (510, 10e9, 0.9e9, 0.5e9, 0.8e9, 0.7e9, 0.06e9, 0.009),
        "hickory": (800, 15e9, 1.6e9, 1.0e9, 1.2e9, 1.0e9, 0.35e9, 0.008),
        "walnut": (630, 11.5e9, 1.2e9, 0.7e9, 1.0e9, 0.75e9, 0.25e9, 0.009),
        "beech": (700, 13e9, 1.8e9, 1.0e9, 1.2e9, 0.9e9, 0.40e9, 0.012),
    }[kind]
    return rho, fem.wood(el, er, et, glr, glt, grt, 0.35, grain), eta


def plywood(thin):
    """Cross-laid veneers averaged: stiff in both directions of the sheet, soft through it (axis `thin`)."""
    e = [6.5e9] * 3
    e[thin] = 0.7e9
    s = np.zeros((6, 6))
    for a in range(3):
        s[a, a] = 1 / e[a]
        for b in range(3):
            if a != b:
                s[a, b] = -0.08 / 6.5e9
    for i, pair in enumerate([(0, 1), (1, 2), (2, 0)]):
        s[3 + i, 3 + i] = 1 / (0.15e9 if thin in pair else 0.7e9)
    return 600, np.linalg.inv(s), 0.018


class Model:
    def __init__(self, name, x, t, mat, materials, mass=None, sheet=None, gap=0.0, joint=0.0, contacts=(), liquid=None,
                 dead=0.0, air=None, turned=None, guess=300.0, count=40, points=16):
        """x, t: straight tets; mat: index into `materials` per tet; mass: of the simulation, reached by scaling density.
        sheet: (vertices, triangles) of the middle of a thin open wall, else the outside radiates as a closed body.
        gap: openings up to this wide do not breathe. joint: loss factor at 4 kHz added by whatever is fastened on or loose inside.
        contacts: (id, position, normal or None). liquid: dict(points, normals, areas, level, rho, eta, mass, com).
        dead: mass that hangs loosely inside and takes no part. air: outline (height, radius) in metres of an open hollow, from its closed end.
        turned: axis of a body of revolution; its edges are then bent to arcs, which thin walls need.
        guess: a frequency near or below the first mode."""
        self.name, self.mat, self.dead, self.air, self.guess = name, np.asarray(mat), dead, air, guess
        used, t = np.unique(t, return_inverse=True)
        x, t = x[used], t.reshape(-1, 4)
        self.x, self.t = fem.quadratic(x, t)
        if turned is not None:
            fem.bend(self.x, self.t, turned)
        self.materials = [MATERIALS[m] if isinstance(m, str) else m for m in materials]
        self.rho = np.array([m[0] for m in self.materials], float)[self.mat]
        self.vol = shapes.volumes(x, t)
        own = float(self.rho @ self.vol)
        self.scale = 1.0 if mass is None else mass / own
        # Small differences are fittings that the mesh leaves out: weight without stiffness. Large ones mean that spec and
        # mesh disagree; then the pitch of the real shape and material is kept and only the modal mass follows the spec.
        self.stiffer = 1.0 if 0.78 < self.scale < 1.28 else self.scale
        self.rho = self.rho * self.scale
        self.mass = own * self.scale
        self.sheet, self.gap, self.joint, self.contacts, self.liquid = sheet, gap, joint, contacts, liquid
        self.count, self.npoints = count, points

    def solve(self):
        stiff = np.array([m[1] for m in self.materials]) * self.stiffer
        many = self.count if self.liquid is None else 2 * self.count + 20
        self.hz, self.u, self.solid = fem.modes(self.x, self.t, self.mat, stiff, self.rho, many, self.guess)
        share = self.strain_shares(stiff)
        # Dry recordings of guns: what is loose or oiled eats about the same time from every partial above 3 kHz.
        self.eta = share @ np.array([m[2] for m in self.materials]) + self.joint * np.minimum(1.6, (4000 / self.hz) ** 0.7)
        self.surface()
        if self.liquid is not None:
            self.wet()
        return self

    def strain_shares(self, stiff):
        """Part of each mode's elastic energy that sits in each material."""
        dl = fem.shapes(np.full((1, 4), 0.25))[1][0]
        xe = self.x[self.t]
        g = np.einsum("eab,ib->eia", np.linalg.inv(np.einsum("ia,eib->eab", dl, xe)), dl)
        out = np.zeros((self.u.shape[2], len(self.materials)))
        for m in range(self.u.shape[2]):
            d = np.einsum("eia,eib->eab", g, self.u[self.t, :, m])
            s = np.stack([d[:, 0, 0], d[:, 1, 1], d[:, 2, 2], d[:, 0, 1] + d[:, 1, 0], d[:, 1, 2] + d[:, 2, 1], d[:, 2, 0] + d[:, 0, 2]], 1)
            e = np.einsum("ei,eij,ej->e", s, stiff[self.mat], s) * self.vol
            out[m] = np.bincount(self.mat, e, len(self.materials)) / e.sum()
        return out

    def surface(self):
        """Samples of the outside: centre of each quarter of every boundary triangle, with its motion."""
        f = fem.outside(self.t)
        quarter = np.array([[0, 3, 5], [3, 1, 4], [5, 4, 2], [3, 4, 5]])
        q = f[:, quarter].reshape(-1, 3)
        p = self.x[q]
        c = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
        a = np.linalg.norm(c, axis=1)
        q, p, c, a = q[a > 0], p[a > 0], c[a > 0], a[a > 0]
        self.sx, self.sn, self.sa, self.sq = p.mean(1), c / a[:, None], a / 2, q

    def moved(self, q):
        return self.u[q].mean(1)

    def wet(self):
        """Liquid inside: still-air potential by sources outside the wall, mirrored in the free surface so that it bears no pressure."""
        L = self.liquid
        x, n, a, level, up = L["points"], L["normals"], L["areas"], L["level"], 1
        under = x[:, up] < level
        x, n, a = x[under], n[under], a[under]
        dist, i = cKDTree(self.sx).query(x, k=4)
        w = 1 / (dist ** 2 + 1e-8)
        w /= w.sum(1, keepdims=True)
        v = np.einsum("pk,pkim,pi->pm", w, self.moved(self.sq)[i], n)
        h = np.sqrt(a.sum() / 1200)
        pick = np.random.default_rng(3).permutation(len(x))[:1200]
        s = x[pick] + 1.5 * h * n[pick]
        s = s[s[:, up] < level - 0.3 * h]
        mirror = s.copy()
        mirror[:, up] = 2 * level - s[:, up]

        def field(src):
            d = x[:, None] - src[None]
            r = np.linalg.norm(d, axis=2)
            return 1 / r, -np.einsum("psi,pi->ps", d, n) / r ** 3

        (g, dg), (g2, dg2) = field(s), field(mirror)
        g, dg, r = g - g2, dg - dg2, np.sqrt(a)[:, None]
        q = np.linalg.lstsq(dg * r, v * r, rcond=1e-6)[0]
        self.liquid_miss = np.linalg.norm(dg * r @ q - v * r) / np.linalg.norm(v * r)
        added = L["rho"] * (v * a[:, None]).T @ (g @ q)
        added = 0.5 * (added + added.T)
        dry = (2 * np.pi * self.hz) ** 2
        w2, b = eigh(np.diag(dry), np.eye(len(dry)) + added)
        w2, b = w2[:self.count], b[:, :self.count]
        inertia = 1 - (b ** 2).sum(0)
        self.eta = (b ** 2 * dry[:, None] * self.eta[:, None]).sum(0) / w2 + L["eta"] * inertia
        self.hz, self.u = np.sqrt(w2) / (2 * np.pi), self.u @ b
        self.mass += L["mass"]

    def radiate(self):
        """gain: Pa at 1 m (rms over directions) per unit modal velocity."""
        hz = self.hz
        self.gain, self.how = np.zeros(len(hz)), np.array(["-"] * len(hz), dtype=object)
        if self.sheet is None:
            area = self.sa.sum()
            h = np.sqrt(area / 850)
            u = self.moved(self.sq)
            body = radiate.Body(self.sx, self.sn, self.sa, self.occupied, h, self.gap)
            self.skin_area = body.a.sum()
            v = body.velocity(u)
            two = False
            seen = cKDTree(body.x).query(self.sx)[0] < 1.3 * h
            fine = self.sx[seen], self.sn[seen], self.sa[seen], np.einsum("pim,pi->pm", u[seen], self.sn[seen])
            limit = 1.2 / h
        else:
            p, n, a, rim = sheet_points(*self.sheet)
            dist, i = cKDTree(self.sx).query(p, k=6)
            w = 1 / (dist ** 2 + 0.05 * a[:, None])
            w /= w.sum(1, keepdims=True)
            vn = np.einsum("pk,pkim,pi->pm", w, self.moved(self.sq)[i], n)
            body = radiate.Sheet(p, n, a, rim, 1000)
            self.skin_area = body.a.sum()
            v, two, fine = body.velocity(vn), True, (p, n, a, vn)
            limit = 1.3 / np.sqrt(body.a.mean())
        for m, f in enumerate(hz):
            if 2 * np.pi * f / radiate.C < limit:
                self.gain[m] = body.gain(v[:, m:m + 1], f)[0]
                self.how[m] = "sheet" if two else "body"
            else:
                self.gain[m] = radiate.face(*fine[:3], fine[3][:, m:m + 1], f, two)[0]
                self.how[m] = "face"
        self.eta_air = 4 * np.pi * self.gain ** 2 / (radiate.Z * 2 * np.pi * hz)
        self.eta = self.eta + self.eta_air
        return self

    def occupied(self, lo, h, n):
        """Which cells of a grid are mostly solid; closed cavities count as solid."""
        rng = np.random.default_rng(4)
        a = self.x[self.t[:, :4]]
        k = np.maximum(1, np.ceil(self.vol / (h / 3) ** 3)).astype(int)
        k = np.minimum(k, 400)
        i = np.repeat(np.arange(len(k)), k)
        b = rng.exponential(size=(len(i), 4))
        b /= b.sum(1, keepdims=True)
        p = np.einsum("pi,pij->pj", b, a[i])
        c = np.round((p - lo) / h).astype(int)
        v = np.bincount(np.ravel_multi_index(c.T, n), (self.vol / k)[i], int(np.prod(n))).reshape(n)
        return v > 0.5 * h ** 3

    def strikes(self):
        """Named contacts first, then points spread over the outside, corners before faces."""
        com = (self.x[self.t[:, :4]].mean(1) * (self.rho * self.vol)[:, None]).sum(0) / (self.rho @ self.vol)
        if self.liquid is not None:
            com = com + (self.liquid["com"] - com) * self.liquid["mass"] / self.mass
        ext = np.ptp(self.x, axis=0)
        self.com, self.axis = com, int(np.argmax(ext))
        r = self.x[self.t[:, :4]].mean(1) - com
        w = self.rho * self.vol * self.mass / (self.rho @ self.vol)
        self.inertia = np.einsum("e,ei,ei->", w, r, r) * np.eye(3) - np.einsum("e,ei,ej->ij", w, r, r)
        self.half = float(np.abs(self.x[:, self.axis] - com[self.axis]).max())
        size = np.linalg.norm(ext)
        at, nrm, ids = [], [], []
        for cid, pos, normal in self.contacts:
            d = np.linalg.norm(self.sx - np.asarray(pos, float), axis=1)
            if normal is not None:
                normal = np.asarray(normal, float) / np.linalg.norm(normal)
                d = d + 0.25 * size * np.maximum(0, 0.5 - self.sn @ normal)
            i = int(np.argmin(d))
            at.append(self.sx[i])
            nrm.append(self.sn[i] if normal is None else normal)
            ids.append(cid)
        hull = ConvexHull(self.x)
        hv = np.unique(hull.simplices)
        eq = hull.equations
        onhull = (self.sx @ eq[:, :3].T + eq[:, 3]).max(1) > -0.004 * size
        # Corners stand out of the hull: rank its vertices by the solid angle that their normals cover.
        far = lambda pts, have: cKDTree(np.array(have)).query(pts)[0] if len(have) else np.linalg.norm(pts - com, axis=1)
        free = []
        n = self.npoints
        for k in range(n):
            pool = self.x[hv] if k < 0.6 * n else self.sx[onhull] if k < 0.85 * n else self.sx
            d = far(pool, free)
            p = pool[int(np.argmax(d))]
            near = np.linalg.norm(self.sx - p, axis=1) < max(0.03 * size, 1.01 * np.linalg.norm(self.sx - p, axis=1).min())
            m = (self.sn[near] * self.sa[near, None])[onhull[near] if onhull[near].any() else slice(None)].sum(0)
            m = m / max(np.linalg.norm(m), 1e-30)
            free.append(p)
            at.append(p)
            nrm.append(m)
            ids.append(-1)
        self.at, self.nrm, self.ids = np.array(at), np.array(nrm), np.array(ids)
        _, i = cKDTree(self.sx).query(self.at, k=3)
        self.phi = np.einsum("pim,pi->pm", self.moved(self.sq)[i].mean(1), self.nrm)
        self.mass += self.dead
        return self

    def tail(self):
        """How the spectrum goes on above the last mode: modes per hertz, their loss and their loudness at one mode's mean displacement.
        Modes beyond 100 kHz are left to it: a hundred times slower they are dense and dull."""
        keep = max(12, int((self.hz < 1e5).sum()))
        self.hz, self.eta, self.gain, self.phi = self.hz[:keep], self.eta[:keep], self.gain[:keep], self.phi[:, :keep]
        top = self.hz[-1]
        n = len(self.hz)
        half = max(8, n // 2)
        f = self.hz[-half:]
        # N(f) = a f^p over the upper half; p is 1 for plates, 3 for lumps.
        slope, c = np.polyfit(np.log(f), np.log(np.arange(n - half + 1, n + 1) - 0.5), 1)
        slope = float(np.clip(slope, 0.5, 3.0))
        self.top, self.grow = float(top), slope - 1
        self.density = slope * n / top
        loud = np.sqrt(np.mean(self.phi[:, -half:] ** 2)) if len(self.phi) else 0
        self.tail_shape = float(loud)
        self.tail_gain = float(np.sqrt(np.mean(self.gain[-half:] ** 2)))
        self.tail_eta = float(np.exp(np.mean(np.log(self.eta[-half:]))))
        return self

    def breathe(self):
        """Resonances of the air in an open hollow, driven by the body's own jolt J along the hollow's axis: rows of Hz,
        loss factor and Pa at 1 m per N s. They are listed, not mixed into the modes."""
        self.hollow = np.zeros((0, 3))
        if self.air is not None:
            self.hollow = np.column_stack(_breathe(self.air, self.mass, 2))
        return self


def _breathe(profile, mass, count):
    """Air column behind an open mouth: profile (height, radius) from the closed end. When the body is knocked along the
    axis its air stays behind and sounds like a blown bottle. Returns Hz, loss factor and Pa at 1 m per N s along the axis."""
    z, r = np.array(profile).T
    n = 400
    end = z[-1] + 0.61 * r[-1]
    g = np.linspace(z[0], end, n + 1)
    mid = 0.5 * (g[1:] + g[:-1])
    s = np.pi * np.interp(mid, z, r) ** 2
    h = g[1] - g[0]
    a = np.zeros((n, n))
    i = np.arange(n - 1)
    a[i, i] += s[:-1] / h
    a[i, i + 1] -= s[:-1] / h
    a[i + 1, i] -= s[:-1] / h
    a[i + 1, i + 1] += s[:-1] / h
    a[n - 1, n - 1] += s[-1] / h
    w = np.full(n, h)
    w[0] = h / 2
    m = np.pi * np.interp(g[:-1], z, r) ** 2 * w
    k2, p = eigh(a, np.diag(m))
    k2, p = k2[:count], np.vstack([p[:, :count], np.zeros(count)])
    om, slope = np.sqrt(k2) * radiate.C, np.diff(p, axis=0) / h
    mouth = s[-1] * slope[-1]
    drive = (s[:, None] * slope).sum(0) * h
    lost = 1.476 * 2 * np.sqrt(1.5e-5 / (2 * om)) / np.average(r)
    return om / (2 * np.pi), mouth ** 2 * radiate.C / (4 * np.pi * om) + lost, mouth * drive * radiate.RHO * radiate.C ** 2 / (4 * np.pi * om * mass)


def sheet_points(v, f):
    p = v[f]
    c = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    a = np.linalg.norm(c, axis=1)
    e = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
    _, i, k = np.unique(np.sort(e, 1), axis=0, return_index=True, return_counts=True)
    return p.mean(1), c / a[:, None], a / 2, v[e[i[k == 1]]]
