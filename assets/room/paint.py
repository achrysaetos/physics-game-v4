"""Paints every surface of the room. Run: paint.py [name ...]. Positions follow layout.py, so marks sit where they were made."""
import math, os, resource, sys, time
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as ndi
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import layout as LY
from texlib import *

JOBS = {}


def job(f): JOBS[f.__name__] = f; return f


def grey(c, k): return mix(c, lum(c)[..., None] * np.ones(3, f32), k)
def tone(c, target, sat=1.0, con=1.0):
    """Shift a scan to a target average colour, keeping (or scaling) its contrast."""
    L = np.clip(lum(c) / lum(c).mean(), 1e-3, 8)[..., None]; hue = np.clip(c / (c.mean((0, 1)) + 1e-6) / L, .5, 2)
    return L ** con * (1 + (hue - 1) * sat) * np.asarray(target, f32)


def sole(d, k, x, y, rot, s=1.0, left=True, worn=0.0, rng=None):
    """One boot print: outline lobes cut by tread bars."""
    c, si = math.cos(rot), math.sin(rot); m = -1 if left else 1
    tr = lambda u, v: ((x + (u * c - v * m * si) * s) * k, (y + (u * si + v * m * c) * s) * k)
    front = [(-.02, -.040), (.03, -.047), (.08, -.046), (.12, -.034), (.145, -.010), (.140, .018), (.11, .040), (.06, .049), (.01, .044), (-.02, .036)]
    heel = [(-.135, -.030), (-.10, -.036), (-.06, -.034), (-.06, .032), (-.10, .035), (-.135, .028), (-.147, 0)]
    for poly in (front, heel): d.polygon([tr(*p) for p in poly], fill=255)
    for i in range(12):
        u = -.14 + i * .026
        a, b = tr(u, -.06), tr(u + .012, .06); mid = tr(u + .018, 0)
        d.line([a, mid, b], fill=0, width=max(1, int(.007 * k * s)))


@job
def floor():
    x0, z0 = LY.WX0, LY.ZN - LY.PL - LY.BR; W, H = 6.233 + 6.33, 7.966; S = Surf(W, H, 4096 / W, 1); r = np.random.default_rng(3)
    X, Z = S.X + x0, S.Y + z0
    big, mid, fine = S.n(3.0, 1), S.n(.7, 2), S.n(.12, 3, 1.4)
    c1, n1, r1 = S.hexed('concrete_floor_worn_001', 3.0, 1); c2, n2, r2 = S.hexed('scuffed_cement', 1.62, 2); c3, n3, r3 = S.hexed('garage_floor', 1.89, 3)
    c4, n4, r4 = S.hexed('dirty_concrete', 3.0, 4)
    w1, w2, w3 = S.wear('concrete_floor_02', 4.2, 41), S.wear('dirty_concrete', 5.5, 42), S.wear('rough_plasterbrick_05', 3.4, 43)
    c1, c2, c3, c4 = S.calm(c1, .85), S.calm(c2, .85), S.calm(c3, .85), S.calm(c4, .8)      # floated concrete is calm; its history is laid over it below
    S.lay(tone(c1, (.232, .219, .198), .4, 1.15), .28 + .5 * r1, n1 * 1.1)
    S.lay(tone(c2, (.250, .236, .213), .5, 1.2), .35 + .5 * r2, n2 * 1.1, mask=smooth(-.8, 1.2, .5 * w3 + .9 * big) * .85)
    S.lay(tone(c3, (.208, .195, .175), .5, 1.2), .28 + .5 * r3, n3 * 1.1, mask=smooth(.0, 1.6, .6 * w1 + .7 * S.n(1.6, 44)) * .7)
    S.lay(tone(c4, (.282, .267, .240), .6, 1.0), .4 + .5 * r4, n4, mask=smooth(.5, 1.9, .6 * w2 + .8 * big) * .7)
    S.col *= (1 + .06 * big + .02 * w1 + .02 * w3)[..., None]
    # each pour set a little differently, and the float left long shallow swirls
    for a0, a1, b0, b1, k in ((-9, -1.2, -9, -.905, .97), (-1.2, 2.86, -9, -.905, 1.035), (2.86, 9, -9, -.905, .985), (-9, -1.2, -.905, 9, 1.02), (-1.2, 2.86, -.905, 9, .965), (2.86, 9, -.905, 9, 1.02)): S.col[(X >= a0) & (X < a1) & (Z >= b0) & (Z < b1)] *= k
    fl_, rd_ = S.trowel(45, 420, .9, .8, 1.6, 3.0); S.col *= (1 + .016 * fl_ + .03 * rd_)[..., None]; S.rgh = S.rgh + .02 * fl_

    # the ghost of the old shop floor: black adhesive in the front bay, stopping dead where the counter stood
    comb = .5 + .5 * np.sin((X * .94 + Z * .34 + .02 * mid) * 2 * math.pi / .011)
    box = np.maximum(np.abs(X + 3.62) - .36, np.abs(Z + .85) - 1.55); counter = smooth(.0, .012, box)
    zone = smooth(-1.10, -1.16, X) * counter * smooth(.1, .5, .75 * w1 + .5 * w3 + .45 * big + .7 * smooth(-1.5, -5, X) - .55)
    ti, tj = np.floor((X + 5.98) / .305).astype(int), np.floor((Z + 3.72) / .305).astype(int); own = np.random.default_rng(46).uniform(-1, 1, (48, 48))[ti % 48, tj % 48].astype(f32)      # it held one-foot tiles, and each came up in its own way
    jd = np.minimum(np.abs(((X + 5.98) / .305 + .5) % 1 - .5), np.abs(((Z + 3.72) / .305 + .5) % 1 - .5)) * .305; bed = smooth(-1.10, -1.16, X) * counter; near = smooth(-1.2, -4.6, X); stuck = bed * smooth(.35, .75, .55 * own + .35 * near + .35 * S.n(.9, 47) + .18 * w3 + .22) * (1 - .8 * np.exp(-(jd / .0035) ** 2))
    ghost = bed * smooth(-.3, .8, S.n(.7, 48) + .8 * near); S.col *= (1 - .20 * np.exp(-(jd / .0022) ** 2) * ghost * (1 - stuck) + .05 * own * ghost)[..., None]
    S.lay(tone(c2, (.070, .062, .054), .4, .8) * (.75 + .4 * comb)[..., None], .42 + .2 * r2, None, .0006 * comb, stuck * (.34 + .24 * np.tanh(w3 + .8 * mid)))
    edge = np.exp(-(box / .012) ** 2); S.col *= (1 - .45 * edge * smooth(-.6, .5, w1))[..., None]
    # bay joints line up with the column
    for v, c in ((X, -1.2), (X, 2.86), (Z, -.905)):
        dd = np.abs(v - c - .002 * S.n(.6, 9)); j = smooth(.0045, .0025, dd); S.hgt -= .004 * j; S.lay((.09, .083, .074), .9, mask=j * .85); S.col *= (1 - .18 * np.exp(-(dd / .03) ** 2))[..., None]
    # hairline cracks running from the column and across a bay
    def cracks(d, k):
        for a, b, am in (((-1.0, -.72), (.95, .62), .5), ((-1.41, -1.08), (-2.7, -3.75), .6), ((2.86, 1.2), (5.9, 2.3), .5), ((-5.9, 1.4), (-3.4, 2.2), .4), ((.95, .62), (1.5, 2.0), .3)):
            p = wander(a[0] - x0, a[1] - z0, b[0] - x0, b[1] - z0, am, 160, r); d.line([(u * k, v * k) for u, v in p], fill=255, width=max(1, int(.0022 * k)))
    c = S.draw(cracks); S.hgt -= .0015 * c; S.col *= (1 - .55 * c)[..., None]; S.col *= (1 - .10 * ndi.gaussian_filter(c, 7) / .2)[..., None].clip(.8, 1)
    # stains: oil by the door, water under the mixing bucket, a rust ring
    for x, z, rad, k in ((-4.9, .75, .34, .55), (-5.35, .2, .22, .4), (.75, -2.55, .42, .30), (3.4, .35, .30, .28), (-2.2, 1.2, .26, .3), (5.35, -.55, .2, .25)):
        d = np.hypot(X - x, (Z - z) * 1.25) / rad + .35 * S.n(.35, int(100 * rad)); m = smooth(1.05, .75, d); rim = np.exp(-((d - .9) / .06) ** 2)
        S.col *= (1 - k * m * .8 - .22 * rim * k)[..., None]; S.rgh = S.rgh * (1 - .25 * m)
    ring = np.exp(-((np.hypot(X - .40, Z + 2.52) - .146) / .006) ** 2) * smooth(-1, .5, S.n(.2, 12)); S.lay((.36, .34, .31), .8, mask=ring * .55)
    ring = np.exp(-((np.hypot(X - 5.42, Z - .82) - .081) / .003) ** 2) * smooth(-.8, .4, S.n(.15, 13)); S.lay((.17, .085, .04), .75, mask=ring * .7)

    # plaster dust: heavy under the hacked wall, thin everywhere, swept in arcs, trodden about
    dN = Z + 3.75; hack = smooth(-4.9, -4.2, X) * smooth(.9, .2, X)
    dust = .92 * np.exp(-dN / .42) * hack + .30 * np.exp(-dN / 1.1) * hack
    foot_ = (np.maximum(np.abs(X + 1.2), np.abs(Z + .9)) - .2 - .004 * S.n(.05, 61)).clip(0); S.col *= (1 - .50 * np.exp(-(foot_ / .007) ** 2) - .22 * np.exp(-foot_ / .040))[..., None]; S.lay(tone(c2, (.33, .315, .285), .5, 1.1), .9, None, .0006, mask=smooth(.030, .0, foot_ + .022 * S.n(.05, 62) + .02 * S.n(.25, 63)) * smooth(.1, .8, S.n(.3, 64)) * .45)
    for d in (dN, 3.75 - Z, 6 - X, X + 6): dust = dust + .30 * np.exp(-np.clip(d, 0, None) / .07) + .06 * np.exp(-np.clip(d, 0, None) / .4)
    dust += .22 * np.exp(-((X - 1.6) / .16) ** 2) * (Z > .9) + .08 * np.exp(-(np.hypot(X + 1.2, Z + .9) - .28).clip(0) / .05)
    dust += .13 * smooth(-.6, 1.6, .5 * w2 + .7 * S.n(1.3, 14)) + .06
    sweep = np.zeros_like(dust)
    for cx, cz, rad in ((-2.6, -1.0, 1.35), (-1.9, -.9, 1.5), (-1.0, -1.3, 1.25), (-.3, -1.05, 1.3), (-3.6, -1.2, 1.2), (3.0, -1.0, 1.4), (2.2, -.9, 1.2)):
        q = np.hypot(X - cx, Z - cz); an = np.arctan2(Z - cz, X - cx); w = smooth(rad + .22, rad + .18, q) * smooth(rad - .22, rad - .16, q) * smooth(-2.9, -2.5, an) * smooth(-.3, -.8, an)
        str_ = noise(1, 4096, 24, 1.0, int(cx * 100) + 900)[0]; band = str_[((q * 900) % 4096).astype(int)]
        sweep = np.maximum(sweep, w * (.80 + .35 * band))
    dust = dust * (1 - .85 * sweep.clip(0, 1)) + .05 * sweep.clip(0, 1)
    dust = dust * (.86 + .10 * S.n(.09, 15, 1.2) + .14 * np.tanh(w3) + .08 * np.tanh(w1))
    # the path people use is worn clean
    lane = np.exp(-((Z - .15 - .25 * np.sin(X * .6)) / .5) ** 2); dust = dust * (1 - .45 * lane)
    def prints(dr, k, sel):
        R = np.random.default_rng(17); walks = (((-4.4, -.3), (-2.0, -2.4), 9), ((-2.0, -2.4), (.4, -2.35), 7), ((.5, -2.2), (2.6, -.9), 7), ((2.2, -.4), (4.6, -.9), 6), ((-1.6, -2.1), (-3.9, -2.6), 7),
                                                 ((1.2, .3), (-1.7, 1.2), 8), ((-3.8, .9), (.2, .2), 10), ((3.9, .55), (2.2, 2.3), 5), ((4.9, -.2), (5.2, .7), 3), ((.9, -1.5), (1.0, -2.7), 4))
        for i, (a, b, n) in enumerate(walks):
            an = math.atan2(b[1] - a[1], b[0] - a[0])
            for s in range(n):
                t = (s + .5) / n; side = 1 if s % 2 else -1; x = a[0] + (b[0] - a[0]) * t - math.sin(an) * .085 * side; z = a[1] + (b[1] - a[1]) * t + math.cos(an) * .085 * side
                if i % 2 == sel: sole(dr, k, x - x0, z - z0, an + R.normal(0, .12) + side * .1, 1.0 + .06 * (i % 3), side < 0)
    lift = S.draw(lambda d, k: prints(d, k, 0), blur=.0012) * smooth(-1.6, .2, S.n(.08, 18)); leave = S.draw(lambda d, k: prints(d, k, 1), blur=.0012) * smooth(-.9, .8, S.n(.07, 19))
    dust = (dust * (1 - .78 * lift) + .24 * leave * smooth(-.9, .3, S.n(1.0, 20) + .6)).clip(0, .96)
    S.lay(np.array([.56, .53, .475], f32) * (1 + .04 * fine[..., None]), .93, S.nor * .35, mask=dust); S.hgt += .0006 * dust * (1 + .3 * fine)
    # crumbs of plaster and grit
    g = S.n(.0085, 21, .5, 2); m = smooth(3.0, 3.4, g + 1.9 * (dust - .25)); S.hgt += .0016 * m; S.lay((.50, .47, .42), .9, mask=m * .8)
    # sawdust by the horses, thinset by the tiling
    kerf = lambda x_, z_, a_: np.exp(-np.abs((X - x_) * math.cos(a_) + (Z - z_) * math.sin(a_)) / .055) * np.exp(-(((X - x_) * -math.sin(a_) + (Z - z_) * math.cos(a_)) / .42) ** 4); sd = np.maximum.reduce([.55 * np.exp(-(((X + .1) / .80) ** 2 + ((Z - 2.05) / .42) ** 2)), kerf(.72, 2.2, .06), .8 * kerf(-.38, 2.3, -.03)]) * (.72 + .28 * np.tanh(1.5 * S.n(.10, 22, 1.2))); S.lay(np.array([.52, .36, .19]) * (1 + .15 * S.n(.01, 23, .5, 2))[..., None], .95, mask=(sd * .75).clip(0, .8))
    def drops(cx, cz, sx, sz, n, r0, r1, seed, near=None):
        R = np.random.default_rng(seed)
        def f(d, k):
            for _ in range(n):
                x, z = R.normal(cx, sx) - x0, R.normal(cz, sz) - z0; q = R.uniform(0, 1) ** 3 * (r1 - r0) + r0; e = R.uniform(.75, 1.3)
                d.ellipse([(x - q * e) * k, (z - q / e) * k, (x + q * e) * k, (z + q / e) * k], fill=255)
        return S.draw(f, blur=.0006)
    for a, col, ro, h in ((drops(1.5, -3.2, .75, .28, 130, .0012, .013, 31), (.42, .41, .39), .85, .0018), (drops(5.55, .3, .2, 1.5, 420, .0008, .0075, 32), (.66, .62, .53), .38, .0004),
                          (drops(5.0, 1.9, .5, .9, 90, .0008, .006, 33), (.66, .62, .53), .38, .0004), (drops(-4.6, 3.3, .9, .22, 130, .0008, .009, 34), (.20, .27, .25), .42, .0004),
                          (drops(1.95, 2.1, .16, .8, 150, .001, .008, 35), (.68, .67, .64), .9, .0007), (drops(1.35, 2.0, .16, .7, 160, .001, .011, 36), (.68, .67, .64), .9, .0008)):
        S.lay(col, ro, mask=a * .92); S.hgt += h * a
    # layout marks: a snapped blue line for the partition, pencil crosses, a chalk arrow and a note
    chalk = S.n(.006, 37, .4, 3)
    def snap(d, k):
        for a, b, w in (((1.5525, 3.7), (1.5525, -.35), .0022), ((1.545, 1.0), (1.70, 1.0), .0022)): d.line([(a[0] - x0) * k, (a[1] - z0) * k, (b[0] - x0) * k, (b[1] - z0) * k], fill=255, width=max(1, int(w * k)))
    m = S.draw(snap, blur=.0006); S.lay((.05, .13, .42), .95, mask=(m * smooth(-1.2, .6, chalk) * 1.1).clip(0, .8)); S.lay((.05, .13, .42), .95, mask=(ndi.gaussian_filter(m, 5) * .5 * smooth(0, 1.5, chalk)).clip(0, .5))
    def note(d, k):
        R = np.random.default_rng(5); L = lambda *p: d.line([((x - x0) * k, (z - z0) * k) for x, z in p], fill=255, width=max(2, int(.007 * k)), joint='curve')
        L(*wander(-.72, -1.52, -.20, -1.55, .01, 12, R)); L((-.29, -1.60), (-.20, -1.55), (-.28, -1.49)); L(*wander(2.05, .62, 2.05, .86, .004, 8, R)); L(*wander(1.93, .74, 2.17, .74, .004, 8, R))
        f = font(int(.13 * k)); d.text(((-.70 - x0) * k, (-1.80 - z0) * k), 'DB  40', font=f, fill=255); d.text(((2.22 - x0) * k, (.66 - z0) * k), '2.75', font=f, fill=255)
    m = S.draw(note, blur=.001); S.lay((.72, .70, .66), .95, mask=(m * smooth(-1.3, .5, chalk)).clip(0, .85) * .8)
    # scrapes from dragged boards, scuffs
    def scr(d, k):
        R = np.random.default_rng(8)
        for _ in range(46):
            x, z = R.uniform(-5.8, 5.8), R.uniform(-2.6, 3.2); a = R.normal(.1, .5) + (R.random() < .3) * 1.4; l = R.uniform(.1, .9); p = wander(x - x0, z - z0, x - x0 + l * math.cos(a), z - z0 + l * math.sin(a), .03, 20, R)
            d.line([(u * k, v * k) for u, v in p], fill=int(R.uniform(60, 200)), width=max(1, int(R.uniform(.0008, .003) * k)))
    m = S.draw(scr); S.col *= (1 + (.35 * m)[..., None]); S.hgt -= .0004 * m
    m = S.col.mean((0, 1)); S.col = (m * .92 * (S.col.clip(.005) / m) ** 1.08).clip(.02, .7); S.rgh = (S.rgh + .03 * fine).clip(.28, .97)
    S.save('floor', 90)


