"""Elastic modes of a free body: quadratic tetrahedra, consistent mass, shift-invert Lanczos."""
import ctypes
import glob
import os

import numpy as np
import scipy.sparse as sp
from scipy.sparse.linalg import LinearOperator, eigsh

EDGES = np.array([[0, 1], [1, 2], [0, 2], [0, 3], [1, 3], [2, 3]])
MKL = os.environ.get("THINGS_MKL", "/opt/things-py/mkl")


class Factor:
    """Cholesky factor of a sparse positive definite matrix, by MKL PARDISO."""

    lib = None

    def __init__(self, a):
        if Factor.lib is None:
            ctypes.CDLL(f"{MKL}/libiomp5.so", mode=ctypes.RTLD_GLOBAL)
            Factor.lib = ctypes.CDLL(glob.glob(f"{MKL}/libmkl_rt.so*")[0], mode=ctypes.RTLD_GLOBAL)
        u = sp.triu(a, format="csr")
        u.sort_indices()
        self.a = u.data.astype(np.float64)
        self.ia = (u.indptr + 1).astype(np.int32)
        self.ja = (u.indices + 1).astype(np.int32)
        self.n = a.shape[0]
        self.pt = np.zeros(64, np.int64)
        self.iparm = np.zeros(64, np.int32)
        self.iparm[[0, 1, 9, 17]] = 1, 2, 13, -1
        self.call(12, np.zeros(self.n))

    def call(self, phase, b):
        x = np.zeros_like(b)
        i = lambda v: ctypes.byref(ctypes.c_int32(v))
        p = lambda v, t: v.ctypes.data_as(ctypes.POINTER(t))
        err = ctypes.c_int32(0)
        perm = np.zeros(1, np.int32)
        Factor.lib.pardiso(
            p(self.pt, ctypes.c_int64), i(1), i(1), i(2), i(phase), i(self.n), p(self.a, ctypes.c_double),
            p(self.ia, ctypes.c_int32), p(self.ja, ctypes.c_int32), p(perm, ctypes.c_int32), i(1),
            p(self.iparm, ctypes.c_int32), i(0), p(b, ctypes.c_double), p(x, ctypes.c_double), ctypes.byref(err))
        if err.value:
            raise RuntimeError(f"pardiso phase {phase}: error {err.value}")
        return x

    def solve(self, b):
        return self.call(33, np.ascontiguousarray(b, np.float64).ravel())

    def free(self):
        self.call(-1, np.zeros(self.n))


def isotropic(e, nu):
    lam, mu = e * nu / ((1 + nu) * (1 - 2 * nu)), e / (2 * (1 + nu))
    d = np.diag([2 * mu] * 3 + [mu] * 3)
    d[:3, :3] += lam
    return d


def wood(el, er, et, glr, glt, grt, nu, grain):
    """Stiffness of wood whose fibres run along axis `grain`; the two cross directions are averaged."""
    ec, gc = 0.5 * (er + et), 0.5 * (glr + glt)
    e = [ec] * 3
    e[grain] = el
    s = np.zeros((6, 6))
    for a in range(3):
        s[a, a] = 1 / e[a]
        for b in range(3):
            if a != b:
                s[a, b] = -nu / el if grain in (a, b) else -0.4 / ec
    # Shear order: xy, yz, zx.
    for i, pair in enumerate([(0, 1), (1, 2), (2, 0)]):
        s[3 + i, 3 + i] = 1 / (gc if grain in pair else grt)
    return np.linalg.inv(s)


def quadratic(x, t):
    """Adds the nodes at the middle of the edges."""
    t = t.copy()
    a, b, c, d = (x[t[:, i]] for i in range(4))
    flip = np.einsum("ij,ij->i", np.cross(b - a, c - a), d - a) < 0
    t[flip, 1], t[flip, 2] = t[flip, 2], t[flip, 1].copy()
    e = np.sort(t[:, EDGES].reshape(-1, 2), 1)
    u, inv = np.unique(e, axis=0, return_inverse=True)
    return np.vstack([x, 0.5 * (x[u[:, 0]] + x[u[:, 1]])]), np.hstack([t, len(x) + inv.reshape(-1, 6)])


def bend(x, t, axis):
    """Moves the middle nodes of edges out to the mean distance of their ends from the axis."""
    across = [i for i in range(3) if i != axis]
    r = lambda i: np.hypot(*x[i][:, across].T)
    for k, (a, b) in enumerate(EDGES):
        mid, i = np.unique(t[:, 4 + k], return_index=True)
        want, now = 0.5 * (r(t[i, a]) + r(t[i, b])), r(mid)
        near = (now > 0.9 * want) & (now > 0)
        x[np.ix_(mid[near], across)] *= (want[near] / now[near])[:, None]


