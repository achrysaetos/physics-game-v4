"""Folds that form when a joint bends: the draped clothes are simulated again on the runtime's own skinned body in a few key poses.

What the simulation adds beyond linear blend skinning is stored per vertex, in rest space, as one blend target per key pose.
"""
import hashlib, os, pickle, subprocess, sys, time
import numpy as np
import body as B
import boots as Bt
import drape as D
import fit
import garb as G
import tailor as T
import wear as W
import weights as Wt

X = lambda d: B.rot([1, 0, 0], np.radians(d))
Y = lambda d: B.rot([0, 1, 0], np.radians(d))
Z = lambda d: B.rot([0, 0, 1], np.radians(d))


def both(f):
    """Local rotations for both sides from f(side sign)."""
    return {f"{n}_{s}": R for s, sg in (("l", 1), ("r", -1)) for n, R in f(sg).items()}


def aim_arm(form, want, u):
    """Upper arms swung a share u of the way from rest to the chest-frame direction `want` (left arm)."""
    out = {}
    for s, sg in (("l", 1), ("r", -1)):
        a = T.fit.B.between(form.J[f"farm_{s}"] - form.J[f"uarm_{s}"], np.array(want) * [sg, 1, 1])
        w = np.array([a[2, 1] - a[1, 2], a[0, 2] - a[2, 0], a[1, 0] - a[0, 1]])
        ang = np.arctan2(np.linalg.norm(w) / 2, (np.trace(a) - 1) / 2)
        out[f"uarm_{s}"] = B.rot(w, ang * u)
    return out


def elbow(form, deg):
    out = {}
    for s in "lr":
        J = form.J
        out[f"farm_{s}"] = B.rot(np.cross(J[f"farm_{s}"] - J[f"uarm_{s}"], J[f"hand_{s}"] - J[f"farm_{s}"]), np.radians(deg))
    return out


# upper arm directions in the chest's frame, left side
REACH = dict(down=(.26, -.96, .06), fwd=(-.20, -.10, .97), up=(.30, .94, .12))
KEYS = {
    "top": {**{n: (lambda f, u, d=d: aim_arm(f, d, u)) for n, d in REACH.items()},
            "elbow": lambda f, u: elbow(f, 100 * u),
            "stoop": lambda f, u: dict(abdomen=X(22 * u), thorax=X(20 * u), chest=X(14 * u))},
    "legs": {"hip": lambda f, u: both(lambda sg: dict(thigh=Z(sg * 6 * u) @ X(-90 * u))),
             "knee": lambda f, u: both(lambda sg: dict(shank=X(100 * u)))},
}
KEYS["loose"] = KEYS["top"] | {"hip": KEYS["legs"]["hip"]}          # a top worn outside the trousers


class Puppet:
    """The body as the runtime skins it, as a distance field the cloth collides with."""

    def __init__(self, form, Wb, lo, hi, boots=False, h=.006):
        self.form, self.lo, self.hi, self.h = form, lo, hi, h
        self.i, self.w = Wt.top4(Wb)
        self.boot = Bt.solid(form) if boots else None
        self.solids = []
        self.below = Wb[:, [Wt.IX[n] for n in ("pelvis", "thigh_l", "thigh_r", "twist_thigh_l", "twist_thigh_r")]].sum(1)
        self.trousers = 0.0         # how far cloth stands off the legs because something is worn there

    def body(self, local):
        R, t = Wt.pose(self.form, local)
        return Wt.skin(self.form.v, self.form.v, self.i, self.w, R, t)[0], R, t

    def field(self, local):
        v, R, t = self.body(local)
        if self.trousers:
            v = v + D.vertex_normals(v, fit.TRIS) * (self.trousers * self.below)[:, None]
        f = D.Field(self.lo, self.hi, self.h).add(v, fit.TRIS)
        if self.boot:
            b, tr = self.boot
            for s, sg in (("l", 1), ("r", -1)):
                k = Wt.IX[f"foot_{s}"]
                f.add((b * [sg, 1, 1]) @ R[k].T + t[k], tr if sg > 0 else tr)
        for v2, t2 in self.solids:
            f.add(v2, t2)
        return f


def particle_weights(form, Wb, g, ids, n, kind):
    """Joint weights of every cloth particle, as the garment's mesh will have them."""
    out, cnt = np.zeros((n, len(Wt.JOINTS))), np.zeros(n)
    for q in g.pieces:
        side = q.name[-1] if q.name[-2:] in ("_l", "_r") else ""
        part = "leg" if kind == "legs" else "sleeve" if q.name.startswith("sleeve") else "loose" if kind == "loose" else "trunk"
        v = q.pos.reshape(-1, 3)
        w = Wt.garment(form, Wb, v, part, np.full(len(v), side), rounds=0)
        np.add.at(out, ids[q.name].ravel(), w)
        np.add.at(cnt, ids[q.name].ravel(), 1)
    return Wt.top4(out / cnt[:, None])


