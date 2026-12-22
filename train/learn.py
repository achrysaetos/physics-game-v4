"""Teaches the balance controller: PPO with a motion prior, on sim/src/learn.rs. Everything that decides how the
body moves in the game is the small network this writes; the motion clips are only its examples.

RUSTFLAGS="-C target-cpu=native" cargo build --release --lib        (its own target dir)
python learn.py --run NAME [--from other/last.pt] [--set push=100 crouch=0.5 ...]
Checkpoints every few minutes and resumes by itself when started again with the same --run."""
import argparse, ctypes, json, os, shutil, struct, sys, time
# Idle torch workers must sleep while the solver runs, and big buffers must be reused rather than returned.
ENV = dict(OMP_WAIT_POLICY='PASSIVE', GOMP_SPINCOUNT='2000', MALLOC_MMAP_MAX_='0', MALLOC_TRIM_THRESHOLD_='100000000000', MALLOC_TOP_PAD_='268435456')
if __name__ == '__main__' and os.environ.get('OMP_WAIT_POLICY') != 'PASSIVE':
    os.execve(sys.executable, [sys.executable, *sys.argv], {**os.environ, **ENV})
import numpy as np
import torch
import torch.nn as nn

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
vp, sz = ctypes.c_void_p, ctypes.c_size_t
KNOBS = dict(push=0, speed=0, turn=0, crouch=0, hurt=0, vary=0, play_falls=0, load=0, still=1, effort=1, clip_start=0, smooth=1, slip=1, calm=1, care=1, arms=0, wall=0, limp=0, drives=0, down=0, jolt=0, run=0, guide=0, lead=2)
FLOOR = ('90_16', '90_17', '90_18', '140_01', '140_02', '140_03', '140_04', '140_08', '140_09', '139_16', '139_17', '139_18', '111_03', '133_01')
# Clips a calm grown-up would not produce, or that need furniture.
SKIP = ('13_01', '143_18', '113_15', '139_05', '111_36', '111_37', '111_29', '111_30', '77_19', '77_20', '77_22', '139_19', '139_20', '139_22', '105_24', '105_26', '105_16', '140_06', '140_07',
        '40_10', 'BentKnees_FW', 'Stiff_ID', 'Neutral_FR', 'Rushed_FW', 'Rushed_TR1', '82_10', 'StartStop_ID', '131_09', '131_10', '131_11', '131_12', '131_13', '131_14')
WEIGHT = {'137_28': 2.0, '77_02': 3, '113_21': 2, '111_28': 2, '40_11': 0.7, 'Neutral_ID': 2.0}


