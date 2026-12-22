#!/usr/bin/env python3
"""Renders the listening tests and checks them against published values.

    /opt/tr/bin/python sound/evidence_run.py [guns] [ten] [impacts] [mix]

The classifiers below hold no numbers fitted to this engine. Each rule comes from blast
physics, room acoustics or published measurements, as noted beside it.
"""
import sys

from evidence import *

GUNS = ["9mm", "5.56", "12ga"]
SPACES = {"open air": OPEN, "3 x 3 m room": SMALL, "shop": ROOM}
SPOTS = {"concrete": (5.9, 1.2, 0.5), "steel": (6.004, 2.4, -2.9), "drywall": (1.55, 1.3, 3.3), "pine": (5.0, 0.88, 1.5),
         "glass_tempered": (-3.0, 1.3, 2.7), "cloth": (4.8, 1.2, 0.1)}


def front(gun, sr=48000):
    """The first 2.5 ms three metres to the side, from textbook parts alone. A Friedlander push
    with the published 0.25, 0.35 and 0.6 ms positive phase, and Whitham's N wave where the
    bullet is well above Mach 1."""
    n = int(0.0025 * sr)
    fine = 16
    t = np.arange(n * fine) / (sr * fine)
    long = {"9mm": 0.25e-3, "5.56": 0.35e-3, "12ga": 0.6e-3}[gun]
    late = t - 0.3e-3
    y = np.where(late > 0, (1 - late / long) * np.exp(-np.maximum(late, 0) / long), 0.0)
    if gun == "5.56":
        width = 0.17e-3
        y += 0.8 * np.where(t < width, 1 - 2 * t / width, 0.0)
    return y.reshape(n, fine).mean(1)


# Centre of the published recordings of each kind of gun, first 250 ms: Glock 19 790 to 2070 Hz,
# M16 880 to 3130 Hz, pump 12 gauge 350 to 920 Hz.
WHOLE = {"9mm": 1280.0, "5.56": 1660.0, "12ga": 570.0}


def hear_gun(x, sr):
    o = onset(x, sr, 14)
    return np.log2([centroid(x[o:o + int(0.1 * sr)], sr), centroid(x[max(0, o - 10):o + int(0.0025 * sr)], sr)])


def group(points, start):
    """Lloyd's grouping. The physics gives the starting points and so the names."""
    points, c = np.asarray(points, float), np.asarray(start, float)
    c = c + points.mean(0) - c.mean(0)
    for _ in range(50):
        who = np.argmin(((points[:, None] - c[None]) ** 2).sum(2), 1)
        c = np.array([points[who == k].mean(0) if (who == k).any() else c[k] for k in range(len(c))])
    return who


def hear_space(x, sr):
    """Late energy against early, and the decay time from 500 Hz to 2 kHz over 30 to 350 ms."""
    o = onset(x, sr, 14)
    sos = butter(3, [500 / (sr / 2), 2000 / (sr / 2)], "band", output="sos")
    e = (sosfiltfilt(sos, x, axis=0) ** 2).sum(1)[o:]
    late = 10 * np.log10(e[int(0.05 * sr):int(0.15 * sr)].sum() / e[:int(0.05 * sr)].sum())
    n = int(0.01 * sr)
    f = 10 * np.log10(e[3 * n:35 * n].reshape(32, n).mean(1) + 1e-15)
    return late, -60 / np.polyfit(np.arange(32) * 0.01, f, 1)[0]


def name_spaces(heard):
    """Open ground has one echo and no tail, so its late energy is at least 15 dB below any
    room's (Barron: a room of volume V and decay T adds 312 T/V at 10 m). Between two rooms with
    like walls the decay time grows as V/S (Sabine), so the shorter decay is the smaller room."""
    late = np.array([h[0] for h in heard])
    cut = np.sort(late)
    k = int(np.argmax(np.diff(cut)))
    out = np.where(late <= cut[k], "open air", "room").astype(object)
    room = np.where(out == "room")[0]
    who = group(np.log2([[heard[i][1]] for i in room]), [[-0.5], [0.5]])
    out[room] = np.array(["3 x 3 m room", "shop"], dtype=object)[who]
    return out


