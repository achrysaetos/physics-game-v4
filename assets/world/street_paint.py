"""Paints the surfaces of the street's buildings and ground into web/areas/street/tex. Run: street_paint.py [name ...]. Every set repeats without a seam.

What each set is laid over, and how large one repeat is, stands in street_looks.py. Dirt that belongs to a place (under a sill, along a kerb) is not
here: it comes as vertex colour, so each set is even over its whole area.
"""
import sys
from wraplib import *
from street_looks import BOARDS, SHEET

JOBS = {}
def job(f): JOBS[f.__name__] = f; return f
def per(ids, table): return np.asarray(table, f32)[ids]
def shade(S, m, k): S.col *= (1 - k * m)[..., None]


# --- brick ------------------------------------------------------------------------------------------------------------------------------

STOCK = (('yellow_brick', 2.0, 'mix', -.2, .86), ('yellow_bricks', .83, 'disp', -.5, .14))
RED = (('medieval_red_brick', 2.25, 'mix', -.2, .35), ('brick_4', 1.05, 'disp', -.5, .65))
DARK = (('red_brick_03', 1.05, 'disp', -.4, .8), ('brick_wall_001', 1.05, 'mix', -.3, .2))


def brickwork(S, sources, kind, seed, brick, lime, sat=1.0, con=1.0, vary=.16, soot=.5, recess=.0038, flush=.25, headers=None, blown=.02, grime=(.055, .049, .043), slack=(.0016, .0014, .25), relief=.004, level=.3):
    """A wall of cut-out bricks with our own mortar. Leaves what later layers need in the returned dict."""
    where = bond(S, kind); o = lay_bricks(S, sources, where, seed, slack=slack, relief=relief); R = np.random.default_rng(seed + 1); n = len(where); i, m = o['id'], o['mask']
    # arrises have lost their corners: the edge of every face is eaten back a little, some much more
    ed = np.minimum(per(i, [.1075 if k == 's' else .05125 for *_, k in where]) - np.abs(o['lx']), .0325 - np.abs(o['ly'])); m = m * smooth(-.0006, .0012, ed + .0013 * S.n(.018, 3, 1.4) - .0002 - .0030 * smooth(1.3, 2.3, S.n(.05, 4)))
    t = R.normal(0, vary, n).clip(-2 * vary, 2 * vary); warm = R.normal(0, .05, n); dark = R.random(n) ** 1.9
    if headers is not None: hd = np.array([k == 'h' for *_, k in where]); dark = np.where(hd & (R.random(n) < .85), R.uniform(.6, 1, n), dark * .5)
    c = tone(o['col'], (1, 1, 1), sat, con); ref = c[m > .5].mean(0); L = np.bincount(i.ravel(), (lum(c) * m).ravel(), n) / (np.bincount(i.ravel(), m.ravel(), n) + 1e-3); c = c / ref * np.asarray(brick, f32) * per(i, ((lum(ref) / (L + 1e-3)) ** level).clip(.5, 1.6))[..., None]; c = c * (1 + per(i, t))[..., None] * (1 + per(i, warm)[..., None] * np.array([1, 0, -1.3], f32))
    if headers is not None: c = mix(c, lum(c)[..., None] / lum(np.asarray(brick, f32)) * np.asarray(headers, f32), per(i, np.where(hd, dark, dark * .35)))
    g, gn, gr = S.hexed('white_plaster_02', .8, seed + 2); fine = S.n(.006, 5, .8, 3); old = S.n(.5, 6); lo = S.n(.09, 7, 1.6)
    # mortar: weathered back between the bricks, here and there still flush or smeared over the edges
    lvl = -recess * (1 + .35 * lo - .5 * smooth(.2, 1.4, old) * flush * 2) + .0004 * fine; full = smooth(1.0, 1.7, lo + .5 * old + flush); mc = tone(g, lime, .5, 1.5) * (1 + .07 * lo)[..., None]
    S.lay(mc * (1 + .05 * fine)[..., None], .94, gn * 1.4); S.hgt = lvl * 1.0
    face = .0002 + o['hgt'] + per(i, R.normal(0, .0007, n)); over = smooth(.0035, .0005, ed + .001 * fine) * full; a = m * (1 - over * .85); S.hgt = S.hgt * (1 - a) + face * a; S.lay(c, .74 + .22 * o['rgh'], o['nor'] * 1.1, mask=a)
    # a few blown faces, open and paler underneath
    b = per(i, R.random(n) < blown) * smooth(-.9, -.2, S.n(.06, 8) + 18 * (ed - .010)) * m; S.lay(c * np.array([1.35, 1.22, 1.1], f32) * (1 + .12 * fine)[..., None], .95, None, -.0045 + .0011 * S.n(.02, 9, 1.2), mask=b)
    # soot sits on the faces and in the pits, not evenly from brick to brick
    s = (soot * (.35 + 1.1 * per(i, dark)) * smooth(-1.6, 1.3, S.n(.045, 10, 1.3) + .8 * lo + .5 * fine) * (1 - .8 * b)).clip(0, .94) * m + (1 - m) * soot * .35 * smooth(-1, 1.5, lo); S.lay(np.asarray(grime, f32) * (1 + .15 * fine)[..., None], .9, mask=s)
    # and the dirt that washes down lodges under the arris of the brick above, and along every edge that stands proud
    under = np.exp(-((ed - .0002) / .0016) ** 2) * (.45 + .55 * smooth(.0, .004, -np.abs(o['ly'] + .034) + .004)) * smooth(-1.5, .6, S.n(.03, 11, 1.2) + .4 * lo); shade(S, under * (1 - over), .55)
    o.update(mask=m, ed=ed, R=R, where=where, fine=fine, lo=lo, soot=s, blown=b, hd=np.array([k == 'h' for *_, k in where])); return o


def mend(S, o, colour=(.30, .295, .28), share=1.35):
    """Joints gone over again in cement, in patches: harder edges, a different grey, a little proud."""
    z = smooth(share, share + .12, S.n(.75, 31, 2.4) + .25 * o['lo']); j = z * (1 - o['mask']) ; e = z * smooth(.004, .001, o['ed']) * smooth(-.6, .3, S.n(.03, 32, 1.2)); q = np.maximum(j, e * .8); S.lay(np.asarray(colour, f32) * (1 + .08 * o['fine'])[..., None], .9, None, .0026, mask=q); return q


def fixings(S, seed, n, holes=(.06, .055, .05), rust=(.17, .075, .032)):
    """What signs and pipes leave behind: plugged holes, a nail or two with a run of rust."""
    R = np.random.default_rng(seed); p = [(R.uniform(0, S.W), R.uniform(0, S.H), R.uniform(.003, .0048)) for _ in range(n)]; h = S.dots(p, .0005); S.hgt -= .004 * h; S.lay(holes, .95, mask=h); f = S.dots([(x, y, a * 2.6) for x, y, a in p[::2]], .002) * smooth(-.6, .5, S.n(.02, 41)); S.lay((.42, .40, .36), .92, mask=f * (1 - h) * .7)
    r = S.run(S.dots([(x, y, .0022) for x, y, _ in p[1::4]]), .07, seed); S.lay(rust, .9, mask=(r * .75).clip(0, .8))


@job
def s_stock():
    S = Wrap(4.05, 4.05, 2048 / 4.05, 101); o = brickwork(S, STOCK, 'flemish', 11, (.236, .166, .084), (.215, .188, .144), sat=.72, con=1.0, vary=.18, soot=.95, recess=.0034, flush=.45)
    mend(S, o, (.235, .222, .195), 1.5); fixings(S, 12, 26)
    # salts drawn out of the wall, thin and white, strongest at the edges of the bricks
    e = smooth(1.3, 2.4, S.n(.35, 13) + .4 * S.n(.04, 14, 1.2)) * (.35 + .65 * np.exp(-(o['ed'] / .006).clip(0) ** 2)); S.lay((.52, .50, .45), .95, mask=e * .30); S.level(.24, .8); S.save('s_stock', (78, 80, 70))


@job
def s_red():
    S = Wrap(3.15, 3.15, 1024 / 3.15, 102); o = brickwork(S, RED, 'english', 21, (.200, .074, .044), (.33, .30, .25), sat=.62, con=1.0, vary=.13, soot=.75, recess=.003, flush=.35, blown=.012); mend(S, o, share=1.7); fixings(S, 22, 12); S.save('s_red', (80, 82, 70))


@job
def s_dark():
    S = Wrap(3.0375, 3.0, 1024 / 3.0375, 103); o = brickwork(S, DARK, 'flemish', 31, (.112, .042, .030), (.115, .106, .095), sat=.7, con=1.0, vary=.13, soot=.45, level=.6, recess=.0026, flush=.6, headers=(.048, .044, .046), blown=.008); fixings(S, 32, 9); S.save('s_dark', (80, 82, 70))


# --- ground -----------------------------------------------------------------------------------------------------------------------------

def courses(S, py, lengths, share, seed, apart=.11):
    """Lengths of slabs in each course, drawn at random until every course is filled and no joint runs on into the next."""
    R = np.random.default_rng(seed); out = []; last = []; n = round(S.H / py)
    for j in range(n):
        while True:
            l = []
            while sum(l) < S.W - 1e-6: l.append(R.choice(lengths, p=share))
            if abs(sum(l) - S.W) > 1e-6: continue
            x0 = R.integers(0, 32) * .075; e = (x0 + np.cumsum(l)) % S.W; far = lambda a, b: min(abs((p - q + S.W / 2) % S.W - S.W / 2) for p in a for q in b)
            if last and far(e, last[-1]) < apart or j == n - 1 and far(e, last[0]) < apart: continue
            break
        out.append((x0, l)); last.append(e)
    return out


def split(S, ids, lx, ly, chosen, seed, reach=.16, wild=.030):
    """Cracks through chosen slabs. Returns the crack itself and which side of it each point lies on, so that the pieces can lie apart."""
    R = np.random.default_rng(seed); n = int(ids.max()) + 1; an = np.zeros(n, f32); c = np.full(n, 9, f32); an[chosen] = R.uniform(0, 2 * math.pi, len(chosen)); c[chosen] = R.uniform(-reach, reach, len(chosen))
    f = lx * np.cos(an)[ids] + ly * np.sin(an)[ids] - c[ids] + wild * S.n(.35, 51, 1.7) + .0012 * S.n(.012, 52, 1.0); on = c[ids] < 9; return np.where(on, np.exp(-(f / .0013) ** 2), 0).astype(f32), np.where(on, np.sign(f), 0).astype(f32), f


