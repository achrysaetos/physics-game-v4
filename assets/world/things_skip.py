"""The builder's skip and what has been thrown into it. Its own frame: x along it, y up from the road, z across."""
import json, math, os, sys
from things_kit import *
from things import Make, fixed, ROAD

HERE = os.path.dirname(os.path.abspath(__file__))
L0, L1, W, Y0, H, T = 2.30, 3.35, 1.70, .10, 1.20, .005        # floor and rim lengths, width, floor and rim heights, plate
RIM, RAIL = .06, (.80, .87)                                     # square rim, and the channel round the sides that carries the pins
SL = (L1 - L0) / 2 / (H - Y0)                                   # how far an end leans out for each metre up
PINS, STIFF, ENDRIBS = (-.80, .80), (-1.12, -.42, .42, 1.12), (-.52, 0, .52)
ex = lambda y, out=0.0: L0 / 2 + (y - Y0) * SL + out


def solids(put):
    """`put(id, mat, points)` for every plate, as convex hulls in the skip's frame."""
    bx8 = lambda a, b: [(x, y, z) for x in (a[0], b[0]) for y in (a[1], b[1]) for z in (a[2], b[2])]; w = W / 2 - RIM / 2
    put('floor', 'steel', bx8((-L0 / 2, Y0, -w), (L0 / 2, Y0 + T, w)))
    for s in (-1, 1):
        put(f'end{s}', 'steel', [(s * ex(y, o), y, z) for y in (Y0, H - RIM) for o in (-T, 0) for z in (-w, w)])
        put(f'side{s}', 'steel', [(k * ex(y), y, s * (w - o)) for y in (Y0, H - RIM) for k in (-1, 1) for o in (T, 0)])
        put(f'rimside{s}', 'steel', bx8((-L1 / 2, H - RIM, s * W / 2), (L1 / 2, H, s * (W / 2 - RIM)))); put(f'rimend{s}', 'steel', bx8((s * L1 / 2, H - RIM, -w), (s * (L1 / 2 - RIM), H, w)))
        put(f'rail{s}', 'steel', bx8((-ex(RAIL[0]), RAIL[0], s * w), (ex(RAIL[0]), RAIL[1], s * W / 2 + s * .01))); put(f'runner{s}', 'steel', bx8((-L0 / 2 + .05, 0, s * .60), (L0 / 2 - .05, Y0, s * .48)))
        for i, x in enumerate(STIFF): put(f'stiff{s}{i}', 'steel', bx8((x - .03, RAIL[1], s * w), (x + .03, H - RIM, s * W / 2)))
        for i, x in enumerate(PINS): a = [(x + .032 * math.cos(t), (RAIL[0] + RAIL[1]) / 2 + .032 * math.sin(t)) for t in np.arange(8) * math.pi / 4]; put(f'pin{s}{i}', 'steel', [(p, q, s * (W / 2 + o)) for p, q in a for o in (.01, .12)])
        for i, z in enumerate(ENDRIBS): put(f'endrib{s}{i}', 'steel', [(s * ex(y, o), y, z + k) for y in (Y0 + .16, H - RIM) for o in (0, .035) for k in (-.04, .04)])
        put(f'bar{s}', 'steel', [(s * (L0 / 2 + .10 + .03 * math.cos(t)), Y0 + .07 + .03 * math.sin(t), z) for t in np.arange(8) * math.pi / 4 for z in (-.62, .62)])
        for i, z in enumerate((-.62, 0, .62)): put(f'barend{s}{i}', 'steel', bx8((s * L0 / 2, Y0, z - .006), (s * (L0 / 2 + .14), Y0 + .13, z + .006)))


