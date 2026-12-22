"""Motion capture (100STYLE, CC-BY 4.0, Ian Mason) to discriminator frames. Training data only; nothing here ships."""
import ctypes, glob, json, struct, sys, numpy as np

NAMES = ['thigh_l', 'thigh_r', 'calf_l', 'calf_r', 'foot_l', 'foot_r', 'ball_l', 'ball_r', 'upperarm_l', 'upperarm_r', 'lowerarm_l', 'lowerarm_r', 'hand_l', 'hand_r', 'Head']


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


def points(path, dt=0.02):
    j, b = load(path)
    a = j['animations'][0]
    nodes = j['nodes']
    end = max(j['accessors'][s['input']]['max'][0] for s in a['samplers'])
    at = np.arange(0, end, dt)
    tr, ro = {}, {}
    for c in a['channels']:
        s = a['samplers'][c['sampler']]
        t, v = accessor(j, b, s['input'])[:, 0], accessor(j, b, s['output'])
        k = c['target']['path']
        if k == 'rotation': ro[c['target']['node']] = resample(t, v, at, True)
        if k == 'translation': tr[c['target']['node']] = resample(t, v, at, False)
    parent = {k: i for i, n in enumerate(nodes) for k in n.get('children', [])}
    memo = {}

    def world(i):
        if i in memo: return memo[i]
        n = nodes[i]
        p = tr.get(i, np.tile(np.array(n.get('translation', [0, 0, 0]), float), (len(at), 1)))
        q = ro.get(i, np.tile(np.array(n.get('rotation', [0, 0, 0, 1]), float), (len(at), 1)))
        if i in parent:
            pp, pq = world(parent[i])
            p, q = pp + rot(pq, p), quat_mul(pq, q)
        memo[i] = (p, q)
        return memo[i]
    idx = {n.get('name'): i for i, n in enumerate(nodes)}
    return np.stack([world(idx[n])[0] for n in NAMES], 1)


def frames(lib, pts):
    pts = pts.copy()
    leg = np.linalg.norm(pts[:, 0] - pts[:, 2], axis=-1).mean() + np.linalg.norm(pts[:, 2] - pts[:, 4], axis=-1).mean() + 0.057
    pts = np.ascontiguousarray(pts)
    out = np.zeros((len(pts), 47), np.float32)
    lib.amp_from_points(pts.ctypes.data_as(ctypes.c_void_p), ctypes.c_size_t(len(pts)), ctypes.c_double(leg), out.ctypes.data_as(ctypes.c_void_p))
    return out, leg


# The capture skeleton's joints sit differently inside the body than ours. Feet, trunk and neck are
# shifted so that quiet standing reads the same in both.
OURS = {4: [0.0, -0.38, 0.92], 5: [0.0, -0.38, 0.92], 10: [0.0, 1.0, -0.03], 11: [0.0, 0.985, 0.14]}


def dataset(lib, folder='/tmp/dl/mocap', skip=()):
    idle, _ = frames(lib, points(f'{folder}/Neutral_ID.glb'))
    shift = {i: np.array(v) - idle[:, 3 * i:3 * i + 3].mean(0) for i, v in OURS.items()}
    out = {}
    for f in sorted(glob.glob(folder + '/*.glb')):
        name = f.split('/')[-1][:-4]
        if name in skip: continue
        o, _ = frames(lib, points(f))
        for i, d in shift.items():
            v = o[:, 3 * i:3 * i + 3] + d
            o[:, 3 * i:3 * i + 3] = v / np.linalg.norm(v, axis=1, keepdims=True)
        out[name] = np.concatenate([o[3:-2], o[5:]], 1)
    return out


if __name__ == '__main__':
    lib = ctypes.CDLL('/home/user/physics-game-v4/sim/target/release/libsim.so')
    np.set_printoptions(precision=2, suppress=True, linewidth=170)
    for f in sorted(glob.glob('/tmp/dl/mocap/*.glb')):
        p = points(f)
        o, leg = frames(lib, p)
        v = np.linalg.norm(np.diff((p[:, 0] + p[:, 1]) / 2, axis=0)[:, [0, 2]], axis=1) / 0.02
        print(f.split('/')[-1], p.shape, 'leg %.3f' % leg, 'low ankle %.3f ball %.3f' % (p[:, 4:6, 1].min(), p[:, 6:8, 1].min()), 'speed', np.percentile(v, [5, 50, 95]), 'h', o[:, 42].mean())
        if 'Neutral_ID' in f:
            print(o.mean(0).reshape(-1)[:42].reshape(14, 3), o.mean(0)[42:])
