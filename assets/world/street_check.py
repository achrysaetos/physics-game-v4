"""Checks the street's painted sets: that each wraps, none holds a mark that would show as it repeats, colours are ones real things have, and all fit their budget.

street_check.py          prints a row for each set and stops with an error if one fails.
seam: the step across the joined edges over the step between neighbours inside, 1 is no seam. blot: how much the brightness of whole quarter metres differs, in per cent.
mark: the darkest and lightest patch of .4 m against the whole, in per cent: the eye finds this one again in every repeat.
"""
import glob, os, sys
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); sys.path.insert(0, os.path.join(HERE, '..', 'room'))
import street, yard
from street_looks import LOOKS, SIGNS
TEX = os.path.join(HERE, '..', '..', 'web', 'areas', 'street', 'tex'); BUDGET = 17e6; bad = []
JOINT = {'s_flags', 's_kerb', 's_setts', 's_slates', 's_tiles', 's_yard', 's_signs'}  # a joint lies on the edge of these, so both sides of it differ as they should (s_signs is a sheet and does not repeat)
EVEN = {'s_white', 's_stucco', 's_trim', 's_stone', 's_enamel', 's_gloss', 's_plain'}; MARKED = {'s_asphalt', 's_flags', 's_signs'}  # on plain walls and paint a small mark shows; the road's trench and single new slabs are meant to


def seam(a, ax):
    """The step over the joined edge, less what is the same all along it (a joint may lie on the edge), against the busiest lines inside. Steps under 9 of 255 are what WebP leaves in a smooth picture."""
    a = np.moveaxis(a.astype(np.float32), ax, 0); step = lambda d: np.abs(d - d.mean(-2, keepdims=True)).mean((-1, -2)); e, i = step(a[0] - a[-1]), step(np.diff(a, axis=0)); return float(max(e - 9, 0) / (np.percentile(i, 99) + 1e-6)), float(e / (i.mean() + 1e-6)), float(max(e - 3, 0) / (i.max() + 1e-6))


rep = {m['tex']: m['rep'] for m in LOOKS.values()}; total = 0; print(f'{"set":10} {"size":>10} {"px/m":>5} {"KB":>5}  seam d u/v    n u/v        o u/v        mean colour          darkest lightest blot   mark')
for p in sorted(glob.glob(f'{TEX}/s_*_d.webp')):
    n = os.path.basename(p)[:-7]; ims = {k: np.asarray(Image.open(f'{TEX}/{n}_{k}.webp').convert('RGB')) for k in 'dno'}; kb = sum(os.path.getsize(f'{TEX}/{n}_{k}.webp') for k in 'dno'); total += kb; h, w = ims['d'].shape[:2]
    if n not in rep: bad.append(f'{n}: no look uses it'); continue
    W, H = rep[n]; lin = lambda a: np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4); c = lin(ims['d'] / 255.); L = c @ [.2126, .7152, .0722]; k = max(1, round(w / W * .25)); q = L[:h // k * k, :w // k * k].reshape(h // k, k, w // k, k).mean((1, 3)); blot = 100 * q.std() / q.mean(); b = 100 * (gaussian_filter(L, .16 * w / W, mode='wrap') / L.mean() - 1); lo, hi = b.min(), b.max()
    s = {m: (seam(ims[m], 1), seam(ims[m], 0)) for m in 'dno'}; row = '  '.join(f'{s[m][0][1]:5.2f}/{s[m][1][1]:5.2f}' for m in 'dno'); print(f'{n:10} {w:5}x{h:<4} {w / W:5.0f} {kb // 1000:5}  {row}  {np.round(c.mean((0, 1)), 3)}  {np.percentile(L, 1):.3f}   {np.percentile(L, 99):.3f}    {blot:4.1f} {lo:5.1f} {hi:4.1f}')
    if n not in JOINT and max(s[m][a][0] for m in 'dno' for a in (0, 1)) > .55: bad.append(f'{n}: a seam')
    if n in JOINT and max(s['d'][a][2] for a in (0, 1)) > 1.2: bad.append(f'{n}: a seam where a joint should be')
    if n not in MARKED and max(-lo, hi) > (7 if n in EVEN else 17): bad.append(f'{n}: a mark that shows in every repeat')
    if ims['n'][..., :2].std() < .8: bad.append(f'{n}: no relief')
    if n != 's_signs' and abs(w / W / (h / H) - 1) > .01: bad.append(f'{n}: pixels are not square')
    if np.percentile(L, 99) > .85: bad.append(f'{n}: whiter than plaster')
used = {s['look'] for m in (street, yard) for s in m.build().solids if not s['look'].startswith('t_')}  # the t_ ones and the loose things bring pictures of their own
if used - set(LOOKS): bad.append(f'no look for {sorted(used - set(LOOKS))}')
for n in {m['tex'] for m in LOOKS.values()}:
    if not all(os.path.exists(f'{TEX}/{n}_{k}.webp') for k in 'dno'): bad.append(f'{n}: not painted')
if any(max(m['color']) > 1.6 for m in LOOKS.values()): bad.append(f'a tint above 1.6: {[k for k, m in LOOKS.items() if max(m["color"]) > 1.6]}')
if not all(0 <= a < c <= 1 and 0 <= b < d <= 1 for a, b, c, d, *_ in SIGNS.values()): bad.append('a sign lies outside the sheet')
print(f'{total / 1e6:.2f} MB of {BUDGET / 1e6:.0f}, {len(LOOKS)} looks on {len(rep)} sets'); bad.append('too large') if total > BUDGET else None
if bad: raise SystemExit('\n'.join(bad))
print('all good')
