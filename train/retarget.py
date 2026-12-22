"""Motion capture clips (CMU, free; 100STYLE, CC-BY 4.0) to the 22-segment skeleton. Training data only; nothing here ships.

python retarget.py OUT.npz: for every clip an (n, 70) array at 60 Hz: root position 3, root rotation 4 (x, y, z, w),
joint coordinates 21 x 3 (flexion, side, twist)."""
import glob, json, os, subprocess, sys
import numpy as np
from scipy.ndimage import gaussian_filter1d
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mocap import load, accessor, quat_mul, rot, resample

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FPS = 60
SEG = ['pelvis', 'abdomen', 'thorax', 'chest', 'neck', 'head', 'clav_l', 'uarm_l', 'farm_l', 'hand_l', 'clav_r', 'uarm_r', 'farm_r', 'hand_r',
       'thigh_l', 'shank_l', 'foot_l', 'toes_l', 'thigh_r', 'shank_r', 'foot_r', 'toes_r']
side = lambda f: [f(s) for s in ('l', 'r')]
CMU = dict(pelvis='root', abdomen='lowerback', thorax='upperback', chest='thorax', neck='upperneck', head='head')
STYLE = dict(pelvis='pelvis', abdomen='spine_01', thorax='spine_02', chest='spine_03', neck='neck_01', head='Head')
CMU_LIMB = dict(elbow=('{}radius', ''), clav=('{}clavicle', '{}humerus'), uarm=('{}humerus', '{}radius'), farm=('{}wrist', '{}hand'), hand=('{}hand', '{}fingers'),
                thigh=('{}femur', '{}tibia'), shank=('{}tibia', '{}foot'), foot=('{}foot', '{}toes'), toes=('{}toes', '{}toes_end'))
STYLE_LIMB = dict(clav=('clavicle_{}', 'upperarm_{}'), uarm=('upperarm_{}', 'lowerarm_{}'), farm=('lowerarm_{}', 'hand_{}'), hand=('hand_{}', 'middle_01_{}'),
                  thigh=('thigh_{}', 'calf_{}'), shank=('calf_{}', 'foot_{}'), foot=('foot_{}', 'ball_{}'), toes=('ball_{}', 'ball_leaf_{}'))
conj = lambda q: q * np.array([-1, -1, -1, 1.0])
unit = lambda v: v / np.linalg.norm(v, axis=-1, keepdims=True)


def between(a, b):
    """Shortest rotation taking direction a to b."""
    a, b = unit(a), unit(b)
    return unit(np.r_[np.cross(a, b), 1 + a @ b])


def coords(q):
    q = q * np.where(q[..., 3:] < 0, -1, 1)
    n = np.hypot(q[..., 2], q[..., 3])
    z = np.zeros_like(n)
    t = np.stack([z, z, q[..., 2] / n, q[..., 3] / n], -1)
    s = quat_mul(q, conj(t))
    m = np.linalg.norm(s[..., :3], axis=-1)
    k = np.where(m > 1e-7, 2 * np.arctan2(m, s[..., 3]) / np.maximum(m, 1e-9), 2.0)
    return np.stack([s[..., 0] * k, s[..., 1] * k, 2 * np.arctan2(q[..., 2], q[..., 3])], -1)


def qexp(r):
    t = np.linalg.norm(r, axis=-1, keepdims=True)
    return np.concatenate([r * np.where(t > 1e-6, np.sin(t / 2) / np.maximum(t, 1e-9), 0.5), np.cos(t / 2)], -1)


def uncoords(c):
    z = np.zeros_like(c[..., :1])
    return quat_mul(qexp(np.concatenate([c[..., :2], z], -1)), qexp(np.concatenate([z, z, c[..., 2:]], -1)))


