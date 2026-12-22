"""ring.py file.wav…: the ringing partials of a recording: hertz, loss factor, level in dB below the strongest.

After each blow it takes the peaks of a long spectrum and fits an exponential to each one's band. Run it with python -I."""
import sys

import numpy as np
import soundfile as sf
from scipy.signal import butter, find_peaks, hilbert, sosfiltfilt


def onsets(x, sr, count=4, apart=0.06):
    h = np.convolve(np.abs(x), np.ones(48) / 48, "same")
    rise = np.maximum(0, np.diff(np.log(h[::48] + 1e-4 * h.max())))
    rise = rise * h[::48][1:]
    p, _ = find_peaks(rise, distance=max(1, int(apart * sr / 48)))
    p = p[np.argsort(-rise[p])][:count]
    return np.sort(p) * 48


def partials(x, sr, at, length=0.12, skip=0.002, count=10, low=300):
    """Rows of (hz, eta, dB) for the ring that follows sample `at`."""
    s = x[at + int(skip * sr):at + int((skip + length) * sr)]
    if len(s) < 1024:
        return []
    n = 1 << 17
    w = np.exp(-np.linspace(0, 3, len(s)))
    spec = np.abs(np.fft.rfft(s * w, n))
    f = np.fft.rfftfreq(n, 1 / sr)
    db = 20 * np.log10(spec + 1e-12)
    ok = (f > low) & (f < 0.47 * sr)
    gap = int(60 / f[1])
    p, _ = find_peaks(np.where(ok, db, -200), distance=gap, prominence=8)
    p = p[np.argsort(-db[p])][:count]
    out = []
    for i in p:
        band = max(60.0, 0.012 * f[i])
        sos = butter(2, [max(20, f[i] - band), min(0.49 * sr, f[i] + band)], "band", fs=sr, output="sos")
        e = np.abs(hilbert(sosfiltfilt(sos, s)))
        t = np.arange(len(s)) / sr
        a = np.log(e + 1e-9)
        k0 = int(0.003 * sr)
        floor = np.median(e[-len(e) // 6:])
        end = np.argmax(e[k0:] < max(2.5 * floor, e[k0:].max() * 0.03)) + k0
        end = end if end > k0 + int(0.004 * sr) else len(e) - int(0.003 * sr)
        slope = -np.polyfit(t[k0:end], a[k0:end], 1)[0]
        out.append((f[i], max(slope, 0) / (np.pi * f[i]), db[i] - db[p[0]]))
    return out


def load(path):
    x, sr = sf.read(path, always_2d=True)
    return x.mean(1), sr


if __name__ == "__main__":
    for path in sys.argv[1:]:
        x, sr = load(path)
        print(path.split("/")[-1], sr, f"{len(x) / sr:.2f} s")
        for o in onsets(x, sr):
            rows = partials(x, sr, o)
            print(f"  {o / sr:6.3f} s ", "  ".join(f"{f:6.0f}/{1e3 * e:.1f}/{d:.0f}" for f, e, d in rows))
