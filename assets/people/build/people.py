"""Builds one person: python people.py <id> [stage ...]. Stages: skin, under, clothes, boots, eyes, hair, glb (default all).

Each stage leaves its meshes and images in /tmp/people/out/<id>/, so one can be repainted without the others.
"""
import json, os, pickle, subprocess, sys, time
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, "/tmp/people/site")
import atlas as A
import body as B
import clothes as Cl
import clothpaint as C
import fit
import faces
import flesh as Fl
import foldmap as Fm
import folds as Fo
import garb as G
import glb
import layers
import leather as Le
import sheets as S
import skinpaint as K
import tailor as T
import weights as Wt
from looks import LOOKS

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
OUT = "/tmp/people/out"


def slipped(form, shirt):
    """Sleeves whose cuff came off the hand while the cloth was simulated: it hangs beside the wrist, crumpled flat."""
    out = []
    for p in shirt.pieces:
        if not p.info.get("cuff_rows"):
            continue
        J, s = form.J, p.name[-1]
        along = A.unit(J[f"hand_{s}"] - J[f"farm_{s}"])
        across = A.unit(np.cross(along, [0, 0, 1.0]))
        flat = (p.pos[-p.info["cuff_rows"]:] - J[f"hand_{s}"]) @ np.stack([across, np.cross(along, across)], 1) @ [1, 1j]
        if (abs(np.angle(np.roll(flat, -1, 1) / flat).sum(1)) < np.pi).any():
            out.append(p.name)
    return out


class Person:
    def __init__(self, pid):
        self.id, self.look = pid, LOOKS[pid]
        self.dir = f"{OUT}/{pid}"
        os.makedirs(self.dir, exist_ok=True)
        self.form = T.Form(self.look.get("body", pid))
        self.form.axes = json.load(open(f"{ROOT}/spec/people/{self.look.get('body', pid)}.json"))["finger_axes"]
        self._w = None

    @property
    def Wb(self):
        if self._w is None:
            self._w = Wt.body(self.form)
        return self._w

    def put(self, stage, parts):
        pickle.dump(parts, open(f"{self.dir}/{stage}.pkl", "wb"))

    def get(self, stage):
        p = f"{self.dir}/{stage}.pkl"
        return pickle.load(open(p, "rb")) if os.path.exists(p) else []

    def images(self, name, d, quality=(91, 85, 86)):
        out = {}
        for k, q in zip(("color", "normal", "orm"), quality):
            out[k] = f"{self.dir}/{name}_{k}.jpg"
            A.save(out[k], d[k], q)
        return out

    ambient = staticmethod(lambda *a, **k: ambient(*a, **k))

    def drape(self):
        lk = self.look
        legs = G.legs(self.form, **lk["legs"]["drape"])
        top = G.top(self.form, under=legs, **lk["top"]["drape"])
        off = slipped(self.form, top["shirt"])
        if off:
            raise RuntimeError(f"{self.id}: the {' and '.join(off)} no longer goes round the wrist; change the sleeve's length, girth or seed in looks.py")
        return legs, top

    def kind(self, name):
        return "loose" if name == "top" and not self.look["top"]["drape"].get("tucked", True) else name

    def cloth(self, kind):
        """Garment, fabric and the solids it hangs over, as the fold simulation needs them."""
        legs, top = self.drape()
        if kind == "legs":
            return legs, self.look["legs"]["drape"].get("fabric", "denim"), ()
        return top["shirt"], self.look["top"]["drape"].get("fabric", "shirting"), (G.waistband(self.form, legs, self.form.J["thigh_l"][1] + .108 * self.form.k),)

    def fold(self, kind, key):
        g, fabric, solids = self.cloth(kind)
        return Fo.posed(self.form, self.Wb, kind, key, g, fabric, solids)


