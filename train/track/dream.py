"""Follower trained inside a learned model of the body: the real simulator teaches the model, the model hands exact slopes to the policy.

RUSTFLAGS="-C target-cpu=native" cargo build --profile quick --lib --target-dir target/native
python dream.py --run NAME [--from last.pt] --minutes 60
"""
import argparse, math, os, time
os.environ.setdefault('OMP_WAIT_POLICY', 'PASSIVE')
import numpy as np
import torch
torch.set_flush_denormal(True)
import torch.nn as nn
from net import *
from follow import Follow

DT = 0.02
A = 47
AHEAD = [1, 3, 6, 12, 25]
DELAY = 3
# Slices of the gym's state vector.
_n = 0


def _s(k):
    global _n
    s = slice(_n, _n + k); _n += k
    return s


P, QT, V, W, C, CD, LAG, BL, GEO, LOAD, ENDS, COST, WANT, BR, PUSH, STR, BUILD, MUH, SIZE, LEG, CLIP, OVER = [_s(k) for k in (3, 4, 3, 3, A, A, A, 3, 15, 9, 12, 4, A, 3, 21, 21, 4, 3, 1, 1, 6, 1)]
NSTATE = _n
# Slices of a clip row.
_n = 0
fP, fYAW, fUP, fV, fSPIN, fC, fCON, fGEO, fENDS = [_s(k) for k in (3, 1, 3, 3, 1, A, 4, 12, 12)]
NROW = _n


def turn(v, s, c):
    """Turns (..., 3) vectors by the heading whose sine and cosine are s, c."""
    x, y, z = v.unbind(-1)
    return torch.stack([c * x + s * z, y, c * z - s * x], -1)


def rot(q, v):
    u, w = q[..., :3], q[..., 3:]
    t = 2 * torch.cross(u, v, dim=-1)
    return v + w * t + torch.cross(u, t, dim=-1)


def qmul(a, b):
    au, aw, bu, bw = a[..., :3], a[..., 3:], b[..., :3], b[..., 3:]
    return torch.cat([aw * bu + bw * au + torch.cross(au, bu, dim=-1), aw * bw - (au * bu).sum(-1, keepdim=True)], -1)


def spin(q, r):
    """Turns q by the small world-frame rotation vector r."""
    h = 0.5 * r
    d = torch.cat([h, 1 - 0.5 * (h * h).sum(-1, keepdim=True)], -1)
    y = qmul(d, q)
    return y / y.norm(dim=-1, keepdim=True)


def axes(q):
    x, y, z, w = q.unbind(-1)
    up = torch.stack([2 * (x * y - w * z), 1 - 2 * (x * x + z * z), 2 * (y * z + w * x)], -1)
    fw = torch.stack([2 * (x * z + w * y), 2 * (y * z - w * x), 1 - 2 * (x * x + y * y)], -1)
    return up, fw


def heading(q):
    """Up axis, and sine and cosine of the heading, as `yaw_of` in the game."""
    up, fw = axes(q)
    uy = up[..., 1]
    k = torch.where(uy.abs() > 0.2, fw[..., 1] / uy.abs().clamp(min=0.2) * torch.sign(uy), torch.zeros_like(uy))
    g = fw - up * k[..., None]
    n = (g[..., 0] ** 2 + g[..., 2] ** 2 + 1e-9).sqrt()
    return up, g[..., 0] / n, g[..., 2] / n


class Now:
    """The moving part of a body, as the model carries it forward."""
    __slots__ = 'p q v w c cd lag bl geo load ends up s co want'.split()

    @staticmethod
    def of(x):
        n = Now()
        n.p, n.q, n.v, n.w, n.c, n.cd, n.lag, n.bl, n.geo, n.load, n.ends, n.want = x[..., P], x[..., QT], x[..., V], x[..., W], x[..., C], x[..., CD], x[..., LAG], x[..., BL], x[..., GEO], x[..., LOAD], x[..., ENDS], x[..., WANT]
        n.up, n.s, n.co = heading(n.q)
        return n

    def felt(self, leg):
        s, c = -self.s, self.co
        return torch.cat([(self.p[..., 1:2] / leg - 1) * 4, turn(self.up, s, c), turn(self.v, s, c) * 0.7, turn(self.w, s, c) * 0.3, self.geo, self.c, self.cd * 0.1, self.load, self.ends], -1)


