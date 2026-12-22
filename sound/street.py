#!/usr/bin/env python3
"""The street, played offline: test scores, what physics expects of them, and what the engine makes of them.

    /opt/tr/bin/python sound/street.py [names...]      TOOL=path/to/render_wav OUT=/tmp/w/sound/street

Writes name.json and name.wav for the ear, name_pa.wav in pascal at the ears, and street.png. Exits 1 if a number is off.
"""
import json
import math
import os
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy.io import wavfile
from scipy.signal import butter, sosfilt, stft

HERE = os.path.dirname(os.path.abspath(__file__))
TOOL = os.environ.get("TOOL", os.path.join(HERE, "target/release/render_wav"))
OUT = os.environ.get("OUT", "/tmp/w/sound/street")
ROOM, STREET = (os.path.join(HERE, "..", p) for p in ("spec/room.json", "web/areas/street/area.json"))
SR, C, FAR, NEAR = 48000, 344.0, -18.3, -6.33
GUNS = {"9mm": (0, 36e6, 0.40e-3, 365.0), "5.56": (1, 72e6, 1.65e-3, 890.0), "12ga": (2, 6.5e6, 1.9e-3, 400.0)}
bad = []


def ev(kind, t, a, ma, mb, at, n, p, b=0):
    return [kind, float(t), a, b, ma, mb, *map(float, at), *map(float, n), *map(float, p)]


def shot(t, at, aim, gun="9mm"):
    return ev(4, t, 1, "steel", "steel", at, np.array(aim, float) / np.linalg.norm(aim), GUNS[gun])


def step(t, at):
    return [ev(1, t, 0, "concrete", "sole", at, (0, 1, 0), (1.2, 0.9, 2.0, 0.02), 246)] + [ev(2, t + i / 240, 0, "concrete", "sole", at, (0, 1, 0), (600 * math.sin(math.pi * i / 130), 0.12, 600 * (math.sin(math.pi * i / 130) - math.sin(math.pi * (i - 1) / 130)), 1 / 240), 246) for i in range(1, 130)]


def case(t, at, i=501):
    return [ev(1, t + d, i, "brass", "concrete", at, (0, 1, 0), (j, v, 0.004, 0.002)) for d, j, v in ((0, 0.012, 3.0), (0.21, 0.006, 1.5), (0.31, 0.003, 0.8), (0.36, 0.0015, 0.4))]


def pane(t, i):
    return ev(9, t, i, "glass_annealed", "glass_annealed", (-6.12, 1.4, -3.3 + 0.75 * i), (1, 0, 0), (1, 36, 0, 0))


def play(name, events, ear, fwd=(-1, 0, 0), dur=1.5, **more):
    """Renders a score for the ear and again in pascal; returns the pascal."""
    doc = {"room": ROOM, "areas": [STREET], "events": sorted(events, key=lambda e: e[1]), "duration": dur, "listener": ear if isinstance(ear, list) else {"pos": ear, "fwd": fwd}, **more}
    for tail, raw in (("", False), ("_pa", True)):
        path = os.path.join(OUT, name + tail)
        json.dump({**doc, "raw": raw}, open(path + ".json", "w"), default=lambda v: v.tolist())
        subprocess.run([TOOL, path + ".json", path + ".wav"], check=True, stderr=subprocess.DEVNULL)
    os.remove(path + ".json")
    return wavfile.read(path + ".wav")[1].astype(float)


def heard(name):
    return wavfile.read(os.path.join(OUT, name + ".wav"))[1].astype(float)


def db(x):
    return 20 * np.log10(max(float(x), 1e-12))


def peak(x, t0, t1):
    m = np.abs(x).max(1)[round(t0 * SR):round(t1 * SR)]
    return t0 + int(m.argmax()) / SR, float(m.max())


def first(x, t0, t1):
    """When the first return comes: a later one off the relief of the same fronts may be a little stronger."""
    m = np.abs(x).max(1)[round(t0 * SR):round(t1 * SR)]
    return t0 + int((m > 0.7 * m.max()).argmax()) / SR


