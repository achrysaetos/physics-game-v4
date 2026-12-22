"""Fits motion clips to our 22 segments: joint coordinates, pelvis path and foot contacts at 50 Hz. Training data only.

python retarget.py SHAPE.json OUT_DIR clip.glb...      (SHAPE.json from `cargo run --example shape`)
Sources: CMU mocap via huggingface codepawl/cmu-mocap-glb, and 100STYLE (CC-BY 4.0, Ian Mason) via codepawl/100style-glb.
"""
import json, os, sys
import numpy as np
import torch
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
from mocap import load, accessor, resample, rot, quat_mul

FPS = 50
CMU = dict(pelvis='root', abdomen='lowerback', thorax='upperback', chest='thorax', neck='lowerneck', head='head',
           clav='{}clavicle', uarm='{}humerus', farm='{}radius', hand='{}wrist', thigh='{}femur', shank='{}tibia', foot='{}foot', toes='{}toes')
STY = dict(pelvis='pelvis', abdomen='spine_01', thorax='spine_02', chest='spine_03', neck='neck_01', head='Head',
           clav='clavicle_{}', uarm='upperarm_{}', farm='lowerarm_{}', hand='hand_{}', thigh='thigh_{}', shank='calf_{}', foot='foot_{}', toes='ball_{}')
# How much each part's direction matters.
WEIGHT = dict(pelvis=2.0, abdomen=0.6, thorax=0.6, chest=2.0, neck=0.4, head=1.0, clav=0.3, uarm=1.5, farm=1.5, hand=0.3, thigh=3.0, shank=3.0, foot=1.0, toes=0.2)


def conj(q): return q * np.array([-1., -1., -1., 1.])


def arc(a, b):
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    q = np.append(np.cross(a, b), 1 + a @ b)
    return q / np.linalg.norm(q)


def world_motion(path, at=None):
    """Global rotation from the rest pose and joint position of every bone, and rest positions."""
    j, b = load(path)
    a, nodes = j['animations'][0], j['nodes']
    end = max(j['accessors'][s['input']]['max'][0] for s in a['samplers'])
    at = np.arange(0, end, 1 / FPS)
    tr, ro = {}, {}
    for c in a['channels']:
        s = a['samplers'][c['sampler']]
        t, v = accessor(j, b, s['input'])[:, 0], accessor(j, b, s['output'])
        k = c['target']['path']
        if k == 'rotation': ro[c['target']['node']] = resample(t, v, at, True)
        if k == 'translation': tr[c['target']['node']] = resample(t, v, at, False)
    parent = {k: i for i, n in enumerate(nodes) for k in n.get('children', [])}

    def chain(i, moving, memo):
        if i in memo: return memo[i]
        n = nodes[i]
        p0, q0 = np.array(n.get('translation', [0, 0, 0]), float)[None], np.array(n.get('rotation', [0, 0, 0, 1]), float)[None]
        p, q = (tr.get(i, p0), ro.get(i, q0)) if moving else (p0, q0)
        if i in parent:
            pp, pq = chain(parent[i], moving, memo)
            p, q = pp + rot(np.broadcast_to(pq, (max(len(pq), len(p)), 4)), p), quat_mul(pq, q)
        memo[i] = (p, q)
        return memo[i]
    move, rest = {}, {}
    for i in range(len(nodes)): chain(i, True, move)
    if 'skins' in j:
        s = j['skins'][0]
        ac = j['accessors'][s['inverseBindMatrices']]
        v = j['bufferViews'][ac['bufferView']]
        m = np.frombuffer(b, np.float32, ac['count'] * 16, v.get('byteOffset', 0) + ac.get('byteOffset', 0)).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float)
        from scipy.spatial.transform import Rotation
        for k, i in enumerate(s['joints']):
            w = np.linalg.inv(m[k])
            rest[i] = (w[:3, 3][None], Rotation.from_matrix(w[:3, :3]).as_quat()[None])
    else:
        for i in range(len(nodes)): chain(i, False, rest)
    out = {}
    for i, n in enumerate(nodes):
        if i not in rest: continue
        p, q = move[i]
        p, q = np.broadcast_to(p, (len(at), 3)), np.broadcast_to(q, (len(at), 4))
        out[n.get('name')] = (p, quat_mul(q, conj(rest[i][1])), rest[i][0][0])
    return out