NIN = 140 + 3 * A + 6 + 21 + 7 + 21
NOUT = 6 + A + 6 + A + 40


class World(nn.Module):
    """Learned step of 20 ms: change of speeds, small corrections of place, and what is felt and spent afterwards."""

    def __init__(self, hid=(768, 768, 512)):
        super().__init__()
        self.norm = Norm(NIN, 5e6)
        self.net = mlp([NIN, *hid, NOUT], 0.05)
        self.register_buffer('scale', torch.ones(NOUT))
        self.register_buffer('mean', torch.zeros(NOUT))
        self.register_buffer('keep', torch.tensor([0.6, 0.6]))

    def inputs(self, n, want, brace, push, still, leg):
        g = turn(push.unflatten(-1, (7, 3)), -n.s[..., None], n.co[..., None]).flatten(-2)
        return torch.cat([n.felt(leg), n.lag, want - n.lag, want - n.c, n.bl, brace, still, g * 0.5], -1)

    def split(self, y): return y[..., 0:3], y[..., 3:6], y[..., 6:6 + A], y[..., 6 + A:9 + A], y[..., 9 + A:12 + A], y[..., 12 + A:12 + 2 * A], y[..., 12 + 2 * A:]

    def forward(self, n, want, brace, push, still, leg):
        y = run(self.net, self.norm(self.inputs(n, want, brace, push, still, leg))) * self.scale + self.mean
        dv, dw, dc, rp, rr, rc, ex = self.split(y)
        m = Now()
        t = lambda v: turn(v, n.s, n.co)
        m.v, m.w, m.cd = n.v + t(dv), n.w + t(dw), n.cd + dc
        m.p = n.p + (n.v + m.v) * (0.5 * DT) + t(rp)
        m.q = spin(n.q, (n.w + m.w) * (0.5 * DT) + t(rr))
        m.c = n.c + (n.cd + m.cd) * (0.5 * DT) + rc
        m.lag = want + (n.lag - want) * self.keep[0]
        m.bl = brace + (n.bl - brace) * self.keep[1]
        m.geo, m.load, m.ends = ex[..., :15], ex[..., 15:24], ex[..., 24:36]
        m.want = want
        m.up, m.s, m.co = heading(m.q)
        return m, ex[..., 36:40]

    @torch.no_grad()
    def fit_scale(self, a, b):
        """Sizes of what the net must put out, from true steps a -> b."""
        n, m = Now.of(a), Now.of(b)
        t = lambda v: turn(v, -n.s, n.co)
        e = qmul(m.q, n.q * torch.tensor([-1., -1, -1, 1]))
        e = 2 * e[..., :3] * torch.sign(e[..., 3:])
        y = torch.cat([t(m.v - n.v), t(m.w - n.w), m.cd - n.cd, t(m.p - n.p - (n.v + m.v) * 0.5 * DT), t(e - (n.w + m.w) * 0.5 * DT), m.c - n.c - (n.cd + m.cd) * 0.5 * DT, b[..., GEO], b[..., LOAD], b[..., ENDS], b[..., COST]], -1)
        self.scale.copy_(y.std(0).clamp(min=1e-5)); self.mean.copy_(y.mean(0))
        self.mean[:12 + 2 * A] = 0
        for i, (s, d, w) in enumerate(((n.lag, m.lag, m.want), (n.bl, m.bl, b[..., BR]))):
            x = s - w; k = x.abs() > 0.05
            self.keep[i] = ((d - w)[k] * x[k]).sum() / (x[k] ** 2).sum()
        self.norm.update(self.inputs(n, b[..., WANT], b[..., BR], b[..., PUSH], still(b), b[..., LEG]))

    def error(self, m, cost, b):
        """How far a predicted body is from the true one, in units of a usual one-step change."""
        s = self.scale
        t = Now.of(b)
        a = lambda x, y, k: ((x - y).abs() / k).clamp(max=30).mean()
        dot = (m.q * t.q).sum(-1, keepdim=True)
        up, fw = axes(m.q); up2, fw2 = axes(t.q)
        sv, sw = s[0:3].mean(), s[3:6].mean()
        return a(m.v, t.v, sv) + a(m.w, t.w, sw) + 3 * a(m.cd, t.cd, s[6:6 + A]) + a(m.p, t.p, sv * DT * 2) + a(up, up2, sw * DT * 2) + a(fw, fw2, sw * DT * 2) + 3 * a(m.c, t.c, s[6:6 + A] * DT * 2) \
            + a(torch.cat([m.geo, m.load, m.ends, cost], -1), torch.cat([b[..., GEO], b[..., LOAD], b[..., ENDS], b[..., COST]], -1), s[12 + 2 * A:])


