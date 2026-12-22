"""Checks spec/room.json: schema, overlaps, loose things resting, clear lane, and where the sun lands.

Usage: check.py [--sun [sun_map.png]]
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import layout as LY

J = json.load(open(os.path.join(LY.REPO, 'spec', 'room.json')))
MATS = {m['id'] for m in json.load(open(os.path.join(LY.REPO, 'spec', 'materials.json')))}
bad = []


def corners(h):
    return np.array([[a, b, c] for a in (-1, 1) for b in (-1, 1) for c in (-1, 1)], float) * h


def convex(points, axes, edges, name, body, kind, r=0):
    return dict(p=np.asarray(points), n=np.asarray(axes), e=np.asarray(edges), name=name, body=body, kind=kind,
                lo=np.min(points, 0), hi=np.max(points, 0))


def hull_dirs(P):
    """Face normals and edge directions of a small point set, by brute force over triples."""
    N, E = [], []; n = len(P); c = P.mean(0)
    for i in range(n):
        for j in range(i + 1, n):
            for k in range(j + 1, n):
                v = np.cross(P[j] - P[i], P[k] - P[i]); l = np.linalg.norm(v)
                if l < 1e-10: continue
                v /= l; d = (P - P[i]) @ v
                if d.max() < 1e-7 or d.min() > -1e-7:
                    if not any(abs(abs(v @ m) - 1) < 1e-6 for m in N): N.append(v)
    for a in range(len(N)):
        for b in range(a + 1, len(N)):
            v = np.cross(N[a], N[b]); l = np.linalg.norm(v)
            if l > 1e-6 and not any(abs(abs(v / l @ m) - 1) < 1e-6 for m in E): E.append(v / l)
    return N, E


def shapes():
    out = []
    for s in J['solids']:
        R = LY.qmat(s['quat']); t = np.array(s['pos'])
        if s['shape'] == 'box': out.append(convex(corners(np.array(s['size']) / 2) @ R.T + t, R.T, R.T, s['id'], s['id'], 'solid'))
        else:
            P = np.array(s['points']) @ R.T + t; N, E = hull_dirs(P); out.append(convex(P, N, E, s['id'], s['id'], 'solid'))
    for p in J['panes']:
        R = LY.qmat(p['quat']); out.append(convex(corners(np.array(p['size']) / 2) @ R.T + np.array(p['pos']), R.T, R.T, p['id'], p['id'], 'pane'))
    for p in J['props']:
        R = LY.qmat(p['quat']); t = np.array(p['pos'])
        for i, s in enumerate(p['shapes']):
            Rs = R @ LY.qmat(s.get('quat', [0, 0, 0, 1])); ts = R @ np.array(s.get('pos', [0, 0, 0])) + t
            if 'box' in s: c = convex(corners(np.array(s['box'])) @ Rs.T + ts, Rs.T, Rs.T, f"{p['id']}#{i}", p['id'], 'prop')
            elif 'cyl' in s:
                r, h = s['cyl']; a = np.arange(12) * np.pi / 6
                P = np.array([[r * np.cos(x), y, r * np.sin(x)] for x in a for y in (-h, h)])
                N = [[np.cos(x + np.pi / 12), 0, np.sin(x + np.pi / 12)] for x in a[:6]] + [[0, 1, 0]]
                c = convex(P @ Rs.T + ts, np.array(N) @ Rs.T, np.array([[0, 1, 0], [1, 0, 0], [0, 0, 1]]) @ Rs.T, f"{p['id']}#{i}", p['id'], 'prop')
            else:
                P = np.array(s['hull']) @ Rs.T + ts; N, E = hull_dirs(P); c = convex(P, N, E, f"{p['id']}#{i}", p['id'], 'prop')
            out.append(c)
    return out


def depth(a, b):
    ax = [*a['n'], *b['n']]
    if len(a['e']) * len(b['e']) <= 400:
        for u in a['e']:
            for v in b['e']:
                w = np.cross(u, v); l = np.linalg.norm(w)
                if l > 1e-6: ax.append(w / l)
    A = np.array(ax); pa, pb = A @ a['p'].T, A @ b['p'].T
    return float(np.min(np.minimum(pa.max(1) - pb.min(1), pb.max(1) - pa.min(1))))


for s in J['solids'] + J['panes'] + J['props']:
    if s['mat'] not in MATS: bad.append(f"unknown material {s['mat']} on {s['id']}")
ids = [s['id'] for s in J['solids'] + J['panes'] + J['props']]
if len(set(ids)) != len(ids): bad.append('duplicate ids')

S = shapes(); lo = np.array([s['lo'] for s in S]); hi = np.array([s['hi'] for s in S]); worst = []
for i, s in enumerate(S):
    c = np.where(np.all(lo[i] < hi[i + 1:] - 4e-4, 1) & np.all(hi[i] > lo[i + 1:] + 4e-4, 1))[0] + i + 1
    for j in c:
        if S[j]['body'] == s['body']: continue
        if s['name'].startswith('rail_') and S[j]['name'].startswith('rail_'): continue  # welded joints
        d = depth(s, S[j])
        if d > 5e-4: worst.append((d, s['name'], S[j]['name']))
worst.sort(reverse=True)
for d, a, b in worst[:60]: print(f'overlap {d*1000:7.2f} mm  {a}  {b}')
print(len(worst), 'overlaps deeper than 0.5 mm')

# every prop needs something close beneath it
gaps = []
for body in {s['body'] for s in S if s['kind'] == 'prop'}:
    mine = [s for s in S if s['body'] == body]; best = 9
    for m in mine:
        y = m['lo'][1]
        for o in S:
            if o['body'] == body: continue
            if m['lo'][0] < o['hi'][0] and m['hi'][0] > o['lo'][0] and m['lo'][2] < o['hi'][2] and m['hi'][2] > o['lo'][2] and o['lo'][1] < y + .02:
                best = min(best, y - min(o['hi'][1], 9)) if o['hi'][1] <= y + .003 else best
    if best > .004: gaps.append((round(best, 4), body))
print('props with nothing within 4 mm below:', sorted(gaps, reverse=True)[:20])

lane = [s['name'] for s in S if s['lo'][0] < 4.8 and s['hi'][0] > -4.6 and s['lo'][2] < .7 and s['hi'][2] > -.5 and s['hi'][1] > .001 and s['lo'][1] < 2.3]
print('in the clear lane:', lane)
if lane: bad.append('lane blocked')

# sun: march shadow rays from the floor, partition and east wall back to the sun against every box and hull AABB
D = -np.array(J['sun']['dir'])


def lit(P):
    out = np.ones(len(P), bool)
    for s in S:
        if s['kind'] == 'pane' or s['name'].startswith(('floor_slab', 'pavement', 'road', 'kerb')): continue
        N = s['n']; pr = s['p'] @ N.T; mn, mx = pr.min(0), pr.max(0)
        o, d = P @ N.T, D @ N.T
        with np.errstate(divide='ignore', invalid='ignore'):
            t0, t1 = (mn - o) / d, (mx - o) / d
        par = np.abs(d) < 1e-9; inside = (o >= mn) & (o <= mx)
        a = np.where(par, np.where(inside, -np.inf, np.inf), np.minimum(t0, t1)).max(1); b = np.where(par, np.inf, np.maximum(t0, t1)).min(1)
        out &= ~((b > np.maximum(a, 0)) & (b > 1e-4))
    return out


def sun_report():
    st = .025
    def grid(u0, u1, v0, v1): return np.meshgrid(np.arange(u0 + st / 2, u1, st), np.arange(v0 + st / 2, v1, st))
    gx, gz = grid(-6, 6, -3.75, 3.75); F = lit(np.stack([gx.ravel(), np.full(gx.size, .002), gz.ravel()], 1)).reshape(gx.shape)
    ez, ey = grid(-3.75, 3.75, 0, 3.2); E = lit(np.stack([np.full(ez.size, 5.998), ey.ravel(), ez.ravel()], 1)).reshape(ez.shape)
    pz, py = grid(1.0, 3.75, 0, 3.2); Pw = lit(np.stack([np.full(pz.size, 1.51), py.ravel(), pz.ravel()], 1)).reshape(pz.shape)
    nx, ny = grid(-6, 6, 0, 3.2); Nw = lit(np.stack([nx.ravel(), ny.ravel(), np.full(nx.size, -3.735)], 1)).reshape(nx.shape)
    A = st * st
    print(f'sunlit: floor {F.sum()*A:.1f} m2, partition {Pw.sum()*A:.2f} m2, east wall {E.sum()*A:.2f} m2, north wall {Nw.sum()*A:.2f} m2')
    print(f'east wall lit up to y = {ey[E].max() if E.any() else 0:.2f} m, z {ez[E].min() if E.any() else 0:.2f}..{ez[E].max() if E.any() else 0:.2f}')
    if not (F.sum() * A > 5 and Pw.sum() * A > .5 and E.sum() * A > .5): bad.append('sun misses a surface it must reach')
    if len(sys.argv) > 2:
        k = 3; im = Image.new('RGB', (gx.shape[1] * k, (gx.shape[0] + 3 * (E.shape[0] + 4)) * k), (40, 40, 40))
        def put(M, y, flip):
            a = np.where(M[..., None], np.uint8([255, 214, 140]), np.uint8([92, 96, 104])).astype(np.uint8)
            if flip: a = a[::-1]
            im.paste(Image.fromarray(a).resize((a.shape[1] * k, a.shape[0] * k), 0), (0, y * k))
        put(F, 0, False); d = ImageDraw.Draw(im)
        for s in S:
            if s['hi'][1] > .05 and s['lo'][1] < 2.5 and s['kind'] != 'solid' or (s['kind'] == 'solid' and s['lo'][1] < 1.1 and s['hi'][1] > .02):
                q = lambda x, z: ((x + 6) / st * k, (z + 3.75) / st * k)
                d.rectangle([*q(s['lo'][0], s['lo'][2]), *q(s['hi'][0], s['hi'][2])], outline={'solid': (200, 60, 50), 'pane': (60, 160, 255), 'prop': (60, 200, 90)}[s['kind']])
        d.rectangle([(-4.6 + 6) / st * k, (-.5 + 3.75) / st * k, (4.8 + 6) / st * k, (.7 + 3.75) / st * k], outline=(255, 255, 255))
        y = gx.shape[0] + 4
        for M in (E, Pw, Nw): put(M, y, True); y += M.shape[0] + 4
        im.save(sys.argv[2])


if '--sun' in sys.argv: sun_report()
for b in bad: print('FAIL', b)
print('ok' if not bad and not worst else 'problems')
sys.exit(1 if bad else 0)