def energy(x, t0, t1, band=None):
    y = x if band is None else sosfilt(butter(3, band, "band", fs=SR, output="sos"), x, axis=0)
    return 10 * math.log10((y[round(t0 * SR):round(t1 * SR)] ** 2).sum() / SR + 1e-20)


def say(what, got, lo, hi, unit=""):
    ok = lo <= got <= hi
    if not ok:
        bad.append(what)
    print(f"{'ok ' if ok else 'BAD'} {what}: {got:.1f} {unit} (expected {lo:.1f} to {hi:.1f})", flush=True)


def slap():
    """Facing a whole front: the houses opposite, then the near front, then no ring."""
    for gun in GUNS:
        x = play(f"shot_{gun}", [shot(0.1, (-8.0, 1.45, -9.0), (-1, 0.02, 0), gun)], (-7.6, 1.62, -8.8), dur=2.5)
        t, p = peak(x, 0.1, 0.11)
        due = 0.1 + (-8.0 - FAR + -7.6 - FAR) / C
        t1, p1 = first(x, due - 0.012, due + 0.012), peak(x, due - 0.012, due + 0.012)[1]
        say(f"{gun} slap after the shot", (t1 - 0.1) * 1e3, (due - 0.1) * 1e3 - 6, (due - 0.1) * 1e3 + 6, "ms")
        say(f"{gun} slap under the shot", db(p1 / p), -34, -12, "dB")
        t2, p2 = peak(x, due + 0.03, due + 0.11)
        say(f"{gun} next return after the shot", (t2 - 0.1) * 1e3, (due - 0.1) * 1e3 + 30, (due - 0.1) * 1e3 + 100, "ms")
        say(f"{gun} next return under the slap", db(p2 / p1), -20, 3, "dB")
        say(f"{gun} left at half a second, energy in 100 ms re the shot", energy(x, 0.55, 0.65) - energy(x, 0.1, 0.12), -70, -38, "dB")
        say(f"{gun} the town half a second to two after it", energy(x, 0.6, 2.0) - 10 * math.log10(1.4 * 2) + 94, 50, 85, "dB SPL")
        y = heard(f"shot_{gun}")
        say(f"{gun} as the ear hears it, 0.3 s after the shot over 1.8 s after", energy(y, 0.38, 0.42) - energy(y, 1.88, 1.92), 3, 22, "dB")
        say(f"{gun} as the ear hears it, half a second after the shot over the street's quiet", energy(y, 0.55, 0.65) - energy(y, 0.0, 0.1), 3, 20, "dB")
    x = play("shot_in_shop", [shot(0.1, (-4.0, 1.45, 0.1), (1, 0.02, 0))], (-4.4, 1.62, 0.3), (1, 0, 0), dur=2.0)
    y = play("shot_at_front", [shot(0.1, (-8.0, 1.45, 1.0), (-1, 0.02, 0))], (-7.6, 1.62, 1.2), dur=2.0)
    say("street's answer 0.1 to 0.6 s after a shot under the shop's", energy(x, 0.2, 0.7) - energy(y, 0.2, 0.7), 8, 30, "dB")


def walls():
    """The wall's own early echo, beside the near front."""
    for d in (0.5, 1.0, 1.5, 2.5, 4.0):
        x = NEAR - d
        a = play(f"wall_{d:g}", [shot(0.1, (x, 1.45, -9.0), (0, 0, -1))], (x, 1.62, -8.6), (0, 0, -1), dur=0.6)
        due = (math.hypot(2 * d, 0.4, 0.17) - math.hypot(0.4, 0.17)) / C
        t0 = 0.1 + math.hypot(0.4, 0.17) / C
        t, _ = peak(a, t0 + max(due - 0.0008, 0.0012), t0 + due + 0.0008)
        say(f"{d:g} m from the wall its echo comes after", (t - t0) * 1e3, due * 1e3 - 0.8, due * 1e3 + 0.8, "ms")


