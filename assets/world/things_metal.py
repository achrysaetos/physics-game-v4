"""What is set in the ground of the street: five bollards, three lamp columns, a bus shelter with its stop, a telecom cabinet, a litter bin, a parking sign.

All of it is modelled here. Three models were only looked at, for their proportions; no mesh and no picture of theirs is used:
"Street Bollard", "Street bin" and "Junction box" by FameProductions, CC-BY 4.0, https://sketchfab.com/3d-models/9b9db79ae21c4e118423efae658e7fb7,
/2b359b9b474a421b9532dea5342bff25 and /cefd7b719af84692bf25fb8a8d57b506.
Dirt that runs down is painted through scans from ambientCG, CC0: Leaking001, Leaking003, Rust001, Scratches004, SurfaceImperfections003.
"""
import math, os
from things_kit import *
from things import Make, FOOT

T = 2 * math.pi


# ---- shapes the kit has not got

def turned(th, look, prof, n, bulge=None, **kw):
    """A turned or cast body in one chart, smooth all over. `bulge(angle, height)` moves its skin out, for flutes."""
    p = A(prof, float); t = np.linspace(0, T, n + 1); d = norm(np.diff(p, axis=0)); e = np.stack([d[:, 1], -d[:, 0]], 1); e = norm(np.concatenate([e[:1], e[:-1] + e[1:], e[-1:]])); m = len(p); s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]); c, z = np.cos(t), np.sin(t)
    r = p[:, 0, None] + (bulge(t[None], p[:, 1, None]) if bulge else 0 * t[None]); P = np.stack([r * c, np.broadcast_to(p[:, 1, None], r.shape), r * z], -1); N = np.stack([e[:, 0, None] * c, np.broadcast_to(e[:, 1, None], r.shape), e[:, 0, None] * z], -1)
    if bulge: Q = np.concatenate([P[:, -2:-1], P, P[:, 1:2]], 1); g = norm(np.cross(np.gradient(Q, axis=0), np.gradient(Q, axis=1)))[:, 1:-1]; N = np.where(((g * N).sum(-1) < 0)[..., None], -g, g); N = np.where(np.linalg.norm(N, axis=-1, keepdims=True) < .5, [0, 1.0, 0], N)
    i = (np.arange(m - 1)[:, None] * (n + 1) + np.arange(n)).ravel(); F = np.concatenate([np.stack([i, i + n + 1, i + n + 2], 1), np.stack([i, i + n + 2, i + 1], 1)]); P, N = P.reshape(-1, 3), N.reshape(-1, 3); g = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); F = F[np.linalg.norm(g, axis=1) > 1e-12]
    g = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); bad = (g * N[F].sum(1)).sum(1) < 0; F[bad] = F[bad][:, ::-1]; return th.add(look, P, N, F, np.stack([np.tile(t * p[:, 0].max() * .8, m), np.repeat(s, n + 1)], 1), **kw)


def arc(r, y0, y1, a0, a1, n):
    """A sheet bent round an upright pole: P, N, T, UV."""
    t = np.linspace(a0, a1, n + 1); P = np.concatenate([np.stack([r * np.cos(t), 0 * t + y, r * np.sin(t)], 1) for y in (y0, y1)]); N = np.tile(np.stack([np.cos(t), 0 * t, np.sin(t)], 1), (2, 1)); i = np.arange(n); F = np.concatenate([np.stack([i, i + n + 1, i + n + 2], 1), np.stack([i, i + n + 2, i + 1], 1)]); return P, N, F, np.stack([np.tile(-t * r, 2), np.repeat([y0, y1], n + 1)], 1)


def octo(a, c, y): return A([(a, y, -a + c), (a, y, a - c), (a - c, y, a), (-a + c, y, a), (-a, y, a - c), (-a, y, -a + c), (-a + c, y, -a), (a - c, y, -a)], float)


def loft(th, look, rings, sides=range(8), out=1, weight=1.0, **kw):
    """Walls between stacked outlines of equal length; every side is one strip in the picture."""
    P, N, F, U, C = [], [], [], [], []; n = 0; R = A(rings); m = R.shape[1]; mid = R.mean((0, 1))
    for k, i in enumerate(sides):
        a, b = R[:, i], R[:, (i + 1) % m]; w = np.linalg.norm(b - a, axis=1); s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff((a + b) / 2, axis=0), axis=1))])
        for j in range(len(R) - 1):
            q = np.stack([a[j], b[j], b[j + 1], a[j + 1]]); g = np.cross(q[2] - q[0], q[3] - q[1]); f = [[0, 1, 2], [0, 2, 3]]; g = norm(g); c = q.mean(0) - mid; c[1] = 0; h = g @ c * out
            if abs(h) < 1e-6: h = g[1]
            if h < 0: g = -g; f = [x[::-1] for x in f]
            P.append(q); N.append(np.broadcast_to(g, (4, 3))); F.append(A(f) + n); U.append(A([[-w[j] / 2, s[j]], [w[j] / 2, s[j]], [w[j + 1] / 2, s[j + 1]], [-w[j + 1] / 2, s[j + 1]]])); C.append(np.full(4, k)); n += 4
    return th.add(look, np.concatenate(P), np.concatenate(N), np.concatenate(F), np.concatenate(U), np.concatenate(C), weight=np.full(len(list(sides)), weight), **kw)


# ---- solids

def ring(put, id, r, y0, y1, wall, n=6, mat='steel', r1=None):
    """A round pipe as flat staves, its corners as far outside the drawn circle as its middles are inside."""
    f = 2 / (1 + math.cos(math.pi / n)); r1 = r1 or r
    for i in range(n): put(f'{id}{i}', mat, [((q * f - o) * math.cos(a), y, (q * f - o) * math.sin(a)) for a in (T * i / n, T * (i + 1) / n) for q, y in ((r, y0), (r1, y1)) for o in (0, wall)])


def crate(lo, hi): return [(x, y, z) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]


def section(put, id, lo, hi, wall, along, mat='aluminium'):
    """A hollow box section, open at its ends: four plates."""
    a, b = [k for k in range(3) if k != along]
    for i, (k, o) in enumerate(((a, b), (b, a))):
        for s in (0, 1):
            p, q = list(lo), list(hi); p[k], q[k] = (hi[k] - wall, hi[k]) if s else (lo[k], lo[k] + wall)
            if i: p[o] += wall; q[o] -= wall
            put(f'{id}{i}{s}', mat, crate(p, q))


def stand(R, id, thing, at, yaw=0.0, lean=(0, 0), solids=None, part=None, tint=(1, 1, 1)):
    """As `fixed`, for a thing that leans: degrees about x and z."""
    q = qmul(qmul(quat('x', lean[0]), quat('z', lean[1])), quat('y', yaw)); M = qmat(q); o = A(at, float); R.__dict__.setdefault('drawn', []).append(dict(id=id, thing=thing, part=part, pos=o, quat=q, cut=None, tint=tint))
    if solids: solids(lambda k, mat, pts, **kw: R.hull(f'{id}_{k}', mat, A(pts, float) @ M.T + o, look=f't_{thing}', **kw))


# ---- what somebody stuck, wrote, spilled or drew on it: pictures painted here, in metres

class Canvas:
    """`x` right, `y` up. Layers of colour, roughness, metal and relief (millimetres), each laid on with a mask."""

    def __init__(self, w, h, k=1000, seed=1):
        self.w, self.h, self.k = w, h, k; self.s = (round(h * k), round(w * k)); self.r = np.random.default_rng(seed); self.c = np.zeros((*self.s, 3)); self.a = np.zeros(self.s); self.o = np.full(self.s, .5); self.m = np.zeros(self.s); self.z = np.zeros(self.s); self.Y, self.X = np.mgrid[:self.s[0], :self.s[1]]; self.X = (self.X + .5) / k; self.Y = h - (self.Y + .5) / k

    def noise(self, size=.05, beta=2.4, squash=(1, 1)):
        """Fractal noise, mean 0 and spread 1, its broadest features `size` metres."""
        h, w = self.s; fy, fx = np.fft.fftfreq(h, 1 / self.k)[:, None] * squash[1], np.fft.rfftfreq(w, 1 / self.k)[None] * squash[0]; f = np.fft.irfft2(np.fft.rfft2(self.r.standard_normal((h, w))) * (fx ** 2 + fy ** 2 + 1 / size ** 2) ** (-beta / 2), (h, w)); return (f - f.mean()) / f.std()

    def lay(self, mask, col=None, rough=None, metal=0.0, relief=0.0):
        m = np.clip(mask, 0, 1)
        if col is not None: a = self.a + m * (1 - self.a); f = np.where(a > 0, m / np.maximum(a, 1e-6), 0); self.c += (A(col) - self.c) * f[..., None]; self.a = a; self.o += ((.6 if rough is None else rough) - self.o) * f; self.m += (metal - self.m) * f
        self.z += relief * m; return m

    def rect(self, x0, y0, x1, y1, soft=.0008, turn=0.0, round=0.0):
        cx, cy, c, s = (x0 + x1) / 2, (y0 + y1) / 2, math.cos(math.radians(turn)), math.sin(math.radians(turn)); X, Y = self.X - cx, self.Y - cy; u, v = abs(X * c + Y * s) - abs(x1 - x0) / 2 + round, abs(Y * c - X * s) - abs(y1 - y0) / 2 + round; d = np.hypot(np.maximum(u, 0), np.maximum(v, 0)) + np.minimum(np.maximum(u, v), 0) - round; return np.clip(.5 - d / soft, 0, 1)

    def draw(self, f, over=2):
        """What `f(ImageDraw, to pixels)` draws in white, as a mask."""
        from PIL import Image, ImageDraw
        im = Image.new('L', (self.s[1] * over, self.s[0] * over)); g = self.k * over; f(ImageDraw.Draw(im), lambda x, y: (x * g, (self.h - y) * g)); return np.asarray(im.resize((self.s[1], self.s[0]), Image.Resampling.LANCZOS), float) / 255

    def text(self, x, y, s, size, font=None, anchor='mm'):
        """Letters whose capitals are `size` metres high."""
        from PIL import ImageFont
        ft = ImageFont.truetype(font or BOLD, max(4, int(size * self.k * 2 / .72))); return self.draw(lambda d, at: d.text(at(x, y), s, font=ft, fill=255, anchor=anchor))

    def line(self, pts, w): return self.draw(lambda d, at: d.line([at(*p) for p in pts], fill=255, width=max(1, int(w * self.k * 2)), joint='curve'))

    def scrawl(self, x, y, w, h, n=7, pen=.007):
        """A quick loop of marker pen that says nothing."""
        t = np.linspace(0, 1, 90); k = self.r.uniform(-1, 1, (4, n)); f = np.arange(1, n + 1); q = lambda a, b: (a[:, None] * np.sin(f[:, None] * t * 9 + b[:, None] * 9) / f[:, None] ** .6).sum(0); u, v = q(k[0], k[1]), q(k[2], k[3]); u = t * 1.3 + .22 * u; u = (u - u.min()) / np.ptp(u); v = (v - v.min()) / np.ptp(v); return self.line(np.stack([x + u * w, y + v * h], 1), pen)

    def rot(self):
        """A scrawl that runs up a narrow post."""
        o = Canvas(.62, self.w, self.k, 5); m = o.scrawl(.02, .008, .58, self.w - .016, pen=.006)[:, ::-1].T; out = np.zeros(self.s); a = int((self.h - 1.75) * self.k); w = min(m.shape[1], out.shape[1]); out[a:a + m.shape[0], :w] = m[:, :w]; return out

    def run(self, x, y, long, wide=.006, col=(.20, .08, .03), a=.7, rough=.8):
        """Something that ran down from a point: narrow, fading, never quite straight."""
        d = y - self.Y; wob = np.interp(self.Y[:, 0], np.linspace(y - long, y, 9), self.r.standard_normal(9).cumsum() * .0011)[:, None]; f = np.clip(d / .004, 0, 1) * np.clip(1 - d / long, 0, 1) ** .7; g = np.exp(-((self.X - x - wob) / (wide * (.35 + .4 * np.clip(d / long, 0, 1)))) ** 2); return self.lay(f * g * a, col, rough)

    def sticker(self, x, y, w, h, left=.5, col=(.55, .53, .48), turn=0.0):
        """A paper sticker somebody has scratched at: `left` of it is still there, and the glue holds dirt."""
        n = self.noise(.06, 3.0) + .55 * self.noise(.015, 2.0, (.25, 1.6)); r = self.rect(x, y, x + w, y + h, turn=turn); cut = np.quantile(n[r > .5], 1 - left) if (r > .5).any() else 9; self.lay(r * np.clip(.30 + .16 * n, 0, .7), (.085, .080, .068), .85); m = r * np.clip((n - cut) * 6, 0, 1); shade = np.clip(.62 + .16 * self.noise(.05, 2.2, (1, .5)), .25, .95)[..., None]; self.lay(m * .93, A(col) * shade, .8, relief=.12); return m