def guns():
    print("\n== One shot of each gun in three spaces ==")
    rng = np.random.default_rng(2027)
    rows = {s: [] for s in SPACES}
    shots = []
    for g in GUNS:
        for sp, room in SPACES.items():
            for k in range(6):
                small = sp.startswith("3")
                j = lambda a: rng.uniform(-a, a)
                m = (-0.8 + j(0.2), 1.45, j(0.4)) if small else (-4.0 + j(0.3), 1.45, 0.1 + j(0.3))
                ear = ((0.9 + j(0.3), 1.6, 0.8 + j(0.3)), (-1, -0.1, -0.4)) if small else ((-1.5 + j(1.0), 1.7, 1.6 + j(0.8)), (1, -0.15, -0.5))
                sr, x = render(f"gun_{g}_{sp.replace(' ', '')}_{k}", [muzzle(0.5, g, m, (1, j(0.02), j(0.02)))] + action(0.5, g, m, rng), 2.2, listener=ear, room=room, seed=900 + k, keep=k == 0)
                o = onset(x, sr, 14)
                shots.append((g, sp, hear_gun(x, sr), hear_space(x, sr), crest(x[o:o + int(0.25 * sr)]), loudness(x, sr), loudness(x, sr) - loudness(x[: int(0.45 * sr)], sr)))
                if k == 0:
                    rows[sp].append((f"{g}, {sp}", x))
    space = name_spaces([s[3] for s in shots])
    start = np.log2([[WHOLE[g], centroid(front(g), 48000)] for g in GUNS])
    gun = np.empty(len(shots), dtype=object)
    for sp in SPACES:
        i = np.where(space == sp)[0]
        gun[i] = np.array(GUNS, dtype=object)[group([shots[k][2] for k in i], start)]
    for (g, sp, hg, hs, cr, lo, up), a, b in zip(shots, gun, space):
        print(f"  {g:5} {sp:13} centroid {2 ** hg[0]:5.0f} Hz, first 2.5 ms {2 ** hg[1]:5.0f} Hz -> {a:5}{' ' if a == g else '*'}  late {hs[0]:6.1f} dB, T {hs[1]:.2f} s -> {b:12}{' ' if b == sp else '*'}"
              f"  crest {cr:4.1f}  loud {lo:5.1f}  above the quiet room {up:4.1f} dB")
    for sp, r in rows.items():
        picture("shot_" + sp.replace(" ", ""), r, 48000)
    print("  start of each group from textbook fronts:", ", ".join(f"{g} {2 ** s[1]:.0f} Hz" for g, s in zip(GUNS, start)))
    print(f"  gun named right {sum(a == s[0] for a, s in zip(gun, shots))}/{len(shots)}, space {sum(b == s[1] for b, s in zip(space, shots))}/{len(shots)}")


def ten():
    print("\n== Ten shots from one stance ==")
    rng = np.random.default_rng(5)
    ev_ = []
    for k in range(10):
        t = 0.4 + 0.42 * k
        ev_ += [muzzle(t, "9mm", (-4, 1.45 + 0.004 * rng.normal(), 0.1), (1, 0.004 * rng.normal(), 0))] + action(t, "9mm", (-4.2, 1.45, 0.1), rng)
    sr, x = render("ten_shots", ev_, 5.2)
    cut = [x[(o := int((0.4 + 0.42 * k) * sr)) + int(0.004 * sr):o + int(0.12 * sr)].mean(1) for k in range(10)]
    worst = 0
    diffs = []
    for a in range(10):
        for b in range(a):
            c = np.correlate(np.pad(cut[a], 60), cut[b], "valid") / np.linalg.norm(cut[a]) / np.linalg.norm(cut[b])
            worst = max(worst, c.max())
            fa, A = spectrum(cut[a], sr)
            _, B = spectrum(cut[b], sr)
            band = [10 * np.log10(A[(fa >= f) & (fa < 1.26 * f)].sum() / B[(fa >= f) & (fa < 1.26 * f)].sum()) for f in 100 * 1.26 ** np.arange(21)]
            diffs.append(np.sqrt(np.mean(np.square(band))))
    print(f"  highest best-lag correlation between any two shots {worst:.3f}")
    print(f"  third-octave difference between shots {np.mean(diffs):.1f} dB rms (smallest pair {np.min(diffs):.1f} dB); listeners notice about 1 dB")
    print("  loudness per shot", " ".join(f"{loudness(x[int((0.4 + 0.42 * k) * sr):int((0.8 + 0.42 * k) * sr)], sr):.1f}" for k in range(10)))
    picture("ten_shots", [("ten 9 mm shots", x)] + [(f"shot {k + 1}, first 50 ms", x[int((0.405 + 0.42 * k) * sr):int((0.455 + 0.42 * k) * sr)]) for k in (0, 4, 9)], sr)


def impact_events(t, m, rng, energy=None):
    p = SPOTS[m]
    thin = m in ("drywall", "glass_tempered")
    lost = energy or (rng.uniform(35, 60) if thin else rng.uniform(380, 520))
    out = [ev(6, t, 0, 0, m, m, p, (-1, 0, 0), (lost, 350, 335 if thin else 0, 1 if thin else 0))]
    if m == "glass_tempered":
        out += [ev(8, t, 10, 0, m, m, p, (-1, 0, 0), (4.8, 0, 0, 0)), ev(9, t + rng.uniform(0.12, 0.3), 10, 0, m, m, p, (-1, 0, 0), (4.8, 3000, 0, 0))]
    return out