def stain(S, pts, size, seed, rag=.36):
    """Where liquid soaked in: round spots pulled into the shapes a rough surface gives them. size: about how large the spots are."""
    f = blur(S.draw(lambda q: [q.disc(*k) for k in pts]), size * .30 * S.ppm); z = rag * S.n(size * 1.5, seed, 1.4) + rag * .5 * S.n(size * .35, seed + 1, 1.2); return smooth(.28, .60, f + z * smooth(0, .3, f)) * (.62 + .38 * smooth(-1.2, .8, S.n(size * .8, seed + 2)))


def gum(S, n, seed, old=(.050, .048, .046), young=(.30, .275, .24)):
    """Chewing gum trodden flat: most of it black with age."""
    R = np.random.default_rng(seed)
    for i, (share, col, up) in enumerate(((.84, old, .0004), (.16, young, .0008))):
        p = [(x + R.normal(0, a * .5), y + R.normal(0, a * .5), a * R.uniform(.5, 1), a * R.uniform(.4, .9)) for x, y, a in zip(R.uniform(0, S.W, int(n * share)), R.uniform(0, S.H, int(n * share)), R.gamma(7, .0016, int(n * share)).clip(.005, .021)) for _ in range(2)]; m = stain(S, p, .013, seed + 5 * i, .22); S.lay(col, .62, None, up, mask=(m * 1.1).clip(0, .85))


def spots(S, n, big, seed, near=None):
    """Splashes with the drops that flew off them."""
    R = np.random.default_rng(seed); p = []
    for _ in range(n):
        x, y = near(R) if near else (R.uniform(0, S.W), R.uniform(0, S.H)); a = R.gamma(4, big / 4)
        for _ in range(3): p.append((x + R.normal(0, a * .5), y + R.normal(0, a * .5), a * R.uniform(.4, .9), a * R.uniform(.35, .9)))
    return p


@job
def s_flags():
    S = Wrap(4.8, 4.8, 2048 / 4.8, 111); ids, lx, ly, ed, size = rows(S, courses(S, .6, (.6, .9, .75, .45), (.62, .16, .12, .10), 5), .6, .008, 6, slack=.0014); n = len(size); R = np.random.default_rng(7)
    cracked = R.choice(n, 10, replace=False); new = R.choice(np.setdiff1d(np.arange(n), cracked), 5, replace=False); crack, side, _ = split(S, ids, lx, ly, cracked, 8); kind = R.random(n); kind[new] = 2
    # three ages of concrete: worn to the stone, still smooth, and slabs put down last year
    c1, n1, r1 = patch(S, ids, lx, ly, 'granular_concrete', 1.3, 1); c2, n2, r2 = patch(S, ids, lx, ly, 'concrete_floor_worn_001', 2.6, 2); c3, n3, r3 = patch(S, ids, lx, ly, 'dirty_concrete', 2.6, 3); w = S.wear('concrete_floor_02', 2.4, 4)
    a = smooth(.15, .55, per(ids, kind) + .22 * S.n(.4, 5)); S.lay(tone(c1, (.232, .218, .190), .35, 1.5), .9, n1 * 1.5); S.lay(tone(c2, (.242, .231, .208), .4, 1.3), .84, n2 * 1.1, mask=a * .75); S.lay(tone(c3, (.255, .242, .215), .5, 1.2), .86, n3, mask=smooth(.2, 1.2, w) * .45)
    old = per(ids, kind < 1.5); S.col *= (1 + per(ids, R.normal(0, .085, n)) + .05 * w + .05 * S.n(.25, 6))[..., None]; S.col *= 1 + per(ids, R.normal(0, .03, n))[..., None] * np.array([1, .1, -1], f32)
    S.lay(tone(c2, (.285, .262, .224), .3, .9), .8, n2 * .5, mask=per(ids, kind > 1.5) * .5)
    # sand grains of the worn face, pits where one has gone, a skin of black that rubbing feet leave only in the hollows
    g = S.n(.0055, 7, .4, 2); pit = smooth(1.7, 2.3, S.n(.008, 8, .7, 3)) * old; S.hgt += .00025 * g * (.4 + .6 * old) - .0007 * pit; shade(S, pit, .45); S.col *= (1 + .07 * g)[..., None]; shade(S, smooth(-.2, 1.6, S.n(.030, 9, 1.3) + .5 * w) * old, .20)
    tilt(S, ids, lx, ly, .007, 9, .0006); lean = R.normal(0, .012, (n, 2)).astype(f32); S.nor[..., 0] += side * lean[ids, 0]; S.nor[..., 1] += side * lean[ids, 1]; S.hgt += .0007 * side * per(ids, R.uniform(.3, 1, n))
    # arrises: rounded, some spalled right off
    chip = smooth(.0, .004, .0025 + .010 * smooth(1.0, 2.4, S.n(.09, 10, 1.5)) + .0022 * S.n(.02, 11, 1.1) - ed) * smooth(-.004, .0, ed); S.hgt -= .0045 * smooth(.0045, .0, ed) ** 2 + .0035 * chip * old; S.lay(tone(c1, (.30, .275, .235), .4, 1.8), .95, n1 * 1.6, mask=chip * old * .55)
    S.hgt -= .0022 * crack; shade(S, crack, .72); shade(S, blur(crack, .006 * S.ppm).clip(0, .4), .5)
    # joints: sand and cement gone to dirt, moss where nobody treads
    j = smooth(.0012, -.0008, ed + .0007 * S.n(.01, 12, 1.2)); dirt = tone(S.hexed('granular_concrete', .7, 13, kinds=('diff',))[0], (.085, .076, .062), .5, 1.6); S.hgt = S.hgt * (1 - j) - .0052 * j * (1 + .35 * S.n(.05, 13)); S.lay(dirt, .97, mask=j)
    mc = S.hexed('Moss001', .45, 14, kinds=('diff',))[0]; ms = smooth(.95, 1.5, S.n(.32, 15, 1.6) + .35 * S.n(.03, 16, 1.0)) * smooth(.0045, -.001, ed + .003 * S.n(.012, 17, 1.0)); S.lay(tone(mc, (.050, .066, .022), .8, 1.3), .98, None, .004, mask=ms * .9)
    S.lay((.095, .083, .068), .82, mask=stain(S, spots(S, 22, .055, 20), .055, 20) * .34); S.lay((.42, .40, .36), .9, mask=stain(S, spots(S, 12, .016, 23), .016, 23) * .35); gum(S, 210, 26); S.save('s_flags', (78, 78, 68))


ROAD_X = 3.85       # where the far kerb falls in the picture, since x = -15.65 is so many whole repeats and this much from the shop


def stones(S, a, dens, seed, r=(.0045, .0085), bend=.0022):
    """Chippings rolled into a surface: where each lies, which it is, and how far in from its edge a point is."""
    R = np.random.default_rng(seed); n = int(S.W * S.H * dens); p = R.random((n, 2)) * (S.W, S.H); rad = R.uniform(*r, n).astype(f32); an = R.uniform(0, math.pi, n).astype(f32); d, i = S.nearest(p, 1, np.stack([S.n(.012, a, 1.0, 3), S.n(.012, a + 1, 1.0, 3)], -1) * bend); dx, dy = S.near(p[i, 0].astype(f32), p[i, 1].astype(f32)); c, s = np.cos(an)[i], np.sin(an)[i]
    k = 1 + .45 * R.random(n).astype(f32)[i]; q = np.hypot((dx * c + dy * s) / k, (-dx * s + dy * c) * k ** .5); return i, rad[i] - q, R, n


PALE = ((.33, .31, .275), (.27, .262, .25), (.40, .375, .33), (.245, .20, .165), (.30, .235, .19), (.19, .188, .185))