ROBOTO = FONT; BOLD = next((p for p in ('/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf', FONT) if os.path.exists(p)), FONT)


def lay(l, c, u, v, on=1.0, col=True):
    """Puts a canvas on a look, `u` and `v` in its metres."""
    import bpy
    def tex(R, G, B): a = np.dstack([R, G, B, np.ones(c.s)])[::-1].astype(np.float32); i = bpy.data.images.new('canvas', c.s[1], c.s[0], float_buffer=True, alpha=True); i.colorspace_settings.name = 'Non-Color'; i.pixels.foreach_set(a.ravel()); return l.N('ShaderNodeTexImage', at, image=i, extension='CLIP', out=0)
    at = l.N('ShaderNodeCombineXYZ', l.m2('DIVIDE', u, c.w), l.m2('DIVIDE', v, c.h), 0.0); s = l.N('ShaderNodeSeparateColor', tex(c.a, c.o, c.m), out=None); f = l.mul(s.outputs[0], on)
    if col: l.over(f, tex(*c.c.transpose(2, 0, 1)), s.outputs[1], s.outputs[2])
    if c.z.any(): l.high = l.m2('ADD', l.high, l.mul(l.N('ShaderNodeSeparateColor', tex(c.z, c.z, c.z), out=0), on, .001))
    return f


def facing(l, k, sign=1, a=.6): return l.ramp(l.mul(l.N('ShaderNodeSeparateXYZ', l.g.outputs['True Normal'], out={'x': 0, 'y': 2, 'z': 1}[k]), -sign if k == 'z' else sign), a, a + .1)
def zee(l): return l.mul(l.axis('z'), -1.0)
def angle(l, r=1.0): return l.mul(l.m2('MODULO', l.m2('ADD', l.m2('ARCTAN2', zee(l), l.axis('x')), 2 * T), T), r)


# ---- paint

def lower(l, d):
    """The same patterns, `d` metres higher up: what is there runs down to here."""
    l.co = l.N.vec('ADD', l.co, (0, 0, d))


def flakes(l, size=.05, seed=0.0): return l.m2('ADD', l.mul(l.noise(size, 10, .70, seed=seed), .62), l.mul(l.noise(size * 6, 5, .6, seed=seed + 2), .38))


def coats(l, col, rough=.42, bias=0.0, at=.60, step=.025, under=(.20, .205, .20), base='rust', seed=0.0, size=.05, thick=.0003, fade=.12, runs=.6):
    """Paint in coats: where the field passes `at` the top one is off and the undercoat shows, a little further in the metal itself, and rust has run down from there."""
    F = l.m2('ADD', flakes(l, size, seed), bias); off, bare = l.ramp(F, at, at + .008), l.ramp(F, at + step, at + step + .008); l.off, l.bare = off, bare
    var = l.lerp(1 - fade, 1 + fade, l.noise(.5, 6, .6, seed=seed + 5)); c = l.N.vec('SCALE', col); c.node.inputs[0].default_value = col; l.N.t.links.new(var, c.node.inputs['Scale']); l.col, l.metal, l.rough = c, 0.0, l.lerp(rough - .06, rough + .22, l.noise(.10, 8, .66, seed=seed + 6)); l.high = l.m2('ADD', l.mul(l.inv(off), thick), l.mul(l.inv(bare), thick * .7)); l.high = l.m2('ADD', l.high, l.mul(l.noise(.012, 3, .5), .00012))
    if base == 'rust' and runs:
        keep = l.co; m = 0.0
        for d in (.012, .03, .055, .09): lower(l, d); G = l.m2('ADD', flakes(l, size, seed), bias); m = l.max(m, l.mul(l.ramp(G, at + step, at + step + .01), 1 - d / .12)); l.co = keep
        l.over(l.mul(m, l.ramp(l.noise(.010, 5, .6, (1, .03, 1), seed=seed + 8), .42, .62), runs), (.115, .048, .021), .8)
    if under: l.over(off, under, .62)
    if base == 'rust': l.rust(bare, .0004, seed)
    else: l.over(bare, *base)
    return l


ZINC = ((.36, .37, .375), .50, .55); ALU = ((.60, .60, .60), .38, .92)
def aside(l, dx): l.co = l.N.vec('ADD', l.co, (-dx, 0, 0)); return l        # for parts that are shaped and painted a few metres off, so that they do not shade each other
def back_home(**dx): return lambda g: {k: moved(c, at=(-dx.get(k, 0), 0, 0)) for k, c in g.items()}


def streaks(l, id, metres, f=1.0, col=(.05, .045, .038), rough=.85, a=.12, b=.6, top=None):
    """Dirt run down with the rain, from a scan `metres` square. From the edge at `top` if there is one, else all the way, two of them overlapping so that no seam shows."""
    keep = l.co; y = l.axis('y')
    def at(up, side=0.0): l.co = l.N.vec('ADD', keep, (side, side, up)); s = l.ac(id, metres, 'Opacity'); l.co = keep; return s
    if top is not None: s = l.mul(at(metres - top), l.ramp(y, top - metres, top - metres + .01), l.ramp(y, top + .001, top))
    else: w = l.m2('ABSOLUTE', l.m2('SUBTRACT', l.mul(l.m2('FRACT', l.m2('DIVIDE', y, metres)), 2.0), 1.0)); s = l.lerp(at(0.0), at(metres / 2, .37), w)
    return l.over(l.mul(l.ramp(s, a, b), f), col, rough)


def splash(l, h=.25, amount=.7, col=(.115, .100, .080)):
    """What the rain throws up from the pavement: thick at the foot, thinning out."""
    return l.over(l.mul(l.ramp(l.m2('ADD', l.inv(l.height(0.0, h)), l.m2('SUBTRACT', l.mul(l.noise(.03, 9, .72, seed=4), .9), .45)), .30, .95), amount), col, .9, 0.0)


# ---- bollards

FLUTES = 14
def bollard():
    th = Thing('bollard', 600); prof = [(.098, 0), (.098, .034), (.080, .054), (.071, .10), (.066, .443), (.0775, .463), (.0775, .479), (.061, .500), (.054, .803), (.0645, .820), (.055, .848), (.0695, .880), (.0665, .912), (.0555, .943), (.030, .963), (0, .968)]
    fine = [(.098, 0), (.0985, .026), (.096, .036), (.088, .040), (.083, .046), (.081, .056), (.077, .068), (.0725, .082), (.0715, .10), *[(.0713 - .0053 * (y - .10) / .345, y) for y in np.linspace(.108, .440, 34)], (.0665, .444), (.070, .448), (.0755, .456), (.0775, .466), (.0775, .476), (.075, .486), (.069, .493), (.0625, .497), (.0608, .505), (.0572, .66), (.0540, .800), (.0555, .804), (.0620, .809), (.0645, .817), (.0640, .826), (.0600, .833), (.0555, .837), (.0548, .852), (.0560, .862), (.0630, .869), (.0685, .876), (.0700, .886), (.0695, .897), (.0665, .900), (.0660, .905), (.0650, .920), (.0600, .934), (.0510, .948), (.0390, .958), (.0240, .964), (.0100, .9668), (0, .9675)]
    def flute(t, y): e = np.clip(np.minimum(y - .125, .425 - y) / .016, 0, 1); return -.0062 * np.sqrt(np.clip(1 - (1 - e) ** 2, 0, 1)) * np.clip(np.cos(t * FLUTES) * 1.25 + .25, 0, 1) ** .5
    turned(th, 'iron', prof, 16, where='low'); turned(th, 'iron', fine, FLUTES * 12, flute, where='high'); return th


