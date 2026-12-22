"""Street seen through the shop windows: Poly Haven "urban_street_04" (CC0), sun taken out and turned to the middle.
street.py in.hdr out.webp ; stores the fourth root of radiance / 12."""
import sys
import numpy as np
from PIL import Image

SUN_AZ = 35.95      # degrees from the centre of the file, measured by assets/room/scene.py


def read_hdr(path):
    b = open(path, 'rb').read(); at = b.index(b'\n\n') + 2; end = b.index(b'\n', at); _, h, _, w = b[at:end].split(); h, w = int(h), int(w)
    d = np.frombuffer(b, np.uint8, offset=end + 1); out = np.zeros((h, w, 4), np.uint8); i = 0
    for y in range(h):
        assert d[i] == 2 and d[i + 1] == 2; i += 4
        for c in range(4):
            x = 0
            while x < w:
                n = int(d[i]); i += 1
                if n > 128: out[y, x:x + n - 128, c] = d[i]; i += 1; x += n - 128
                else: out[y, x:x + n, c] = d[i:i + n]; i += n; x += n
    f = out.astype(np.float32); return f[..., :3] * np.exp2(f[..., 3:] - 136)


a = read_hdr(sys.argv[1]); L = a @ np.array([.2126, .7152, .0722], np.float32); a *= np.minimum(1, 12 / np.maximum(L, 1e-6))[..., None]
h, w = a.shape[:2]; a = np.roll(a, -round(SUN_AZ / 360 * w), 1); k = h // 512; a = a[:k * 512, :k * 1024].reshape(512, k, 1024, k, 3).mean((1, 3))
print(a.shape, 'mean', a.mean((0, 1)), 'middle', a[250, 512])
Image.fromarray(np.round(np.clip(a / 12, 0, 1) ** .25 * 255).astype(np.uint8)).save(sys.argv[2], quality=88, method=6)