@job
def s_asphalt():
    S = Wrap(6.5, 6.5, 2048 / 6.5, 112); r = (S.X - ROAD_X) % S.W; c, n, ro = S.hexed('tarred_gravel', 2.2, 1); w = S.wear('concrete_floor_02', 3.4, 2); g = S.n(.007, 3, .4, 2)
    S.lay(tone(c, (.082, .079, .074), .45, .9), .93, n * 1.2); S.col *= (1 + .10 * g + .07 * w + .05 * S.n(.6, 4))[..., None]; S.hgt += .0004 * g
    # tyres run in two pairs of tracks, polish the chippings out of the tar and close it up; between them oil has dripped
    track = sum(np.exp(-((r - t) / .30) ** 2) for t in (.95, 2.55, 3.95, 5.55)); lane = sum(np.exp(-((r - t) / .32) ** 2) for t in (1.75, 4.75)); track = (track * (1 + .25 * S.n((2.2, .3), 5))).clip(0, 1.2)
    for seed, dens, rad, col in ((10, 1500, (.0042, .0078), .86), (30, 2600, (.0018, .0038), .75)):
        i, q, R, k = stones(S, seed, dens, seed, rad); pal = np.array(PALE, f32)[R.integers(0, 6, k)] * R.uniform(.55, 1.1, (k, 1)); bare = R.random(k)[i] < .30 + .30 * track + .10 * S.n(.35, seed + 3); m = smooth(-.0005, .0009, q) * bare; tarred = smooth(-.0005, .0009, q) * ~bare
        S.lay(pal[i] * (1 + .10 * g)[..., None], .74 - .12 * track, None, .0007, mask=m * col); S.hgt += .0005 * tarred; S.lay((.058, .056, .053), .82, mask=tarred * .5); ln = R.normal(0, .10, (k, 2)).astype(f32); S.nor += np.stack([ln[i, 0], ln[i, 1]], -1) * (m + tarred)[..., None]
    shade(S, lane * smooth(-.5, 1.6, S.n((.5, .12), 6) + .5 * w), .22); S.col *= (1 + .10 * track)[..., None]
    lanes = lambda R: (ROAD_X + (1.75, 4.75)[R.integers(2)] + R.normal(0, .22), R.uniform(0, S.H))
    for seed, n_, big in ((40, 60, .034), (43, 240, .011)): S.lay((.030, .029, .028), .6, mask=stain(S, spots(S, n_, big, seed, lanes), big, seed) * .5)
    # a trench dug for a main and put back: finer, blacker, sunk a little, its cut edges run with hot tar
    x = r - 5.02; half = .32; c2, n2, r2 = S.hexed('clean_asphalt', 2.1, 7); e = half - np.abs(x + .007 * S.n((1.6, 9), 8, 2.6, 4)); t = smooth(-.002, .004, e); S.lay(tone(c2, (.056, .055, .054), .4, 2.4) * (1 + .12 * g + .07 * S.n(.3, 9))[..., None], .88, n2 * 1.6, mask=t * .94); S.hgt = S.hgt * (1 - .5 * t) - .0035 * t * (1 - .6 * np.exp(-((e - .05) / .05) ** 2)); S.nor[..., 0] -= .018 * np.sign(x) * np.exp(-((e - .03) / .04) ** 2)
    i, q, R, k = stones(S, 50, 900, 50, (.0025, .0055)); S.lay(np.array(PALE, f32)[R.integers(0, 6, k)][i] * .8, .8, None, .0003, mask=smooth(-.0005, .0009, q) * t * (R.random(k)[i] < .35))
    def tar(at, wide, seed, gap=0.0):
        """A band of tar poured over a joint: smooth, black, standing up, wearing off."""
        d = np.abs(at + .009 * S.n((.8, 9), seed, 2.6, 4)); b = smooth(wide, wide - .005, d + .0045 * S.n(.16, seed + 1, 2.2, 4)); b = b * smooth(-1.9 + gap, -1.2 + gap, S.n(.12, seed + 2, 1.4) + .4 * w); S.lay((.022, .0215, .021), .50 + .10 * S.n(.05, seed + 3), S.nor * .3, .0012, mask=b * .95)
    tar(np.where(np.abs(e) < .2, e, 9), .024, 60); d = r - 3.25; tar(d, .019, 64, .5); cr = np.exp(-((d + .009 * S.n((.8, 9), 64, 2.6, 4)) / .0022) ** 2); shade(S, cr, .6); S.hgt -= .002 * cr
    # hair cracks along the tracks, and three that were sealed
    R = np.random.default_rng(70); hair = S.draw(lambda p: [p.line(wander((x0, y0), (x0 + R.normal(0, .16), y0 + l), .05, 65, R), .0022, R.uniform(120, 255)) for x0, y0, l in ((ROAD_X + R.choice((.95, 2.55, 3.95, 5.55)) + R.normal(0, .25), R.uniform(0, 6.5), R.uniform(.4, 1.5)) for _ in range(15))]); S.hgt -= .0025 * hair; shade(S, hair, .65)
    S.lay((.17, .158, .138), .95, mask=(smooth(.6, 2.2, S.n(.9, 11) + .7 * w) * .16)); S.nor *= .72; S.hgt *= .72; S.save('s_asphalt', (78, 78, 64))


@job
def s_patch():
    S = Wrap(2.4, 2.4, 1024 / 2.4, 113); c, n, r = S.hexed('clean_asphalt', 2.1, 1); g = S.n(.006, 2, .4, 2); S.lay(tone(c, (.052, .0505, .049), .4, 2.6) * (1 + .13 * g + .06 * S.n(.3, 3))[..., None], .87, n * 1.8); S.hgt += .0006 * g
    i, q, R, k = stones(S, 10, 5200, 10, (.0022, .0050)); m = smooth(-.0006, .0010, q); S.hgt += .0009 * m * R.random(k).astype(f32)[i]; S.col *= (1 + m * per(i, R.normal(.05, .22, k)))[..., None]; S.lay(np.array(PALE, f32)[R.integers(0, 6, k)][i] * .75, .78, mask=m * (R.random(k)[i] < .10)); ln = R.normal(0, .12, (k, 2)).astype(f32); S.nor += np.stack([ln[i, 0], ln[i, 1]], -1) * m[..., None]
    shade(S, smooth(.5, 2, S.n(.16, 5)), .15); S.nor *= .75; S.hgt *= .75; S.save('s_patch', (76, 76, 64))


@job
def s_kerb():
    """Granite, u along the kerb: v from 0 to .15 m is its top from the back to the arris, from there to .45 its face going down."""
    S = Wrap(3.66, .45, 2048 / 3.66, 114); ids, lx, ly, ed, size = rows(S, [(0.0, [.915] * 4)], .45, .007, 3, slack=.0012); q = np.minimum(np.abs(np.abs(lx) - .4575), 9); R = np.random.default_rng(4); ex = .4575 - np.abs(lx) - .0035 - per(ids, R.uniform(0, .0015, 4)); top = smooth(.153, .147, S.Y); ar = np.exp(-((S.Y - .150) / .010) ** 2)
    c, n, r = patch(S, ids, lx, ly, 'Granite002B', .55, 5); c2, n2, r2 = patch(S, ids, lx, ly, 'granular_concrete', .9, 6); g = tone(c, (.285, .272, .250), .4, 1.05) * (1 + per(ids, R.normal(0, .06, 4)))[..., None]; g *= 1 + per(ids, R.normal(0, .025, 4))[..., None] * np.array([1, 0, -1], f32)
    S.lay(g, .62, n * .5); S.lay(tone(c2, (.27, .255, .228), .4, 1.4), .85, n2 * 1.2, mask=.35 + .15 * S.n(.05, 7).clip(-1, 1)); peck = S.n(.010, 8, .8, 3); S.hgt += .0006 * peck * (1 - .6 * top) + .0009 * S.n(.06, 9, 1.5) * (1 - .5 * top); shade(S, smooth(.4, 2, -peck) * (1 - .4 * top), .30)
    # the arris is knocked about and rubbed pale, the face has been met by a good many tyres
    chip = smooth(.5, 1.0, ar * 1.2 + .45 * S.n(.05, 10, 1.3) - .15); S.hgt -= .004 * chip * ar; S.lay(g * 1.35, .8, None, mask=chip * .5); S.rgh -= .10 * top * smooth(-1, 1, S.n(.2, 11)); S.nor[..., 1] += .10 * ar * np.sign(.150 - S.Y) * 0
    def tyres(p):
        for _ in range(46): x, y, l = R.uniform(0, 3.66), R.uniform(.165, .30), R.uniform(.08, .7); p.line([(x, y), (x + l / 2, y + R.normal(0, .004)), (x + l, y + R.normal(0, .010))], R.uniform(.002, .012), R.uniform(60, 220))
    k = S.draw(tyres, soft=.001) * smooth(-.9, .6, S.n((.006, .05), 12, .8, 3)); S.lay((.045, .044, .043), .7, mask=k * .5)
    S.lay((.16, .148, .128), .92, mask=smooth(-.6, 1.6, S.n(.10, 13) + .5 * S.n(.02, 14, 1.0)) * .35); j = smooth(.0012, -.0004, ex + .0012 * S.n(.02, 15, 1.2)); S.hgt -= .004 * np.exp(-(ex.clip(0) / .003) ** 2); S.hgt = S.hgt * (1 - j) - .006 * j; S.lay((.135, .125, .108), .95, mask=j * .95); shade(S, np.exp(-(ex.clip(0) / .012)) * smooth(-1, 1, S.n(.04, 16)), .3)
    gum(S, 7, 17); S.save('s_kerb', (80, 80, 72))


@job
def s_setts():
    """Dark clay paviors, 215 x 102.5, their long side along v, so across a passage that runs along u."""
    S = Wrap(2.7, 2.7, 1024 / 2.7, 115); T_ = Wrap(2.7, 2.7, 1024 / 2.7, 115); ids, lx, ly, ed, size = rows(T_, even(T_, .225, .1125), .1125, .009, 3, slack=.0016, r=.009); ids, lx, ly, ed = ids.T, ly.T, lx.T, ed.T; n = len(size); R = np.random.default_rng(4)
    c, nr, r = patch(S, ids, lx, ly, 'concrete_floor_worn_001', 1.6, 5); c2, n2, r2 = patch(S, ids, lx, ly, 'granular_concrete', .8, 6); t = R.random(n); pal = np.array([(.070, .066, .070), (.092, .075, .068), (.055, .055, .062), (.115, .078, .062), (.080, .080, .084)], f32)[R.choice(5, n, p=[.3, .25, .2, .1, .15])] * R.uniform(.8, 1.2, (n, 1)).astype(f32)
    S.lay(tone(c, (1, 1, 1), .4, 1.1) * pal[ids], .66, nr * .9); S.lay(tone(c2, (1, 1, 1), .3, 1.6) * pal[ids] * 1.25, .8, n2 * 1.3, mask=smooth(-.2, 1.2, S.n(.05, 7, 1.3) + per(ids, R.normal(0, .8, n))) * .7)
    # trodden round at the edges, polished in the middle, corners gone to the red body
    edge = smooth(.012, .0, ed); S.hgt -= .0042 * edge ** 2; S.hgt += .0006 * S.n(.05, 8, 1.6); S.rgh -= .14 * smooth(.010, .03, ed) * smooth(-1, 1, S.n(.12, 9)); chip = smooth(.0, .003, .0095 * smooth(1.1, 2.3, S.n(.05, 10, 1.4)) + .0016 * S.n(.012, 11, 1.0) - ed) * (ed > -.002); S.hgt -= .003 * chip; S.lay((.150, .078, .052), .93, mask=chip * .55)
    tilt(S, ids, lx, ly, .016, 12, .0011); S.lay((.19, .175, .15), .93, mask=smooth(-.2, 2.2, S.n(.2, 13) + .6 * S.n(.02, 14, 1.0)) * .22)
    j = smooth(.0012, -.0012, ed + .0010 * S.n(.012, 15, 1.1)); S.hgt = S.hgt * (1 - j) - .0062 * j * (1 + .3 * S.n(.05, 16)); S.lay((.075, .067, .054), .97, mask=j); mc, mn = S.hexed('Moss001', .45, 17, kinds=('diff', 'nor')); z = S.n(.40, 18, 1.8) + .5 * S.n(.04, 19, 1.1)
    m = smooth(-.5, .4, z) * smooth(.0035, -.001, ed + .0035 * S.n(.012, 20, 1.0) - .006 * smooth(.6, 2.2, z)); S.lay(tone(mc, (.045, .062, .018), .9, 1.4), .98, mn, .0042, mask=m * .95); gum(S, 16, 21); S.save('s_setts', (80, 82, 70))