def iron(l, white=True):
    top = l.height(.86, .96); knee = l.mul(l.height(.40, .47), l.inv(l.height(.60, .72))); foot = l.inv(l.height(.0, .10)); bias = l.m2('ADD', l.mul(l.edge(.008, .02, .30), .105), l.m2('ADD', l.mul(knee, .030), l.m2('ADD', l.mul(top, .022), l.mul(foot, .100)))); coats(l, (.0150, .0158, .0172), .30, bias, .605, .014, under=(.125, .132, .133), fade=.10, runs=.9, size=.035)
    l.high = l.m2('ADD', l.high, l.m2('ADD', l.mul(l.noise(.007, 4, .6, seed=31), .00035), l.mul(l.noise(.05, 3, .5, seed=33), .0008)))
    if white: y = l.axis('y'); w = l.m2('ADD', y, l.mul(l.m2('SUBTRACT', l.noise(.05, 4), .5), .008)); band = l.mul(l.ramp(w, .700, .703), l.ramp(w, .772, .769)); l.over(l.mul(band, l.ramp(l.m2('SUBTRACT', flakes(l, .03, 40), l.mul(l.off, .5)), .455, .475)), l.mix((.33, .32, .29), (.185, .17, .145), l.ramp(l.noise(.05, 8, .75, (1, .3, 1), seed=42), .40, .60)), .6); l.high = l.m2('ADD', l.high, l.mul(band, .0002))
    l.over(l.mul(l.ramp(l.ac('Scratches004', .30, 'Opacity'), .10, .45), l.mul(knee, l.ramp(l.noise(.12, 4, seed=14), .46, .60)), .7), (.24, .24, .235), .6)
    streaks(l, 'Leaking001', .9, .16, (.075, .070, .060)); c = Canvas(T * .07, .968, 1100, 5)
    for x, y, a in ((.05, .441, .5), (.30, .441, .6), (.19, .800, .35)): c.run(x, y, c.r.uniform(.08, .16), .007, a=a)
    n = c.noise(.03, 2.2); c.lay(np.clip(1 - abs(c.X - .36) / (.03 + .02 * n), 0, 1) * np.clip((.27 + .03 * n - c.Y) / .05, 0, 1) * .55, (.16, .145, .11), .55); c.sticker(.10, .56, .055, .085, .35, turn=3); lay(l, c, angle(l, .07), l.axis('y')); l.grime(.35, (.060, .052, .042), .05); splash(l, .16, .5, (.085, .074, .060)); l.dust(.12); l.round = .003


def bollard_solids(put):
    for k, r in dict(foot=((.096, 0), (.096, .036), (.070, .10)), low=((.070, .10), (.066, .455)), collar=((.075, .455), (.075, .490)), shaft=((.061, .490), (.053, .815)), neck=((.062, .810), (.062, .836)), head=((.054, .840), (.068, .884), (.064, .925), (.038, .958))).items(): put(k, 'steel', [(q * 1.02 * math.cos(a), y, q * 1.02 * math.sin(a)) for q, y in r for a in np.arange(8) * T / 8])


# ---- lamp columns, and the two posts

GREEN = (.030, .040, .036)
def lamp():
    th = Thing('lamp', 460); turned(th, 'base', [(.070, 0), (.070, 1.20), (.0445, 1.275), (.0445, 1.30)], 14); turned(th, 'shaft', [(.0445, 1.30), (.0445, 2.55)], 12); turned(th, 'shaft', [(.0445, 2.55), (.0445, 5.44)], 12, weight=.45); turned(th, 'shaft', [(.054, 5.44), (.054, 5.64), (.040, 5.665), (0, 5.672)], 10, weight=.45)
    for w, q, n, f in (('low', [(.128, 0), (.100, .011), (.0695, .020)], 14, None), ('high', [(.128, -.002), (.122, .005), (.100, .012), (.080, .017), (.0695, .021)], 42, lambda t, y: (.012 * np.sin(3 * t + 1) + .006 * np.sin(7 * t)) * (y < .01))): turned(th, 'mortar', q, n, f, where=w)
    t = np.linspace(0, 1, 6); arm = np.stack([-.03 - .80 * t, 5.52 + .30 * t ** .75, 0 * t], 1); th.tube('shaft', arm, .027, 8, caps=False, weight=.45)
    o = [(-.74, .055), (-.92, .125), (-1.26, .125), (-1.34, .085)]; o = o + [(x, -z) for x, z in o[::-1]]; hi, lo = (lambda x: 5.875 + .02 * (x + .74) / -.6 - .035 * max(0, -x - .95)), (lambda x: 5.795 + .035 * (-x - .74) / .6)
    loft(th, 'head', [[(x, lo(x), z) for x, z in o], [(x, hi(x), z) for x, z in o]], weight=.5); th.poly('head', [(x, hi(x), z) for x, z in o], (0, 1, 0), weight=.4); th.poly('lens', [(x, lo(x), z) for x, z in o], (0, -1, 0), weight=.6)
    for i in range(9): th.box('head', (.30, .012, .004), (-1.10, 5.878, -.09 + i * .0225), where='high')
    for y in (1.62, 1.665, 2.31): th.tube('tie', [(.0455 * math.cos(a), y + .004 * math.sin(a), .0455 * math.sin(a)) for a in np.linspace(0, T, 25)], .0017, 6, where='high', caps=False); th.box('tie', (.008, .007, .006), (.0475, y, .004), where='high')
    for i in range(3): P, N, F, U = arc(.0475, 2.02, 2.16, -.85, .85, 5); th.add(f'no{i}', P, N, F, U, part=f'no{i}', at=(3 * i + 3, 0, 0), weight=1.3)
    P, N, F, U = arc(.0485, 1.33, 1.63, -2.05, 2.05, 9); th.add('lost', P, N, F, U, part='lost', at=(12, 0, 0), weight=1.2); return th


def column(l, base=True):
    foot = l.inv(l.height(.0, .16)); coats(l, GREEN, .50, l.m2('ADD', l.mul(foot, .10), l.m2('ADD', l.mul(l.edge(.01), .06), l.mul(l.ramp(l.noise(.35, 3, .5, seed=61), .50, .66), .035))), .620, .016, under=(.125, .135, .13), size=.04, base='rust' if base else ZINC, runs=.7 if base else 0, seed=3)
    streaks(l, 'Leaking003', 1.3, .28, (.10, .10, .088)); W = T * .06; c = Canvas(W, 2.5, 900, 7); X = 0.0
    for x in (0, W): m = c.rect(x - .052, .42, x + .052, .98, round=.012, soft=.0012); e = c.rect(x - .054, .418, x + .054, .982, round=.014, soft=.0012); c.lay(np.clip(e - m, 0, 1), (.006, .006, .006), .9, relief=-2.2); c.lay(m, relief=.8)
    for y in (.50, .90): d = np.hypot(c.X, c.Y - y); c.lay(np.clip((.0125 - d) / .001, 0, 1), (.10, .09, .08), .5, .6, relief=-1.5); c.lay(np.clip((.007 - d) / .001, 0, 1), (.015, .013, .012), .9, relief=1.2); c.run(.002, y - .012, .12, .006, a=.65)
    if base: c.sticker(.13, .86, .075, .105, .30, turn=-2); c.sticker(.235, .70, .10, .15, .16, (.50, .47, .40)); c.sticker(.26, 1.02, .06, .06, .55, (.42, .14, .10)); c.lay(c.scrawl(.12, .55, .13, .09, pen=.006) * .85, (.35, .355, .36), .35)
    n = c.noise(.02, 2.2); c.lay(np.clip(1 - abs(c.X - .17) / (.045 + .012 * n), 0, 1) * np.clip((.36 + .04 * n - c.Y) / .06, 0, 1) * .6, (.15, .135, .10), .5)
    if not base:
        c.sticker(.05, 1.92, .11, .16, .22, (.52, .50, .45), 2); c.sticker(.20, 1.40, .08, .11, .40, (.10, .20, .30)); c.sticker(.22, 1.68, .09, .06, .6)
        for y in (1.385, 1.60): c.lay(c.rect(.0, y, W, y + .018, soft=.002) * np.clip(.75 + .4 * c.noise(.03), 0, 1) * np.where(c.X > .30, .0, 1), (.26, .23, .17), .4, relief=.1)
    lay(l, c, angle(l, .06), l.axis('y')); l.grime(.45, (.060, .055, .045), .05); splash(l, .32, .8); l.dust(.25); l.round = .003


def lantern(l): coats(l, (.27, .28, .28), .5, base=ALU, under=None, at=.72); l.grime(.7, (.07, .068, .058), .05); streaks(l, 'Leaking001', .5, .3); l.over(l.mul(l.up(.5, .9), l.ramp(l.noise(.08, 7, .7), .40, .65), .6), (.09, .10, .07), .9); l.round = .006


def lens(l):
    lantern(l); x, z = l.axis('x'), l.m2('ABSOLUTE', l.axis('z')); on = l.mul(l.ramp(x, -1.24, -1.237), l.ramp(x, -.903, -.907), l.ramp(z, .100, .098)); l.over(on, (.030, .032, .034), .12); g = lambda v, p: l.m2('ABSOLUTE', l.m2('SUBTRACT', l.m2('FRACT', l.m2('DIVIDE', v, p)), .5)); d = l.m2('SQRT', l.m2('ADD', l.m2('POWER', g(l.m2('ADD', x, 2.0), .040), 2.0), l.m2('POWER', g(l.m2('ADD', l.axis('z'), 2.0), .040), 2.0))); l.over(l.mul(on, l.ramp(d, .25, .20)), (.45, .38, .16), .3)


def number(k):
    def f(l):
        aside(l, 3 * k + 3); c = Canvas(.10, .16, 1600, 30 + k); c.lay(c.rect(.0, .0, .1, .16), (.38, .375, .34), .45); c.lay(c.text(.050, .083, ('41', '42', '43')[k], .058, ROBOTO), (.018, .018, .018), .5); n = c.noise(.03, 2.3)
        c.lay(np.clip((n - 1.15 - .3 * k) * 5, 0, 1), (.16, .16, .15), .6); c.lay(np.clip(.25 + .22 * n, 0, .6), (.13, .115, .085), .8); [c.run(c.r.uniform(.02, .08), .145, .10, .006, (.10, .085, .06), .5) for _ in range(3)]; l.rough = .5; lay(l, c, l.m2('SUBTRACT', .050, l.mul(l.m2('ARCTAN2', zee(l), l.axis('x')), .0475)), l.m2('SUBTRACT', l.axis('y'), 2.01)); l.round = .001
    return f


