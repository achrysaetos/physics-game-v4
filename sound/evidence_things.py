#!/usr/bin/env python3
"""Renders everything that is not a gunshot and prints what each sound measures.

    /opt/tr/bin/python sound/evidence_things.py [cases] [drops] [people] [bullets] [glass] [breath] [slow] [places] [repeat]
"""
import sys

from evidence import *

NEAR = ((0, 1.2, 1.0), (0.2, -0.5, -1))
FACE = ((0, 1.6, 1.1), (0, -0.1, -1))


def tell(name, x, sr, win=0.12):
    o = onset(x, sr, 12)
    s = x[max(0, o - 24):o + int(win * sr)]
    e = np.cumsum((x[o:] ** 2).sum(1))
    t90 = np.argmax(e > 0.9 * e[-1]) / sr
    print(f"  {name:36} peak {db(np.abs(x).max()):6.1f} dBFS  loud {loudness(x, sr):6.1f}  centroid {centroid(s, sr, 60):5.0f} Hz"
          f"  bands {' '.join(f'{b:4.0f}' for b in shares(s, sr))}  crest {crest(s):4.1f}  90% energy in {t90:.2f} s")


def show(picture_name, rows):
    """rows: (label, file, events, seconds, listener, window, extra)"""
    out = []
    for label, name, events, seconds, listener, win, extra in rows:
        sr, x = render(name, events, seconds, listener=listener, **extra)
        tell(label, x, sr, win)
        out.append((label, x))
    picture(picture_name, out, sr)


def cases():
    print("\n== A 9 mm case falls 0.9 m, bounces and rolls ==")
    rows = []
    for floor, y in [("concrete", 0.0), ("pine", 0.9), ("tile", 0.0), ("steel", 1.0)]:
        e, t, at = drop(0.1, "brass", "brass", 0.0040, floor, (0, y, 0.2), 0.9, rng=np.random.default_rng(5))
        r, _ = roll(t + 0.02, "brass", 0.0040, floor, at, 0.35, 0.0048, 100)
        rows.append((f"9 mm case on {floor}", f"case_{floor}", e + r, 2.6, NEAR, 0.12, {}))
    show("case_surfaces", rows)


def drops():
    print("\n== Things dropped on the concrete floor ==")
    rng = np.random.default_rng(6)
    at = (0, 0, 0.2)
    mag, _, _ = drop(0.1, "mag", "steel", 0.105, "concrete", at, 0.9, e=0.3, rng=rng, ident=200)
    gun, t, _ = drop(0.1, "gun", "steel", 0.96, "concrete", at, 1.0, e=0.25, rng=rng, ident=201)
    gun += [ev(2, t + k / 240, 201, 0, "steel", "concrete", at, p=(9.4, 0.9 * (1 - k / 60), 3e-4, 1 / 240)) for k in range(60)]
    screws = []
    for i in range(34):
        screws += drop(0.1 + rng.uniform(0, 0.22), "screw", "steel", rng.uniform(0.0021, 0.0048), "concrete", (rng.uniform(-0.3, 0.3), 0, rng.uniform(0, 0.6)), 0.9, e=0.4, rng=rng, ident=300 + i)[0]
    tin, _, _ = drop(0.1, "tin", "steel", 0.24, "concrete", at, 0.9, e=0.4, rng=rng, ident=400)
    wood, _, _ = drop(0.1, "offcut", "pine", 0.46, "concrete", at, 0.8, e=0.35, rng=rng, ident=401)
    show("drops", [
        ("empty magazine", "magazine", mag, 1.6, NEAR, 0.12, {}),
        ("pistol, then it skids", "pistol_drop", gun, 1.6, NEAR, 0.12, {}),
        ("34 screws spill", "screws", screws, 1.8, NEAR, 0.4, {}),
        ("empty paint tin", "tin", tin, 1.8, NEAR, 0.12, {"bodies": [dict(id=400, mat="steel", mass=0.24, half=[0.0615, 0.074, 0.0615], hollow=True)]}),
        ("pine offcut", "offcut", wood, 1.6, NEAR, 0.12, {}),
    ])


