"""PPO with a motion prior for the balance controller. Resumable: python ppo.py --run NAME [--from ckpt.pt] [--stage N]."""
import argparse, ctypes, json, os, struct, sys, time
# Idle worker threads must sleep, not spin: the machine is shared.
os.environ.update(OMP_WAIT_POLICY='PASSIVE', GOMP_SPINCOUNT='0', KMP_BLOCKTIME='0')
import numpy as np
import torch
import torch.nn as nn
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mocap

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
vp = ctypes.c_void_p


class Gym:
    def __init__(self, n, threads, hz, seed, lib):
        self.lib = ctypes.CDLL(lib)
        self.lib.gym_new.restype = vp
        mats = open(ROOT + '/spec/materials.json', 'rb').read()
        self.g = vp(self.lib.gym_new(ctypes.c_size_t(n), ctypes.c_size_t(threads), ctypes.c_double(hz), ctypes.c_uint64(seed), mats, ctypes.c_size_t(len(mats))))
        d = (ctypes.c_size_t * 5)()
        self.lib.gym_dims(self.g, d)
        self.no, self.np, self.na, self.nm, self.ni = list(d)
        self.n = n
        f = lambda k: torch.zeros(n, k)
        self.obs, self.pri, self.amp, self.last, self.info = f(self.no), f(self.np), f(self.nm), f(self.np), f(self.ni)
        self.rew, self.done = torch.zeros(n), torch.zeros(n, dtype=torch.uint8)
        self.lib.gym_observe(self.g, self.p(self.obs), self.p(self.pri))
        def m(k):
            return torch.zeros(k, dtype=torch.int64), torch.zeros(k)
        self.mo, self.ma, self.mm = m(self.no), m(self.na), m(self.nm)
        self.lib.gym_mirrors(self.g, *[self.p(x) for x in (*self.mo, *self.ma, *self.mm)])

    @staticmethod
    def p(t): return vp(t.data_ptr())

    def task(self, **k):
        order = ['push', 'speed', 'turn', 'crouch', 'hurt', 'vary', 'end_on_fall', 'load', 'still', 'effort', 'fall_care']
        t = torch.tensor([float(k[o]) for o in order])
        self.lib.gym_task(self.g, self.p(t))

    def step(self, a):
        a = a.contiguous()
        self.lib.gym_step(self.g, self.p(a), *[self.p(x) for x in (self.obs, self.pri, self.rew, self.done, self.amp, self.last, self.info)])


def mlp(sizes, out_gain):
    l = []
    for i in range(len(sizes) - 1):
        k = nn.Linear(sizes[i], sizes[i + 1])
        nn.init.orthogonal_(k.weight, out_gain if i == len(sizes) - 2 else 2 ** 0.5)
        nn.init.zeros_(k.bias)
        l += [k, nn.ELU()]
    return nn.Sequential(*l[:-1])


class Norm(nn.Module):
    def __init__(self, n):
        super().__init__()
        self.register_buffer('mean', torch.zeros(n))
        self.register_buffer('var', torch.ones(n))
        self.register_buffer('count', torch.tensor(1e-2))

    def update(self, x):
        m, v, n = x.mean(0), x.var(0, unbiased=False), x.shape[0]
        d, t = m - self.mean, self.count + n
        self.var = (self.var * self.count + v * n + d * d * self.count * n / t) / t
        self.mean = self.mean + d * n / t
        self.count = torch.clamp(t, max=2e7)

    def forward(self, x): return ((x - self.mean) / torch.sqrt(self.var + 1e-4)).clamp(-5, 5)


class Agent(nn.Module):
    def __init__(self, g, hid=(192, 128)):
        super().__init__()
        self.no, self.npv = Norm(g.no), Norm(g.np)
        self.pi = mlp([g.no, *hid, g.na], 0.01)
        self.v = mlp([g.np, 256, 128, 1], 1.0)
        self.log_std = nn.Parameter(torch.full((g.na,), -1.8))