def lost(l):
    aside(l, 12); c = Canvas(.21, .31, 1500, 21); c.lay(np.ones(c.s), (.52, .51, .47), .28); c.lay(c.text(.105, .262, 'LOST', .026), (.055, .05, .06), .3); c.lay(c.rect(.03, .085, .18, .225), (.30, .285, .25), .3); n = c.noise(.05, 2.6)
    q = np.hypot((c.X - .10) / .043, (c.Y - .135) / .040); q = np.minimum(q, np.hypot((c.X - .118) / .025, (c.Y - .185) / .022)); q = np.minimum(q, np.hypot((c.X - .101) / .008, (c.Y - .203) / .012)); q = np.minimum(q, np.hypot((c.X - .134) / .008, (c.Y - .203) / .012)); c.lay(np.clip((1.08 + .07 * n - q) * 7, 0, 1) * c.rect(.03, .085, .18, .225), (.085, .072, .062), .3)
    for i, w in enumerate((.14, .12, .15)): c.lay(c.rect(.105 - w / 2, .064 - i * .016, .105 + w / 2, .070 - i * .016) * (c.noise(.012, 1.6, (1, .1)) > -.4), (.10, .095, .10), .3)
    c.lay(np.clip(.5 * (c.Y - .20) / .1 + .3 * n, 0, .55), (.40, .30, .24), .3); c.lay(np.clip(1.4 - np.minimum(np.minimum(c.X, c.w - c.X), np.minimum(c.Y, c.h - c.Y)) / .006, 0, 1) * .35, (.22, .20, .16), .5)
    for y in (.045, .285): c.lay(c.rect(0, y, .21, y + .006), (.05, .05, .05), .3)
    l.rough = .3; lay(l, c, l.m2('SUBTRACT', .105, l.mul(l.m2('ARCTAN2', zee(l), l.axis('x')), .0512)), l.m2('SUBTRACT', l.axis('y'), 1.325)); l.high = l.m2('ADD', l.high, l.mul(l.noise(.07, 3, .5), .004)); l.grime(.3, dist=.02); l.round = .001


def lamp_solids(put):
    ring(put, 'base', .070, 0, 1.22, .005); ring(put, 'pole', .0445, 1.22, 5.45, .004); k = lambda p, r: [(p[0] + r * math.cos(a) * .4, p[1] + r * math.sin(a), r * math.cos(a)) for a in np.arange(6) * T / 6]
    put('sleeve', 'steel', [(.053 * math.cos(a), y, .053 * math.sin(a)) for a in np.arange(8) * T / 8 for y in (5.45, 5.66)]); a = lambda t: (-.03 - .80 * t, 5.52 + .30 * t ** .75); put('arm0', 'steel', k(a(0), .027) + k(a(.4), .027)); put('arm1', 'steel', k(a(.4), .027) + k(a(1), .027))
    o = [(-.74, .055), (-.92, .125), (-1.26, .125), (-1.34, .085)]; o = o + [(x, -z) for x, z in o]
    for n, y in (('under', 5.813), ('top', 5.872)): put('head_' + n, 'aluminium', [(x, y + d, z) for x, z in o for d in (0, .004)])


def signs():
    """The bus stop and the parking plate: one kind of post, and what hangs on each."""
    th = Thing('signs', 520); H = 2.60; turned(th, 'post', [(.105, 0), (.062, .014), (.0335, .022)], 10, where='low', part='post'); turned(th, 'mortar', [(.105, -.002), (.098, .006), (.062, .014), (.042, .019), (.0300, .023)], 40, lambda t, y: .012 * np.sin(3 * t + 1) * (y < .01) + .006 * np.sin(7 * t) * (y < .01), where='high')
    turned(th, 'post', [(.0302, .018), (.0302, 1.30)], 10, part='post'); turned(th, 'post', [(.0302, 1.30), (.0302, H - .01)], 10, part='post'); turned(th, 'cap', [(.0325, H - .035), (.0325, H - .006), (.022, H + .008), (0, H + .012)], 10, part='post')
    x0, x1, y0, y1 = .045, .475, 2.09, 2.55; th.box('flag', (x1 - x0, y1 - y0, .010), ((x0 + x1) / 2 + 3, (y0 + y1) / 2, 0), part='flag'); w, h = .27, .40; th.box('plate', (w, h, .006), (6, 2.32, .046), part='plate', fw={(2, 1): 1.5, (2, -1): .7})
    for y in (2.16, 2.48):
        th.box('zinc', (.030, .030, .050), (3.036, y, 0), part='flag', same='fclip'); th.box('zinc', (.090, .028, .076), (6, y, .005), part='plate', same='pclip', skip=((2, 1),))
    return th


GREY = (.170, .176, .178)
def post(l):
    coats(l, GREY, .45, l.mul(l.inv(l.height(.0, .12)), .09), .635, .015, under=None, base=ZINC, seed=11); W = T * .0302; c = Canvas(W, 2.6, 900, 17)
    c.sticker(.02, 1.42, .06, .085, .4); c.sticker(.10, 1.20, .055, .055, .25, (.12, .22, .30)); c.sticker(.09, 1.62, .07, .10, .15); [c.run(c.r.uniform(.01, .18), 2.05, c.r.uniform(.2, .5), .005, (.09, .08, .065), .45) for _ in range(5)]
    for y in (1.05, 1.085): c.lay(c.rect(0, y, W, y + .005), (.012, .012, .012), .4, relief=.9)
    c.lay(np.clip((.13 + .035 * c.noise(.03, 2.2) - c.Y) / .02, 0, 1) * .8, (.105, .05, .026), .85); lay(l, c, angle(l, .0302), l.axis('y')); streaks(l, 'Leaking003', .9, .3); l.grime(.4, dist=.04); splash(l, .25, .75); l.dust(.2); l.round = .002


def white_metal(l, W, H, x, y, c, on):
    """An enamelled aluminium plate with what is printed on it."""
    coats(l, (.30, .305, .30), .5, under=None, base=ALU, at=.74); lay(l, c, x, y, on); streaks(l, 'Leaking001', .55, .30, (.085, .08, .065), a=.2); l.grime(.35, (.09, .085, .07), .03); l.over(l.mul(l.inv(facing(l, 'y', 1, .8)), l.ramp(l.noise(.03, 8, .7, seed=6), .56, .70), .35), (.115, .125, .085), .9); l.round = .002


def flag(l):
    aside(l, 3); W, H = .43, .46; c = Canvas(W, H, 1400, 9); n = c.noise(.05, 2.3); BLUE = (.018, .055, .19); WHITE = (.50, .50, .475); m = c.rect(.004, .004, W - .004, H - .004, round=.018); c.lay(m, WHITE, .35); c.lay(c.rect(.016, .125, W - .016, H - .016, round=.012), BLUE, .35); cx = W / 2; R = lambda x0, y0, x1, y1, r=0: c.rect(cx + x0, y0, cx + x1, y1, round=r)
    c.lay(R(-.085, .175, .085, .405, .022), WHITE, .35); c.lay(R(-.068, .275, .068, .355, .008), BLUE, .35); c.lay(R(-.045, .370, .045, .388, .004), BLUE, .35); c.lay(R(-.004, .275, .004, .355), WHITE, .35)
    for s in (-1, 1): c.lay(np.clip((.0125 - np.hypot(c.X - cx - s * .055, c.Y - .222)) / .001, 0, 1), BLUE, .35); c.lay(R(s * .05 - .016, .152, s * .05 + .016, .185, .004), WHITE, .35); c.lay(R(s * .098 - .006, .30, s * .098 + .006, .35, .004), WHITE, .35)
    c.lay(c.text(cx, .070, 'Bus Stop', .050), (.03, .03, .032), .35); e = np.minimum(np.minimum(c.X, W - c.X), np.minimum(c.Y, H - c.Y)); c.lay(np.clip((c.noise(.02, 2.0) + 1.2 * np.exp(-e / .02) + .5 * n - 2.6) * 5, 0, 1) * m, (.40, .40, .39), .5, .6); c.sticker(.30, .14, .07, .05, .35, turn=8); c.lay(np.clip(.10 + .10 * n, 0, .4) * m, (.20, .19, .16), .7)
    back = facing(l, 'z', -1); x = l.m2('SUBTRACT', l.axis('x'), .045); u = l.m2('ADD', l.mul(l.inv(back), x), l.mul(back, l.m2('SUBTRACT', W, x))); white_metal(l, W, H, u, l.m2('SUBTRACT', l.axis('y'), 2.09), c, l.m2('ADD', facing(l, 'z', 1), back))


def plate(l):
    aside(l, 6); W, H = .27, .40; c = Canvas(W, H, 1800, 13); YEL, BLACK = (.60, .40, .035), (.022, .021, .020); m = c.rect(.003, .003, W - .003, H - .003, round=.014); c.lay(m, (.50, .50, .47), .35); c.lay(c.rect(.009, .172, W - .009, H - .009, round=.009), YEL, .35); cx = W / 2
    d = np.hypot(c.X - cx, c.Y - .312); s = lambda r: np.clip((r - d) / .0007, 0, 1); c.lay(s(.064), (.36, .020, .018), .35); c.lay(s(.0515), (.020, .060, .22), .35); u = abs((c.X - cx) + (c.Y - .312)) / math.sqrt(2); c.lay(np.clip((.0062 - u) / .0007, 0, 1) * s(.053), (.36, .020, .018), .35)
    c.lay(c.text(cx, .208, 'At any time', .0235), BLACK, .35)
    for i, t in enumerate(('No loading', 'at any time')): c.lay(c.text(cx, .119 - i * .050, t, .0245), BLACK, .35)
    c.lay(np.clip(m - c.rect(.007, .007, W - .007, H - .007, round=.010), 0, 1), BLACK, .35); n = c.noise(.05, 2.3); e = np.minimum(np.minimum(c.X, W - c.X), np.minimum(c.Y, H - c.Y)); c.lay(np.clip((c.noise(.02, 2.0) + 1.2 * np.exp(-e / .015) + .5 * n - 2.7) * 5, 0, 1) * m, (.40, .40, .39), .5, .6); c.lay(np.clip(.12 + .10 * n, 0, .4) * m, (.21, .20, .165), .7)
    for x, y in ((cx, .36), (cx, .04)): e = np.hypot(c.X - x, c.Y - y); c.lay(np.clip((.0065 - e) / .0008, 0, 1), (.30, .29, .27), .5, .7, relief=.8); c.run(x + .002, y - .006, .06, .006, (.13, .07, .035), .5)
    c.sticker(.155, .015, .075, .04, .45, (.45, .44, .42), -5); white_metal(l, W, H, l.m2('ADD', l.axis('x'), W / 2), l.m2('SUBTRACT', l.axis('y'), 2.12), c, facing(l, 'z', 1))