def shapes(l):
    n = np.hstack([l * (2 * l - 1), 4 * l[:, EDGES[:, 0]] * l[:, EDGES[:, 1]]])
    dl = np.zeros((len(l), 10, 4))
    for i in range(4):
        dl[:, i, i] = 4 * l[:, i] - 1
    for k, (i, j) in enumerate(EDGES):
        dl[:, 4 + k, i] = 4 * l[:, j]
        dl[:, 4 + k, j] = 4 * l[:, i]
    return n, dl[:, :, 1:] - dl[:, :, :1]


def rule4():
    a, b = 0.5854101966249685, 0.1381966011250105
    return np.full((4, 4), b) + (a - b) * np.eye(4), np.full(4, 0.25)


def rule15():
    s = np.sqrt(15.0)
    pts, w = [[0.25] * 4], [16 / 135]
    for a, wa in (((7 - s) / 34, (2665 + 14 * s) / 37800), ((7 + s) / 34, (2665 - 14 * s) / 37800)):
        for i in range(4):
            l = [a] * 4
            l[i] = 1 - 3 * a
            pts.append(l)
            w.append(wa)
    a, b = (10 - 2 * s) / 40, (10 + 2 * s) / 40
    for i, j in EDGES:
        l = [a] * 4
        l[i] = l[j] = b
        pts.append(l)
        w.append(20 / 378)
    return np.array(pts), np.array(w)


def assemble(x, t, mat, stiff, rho):
    """x nodes, t tets of ten nodes, mat a material per tet, stiff its 6x6 matrices, rho per tet."""
    n = len(x)
    k = sp.csr_matrix((3 * n, 3 * n))
    m = sp.csr_matrix((n, n))
    l4, w4 = rule4()
    l15, w15 = rule15()
    d4, (n15, d15) = shapes(l4)[1], shapes(l15)
    for s in range(0, len(t), 12000):
        e = t[s:s + 12000]
        xe = x[e]
        ke = np.zeros((len(e), 30, 30))
        de = stiff[mat[s:s + 12000]]
        for q in range(4):
            jac = np.einsum("ia,eib->eab", d4[q], xe)
            g = np.einsum("eab,ib->eia", np.linalg.inv(jac), d4[q])
            b = np.zeros((len(e), 6, 30))
            for a in range(3):
                b[:, a, a::3] = g[:, :, a]
            for r, (a, c) in enumerate([(0, 1), (1, 2), (2, 0)]):
                b[:, 3 + r, a::3] = g[:, :, c]
                b[:, 3 + r, c::3] = g[:, :, a]
            w = w4[q] * np.linalg.det(jac) / 6
            ke += np.einsum("e,eri,eij->erj", w, np.einsum("eir,eij->erj", b, de), b, optimize=True)
        jac = np.einsum("qia,eib->eqab", d15, xe)
        w = w15 * np.linalg.det(jac) / 6 * rho[s:s + 12000, None]
        me = np.einsum("eq,qi,qj->eij", w, n15, n15, optimize=True)
        dof = (3 * e[:, :, None] + np.arange(3)).reshape(len(e), 30)
        put = lambda v, ix, size: sp.csr_matrix(
            (v.ravel(), (np.repeat(ix, ix.shape[1], 1).ravel(), np.tile(ix, (1, ix.shape[1])).ravel())), shape=(size, size))
        k = k + put(ke, dof, 3 * n)
        m = m + put(me, e, n)
    return k, m


def modes(x, t, mat, stiff, rho, count, guess=300.0):
    """About the first `count` elastic modes: Hz and mass-normalised shapes (nodes, 3, modes)."""
    k, m = assemble(x, t, mat, stiff, rho)
    big = sp.kron(m, sp.eye(3), format="csr")
    shift = (2 * np.pi * guess) ** 2
    f = Factor(k + shift * big)
    n = 3 * len(x)
    try:
        w, v = eigsh(k, count + 6, big, sigma=-shift, OPinv=LinearOperator((n, n), f.solve), tol=1e-8,
                     ncv=min(n - 1, int(1.6 * count) + 28), v0=np.random.default_rng(0).standard_normal(n))
    finally:
        f.free()
    o = np.argsort(w)
    hz = np.sqrt(np.maximum(w[o], 0)) / (2 * np.pi)
    # Pieces that only touch along a line swing on it; such hinges ring no more than the six rigid motions do.
    # A piece that floats free has six more, and its blows would not reach the rest.
    loose = int((hz < 0.01 * guess).sum())
    if loose < 6 or loose > 11:
        raise RuntimeError(f"{loose} motions without stiffness: {hz[:14]}")
    return hz[loose:], v[:, o[loose:]].reshape(len(x), 3, -1), float(m.sum())


def outside(t):
    """Six-node triangles of the boundary, wound outward."""
    face = np.array([[0, 2, 1, 6, 5, 4], [0, 1, 3, 4, 8, 7], [1, 2, 3, 5, 9, 8], [0, 3, 2, 7, 9, 6]])
    f = t[:, face].reshape(-1, 6)
    key = np.sort(f[:, :3], 1)
    _, i, c = np.unique(key, axis=0, return_index=True, return_counts=True)
    return f[i[c == 1]]
