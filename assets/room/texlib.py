"""Numpy tools for painting surfaces in real units out of scans, noise and drawn marks."""
import io, functools, glob, math, os
from concurrent.futures import ThreadPoolExecutor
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


def broad(a, sigma):
    """Gaussian blur for wide sigmas, done on a small copy."""
    q = max(1, int(sigma / 3)); h, w = a.shape
    if q == 1: return ndi.gaussian_filter(a, sigma)
    s = np.asarray(Image.fromarray(a).resize((max(2, w // q), max(2, h // q)), Image.BOX), f32); return np.asarray(Image.fromarray(ndi.gaussian_filter(s, sigma / q, mode='nearest')).resize((w, h), Image.BICUBIC), f32)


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
        cell = cell or size * .45; tab = np.random.default_rng(seed + 991).random((64, 64, 3)).astype(f32); res = self._res(size); maps = [scan(id, k, res) for k in kinds]; outs = [np.empty((self.h, self.w) + ((2,) if k == 'nor' else m.shape[2:]), f32) for k, m in zip(kinds, maps)]

        def band(y0):
            s = np.s_[y0:y0 + 256]; X, Y = self.X[s], self.Y[s]; a = X / cell + Y / cell / math.sqrt(3); b = 2 * Y / cell / math.sqrt(3); ia, ib = np.floor(a), np.floor(b); fa, fb = a - ia, b - ib; up = fa + fb < 1; ws, acc = 0, [0] * len(kinds)
            for i, j, w in ((ia + (~up), ib + (~up), np.where(up, 1 - fa - fb, fa + fb - 1)), (ia + 1, ib, np.where(up, fa, 1 - fb)), (ia, ib + 1, np.where(up, fb, 1 - fa))):
                t = tab[i.astype(int) % 64, j.astype(int) % 64]; an = t[..., 2] * (2 * math.pi if spin else 0); c, z = np.cos(an), np.sin(an); u = (X * c + Y * z) / size + t[..., 0]; v = (-X * z + Y * c) / size + t[..., 1]; w = np.clip(w, 0, 1).astype(f32) ** 4; ws = ws + w
                for q, k in enumerate(kinds):
                    a = bilinear(maps[q], u, v)
                    if k == 'nor': a = np.stack([a[..., 0] * c + a[..., 1] * z, -a[..., 0] * z + a[..., 1] * c], -1)
                    acc[q] = acc[q] + (a * w[..., None] if a.ndim == 3 else a * w)
            for o, q in zip(outs, acc): o[s] = q / (ws[..., None] if q.ndim == 3 else ws)
        with ThreadPoolExecutor(3) as pool: list(pool.map(band, range(0, self.h, 256)))
        return outs

    def wear(self, id, size, seed, blur=0.0, kind='diff'):
        """A mask source with real structure: a scan's own light and dark, zero mean, unit variance."""
        a = self.hexed(id, size, seed, cell=size * .7, kinds=(kind,))[0]; a = lum(a) if a.ndim == 3 else a
        if blur: a = ndi.gaussian_filter(a, blur * self.ppm)
        return (a - a.mean()) / (a.std() + 1e-6)

    def calm(self, c, k=.7, fine=.012, wide=.45):
        """Takes out the cloudy middle sizes a scan brings along, between `fine` and `wide` metres, and keeps its grain."""
        L = lum(c); return c * np.clip((broad(L, wide * self.ppm) + 1e-4) / (broad(L, fine * self.ppm) + 1e-4), .4, 2.5)[..., None] ** k

    def trowel(self, seed, n, size=.28, r0=.5, r1=1.1, lean=.5):
        """Overlapping fans of a finishing trowel: tone about -1..1 and the fine ridges at each edge of a pass, 0..1."""
        R = np.random.default_rng(seed); tone, ridge = np.zeros((self.h, self.w), f32), np.zeros((self.h, self.w), f32); half = size / 2
        for _ in range(n):
            x, y, r, a, da = R.uniform(-.2, self.W + .2), R.uniform(-.2, self.H + .2), R.uniform(r0, r1), R.normal(0, lean), R.uniform(.25, .62); cx, cy = x - r * math.sin(a), y + r * math.cos(a)
            x0, x1, y0, y1 = [int(np.clip(v * self.ppm, 0, m)) for v, m in ((x - .75, self.w), (x + .75, self.w), (y - .55, self.h), (y + .55, self.h))]
            if x1 - x0 < 4 or y1 - y0 < 4: continue
            s = np.s_[y0:y1, x0:x1]; dx, dy = self.X[s] - cx, self.Y[s] - cy; q = np.hypot(dx, dy); u = (q - r) / half; an = np.arctan2(dx, -dy) - a; an = (an + math.pi) % (2 * math.pi) - math.pi; end = smooth(da, da - .10, np.abs(an)); m = smooth(1.02, .97, np.abs(u)) * end
            side = R.choice([-1, 1]); g = R.normal(0, .55) + .35 * side * u + .25 * np.sin(an * R.uniform(3, 9) + R.uniform(0, 6)); tone[s] = tone[s] * (1 - .8 * m) + g * .8 * m
            e = (np.exp(-((u - side) * half / .0016) ** 2) + .4 * np.exp(-((u + side) * half / .0014) ** 2)) * end * R.uniform(.2, 1) * (.6 + .4 * np.sin(an * R.uniform(20, 60))); ridge[s] = np.maximum(ridge[s] * (1 - .75 * m), e)
        return tone, ridge

    def roller(self, seed, width=.235, lean=0.0):
        """Vertical strokes of a paint roller: tone about -1..1, laps between strokes 0..1 and the stipple of its pile."""
        R = np.random.default_rng(seed); x = self.X + lean * self.Y + .006 * self.n(1.2, seed % 97 + 200, oct=2); k = np.floor(x / width).astype(int); f = x / width - k; t = R.normal(0, 1, k.max() + 3)[k]; along = noise(self.h // 8 + 1, k.max() + 3, .5 * self.ppm / 8, 2, seed, 3)
        along = np.asarray(Image.fromarray(along).resize((k.max() + 3, self.h), Image.BICUBIC), f32)[np.arange(self.h)[:, None], k]; lap = np.exp(-(np.minimum(f, 1 - f) * width / .007) ** 2); pile = noise(self.h, self.w, .007 * self.ppm, .6, seed + 1, 2) if self.ppm * .007 > 1.5 else np.zeros_like(x)
        return .6 * t + .5 * along, lap, pile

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
        # A sharp reflection shows every step of roughness, and the lossy packer turns fine noise into squares. So no noise here, and glossy things are packed without loss.
        im, b = Image.fromarray((np.clip(o, 0, 1) * 255 + .5).astype(np.uint8)), io.BytesIO(); im.save(b, 'WEBP', **(dict(lossless=True, method=5) if np.median(rgh) < .2 else dict(quality=95 if np.median(rgh) < .42 else quality - 6, method=5)))
        with open(f'{OUT}/{name}_o.webp', 'wb') as f: f.write(b.getvalue())
    print(name, [f'{os.path.getsize(p)//1024}K' for p in sorted(glob.glob(f'{OUT}/{name}_*.webp'))], flush=True)


def font(size, bold=True):
    for p in ('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf', '/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf'):
        if os.path.exists(p): return ImageFont.truetype(p, size)
    return ImageFont.load_default(size)


# capitals as a hand makes them: strokes on a grid 4 wide and 6 tall, y down
STROKES = {k: [[(int(p[0]), int(p[1])) for p in t.split(',')] for t in v.split()] for k, v in {
    'A': '06,20,46 14,34', 'B': '00,06 00,30,41,32,03 03,33,44,35,06', 'C': '41,20,02,04,26,45', 'D': '00,06 00,20,42,44,26,06', 'E': '40,00,06,46 03,33', 'F': '40,00,06 03,33', 'G': '41,20,02,04,26,44,24', 'H': '00,06 40,46 03,43',
    'I': '20,26', 'J': '40,44,26,05', 'K': '00,06 40,03,46', 'L': '00,06,46', 'M': '06,00,23,40,46', 'N': '06,00,46,40', 'O': '20,02,04,26,44,42,20', 'P': '06,00,30,41,32,03', 'Q': '20,02,04,26,44,42,20 24,46', 'R': '06,00,30,41,32,03 23,46',
    'S': '41,20,01,13,34,45,26,05', 'T': '00,40 20,26', 'U': '00,04,26,44,40', 'V': '00,26,40', 'W': '00,16,22,36,40', 'X': '00,46 40,06', 'Y': '00,23 40,23,26', 'Z': '00,40,06,46',
    '0': '20,02,04,26,44,42,20', '1': '11,20,26', '2': '01,20,41,42,06,46', '3': '01,20,41,23,44,26,05', '4': '30,04,44 32,36', '5': '40,10,03,33,44,35,06', '6': '30,03,05,26,45,34,04', '7': '00,40,16', '8': '20,01,12,34,45,26,05,14,32,41,20', '9': '42,23,02,11,30,41,36',
    '/': '40,06', '.': '16,26', '-': '03,33', '+': '03,43 21,25', 'x': '02,36 32,06', 'c': '32,03,05,36', '>': '03,53 31,53,35'}.items()}


def scrawl(d, xy, t, h, wd, seed, fill=255, slope=-.04):
    """Writes t in capitals h pixels tall the way a joiner does with a flat pencil: uneven, leaning, closing no corner neatly. xy is the top left."""
    r = np.random.default_rng(seed); x, y = xy; u = h / 6
    for ch in t:
        if ch == ' ': x += 3.2 * u; continue
        k, up, w = r.normal(1, .07), r.normal(0, .35) * u, r.normal(.98, .10); lean = .14 + r.normal(0, .05)
        for st in STROKES[ch]:
            p = np.array(st, float) + r.normal(0, .17, (len(st), 2)); p[0] += r.normal(0, .12, 2); p[-1] += (p[-1] - p[-2]) * r.uniform(-.03, .10); i = np.linspace(0, len(p) - 1, 9 * len(p)); j = np.minimum(i.astype(int), len(p) - 2); f = i - j
            q = p[j] * (1 - f)[:, None] + p[j + 1] * f[:, None]
            if len(p) > 4: q[1:-1] = (q[:-2] + 2 * q[1:-1] + q[2:]) / 4; q[2:-2] = (q[:-4] + q[1:-3] + 2 * q[2:-2] + q[3:-1] + q[4:]) / 6
            q = np.stack([x + (q[:, 0] * w + (6 - q[:, 1]) * lean) * u * k, y + up + q[:, 1] * u * k + (x - xy[0]) * slope], 1); v = fill * r.uniform(.72, 1)
            for a, b in zip(q[:-1], q[1:]): d.line([tuple(a), tuple(b)], fill=int(v * r.uniform(.8, 1)), width=max(1, int(wd * r.uniform(.8, 1.15) + .5)))
        x += (2.4 if ch in 'I1.' else 5.4) * u * w * k + r.normal(.2, .25) * u


def wander(x0, y0, x1, y1, amp, n, rng):
    """A hand-drawn line between two points."""
    t = np.linspace(0, 1, n); d = np.array([x1 - x0, y1 - y0]); ln = np.hypot(*d) + 1e-9; nrm = np.array([-d[1], d[0]]) / ln
    w = np.cumsum(rng.standard_normal(n)); w = (w - np.linspace(w[0], w[-1], n)) / (math.sqrt(n) + 1e-9) * amp
    return [(x0 + d[0] * a + nrm[0] * b, y0 + d[1] * a + nrm[1] * b) for a, b in zip(t, w)]