def ambient(sheets, meshes, reach=.05, rays=32):
    from scipy.ndimage import map_coordinates
    out = []
    for s in sheets:
        R, Q = s.pos.shape[:2]
        sr, sc = (2 if R > 24 else 1), (2 if Q > 24 else 1)
        a = S.occlusion(s.pos[::sr, ::sc].reshape(-1, 3), s.nrm[::sr, ::sc].reshape(-1, 3), meshes, reach, rays)
        # never black: cloth moves, and a shadow painted under a collar must not show as a burn when the collar shifts
        a = (a + .40 * (1 - a) ** 2).reshape(len(range(0, R, sr)), -1)
        g = np.meshgrid(np.arange(R) / sr, np.arange(Q) / sc, indexing="ij")
        out.append(map_coordinates(a, g, order=1, mode="nearest"))
    return out


def scene_meshes(P, sheets):
    """Everything that shades the clothes: the clothes themselves, coarse, and the body."""
    lo = S.low(sheets, 1.0)
    return [(lo["v"], lo["t"]), (P.form.v, fit.TRIS)]


def skin_stage(P):
    f, lk = P.form, P.look["skin"]
    sk = Fl.build(f)
    pt = K.paint(f, sk, f"/tmp/dl/people/mh/sys/skins/{lk['photo']}", **lk.get("paint", {}))
    nm, low = K.tangent_normals(sk, pt["n"], pt["height"], Fl.RES, pt["mask"])
    ao = S.occlusion(sk["hi"], sk["hi_n"], [(sk["hi"], sk["hi_t"])], .035, 24)
    R, m = A.raster(sk["hi_uv"], ao[sk["hi_t"]][..., None], Fl.RES)
    ao = A.grow(R, m, 12)[..., 0] * pt["ao"]
    im = P.images("skin", dict(color=pt["color"], normal=nm, orm=np.stack([ao, pt["rough"], pt["crease"]], -1)), (92, 87, 85))
    W = Fl.from_body(sk, P.Wb)[low["src"]]
    P.put("skin_cut", [dict(name="skin", material="skin", v=low["P"], n=low["N"], uv=low["UV"], t=low["T"], W=W, morph={k: (p[low["src"]], n[low["src"]]) for k, (p, n) in sk["morph"].items()}, crease=np.stack([faces.opening(k, low["P"], f) for k in sk["morph"]], 1), images=im, extras=dict(detail=["skin", 30, 30, .20]))])
    pickle.dump(sk, open(f"{P.dir}/flesh.pkl", "wb"))


PART = {"legs": "leg", "body": "trunk"}


def sheet_weights(P, sheets, low, groups):
    """Weights of a garment's low mesh, group by group: [(selector, part)]."""
    f = P.form
    W = np.zeros((len(low["v"]), len(Wt.JOINTS)))
    names = np.array([s.piece for s in sheets])[low["sheet"]]
    for test, part, sided in groups:
        m = np.array([test(n) for n in names])
        if m.any():
            sd = np.array([n[-1] if sided and n[-2:] in ("_l", "_r") else "" for n in names[m]])
            W[m] = Wt.garment(f, P.Wb, low["v"][m], part, sd, rounds=0)
    return Wt.relax(low["v"], low["t"], W, 8)


