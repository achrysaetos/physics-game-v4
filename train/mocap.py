"""Reads motion capture in glTF files (100STYLE, CC-BY 4.0, Ian Mason; CMU). Training data only; nothing here ships."""
import json, struct, numpy as np


def load(path):
    b = open(path, 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    return json.loads(b[20:20 + n]), b[28 + n:]


def accessor(j, b, i):
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    k = {'SCALAR': 1, 'VEC3': 3, 'VEC4': 4}[a['type']]
    off = v.get('byteOffset', 0) + a.get('byteOffset', 0)
    return np.frombuffer(b, np.float32, a['count'] * k, off).reshape(a['count'], k).astype(np.float64)


def quat_mul(a, b):
    ax, ay, az, aw = np.moveaxis(a, -1, 0)
    bx, by, bz, bw = np.moveaxis(b, -1, 0)
    return np.stack([aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz], -1)


def rot(q, v):
    u = q[..., :3]
    t = 2 * np.cross(u, v)
    return v + q[..., 3:] * t + np.cross(u, t)


def resample(t, v, at, quat):
    i = np.clip(np.searchsorted(t, at) - 1, 0, len(t) - 2)
    f = ((at - t[i]) / (t[i + 1] - t[i]))[:, None].clip(0, 1)
    a, b = v[i], v[i + 1].copy()
    if quat:
        b *= np.sign((a * b).sum(-1, keepdims=True) + 1e-12)
    o = a + (b - a) * f
    return o / np.linalg.norm(o, axis=-1, keepdims=True) if quat else o
