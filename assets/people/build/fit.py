"""Fitted rest-pose body and its 22-segment skeleton. Shared by the spec writer and the art build."""
import functools
import numpy as np
import body as B
from persons import PEOPLE, SOLE, DENSITY

SEGMENTS = ("pelvis abdomen thorax chest neck head clav_l uarm_l farm_l hand_l clav_r uarm_r farm_r hand_r "
            "thigh_l shank_l foot_l toes_l thigh_r shank_r foot_r toes_r").split()
PARENT = dict(abdomen="pelvis", thorax="abdomen", chest="thorax", neck="chest", head="neck")
for s in "lr":
    PARENT |= {f"clav_{s}": "chest", f"uarm_{s}": f"clav_{s}", f"farm_{s}": f"uarm_{s}", f"hand_{s}": f"farm_{s}",
               f"thigh_{s}": "pelvis", f"shank_{s}": f"thigh_{s}", f"foot_{s}": f"shank_{s}", f"toes_{s}": f"foot_{s}"}
FINGERS = ["thumb", "index", "middle", "ring", "little"]
SIDE = {"l": ("L", 1.0), "r": ("R", -1.0)}

FACES, FACES_UV = B.body_faces()
TRIS = B.tris(FACES)
MIRROR = np.array([-1.0, 1.0, 1.0])


def _symmetrise(v):
    """The two halves of hm08 are exact mirrors in topology; average them so left and right weigh the same."""
    if "mirror" not in B._cache:
        m = np.arange(len(v))
        for line in open(f"{B.MH}/mesh_metadata/hm08.mirror"):
            p = line.split()
            if len(p) >= 2 and p[0].lstrip("-").isdigit():
                m[int(p[0])] = int(p[1])
        B._cache["mirror"] = m
    m = B._cache["mirror"]
    return 0.5 * (v + v[m] * MIRROR)


LENGTHS = dict(uarm=("arms/measure-upperarm-length", "upperarm01.L", "lowerarm01.L"),
               farm=("arms/measure-lowerarm-length", "lowerarm01.L", "wrist.L"),
               thigh=("legs/measure-upperleg-height", "upperleg01.L", "lowerleg01.L"),
               shank=("legs/measure-lowerleg-height", "lowerleg01.L", "foot.L"))


def _raw(p, x):
    q = dict(p, height=x[0], weight=x[1])
    q["details"] = dict(p["details"])
    for (rel, _, _), a in zip(LENGTHS.values(), x[2:]):
        q["details"][f"{rel}-{'incr' if a > 0 else 'decr'}"] = abs(a)
    return _symmetrise(B.shape(q))


def _measure(v):
    b = v[:B.N_BODY]
    return np.ptp(b[:, 1]), B.volume(b, TRIS) * DENSITY


def _solve(p):
    """Six sliders, six measurements (stature, mass, four limb lengths): Newton with a numeric Jacobian."""
    goal = np.array([p["height"], p["mass"] / 50] + [p["limbs"][n] * p["height"] for n in LENGTHS])

    def measure(x):
        v = _raw(p, x)
        r = B.rig(v)
        h, m = _measure(v)
        return np.array([h, m / 50] + [np.linalg.norm(r[a][1] - r[b][1]) for _, a, b in LENGTHS.values()])

    lo, hi = np.array([0, 0] + [-1.5] * 4), np.array([1, 1] + [1.5] * 4)
    x = np.array([0.55, 0.55, 0.05, 0.05, 0.05, 0.05])
    for _ in range(30):
        m = measure(x)
        err = goal - m
        if abs(err).max() < 5e-4:
            return x
        J = np.empty((6, 6))
        for k in range(6):
            h = 0.02 if x[k] < 0.9 else -0.02
            y = x.copy()
            y[k] += h
            J[:, k] = (measure(y) - m) / h
        x = np.clip(x + np.clip(np.linalg.solve(J, err), -0.4, 0.4), lo, hi)
    raise ValueError(f"no fit: wanted {goal.round(3)}, closest {m.round(3)} at {x.round(3)}")


ANKLE_BACK = -0.033  # ankles behind the hips, which puts the centre of mass ahead of the ankle as in quiet standing


def _rest_pose(v, stance):
    """Ankles `stance` either side of the midline, feet parallel, elbows 18 degrees off straight."""
    v_scale = stance / 0.100
    r = B.rig(v)
    R = {}
    for s, (S, sx) in SIDE.items():
        hip, knee, ankle = r[f"upperleg01.{S}"][1], r[f"lowerleg01.{S}"][1], r[f"foot.{S}"][1]
        want = np.array([sx * stance - hip[0], -(hip[1] - ankle[1]), ANKLE_BACK * v_scale])
        R[f"upperleg01.{S}"] = B.between(ankle - hip, want)
        toe = r[f"toe2-1.{S}"][1]
        d = R[f"upperleg01.{S}"] @ (toe - ankle)
        R[f"foot.{S}"] = B.rot([0, 1, 0], -np.arctan2(d[0], d[2]) + 0.02 * sx) @ np.linalg.inv(R[f"upperleg01.{S}"])
        a, b, c = r[f"upperarm01.{S}"][1], r[f"lowerarm01.{S}"][1], r[f"wrist.{S}"][1]
        up, fo = b - a, c - b
        up_want = np.array([sx * np.cos(np.radians(47)), -np.sin(np.radians(47)), -0.03])
        Ru = B.between(up, up_want)
        hinge = np.cross(Ru @ up, Ru @ fo)
        bend = np.arccos(np.clip(up @ fo / np.linalg.norm(up) / np.linalg.norm(fo), -1, 1))
        R[f"upperarm01.{S}"] = Ru
        R[f"lowerarm01.{S}"] = B.rot(hinge, np.radians(18) - bend)
    return B.pose(v, R)


