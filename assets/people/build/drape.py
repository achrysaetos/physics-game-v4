"""Drapes a tailor.Garment on the body with cloth.c. Fabric numbers are physical (SI)."""
import ctypes, functools, hashlib, os, subprocess
import numpy as np
import fit

HERE = os.path.dirname(os.path.abspath(__file__))

# areal density kg/m2, bending rigidity N m, stretch and shear stiffness N/m
FABRIC = {
    "denim": dict(rho=0.42, bend=6e-5, stretch=4000, shear=160),
    "canvas": dict(rho=0.34, bend=7e-5, stretch=4000, shear=180),
    "shirting": dict(rho=0.16, bend=1.1e-5, stretch=2500, shear=60),
    "twill": dict(rho=0.24, bend=2.2e-5, stretch=2500, shear=80),
    "jersey": dict(rho=0.18, bend=6e-6, stretch=250, shear=60),
    "fleece": dict(rho=0.32, bend=3.0e-5, stretch=350, shear=110),
}


@functools.lru_cache(None)
def lib(name="cloth"):
    """Compiles <name>.c on first use."""
    src = open(f"{HERE}/{name}.c", "rb").read()
    so = f"/tmp/people/{name}_{hashlib.md5(src).hexdigest()[:10]}.so"
    if not os.path.exists(so):
        subprocess.check_call(["gcc", "-O3", "-march=native", "-ffast-math", "-shared", "-fPIC", "-o", so, f"{HERE}/{name}.c", "-lm"])
    L = ctypes.CDLL(so)
    if name == "cloth":
        L.drape.restype = ctypes.c_double
    return L


def ptr(a, t=ctypes.c_float):
    return a.ctypes.data_as(ctypes.POINTER(t))


def F32(a):
    return np.ascontiguousarray(a, np.float32)