def shape():
    th = Thing('skip', 1400); w = W / 2 - RIM / 2; rng = np.random.default_rng(3); X = lambda s, y, z, o=0.0: (s * ex(y, o), y, z)
    wob = lambda n, a, s: np.convolve(np.random.default_rng(s).standard_normal(n + 4), [.25, .5, .25], 'same')[2:-2] * a
    for s in (-1, 1):
        q = [(-ex(Y0), Y0, s * w), (ex(Y0), Y0, s * w), (ex(H - RIM), H - RIM, s * w), (-ex(H - RIM), H - RIM, s * w)]; th.poly('paint', q[::s], (0, 0, s)); m = .42
        th.poly('inside', [(-ex(m), m, s * (w - T)), (ex(m), m, s * (w - T)), (ex(H - RIM), H - RIM, s * (w - T)), (-ex(H - RIM), H - RIM, s * (w - T))][::-s], (0, 0, -s), weight=.8)
        th.poly('ends', [X(s, Y0, -w), X(s, Y0, w), X(s, H - RIM, w), X(s, H - RIM, -w)], (s, -SL, 0)); th.poly('inside', [X(s, m, -w, -T), X(s, m, w, -T), X(s, H - RIM, w, -T), X(s, H - RIM, -w, -T)], (-s, .4, 0), weight=.8)
        n = 9; x = np.linspace(-L1 / 2, L1 / 2, n); th.beam('rim', np.stack([x, H - RIM / 2 + wob(n, .005, 5 + s), s * (W / 2 - RIM / 2) + wob(n, .007, 9 + s)], 1), RIM, RIM, caps=False, fw={2: .6})
        n = 5; z = np.linspace(-w + RIM / 2, w - RIM / 2, n); th.beam('rim', np.stack([s * (L1 / 2 - RIM / 2) + wob(n, .006, 15 + s), H - RIM / 2 + wob(n, .004, 19 + s), z], 1), RIM, RIM, caps=False, fw={2: .6})
        k = RAIL[1] - RAIL[0]; o = .04; f = (0, 2, 1) if s > 0 else (0, 2, 3); th.beam('paint', [(-ex(RAIL[0]), (RAIL[0] + RAIL[1]) / 2, s * (w + o / 2)), (ex(RAIL[0]), (RAIL[0] + RAIL[1]) / 2, s * (w + o / 2))], o, k, faces=f)
        for i, x in enumerate(STIFF): th.box('paint', (.06, H - RIM - RAIL[1], .03), (x, (H - RIM + RAIL[1]) / 2, s * (w + .015)), skip=((1, 1), (1, -1), (2, -s)), same=f'stiff{s}{i % 2}')
        for i, x in enumerate(PINS):
            c = (RAIL[0] + RAIL[1]) / 2; th.tube('pin', [(x, c, s * (W / 2 + .018)), (x, c, s * (W / 2 + .115))], .031, 10, same='pin'); th.tube('pin', [(x, c, s * (W / 2 + .115)), (x, c, s * (W / 2 + .124))], .042, 10, same='pinhead')
            a = [(x - .13, c + .05), (x - .13, c - .05), (x - .035, c - .20), (x + .035, c - .20), (x + .13, c - .05), (x + .13, c + .05)]; th.slab('paint', [(p, y, s * (W / 2 + .022)) for p, y in a][::s], .012, back=False, same='gusset')
        for i, z in enumerate(ENDRIBS):
            y0, y1 = Y0 + .16, H - RIM; F = lambda y, zz, o: X(s, y, zz, o)
            th.poly('ends', [F(y0, z - .03, .035), F(y0, z + .03, .035), F(y1, z + .03, .035), F(y1, z - .03, .035)], (s, -.5, 0), same=f'rib{i}'); th.poly('ends', [F(y0, z - .04, 0), F(y0, z + .04, 0), F(y0, z + .03, .035), F(y0, z - .03, .035)], (s * .3, -1, 0), same='ribfoot')
            for g in (-1, 1): th.poly('ends', [F(y0, z + g * .04, 0), F(y0, z + g * .03, .035), F(y1, z + g * .03, .035), F(y1, z + g * .04, 0)], (0, 0, g), same=f'ribside{i}{g}', flip=s > 0)
        th.tube('pin', [(s * (L0 / 2 + .10), Y0 + .07, -.62), (s * (L0 / 2 + .10), Y0 + .07, .62)], .03, 8, same='bar')
        for i, z in enumerate((-.62, 0, .62)): th.slab('ends', [(s * L0 / 2, Y0 + .16, z + .006), (s * L0 / 2, Y0 - .02, z + .006), (s * (L0 / 2 + .13), Y0 + .01, z + .006), (s * (L0 / 2 + .15), Y0 + .10, z + .006)][::s], .012, same='barplate')
        th.beam('under', [(-L0 / 2 + .05, Y0 / 2, s * .54), (L0 / 2 - .05, Y0 / 2, s * .54)], .12, Y0, faces=(1, 3), weight=.6, same='runner')
    th.poly('under', [(-L0 / 2, Y0, -w), (L0 / 2, Y0, -w), (L0 / 2, Y0, w), (-L0 / 2, Y0, w)], (0, -1, 0), weight=.12)
    # what only the fine one has: weld beads round every plate, the turned-in lip of the channel
    def weld(p, q, r=.005, n=None):
        p, q = A(p, float), A(q, float); L = np.linalg.norm(q - p); m = max(3, int(L / .012)); t = np.linspace(0, 1, m); P = p + (q - p) * t[:, None]; th.tube('weld', P, np.full(m, r) * (1 + .22 * rng.standard_normal(m).clip(-1.5, 1.5)), 6, where='high')
    for s in (-1, 1):
        for y in (RAIL[0], RAIL[1]): weld((-ex(RAIL[0]), y, s * w), (ex(RAIL[0]), y, s * w), .004)
        weld((-ex(H - RIM), H - RIM, s * w), (ex(H - RIM), H - RIM, s * w), .004)
        for k in (-1, 1): weld((k * ex(Y0), Y0, s * w), (k * ex(H - RIM), H - RIM, s * w), .007)
        for x in STIFF:
            for g in (-.03, .03): weld((x + g, RAIL[1], s * w), (x + g, H - RIM, s * w), .004)
        for z in ENDRIBS:
            for g in (-.04, .04): weld(X(s, Y0 + .16, z + g), X(s, H - RIM, z + g), .004)
        for x in PINS: a = [(x - .13, .885), (x - .13, .785), (x - .035, .635), (x + .035, .635), (x + .13, .785), (x + .13, .885)]; [weld((*a[j], s * (W / 2 + .01)), (*a[j + 1], s * (W / 2 + .01)), .004) for j in range(5)]
    return th