def clothes_stage(P):
    f, lk = P.form, P.look
    legs, top = P.drape()
    # the loops of a belt nobody sees would come through a loose top that slides over them
    trim = dict(loops=lk["top"]["drape"].get("tucked", True)) | lk["legs"].get("sew", {})
    sew = dict(legs=lambda d: Cl.jeans(f, d["legs"], **trim), top=lambda d: getattr(Cl, lk["top"].get("make", "shirt"))(f, d, **lk["top"].get("sew", {})))
    worn = dict(legs={"legs": legs}, top=top)
    js, jg, ji = sew["legs"](worn["legs"])
    ss, sg, si = sew["top"](top)
    if "vest" in lk:
        import vest
        vest.turn_out(next(s for s in ss if s.piece == "collar"), f, top["shirt"], si["fold"])
    around = scene_meshes(P, js + ss)
    Fo.ahead(f, P.id, {P.kind(k): P.cloth(k)[:2] for k in ("legs", "top")})
    for name, sheets, groups, info, look, rules in (
            ("legs", js, jg, ji, lk["legs"], [(lambda n: True, "leg", True)]),
            ("top", ss, sg, si, lk["top"], [(lambda n: n.startswith(("front", "back")), "loose" if P.kind("top") == "loose" else "trunk", True), (lambda n: n.startswith("sleeve"), "sleeve", True), (lambda n: n.startswith("collar"), "collar", False)])):
        t0 = time.time()
        width = Cl.pack(groups)
        low = S.low(sheets, width)
        ao = ambient(sheets, around)
        c = C.Canvas(sheets, width, ao)
        c.cuffs = Cl.cuff_mask(c, info)
        look["paint"](c, info)
        Cl.paint_buttons(c, look.get("button", (.40, .36, .30)))
        d = C.finish(c, low)
        im = P.images(name, d)
        W = sheet_weights(P, sheets, low, rules)
        m = d["mesh"]
        fold = Fm.targets(f, P.Wb, P.kind(name), worn[name], P.cloth(name), lambda g, k=name: sew[k](g)[0], low["grid"][m["src"]], m["N"], W[m["src"]], m["T"])
        part = dict(name=name, material=look["material"], v=m["P"], n=m["N"], uv=m["UV"], t=m["T"], W=W[m["src"]], images=im, extras=look.get("extras", {}) | detail(look, width),
                    fold=fold, drive=Fm.drive(f, P.kind(name)))
        piece = np.array([s.piece for s in sheets])[low["sheet"]][m["src"]]
        if (piece == "collar").any():
            part = layers.ride(part, piece == "collar", part, np.char.startswith(piece, "front") | np.char.startswith(piece, "back"))
        parts = [part]
        if name == "top" and "vest" in lk:
            worn_over, free, keep = vest.build(P, top["shirt"], part, around, **lk["vest"])
            part["fold"] = {k: (dp * free[:, None].astype(np.float32), dn * free[:, None].astype(np.float32)) for k, (dp, dn) in fold.items()}
            part = layers.pinned(layers.only(part, keep), worn_over)
            parts = [part, worn_over]
        P.put(name, parts)
        P.put(f"{name}_cut", parts)
        print(f"{name}: {len(low['t'])} triangles, atlas {width:.2f} m, {width / c.size * 1e3:.2f} mm a pixel, {time.time() - t0:.0f} s", flush=True)


def layer_stage(P):
    """What lies beneath gives way: skin at the neck, a T-shirt under the shirt, trousers under a shirt worn loose."""
    shirt, *over = P.get("top_cut")
    shirt = layers.cuffed(shirt, P.get("skin_cut")[0], [P.form.J[f"hand_{s}"] for s in "lr"])
    shirt = layers.roomy(P.form, shirt, P.get("skin_cut")[0])
    P.put("top", [shirt, *over])
    tee = [layers.ride(p, np.ones(len(p["v"]), bool), shirt, np.ones(len(shirt["v"]), bool), .012, .050) for p in P.get("under_cut")]
    P.put("skin", [layers.shrunk(p, shirt, P.form.J["thorax"][1]) for p in P.get("skin_cut")])
    P.put("under", [layers.under_hem(p, shirt, A.unit(p["v"] * [4, 0, 0] + [0, .3, 1]), .010, .012, .012) for p in tee])
    if P.look["top"]["drape"].get("tucked", True):
        return
    P.put("legs", [layers.giving_way(P.form, layers.under_hem(layers.beneath(p, shirt), shirt, layers.outward(p["v"], P.form.J["pelvis"])), shirt) for p in P.get("legs_cut")])


def detail(look, width):
    d = look.get("detail")
    return {"detail": [d[0], round(width / d[1], 3), round(width / d[1], 3), d[2]]} if d else {}