@job
def s_yard():
    """A bay of concrete four metres square, struck off with a tamping beam, with a tarred joint along one side and one end."""
    S = Wrap(4.0, 4.0, 1024 / 4, 116); c1, n1, r1 = S.hexed('dirty_concrete', 2.8, 1); c2, n2, r2 = S.hexed('concrete_floor_worn_001', 2.6, 2); c3, n3, r3 = S.hexed('granular_concrete', 1.4, 3); w, w2 = S.wear('concrete_floor_02', 3.0, 4), S.wear('garage_floor', 2.4, 5)
    S.lay(tone(c1, (.225, .213, .190), .5, 1.2), .88, n1); S.lay(tone(c2, (.250, .238, .212), .5, .9), .82, n2, mask=smooth(-.3, .9, w) * .7); S.lay(tone(c3, (.208, .194, .170), .5, 1.4), .94, n3 * 1.6, mask=smooth(.2, 1.1, w2 + .5 * S.n(.3, 6)) * .6)
    # the beam was lifted and dropped every few centimetres, never quite straight, and the ridges have worn down where wheels went
    ph = S.Y / S.H * 74 + .55 * S.n((1.2, 6), 7, 1.5) + .16 * S.n(.4, 8); a = (.5 + .5 * np.cos(2 * math.pi * ph)) ** 2; keep = smooth(-1.1, .6, S.n(.8, 9) + .5 * w); S.hgt += .0017 * a * keep + .0003 * S.n(.008, 10, .7, 3); S.col *= (1 + (.09 * a - .05) * keep)[..., None]
    dx, dy = S.near(0.0, 0.0); d = np.minimum(np.abs(dx + .003 * S.n((.8, 9), 11)), np.abs(dy + .003 * S.n((9, .8), 12))); j = smooth(.0075, .0050, d); S.hgt -= .006 * smooth(.016, .006, d); S.hgt = S.hgt * (1 - j) - .007 * j; S.lay((.034, .033, .031), .7, mask=j); shade(S, np.exp(-d / .035), .25); sm = smooth(.022, .014, d + .012 * S.n(.10, 13, 1.3)) * smooth(-.2, .5, S.n(.3, 14)); S.lay((.032, .031, .030), .6, None, .0006, mask=sm * .85)
    R = np.random.default_rng(15); cr = S.draw(lambda p: [p.line(wander(a, b, .16, 129, R), .0035) for a, b in (((0, 1.35), (1.55, 1.75)), ((1.55, 1.75), (4.0, 1.2)), ((2.5, 1.52), (2.9, 4.0)), ((.9, 4.0), (1.3, 2.9)))]); S.hgt -= .003 * cr; shade(S, cr, .6); shade(S, blur(cr, 5).clip(0, .3), .5)
    # oil, old and new
    for seed, n_, big, k, rg in ((16, 9, .11, .36, .72), (20, 90, .018, .5, .6), (24, 6, .26, .20, .85), (28, 30, .045, .38, .7)): S.lay((.045, .041, .036), rg, mask=stain(S, spots(S, n_, big, seed), big, seed, .5) * k)
    S.lay((.21, .105, .05), .92, mask=smooth(1.6, 2.6, S.n(.22, 19) + .5 * w2) * .30); S.lay((.045, .058, .022), .97, None, .002, mask=smooth(.7, 1.3, S.n(.4, 20) + .5 * S.n(.05, 21, 1.1)) * smooth(.05, .0, d + .02 * S.n(.05, 22)) * .8); S.level(.16, .8); S.save('s_yard', (80, 82, 70))


# --- fronts -----------------------------------------------------------------------------------------------------------------------------

def upright(S):
    """Turns a finished picture a quarter round, for what was painted along u and stands along v."""
    S.col, S.rgh, S.hgt, S.met = np.swapaxes(S.col, 0, 1), S.rgh.T, S.hgt.T, S.met.T; S.nor = -np.swapaxes(S.nor, 0, 1)[..., ::-1]; S.W, S.H, S.w, S.h, S.X, S.Y = S.H, S.W, S.h, S.w, S.Y.T, S.X.T; return S


def keep(S): return S.col.copy(), S.rgh.copy(), S.hgt.copy(), S.nor.copy()
def show(S, k, m, depth=0.0):
    """Lets an earlier state of the surface show through where a later coat has gone."""
    c, r, h, n = k; m3 = m[..., None]; S.col = S.col * (1 - m3) + c * m3; S.rgh = S.rgh * (1 - m) + r * m; S.hgt = S.hgt * (1 - m) + (h - depth) * m; S.nor = S.nor * (1 - m3) + n * m3


@job
def s_white():
    """Brick under many coats of white masonry paint: thick enough to fill the pointing, letting go here and there."""
    S = Wrap(3.0375, 3.0, 1024 / 3.0375, 121); o = brickwork(S, RED, 'flemish', 41, (.205, .080, .048), (.30, .275, .23), sat=.7, vary=.12, soot=.35, recess=.0030, flush=.4, blown=0); raw = keep(S)
    c, n, r = S.hexed('painted_plaster_wall', 1.6, 1); w = S.wear('concrete_wall_007', 1.8, 2); st = S.n(.007, 3, .6, 3); t = np.array([k for k in np.random.default_rng(5).normal(0, .022, len(o['where']))], f32)
    S.hgt = blur(raw[2], .0021 * S.ppm) * .8 + .00022 * st; S.nor = n * .5 + blur(raw[3], 1.5) * .45; S.col = tone(c, (.585, .565, .505), .4, 1.2) * (1 + per(o['id'], t) + .035 * w)[..., None]; S.rgh = np.clip(.72 + .1 * r + .02 * st, 0, 1)
    # dirt keeps to the joints and to what lies under each course, and runs a little below it
    rec = smooth(.0003, -.0022, S.hgt - blur(S.hgt, .012 * S.ppm)); under = np.exp(-((o['ed'] - .001) / .0028) ** 2) * smooth(.000, .02, o['ly']); d = (rec * .55 + under * .35) * smooth(-1.4, .9, S.n(.12, 6) + .5 * w); S.lay((.20, .185, .155), .9, mask=(d * .62).clip(0, .7)); S.lay((.33, .31, .265), .85, mask=smooth(.2, 2.2, S.n((.5, .10), 7, 1.4) + .6 * w) * .30)
    # an older cream coat, then brick, where it has lifted: from the edges of the bricks inwards
    q = .34 * S.n(.26, 8, 1.4) + S.n(.085, 9, 1.35) + .55 * np.exp(-(o['ed'].clip(0) / .006)) + .12 * w; coat, bare = rarest(q, .034, .10), rarest(q, .014, .08); lip = (blur(coat, 1.6) - coat).clip(0, 1); shade(S, lip, .55); S.lay((.50, .44, .32), .85, None, -.0004, mask=coat); show(S, raw, bare, .0002); S.lay((.45, .43, .38), .95, mask=bare * smooth(-.9, 1.2, S.n(.02, 10, 1.0)) * .6)
    fixings(S, 42, 12); S.save('s_white', (80, 82, 70))


def rarest(q, share, soft):
    """The highest `share` of a picture, with a soft edge: as much is worn away wherever the seed falls."""
    t = np.percentile(q, 100 * (1 - share)); return smooth(t - soft / 2, t + soft / 2, q)


def crackle(S, cell, seed, bend=.35, wide=.0012):
    """The net of fine cracks a skin gets as it shrinks: lines where two of a scatter of points are equally near."""
    R = np.random.default_rng(seed); p = R.random((max(8, int(S.W * S.H / cell ** 2)), 2)) * (S.W, S.H); d, i = S.nearest(p, 2, np.stack([S.n(cell * .8, seed, 1.5), S.n(cell * .8, seed + 1, 1.5)], -1) * cell * bend * .5); return np.exp(-((d[..., 1] - d[..., 0]) / wide) ** 2), i[..., 0]


@job
def s_stucco():
    S = Wrap(3.6, 3.6, 1024 / 3.6, 122); c, n, r = S.hexed('white_stucco', 2.0, 1); c2, n2, r2 = S.hexed('painted_plaster_wall', 2.0, 2); w, w2 = S.wear('concrete_wall_007', 2.2, 3), S.wear('plaster_grey_04', 2.4, 4)
    S.lay(tone(c, (.600, .565, .475), .4, 1.6), .74, n * 1.2); S.lay(tone(c2, (.615, .582, .495), .4, 1.5), .68, n2, mask=smooth(-.3, .7, w2) * .7); S.col *= (1 + .035 * w + .02 * S.n(.4, 5))[..., None]; S.hgt += .0009 * S.n(.35, 6, 2.6) + .00020 * S.n(.007, 7, .6, 3)
    br = S.n((.10, .012), 8, .8, 4); S.hgt += .00010 * br; S.col *= (1 + .012 * br)[..., None]
    # filled and painted over: smoother, a shade off, with a trowelled edge
    R = np.random.default_rng(9); p = [(R.uniform(0, 3.6), R.uniform(0, 3.6), a, a * R.uniform(.4, 1.3)) for a in R.gamma(3, .055, 9)]; f = smooth(.30, .56, blur(S.draw(lambda q: [q.disc(*k) for k in p]), .03 * S.ppm) + .30 * S.n(.18, 10, 1.6)); S.hgt = S.hgt * (1 - .7 * f) + .0007 * f; S.nor *= (1 - .7 * f)[..., None]; S.lay((.625, .598, .52), .64, mask=f * .6)
    # hair cracks: long ones that wander and fork, a fine net in places, dirt washed into them and a little below
    def split(q):
        for _ in range(15):
            a = np.array([R.uniform(0, 3.6), R.uniform(0, 3.6)]); t = R.choice([1.57, .75, 2.4]) + R.normal(0, .25); l = R.gamma(4, .24); b = a + l * np.array([math.cos(t), math.sin(t)]); way = wander(a, b, l * .06, 65, R); q.line(way, .0032, 255)
            for f in R.uniform(.2, .9, R.integers(0, 4)): c_ = np.array(way[int(f * 64)]); u = t + R.choice([-1, 1]) * R.uniform(.5, 1.2); e = R.gamma(3, .09); q.line(wander(c_, c_ + e * np.array([math.cos(u), math.sin(u)]), e * .08, 17, R), .0022, 230)
    k1 = S.draw(split); k2, _ = crackle(S, .10, 13, .45, .0030); k = np.maximum(k1 * smooth(-1.6, -.4, S.n(.12, 15)), k2 * smooth(.6, 1.6, S.n(.45, 16) + .3 * w) * .32); S.hgt -= .0012 * k; shade(S, k, .55); S.lay((.34, .315, .265), .85, mask=(S.run(k * .5, .030, 17, .008) * .5 * smooth(-.4, 1, S.n(.3, 18))).clip(0, .5))
    # beside the cracks the skin lifts and comes away, first to the coat below, in a few places to the render
    q = S.n(.075, 19, 1.5) + .22 * S.n(.4, 23) + 1.1 * blur(k1, 3) + .10 * S.n(.008, 24, 1.0); a, b = rarest(q, .009, .07), rarest(q, .0016, .06); lip = (blur(a, 1.5) - a).clip(0, 1); shade(S, lip, .45); S.lay((.52, .475, .385), .85, None, -.0005, mask=a); g, gn, _ = S.hexed('granular_concrete', 1.0, 21); S.lay(tone(g, (.37, .345, .295), .4, 1.5), .95, gn * 1.4, -.0012, mask=b)
    S.lay((.40, .375, .315), .88, mask=smooth(.1, 2.2, S.n((.9, .10), 22, 1.5) + .7 * w) * .28); S.save('s_stucco', (84, 90, 76))


