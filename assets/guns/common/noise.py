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


def fbm(p, octaves=4, seed=0):
    """Sum of octaves, mean 0.5, almost all of it between 0.25 and 0.75."""
    p = np.asarray(p, np.float32) @ _TURN
    out, amp, total = 0.0, 1.0, 0.0
    for o in range(octaves):
        out = out + amp * value(p, seed + o)
        total += amp
        amp *= 0.55
        p = (p @ _TURN) * 2.03 + 17.3
    return out / total


def grain(n, seed):
    """White noise per texel, -1..1."""
    return np.random.default_rng(seed).random(n, np.float32) * 2 - 1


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


def hairlines(p, along, seed, spacing=1.2, length=26.0, wander=0.5, keep=0.7, width=0.05):
    """Fine scratches roughly along a direction, `width` mm across: 0 clean, 1 in a scratch."""
    a, u, v = frame_of(along)
    q = np.column_stack([p @ a / length, p @ u / spacing, p @ v / spacing]).astype(np.float32)
    q[:, 1:] += wander * (value(np.column_stack([q[:, 0] * 2.3, q[:, 1] * 0.12, q[:, 2] * 0.12]), seed + 5)[:, None] - 0.5)
    n = value(q, seed)
    # The noise climbs about one unit over a spacing, so this is close to the distance in mm.
    line = 1 - step(0.4 * width, width, np.abs(n - 0.5) * spacing)
    return line * step(keep, keep + 0.12, value(q * [1.7, 0.6, 0.6] + 9.1, seed + 9))


def streaks(p, along, seed, across=1.5, length=40.0):
    """Uneven rubbing along a direction, 0..1, finer and finer bands."""
    a, u, v = frame_of(along)
    out, amp, total = 0.0, 1.0, 0.0
    for o in range(4):
        q = np.column_stack([p @ a / length * 1.3 ** o, p @ u * across * 2.1 ** o, p @ v * across * 2.1 ** o])
        out = out + amp * value(q + 7.7 * o, seed + o)
        total += amp
        amp *= 0.62
    return out / total