def step(t, x, rng, pace=1.0):
    """Heel, then ball of the foot, a roll across the sole, then the toe leaves."""
    j = rng.uniform(0.85, 1.15) * pace
    out = [ev(1, t, 50, 0, "sole", "concrete", (x, 0, 0.2), p=(3.4 * j, 0.55 * j, 1.2, 0.005)),
           ev(1, t + 0.07, 51, 0, "sole", "concrete", (x + 0.14, 0, 0.2), p=(1.5 * j, 0.5 * j, 0.5, 0.005))]
    out += [ev(2, t + 0.10 + k / 240, 50, 0, "sole", "concrete", (x, 0, 0.2), p=(500, 0.05 + 0.04 * rng.random(), 0.01, 1 / 240)) for k in range(20)]
    return out + [ev(2, t + 0.55 + k / 240, 51, 0, "sole", "concrete", (x + 0.14, 0, 0.2), p=(260, 0.25 * rng.random(), 0.004, 1 / 240)) for k in range(16)]


def fall(t):
    """Knees, hip, chest, shoulder, hand, head, legs, as a limp body reaches the floor."""
    parts = [(0, "skin", 3.2, 1.6, 8.0, 0.45), (0.03, "cloth", 4.2, 2.0, 11, 0.35), (0.13, "cloth", 26, 2.4, 11.2, 0.2), (0.17, "cloth", 44, 2.9, 24, 0),
             (0.21, "cloth", 9, 2.6, 3.0, -0.2), (0.235, "skin", 2.0, 3.5, 1.2, -0.35), (0.26, "skin", 13, 2.6, 5.4, -0.45), (0.33, "cloth", 6, 0.8, 20, 0)]
    out = [ev(1, t + dt, 60 + i, 0, m, "concrete", (x, 0, 0.2), p=(j, v, mass, 0.03)) for i, (dt, m, j, v, mass, x) in enumerate(parts)]
    out += [ev(12, t + k / 240, 3, 0, "cloth", "cloth", (0, 0.4, 0.2), p=(1.8 * math.sin(math.pi * k / 96), 0.25, 0.4, 0)) for k in range(96)]
    return out + [ev(11, t + 0.17 + k / 60, 3, 0, "skin", "skin", (-0.4, 0.2, 0.2), p=(3.9 * math.exp(-k / 7), 0.6, 0.5, 0)) for k in range(20)]


def people():
    print("\n== People against the floor ==")
    rng = np.random.default_rng(8)
    walk = [e for k in range(5) for e in step(0.1 + 0.54 * k, -1.4 + 0.7 * k, rng)]
    drag = [ev(2, 0.2 + k / 240, 70, 0, "cloth", "concrete", (-0.5 + 0.4 * k / 240, 0, 0.2), p=(420, 0.5 + 0.4 * math.sin(k / 50), 0.1, 1 / 240)) for k in range(480)]
    cloth = [ev(12, 0.2 + k / 240, 3, 0, "cloth", "cloth", (0, 1.2, 0.2), p=(1.6 * abs(math.sin(k / 40)), 0.12, 0.3, 0)) for k in range(480)]
    show("people_contacts", [
        ("five steps", "footsteps", walk, 3.0, NEAR, 0.2, {}),
        ("a body falls", "body_fall", fall(0.3), 2.0, NEAR, 0.4, {}),
        ("a body dragged by the wrist", "drag", drag, 2.6, NEAR, 0.5, {}),
        ("a jacket moving", "cloth", cloth, 2.6, NEAR, 0.5, {}),
    ])