@job
def s_trim():
    """Painted mouldings, sills and bands, the brush drawn along u."""
    S = Wrap(2.4, 1.2, 1024 / 2.4, 123); c, n, r = S.hexed('white_stucco', 1.2, 1); w = S.wear('plaster_grey_04', 1.4, 2); br = S.n((.0032, .22), 3, .9, 3) + .5 * S.n((.02, .5), 4, 1.2)
    S.lay(tone(c, (.655, .632, .562), .3, 1.3), .52, n * .35); S.col *= (1 + .014 * br + .03 * w)[..., None]; S.hgt += .00018 * br + .0006 * S.n(.12, 5, 2.2); S.rgh += .06 * np.tanh(w) + .02 * br
    k, _ = crackle(S, .16, 6, .45, .0016); k *= smooth(.1, .7, S.n(.35, 8)); S.hgt -= .0006 * k; shade(S, k, .45)
    q = S.n((.10, .16), 9, 1.5) + .6 * S.n((.012, .022), 10, 1.0) + .5 * k; a, b = smooth(2.45, 2.54, q), smooth(2.8, 2.9, q); shade(S, (blur(a, 1.4) - a).clip(0, 1), .5); S.lay((.50, .435, .31), .8, None, -.0004, mask=a); g, gn, _ = S.hexed('granular_concrete', .7, 11); S.lay(tone(g, (.36, .335, .285), .5, 1.6), .95, gn, -.0005, mask=b)
    S.lay((.27, .25, .21), .85, mask=(smooth(.1, 2.0, S.n(.16, 12, 1.4) + .5 * w - .25 * br) * .22)); S.lay((.17, .16, .14), .9, mask=smooth(1.5, 2.6, S.n(.035, 13, 1.2) + .5 * w) * .4); S.save('s_trim', (84, 92, 78))


@job
def s_stone():
    S = Wrap(2.0, 2.0, 512, 124); c, n, r = S.hexed('concrete_wall_008', 1.8, 1); c2, n2, r2 = S.hexed('granular_concrete', .9, 2); w = S.wear('concrete_floor_02', 1.5, 3); g = S.n(.005, 4, .5, 2)
    S.lay(tone(c, (.40, .362, .292), .5, 1.4), .86, n); S.lay(tone(c2, (.365, .328, .262), .5, 1.7), .93, n2 * 1.4, mask=smooth(-.3, .8, w) * .75); S.col *= (1 + .05 * S.n(.4, 5) + .04 * g)[..., None]; pit = smooth(1.5, 2.2, S.n(.007, 6, .7, 3) + .35 * S.n(.12, 7)); S.hgt += .0002 * g + .0010 * S.n(.05, 8, 1.6) - .0016 * pit; shade(S, pit, .4)
    # rain washes it pale in streaks, leaves a black crust between them, and grey and orange lichen settles
    z = S.n((.28, .09), 9, 1.1) + .4 * w; crust = smooth(.3, 1.9, z + .35 * S.n(.02, 10, 1.1)); S.lay((.085, .080, .072), .92, None, .0004, mask=crust * .40); S.lay((.50, .465, .39), .84, mask=smooth(.5, 1.8, -z) * .40)
    for i, (col, dens) in enumerate((((.40, .41, .36), 26), ((.42, .27, .07), 9))):
        R = np.random.default_rng(11 + i); p = [(R.uniform(0, 2), R.uniform(0, 2), a, a * R.uniform(.7, 1.2)) for a in R.gamma(2.2, .0065, int(dens * 4))]; m = stain(S, p, .014, 20 + 5 * i, .5); S.lay(np.array(col, f32) * (1 + .12 * g)[..., None], .96, None, .0003, mask=m * .62)
    S.level(.25, .6); S.save('s_stone', (80, 82, 70))


@job
def s_slates():
    """Welsh slate, 500 x 250 mm, 200 mm showing. v runs down the roof."""
    S = Wrap(4.0, 4.0, 1024 / 4, 125); ids, lx, ly, ed, size = rows(S, even(S, .25, .20), .20, .004, 1, slack=.0014, r=.001); n = len(size); R = np.random.default_rng(2); c, nr, r = patch(S, ids, lx, ly, 'concrete_wall_007', 1.6, 3); pal = np.array([(.092, .097, .112), (.105, .108, .118), (.098, .090, .104), (.082, .092, .098), (.125, .122, .125)], f32)[R.integers(0, 5, n)] * R.uniform(.82, 1.18, (n, 1)).astype(f32)
    S.lay(tone(c, (1, 1, 1), .25, 1.3) * pal[ids], .62, nr * .8); cl = S.n((.05, .16), 4, 1.3); S.hgt += .0007 * cl; S.nor[..., 1] -= .02; tilt(S, ids, lx, ly, .012, 5, .0010); S.hgt += .0050 * smooth(-.10, .097, ly); foot = np.exp(-((ed - .0) / .005)) * (ly > .06); shade(S, np.exp(-((ly + .1) / .012) ** 2), .45); shade(S, smooth(.0012, -.0008, ed), .7); S.hgt -= .004 * smooth(.001, -.001, ed)
    S.lay((.30, .30, .26), .95, mask=stain(S, spots(S, 90, .018, 6), .018, 6, .5) * .55); S.lay((.34, .22, .05), .95, mask=stain(S, spots(S, 26, .012, 9), .012, 9, .5) * .6); m = smooth(1.0, 1.6, S.n(.5, 12) + .4 * S.n(.03, 13, 1.0)) * smooth(.012, .0, ed + .006 * S.n(.015, 14, 1.0)); S.lay((.055, .062, .024), .98, None, .003, mask=m * .9); S.lay((.17, .165, .15), .9, mask=smooth(.2, 2, S.n((.8, .15), 15)) * .25); S.level(.40, .7); S.save('s_slates', (80, 82, 70))


def gloss(S, seed, paint, under, wood, chips, dirt=(.10, .092, .078), drag=1.0, rough=.30, film=.26):
    """Old oil paint, coat on coat, the brush drawn along u. Where it has broken away the coat below shows, and within that the wood, grey with weather."""
    br = S.n((.0022, .16), seed + 1, .7, 3); lap = S.n((.05, .7), seed + 2, 1.6); w = S.wear('SurfaceImperfections003', .8, seed + 3, kind='opacity'); w2 = S.wear('concrete_floor_02', 1.3, seed + 4); peel = S.n(.018, seed + 5, 1.3, 4)
    S.lay(np.array(paint, f32) * (1 + .030 * drag * br + .035 * lap + .04 * w2)[..., None], rough + .05 * np.tanh(w) + .018 * drag * br); S.hgt += .00011 * drag * br + .00030 * lap + .00010 * peel
    # it comes away in flakes a finger wide and longer along the grain, a few together, and the ragged edge is the scan's
    src = S.hexed('wood_peeling_paint_weathered', .762, seed + 6, spin=False, kinds=('diff',))[0]; q = unit((src[..., 0] - src[..., 2]) / (lum(src) + .02)); gr = S.n((.0035, .12), seed + 7, .8, 3); z = S.n((.009, .026), seed + 10, 1.5) + .8 * S.n((.10, .22), seed + 8, 1.2) + .22 * q + .12 * gr
    a, b = rarest(z, chips, .16), rarest(z, chips * .3, .16); k = rarest(gr + .35 * S.n((.2, .4), seed + 9), .008, .4) * (1 - a); lip = (blur(a, .0016 * S.ppm) - a).clip(0, 1); shade(S, lip, .45); shade(S, k, .35); S.hgt -= .00022 * k
    S.lay(np.array(under, f32) * (1 + .05 * peel)[..., None], .70, None, -.00030, mask=a); S.lay(np.array(wood, f32) * (1 + .22 * gr + .1 * peel)[..., None], .88, None, -.00022, mask=b); S.hgt += .00009 * gr * b
    # what weather and hands add: a film that thins the shine, specks, and dust along the brush marks
    S.lay(dirt, .72, mask=(smooth(.0, 2.2, w + .4 * w2 - .3 * br) * film * (1 - .4 * a)).clip(0, .5)); return a, b, w, br


def sags(S, seed, n, up=.0005):
    """Paint put on too thick, run and set. Down is v."""
    R = np.random.default_rng(seed); m = S.draw(lambda p: [(p.line([(x, y), (x + R.normal(0, .001), y + l)], r, 200), p.disc(x, y + l, r * .9, r * 1.6)) for x, y, l, r in ((R.uniform(0, S.W), R.uniform(0, S.H), R.uniform(.02, .11), R.uniform(.0016, .0032)) for _ in range(n))], soft=.0010); S.hgt += up * m


