"""What lies in the ground: covers, a gully, double yellow lines, chewing gum, gutter leaves, an oil stain, a little litter.

Everything here is a few triangles a couple of millimetres above the ground, with no solids. Nothing is baked: the pictures are put together from
scans and from height fields drawn below, and a `Pics` lays them on its own square. Scans, all ambientCG, CC0 1.0, https://ambientcg.com/a/<id>:
    ManholeCover007  the long box in the footway; its little label plates are covered with its own concrete
    ManholeCover011  the square tray; maker, class and standard are covered with its own ribs
    Grate002         the gully; maker and standard are blurred out of the iron
    RoadLines003     edges and cracks of the yellow lines, narrowed to 50 mm and coloured
    ChewingGum001, ScatteredLeaves006, LeafSet021 (turned brown), Paper001 (litter), Leaking and noise for dirt
and Poly Haven, CC0 1.0, https://polyhaven.com/a/<id>: asphalt_02, where the paint has worn off the tips of the stones.
The road cover and the stopcock are drawn from scratch.
"""
import glob
from things_kit import *
import things_kit as K
from things import Make, fixed
from site_plan import FOOT, ROAD, CROWN, KX, FKX, FX, SIDE, AXIS, OVER, SHALF


# ------------------------------------------------------------------ pictures without a bake
def lin(a): return np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4)
def ease(x, a, b): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def mix(a, b, f): f = A(f)[..., None] if np.ndim(a) > np.ndim(f) else f; return a * (1 - f) + A(b) * f


def scan(id, kind='Color', crop=None, size=None, root=ST):
    """A scan as numbers from 0 to 1, colour made linear. `crop` is x0, y0, x1, y1 in its own pixels, `size` (h, w)."""
    from PIL import Image
    p = f'{ST}/ac/{id}/{id}_2K-JPG_{kind}.jpg'; p = p if os.path.exists(p) else next(q for r in (ST, RM) for q in sorted(glob.glob(f'{r}/ac/{id}/{id}*_{kind}.*')) + sorted(glob.glob(f'{r}/tex/{id}/{kind}.*'))); im = Image.open(p); im = im if kind in ('Color', 'diff', 'NormalGL', 'nor') else im.convert('L'); im = im.crop(crop) if crop else im; a = A(im, np.float32) / 255; a = lin(a) if kind in ('Color', 'diff') else a
    return fit(a, *size) if size else a


def fit(a, h, w):
    from PIL import Image
    a = A(a, np.float32); f = lambda c: A(Image.fromarray(c).resize((w, h), Image.Resampling.BOX if w < c.shape[1] else Image.Resampling.BICUBIC)); return f(a) if a.ndim == 2 else np.dstack([f(a[..., i]) for i in range(a.shape[2])])


def fog(h, w, size, seed=0, rough=1.7):
    """Noise from about 0 to 1 with a mean of a half, features `size` pixels across, that tiles."""
    r = np.random.default_rng(seed); f = np.hypot(np.fft.fftfreq(h)[:, None], np.fft.rfftfreq(w)[None]); s = np.fft.rfft2(r.standard_normal((h, w))) * (1 / size ** 2 + f * f) ** (-rough / 2); a = np.fft.irfft2(s, (h, w)); return (.5 + (a - a.mean()) / a.std() * .19).astype(np.float32)


def soft(a, r):
    from scipy.ndimage import gaussian_filter
    return gaussian_filter(a, (r, r, 0)[:a.ndim] if a.ndim == 3 else r)


def slopes(h, k):
    """The normal picture of a height field in metres, `k` pixels a metre."""
    gy, gx = np.gradient(h * k); n = np.dstack([-gx, gy, np.ones_like(h)]); return (n / np.linalg.norm(n, axis=2, keepdims=True) * .5 + .5).astype(np.float32)


def orm(ao, rough, metal=0.0): s = np.broadcast_shapes(np.shape(ao), np.shape(rough), np.shape(metal)); return np.dstack([np.broadcast_to(A(v, np.float32), s) for v in (ao, rough, metal)])


def bleed(c, a, r=(2, 6, 20)):
    """Carries colour out past the edge of what is cut out, so that small pictures of it do not get a dark rim."""
    out = c * (a > .5)[..., None]; w = (a > .5).astype(np.float32); res = c.copy(); done = w > 0
    for k in r: d = soft(w, k); f = soft(out, k) / np.maximum(d, 1e-5)[..., None]; m = ~done & (d > .004); res[m] = f[m]; done |= m
    res[~done] = c[a > .5].mean(0) if (a > .5).any() else 0; return res