def bullets():
    print("\n== A 9 mm bullet into every material ==")
    spots = {"concrete": (5.9, 1.2, 0.3), "plaster": (5.99, 1.2, 0.9), "brick": (2, 1.5, -3.7), "drywall": (1.55, 1.3, 3.3), "steel": (6.004, 2.4, -2.9), "pine": (5, 0.88, 1.5),
             "tile": (1.5, 1.2, -3.74), "glass_annealed": (-6, 1.4, 1.2), "glass_tempered": (-3, 1.3, 2.7), "skin": (4.8, 1.2, 0.1), "kevlar": (4.8, 1.25, 0.1)}
    rows = []
    for m, p in spots.items():
        lost, out, how = (45, 335, 1) if m in ("drywall", "glass_annealed", "glass_tempered") else (480, 0, 0)
        ear = ((3.2, 1.7, 0.2), (1, 0.1, -1)) if m == "steel" else ((3.0, 1.5, 1.6), (1, -0.1, -0.5)) if p[0] > -2 else ((-1.0, 1.6, 1.4), (-1, -0.1, 0.3))
        rows.append((m, f"bullet_{m}", [ev(6, 0.1, 0, 0, m, m, p, (-1, 0, 0), (lost, 350, out, how))], 1.4, ear, 0.12, {}))
    show("bullet_materials_a", rows[:6])
    show("bullet_materials_b", rows[6:])


def glass():
    print("\n== The office pane: hit, craze, hang, drop ==")
    at = (-3, 1.215, 2.73)
    pane = lambda kind, t, p: ev(kind, t, 10, 0, "glass_tempered", "glass_tempered", at, (-1, 0, 0), p)
    e = [ev(6, 0.1, 0, 0, "glass_tempered", "glass_tempered", at, (-1, 0, 0), (60, 350, 330, 1)), pane(8, 0.1, (4.8, 0, 0, 0)), pane(9, 0.38, (4.8, 3500, 0, 0))]
    sr, x = render("glass_collapse", e, 3.0, listener=((-1.0, 1.6, 0.6), (-0.7, -0.2, 0.7)))
    tell("pane", x, sr, 1.0)
    picture("glass_collapse", [("10 mm pane: hit, craze, hang, drop", x), ("hit and craze, first 60 ms", x[int(0.09 * sr):int(0.15 * sr)])], sr)


def breath_flow(seconds, rate, amp, effort, pain, wet, who=3):
    out = []
    for k in range(int(seconds * 60)):
        ph = (k / 60 * rate) % 1
        f = -1.15 * amp * math.sin(math.pi * ph / 0.42) if ph < 0.42 else amp * math.sin(math.pi * min(1, (ph - 0.42) / 0.40)) ** 0.8 if ph < 0.82 else 0
        out.append(ev(11, 0.05 + k / 60, who, 0, "skin", "skin", (0, 1.5, 0.2), p=(f, effort, pain, wet)))
    return out


def breath():
    print("\n== Breath ==")

    def winded(k):
        if k < 30:
            return 0.4 * math.sin(k / 9)
        if k < 75:
            return 5.5 * math.exp(-(k - 30) / 7)
        if k < 150:
            return 0.0
        return -1.6 * math.sin(math.pi * (k - 150) / 50) if k < 200 else 0.8 * math.sin(math.pi * min(1, (k - 200) / 45))
    gasp = [ev(11, 0.05 + k / 60, 3, 0, "skin", "skin", (0, 1.3, 0.2), p=(winded(k), 0.6 if k > 30 else 0.1, 0.7 if k > 30 else 0, 0)) for k in range(250)]
    show("breath", [
        ("at rest", "breath_rest", breath_flow(6, 0.25, 0.35, 0.05, 0, 0), 6.2, FACE, 3.0, {}),
        ("after a sprint", "breath_sprint", breath_flow(6, 0.62, 1.7, 0.85, 0, 0), 6.2, FACE, 3.0, {}),
        ("hurt", "breath_hurt", breath_flow(6, 0.45, 1.0, 0.4, 0.8, 0), 6.2, FACE, 3.0, {}),
        ("chest wound", "breath_wound", breath_flow(6, 0.55, 0.9, 0.4, 0.75, 0.9), 6.2, FACE, 3.0, {}),
        ("hit in the plate, winded, gasp", "breath_winded", gasp, 4.4, FACE, 1.0, {}),
    ])