def _skin_z(b, x, y, front, half=0.012):
    """Depth of the skin on the sagittal line through x at height y."""
    m = (abs(b[:, 0] - x) < 0.02) & (abs(b[:, 1] - y) < 0.025)
    q = b[m]
    return q[:, 2].max() if front else q[:, 2].min()


@functools.lru_cache(None)
def fit(pid):
    p = PEOPLE[pid]
    x = _solve(p)
    v = _rest_pose(_raw(p, x), p.get("stance", 0.100) * p["height"] / 1.80)
    v *= p["height"] / _measure(v)[0]
    # the face is given its own, uneven features after the body is measured
    v += B.offsets(p.get("face", {}), len(v))
    r = B.rig(v)
    hips = 0.5 * (r["upperleg01.L"][1] + r["upperleg01.R"][1])
    sole = v[:B.N_BODY][:, 1].min()
    v = v + np.array([0, SOLE - sole, -hips[2]])
    import eyes  # needs FACES from this module
    balls = {s: eyes.fit_ball(v, s, v[B.group(f"helper-{s}-eye")].mean(0)) for s in "lr"}
    v = eyes.seat_lids(v, balls)
    return dict(id=pid, person=p, v=v, balls=balls, sliders=x, measured=_measure(v), rig=B.rig(v))


# MakeHuman bends the fingers where they part from each other; the knuckles are this much nearer the wrist, m at 1.80 m
KNUCKLE = dict(index=.015, middle=.013, ring=.013, little=.012)


def knuckle(q, wrist, f, k):
    """The joints of finger `f` with the first of them in its knuckle."""
    q = np.array(q, float)
    if f in KNUCKLE:
        back = np.asarray(wrist) - q[0]
        q[0] += back / np.linalg.norm(back) * KNUCKLE[f] * k
    return q


def skeleton(F):
    """Anatomical joint centres. MakeHuman's limb joints are used where they sit right; the hip, spine,
    shoulder and skull base come from published proportions measured against this person's own skin."""
    v, r, H = F["v"], F["rig"], F["person"]["height"]
    b = v[:B.N_BODY]
    k = H / 1.80
    J, tips = {}, {}
    hip = r["upperleg01.L"][1]
    hx = (0.089 if F["person"]["sex"] == "m" else 0.087 * 1.80 / 1.65) * k
    hip_y = hip[1]
    J["pelvis"] = np.array([0, hip_y, 0.0])
    top = b[:, 1].max()
    y_c7 = SOLE + 0.832 * H
    span = y_c7 - hip_y
    ys = dict(abdomen=hip_y + 0.235 * span, thorax=hip_y + 0.500 * span, chest=hip_y + 0.755 * span, neck=y_c7)
    depth = dict(abdomen=0.072, thorax=0.060, chest=0.056, neck=0.052)
    for n, y in ys.items():
        J[n] = np.array([0, y, _skin_z(b, 0, y, False) + depth[n] * k])
    eye = 0.5 * (r["eye.L"][1] + r["eye.R"][1])
    J["head"] = np.array([0, top - 0.153 * k, eye[2] - 0.093 * k])
    tips["head"] = np.array([0, top, J["head"][2]])
    for s, (S, sx) in SIDE.items():
        J[f"thigh_{s}"] = np.array([sx * hx, hip_y, 0.0])
        J[f"shank_{s}"] = r[f"lowerleg01.{S}"][1]
        J[f"foot_{s}"] = r[f"foot.{S}"][1]
        toes = np.mean([r[f"toe{i}-1.{S}"][1] for i in (1, 2, 3, 4)], 0)
        J[f"toes_{s}"] = toes
        foot = b[(b[:, 0] * sx > 0) & (b[:, 1] < SOLE + 0.09)]
        tips[f"toes_{s}"] = np.array([toes[0], SOLE + 0.012, foot[:, 2].max()])
        J[f"clav_{s}"] = r[f"clavicle.{S}"][1]
        J[f"uarm_{s}"] = r[f"upperarm01.{S}"][1] + np.array([-0.005 * sx, 0.010, 0]) * k
        J[f"farm_{s}"] = r[f"lowerarm01.{S}"][1]
        J[f"hand_{s}"] = r[f"wrist.{S}"][1]
        tips[f"hand_{s}"] = r[f"finger3-3.{S}"][2]
    fingers = {s: {f: knuckle([r[f"finger{i+1}-{j}.{S}"][1] for j in (1, 2, 3)] + [r[f"finger{i+1}-3.{S}"][2]], J[f"hand_{s}"], f, k)
                   for i, f in enumerate(FINGERS)} for s, (S, _) in SIDE.items()}
    eyes = np.array([F["balls"][s][0] for s in "lr"])
    return J, tips, fingers, eyes