def side():
    """In the side street the houses along it answer, not the ones left behind."""
    for x, z in ((-20.0, 3.0), (-28.0, 5.0)):
        a = play(f"side_{-x:g}", [shot(0.1, (x, 1.45, z), (-1, 0.02, 0.16))], (x + 0.4, 1.62, z), dur=1.0)
        t0, p0 = peak(a, 0.1, 0.11)
        due = 0.1 + 2 * min(abs(0.156434 * (x + 18.3) + 0.987688 * (z - w)) for w in (-1.993572, 8.333572)) / C
        t, p = first(a, due - 0.006, due + 0.012), peak(a, due - 0.006, due + 0.012)[1]
        say(f"{-x - 18.3:.1f} m into the side street the nearer houses after the shot", (t - 0.1) * 1e3, (due - 0.1) * 1e3 - 4, (due - 0.1) * 1e3 + 5, "ms")
        say("under the shot", db(p / p0), -24, -8, "dB")
        say("sixty milliseconds on", energy(a, 0.16, 0.2) - energy(a, 0.1, 0.11), -40, -14, "dB")


def slow():
    for s in (0.3, 0.1, 0.02, 0.01):
        x = play(f"slow_{s:g}", [shot(0.02, (-8.0, 1.45, -9.0), (-1, 0.02, 0))], (-7.6, 1.62, -8.8), dur=min(0.3 / s, 10.0), scale=[[0, s]])
        due = (-8.0 - FAR + -7.6 - FAR) / C
        a, b = (0.02 + due - 0.012) / s, (0.02 + due + 0.012) / s
        say(f"at {s:g} speed the slap in simulated time", (peak(x, a, b)[0] * s - 0.02) * 1e3, due * 1e3 - 6, due * 1e3 + 6, "ms")


def crack():
    """The bullet's own crack, ahead of the report."""
    for name, at, aim, ear in (("crack_along", (-9, 1.45, -9), (0, 0, 1), (-10, 1.6, 8)), ("crack_across", (-7.5, 1.45, -9), (-1, 0, 0), (-14, 1.6, -8)),
                               ("crack_into_shop", (-10, 1.45, 0.8), (1, 0, 0), (1, 1.6, 1.8)), ("crack_out_of_shop", (3, 1.45, 0.8), (-1, 0, 0), (-12, 1.6, 1.8))):
        x = play(name, [shot(0.1, at, aim, "5.56")], ear, -np.array(aim, float), dur=1.0)
        d, m = np.array(ear, float) - at, 890 / C
        along = float(d @ np.array(aim))
        miss = float(np.linalg.norm(d - along * np.array(aim)))
        due = (along + miss * math.sqrt(m * m - 1)) / 890
        t, p = peak(x, 0.1, 0.1 + np.linalg.norm(d) / C - 0.003)
        say(f"{name} after the shot", (t - 0.1) * 1e3, due * 1e3 - 1, due * 1e3 + 1, "ms")
        say(f"{name} at {miss:.1f} m", p, 400, 1500, "Pa")


def front():
    """Through the shop's front: whole, one pane out, all out."""
    for name, at, aim, ear in (("shop_from_street", (-2, 1.45, 1.0), (1, 0, 0.1), (-9.3, 1.62, 0.45)), ("street_from_shop", (-9.3, 1.45, 1.0), (-1, 0, 0.1), (-3, 1.62, 0.45))):
        got = [play(f"{name}_{n}", [shot(0.1, at, aim)], ear, (np.sign(at[0] - ear[0]), 0, 0), dur=1.5, panes_broken=gone) for n, gone in (("whole", []), ("one", [5]), ("open", list(range(10))))]
        for lo, hi, one, all_ in ((120, 500, (0, 12), (2, 26)), (700, 2000, (4, 20), (8, 32)), (4000, 12000, (6, 28), (12, 40))):
            e = [energy(g, 0.1, 1.0, (lo, hi)) for g in got]
            say(f"{name} {lo}-{hi} Hz gains with one pane gone", e[1] - e[0], *one, "dB")
            say(f"{name} {lo}-{hi} Hz gains with all gone", e[2] - e[0], *all_, "dB")
        play("step_by", step(0.1, (ear[0], 0.0, ear[2] + 0.55)), ear, dur=0.5)
        say(f"{name} as the ear hears it, behind whole glass over a step beside it", db(np.abs(heard(f"{name}_whole")).max() / np.abs(heard("step_by")).max()), 3, 20, "dB")
    play("pane_breaks", [shot(0.1, (-2, 1.45, 1.0), (1, 0, 0.1)), pane(1.5, 5), shot(4.0, (-2, 1.45, 1.0), (1, 0, 0.1))], (-9.3, 1.62, 0.45), (1, 0, 0), dur=5.5)


