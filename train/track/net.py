"""Pieces shared by the lessons: networks, running input scale, PPO update. Matrix work runs in bfloat16 on the CPU's AMX unit."""
import ctypes, os
import numpy as np
import torch
import torch.nn as nn

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
vp = ctypes.c_void_p


def ptr(t): return vp(t.data_ptr())


def mlp(sizes, out_gain):
    l = []
    for i in range(len(sizes) - 1):
        k = nn.Linear(sizes[i], sizes[i + 1])
        nn.init.orthogonal_(k.weight, out_gain if i == len(sizes) - 2 else 2 ** 0.5)
        nn.init.zeros_(k.bias)
        l += [k, nn.ELU()]
    return nn.Sequential(*l[:-1])


def run(net, x):
    with torch.autocast('cpu', torch.bfloat16): y = net(x)
    return y.float()


class Norm(nn.Module):
    def __init__(self, n, cap=3e7):
        super().__init__()
        self.cap = cap
        self.register_buffer('mean', torch.zeros(n))
        self.register_buffer('var', torch.ones(n))
        self.register_buffer('count', torch.tensor(1e-2))

    @torch.no_grad()
    def update(self, x):
        m, v, n = x.mean(0), x.var(0, unbiased=False), x.shape[0]
        d, t = m - self.mean, self.count + n
        self.var = (self.var * self.count + v * n + d * d * self.count * n / t) / t
        self.mean = self.mean + d * n / t
        self.count = torch.clamp(t, max=self.cap)

    def forward(self, x): return ((x - self.mean) / torch.sqrt(self.var + 1e-3)).clamp(-6, 6)


class Actor(nn.Module):
    def __init__(self, no, na, hid, std=-1.6, gain=0.01):
        super().__init__()
        self.norm = Norm(no)
        self.net = mlp([no, *hid, na], gain)
        self.log_std = nn.Parameter(torch.full((na,), float(std)))

    def forward(self, o): return run(self.net, self.norm(o))


class Critic(nn.Module):
    def __init__(self, no, hid):
        super().__init__()
        self.norm = Norm(no)
        self.net = mlp([no, *hid, 1], 1.0)

    def forward(self, o): return run(self.net, self.norm(o)).squeeze(-1)


def logp(a, mu, log_std): return (-0.5 * ((a - mu) / log_std.exp()) ** 2 - log_std).sum(-1)


def gae(rew, val, nxt, done, gamma, lam):
    adv, last = torch.zeros_like(rew), torch.zeros(rew.shape[1])
    for t in reversed(range(len(rew))):
        last = rew[t] + gamma * nxt[t] - val[t] + gamma * lam * (1 - done[t]) * last
        adv[t] = last
    return adv


class PPO:
    def __init__(self, actor, critic, lr=3e-4, kl=0.015, epochs=3, mb=16384, ent=0.0005, lo=-3.2, hi=-0.7, extra=None):
        self.actor, self.critic, self.kl, self.epochs, self.mb, self.ent, self.lo, self.hi, self.extra = actor, critic, kl, epochs, mb, ent, lo, hi, extra
        self.lr = lr
        self.params = [p for p in actor.parameters() if p.requires_grad]
        self.opt = torch.optim.Adam(self.params, lr, eps=1e-5)
        self.vopt = torch.optim.Adam(critic.parameters(), 5e-4, eps=1e-5)

    def update(self, O, P, A, LP, ADV, RET, only_critic=False):
        n = len(O)
        ADV = (ADV - ADV.mean()) / (ADV.std() + 1e-6)
        with torch.no_grad(): old = torch.cat([self.actor(O[i:i + self.mb]) for i in range(0, n, self.mb)])
        s0 = self.actor.log_std.detach().clone()
        kls, vl, stop = [], [], only_critic
        for _ in range(self.epochs):
            perm = torch.randperm(n)
            for i in range(0, n - self.mb // 2, self.mb):
                k = perm[i:i + self.mb]
                v = self.critic(P[k])
                lv = (v - RET[k]).pow(2).mean()
                self.vopt.zero_grad(); lv.backward()
                nn.utils.clip_grad_norm_(self.critic.parameters(), 1.0)
                self.vopt.step(); vl.append(lv.item())
                if stop: continue
                o = O[k]
                mu = self.actor(o)
                ls = self.actor.log_std
                r = (logp(A[k], mu, ls) - LP[k]).exp()
                a = ADV[k]
                loss = -torch.min(r * a, r.clamp(0.8, 1.2) * a).mean() - self.ent * ls.sum()
                if self.extra: loss = loss + self.extra(o, mu, k)
                self.opt.zero_grad(); loss.backward()
                nn.utils.clip_grad_norm_(self.params, 1.0)
                self.opt.step()
                with torch.no_grad():
                    ls.clamp_(self.lo, self.hi)
                    kls.append(((((mu - old[k]) / s0.exp()) ** 2 + (ls - s0).exp() ** 2 - 1) * 0.5 - (ls - s0)).sum(-1).mean().item())
                stop = kls[-1] > 3 * self.kl
        if kls:
            m = np.mean(kls[-3:])
            if m > 1.5 * self.kl: self.lr = max(1e-5, self.lr / 1.2)
            elif m < 0.7 * self.kl: self.lr = min(1e-3, self.lr * 1.1)
            for g in self.opt.param_groups: g['lr'] = self.lr
        return np.mean(kls[-3:]) if kls else 0.0, np.mean(vl), len(kls)