YELLOW = (.56, .33, .022)


def dents(l, a=.016, size=.55):
    """Thin plate that has been knocked about: long soft waves, and some sharper knocks."""
    k = l.noise(.85, 0, .5, seed=17); return l.m2('ADD', l.mul(l.m2('SUBTRACT', l.noise(size, 0, .4, seed=11), .5), a), l.mul(l.ramp(k, .55, .90), -.007))


def paint(l, wear=.30, foot=.30, extra=None):
    scan = l.tone(l.ph('rusty_metal_03', 1.9), (.98, .94, .80)); l.chipped(l.mix(YELLOW, scan, l.lerp(.12, .85, l.ramp(l.noise(.7, 5, .6, seed=41), .50, .66))), .46, wear, edge=.008, fade=.14)
    bare = l.ramp(l.ph('rusty_metal_03', 1.9, 'rough'), .40, .72); l.rough = l.lerp(l.rough, .88, bare); l.high = l.m2('ADD', l.high, l.mul(l.grey(l.ph('rusty_metal_03', 1.9, 'disp')), .0012))
    if extra: extra(l)
    l.scuffs(.5, .9, (.66, .52, .22)); l.high = l.m2('ADD', l.high, dents(l)); l.grime(.5, dist=.09, foot=foot); l.dust(.35); l.round = .003


