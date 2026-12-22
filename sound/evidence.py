#!/usr/bin/env python3
"""Shared helpers for the listening evidence: build events, render, measure, draw.

Run with /opt/tr/bin/python. WAVs and pictures go to /tmp/sound.
"""
import json
import math
import os
import subprocess

import numpy as np
from PIL import Image, ImageDraw
from scipy.io import wavfile
from scipy.signal import butter, sosfiltfilt, stft

HERE = os.path.dirname(os.path.abspath(__file__))
TOOL = os.path.join(HERE, "target/release/render_wav")
ROOM = os.path.join(HERE, "../spec/room.json")
OUT = os.environ.get("SOUND_OUT", "/tmp/sound")
G = 9.81
os.makedirs(OUT, exist_ok=True)

SOUNDS = ["sear_break", "hammer_firing_pin", "slide_unlock", "slide_rear_stop", "round_stripped", "round_chamber",
          "slide_battery", "extractor_snap", "case_ejector", "magazine_latch", "magazine_seat", "slide_stop_up",
          "trigger_reset", "pump_rear_stop", "pump_forward_lock", "bolt_rear_stop", "bolt_lock", "buffer"]
S = {n: i for i, n in enumerate(SOUNDS)}

SMALL = {"size": [3, 2.6, 3], "walls": ["plaster", "plaster", "concrete", "drywall", "plaster", "plaster"], "solids": [], "panes": [], "props": []}
OPEN = {"open": True, "size": [200, 50, 200], "solids": [], "panes": [], "props": []}


def ev(kind, t, a=0, b=0, ma="concrete", mb="concrete", at=(0, 1, 0), n=(0, 1, 0), p=(0, 0, 0, 0)):
    return [kind, float(t), a, b, ma, mb, *map(float, at), *map(float, n), *map(float, p)]


def muzzle(t, gun, at, aim):
    """Muzzle pressure, gas mass and speed as published for the three guns."""
    pe, gas, v = {"9mm": (36e6, 0.40e-3, 365.0), "5.56": (72e6, 1.65e-3, 890.0), "12ga": (6.5e6, 1.9e-3, 400.0)}[gun]
    return ev(4, t, 1, 0, "steel", "steel", at, aim, ({"9mm": 0, "5.56": 1, "12ga": 2}[gun], pe, gas, v))


def action(t, gun, at, rng):
    """The mechanism's own contacts around one shot, in the order the parts meet."""
    def part(dt, name, e, v):
        return ev(5, t + dt * rng.uniform(0.97, 1.03), 9, 0, "steel", "steel", at, (0, 0, 0), (0, e * rng.uniform(0.9, 1.1), v * rng.uniform(0.95, 1.05), S[name]))
    if gun == "9mm":
        return [part(-0.0046, "sear_break", 0.004, 0.4), part(-0.0011, "hammer_firing_pin", 0.38, 4.2), part(0.0018, "slide_unlock", 0.25, 2.0),
                part(0.0095, "slide_rear_stop", 1.7, 3.6), part(0.0112, "case_ejector", 0.03, 3.0), part(0.021, "round_stripped", 0.12, 1.4),
                part(0.029, "round_chamber", 0.10, 1.6), part(0.0325, "slide_battery", 0.75, 2.3), part(0.145, "trigger_reset", 0.006, 0.3)]
    if gun == "5.56":
        return [part(-0.004, "sear_break", 0.004, 0.4), part(-0.0009, "hammer_firing_pin", 0.6, 5.0), part(0.0022, "bolt_lock", 0.8, 4.0),
                part(0.019, "bolt_rear_stop", 3.5, 5.0), part(0.020, "buffer", 1.0, 2.0), part(0.041, "round_stripped", 0.2, 2.0), part(0.064, "bolt_lock", 2.4, 3.4)]
    return [part(-0.004, "sear_break", 0.004, 0.4), part(-0.0012, "hammer_firing_pin", 0.5, 4.0),
            part(0.42, "pump_rear_stop", 2.2, 2.6), part(0.43, "case_ejector", 0.05, 2.5), part(0.60, "round_chamber", 0.3, 1.5), part(0.63, "pump_forward_lock", 2.4, 2.4)]