class Body:
    def __init__(s, path):
        d = json.load(open(path))
        s.names, s.parent, s.act = d['names'], d['parent'], d['act']
        t = lambda x: torch.tensor(x, dtype=torch.float32)
        s.off, s.f, s.lo, s.hi, s.leg = t(d['off']), t(d['f']), t(d['lo']), t(d['hi']), d['leg']
        s.f = s.f / s.f.norm(dim=-1, keepdim=True)
        s.com, s.m = t(d['com']), t(d['m'])
        s.tip = np.array(d['tip'])
        s.aj, s.ak = torch.tensor([a[0] for a in s.act]), torch.tensor([a[1] for a in s.act])
        s.rest_c = t(d['rest_c'])
        # Three low corners of each sole, from the joint: heel, both sides of the ball; toe tips on the toe segment.
        s.sole = []
        for i, seg in enumerate((16, 17, 20, 21)):
            h = np.array(d['hull'][i]) + np.array(d['com'][seg])
            low = h[h[:, 1] < h[:, 1].min() + 0.012]
            pick = [low[low[:, 2].argmin()], low[low[:, 2].argmax()], low[low[:, 0].argmin()], low[low[:, 0].argmax()]]
            s.sole.append((seg, t(np.array(pick))))

    def fk(s, r, q0, c):
        """c: T x 21 x 3 -> origins T x 22 x 3, rotations T x 22 x 4."""
        o, q = [r], [q0]
        for i in range(1, 22):
            p = s.parent[i]
            f = s.f[i - 1]
            cj = c[:, i - 1]
            sw = qexp(torch.cat([cj[:, :2], torch.zeros_like(cj[:, :1])], -1))
            h = cj[:, 2] * 0.5
            z = torch.zeros_like(h)
            tw = torch.stack([z, z, torch.sin(h), torch.cos(h)], -1)
            q.append(tmul(tmul(tmul(tmul(q[p], f.expand_as(sw)), sw), tw), (f * torch.tensor([-1., -1., -1., 1.])).expand_as(sw)))
            o.append(o[p] + trot(q[p], s.off[i].expand_as(r)))
        return torch.stack(o, 1), torch.stack(q, 1)


def qexp(v):
    t = (v * v).sum(-1, keepdim=True).add(1e-12).sqrt()
    return torch.cat([v * torch.sin(t / 2) / t, torch.cos(t / 2)], -1)


def tmul(a, b):
    ax, ay, az, aw = a.unbind(-1)
    bx, by, bz, bw = b.unbind(-1)
    return torch.stack([aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz], -1)


def trot(q, v):
    u = q[..., :3]
    t = 2 * torch.cross(u, v, dim=-1)
    return v + q[..., 3:] * t + torch.cross(u, t, dim=-1)


def swing_twist(q):
    q = q * torch.where(q[..., 3:] < 0, -1.0, 1.0)
    n = (q[..., 2] ** 2 + q[..., 3] ** 2).sqrt().clamp(min=1e-6)
    tz, tw = q[..., 2] / n, q[..., 3] / n
    sx, sy = q[..., 0] * tw - q[..., 1] * tz, q[..., 1] * tw + q[..., 0] * tz
    sn = (sx ** 2 + sy ** 2).sqrt().clamp(min=1e-9)
    a = 2 * torch.atan2(sn, n) / sn
    return torch.stack([sx * a, sy * a, 2 * torch.atan2(q[..., 2], q[..., 3])], -1)


def smooth(x, n=3):
    k = np.ones(2 * n + 1) / (2 * n + 1)
    pad = np.concatenate([np.repeat(x[:1], n, 0), x, np.repeat(x[-1:], n, 0)])
    return np.stack([np.convolve(pad[:, i], k, 'valid') for i in range(x.shape[1])], 1)