class School:
    def __init__(self, n, threads, hz, seed, lib, clips):
        self.lib = ctypes.CDLL(lib)
        self.lib.school_new.restype = vp
        d = np.load(clips)
        names = [k for k in d.files if k not in SKIP]
        raw = np.concatenate([d[k] for k in names]).astype(np.float32)
        ln = np.array([len(d[k]) for k in names], np.uint32)
        kind = np.array([k in FLOOR for k in names], np.uint32)
        mats = open(ROOT + '/spec/materials.json', 'rb').read()
        self.g = vp(self.lib.school_new(sz(n), sz(threads), ctypes.c_double(hz), ctypes.c_uint64(seed), mats, sz(len(mats)), raw.ctypes.data_as(vp), sz(len(raw)), ln.ctypes.data_as(vp), kind.ctypes.data_as(vp), sz(len(names))))
        o = (sz * 9)()
        self.lib.school_dims(self.g, o)
        self.no, self.np, self.na, self.ns, self.ni, _, self.wish, nex, _ = list(o)
        self.n = n
        f = lambda k: torch.zeros(n, k)
        self.obs, self.pri, self.sty, self.last, self.info = f(self.no), f(self.np), f(self.ns), f(self.np), f(self.ni)
        self.rew, self.done, self.ok = torch.zeros(n), torch.zeros(n, dtype=torch.uint8), torch.zeros(n, dtype=torch.uint8)
        self.examples = torch.zeros(nex, self.ns)
        frame = torch.zeros(nex, dtype=torch.int32)
        self.lib.school_examples(self.g, self.p(self.examples), self.p(frame))
        clip = np.searchsorted(np.cumsum(ln), frame.numpy(), side='right')
        self.calm = self.ns - 3
        calm = self.examples[:, self.calm].numpy() > 0.5
        arms = np.zeros(self.ns, np.uint8)
        self.lib.school_style_arms(self.g, arms.ctypes.data_as(vp))
        self.arms = torch.from_numpy(arms > 0)
        w = np.array([WEIGHT.get(names[c], 1.0) for c in clip]) * np.where(calm, 1, 1)
        # Half of the lessons are about standing calmly.
        w = np.where(calm, 0.5 * w / w[calm].sum(), 0.5 * w / w[~calm].sum())
        self.example_w = torch.tensor(w / w.sum(), dtype=torch.float32)
        print(f'{len(names)} clips, {nex} examples, {calm.mean():.2f} calm', flush=True)
        m = lambda k: (torch.zeros(k, dtype=torch.int64), torch.zeros(k))
        self.mo, self.ma, self.ms = m(self.no), m(self.na), m(self.ns)
        self.lib.school_mirrors(self.g, *[self.p(x) for x in (*self.mo, *self.ma, *self.ms)])

    @staticmethod
    def p(t): return vp(t.data_ptr())

    def task(self, k):
        x = torch.tensor([float(k[o]) for o in KNOBS])
        self.lib.school_task(self.g, self.p(x))
        back = torch.zeros(len(KNOBS))
        self.lib.school_task_now(self.g, self.p(back))
        assert torch.equal(x, back), (x, back)
    def levels(self, lo, hi): self.lib.school_levels(self.g, ctypes.c_double(lo), ctypes.c_double(hi))
    def start(self): self.lib.school_start(self.g, self.p(self.obs), self.p(self.pri))
    def step(self, a): self.lib.school_step(self.g, self.p(a), *[self.p(x) for x in (self.obs, self.pri, self.rew, self.done, self.sty, self.ok, self.last, self.info)])


def mlp(sizes, gain):
    l = []
    for i in range(len(sizes) - 1):
        k = nn.Linear(sizes[i], sizes[i + 1])
        nn.init.orthogonal_(k.weight, gain if i == len(sizes) - 2 else 2 ** 0.5)
        nn.init.zeros_(k.bias)
        l += [k, nn.ELU()]
    return nn.Sequential(*l[:-1])


class Norm(nn.Module):
    """Running mean and spread. Entries in `fixed` pass through as they are: wishes are nearly always zero."""
    def __init__(self, n, fixed=None):
        super().__init__()
        self.register_buffer('mean', torch.zeros(n))
        self.register_buffer('var', torch.ones(n))
        self.register_buffer('count', torch.tensor(1e-2))
        self.fixed = fixed

    def update(self, x):
        m, v, n = x.mean(0), x.var(0, unbiased=False), x.shape[0]
        d, t = m - self.mean, self.count + n
        self.var.copy_((self.var * self.count + v * n + d * d * self.count * n / t) / t)
        self.mean.add_(d * n / t)
        self.count.copy_(torch.clamp(t, max=3e7))
        if self.fixed: self.mean[self.fixed] = 0; self.var[self.fixed] = 1

    def scale(self): return 1 / torch.sqrt(self.var + 1e-3)
    def forward(self, x): return ((x - self.mean) * self.scale()).clamp(-5, 5)


