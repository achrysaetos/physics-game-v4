"""The poses that matter in this game, for judging clothes and skin: python poses.py writes assets/people/poses.json.

Each entry is {pose: {person: {bones: 22 x 7 as in people[i].bones, fingers: 10, face: 6}}}, standing on the floor at the origin, facing +Z.
"""
import glob, json, os
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = os.path.join(HERE, "../../../spec/people")
SEG = ("pelvis abdomen thorax chest neck head clav_l uarm_l farm_l hand_l clav_r uarm_r farm_r hand_r "
       "thigh_l shank_l foot_l toes_l thigh_r shank_r foot_r toes_r").split()
PARENT = dict(abdomen="pelvis", thorax="abdomen", chest="thorax", neck="chest", head="neck")
for _s in "lr":
    PARENT |= {f"clav_{_s}": "chest", f"uarm_{_s}": f"clav_{_s}", f"farm_{_s}": f"uarm_{_s}", f"hand_{_s}": f"farm_{_s}",
               f"thigh_{_s}": "pelvis", f"shank_{_s}": f"thigh_{_s}", f"foot_{_s}": f"shank_{_s}", f"toes_{_s}": f"foot_{_s}"}


def unit(a):
    a = np.asarray(a, float)
    return a / np.linalg.norm(a)


def rot(axis, deg):
    a, t = unit(axis), np.radians(deg)
    K = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(t) * K + (1 - np.cos(t)) * K @ K


X = lambda d: rot([1, 0, 0], d)
Y = lambda d: rot([0, 1, 0], d)
Z = lambda d: rot([0, 0, 1], d)


def frame(d, n):
    """Orthonormal basis whose first axis is d and whose second is n made square to it."""
    d = unit(d)
    n = unit(n - d * (n @ d))
    return np.stack([d, n, np.cross(d, n)], 1)