def slow():
    print("\n== The same shot slowed down ==")
    rng = np.random.default_rng(3)
    m, ear, rows = (-4.0, 1.45, 0.1), ((-3.3, 1.6, 0.9), (-0.5, -0.2, -0.8)), []
    for s, seconds in [(1, 1.0), (0.3, 1.6), (0.1, 3), (0.01, 8)]:
        t = 0.12 * s
        case, _, _ = drop(t + 0.02, "case", "brass", 0.004, "concrete", (-4.2, 0, 0.6), 1.3, rng=np.random.default_rng(2))
        e = [muzzle(t, "9mm", m, (1, 0, 0))] + action(t, "9mm", (-4.2, 1.45, 0.1), rng) + case
        rows.append((f"9 mm shot at {s} speed", f"slow_{s}", [q for q in e if q[1] >= 0], seconds, ear, min(0.6 * seconds, 2), {"scale": s}))
    ramp = [muzzle(0.5, "9mm", m, (1, 0, 0))] + action(0.5, "9mm", (-4.2, 1.45, 0.1), rng)
    rows.append(("shot, 1/50 while it rings, then back", "slow_ramp", ramp, 4.0, ear, 2.0, {"scale": [[0, 1], [0.53, 0.02], [3.2, 1]]}))
    show("slow", rows)
    sr, x = render("slow_ramp", ramp, 4.0, listener=ear, scale=[[0, 1], [0.53, 0.02], [3.2, 1]])
    d = np.abs(np.diff(x, axis=0)).max(1)
    print(f"  largest sample step in the 20 ms after time speeds up again {d[int(3.2 * sr):int(3.22 * sr)].max():.4f}, in the second after that {d[int(3.22 * sr):].max():.4f}")


def places():
    print("\n== One 9 mm shot at the west end, five places to stand ==")
    e = [muzzle(0.1, "9mm", (-4, 1.45, 0.1), (1, 0, 0))]
    fwd = lambda p: (-4 - p[0], 1.45 - p[1], 0.1 - p[2])
    spots = [("beside the shooter, 0.8 m", (-4.0, 1.6, 0.9)), ("mid room, 4 m", (0.0, 1.6, 0.6)), ("behind the concrete column", (-0.2, 1.6, -1.35)),
             ("behind the stud partition", (3.6, 1.6, 3.0)), ("far end by the landing, 9 m", (5.2, 1.6, -1.0))]
    rows = []
    for label, p in spots:
        sr, x = render("place_" + label.split()[-1], e, 1.4, listener=(p, fwd(p)))
        raw = render("tmp_raw", e, 1.4, listener=(p, fwd(p)), raw=True, tone=False, keep=False)[1]
        o = onset(raw, sr, 30)
        p2 = (raw ** 2).sum(1)
        clarity = 10 * np.log10(p2[o:o + int(0.02 * sr)].sum() / p2[o + int(0.02 * sr):].sum())
        print(f"  {label:32} heard after {o / sr * 1e3 - 100:5.1f} ms  first 20 ms against the rest {clarity:5.1f} dB  centroid {centroid(x[o:o + int(0.1 * sr)], sr):5.0f} Hz  loud {loudness(x, sr):5.1f}  left-right {10 * np.log10((x[:, 0] ** 2).mean() / (x[:, 1] ** 2).mean()):4.1f} dB")
        rows.append((label, x))
    picture("places", rows, sr)


def repeat():
    print("\n== Same input, same samples. Another seed, another performance ==")
    e = [muzzle(0.1, "9mm", (-4, 1.45, 0.1), (1, 0, 0))] + drop(0.2, "case", "brass", 0.004, "concrete", (-4, 0, 0.6), 1.2)[0] + step(0.9, 0, np.random.default_rng(1))
    takes = [render("take", e, 1.6, seed=s, keep=False)[1] for s in (1, 1, 2)]
    print("  same seed identical:", bool(np.array_equal(takes[0], takes[1])), "  other seed differs by", f"{np.abs(takes[0] - takes[2]).max():.2f} of full scale")


if __name__ == "__main__":
    for name in sys.argv[1:] or ["cases", "drops", "people", "bullets", "glass", "breath", "slow", "places", "repeat"]:
        globals()[name]()