def walk():
    """A shot every half second while the ear walks from the shop into the street and on into the passage."""
    way = [(0, -3.0, 1.6, 1.4), (2, -3.0, 1.6, 1.4), (6, -9.0, 1.6, 1.4), (8, -8.0, 1.6, 5.2), (12, 0.0, 2.1, 5.2)]
    track = [[float(t), *(float(np.interp(t, [w[0] for w in way], [w[k] for w in way])) for k in (1, 2, 3)), -1, 0, 0] for t in np.arange(0, 12.01, 1 / 60)]
    play("walk", [shot(0.2 + 0.5 * i, (-10.0, 1.45, -4.0), (-1, 0, 0)) for i in range(24)], track, dur=12.5, panes_broken=list(range(10)))
    # A brick dragged over the asphalt all the while, against the same heard by an ear that stays: whatever jumps, the ear did.
    drag = [ev(3, t, 503, "brick", "concrete", (-10, 0, 0.5), (0, 1, 0), (30, 1.2, 0.05, 1 / 240)) for t in np.arange(0.2, 12.4, 1 / 240)]
    x, y = (play(n, drag, ear, dur=12.5, panes_broken=list(range(10))) for n, ear in (("walk_drag", track), ("drag", (-9.0, 1.6, 1.4))))
    e = np.array([energy(x, t, t + 1.0) - energy(y, t, t + 1.0) for t in np.arange(0.5, 11.3, 0.25)])
    say("walk: greatest change in a quarter second", float(np.abs(np.diff(e)).max()), 0, 4, "dB")
    say("walk: from the street to deep in the passage", float(e[-1] - e[20]), -30, -6, "dB")


def small():
    """The same step, case and brick on each ground and on the shop's floor."""
    floor = {"shop": ((-4, 0, 0.1), (-1, 1.6, 0.8)), "flags": ((-7.4, 0, 1.0), (-1, 1.6, 0.8)), "asphalt": ((-12, 0, 1.0), (-1, 1.6, 0.8)), "passage": ((2, 0.66, 5.2), (-1, 1.6, 0.3))}
    for what, make, lo, hi in (("step", lambda at: step(0.1, at), -8, 8), ("case", lambda at: case(0.1, at), -14, 6), ("brick", lambda at: [ev(1, 0.1, 502, "brick", "concrete", at, (0, 1, 0), (0.9, 3.5, 0.25, 0.004))], -10, 8)):
        e = {}
        for n, (at, to) in floor.items():
            at = (at[0], at[1] + 0.01, at[2])
            e[n] = np.median([energy(play(f"{what}_{n}", make(at), tuple(a + b for a, b in zip(at, to)), (1, -0.8, -0.3), dur=1.0, seed=s), 0.1, 0.14) for s in range(1, 6)])
        for n in ("flags", "asphalt", "passage"):
            say(f"{what} on {n} against the shop's floor", e[n] - e["shop"], lo, hi, "dB")