class Body:
    def __init__(self, spec):
        self.s = spec
        self.J = {k: np.array(v) for k, v in spec["joints"].items()}
        self.k = spec["height"] / 1.80
        self.R = {n: np.eye(3) for n in SEG}
        self.root = self.J["pelvis"].copy()
        self.curl = dict(l=[.25, .35, .4, .42, .45], r=[.25, .35, .4, .42, .45])
        self.face = [.12, 0, 0, 0, 0, 0]

    def local(self, **L):
        """World rotations of the named segments and everything below them, given relative to the parent."""
        for n in SEG:
            p = PARENT.get(n)
            self.R[n] = (self.R[p] if p else np.eye(3)) @ L.get(n, np.eye(3))
        return self

    def at(self, n):
        p = PARENT.get(n)
        return self.root if p is None else self.at(p) + self.R[p] @ (self.J[n] - self.J[p])

    def two(self, a, b, c, target, pole, hinge):
        """Two-bone reach: segments a and b, so that joint c lands on target, bending toward pole. hinge: rest bend axis of b."""
        o, l1, l2 = self.at(a), self.J[b] - self.J[a], self.J[c] - self.J[b]
        d = np.asarray(target, float) - o
        n1, n2 = np.linalg.norm(l1), np.linalg.norm(l2)
        D = np.clip(np.linalg.norm(d), abs(n1 - n2) + .02, (n1 + n2) * .999)
        d = unit(d)
        x = (n1**2 - n2**2 + D**2) / (2 * D)
        q = unit(pole - d * (np.asarray(pole, float) @ d))
        mid = d * x + q * np.sqrt(max(n1**2 - x**2, 0))
        u, f = unit(mid), unit(d * D - mid)
        ax = unit(np.cross(u, f)) if np.linalg.norm(np.cross(u, f)) > 1e-3 else unit(np.cross(u, -q))
        self.R[a] = frame(u, ax) @ frame(l1, hinge).T
        self.R[b] = frame(f, ax) @ frame(l2, hinge).T

    def arm(self, s, wrist, pole, palm=None, fingers=None, clav=None, curl=None):
        """palm: way the palm looks; fingers: way the straight fingers point. The forearm rolls as far as it can, the wrist does the rest."""
        J = self.J
        c, a, b, h = (f"{n}_{s}" for n in ("clav", "uarm", "farm", "hand"))
        self.R[c] = self.R["chest"] @ (clav if clav is not None else np.eye(3))
        self.two(a, b, h, wrist, pole, np.array(self.s["flex_axes"][b]))
        self.R[h] = self.R[b]
        if palm is not None:
            rest = frame(np.array(self.s["tips"][h]) - J[h], np.array(self.s[f"palm_{s}"]))
            want = frame(fingers, np.asarray(palm, float)) @ rest.T
            axis = unit(J[h] - J[b])
            rel = self.R[b].T @ want
            w = np.array([rel[2, 1] - rel[1, 2], rel[0, 2] - rel[2, 0], rel[1, 0] - rel[0, 1]])
            roll = 2 * np.degrees(np.arctan2(w @ axis / 2 / np.sqrt(max(1 + np.trace(rel), 1e-6)), np.sqrt(max(1 + np.trace(rel), 0)) / 2))
            self.R[b] = self.R[b] @ rot(axis, np.clip((roll + 180) % 360 - 180, -85, 85))
            self.R[h] = want
        if curl is not None:
            self.curl[s] = list(curl)

    def leg(self, s, ankle, pole, foot=None, toes=0):
        self.two(f"thigh_{s}", f"shank_{s}", f"foot_{s}", ankle, pole, np.array([1.0, 0, 0]))
        self.R[f"foot_{s}"] = np.eye(3) if foot is None else foot
        self.R[f"toes_{s}"] = self.R[f"foot_{s}"] @ X(-toes)

    def limp(self, s, thigh, shank, foot=np.eye(3)):
        self.R[f"thigh_{s}"] = self.R["pelvis"] @ thigh
        self.R[f"shank_{s}"] = self.R[f"thigh_{s}"] @ shank
        self.R[f"foot_{s}"] = self.R[f"toes_{s}"] = self.R[f"shank_{s}"] @ foot

    def low(self):
        return min((np.array(self.s["hulls"][n]) - self.J[n]).dot(self.R[n].T)[:, 1].min() + self.at(n)[1] for n in SEG)

    def done(self):
        self.root = self.root - np.array([0, self.low(), 0])
        out = []
        for n in SEG:
            out.append([round(float(x), 5) for x in (*self.at(n), *quat(self.R[n]))])
        return dict(bones=[x for r in out for x in r], fingers=[*self.curl["l"], *self.curl["r"]], face=self.face)


def quat(R):
    w = np.sqrt(max(1 + np.trace(R), 0)) / 2
    if w > .1:
        return np.array([R[2, 1] - R[1, 2], R[0, 2] - R[2, 0], R[1, 0] - R[0, 1], 4 * w * w]) / (4 * w)
    i = int(np.argmax(np.diag(R)))
    j, k = (i + 1) % 3, (i + 2) % 3
    s = np.sqrt(max(1 + R[i, i] - R[j, j] - R[k, k], 1e-12)) * 2
    q = np.empty(4)
    q[i], q[j], q[k], q[3] = s / 4, (R[j, i] + R[i, j]) / s, (R[k, i] + R[i, k]) / s, (R[k, j] - R[j, k]) / s
    return q if q[3] >= 0 else -q


def hang(b, s, out=.075, fwd=.05, drop=.525, **kw):
    """Arm hanging at the side with a little bend."""
    sg = 1 if s == "l" else -1
    b.R[f"clav_{s}"] = b.R["chest"]
    o = b.at(f"uarm_{s}")
    b.arm(s, o + np.array([sg * out, -drop, fwd]) * b.k, [sg * .35, 0, -1], palm=[-sg, 0, -.25], fingers=[0, -1, .12], **kw)


def feet(b, wide=.105, step=0, turn=8, bend=0):
    for s, sg in (("l", 1), ("r", -1)):
        z = b.J[f"foot_{s}"][2] + (step if s == "l" else -step)
        b.leg(s, [sg * wide * b.k, b.J[f"foot_{s}"][1], z], [sg * .12, 0, 1], foot=Y(sg * turn))