def boots_stage(P):
    f, lk = P.form, P.look
    legs, _ = P.drape()
    js, _, ji = Cl.jeans(f, legs, **lk["legs"].get("sew", {}))
    bl, frame = Cl.belt_sheets(f, {s.name: s for s in js}) if lk.get("belt", True) else ([], None)
    sheets, groups = [], []
    for s in "lr":
        a, g = Le.boot_sheets(f, s)
        sheets += a
        groups += g
    groups += [[b] for b in bl]
    sheets = [s for g in groups for s in g]
    width = Cl.pack(groups, .006)
    ao = ambient(sheets, scene_meshes(P, sheets), .03, 24)
    c = C.Canvas(sheets, width, ao)
    Le.paint(c, **lk.get("leather", {}))
    out, imgs = [], None
    J, k = f.J, f.k
    for name, material, kinds in (("boots", "boot", ("upper", "lace", "belt")), ("soles", "sole", ("wall", "tread"))):
        low = S.low([s for s in sheets if s.kind in kinds], width)
        if imgs is None:
            full = S.low(sheets, width)
            d = C.finish(c, full)
            d["orm"][..., 2] = c.metal
            imgs = P.images("leather", d)
        W = np.zeros((len(low["v"]), len(Wt.JOINTS)))
        v = low["v"]
        belt_v = v[:, 1] > .6 * k
        for s, sg in (("l", 1), ("r", -1)):
            m = (v[:, 0] * sg > 0) & ~belt_v
            toe = T.smooth(v[:, 2] - J[f"toes_{s}"][2], -.022, .028)
            shaft = T.smooth(v[:, 1], J[f"foot_{s}"][1] - .005, J[f"foot_{s}"][1] + .055) * .85
            for n, w in (("toes", toe), ("shank", shaft * (1 - toe)), ("foot", (1 - shaft) * (1 - toe))):
                W[m, Wt.IX[f"{n}_{s}"]] = w[m]
        W[belt_v, Wt.IX["pelvis"]] = 1
        uv = low["uv"]
        out.append(dict(name=name, material=material, v=v, n=low["n"], uv=uv, t=low["t"], W=W, images=imgs))
        print(f"{name}: {len(low['t'])} triangles", flush=True)
    if frame:
        b = Cl.buckle(frame)
        W = np.zeros((len(b["v"]), len(Wt.JOINTS)))
        W[:, Wt.IX["pelvis"]] = 1
        out.append(dict(name="buckle", material="metal", W=W, factor=(.62, .56, .46, 1), rough=.34, metal=1.0, **b))
    P.put("boots", out)


def hair_stage(P):
    import hair
    P.put("hair", hair.build(P))


def under_stage(P):
    import under
    P.put("under_cut", [under.build(P, **P.look["under"])] if "under" in P.look else [])