def drop(t, body, mat, mass, floor, at, h, e=0.55, along=None, ident=100, rng=None, stop=0.12, spin=1.0):
    """A thing falling from h and bouncing to rest, as the solver would report it."""
    rng = rng or np.random.default_rng(1)
    out = []
    v = math.sqrt(2 * G * h)
    t = t + v / G
    x, z = at[0], at[2]
    while v > stop:
        kick = e * rng.uniform(0.55, 1.25)
        for k in range(1 + (rng.random() < 0.6) * int(spin)):
            share = 1.0 if k == 0 else rng.uniform(0.2, 0.6)
            out.append(ev(1, t + 0.003 * k * rng.uniform(0.4, 1.6), ident, 0, mat, floor, (x, at[1], z), (0, 1, 0), (mass * v * (1 + kick) * share, v * share, mass, rng.uniform(-1, 1) if along is None else along)))
        v *= kick
        t += 2 * v / G
        x += rng.uniform(-0.02, 0.08) * v
        z += rng.uniform(-0.05, 0.05) * v
    return out, t, (x, at[1], z)


def roll(t, mat, mass, floor, at, speed, radius, ident, decel=0.35):
    out = []
    v, x = speed, at[0]
    while v > 0.02:
        out.append(ev(3, t, ident, 0, mat, floor, (x, at[1], at[2]), (0, 1, 0), (mass * G, v, radius, 1 / 240)))
        t += 1 / 240
        x += v / 240
        v -= decel / 240
    return out, t


def render(name, events, duration, listener=((-1.5, 1.7, 1.6), (1, -0.15, -0.5)), room=ROOM, keep=True, **extra):
    doc = {"duration": duration, "room": room, "listener": {"pos": listener[0], "fwd": listener[1], "up": [0, 1, 0]},
           "gun_sounds": SOUNDS, "events": sorted(events, key=lambda e: e[1]), **extra}
    j, w = f"{OUT}/{name}.json", f"{OUT}/{name}.wav"
    with open(j, "w") as f:
        json.dump(doc, f)
    r = subprocess.run([TOOL, j, w], capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr)
    sr, x = wavfile.read(w)
    if not keep:
        os.remove(j), os.remove(w)
    return sr, x.astype(np.float64)


def db(x):
    return 20 * np.log10(np.maximum(np.abs(x), 1e-12))


def onset(x, sr, below=20.0):
    e = np.abs(x).max(1) if x.ndim > 1 else np.abs(x)
    return int(np.argmax(e > e.max() * 10 ** (-below / 20)))


def spectrum(x, sr):
    x = x.mean(1) if x.ndim > 1 else x
    X = np.abs(np.fft.rfft(x)) ** 2
    return np.fft.rfftfreq(len(x), 1 / sr), X


def centroid(x, sr, lo=40, hi=20000):
    f, X = spectrum(x, sr)
    m = (f >= lo) & (f <= hi)
    return float((f[m] * X[m]).sum() / X[m].sum())


BANDS = [(40, 150), (150, 400), (400, 1000), (1000, 3000), (3000, 8000), (8000, 20000)]


def shares(x, sr):
    f, X = spectrum(x, sr)
    t = X[(f >= 40) & (f <= 20000)].sum()
    return [10 * math.log10(X[(f >= a) & (f < b)].sum() / t + 1e-12) for a, b in BANDS]


def crest(x):
    return float(db(np.abs(x).max()) - db(np.sqrt((x ** 2).mean())))


def loudness(x, sr):
    """Peak short-term level (50 ms) after K-weighting, about LUFS momentary."""
    sos = butter(2, 90 / (sr / 2), "high", output="sos")
    y = sosfiltfilt(sos, x, axis=0)
    hi = sosfiltfilt(butter(1, 1700 / (sr / 2), "high", output="sos"), y, axis=0)
    y = y + 0.58 * hi
    n = int(0.05 * sr)
    p = (y ** 2).sum(1) if y.ndim > 1 else y ** 2
    c = np.cumsum(np.concatenate([[0], p]))
    return float(10 * np.log10(((c[n:] - c[:-n]) / n).max() + 1e-15) - 0.7)