class Skeleton:
    def __init__(self, who='p01'):
        exe = ROOT + '/sim/target/quick/examples/skeleton'
        d = json.loads(subprocess.check_output([exe, who]))
        g = lambda k: np.array([s[k] for s in d['segments']], float)
        self.parent, self.joint, self.tip, self.frame, self.lo, self.hi = np.array([s['parent'] for s in d['segments']]), g('joint'), g('tip'), g('frame'), g('lo'), g('hi')
        self.hull = [np.array(s['hull']) for s in d['segments']]
        self.leg = self.joint[14, 1]

    def pose(self, root, q0, c):
        """World rotation and joint position of every segment. c is (n, 21, 3)."""
        n = len(c)
        q, x = np.zeros((n, 22, 4)), np.zeros((n, 22, 3))
        q[:, 0], x[:, 0] = q0, root
        for s in range(1, 22):
            p, f = self.parent[s], np.broadcast_to(self.frame[s], (n, 4))
            q[:, s] = quat_mul(quat_mul(quat_mul(q[:, p], f), uncoords(c[:, s - 1])), conj(f))
            x[:, s] = x[:, p] + rot(q[:, p], np.broadcast_to(self.joint[s] - self.joint[p], (n, 3)))
        return x, q

    def lowest(self, x, q):
        low = np.full(len(x), 1e9)
        for s in range(22):
            h = self.hull[s] - self.joint[s]
            y = (x[:, None, s] + rot(np.repeat(q[:, None, s], len(h), 1), np.broadcast_to(h, (len(x), *h.shape))))[..., 1]
            low = np.minimum(low, y.min(1))
        return low


def world(j, b, at):
    a, nodes = j['animations'][0], j['nodes']
    parent = {k: i for i, n in enumerate(nodes) for k in n.get('children', [])}
    tr, ro = {}, {}
    for c in a['channels']:
        s = a['samplers'][c['sampler']]
        t, v, k, n = accessor(j, b, s['input'])[:, 0], accessor(j, b, s['output']), c['target']['path'], c['target']['node']
        if k == 'rotation': ro[n] = resample(t, v, at, True) if len(t) > 1 else np.repeat(v[:1], len(at), 0)
        if k == 'translation': tr[n] = resample(t, v, at, False) if len(t) > 1 else np.repeat(v[:1], len(at), 0)

    def walk(moving):
        memo = {}

        def go(i):
            if i in memo: return memo[i]
            n, m = nodes[i], len(at) if moving else 1
            p = tr[i] if moving and i in tr else np.tile(np.array(n.get('translation', [0, 0, 0]), float), (m, 1))
            q = ro[i] if moving and i in ro else np.tile(np.array(n.get('rotation', [0, 0, 0, 1]), float), (m, 1))
            if i in parent:
                pp, pq = go(parent[i])
                p, q = pp + rot(pq, p), quat_mul(pq, q)
            memo[i] = (p, q)
            return memo[i]
        return go
    return walk(True), walk(False), {n.get('name'): i for i, n in enumerate(nodes)}


def raw(path, sk):
    """Segment rotations from rest, before any calibration, and the root path in our size."""
    j, b = load(path)
    end = max(j['accessors'][s['input']]['max'][0] for s in j['animations'][0]['samplers'])
    cmu = any(n.get('name') == 'lfemur' for n in j['nodes'])
    # The first frames of the CMU clips are a calibration pose.
    at = np.arange(0.07 if cmu else 0, end, 1 / FPS)
    live, rest, idx = world(j, b, at)
    trunk, limb = (CMU, CMU_LIMB) if cmu else (STYLE, STYLE_LIMB)
    q = np.zeros((len(at), 22, 4))
    for s, name in enumerate(SEG):
        if name in trunk:
            i, fix = idx[trunk[name]], np.array([0, 0, 0, 1.0])
        else:
            k, lr = name.split('_')
            a, z = (idx[x.format(lr)] for x in limb[k])
            i = a
            fix = between(sk.tip[s] - sk.joint[s], rest(z)[0][0] - rest(a)[0][0]) if k != 'clav' else np.array([0, 0, 0, 1.0])
        q[:, s] = quat_mul(quat_mul(live(i)[1], np.broadcast_to(conj(rest(i)[1]), (len(at), 4))), np.broadcast_to(fix, (len(at), 4)))
    hip, knee, ankle = [[live(idx[limb[k][0].format(s)])[0] for s in 'lr'] for k in ('thigh', 'shank', 'foot')]
    l = lambda a, b: np.linalg.norm(a[0] - b[0], axis=-1).mean()
    ours = np.linalg.norm(sk.tip[14] - sk.joint[14]) + np.linalg.norm(sk.tip[15] - sk.joint[15])
    root = (hip[0] + hip[1]) / 2 * (ours / (l(hip, knee) + l(knee, ankle)))
    pts = [[live(idx[limb[k][0].format(s)])[0] for k in ('uarm', 'elbow' if cmu else 'farm', 'farm' if cmu else 'hand')] for s in 'lr']
    arms = [(unit(e - s_), unit(w - e)) for s_, e, w in pts]
    return root, q, cmu, arms