def stand(b):
    b.root = b.J["pelvis"] - [0, .006, 0]
    b.local(abdomen=X(2), thorax=X(2), chest=X(1), neck=X(3))
    feet(b)
    hang(b, "l"), hang(b, "r", fwd=.07)


def aim(b):
    b.root = b.J["pelvis"] - [0, .035 * b.k, 0]
    b.local(pelvis=X(6), abdomen=X(4), thorax=X(3), chest=X(2), neck=X(4), head=X(-10))
    feet(b, .15, .10, 10)
    y, z, k = b.at("uarm_l")[1] - .03 * b.k, b.at("uarm_l")[2] + .47 * b.k, b.k
    b.arm("r", [-.012 * k, y, z], [-.5, -1, 0], palm=[1, .0, .10], fingers=[0, -.12, 1], clav=Y(12), curl=[.25, .35, .78, .80, .82])
    b.arm("l", [.045 * k, y - .02 * k, z - .03 * k], [.5, -1, 0], palm=[-1, .05, .15], fingers=[-.25, -.30, 1], clav=Y(-14), curl=[.15, .62, .66, .70, .72])
    b.face = [.05, 0, .15, 0, 0, 0]


def armup(b):
    b.root = b.J["pelvis"].copy()
    b.local(chest=Z(-4))
    feet(b)
    hang(b, "r")
    b.R["clav_l"] = b.R["chest"] @ Z(22)
    o = b.at("uarm_l")
    b.arm("l", o + np.array([.10, .50, .10]) * b.k, [1, 0, -.4], palm=[0, 0, 1], fingers=[0, 1, .1], clav=Z(22), curl=[.1] * 5)
    b.face = [0, .15, .3, 0, 0, 0]


def clutch(b):
    b.root = b.J["pelvis"] - [0, .03, 0]
    b.local(pelvis=X(4), abdomen=X(8) @ Z(-4), thorax=X(8) @ Z(-4), chest=X(6) @ Y(-8), neck=X(6) @ Y(12), head=X(8) @ Y(14))
    feet(b, .13, -.05)
    hang(b, "l", out=.06, fwd=.10)
    p = b.at("uarm_l") + b.R["chest"] @ np.array([-.075, -.085, .165]) * b.k
    b.arm("r", p, [-1, -.8, .3], palm=[.35, -.05, -1], fingers=[1, .62, -.1], clav=Y(16), curl=[.25, .28, .3, .3, .32])
    b.face = [.35, .12, .8, .1, .25, .3]


def slump(b):
    b.local(pelvis=X(-24), abdomen=X(16), thorax=X(16) @ Z(-5), chest=X(12) @ Z(-5), neck=X(16) @ Z(-8), head=X(18) @ Z(-10) @ Y(12))
    b.root = np.array([0, .13 * b.k, 0])
    b.limp("l", Y(16) @ X(-64), X(18), X(18))
    b.limp("r", Y(-24) @ X(-88), X(72), X(8))
    for s, sg in (("l", 1), ("r", -1)):
        b.R[f"clav_{s}"] = b.R["chest"] @ Z(-sg * 5)
        o = b.at(f"uarm_{s}")
        b.arm(s, [o[0] + sg * .10 * b.k, .05 if s == "l" else .20 * b.k, o[2] + (.20 if s == "l" else .30) * b.k], [sg, .2, -1],
              palm=[-sg * .5, 1, .2] if s == "l" else [.2, -1, .3], fingers=[sg * .25, -.05, 1], clav=Z(-sg * 5), curl=[.3, .4, .5, .55, .6])
    b.face = [.8, .25, .1, 0, 0, .7]