@job
def s_enamel():
    """The street's dark shop-front paint in neutral grey, .25 bright, so that a colour may be put over it and its undercoat still come out paler."""
    S = Wrap(2.4, 1.2, 2048 / 2.4, 126); a, b, w, br = gloss(S, 1, (.250, .250, .250), (.43, .42, .395), (.30, .245, .185), .0045); sags(S, 2, 26)
    R = np.random.default_rng(3); d = S.draw(lambda p: [p.line(wander((x, y), (x + l * math.cos(t), y + l * math.sin(t)), .002, 9, R), R.uniform(.0004, .0011), R.uniform(70, 230)) for x, y, l, t in ((R.uniform(0, 2.4), R.uniform(0, 1.2), R.gamma(2, .018), R.normal(0, .9)) for _ in range(150))]); S.lay((.46, .45, .42), .6, None, -.00012, mask=d * .6)
    S.lay((.33, .32, .30), .82, mask=smooth(.5, 2.4, S.n(.30, 4, 1.4) + .6 * w) * .22); S.save('s_enamel', (84, 92, 78))


@job
def s_gloss():
    """White lead and later: the paint of sashes and pale boards, .62 bright. What is under it is darker."""
    S = Wrap(2.4, 1.2, 2048 / 2.4, 127); a, b, w, br = gloss(S, 11, (.620, .600, .540), (.47, .435, .36), (.24, .20, .155), .003, dirt=(.24, .22, .18), rough=.36, film=.13); sags(S, 12, 18); S.lay((.15, .14, .12), .85, mask=smooth(1.3, 2.5, S.n(.03, 14, 1.2) + .6 * w) * .18); S.save('s_gloss', (84, 92, 78))


@job
def s_iron():
    """Black paint over cast iron and tube, .05 bright, blistered by rust that runs."""
    S = Wrap(1.2, 1.2, 1024 / 1.2, 128); w = S.wear('SurfaceImperfections003', .7, 1, kind='opacity'); p = S.n(.007, 2, 1.0, 4); S.lay(np.array((.050, .050, .050), f32) * (1 + .08 * S.n(.2, 3) + .05 * p)[..., None], .40 + .06 * np.tanh(w)); S.hgt += .00006 * p + .00018 * S.n(.05, 4, 1.8)
    q = S.wear('rusty_metal_04', 1.1, 5) + .7 * S.n(.16, 6) + .35 * S.n(.008, 7, 1.0); bl = smooth(1.5, 2.3, q); a, b = smooth(2.35, 2.55, q), smooth(2.7, 3.1, q); S.hgt += .0005 * bl * (1 - a); rn = S.run(a * .9, .05, 8, .006); S.lay((.120, .050, .020), .85, mask=(rn * (1 - a) * .55 * smooth(-1, .8, S.n(.04, 9))).clip(0, .6)); g = S.n(.004, 10, .6, 2)
    S.lay(np.array((.150, .058, .022), f32) * (1 + .25 * g + .2 * p)[..., None], .92, None, -.0002, mask=a); S.lay(np.array((.075, .036, .022), f32) * (1 + .3 * g)[..., None], .95, None, -.0004, mask=b); S.hgt += .00025 * g * a; S.lay((.13, .122, .108), .85, mask=smooth(.2, 2.4, w + .5 * S.n(.3, 11)) * .32); S.save('s_iron', (82, 88, 76))


@job
def s_steel():
    """Grey paint on sheet steel, .35 bright: shutter boxes, lamp columns, gates."""
    S = Wrap(1.2, 1.2, 1024 / 1.2, 129); w = S.wear('SurfaceImperfections003', .8, 1, kind='opacity'); w2 = S.wear('blue_metal_plate', 1.3, 2); p = S.n(.0045, 3, .8, 3); S.lay(np.array((.350, .352, .350), f32) * (1 + .04 * w2 + .03 * S.n(.4, 4))[..., None], .46 + .06 * np.tanh(w)); S.hgt += .00005 * p + .0009 * S.n(.35, 5, 2.6)
    q = S.wear('green_metal_rust', 1.0, 6) * .5 + S.n(.12, 7, 1.4) + .4 * S.n(.008, 8, 1.0); a, b = smooth(2.65, 2.8, q), smooth(2.9, 3.2, q); rn = S.run(a, .07, 9, .005); S.lay((.24, .115, .050), .85, mask=(rn * (1 - a) * .6 * smooth(-1.2, .8, S.n(.03, 10))).clip(0, .6)); S.lay((.22, .185, .15), .7, None, -.0001, mask=a * .9); S.lay(np.array((.155, .062, .026), f32) * (1 + .2 * p)[..., None], .92, None, .0002, mask=b)
    R = np.random.default_rng(11); d = S.draw(lambda k: [k.line(wander((x, y), (x + l * math.cos(t), y + l * math.sin(t)), .002, 9, R), R.uniform(.0004, .0012), R.uniform(60, 230)) for x, y, l, t in ((R.uniform(0, 1.2), R.uniform(0, 1.2), R.gamma(2, .03), R.uniform(0, 3.1)) for _ in range(60))]); S.lay((.20, .19, .175), .6, None, -.0001, mask=d * .6); S.lay((.17, .155, .13), .85, mask=smooth(.0, 2.3, w + .5 * S.n((.4, .1), 12)) * .17); S.save('s_steel', (84, 92, 78))


@job
def s_zinc():
    """Galvanised steel gone dull."""
    S = Wrap(.6, .6, 512 / .6, 130); R = np.random.default_rng(1); _, i = S.nearest(R.random((900, 2)) * .6); w = S.wear('rusty_metal_sheet', .9, 3); S.lay(np.array([.46, .475, .48], f32) * (1 + .09 * per(i, R.uniform(-1, 1, 900)) + .06 * w)[..., None], .50 + .06 * per(i, R.uniform(-1, 1, 900))); ox = smooth(-.2, 1.6, w + .5 * S.n(.12, 4)); S.lay((.40, .40, .385), .82, mask=ox * .7); S.hgt += .0005 * S.n(.15, 6, 2.2) + .00006 * S.n(.012, 7, 1.4) * ox; rs = smooth(2.3, 2.9, S.n(.05, 5, 1.2) + .4 * w) * .7; S.lay((.21, .115, .055), .9, mask=rs); S.met[:] = .85 * (1 - ox * .75) * (1 - rs); S.save('s_zinc', (84, 88, 80))