def plane(name, ppm, seed):
    """The painting surface of a named plane, with the world coordinate running along it."""
    o, u, v, W, H = LY.PLANES[name]; S = Surf(W, H, ppm, seed); i = int(np.argmax(np.abs(u)))
    return S, o[i] + u[i] * S.X, o[1] + v[1] * S.Y


def run_down(S, m, length, seed):
    """Smear a mask downward the way a run or drip travels."""
    out = m.copy(); step = max(1, int(.004 * S.ppm)); g = np.exp(-step / (length * S.ppm)); cur = m.copy()
    w = .5 + .5 * np.tanh(noise(1, S.w, .02 * S.ppm, .5, seed, 3)[0])
    for _ in range(int(length * S.ppm * 2 / step)): cur = np.roll(cur, step, 0) * (g * (.75 + .25 * w)); cur[:step] = 0; out = np.maximum(out, cur)
    return out


def blobs(S, pts, blur=.0012, wob=.0):
    m = S.draw(lambda d, k: [d.ellipse([(x - a) * k, (y - b) * k, (x + a) * k, (y + b) * k], fill=255) for x, y, a, b in pts], blur=blur)
    return m


@job
def brick_n():
    S, X, Y = plane('brick_n', 4096 / 8.5, 2); size = 19 * LY.COURSE; r = np.random.default_rng(4)
    marg = LY.north_plaster(X[::6, ::6], Y[::6, ::6]).astype(f32); marg = np.asarray(Image.fromarray(marg).resize((S.w, S.h), Image.BICUBIC), f32)
    base = 3.2125 % LY.COURSE; outs = None
    layers = ((0, 0, None), (.81, 5, 61), (1.93, 11, 62), (.37, 14, 63), (2.4, 8, 64)); row = np.floor(Y / LY.COURSE)
    for ox, oy, sd in layers:
        c, n, h, ro = S.grid('red_brick_plaster_patch_02', size, (ox, oy * LY.COURSE - base + .0315), warp=.0015, kinds=('diff', 'nor', 'disp', 'rough'))
        if outs is None: outs = [c, n, h, ro]; continue
        jit = noise(int(row.max()) + 3, 1, 1.5, 0, sd, 1)[:, 0][row.astype(int)]; m = smooth(.10, .16, S.n(1.15, sd) + .05 * jit)
        outs = [mix(a, b, m) for a, b in zip(outs, (c, n, h, ro))]
    c, n, h, ro = outs; joint = smooth(.42, .30, ndi.gaussian_filter(h, 1.5) - ndi.gaussian_filter(h, .09 * S.ppm) + .42)
    c = grey(np.clip(c / c.mean((0, 1)), 0, 6) ** .92 * np.array([.215, .118, .075], f32), .12)
    S.lay(c, .72 + .25 * ro, n * 1.1); S.col *= (1 + .10 * S.n(.8, 5) + .06 * S.n(.22, 6))[..., None]
    # plaster still keyed into the joints and smeared over the faces, thicker toward the edge of what is left
    res = S.wear('white_plaster_02', 1.0, 7); a = S.n(.30, 8, 1.6)
    near = np.exp(-np.clip(-marg, 0, None) / .10); haze = smooth(-.1, 1.9, a + .6 * res + 1.1 * joint + 1.4 * near - .8)
    c2, n2, r2 = S.hexed('white_plaster_02', 1.0, 3); pl = tone(c2, (.50, .455, .385), .9, 1.3)
    S.lay(pl, .92, None, mask=haze * .38)
    thick = smooth(1.95, 2.2, a * .7 + .55 * res + .9 * joint + 1.5 * near + .25 * S.n(.05, 9, 1.0)); S.lay(pl, .93, n2 * 1.2, .0045, mask=thick)
    grey_ = smooth(1.5, 1.8, S.n(.5, 10) + .3 * res); S.lay(tone(c2, (.30, .285, .26), .6), .93, mask=grey_ * .5)
    # chisel marks
    def chis(d, k):
        R = np.random.default_rng(6)
        for _ in range(420):
            x, y, l, an = R.uniform(0, S.W), R.uniform(.2, S.H), R.uniform(.02, .07), R.normal(1.1, .35); d.line([(x * k, y * k), ((x + l * math.cos(an)) * k, (y + l * math.sin(an)) * k)], fill=int(R.uniform(110, 255)), width=max(1, int(R.uniform(.002, .005) * k)))
    m = S.draw(chis) * smooth(-.3, .6, S.n(.6, 12)); S.hgt -= .0022 * m; S.lay((.36, .205, .135), .9, mask=m * .6)
    S.lay((.50, .47, .41), .95, mask=(.42 * np.exp(-Y / .16) * (1 + .4 * a)).clip(0, .7))
    os.makedirs('/tmp/room/build', exist_ok=True); np.save('/tmp/room/build/brick_h.npy', ((ndi.gaussian_filter(h, 1.2) - .5) * .016 + S.hgt)[::2, ::2].astype(np.float16))
    S.save('brick_n', 86)


def paint_coat(S, col, con=1.0, seed=0, gloss=.55):
    """Old emulsion on plaster: rolled on, yellowed toward the top, rubbed and dusty lower down."""
    c1, n1, r1 = S.hexed('painted_plaster_wall', 2.0, seed + 1); c2, n2, r2 = S.hexed('white_plaster_02', 1.0, seed + 2); w = S.wear('plaster_grey_04', 2.6, seed + 3); tone_, lap, pile = S.roller(seed + 4)
    S.lay(tone(S.calm(c1), col, .35, .9 * con), gloss + .25 * r1, n1 * .9); S.lay(tone(S.calm(c2), np.array(col) * (.94, .92, .87), .6, .8 * con), gloss + .3 * r2, n2 * .7, mask=smooth(.5, 1.5, w) * .5)
    S.col *= (1 + .014 * tone_ - .018 * lap + .006 * pile)[..., None]; S.hgt += .00010 * pile; S.lay(np.array(col) * (.93, .86, .72), None, mask=.35 * smooth(1.6, 3.2, S.H - S.Y)); return w


def flakes(S, amount, seed, under=(.46, .40, .33), depth=.0007):
    """Paint lost in plates, following a cracked-paint scan."""
    d = 1 - scan('peeling_painted_wall', 'disp', 1024); c, h = S.hexed('peeling_painted_wall', 1.8, seed, cell=1.2, kinds=('diff', 'disp')); bare = smooth(.32, .16, (c[..., 0] - c[..., 1]) / (lum(c) + .02))
    z = smooth(0, .5, S.n(1.1, seed + 5) + amount); m = bare * z; crack = smooth(.035, .09, ndi.gaussian_filter(h, 3) - h) * z
    S.lay(tone(S.hexed('white_plaster_02', 1.0, seed, kinds=('diff',))[0], under, .9), .93, mask=m); S.hgt -= depth * m + .0004 * crack; S.col *= (1 - .45 * crack * (1 - m))[..., None]; return m


@job
def plaster_n():
    S, X, Y = plane('plaster_n', 4096 / 12, 3)
    w = paint_coat(S, (.60, .555, .455), seed=20)
    dado = smooth(1.262, 1.258, Y + .002 * S.n(.8, 6)); c1, n1, r1 = S.hexed('painted_plaster_wall', 2.0, 9)
    S.lay(tone(c1, (.105, .135, .110), .5, 2.0) * (1 + .10 * w[..., None]), .34 + .25 * r1, n1, mask=dado); line = np.exp(-((Y - 1.272) / .009) ** 4); S.lay((.045, .05, .045), .4, mask=line * .9)
    flakes(S, .15, 30); S.lay((.40, .36, .29), .9, mask=smooth(1.0, 1.9, S.n(1.4, 7) + .4 * w) * .35)
    marg = LY.north_plaster(X[::5, ::5], Y[::5, ::5]).astype(f32); marg = np.asarray(Image.fromarray(marg).resize((S.w, S.h), Image.BICUBIC), f32)
    # paint shattered back from the broken edge, bruises from the hammer
    e = smooth(.030, .004, marg + .012 * S.n(.05, 8, 1)); S.lay((.52, .47, .39), .95, S.nor * .5, -.0008, mask=e)
    R = np.random.default_rng(9); p = [(R.uniform(0, 12), R.uniform(.3, 3.1), R.uniform(.006, .02), R.uniform(.006, .02)) for _ in range(150)]
    b = blobs(S, p, .002) * smooth(.45, .05, marg); S.hgt -= .002 * b; S.lay((.50, .45, .37), .95, mask=b)
    S.col *= (1 - .25 * np.exp(-Y / .15))[..., None]; S.lay((.52, .49, .43), .95, mask=(.35 * np.exp(-Y / .10)))
    S.save('plaster_n', 85)


@job
def render():
    S, X, Y = plane('render', 2048 / 2.7, 4)
    c1, n1, r1 = S.hexed('granular_concrete', 1.2, 1); w = S.wear('concrete_floor_02', 1.6, 3); sand = S.n(.0042, 5, .3, 2); fl, rd = S.trowel(6, 190, .24, .22, .5, 1.6)      # a float coat: sand and cement rubbed up flat in small circles
    S.lay(tone(S.calm(c1, .9), (.300, .285, .252), .3, .7), .94, n1 * .30); S.hgt += .00016 * sand + .00010 * fl + .00022 * rd * smooth(-.5, 1, S.n(.05, 7)); S.col *= (1 + .030 * fl + .045 * sand.clip(-2, 2) + .02 * w)[..., None]
    pit = smooth(2.5, 3.1, S.n(.010, 8, .5, 2)); S.hgt -= .0011 * pit; S.col *= (1 - .35 * pit)[..., None]
    S.col *= (1 - .13 * smooth(.2, 1.4, S.n(.9, 7) + .4 * w))[..., None]
    # adhesive drag-out beyond the ribs
    ad = tone(S.hexed('white_plaster_02', 1.0, 8, kinds=('diff',))[0], (.50, .485, .45), .4, 1.2)
    ends = {}
    for r_, a, b in LY.tile_rows()[0]: ends[r_] = max(ends.get(r_, 0), b)
    e = np.array([ends.get(int(k), .5) for k in range(24)]); lim = e[np.clip(((Y - .006) / .1).astype(int), 0, 23)]
    m = smooth(.44, .30, X - lim + .05 * S.n(.16, 9)) * (Y < 1.95) * (X > .5); S.lay(ad, .90, mask=m * smooth(-.6, .3, S.n(.03, 10, .8) + .8 * smooth(.36, .1, X - lim)) * .85)
    def pencil(d, k):
        for y in (1.906, .906): d.line([(.05 * k, (2.30 - y) * k), (2.65 * k, (2.30 - y - .002) * k)], fill=170, width=max(1, int(.0013 * k)))
        scrawl(d, (2.26 * k, (2.30 - 2.05) * k), '19 c', .060 * k, .0022 * k, 1, 220)
    S.lay((.10, .10, .11), .6, mask=S.draw(pencil) * .75); S.save('render', 84)


@job
def adhesive():
    S = Surf(1.0, 1.0, 1024, 5); c1, n1, r1 = S.grid('white_plaster_02', 1.0); S.lay(tone(c1, (.52, .505, .47), .4, 1.4), .82 + .15 * r1, n1 * 1.5); S.hgt += .0004 * noise(S.h, S.w, 26, 1.2, 3); S.save('adhesive', 82)


def skim(S, seed, wet, n=70, dry=(.60, .485, .405), damp=(.42, .315, .255)):
    """Pink finish plaster as a trowel left it: overlapping fans, fine ridges, darker where it still holds water."""
    c3, n3, r3 = S.hexed('plastered_wall_04', 3.2, seed); t, ridge = S.trowel(seed + 1, n); edge = np.exp(-((wet - .5) / .16) ** 2); g = S.n(.004, seed + 2, .5, 2)
    col = mix(np.broadcast_to(np.array(dry, f32), S.col.shape), np.broadcast_to(np.array(damp, f32), S.col.shape), wet) * (tone(S.calm(c3, .85), (1, 1, 1), 0, 1.0)) * (1 + .030 * t + .012 * g + .05 * ridge - .03 * edge)[..., None]
    return col, .74 - .20 * wet + .07 * t, n3 * .30, .00016 * ridge + .00004 * t


def filler(S, patches, seed):
    """Filler pulled over a hole with a broad knife and half sanded back: a few overlapping strokes with streaky ends."""
    R = np.random.default_rng(seed); m = np.zeros((S.h, S.w), f32)
    for x, y, a, b in patches:
        base = R.uniform(-.5, .5)
        for _ in range(R.integers(3, 6)):
            an = base + R.normal(0, .25) + (math.pi / 2 if b > a else 0); L, Wd = max(a, b) * R.uniform(.75, 1.1), min(a, b) * R.uniform(.6, .95); cx, cy = x + R.normal(0, .25) * a, y + R.normal(0, .25) * b; k = int(3 * max(a, b) * S.ppm); i, j = int(cy * S.ppm), int(cx * S.ppm); s = np.s_[max(0, i - k):i + k, max(0, j - k):j + k]
            dx, dy = S.X[s] - cx, S.Y[s] - cy; u, v = dx * math.cos(an) + dy * math.sin(an), -dx * math.sin(an) + dy * math.cos(an); st = np.interp(v, np.linspace(-.4, .4, 160), ndi.gaussian_filter1d(R.standard_normal(160), .8) * .16 * L).astype(f32)
            m[s] = np.maximum(m[s], smooth(1, .72, np.abs(u + st) / L) * smooth(1, .86, np.abs(v) / Wd) * R.uniform(.7, 1))
    return m


