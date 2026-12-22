"""Noise on arrays of 3D points, and small helpers for masks."""
import numpy as np

_CUBE = {}
# Turn between octaves, so no octave lines up with the last one's lattice.
_TURN = np.array([[0.36, 0.48, -0.80], [-0.80, 0.60, 0.0], [0.48, 0.64, 0.60]], np.float32)


def _cube(seed):
    if seed not in _CUBE:
        _CUBE[seed] = np.random.default_rng(seed).random((64, 64, 64), np.float32)
    return _CUBE[seed]


def value(p, seed=0):
    """Smooth noise 0..1 with one feature per unit. `p` is n x 3."""
    p = np.asarray(p, np.float32)
    c = _cube(seed).ravel()
    i = np.floor(p).astype(np.int32)
    f = p - i
    f = f * f * f * (f * (f * 6 - 15) + 10)
    i &= 63
    j = (i + 1) & 63
    x0, y0, z0 = i[:, 0] << 12, i[:, 1] << 6, i[:, 2]
    x1, y1, z1 = j[:, 0] << 12, j[:, 1] << 6, j[:, 2]
    fx, fy, fz = f[:, 0], f[:, 1], f[:, 2]

    def edge(a):
        return c[a + z0] * (1 - fz) + c[a + z1] * fz

    lo = edge(x0 | y0) * (1 - fy) + edge(x0 | y1) * fy
    hi = edge(x1 | y0) * (1 - fy) + edge(x1 | y1) * fy
    return lo * (1 - fx) + hi * fx


def held(size, grain):
    """How much of a pattern whose features are `size` wide a texture with texels of `grain` can hold, 0..1.
    What is finer than a texel turns into broken dashes and specks, so it has to fade to its mean instead."""
    return step(1.0, 2.0, size / np.maximum(grain, 1e-9))


def fbm(p, octaves=4, seed=0, grain=0.0):
    """Sum of octaves, mean 0.5, almost all of it between 0.25 and 0.75. `grain` is the size of a texel in the units of `p`."""
    p = np.asarray(p, np.float32) @ _TURN
    out, amp, total = 0.0, 1.0, 0.0
    for o in range(octaves):
        out = out + amp * (0.5 + held(2.03 ** -o, grain) * (value(p, seed + o) - 0.5))
        total += amp
        amp *= 0.55
        p = (p @ _TURN) * 2.03 + 17.3
    return out / total


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def bump(x, mid, width):
    return np.exp(-(((x - mid) / width) ** 2))


def mix(a, b, t):
    t = np.asarray(t)
    if np.ndim(b) == 1 and np.size(b) == 3 and t.ndim == 1:
        t = t[:, None]
    elif np.ndim(a) == 2 and t.ndim == 1:
        t = t[:, None]
    return a * (1 - t) + np.asarray(b, np.float32) * t


def frame_of(along):
    a = np.asarray(along, np.float32)
    a = a / np.linalg.norm(a)
    u = np.cross(a, [0.31, 0.87, 0.38])
    u /= np.linalg.norm(u)
    return a, u.astype(np.float32), np.cross(a, u).astype(np.float32)


def hairlines(p, n, along, seed, spacing=1.2, length=26.0, slope=0.06, keep=0.7, width=0.05, bend=0.0, grain=0.0):
    """Scratches laid one by one on a surface with normals `n`, roughly along a direction: 0 clean, 1 in a
    scratch. Lanes are `spacing` mm apart and `keep` of their places stay empty. One finer than a texel is
    drawn a texel wide and as much fainter."""
    a, u, v = frame_of(along)
    dice = _cube(seed).ravel()
    s, side = p @ a, np.abs(n @ u) < np.abs(n @ v)
    c = np.where(side, p @ u, p @ v)
    home = np.floor(c / spacing).astype(np.int64)
    out = np.zeros(len(p), np.float32)
    for k in (-1, 0, 1):
        lane = home + k
        roll = lambda j, cell=0: dice[(lane * 7919 + cell * 104729 + side * 31337 + j * 15485863) & 262143]
        period = 1.5 * length
        t = s + roll(0) * period
        cell = np.floor(t / period).astype(np.int64)
        half = 0.5 * length * (0.15 + 0.85 * roll(1, cell) ** 2)
        x = t - (cell + 0.5 + 0.3 * (roll(2, cell) - 0.5)) * period
        y = c - (lane + roll(3, cell)) * spacing - 2 * slope * (roll(4, cell) - 0.5) * x - bend * (roll(5, cell) - 0.5) * x * x
        w = width * (0.6 + 0.8 * roll(6, cell))
        fine, w = w, np.maximum(w, 0.9 * grain)
        line = fine / w * (1 - step(0.35 * w, w, np.abs(y))) * (1 - step(0.5, 1.0, np.abs(x) / half)) * (0.3 + 0.7 * roll(7, cell))
        out = np.maximum(out, np.where(roll(8, cell) > keep, line, 0))
    return out


def streaks(p, along, seed, across=1.5, length=40.0, grain=0.0):
    """Uneven rubbing along a direction, 0..1, finer and finer bands, `across` of the broadest to a mm."""
    a, u, v = frame_of(along)
    out, amp, total = 0.0, 1.0, 0.0
    for o in range(4):
        q = np.column_stack([p @ a / length * 1.3 ** o, p @ u * across * 2.1 ** o, p @ v * across * 2.1 ** o])
        out = out + amp * (0.5 + held(1 / (across * 2.1 ** o), grain) * (value(q + 7.7 * o, seed + o) - 0.5))
        total += amp
        amp *= 0.62
    return out / total