def export(agent, path):
    lin = [m for m in agent.pi if isinstance(m, nn.Linear)]
    with open(path, 'wb') as f:
        f.write(b'PGP1' + struct.pack('<II', agent.no.mean.numel(), len(lin)))
        f.write(agent.no.mean.numpy().astype('<f4').tobytes())
        f.write((1 / torch.sqrt(agent.no.var + 1e-4)).numpy().astype('<f4').tobytes())
        for l in lin:
            r, c = l.weight.shape
            f.write(struct.pack('<II', r, c) + l.weight.detach().numpy().astype('<f4').tobytes() + l.bias.detach().numpy().astype('<f4').tobytes())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--run', default='a')
    ap.add_argument('--from', dest='src', default='')
    ap.add_argument('--envs', type=int, default=512)
    ap.add_argument('--hz', type=float, default=650)
    ap.add_argument('--threads', type=int, default=3)
    ap.add_argument('--steps', type=int, default=24)
    ap.add_argument('--minutes', type=float, default=60)
    ap.add_argument('--level', type=float, default=-1)
    ap.add_argument('--top', type=float, default=1.0, help='highest curriculum level')
    ap.add_argument('--style', type=float, default=0.8)
    ap.add_argument('--falls', type=int, default=0, help='1: play falls out instead of ending there')
    ap.add_argument('--hurt', type=float, default=0.0)
    ap.add_argument('--effort', type=float, default=1.0)
    ap.add_argument('--std', type=float, default=0, help='reset exploration')
    ap.add_argument('--lib', default=ROOT + '/sim/target/release/libsim.so')
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--warm', type=int, default=15, help='iterations that only teach the critic, for a fresh start')
    ap.add_argument('--gamma', type=float, default=0.99)
    ap.add_argument('--kl', type=float, default=0.04)
    ap.add_argument('--still', type=float, default=0.7, help='share of time asked to stand rather than walk')
    a = ap.parse_args()
    torch.set_num_threads(a.threads)
    torch.manual_seed(a.seed)
    out = f'/tmp/train/{a.run}'
    os.makedirs(out, exist_ok=True)
    g = Gym(a.envs, a.threads, a.hz, a.seed, a.lib)
    cache = '/tmp/train/mocap.npz'
    if not os.path.exists(cache):
        np.savez(cache, **mocap.dataset(g.lib, skip=('Neutral_FR', 'Rushed_FW', 'Rushed_TR1', 'BentKnees_FW')))
    data = dict(np.load(cache))
    print('ready', flush=True)
    w = np.concatenate([np.full(len(v), (3.0 if k.endswith('_ID') else 1.0) * (0.5 if 'Crouched' in k else 1.0)) for k, v in data.items()])
    ref = torch.tensor(np.concatenate(list(data.values())))
    refw = torch.tensor(w / w.sum())
    ag = Agent(g)
    disc = mlp([g.nm, 192, 96, 1], 1.0)
    dn = Norm(g.nm)
    dn.update(ref)
    lvl, it0, total = 0.0, 0, 0
    actor = [*ag.pi.parameters(), ag.log_std]
    opt = torch.optim.Adam(actor, 1e-4)
    vopt = torch.optim.Adam(ag.v.parameters(), 1e-3)
    dopt = torch.optim.Adam(disc.parameters(), 1e-4, weight_decay=1e-3)
    lr = 1e-4
    if a.src:
        c = torch.load(a.src, weights_only=False)
        ag.load_state_dict(c['ag'])
        if 'disc' in c: disc.load_state_dict(c['disc'])
        lvl, it0, total = c['lvl'], c['it'], c['total']
    if a.level >= 0: lvl = a.level
    if a.src: a.warm = 8 if a.falls else 0
    if a.std: ag.log_std.data.clamp_(min=a.std)

    def task():
        l = lvl
        g.task(push=20 + 130 * l, speed=0.3 + 1.1 * l, turn=0.3 + 0.7 * l, crouch=min(1, 1.3 * l), hurt=a.hurt * l, vary=0.3 + 0.7 * l,
               end_on_fall=0 if a.falls else 1, load=0.35 * l, still=a.still, effort=a.effort * (0.4 + 0.6 * l), fall_care=1.0)
    task()
    T, N = a.steps, a.envs
    B = lambda k: torch.zeros(T, N, k)
    bo, bp, ba, bm = B(g.no), B(g.np), B(g.na), B(g.nm)
    blp, br, bd, bv, bnv = torch.zeros(T, N), torch.zeros(T, N), torch.zeros(T, N), torch.zeros(T, N), torch.zeros(T, N)
    (oi, os_), (ai, as_), (mi, ms) = g.mo, g.ma, g.mm
    replay = []
    ends = []
    drops = seen = 0
    t0 = time.time()
    it = it0
    ag.no.update(g.obs); ag.npv.update(g.pri)
    log = open(out + '/log.txt', 'a')
    while time.time() - t0 < a.minutes * 60:
        tick = time.time()
        with torch.no_grad():
            for t in range(T):
                bo[t], bp[t] = g.obs, g.pri
                mu = ag.pi(ag.no(g.obs))
                std = ag.log_std.exp()
                act = mu + std * torch.randn_like(mu)
                ba[t] = act
                blp[t] = (-0.5 * ((act - mu) / std) ** 2 - ag.log_std).sum(-1)
                bv[t] = ag.v(ag.npv(g.pri)).squeeze(-1)
                g.step(act)
                bm[t], br[t], bd[t] = g.amp, g.rew, (g.done > 0).float()
                nv = ag.v(ag.npv(g.pri)).squeeze(-1)
                cut = g.done == 2
                drops += (g.done == 1).sum().item(); seen += N
                if cut.any(): nv = torch.where(cut, ag.v(ag.npv(g.last)).squeeze(-1), nv)
                bnv[t] = torch.where(g.done == 1, torch.zeros_like(nv), nv)
                for i in torch.nonzero(g.done).flatten().tolist():
                    ends.append(np.r_[g.info[i].numpy(), float(g.done[i] == 1)])
            sim_t = time.time() - tick
            d = disc(dn(bm.view(-1, g.nm))).view(T, N)
            style = (1 - 0.25 * (d - 1) ** 2).clamp(min=0)
            up = (bm[..., 42 + 47] > -2.2).float()
            rew = 0.05 * (br + a.style * style * up)
            adv = torch.zeros(T, N)
            last = torch.zeros(N)
            for t in reversed(range(T)):
                delta = rew[t] + a.gamma * bnv[t] - bv[t]
                last = delta + a.gamma * 0.95 * (1 - bd[t]) * last
                adv[t] = last
            ret = adv + bv
        f = lambda x: x.reshape(T * N, *x.shape[2:])
        O, P, A, LP, ADV, RET, M = map(f, (bo, bp, ba, blp, adv, ret, bm))
        ADV = (ADV - ADV.mean()) / (ADV.std() + 1e-6)
        with torch.no_grad():
            LP_now_mu = ag.pi(ag.no(O))
        kls, vls, stop = [], [], it - it0 < a.warm
        mb = T * N // 4
        for ep in range(3):
            perm = torch.randperm(T * N)
            for i in range(0, T * N, mb):
                k = perm[i:i + mb]
                v = ag.v(ag.npv(P[k])).squeeze(-1)
                lv = ((v - RET[k]) ** 2).mean()
                vopt.zero_grad(); lv.backward()
                nn.utils.clip_grad_norm_(ag.v.parameters(), 1.0)
                vopt.step(); vls.append(lv.item())
                if stop: continue
                o = O[k]
                half = len(k) // 2
                om = o[:half][:, oi] * os_
                mu = ag.pi(ag.no(torch.cat([o, om])))
                mum, mu = mu[len(k):], mu[:len(k)]
                std = ag.log_std.exp()
                lp = (-0.5 * ((A[k] - mu) / std) ** 2 - ag.log_std).sum(-1)
                r = (lp - LP[k]).exp()
                lpi = -torch.min(r * ADV[k], r.clamp(0.8, 1.2) * ADV[k]).mean()
                sym = ((mum - (mu[:half][:, ai] * as_).detach()) ** 2).mean()
                loss = lpi + 0.4 * sym - 0.0008 * ag.log_std.sum() + 0.0005 * (mu ** 2).sum(-1).mean()
                opt.zero_grad(); loss.backward()
                nn.utils.clip_grad_norm_(actor, 1.0)
                opt.step()
                ag.log_std.data.clamp_(-3.0, -0.7)
                with torch.no_grad(): kls.append((((mu - LP_now_mu[k]) / std) ** 2 * 0.5).sum(-1).mean().item())
                stop = kls[-1] > 2 * a.kl
        kl = np.mean(kls[-3:]) if kls else 0
        if kls: lr = max(5e-6, lr / 1.25) if kl > 1.5 * a.kl or len(kls) < 8 else min(1.2e-3, lr * 1.15) if kl < a.kl else lr
        # After the policy has mostly settled into the scale of its inputs, hold that scale nearly still.
        with torch.no_grad(): ag.no.update(O); ag.npv.update(P)
        for q in opt.param_groups: q['lr'] = lr
        # Motion prior.
        ok = M[M[:, 42 + 47] > -2.2]
        replay.append(ok[torch.randperm(len(ok))[:1024]])
        replay = replay[-60:]
        pool = torch.cat(replay)
        for _ in range(3):
            fake = pool[torch.randint(len(pool), (1536,))]
            real = ref[torch.multinomial(refw, 1536, replacement=True)]
            flip = torch.rand(1536) < 0.5
            real = torch.where(flip[:, None], real[:, mi] * ms, real)
            x = dn(real).requires_grad_(True)
            dr, df = disc(x), disc(dn(fake))
            gp = torch.autograd.grad(dr.sum(), x, create_graph=True)[0].pow(2).sum(-1).mean()
            dl = ((dr - 1) ** 2).mean() + ((df + 1) ** 2).mean() + 5 * gp
            dopt.zero_grad(); dl.backward(); dopt.step()
        it += 1
        total += T * N
        if it % 10 == 0 or it - it0 < 3:
            e = np.array(ends[-400:]) if ends else np.zeros((1, g.ni + 1))
            n = np.maximum(e[:, 13], 1)
            m = (e[:, :13] / n[:, None]).mean(0)
            fall = e[:, 14].mean() if not a.falls else (e[:, 12] > 0).mean()
            pm = drops / max(1, seen * 0.02 / 60); drops = seen = 0
            s = (f'{it} {total/1e6:.2f}M {(time.time()-t0)/60:.1f}min fps {T*N/(time.time()-tick):.0f} sim {T*N/sim_t:.0f} lvl {lvl:.2f} fall {fall:.2f} /min {pm:.2f} len {e[:,13].mean()*0.02:.1f}s '
                 f'rew {m[0]:.2f} vel {m[1]:.2f} head {m[2]:.2f} h {m[3]:.2f} up {m[4]:.2f} pos {m[5]:.2f} slip {m[6]:.3f} eff {m[7]:.2f} pow {m[8]:.2f} rate {m[9]:.1f} hit {m[10]:.2f} feet {m[11]:.3f} '
                 f'style {style.mean():.2f} D {dr.mean().item():.2f}/{df.mean().item():.2f} kl {kl:.3f}/{len(kls)} lr {lr:.1e} std {ag.log_std.exp().mean():.2f} vl {np.mean(vls):.3f}')
            print(s, flush=True); log.write(s + '\n'); log.flush()
            if len(ends) > 400:
                if pm < 1.2 and lvl < a.top: lvl = min(a.top, lvl + 0.04)
                if pm > 3.0 and lvl > 0: lvl = max(0.0, lvl - 0.01)
                task()
                ends = ends[-400:]
        if it % 50 == 0:
            torch.save(dict(ag=ag.state_dict(), disc=disc.state_dict(), lvl=lvl, it=it, total=total), out + '/last.pt')
            export(ag, out + '/last.bin')
            if it % 500 == 0: torch.save(dict(ag=ag.state_dict(), disc=disc.state_dict(), lvl=lvl, it=it, total=total), out + f'/{it}.pt')


if __name__ == '__main__':
    main()