def reach(sk, s, up, lower, girdle, twist0):
    """Shoulder and elbow coordinates that point the upper arm and forearm the way the capture did."""
    n = len(up)
    f, g = (np.broadcast_to(sk.frame[k], (n, 4)) for k in (s, s + 1))
    du, df = (np.broadcast_to(unit(sk.tip[k] - sk.joint[k]), (n, 3)) for k in (s, s + 1))
    tu, tf = rot(conj(girdle), up), rot(conj(girdle), lower)

    def err(x):
        qu = quat_mul(quat_mul(f, uncoords(x[:, :3])), conj(f))
        e = np.concatenate([x[:, 3:], np.zeros((n, 2))], 1)
        qf = quat_mul(qu, quat_mul(quat_mul(g, uncoords(e)), conj(g)))
        return np.concatenate([rot(qu, du) - tu, rot(qf, df) - tf, 0.06 * (x[:, 2:3] - twist0)], 1)
    x = np.tile([0.07, -0.6, twist0, 0.3], (n, 1))
    lo, hi = np.r_[sk.lo[s], sk.lo[s + 1, 0]], np.r_[sk.hi[s], sk.hi[s + 1, 0]]
    for _ in range(14):
        r = err(x)
        J = np.stack([(err(x + 1e-4 * np.eye(4)[k]) - r) / 1e-4 for k in range(4)], -1)
        A = np.einsum('nki,nkj->nij', J, J) + 1e-3 * np.eye(4)
        d = np.linalg.solve(A, np.einsum('nki,nk->ni', J, r)[..., None])[..., 0]
        x = np.clip(x - np.clip(d, -0.4, 0.4), lo * 0.97, hi * 0.97)
    return x


def relative(sk, s, qp, qs):
    f = np.broadcast_to(sk.frame[s], qp.shape)
    return coords(unit(quat_mul(quat_mul(conj(f), quat_mul(conj(qp), qs)), f)))


def chain(sk, s, qp, c):
    f = np.broadcast_to(sk.frame[s], qp.shape)
    return quat_mul(quat_mul(quat_mul(qp, f), uncoords(c)), conj(f))