def eyes_stage(P):
    import eyes as E, eyepaint
    f, lk = P.form, P.look["eyes"]
    A.save(f"{P.dir}/eye_color.jpg", eyepaint.paint(**lk), 93)
    out = []
    parts = {"eyes": [], "corneas": [], "wet": []}
    for s in "lr":
        c, r = f.F["balls"][s]
        w = np.zeros(len(Wt.JOINTS))
        w[Wt.IX[f"eye_{s}"]] = 1
        parts["eyes"].append((*E.ball(c, r), w))
        parts["corneas"].append((*E.cornea(c, r), w))
        ring = E.lid_rings()[s]
        lower = ring[len(ring) // 2 - 1:]
        h = np.zeros(len(Wt.JOINTS))
        h[Wt.IX["head"]] = 1
        parts["wet"].append((*E.wet_line(f.v[np.r_[lower, ring[:1]]], c, r), h))
    for name, q in parts.items():
        V, T_, U, W, off = [], [], [], [], 0
        for v, t, uv, w in q:
            V.append(v), T_.append(t + off), U.append(uv), W.append(np.tile(w, (len(v), 1)))
            off += len(v)
        v, t = np.vstack(V), np.vstack(T_)
        n = Fl.normals(v, t)
        c = np.array([f.F["balls"]["l" if x > 0 else "r"][0] for x in v[:, 0]])
        flip = ((v - c) * n).sum(1) < 0
        bad = flip[t[:, 0]]
        t[bad] = t[bad][:, ::-1]
        n = Fl.normals(v, t)
        d = dict(name=name, v=v, n=n, uv=np.vstack(U), t=t, W=np.vstack(W))
        if name == "eyes":
            d |= dict(material="eye", images=dict(color=f"{P.dir}/eye_color.jpg"), rough=.25, extras=dict(coat=1))
        else:
            d |= dict(material="cornea" if name == "corneas" else "eye_wet", factor=(1, 1, 1, .06), rough=.03, alpha="BLEND", extras=dict(clear=True))
        out.append(d)
    P.put("eyes", out + [teeth(P)])


def teeth(P):
    """Teeth and gums, moved by the same shapes as the lips and jaw."""
    import body as B, mhclo
    f, src = P.form, "/tmp/dl/people/mh/sys/teeth/teeth_base/teeth_base.mhclo"
    fit_to = lambda move: mhclo.load(src, f.F["v"] + move)
    v, vt, q, qt = fit_to(0)
    q, qt = np.array(q), np.array(qt)
    # what lies behind the canines is never seen
    show = v[q][..., 2].mean(1) > v[:, 2].max() - .030 * f.k
    q, qt = q[show], qt[show]
    t = Fl.tri(q)
    n = Fl.normals(v, t)
    corner = np.unique(np.c_[q.reshape(-1), qt.reshape(-1)], axis=0, return_inverse=True)
    at, uv, t = corner[0][:, 0], vt[corner[0][:, 1]] * [1, -1] + [0, 1], Fl.tri(corner[1].reshape(q.shape))
    im = A.load(os.path.dirname(src) + "/teeth.png", lin=True)[..., :3]
    im = im[: im.shape[0] // 4 * 4, : im.shape[1] // 4 * 4]
    im = im.reshape(im.shape[0] // 4, 4, im.shape[1] // 4, 4, 3).mean((1, 3))
    R, m = A.raster(uv[t], v[at][t][..., 2:], im.shape[0])
    deep = A.grow(R, m, 4)[..., 0] - v[:, 2].max()
    im = im * np.array([1.0, .90, .74]) * (.10 + .90 * T.smooth(deep, -.026, -.004))[..., None]
    A.save(f"{P.dir}/teeth_color.jpg", A.srgb(im), 90)
    morph = {}
    for name in faces.UNITS:
        to = fit_to(B.offsets(faces.units(name, f), len(f.F["v"])) * f.k)[0]
        morph[name] = (to - v)[at], (Fl.normals(to, Fl.tri(q)) - n)[at]
    W = np.zeros((len(at), len(Wt.JOINTS)))
    W[:, Wt.IX["head"]] = 1
    return dict(name="teeth", material="teeth", v=v[at], n=n[at], uv=uv, t=t, W=W, images=dict(color=f"{P.dir}/teeth_color.jpg"), rough=.22, extras=dict(coat=1), morph=morph)


def glb_stage(P, path=None):
    g = glb.Glb()
    tri = 0
    mats = {}
    for stage in ("skin", "eyes", "hair", "under", "top", "legs", "boots"):
        for d in P.get(stage):
            key = (d["material"], tuple(sorted(d.get("images", {}).items())))
            if key not in mats:
                im = d.get("images", {})
                mats[key] = g.material(d["material"], im.get("color"), im.get("normal"), im.get("orm"), d.get("factor", (1, 1, 1, 1)), d.get("rough", 1.0),
                                       d.get("metal", 1.0 if d["material"] == "boot" else 0.0), d.get("double", d["material"].startswith("cloth")), d.get("alpha"), d.get("extras") or None, d.get("cutoff", .5))
            i, w = Wt.top4(d["W"])
            g.mesh(d["name"], mats[key], d["v"], d["n"], d["uv"], d["t"], i, w, morph=d.get("morph"), crease=d.get("crease"), fold=d.get("fold"), drive=d.get("drive"))
            tri += len(d["t"])
    path = path or f"{ROOT}/web/public/assets/people/{P.id}.glb"
    os.makedirs(os.path.dirname(path), exist_ok=True)
    g.save(path, Wt.JOINTS, Wt.rest_points(P.form), Wt.parents())
    subprocess.run(["node", f"{HERE}/pack.mjs", path], check=True)
    print(f"{path}: {tri} triangles, {os.path.getsize(path) / 1e6:.1f} MB", flush=True)


STAGES = dict(skin=skin_stage, under=under_stage, clothes=clothes_stage, layers=layer_stage, boots=boots_stage, eyes=eyes_stage, hair=hair_stage, glb=glb_stage)

if __name__ == "__main__":
    P = Person(sys.argv[1])
    for s in sys.argv[2:] or STAGES:
        t = time.time()
        STAGES[s](P)
        print(f"{P.id} {s} {time.time() - t:.0f} s", flush=True)