def zinc(l): l.over(1.0, ZINC[0], .5, .55); l.over(l.ramp(l.noise(.02, 6, .7), .45, .62), (.24, .245, .245), .62, .4); l.rust(l.ramp(l.noise(.03, 9, .72, seed=5), .64, .68)); l.grime(.6, dist=.03); l.round = .002
def mortar(l): l.over(1.0, (.19, .18, .165), .93); l.over(l.ramp(l.noise(.02, 9, .75), .40, .65), (.105, .098, .088), .95); l.high = l.mul(l.noise(.012, 8, .7), .004); l.grime(.8, dist=.05); l.round = .003
def cap(l): l.over(1.0, (.022, .023, .024), .55); l.over(l.ramp(l.noise(.03, 8, .7), .45, .65), (.09, .088, .08), .8); l.grime(.4, dist=.03); l.round = .004


def post_solids(put): ring(put, 'post', .0302, 0, 2.60, .0035)
def flag_solids(put): post_solids(put); put('flag', 'aluminium', crate((.045, 2.09, -.002), (.475, 2.55, .002)))
def plate_solids(put): post_solids(put); put('plate', 'aluminium', crate((-.135, 2.12, .050), (.135, 2.52, .053)))


# ---- the bus shelter: x along it, z towards the road

PX, TOP, PANEL = (-1.64, 0.0, 1.64), 2.36, .80        # its posts, how high they are, and how far out the glass at its end goes
roof = lambda z: 2.40 + .13 * (1 - ((z - .67) / .77) ** 2)
RZ = np.linspace(-.10, 1.44, 8); SLATS = [(.150 + .098 * i, .578 + .010 * i) for i in range(3)]


def grid(th, look, P, out, **kw):
    """A sheet through rows of points, smooth, its front towards `out`."""
    P = A(P, float); m, n = P.shape[:2]; N = norm(np.cross(np.gradient(P, axis=0), np.gradient(P, axis=1))).reshape(-1, 3); N *= np.sign(N @ A(out, float))[:, None]; s = lambda a, ax: np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(a, axis=ax), axis=-1).mean(1 - ax))]); U = np.stack(np.meshgrid(s(P, 0), s(P, 1), indexing='ij'), -1).reshape(-1, 2); P = P.reshape(-1, 3)
    i = (np.arange(m - 1)[:, None] * n + np.arange(n - 1)).ravel(); F = np.concatenate([np.stack([i, i + n, i + n + 1], 1), np.stack([i, i + n + 1, i + 1], 1)]); bad = (np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]) * N[F[:, 0]]).sum(1) < 0; F[bad] = F[bad][:, ::-1]; return th.add(look, P, N, F, U, **kw)


def shelter():
    th = Thing('shelter', 960); L = 1.735; k = lambda y, x=0: [(x, y(z), z) for z in RZ]
    for x in PX: th.box('frame', (.060, TOP, .080), (x, TOP / 2, 0), skip=((1, 1), (1, -1)), same='post')
    th.box('frame', (.050, roof(PANEL) - .05, .050), (PX[2], (roof(PANEL) - .05) / 2, PANEL), skip=((1, 1), (1, -1)), same='slim')
    for x, z, w, d in [(x, 0, .100, .120) for x in PX] + [(PX[2], PANEL, .09, .09)]: th.box('shoe', (w, .045, d), (x, .0225, z), skip=((1, -1),), same='shoe' if w > .09 else 'shoe2')
    az = np.linspace(-.04, 1.39, 6); deep = lambda z: .125 - .075 * (z + .04) / 1.43
    for x in PX:
        for s in (-1, 1): grid(th, 'frame', [[(x + s * .025, roof(z) - .001, z) for z in az], [(x + s * .025, roof(z) - deep(z), z) for z in az]], (s, 0, 0), same='arm', flip=s < 0)
        grid(th, 'frame', [[(x + s * .025, roof(z) - deep(z), z) for z in az] for s in (-1, 1)], (0, -1, 0), same='armfoot')
    grid(th, 'roof', [k(lambda z: roof(z) + .010, x) for x in (-L, L)], (0, 1, 0), weight=.28); grid(th, 'under', [k(roof, x) for x in (-L, L)], (0, -1, 0), weight=.42)
    for s in (-1, 1): e = [(s * (L - .035), -.020), (s * (L + .006), -.020), (s * (L + .006), .022), (s * (L - .030), .022)]; [grid(th, 'frame', [k(lambda z: roof(z) + a[1], a[0]), k(lambda z: roof(z) + b[1], b[0])], o, same=f'trim{i}', flip=s < 0, weight=.5) for i, (a, b, o) in enumerate(zip(e, e[1:], ((0, -1, 0), (s, 0, 0), (0, 1, 0))))]
    th.box('frame', (2 * L + .012, .062, .050), (0, 2.392, 1.455), weight=.5); th.box('frame', (2 * L + .012, .080, .075), (0, 2.385, -.125), weight=.45)
    for x in (-.82, .82): th.box('frame', (1.58, .055, .040), (x, 2.285, 0), skip=((0, 1), (0, -1)), same='rail', weight=.6)
    for y in (.52, 1.86):
        for x, s in ((PX[0], 1), (0, -1), (0, 1), (PX[2], -1)): th.box('clamp', (.046, .058, .028), (x + s * .053, y, 0), skip=((0, -s),), same='clamp', flip=s < 0)
        for z, s in ((0.040, 1), (PANEL - .025, -1)): th.box('clamp', (.028, .058, .046), (PX[2], y, z + s * .023), skip=((2, -s),), same='clampz', flip=s < 0)
    th.box('frame', (1.70, .050, .040), (.82, .500, .060), same='seatrail', weight=.8)
    for x in (.30, 1.36): th.slab('frame', [(x + .02, .475, .08), (x + .02, .520, .08), (x + .02, .572, .385), (x + .02, .552, .385)], .040, same='bracket', fw=(1, 1, 1))
    for i, (z, y) in enumerate(SLATS): th.box('slat', (1.60, .028, .088), (.83, y, z), q=quat('x', -5.8), weight=1.0, fw={(1, -1): .4})
    th.box('case', (.46, .68, .050), (0, 1.44, .066), fw={(2, 1): 1.25, (2, -1): .3})
    # only in the fine one: heads of bolts, the lip of the case, grooves for the seal
    for x in PX:
        for y in (.47, 1.34, 1.54): th.tube('clamp', [(x, y, .080), (x, y, .087)], .008, 6, where='high')
    for y in (.52, 1.86):
        for x, s in ((PX[0], 1), (0, -1), (0, 1), (PX[2], -1)): th.tube('steel', [(x + s * .054, y, .013), (x + s * .054, y, .0175)], .0085, 16, where='high'); th.tube('steel', [(x + s * .054, y, -.013), (x + s * .054, y, -.0175)], .0085, 16, where='high')
    for x in (-.217, .217): th.box('case', (.026, .68, .007), (x, 1.44, .0925), where='high')
    for y in (1.113, 1.767): th.box('case', (.46, .026, .007), (0, y, .0925), where='high')
    return th


def frame(l, tag=True):
    coats(l, (.0215, .0235, .0265), .36, l.m2('ADD', l.mul(l.edge(.007), .06), l.mul(l.inv(l.height(.0, .3)), .05)), .64, .02, under=None, base=ALU, seed=6, size=.035); l.over(l.mul(l.ramp(l.ac('Scratches004', .5, 'Opacity'), .12, .5), l.ramp(l.noise(.25, 5, seed=3), .50, .62), .6), (.30, .30, .30), .5)
    if tag:
        c = Canvas(.06, 2.36, 900, 3); c.lay(c.rot() * .9, (.42, .43, .44), .3); c.sticker(.004, 1.02, .05, .075, .35); c.sticker(.01, 1.62, .045, .045, .5, (.10, .22, .13)); lay(l, c, l.m2('ADD', l.axis('x'), .03 + PX[2]), l.axis('y'), facing(l, 'z', 1))
    streaks(l, 'Leaking003', .75, .22, (.10, .096, .082)); l.grime(.35, (.055, .050, .041), .05); splash(l, .25, .55, (.085, .076, .062)); l.over(l.mul(l.up(.6, .95), l.ramp(l.noise(.06, 8, .7), .35, .6), .7), (.085, .092, .062), .93); l.round = .003


def roofing(l): l.over(1.0, (.26, .27, .27), .5); l.over(l.ramp(l.noise(.35, 9, .72, (.6, 1, 1)), .36, .66), (.105, .108, .088), .9); l.over(l.ramp(l.noise(.05, 9, .75, seed=3), .56, .66), (.055, .066, .034), .95); l.high = l.mul(l.ramp(l.noise(.05, 9, .75, seed=3), .56, .7), .004); l.round = .002
def ceiling(l):
    l.over(1.0, (.42, .425, .41), .45); z = zee(l); rim = l.max(l.ramp(z, .18, -.10), l.max(l.ramp(z, 1.20, 1.44), l.ramp(l.m2('ABSOLUTE', l.m2('SUBTRACT', l.m2('FRACT', l.m2('ADD', l.m2('DIVIDE', l.axis('x'), 1.64), .5)), .5)), .10, .0))); l.over(l.mul(l.ramp(l.m2('ADD', l.mul(rim, .42), l.mul(l.noise(.10, 9, .72, seed=8), .8)), .46, .86), .8), (.11, .10, .082), .9)
    l.over(l.mul(l.ramp(l.noise(.035, 7, .7, (1, 1, .12), seed=9), .58, .72), .5), (.16, .135, .10), .8); l.grime(.4, dist=.07); l.round = .002


