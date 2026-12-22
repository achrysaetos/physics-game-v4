"""Lesson one: follow motion clips under real delays, limits and shoves. Resumable.

RUSTFLAGS="-C target-cpu=native" cargo build --profile quick --lib --target-dir target/native
python follow.py --run NAME --clips clips.bin [--from last.pt] --minutes 60
"""
import argparse, ctypes, fnmatch, os, struct, time
os.environ.setdefault('OMP_WAIT_POLICY', 'PASSIVE')
import numpy as np
import torch
from net import *

# Practice share per second of clip. Standing is short in the library and long in the game.
SHARE = [('Neutral_ID', 10), ('StartStop_ID', 6), ('40_1*', 3), ('137_28', 3), ('139_0[234]', 4), ('139_2[67]', 4), ('77_0[24]', 4), ('111_28', 5), ('113_21', 5), ('141_20', 1), ('23_14', .3), ('82_08', 3), ('140_06', 0), ('140_07', 0),
         ('83_*', 5), ('76_*', 2.5), ('69_1[6-9]', 3), ('StartStop_*', 0.6), ('Neutral_*', 0.5), ('Crouched_ID', 2), ('Crouched_*', 0.35), ('132_13', 0.4), ('91_2[456]', 0.6), ('91_59', 3), ('22_12', 3), ('23_12', 3), ('104_13', 2), ('16_*', 2), ('133_1*', 2), ('131_0*', 2),
         # Lying, sitting and tumbling have their own lesson later.
         ('114_*', 0), ('140_*', 0), ('111_0*', 0), ('111_12', 0), ('82_05', 0), ('113_08', 0), ('77_1[678]', 0), ('90_*', 0), ('80_08', 0), ('*', 1)]


def shares(path):
    b = open(path, 'rb').read()
    n, at, w = struct.unpack('<I', b[4:8])[0], 8, []
    for _ in range(n):
        k = struct.unpack('<I', b[at:at + 4])[0]
        name = b[at + 4:at + 4 + k].decode()
        t = struct.unpack('<I', b[at + 4 + k:at + 8 + k])[0]
        at += 8 + k + t * 74 * 4
        w.append(next(v for p, v in SHARE if fnmatch.fnmatch(name, p)))
    return b, np.array(w, np.float32)