def material_marks(x, sr, t0):
    """What each material must do, from plate theory and fracture: steel rings by its modes with
    a loss factor near 0.002; toughened glass comes down for 0.7 s (free fall from 2.4 m) above
    3 kHz; concrete cracks above 2 kHz and rains chips; timber knocks at 0.5 to 3 kHz; plasterboard
    slaps below 1 kHz; cloth and flesh stay below 600 Hz with nothing after."""
    y = x[int(t0 * sr):]
    s = shares(y[: int(0.06 * sr)], sr)
    c = centroid(y[: int(0.06 * sr)], sr, 100)
    sos = butter(3, 1500 / (sr / 2), "high", output="sos")
    e = (sosfiltfilt(sos, y, axis=0) ** 2).sum(1)
    late = 10 * np.log10(e[int(0.45 * sr):int(1.0 * sr)].sum() / e[: int(0.1 * sr)].sum() + 1e-12)
    f, X = spectrum(y[int(0.12 * sr):int(0.6 * sr)], sr)
    m = (f > 250) & (f < 6000)
    b = np.array([q.max() / q.mean() for q in np.array_split(X[m], 40)])
    return c, late, float(np.log10(b).max()), s


def name_material(c, late, line, s):
    # Seventy bins a slice: noise peaks near 10^1.0 of its mean, one pure line reaches 10^1.84.
    if line > 1.42:
        return "steel"
    if c > 3000:
        return "glass_tempered" if late > -9 else "concrete"
    if c < 700:
        return "cloth"
    return "drywall" if c < 1200 else "pine"


def impacts():
    print("\n== One bullet into each material, heard from 3 m ==")
    rng = np.random.default_rng(2028)
    right = total = 0
    rows = []
    for m, p in SPOTS.items():
        for k in range(6):
            side = -1 if p[0] > 0 else 1
            ear = (p[0] + side * rng.uniform(2.0, 3.2), 1.6, p[2] * 0.6 + rng.uniform(-0.5, 0.5))
            sr, x = render(f"hit_{m}_{k}", impact_events(0.3, m, rng), 2.4, listener=(ear, (-side, -0.1, 0)), seed=700 + k, keep=k == 0)
            o = onset(x, sr, 14) / sr
            f = material_marks(x, sr, o)
            got = name_material(*f)
            right += got == m
            total += 1
            print(f"  {m:15} centroid {f[0]:5.0f} Hz  after 0.45 s {f[1]:6.1f} dB  line {f[2]:.2f} -> {got}{'' if got == m else ' *'}")
            if k == 0:
                rows.append((f"bullet into {m}", x))
    picture("impacts", rows, 48000)
    print(f"  material named right {right}/{total}")


def mix():
    print("\n== Shot and impact together ==")
    rng = np.random.default_rng(31)
    rows = []
    for m, p in SPOTS.items():
        a = np.array(p) - np.array((-4.0, 1.45, 0.1))
        d = float(np.linalg.norm(a))
        aim = tuple(a / d)
        e = [muzzle(0.4, "9mm", (-4.0, 1.45, 0.1), aim)] + action(0.4, "9mm", (-4.2, 1.45, 0.1), rng) + impact_events(0.4 + d / 355, m, rng)
        sr, x = render(f"mix_{m}", e, 2.4, listener=((1.0 if p[0] > 0 else -1.6, 1.7, 1.4), (1 if p[0] > 0 else -1, -0.15, -0.3)))
        rows.append((f"9 mm shot, then {m}", x))
    sr, y = render("mix_none", [muzzle(0.4, "9mm", (-4.0, 1.45, 0.1), (1, 0, 0))] + action(0.4, "9mm", (-4.2, 1.45, 0.1), rng), 2.4, listener=((1.0, 1.7, 1.4), (1, -0.15, -0.3)), keep=False)
    for label, x in rows:
        diff = []
        for a, b in ((0.02, 0.08), (0.08, 0.2), (0.2, 0.5), (0.5, 1.1)):
            i, j = int((0.4 + a) * sr), int((0.4 + b) * sr)
            _, A = spectrum(x[i:j], sr)
            f, B = spectrum(y[i:j], sr)
            q = [10 * np.log10(A[(f >= lo) & (f < hi)].sum() / B[(f >= lo) & (f < hi)].sum()) for lo, hi in BANDS]
            diff.append(max(q))
        print(f"  {label:32} loudest band above the bare shot: " + "  ".join(f"{d:5.1f} dB" for d in diff) + "   (20-80, 80-200, 200-500, 500-1100 ms)")
    picture("shot_and_impact", rows, 48000)


if __name__ == "__main__":
    todo = sys.argv[1:] or ["guns", "ten", "impacts", "mix"]
    for name in todo:
        globals()[name]()