def slat(l):
    l.over(1.0, (.48, .48, .475), .40, .85); l.over(l.ramp(l.noise(.007, 5, .6, (.02, 1, 1)), .45, .60), (.36, .36, .355), .48); l.over(l.mul(l.ramp(l.ac('Scratches004', .40, 'Opacity'), .10, .45), .6), (.62, .62, .61), .32); d = l.ramp(l.noise(.09, 9, .72, seed=5), .46, .70); l.over(l.mul(d, .65), (.085, .078, .065), .8, .1)
    for x, z in ((.41, .155), (.93, .34), (1.22, .262)): r = l.m2('SQRT', l.m2('ADD', l.m2('POWER', l.m2('SUBTRACT', l.axis('x'), x), 2.0), l.m2('POWER', l.m2('SUBTRACT', zee(l), z), 2.0))); g = l.mul(l.ramp(l.m2('ADD', r, l.mul(l.noise(.012, 3), .006)), .0135, .0125), l.up()); l.over(g, (.19, .175, .165), .75, 0.0, .0012)
    l.grime(.6, dist=.03); l.round = .010


def case(l):
    frame(l, False); W, H = .46, .68; c = Canvas(W, H, 1500, 12); n = c.noise(.08, 2.6); m = c.rect(.027, .027, W - .027, H - .027, soft=.001); c.lay(m, (.10, .10, .095), .25); q = c.rect(.038, .036, W - .046, H - .046, turn=-.6); c.lay(q, (.46, .455, .41), .22); c.lay(q * np.clip((c.Y - .575) / .001, 0, 1), (.10, .17, .26), .22); c.lay(c.text(.135, .605, 'Timetable', .022), (.5, .5, .47), .22)
    for j in range(2):
        x0 = .060 + j * .172
        for i in range(33): y = .555 - i * .0145; ink = (.09, .09, .095) if i % 11 else (.10, .17, .26); c.lay(c.rect(x0, y - .004, x0 + (.150 if i % 11 else .09), y, soft=.002) * (c.noise(.006, 1.4, (1, .1)) > (.0 if i % 11 else -9)) * .75, ink, .22) if i % 11 != 10 else None
    c.lay(q * np.clip(.12 + .16 * n + .45 * np.clip((.16 - c.Y) / .12, 0, 1), 0, .7), (.36, .33, .25), .25); c.lay(m * np.clip((c.noise(.05, 2.0) - 1.4) * 4, 0, .6), (.30, .30, .285), .6); c.lay(m * c.scrawl(.12, .20, .20, .13, pen=.007) * .85, (.03, .03, .035), .3); c.sticker(.30, .05, .07, .05, .3); lay(l, c, l.m2('ADD', l.axis('x'), W / 2), l.m2('SUBTRACT', l.axis('y'), 1.10), facing(l, 'z', 1))


def shoe(l): l.over(1.0, (.23, .235, .235), .55, .5); l.over(l.ramp(l.noise(.03, 8, .7), .45, .60), (.12, .115, .10), .85, .1); l.rust(l.ramp(l.noise(.025, 9, .72, seed=5), .62, .66)); l.grime(.8, dist=.05); splash(l, .05, .7); l.round = .006
def clamp(l): l.over(1.0, (.42, .42, .415), .42, .75); l.over(l.ramp(l.noise(.03, 8, .7), .48, .66), (.17, .165, .15), .75, .2); l.grime(.8, dist=.025); l.round = .003


def shelter_solids(put):
    for i, x in enumerate(PX): section(put, f'post{i}', (x - .03, 0, -.04), (x + .03, TOP, .04), .003, 1)
    section(put, 'slim', (PX[2] - .025, 0, PANEL - .025), (PX[2] + .025, roof(PANEL) - .05, PANEL + .025), .003, 1); deep = lambda z: .125 - .075 * (z + .04) / 1.43; zs = (-.04, .44, .92, 1.39)
    for i, x in enumerate(PX):
        for j in range(3):
            for s in (-1, 1): put(f'arm{i}{j}{s}', 'aluminium', [(x + s * o, y, z) for o in (.022, .025) for z in zs[j:j + 2] for y in (roof(z) - .002, roof(z) - deep(z))])
    for j in range(7): put(f'roof{j}', 'aluminium', [(x, roof(z) + d, z) for x in (-1.735, 1.735) for z in RZ[j:j + 2] for d in (.003, .006)])
    section(put, 'front', (-1.74, 2.361, 1.43), (1.74, 2.423, 1.48), .003, 0); section(put, 'gutter', (-1.74, 2.345, -.1625), (1.74, 2.425, -.0875), .003, 0)
    for i, x in enumerate((-.82, .82)): section(put, f'rail{i}', (x - .79, 2.2575, -.02), (x + .79, 2.3125, .02), .003, 0)
    section(put, 'seatrail', (-.03, .475, .04), (1.67, .525, .08), .003, 0)
    for i, x in enumerate((.30, 1.36)): put(f'bracket{i}', 'aluminium', [(x + d, y, z) for d in (-.02, .02) for y, z in ((.475, .08), (.520, .08), (.572, .385), (.552, .385))])
    c, s = math.cos(math.radians(5.8)), math.sin(math.radians(5.8))
    for i, (z, y) in enumerate(SLATS):
        for n, d in (('t', .0125), ('b', -.0125)): put(f'slat{i}{n}', 'aluminium', [(x, y + (d + e) * c + b * s, z + b * c - (d + e) * s) for x in (.03, 1.63) for e in (-.0015, .0015) for b in (-.044, .044)])
    put('case_back', 'aluminium', crate((-.23, 1.10, .041), (.23, 1.78, .043))); put('case_front', 'polymer', crate((-.23, 1.10, .086), (.23, 1.78, .090)))


# ---- the telecom cabinet: its doors look along +z

CW, CD, CB, CT = 1.20, .40, .12, 1.30        # width and depth of its body, and where that begins and ends


def cabinet():
    th = Thing('cabinet', 700); w, d = CW / 2, CD / 2; th.box('plinth', (1.31, .13, .51), (0, .055, 0), skip=((1, -1), (2, -1)), weight=.9, fw={(1, 1): .45})
    for s in (-1, 1): th.poly('side', [(s * w, CB, -d), (s * w, CB, d), (s * w, CT, d), (s * w, CT, -d)], (s, 0, 0))
    th.poly('side', [(-w, CB, -d), (w, CB, -d), (w, CT, -d), (-w, CT, -d)], (0, 0, -1), weight=.12); th.poly('front', [(-w, CB, d), (w, CB, d), (w, CT, d), (-w, CT, d)], (0, 0, 1), where='high')
    y0, y1 = CB + .045, CT - .035; o = [(-w, CB), (w, CB), (w, CT), (-w, CT)]; i = [(-w + .022, y0), (w - .022, y0), (w - .022, y1), (-w + .022, y1)]
    for k in range(4): j = (k + 1) % 4; th.poly('front', [(*o[k], d), (*o[j], d), (*i[j], d), (*i[k], d)], (0, 0, 1), where='low')
    th.box('front', (CW - .044, y1 - y0, .020), (0, (y0 + y1) / 2, d + .010), skip=((2, -1),), where='low')
    for s in (-1, 1): e = (CW - .044) / 2; th.box('front', (e - .0045, y1 - y0, .020), (s * (e / 2 + .0022), (y0 + y1) / 2, d + .010), where='high')
    th.box('handle', (.030, .150, .020), (.052, .735, d + .030), skip=((2, -1),), weight=1.2)
    R = lambda a, b, y: [(-a, y, -b), (a, y, -b), (a, y, b), (-a, y, b)]; loft(th, 'top', [R(.626, .232, CT - .012), R(.626, .232, CT + .030), R(.600, .206, CT + .046)], range(4), weight=1.0); th.poly('top', R(.600, .206, CT + .046), (0, 1, 0), weight=.55); th.poly('top', R(.626, .232, CT - .012), (0, -1, 0), where='high')
    # louvres, hinges and a lock, only to be painted from
    for s in (-1, 1):
        for y in LOUVRES: P = [[(s * .30 + x * .17, y - .008, d + .0205), (s * .30 + x * .17, y - .008, d + .031), (s * .30 + x * .17, y + .006, d + .0215)] for x in (-1, 1)]; grid(th, 'front', np.swapaxes([[a[1], a[2]] for a in P], 0, 1), (0, .3, 1), where='high'); [th.poly('front', a, (x, 0, 0), where='high') for a, x in zip(P, (-1, 1))]
        for y in SIDEVENTS: P = [[(s * (w + .0005), y - .008, z), (s * (w + .010), y - .008, z), (s * (w + .001), y + .006, z)] for z in (-.12, .12)]; grid(th, 'side', np.swapaxes([[a[1], a[2]] for a in P], 0, 1), (s, .3, 0), where='high')
        for y in (.32, .72, 1.12): th.tube('front', [(s * (w - .014), y - .035, d + .012), (s * (w - .014), y + .035, d + .012)], .0085, 10, where='high')
    th.box('handle', (.052, .215, .004), (.052, .735, d + .021), where='high'); th.tube('handle', [(.052, .790, d + .038), (.052, .790, d + .0425)], .010, 20, where='high'); return th


LOUVRES = [*np.arange(8) * .021 + 1.04, *np.arange(5) * .021 + .235]; SIDEVENTS = np.arange(8) * .021 + 1.00
TEAL = (.0240, .0560, .0360)


def green(l):
    low = l.inv(l.height(CB, CB + .30)); coats(l, TEAL, .44, l.m2('ADD', l.mul(l.edge(.012), .10), l.m2('ADD', l.mul(low, .055), l.m2('ADD', l.mul(l.cavity(.04), .035), l.mul(l.ramp(l.noise(.45, 3, .5, seed=81), .50, .64), .045)))), .628, .018, under=(.135, .150, .137), seed=21, size=.055, fade=.16, runs=.9)
    l.col = l.mix(l.col, (.060, .092, .068), l.mul(l.ramp(l.noise(.30, 9, .7, seed=22), .40, .72), .45)); streaks(l, 'Leaking003', .60, .35, (.10, .115, .092), top=CT - .012); streaks(l, 'Leaking001', .8, .25, (.022, .026, .020)); l.round = .004