def prone(b):
    b.local(pelvis=X(90), abdomen=X(-3), thorax=X(-4) @ Z(3), chest=X(-3), neck=Y(26) @ X(-6), head=Y(42) @ X(-4))
    b.root = np.array([0, .14 * b.k, 0])
    b.limp("l", Z(7) @ X(2), X(6), X(48))
    b.limp("r", Z(-20) @ X(-22), X(44), X(40))
    b.R["clav_l"], b.R["clav_r"] = b.R["chest"] @ Y(-16), b.R["chest"] @ Z(-16)
    o = b.at("uarm_l")
    b.arm("l", [-.03 * b.k, .045, o[2] - .16 * b.k], [1, -.15, -.2], palm=[0, 1, 0], fingers=[-1, 0, -.1], clav=Y(-16), curl=[.4, .5, .55, .6, .6])
    o = b.at("uarm_r")
    b.arm("r", [o[0] - .20 * b.k, .055, o[2] + .20 * b.k], [-1, 0, -.6], palm=[0, -1, 0], fingers=[.25, 0, 1], clav=Z(-16), curl=[.2, .3, .35, .4, .45])
    b.face = [.75, .2, 0, 0, 0, .8]


def fold(b):
    b.root = b.J["pelvis"] - np.array([0, .10, .10]) * b.k
    b.local(pelvis=X(38), abdomen=X(24), thorax=X(20), chest=X(14), neck=X(8), head=X(4))
    feet(b, .14, .06, 12)
    p = b.at("abdomen") + b.R["abdomen"] @ np.array([0, .05, .13]) * b.k
    b.arm("l", p + b.R["abdomen"] @ np.array([.07, .02, .02]) * b.k, [1, .2, -.6], palm=-(b.R["abdomen"] @ [0, 0, 1.0]), fingers=[-1, -.1, 0], clav=Y(-16), curl=[.3, .3, .35, .4, .4])
    b.arm("r", p + b.R["abdomen"] @ np.array([-.09, -.04, .035]) * b.k, [-1, .2, -.6], palm=-(b.R["abdomen"] @ [0, 0, 1.0]), fingers=[1, -.1, 0], clav=Y(16), curl=[.3, .3, .35, .4, .4])
    b.face = [.6, .3, 1, 0, .3, .4]


def crawl(b):
    b.local(pelvis=X(82), abdomen=X(4), thorax=X(2), chest=X(2), neck=X(-22), head=X(-24))
    b.root = np.array([0, .50 * b.k, 0])
    b.limp("l", X(-96), X(98), X(40))
    b.limp("r", X(-66), X(82), X(36))
    for s, sg in (("l", 1), ("r", -1)):
        o = b.at(f"uarm_{s}")
        b.arm(s, [o[0] + sg * .03, .075, o[2] + (-.05 if s == "l" else .20) * b.k], [sg * .4, 0, -1], palm=[0, -1, .1], fingers=[sg * .1, -.1, 1], curl=[.1, .12, .12, .14, .15])
    b.face = [.15, .3, .7, 0, 0, .3]


def supine(b):
    b.local(pelvis=X(-90), abdomen=X(2), chest=X(-3), neck=X(4) @ Y(-14), head=Y(-28))
    b.root = np.array([0, .14 * b.k, 0])
    b.limp("l", Z(10) @ Y(18) @ X(-3), X(10), X(32))
    b.limp("r", Z(-14) @ Y(-34) @ X(-38), X(64), X(30))
    for s, sg in (("l", 1), ("r", -1)):
        o = b.at(f"uarm_{s}")
        b.arm(s, [o[0] + sg * (.34 if s == "l" else .16) * b.k, .05, o[2] + (.10 if s == "l" else -.44) * b.k], [sg, .0, -.8 if s == "l" else 0.3], palm=[0, 1, 0], fingers=[sg, 0, .4 if s == "l" else -1.4],
              curl=[.35, .45, .5, .55, .6])
    b.face = [.7, .3, 0, 0, 0, .9]


POSES = dict(stand=stand, aim=aim, armup=armup, clutch=clutch, slump=slump, prone=prone, fold=fold, crawl=crawl, supine=supine)

if __name__ == "__main__":
    out = {}
    for path in sorted(glob.glob(f"{SPEC}/*.json")):
        spec = json.load(open(path))
        for name, f in POSES.items():
            b = Body(spec)
            f(b)
            out.setdefault(name, {})[spec["id"]] = b.done()
    json.dump(out, open(os.path.join(HERE, "../poses.json"), "w"), separators=(",", ":"))
    print(len(out), "poses", os.path.getsize(os.path.join(HERE, "../poses.json")) // 1024, "KB")
