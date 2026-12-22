"""texlib's painting surface with its opposite edges joined: whatever runs off one side comes on at the other, so a set can repeat without a seam.

Lengths are metres. Scans come from /tmp/dl/street or /tmp/dl/room, whichever has them.
"""
import functools, glob, math, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage as ndi
from scipy.spatial import cKDTree
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.join(HERE, '..', 'room'))
import texlib as T
from texlib import bilinear, f32, hexc, lin, lum, mix, smooth, srgb

ROOTS = ('/tmp/dl/street', '/tmp/dl/room')
T.OUT = os.path.join(HERE, '..', '..', 'web', 'areas', 'street', 'tex')


@functools.lru_cache(maxsize=None)
def root(id): return next(r for r in ROOTS if os.path.isdir(f'{r}/tex/{id}') or os.path.isdir(f'{r}/ac/{id}'))
def scan(id, kind='diff', size=2048): T.DL = root(id); return T.scan(id, kind, size)
def blur(a, px): return ndi.gaussian_filter(a, (px, px, 0) if a.ndim == 3 else px, mode='wrap')
def unit(a): return (a - a.mean()) / (a.std() + 1e-6)


def tone(c, target, sat=1.0, con=1.0):
    """Shift a scan to a target average colour, keeping (or scaling) its contrast."""
    L = np.clip(lum(c) / lum(c).mean(), 1e-3, 8)[..., None]; hue = np.clip(c / (c.mean((0, 1)) + 1e-6) / L, .5, 2)
    c = L ** con * (1 + (hue - 1) * sat); return c / c.mean((0, 1)) * np.asarray(target, f32)


def noise(h, w, cell, beta=2.0, seed=0, octaves=6):
    """Fractal value noise on a ring, zero mean, unit variance. cell is the largest feature in pixels, or (down, across)."""
    r = np.random.default_rng(seed); out = np.zeros((h, w), f32); amp = 1.0; cy, cx = cell if np.ndim(cell) else (cell, cell)
    for _ in range(octaves):
        if min(cy, cx) < 1.5: break
        gh, gw = max(1, round(h / cy)), max(1, round(w / cx)); g = np.pad(r.standard_normal((gh, gw)).astype(f32), 3, 'wrap'); a, b = 3 + r.random(2)
        out += amp * np.asarray(Image.fromarray(g).resize((w, h), Image.BICUBIC, box=(b, a, b + gw, a + gh)), f32); amp *= 2 ** (-beta / 2); cy, cx = cy / 2, cx / 2
    return unit(out)


class Pen:
    """Draws a mask in metres. Whatever crosses an edge is drawn again on the far side."""
    def __init__(self, S, ss): self.S, self.ss = S, ss; self.kx, self.ky = S.w * ss / S.W, S.h * ss / S.H; self.k = self.kx; self.im = Image.new('L', (S.w * ss, S.h * ss), 0); self.d = ImageDraw.Draw(self.im)
    def copies(self, pts, r=0):
        p = np.asarray(pts, float).reshape(-1, 2); lo, hi = p.min(0) - r, p.max(0) + r
        for i in range(math.floor(lo[0] / self.S.W), math.floor(hi[0] / self.S.W) + 1):
            for j in range(math.floor(lo[1] / self.S.H), math.floor(hi[1] / self.S.H) + 1): yield [((x - i * self.S.W) * self.kx, (y - j * self.S.H) * self.ky) for x, y in p]
    def line(self, pts, w, v=255):
        for q in self.copies(pts, w): self.d.line(q, fill=int(v), width=max(1, round(w * self.k)), joint='curve')
    def poly(self, pts, v=255):
        for q in self.copies(pts): self.d.polygon(q, fill=int(v))
    def disc(self, x, y, a, b=None, v=255):
        b = a if b is None else b
        for q in self.copies([(x - a, y - b), (x + a, y + b)]): self.d.ellipse([*q[0], *q[1]], fill=int(v))
    def text(self, x, y, s, h, face, v=255, anchor='mm', stretch=1.0):
        f = ImageFont.truetype(face, max(4, int(h * self.ky))); l, t, r, b = f.getbbox(s, anchor=anchor); im = Image.new('L', (int(r - l) + 8, int(b - t) + 8), 0); ImageDraw.Draw(im).text((4 - l, 4 - t), s, font=f, fill=int(v), anchor=anchor)
        im = im.resize((max(1, int(im.width * stretch)), im.height), Image.LANCZOS); at = (int(x * self.kx + (l - 4) * stretch), int(y * self.ky + t - 4)); self.im.paste(255, at, im)