@job
def s_shutter():
    """Painted steel laths, 75 mm, v = 0 at the pavement line going up a lath at a time. One patch where a tag has been scrubbed at and then rolled over."""
    S = Wrap(4.8, 2.4, 2048 / 4.8, 131); y = (S.Y % .075) / .075; lath = (S.Y / .075).astype(int); R = np.random.default_rng(1); c, n, r = S.grid('painted_metal_shutter', 2.4, kinds=('diff', 'nor', 'rough')); w = S.wear('SurfaceImperfections003', 1.2, 2, kind='opacity'); w2 = S.wear('concrete_floor_02', 2.2, 3)
    # each lath bows outward and hooks into the next, and few are quite straight
    bow = 1 - np.abs(2 * y - 1) ** 3.2; hook = np.exp(-((y - .04) / .035) ** 2) + np.exp(-((y - .97) / .03) ** 2); S.hgt += .0050 * bow - .0016 * hook; bent = S.n((.09, .55), 4, 1.6); S.hgt += .0011 * bent * bow; j = per(lath, R.normal(0, 1, 32)); S.nor[..., 1] += .022 * j
    S.lay(np.array((.325, .335, .335), f32) * (1 + .035 * j + .04 * w2 + .03 * S.n((.02, 1.2), 5))[..., None], .47 + .05 * np.tanh(w)); R = np.random.default_rng(6)
    # rolled over with a grey that did not quite match
    ex, ey = S.near(1.62, 1.02); e = np.maximum(np.abs(ex + .05 * S.n((.25, 9), 7, 1.2)) - .78, np.abs(ey + .035 * S.n((9, .3), 8, 1.2)) - .42); roll = smooth(.012, -.012, e + .02 * S.n((.02, .08), 9, 1.0)); S.lay(np.array((.385, .39, .38), f32) * (1 + .02 * S.n((.25, .04), 10, 1.0))[..., None], .60, mask=roll * (.78 - .35 * hook.clip(0, 1)))
    g = scan('GraffitiSet001', 'opacity', 2048); g = g[: g.shape[0] // 4, g.shape[1] // 4: g.shape[1] // 2]; t, _ = decal(S, g, 1.60, 1.0, 1.35, .62, -.04); scrub = smooth(-1.1, .7, S.n((.05, .25), 11, 1.2) + .5 * S.n(.03, 12, 1.0)); S.lay((.19, .185, .215), .55, mask=blur(t, 1.3) * (.28 + .42 * scrub)); S.lay((.30, .30, .32), .55, mask=blur(t, 14) * .22)
    # dirt lies on the upper side of each bow and stands in the hooks, and rain draws it down
    gr = np.exp(-(y / .10) ** 2) * .9 + np.exp(-((1 - y) / .045) ** 2) + .28 * smooth(.62, .1, y); S.lay((.075, .068, .056), .88, mask=(gr * smooth(-1.6, .9, S.n((.06, .3), 13, 1.4) + .5 * w2) * .85).clip(0, .92)); S.lay((.16, .148, .125), .85, mask=smooth(.1, 2.2, S.n((.9, .035), 14, 1.2) + .7 * w) * .30)
    q = S.n((.03, .10), 15, 1.2) + .6 * S.n(.008, 16, 1.0) + .5 * hook; a = smooth(3.1, 3.4, q + .5 * w2); S.lay((.17, .072, .032), .92, mask=(np.maximum(a, S.run(a, .05, 17, .004) * .45)).clip(0, .8))
    d = S.draw(lambda k: [k.line([(x, yy), (x + l, yy + R.normal(0, .012))], R.uniform(.0006, .0022), R.uniform(60, 230)) for x, yy, l in ((R.uniform(0, 4.8), R.uniform(0, 2.4), R.gamma(2, .05)) for _ in range(130))]) * smooth(.1, .8, bow); S.lay((.50, .51, .51), .42, None, -.0001, mask=d * .5); S.met = np.maximum(S.met, d * .4); S.save('s_shutter', (82, 88, 76))


def decal(S, img, x, y, wide, high, rot=0.0):
    c, s = math.cos(rot), math.sin(rot); dx, dy = S.near(x, y); u, v = (dx * c + dy * s) / wide + .5, (-dx * s + dy * c) / high + .5; m = (u > 0) & (u < 1) & (v > 0) & (v < 1); return bilinear(img, u.clip(.002, .998), v.clip(.002, .998)) * m, m


@job
def s_tiles():
    """Glazed 150 mm tiles, .5 bright. A joint falls .10 m above y = 0, where the tiling starts, when v runs down from there."""
    S = Wrap(1.2, 1.2, 1024 / 1.2, 132); ids, lx, ly, ed, size = rows(S, even(S, .15, .15, 0), .15, .0030, 1, slack=.0004, r=.0022); n = len(size); R = np.random.default_rng(2)
    n1, n2 = S.n(.035, 3, 2.2), S.n(.13, 4, 2.4); pool = np.exp(-ed.clip(0) / .0030); S.lay(np.array((.500, .500, .490), f32) * (1 + per(ids, R.normal(0, .05, n)) + .020 * n1 + .015 * n2 - .16 * pool + .30 * np.exp(-((ed - .0014) / .0009) ** 2))[..., None], .13 + .015 * n1); S.hgt += .00010 * n1 + .00022 * n2 - .0006 * pool; tilt(S, ids, lx, ly, .010, 5, .0003)
    # the glaze has crazed, and dirt has crept in along the cracks; a few tiles have gone right across
    k, _ = crackle(S, .0085, 6, .5, .00065); k *= smooth(-.9, .9, S.n(.16, 8) + per(ids, R.normal(0, .6, n))); shade(S, k, .34); c, side, _ = split(S, ids, lx, ly, R.choice(n, 5, replace=False), 9, .04, .008); shade(S, c, .7); S.hgt -= .0005 * c; S.nor[..., 0] += .010 * side
    chip = smooth(.0, .0012, .010 * smooth(1.9, 2.9, S.n(.035, 10, 1.3)) - ed) * (ed > 0); S.lay((.40, .355, .295), .9, None, -.0012, mask=chip); j = smooth(.0006, -.0004, ed); S.hgt = S.hgt * (1 - j) - .0014 * j; S.lay(np.array((.105, .097, .085), f32) * (1 + .15 * S.n(.006, 11, .8))[..., None], .92, mask=j)
    w = S.wear('SurfaceImperfections003', .7, 12, kind='opacity'); S.lay((.20, .185, .155), .75, mask=(smooth(.4, 2.6, w + .8 * pool) * .26)); q = round(.10 / 1.2 * S.h) - round(.15 / 1.2 * S.h)
    for k in ('col', 'nor', 'hgt', 'rgh', 'met'): setattr(S, k, np.roll(getattr(S, k), -q, 0))
    S.save('s_tiles', (84, 92, 80))


@job
def s_boards():
    """Rough sawn boards with old green paint, grain along v. No gaps are drawn: each board is a solid of its own."""
    S = Wrap(2.4, 1.2, 1024 / 2.4, 133); c, n, r = S.grid('raw_plank_wall', 1.2, kinds=('diff', 'nor', 'rough')); src, h = S.hexed('wood_peeling_paint_weathered', .762, 1, spin=False, kinds=('diff', 'disp')); w = S.wear('concrete_floor_02', 1.4, 2); gr = S.n((.0045, .20), 3, .9, 4); band = S.n((.16, .9), 4, 1.2)
    S.lay(np.array((.138, .132, .118), f32) * (1 + .30 * gr + .10 * band + .08 * w)[..., None], .92); S.hgt += .00020 * gr; saw = np.sin((S.X + .02 * np.sin(S.Y * 40)) * 2 * math.pi / .0052) * smooth(-.3, .8, S.n(.3, 5)); S.hgt += .00007 * saw; ck = smooth(2.0, 2.5, gr + .8 * S.n((.08, .5), 6)); S.hgt -= .0012 * ck; shade(S, ck, .6)
    R = np.random.default_rng(7); kn = stain(S, [(R.uniform(0, 2.4), R.uniform(0, 1.2), a * 1.4, a) for a in R.uniform(.007, .016, 22)], .012, 8, .15); S.lay((.085, .055, .035), .8, mask=kn * .8); raw = keep(S)
    q = unit((src[..., 0] - src[..., 2]) / (lum(src) + .02)) + .55 * S.n((.25, .5), 9) + .35 * gr + .5 * ck; on = smooth(1.05, .85, q); S.lay(np.array((.046, .088, .058), f32) * (1 + .06 * gr + .06 * band + .09 * w)[..., None], .56, None, .00030, mask=on); S.lay(np.array((.085, .135, .105), f32) * (1 + .06 * gr)[..., None], .85, mask=on * smooth(-.3, 2.0, S.n((.10, .22), 10, 1.2) + .6 * w + .2 * gr) * .5); lip = (blur(on, 1.4) - on).clip(0, 1); shade(S, lip * (1 - on), .4)
    S.lay((.10, .115, .055), .95, mask=smooth(1.0, 2.2, S.n(.2, 11) + .5 * gr) * .35); upright(S).save('s_boards', (82, 88, 74))


@job
def s_plain():
    """Quiet dusty plaster, .6 bright, for whatever is small, or dim, or seen through a dirty window."""
    S = Wrap(1.2, 1.2, 512 / 1.2, 134); c, n, r = S.hexed('white_plaster_02', .8, 1); w = S.wear('plaster_grey_04', 1.1, 2); S.lay(tone(c, (.600, .590, .565), .4, 1.2) * (1 + .05 * w + .03 * S.n(.2, 3))[..., None], .90, n * .8); S.hgt += .0003 * S.n(.03, 4, 1.4); S.lay((.36, .335, .29), .95, mask=smooth(.3, 2.2, S.n(.12, 5, 1.3) + .6 * w) * .30); S.save('s_plain', (82, 88, 74))


@job
def s_planks():
    """Bare old boards, 150 mm wide, grain along u."""
    S = Wrap(2.4, 1.2, 1024 / 2.4, 135); ids, lx, ly, ed, size = rows(S, [(j * .77 % 2.4, [2.4]) for j in range(8)], .15, .004, 1, slack=.0006, r=.003); R = np.random.default_rng(2); c, n, r = patch(S, ids, lx, ly, 'raw_wooden_floor_01', 1.4, 3, turn=False); w = S.wear('concrete_floor_02', 1.3, 4); gr = S.n((.003, .16), 5, .8, 4)
    S.lay(tone(c, (.250, .185, .118), .6, 1.0) * (1 + per(ids, R.normal(0, .10, len(size))) + .10 * gr + .05 * w)[..., None], .74, n * .7); S.hgt += .00012 * gr; j = smooth(.0008, -.0006, ed); S.hgt -= .003 * j; S.lay((.022, .018, .014), .95, mask=j); S.lay((.34, .31, .26), .92, mask=smooth(.0, 2.0, S.n(.3, 6) + .6 * w) * .35); S.save('s_planks', (82, 88, 74))


@job
def s_sheet():
    """Corrugated sheet, 76 mm pitch, the waves running along v."""
    S = Wrap(1.216, 2.4, 512 / 1.216, 136); S.hgt += .0092 * np.sin(S.X * 2 * math.pi / .076) * .5; w = S.wear('rusty_metal_sheet', 1.2, 1); S.lay(np.array((.36, .365, .36), f32) * (1 + .07 * w + .05 * S.n(.3, 2))[..., None], .62); S.lay((.27, .262, .245), .85, mask=smooth(-.3, 1.4, S.n((1.1, .03), 3, 1.2) + .5 * w) * .5)
    q = S.n((.6, .05), 4, 1.3) + .7 * S.n(.03, 5, 1.0) + .6 * w; a = smooth(.9, 1.9, q); S.lay(np.array((.185, .078, .034), f32) * (1 + .2 * S.n(.008, 6, .8))[..., None], .92, None, .0001, mask=a * .88); S.save('s_sheet', (82, 88, 74))


# --- signs ------------------------------------------------------------------------------------------------------------------------------

SERIF, SANS, BOOK = (f'/usr/share/fonts/truetype/{f}' for f in ('liberation/LiberationSerif-Bold.ttf', 'liberation/LiberationSans-Bold.ttf', 'crosextra/Caladea-Bold.ttf'))


@job
def s_signs():
    """Every painted sign and bill in the street, on one sheet. It does not repeat."""
    S = Wrap(SHEET[0] / 300, SHEET[1] / 300, 300, 137); S.lay((.30, .29, .27), .6); w = S.wear('SurfaceImperfections003', .8, 1, kind='opacity'); w2 = S.wear('concrete_floor_02', 1.2, 2); br = S.n((.004, .30), 3, .8, 3)
    def board(name):
        x, y, a, b, _ = BOARDS[name]; m = ((S.X * 300 >= x) & (S.X * 300 < x + a) & (S.Y * 300 >= y) & (S.Y * 300 < y + b)).astype(f32); px = lambda u, v: ((x + u * a) / 300, (y + v * b) / 300); return m, px, b / 300, a / 300
    def words(px, items, soft=0.0): return S.draw(lambda p: [p.text(*px(u, v), t, h, face, stretch=k) for u, v, t, h, face, k in items], ss=3, soft=soft)
    def painted(name, ground, text, items, shadow=None, drop=(.0045, .0045), gloss_=.34, edge=None, wear_=0.0, lines=()):
        """Signwriting on a board: ground coats, an edging line, a shadow to the lower right, the letters, and age over all of it."""
        m, px, H, W = board(name); S.lay(np.array(ground, f32) * (1 + .035 * br + .04 * w2)[..., None], gloss_ + .05 * np.tanh(w), mask=m); S.hgt += .00004 * br * m; old = smooth(-.2 + wear_ * 1.4, -1.0 + wear_ * 1.4, -(.7 * w2 + .5 * S.n(.05, 7, 1.2) + .35 * br)) if wear_ else 1.0
        if edge is not None:
            e = S.draw(lambda p: [p.line([px(.012, .10), px(.988, .10), px(.988, .90), px(.012, .90), px(.012, .10)], .0065)]); S.lay(edge, gloss_, mask=e * m * old)
        t = words(px, items)
        if shadow is not None:
            sh = t.copy(); k = max(1, int(drop[0] * 300 * 3.4)); [np.maximum(sh, np.roll(t, (i, i), (0, 1)), out=sh) for i in range(1, k + 1)]; S.lay(shadow, gloss_, mask=sh * m * old)
        ln = S.draw(lambda p: [p.line([px(*q0), px(*q1)], z) for q0, q1, z in lines]) if lines else 0 * t; t = np.maximum(t, ln); S.lay(np.array(text, f32) * (1 + .05 * br)[..., None], gloss_ + .02, None, .00010, mask=t * m * old * .97); return m, px, t, old
    G = np.array
    painted('launderette', (.60, .56, .46), (.028, .055, .13), [(.5, .53, 'LAUNDERETTE', .30, SANS, 1.30)], (.30, .33, .36), edge=(.028, .055, .13)); painted('cafe', (.095, .235, .195), (.66, .60, .44), [(.5, .53, 'CAFE', .36, BOOK, 1.35), (.17, .54, 'BREAKFASTS', .13, SERIF, 1.2), (.83, .54, 'HOT DINNERS', .13, SERIF, 1.2)], (.022, .060, .050), edge=(.66, .60, .44))
    painted('shoes', (.033, .098, .058), (.68, .50, .16), [(.5, .53, 'SHOE REPAIRS & KEYS', .27, BOOK, 1.22)], (.010, .024, .015), edge=(.68, .50, .16)); painted('cleaning', (.195, .021, .017), (.68, .64, .55), [(.5, .53, 'DRY CLEANING', .30, SANS, 1.32)], (.055, .008, .007), edge=(.68, .64, .55))
    # the shop's own: the colour gone chalky and most of the letters with it, the ground under them kept darker
    m, px, t, old = painted('hardware', (.080, .104, .096), (.40, .37, .29), [(.5, .53, 'HARDWARE', .31, SERIF, 1.45), (.14, .54, 'TOOLS', .13, SERIF, 1.2), (.86, .54, 'PAINT', .13, SERIF, 1.2)], (.040, .052, .048), gloss_=.62, wear_=.62); S.lay((.125, .148, .136), .75, mask=m * (1 - t) * smooth(-.5, 1.3, S.n(.12, 9, 1.3) + .5 * w) * .5); z = smooth(1.35, 1.6, S.n((.05, .16), 10, 1.4) + .4 * br + .4 * w2) * m; S.lay((.21, .19, .165), .85, None, -.0003, mask=z)
    def card(name, ground, items, rough=.5, rules=()):
        m, px, H, W = board(name); S.lay(np.array(ground, f32) * (1 + .02 * w2)[..., None], rough, mask=m); S.hgt *= 1 - m; S.nor *= (1 - m)[..., None]
        for col, its in items: S.lay(col, rough, mask=words(px, its) * m)
        for col, (u0, v0, u1, v1) in rules: a, b = px(u0, v0), px(u1, v1); S.lay(col, rough, mask=((S.X > a[0]) & (S.X < b[0]) & (S.Y > a[1]) & (S.Y < b[1])).astype(f32)); [S.lay(c_, rough, mask=words(px, its) * m) for c_, its in items]
        return m, px
    red, ink, cream, blue = (.42, .030, .022), (.025, .025, .028), (.66, .63, .54), (.030, .075, .23)
    card('open', cream, [(red, [(.5, .54, 'OPEN', .24, BOOK, 1.0)])], .35, [((.42, .03, .022), (.04, .06, .96, .10)), ((.42, .03, .022), (.04, .90, .96, .94))]); card('closed', cream, [(ink, [(.5, .54, 'CLOSED', .185, BOOK, 1.0)])], .35, [(ink, (.04, .06, .96, .10)), (ink, (.04, .90, .96, .94))])
    card('keys', (.62, .47, .06), [(ink, [(.5, .15, 'KEYS', .26, SANS, 1.0), (.5, .36, 'CUT', .26, SANS, 1.0), (.5, .74, 'WHILE', .10, SANS, 1.0), (.5, .86, 'YOU WAIT', .10, SANS, 1.0)])], .4); k = S.draw(lambda p: [p.disc(*board('keys')[1](.27, .57), .055), p.line([board('keys')[1](.27, .57), board('keys')[1](.80, .57)], .028), p.line([board('keys')[1](.68, .57), board('keys')[1](.68, .64)], .024), p.line([board('keys')[1](.78, .57), board('keys')[1](.78, .65)], .024)]); h = S.dots([(*board('keys')[1](.22, .57), .018)]); S.lay(ink, .4, mask=k * (1 - h))
    card('tea', (.022, .024, .023), [(cream, [(.5, .13, 'TODAY', .12, BOOK, 1.0), (.5, .33, 'Tea  &  toast', .085, BOOK, 1.0), (.5, .46, 'Egg on toast', .085, BOOK, 1.0), (.5, .59, 'Soup & a roll', .085, BOOK, 1.0), (.5, .72, 'Pie & mash', .085, BOOK, 1.0)]), ((.62, .47, .06), [(.5, .89, 'TAKE AWAY', .085, SANS, 1.0)])], .85); m = board('tea')[0]; S.lay((.20, .20, .19), .95, mask=m * smooth(-.4, 2, S.n((.05, .16), 12, 1.2)) * .35)
    card('sale', (.60, .52, .16), [((.40, .03, .02), [(.5, .14, 'JUMBLE', .165, SANS, .95), (.5, .31, 'SALE', .20, SANS, 1.0)]), (ink, [(.5, .52, 'CHURCH HALL', .072, SANS, 1.0), (.5, .64, 'SATURDAY', .082, SANS, 1.0), (.5, .80, 'BOOKS  TOYS', .058, SANS, 1.0), (.5, .89, 'TEAS', .058, SANS, 1.0)])], .75)
    card('music', (.055, .030, .10), [((.66, .16, .20), [(.5, .16, 'LIVE', .22, SANS, 1.0), (.5, .36, 'MUSIC', .175, SANS, 1.0)]), (cream, [(.5, .60, 'EVERY FRIDAY', .062, SANS, 1.0), (.5, .71, 'UPSTAIRS', .070, SANS, 1.0), (.5, .89, 'ALL WELCOME', .056, SANS, 1.0)])], .6)
    _, px = card('lost', (.70, .69, .65), [(ink, [(.5, .11, 'LOST', .19, SANS, 1.0), (.5, .70, 'GREY CAT', .10, SANS, 1.0), (.5, .81, 'VERY FRIENDLY', .062, SANS, 1.0), (.5, .90, 'PLEASE ASK IN SHOP', .046, SANS, 1.0)])], .8); at = lambda u, v: px(u, v); m = S.draw(lambda p: [p.disc(*at(.50, .43), .10, .115), p.disc(*at(.50, .33), .075, .062), p.poly([at(.39, .31), at(.40, .19), at(.50, .27)]), p.poly([at(.61, .31), at(.60, .19), at(.50, .27)]), p.line([at(*((1 - t) ** 2 * np.array((.56, .53)) + 2 * t * (1 - t) * np.array((.92, .56)) + t * t * np.array((.76, .35)))) for t in np.linspace(0, 1, 15)], .017)], ss=3); S.lay((.17, .17, .175), .8, mask=m); S.lay((.70, .69, .65), .8, mask=S.dots([(*at(.45, .32), .011), (*at(.55, .32), .011)]))
    card('let', (.66, .64, .58), [((.030, .075, .23), [(.5, .34, 'TO LET', .29, SANS, .95)]), (ink, [(.5, .68, 'SHOP & UPPER PARTS', .098, SANS, 1.0), (.5, .85, 'APPLY WITHIN', .080, SANS, 1.0)])], .45); card('service', (.66, .64, .58), [(blue, [(.5, .16, 'SERVICE WASH', .125, SANS, 1.0)]), (ink, [(.5, .38, 'LEAVE IT WITH US', .078, SANS, 1.0), (.5, .54, 'DUVETS  BLANKETS', .072, SANS, 1.0), (.5, .70, 'IRONING', .072, SANS, 1.0), (.5, .88, 'LAST WASH ONE HOUR BEFORE CLOSING', .037, SANS, 1.0)])], .4)
    card('bills', (.66, .64, .58), [(red, [(.5, .22, 'POST', .135, SANS, .95), (.5, .42, 'NO', .165, SANS, 1.0), (.5, .64, 'BILLS', .125, SANS, .95)])], .5); card('fair', (.045, .16, .13), [((.66, .47, .10), [(.5, .14, 'SUMMER', .165, SANS, .95), (.5, .31, 'FAIR', .24, SANS, 1.0)]), (cream, [(.5, .56, 'ON THE GREEN', .083, SANS, 1.0), (.5, .70, 'STALLS  RIDES', .070, SANS, 1.0), (.5, .80, 'BRASS BAND', .070, SANS, 1.0), (.5, .92, 'FREE ENTRY', .062, SANS, 1.0)])], .75)
    card('hours', (.66, .64, .58), [(blue, [(.5, .10, 'OPENING', .125, SANS, 1.0)]), (ink, [(.5, .30 + .10 * i, t, .066, SANS, 1.0) for i, t in enumerate(('MONDAY  all day', 'TUESDAY  all day', 'WEDNESDAY  half day', 'THURSDAY  all day', 'FRIDAY  all day', 'SATURDAY  all day'))])], .4)
    # paper: creases, a curl of damp, sun
    P = sum(board(k)[0] for k in ('sale', 'music', 'lost', 'fair', 'bills')); cr = S.n(.10, 20, 1.6); S.hgt += .0010 * cr * P; ridge = np.exp(-(S.n(.16, 21, 1.8) / .05) ** 2) * P; S.hgt -= .0004 * ridge; S.col *= (1 + .10 * ridge * smooth(-.5, 1, cr))[..., None]; S.lay((.52, .48, .38), .85, mask=P * (.16 + .16 * smooth(0, 1.6, S.n(.25, 22) + .4 * w2))); paper = P + sum(board(k)[0] for k in ('open', 'closed', 'hours', 'service', 'let'))
    S.lay((.20, .18, .15), .85, mask=(smooth(.0, 2.4, w2 + .35 * w) * (.22 - .09 * paper)).clip(0, .5)); S.lay((.17, .155, .13), .85, mask=smooth(.3, 2.1, S.n((.30, .012), 23, 1.0) + .4 * w2) * .30 * (1 - paper.clip(0, 1))); S.save('s_signs', (88, 84, 76))


if __name__ == '__main__':
    for n in sys.argv[1:] or JOBS: JOBS[n]()