def still(x): return torch.cat([x[..., STR], x[..., BUILD], x[..., MUH]], -1)


class Clips:
    def __init__(self, g):
        n = g.lib.follow_rows(g.g, None, None, None)
        k, r = n & 0xffff, n >> 16
        self.rows, at, ax = torch.zeros(r, NROW), torch.zeros(k + 1, dtype=torch.int32), torch.zeros(5, A)
        g.lib.follow_rows(g.g, ptr(self.rows), ptr(at), ptr(ax))
        self.at = at.long()
        self.rest, self.scale, self.lo, self.hi, self.w = ax
        self.lo, self.hi = self.lo - 0.4, self.hi + 0.4

    def room(self, x): return self.at[x[..., CLIP][..., 0].long() + 1] - self.at[x[..., CLIP][..., 0].long()] - x[..., CLIP][..., 1].long()

    def lay(self, x, steps):
        """Frames `steps` (a list) after each body's present frame, set in the room."""
        k = x[:, CLIP]
        i = (self.at[k[:, 0].long()] + k[:, 1].long())[:, None] + torch.as_tensor(steps)
        f = self.rows[i]
        s, c = torch.sin(k[:, 2])[:, None], torch.cos(k[:, 2])[:, None]
        z = x[:, SIZE][:, None]
        p = turn(f[..., fP] * z, s, c) + torch.stack([k[:, 3], k[:, 5], k[:, 4]], -1)[:, None]
        return f, p, f[..., fYAW][..., 0] + k[:, 2:3], z


def goal(clips, f, p, yaw, i, root, s0, c0):
    """What the follower sees of the clip from where it felt itself to be. i: indices of the frames ahead."""
    e = turn(p[:, i] - root[:, None], -s0[:, None], c0[:, None])
    sy, cy = torch.sin(yaw[:, i]), torch.cos(yaw[:, i])
    s, c = sy * c0[:, None] - cy * s0[:, None], cy * c0[:, None] + sy * s0[:, None]
    u = turn(f[:, i][..., fUP], s, c)
    k = torch.tensor([1., 3, 1])
    return torch.cat([(f[:, i][..., fC] - clips.rest) / clips.scale, e * k, u * torch.tensor([3., 1, 3]), s[..., None], c[..., None], f[:, i][..., fCON]], -1).flatten(1)


def known(clips, want, lag, x): return torch.cat([(want - clips.rest) / clips.scale, (lag - clips.rest) / clips.scale, x[..., STR], x[..., BUILD]], -1)


class Past:
    """The last few seconds of every body, for the model and as places to start dreams."""

    def __init__(self, T, N):
        self.x, self.start, self.T, self.N, self.i = torch.zeros(T, N, NSTATE), torch.zeros(T, N, dtype=torch.long), T, N, 0

    def add(self, x):
        k = self.i % self.T
        self.x[k].copy_(x)
        self.start[k] = torch.where(x[:, OVER][:, 0] == 1, self.i, self.start[(self.i - 1) % self.T]) if self.i else 0
        self.i += 1

    def at(self, t, e): return self.x[t % self.T, e]

    def runs(self, n, k):
        """Stretches of k steps with no reset inside."""
        lo = max(0, self.i - self.T)
        e = torch.randint(self.N, (n * 2,)); t = torch.randint(lo, self.i - k, (n * 2,))
        ok = torch.nonzero(self.start[(t + k) % self.T, e] <= t).flatten()[:n]
        e, t = e[ok], t[ok]
        return torch.stack([self.at(t + j, e) for j in range(k + 1)])


