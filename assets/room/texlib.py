"""Numpy tools for painting surfaces in real units out of scans, noise and drawn marks."""
import functools, glob, math, os
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage as ndi

DL = '/tmp/dl/room'
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'web', 'public', 'assets', 'room', 'tex')
f32 = np.float32
PREVIEW = float(os.environ.get('PREVIEW', 1))


def lin(c): c = np.asarray(c, f32); return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4).astype(f32)
def srgb(c): c = np.clip(c, 0, 1); return np.where(c <= .0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - .055).astype(f32)
def hexc(s): return lin(np.array([int(s[i:i + 2], 16) for i in (0, 2, 4)]) / 255)
def lum(c): return c @ np.array([.2126, .7152, .0722], f32)
def smooth(a, b, x): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def mix(a, b, t): t = t[..., None] if np.ndim(a) == 3 and np.ndim(t) == 2 else t; return a * (1 - t) + b * t


@functools.lru_cache(maxsize=10)
def scan(id, kind='diff', size=2048):
    """A scan channel as float32, linear for colour, 0..1 for data, -1..1 for normals."""
    if os.path.isdir(f'{DL}/tex/{id}'): p = f'{DL}/tex/{id}/{kind}.jpg'
    else:
        n = {'diff': 'Color', 'nor': 'NormalGL', 'rough': 'Roughness', 'disp': 'Displacement', 'opacity': 'Opacity'}[kind]
        p = glob.glob(f'{DL}/ac/{id}/*_{n}.*')[0]
    im = Image.open(p)
    if im.mode in ('I;16', 'I', 'F'): a = np.asarray(im, f32); a /= max(a.max(), 1); im = Image.fromarray((a * 255).astype(np.uint8))
    im = im.convert('RGB' if kind in ('diff', 'nor') else 'L')
    if max(im.size) > size: im = im.resize((size * im.width // max(im.size), size * im.height // max(im.size)), Image.LANCZOS)
    a = np.asarray(im, f32) / 255
    if kind == 'diff': return lin(a)
    if kind == 'nor': return a * 2 - 1
    return a


def bilinear(img, u, v):
    """Wrapping bilinear lookup, u and v in texture repeats, v down."""
    h, w = img.shape[:2]; x = (u * w - .5) % w; y = (v * h - .5) % h
    x0 = np.floor(x).astype(np.int32); y0 = np.floor(y).astype(np.int32); fx = (x - x0).astype(f32); fy = (y - y0).astype(f32)
    x0 %= w; y0 %= h; x1 = (x0 + 1) % w; y1 = (y0 + 1) % h
    if img.ndim == 3: fx, fy = fx[..., None], fy[..., None]
    return (img[y0, x0] * (1 - fx) + img[y0, x1] * fx) * (1 - fy) + (img[y1, x0] * (1 - fx) + img[y1, x1] * fx) * fy


def noise(h, w, cell, beta=2.0, seed=0, octaves=6):
    """Fractal value noise, zero mean, unit variance. cell is the largest feature in pixels."""
    r = np.random.default_rng(seed); out = np.zeros((h, w), f32); amp = 1.0
    for _ in range(octaves):
        if cell < 1.5: break
        gh, gw = int(h / cell) + 4, int(w / cell) + 4; g = r.standard_normal((gh, gw)).astype(f32)
        out += amp * ndi.map_coordinates(g, np.meshgrid(np.arange(h) / cell + 1 + r.random(), np.arange(w) / cell + 1 + r.random(), indexing='ij'), order=2, mode='reflect').astype(f32) \
            if h * w < 2_000_000 else amp * np.asarray(Image.fromarray(g).resize((int(gw * cell), int(gh * cell)), Image.BICUBIC), f32)[:h, :w]
        amp *= 2 ** (-beta / 2); cell /= 2
    return (out - out.mean()) / (out.std() + 1e-6)


class Surf:
    """A rectangle of wall or floor, W by H metres, painted at ppm pixels per metre. Origin top left."""

    def __init__(self, W, H, ppm, seed=0):
        ppm = ppm * PREVIEW; self.W, self.H, self.ppm = W, H, ppm; self.w, self.h = int(round(W * ppm)), int(round(H * ppm)); self.seed = seed
        self.X, self.Y = np.meshgrid((np.arange(self.w, dtype=f32) + .5) / ppm, (np.arange(self.h, dtype=f32) + .5) / ppm)
        self.col = np.full((self.h, self.w, 3), .3, f32); self.rgh = np.full((self.h, self.w), .8, f32)
        self.hgt = np.zeros((self.h, self.w), f32); self.nor = np.zeros((self.h, self.w, 2), f32); self.met = np.zeros((self.h, self.w), f32)

    def n(self, cell, seed, beta=2.0, oct=6): return noise(self.h, self.w, cell * self.ppm, beta, self.seed * 1000 + seed, oct)

    def grid(self, id, size, off=(0, 0), rot=0, warp=0, kinds=('diff', 'nor', 'rough')):
        """Plain repeat of a scan `size` metres wide."""
        c, s = math.cos(rot), math.sin(rot); X, Y = self.X + off[0], self.Y + off[1]
        if warp: X = X + warp * self.n(1.0, 71, oct=3); Y = Y + warp * self.n(1.0, 72, oct=3)
        u, v = (X * c + Y * s) / size, (-X * s + Y * c) / size; out = []
        for k in kinds:
            a = bilinear(scan(id, k, self._res(size)), u, v)
            if k == 'nor': nx, ny = a[..., 0], a[..., 1]; a = np.stack([nx * c + ny * s, -nx * s + ny * c], -1)
            out.append(a)
        return out

    def _res(self, size): return max(64, min(2048, 2 ** math.ceil(math.log2(size * self.ppm * 1.01))))

    def hexed(self, id, size, seed=0, cell=None, kinds=('diff', 'nor', 'rough'), spin=True):
        """A scan spread without repeats: each hexagon reads its own offset and turn, blended over soft edges."""
        cell = cell or size * .45; r = np.random.default_rng(seed + 991); X, Y = self.X / cell, self.Y / cell
        a = X + Y / math.sqrt(3); b = 2 * Y / math.sqrt(3); ia, ib = np.floor(a), np.floor(b); fa, fb = a - ia, b - ib
        up = fa + fb < 1
        tri = [(ia + (~up), ib + (~up), np.where(up, 1 - fa - fb, fa + fb - 1)), (ia + 1, ib, np.where(up, fa, 1 - fb)), (ia, ib + 1, np.where(up, fb, 1 - fa))]
        tab = r.random((64, 64, 3)); ws, outs = 0, [0] * len(kinds)
        res = self._res(size)
        base = scan(id, 'diff', res); mean = base.mean((0, 1)); L = lum(base); lo = ndi.gaussian_filter(L, res / 24, mode='wrap')
        for i, j, w in tri:
            t = tab[i.astype(int) % 64, j.astype(int) % 64]; an = (t[..., 2] * 2 * math.pi if spin else 0 * t[..., 2]).astype(f32); c, s = np.cos(an), np.sin(an)
            u = (self.X * c + self.Y * s) / size + t[..., 0]; v = (-self.X * s + self.Y * c) / size + t[..., 1]
            w = np.clip(w, 0, 1).astype(f32) ** 4; ws = ws + w
            for q, k in enumerate(kinds):
                a = bilinear(scan(id, k, res), u.astype(f32), v.astype(f32))
                if k == 'nor': a = np.stack([a[..., 0] * c + a[..., 1] * s, -a[..., 0] * s + a[..., 1] * c], -1)
                outs[q] = outs[q] + (a * w[..., None] if a.ndim == 3 else a * w)
        return [o / (ws[..., None] if o.ndim == 3 else ws) for o in outs]

    def wear(self, id, size, seed, blur=0.0, kind='diff'):
        """A mask source with real structure: a scan's own light and dark, zero mean, unit variance."""
        a = self.hexed(id, size, seed, cell=size * .7, kinds=(kind,))[0]; a = lum(a) if a.ndim == 3 else a
        if blur: a = ndi.gaussian_filter(a, blur * self.ppm)
        return (a - a.mean()) / (a.std() + 1e-6)

    def lay(self, col=None, rgh=None, nor=None, hgt=None, mask=1.0, nor_add=False):
        m = mask if np.ndim(mask) else np.full((self.h, self.w), mask, f32); m3 = m[..., None]
        if col is not None: self.col = self.col * (1 - m3) + np.asarray(col, f32) * m3
        if rgh is not None: self.rgh = self.rgh * (1 - m) + rgh * m
        if nor is not None: self.nor = self.nor * (1 if nor_add else 1 - m3) + nor * m3
        if hgt is not None: self.hgt = self.hgt + hgt * m

    def draw(self, fn, ss=2, blur=0.0):
        """Run fn(ImageDraw, k) on a mask canvas, k pixels per metre, and return it 0..1."""
        if self.w * ss > 9000: ss = 1
        im = Image.new('L', (self.w * ss, self.h * ss), 0); fn(ImageDraw.Draw(im), self.ppm * ss)
        a = np.asarray(im.resize((self.w, self.h), Image.BOX) if ss > 1 else im, f32) / 255
        return ndi.gaussian_filter(a, blur * self.ppm) if blur else a

    def decal(self, img, x, y, wm, hm, rot=0.0):
        """Place an array over the surface, centre x, y, and return (values, inside mask)."""
        c, s = math.cos(rot), math.sin(rot); dx, dy = self.X - x, self.Y - y
        u, v = (dx * c + dy * s) / wm + .5, (-dx * s + dy * c) / hm + .5; inside = (u > 0) & (u < 1) & (v > 0) & (v < 1)
        out = np.zeros(self.X.shape + img.shape[2:], f32); ys, xs = np.where(inside)
        if len(ys):
            y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
            out[y0:y1, x0:x1] = bilinear(img, np.clip(u[y0:y1, x0:x1], .001, .999), np.clip(v[y0:y1, x0:x1], .001, .999))
            out[~inside] = 0
        return out, inside

    def normal(self):
        gy, gx = np.gradient(self.hgt * self.ppm); nx, ny = self.nor[..., 0] - gx, self.nor[..., 1] + gy
        n = np.stack([nx, ny, np.ones_like(nx)], -1); return n / np.linalg.norm(n, axis=-1, keepdims=True)

    def ao(self, r=.03, k=6.0):
        """Cheap cavity term from the painted height."""
        a = 1.0
        for q in (r / 3, r): a = a * np.clip(1 - k * np.clip(ndi.gaussian_filter(self.hgt, q * self.ppm) - self.hgt, 0, None) / q, .25, 1)
        return a.astype(f32)

    def save(self, name, quality=86, ao=True): save(name, self.col, self.normal(), self.rgh, self.met, self.ao() if ao else None, quality)


def save(name, col, nrm=None, rgh=None, met=None, ao=None, quality=86):
    os.makedirs(OUT, exist_ok=True); d = np.random.default_rng(1)
    q8 = lambda a: (np.clip(a, 0, 1) * 255 + d.random(a.shape, f32) * .999).astype(np.uint8)
    if col is not None: Image.fromarray(q8(srgb(col))).save(f'{OUT}/{name}_d.webp', quality=quality, method=5)
    if nrm is not None: Image.fromarray(q8(nrm * .5 + .5)).save(f'{OUT}/{name}_n.webp', quality=min(quality + 4, 95), method=5)
    if rgh is not None:
        o = np.stack([ao if ao is not None else np.ones_like(rgh), rgh, met if met is not None else np.zeros_like(rgh)], -1)
        Image.fromarray(q8(o)).save(f'{OUT}/{name}_o.webp', quality=quality - 6, method=5)
    print(name, [f'{os.path.getsize(p)//1024}K' for p in sorted(glob.glob(f'{OUT}/{name}_*.webp'))], flush=True)


def font(size, bold=True):
    for p in ('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf', '/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf'):
        if os.path.exists(p): return ImageFont.truetype(p, size)
    return ImageFont.load_default(size)


def wander(x0, y0, x1, y1, amp, n, rng):
    """A hand-drawn line between two points."""
    t = np.linspace(0, 1, n); d = np.array([x1 - x0, y1 - y0]); ln = np.hypot(*d) + 1e-9; nrm = np.array([-d[1], d[0]]) / ln
    w = np.cumsum(rng.standard_normal(n)); w = (w - np.linspace(w[0], w[-1], n)) / (math.sqrt(n) + 1e-9) * amp
    return [(x0 + d[0] * a + nrm[0] * b, y0 + d[1] * a + nrm[1] * b) for a, b in zip(t, w)]