@job
def plaster_s():
    S, X, Y = plane('plaster_s', 4096 / 12, 6); w = paint_coat(S, (.555, .535, .47), seed=60)
    # shelves stood here for years: the paint behind them stayed clean, grime lies along the top edge, the rest of the outline is broken
    for i, (x0, x1, y0, y1) in enumerate(((-2.75, -.55, 1.05, 2.15), (-.45, 1.25, .95, 2.2))):
        wob = .004 * S.n(.5, 160 + i); q = np.maximum(np.abs(X - (x0 + x1) / 2) - (x1 - x0) / 2, np.abs(Y - (y0 + y1) / 2) - (y1 - y0) / 2) + wob; gap = smooth(-.9, .5, S.n(.35, 162 + i)); top = np.exp(-(np.clip(Y - y1, 0, 9) / .10)) * (Y > y1 - .004) * smooth(.03, -.01, np.abs(X - (x0 + x1) / 2) - (x1 - x0) / 2)
        S.col *= (1 + .085 * smooth(.006, -.010, q) * (.7 + .3 * gap) - .16 * np.exp(-(q / .006) ** 2) * gap - .16 * top)[..., None]
    R = np.random.default_rng(61); pts = []
    for x0, x1 in ((-2.75, -.55), (-.45, 1.25)):
        for y in (1.10, 1.45, 1.80, 2.10):
            for x in np.arange(x0 + .15, x1, .55): pts.append((6 - x + R.normal(0, .004), 3.2125 - y + R.normal(0, .004), .0042, .0042))
    h = blobs(S, pts, .0006); S.hgt -= .003 * h; S.lay((.05, .045, .04), .95, mask=h); S.lay((.05, .045, .04), .95, mask=run_down(S, h, .05, 164) * .25)
    fp = [(6 - x, 3.2125 - y, a, b) for x, y, a, b in ((-1.7, 2.45, .15, .07), (.35, .62, .08, .12), (-4.6, 1.85, .19, .08), (4.7, 1.2, .16, .08), (5.3, 2.1, .09, .07), (-.1, 2.62, .24, .06), (-2.95, .8, .05, .09), (-5.3, .7, .07, .05))]
    f = filler(S, fp, 63); c3, n3, r3 = S.hexed('plastered_wall_04', 3.2, 65); halo = broad(f, .05 * S.ppm); S.lay(tone(S.calm(c3), (.60, .58, .52), .5, 1), .86, n3 * .3, mask=smooth(.05, .5, halo) * .35); S.lay(tone(S.calm(c3), (.665, .645, .59), .5, 1), .80, n3 * .4, .0003, mask=f * .93)
    # pink skim behind the partition, still damp low down and in the corner
    sk = smooth(1.735, 1.775, X + .03 * S.n(.35, 66) + .008 * S.n(.05, 165)); wet = smooth(.35, .75, .62 * np.exp(-Y / .5) + .55 * np.exp(-(6 - X) / .45) + .30 * np.exp(-np.abs(X - 3.18) / .16) + .13 * S.n(.8, 67) + .05 * S.n(.15, 167))
    c, r, n, hh = skim(S, 68, wet, 130); S.lay(c, r, n, None, mask=sk); S.hgt += hh * sk
    # chases cut for the cables: broken edges down to the brown undercoat, dust below
    for cx, yb in ((-3.92, .40), (3.18, .33)):
        d = np.abs(X - cx) - .034 - .012 * S.n(.10, 168, 1.2) - .008 * S.n(.03, 169, 1.0); ch = smooth(.012, -.004, np.maximum(d, yb - .03 - Y)); S.lay(tone(c3, (.36, .315, .26), .6, 1.6), .95, None, -.0012, mask=ch); S.lay((.56, .53, .47), .95, mask=run_down(S, ch, .25, 170) * .30 * (1 - ch)); S.lay((.62, .60, .54), .95, mask=np.exp(-(d.clip(0) / .02)) * (Y > yb - .05) * .4 * (1 - ch))
    flakes(S, -.45, 70)
    for id, x, y, a, b in (('Leaking012A', -5.2, 2.6, 1.0, 1.2), ('Leaking016A', .9, 2.75, 1.3, .9)):
        c, ins = S.decal(scan(id, 'diff', 1024), 6 - x, 3.2125 - y, a, b); l = lum(c); S.col *= (1 - .40 * ins * smooth(.5, .05, l) * smooth(-.5, 1, S.n(.4, 73)))[..., None]
    def marks(d, k):
        L = lambda pts, wd=.0014: d.line([((6 - x) * k, (3.2125 - y) * k) for x, y in pts], fill=200, width=max(1, int(wd * k)))
        L([(1.5, 1.2), (-3.0, 1.204)]); L([(2.2, .45), (4.4, .45)]); L([(3.05, .33), (3.05, .45)]); scrawl(d, ((6 - 1.35) * k, (3.2125 - 1.275) * k), '1200 FFL', .052 * k, .0024 * k, 2, 230)
        scrawl(d, ((6 - 3.0) * k, (3.2125 - .64) * k), 'S/O x2', .070 * k, .0028 * k, 3, 230, -.07)
    S.lay((.09, .09, .10), .6, mask=S.draw(marks) * .7); foot(S, Y, 171, 1 - .6 * sk); S.save('plaster_s', 90)


def foot(S, Y, seed, amount=1.0):
    """What the bottom of a wall collects: mop line, boot and barrow rubs, dust on the last few centimetres."""
    R = np.random.default_rng(seed); S.col *= (1 - .13 * amount * np.exp(-Y / .16) * (1 + .25 * S.n(.25, seed + 1)))[..., None]
    def rub(d, k):
        for _ in range(90):
            x, y, l, a = R.uniform(0, S.W), abs(R.normal(0, .16)) + .03, R.uniform(.03, .30), R.normal(0, .14); d.line([(u * k, (S.H - v) * k) for u, v in wander(x, y, x + l * math.cos(a), y + l * math.sin(a), .006, 12, R)], fill=int(R.uniform(40, 190)), width=max(1, int(R.uniform(.0015, .007) * k)))
    S.lay((.16, .145, .125), .7, mask=S.draw(rub, blur=.0015) * smooth(-.7, .8, S.n(.03, seed + 2)) * .5); S.lay((.53, .50, .44), .95, mask=.35 * np.exp(-Y / .06))


@job
def plaster_w():
    S, X, Y = plane('plaster_w', 2048 / 7.5, 7); paint_coat(S, (.565, .545, .475), seed=80); flakes(S, .3, 81); S.col *= (1 - .30 * np.exp(-Y / .25))[..., None]
    S.col *= (1 - .18 * smooth(.3, 1.4, S.n(.5, 6)))[..., None]; S.save('plaster_w', 84)