def front(l):
    green(l); c = Canvas(CW, CT, 900, 44); X = lambda x: x + CW / 2; r = c.r; n = c.noise(.05, 2.2)
    for s in (-1, 1):
        for y in LOUVRES: c.lay(c.rect(X(s * .30) - .166, y - .0135, X(s * .30) + .166, y - .0075, soft=.002), (.004, .004, .004), .95)
        for y in (.32, .72, 1.12): c.run(X(s * .578), y - .04, r.uniform(.08, .20), .008, (.115, .046, .020), .8)
        for x in r.uniform(-.16, .16, 4): c.run(X(s * .30 + x), 1.03, r.uniform(.05, .22), .006, (.10, .046, .022), .55)
    c.lay(c.scrawl(.13, .52, .36, .19, pen=.014) * .9, (.30, .31, .32), .35); p = c.rect(.075, .475, .46, .665, soft=.012, turn=1.2) * np.clip(1.3 + .5 * c.noise(.03, 2.0, (1, .25)), 0, 1); c.lay(p * .96, A((.0235, .0640, .0420)) * (1 + .10 * c.noise(.06, 2, (1, .2)))[..., None], .33, relief=.12)
    c.sticker(.705, .80, .085, .115, .55, (.45, .43, .37), 2); c.sticker(.82, .60, .15, .21, .16, (.44, .42, .36), -1); c.sticker(1.00, .86, .06, .06, .7, (.45, .30, .05), 6); c.sticker(.36, .82, .07, .05, .35, (.40, .09, .07), -4); c.sticker(.70, .47, .06, .085, .25); c.lay(c.scrawl(.78, .42, .17, .10, pen=.008) * .85, (.015, .015, .02), .3)
    t = c.text(.155, .945, 'P 17', .030, ROBOTO); c.lay(t * np.clip(1.1 + .8 * n, 0, 1), (.42, .42, .39), .5)
    for x in (-.52, .52): q = np.hypot(c.X - X(x), c.Y - .735); c.lay(np.clip((.015 - q) / .001, 0, 1), (.13, .125, .115), .5, .6, relief=1.0); c.lay(np.clip((.006 - q) / .001, 0, 1), (.01, .01, .01), .9, relief=-1.5); c.run(X(x), .72, .14, .007, (.10, .046, .022), .7)
    lay(l, c, l.m2('ADD', l.axis('x'), CW / 2), l.axis('y'), facing(l, 'z', 1, .3)); l.grime(.5, (.050, .050, .040), .05); l.co = l.N.vec('ADD', l.co, (0, 0, -CB)); splash(l, .22, .7); lower(l, CB)


def sides(l): green(l); l.over(l.mul(l.m2('MAXIMUM', 0.0, l.cavity(.02)), l.ramp(l.axis('y'), .985, .99), l.ramp(l.axis('y'), 1.16, 1.155), l.ramp(l.m2('ABSOLUTE', l.axis('z')), .125, .12)), (.006, .006, .006), .9); l.grime(.55, (.050, .050, .040), .06); l.co = l.N.vec('ADD', l.co, (0, 0, -CB)); splash(l, .25, .75); lower(l, CB)
def top(l): green(l); l.over(l.mul(l.up(.3, .9), l.ramp(l.noise(.10, 9, .72, seed=8), .36, .60), .75), (.085, .088, .068), .93); l.over(l.mul(l.up(.6, .95), l.ramp(l.noise(.03, 8, .7, seed=9), .62, .66)), (.36, .355, .33), .8); l.grime(.4); l.round = .006
def handle(l): l.over(1.0, (.055, .056, .055), .42, .2); l.over(l.ramp(l.m2('ADD', l.edge(.006), l.mul(l.m2('SUBTRACT', l.noise(.02, 8, .7), .5), 1.5)), .40, .60), (.30, .295, .28), .38, .8); l.grime(.7, dist=.03); l.round = .003
def plinth(l): l.over(1.0, (.215, .205, .180), .93); l.over(l.ramp(l.noise(.004, 3, .7), .52, .66), (.13, .125, .115), .95); l.over(l.ramp(l.noise(.5, 6, .7, seed=2), .4, .7), (.15, .145, .13), .93); l.over(l.ramp(l.noise(.08, 9, .72), .42, .66), (.085, .080, .068), .95); l.over(l.mul(l.up(), l.ramp(l.noise(.05, 9, .72, seed=3), .48, .62)), (.055, .064, .034), .95); l.high = l.mul(l.noise(.02, 8, .75), .006); l.grime(.8, dist=.08); l.round = .010


def cabinet_solids(put):
    w, d = CW / 2, CD / 2; put('plinth', 'concrete', crate((-.655, -.01, -.255), (.655, .12, .255))); put('door0', 'steel', crate((-w + .022, CB + .045, d + .014), (-.0015, CT - .035, d + .016))); put('door1', 'steel', crate((.0015, CB + .045, d + .014), (w - .022, CT - .035, d + .016))); put('back', 'steel', crate((-w, CB, -d), (w, CT, -d + .002)))
    for s in (-1, 1): put(f'side{s}', 'steel', crate((min(s * w, s * (w - .002)), CB, -d), (max(s * w, s * (w - .002)), CT, d)))
    put('top', 'steel', crate((-.610, CT + .036, -.216), (.610, CT + .038, .216))); [put(f'skirt{s}', 'steel', crate((-.626, CT - .012, min(s * .232, s * .230)), (.626, CT + .036, max(s * .232, s * .230)))) for s in (-1, 1)]; put('lock', 'steel', crate((.037, .660, d + .020), (.067, .810, d + .040)))


# ---- the litter bin

BIN = dict(foot=(.232, .070), base=(.220, .068), belt=(.238, .074), slot=(.846, 1.020))


def corner(i, a, c, ret, t):
    """Outline of one of the four posts between the slots, walked round."""
    o = [(a, a - c - ret), (a, a - c), (a - c, a), (a - c - ret, a)]; b = a - t; e = c - t * .414; q = o + [(b - e - ret + t * .4, b), (b - e, b), (b, b - e), (b, b - e - ret + t * .4)]; k = i * math.pi / 2; return [(x * math.cos(k) - z * math.sin(k), x * math.sin(k) + z * math.cos(k)) for x, z in q]


def litter():
    th = Thing('litter', 900); y0, y1 = BIN['slot']; O = lambda n, y: octo(*BIN[n], y)
    loft(th, 'iron', [O('foot', 0), O('foot', .048), octo(.222, .069, .062)]); loft(th, 'iron', [octo(.222, .069, .062), O('belt', .795)]); loft(th, 'iron', [O('belt', .795), octo(.254, .079, .805), octo(.254, .079, .834), O('belt', y0)])
    loft(th, 'iron', [O('belt', y0), octo(.222, .069, y0)], weight=.8); loft(th, 'liner', [octo(.222, .069, y0), octo(.215, .066, .66)], out=-1, weight=.6)
    for i in range(4): q = corner(i, .238, .074, .034, .018); loft(th, 'iron', [[(x, y, z) for x, z in q] for y in (y0, y1)], same=f'post{i % 2}', weight=.9)
    loft(th, 'iron', [octo(.236, .074, y1), octo(.256, .080, y1 + .012), octo(.256, .080, y1 + .046), octo(.238, .074, y1 + .062), octo(.165, .052, y1 + .108), octo(.150, .047, y1 + .112)]); th.poly('iron', octo(.150, .047, y1 + .112), (0, 1, 0), weight=1.2); th.poly('liner', octo(.236, .074, y1), (0, -1, 0), weight=.4)
    g = np.linspace(-.218, .218, 8); r = np.random.default_rng(8); Y = .735 + .035 * r.standard_normal((8, 8)).clip(-1.4, 1.6); Y[[0, -1]] = .70; Y[:, [0, -1]] = .70; sq = lambda x, z: (x * (1 - max(0, abs(x) + abs(z) - .365) * .9), z * (1 - max(0, abs(x) + abs(z) - .365) * .9)); grid(th, 'rubbish', [[(sq(x, z)[0], Y[i, j], sq(x, z)[1]) for j, z in enumerate(g)] for i, x in enumerate(g)], (0, 1, 0), weight=.8)
    turned(th, 'cup', [(0, 0), (.029, 0), (.040, .098), (.0435, .101), (.0435, .110), (.036, .113), (0, .113)], 10, q=qmul(quat('y', -35), quat('x', 62)), at=(-.02, .775, .07), weight=1.2)
    # letters stand out through the paint; mouldings round every face, the ash plate and what lies on it are only here
    for i in range(4):
        q = quat('y', 90 * i); a = lambda y: .2203 + (.238 - .2203) * (y - .062) / .733
        for y in (.105, .745): th.tube('iron', [(-.140, y, a(y)), (.140, y, a(y))], .0055, 8, where='high', q=q)
        for x in (-.140, .140): th.tube('iron', [(x, .105, a(.105)), (x, .745, a(.745))], .0055, 8, where='high', q=q)
    th.lathe('ash', [(.095, y1 + .112), (.095, y1 + .117), (.088, y1 + .117), (.084, y1 + .1125), (0, y1 + .1125)], 32, where='high')
    for x, z, a in ((.03, .02, 20), (-.045, .035, 100), (-.01, -.05, 160), (.055, -.03, 60)): c, s = .011 * math.cos(math.radians(a)), .011 * math.sin(math.radians(a)); th.tube('butt', [(x - c, y1 + .1165, z - s), (x + c, y1 + .1165, z + s)], .0038, 8, where='high')
    return th


def around(l, w=.5):
    """The four broad faces of the bin side by side, each `w` metres, and where they are."""
    x, z = l.axis('x'), zee(l); u = f = 0.0
    for i, (k, s, v, g) in enumerate((('z', 1, x, 1), ('x', 1, z, -1), ('z', -1, x, -1), ('x', -1, z, 1))): m = l.mul(facing(l, k, s, .85), l.ramp(l.mul(z if k == 'z' else x, float(s)), .19, .20)); u = l.m2('ADD', u, l.mul(m, l.m2('ADD', l.mul(v, g), w * (i + .5)))); f = l.m2('ADD', f, m)
    return u, f