def shoves(n, H, size, x):
    """Random pushes for a dream, in body weights, in the same mix as the gym's."""
    out = torch.zeros(H, n, 7, 3)
    if size <= 0: return out.flatten(2)
    on = torch.rand(n) < 0.35
    k = torch.tensor([1, 1, 1, 1, 0, 0, 3, 4, 2, 5, 6])[torch.randint(11, (n,))]
    f = torch.tensor([1., 1, .35, .7, .7, .35, .35])[k]
    a = torch.rand(n) * 2 * math.pi
    dur = torch.where(torch.rand(n) < 0.35, torch.randint(1, 5, (n,)), torch.randint(5, 21, (n,)))
    j = size / 75 / 9.81 * (0.05 + 0.95 * torch.rand(n)) * f * torch.where(torch.rand(n) < 0.3, 0.4, 1.0) * on
    v = torch.stack([torch.sin(a), torch.rand(n) * 0.3 - 0.15, torch.cos(a)], -1) * (j / (dur * DT))[:, None]
    t0 = torch.randint(0, H, (n,))
    t = torch.arange(H)[:, None]
    live = ((t >= t0) & (t < t0 + dur)).float()
    out[torch.arange(H)[:, None], torch.arange(n)[None], k[None].expand(H, n)] = live[..., None] * v
    return out.flatten(2)


def soft(e, s): return ((e / s) ** 2 + 1).sqrt() - 1


def norm3(e): return ((e * e).sum(-1) + 1e-8).sqrt()


W_ = dict(joint=1.0, speed=0.3, ends=1.0, root=0.6, high=0.6, tilt=0.6, yaw=0.4, vel=0.5, spin=0.2, chest=0.5, head=0.3, slip=1.0, hit=0.1, effort=0.03, power=0.03, act=0.03, rate=0.05)


def miss(clips, m, cost, f, pr, p, yaw, z, x, a, last):
    """Distance from the clip after one step, by part. pr: frame before."""
    s, c = -m.s, m.co
    d = p - m.p
    sy, cy = torch.sin(yaw), torch.cos(yaw)
    ey = (2 * (1 - (sy * m.s + cy * m.co))).clamp(min=0)
    ref_cd = (f[:, fC] - pr[:, fC]) / DT
    g = f[:, fGEO]
    return dict(
        joint=(soft(m.c - f[:, fC], 0.15) * clips.w).sum(-1) * 0.25, speed=(soft(m.cd - ref_cd, 2.0) * clips.w).sum(-1) * 0.25,
        ends=soft(norm3((m.ends - f[:, fENDS]).unflatten(-1, (4, 3))), 0.06).mean(-1),
        root=soft(norm3(d * torch.tensor([1., 0, 1])), 0.08), high=soft(d[:, 1], 0.03), tilt=soft(norm3(turn(m.up, s, c) - f[:, fUP]), 0.08), yaw=soft((ey + 1e-8).sqrt(), 0.15),
        vel=soft(norm3(turn(m.v, s, c) - f[:, fV] * z), 0.25), spin=soft(m.w[:, 1] - f[:, fSPIN][:, 0], 0.6),
        chest=soft(norm3((m.geo[:, :6] - g[:, :6]).unflatten(-1, (2, 3))), 0.1).mean(-1), head=soft(norm3(m.geo[:, 6:9] - g[:, 6:9]), 0.1),
        slip=cost[:, 0].clamp(min=0), hit=(cost[:, 1] - 2).clamp(0, 5), effort=cost[:, 2].clamp(min=0), power=cost[:, 3].clamp(min=0),
        act=(a * a).mean(-1), rate=((a - last) ** 2).mean(-1))


def muscles(clips, a, ref):
    want = ref + clips.scale * a[:, :A].clamp(-4, 4)
    return torch.minimum(torch.maximum(want, clips.lo), clips.hi), (1 + 0.5 * a[:, A:]).clamp(0.35, 1.8)


