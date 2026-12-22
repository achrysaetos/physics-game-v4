"""Lays the pictures of all things on a few shared sheets and writes web/areas/street/fixed.glb, props.glb and tex/t_*.webp.

Only what the street really uses is taken. A thing that is not painted yet is left out and named.
"""
import json, os, struct, sys
import numpy as np
import build, things
import things_kit as K
from site_plan import qmat

OUT = os.path.join(build.OUT, 'street'); SIZE, CELL = 2048, 8.0
SHEETS = int(os.environ.get('SHEETS', 3))


def pack(names, pics, size, most):
    """Puts tiles into at most `most` squares, all made smaller by the same factor if they have to be. Returns name -> (sheet, x, y, scale)."""
    full = {n: (pics[n]['d'].shape[1], pics[n]['d'].shape[0]) for n in names}
    def lay(k):
        bins = []; out = {}
        for n in sorted(names, key=lambda n: -full[n][0] * full[n][1]):
            wh = [int(np.ceil(v * k)) for v in full[n]]
            if max(wh) > size: return None
            for b in bins:
                at, h = K.nest(np.array([w for _, w in b] + [wh]), size)
                if h <= size: b.append((n, wh)); break
            else: bins.append([(n, wh)])
            if len(bins) > most: return None
        for i, b in enumerate(bins):
            at, _ = K.nest(np.array([w for _, w in b]), size)
            for (n, _), p in zip(b, at): out[n] = (i, int(p[0]), int(p[1]), k)
        return out
    best = lay(1.0); a, b = .2, 1.0
    if best: return best
    for _ in range(12):
        k = (a + b) / 2; got = lay(k); a, b, best = (k, b, got) if got else (a, k, best)
    return best


def resize(a, w, h):
    from PIL import Image
    return a if a.shape[:2] == (h, w) else np.dstack([np.asarray(Image.fromarray(a[..., i].astype(np.float32)).resize((w, h), Image.Resampling.LANCZOS)) for i in range(a.shape[2])])


def srgb(a): a = np.clip(a, 0, 1); return np.where(a <= .0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - .055)


def sheets(names, pics, kind, most):
    """Writes the pictures and returns where each thing's are."""
    from PIL import Image
    if not names: return {}
    at = pack(names, pics, SIZE if kind == 't_s' else SIZE // 2, most); size = SIZE if kind == 't_s' else SIZE // 2; n = 1 + max(v[0] for v in at.values()); d, o, m = np.zeros((n, size, size, 4), np.float32), np.ones((n, size, size, 3), np.float32), np.full((n, size, size, 3), .5, np.float32); m[..., 2] = 1; d[..., 3] = 0
    for name, (i, x, y, k) in at.items():
        p = pics[name]; w, h = (int(np.ceil(v * k)) for v in (p['d'].shape[1], p['d'].shape[0])); c = resize(p['d'], w, h); d[i, y:y + h, x:x + w, :c.shape[2]] = c; o[i, y:y + h, x:x + w] = resize(p['o'], w, h); v = resize(p['n'], w, h) * 2 - 1; m[i, y:y + h, x:x + w] = v / np.maximum(np.linalg.norm(v, axis=2, keepdims=True), 1e-6) * .5 + .5
    os.makedirs(f'{OUT}/tex', exist_ok=True); b = lambda a: (np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)
    for i in range(n):
        s = f'{OUT}/tex/{kind}{i}'; c = np.dstack([srgb(d[i, ..., :3]), d[i, ..., 3]]); Image.fromarray(b(c if kind == 't_cut' else c[..., :3])).save(f'{s}_d.webp', quality=84, method=5); Image.fromarray(b(m[i])).save(f'{s}_n.webp', quality=88, method=5); Image.fromarray(b(o[i])).save(f'{s}_o.webp', quality=78, method=5)
    return {name: (f'{kind}{i}', x, y, k, size) for name, (i, x, y, k) in at.items()}


def main():
    import export
    R, _ = build.spec('street'); drawn, meshes = getattr(R, 'drawn', []), getattr(R, 'meshes', {}); want = sorted({d['thing'] for d in drawn} | {t for t, _ in meshes.values()}); geo, pics = {}, {}
    for n in want:
        if not os.path.exists(f'{K.TMP}/{n}.npz'): print('not painted yet:', n); continue
        g, p = K.load(n); v = max(c['UV'][:, 1].max() for c in g.values()); u = max(c['UV'][:, 0].max() for c in g.values()); s = p['d'].shape[0]; h, w = min(s, int(np.ceil(v * s)) + 4), min(s, int(np.ceil(u * s)) + 4); geo[n] = {k: {**c, 'UV': c['UV'] * s} for k, c in g.items()}; pics[n] = {k: a[:h, :w] for k, a in p.items()}
    solid, cut = [n for n in geo if pics[n]['d'].shape[2] == 3], [n for n in geo if pics[n]['d'].shape[2] == 4]; at = sheets(solid, pics, 't_s', SHEETS) | sheets(cut, pics, 't_cut', 1)
    for n, (s, x, y, k, size) in at.items():
        for c in geo[n].values(): c['UV'] = (c['UV'] * k + [x, y]) / size
    looks = {s: dict(tex=s, mat='steel', core='core_steel', color=(1, 1, 1), detail=None, rough=1.0, n=1.0, alpha=s.startswith('t_cut'), double=s.startswith('t_cut')) for s in {v[0] for v in at.values()}}; keep = dict(export.LOOKS); export.LOOKS.clear(); export.LOOKS.update(looks); a, b = export.Glb(), export.Glb(); groups, count = {}, {}
    get = lambda t, part: K.join(list(geo[t].values()) if part is None else [geo[t][part]])
    for d in drawn:
        if d['thing'] not in geo: continue
        c = K.moved(get(d['thing'], d['part']), d['quat'], d['pos'], np.array(d['tint'])); key = (d['cut'] or 'none', at[d['thing']][0], f"{int(np.floor(d['pos'][0] / CELL))}|{int(np.floor(d['pos'][2] / CELL))}"); groups.setdefault(key, []).append(c); count[d['thing']] = count.get(d['thing'], 0) + len(c['T'])
    for (c, s, q), g in sorted(groups.items()): a.node(f'{c}__{s}__{q}', [a.primitive(K.join(g), s)], dict(cut=c, look=s))
    each = {}
    for name, (t, part) in sorted(meshes.items()):
        if t in geo: g = get(t, part); b.node(name, [b.primitive(g, at[t][0])]); each[name] = len(g['T'])
    a.write(f'{OUT}/fixed.glb'); b.write(f'{OUT}/props.glb'); export.LOOKS.clear(); export.LOOKS.update(keep)
    for p in R.props:
        if p['mesh'] in each: count[p['mesh']] = count.get(p['mesh'], 0) + each[p['mesh']]
    size = sum(os.path.getsize(f'{OUT}/{f}') for f in ('fixed.glb', 'props.glb')) + sum(os.path.getsize(f'{OUT}/tex/{f}') for f in os.listdir(f'{OUT}/tex') if f.startswith('t_')); print('triangles drawn', count, 'in all', sum(count.values()), 'of 60000;', f'{size / 1e6:.1f} of 12 MB; scale', sorted({round(v[3], 2) for v in at.values()}))


if __name__ == '__main__': main()
