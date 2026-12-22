"""What has been thrown into the skip: the shop's own old plaster, bricks and boards, a door and a roll of carpet.

    things_rubble.py drop     lets it all fall into the skip and writes rubble.json (15 s)
The heap stays below 1.40 m, or it would take the sun off the foot of the shop's windows.
"""
import json, os, sys
from things_kit import *
from things import Make, fixed, ROAD
from things_skip import L0, L1, W, Y0, H, RIM, ex

HERE = os.path.dirname(os.path.abspath(__file__)); FILE = os.path.join(HERE, 'rubble.json')
MAT = dict(brick='brick', stock='brick', plaster='plaster', lath='pine', board='pine', skirting='pine', sheet='drywall', door='pine', carpet='cloth', lump='concrete')


def piece(kind, seed):
    """Corners of one piece round its own middle."""
    r = np.random.default_rng(seed); u = r.uniform
    size = dict(brick=(u(.09, .215), .065, .1025), stock=(u(.09, .215), .066, .108), plaster=(u(.08, .24), u(.014, .024), u(.07, .18)), lath=(u(.3, 1.0), .007, .028), board=(u(.4, 1.35), .021, u(.05, .15)), skirting=(u(.5, 1.2), .017, .14), sheet=(u(.15, .5), .0125, u(.12, .4)), door=(1.93, .036, .70), carpet=(1.35, .2, .2), lump=(u(.08, .2), u(.05, .11), u(.07, .15)))[kind]; h = A(size) / 2
    if kind == 'carpet': a = np.arange(10) * 2 * math.pi / 10; return A([(x, h[1] * math.cos(t), h[1] * math.sin(t)) for x in (-h[0], h[0]) for t in a])
    P = A([(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]) * h
    if kind == 'door': return P
    from scipy.spatial import HalfspaceIntersection
    E = [[*n, -h[i]] for i in range(3) for n in (np.eye(3)[i], -np.eye(3)[i])]          # broken ends and corners: planes that cut the box
    for _ in range(dict(lath=2, board=2, skirting=1, sheet=3).get(kind, 4)):
        n = norm(r.standard_normal(3) * (dict(lath=(1, .05, .5), board=(1, .1, .6), skirting=(1, .05, .3), sheet=(1, .03, 1), plaster=(1, .15, 1)).get(kind, (1, .8, 1)))); E.append([*n, -(abs(n) @ h) * u(.55 if kind in ('plaster', 'lump', 'sheet') else .74, .93)])
    V = HalfspaceIntersection(A(E), np.zeros(3)).intersections; _, i = np.unique(np.round(V, 4), axis=0, return_index=True); return V[np.sort(i)]


def facets(P):
    """Flat faces of a convex piece, each with its corners in order."""
    from scipy.spatial import ConvexHull
    H_ = ConvexHull(P); g = {}
    for f, e in zip(H_.simplices, H_.equations): g.setdefault(tuple(np.round(e, 3)), set()).update(f)
    out = []
    for e, ids in g.items(): n = A(e[:3]); q = P[list(ids)]; c = q.mean(0); r = norm(q[0] - c); s = np.cross(n, r); out.append((q[np.argsort(np.arctan2((q - c) @ s, (q - c) @ r))], n))
    return out


KINDS = dict(brick=9, stock=6, plaster=11, lump=5, sheet=5, lath=5, board=4, skirting=2, door=1, carpet=1)      # how many different ones there are of each


def drop():
    """Bullet, inside Blender, settles the pieces on a mound of what lies deeper."""
    bpy = blender(); from mathutils import Quaternion
    s = bpy.context.scene; bpy.ops.rigidbody.world_add(); s.rigidbody_world.substeps_per_frame = 12; s.rigidbody_world.solver_iterations = 20; s.rigidbody_world.point_cache.frame_end = 260; r = np.random.default_rng(21); z = lambda V: np.stack([V[:, 0], -V[:, 2], V[:, 1]], 1); w = W / 2 - RIM
    def body(P, kind, shape, F=None):
        from scipy.spatial import ConvexHull
        me = bpy.data.meshes.new('b'); me.from_pydata(z(P).tolist(), [], (F if F is not None else ConvexHull(P).simplices).tolist()); o = bpy.data.objects.new('b', me); s.collection.objects.link(o); bpy.context.view_layer.objects.active = o; bpy.ops.rigidbody.object_add(type=kind); b = o.rigid_body; b.collision_shape = shape; b.friction = .75; b.use_margin = True; b.collision_margin = .001; b.linear_damping = .1; b.angular_damping = .25; return o
    for k in (-1, 1):
        body(A([(k * ex(y, o), y, g * w) for y in (.2, 2.6) for o in (-.01, .3) for g in (-1.2, 1.2)]) * [1, 1, 1], 'PASSIVE', 'CONVEX_HULL'); body(A([(x, y, k * (w + o)) for x in (-2.6, 2.6) for y in (.1, 2.6) for o in (0, .3)]), 'PASSIVE', 'CONVEX_HULL')
    n, m = 26, 14; gx, gz = np.meshgrid(np.linspace(-1.75, 1.75, n), np.linspace(-.9, .9, m), indexing='ij'); gy = .60 + .27 * np.exp(-((gx + .25) / .9) ** 2 - (gz / .75) ** 2) + r.uniform(-.03, .03, gx.shape); i = (np.arange(n - 1)[:, None] * m + np.arange(m - 1)).ravel(); body(np.stack([gx, gy, gz], -1).reshape(-1, 3), 'PASSIVE', 'MESH', np.concatenate([np.stack([i, i + 1, i + m + 1], 1), np.stack([i, i + m + 1, i + m], 1)]))
    kinds = r.permutation(['brick'] * 44 + ['stock'] * 26 + ['plaster'] * 58 + ['lump'] * 22 + ['sheet'] * 10 + ['lath'] * 13); kinds = [*kinds[:118], 'board', 'skirting', 'carpet', *kinds[118:150], 'board', 'skirting', 'board', *kinds[150:], 'door', 'board']; L = []
    for k, kind in enumerate(kinds):
        seed = 100 + int(r.integers(KINDS[kind])); o = body(piece(kind, seed), 'ACTIVE', 'CONVEX_HULL'); long = kind in ('board', 'skirting', 'door', 'carpet', 'lath'); x, zz = (r.uniform(-.25, .25), r.uniform(-.25, .25)) if long else (r.uniform(-1.15, 1.15), r.uniform(-.6, .6)); o.location = (x, -zz, 1.15 + .012 * k); a = r.uniform(-.35, .35) if long else r.uniform(0, 6.28); q = qmul(quat('y', math.degrees(a)), quat('x', r.uniform(-25, 25)) if not long else quat('z', r.uniform(-12, 12)))
        if kind == 'door': o.location = (.25, -.30, 2.7); q = qmul(quat('y', 9), quat('x', 28))
        o.rotation_mode = 'QUATERNION'; o.rotation_quaternion = Quaternion((q[3], q[0], -q[2], q[1])); o.rigid_body.mass = max(.05, float(np.ptp(piece(kind, seed), 0).prod()) * 1500); L.append((kind, seed, o))
    for f in range(1, 261): s.frame_set(f)
    out = []
    for kind, seed, o in L:
        o = o.evaluated_get(bpy.context.evaluated_depsgraph_get()); M = o.matrix_world; q = M.to_quaternion(); p = M.translation; out.append(dict(kind=kind, seed=seed, pos=[round(p.x, 4), round(p.z, 4), round(-p.y, 4)], quat=[round(v, 5) for v in (q.x, q.z, -q.y, q.w)]))
    inside = [d for d in out if abs(d['pos'][0]) < L1 / 2 and abs(d['pos'][2]) < W / 2 and .3 < d['pos'][1] < 1.5]; json.dump(seen(inside), open(FILE, 'w'), indent=0); print(len(out), 'dropped', len(inside), 'stayed')


def world(d): P = piece(d['kind'], d['seed']); return P @ qmat(d['quat']).T + A(d['pos'])


def lying(d): M = qmat(d['quat']); return [(q @ M.T + A(d['pos']), M @ n) for q, n in facets(piece(d['kind'], d['seed']))]


def walls(): w = W / 2 - RIM; return [[(k * ex(Y0), Y0, -w), (k * ex(Y0), Y0, w), (k * ex(H), H, w), (k * ex(H), H, -w)] for k in (-1, 1)] + [[(-ex(Y0), Y0, k * w), (ex(Y0), Y0, k * w), (ex(H), H, k * w), (-ex(H), H, k * w)] for k in (-1, 1)]


def seen(L):
    """Keeps the pieces and faces that light can reach from above, and notes which."""
    from mathutils import Vector
    r = np.random.default_rng(0); D = norm(np.stack([r.standard_normal(220), abs(r.standard_normal(220)) * .9 + .16, r.standard_normal(220)], 1)); out = []; T = tree([q for d in L for q, _ in lying(d)] + walls())
    for d in L:
        keep = []
        for j, (q, n) in enumerate(lying(d)):
            c = q.mean(0); pts = [c, *(c + (p - c) * .8 for p in q), *(c + (p - c) * .45 for p in q)]; keep += [j] if any(T.ray_cast(Vector(p + n * .003), Vector(t))[0] is None for p in pts for t in D if t @ n > .02) else []
        if keep: out.append({**d, 'faces': keep})
    return out


def solids(put):
    for i, d in enumerate(json.load(open(FILE))):
        P = world(d)
        if np.ptp(P, 0).max() > .10: put(f'rubble{i:03d}', MAT[d['kind']], P)
    # what lies under them, never seen
    for i, (a, b, y) in enumerate(((-1.45, -.75, .62), (-.75, -.1, .76), (-.1, .55, .74), (.55, 1.4, .60))): put(f'fill{i}', 'brick', [(x * min(1, ex(yy, -.02) / abs(x) if x else 1), yy, z) for x in (a, b) for yy in (.12, y - .10) for z in (-.76, .76)])


def bed():
    """The mound of dust and crumbs between the pieces."""
    from meshlib import grid_mesh
    n, m = 18, 10; gx, gz = np.meshgrid(np.linspace(-1, 1, n), np.linspace(-1, 1, m), indexing='ij'); gy = .60 + .27 * np.exp(-((gx * 1.45 + .25) / .9) ** 2 - gz ** 2) + np.random.default_rng(8).uniform(-.02, .02, gx.shape); P = np.stack([gx * (ex(gy) - .012), gy, gz * .81], -1); N, T = grid_mesh(P); N = N * np.sign(N[:, 1:2]); P = P.reshape(-1, 3); T = A([t if np.cross(P[t[1]] - P[t[0]], P[t[2]] - P[t[0]])[1] > 0 else t[::-1] for t in T]); return P, N, T


def shape():
    """One of every different piece, apart from each other. `heap` puts them where they fell."""
    th = Thing('rubble', 1024); used = {(d['kind'], d['seed'], j) for d in json.load(open(FILE)) for j in d['faces']}; heavy = dict(door=.8, carpet=.7, sheet=.8, board=.8, brick=1.25, stock=1.25)
    for i, (k, s) in enumerate((k, 100 + s) for k in KINDS for s in range(KINDS[k])):
        for j, (q, n) in enumerate(facets(piece(k, s))): th.poly({'stock': 'brick', 'lump': 'mortar', 'lath': 'wood', 'board': 'wood'}.get(k, k), q, n, where='both' if (k, s, j) in used else 'high', part=f'{k}{s}/{j}', weight=heavy.get(k, 1.0), at=(i * 2.5, 0, 0))
    P, N, T = bed(); th.add('dirt', P, N, T, UV=P[:, [0, 2]], weight=.7, part='bed', at=(-9, 0, 0)); return th


def heap(g):
    L = json.load(open(FILE)); at = {(k, 100 + s): i * 2.5 for i, (k, s) in enumerate((k, s) for k in KINDS for s in range(KINDS[k]))}; r = np.random.default_rng(5); b = moved(g['bed'], at=(9, 0, 0)); T = tree([q for d in L for q, _ in lying(d)] + walls() + [b['P'][t] for t in b['T']]); out = [b]
    for d in L:
        t = A(dict(stock=(1.05, 1.5, 1.5)).get(d['kind'], (1, 1, 1))) * r.uniform(.70, 1.15)
        for j in d['faces']: c = moved(g[f"{d['kind']}{d['seed']}/{j}"], at=(-at[d['kind'], d['seed']], 0, 0)); out.append(moved(c, d['quat'], d['pos'], t))
    for c in out: m = c['P'].mean(0); c['C'] = c['C'] * (.20 + .80 * np.clip(openness(c['P'] + (m - c['P']) * .12, c['N'], T) * 1.25, 0, 1))[:, None]
    return {'': join(out)}


def dusty(l, a=.45): l.over(l.mul(l.ramp(l.noise(.13, 7, .55, seed=3), .34, .70), a), (.42, .375, .32), .95); l.grime(.55, (.05, .042, .035), .06)


def grain(l, c0, c1, rough=.8):
    g = l.noise(.011, 6, .55, (.022, .5, 1), seed=2); l.over(1.0, l.mix(c0, c1, l.ramp(g, .3, .7)), rough); l.over(l.mul(l.ramp(l.noise(.3, 5, .6, seed=31), .5, .7), .5), (.25, .22, .19)); l.high = l.mul(g, .0006); l.round = .002


def crumbly(l, c0, c1, relief=.004, r=.006):
    g = l.noise(.03, 10, .75, seed=6); l.over(1.0, l.mix(c0, c1, l.ramp(l.noise(.05, 8, .7, seed=12), .3, .7)), .95); l.high = l.mul(g, relief); l.round = r


LOOKS = dict(
    brick=lambda l: (crumbly(l, (.15, .042, .022), (.30, .092, .048)), l.over(l.ramp(l.noise(.07, 6, .6, seed=7), .62, .68), (.34, .29, .24), .95, high=.0015), dusty(l, .28)),
    mortar=lambda l: (crumbly(l, (.27, .245, .21), (.42, .39, .34), .007, .010), dusty(l)), dirt=lambda l: (crumbly(l, (.20, .165, .13), (.42, .36, .29), .018), dusty(l)),
    plaster=lambda l: (crumbly(l, (.44, .39, .31), (.60, .54, .44), .003, .004), l.over(l.ramp(l.noise(.16, 3, .5, seed=14), .54, .57), (.34, .40, .33), .6), dusty(l, .5)), sheet=lambda l: (crumbly(l, (.38, .33, .26), (.48, .42, .33), .0008, .002), dusty(l, .5)),
    wood=lambda l: (grain(l, (.20, .13, .075), (.42, .30, .18)), dusty(l, .45)), skirting=lambda l: (l.chipped((.60, .56, .46), .45, 1.1, base=(.30, .20, .12), edge=.005), l.over(l.chip, (.30, .20, .12), .8, 0.0), dusty(l, .35)),
    door=lambda l: (door(l), dusty(l, .35)), carpet=lambda l: (l.over(1.0, l.mix((.11, .035, .030), (.20, .085, .060), l.noise(.008, 4, .8)), .98), l.over(l.ramp(l.noise(.22, 2, .4, seed=44), .55, .60), (.17, .13, .075)), setattr(l, 'high', l.mul(l.noise(.004, 3, .7), .0015)), dusty(l, .35)))


def door(l):
    """Four panels and a hole where the lock was. The frame is only painted on, it is seen among rubble."""
    i = sum(KINDS[k] for k in list(KINDS)[:list(KINDS).index('door')]); u = l.m2('SUBTRACT', l.axis('x'), i * 2.5); av = l.m2('ABSOLUTE', l.axis('z'))
    def well(e): return l.max(l.mul(l.ramp(av, .055 - e, .055 + e), l.ramp(av, .245 + e, .245 - e), l.ramp(u, .16 - e, .16 + e), l.ramp(u, .84 + e, .84 - e)), l.mul(l.ramp(av, .055 - e, .055 + e), l.ramp(av, .245 + e, .245 - e), l.ramp(u, -.72 - e, -.72 + e), l.ramp(u, -.06 + e, -.06 - e)))
    l.chipped((.17, .24, .20), .42, .9, base=(.62, .58, .48), edge=.006); l.over(l.chip, (.55, .50, .40), .55, 0.0); l.high = l.m2('SUBTRACT', l.high, l.mul(well(.010), .012)); l.high = l.m2('ADD', l.high, l.mul(l.m2('SUBTRACT', well(.002), well(.010)), .003)); l.over(l.mul(l.m2('SUBTRACT', well(.012), well(.001)), .6), (.09, .10, .085)); lock = l.mul(l.ramp(l.m2('ABSOLUTE', l.m2('SUBTRACT', u, .05)), .022, .018), l.ramp(l.m2('ABSOLUTE', l.m2('SUBTRACT', l.axis('z'), .29)), .022, .018)); l.over(lock, (.01, .01, .01), .9)


MAKE = dict(rubble=Make(shape, LOOKS, dict(near=.006, pose=heap)))


def build(R): fixed(R, 'rubble', 'rubble', (-10.9, ROAD, -1.9), 90, solids)      # in the skip


if __name__ == '__main__' and 'drop' in sys.argv: drop()