class Pics(Thing):
    """A thing that brings its own pictures: `pic` hands one in, `sheet` sets a grid of points with it into the thing."""

    def __init__(self, name, px): super().__init__(name, px); self.pics, self.quads = {}, []

    def pic(self, key, d, o, n): self.pics[key] = (d.astype(np.float32), o.astype(np.float32), n.astype(np.float32))

    def sheet(self, part, key, P, N=(0, 1, 0), C=1.0, uv=(0, 0, 1, 1), back=False):
        """`P` (rows, columns, 3) runs over the picture from its top left corner. `uv` takes a part of it, or turns it over."""
        P = A(P, float); h, w = P.shape[:2]; V, U = np.meshgrid(np.linspace(uv[1], uv[3], h), np.linspace(uv[0], uv[2], w), indexing='ij'); i = (np.arange(h - 1)[:, None] * w + np.arange(w - 1)).ravel(); T = np.concatenate([np.stack([i, i + w, i + w + 1], 1), np.stack([i, i + w + 1, i + 1], 1)]); q = P.reshape(-1, 3); N = np.broadcast_to(A(N, float).reshape(-1, 3), q.shape)
        self.piece(part, key, q, N, T[:, ::-1] if back else T, np.stack([U.ravel(), V.ravel()], 1), C)

    def piece(self, part, key, P, N, T, UV, C=1.0):
        """Any mesh with places in the picture `key`, 0 to 1. Every face is wound to agree with its normals: the back of a leaf is lit from behind."""
        P, N = A(P, float), np.broadcast_to(A(N, float), np.shape(P)); T = A(T); f = (np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]]) * N[T].sum(1)).sum(1) < 0; T = np.where(f[:, None], T[:, ::-1], T); C = A(C, float) if np.ndim(C) else np.full(3, float(C)); self.quads.append(dict(part=part, key=key, P=P, N=norm(N), T=T, UV=A(UV, float), C=np.broadcast_to(C, P.shape).copy()))

    def own(self, pad=4):
        most = 1.0 / QUICK; lo = most * .3
        def lay(f): s = {k: tuple(max(4, round(v * f)) for v in p[0].shape[:2]) for k, p in self.pics.items()}; return (s, *K.nest(A([(w + 2 * pad, h + 2 * pad) for h, w in s.values()]), self.px)) if max(w for _, w in s.values()) + 2 * pad <= self.px else (s, None, 1 << 30)
        for f in np.geomspace(most, lo, 60):
            s, at, h = lay(f)
            if h <= self.px: break
        print(self.name, 'pictures at', round(f * QUICK, 2), 'of their size')
        ch = next(iter(self.pics.values()))[0].shape[2]; out = dict(d=np.zeros((self.px, self.px, ch), np.float32), o=np.ones((self.px, self.px, 3), np.float32), n=np.full((self.px, self.px, 3), (.5, .5, 1), np.float32)); where = {}
        for (k, (h, w)), (x, y) in zip(s.items(), at):
            where[k] = (x + pad, y + pad, w, h)
            for c, p in zip('don', self.pics[k]): out[c][y:y + h + 2 * pad, x:x + w + 2 * pad] = np.pad(fit(p, h, w), ((pad, pad), (pad, pad), (0, 0)), 'edge')
            if ch == 4: a = out['d'][y:y + h + 2 * pad, x:x + w + 2 * pad, 3]; a[:pad - 1] = a[-pad + 1:] = 0; a[:, :pad - 1] = a[:, -pad + 1:] = 0
        g = {}
        for q in self.quads: x, y, w, h = where[q['key']]; g.setdefault(q['part'], []).append(dict(P=q['P'], N=q['N'], T=q['T'], C=q['C'], UV=(q['UV'] * [w, h] + [x, y]) / self.px))
        g = {k: K.join(v) for k, v in g.items()}; os.makedirs(TMP, exist_ok=True); np.savez(f'{TMP}/{self.name}.npz', parts=list(g), **{f'{k}|{a}': v for k, c in g.items() for a, v in c.items()}, **{k: v.astype(np.float16) for k, v in out.items()}); print(self.name, {k: len(c['T']) for k, c in g.items()}, sum(len(c['T']) for c in g.values()), 'triangles', flush=True); return 0


def own_bake(kit):
    def bake(th, *a, **k): return th.own() if hasattr(th, 'own') else kit(th, *a, **k)
    bake.own = True; return bake


if not hasattr(K.bake, 'own'): K.bake = own_bake(K.bake)         # the kit only knows baked things: let one that has pictures of its own use them


