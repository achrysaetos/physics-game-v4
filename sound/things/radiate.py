"""Sound field of a vibrating surface: far pressure at 1 m, root mean square over directions, per unit normal velocity."""
import numpy as np
from scipy.linalg.blas import zherk
from scipy.linalg import cho_factor, cho_solve, lu_factor, lu_solve
from scipy.ndimage import binary_fill_holes, distance_transform_edt, gaussian_filter
from scipy.spatial import cKDTree

C, RHO = 344.0, 1.2
Z = RHO * C


def sphere(n):
    i = np.arange(n) + 0.5
    z, a = 1 - 2 * i / n, np.pi * (1 + 5 ** 0.5) * i
    r = np.sqrt(1 - z * z)
    return np.stack([r * np.cos(a), r * np.sin(a), z], 1)


def directions(ka):
    return sphere(int(np.clip(4 * (ka + 4) ** 2, 100, 1500)))


def rms(p):
    return np.sqrt(np.mean(np.abs(p) ** 2, 0))


def face(points, normals, areas, v, f, two_sided, room=4_000_000):
    """High frequencies: every patch pushes the air before it as a plane wave does (p = rho c v)."""
    k = 2 * np.pi * f / C
    d = directions(k * np.linalg.norm(points - points.mean(0), axis=1).max())[::2]
    # Patches that lie together, well within a wavelength, and face the same way act as one.
    side = np.argmax(np.hstack([normals, -normals]), 1)
    cell = np.round(points * 9 * f / C).astype(np.int64)
    _, own = np.unique(np.column_stack([cell, side]), axis=0, return_inverse=True)
    total = lambda q: np.stack([np.bincount(own.ravel(), q[:, i]) for i in range(q.shape[1])], 1)
    size = total(areas[:, None])
    points, normals, push = total(points * areas[:, None]) / size, total(normals * areas[:, None]) / size, total(v * areas[:, None])
    x, n, push = np.float32(k * points.T), np.float32(normals.T), np.float32(push)
    out = []
    step = max(1, room // len(points))
    for s in range(0, len(d), step):
        e = np.float32(d[s:s + step])
        c = e @ n
        w = 2 * c if two_sided else 1 + c
        phase = e @ x
        out.append((w * np.cos(phase)) @ push - 1j * ((w * np.sin(phase)) @ push))
    return rms(np.vstack(out) * k * Z / (4 * np.pi))


class Body:
    """A closed body. Point sources inside it are fitted to the velocity of a skin that closes its gaps."""

    def __init__(self, points, normals, areas, solid, spacing, gap):
        """points: samples of the real surface; solid(origin, step, counts) -> cells that are full; gap: holes up to this wide are closed."""
        h = spacing
        pad = gap + 3 * h
        lo, hi = points.min(0) - pad, points.max(0) + pad
        n = np.ceil((hi - lo) / h).astype(int) + 1
        ax = [lo[i] + h * np.arange(n[i]) for i in range(3)]
        g = np.stack(np.meshgrid(*ax, indexing="ij"), -1)
        full = solid(lo, h, n)
        near = cKDTree(points).query(g.reshape(-1, 3), distance_upper_bound=0.75 * h)[0].reshape(n)
        # Parts thinner than the grid would fall between its points.
        full |= (near < 0.5 * h) & (distance_transform_edt(~full, sampling=h) > 1.5 * h)
        r = 0.5 * gap
        if r > 0:
            grown = distance_transform_edt(~full, sampling=h) <= r
            full |= distance_transform_edt(grown, sampling=h) > r
        full = binary_fill_holes(full)
        self.skin(full, lo, h)
        # The skin moves as the metal nearest to it does.
        dist, self.near = cKDTree(points).query(self.x, k=4)
        w = areas[self.near] / (dist ** 2 + (0.3 * h) ** 2)
        self.w = w / w.sum(1, keepdims=True)
        self.normals = normals
        depth = distance_transform_edt(full, sampling=h)
        self.sources(full, depth, lo, h)

    def skin(self, full, lo, h):
        soft = distance_transform_edt(full) - distance_transform_edt(~full)
        soft = np.where(full, soft - 0.5, soft + 0.5)
        smooth = gaussian_filter(soft, 0.8)
        grad = np.stack(np.gradient(smooth), -1)
        xs, ns, ws = [], [], []
        for a in range(3):
            for sign in (1, -1):
                other = np.roll(full, -sign, a)
                i = np.argwhere(full & ~other)
                step = np.zeros(3, int)
                step[a] = sign
                g = grad[tuple(i.T)] + grad[tuple((i + step).T)]
                nrm = -g / np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-9)
                xs.append(lo + h * (i + 0.5 * step))
                ns.append(nrm)
                ws.append(h * h * np.maximum(nrm[:, a] * sign, 0.02))
        self.x, self.n, self.a = np.vstack(xs), np.vstack(ns), np.concatenate(ws)

    def sources(self, full, depth, lo, h):
        ring = np.argwhere(full & (depth > 1.2 * h) & (depth < 2.3 * h))
        deep = np.argwhere(full & (depth >= 2.3 * h))
        thin = np.argwhere(full & (depth <= 1.2 * h))
        s = lo + h * ring
        rng = np.random.default_rng(1)
        if len(thin):
            # Thin places have no room below the skin: use their middle.
            t = lo + h * thin
            if len(s):
                t = t[cKDTree(s).query(t)[0] > 2.0 * h]
            s = np.vstack([s, t])
        if len(deep):
            s = np.vstack([s, lo + h * deep[rng.permutation(len(deep))[:max(8, len(ring) // 12)]]])
        most = int(min(1500, 0.55 * len(self.x)))
        if len(s) > most:
            s = s[rng.permutation(len(s))[:most]]
        self.s = s

    def velocity(self, u):
        """Normal velocity of the skin from the surface's displacement vectors (points, 3, modes)."""
        return np.einsum("pk,pkim,pi->pm", self.w, u[self.near], self.n)

    def gain(self, v, f):
        """v: skin velocity (points, modes) of modes at about the same frequency f."""
        k = 2 * np.pi * f / C
        d = self.x[:, None] - self.s[None]
        r = np.linalg.norm(d, axis=2)
        g = np.exp(-1j * k * r) / (4 * np.pi * r)
        dg = -(1j * k + 1 / r) * g * np.einsum("psi,pi->ps", d, self.n) / r
        scale = np.sqrt(self.a)[:, None]
        a = dg * scale
        col = np.linalg.norm(a, axis=0)
        a /= col
        m = zherk(1.0, a, trans=2, lower=1)
        m[np.diag_indices_from(m)] += 1e-7
        q = cho_solve(cho_factor(m, lower=True), a.conj().T @ (v * scale))
        self.miss = np.linalg.norm(a @ q - v * scale, axis=0) / np.maximum(np.linalg.norm(v * scale, axis=0), 1e-30)
        q = q / col[:, None]
        e = directions(k * np.linalg.norm(self.s - self.s.mean(0), axis=1).max())
        # dp/dn = -i w rho v, and dg was fitted to v itself.
        return rms(np.exp(1j * k * (e @ self.s.T)) @ q / (4 * np.pi)) * 2 * np.pi * f * RHO


class Sheet:
    """A thin open sheet: the pressure jump across it is the unknown, so both sides and the opening are right."""

    def __init__(self, points, normals, areas, rim, count=1500):
        """rim: segments (n, 2, 3) of the open edges, wound with the normals; closed edges leave it empty."""
        rng = np.random.default_rng(2)
        if len(points) > count:
            f = np.hstack([points, normals * np.sqrt(areas.sum() / count)])
            c = f[rng.choice(len(f), count, replace=False, p=areas / areas.sum())]
            for _ in range(12):
                own = cKDTree(c).query(f)[1]
                w = np.bincount(own, areas, count)
                c = np.stack([np.bincount(own, areas * f[:, i], count) for i in range(6)], 1) / np.maximum(w, 1e-30)[:, None]
                empty = w == 0
                c[empty] = f[rng.choice(len(f), empty.sum())]
            own = np.unique(cKDTree(c).query(f)[1], return_inverse=True)[1]
            n = own.max() + 1
            self.own = own
            self.share = areas / np.bincount(own, areas, n)[own]
            mean = lambda q: np.stack([np.bincount(own, self.share * q[:, i], n) for i in range(3)], 1)
            self.x, self.n = mean(points), mean(normals)
            self.n /= np.linalg.norm(self.n, axis=1, keepdims=True)
            self.a = np.bincount(own, areas, n)
        else:
            self.own, self.share = np.arange(len(points)), np.ones(len(points))
            self.x, self.n, self.a = points, normals, areas
        d = self.x[:, None] - self.x[None]
        self.r = np.linalg.norm(d, axis=2)
        np.fill_diagonal(self.r, 1.0)
        e = d / self.r[..., None]
        self.nn = self.n @ self.n.T
        self.en = np.einsum("pqi,pi->pq", e, self.n) * np.einsum("pqi,qi->pq", e, self.n)
        # With a uniform jump the still field is that of a current along the rim; it fixes the singular terms.
        still = (self.nn - 3 * self.en) / (4 * np.pi * self.r ** 3) * self.a
        np.fill_diagonal(still, 0)
        edge = np.zeros(len(self.x))
        if len(rim):
            seg = rim
            for _ in range(2):
                mid = seg.mean(1)
                seg = np.concatenate([np.stack([seg[:, 0], mid], 1), np.stack([mid, seg[:, 1]], 1)])
            m, dl = seg.mean(1), seg[:, 1] - seg[:, 0]
            for s in range(0, len(self.x), 400):
                b = self.x[s:s + 400, None] - m[None]
                rr = np.sqrt((b ** 2).sum(2) + (0.15 * np.sqrt(self.a[s:s + 400, None])) ** 2)
                edge[s:s + 400] = np.einsum("psi,pi->p", np.cross(dl[None], b) / rr[..., None] ** 3, self.n[s:s + 400]) / (4 * np.pi)
        self.diag = -edge - still.sum(1)

    def velocity(self, vn):
        """Averages a normal velocity given at the sheet's own points."""
        n = len(self.x)
        return np.stack([np.bincount(self.own, self.share * vn[:, m], n) for m in range(vn.shape[1])], 1)

    def gain(self, v, f):
        k = 2 * np.pi * f / C
        r, kr = self.r, k * self.r
        g = np.exp(-1j * kr) / (4 * np.pi * r ** 3)
        # d2G/dn dn' of exp(-ikr)/(4 pi r)
        n2 = g * ((1 + 1j * kr) * self.nn - (3 + 3j * kr - kr ** 2) * self.en) * self.a
        a = np.sqrt(self.a / np.pi)
        np.fill_diagonal(n2, self.diag - (np.exp(-1j * k * a) / (2 * a) + 0.5j * k - 1 / (2 * a)))
        jump = lu_solve(lu_factor(n2), v.astype(complex))
        e = directions(k * np.linalg.norm(self.x - self.x.mean(0), axis=1).max())
        p = (1j * k * (e @ self.n.T) * np.exp(1j * k * (e @ self.x.T))) @ (jump * self.a[:, None]) / (4 * np.pi)
        return rms(p) * 2 * np.pi * f * RHO