def cast(l):
    y = l.axis('y'); slot = l.ramp(l.m2('ABSOLUTE', l.m2('SUBTRACT', y, .83)), .10, .02); foot = l.inv(l.height(.0, .12)); coats(l, (.0125, .0133, .0148), .27, l.m2('ADD', l.mul(l.edge(.008, .02, .30), .090), l.m2('ADD', l.mul(slot, .018), l.mul(foot, .070))), .615, .014, under=(.115, .122, .122), fade=.10, runs=.9, size=.04, seed=50)
    l.high = l.m2('ADD', l.high, l.m2('ADD', l.mul(l.noise(.007, 4, .6, seed=31), .0003), l.mul(l.noise(.05, 3, .5, seed=33), .0008))); c = Canvas(2.0, 1.14, 900, 61); r = c.r; n = c.noise(.02, 2.1)
    for i in range(4):
        x = .25 + .5 * i; t = c.text(x, .640, 'LITTER', .052, ROBOTO); c.lay(t, relief=2.2); c.lay(t * np.clip((n + .9 + .3 * r.standard_normal()) * 3, 0, 1), (.36, .25, .075), .5)
        for _ in range(5): c.run(x + r.uniform(-.13, .13), .842, r.uniform(.10, .55), r.uniform(.005, .012), ((.035, .022, .014), (.10, .085, .065), (.16, .15, .13))[r.integers(3)], .75, .25 + .4 * r.random())
        c.lay(np.clip(1 - np.hypot((c.X - x - r.uniform(-.1, .1)) / .10, (c.Y - .80) / .05) + .25 * n, 0, .5), (.09, .08, .062), .6)
    c.sticker(.13, .36, .085, .06, .4, (.40, .39, .35), 4); c.sticker(.66, .43, .11, .15, .2); c.sticker(1.33, .47, .07, .07, .6, (.09, .17, .32), -7); c.sticker(1.72, .30, .06, .085, .35); c.lay(c.scrawl(.83 - .08, .22, .17, .11, pen=.009) * .85, (.40, .41, .42), .3); c.lay(c.scrawl(1.16, .20, .2, .12, pen=.012) * .8, (.12, .02, .03), .35)
    x = .75; d = np.clip(c.rect(x - .155, .080, x + .155, .775, soft=.001) - c.rect(x - .152, .083, x + .152, .772, soft=.001), 0, 1); c.lay(d, (.004, .004, .004), .9, relief=-2.0); q = np.hypot(c.X - x - .125, c.Y - .50); c.lay(np.clip((.013 - q) / .001, 0, 1), (.20, .19, .17), .45, .7, relief=1.5); c.lay(np.clip((.005 - q) / .001, 0, 1), (.01, .01, .01), .9); c.run(x + .125, .488, .13, .007, (.10, .046, .022), .7)
    u, f = around(l); lay(l, c, u, y, f); streaks(l, 'Leaking001', .8, .14, (.060, .056, .048)); l.grime(.30, (.045, .040, .033), .06); splash(l, .11, .45, (.070, .062, .050)); h = Canvas(.56, .56, 900, 77); X, Z = h.X - .28, h.Y - .28; r = np.hypot(X, Z); n = h.noise(.05, 2.2)
    h.lay(np.clip(.55 + .35 * n - r / .26, 0, .75), (.090, .087, .082), .95); h.lay(np.clip((h.noise(.03, 2.0) + 1.3 - r / .075) * 1.2, 0, .85), (.012, .011, .010), .95)
    for x, z in ((-.09, .12), (.15, .05), (.02, -.17), (-.19, -.03)): d = h.r.uniform(.006, .016); q = np.hypot(X - x, Z - z) / d + .28 * h.noise(.012, 2.4); h.lay(np.clip((1 - q) * 6, 0, 1), (.085, .080, .055), .8, relief=.4); h.lay(np.clip((1.7 - q) * 5, 0, 1) * np.clip((q - .75) * 5, 0, 1), (.40, .40, .37), .8, relief=.2); [h.lay(np.clip((h.r.uniform(.0012, .0035) - np.hypot(X - x - h.r.normal() * .028, Z - z - h.r.normal() * .028)) / .001, 0, 1), (.38, .38, .35), .8) for _ in range(7)]
    lay(l, h, l.m2('ADD', l.axis('x'), .28), l.m2('ADD', zee(l), .28), l.mul(l.up(.35, .5), l.height(1.02, 1.03))); l.dust(.10); l.round = .004


def ash(l): l.over(1.0, (.30, .295, .28), .45, .7); l.over(l.ramp(l.noise(.03, 9, .74), .34, .60), (.085, .082, .078), .95, 0.0); l.over(l.ramp(l.noise(.012, 6, .7, seed=8), .56, .64), (.012, .011, .010), .9, 0.0); l.round = .002
def butt(l): l.over(1.0, (.42, .24, .10), .9); l.over(l.ramp(l.noise(.02, 2), .5, .52), (.50, .49, .46), .9); l.round = .001
def liner(l): l.over(1.0, (.050, .048, .044), .7, .2); l.rust(l.ramp(l.noise(.06, 9, .72), .50, .58)); l.grime(.8, dist=.10); l.round = .003
def rubbish(l):
    n = l.noise(.05, 3, .55, warp=.8); l.over(1.0, (.012, .012, .013), .28); l.high = l.mul(l.noise(.06, 6, .6, warp=1.4), .02); c = l.ramp(l.noise(.11, 1, .5, seed=3), .52, .54); l.over(c, l.mix((.42, .40, .36), (.22, .16, .09), l.ramp(l.noise(.12, 1, seed=9), .48, .5)), .8); l.over(l.ramp(l.noise(.10, 1, .5, seed=14), .62, .63), (.32, .05, .04), .35); l.over(l.ramp(l.noise(.09, 1, .5, seed=24), .64, .65), (.05, .14, .24), .3); l.grime(.7, dist=.06); l.round = .003
def cup_(l): l.over(1.0, (.45, .44, .41), .5); l.over(l.ramp(l.noise(.04, 7, .7), .52, .66), (.20, .15, .10), .6); l.grime(.4, dist=.03); l.round = .002


def litter_solids(put):
    y0, y1 = BIN['slot']; I = 'steel'; lo, hi = octo(.222, .069, .055), octo(.240, .075, .84); th = .006; inn = lambda p: A([p[0], 0, p[2]]) / math.hypot(p[0], p[2])
    for i in range(8): j = (i + 1) % 8; m = norm(A([(lo[i] + lo[j])[0], 0, (lo[i] + lo[j])[2]])); put(f'wall{i}', I, [p - m * o for p in (lo[i], lo[j], hi[i], hi[j]) for o in (0, th)])
    put('foot', I, [*octo(.230, .070, 0), *octo(.230, .070, .055)]); put('hood', I, [*octo(.234, .073, y1 + .002), *octo(.254, .080, y1 + .014), *octo(.254, .080, y1 + .044), *octo(.236, .074, y1 + .060)]); put('cap', I, [*octo(.236, .074, y1 + .060), *octo(.165, .052, y1 + .106), *octo(.150, .047, y1 + .112)])
    for i in range(4):
        q = corner(i, .238, .074, .034, .018)
        for n, k in (('a', (0, 1, 6, 7)), ('b', (1, 2, 5, 6)), ('c', (2, 3, 4, 5))): put(f'post{i}{n}', I, [(q[j][0], y, q[j][1]) for j in k for y in (y0 - .006, y1 + .002)])
    put('load', 'cardboard', [*octo(.215, .068, .45), *octo(.215, .068, .72)])


MAKE = dict(bollard=Make(bollard, dict(iron=iron), dict(ground=0.0)),
            lamp=Make(lamp, dict(base=lambda l: column(l, True), shaft=lambda l: column(l, False), head=lantern, lens=lens, tie=lambda l: l.over(1.0, (.02, .02, .02), .4), mortar=mortar, no0=number(0), no1=number(1), no2=number(2), lost=lost), dict(ground=0.0, pose=back_home(no0=3, no1=6, no2=9, lost=12))),
            shelter=Make(shelter, dict(frame=frame, roof=roofing, under=ceiling, slat=slat, case=case, shoe=shoe, clamp=clamp, steel=clamp), dict(ground=0.0, near=.006)),
            cabinet=Make(cabinet, dict(front=front, side=sides, top=top, handle=handle, plinth=plinth), dict(ground=0.0)),
            litter=Make(litter, dict(iron=cast, ash=ash, butt=butt, liner=liner, rubbish=rubbish, cup=cup_), dict(ground=0.0)),
            signs=Make(signs, dict(post=post, cap=cap, mortar=mortar, flag=flag, plate=plate, zinc=zinc), dict(ground=0.0, pose=back_home(flag=3, plate=6))))


def build(R):
    for i, (z, yaw, lean) in enumerate(((-2.6, 20, (.4, -.3)), (-1.0, 205, (-.2, .5)), (.6, 100, (.9, -1.7)), (2.2, 310, (0, .3)), (3.8, 160, (-.5, -.4)))): stand(R, f'bollard{i}', 'bollard', (-8.62, FOOT, z), yaw, lean, bollard_solids, tint=(1, 1, 1))
    for i, z in enumerate((-12.6, -4.6, 7.2)):
        at = (-8.72, FOOT, z); stand(R, f'lamp{i}', 'lamp', at, 0, ((.3, .2), (-.2, -.4), (.5, .3))[i], lamp_solids, part=''); stand(R, f'lamp{i}_no', 'lamp', at, (-60, -75, 60)[i], ((.3, .2), (-.2, -.4), (.5, .3))[i], part=f'no{i}')
        if i == 1: stand(R, 'lamp1_lost', 'lamp', at, -35, (-.2, -.4), part='lost')
    S = (-17.70, FOOT, -11.95); stand(R, 'shelter', 'shelter', S, 90, solids=shelter_solids); at = lambda x, y, z: (S[0] + z, S[1] + y, S[2] - x)
    for i, x in enumerate((-.82, .82)): R.pane(f'shelter_glass{i}', 'glass_tempered', at(x, 1.19, 0), 1.56, 2.02, .008, look='shelter_glass')
    R.pane('shelter_end', 'glass_tempered', at(PX[2], 1.19, (.045 + PANEL - .03) / 2), PANEL - .085, 2.02, .008, q=quat('y', 0), look='shelter_glass')
    stand(R, 'cabinet', 'cabinet', (-17.95, FOOT, 10.5), 90, (.3, -.6), cabinet_solids); stand(R, 'litter', 'litter', (-8.60, FOOT, -7.0), 86, (.6, -.8), litter_solids)
    for id, at, yaw, lean, part, sol in (('stop', (-16.1, FOOT, -9.6), 180, (.6, -.5), 'flag', flag_solids), ('parking', (-8.75, FOOT, 12.6), -118, (-1.3, .8), 'plate', plate_solids)): stand(R, id, 'signs', at, yaw, lean, sol, part='post'); stand(R, id + '_' + part, 'signs', at, yaw, lean, part=part)