# ------------------------------------------------------------------ covers
def over(a, src, dst, r=6):
    """Copies the rectangle at `src` (x, y) over `dst` (x0, y0, x1, y1), with soft edges."""
    x0, y0, x1, y1 = dst; h, w = y1 - y0, x1 - x0; m = np.minimum(np.minimum(np.arange(h) + 1, h - np.arange(h))[:, None], np.minimum(np.arange(w) + 1, w - np.arange(w))[None]); m = np.clip(m / r, 0, 1); m = m[..., None] if a.ndim == 3 else m
    a[y0:y1, x0:x1] = a[y0:y1, x0:x1] * (1 - m) + a[src[1]:src[1] + h, src[0]:src[0] + w].copy() * m


KINDS = ('Color', 'AmbientOcclusion', 'Roughness', 'Metalness', 'NormalGL')


def cover(id, crop, size, edits, k, tone, dirt):
    """A scanned cover cut to its frame. `edits` put clean pieces over its lettering, `dirt` is how much has been trodden into it."""
    s = {q: scan(id, q).copy() for q in KINDS}
    for src, dst in edits: [over(a, src, dst) for a in s.values()]
    h, w = round(size[1] * k), round(size[0] * k); s = {q: fit(a[crop[1]:crop[3], crop[0]:crop[2]], h, w) for q, a in s.items()}; c, ao, ro, me, n = (s[q] for q in KINDS); y, x = np.mgrid[:h, :w]; rim = np.minimum(np.minimum(x, w - 1 - x), np.minimum(y, h - 1 - y)) / k; big, fine = fog(h, w, .30 * k, 3), fog(h, w, .03 * k, 4)
    f = dirt * np.clip(ease(1 - ao, .15, .8) * .9 + ease(fine + .35 * big, .62, .95) * .55 + .7 * np.exp(-rim / .010), 0, 1); c = mix(c * tone * (.82 + .36 * big)[..., None], (.115, .100, .080), f); me = me * (1 - f) * .75; return c, orm(ao, np.clip(ro * 1.05, .45, 1) * (1 - f) + .92 * f, me), n


