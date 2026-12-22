"""Second UV set: one rectangle per chart in a single atlas, texel density set by each chart's weight. A chart of weight 0 has no light of its own: it borrows the floor's where it lies, its LUV being x and z."""
import numpy as np
from meshlib import pack

SIZE, PAD, CORE = 2048, 2, 1      # texels; PAD is the gutter on every side, CORE the least a chart gets


def charts(groups):
    """Extent in metres and weight of every chart, keyed (group, chart)."""
    keys, lo, hi, wt = [], [], [], []
    for k, g in groups.items():
        c, inv = np.unique(g['chart'], return_inverse=True); n = len(c); a, b, w = np.full((n, 2), 1e9), np.full((n, 2), -1e9), np.zeros(n); np.minimum.at(a, inv, g['LUV']); np.maximum.at(b, inv, g['LUV']); np.maximum.at(w, inv, g['W']); keys += [(k, i) for i in range(n)]; lo.append(a); hi.append(b); wt.append(w)
    return keys, np.concatenate(lo), np.concatenate(hi), np.concatenate(wt)


def unwrap(groups):
    """uv1 per group, v down, and texels per metre at weight 1."""
    keys, lo, hi, w = charts(groups); lent = w == 0; home = keys.index((('none', 'floor'), 0)) if lent.any() else 0; own = np.where(lent, home, np.arange(len(w))); ext = (hi - lo) * w[:, None]; turn = ext[:, 1] > ext[:, 0]; e = np.where(turn[:, None], ext[:, ::-1], ext); a, b = 4.0, 400.0
    for _ in range(24):
        d = (a + b) / 2; px = np.maximum(np.ceil(e * d), CORE).astype(int) + 2 * PAD; px[lent] = 0; at, h = pack(px, SIZE) if px[:, 0].max() <= SIZE else (None, 1e9); a, b = (d, b) if h <= SIZE else (a, d)
    px = np.maximum(np.ceil(e * a), CORE).astype(int) + 2 * PAD; px[lent] = 0; at, h = pack(px, SIZE); lo, w, turn, px, at = (v[own] for v in (lo, w, turn, px, at)); out = {}; i = 0
    for k, g in groups.items():
        c, inv = np.unique(g['chart'], return_inverse=True); n = len(c); s = slice(i, i + n); i += n; q = (g['LUV'] - lo[s][inv]) * w[s][inv][:, None] * a; t = turn[s][inv]; q = np.where(t[:, None], q[:, ::-1], q); span = (px[s] - 2 * PAD)[inv]; q = np.minimum(q, span); mid = np.where(span == CORE, .5, q); out[k] = (at[s][inv] + PAD + mid) / SIZE
    return out, a