class Agent(nn.Module):
    def __init__(self, g, hid, vhid, std):
        super().__init__()
        self.no, self.npv = Norm(g.no, slice(g.wish, g.no)), Norm(g.np, slice(g.wish, g.no))
        self.pi, self.v = mlp([g.no, *hid, g.na], 0.01), mlp([g.np, *vhid, 1], 1.0)
        self.log_std = nn.Parameter(torch.full((g.na,), float(np.log(std))))
        self.register_buffer('rm', torch.tensor(0.0))
        self.register_buffer('rs', torch.tensor(1.0))


def revive(net, norm, opt, n):
    """Inputs a lesson never used are still at their random start and would shout once they come alive, so mute them."""
    w = net[0].weight
    fresh = (opt.state[w]['exp_avg_sq'].abs().sum(0) == 0) | (norm.var < 1e-4)
    w.data[:, fresh] = 0
    norm.var[norm.var < 1e-4] = 1.0
    if fresh.any(): print(f'{fresh.sum().item()} new inputs of {n}', flush=True)


def load(module, state):
    own = module.state_dict()
    for k, v in state.items():
        if v.shape == own[k].shape: own[k].copy_(v)
        else:
            own[k].zero_()
            own[k][tuple(slice(0, n) for n in v.shape)] = v


def export(ag, path):
    lin = [m for m in ag.pi if isinstance(m, nn.Linear)]
    with open(path + '.tmp', 'wb') as f:
        f.write(b'PGP1' + struct.pack('<II', ag.no.mean.numel(), len(lin)))
        f.write(ag.no.mean.numpy().astype('<f4').tobytes())
        f.write(ag.no.scale().numpy().astype('<f4').tobytes())
        for l in lin:
            r, c = l.weight.shape
            f.write(struct.pack('<II', r, c) + l.weight.detach().numpy().astype('<f4').tobytes() + l.bias.detach().numpy().astype('<f4').tobytes())
    os.replace(path + '.tmp', path)