class Wrap(T.Surf):
    def __init__(self, W, H, ppm, seed=0):
        super().__init__(W, H, ppm, seed); self.X, self.Y = np.meshgrid((np.arange(self.w, dtype=f32) + .5) * W / self.w, (np.arange(self.h, dtype=f32) + .5) * H / self.h)

    def n(self, cell, seed, beta=2.0, oct=6): return noise(self.h, self.w, tuple(c * self.ppm for c in cell) if np.ndim(cell) else cell * self.ppm, beta, self.seed * 1000 + seed, oct)

    def grid(self, id, size, off=(0, 0), turn=False, warp=0, kinds=('diff', 'nor', 'rough'), aspect=1.0):
        """Plain repeat of a scan about `size` metres wide, squeezed so that it comes out whole. turn: a quarter round. aspect: the scan's height over its width."""
        X, Y = self.X + off[0], self.Y + off[1]; W, H = self.W, self.H
        if warp: X, Y = X + warp * self.n(1.0, 71, oct=3), Y + warp * self.n(1.0, 72, oct=3)
        if turn: X, Y, W, H = Y, X, H, W
        u, v = X * max(1, round(W / size)) / W, Y * max(1, round(H / size / aspect)) / H; out = []
        for k in kinds:
            a = bilinear(scan(id, k, self._res(size)), u, v)
            if k == 'nor' and turn: a = np.stack([-a[..., 1], -a[..., 0]], -1)
            out.append(a[..., :2] if k == 'nor' else a)
        return out

    def hexed(self, id, size, seed=0, cell=None, kinds=('diff', 'nor', 'rough'), spin=True, hard=5):
        """A scan spread without repeats: each point of a triangular net reads its own offset and turn, blended over soft edges. The net closes on itself."""
        cell = min(cell or size * .45, self.W / 2, self.H / 2); nx, ny = max(2, round(self.W / cell)), 2 * max(1, round(self.H / (cell * .866) / 2)); cx, cy = self.W / nx, self.H / ny
        b = self.Y / cy; a = self.X / cx - b / 2; ia, ib = np.floor(a).astype(int), np.floor(b).astype(int); fa, fb = a - ia, b - ib; up = fa + fb < 1; low = (~up).astype(int)
        tab = np.random.default_rng(seed + 991).random((ny, nx, 3)).astype(f32); res = self._res(size); ws, outs = 0, [0] * len(kinds)
        for i, j, w in ((ia + low, ib + low, np.where(up, 1 - fa - fb, fa + fb - 1)), (ia + 1, ib, np.where(up, fa, 1 - fb)), (ia, ib + 1, np.where(up, fb, 1 - fa))):
            q = np.floor_divide(j, ny); t = tab[j - q * ny, (i + q * (ny // 2)) % nx]; an = t[..., 2] * 2 * math.pi if spin else 0 * t[..., 2]; c, s = np.cos(an), np.sin(an)
            x, y = self.X - cx * (i + j / 2), self.Y - cy * j; u = ((x * c + y * s) / size + t[..., 0]).astype(f32); v = ((-x * s + y * c) / size + t[..., 1]).astype(f32); w = np.clip(w, 0, 1).astype(f32) ** hard; ws = ws + w
            for z, k in enumerate(kinds):
                p = bilinear(scan(id, k, res), u, v)
                # the pictures' green axis points up while y runs down, so a turn of the picture turns its slopes the other way
                if k == 'nor': p = np.stack([p[..., 0] * c + p[..., 1] * s, -p[..., 0] * s + p[..., 1] * c], -1)
                outs[z] = outs[z] + (p * w[..., None] if p.ndim == 3 else p * w)
        return [(o / (ws[..., None] if o.ndim == 3 else ws)).astype(f32) for o in outs]

    def wear(self, id, size, seed, soft=0.0, kind='diff', spin=True):
        """A mask source with real structure: a scan's own light and dark, zero mean, unit variance."""
        a = self.hexed(id, size, seed, cell=size * .7, kinds=(kind,), spin=spin)[0]; a = lum(a) if a.ndim == 3 else a; return unit(blur(a, soft * self.ppm) if soft else a)

    def draw(self, fn, ss=2, soft=0.0):
        p = Pen(self, ss); fn(p); a = np.asarray(p.im.resize((self.w, self.h), Image.BOX) if ss > 1 else p.im, f32) / 255; return blur(a, soft * self.ppm) if soft else a

    def dots(self, pts, soft=.0008): return self.draw(lambda p: [p.disc(*q) for q in pts], soft=soft)

    def near(self, x, y): return (self.X - x + self.W / 2) % self.W - self.W / 2, (self.Y - y + self.H / 2) % self.H - self.H / 2

    def nearest(self, pts, k=1, bend=None):
        """Distance to, and number of, the nearest k of some points, measured round the edges."""
        q = np.stack([self.X, self.Y], -1) + (0 if bend is None else bend); d, i = cKDTree(np.asarray(pts) % (self.W, self.H), boxsize=(self.W, self.H)).query(q.reshape(-1, 2) % (self.W * .9999999, self.H * .9999999), k=k, workers=1); s = (self.h, self.w) + ((k,) if k > 1 else ()); return d.reshape(s).astype(f32), i.reshape(s)

    def run(self, m, length, seed, wander=.02):
        """Smear a mask downward the way a run of water travels."""
        out, cur = m.copy(), m.copy(); step = max(1, int(.004 * self.ppm)); g = math.exp(-step / (length * self.ppm)); w = .5 + .5 * np.tanh(noise(1, self.w, (1, wander * self.ppm), .5, seed, 3)[0])
        for _ in range(int(length * self.ppm * 2.5 / step)): cur = np.roll(cur, step, 0) * (g * (.75 + .25 * w)); out = np.maximum(out, cur)
        return out

    def level(self, metres, k):
        """Takes out most of what is lighter or darker over a wide patch: that is the first thing an eye finds again when a picture repeats."""
        l = blur(lum(self.col), metres * self.ppm); self.col *= ((l.mean() / l) ** k)[..., None]

    def slope(self): return tuple((np.roll(self.hgt, -1, i) - np.roll(self.hgt, 1, i)) / 2 * k for i, k in ((0, self.h / self.H), (1, self.w / self.W)))

    def normal(self):
        gy, gx = self.slope(); n = np.stack([self.nor[..., 0] - gx, self.nor[..., 1] + gy, np.ones_like(gx)], -1); return n / np.linalg.norm(n, axis=-1, keepdims=True)

    def ao(self, r=.03, k=6.0):
        a = 1.0
        for q in (r / 3, r): a = a * np.clip(1 - k * np.clip(blur(self.hgt, q * self.ppm) - self.hgt, 0, None) / q, .25, 1)
        return a.astype(f32)

    def save(self, name, q=(80, 82, 74), half=True, steep=1.6):
        """Colour, normal, and occlusion/roughness/metal, the last at half size because nothing in it is fine. steep: no slope is painted steeper, a cliff in a picture only makes black specks in low sun."""
        os.makedirs(T.OUT, exist_ok=True); n = self.normal(); xy = n[..., :2] / np.maximum(n[..., 2:], 1e-3); l = np.linalg.norm(xy, axis=-1, keepdims=True); xy = xy * (np.tanh(l / steep) * steep / np.maximum(l, 1e-6)); n = np.concatenate([xy, np.ones_like(l)], -1); n /= np.linalg.norm(n, axis=-1, keepdims=True)
        o = np.stack([self.ao(), self.rgh, self.met], -1).clip(0, 1); d = np.random.default_rng(1); size = 0
        for k, a, z in (('d', srgb(self.col), q[0]), ('n', n * .5 + .5, q[1]), ('o', o, q[2])):
            im = Image.fromarray((np.clip(a, 0, 1) * 255 + d.random(a.shape, f32) * .999).astype(np.uint8))
            if k == 'o' and half: im = im.resize((self.w // 2, self.h // 2), Image.BOX)
            p = f'{T.OUT}/{name}_{k}.webp'; im.save(p, quality=z, method=6); size += os.path.getsize(p); print(name if k == 'd' else '', f'{k} {os.path.getsize(p) // 1024}K', end=' ', flush=True)
        print(f'{self.w}x{self.h} {self.ppm:.0f} px/m, colour {np.round(self.col.mean((0, 1)), 3).tolist()} total {size // 1024}K', flush=True)


def wander(a, b, amp, n, rng, rough=1.0):
    """A line between two points that strays the way a crack does: `amp` metres at most, in steps that are fractal."""
    t = np.linspace(0, 1, n); a, b = np.array(a, float), np.array(b, float); d = b - a; nrm = np.array([-d[1], d[0]]) / (np.hypot(*d) + 1e-9); w = np.zeros(n); amp_, m = amp, 3
    while m < n: k = rng.standard_normal(m); w += np.interp(t, np.linspace(0, 1, m), k) * amp_; amp_ *= .5 * rough; m = m * 2 - 1
    w -= w[0] + (w[-1] - w[0]) * t; return a + d * t[:, None] + nrm * w[:, None]


# --- bricks -----------------------------------------------------------------------------------------------------------------------------

@functools.lru_cache(maxsize=None)
def bricks(id, metres, by='disp', lo=-.35, px=2048):
    """Every whole brick in a scan that is `metres` wide: a picture of their numbers, and for each its middle and size in metres, stretchers and headers apart."""
    c = scan(id, 'diff', px); ppm = c.shape[1] / metres; high = lambda a: unit(ndi.gaussian_filter(a, .0016 * ppm, mode='wrap') - ndi.gaussian_filter(a, .05 * ppm, mode='wrap'))
    a = high(scan(id, 'disp', px))
    if by == 'mix': a = unit(a + high((c[..., 0] - c[..., 2]) / (lum(c) + .02)) - .7 * high(lum(c)))
    m = ndi.binary_fill_holes(ndi.binary_opening(a > lo, iterations=max(1, int(.004 * ppm)))); L, n = ndi.label(m); out = dict(s=[], h=[])
    for i, sl in enumerate(ndi.find_objects(L), 1):
        y0, y1, x0, x1 = sl[0].start, sl[0].stop, sl[1].start, sl[1].stop; w, h = (x1 - x0) / ppm, (y1 - y0) / ppm
        if min(y0, x0) < 3 or max(y1, x1) > a.shape[0] - 3 or not .048 < h < .082 or (L[sl] == i).mean() < .74: continue
        k = 's' if 2.6 < w / h < 5 else 'h' if 1.3 < w / h < 2.4 else None
        if k: out[k].append((i, (x0 + x1) / 2 / ppm, (y0 + y1) / 2 / ppm, w, h))
    return L, out, ppm


def bond(S, kind, course=.075):
    """Where the bricks go: (row, middle x, 's' or 'h'), for a surface that holds whole periods."""
    rows = round(S.H / course); out = []
    for j in range(rows):
        if kind == 'flemish': n = round(S.W / .3375); out += [(j, (i + (j % 2) / 2) * .3375, 's') for i in range(n)] + [(j, (i + .5 + (j % 2) / 2) * .3375, 'h') for i in range(n)]
        elif kind == 'stretcher': out += [(j, (i + (j % 2) / 2) * .225, 's') for i in range(round(S.W / .225))]
        elif kind == 'english': out += [(j, i * .225, 's') for i in range(round(S.W / .225))] if j % 2 else [(j, i * .1125, 'h') for i in range(round(S.W / .1125))]
        elif kind == 'garden': out += [(j, (i + (j % 4 % 2) / 2) * .225, 's') for i in range(round(S.W / .225))] if j % 4 else [(j, i * .1125, 'h') for i in range(round(S.W / .1125))]
    return out


def member(L, i, x, y):
    """How much of each point, in pixels of the picture of numbers, belongs to brick i."""
    x, y = x - .5, y - .5; x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int); fx, fy = x - x0, y - y0; h, w = L.shape; at = lambda a, b: (L[(y0 + b) % h, (x0 + a) % w] == i)
    return ((at(0, 0) * (1 - fx) + at(1, 0) * fx) * (1 - fy) + (at(0, 1) * (1 - fx) + at(1, 1) * fx) * fy).astype(f32)


def lay_bricks(S, sources, where, seed, course=.075, slack=(.0016, .0014, .25), relief=.004, spread=1.0):
    """Lays real bricks, cut out of scans, in a bond of our own. sources: ((scan, metres wide, how to find them, how high they start, share), ...).

    Returns a dict of pictures: mask (1 on brick), col (each scan's bricks average 1), nor, rgh, hgt (metres, about zero), id (brick number, joints go to the nearest), lx, ly (metres from the brick's middle).
    """
    R = np.random.default_rng(seed); packs = []
    for id, metres, by, lo, share in sources:
        px = min(2048, 2 ** math.ceil(math.log2(metres * S.ppm * 1.3))); L, B, ppm = bricks(id, metres, by, lo); c, n, h, r = (scan(id, k, px) for k in ('diff', 'nor', 'disp', 'rough')); L2 = L[::L.shape[0] // px, ::L.shape[1] // px]
        every = [b[0] for k in 'sh' for b in B[k]]; mean = c[np.isin(L2, every)].mean(0); hd = h - ndi.gaussian_filter(h, .05 * px / metres, mode='wrap'); hd = hd / (hd[np.isin(L2, every)].std() + 1e-6); packs.append((c, n, hd, r, L2, B, px / metres, mean, share))
    P = np.array([p[-1] for p in packs], float); P /= P.sum(); Z = lambda *s: np.zeros((S.h, S.w, *s), f32); o = dict(mask=Z(), col=Z(3), nor=Z(2), rgh=Z() + .9, hgt=Z(), id=np.zeros((S.h, S.w), np.int32), lx=Z(), ly=Z()); kx, ky = S.w / S.W, S.h / S.H
    for q, (j, x, k) in enumerate(where):
        w = .215 if k == 's' else .1025; c, n, hd, r, L, B, ppm, mean, _ = packs[R.choice(len(packs), p=P)]; src = B[k] or B['s']; i, sx, sy, sw, sh = src[R.integers(len(src))]; cut = k == 'h' and not B['h']
        x, y = x + R.normal(0, slack[0]), (j + .5) * course + R.normal(0, slack[1]); w2, h2 = w * (1 + R.normal(0, .008)), .065 * (1 + R.normal(0, .02)); an = math.radians(R.normal(0, slack[2])); fx, fy = R.choice([-1, 1]), R.choice([-1, 1])
        hw, hh = w / 2 + .005 + 2 / kx, course / 2 + 2 / ky; X = np.arange(math.floor((x - hw) * kx), math.ceil((x + hw) * kx) + 1); Y = np.arange(math.floor((y - hh) * ky), math.ceil((y + hh) * ky) + 1); gx, gy = np.meshgrid((X + .5) / kx - x, (Y + .5) / ky - y); lx, ly = gx + an * gy, gy - an * gx
        v = sy + fy * ly * sh / h2; ix = np.ix_(Y % S.h, X % S.w); g = lambda im, u: bilinear(im, u * ppm / im.shape[1], v * ppm / im.shape[0])
        if cut:     # a header out of a stretcher: its two ends, joined in the middle
            t = smooth(-.012, .012, lx); d = (sw - w2) / 2; ua, ub = sx + fx * (lx - d), sx + fx * (lx + d); f = lambda im: (lambda a, b: a + (b - a) * (t[..., None] if a.ndim == 3 else t))(g(im, ua), g(im, ub))
        else: u = sx + fx * lx * sw / w2; f = lambda im, u=u: g(im, u)
        inside = lambda u: member(L, i, u * ppm, v * ppm); m = smooth(.25, .75, inside(ua) + (inside(ub) - inside(ua)) * t if cut else inside(u)) * smooth(w2 / 2 + .004, w2 / 2 + .001, np.abs(lx)) * smooth(h2 / 2 + .004, h2 / 2 + .001, np.abs(ly)); m3 = m[..., None]; nn = f(n)[..., :2] * np.array([fx, fy], f32)
        for key, val in (('col', f(c) / mean), ('nor', nn), ('rgh', f(r)), ('hgt', f(hd) * relief / 4)): a = o[key]; mm = m3 if val.ndim == 3 else m; a[ix] = a[ix] * (1 - mm) + val * mm
        o['mask'][ix] = np.maximum(o['mask'][ix], m); near = (np.abs(lx) < w / 2 + .0055) & (np.abs(ly) < course / 2 + .0005)
        for key, val in (('id', np.full(m.shape, q)), ('lx', lx), ('ly', ly)): a = o[key][ix]; a[near] = val[near]; o[key][ix] = a
    return o


# --- slabs, blocks, tiles ---------------------------------------------------------------------------------------------------------------

def patch(S, ids, lx, ly, id, size, seed, turn=True, kinds=('diff', 'nor', 'rough')):
    """A scan read separately by every block: its own place in the picture and, with turn, its own quarter round."""
    R = np.random.default_rng(seed); n = int(ids.max()) + 1; t = R.random((n, 2)).astype(f32); q = (R.integers(0, 4, n) if turn else np.zeros(n, int)); c, s = np.array([1, 0, -1, 0], f32)[q][ids], np.array([0, 1, 0, -1], f32)[q][ids]
    u = (lx * c + ly * s) / size + t[ids, 0]; v = (-lx * s + ly * c) / size + t[ids, 1]; out = []
    for k in kinds:
        a = bilinear(scan(id, k, S._res(size)), u, v)
        if k == 'nor': a = np.stack([a[..., 0] * c + a[..., 1] * s, -a[..., 0] * s + a[..., 1] * c], -1)
        out.append(a)
    return out


def rows(S, lengths, py, gap, seed, slack=.001, r=.004):
    """Courses of slabs across the surface. lengths: for each course (where it starts, the lengths along it). Returns id, lx, ly, distance in from the edge, sizes."""
    R = np.random.default_rng(seed); row = np.minimum((S.Y / py).astype(int), len(lengths) - 1); ids = np.zeros((S.h, S.w), np.int32); lx = np.zeros((S.h, S.w), f32); hx = lx.copy(); n = 0; size = []
    for j, (x0, ls) in enumerate(lengths):
        e = np.cumsum([0] + list(ls)); s = slice(np.searchsorted(S.Y[:, 0], j * py), np.searchsorted(S.Y[:, 0], (j + 1) * py)); x = (S.X[0] - x0) % S.W; k = np.clip(np.searchsorted(e, x, 'right') - 1, 0, len(ls) - 1); ids[s] = n + k; lx[s] = x - (e[k] + np.asarray(ls)[k] / 2); hx[s] = np.asarray(ls)[k] / 2; n += len(ls); size += [(l, py) for l in ls]
    j = R.normal(0, slack, (n, 4)).astype(f32); ly = S.Y - (row + .5) * py; ax, ay = np.abs(lx + j[ids, 0]) - hx + gap / 2 + j[ids, 1], np.abs(ly + j[ids, 2]) - py / 2 + gap / 2 + j[ids, 3]
    ed = -(np.hypot(np.maximum(ax + r, 0), np.maximum(ay + r, 0)) + np.minimum(np.maximum(ax, ay) + r, 0) - r); return ids, lx, ly, ed.astype(f32), np.array(size)


def even(S, px, py, shift=.5): n = round(S.W / px); return [((j % 2) * shift * px, [px] * n) for j in range(round(S.H / py))]


def tilt(S, ids, lx, ly, s, seed, step=0.0):
    """Every block lies a little out of true: its own lean and its own height."""
    R = np.random.default_rng(seed); n = int(ids.max()) + 1; a = R.normal(0, s, (n, 2)).astype(f32); h = R.normal(0, step, n).astype(f32); S.nor[..., 0] += a[ids, 0]; S.nor[..., 1] += a[ids, 1]; S.hgt += h[ids]