def letters(l):
    """Stencilled words on both long sides and the striped plates near the corners, worn with the paint under them."""
    from PIL import Image, ImageDraw, ImageFont
    import bpy
    p = f'{TMP}/skip_words.png'; k = 400; im = Image.new('RGB', (int(3.4 * k), int(1.2 * k))); d = ImageDraw.Draw(im); f = lambda s: ImageFont.truetype(FONT, int(s * k * 1.38))
    d.text((1.16 * k, .66 * k), 'LEVEL LOADS ONLY', font=f(.085), fill=(255, 0, 0)); d.text((1.36 * k, .79 * k), 'NO FIRES', font=f(.085), fill=(255, 0, 0)); d.text((2.42 * k, .70 * k), '27', font=f(.17), fill=(255, 0, 0)); os.makedirs(TMP, exist_ok=True)
    im.save(p); g = bpy.data.images.load(p); g.colorspace_settings.name = 'Non-Color'
    n = l.N('ShaderNodeSeparateXYZ', l.g.outputs['Normal'], out=1); x = l.mul(l.axis('x'), l.m2('MULTIPLY', l.m2('SIGN', n), -1.0)); v = l.N('ShaderNodeCombineXYZ', l.m2('ADD', l.m2('DIVIDE', x, 3.4), .5), l.m2('DIVIDE', l.axis('y'), 1.2), 0.0); t = l.N('ShaderNodeSeparateColor', l.N('ShaderNodeTexImage', v, image=g, out=0), out=None).outputs[0]
    l.over(l.mul(t, l.ramp(l.noise(.02, 7, .7, seed=5), .34, .46), l.inv(l.chip)), (.022, .021, .020), .62)


def stripes(l):
    """Red and yellow reflecting plates on the ends, one each side, as the law asks of a skip left on a road."""
    z = l.m2('ABSOLUTE', l.axis('z')); y = l.axis('y'); on = l.mul(l.ramp(z, .655, .656), l.ramp(z, .795, .794), l.ramp(y, .52, .521), l.ramp(y, 1.0, .999)); d = l.m2('FRACT', l.m2('DIVIDE', l.m2('ADD', z, l.mul(y, 1.0)), .20)); red = l.ramp(d, .49, .51)
    c = l.mix((.62, .42, .03), (.36, .018, .012), red); worn = l.mul(on, l.ramp(l.m2('ADD', l.noise(.11, 9, .72, seed=8), l.mul(l.edge(.01), .1)), .34, .37)); l.over(worn, c, .34); l.high = l.m2('ADD', l.high, l.mul(worn, .0006))


def steel(l): l.chipped(YELLOW, .5, 1.35, edge=.012, seed=4); l.over(l.mul(l.ramp(l.noise(.03, 6), .45, .6), l.chip, .8), (.30, .28, .26), .36, .9); l.grime(.6, dist=.06); l.round = .004


LOOKS = dict(paint=lambda l: paint(l, extra=letters), ends=lambda l: paint(l, .40, extra=stripes), rim=lambda l: paint(l, .75, 0), inside=lambda l: (paint(l, .85, 0), l.over(l.mul(l.inv(l.height(.55, 1.05)), l.ramp(l.noise(.1, 8, .7), .25, .55), .75), (.27, .235, .20), .95)), pin=steel, weld=lambda l: paint(l, .6), under=lambda l: (l.over(1.0, (.10, .065, .045), .9), l.rust(l.ramp(l.noise(.1), .35, .5)), l.grime(.8)))

MAKE = dict(skip=Make(shape, LOOKS, dict(ground=0.0)))


def build(R): fixed(R, 'skip', 'skip', (-10.9, ROAD, -1.9), 90, solids)      # any nearer and its rim takes the sun off the foot of the shop's windows
