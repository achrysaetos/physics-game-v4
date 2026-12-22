"""Corrects the trunk and head of fitted clips: python upright.py SHAPE.json IN_DIR OUT_DIR. The 100STYLE rest pose has the
pelvis tipped back and the spine bent forward to make up for it, and many CMU caps and belts sat at a tilt, so people
standing or walking at ease seem to slouch and look at the floor. Legs and feet stay where they were."""
import glob, os, sys
import numpy as np
import torch
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from retarget import Body, qexp, swing_twist, tmul, trot

# Forward tip of pelvis, abdomen, thorax, chest, neck and head in people at ease, degrees, and how far a clip's own habit may be from it.
EASE = [4.0, 3.0, 5.0, 7.0, 6.0, 1.0]
HABIT = 5.0
NEG = torch.tensor([-1., -1., -1., 1.])


def load(p):
    d = np.load(p)
    return {k: d[k] for k in d}


def pose(b, d):
    t = lambda k: torch.tensor(d[k], dtype=torch.float32)
    return b.fk(t('root'), t('rot'), t('c'))


def tip(q):
    f = trot(q, torch.tensor([0., 0, 1]).expand(q.shape[0], 3))
    return torch.atan2(-f[:, 1], (f[:, 0] ** 2 + f[:, 2] ** 2).sqrt())


b = Body(sys.argv[1])
src, dst = sys.argv[2:4]
os.makedirs(dst, exist_ok=True)
_, q = pose(b, load(f'{src}/Neutral_ID.npz'))
fix = [np.radians(e) - tip(q[:, s]).median().item() for s, e in enumerate(EASE)]
print('turned forward by', np.degrees(fix).round(1))
for p in sorted(glob.glob(f'{src}/*.npz')):
    n, d = os.path.basename(p), load(p)
    o, q = pose(b, d)
    T = len(q)
    new, legs = q.clone(), o[:, [16, 20]]
    turn = lambda s, a: new.__setitem__((slice(None), s), tmul(new[:, s], qexp(torch.tensor([a, 0., 0.])).expand(T, 4)))
    if n[0].isalpha():
        for s, a in enumerate(fix): turn(s, a)
    tips = [np.degrees(tip(new[:, s]).median().item()) for s in range(6)]
    if np.median(d['root'][:, 1]) > 0.9 and tips[3] < 25 and not n.startswith('Crouched'):
        for s, e in enumerate(EASE): turn(s, np.radians(np.clip(tips[s], e - HABIT, e + HABIT) - tips[s]))
    if torch.equal(new, q):
        np.savez(f'{dst}/{n}', **d)
        continue
    c = torch.tensor(d['c'], dtype=torch.float32)
    for i in range(1, 22):
        if i <= 6 or i in (10, 14, 18):
            f = b.f[i - 1].expand(T, 4)
            x = swing_twist(tmul(tmul(new[:, b.parent[i]], f) * NEG, tmul(new[:, i], f)))
            c[:, i - 1] = torch.maximum(torch.minimum(x, b.hi[i - 1]), b.lo[i - 1])
    mask = torch.zeros(21, 3)
    mask[b.aj, b.ak] = 1
    c = c * mask
    hips = (o[:, 14] + o[:, 18]) / 2
    root = hips - trot(new[:, 0], ((b.off[14] + b.off[18]) / 2).expand(T, 3))
    d.update(rot=new[:, 0].numpy(), c=c.numpy(), root=root.numpy())
    o2, q2 = pose(b, d)
    moved = (o2[:, [16, 20]] - legs).norm(dim=-1)
    if moved.median() > 0.004 or n[0].isalpha():
        print(n, 'tips', np.round(tips).astype(int), '->', [round(np.degrees(tip(q2[:, s]).median().item())) for s in range(6)], 'feet moved', round(moved.median().item() * 1000, 1), 'mm')
    np.savez(f'{dst}/{n}', **d)