def vertex_normals(v, t):
    n = np.zeros_like(v)
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    for k in range(3):
        np.add.at(n, t[:, k], fn)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def rim_of(t, n):
    e = np.sort(np.vstack([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1)
    u, c = np.unique(e, axis=0, return_counts=True)
    r = np.zeros(n, np.uint8)
    r[u[c == 1].ravel()] = 1
    return r


class Field:
    """Signed distance to everything the cloth may not enter."""

    def __init__(self, lo, hi, h=0.005, band=0.05):
        self.o, self.h, self.band = F32(lo), h, band
        self.n = np.ascontiguousarray(np.ceil((np.array(hi) - lo) / h).astype(np.int32) + 1)
        self.d = np.full(int(np.prod(self.n.astype(np.int64))), band, np.float32)

    def add(self, v, t, closed=True, offset=0.0):
        n = vertex_normals(v, t)
        r = rim_of(t, len(v))
        v32, n32, t32 = F32(v), F32(n), np.ascontiguousarray(t, np.int32)
        lib().sdf_merge(ptr(v32), ptr(n32), ptr(r, ctypes.c_uint8), ptr(t32, ctypes.c_int), len(t32), int(closed),
                        ctypes.c_float(offset), ptr(self.o), ctypes.c_float(self.h), ptr(self.n, ctypes.c_int),
                        ctypes.c_float(self.band), ptr(self.d))
        return self


def topology(g):
    """Welded particle ids per piece: seam partners share one particle."""
    base, off = {}, 0
    for p in g.pieces:
        base[p.name] = np.arange(p.shape[0] * p.shape[1]).reshape(p.shape) + off
        off += p.shape[0] * p.shape[1]
    parent = np.arange(off)

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    for a, ia, b, ib in g.seams:
        for i, j in zip(base[a][ia[:, 0], ia[:, 1]], base[b][ib[:, 0], ib[:, 1]]):
            parent[root(i)] = root(j)
    r = np.array([root(i) for i in range(off)])
    _, ids = np.unique(r, return_inverse=True)
    return {n: ids[i] for n, i in base.items()}, int(ids.max()) + 1


def quads(ids, flip):
    q = np.stack([ids[:-1, :-1], ids[1:, :-1], ids[1:, 1:], ids[:-1, 1:]], -1).reshape(-1, 4)
    return q[:, ::-1] if flip else q


def inside_out(p, field="pos"):
    """True if the grid's own winding faces the body."""
    P = getattr(p, field)
    axis = P.mean(1, keepdims=True) if p.name.startswith(("leg", "sleeve")) else P.mean((0, 1), keepdims=True) * [0, 0, 0] + P * [0, 1, 0]
    n = np.cross(P[1:, :-1] - P[:-1, :-1], P[:-1, 1:] - P[:-1, :-1])
    return float((n * (P - axis)[:-1, :-1]).sum()) < 0


def garment_mesh(g, field="pos"):
    ids, n = topology(g)
    x, c = np.zeros((n, 3)), np.zeros(n)
    for p in g.pieces:
        np.add.at(x, ids[p.name], getattr(p, field))
        np.add.at(c, ids[p.name], 1)
    return x / c[:, None], np.vstack([quads(ids[p.name], inside_out(p, field)) for p in g.pieces]), ids


class Sim:
    """One garment being draped. `run` can be called repeatedly with a different Field as the body moves."""

    def __init__(self, g, fabric, stiff=None, hard=None, noise=0.001, seed=3, substeps=40):
        """`stiff` {piece: (R, C) multiplier on bending}, `hard` {piece: multiplier on stretch}.
        A piece's `pin` of 1 fixes a vertex at its wrap position."""
        fab = FABRIC[fabric]
        self.g, self.substeps = g, substeps
        self.ids, self.n = ids, n = topology(g)
        x, cnt, self.mass, pin = np.zeros((n, 3)), np.zeros(n), np.zeros(n), np.zeros(n)
        E, ER, EC, T, TW, TR, TC, rim = [], [], [], [], [], [], [], {}

        def edge(i, j, rest, k):
            E.append(np.stack([i.ravel(), j.ravel()], 1))
            ER.append(rest.ravel())
            EC.append(np.broadcast_to(1 / np.asarray(k, float), rest.shape).ravel())

        def triple(a, b, c, ha, hc, rest, B):
            T.append(np.stack([a.ravel(), b.ravel(), c.ravel()], 1))
            TW.append(np.stack([(hc / (ha + hc)).ravel(), (ha / (ha + hc)).ravel()], 1))
            TR.append(rest.ravel())
            TC.append((ha * hc / (4 * B)).ravel())

        d = lambda a, b: np.linalg.norm(a - b, axis=-1)
        for p in g.pieces:
            i, f = ids[p.name], p.flat
            np.add.at(x, i, p.wrap)
            np.add.at(cnt, i, 1)
            if p.pin is not None:
                np.maximum.at(pin, i, p.pin)
            B = fab["bend"] * (stiff or {}).get(p.name, np.ones(p.shape))
            H = (hard or {}).get(p.name, 1.0)
            cu, cv = d(f[:, 1:], f[:, :-1]), d(f[1:], f[:-1])
            area = np.zeros(p.shape)
            q = 0.5 * (cu[1:] + cu[:-1]) * 0.5 * (cv[:, 1:] + cv[:, :-1]) / 4
            for a in (slice(None, -1), slice(1, None)):
                for b in (slice(None, -1), slice(1, None)):
                    area[a, b] += q
            np.add.at(self.mass, i, area * fab["rho"])
            edge(i[:, 1:], i[:, :-1], cu, fab["stretch"] * H)
            edge(i[1:], i[:-1], cv, fab["stretch"] * H)
            edge(i[1:, 1:], i[:-1, :-1], d(f[1:, 1:], f[:-1, :-1]), fab["shear"])
            edge(i[1:, :-1], i[:-1, 1:], d(f[1:, :-1], f[:-1, 1:]), fab["shear"])
            for (a, b, c, ha, hc, fa, fb, fc, bb) in (
                    (i[:, :-2], i[:, 1:-1], i[:, 2:], cu[:, :-1], cu[:, 1:], f[:, :-2], f[:, 1:-1], f[:, 2:], B[:, 1:-1]),
                    (i[:-2], i[1:-1], i[2:], cv[:-1], cv[1:], f[:-2], f[1:-1], f[2:], B[1:-1])):
                wa, wc = hc / (ha + hc), ha / (ha + hc)
                rest = np.linalg.norm(fa * wa[..., None] + fc * wc[..., None] - fb, axis=-1)
                triple(a, b, c, ha, hc, rest, bb)
            # inward neighbour of every rim vertex, to carry bending across seams
            inner = {}
            R, C = p.shape
            for c in range(1, C - 1):
                inner[(0, c)], inner[(R - 1, c)] = (1, c), (R - 2, c)
            for r in range(R):
                inner[(r, 0)], inner[(r, C - 1)] = (r, 1), (r, C - 2)
            rim[p.name] = (inner, p)
        for a, ia, b, ib in g.seams:
            (na, pa), (nb, pb) = rim[a], rim[b]
            r = np.array([(ids[a][na[u]], ids[a][u], ids[b][nb[w]], d(pa.flat[u], pa.flat[na[u]]), d(pb.flat[w], pb.flat[nb[w]]))
                          for u, w in zip(map(tuple, ia), map(tuple, ib))])
            # a felled seam is several layers thick
            triple(*(r[:, k].astype(int) for k in range(3)), r[:, 3], r[:, 4], np.zeros(len(r)), fab["bend"] * 3 * np.ones(len(r)))
        x = x / cnt[:, None]
        rng = np.random.default_rng(seed)
        free = pin < 1
        x[free] += rng.normal(0, noise, (free.sum(), 3))
        self.im = F32(np.where(free, 1 / np.maximum(self.mass, 1e-9), 0))
        self.X, self.V = F32(x), F32(np.zeros_like(x))
        # a fixed shuffle keeps Gauss-Seidel from drifting the cloth in grid order
        pe, pt = rng.permutation(sum(map(len, E))), rng.permutation(sum(map(len, T)))
        self.e = np.ascontiguousarray(np.vstack(E)[pe], np.int32)
        self.t = np.ascontiguousarray(np.vstack(T)[pt], np.int32)
        cat = lambda q, o: F32(np.concatenate(q)[o])
        self.er, self.ec, self.tw, self.tr, self.tc = cat(ER, pe), cat(EC, pe), cat(TW, pt), cat(TR, pt), cat(TC, pt)

    def run(self, field, frames, swell=0.0, swell_frames=0, skin=0.003, mu=0.35, thick=0.0045, damp=2.0, gravity=9.81, force=None):
        n = self.n
        tgt, pull = F32(self.X), F32(np.zeros(n))
        sk = F32(np.full(n, skin) if np.isscalar(skin) else skin)
        fo = F32(np.zeros((n, 3)) if force is None else force * self.mass[:, None])
        f, i = ctypes.c_float, ctypes.c_int
        self.speed = lib().drape(
            n, ptr(self.X), ptr(self.V), ptr(self.im), ptr(tgt), ptr(pull), len(self.e), ptr(self.e, i), ptr(self.er), ptr(self.ec),
            len(self.t), ptr(self.t, i), ptr(self.tw), ptr(self.tr), ptr(self.tc), ptr(field.o), f(field.h), ptr(field.n, i),
            ptr(field.d), ptr(sk), f(swell), swell_frames, frames, self.substeps, f(gravity), f(damp), f(mu), f(thick),
            f(0.35 * thick * 60 * self.substeps), ptr(fo))
        return self

    def crease(self, keep=0.35, limit=0.004):
        """Bends held now are partly remembered, as worn cotton does."""
        X, w = self.X, self.tw
        L = np.linalg.norm(X[self.t[:, 0]] * w[:, :1] + X[self.t[:, 2]] * w[:, 1:] - X[self.t[:, 1]], axis=1)
        self.tr = F32(np.maximum(self.tr, np.minimum(keep * L, limit)))
        return self

    def done(self):
        X = self.X.astype(float)
        for p in self.g.pieces:
            p.pos = X[self.ids[p.name]]
        s = np.linalg.norm(X[self.e[:, 0]] - X[self.e[:, 1]], axis=1) / self.er - 1
        print(f"particles {self.n} fastest {self.speed:.3f} m/s, stretch 95% {np.quantile(s, .95):.3f} worst {s.max():.3f}", flush=True)
        return self.g
