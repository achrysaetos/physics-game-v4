"""Checks the street's painted sets: that each wraps, none holds a mark that would show as it repeats, colours are ones real things have, and all fit their budget.

street_check.py          prints a row for each set and stops with an error if one fails.
seam: the step across the joined edges over the step between neighbours inside, 1 is no seam. blot: how much the brightness of whole quarter metres differs, in per cent.
"""
import glob, os, sys
import numpy as np
from PIL import Image
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); sys.path.insert(0, os.path.join(HERE, '..', 'room'))
import street, yard
from street_looks import LOOKS, SIGNS
TEX = os.path.join(HERE, '..', '..', 'web', 'areas', 'street', 'tex'); BUDGET = 17e6; bad = []


def seam(a, ax):
    a = np.moveaxis(a.astype(np.float32), ax, 0); inner = np.abs(np.diff(a, axis=0)).mean((1, 2)); return float(np.abs(a[0] - a[-1]).mean() / (np.percentile(inner, 99) + 1e-6)), float(np.abs(a[0] - a[-1]).mean() / (inner.mean() + 1e-6))


rep = {m['tex']: m['rep'] for m in LOOKS.values()}; total = 0; print(f'{"set":10} {"size":>10} {"px/m":>5} {"KB":>5}  seam d u/v    n u/v        o u/v        mean colour          darkest lightest blot')
for p in sorted(glob.glob(f'{TEX}/*_d.webp')):
    n = os.path.basename(p)[:-7]; ims = {k: np.asarray(Image.open(f'{TEX}/{n}_{k}.webp').convert('RGB')) for k in 'dno'}; kb = sum(os.path.getsize(f'{TEX}/{n}_{k}.webp') for k in 'dno'); total += kb; h, w = ims['d'].shape[:2]
    if n not in rep: bad.append(f'{n}: no look uses it'); continue
    W, H = rep[n]; lin = lambda a: np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4); c = lin(ims['d'] / 255.); L = c @ [.2126, .7152, .0722]; k = max(1, round(w / W * .25)); q = L[:h // k * k, :w // k * k].reshape(h // k, k, w // k, k).mean((1, 3)); blot = 100 * q.std() / q.mean()
    s = {m: (seam(ims[m], 1), seam(ims[m], 0)) for m in 'dno'}; row = '  '.join(f'{s[m][0][1]:5.2f}/{s[m][1][1]:5.2f}' for m in 'dno'); print(f'{n:10} {w:5}x{h:<4} {w / W:5.0f} {kb // 1000:5}  {row}  {np.round(c.mean((0, 1)), 3)}  {np.percentile(L, 1):.3f}   {np.percentile(L, 99):.3f}    {blot:4.1f}')
    # against the busiest inside lines, because a set may well have a joint or a course on its edge
    if n != 's_signs' and max(s[m][a][0] for m in 'dno' for a in (0, 1)) > 1.35: bad.append(f'{n}: a seam')
    if n != 's_signs' and abs(w / W / (h / H) - 1) > .01: bad.append(f'{n}: pixels are not square')
    if np.percentile(L, 99) > .85: bad.append(f'{n}: whiter than plaster')
used = {s['look'] for m in (street, yard) for s in m.build().solids} | {p['mesh'] for m in (street, yard) for p in m.build().props}
if used - set(LOOKS): bad.append(f'no look for {sorted(used - set(LOOKS))}')
for n in {m['tex'] for m in LOOKS.values()}:
    if not all(os.path.exists(f'{TEX}/{n}_{k}.webp') for k in 'dno'): bad.append(f'{n}: not painted')
if any(max(m['color']) > 1.6 for m in LOOKS.values()): bad.append(f'a tint above 1.6: {[k for k, m in LOOKS.items() if max(m["color"]) > 1.6]}')
if not all(0 <= a < c <= 1 and 0 <= b < d <= 1 for a, b, c, d, *_ in SIGNS.values()): bad.append('a sign lies outside the sheet')
print(f'{total / 1e6:.2f} MB of {BUDGET / 1e6:.0f}, {len(LOOKS)} looks on {len(rep)} sets'); bad.append('too large') if total > BUDGET else None
if bad: raise SystemExit('\n'.join(bad))
print('all good')