def decay(x, sr, f, lo=-5, hi=-25):
    """Schroeder decay time in an octave band, from the backward integral."""
    x = x.mean(1) if x.ndim > 1 else x
    y = sosfiltfilt(butter(3, [f / 1.414 / (sr / 2), min(f * 1.414 / (sr / 2), 0.95)], "band", output="sos"), x)
    e = np.cumsum(y[::-1] ** 2)[::-1]
    d = 10 * np.log10(e / e[0] + 1e-15)
    a, b = np.argmax(d < lo), np.argmax(d < hi)
    if b <= a:
        return float("nan")
    k = np.polyfit(np.arange(a, b) / sr, d[a:b], 1)[0]
    return -60 / k


def heat(v):
    v = np.clip(v, 0, 1)
    stops = np.array([[12, 14, 22], [44, 38, 92], [128, 44, 110], [214, 78, 72], [250, 168, 60], [252, 246, 190]], float)
    p = v * (len(stops) - 1)
    i = np.minimum(p.astype(int), len(stops) - 2)
    return (stops[i] + (stops[i + 1] - stops[i]) * (p - i)[..., None]).astype(np.uint8)


def picture(name, rows, sr, floor=-85, width=1500, window=None):
    """One strip per (label, stereo): waveform above, log-frequency spectrogram below."""
    H, W0 = 150, 70
    hs = 50
    img = Image.new("RGB", (width + W0 + 10, len(rows) * (H + hs + 26) + 6), (24, 24, 28))
    d = ImageDraw.Draw(img)
    y0 = 4
    for label, x in rows:
        m = x.mean(1) if x.ndim > 1 else x
        T = len(m) / sr
        d.text((W0, y0), f"{label}    peak {db(np.abs(x).max()):.1f} dBFS, {T:.2f} s", fill=(230, 230, 230))
        y = y0 + 14
        idx = np.linspace(0, len(m), width + 1).astype(int)
        for c in range(width):
            s = m[idx[c]:max(idx[c] + 1, idx[c + 1])]
            a, b = s.max(), s.min()
            d.line([(W0 + c, y + hs / 2 - a * hs / 2), (W0 + c, y + hs / 2 - b * hs / 2)], fill=(120, 190, 240))
        y += hs + 2
        n = window or (512 if T < 1.2 else 1024)
        n = min(n, len(m) // 2)
        f, t, Z = stft(m, sr, nperseg=n, noverlap=n - max(1, min(n // 4, len(m) // width)), padded=True)
        P = db(np.abs(Z))
        fq = np.geomspace(60, min(20000, sr / 2), H)[::-1]
        fi = np.clip(np.searchsorted(f, fq), 1, len(f) - 1)
        w = np.clip((fq - f[fi - 1]) / (f[fi] - f[fi - 1]), 0, 1)
        ti = np.clip((np.arange(width) / width * len(t)).astype(int), 0, len(t) - 1)
        Q = P[fi - 1][:, ti] * (1 - w[:, None]) + P[fi][:, ti] * w[:, None]
        top = floor + 80
        img.paste(Image.fromarray(heat((Q - floor) / (top - floor))), (W0, y))
        for fr in (100, 300, 1000, 3000, 10000):
            r = int(np.argmin(np.abs(fq - fr)))
            d.text((4, y + r - 5), f"{fr if fr < 1000 else str(fr // 1000) + 'k'} Hz", fill=(200, 200, 200))
            d.line([(W0 - 5, y + r), (W0, y + r)], fill=(200, 200, 200))
        for k in range(1, 10):
            d.line([(W0 + width * k // 10, y + H - 4), (W0 + width * k // 10, y + H)], fill=(255, 255, 255))
        y0 += H + hs + 26
    p = f"{OUT}/{name}.png"
    img.save(p)
    return p