amp = lambda: torch.autocast('cpu', torch.bfloat16)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--run', required=True)
    ap.add_argument('--from', dest='src', default='')
    ap.add_argument('--set', nargs='*', default=[])
    ap.add_argument('--envs', type=int, default=2048)
    ap.add_argument('--steps', type=int, default=24)
    ap.add_argument('--threads', type=int, default=4)
    ap.add_argument('--hz', type=float, default=960)
    ap.add_argument('--minutes', type=float, default=60)
    ap.add_argument('--style', type=float, default=1.5)
    ap.add_argument('--gamma', type=float, default=0.98)
    ap.add_argument('--kl', type=float, default=0.02)
    ap.add_argument('--std', type=float, default=0.2)
    ap.add_argument('--epochs', type=int, default=4)
    ap.add_argument('--batches', type=int, default=4)
    ap.add_argument('--hid', type=int, nargs='*', default=[512, 256, 128])
    ap.add_argument('--vhid', type=int, nargs='*', default=[512, 256, 128])
    ap.add_argument('--level', type=float, nargs=2, default=[0.0, 0.3])
    ap.add_argument('--lib', default='/tmp/tgt/release/libsim.so')
    ap.add_argument('--clips', default='/tmp/train/clips.npz')
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--entropy', type=float, default=0.0015)
    a = ap.parse_args()
    torch.set_num_threads(a.threads)
    torch.manual_seed(a.seed)
    out = f'/tmp/train/{a.run}'
    os.makedirs(out, exist_ok=True)
    g = School(a.envs, a.threads, a.hz, a.seed + int(time.time()) % 1000 * 7, a.lib, a.clips)
    knobs = dict(KNOBS, push=150, speed=1.3, turn=1, crouch=0.6, vary=1, still=0.5, clip_start=0.6)
    knobs.update({k: float(v) for k, v in (x.split('=') for x in a.set)})
    g.task(knobs)
    ag = Agent(g, a.hid, a.vhid, a.std)
    disc, dn = mlp([g.ns, 256, 128, 1], 1.0), Norm(g.ns)
    dn.update(g.examples)
    dn.mean[-1], dn.var[-1] = 0.5, 0.25
    actor = [*ag.pi.parameters(), ag.log_std]
    opt = torch.optim.Adam(actor, 3e-4, eps=1e-5)
    vopt = torch.optim.Adam(ag.v.parameters(), 7e-4, eps=1e-5)
    dopt = torch.optim.Adam(disc.parameters(), 1e-4, weight_decay=1e-3)
    lr, it, total = 3e-4, 0, 0
    src = out + '/last.pt' if os.path.exists(out + '/last.pt') else a.src
    if src:
        c = torch.load(src, weights_only=False)
        load(ag, c['ag']); load(disc, c['disc'])
        it, total, lr = c['it'], c['total'], c['lr']
        for o, k in ((opt, 'opt'), (vopt, 'vopt')): o.load_state_dict(c[k])
        if c['disc']['0.weight'].shape[1] == g.ns: dopt.load_state_dict(c['dopt'])
        if src != out + '/last.pt': revive(ag.pi, ag.no, opt, 'the controller'); revive(ag.v, ag.npv, vopt, 'the critic')
        a.level = [max(0, c['lvl'] - 0.25), min(1, c['lvl'] + 0.25)]
        if src != out + '/last.pt' and a.std > 0: ag.log_std.data.clamp_(min=float(np.log(a.std)))
        print('from', src, f'{total/1e6:.0f}M', flush=True)
    g.levels(*a.level)
    g.start()
    json.dump(dict(vars(a), knobs=knobs), open(out + '/args.json', 'a')); open(out + '/args.json', 'a').write('\n')
    T, N = a.steps, a.envs
    B = lambda *k: torch.zeros(T, N, *k)
    bo, bp, ba, bs, blast = B(g.no), B(g.np), B(g.na), B(g.ns), {}
    bmu, blp, br, bdone, bok, bv = B(g.na), B(), B(), B(), torch.zeros(T, N, dtype=torch.uint8), B()
    (oi, os_), (ai, as_), (si, ss) = g.mo, g.ma, g.ms
    replay, ends, style_mean = [], [], 0.3
    log = open(out + '/log.txt', 'a')
    t0 = saved = kept = time.time()
    if not src: ag.no.update(g.obs); ag.npv.update(g.pri)
    while time.time() - t0 < a.minutes * 60:
        tick = time.time()
        with torch.no_grad():
            std = ag.log_std.exp()
            blast.clear()
            sim_t = 0
            for t in range(T):
                bo[t], bp[t] = g.obs, g.pri
                with amp(): mu = ag.pi(ag.no(g.obs))
                bmu[t] = mu.float()
                ba[t] = bmu[t] + std * torch.randn_like(bmu[t])
                blp[t] = (-0.5 * ((ba[t] - bmu[t]) / std) ** 2 - ag.log_std).sum(-1)
                s = time.time(); g.step(ba[t]); sim_t += time.time() - s
                bs[t], br[t], bdone[t], bok[t] = g.sty, g.rew, g.done.float(), g.ok
                cut = torch.nonzero(g.done == 2).flatten()
                if len(cut): blast[t] = (cut, g.last[cut].clone())
                for i in torch.nonzero(g.done).flatten().tolist(): ends.append(np.r_[g.info[i].numpy(), float(g.done[i] == 1)])
            val = lambda x: ag.v(ag.npv(x)).squeeze(-1).float() * ag.rs + ag.rm
            with amp():
                d = disc(dn(bs.view(T * N, g.ns))).view(T, N).float()
                bv.copy_(val(bp.view(T * N, g.np)).view(T, N))
                nv = torch.cat([bv[1:], val(g.pri)[None]])
                for t, (cut, x) in blast.items(): nv[t, cut] = val(x)
            style = (1 - 0.25 * (d - 1) ** 2).clamp(min=0)
            ok = (bok & 1).bool()
            if ok.any(): style_mean = style[ok].mean().item()
            # Catching a shove is not in the examples, so the prior has less say right after one.
            style = torch.where(ok, style, torch.full_like(style, style_mean)) * torch.where((bok & 2) > 0, 0.6, 1.0) * (bok < 4)
            rew = 0.05 * (br + a.style * style)
            nv = torch.where(bdone == 1, torch.zeros_like(nv), nv)
            adv, last = B(), torch.zeros(N)
            for t in reversed(range(T)):
                last = rew[t] + a.gamma * nv[t] - bv[t] + a.gamma * 0.95 * (bdone[t] == 0) * last
                adv[t] = last
            ret = adv + bv
            ag.rm += 0.05 * (ret.mean() - ag.rm); ag.rs += 0.05 * (ret.std() - ag.rs)
        roll_t = time.time() - tick
        f = lambda x: x.view(T * N, *x.shape[2:])
        O, P, A, MU, LP, ADV, RET, M = map(f, (bo, bp, ba, bmu, blp, adv, (ret - ag.rm) / ag.rs, bs))
        ADV = ((ADV - ADV.mean()) / (ADV.std() + 1e-6)).clamp(-5, 5)
        with torch.no_grad(): On, Pn = ag.no(O), ag.npv(P)
        std0 = std.clone()
        kls, vls, stop, mb = [], [], False, T * N // a.batches
        for ep in range(a.epochs):
            perm = torch.randperm(T * N)
            for i in range(0, T * N - mb + 1, mb):
                k = perm[i:i + mb]
                with amp(): v = ag.v(Pn[k]).squeeze(-1)
                lv = ((v.float() - RET[k]) ** 2).mean()
                vopt.zero_grad(); lv.backward()
                nn.utils.clip_grad_norm_(ag.v.parameters(), 1.0)
                vopt.step(); vls.append(lv.item())
                if stop: continue
                q = len(k) // 4
                on = On[k]
                om = ag.no(O[k[:q]][:, oi] * os_)
                with amp(): mu = ag.pi(torch.cat([on, om]))
                mu = mu.float()
                mum, mu = mu[len(k):], mu[:len(k)]
                std = ag.log_std.exp()
                lp = (-0.5 * ((A[k] - mu) / std) ** 2 - ag.log_std).sum(-1)
                r = (lp - LP[k]).exp()
                lpi = -torch.min(r * ADV[k], r.clamp(0.8, 1.2) * ADV[k]).mean()
                sym = ((mum - (mu[:q][:, ai] * as_).detach()) ** 2).mean()
                big = ((mu.abs() - 2.0).clamp(min=0) ** 2).sum(-1).mean()
                loss = lpi + 1.0 * sym - a.entropy * ag.log_std.sum() + 0.1 * big
                opt.zero_grad(); loss.backward()
                nn.utils.clip_grad_norm_(actor, 1.0)
                opt.step()
                ag.log_std.data.clamp_(-3.0, -0.5)
                with torch.no_grad(): kl = (torch.log(std / std0) + (std0 ** 2 + (mu - MU[k]) ** 2) / (2 * std ** 2) - 0.5).sum(-1).mean().item()
                kls.append(kl)
                if kl > 2.5 * a.kl: stop = True
        kl = np.mean(kls[-2:])
        lr = max(1e-5, lr / 1.3) if kl > 1.6 * a.kl else min(1.5e-3, lr * 1.15) if kl < 0.7 * a.kl else lr
        for q in opt.param_groups: q['lr'] = lr
        with torch.no_grad(): ag.no.update(O); ag.npv.update(P)
        good = torch.nonzero(f(ok)).flatten()
        if len(good) > 1000:
            replay.append(M[good[torch.randperm(len(good))[:4096]]].clone())
            replay = replay[-40:]
            pool = torch.cat(replay)
            for _ in range(3):
                n = 2048
                fake, real = pool[torch.randint(len(pool), (n,))], g.examples[torch.multinomial(g.example_w, n, replacement=True)]
                flip = torch.rand(n, 1) < 0.5
                real = torch.where(flip, real[:, si] * ss, real)
                hide = torch.rand(n, 1) < fake[:, -1].mean().clamp(0.02, 0.98)
                real = torch.where(hide & g.arms, 0.0, real)
                real[:, -1:] = hide.float()
                x = (dn(real) + 0.03 * torch.randn(n, g.ns)).requires_grad_(True)
                dr, df = disc(x), disc(dn(fake) + 0.03 * torch.randn(n, g.ns))
                gp = torch.autograd.grad(dr.sum(), x, create_graph=True)[0].pow(2).sum(-1).mean()
                dl = ((dr - 1) ** 2).mean() + ((df + 1) ** 2).mean() + 6 * gp
                dopt.zero_grad(); dl.backward(); dopt.step()
        it += 1
        total += T * N
        if it % 20 == 0 or it < 3:
            ends = ends[-1500:]
            e = np.array(ends) if ends else np.zeros((1, g.ni + 1))
            n = np.maximum(e[:, 19], 1)
            m = (e[:, :19] * 1.0).sum(0) / n.sum()
            lvl = e[:, 20].mean()
            c = bs[..., g.calm] > 0.5
            s = (f'{it} {total/1e6:.1f}M {(time.time()-t0)/60:.0f}min fps {T*N/(time.time()-tick):.0f} sim {T*N/sim_t:.0f} roll {roll_t:.2f} of {time.time()-tick:.2f} | lvl {lvl:.2f} fell {e[:,-1].mean():.2f} len {n.mean()/30:.1f}s | rew {m[0]:.2f} vel {m[1]:.2f} head {m[2]:.2f} h {m[3]:.2f}({m[18]:.2f}) up {m[4]:.2f} '
                 f'slip {m[5]:.3f} eff {m[6]:.2f} pow {m[7]:.2f} rate {m[8]:.1f} jerk {m[9]:.1f} bang {m[10]:.2f} steps {m[11]*30:.2f}/s lift {m[12]:.3f} footv {m[13]:.3f} over {m[14]:.2f} calm {m[15]:.2f} led {m[16]/max(m[17],1e-6):.2f}x{m[17]:.2f} | '
                 f'style {style_mean:.2f} calm {style[c & ok].mean().item() if (c & ok).any() else 0:.2f} D {dr.mean().item():.2f}/{df.mean().item():.2f} | kl {kl:.3f}/{len(kls)} lr {lr:.1e} std {ag.log_std.exp().mean():.3f} vl {np.mean(vls):.3f} V {ag.rm:.2f}+-{ag.rs:.2f}')
            print(s, flush=True); log.write(s + '\n'); log.flush()
        if time.time() - saved > 120 or time.time() - t0 >= a.minutes * 60:
            saved = time.time()
            lvl = float(np.mean([x[20] for x in ends[-1500:]])) if ends else 0.0
            torch.save(dict(ag=ag.state_dict(), disc=disc.state_dict(), opt=opt.state_dict(), vopt=vopt.state_dict(), dopt=dopt.state_dict(), lvl=lvl, it=it, total=total, lr=lr, hid=a.hid), out + '/new.pt')
            os.replace(out + '/new.pt', out + '/last.pt')
            export(ag, out + '/last.bin')
            if time.time() - kept > 900 and os.path.isdir('/mnt/project-files/body'):
                kept = time.time()
                keep = f'/mnt/project-files/body/a/{a.run}'
                os.makedirs(keep, exist_ok=True)
                for x in ('last.pt', 'last.bin', 'log.txt', 'args.json'): shutil.copy(f'{out}/{x}', keep + '/')
            if total // 25e6 != (total - T * N * 50) // 25e6: export(ag, out + f'/{int(total/1e6)}M.bin')


if __name__ == '__main__': main()
