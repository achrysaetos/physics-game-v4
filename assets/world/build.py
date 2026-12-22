"""Writes an area's layout: build.py street -> web/areas/street/area.json. docs/AREAS.md says what is in it."""
import importlib, json, os, sys
import numpy as np
import site_plan as SP

OUT = os.path.join(SP.SHOP.REPO, 'web', 'areas')


def bounds(s):
    if s['shape'] == 'box': h = np.abs(SP.qmat(s['quat'])) @ (np.array(s['size']) / 2); return np.array(s['pos']) - h, np.array(s['pos']) + h
    P = np.array(s['points']) + s['pos']; return P.min(0), P.max(0)


def cuts(R):
    """The box round every group of solids that is lifted away together, and how far down it goes."""
    g = {}
    for s in R.solids:
        if s['cut']: a, b = bounds(s); lo, hi = g.get(s['cut'], (a, b)); g[s['cut']] = np.minimum(lo, a), np.maximum(hi, b)
    follow = dict(own_front='west', own_upper='ceiling'); return [dict(id=k, lo=lo, hi=hi, down=max(lo[1], SP.FOOT) + (.16 if lo[1] < 3 else 0), **({'with': follow[k]} if k in follow else {})) for k, (lo, hi) in g.items()]


def spec(id):
    m = importlib.import_module(id); R = m.build(); j = SP.SHOP.spec(R); ids = [x['id'] for k in ('solids', 'panes', 'props') for x in j[k]]; twice = {i for i in ids if ids.count(i) > 1} if len(set(ids)) < len(ids) else set()
    assert not twice, f'used twice: {sorted(twice)[:9]}'
    head = dict(id=id, **m.META, cuts=cuts(R)); head.update(spawns=m.spawns()) if hasattr(m, 'spawns') else None
    return R, {**{k: SP.SHOP._r(v) for k, v in head.items()}, 'solids': j['solids'], 'panes': [{**q, 'look': p.get('look', p['mat']), **{k: SP.SHOP._r(p[k]) for k in ('corners', 'film') if k in p}} for q, p in zip(j['panes'], R.panes)], 'props': j['props']}


def dump(j):
    rows = lambda k: ',\n'.join('  ' + json.dumps(x, separators=(',', ':')) for x in j[k]); lists = ('cuts', 'solids', 'panes', 'props')
    return '{\n' + ',\n'.join([f' "{k}": {json.dumps(v)}' for k, v in j.items() if k not in lists] + [f' "{k}": [\n{rows(k)}\n ]' for k in lists]) + '\n}\n'


if __name__ == '__main__':
    for id in sys.argv[1:] or ('street', 'yard'):
        R, j = spec(id); p = os.path.join(OUT, id, 'area.json'); os.makedirs(os.path.dirname(p), exist_ok=True); open(p, 'w').write(dump(j)); json.load(open(p))
        print(p, os.path.getsize(p) // 1024, 'KB', *(f'{len(j[k])} {k}' for k in ('solids', 'panes', 'props', 'cuts')))