class Dream:
    """Runs a policy inside the learned world from true starting points."""

    def __init__(self, world, clips, past, noise=0.01): self.world, self.clips, self.past, self.noise = world, clips, past, noise

    def starts(self, n, H):
        p = self.past
        lo = max(0, p.i - p.T + DELAY)
        e, t = torch.randint(p.N, (n * 2,)), torch.randint(lo, p.i, (n * 2,))
        x = p.at(t, e)
        ok = torch.nonzero(self.clips.room(x) > H + 26).flatten()[:n]
        e, t = e[ok], t[ok]
        first = p.start[t % p.T, e]
        return x[ok], [p.at(torch.maximum(t - k, first), e) for k in range(DELAY, 0, -1)]

    def go(self, act, n, H, push):
        """act(obs) -> action. Returns the mean of each part of the miss."""
        cl = self.clips
        with torch.no_grad():
            x, old = self.starts(n, H)
            leg = x[:, LEG]
            hist = [Now.of(o) for o in old] + [Now.of(x)]
            f, p, yaw, z = cl.lay(x, list(range(H + 26)))
            kick = shoves(len(x), H, push, x)
            st = still(x)
        m, last, total = hist[-1], None, {}
        for h in range(H):
            o = hist[h]
            felt = o.felt(leg)
            if self.noise: felt = felt + self.noise * torch.randn_like(felt)
            obs = torch.cat([felt, known(cl, m.want, m.lag, x), goal(cl, f, p, yaw, [h + k for k in AHEAD], o.p, o.s, o.co)], -1).clamp(-10, 10)
            a = act(obs)
            want, brace = muscles(cl, a, f[:, h + 2, fC])
            m, cost = self.world(m, want, brace, kick[h], st, leg)
            hist.append(m)
            for k, v in miss(cl, m, cost, f[:, h + 1], f[:, h], p[:, h + 1], yaw[:, h + 1], z[:, 0], x, a, a if last is None else last).items(): total[k] = total.get(k, 0) + v.clamp(max=20).mean() / H
            last = a
        return total


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--run', default='d')
    ap.add_argument('--clips', default='/tmp/work/clips.bin')
    ap.add_argument('--from', dest='src', default='')
    ap.add_argument('--envs', type=int, default=4096)
    ap.add_argument('--hz', type=float, default=1000)
    ap.add_argument('--minutes', type=float, default=60)
    ap.add_argument('--batch', type=int, default=1024)
    ap.add_argument('--span', type=int, default=24)
    ap.add_argument('--lr', type=float, default=3e-4)
    ap.add_argument('--every', type=int, default=2, help='real steps per update')
    ap.add_argument('--threads', type=int, default=4)
    ap.add_argument('--lib', default=ROOT + '/sim/target/native/quick/libsim.so')
    a = ap.parse_args()
    torch.set_num_threads(a.threads); torch.manual_seed(1)
    out = f'/tmp/train/{a.run}'
    os.makedirs(out, exist_ok=True)
    g = Follow(a.envs, a.threads, a.hz, int(time.time()) if a.src else 1, a.lib, a.clips)
    clips = Clips(g)
    actor, world = Actor(g.no, g.na, (768, 512, 256)), World()
    po, wo = torch.optim.Adam(actor.parameters(), a.lr, eps=1e-6), torch.optim.Adam(world.parameters(), 1e-3, eps=1e-6)
    past = Past(48, a.envs)
    dream = Dream(world, clips, past)
    lvl, it = 0.0, 0
    if a.src:
        c = torch.load(a.src, weights_only=False)
        actor.load_state_dict(c['actor']); world.load_state_dict(c['world']); lvl, it = c['lvl'], c['it']
        po.load_state_dict(c['po']); wo.load_state_dict(c['wo'])
        for q in po.param_groups: q['lr'] = a.lr
    task = lambda: g.task(100 * lvl, 0.3 + 0.7 * lvl, 0.15 * lvl, 0.25 * lvl, 0.3 + 0.7 * lvl, 0.12)
    task()
    noisy = torch.linspace(0, 0.25, a.envs)[torch.randperm(a.envs)][:, None]
    ends, falls, seen = [], 0, 0

    def live(k):
        nonlocal falls, seen
        with torch.no_grad():
            for _ in range(k):
                act = actor(g.obs)
                g.step(act + noisy * torch.randn_like(act))
                past.add(g.state)
                falls += (g.done == 1).sum().item(); seen += a.envs
                e = torch.nonzero(g.done).flatten()
                if len(e): ends.append(g.info[e].numpy().copy())
    if not a.src: actor.norm.update(g.obs)
    live(40)
    for _ in range(1 if a.src else 12):
        b = past.runs(4096, 1)
        world.fit_scale(b[0], b[1])
    t0, first, tick = time.time(), it, time.time()
    log = open(out + '/log.txt', 'a')
    spent = np.zeros(3); wl = []; parts = {}
    while time.time() - t0 < a.minutes * 60:
        s = time.time()
        live(a.every)
        if it < 4000 and it % 4 == 0: actor.norm.update(g.obs)
        spent[0] += time.time() - s; s = time.time()
        K = 1 if it < 100 else 4
        b = past.runs(min(a.batch, 512), K)
        n, loss = Now.of(b[0]), 0
        st, leg = still(b[0]), b[0][:, LEG]
        for k in range(1, K + 1):
            n, cost = world(n, b[k][:, WANT], b[k][:, BR], b[k][:, PUSH], st, leg)
            loss = loss + world.error(n, cost, b[k]) / K
        wo.zero_grad(); loss.backward()
        nn.utils.clip_grad_norm_(world.parameters(), 5.0); wo.step()
        wl.append(loss.item())
        spent[1] += time.time() - s; s = time.time()
        if it >= 150:
            for q in world.parameters(): q.requires_grad_(False)
            d = dream.go(actor, a.batch, a.span, 100 * lvl)
            loss = sum(W_[k] * v for k, v in d.items())
            po.zero_grad(); loss.backward()
            gn = nn.utils.clip_grad_norm_(actor.parameters(), 1.0); po.step()
            for q in world.parameters(): q.requires_grad_(True)
            for k, v in d.items(): parts[k] = parts.get(k, 0) + v.item()
            parts['all'] = parts.get('all', 0) + loss.item(); parts['grad'] = parts.get('grad', 0) + gn.item(); parts['n'] = parts.get('n', 0) + 1
        spent[2] += time.time() - s
        it += 1
        if it % 50 == 0:
            e = np.concatenate(ends[-200:]) if ends else np.zeros((1, g.ni))
            m = (e[:, :13] / np.maximum(e[:, 13:14], 1)).mean(0)
            pm = falls / max(1, seen * DT / 60); falls = seen = 0
            q = parts.pop('n', 1)
            line = (f'{it} {(time.time() - t0) / 60:.1f}min {(time.time() - tick) * 20:.0f}ms {(spent * 20).round().astype(int)} lvl {lvl:.2f} falls/min {pm:.2f} len {e[:, 13].mean() * DT:.1f}s rew {m[0]:.3f} joint {m[1]:.2f} key {m[2]:.2f} root {m[3]:.2f} tilt {m[4]:.2f} vel {m[5]:.2f} '
                    f'slip {m[6]:.3f} eff {m[7]:.2f} pow {m[8]:.2f} rate {m[9]:.1f} hit {m[11]:.2f} off {m[12] * 100:.1f}cm | model {np.mean(wl):.2f} dream ' + ' '.join(f'{k} {v / q:.3f}' for k, v in parts.items()))
            print(line, flush=True); log.write(line + '\n'); log.flush()
            spent[:] = 0; wl, parts, ends, tick = [], {}, ends[-50:], time.time()
            if pm < 2.5 and lvl < 1 and it - first > 300: lvl = min(1.0, lvl + 0.02)
            elif pm > 6 and lvl > 0: lvl = max(0.0, lvl - 0.01)
            task()
        if it % 500 == 0:
            torch.save(dict(actor=actor.state_dict(), world=world.state_dict(), po=po.state_dict(), wo=wo.state_dict(), lvl=lvl, it=it), out + '/tmp.pt')
            os.replace(out + '/tmp.pt', out + '/last.pt')


if __name__ == '__main__': main()
