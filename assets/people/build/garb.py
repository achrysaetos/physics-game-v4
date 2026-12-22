"""Drapes each person's clothes once and keeps the result in /tmp/people/cache."""
import hashlib, os, pickle, time
import numpy as np
import boots as Bt
import persons
import drape as D
import tailor as T
import wear as W

CACHE = "/tmp/people/cache"
HERE = os.path.dirname(os.path.abspath(__file__))


def cached(name, key, make):
    src = b"".join(open(f"{HERE}/{f}", "rb").read() for f in ("tailor.py", "cloth.c", "drape.py", "garb.py", "wear.py", "boots.py", "fit.py"))
    who = {k: v for k, v in persons.PEOPLE[name.split("_")[-1]].items() if k != "face"}
    h = hashlib.md5(src + repr((who, persons.SOLE, key)).encode()).hexdigest()[:12]
    p = f"{CACHE}/{name}_{h}.pkl"
    if not os.path.exists(p):
        os.makedirs(CACHE, exist_ok=True)
        t = time.time()
        out = make()
        print(f"{name} draped in {time.time() - t:.0f} s", flush=True)
        pickle.dump(out, open(p, "wb"))
    return pickle.load(open(p, "rb"))


def stiffness(g, kind):
    """Bending multiplier of every vertex: bands, cuffs and plackets are several layers thick."""
    out = {}
    for p in g.pieces:
        s = np.ones(p.shape)
        if kind == "legs":
            s[:7] = 25
            s[-4:] = 6
        elif p.name.startswith("sleeve"):
            if p.info["cuff_rows"]:
                s[-p.info["cuff_rows"]:] = 14
        elif p.info.get("rib_rows"):
            s[-p.info["rib_rows"]:] = 6
        elif p.name.startswith("front"):
            s[:, :4] = 8
        out[p.name] = s
    return out


def wear_in(s, field, seed, push=30.0, rounds=3, keep=.45, limit=.0035, size=11.0):
    """Creases left by hours of wear: the cloth is pushed about in random patches and partly keeps the bends."""
    import atlas as A
    for r in range(rounds):
        X = s.X.astype(float)
        f = np.stack([A.noise(X, size * (1 + .5 * r), seed + 10 * r + k, 2) for k in range(3)], 1) * push
        s.run(field, 9, force=f)
        s.crease(keep, limit)
        s.run(field, 7)


def legs(form, fabric="denim", seed=3, crease=1.0, **cut):
    """Trousers walked and crouched in, then left to hang over the boots."""
    def make():
        k = form.k
        w = W.Wearer(form, np.array([-.42, -.03, -.55]), np.array([.42, .72 * form.F["person"]["height"], .72]), h=.006)
        g = T.trousers(form, boot=w.boot[0], **cut)
        s = D.Sim(g, fabric, substeps=30, stiff=stiffness(g, "legs"), seed=seed)
        rest = w.field()
        s.run(rest, 50, swell=.04, swell_frames=35)
        z, a, b, c = (0, 0, 0, 0), (40, 60, -12, 8), (-12, 8, 40, 60), (50, 75, 50, 75)
        W.move(s, w, W.leg_pose, z, a, 8, 4)
        W.move(s, w, W.leg_pose, a, b, 10, 4)
        s.crease(.30 * crease, .003)
        W.move(s, w, W.leg_pose, b, c, 10, 4)
        s.run(w.field(W.leg_pose(*c)), 8)
        s.crease(.40 * crease, .003)
        W.move(s, w, W.leg_pose, c, z, 14, 4)
        wear_in(s, rest, seed + 40, push=22 * crease, keep=.35, limit=.003, size=9)
        # tug the hems off the boots, then let go
        tug = np.zeros((s.n, 3))
        for p in g.pieces:
            tug[s.ids[p.name][-16:], 1] = -45
        s.run(rest, 25, force=tug)
        s.run(rest, 60)
        s.run(rest, 30, damp=8)
        return s.done()
    return cached(f"legs_{form.F['id']}", (fabric, seed, crease, cut), make)


