"""An older car that stands at the far kerb under a grey cover. Its own frame: x across, y up from the road, z along it, the front at +z.

Shape and first pictures: covered_car, CC0 1.0, https://polyhaven.com/a/covered_car. Changed: paler, dirtier, wheels made simpler, what is never seen left out.
"""
import json, os, sys
from things_kit import *
from things import Make, fixed, ROAD
from things_car import islands, shown

HERE = os.path.dirname(os.path.abspath(__file__)); FILE = os.path.join(HERE, 'cover.json')
SRC = '/tmp/dl/street/models/covered_car'; AT, YAW = (-14.55, ROAD, 9.6), 180


def source():
    """name -> P, N, UV, T of the cover with what hangs out under it, and of the four wheels at a sixth of their triangles."""
    import bpy
    old = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=f'{SRC}/covered_car.gltf'); out = {}
    for o in [o for o in bpy.data.objects if o not in old]:
        if o.type != 'MESH': continue
        if 'wheel' in o.name: m = o.modifiers.new('d', 'DECIMATE'); m.ratio = .16
        e = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); e.calc_loop_triangles(); M = A(o.matrix_world); f = lambda v: np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1); l = [t.loops[:] for t in e.loop_triangles]; c = A(l).ravel(); vi = [x.vertex_index for x in e.loops]
        V, N, U = A([v.co[:] for v in e.vertices])[vi][c], A([n.vector[:] for n in e.corner_normals])[c], A([u.uv[:] for u in e.uv_layers[0].data])[c]; k, i = np.unique(np.concatenate([V, N, U], 1).round(5), axis=0, return_inverse=True)
        out[o.name] = dict(P=f(k[:, :3] @ M[:3, :3].T + M[:3, 3]), N=norm(f(k[:, 3:6] @ M[:3, :3].T)), UV=k[:, 6:], T=i.reshape(-1, 3))
    for o in set(bpy.data.objects) - old: bpy.data.objects.remove(o)
    return out


def shape():
    S = source(); see = shown(S); th = Thing('cover', 760)
    for k, d in S.items():
        isl = islands(d)
        for i in np.unique(isl):
            f = isl[d['T'][:, 0]] == i; F = d['T'][f & see[k]]
            if not len(F): continue
            p, q = d['P'][F], d['UV'][F]; area = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1).sum(); e, g = q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]; m = min(math.sqrt(area / max(abs(e[:, 0] * g[:, 1] - e[:, 1] * g[:, 0]).sum(), 1e-9)), 9.0); u, T = np.unique(F, return_inverse=True)
            sheet = area > 1.2 and 'wheel' not in k; th.add('cover' if sheet else 'under', d['P'][u], d['N'][u], T.reshape(-1, 3), (d['UV'][u] - q.reshape(-1, 2).min(0)) * m * [1, -1], src=d['UV'][u], where='low', weight=1.0 if sheet else .45, same=f"{'wheel' if 'wheel' in k else k}{q.reshape(-1, 2).min(0).round(2)}{len(F) if 'wheel' not in k else ''}")
    return th


def model(l): l.col = l.found(f'{SRC}/textures/covered_car_diff_1k.jpg'); l.base = l.N('ShaderNodeNormalMap', 1.0, l.found(f'{SRC}/textures/covered_car_nor_gl_1k.jpg', True), uv_map='SRC'); return l.grey(l.col)


def cloth(l):
    """Coated grey cloth that has stood out for a year: water marks on top, streaks down the sides, green and grey dirt along the hem."""
    b = model(l); l.col = l.mix(l.mix((.105, .112, .118), (.200, .205, .205), l.ramp(b, .015, .075)), (.150, .152, .146), l.mul(l.noise(.5, 4, .6), .5)); l.rough = l.lerp(.55, .75, l.noise(.2, 6, .6, seed=3)); up = l.up(.35, .9); y = l.axis('y')
    pool = l.noise(.55, 3, .5, seed=4, warp=.4); l.over(l.mul(up, l.ramp(pool, .40, .70), .16), (.085, .080, .066), .8); l.over(l.mul(up, l.ramp(pool, .425, .455), l.ramp(pool, .485, .455), .07), (.30, .29, .26), .85)
    l.over(l.mul(l.ramp(l.noise(.045, 5, .6, (1, .05, 1), seed=5), .50, .74), l.inv(up), .30), (.070, .068, .058), .85); l.over(l.mul(l.ramp(l.m2('ADD', y, l.mul(l.noise(.12, 7, .7, seed=6), .30)), .72, .38), .62), (.080, .072, .056), .9); l.over(l.mul(l.ramp(l.noise(.018, 6, .7, seed=7), .66, .72), up, .6), (.055, .060, .035), .9); l.high = l.mul(l.noise(.0012, 2, .5), .00006)


def under(l): model(l); l.col = l.mix(l.col, (.45, .43, .41), 1.0, 'MULTIPLY'); l.rough = .8; l.metal = 0.0; l.over(.45, (.050, .044, .037), .9)


MAKE = dict(cover=Make(shape, dict(cover=cloth, under=under), dict(own=True, ground=0.0)))


# ---- what the simulation is told