def fit(root, q, arms, sk, shift, tilt=0.0, limit=True):
    """Joint coordinates inside the joint ranges, children correcting for what their parents could not do."""
    n = len(q)
    # The capture as it would be if its quiet standing were ours.
    cal = q.copy()
    cal[:, 0] = quat_mul(q[:, 0], np.broadcast_to(qexp(np.array([-tilt, 0, 0])), (n, 4)))
    for s in range(1, 22): cal[:, s] = chain(sk, s, cal[:, sk.parent[s]], relative(sk, s, q[:, sk.parent[s]], q[:, s]) + shift[s - 1])
    out, c = np.zeros((n, 22, 4)), np.zeros((n, 21, 3))
    out[:, 0] = cal[:, 0]
    for s in range(1, 22):
        p = sk.parent[s]
        k = relative(sk, s, out[:, p], cal[:, s])
        if s in (7, 11):
            bend = reach(sk, s, *arms[s == 11], out[:, p], NOMINAL['uarm'][2])
            k = bend[:, :3]
        if s in (8, 12): k[:, 0] = bend[:, 3]
        # Hands are poorly captured: keep half of what they do.
        if s in (9, 13): k = NOMINAL['hand'] + 0.5 * (k - NOMINAL['hand'])
        if limit: k = np.clip(k, sk.lo[s] * 0.97, sk.hi[s] * 0.97)
        c[:, s - 1] = k
        out[:, s] = chain(sk, s, out[:, p], k)
    c = gaussian_filter1d(c, 0.6, axis=0)
    hips = lambda x: (x[:, 14] + x[:, 18]) / 2
    x, qq = sk.pose(root, out[:, 0], c)
    root = root + root - hips(x)
    x, qq = sk.pose(root, out[:, 0], c)
    low = sk.lowest(x, qq)
    root[:, 1] -= gaussian_filter1d(low, 2.0)
    return np.concatenate([root, out[:, 0], c.reshape(n, 63)], 1).astype(np.float32)


# How our people stand at ease, radians.
NOMINAL = {k: np.radians(v) for k, v in dict(uarm=(4, -34, -8), farm=(16, 0, 0), hand=(6, 0, 0), thigh=(3.0, 2, 5), shank=(4.5, 0, 0), foot=(1.5, 0, 0), toes=(0, 0, 0), clav=(0, 0, 0)).items()}
STILL = ['137_28', '77_02', '113_21', '111_28', '40_10', '40_11', '141_20']


def main(out):
    sk = Skeleton()
    files = sorted(glob.glob('/tmp/dl/cmu/*.glb')) + sorted(glob.glob('/tmp/dl/mocap/*.glb'))
    clips = {os.path.basename(f)[:-4]: raw(f, sk) for f in files}
    zero = np.zeros((21, 3))
    np.set_printoptions(precision=2, suppress=True, linewidth=160)
    # The two sources place the joints of the trunk, neck and feet differently inside the body: make quiet standing read upright in both.
    shifts = {}
    for cmu, names in ((True, STILL), (False, ['Neutral_ID'])):
        m = np.mean([np.median(fit(*clips[k][:2], clips[k][3], sk, zero, 0.0, False)[:, 7:].reshape(-1, 21, 3), 0) for k in names], 0)
        s = np.zeros((21, 3))
        print('CMU' if cmu else '100STYLE', 'standing coordinates in degrees')
        for i, n in enumerate(SEG[1:]): print(f'{n:8}', np.degrees(m[i]))
        for i in range(5): s[i, 0] = -m[i, 0]
        for k, l in (('thigh', 13), ('shank', 14), ('foot', 15), ('toes', 16), ('clav', 5), ('farm', 7), ('hand', 8)): s[l] = s[l + 4] = NOMINAL[k] - (m[l] + m[l + 4]) / 2
        # Forward lean of the pelvis: how far its up axis points along its own forward axis.
        up = [rot(conj(clips[k][1][:, 0]), np.broadcast_to([0, 1.0, 0], (len(clips[k][1]), 3))) for k in names]
        tilt = np.mean([np.median(np.arctan2(-u[:, 2], u[:, 1])) for u in up])
        print('pelvis tilt', np.degrees(tilt))
        shifts[cmu] = s, tilt
        for k in names[:2]: print(k, np.degrees(np.median(fit(*clips[k][:2], clips[k][3], sk, s, tilt)[:, 7:].reshape(-1, 21, 3), 0))[[5, 6, 7, 8, 13, 14, 15, 16]])
    data = {}
    for k, (root, q, cmu, arms) in clips.items(): data[k] = fit(root, q, arms, sk, *shifts[cmu])
    np.savez_compressed(out, **data)
    print(len(data), 'clips', sum(map(len, data.values())) / FPS / 60, 'minutes')


if __name__ == '__main__': main(sys.argv[1])