def waistband(form, trousers, yw, lift=.006):
    """The top of the trousers and the belt as a closed solid that a tucked shirt hangs over."""
    P = {p.name: p.pos for p in trousers.pieces}
    rings = []
    rows = [0, 6, 14, 24, 34]
    for r in rows:
        p = np.vstack([P["leg_l"][r], P["leg_r"][r][::-1]])
        h = T.resample(T.hull2(p[:, [0, 2]]), 96, closed=True)
        c = h.mean(0)
        h = h + D_unit(h - c) * lift
        rings.append(np.stack([h[:, 0], np.full(96, yw + .001 if r == 0 else p[:, 1].mean()), h[:, 1]], 1))
    i0 = [np.argmin(np.arctan2(r[:, 0], -r[:, 2]) % (2 * np.pi)) for r in rings]
    V = np.vstack([np.roll(r, -i, 0) for r, i in zip(rings, i0)] + [[rings[0].mean(0)], [rings[-1].mean(0)]])
    i = np.arange(5 * 96).reshape(5, 96)
    j = np.roll(i, -1, 1)
    t = np.vstack([np.stack([i[:-1], i[1:], j[1:]], -1).reshape(-1, 3), np.stack([i[:-1], j[1:], j[:-1]], -1).reshape(-1, 3),
                   np.stack([np.full(96, 480), i[0], j[0]], 1), np.stack([np.full(96, 481), j[-1], i[-1]], 1)])
    a, b, c = V[t[:, 0]], V[t[:, 1]], V[t[:, 2]]
    return V, t if np.einsum("ij,ij->", a, np.cross(b, c)) > 0 else t[:, ::-1]


def D_unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-9)


def top(form, fabric="shirting", seed=3, crease=1.0, collar=None, under=None, tucked=True, **cut):
    """Shirt or sweater: arms swung and bent for memory, then the collar on top."""
    def make():
        J, k = form.J, form.k
        yw = J["thigh_l"][1] + .108 * k
        if tucked:
            cut.setdefault("length", .585)
            cut["tuck"] = yw - .020 * k
        g = T.shirt(form, **cut)
        lo, hi = np.array([-.80, (.80 if tucked else .66) * k, -.32]), np.array([.80, J["neck"][1] + .14, .55])
        w = W.Wearer(form, lo, hi, boots=False, h=.006)
        if under is not None:
            w.solids = [waistband(form, under, yw)]
        for p in g.pieces:
            p.info["rib_rows"] = int(cut["rib"][0] * k / .0068) if cut.get("rib") is not None and not p.name.startswith("sleeve") else 0
        s = D.Sim(g, fabric, substeps=30, stiff=stiffness(g, "top"), seed=seed)
        rest = w.field()
        s.run(rest, 60, swell=.035, swell_frames=40)
        arms = lambda *q: W.arm_pose(form, *q)
        z, a, b = (0, 0, 0), (35, 75, 0), (-10, 20, 28)
        W.move(s, w, arms, z, a, 26)
        s.run(w.field(arms(*a)), 8)
        s.crease(.4 * crease, .003)
        W.move(s, w, arms, a, b, 26)
        s.crease(.25 * crease, .003)
        W.move(s, w, arms, b, z, 14)
        wear_in(s, rest, seed + 40, push=34 * crease)
        s.run(rest, 60)
        s.run(rest, 25, damp=8)
        s.done()
        out = {"shirt": g}
        if collar is not None:
            c = T.collar(form, g, **collar)
            y = J["neck"][1]
            fw = W.Wearer(form, np.array([-.24, y - .16, -.20]), np.array([.24, y + .12, .24]), boots=False, h=.0035)
            x, q, _ = D.garment_mesh(g)
            t = np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
            fw.extra = [(x, t)]
            st = np.full(c.pieces[0].shape, 40.0)
            s = D.Sim(c, fabric, substeps=40, stiff={"collar": st}, noise=.0002)
            s.crease(.95, .02)
            f = fw.field()
            s.run(f, 60, thick=.003, skin=.002)
            s.run(f, 40, thick=.003, skin=.002, damp=8)
            out["collar"] = s.done()
        return out
    return cached(f"top_{form.F['id']}", (fabric, seed, crease, collar, tucked, under is not None and under.pieces[0].pos.round(4).tobytes(), cut), make)