def blend(i, w, R, t):
    """Blended matrix and offset of every vertex."""
    return np.einsum("vk,vkab->vab", w, R[i]), np.einsum("vk,vka->va", w, t[i])


def simulate(form, Wb, kind, key, g, fabric, solids=(), steps=18, hold=60):
    """Particle positions of garment g after the body moves from rest into a key pose."""
    pose = KEYS[kind][key]
    k, H = form.k, form.F["person"]["height"]
    if kind == "legs":
        lo, hi = np.array([-.48, -.05, -.80]), np.array([.48, .72 * H, 1.02])
    else:
        lo, hi = np.array([-.86, .78 * k, -.36]), np.array([.86, form.J["neck"][1] + (.62 if key == "up" else .16), .80])
        if key == "stoop":
            hi[2] = .95
        if key == "hip":
            lo[1] = .60 * k
    p = Puppet(form, Wb, lo, hi, boots=kind == "legs")
    p.solids = list(solids)
    p.trousers = .018 if key == "hip" and kind == "loose" else 0.0
    stiff = G.stiffness(g, kind)
    s = D.Sim(g, fabric, substeps=30, stiff=stiff, noise=0)
    X0 = np.zeros((s.n, 3))
    for q in g.pieces:
        X0[s.ids[q.name]] = q.pos
    s.X[:] = X0
    s.crease(.75, .004)
    # each step first carries the cloth along with the skin, so no limb can outrun its sleeve, then lets it fold
    wi, ww = particle_weights(form, Wb, g, s.ids, s.n, kind)
    M0, t0 = blend(wi, ww, *Wt.pose(form, {}))
    free = s.im > 0
    for a in range(1, steps + 1):
        local = pose(form, a / steps)
        M, t = blend(wi, ww, *Wt.pose(form, local))
        x = np.linalg.solve(M0, (s.X - t0)[..., None])
        s.X[free] = (np.einsum("vab,vb->va", M, x[..., 0]) + t)[free]
        s.V[:] *= .3
        M0, t0 = M, t
        s.run(p.field(local), 3)
    f = p.field(pose(form, 1.0))
    s.crease(.25, .003)
    s.run(f, hold)
    s.run(f, 25, damp=8)
    out = s.X.astype(float)
    print(f"{kind} {key}: fastest {s.speed:.3f} m/s", flush=True)
    return {q.name: out[s.ids[q.name]] for q in g.pieces}


def cache_path(form, kind, key, g, fabric):
    src = b"".join(open(f"{G.HERE}/{f}", "rb").read() for f in ("cloth.c", "drape.py", "folds.py"))
    h = hashlib.md5(src + repr((kind.replace("loose", "top"), key, fabric, form.F["id"])).encode() + b"".join(p.pos.round(4).tobytes() for p in g.pieces)).hexdigest()[:12]
    return f"{G.CACHE}/fold_{form.F['id']}_{kind.replace("loose", "top")}_{key}_{h}.pkl"


def posed(form, Wb, kind, key, g, fabric, solids=()):
    path = cache_path(form, kind, key, g, fabric)
    if not os.path.exists(path):
        t = time.time()
        out = simulate(form, Wb, kind, key, g, fabric, solids)
        pickle.dump(out, open(path, "wb"))
        print(f"{path} in {time.time() - t:.0f} s", flush=True)
    return pickle.load(open(path, "rb"))


def missing(form, kind, g, fabric):
    return [k for k in KEYS[kind] if not os.path.exists(cache_path(form, kind, k, g, fabric))]


def ahead(form, pid, kinds):
    """Simulates every key pose that is not cached yet, one process each. `kinds` {kind: (garment, fabric)}."""
    jobs = [(kind, key) for kind, (g, fabric) in kinds.items() for key in missing(form, kind, g, fabric)]
    running = []
    while jobs or running:
        while jobs and len(running) < (os.cpu_count() or 2):
            running.append(subprocess.Popen([sys.executable, __file__, pid, *jobs.pop(0)], stdout=subprocess.DEVNULL))
        for r in [r for r in running if r.poll() is not None]:
            if r.returncode:
                raise RuntimeError(f"fold simulation failed: {r.args}")
            running.remove(r)
        time.sleep(.3)


if __name__ == "__main__":
    import people
    P = people.Person(sys.argv[1])
    P.fold(*sys.argv[2:4])