def view(tr, ax, sg, a, b, step, many, far=2.6):
    """What the car shows from one side as few flat triangles: corners and the way each faces."""
    import bpy
    from mathutils import Vector
    o = [i for i in range(3) if i != ax]; G = {}
    for i, p in enumerate(np.arange(a[0], a[1] + 1e-6, step)):
        for j, q in enumerate(np.arange(b[0], b[1] + 1e-6, step)):
            e, d = np.zeros(3), np.zeros(3); e[ax], e[o[0]], e[o[1]], d[ax] = far * sg, p, q, -sg; h = tr.ray_cast(Vector(e), Vector(d))[0]
            if h is not None: G[i, j] = A(h)
    idx, Q = {}, []
    for i, j in G:
        c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
        if not all(k in G for k in c): continue
        P = A([G[k] for k in c]); n = abs(norm(np.cross(P[2] - P[0], P[3] - P[1])))
        if n[ax] >= .70 or n.argmax() == ax and n[ax] > .55: Q.append([idx.setdefault(k, len(idx)) for k in c])
    me = bpy.data.meshes.new('v'); me.from_pydata([G[k].tolist() for k in idx], [], Q); ob = bpy.data.objects.new('v', me); bpy.context.scene.collection.objects.link(ob); m = ob.modifiers.new('d', 'DECIMATE'); m.ratio = many / 2 / len(Q); m.use_collapse_triangulate = True; e = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); e.calc_loop_triangles()
    X = A([v.co[:] for v in e.vertices])[A([t.vertices[:] for t in e.loop_triangles])]; N = norm(np.cross(X[:, 1] - X[:, 0], X[:, 2] - X[:, 0])); bpy.data.objects.remove(ob); return [(t, n * np.sign(n[ax]) * sg) for t, n in zip(X, N)]


def measure():
    """Writes cover.json: the triangles of the sheet."""
    S = source(); d = next(d for k, d in S.items() if 'wheel' not in k); isl = islands(d); keep = np.zeros(len(d['T']), bool)
    for i in np.unique(isl): f = isl[d['T'][:, 0]] == i; p = d['P'][d['T'][f]]; keep |= f & (np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1).sum() > 1.2)
    tr = tree(list(d['P'][d['T'][keep]])); out = [t for a in ((0, 1, (.22, 1.38), (-2.2, 2.2), .05, 40), (0, -1, (.22, 1.38), (-2.2, 2.2), .05, 40), (1, 1, (-.86, .86), (-2.2, 2.2), .05, 50), (2, 1, (-.8, .8), (.22, 1.0), .04, 12), (2, -1, (-.8, .8), (.22, 1.0), .04, 12)) for t in view(tr, *a)]
    json.dump([dict(p=t.round(4).tolist(), n=n.round(4).tolist()) for t, n in out], open(FILE, 'w')); print(len(out), 'plates')
    for z in np.arange(-2.1, 2.2, .3): q = d['P'][abs(d['P'][:, 2] - z) < .16]; print(round(z, 2), q[:, 1].max().round(2), end='; ')


def solids(put):
    """The sheet, 1 mm, and 12 mm behind it 0.8 mm of steel, but none behind the windows. Engine, seats, floor and wheels."""
    box = lambda lo, hi: [(x, y, -z) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]      # z backwards from the middle
    for i, d in enumerate(json.load(open(FILE))):
        p, n = A(d['p']), A(d['n'])
        if np.linalg.norm(np.cross(p[1] - p[0], p[2] - p[0])) < 8e-4: continue
        put(f'sheet{i:03d}', 'cloth', np.concatenate([p, p - n * .001]))
        if p[:, 1].mean() < .92 or n[1] > .95: put(f'panel{i:03d}', 'steel', np.concatenate([p - n * .012, p - n * .0128]))
    put('engine', 'steel', box((-.26, .30, -1.62), (.26, .74, -1.02))); put('gearbox', 'aluminium', box((-.18, .24, -1.0), (.18, .50, -.42))); put('floor', 'steel', box((-.70, .22, -.92), (.70, .221, 1.9))); put('bulkhead', 'steel', box((-.72, .24, -.90), (.72, .92, -.899))); put('boot', 'steel', box((-.70, .24, 1.12), (.70, .90, 1.121)))
    for s in (-1, 1): put(f'seat{s}', 'mineral_wool', box((s * .36 - .24, .26, -.40), (s * .36 + .24, .48, .12))); put(f'seat_back{s}', 'mineral_wool', box((s * .36 - .24, .48, .06), (s * .36 + .24, 1.08, .18)))
    put('bench', 'mineral_wool', box((-.62, .26, .62), (.62, .48, 1.08))); put('bench_back', 'mineral_wool', box((-.62, .48, .98), (.62, .98, 1.10)))
    for s, x in ((-1, -.6824), (1, .7576)):
        for k, z in enumerate((-1.28, 1.2806)): ring = lambda r, x, n=12: [(x, .30 + r * math.cos(t), z + r * math.sin(t)) for t in (np.arange(n) + .5) * 2 * math.pi / n]; put(f'tyre{s}{k}', 'rubber', ring(.30, x - .08) + ring(.30, x + .08)); put(f'rim{s}{k}', 'steel', ring(.19, x + s * .081) + ring(.19, x + s * .084))


def build(R): fixed(R, 'cover', 'cover', AT, YAW, solids)


if __name__ == '__main__' and 'measure' in sys.argv: blender(); measure()
