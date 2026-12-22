#!/usr/bin/env python3
"""The shop alone must sound as it did, bit for bit.

    python3 sound/same.py before/render_wav after/render_wav [folder with more scores]

Renders the shop scores written here, and any others given, with both and compares the files.
"""
import hashlib
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOM = os.path.join(HERE, "../spec/room.json")
SOUNDS = [s["name"] for s in sorted(json.load(open(os.path.join(HERE, "../spec/pistol.json")))["sounds"], key=lambda s: s["id"])]


def ev(kind, t, a, b, ma, mb, at, n, p):
    return [kind, t, a, b, ma, mb, *at, *n, *p]


def everything():
    """One of each sound, all over the shop, so every branch runs."""
    e, G = [], [(36e6, 0.40e-3, 365.0), (72e6, 1.65e-3, 890.0), (6.5e6, 1.9e-3, 400.0)]
    for g, (pe, gas, v) in enumerate(G):
        e.append(ev(4, 0.1 + 0.7 * g, 1, 0, "steel", "steel", [-4.0, 1.45, 0.1 + 0.2 * g], [1, 0.02 * g, 0.01], [g, pe, gas, v]))
        e.append(ev(4, 0.4 + 0.7 * g, 1, 0, "steel", "steel", [0.5, 1.45, 0.4], [-1, 0, 0.1 * g], [g, pe, gas, v]))
        e += [ev(5, 0.11 + 0.7 * g + 0.006 * i, 9, 0, "steel", "steel", [-4.1, 1.4, 0.1], [0, 0, 0], [i, 0.5, 2.5, i]) for i in range(8)]
    hit = [("concrete", (5.95, 1.2, 0.5)), ("steel", (6.004, 2.4, -2.9)), ("drywall", (1.55, 1.3, 3.3)), ("pine", (5.0, 0.88, 1.5)), ("glass_tempered", (-3.0, 1.3, 2.7)),
           ("glass_annealed", (-6.12, 1.4, 1.2)), ("brick", (0.4, 1.5, -3.75)), ("tile", (1.5, 1.2, -3.7)), ("cloth", (4.8, 1.2, 0.1)), ("rubber", (2.0, 0.4, 0.0))]
    for i, (m, at) in enumerate(hit):
        for how in (0, 2):
            e.append(ev(6, 0.2 + 0.23 * i + 0.1 * how, 0, 0, m, m, at, [-1, 0.2, 0.1], [420.0, 360.0, 180.0 if how else 0.0, how]))
    e += [ev(8, 1.0, 10, 0, "glass_tempered", "glass_tempered", [-3, 1.2, 2.7], [1, 0, 0], [4.8, 0, 0, 0]), ev(9, 1.03, 10, 0, "glass_tempered", "glass_tempered", [-3, 1.2, 2.7], [1, 0, 0], [4.8, 6000, 0, 0]),
          ev(8, 1.6, 0, 0, "glass_annealed", "glass_annealed", [-6.12, 1.4, 1.2], [1, 0, 0], [2.4, 0, 0, 0]), ev(9, 1.62, 0, 0, "glass_annealed", "glass_annealed", [-6.12, 1.4, 1.2], [1, 0, 0], [2.4, 40, 0, 0])]
    for i in range(120):
        t = 0.05 + 0.021 * i
        e.append(ev(1, t, 100 + i % 9, 0, "brass", "concrete", [-3 + 0.05 * i, 0.0, 0.6], [0, 1, 0], [0.004, 0.9, 0.0061, 0.002]))
        e.append(ev(3, t, 100 + i % 9, 0, "brass", "concrete", [-3 + 0.05 * i, 0.0, 0.6], [0, 1, 0], [0.06, 0.6, 0.0048, 1 / 240]))
        e.append(ev(2, t, 30, 0, "sole", "concrete", [1.0, 0.0, 0.1], [0, 1, 0], [400.0, 0.4, 0.01, 1 / 240]))
        e.append(ev(11, t, i % 3, 0, 0, 0, [2 - i % 3, 1.5, 0.4], [0, 0, 0], [1.6, 0.7, 0.4, 0.3]))
        e.append(ev(12, t, i % 3, 0, "cloth", "cloth", [2 - i % 3, 1.2, 0.4], [0, 0, 0], [1.1, 0.2, 0.4, i % 2]))
        if i % 6 == 0:
            e.append(ev(1, t, 40, 0, "sole", ["concrete", "tile", "pine", "steel"][i // 6 % 4], [1 + 0.03 * i, 0.0, -0.5], [0, 1, 0], [6.0, 0.9, 2.0, 0.02]))
            e.append(ev(1, t, 41, 0, "cloth", "concrete", [2.2, 0.1, 0.5], [0, 1, 0], [30.0, 2.0, 20.0, 0.05]))
            e.append(ev(1, t, 60 + i, 0, "glass_tempered", "tile", [1.4, 0.0, -3.0], [0, 1, 0], [0.006, 4.0, 0.0012, 0.001]))
            e.append(ev(1, t, 61 + i, 0, "steel", "pine", [4.9, 0.9, 1.5], [0, 1, 0], [0.4, 1.5, 0.4, 0.004]))
            e.append(ev(10, t, 1, 0, "skin", "skin", [4.8, 1.2, 0.1], [1, 0, 0], [3, 400.0, 0.2, 0]))
    return sorted(e, key=lambda r: r[1])


def scores():
    walk = [[0.05 * i, -5.9 + 0.23 * i, 1.7, 1.6 - 0.05 * i, 1.0, -0.1, -0.5 + 0.03 * i] for i in range(50)]
    base = {"room": ROOM, "gun_sounds": SOUNDS, "events": everything(), "duration": 3.4}
    yield "all_fixed", {**base, "listener": {"pos": [-1.5, 1.7, 1.6], "fwd": [1, -0.1, -0.5]}}
    yield "all_moving", {**base, "seed": 5, "listener": walk, "people": 4}
    yield "all_raw", {**base, "raw": True, "listener": {"pos": [3.0, 1.6, 0.5], "fwd": [-1, 0, 0]}}
    yield "front_broken", {**base, "seed": 2, "panes_broken": [0, 1, 2, 3, 9], "listener": {"pos": [-5.2, 1.6, 1.5], "fwd": [-1, 0, 0]}}
    yield "ear_past_the_wall", {**base, "seed": 3, "listener": {"pos": [-9.0, 1.6, 1.5], "fwd": [1, 0, 0]}}
    yield "slower_and_slower", {**base, "duration": 7.0, "seed": 4, "scale": [[0, 1], [0.5, 0.3], [1.2, 0.05], [3.0, 0.01], [5.0, 0.5], [6.0, 1]], "listener": {"pos": [-1.5, 1.7, 1.6], "fwd": [1, -0.1, -0.5]}}
    yield "built_in_room", {**{k: v for k, v in base.items() if k != "room"}, "rate": 44100, "listener": {"pos": [0, 1.7, 0], "fwd": [0, 0, 1]}}


def main():
    old, new, more = sys.argv[1], sys.argv[2], sys.argv[3:]
    with tempfile.TemporaryDirectory() as d:
        files = []
        for name, doc in scores():
            files.append(os.path.join(d, name + ".json"))
            json.dump(doc, open(files[-1], "w"))
        for folder in more:
            files += [os.path.join(folder, f) for f in sorted(os.listdir(folder)) if f.endswith(".json")]
        bad = 0
        for f in files:
            sums = []
            for tool in (old, new):
                out = os.path.join(d, "x.wav")
                subprocess.run([tool, f, out], check=True, stderr=subprocess.DEVNULL)
                sums.append(hashlib.md5(open(out, "rb").read()).hexdigest())
            bad += sums[0] != sums[1]
            print(f"{'same     ' if sums[0] == sums[1] else 'DIFFERENT'} {sums[0]} {sums[1]} {os.path.basename(f)}")
    print("every file the same" if not bad else f"{bad} files differ")
    sys.exit(bad > 0)


if __name__ == "__main__":
    main()