def hits():
    """Bullets into what stands outside, against the same bullet into the same stuff in the shop."""
    stop, through = (300, 350, 0, 0), (20, 350, 340, 1)
    where = {"brick_in_shop": ("brick", (6.018, 1.4, 0.669), (-1, 0, 0), (3.0, 1.6, 0.9), stop), "brick_in_street": ("brick", (-18.3, 1.4, -2.2), (1, 0, 0), (-15.3, 1.6, -2.0), stop),
             "asphalt": ("concrete", (-12, 0, 1), (0, 1, 0), (-9.5, 1.6, 1.2), stop), "floor": ("concrete", (-3, 0, 0.6), (0, 1, 0), (-0.5, 1.6, 0.8), stop),
             "front_pane": ("glass_annealed", (-6.12, 1.4, 0.45), (1, 0, 0), (-3.2, 1.6, 0.6), through), "window_above": ("glass_annealed", (-6.142, 4.65, -2.6553), (-1, 0, 0), (-8.0, 2.4, -2.5), through)}
    e = {}
    for n, (mat, at, normal, ear, p) in where.items():
        # No two bullets break the same stone alike, so a few beside each other are taken together.
        x = [play(f"hit_{n}", [ev(6, 0.1, 0, "lead", mat, np.add(at, (0, 0, 0.02 * s)), normal, p)], ear, np.subtract(at, ear), dur=1.6, seed=s) for s in range(7)]
        e[n] = [np.median([energy(y, *t) for y in x]) for t in ((0.1, 0.12), (0.4, 1.2))]
    for n, home, lo, hi in (("brick_in_street", "brick_in_shop", -6, 6), ("asphalt", "floor", -12, 3), ("window_above", "front_pane", -9, 9)):
        say(f"hit on {n} against {home}", e[n][0] - e[home][0], lo, hi, "dB")
        say(f"what falls after it, against {home}", e[n][1] - e[home][1], -28, 9, "dB")


def bed():
    level = {}
    for n, ear in (("street", (-9.5, 1.62, 1.0)), ("passage", (0, 2.1, 5.2)), ("shop", (-1.5, 1.62, 1.0))):
        play(f"bed_{n}", [], ear, dur=20)
        level[n] = energy(heard(f"bed_{n}"), 1, 20) - 10 * math.log10(19 * 2)
    say("bed in the street", level["street"], -56, -46, "dBFS")
    say("shop's tone under it", level["shop"] - level["street"], -14, -5, "dB")
    say("passage under it", level["passage"] - level["street"], -7, -1, "dB")


def picture(names, file, t1=0.7):
    W, H = 1100, 230
    im = Image.new("RGB", (W, H * len(names)), "white")
    d = ImageDraw.Draw(im)
    for k, n in enumerate(names):
        x = wavfile.read(os.path.join(OUT, n + ".wav"))[1][:int(t1 * SR)].astype(float)
        f, _, z = stft(x.mean(1), SR, nperseg=512, noverlap=448)
        s = 20 * np.log10(np.abs(z) + 1e-12)
        s = np.clip((s - s.max() + 90) / 90, 0, 1)[np.clip(np.searchsorted(f, np.geomspace(60, 20000, 120)), 0, len(f) - 1)][::-1]
        im.paste(Image.fromarray((255 - 255 * s).astype("uint8")).resize((W - 60, 120)), (60, H * k + 105))
        m, w = np.abs(x).max(1), W - 60
        e = np.array([db(m[i * len(m) // w:(i + 1) * len(m) // w + 1].max()) for i in range(w)])
        d.line([(60 + i, H * k + 5 + min((e.max() - v) / 80, 1) * 95) for i, v in enumerate(e)], fill=(20, 60, 160))
        d.text((66, H * k + 5), n, fill=(180, 0, 0))
        for q in range(0, 81, 20):
            d.text((30, H * k - 1 + q / 80 * 95), str(-q), fill="black")
        for q in np.arange(0, t1, 0.1):
            d.line([(60 + q / t1 * w, H * k + 99), (60 + q / t1 * w, H * k + 105)], fill="black")
        for q in (100, 1000, 10000):
            d.text((20, H * k + 220 - 120 * math.log(q / 60) / math.log(20000 / 60)), str(q), fill="black")
    im.save(os.path.join(OUT, file))


ALL = {f.__name__: f for f in (slap, walls, side, slow, crack, front, walk, small, hits, bed)}

if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    for name in sys.argv[1:] or ALL:
        ALL[name]()
    if len(sys.argv) == 1:
        picture(["shot_9mm_pa", "shot_12ga_pa", "shot_at_front_pa", "shot_in_shop_pa", "crack_along_pa", "shop_from_street_whole_pa", "shop_from_street_open_pa"], "street.png")
    print("every number in its range" if not bad else f"{len(bad)} off: " + "; ".join(bad))
    sys.exit(bool(bad))