def cast(size, k, draw, seed=0, polish=.5, tar=False):
    """Cast iron from a height field: `draw(x, y)` gives metres of relief for points in metres from the middle. Worn bright on top, rust and grit below."""
    s = 3; W, H = size; w, h = round(W * k) * s, round(H * k) * s; y, x = np.mgrid[:h, :w]; x, y = (x + .5) / (k * s) - W / 2, (y + .5) / (k * s) - H / 2; z = soft(draw(x, y).astype(np.float32), .0011 * k * s); grit = fog(h, w, .004 * k * s, seed + 1, 1.2); z = z + grit * .0005; lo = soft(z, .012 * k * s); top = ease(z - lo, .0000, .0016); pit = ease(lo - z, .0002, .0022); big, mid = fog(h, w, .28 * k * s, seed + 2), fog(h, w, .035 * k * s, seed + 3)
    c = mix(np.full((h, w, 3), (.060, .052, .046), np.float32), (.115, .058, .030), ease(mid + .3 * big, .55, .85) * .65); worn = np.clip(ease(z, .0022, .0036) * .55 + top * .45, 0, 1) * (.35 + .65 * ease(big + .25 * mid, .35, .85)) * polish; c = mix(c, (.135, .128, .120), worn); sand = np.clip(pit * (.35 + .9 * mid) + .25 * ease(big, .55, .8), 0, 1); c = mix(c, (.150, .128, .100), sand * .75); n = slopes(z, k * s); ao = np.clip(1 - pit * .75, 0, 1); ro = mix(mix(.80, .42, worn), .95, sand)
    if tar: rim = ease(np.maximum(abs(x), abs(y)) + (fog(h, w, .02 * k * s, seed + 9) - .5) * .012, .331, .337); c = mix(c, (.034, .033, .032), rim); ro = mix(ro, .92, rim); worn = worn * (1 - rim)
    return fit(c, h // s, w // s), fit(orm(ao, ro, worn * .8), h // s, w // s), fit(n, h // s, w // s)


def road_relief(x, y):
    """Two triangles in a square frame, as heavy covers in British roads are: square studs in rows, a keyhole at each outer corner, a tarred joint round it."""
    X, Y = abs(x), abs(y); m = np.maximum(X, Y); u, v = (x + y) / math.sqrt(2), (x - y) / math.sqrt(2); p = .030; st = np.minimum(abs((x / p) % 1 - .5), 9); sv = abs((y / p) % 1 - .5); stud = (np.maximum(st, sv) < .30) * .0045; z = np.where(m < .272, stud, 0.0)
    z = np.where((m > .272) & (m < .2985), .0045, z); z = np.where(abs(v) < .020, .0045, z); z = np.where(abs(v) < .0035, -.012, z); z = np.where((m > .2985) & (m < .303), -.014, z); z = np.where((m > .303) & (m < .334), .0045, z)
    for s in (-1, 1): d = np.hypot((u) * 1.0, (v - s * .285) * 1.0); z = np.where(d < .036, .0045, z); z = np.where((abs(u) < .017) & (abs(v - s * .285) < .0075), -.016, z)
    return np.where(m > .334, -.0005, z)


def tap_relief(x, y):
    """The lid over a stopcock: a plain frame, a hinge, a finger hole and small diamonds."""
    X, Y = abs(x), abs(y); m = np.maximum(X, Y); p = .017; a, b = (x + y) / p, (x - y) / p; z = np.where(np.maximum(abs(a % 1 - .5), abs(b % 1 - .5)) < .33, .003, 0.0); z = np.where((m > .053), .003, z); z = np.where((m > .060) & (m < .0635), -.010, z); z = np.where(m > .0635, .003, z); z = np.where((X < .016) & (abs(y - .046) < .006), -.012, z); return z


def covers():
    th = Pics('covers', 480); k = 330
    d, o, n = cover('ManholeCover007', (100, 22, 1950, 1000), (1.22, .645), [((600, 330), (510, 120, 650, 220)), ((1330, 330), (1380, 120, 1530, 220))], k, (.80, .79, .77), .8); th.pic('box', d, o, n)
    d, o, n = cover('ManholeCover011', (120, 100, 1946, 1946), (.68, .68), TRAY, k, (.80, .78, .74), .9); th.pic('tray', d, o, n)
    d, o, n = cast((.70, .70), k, road_relief, 5, .9, True); th.pic('road', d, o, n); d, o, n = cast((.15, .15), 420, tap_relief, 9, .6); th.pic('tap', d, o, n)
    for key, w, h in (('box', 1.22, .645), ('tray', .68, .68), ('road', .70, .70), ('tap', .15, .15)): th.sheet(key, key, flat_quad(w, h))
    return th


TRAY = [((327, 98), (836, 98, 1236, 148)), ((751, 192), (955, 192, 1110, 232)), ((214, 746), (214, 950, 250, 1082)), ((270, 915), (270, 1008, 298, 1038)), ((1818, 746), (1818, 950, 1858, 1090)), ((1757, 912), (1757, 1004, 1803, 1042))]      # what lies over its lettering


def flat_quad(w, h, y=0.0, n=2, m=2): x, z = np.meshgrid(np.linspace(-w / 2, w / 2, n), np.linspace(-h / 2, h / 2, m)); return np.stack([x, np.full_like(x, y), z], -1)


# ------------------------------------------------------------------ cut out
def lines(k, long, seed, wear):
    """Two yellow lines 50 mm wide and 50 mm apart, `long` metres of them, down the picture. It tiles along its length."""
    h, w = round(long * k), round(.166 * k); s = 3; H, W = h * s, w * s; op, co = scan('RoadLines003', 'Opacity'), scan('RoadLines003').mean(2); x = (np.arange(W) + .5) / (k * s) - .083; out = np.zeros((H, W), np.float32); tone = np.ones((H, W), np.float32); r = np.random.default_rng(seed); n = max(1, round(long / 1.05))
    for c in (-.050, .050):
        u = x - c; on = abs(u) < .033; px = np.where(u < 0, 262 - (-u - .025 + .0467) * 2150, 262 + (u - .025 + .0467) * 2150); px = np.clip(px, 0, 511).astype(int); o = int(r.integers(2048)); rows = (o + np.arange(H) * 2048 * n // H) % 2048; out[:, on] = op[rows][:, px[on]]; tone[:, on] = co[rows][:, px[on]]
    st = fit(np.tile(scan('asphalt_02', 'disp')[:1024, :300], (1, 1)), H, W); st = (st - soft(st, 9)) / .06; big = fog(H, W, .22 * k * s, seed + 1); fine = fog(H, W, .012 * k * s, seed + 2, 1.3); lift = big * .62 + fine * .42 + np.clip(st, -2, 2) * .15 + .23
    hole = ease(lift, wear, wear + .07); a = out * (1 - hole); crack = np.abs(fog(H, W, .10 * k * s, seed + 7, 1.9) - .5); a = a * (1 - .9 * (crack < .0035) * (big > .46)); dirty = fog(H, W, .06 * k * s, seed + 3); c = mix(np.full((H, W, 3), (.52, .345, .055), np.float32) * (.70 + .42 * tone)[..., None], (.17, .14, .085), np.clip(.20 + .62 * ease(dirty + .35 * big, .52, .90) + .25 * ease(st, .2, 1.2), 0, .85))
    z = soft(a, 1.2) * .0012 + st * .0004; f = lambda v: fit(v, h, w); al = f(a); return np.dstack([bleed(f(c), al), al]), orm(1.0, f(.62 + .25 * dirty)), f(slopes(z, k * s))


def grate(k):
    """The gully with the names in its iron blurred away."""
    c, a, ao, ro, me, n = (scan('Grate002', q).copy() for q in ('Color', 'Opacity', 'AmbientOcclusion', 'Roughness', 'Metalness', 'NormalGL')); h, w = a.shape; r = np.random.default_rng(4)
    for x0, y0, x1, y1 in ((222, 690, 358, 1430), (1740, 650, 1836, 1400)):
        m = np.zeros((h, w), np.float32); m[y0:y1, x0:x1] = 1; m = soft(m, 7); plate = soft((c.mean(2) > .02).astype(np.float32), 3)
        for q, amp in ((c, .20), (n, .0), (ao, 0), (ro, 0)): b = soft(q, 22); b = b * (1 + amp * (fog(h, w, 26, 8) - .5) * 5 * .19 + amp * (fog(h, w, 5, 9, 1.2) - .5) * 1.4)[..., None] if q.ndim == 3 and amp else b; g = m[..., None] if q.ndim == 3 else m; q[:] = q * (1 - g) + b * g
    y0, y1, x0, x1 = 420, 1625, 62, 1975; H, W = round((y1 - y0) / (x1 - x0) * .47 * k), round(.47 * k); f = lambda v: fit(v[y0:y1, x0:x1], H, W); al = ease(f(a), .3, .7); c = f(c) * [.80, .76, .72]; silt = fog(H, W, .05 * k, 12) * ease(f(ao), .5, 1) * .5; c = mix(c, (.12, .105, .085), np.clip(silt, 0, 1)); hole = ease(f(ao), .75, .35); c = c * (1 - .75 * hole)[..., None]; return np.dstack([c, al]), orm(f(ao), np.clip(f(ro) * 1.15 + hole, 0, 1), f(me) * .5 * (1 - hole)), f(n)


def gum(i, k):
    x, y, s = ((1005, 480, 90), (1330, 965, 110), (560, 1450, 120), (1060, 560, 70))[i]; c = (x - s // 2, y - s // 2, x + s // 2, y + s // 2)
    return x, y, s


def spot(k, seed):
    """A trodden piece of chewing gum: a round-cornered blot, thin at the rim."""
    n = round(.044 * k); y, x = np.mgrid[:n, :n]; x, y = (x + .5) / n * 2 - 1, (y + .5) / n * 2 - 1; r = np.random.default_rng(seed); t = np.arctan2(y, x); R = .62 + sum(r.normal(0, .10 / (j ** .8)) * np.cos(j * t + r.uniform(0, 6.3)) for j in range(1, 6)); d = R - np.hypot(x * r.uniform(.9, 1.15), y); a = ease(d, -.04, .05); f = fog(n, n, n / 5, seed); z = ease(d, 0, .22) * .0011 * (.75 + .5 * f); c = np.full((n, n, 3), (.20, .195, .18), np.float32) * (.72 + .56 * f)[..., None]; return np.dstack([c, a]), orm(.9, .70 + .2 * f), slopes(z, k)


def drift(crop, size, k, seed):
    """Small leaves lying in a gutter: a piece of the scan, thinned out towards its edges."""
    h, w = round(size[1] * k), round(size[0] * k); a = scan('ScatteredLeaves006', 'Opacity', crop, (h, w)); c = scan('ScatteredLeaves006', 'Color', crop, (h, w)); n = scan('ScatteredLeaves006', 'NormalGL', crop, (h, w)); r = scan('ScatteredLeaves006', 'Roughness', crop, (h, w)); g = c.mean(2, keepdims=True); f = fog(h, w, .06 * k, seed); c = mix(c * .45 + g * .55, (.080, .056, .034), ease(f, .30, .72) * .8) * [.92, .84, .70]; return np.dstack([bleed(c, a), a]), orm(.85, np.clip(r, .92, 1)), n


def whole(i, k, seed, brown=.75, box=None):
    """One big leaf that has lain about, from the scanned maple leaves."""
    x0, y0, x1, y1 = box or ((520, 10, 850, 300), (1540, 0, 1970, 320), (470, 545, 790, 815), (1010, 540, 1385, 820))[i]; w = .115; W = round(w * k); H = round(W * (y1 - y0) / (x1 - x0)); q = {t: scan('LeafSet021', t, (x0, y0, x1, y1), (H, W)) for t in ('Color', 'Opacity', 'Roughness', 'NormalGL')}
    c, a = q['Color'], q['Opacity']; g = c.mean(2, keepdims=True); f = fog(H, W, W / 3, seed); y = np.linspace(0, 1, H)[:, None]; c = mix(g * [1.0, .52, .22], c * [.62, .42, .30], (1 - brown) * ease(f, .3, .7)) * (.55 + .7 * f)[..., None]; c = mix(c, (.055, .034, .020), ease(fog(H, W, W / 9, seed + 1) + .3 * f, .72, .95) * .7); return np.dstack([bleed(c, a), ease(a, .3, .7)]), orm(.9, np.clip(q['Roughness'], .9, 1)), q['NormalGL']


def stain(k):
    """Oil that has dripped where cars stand: a dark middle, drops round it, thin at the edges."""
    w, h = round(.86 * k), round(.62 * k); y, x = np.mgrid[:h, :w]; x, y = (x + .5) / k - .43, (y + .5) / k - .31; r = np.random.default_rng(7); f, g = fog(h, w, .13 * k, 31), fog(h, w, .02 * k, 32, 1.3); a = np.zeros((h, w))
    for cx, cy, s, p in [(-.08, .02, .15, .80), (.12, -.05, .10, .62), (.02, .12, .09, .5)] + [(r.normal(0, .15), r.normal(0, .10), r.uniform(.006, .022), r.uniform(.5, .85)) for _ in range(34)]: a = np.maximum(a, p * ease(1.35 - np.hypot(x - cx, (y - cy) * 1.15) / s - (f - .5) * 2.2, 0, .8))
    a = a * (.75 + .5 * g); return np.dstack([np.full((h, w, 3), (.017, .016, .015), np.float32), np.clip(a, 0, .86) * ease(np.minimum(np.minimum(.43 - abs(x), .31 - abs(y)), .06), 0, .05)]), orm(1.0, .55 + .3 * g), np.full((h, w, 3), (.5, .5, 1), np.float32)


def paper(k, w, h, seed, col, print_=False, torn=.004):
    """A scrap that has been rained on and trodden flat."""
    W, H = round(w * k) * 2, round(h * k) * 2; y, x = np.mgrid[:H, :W]; x, y = (x + .5) / (2 * k), (y + .5) / (2 * k); e = np.minimum(np.minimum(x, w - x), np.minimum(y, h - y)); f, g = fog(H, W, .03 * k * 2, seed), fog(H, W, .006 * k * 2, seed + 1, 1.3); a = ease(e - torn * (.3 + 2.2 * f * g * 2), -.0004, .0006)
    r = np.random.default_rng(seed); z = np.zeros((H, W))
    for _ in range(9): t = r.uniform(0, 3.14); d = (x - r.uniform(0, w)) * np.cos(t) + (y - r.uniform(0, h)) * np.sin(t); z += abs(d) * r.uniform(-.12, .12)
    z = z + soft(f, 2) * .003; s = slopes(z.astype(np.float32), 2 * k); shade = .80 + 1.6 * (s[..., 1] - .5) * .5 + .28 * (f - .5); c = np.full((H, W, 3), col, np.float32) * shade[..., None]
    if print_: row = (y / .0052) % 1; word = fog(H, W, .012 * 2 * k, seed + 5, 1.0); ink = (abs(row - .5) < .17) & (word > .47) & (x > .009) & (x < w - .009 - .02 * (np.floor(y / .0052) % 3 == 0)) & (y > .012) & (y < h * .82); c = mix(c, (.16, .16, .19), ink * .55)
    c = mix(c, (.12, .10, .08), ease(f + .4 * g, .72, 1.0) * .8); q = lambda v: fit(v, H // 2, W // 2); return np.dstack([bleed(q(c), q(a)), q(a)]), orm(.95, np.full((H // 2, W // 2), .9)), q(s)


STRIP = 1.5                                                      # how much of a line is in the picture
LINE = KX - .25 - .075                                           # the middle of the pair at the near kerb


def ground(x, z=0.0):
    """How high the ground lies in the street itself."""
    return FOOT if x >= KX or x <= FKX - .15 else ROAD + (CROWN - ROAD) * min(KX - x, x - FKX, 3.25) / 3.25 if x > FKX else ROAD


def laid(at, yaw, w, h, up, n=2, m=2, curl=0.0, seed=0, side=False):
    """A rectangle on the ground: `w` runs along x before it is turned. `curl` lifts its corners. `side` is for the level side street."""
    P = flat_quad(w, h, 0, n, m); r = np.random.default_rng(seed)
    if curl: u, v = P[..., 0] / w * 2, P[..., 2] / h * 2; t = r.uniform(0, 3.14); d = u * math.cos(t) + v * math.sin(t); P[..., 1] = curl * np.clip(d * d - .15, 0, 2) * r.uniform(.6, 1.2) + curl * .35 * r.uniform(-.2, 1, u.shape) * (abs(u) + abs(v) > .5)
    P = P @ qmat(quat('y', yaw)).T; x, z = at; g = lambda q: ROAD if side else ground(q); P[..., 1] += np.vectorize(g)(P[..., 0] + x) + up; return P + [x, 0, z]


def rows(a, b, long):
    """Pieces of a line from a to b, every other one turned over so that their ends meet."""
    n = max(1, round(abs(b - a) / long)); e = np.linspace(a, b, n + 1); return [(e[i], e[i + 1], i % 2) for i in range(n)]


def lay():
    """Everything flat, in the street's own place: part, picture, points, colour, piece of the picture."""
    out = []; r = np.random.default_rng(12); put = lambda key, P, C=1.0, uv=(0, 0, 1, 1): out.append((key, P, C, uv))
    # lines: the picture runs along the kerb
    def run(p, q, seed, side):
        p, q = A(p, float), A(q, float); d = (q - p) / np.linalg.norm(q - p); o = A([-d[1], d[0]]); L = np.linalg.norm(q - p); y = lambda c: (ROAD if side else ground(c[0])) + .0015
        def quad(a, b, w): return A([[[c[0], y(c), c[1]] for c in (p + d * t + o * s for t in (a, b))] for s in (-w, w)])
        for i, (a, b, f) in enumerate(rows(0, L, STRIP)): put(f'line{(i + seed) % 2}', quad(a, b, .083), 1.0, (1, 0, 0, 1) if f else (0, 0, 1, 1))
        for t in (0, L): put(f'line{seed % 2}', A([[[c[0], y(c), c[1]] for c in (p + d * (t + g) + o * s for s in (-.095, .095))] for g in (-.033, .033)]), 1.0, (.30, 0, .43, .43))
    run((LINE, -13.9), (LINE, -2.9), 0, 0); run((LINE, 6.45), (LINE, 13.9), 1, 0); far = FKX + .325; run((far, -13.9), (far, -2.9), 1, 0); run((far, 9.1), (far, 13.9), 0, 0)
    for s in (-1, 1): e = OVER * s * (SHALF - .325); run(SIDE + AXIS * 3.4 + e, SIDE + AXIS * 14.6 + e, 0 if s > 0 else 1, 1)
    # the gully breaks the channel; a second one opposite takes the far side's water
    put('grate', laid((KX - .165, 5.6), 90, .47, .296, .002)); put('grate', laid((FKX + .165, -5.2), -90, .47, .296, .002), .9)
    # leaves that water and wheels have pushed along the kerbs, thickest before the gullies
    for i, (x, z, yaw, c) in enumerate(((KX - .19, 6.35, 90, 1), (KX - .20, 4.72, -90, .9), (KX - .21, 7.6, 90, .8), (KX - .20, 11.7, -90, .95), (KX - .19, -5.4, 90, .9), (KX - .2, -9.8, 90, .8), (FKX + .19, -4.3, 90, .9), (FKX + .2, -6.2, -90, .8), (FKX + .2, 10.6, 90, .9), (FX - .20, -4.0, 90, .75), (FX - .19, 12.2, -90, .85))): put(f'drift{i % 2}', laid((x, z), yaw + r.uniform(-4, 4), (.76, .74)[i % 2], (.34, .32)[i % 2], .003), c * r.uniform(.8, 1.05))
    for i, (x, z) in enumerate(((-9.33, 5.05), (-9.25, 6.12), (-9.41, 6.9), (-9.28, 8.2), (-9.6, 9.3), (-9.27, 3.3), (-9.36, .9), (-8.4, 6.8), (-7.9, 10.6), (-6.55, 6.0), (-6.62, 7.7), (-6.5, 10.35), (-7.3, 3.4), (-6.6, -3.75), (-9.3, -4.4), (-16.9, 8.05), (-17.95, 8.1), (-17.7, 10.2), (-15.5, 9.9), (-17.2, 5.6), (-19.9, 7.7), (-14.6, 3.9))): put(f'leaf{i % 3}', laid((x, z), r.uniform(0, 360), .115, (.0856, .097, .086)[i % 3], .003, 3, 3, r.uniform(.004, .013), i), r.uniform(.6, 1.15) * A([1, r.uniform(.92, 1.08), 1]), (0, 0, 1, 1) if i % 2 else (1, 0, 0, 1))
    # gum: thick by the shop's door and where the bus is waited for
    for i in range(34):
        x, z = [(r.normal(-7.35, .45), r.normal(-.6, 1.1)), (r.normal(-17.0, .4), r.normal(-9.8, 1.1)), (r.uniform(-8.9, -6.6), r.uniform(-6, 12)), (r.uniform(-17.9, -16.2), r.uniform(8.6, 13))][(0, 0, 2, 1, 2, 3)[i % 6]]; old = r.random() < .78; x = min(max(x, -17.9), -6.6) if x < -12 else min(max(x, -8.85), -6.6); s = r.uniform(.6, 1.15); put(f'gum{i % 4}', laid((x, z), r.uniform(0, 360), .044 * s, .044 * s, .0015), A([.36, .36, .38]) * r.uniform(.6, 1.2) if old else A([1.55, 1.5, 1.4]) * r.uniform(.7, 1))
    put('stain', laid((-10.55, 9.7), 80, .86, .62, .0015)); put('stain', laid((-10.75, 12.1), 200, .75, .5, .0015)); put('stain', laid((-13.2, -8.2), 20, .8, .6, .0015))
    put('slip', laid((-6.95, 4.35), 38, .057, .125, .002, 2, 3, .006, 3)); put('slip', laid((-16.35, -8.3), -50, .057, .125, .002, 2, 3, .008, 5), .8); put('bag', laid((-9.38, -7.3), 80, .15, .11, .003, 3, 3, .010, 6)); put('bag', laid((-18.0, 6.95), 15, .13, .095, .002, 3, 3, .008, 7), .85)
    return out


def cells():
    """The same, sorted into squares of 8 m, so that those out of sight need not be drawn. Origin of each is its corner."""
    g = {}
    for key, P, C, uv in lay(): m = P.reshape(-1, 3).mean(0); i, j = int(m[0] // 8), int(m[2] // 8); g.setdefault((i, j), []).append((key, P - [i * 8 + 4, 0, j * 8 + 4], C, uv))
    return g


def flats():
    th = Pics('flats', 720); turn = lambda t: tuple(np.rot90(a).copy() for a in t)
    for i, w in enumerate((1.02, .88)):
        d, o, n = turn(lines(460, STRIP, 40 + 9 * i, w)); n = np.dstack([1 - n[..., 1], n[..., 0], n[..., 2]]); th.pic(f'line{i}', d, o, n)
    th.pic('grate', *grate(500)); th.pic('stain', *stain(150))
    for i in range(4): th.pic(f'gum{i}', *spot(760, 20 + i))
    th.pic('drift0', *drift((0, 380, 760, 720), (.76, .34), 330, 3)); th.pic('drift1', *drift((820, 690, 1560, 1010), (.74, .32), 330, 4))
    for i in range(3): th.pic(f'leaf{i}', *whole((1, 2, 3)[i], 620, 50 + i, (.9, .55, .75)[i]))
    th.pic('slip', *paper(560, .057, .125, 3, (.50, .49, .46), True)); th.pic('bag', *paper(420, .15, .11, 8, (.27, .185, .105), torn=.007))
    for (i, j), L in cells().items():
        for key, P, C, uv in L: th.sheet(f'{i}|{j}', key, P, C=C, uv=uv)
    return th


MAKE = dict(covers=Make(covers, {}), flats=Make(flats, {}))


def build(R):
    fixed(R, 'cover_box', 'covers', (-8.0, FOOT + .002, 2.95), 91, part='box'); fixed(R, 'cover_tray', 'covers', (-7.35, FOOT + .002, 8.15), 0, part='tray'); fixed(R, 'cover_tap', 'covers', (-8.72, FOOT + .002, 4.75), 3, part='tap'); fixed(R, 'cover_tap2', 'covers', (-16.4, FOOT + .002, 9.6), 88, part='tap')
    x, z = -11.35, 4.3; tilt = math.degrees(math.atan((CROWN - ROAD) / 3.25)); d = dict(id='cover_road', thing='covers', part='road', pos=A([x, ground(x) + .002, z]), quat=qmul(quat('z', -tilt), quat('y', 7)), cut=None, tint=(1, 1, 1)); R.__dict__.setdefault('drawn', []).append(d)
    for i, j in cells(): fixed(R, f'flat{i}{j}', 'flats', (i * 8 + 4, 0, j * 8 + 4), part=f'{i}|{j}')