@job
def plaster_e():
    S, Z, Y = plane('plaster_e', 4096 / 7.5, 8); w = S.wear('plaster_grey_04', 2.4, 91); c4, n4, r4 = S.hexed('white_plaster_02', 1.0, 92)
    # pink skim in two lifts, still damp low down and in the corner by the partition
    wet = smooth(.35, .75, .60 * np.exp(-Y / .45) * smooth(-.4, .8, Z) + .55 * np.exp(-(3.75 - Z) / .5) + .13 * S.n(.8, 93) + .05 * S.n(.15, 193)); S.col, S.rgh, S.nor, h = skim(S, 90, wet, 150); S.hgt += h
    lap = np.exp(-((Y - 1.62 - .02 * S.n(.8, 95)) / .004) ** 2) * smooth(-1.2, .4, S.n(.5, 195)); S.hgt += .0004 * lap; S.col *= (1 - .07 * lap)[..., None]
    # first coat of white: cut in with a brush at the edges, rolled up to where the roller ran dry
    rng = np.random.default_rng(96); wd = .235; cols = np.floor((Z + 3.75) / wd + .02 * S.n(1.0, 196)).astype(int).clip(0, 32); lo = np.array([.95, .55, .72, .46, .35, .60, .40, .52, .30, .44, .37, .62, .50, .33, .47, .58, .41, .9, .7, .45, .6, .5, .4, .5, .6, .5, .5, .5, .5, .5, .5, .5, .5]) + rng.normal(0, .03, 33); hi = 2.95 + rng.normal(0, .035, 33); load = rng.normal(0, 1, 33)[cols]
    pile = noise(S.h, S.w, .008 * S.ppm, .7, 97, 3); dry = S.n(.05, 98, 1.0); inside = smooth(-2.36, -2.345, Z) * (cols < 23); lapv = np.abs(((Z + 3.75) / wd + .02 * S.n(1.0, 196)) % 1 - .5)
    d = np.minimum(Y - lo[cols], hi[cols] - Y); ran = smooth(.0, 1.05, Z) * .55; cover = inside * (smooth(-.10, .26, d) * (1 - ran * (.5 + .5 * smooth(-.6, .8, S.n(.5, 197) + .4 * load)))); roll = smooth(.34, .62, cover + .17 * pile * (1.15 - cover) + .04 * dry) * smooth(.02, .06, cover)
    cut = np.maximum(smooth(3.085, 3.10, Y + .008 * S.n(.15, 101)) * (Z > -2.4) * (Z < 2.9 + .1 * dry), inside * np.exp(-((Z + 2.36) / .055) ** 4) * (Y > 1.1)); cut = cut * smooth(-1.6, .3, dry + 1.0)
    for x, y, a, b in ((-.62, .45, .115, .085), (2.55, 1.18, .105, .085)): cut = np.maximum(cut, smooth(.010, 0, np.maximum(np.abs(Z - x) - a, np.abs(Y - y) - b) + .005 * dry) * .92)
    m = np.maximum(roll * (.80 + .035 * load), cut * .9).clip(0, .93); br = np.asarray(Image.fromarray(noise(max(8, S.h // 50), S.w, 3, .5, 198)).resize((S.w, S.h), Image.BICUBIC), f32)
    S.lay(np.array([.70, .675, .62], f32) * (1 + .012 * load + .008 * pile - .03 * smooth(.44, .5, lapv) * (roll > .3) + .012 * br * (cut > roll))[..., None], .62 + .03 * pile, n4 * .35, mask=m); S.hgt += .00016 * pile * m
    def spl(dr, k):
        R = np.random.default_rng(102)
        for _ in range(420): z, y, a = R.uniform(-2.4, 1.9), abs(R.normal(0, .5)) + .02, R.uniform(.0005, .0022); dr.ellipse([(z + 3.75 - a) * k, (3.2125 - y - a) * k, (z + 3.75 + a) * k, (3.2125 - y + a) * k], fill=255)
        for _ in range(6): z, y, l = R.uniform(-2.2, .8), R.uniform(.9, 2.2), R.uniform(.05, .22); dr.line([((z + 3.75) * k, (3.2125 - y) * k), ((z + 3.751) * k, (3.2125 - y + l) * k)], fill=230, width=max(1, int(.0025 * k)))
    S.lay((.69, .665, .61), .5, mask=S.draw(spl) * .9)
    def pencil(d, k):
        L = lambda pts: d.line([((z + 3.75) * k, (3.2125 - y) * k) for z, y in pts], fill=200, width=max(1, int(.0013 * k)))
        L([(-2.4, 1.0), (3.74, 1.003)]); L([(1.75, .2), (1.75, 1.45)]); scrawl(d, ((1.84 + 3.75) * k, (3.2125 - 1.085) * k), 'DATUM 1000', .046 * k, .0023 * k, 4, 230, .02); L([(1.795, 1.045), (1.815, 1.003), (1.835, 1.045), (1.795, 1.045)])
    S.lay((.10, .10, .11), .6, mask=S.draw(pencil) * .7); foot(S, Y, 203, .8); S.save('plaster_e', 91)


@job
def column():
    S = Surf(1.6, 3.2, 2048 / 3.2, 10); X, Y = S.X, 3.2 - S.Y; face = np.floor(X / .4); lx = X % .4
    c1, n1, r1 = S.hexed('concrete_wall_008', 2.71, 1, spin=False); c2, n2, r2 = S.grid('concrete_wall_007', 2.16, (.4, .2)); w = S.wear('concrete_floor_02', 1.7, 3); w3 = S.wear('rough_plasterbrick_05', 1.2, 4)
    S.lay(tone(c1, (.33, .315, .285), .4, 2.0), .78, n1); S.lay(tone(c2, (.29, .275, .25), .5, 1.7), .8, n2, mask=smooth(-.1, .9, w3) * .8)
    rng = np.random.default_rng(3); b = np.floor((lx + .002 * S.n(.8, 5)) / .1334); shade = rng.uniform(-.10, .10, 16)[(face * 4 + b).astype(int) % 16]; S.col *= (1 + shade)[..., None]
    seam = np.exp(-(np.minimum(lx % .1334, .1334 - lx % .1334) / .0018) ** 2); S.hgt += .0014 * seam; S.col *= (1 - .15 * seam)[..., None]
    lift = np.exp(-((Y - 2.04 - .006 * S.n(.3, 6)) / .004) ** 2); S.hgt -= .0025 * lift; S.col *= (1 - .3 * lift)[..., None]
    p = [(rng.uniform(0, 1.6), rng.uniform(0, 3.2), q, q * rng.uniform(.7, 1.3)) for q in rng.gamma(1.3, .0021, 420).clip(.0008, .011)]; bh = blobs(S, p, .0006); S.hgt -= .003 * bh; S.col *= (1 - .55 * bh)[..., None]
    pt = tone(c2, (.50, .52, .46), .4, 1.2); pm = smooth(.75, 1.0, w + .4 * w3 + .5 * smooth(1.3, .6, Y) + .15) * smooth(1.33, 1.30, Y + .01 * S.n(.2, 7)); S.lay(pt, .55, None, .0004, mask=pm * .9)
    # corners knocked back to aggregate
    ed = np.minimum(lx, .4 - lx); chip = smooth(.0, .5, S.n(.10, 8, 1.2) - 1.05 - ed / .012 + .5 * np.exp(-((Y - .5) / .5) ** 2)); gc, gn, gr = S.hexed('granular_concrete', .9, 9)
    S.lay(tone(gc, (.37, .345, .305), .6, 2.6), .92, gn * 2, -.004, mask=chip)
    def marks(d, k):
        y = 3.2 - 1.0
        d.line([(0, y * k), (1.6 * k, y * k)], fill=230, width=max(1, int(.0018 * k)))
        for f in (0, 2): cx = f * .4 + .2; d.polygon([(cx * k, y * k), ((cx - .022) * k, (y - .035) * k), ((cx + .022) * k, (y - .035) * k)], outline=255, width=max(1, int(.002 * k))); scrawl(d, ((cx + .035) * k, (y - .052) * k), '+1.000', .040 * k, .0034 * k, 5 + f, 255, -.03)
    S.lay((.06, .11, .30), .8, mask=S.draw(marks) * smooth(-1.4, .3, S.n(.006, 12, .4, 2)) * .85); S.lay((.52, .49, .43), .95, mask=(.55 * np.exp(-Y / .08)).clip(0, .7)); S.col *= (1 - .12 * smooth(.35, 0, Y))[..., None]
    S.save('column', 85)


def screws_rows(zs, ys): return [(z, y) for z in zs for y in ys]


@job
def drywall_w():
    S, Z, Y = plane('drywall_w', 2048 / 3.2125, 11); c1, n1, r1 = S.hexed('Paper001', .8, 1); c2, n2, r2 = S.hexed('plastered_wall_04', 3.2, 2); w = S.wear('plaster_grey_04', 1.5, 3)
    S.lay(tone(c1, (.60, .565, .50), .7, 1.2), .82, n1 * .25); S.col *= (1 + .02 * w)[..., None]
    # joint compound: three feathered coats over the taped joints, dabs over the screws
    def band(dist, half): return smooth(half, half * .55, np.abs(dist) + .012 * S.n(.12, 5) + .02 * S.n(.5, 6))
    d_h = Y - 2.4115; d_v = np.where(Y > 2.06, Z - 2.4675, 9); d_s = Z - 3.4325; d_c = 3.75 - Z; cov = np.maximum.reduce([band(d_h, .15), band(d_v, .13), band(d_s, .12) * (Y > 2.0), band(d_c, .10), band(3.2 - Y, .09)])
    hump = np.exp(-(d_h / .075) ** 2) + np.exp(-(d_v / .07) ** 2); S.hgt += .0009 * hump
    comp = tone(c2, (.725, .705, .655), .4, 2.4); str_ = noise(S.h, S.w, .30 * S.ppm, 1.0, 7); tr = np.asarray(Image.fromarray(noise(S.h, max(8, S.w // 40), 3, .4, 8)).resize((S.w, S.h), Image.BICUBIC), f32); tv = np.asarray(Image.fromarray(noise(max(8, S.h // 40), S.w, 3, .4, 9)).resize((S.w, S.h), Image.BICUBIC), f32)
    streak = np.where(np.abs(d_h) < .17, tr, tv); feather = cov * smooth(-1.5, .2, streak + 2.2 * (cov - .5)); S.lay(comp * (1 + .02 * streak)[..., None], .72, n2 * .4, mask=feather); S.hgt += .00010 * streak * feather + .0003 * smooth(.4, .6, feather)
    tape = np.exp(-(d_h / .026) ** 8) * (np.abs(Z - 1.55) < .10) + np.exp(-(d_v / .026) ** 8) * (np.abs(Y - 3.12) < .06); S.lay((.50, .46, .38), .85, None, .0002, mask=tape.clip(0, 1) * .55)
    R = np.random.default_rng(12); sc = screws_rows((1.434, 1.8225, 2.2225, 2.4005, 2.455), np.arange(.06, 2.41, .23)) + screws_rows((1.434, 1.8225, 2.2225, 2.4005, 2.62, 3.02, 3.4995), np.arange(2.47, 3.18, .22)) + screws_rows((3.4995, 3.72), np.arange(.06, 2.41, .23))
    p = [(z - 1 + R.normal(0, .004), 3.2125 - y + R.normal(0, .008), R.uniform(.018, .03), R.uniform(.022, .045)) for z, y in sc]; dab = smooth(.25, .6, blobs(S, p, .004) + .12 * S.n(.03, 13)); S.lay(comp, .74, None, .0002, mask=dab * .95)
    dim = blobs(S, [(z - 1, 3.2125 - y, .004, .004) for z, y in sc[::1]], .0018); S.hgt -= .0006 * dim; S.col *= (1 - .12 * dim)[..., None]
    def pen(d, k):
        for z in (1.8225, 2.2225): d.line([((z - 1) * k, .02 * k), ((z - 1 + .001) * k, 3.18 * k)], fill=120, width=max(1, int(.0011 * k)))
        scrawl(d, ((1.87 - 1) * k, (3.2125 - 1.645) * k), 'DB HERE', .064 * k, .0026 * k, 8, 235); d.rectangle([(1.86 - 1) * k, (3.2125 - 1.55) * k, (2.18 - 1) * k, (3.2125 - 1.15) * k], outline=190, width=max(1, int(.0013 * k)))
    S.lay((.12, .12, .13), .6, mask=S.draw(pen) * .55 * (1 - .8 * feather)); S.col *= (1 - .16 * np.exp(-Y / .10))[..., None]; sm = smooth(1.2, 2.2, S.wear('SurfaceImperfections003', .9, 14, kind='opacity') + .6 * np.exp(-((Y - 1.1) / .35) ** 2)); S.col *= (1 - .10 * sm)[..., None]
    S.save('drywall_w', 85)


def raw_board(S, X, Y, joints, screws, seed, back=False):
    c1, n1, r1 = S.hexed('Paper001', .8, seed); w = S.wear('plaster_grey_04', 1.7, seed + 1); S.lay(tone(c1, (.36, .335, .29) if back else (.60, .562, .492), .7, 1.6 if back else 1.2), .86, n1 * .3); S.col *= (1 + .025 * w)[..., None]
    for d in joints: S.col *= (1 - .12 * np.exp(-(d / .004) ** 2))[..., None]; S.hgt -= .0007 * np.exp(-(d / .035) ** 4)
    ring = blobs(S, [(x, y, .0062, .0062) for x, y in screws], .001); head = blobs(S, [(x, y, .0042, .0042) for x, y in screws], .0004); S.hgt -= .0011 * ring; S.lay((.44, .40, .33), .9, mask=ring * .6); S.lay((.06, .06, .065), .45, mask=head)
    S.met = np.maximum(S.met, head * .8); ck = blobs(S, [(x, y, .0016, .0016) for x, y in screws], .0003); S.col *= (1 - .7 * ck)[..., None]
    sm = smooth(1.0, 2.2, S.wear('SurfaceImperfections003', 1.1, seed + 3, kind='opacity')); S.col *= (1 - .12 * sm)[..., None]


@job
def drywall_e():
    S, Z, Y = plane('drywall_e', 2048 / 3.2125, 13); R = np.random.default_rng(3); sc = screws_rows((1.834, 2.2225, 2.4005, 2.455), np.arange(.05, 2.41, .23)) + screws_rows((1.834, 2.2225, 2.4005, 2.455), np.arange(2.44, 3.18, .24)) + screws_rows((3.4995, 3.72), np.arange(.05, 2.41, .23))
    raw_board(S, Z, Y, (Y - 2.4115,), [(3.75 - z + R.normal(0, .003), 3.2125 - y + R.normal(0, .008)) for z, y in sc], 1)
    def pen(d, k):
        for z in (2.2225,): d.line([((3.75 - z) * k, .03 * k), ((3.75 - z) * k, 3.18 * k)], fill=140, width=max(1, int(.0012 * k)))
        for i in range(3): d.text(((3.75 - 2.42) * k, (3.2125 - 2.30 + i * .8) * k), 'GYPSUM BOARD  12.5  TE', font=font(int(.020 * k), False), fill=95)
        scrawl(d, ((3.75 - 2.12) * k, (3.2125 - 1.58) * k), 'INSUL IN', .074 * k, .0030 * k, 9, 235, -.06)
    S.lay((.10, .12, .20), .7, mask=S.draw(pen) * .65); S.col *= (1 - .18 * np.exp(-Y / .10))[..., None]; S.save('drywall_e', 84)


@job
def board():
    """One loose sheet, face in the top half and brown back in the bottom half, 2.4 x 1.2 each."""
    A, B = Surf(2.4, 1.2, 2048 / 2.4, 14), Surf(2.4, 1.2, 2048 / 2.4, 15); raw_board(A, A.X, A.Y, (), [], 1); raw_board(B, B.X, B.Y, (), [], 2, True)
    def print_(d, k):
        for i in range(4): d.text(((.10 + i * .62) * k, .58 * k), 'GYPSUM BOARD 12.5 x 1200 x 2400  TE  ->', font=font(int(.021 * k), False), fill=230)
    B.lay((.05, .10, .28), .8, mask=B.draw(print_) * .75)
    foot = A.draw(lambda d, k: [sole(d, k, x, y, r_, 1.0, l) for x, y, r_, l in ((.6, .5, .4, True), (.95, .72, .5, False))], blur=.002) * smooth(-.6, 1, A.n(.06, 5)); A.col *= (1 - .22 * foot)[..., None]
    a, b = A.normal(), B.normal(); save('board', np.concatenate([A.col, B.col]), np.concatenate([a, b]), np.concatenate([A.rgh, B.rgh]), None, None, 84)


ROWS = 12; ROW = .1; RUN = 2.4       # timber atlas: 11 board faces 2.4 m long and 100 mm wide, then a row of 48 end grains


@job
def timber():
    S = Surf(RUN, ROWS * ROW, 4096 / RUN, 16); X, Y = S.X, S.Y; row = np.floor(Y / ROW).astype(int); ly = Y - row * ROW; R = np.random.default_rng(21); pitch = 1.89 / 13
    ci, ni, ri = scan('hinoki_planks', 'diff'), scan('hinoki_planks', 'nor'), scan('hinoki_planks', 'rough'); wc, wn = scan('raw_plank_wall', 'diff'), scan('raw_plank_wall', 'nor')
    col, nor = np.zeros_like(S.col), np.zeros((S.h, S.w, 2), f32); rg = np.zeros_like(S.rgh); order = R.permutation(13)
    for k in range(ROWS):
        s = slice(int(k * ROW * S.ppm), int((k + 1) * ROW * S.ppm)); b = order[k % 13]; flip = R.random() < .5; u = (X[s] + R.uniform(0, 1.89)) / 1.89; v = (b * pitch + .024 + (ROW - ly[s] if flip else ly[s])) / 1.89
        warp = .003 * np.sin(X[s] * 2.1 + k) / 1.89; c = bilinear(ci, u, v + warp); n = bilinear(ni, u, v + warp)[..., :2] * np.array([1, -1 if flip else 1], f32); col[s] = c / c.mean((0, 1)); nor[s] = n; rg[s] = bilinear(ri, u, v + warp)
        tint = np.array([.58, .43, .275]) * R.uniform(.90, 1.10) * np.array([1, R.uniform(.94, 1.03), R.uniform(.82, 1.08)]); col[s] = np.clip(col[s], .02, 5) ** 1.25 * tint
    S.lay(col, .62 + .25 * rg, nor * 1.2)
    # earlywood and latewood streaks finer than the scan resolves, saw ripple, blue stain, dirt
    g = np.asarray(Image.fromarray(noise(S.h, max(8, S.w // 90), 5, .6, 22)).resize((S.w, S.h), Image.BICUBIC), f32); S.col *= (1 + .045 * g)[..., None]; S.hgt += .00005 * g
    ripple = np.sin((X + .004 * np.sin(ly * 60)) * 2 * math.pi / (.0042 + .0004 * (row % 3))); on = (row % 3 != 1); S.hgt += .000045 * ripple * on; S.col *= (1 + .018 * ripple * on)[..., None]
    st = smooth(1.2, 2.0, S.n(.30, 23) + .3 * g); S.lay(S.col * np.array([.62, .66, .74], f32), S.rgh, mask=st * .6); dirt = smooth(.8, 2.2, S.wear('SurfaceImperfections003', .9, 24, kind='opacity')); S.col *= (1 - .22 * dirt)[..., None]
    ed = np.minimum(ly, ROW - ly); S.col *= (1 - .10 * np.exp(-ed / .004))[..., None]
    def stamp(d, k):
        T = (('C24  KD  45x95  DRY GRADED', 0, .35), ('CLS C16   7742   KD-HT', 2, 1.2), ('C24  KD  45x95  DRY GRADED', 5, 1.45), ('FSC MIX  S-P-F  HT', 8, .5))
        for t, r_, x in T:
            for rep in (0, 1.15): d.text((((x + rep) % 2.0) * k, (r_ * ROW + .036) * k), t, font=font(int(.024 * k)), fill=235); d.rectangle([((x + rep) % 2.0 - .035) * k, (r_ * ROW + .036) * k, ((x + rep) % 2.0 - .010) * k, (r_ * ROW + .062) * k], outline=235, width=max(1, int(.002 * k)))
    S.lay((.055, .035, .06), .8, mask=S.draw(stamp) * smooth(-1.3, .5, S.n(.012, 25, .6, 3) + .5 * g) * .8)
    def pen(d, k):
        for r_ in range(ROWS):
            for _ in range(2): x = R.uniform(.1, 2.3); d.line([(x * k, (r_ * ROW + .004) * k), ((x + R.normal(0, .0015)) * k, ((r_ + 1) * ROW - .004) * k)], fill=200, width=max(1, int(.001 * k)))
            if r_ % 3 == 0: x = R.uniform(.1, 2.2); d.line([(x * k, (r_ * ROW + .03) * k), ((x + .04) * k, (r_ * ROW + .07) * k)], fill=200, width=max(1, int(.001 * k))); d.line([(x * k, (r_ * ROW + .07) * k), ((x + .04) * k, (r_ * ROW + .03) * k)], fill=200, width=max(1, int(.001 * k)))
    S.lay((.09, .09, .10), .5, mask=S.draw(pen) * .6)
    c, h = end_grain(S, 48, .1, .05, 5); m = (row == ROWS - 1).astype(f32); S.nor *= (1 - m)[..., None]; S.hgt *= 1 - m; S.lay(c, .88, hgt=h, mask=m); S.col = S.col.clip(.01, .85); S.save('timber', 87)


def end_grain(S, cells, pitch, h, seed):
    """Sawn ends, pitch x h metres each: growth rings, checks, saw scratches. Returns colour and height."""
    R = np.random.default_rng(seed); nx = int(round(S.W / pitch)); cell = (np.floor(S.X / pitch) + nx * np.floor((S.Y % (2 * h)) / h)).astype(int) % cells; x, y = S.X % pitch, S.Y % h
    P = np.array([(R.uniform(-.02, .12), R.choice([-1, 1]) * R.uniform(.03, .10), R.uniform(.0028, .0055)) for _ in range(cells)], f32)[cell]
    q = np.hypot(x - P[..., 0], y - P[..., 1]) + .0006 * S.n(.03, 81) + .00015 * S.n(.004, 82, 1); f = (q / P[..., 2]) % 1; late = smooth(.45, .93, f) * smooth(1.0, .955, f)
    c = mix(np.broadcast_to(np.array([.56, .40, .235], f32), S.col.shape), np.broadcast_to(np.array([.27, .145, .066], f32), S.col.shape), late * .85) * (1 + .06 * S.n(.05, 83) + .06 * S.n(.0015, 84, .2, 2))[..., None]
    an = np.arctan2(y - P[..., 1], x - P[..., 0]); ck = smooth(2.3, 2.9, noise(1, 4096, 30, .6, seed + 6)[0][((an + 4) * 480).astype(int) % 4096] + .5 * S.n(.02, 87)); c = c * (1 - .55 * ck)[..., None]
    sw = np.sin((x * .3 + y) * 2 * math.pi / .0016 + 2 * S.n(.05, 88)); c = c * (1 + .03 * sw)[..., None] * (1 - .10 * smooth(.4, 1.6, S.n(.06, 89)))[..., None]; return c, .00003 * sw - .0008 * ck


@job
def core_endgrain():
    S = Surf(.4, .1, 1024 / .4, 17); c, h = end_grain(S, 8, .1, .05, 5); S.lay(c, .88, hgt=h); S.save('core_endgrain', 86)


@job
def plywood():
    S = Surf(2.44, 1.22, 2048 / 2.44, 18); c1, n1, r1 = S.hexed('plywood', .75, 1, cell=.9, spin=False); w = S.n(1.2, 2); g = np.asarray(Image.fromarray(noise(S.h, S.w // 50, 6, 1.0, 3)).resize((S.w, S.h), Image.BICUBIC), f32)
    S.lay(tone(c1, (.545, .405, .255), .85, 1.5), .62, n1 * .8); S.col *= (1 + .07 * g + .04 * w)[..., None]
    cath = np.sin((S.Y - .61 + .10 * np.sin(S.X * 1.6 + 1) + .02 * S.n(.8, 4)) ** 2 * 260 + S.X * 1.5); S.col *= (1 + .05 * cath)[..., None]
    R = np.random.default_rng(6); pts = [(R.uniform(.1, 2.3), R.uniform(.1, 1.1)) for _ in range(9)]
    def pat(d, k):
        for x, y in pts: d.ellipse([(x - .055) * k, (y - .021) * k, (x + .055) * k, (y + .021) * k], fill=255)
    m = S.draw(pat); S.lay(S.col * np.array([1.12, 1.08, .98], f32), .6, mask=m * .8); S.col *= (1 - .3 * (ndi.gaussian_filter(m, 1.0) * (1 - ndi.gaussian_filter(m, 1.0)) * 4))[..., None]
    kn = blobs(S, [(R.uniform(0, 2.44), R.uniform(0, 1.22), q, q * .6) for q in R.uniform(.004, .012, 16)], .002); S.lay((.17, .085, .04), .6, mask=kn * .8)
    def st(d, k): d.text((1.9 * k, 1.13 * k), 'EN 636-2  18mm  BB/CC', font=font(int(.025 * k)), fill=220)
    S.lay((.10, .06, .05), .8, mask=S.draw(st) * smooth(-1, .6, S.n(.01, 7, .5, 2)) * .7); d_ = smooth(.7, 2.0, S.wear('SurfaceImperfections003', 1.0, 8, kind='opacity')); S.col *= (1 - .16 * d_)[..., None]
    f = S.draw(lambda d, k: [sole(d, k, x, y, a, 1.0, l) for x, y, a, l in ((1.45, .5, .2, True), (1.75, .75, .1, False), (.35, .8, 2.9, True))], blur=.002) * smooth(-.5, 1, S.n(.05, 9)); S.lay((.45, .42, .37), .9, mask=f * .45)
    S.save('plywood', 85)


@job
def ply_edge():
    S = Surf(.5, .072, 1024 / .5, 19); k = S.Y / .002 ; lay = np.floor(k + .05 * S.n(.05, 1)); f = k % 1; along = (lay % 2 == 0); R = np.random.default_rng(1); t = R.uniform(-.15, .15, 80)[lay.astype(int).clip(0, 79)]
    a = np.where(along[..., None], np.array([.52, .37, .215], f32), np.array([.30, .185, .095], f32)) * (1 + t)[..., None]; S.lay(a, .85); g = noise(S.h, S.w, 3, .2, 2, 2); S.col *= (1 + .10 * g * (~along))[..., None]
    glue = np.exp(-(np.minimum(f, 1 - f) / .07) ** 2); S.col *= (1 - .55 * glue)[..., None]; v = smooth(2.5, 2.9, S.n(.02, 3, .8)) * (~along); S.col *= (1 - .8 * v)[..., None]; S.hgt -= .0006 * v + .0001 * glue; S.save('ply_edge', 84)


@job
def deck_boards():
    S = Surf(2.0, 1.0, 1024, 20); c, n, r_ = S.grid('brown_planks_09', 1.0, (0, .02)); c2, n2, r2 = S.grid('brown_planks_09', 1.0, (.43, .45)); m = smooth(.95, 1.05, S.X); c, n, r_ = mix(c, c2, m), mix(n, n2, m), mix(r_, r2, m)
    S.lay(tone(c, (.25, .165, .095), .9, 1.2), .9, n); S.col *= (1 - .3 * smooth(.2, 1.6, S.n(.5, 3)))[..., None]; S.save('deck_boards', 82)


def knocks(S, seed, amount=1.0):
    """Where paint is knocked off a door or a frame, 0 at the rim of a chip and 1 in its middle: small chips with corners, most
    of them in groups where something has hit twice, a few flakes along the grain, thin scrapes. Per square metre, wraps round."""
    r = np.random.default_rng(seed); px = S.w / S.W; out = np.zeros((S.h, S.w), f32); rough = .6 * S.n(.004, seed + 60) + .4 * S.n(.0016, seed + 61)
    chips = []
    for _ in range(int(11 * amount)):
        c = r.random(2) * (S.W, S.H); lean = r.uniform(0, np.pi)
        chips += [(c + r.normal(0, .016, 2) * (1.6, .8), min(.0085, .0024 * np.exp(r.normal(0, .55))), r.uniform(1.0, 2.4), lean + r.normal(0, .5)) for _ in range(r.integers(2, 8))]
    chips += [(r.random(2) * (S.W, S.H), .0016 * np.exp(r.normal(0, .5)), r.uniform(1, 2), r.uniform(0, np.pi)) for _ in range(int(45 * amount))]
    for _ in range(int(9 * amount)):   # a flake is a row of them that have run together
        c = r.random(2) * (S.W, S.H); at = 0
        for _ in range(r.integers(3, 9)): size = r.uniform(.0014, .0042); chips.append((c + (at, r.normal(0, .0016)), size, r.uniform(1.0, 2.2), r.normal(0, .35))); at += size * r.uniform(1.0, 2.6)
    chips += [(r.random(2) * (S.W, S.H), .0007, r.uniform(16, 60), r.normal(1.2, .5)) for _ in range(int(9 * amount))]
    for c, size, long, a in chips:
        reach = int(size * long * 1.8 * px) + 3; x0, y0 = int(c[0] * px), int(c[1] * px); X, Y = np.meshgrid(np.arange(x0 - reach, x0 + reach + 1), np.arange(y0 - reach, y0 + reach + 1))
        x, y = X / px - c[0], Y / px - c[1]; u, v = (x * np.cos(a) + y * np.sin(a)) / (size * long), (-x * np.sin(a) + y * np.cos(a)) / size
        k = r.integers(4, 7); t = np.arctan2(v, u); side = np.cos((t - r.random() * 6 + np.pi / k) % (2 * np.pi / k) - np.pi / k); d = np.hypot(u, v) * (.55 + .45 * side)   # corners, not an ellipse
        at = (Y % S.h, X % S.w); out[at] = np.maximum(out[at], 1 - d + (.22 if long < 10 else .55) * rough[at])
    return out


def enamel(S, col, seed, chips=.0, wood=True, gloss=.36, under=(.50, .47, .38), drag=1.0, grime=.30):
    """Thick old gloss: brush drag along x, chips to undercoat then substrate, grime in the hollows."""
    br = drag * np.asarray(Image.fromarray(noise(S.h, max(8, S.w // 60), 4, .5, seed + 1)).resize((S.w, S.h), Image.BICUBIC), f32); w = S.wear('SurfaceImperfections003', .8, seed + 2, kind='opacity'); S.lay(np.array(col, f32) * (1 + .05 * br + .06 * S.n(.4, seed + 3))[..., None], gloss + .10 * np.tanh(w) + .04 * br)
    S.hgt += .00006 * br; base = (.40, .26, .14) if wood else (.17, .075, .035)
    if wood: q = knocks(S, seed + 4, 1 + chips); a, b = smooth(.02, .12, q), smooth(.30, .42, q + .10 * S.n(.05, seed + 5)) * (q > .02)
    else: q = S.hexed('rusty_metal_04', 1.4, seed + 4, spin=True, kinds=('diff',))[0]; q = (q[..., 0] - q[..., 2]) / (lum(q) + .02); q = (q - q.mean()) / q.std() + chips + .55 * S.n(.35, seed + 5); a, b = smooth(1.0, 1.5, q), smooth(1.5, 1.9, q)
    S.lay(under, .6, None, -.00025, mask=a); S.lay(np.array(base, f32) * (1 + .2 * br[..., None]), .85, None, -.00025, mask=b)
    S.lay((.30, .27, .22), .9, mask=smooth(.5, 2.4, w) * grime); return a, b


@job
def frame_painted(): S = Surf(1.0, 1.0, 1024, 22); enamel(S, (.045, .062, .066), 1, grime=.16); S.save('frame_painted', 82)


@job
def cream_painted(): S = Surf(1.0, 1.0, 1024, 23); enamel(S, (.60, .555, .44), 31, .25, under=(.105, .135, .11)); S.save('cream_painted', 82)


@job
def primed():
    S = Surf(1.0, 1.0, 1024, 24); c, n, r_ = S.grid('hinoki_planks', 1.89); br = np.asarray(Image.fromarray(noise(S.h, S.w // 60, 4, .5, 1)).resize((S.w, S.h), Image.BICUBIC), f32); S.lay(np.array([.72, .705, .66], f32) * (1 + .035 * br + .03 * S.n(.3, 2))[..., None], .62, None); S.hgt += .00005 * br
    S.col *= (1 - .10 * smooth(.6, 2, S.wear('SurfaceImperfections003', .8, 3, kind='opacity')))[..., None]; S.save('primed', 82)


@job
def railing():
    S = Surf(1.0, 1.0, 1024, 25); a, b = enamel(S, (.155, .185, .155), 1, .10, wood=False, gloss=.40, under=(.25, .085, .045)); bare = smooth(1.35, 1.75, S.wear('rusty_metal_04', 1.0, 9) + .5 * S.n(.25, 10)); S.lay((.42, .41, .39), .36, None, -.0002, mask=bare); S.met = np.maximum(S.met, bare); S.save('railing', 83)


@job
def beam():
    S = Surf(2.0, 1.0, 640, 26); w = S.wear('rusty_metal_sheet', 2.0, 1); S.lay(np.array([.23, .070, .042], f32) * (1 + .10 * w + .08 * S.n(.4, 2))[..., None], .72); rst = smooth(.9, 1.7, w + .4 * S.n(.2, 3)); S.lay((.15, .060, .028), .9, None, .0003, mask=rst * .8)
    sc = S.wear('Scratches003', 1.0, 4, kind='opacity') if os.path.exists(f'{DL}/ac/Scratches003/Scratches003_2K-JPG_Opacity.jpg') else S.n(.02, 5); S.lay((.40, .36, .30), .9, mask=smooth(-.6, 2.4, S.n(.6, 6)) * .14); S.save('beam', 82)


@job
def galvanised():
    S = Surf(1.0, 1.0, 1024, 27); pts = np.random.default_rng(1).random((900, 2)); from scipy.spatial import cKDTree
    tile = np.concatenate([pts + (i, j) for i in (-1, 0, 1) for j in (-1, 0, 1)]); _, idx = cKDTree(tile).query(np.stack([S.X, S.Y], -1).reshape(-1, 2)); t = np.random.default_rng(2).uniform(-1, 1, 900)[idx % 900].reshape(S.X.shape).astype(f32)
    w = S.wear('rusty_metal_sheet', 1.5, 3); S.lay(np.array([.50, .515, .52], f32) * (1 + .07 * t + .05 * w)[..., None], .50 + .06 * t); S.met[:] = .55      # zinc dulls to a grey oxide that scatters light like paint
    ox = smooth(.9, 2.0, w); S.lay((.50, .50, .48), .8, mask=ox * .6); S.met *= 1 - .7 * ox * .6; S.save('galvanised', 82)


@job
def aluminium():
    S = Surf(.5, .5, 2048, 28); br = np.asarray(Image.fromarray(noise(S.h, 12, 3, .1, 1, 2)).resize((S.w, S.h), Image.BICUBIC), f32); S.lay(np.array([.74, .745, .75], f32) * (1 + .03 * br)[..., None], .34 + .04 * br); S.met[:] = 1; S.hgt += .000004 * br
    d = smooth(.8, 2.2, S.wear('SurfaceImperfections003', .6, 2, kind='opacity')); S.lay((.45, .43, .39), .85, mask=d * .35); S.met *= 1 - .35 * d; S.save('aluminium', 82)


@job
def fire_door():
    S, Z, Y = plane('fire_door', 2048 / 2.085, 29); y = Y - 1.02; side = np.minimum(np.abs(Z + 3.415), np.abs(Z + 2.485))
    # it rusts where it is kicked, wetted and knocked: along the foot, down the two edges, and nowhere else
    worn = -2.6 + 3.5 * np.exp(-y / .07) + 2.4 * np.exp(-side / .007) + 1.1 * np.exp(-((y - 1.0) / .25) ** 2 - side / .05); a, b = enamel(S, (.235, .275, .290), 1, worn, wood=False, gloss=.38, under=(.30, .30, .29), drag=.3); w = S.n(.45, 5); S.col *= (1 + .05 * w)[..., None]
    S.hgt += .00005 * noise(S.h, S.w, .004 * S.ppm, .3, 6, 2)
    def scuff(d, k):
        R = np.random.default_rng(7)
        for _ in range(150):
            x, yy, l, an = R.uniform(.06, .98), abs(R.normal(0, .16)) + .03, R.uniform(.02, .22), R.normal(0, .25); d.line([(x * k, (2.085 - yy) * k), ((x + l * math.cos(an)) * k, (2.085 - yy + l * math.sin(an)) * k)], fill=int(R.uniform(60, 230)), width=max(1, int(R.uniform(.0008, .005) * k)))
        for _ in range(46):
            x, yy, l = R.uniform(.1, .95), R.normal(1.0, .12), R.uniform(.02, .10); d.line([(x * k, (2.085 - yy) * k), ((x + l) * k, (2.085 - yy + R.normal(0, .02)) * k)], fill=int(R.uniform(60, 180)), width=max(1, int(.001 * k)))
    m = S.draw(scuff); S.lay((.05, .048, .046), .55, mask=m * .55 * smooth(-.8, .6, S.n(.05, 8))); S.lay((.42, .43, .43), .3, None, -.0001, mask=smooth(.55, .9, m) * smooth(.3, 1.2, S.n(.1, 9)) * .8)
    S.lay((.33, .30, .25), .92, mask=(.55 * np.exp(-y / .10) + .12 * smooth(.3, 1.8, w)).clip(0, .7)); grime = np.exp(-(((Z + 2.70) / .12) ** 2 + ((y - 1.12) / .16) ** 2)); S.col *= (1 - .28 * grime)[..., None]
    S.lay((.70, .71, .69), .35, None, .0003, mask=S.draw(lambda d, k: d.rectangle([(.52 - .15) * k, (2.085 - 1.33) * k, (.52 + .15) * k, (2.085 - 1.23) * k], fill=255))); S.lay((.012, .20, .085), .33, mask=S.draw(lambda d, k: (d.rectangle([(.52 - .143) * k, (2.085 - 1.323) * k, (.52 + .143) * k, (2.085 - 1.237) * k], fill=255), [d.text((.52 * k, (2.085 - y) * k), t, font=font(int(h * k)), fill=0, anchor='mm') for y, t, h in ((1.297, 'PUSH BAR', .034), (1.260, 'TO OPEN', .034))])))
    def sign(d, k): d.ellipse([(.52 - .042) * k, (2.085 - 1.56 - .042) * k, (.52 + .042) * k, (2.085 - 1.56 + .042) * k], fill=255)
    m = S.draw(sign); S.lay((.022, .085, .33), .32, None, .0003, mask=m)
    def txt(d, k):
        for i, t in enumerate(('FIRE', 'DOOR', 'KEEP SHUT')): f = font(int((.018 if i < 2 else .012) * k)); d.text((.52 * k, (2.085 - 1.56 - .018 + i * .018) * k), t, font=f, fill=255, anchor='mm')
    S.lay((.75, .75, .73), .35, mask=S.draw(txt)); S.save('fire_door', 85)


@job
def mineral_wool():
    """Stone wool slab: matted fibre with a slight nap and a few tufts pulled loose."""
    S = Surf(.6, .6, 1024 / .6, 30); R = np.random.default_rng(30); w = S.w; f = np.zeros((w, w), f32)
    for lay_, (n, l0, l1, spread) in enumerate(((9000, 14, 60, .5), (9000, 10, 44, .8), (7000, 8, 34, 1.4))):       # each layer covers the one below in part
        im = Image.new('F', (w, w), 0); d = ImageDraw.Draw(im); q = Image.new('L', (w, w), 0); dq = ImageDraw.Draw(q)
        for _ in range(n):
            x, y, l, an, k, g = R.uniform(0, w), R.uniform(0, w), R.uniform(l0, l1), R.normal(0, spread), R.normal(0, .02), R.normal(0, 1); p = [(x, y)]
            for _ in range(5): an += k * l; x += math.cos(an) * l / 5; y += math.sin(an) * l / 5; p.append((x, y))
            for ox in (0, -w):
                for oy in (0, -w): pp = [(u + ox, v + oy) for u, v in p]; d.line(pp, fill=float(g)); dq.line(pp, fill=255)
        m = np.asarray(q, f32) / 255 * (.55 + .2 * lay_); f = f * (1 - m) + np.asarray(im, f32) * m
    t = (np.minimum(np.arange(w), w - 1 - np.arange(w)) / 90).clip(0, 1); nap = noise(w, w, 60, 1.6, 5, 3) * np.minimum.outer(t, t)
    S.lay(np.array([.40, .335, .185], f32) * (1 + .24 * f + .012 * nap)[..., None], .97); S.col *= np.array([1, 1, 1], f32) + .10 * smooth(.4, 1.6, f)[..., None] * np.array([.2, .3, .9], f32); S.hgt += .00016 * f + .00008 * nap; S.save('mineral_wool', 80)


@job
def tile():
    """Hand-glazed tile body: one 200 x 100 tile per repeat, pooled glaze at the edges, fine craze."""
    S = Surf(.8, .4, 1024 / .8, 31); ix, iy = np.floor(S.X / .2), np.floor(S.Y / .1); x, y = S.X % .2, S.Y % .1; ed = np.minimum(np.minimum(x, .2 - x), np.minimum(y, .1 - y)); t = np.random.default_rng(2).uniform(-1, 1, 16)[(ix + 4 * iy).astype(int)]
    n1, n2 = S.n(.035, 1, 2.2), S.n(.12, 2, 2.2); R = np.random.default_rng(5); gx, gy = R.uniform(-1, 1, (2, 16))[:, (ix + 4 * iy).astype(int)]; run = gx * (x / .2 - .5) + gy * (y / .1 - .5); pool = np.exp(-ed / .0035); v = 1 + .035 * n1 + .17 * t + .10 * run - .30 * pool + .45 * np.exp(-((ed - .0022) / .0012) ** 2); S.lay(np.array([.036, .125, .092], f32) * v[..., None], .10 + .02 * smooth(.4, 2, n2)); S.hgt += .00012 * n1 + .00030 * n2 - .0003 * pool
    sp = blobs(S, [(a, b, q, q) for a, b, q in np.random.default_rng(3).uniform((0, 0, .0003), (.8, .4, .0012), (90, 3))], .0002); S.lay((.02, .03, .025), .4, None, -.0002, mask=sp * .8); S.save('tile', 94)


@job
def grout(): S = Surf(.5, .5, 1024, 32); c, n, r_ = S.grid('granular_concrete', .5); S.lay(tone(c, (.44, .425, .39), .3, 1.2), .92, n); S.save('grout', 80)


@job
def ext_brick():
    S = Surf(2.4, 2.4, 1024 / 2.4, 33); c, n, r_ = S.grid('red_bricks_04', 42 * .075 / 1.0); S.lay(tone(c, (.215, .135, .098), .45), .88, n); S.save('ext_brick', 82)


@job
def core_brick():
    """Section through a one-brick wall: stretchers either side of a mortar collar."""
    S = Surf(.9, .45, 1024 / .9, 34); y = S.Y % .225; hx = (S.X + np.where((S.Y % .45) > .225, .1125, 0)) % .225; hy = np.where(y < .1075, y, y - .1125); e = np.minimum(np.minimum(hx, .215 - hx), np.minimum(hy, .1025 - hy)); m = smooth(-.0005, .0015, e + .0012 * S.n(.02, 1))
    g, gn, gr = S.hexed('granular_concrete', .9, 2); S.lay(tone(g, (.225, .21, .185), .5, 1.6), .95, gn); idr = np.random.default_rng(3).uniform(.62, 1.25, 64)[((S.X // .225) + 4 * (S.Y // .1125)).astype(int) % 64]
    S.lay(tone(g, (.175, .088, .060), .3, 2.2) * idr[..., None], .92, gn * 1.4, .0008, mask=m); S.lay((.075, .045, .038), .9, mask=smooth(1.3, 2.2, S.n(.02, 5, .8)) * m * .7); S.lay((.20, .185, .16), .95, mask=smooth(.2, 1.8, S.n(.11, 6)) * .45); S.save('core_brick', 84)


@job
def core_concrete():
    S = Surf(.6, .6, 1024 / .6, 35); from scipy.spatial import cKDTree
    g, gn, gr = S.grid('granular_concrete', 1.2); S.lay(tone(g, (.34, .325, .295), .4, 1.8), .92, gn); R = np.random.default_rng(1); P = R.random((620, 2)) * .6; T = np.concatenate([P + (i * .6, j * .6) for i in (-1, 0, 1) for j in (-1, 0, 1)]); rad = R.gamma(4, .0022, 620).clip(.003, .018)
    d, i = cKDTree(T).query(np.stack([S.X, S.Y], -1).reshape(-1, 2) + .0012 * np.stack([S.n(.015, 2).ravel(), S.n(.015, 3).ravel()], -1)); i = (i % 620).reshape(S.X.shape); d = d.reshape(S.X.shape).astype(f32); m = smooth(0, .001, rad[i].astype(f32) - d)
    pal = np.array([(.36, .325, .27), (.255, .235, .205), (.40, .37, .315), (.30, .235, .175), (.215, .195, .17)], f32)[R.integers(0, 5, 620)[i]] * .72 + np.array([.31, .285, .245], f32) * .28; S.lay(pal * (1 + .10 * S.n(.01, 4, .8))[..., None], .7, None, mask=m); S.save('core_concrete', 84)


@job
def core_gypsum():
    S = Surf(.25, .25, 4096, 36); S.lay(np.array([.74, .725, .685], f32) * (1 + .03 * S.n(.03, 1) + .03 * S.n(.0015, 2, .3, 2))[..., None], .95); p = blobs(S, [(a, b, q, q) for a, b, q in np.random.default_rng(3).uniform((0, 0, .0001), (.25, .25, .0006), (5200, 3))], .0001); S.hgt -= .0002 * p; S.col *= (1 - .35 * p)[..., None]; S.save('core_gypsum', 82)


@job
def core_plaster():
    S = Surf(.5, .5, 2048, 37); c, n, r_ = S.hexed('white_plaster_02', .5, 1); S.lay(tone(c, (.50, .455, .385), .8, 1.6), .95, n); S.hgt += .0004 * S.n(.02, 2, .9) + .0002 * S.n(.003, 3, .5, 2); a = smooth(1.7, 2.2, S.n(.006, 4, .5, 2)); S.lay((.26, .23, .19), .9, mask=a * .7); S.save('core_plaster', 82)


@job
def cloth():
    S = Surf(.54, .54, 1024 / .54, 38); c, n, r_ = S.grid('rough_linen', .27); S.lay(tone(grey(c, 1), (.56, .535, .47), 1, 1.4), .95, n * .8); S.save('cloth', 80)


@job
def cloth_dirt():
    """Unique stains for the 2.46 x 1.94 m dust sheet, multiplied over the weave: years of jobs in cream, white and the green of the dado."""
    W, H = 2.46, 1.94; S = Surf(W, H, 832, 39); R = np.random.default_rng(3); X, Y = S.X, S.Y; S.col[:] = (.88, .855, .79); S.rgh[:] = .97
    w = S.wear('concrete_floor_02', 1.3, 1, blur=.004); grub = .5 * w + S.n(.5, 2) + .5 * S.n(.06, 3); S.col *= (1 - .13 * smooth(.1, 2.2, grub))[..., None] * (1 - np.array([.0, .015, .05], f32) * smooth(.3, 2.0, S.n(.7, 4))[..., None])
    # kept folded in eighths: the creases are soiled and stand up a little
    for a, k, sd in ((X, W, 5), (Y, H, 6)):
        for f in (.25, .5, .75): d = np.abs(a - k * f + .004 * S.n(.4, sd + int(f * 9))); S.hgt += .0006 * np.exp(-(d / .003) ** 2); S.col *= (1 - .10 * np.exp(-(d / .0035) ** 2) * smooth(-1.2, .8, S.n(.05, sd + 2)))[..., None]
    lit = lambda col, m, r=.7: S.lay(np.array(col, f32), r, mask=np.clip(m, 0, 1))
    cream, white, green, umber = (.80, .75, .62), (.93, .93, .91), (.30, .36, .29), (.42, .35, .26)
    # wet things stood on it: a rust-brown tide line, rings of two tins, the marks of the roller tray and of a hand wiped dry
    for x, y, r, sd in ((.62, 1.36, .16, 11), (1.92, .42, .11, 12), (1.30, 1.62, .07, 13)):
        q = np.hypot(X - x, Y - y) / (r * (1 + .16 * S.n(.12, sd) + .03 * S.n(.012, sd + 20))); S.col *= (1 - np.array([.05, .10, .17], f32) * (smooth(1.02, .97, q) * (.35 + .65 * smooth(.62, 1.0, q)))[..., None])
    for x, y, sd, col in ((1.02, .66, 14, white), (1.13, .71, 15, cream)): q = np.hypot(X - x, Y - y); lit(col, smooth(.0052, .0026, np.abs(q - .0835) + .0012 * S.n(.006, sd, 1, 3)) * smooth(-.1, .5, S.n(.07, sd + 1)) * .9)
    def strokes(d, k):
        for x, y, L, a, n, col in st:
            for i in range(n):
                o = (i - n / 2) * .0042 + R.normal(0, .0008); e, b = L * R.uniform(.55, 1), L * R.uniform(0, .25); c_, s_ = math.cos(a), math.sin(a); p = [((x + c_ * t - s_ * (o + .012 * math.sin(3 * t / L))) * k, (y + s_ * t + c_ * (o + .012 * math.sin(3 * t / L))) * k) for t in np.linspace(b, e, 9)]; d.line(p, fill=int(R.uniform(90, 235)), width=max(1, int(R.uniform(.0014, .0046) * k)))
    for col, st in ((green, [(1.52, 1.08, .24, .35, 13, 0), (1.50, 1.17, .17, .22, 10, 0)]), (cream, [(.30, .52, .30, -.5, 15, 0), (2.02, 1.32, .22, 1.9, 12, 0)]), (white, [(1.70, .22, .36, .1, 26, 0), (.72, 1.02, .28, 2.6, 15, 0)])):
        m = S.draw(strokes, blur=.0005); lit(col, smooth(.25, .75, m + .30 * S.n(.0035, 21, 1, 3) + .18 * S.n(.05, 22)) * .85)
    # spatter comes in flicks: one direction, big drops near, a tail of fine ones, and each drop has soaked along the threads
    for i, (col, n) in enumerate(((white, 13), (cream, 11), (green, 9), (umber, 4))):
        pts = []
        for _ in range(n):
            x, y, a, L = R.uniform(0, W), R.uniform(0, H), R.uniform(0, 2 * math.pi), R.uniform(.05, .45)
            for t in R.gamma(1.1, .35, int(R.integers(5, 34))): v = max(.0005, R.lognormal(-6.55, .55) * math.exp(-.7 * t)); f = R.normal(0, .16) * L * (.3 + t); pts.append((x + math.cos(a) * t * L - math.sin(a) * f, y + math.sin(a) * t * L + math.cos(a) * f, v, a, 1 + min(1.6, .9 * t)))
            if R.random() < .5: k = R.uniform(.004, .009); pts += [(x + R.normal(0, k), y + R.normal(0, k), k * R.uniform(.4, 1), a, 1.2) for _ in range(5)]
        def drops(d, k):
            for x, y, v, a, st_ in pts: c_, s_ = math.cos(a), math.sin(a); d.polygon([((x + c_ * v * st_ * math.cos(t) - s_ * v * math.sin(t)) * k, (y + s_ * v * st_ * math.cos(t) + c_ * v * math.sin(t)) * k) for t in np.linspace(0, 2 * math.pi, 18)[:-1]], fill=255)
        m = S.draw(drops, blur=.0005); lit(col, smooth(.30, .62, m + .16 * S.n(.0022, 40 + i, 1, 2) * (m > .02)) * (.72 + .12 * S.n(.03, 50 + i)))
    S.col *= (1 - .07 * smooth(.5, 2.4, S.n(.018, 61, 1.4, 3) + .8 * S.n(.25, 62)))[..., None]
    S.save('cloth_dirt', 84, ao=False)


@job
def grime():
    """Near-white handling dirt for small painted and plastic parts whose colour comes from the vertices."""
    S = Surf(.4, .4, 512 / .4, 44); a, b = S.wear('SurfaceImperfections003', .5, 1, kind='opacity'), S.wear('concrete_floor_02', .6, 2); S.lay((.96, .95, .93), .55 + .10 * np.tanh(a)); S.col *= (1 - .10 * smooth(.3, 2, a) - .08 * smooth(.2, 1.8, b))[..., None]; S.hgt += .00002 * S.n(.004, 3, 1, 3); S.met[:] = 1; S.save('bare_metal', 82); S.met[:] = 0; S.lay((.42, .39, .33), .9, mask=smooth(1.2, 2.4, b + .5 * a) * .35); S.save('grime', 82)


@job
def cardboard():
    S = Surf(.5, .5, 2048, 45); c, n, r_ = S.hexed('Cardboard004', .5, 1, spin=False); S.lay(tone(c, (.33, .205, .115), .8, 1.2), .88, n * .6); fl = np.sin(S.X * 2 * math.pi / .0072); S.hgt += .00005 * fl; S.col *= (1 + .02 * fl)[..., None]; S.col *= (1 - .15 * smooth(.6, 2, S.wear('SurfaceImperfections003', .6, 2, kind='opacity')))[..., None]; S.save('cardboard', 82)


@job
def pavement(): S = Surf(3.6, 3.6, 1024 / 3.6, 40); c, n, r_ = S.grid('large_square_pattern_01', 1.8); S.lay(tone(c, (.30, .285, .26), .5, 1.2), .85, n); S.col *= (1 + .10 * S.n(1.0, 1))[..., None]; S.save('pavement', 80)


@job
def asphalt(): S = Surf(4.0, 4.0, 256, 41); c, n, r_ = S.grid('asphalt_04', 4.04); S.lay(tone(c, (.115, .112, .108), .4, 1.3), .85, n); S.save('asphalt', 80)


def pane_dirt(S, X, Y, seed, edges, amount=1.0, smear=1.0):
    """Coverage of dust and film on old glass, 0 clean to 1 opaque."""
    w = S.wear('SurfaceImperfections003', .9, seed, kind='opacity'); w2 = S.wear('SurfaceImperfections013', 1.4, seed + 1, kind='opacity'); d = .075 + smear * (.020 * w + .022 * w2) + .02 * S.n(1.2, seed + 2)
    rain = np.asarray(Image.fromarray(noise(max(8, S.h // 60), S.w, 4, .3, seed + 3, 3)).resize((S.w, S.h), Image.BICUBIC), f32); d += .020 * rain * smooth(-.5, 1.0, S.n(.9, seed + 4))
    for e in edges: d += .20 * np.exp(-e.clip(0) / .022) + .08 * np.exp(-e.clip(0) / .09)
    # a hand wiped it once
    for cx, cy, rad in ((X.mean() + .55, 1.45, .24), (X.mean() - 1.6, 1.35, .20)):
        q = np.hypot(X - cx, (Y - cy) * 1.2); an = np.arctan2(Y - cy, X - cx); d *= 1 - .55 * smooth(rad, rad * .8, q + .03 * np.sin(an * 3 + 1)) * (.8 + .2 * np.sin(q * 260))
    return d * amount


@job
def glass_w():
    S, Z, Y = plane('glass_w', 4096 / 7.5, 42); E = []
    for z0, z1, y0, y1 in ((.512, 1.875, .537, 2.32), (1.925, 3.288, .537, 2.32), (.512, 1.875, 2.37, 2.888), (1.925, 3.288, 2.37, 2.888), (-3.288, -2.275, .537, 2.32), (-2.225, -1.212, .537, 2.32), (-3.288, -2.275, 2.37, 2.888), (-2.225, -1.212, 2.37, 2.888), (-.80, .10, 2.13, 2.888), (-.70, .0, .90, 1.971)):
        q = np.minimum(np.minimum(Z - z0, z1 - Z), np.minimum(Y - y0, y1 - Y)); E.append(np.where(q > -.02, q, 9))
    d = pane_dirt(S, Z, Y, 1, E)
    # ghost of the old signwriting: the glass under the letters stayed cleaner, their outline kept a line of size. Read from the street.
    def sign(im_d, k):
        serif = lambda h: ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf', int(h * k))
        def put(t, zc, y, h, wide):      # drawn condensed to `wide` metres and centred
            f = serif(h); w = int(f.getlength(t)); L = Image.new('L', (w + 8, int(h * k * 1.3))); ImageDraw.Draw(L).text((4, L.height // 2), t, font=f, fill=255, anchor='lm'); L = L.resize((int(wide * k), L.height), Image.LANCZOS); im_d._image.paste(L, (int((3.75 - zc) * k) - L.width // 2, int((2.95 - y) * k) - L.height // 2), L)
        # each word in its own pane; the halves are mirrored below, so what is read first stands at the far side here
        for t, zc, mid, y, h, wide in (('HALLORAN', 1.194, 1.90, 1.94, .250, 1.16), ('& SON', 2.606, 1.90, 1.94, .250, .72), ('IRONMONGERS', 1.194, 1.90, 1.66, .135, 1.02), ('EST. 1931', 2.606, 1.90, 1.66, .135, .66),
                                       ('KEYS', -2.781, -2.25, 1.93, .22, .60), ('CUT', -1.719, -2.25, 1.93, .22, .46), ('TOOLS', -2.781, -2.25, 1.67, .095, .40), ('PAINT  GLASS', -1.719, -2.25, 1.67, .095, .76), ('14', -.35, -.35, 2.50, .27, .26)): put(t, 2 * mid - zc, y, h, wide)
    t = S.draw(sign); t = t[:, ::-1]                      # mirrored about the wall centre, then moved back below
    o = np.zeros_like(t)
    for zc, half in ((1.90, 1.40), (-2.25, 1.05), (-.35, .40)):
        a, b = int((3.75 - zc - half) * S.ppm), int((3.75 - zc + half) * S.ppm); seg = S.draw(sign)[:, a:b][:, ::-1]; o[:, a:a + seg.shape[1]] = seg
    out = np.clip(ndi.gaussian_filter(o, 2.0) * (1 - ndi.gaussian_filter(o, 2.0)) * 4, 0, 1); wear_ = smooth(-1.1, .6, S.n(.25, 5) + .4 * S.n(.04, 6)); d = d * (1 - .45 * o * wear_) + .20 * out * wear_ + .16 * o * smooth(.7, 1.3, S.n(.12, 7)) * wear_
    # masking tape and old bill-poster corners
    def tape(dr, k):
        for z, y, w_, h_, r_ in ((3.05, 2.05, .10, .024, .3), (2.62, 2.07, .10, .024, -.2), (3.04, 1.66, .09, .024, -.35)): c, s = math.cos(r_), math.sin(r_); dr.polygon([((3.75 - z + (u * c - v * s)) * k, (2.95 - y + (u * s + v * c)) * k) for u, v in ((-w_ / 2, -h_ / 2), (w_ / 2, -h_ / 2), (w_ / 2, h_ / 2), (-w_ / 2, h_ / 2))], fill=255)
    tp = S.draw(tape); d = np.maximum(d, tp * .82); col = np.broadcast_to(np.array([.56, .53, .465], f32), S.col.shape).copy(); col = mix(col, np.broadcast_to(np.array([.60, .47, .25], f32), col.shape), tp)
    glass_out('glass_w', S, col, d)


@job
def glass_p():
    """New toughened glass: nearly clean, with what a week on site leaves on it: hands, a wiped arc, splashes at the foot, the maker's label."""
    S, Z, Y = plane('glass_p', 1536 / 2.45, 43); e = np.minimum(np.minimum(Z - 1.73, 3.73 - Z), np.minimum(Y - .015, 2.415 - Y)); e = np.where(e > -.05, e, 9).clip(0); w = S.wear('SurfaceImperfections003', .9, 50, kind='opacity'); sm = S.wear('SurfaceImperfections013', 1.1, 51, kind='opacity')
    d = .006 + .010 * smooth(.6, 2.2, w) + .016 * smooth(.9, 2.4, sm) + .05 * np.exp(-e / .010) + .02 * np.exp(-e / .05) + .05 * np.exp(-(Y - .015).clip(0) / .10) * (.6 + .4 * S.n(.05, 52))
    for x, y, r, a in ((.42, 1.22, .34, .4), (.66, 1.05, .28, -.7), (1.62, 1.30, .30, 1.1)): d = d + .10 * S.decal(scan('Fingerprints002', 'opacity', 1024), x, 2.45 - y, r, r, a)[0] * smooth(.40, .12, np.hypot(S.X - x, (S.Y - 2.45 + y) * 1.3) / r + .06 * S.n(.06, 54))
    def splash(dr, k):
        R = np.random.default_rng(53)
        for _ in range(170): x, y, q = R.uniform(.05, 2.0), abs(R.normal(0, .22)) + .02, R.uniform(0, 1) ** 3 * .0045 + .0006; dr.ellipse([(x - q) * k, (2.45 - y - q * 1.3) * k, (x + q) * k, (2.45 - y + q * 1.3) * k], fill=int(R.uniform(90, 230)))
    d = np.maximum(d, S.draw(splash, blur=.0005) * .55); q = np.hypot(S.X - 1.25, (S.Y - .95) * .9); d = d * (1 - .6 * smooth(.42, .36, q) * smooth(.18, .24, q)); col = np.broadcast_to(np.array([.56, .53, .465], f32), S.col.shape).copy()
    # label with print on it, one corner lifted
    lx, ly = 1.20, .33; box = smooth(.0012, 0, np.maximum(np.abs(S.X - lx) - .052, np.abs(S.Y - ly) - .037)) * (1 - ((S.X - lx) - (S.Y - ly) > .080))
    def ink(dr, k): dr.text((lx * k, (ly - .021) * k), 'ARGENT', font=font(int(.017 * k)), fill=255, anchor='mm'); dr.rectangle([(lx - .044) * k, (ly - .008) * k, (lx + .044) * k, (ly - .0065) * k], fill=255); [dr.line([((lx - .042) * k, (ly + .002 + i * .0065) * k), ((lx - .042 + (.05, .066, .038, .058)[i]) * k, (ly + .002 + i * .0065) * k)], fill=150, width=max(1, int(.0018 * k))) for i in range(4)]
    m = S.draw(ink); col = mix(col, mix(np.broadcast_to(np.array([.62, .61, .56], f32), col.shape), np.broadcast_to(np.array([.06, .10, .20], f32), col.shape), m), box); d = np.maximum(d, box * .97)
    st = S.draw(lambda dr, k: dr.text(((3.55 - 1.70) * k, (2.45 - .10) * k), 'TOUGHENED EN 12150', font=font(int(.012 * k), False), fill=255)); d = np.maximum(d, st * .30); glass_out('glass_p', S, col, d)


def glass_out(name, S, col, a):
    os.makedirs(OUT, exist_ok=True); A = np.concatenate([srgb(col), a.clip(0, 1)[..., None]], -1); Image.fromarray((A * 255 + .5).astype(np.uint8), 'RGBA').save(f'{OUT}/{name}_d.webp', quality=86, method=5, exact=True)
    print(name, 'mean coverage', round(float(a.mean()), 3), flush=True)


@job
def bench_top():
    """Three scarred planks: glue, paint rings, saw kerfs, burns. World 1.8 x .70 m, v runs along +z."""
    S = Surf(1.8, .7, 2048 / 1.8, 60); R = np.random.default_rng(60); c, n, r_ = S.grid('raw_wooden_floor_01', 1.4, (.2, .33)); w = S.wear('raw_wooden_floor_01', 1.1, 3, .004); S.lay(tone(c, (.455, .355, .245), .6, 1.15), .72 + .14 * r_, n * .8)
    p = np.floor(S.Y / .2335); S.col *= np.array([.92, 1.06, .97], f32)[np.clip(p, 0, 2).astype(int)][..., None]; g = S.wear('SurfaceImperfections003', .5, 4, kind='opacity'); S.lay((.13, .10, .072), .6, mask=(.16 * smooth(-.2, 1.8, S.n(.5, 5) + .5 * w)).clip(0, .5)); S.lay((.45, .41, .34), .95, mask=(.30 * smooth(.2, 2.2, g + .4 * S.n(.4, 6))).clip(0, .5))
    def cuts(d, k):
        for _ in range(150):
            x, y, a, l = R.uniform(0, 1.8), R.uniform(0, .7), R.choice([R.normal(math.pi / 2, .08), R.uniform(0, 3.14)]), R.uniform(.02, .16); d.line([(q[0] * k, q[1] * k) for q in wander(x, y, x + l * math.cos(a), y + l * math.sin(a), .0006, 12, R)], fill=int(R.uniform(90, 255)), width=max(1, int(R.uniform(.0004, .0012) * k)))
    m = S.draw(cuts); S.lay((.36, .25, .155), None, None, -.0009, mask=m * .75)
    def kerfs(d, k):
        for x in (.105, .118, .149, .33, 1.52): d.line([(x * k, .7 * k), ((x + R.normal(0, .002)) * k, (.7 - R.uniform(.012, .05)) * k)], fill=255, width=int(.0022 * k))
    S.lay((.055, .038, .026), 1, None, -.004, mask=S.draw(kerfs))
    for x, y, rad, col, f in ((.30, .20, .080, (.50, .48, .42), .8), (1.33, .13, .078, (.045, .075, .080), .9), (1.05, .60, .041, (.10, .060, .033), .55), (.86, .17, .052, (.42, .15, .06), .7), (1.60, .55, .080, (.52, .50, .45), .5)):
        d = np.hypot(S.X - x, S.Y - y) - rad; th = np.arctan2(S.Y - y, S.X - x); br = smooth(-.9, .5, np.sin(th * 2.3 + x * 9) + .8 * S.n(.03, int(x * 50))); m = np.exp(-(d / .0016) ** 2) * br * f; S.lay(col, .5, None, .0002, mask=m)
    pts = [(R.normal(.32, .2) % 1.8, R.uniform(.02, .68), abs(R.normal(0, .0035)) + .0012) for _ in range(150)] + [(R.uniform(0, 1.8), R.uniform(0, .7), abs(R.normal(0, .002)) + .0008) for _ in range(260)]
    cols = [(.56, .54, .48), (.05, .08, .085), (.42, .15, .06), (.60, .55, .42)]
    for i, col in enumerate(cols):
        def dr(d, k, q=pts[i::4]):
            for x, y, a in q: d.ellipse([(x - a) * k, (y - a * .9) * k, (x + a) * k, (y + a * .9) * k], fill=255)
        S.lay(col, .45, None, .0004, mask=smooth(.3, .7, S.draw(dr) + .08 * S.n(.004, 20 + i)) * .95)
    gl = smooth(1.35, 1.7, S.n(.16, 9) + .35 * w) * smooth(.5, .1, np.abs(S.X - .72)); S.lay((.52, .47, .36), .32, None, .0009, mask=gl * .9)
    for i in (1, 2):
        d = np.abs(S.Y - i * .2335 - .0003); S.lay((.03, .022, .016), 1, None, -.003, mask=smooth(.0016, .0004, d)); S.col *= (1 - .35 * np.exp(-(d / .006) ** 2))[..., None]
    def nails(d, k):
        for x in (.10, 1.70):
            for z in (.0565, .1765, .29, .41, .5235, .6435): d.ellipse([(x - .0062) * k, (z - .0062) * k, (x + .0062) * k, (z + .0062) * k], fill=255)
    S.lay((.05, .04, .033), .7, mask=S.draw(nails, blur=.0014) * .75); S.save('bench_top', 86)


BENCH_ROWS = ((0, .045), (.045, .045), (.09, .095), (.185, .095), (.28, .07), (.35, .07))      # start and height, m


@job
def bench_edge():
    """What hands, hips and boots reach of the bench. World 1.8 x .42 m in rows: north and south edge of the top, north and south rail, legs with their feet at u 0 and .5."""
    S = Surf(1.8, .42, 2048 / 1.8, 63); X, Y = S.X, S.Y; R = np.random.default_rng(63); at = np.array([a for a, _ in BENCH_ROWS], f32); row = np.searchsorted(at, Y, 'right') - 1; H = np.array([h for _, h in BENCH_ROWS], f32)[row]; ly = Y - at[row]
    ci, ni, ri = (scan('hinoki_planks', k) for k in ('diff', 'nor', 'rough')); pitch = 1.89 / 13; edge, rail, leg = row < 2, (row == 2) | (row == 3), row > 3; half = leg & (X > .9); lx = X - .9 * half
    pick = np.array([R.permutation(13)[:8]])[0][row + 2 * half]; off = R.uniform(0, 1.89, 8)[row + 2 * half]; u, v = (X + off) / 1.89, (pick * pitch + .024 + ly) / 1.89
    c = bilinear(ci, u, v); c = np.clip(c / c.mean((0, 1)), .02, 5) ** 1.2; S.lay(c * np.array([.235, .158, .094], f32), .60 + .25 * bilinear(ri, u, v), bilinear(ni, u, v)[..., :2] * 1.3)
    g, w = S.wear('SurfaceImperfections003', .5, 4, kind='opacity'), S.wear('raw_wooden_floor_01', 1.1, 3, .003); streak = np.asarray(Image.fromarray(noise(S.h, max(8, S.w // 60), 5, .6, 64)).resize((S.w, S.h), Image.BICUBIC), f32)
    S.lay((.062, .045, .031), .72, mask=(.62 * smooth(-1.2, 1.9, .5 * g + .5 * w + .6 * streak)).clip(0, .75)); lo = np.minimum(ly, H - ly)
    # greasy hands along the upper corner, hips and aprons across the middle: dark, and polished
    wide = S.n(.32, 5, oct=3); reach = smooth(.02, .30, X) * smooth(1.78, 1.45, X); hand = edge * (.55 + .45 * np.tanh(wide)) * (.25 + .75 * reach) * (np.exp(-ly / .020) + .62) * (.80 + .20 * np.tanh(g)); S.lay((.042, .030, .021), .40, mask=(hand * 1.15).clip(0, .92))
    S.lay((.050, .037, .027), .5, mask=((rail * (.70 * np.exp(-(H - ly) / .010) + .34 * smooth(-.6, 1.4, S.n(.22, 6)))) + leg * .42 * smooth(0, 1.5, S.n(.2, 7) + .5 * streak)).clip(0, .7))
    # legs: wet mop and boots below, plaster splashed up
    S.lay((.070, .055, .043), .8, mask=leg * (.80 * np.exp(-lx / (.055 + .02 * np.tanh(S.n(.03, 8)))) + .28 * np.exp(-lx / .22))); S.lay((.50, .475, .42), .92, None, .0003, mask=leg * np.exp(-lx / .16) * smooth(1.3, 2.1, S.n(.011, 9, .8, 4)) * .7)
    def boots(d, k):
        for q in range(26):
            r_, x, y = R.integers(4, 6), R.uniform(.03, .34) + .9 * R.integers(0, 2), R.uniform(.006, .064); a = at[r_] + y; d.line([(p * k, m * k) for p, m in wander(x, a, x + R.normal(0, .03), a + R.uniform(-.03, .03), .002, 8, R)], fill=int(R.uniform(60, 200)), width=max(1, int(R.uniform(.001, .005) * k)))
    S.lay((.030, .028, .026), .6, mask=S.draw(boots, blur=.0008) * smooth(-1, .8, S.n(.006, 10, .8, 3)) * .7)
    # knocks along every corner: old ones filled with dirt, newer ones pale; torn slivers
    def knocks(new):
        def f(d, k):
            for r_, (a, h) in enumerate(BENCH_ROWS):
                for q in range((34, 34, 16, 16, 14, 14)[r_] // (2 if new else 1)):
                    x, up = R.uniform(0, 1.8), R.random() < (.75 if r_ < 2 else .5); rx, ry = R.uniform(.0012, .009), R.uniform(.0010, .0042); y = a + (R.uniform(0, .003) if up else h - R.uniform(0, .003)); d.ellipse([(x - rx) * k, max(y - ry, a) * k, (x + rx) * k, min(y + ry, a + h) * k], fill=int(R.uniform(110, 255)))
        return f
    ragged = smooth(-1.6, .1, S.n(.003, 11, .8, 3)); m = S.draw(knocks(False), blur=.0005) * ragged; S.lay((.085, .060, .040), .85, None, -.0012, mask=m * .85); m = S.draw(knocks(True), blur=.0004) * ragged; S.lay((.32, .225, .135), .85, None, -.0011, mask=m * .75)
    def slivers(d, k):
        for r_, x, l, h in ((0, .52, .085, .0042), (0, 1.21, .050, .0030), (0, 1.60, .036, .0050), (1, .24, .060, .0040), (1, .95, .110, .0035), (2, .70, .070, .0050), (3, 1.10, .055, .0060)): a = at[r_] + (0 if r_ < 2 else .095 - h); b = wander(x, a + h, x + l, a + h * .2, .0012, 14, R); d.polygon([(x * k, a * k)] + [(p * k, q * k) for p, q in b] + [((x + l) * k, a * k)], fill=255)
    m = S.draw(slivers); S.lay(c * np.array([.31, .215, .125], f32) * (.86 + .10 * streak.clip(-2, 2))[..., None], .9, None, -.0015, mask=m * .82)
    # saw cuts that come over the south edge from the top, and a few of its own
    def kerfs(d, k):
        for r_, xs in ((1, (.105, .118, .149, .33, 1.52)), (0, (1.655, 1.671))):
            for x in xs: l = R.uniform(.014, .034); d.line([(x * k, at[r_] * k), ((x + R.normal(0, .0008)) * k, (at[r_] + l) * k)], fill=255, width=max(1, int(.0022 * k)))
    S.lay((.045, .032, .022), 1, None, -.003, mask=S.draw(kerfs))
    def scratches(d, k):
        for q in range(150): r_ = R.integers(0, 6); a, h = BENCH_ROWS[r_]; x, y, l = R.uniform(0, 1.8), a + R.uniform(.003, h - .003), R.uniform(.006, .06); d.line([(p * k, min(max(b, a), a + h - .001) * k) for p, b in wander(x, y, x + l, y + R.normal(0, .006), .0012, 8, R)], fill=int(R.uniform(70, 220)), width=max(1, int(R.uniform(.0004, .0010) * k)))
    m = S.draw(scratches); S.col *= (1 + .55 * m)[..., None]; S.hgt -= .0004 * m
    # paint, glue and thinset that ran over the edge and down
    def runs(q):
        def f(d, k):
            for r_, x, l, a in q:
                y, h = BENCH_ROWS[r_]; e = y + min(l, h - .001); p = wander(x, y, x + R.normal(0, .0012), e, .0008, 10, R); d.line([(i * k, j * k) for i, j in p], fill=255, width=max(2, int(a * .8 * k)), joint='curve')
                if l < h: d.ellipse([(p[-1][0] - a * .60) * k, (e - a * 1.2) * k, (p[-1][0] + a * .60) * k, (e + a * .5) * k], fill=255)
                d.polygon([((x + i) * k, j * k) for i, j in ((-a * 1.5, y), (-a * .62, y + a * .7), (-a * .45, y + a * 1.6), (a * .45, y + a * 1.5), (a * .60, y + a * .6), (a * 1.3, y))], fill=255)
        return f
    for i, (col, ro, q) in enumerate((((.56, .54, .48), .42, ((0, .285, .030, .0042), (0, .302, .090, .0052), (0, .331, .013, .0030), (0, 1.12, .018, .0034), (1, 1.42, .036, .0046), (1, 1.437, .015, .0030), (2, .309, .040, .0040))),
                                      ((.05, .08, .085), .38, ((0, 1.335, .090, .0048), (0, 1.352, .021, .0034), (1, .62, .028, .0040), (2, 1.341, .026, .0036))), ((.42, .15, .06), .40, ((0, .872, .016, .0032), (1, .86, .040, .0038))), ((.50, .43, .28), .30, ((0, .640, .024, .0046), (0, .655, .010, .0040), (1, 1.05, .020, .0050))))):
        m = smooth(.30, .70, S.draw(runs(q), blur=.0006) + .10 * S.n(.004, 40 + i, 1, 3)); S.lay(tuple(np.array(col) * .66), ro, None, .0006, mask=m * (.86 - .50 * smooth(.2, 1.4, S.n(.007, 30 + i, 1, 3))))
    def spots(d, k):
        for q in range(110): r_ = R.integers(0, 6); a, h = BENCH_ROWS[r_]; x, y, r = R.uniform(0, 1.8), a + R.uniform(.002, h - .002), .0004 + .0016 * R.random() ** 4; d.ellipse([(x - r) * k, (y - r) * k, (x + r) * k, (y + r) * k], fill=255)
    S.lay((.34, .32, .28), .6, None, .0002, mask=S.draw(spots) * .6); S.col *= (1 - .22 * np.exp(-lo / .0022))[..., None]; S.col = S.col.clip(.012, .8); S.save('bench_edge', 84)


@job
def paint_tin():
    """Wrap label .4964 x .172 m of a half used tin, paint run down over the print."""
    S = Surf(.4964, .172, 2048 / .4964, 61); R = np.random.default_rng(61); S.lay((.62, .605, .56), .42)
    def txt(sel):
        def f(d, k):
            for o in (0, .2482):
                if sel == 0: d.rectangle([(o + .016) * k, .034 * k, (o + .232) * k, .112 * k], fill=255)
                if sel == 1: d.text(((o + .124) * k, .058 * k), 'ALBION', font=font(int(.034 * k)), fill=255, anchor='mm'); d.text(((o + .124) * k, .088 * k), 'TRADE  EGGSHELL', font=font(int(.0125 * k)), fill=255, anchor='mm')
                if sel == 2: d.text(((o + .124) * k, .126 * k), 'BOTTLE GREEN    2.5 L', font=font(int(.0085 * k)), fill=255, anchor='mm'); [d.line([((o + .03) * k, (.137 + i * .0042) * k), ((o + R.uniform(.12, .215)) * k, (.137 + i * .0042) * k)], fill=130, width=int(.0013 * k)) for i in range(5)]
        return f
    S.lay((.030, .105, .085), .36, mask=S.draw(txt(0))); S.lay((.72, .69, .60), .4, mask=S.draw(txt(1))); S.lay((.06, .06, .058), .45, mask=S.draw(txt(2)) * .9); w = S.wear('SurfaceImperfections003', .3, 2, kind='opacity'); S.col *= (1 - .10 * smooth(-.5, 2, w))[..., None]
    y = np.zeros(S.w, f32) + .012
    for _ in range(26): c, l, b = R.uniform(0, .4964), R.exponential(.028), R.uniform(.002, .006); c = R.normal(.18, .06) if R.random() < .6 else c; y = np.maximum(y, .012 + l * np.exp(-((S.X[0] - c) / b) ** 4))
    d = y[None] - S.Y; m = smooth(-.0004, .0004, d); S.lay((.034, .115, .094), .22, mask=m); S.hgt += .0006 * smooth(0, .002, d) - .0002 * smooth(.002, .006, d); S.lay((.17, .085, .045), .9, mask=smooth(1.5, 2.1, S.n(.03, 6) + 1.4 * smooth(.158, .172, S.Y))); S.save('paint_tin', 86)


@job
def labels():
    """Printed matter for the props, uv boxes in props_art.LABEL."""
    S = Surf(1.0, 1.0, 1024, 62); k0 = S.ppm; S.lay((.66, .64, .58), .55)
    def rect(x, y, w, h, col, r=.5): m = ((S.X >= x) & (S.X < x + w) & (S.Y >= y) & (S.Y < y + h)).astype(f32); S.lay(col, r, mask=m)
    def text(items, col, r=.5): S.lay(col, r, mask=S.draw(lambda d, k: [d.text((x * k, y * k), t, font=font(int(z * k)), fill=255, anchor=a) for x, y, z, t, a in items]))
    fine = lambda x, y, w, n, seed, p=.0085: S.lay((.08, .08, .08), .5, mask=S.draw(lambda d, k: [d.line([(x * k, (y + i * p) * k), ((x + w * np.random.default_rng(seed * 50 + i).uniform(.6, 1)) * k, (y + i * p) * k)], fill=150, width=max(1, int(.0030 * k))) for i in range(n)]))
    rect(0, 0, .5, .5, (.62, .60, .54)); rect(0, 0, .5, .15, (.42, .055, .03)); rect(0, .15, .5, .012, (.05, .05, .05)); text([(.25, .075, .064, 'FLEXBED S1', 'mm')], (.75, .73, .68)); text([(.25, .205, .040, 'TILE ADHESIVE', 'mm'), (.25, .250, .024, 'polymer modified   grey   20 kg', 'mm')], (.06, .06, .06)); fine(.04, .30, .26, 18, 1); fine(.34, .30, .13, 18, 2)
    rect(.5, 0, .5, .5, (.70, .70, .66)); rect(.5, .06, .5, .17, (.022, .10, .27)); text([(.75, .125, .068, 'JOINT', 'mm'), (.75, .190, .048, 'COMPOUND', 'mm')], (.74, .74, .70)); text([(.75, .275, .030, 'READY MIXED  17 L', 'mm')], (.05, .06, .09)); fine(.54, .32, .42, 15, 3)
    rect(0, .5, .5, .25, (.33, .205, .115)); text([(.03, .555, .046, 'BOTTLE GREEN', 'lm'), (.03, .60, .0225, 'GLAZED WALL TILE  200 x 100 x 8', 'lm'), (.03, .632, .022, '50 pcs   1.0 m2   BATCH 0417', 'lm')], (.05, .045, .04)); S.lay((.05, .045, .04), .5, mask=S.draw(lambda d, k: [d.rectangle([(.33 + i * .0042) * k, .675 * k, (.33 + i * .0042 + (.0010 + .0018 * ((i * 7) % 3 / 2))) * k, .725 * k], fill=255) for i in range(32)]))
    rect(0, .75, .5, .25, (.68, .50, .05)); rect(0, .75, .5, .085, (.04, .04, .042)); text([(.25, .793, .055, 'WOOD SCREWS', 'mm')], (.72, .70, .62)); text([(.03, .885, .056, '5.0 x 50', 'lm'), (.03, .945, .030, 'yellow zinc   200 pcs   PZ2', 'lm')], (.04, .04, .042))
    rect(.5, .5, .5, .25, (.70, .69, .64)); text([(.75, .60, .085, 'BIG ROB', 'mm'), (.75, .685, .034, 'SCAFFOLDING', 'mm')], (.36, .05, .035))
    rect(.5, .75, .5, .125, (.66, .50, .05)); text([(.75, .812, .056, 'STRATUM 600', 'mm')], (.035, .036, .038))
    w = S.wear('SurfaceImperfections003', .25, 2, kind='opacity'); S.lay((.50, .47, .41), .9, mask=(.24 * smooth(-.2, 2, w)).clip(0, .6)); S.lay((.55, .52, .46), .9, mask=smooth(1.9, 2.4, S.n(.03, 7) + .5 * w) * .85); S.save('labels', 88)


@job
def details():
    """Tiling close-up detail, one metre or less per repeat. R: brightness ratio / 2, G and B: normal x and y."""
    def out(name, S, c, n, k=1.0, nk=1.0):
        L = lum(c); lo = ndi.gaussian_filter(L, S.w / 40, mode='wrap'); q = np.clip((L / (lo + 1e-4) - 1) * k + 1, 0, 2) * .5; a = np.stack([q, n[..., 0] * nk * .5 + .5, n[..., 1] * nk * .5 + .5], -1).clip(0, 1); Image.fromarray((a * 255 + .5).astype(np.uint8)).save(f'{OUT}/detail_{name}.webp', quality=90, method=5); print('detail', name, flush=True)
    def scrambled(a, seed):
        """The same grain with every landmark dissolved: a scan's spectrum under one set of random phases, so it also wraps."""
        f = np.exp(1j * np.angle(np.fft.fft2(np.random.default_rng(seed).standard_normal(a.shape[:2]))))[..., None]; m = a.mean((0, 1)); d = a - m; s = d.std((0, 1)); d = np.tanh(d / (2 * s)) * 2 * s
        w = np.hanning(1024)[:, None] * np.hanning(1024); F = np.fft.fft2(d * w[..., None], axes=(0, 1)); q = np.fft.ifft2(F * f, axes=(0, 1)).real; return (q / q.std((0, 1)) * s + m).astype(f32)
    R = np.random.default_rng(55); g = lambda q: (lambda a: a / a.std())(ndi.gaussian_filter(R.standard_normal((1024, 1024)).astype(f32), q, mode='wrap')); pile = g(1.5) - .75 * g(3.4) + .5 * g((1.2, 2.6)) * smooth(-.5, 1.2, g(60)); h = .45 * pile + .35 * g(9) * .5; pin = np.zeros_like(h)
    for x, y, q in zip(R.uniform(0, 1024, 260), R.uniform(0, 1024, 260), .5 + 1.3 * R.random(260) ** 4): e = 5; yy, xx = np.mgrid[int(y) - e:int(y) + e + 1, int(x) - e:int(x) + e + 1]; pin[yy % 1024, xx % 1024] = np.maximum(pin[yy % 1024, xx % 1024], smooth(q + .7, q - .3, np.hypot(xx - x, yy - y)))
    h = h - 1.6 * pin; n = -np.stack([np.roll(h, -1, 1) - np.roll(h, 1, 1), np.roll(h, 1, 0) - np.roll(h, -1, 0)], -1) * .055; out('plaster', Surf(1.0, 1.0, 1024, 50), np.repeat((1 + .012 * pile - .22 * pin)[..., None], 3, -1).astype(f32) * .5, n)
    for name, id, size, k, nk in (('concrete', 'scuffed_cement', 1.0, 1.3, .8), ('brick', 'granular_concrete', 1.0, 1.2, 1.0), ('paper', 'Paper001', .5, 1.2, .4)):
        S = Surf(1.0, 1.0, 1024, 50); a = scan(id, 'diff', 2048)[:1024, :1024]; n = scan(id, 'nor', 2048)[:1024, :1024, :2]
        if name == 'concrete':      # with pinholes left by air, and grains of pale sand worn flush
            q = scrambled(np.concatenate([a, n], -1), 51); a, n = q[..., :3].clip(.02), q[..., 3:] - q[..., 3:].mean((0, 1))
            R = np.random.default_rng(52); h = np.zeros((1024, 1024), f32)
            for x, y, rad in zip(R.uniform(0, 1024, 1500), R.uniform(0, 1024, 1500), .7 + 2.0 * R.random(1500) ** 5):
                e = int(rad * 2 + 3); yy, xx = np.mgrid[int(y) - e:int(y) + e + 1, int(x) - e:int(x) + e + 1]; h[yy % 1024, xx % 1024] = np.maximum(h[yy % 1024, xx % 1024], smooth(rad + .7, rad - .3, np.hypot(xx - x, yy - y)))
            sand = ndi.gaussian_filter(R.standard_normal((1024, 1024)).astype(f32), 1.1, mode='wrap'); sand = smooth(2.2, 3.2, sand / sand.std()); a = a * (1 - .5 * h + .22 * sand)[..., None]; n = n + np.stack([np.roll(h, -1, 1) - np.roll(h, 1, 1), np.roll(h, 1, 0) - np.roll(h, -1, 0)], -1) * .35
            out(name, S, a, n, k, nk); continue
        # crossfade the crop onto itself so it still wraps
        t = smooth(0, .12, np.minimum(np.arange(1024), 1023 - np.arange(1024)) / 1024).astype(f32); m = np.minimum.outer(t, t)
        ar, nr = np.roll(a, (512, 512), (0, 1)), np.roll(n, (512, 512), (0, 1)); out(name, S, mix(ar, a, m), mix(nr, n, m), k, nk)


if __name__ == '__main__':
    for n in sys.argv[1:] or JOBS: t = time.time(); JOBS[n](); print(f'{n} {time.time() - t:.0f} s, at most {resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1e6:.1f} GB', flush=True)