def targets(body, path):
    m = world_motion(path)
    cmu = 'root' in m and 'lfemur' in m
    table = CMU if cmu else STY
    bone = {}
    for n in body.names:
        k, side = (n[:-2], n[-1]) if n[-2:] in ('_l', '_r') else (n, '')
        bone[n] = table[k].format(side)
    P = {n: m[bone[n]][0] for n in body.names}
    D = {n: m[bone[n]][1] for n in body.names}
    rest = {n: m[bone[n]][2] for n in body.names}
    T = len(P['pelvis'])
    ends = {f'hand_{s}': m['lfingers' if s == 'l' else 'rfingers'][2] if cmu else m[f'middle_01_{s}'][2] for s in 'lr'}
    # Rotation that takes each of our parts from our rest pose to the capture's, carried down each limb.
    A = {n: np.array([0., 0, 0, 1]) for n in body.names}
    for s in 'lr':
        for chain in (['uarm', 'farm', 'hand'], ['thigh', 'shank']):
            q = np.array([0., 0, 0, 1])
            for k, n in enumerate(chain):
                nn = f'{n}_{s}'
                nxt = f'{(chain + ["foot"] if n in ("thigh", "shank") else chain)[k + 1]}_{s}' if n != 'hand' else None
                to = (rest[nxt] if nxt else ends[nn]) - rest[nn]
                u = body.tip[body.names.index(nn)]
                q = quat_mul(arc(rot(q, u), to), q)
                A[nn] = q
    R = {n: quat_mul(D[n], np.broadcast_to(A[n], (T, 4))) for n in body.names}
    hip = (P['thigh_l'] + P['thigh_r']) / 2
    legm = np.mean([np.linalg.norm(P[f'thigh_{s}'] - P[f'shank_{s}'], axis=1).mean() + np.linalg.norm(P[f'shank_{s}'] - P[f'foot_{s}'], axis=1).mean() for s in 'lr'])
    lego = np.linalg.norm(body.tip[14]) + np.linalg.norm(body.tip[15])
    k = lego / legm
    hip = hip * k
    con = np.zeros((T, 4), bool)
    for i, s in enumerate('lr'):
        for t, n in enumerate(('foot', 'toes')):
            p = smooth(P[f'{n}_{s}'] * k)
            v = np.linalg.norm(np.gradient(p, 1 / FPS, axis=0), axis=1)
            con[:, 2 * i + t] = (v < (0.35 if n == 'foot' else 0.30)) & (p[:, 1] < np.percentile(p[:, 1], 5) + (0.035 if n == 'foot' else 0.03))
        # A planted foot has a flat sole. Whatever tilt remains when heel and ball are both down is how the capture's foot was strapped.
        for n in ('foot', 'toes'):
            both = con[:, 2 * i] & con[:, 2 * i + 1]
            if both.sum() > 10:
                up = rot(conj(R[f'{n}_{s}'][both]), np.broadcast_to(np.array([0., 1, 0]), (both.sum(), 3)))
                up = np.median(up, 0)
                R[f'{n}_{s}'] = quat_mul(R[f'{n}_{s}'], np.broadcast_to(arc(np.array([0., 1, 0]), up), (T, 4)))
    # The head is level on average over a clip; caps sit at different tilts.
    up = rot(conj(R['head']), np.broadcast_to(np.array([0., 1, 0]), (T, 3)))
    u = np.median(up, 0)
    a = np.degrees(np.arccos(np.clip(u[1] / np.linalg.norm(u), -1, 1)))
    if a < 35: R['head'] = quat_mul(R['head'], np.broadcast_to(arc(np.array([0., 1, 0]), u), (T, 4)))
    Rt = np.stack([R[n] for n in body.names], 1)
    ank = np.stack([(P[f'foot_{s}'] * k - hip) for s in 'lr'], 1)
    return torch.tensor(Rt, dtype=torch.float32), torch.tensor(hip, dtype=torch.float32), torch.tensor(ank, dtype=torch.float32), torch.tensor(con)