class Follow:
    def __init__(self, n, threads, hz, seed, lib, clips):
        self.lib = ctypes.CDLL(lib)
        self.lib.follow_new.restype = vp
        self.lib.follow_rows.restype = ctypes.c_size_t
        d = (ctypes.c_size_t * 7)()
        self.lib.follow_dims(d)
        self.no, self.np, self.na, self.ni, self.nself, self.ns, self.nr = list(d)
        b, w = shares(clips)
        m = open(ROOT + '/spec/materials.json', 'rb').read()
        self.g = vp(self.lib.follow_new(ctypes.c_size_t(n), ctypes.c_size_t(threads), ctypes.c_double(hz), ctypes.c_uint64(seed), b, ctypes.c_size_t(len(b)), w.ctypes.data_as(vp), m, ctypes.c_size_t(len(m))))
        self.n = n
        f = lambda k: torch.zeros(n, k)
        self.obs, self.pri, self.last, self.info, self.rew, self.done = f(self.no), f(self.np), f(self.np), f(self.ni), torch.zeros(n), torch.zeros(n, dtype=torch.uint8)
        self.state = f(self.ns)
        self.lib.follow_observe(self.g, ptr(self.obs), ptr(self.pri))

    def task(self, push, vary, hurt, load, effort, hop):
        t = torch.tensor([push, vary, hurt, load, effort, hop], dtype=torch.float32)
        self.lib.follow_task(self.g, ptr(t))

    def step(self, a):
        a = a.contiguous()
        self.lib.follow_step(self.g, ptr(a), *[ptr(x) for x in (self.obs, self.pri, self.rew, self.done, self.last, self.info, self.state)])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--run', default='a')
    ap.add_argument('--clips', default='/tmp/work/clips.bin')
    ap.add_argument('--from', dest='src', default='')
    ap.add_argument('--envs', type=int, default=4096)
    ap.add_argument('--hz', type=float, default=1000)
    ap.add_argument('--steps', type=int, default=16)
    ap.add_argument('--minutes', type=float, default=60)
    ap.add_argument('--push', type=float, default=-1, help='largest shove, N s for 75 kg; default grows with skill')
    ap.add_argument('--gamma', type=float, default=0.97)
    ap.add_argument('--threads', type=int, default=4)
    ap.add_argument('--lib', default=ROOT + '/sim/target/native/quick/libsim.so')
    a = ap.parse_args()
    torch.set_num_threads(a.threads)
    torch.manual_seed(1)
    out = f'/tmp/train/{a.run}'
    os.makedirs(out, exist_ok=True)
    g = Follow(a.envs, a.threads, a.hz, int(time.time()) if a.src else 1, a.lib, a.clips)
    actor, critic = Actor(g.no, g.na, (768, 512, 256)), Critic(g.np, (768, 512, 256))
    ppo = PPO(actor, critic)
    lvl, it, total = 0.0, 0, 0
    if a.src:
        c = torch.load(a.src, weights_only=False)
        actor.load_state_dict(c['actor']); critic.load_state_dict(c['critic'])
        lvl, it, total = c['lvl'], c['it'], c['total']
        ppo.opt.load_state_dict(c['opt']); ppo.vopt.load_state_dict(c['vopt']); ppo.lr = c['lr']
    else:
        actor.norm.update(g.obs); critic.norm.update(g.pri)

    def task(): g.task(a.push if a.push >= 0 else 100 * lvl, 0.3 + 0.7 * lvl, 0.15 * lvl, 0.25 * lvl, 0.3 + 0.7 * lvl, 0.12)
    task()
    T, N = a.steps, a.envs
    B = lambda k: torch.zeros(T, N, k)
    bo, bp, ba = B(g.no), B(g.np), B(g.na)
    blp, br, bd, bv, bn = [torch.zeros(T, N) for _ in range(5)]
    falls = seen = 0
    ends = []
    t0, first = time.time(), it
    log = open(out + '/log.txt', 'a')
    while time.time() - t0 < a.minutes * 60:
        tick = time.time()
        sim_t = 0
        with torch.no_grad():
            v = critic(g.pri)
            for t in range(T):
                bo[t], bp[t] = g.obs, g.pri
                mu = actor(g.obs)
                act = mu + actor.log_std.exp() * torch.randn_like(mu)
                ba[t], blp[t], bv[t] = act, logp(act, mu, actor.log_std), v
                s = time.time(); g.step(act); sim_t += time.time() - s
                br[t], bd[t] = g.rew, (g.done > 0).float()
                v = critic(g.pri)
                cut = torch.nonzero(g.done == 2).flatten()
                nv = torch.where(g.done == 1, 0.0, v)
                if len(cut): nv[cut] = critic(g.last[cut])
                bn[t] = nv
                falls += (g.done == 1).sum().item(); seen += N
                e = torch.nonzero(g.done).flatten()
                if len(e): ends.append(g.info[e].numpy().copy())
            adv = gae(br * 0.1, bv, bn, bd, a.gamma, 0.95)
        f = lambda x: x.reshape(T * N, *x.shape[2:])
        roll = time.time() - tick
        kl, vl, nk = ppo.update(f(bo), f(bp), f(ba), f(blp), f(adv), f(adv + bv), it - first < 3)
        actor.norm.update(f(bo)[::4]); critic.norm.update(f(bp)[::4])
        it += 1
        total += T * N
        if it % 20 == 0 or it - first < 4:
            e = np.concatenate(ends[-200:]) if ends else np.zeros((1, g.ni))
            m = (e[:, :13] / np.maximum(e[:, 13:14], 1)).mean(0)
            pm = falls / max(1, seen * 0.02 / 60); falls = seen = 0
            s = (f'{it} {total / 1e6:.0f}M {(time.time() - t0) / 60:.1f}min {T * N / (time.time() - tick) / 1e3:.1f}k/s sim {T * N / sim_t / 1e3:.0f}k roll {roll:.2f}s lvl {lvl:.2f} falls/min {pm:.2f} len {e[:, 13].mean() * 0.02:.1f}s '
                 f'rew {m[0]:.3f} joint {m[1]:.2f} key {m[2]:.2f} root {m[3]:.2f} tilt {m[4]:.2f} vel {m[5]:.2f} slip {m[6]:.3f} eff {m[7]:.2f} pow {m[8]:.2f} rate {m[9]:.1f} jerk {m[10]:.1f} hit {m[11]:.2f} off {m[12] * 100:.1f}cm '
                 f'kl {kl:.4f}/{nk} lr {ppo.lr:.1e} std {actor.log_std.exp().mean():.3f} vl {vl:.4f}')
            print(s, flush=True); log.write(s + '\n'); log.flush()
            ends = ends[-200:]
            if pm < 2.5 and lvl < 1 and it - first > 10: lvl = min(1.0, lvl + 0.02)
            elif pm > 6 and lvl > 0: lvl = max(0.0, lvl - 0.01)
            task()
        if it % 100 == 0:
            torch.save(dict(actor=actor.state_dict(), critic=critic.state_dict(), opt=ppo.opt.state_dict(), vopt=ppo.vopt.state_dict(), lr=ppo.lr, lvl=lvl, it=it, total=total), out + '/tmp.pt')
            os.replace(out + '/tmp.pt', out + '/last.pt')
        if it % 400 == 0: g.lib.follow_worst(g.g)


if __name__ == '__main__': main()