def fit(body, path, iters=120):
    Rt, hip, ank, con = targets(body, path)
    T = len(Rt)
    # Start: read the joint coordinates straight off the target rotations.
    c0 = torch.zeros(T, 21, 3)
    q = [Rt[:, 0]]
    neg = torch.tensor([-1., -1., -1., 1.])
    lo, hi = body.lo + 0.02, body.hi - 0.02
    mask = torch.zeros(21, 3)
    mask[body.aj, body.ak] = 1
    for i in range(1, 22):
        f = body.f[i - 1].expand(T, 4)
        c = swing_twist(tmul(tmul(q[body.parent[i]], f) * neg, tmul(Rt[:, i], f)))
        c = torch.maximum(torch.minimum(c, hi[i - 1]), lo[i - 1]) * mask[i - 1]
        c0[:, i - 1] = c
        sw = qexp(torch.cat([c[:, :2], torch.zeros(T, 1)], -1))
        tw = qexp(torch.cat([torch.zeros(T, 2), c[:, 2:]], -1))
        q.append(tmul(tmul(tmul(tmul(q[body.parent[i]], f), sw), tw), f * neg))
    ground = lambda o, q: torch.cat([o[:, s, None] + trot(q[:, s, None].expand(-1, 4, -1), p.expand(T, 4, 3)) for s, p in body.sole], 1)
    with torch.no_grad():
        o, qq = body.fk(hip, Rt[:, 0], c0)
        g = ground(o, qq)
        low = g[..., 1].min(1).values
        some = con.any(1)
        hip = hip - torch.tensor([0., 1, 0]) * (low[some].median() if some.any() else low.median())
    c, dr, dq = c0[:, body.aj, body.ak].clone().requires_grad_(), torch.zeros(T, 3, requires_grad=True), torch.zeros(T, 3, requires_grad=True)
    w = torch.tensor([WEIGHT[n[:-2] if n[-2:] in ('_l', '_r') else n] for n in body.names])
    la, ha = lo[body.aj, body.ak], hi[body.aj, body.ak]
    pts = con[:, [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3]].float()
    # A heel point only bears when the heel is down; the ball point belongs to the toes' contact.
    pts[:, 1] = con[:, 1].float(); pts[:, 9] = con[:, 3].float()
    held = pts[1:] * pts[:-1]
    opt = torch.optim.Adam([{'params': [c], 'lr': 0.02}, {'params': [dr], 'lr': 0.01}, {'params': [dq], 'lr': 0.01}])
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, iters, 0.001)

    def pose():
        cc = torch.zeros(T, 21, 3).index_put((torch.arange(T)[:, None], body.aj[None], body.ak[None]), c)
        q0 = tmul(qexp(dq), Rt[:, 0])
        return hip + dr, q0, cc
    for it in range(iters):
        r, q0, cc = pose()
        o, q = body.fk(r, q0, cc)
        g = ground(o, q)
        turn = 1 - (q * Rt).sum(-1) ** 2
        feet = o[:, [16, 20]] - r[:, None]
        acc = lambda x: (x[2:] - 2 * x[1:-1] + x[:-2]).pow(2).sum(-1).mean()
        loss = 4 * (w * turn).sum(1).mean() + 3 * (feet - ank).pow(2).sum(-1).mean() + 2 * dr[:, [0, 2]].pow(2).mean() + 0.2 * dr[:, 1].pow(2).mean() \
            + 150 * (pts * g[..., 1].pow(2)).mean() + 300 * g[..., 1].clamp(max=0).pow(2).mean() \
            + 400 * (held[..., None] * (g[1:] - g[:-1])[..., [0, 2]].pow(2)).mean() \
            + 5 * ((c - ha).clamp(min=0).pow(2) + (la - c).clamp(min=0).pow(2)).sum(-1).mean() + 3 * acc(c) + 30 * acc(dr + hip) + 3 * acc(dq)
        opt.zero_grad(); loss.backward(); opt.step(); sched.step()
    with torch.no_grad():
        c.copy_(torch.maximum(torch.minimum(c, ha), la))
        r, q0, cc = pose()
        o, q = body.fk(r, q0, cc)
        g = ground(o, q)
        slide = ((g[1:] - g[:-1])[..., [0, 2]].norm(dim=-1) * FPS * held).sum() / held.sum().clamp(min=1)
        err = 2 * torch.asin((1 - (q * Rt).sum(-1) ** 2).clamp(0, 1).sqrt()) * 57.3
    return dict(root=r.numpy(), rot=q0.numpy(), c=cc.numpy(), contact=con.numpy()), slide.item(), err.mean(0).numpy(), g[..., 1].min().item()


if __name__ == '__main__':
    torch.set_num_threads(1)
    body = Body(sys.argv[1])
    out = sys.argv[2]
    os.makedirs(out, exist_ok=True)
    for f in sys.argv[3:]:
        name = os.path.basename(f)[:-4]
        try: d, slide, err, low = fit(body, f)
        except Exception as e: print(name, 'failed', repr(e), flush=True); continue
        np.savez_compressed(f'{out}/{name}.npz', **{k: v.astype(np.float32) if v.dtype != bool else v for k, v in d.items()})
        print(f'{name} {len(d["c"]) / FPS:.0f}s slide {slide * 100:.1f} cm/s low {low * 100:.1f} cm | deg off: legs {err[[14, 15, 18, 19]].mean():.0f} feet {err[[16, 20]].mean():.0f} arms {err[[7, 8, 11, 12]].mean():.0f} chest {err[3]:.0f} head {err[5]:.0f}', flush=True)
