"""A small modern hatchback parked at the kerb. Its own frame: x forwards, y up from the road, z to its right.

Shape and first pictures: "Modern Hatchback" by DanielZhabotinsky, CC-BY 4.0, https://sketchfab.com/3d-models/055ff8a21b8d4d279debca089e2fafcd
Changed: windows made flat so that they can be real panes, new grille, number plates that cannot exist, new paint, dirt and wear, what is
never seen left out. `things_car.py measure` works out the solids and panes and writes car.json, which the layout reads.
"""
import json, os, sys
from things_kit import *
from things import Make, fixed, ROAD

HERE = os.path.dirname(os.path.abspath(__file__)); FILE = os.path.join(HERE, 'car.json'); GLB = '/tmp/dl/things/obj/055ff8a21b8d4d279debca089e2fafcd.glb'; PIC = '/tmp/world/car'
AT, YAW = (-10.26, ROAD, -8.6), -90
INCH = .0254
WINDOWS = dict(windscreen='body_GLASS', back='door_rear_GLASS', fl='door_fl_GLASS', fr='door_fr_GLASS', rl='door_rl_GLASS', rr='door_rr_GLASS')


def source():
    """The model's meshes in the car's frame: name -> P, N, UV (as it came, v up), T. Its windows are flat, and what they sit in went along."""
    import bpy
    old = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=GLB); out = {}; os.makedirs(PIC, exist_ok=True); lo = 1e9
    for o in [o for o in bpy.data.objects if o not in old]:
        if o.type == 'MESH':
            me = o.data; me.calc_loop_triangles(); n = len(me.loops); a = lambda c, k, d, t='f4': (lambda v: (c.foreach_get(k, v), v.reshape(-1, d))[1])(np.zeros(len(c) * d, t)); M = np.array(o.matrix_world); P = a(me.vertices, 'co', 3)[a(me.loops, 'vertex_index', 1, 'i4')[:, 0]] @ M[:3, :3].T + M[:3, 3]; N = a(me.corner_normals, 'vector', 3) @ np.linalg.inv(M[:3, :3]); T = a(me.loop_triangles, 'loops', 3, 'i4')
            f = lambda v: np.stack([-v[:, 0], v[:, 2], v[:, 1]], 1).astype(float); out[o.name[:-2].replace('MODERNHATCH_', '')] = dict(P=f(P) * INCH, N=norm(f(N)), UV=a(me.uv_layers[0].data, 'uv', 2).astype(float), T=T.astype(int)); lo = min(lo, P[:, 2].min() * INCH)
        bpy.data.objects.remove(o)
    for i in list(bpy.data.images):
        p = f'{PIC}/{i.name}.png'
        if i.name.startswith('Image_') and not os.path.exists(p): i.filepath_raw = p; i.file_format = 'PNG'; i.save()
    gaps(out)
    for d in out.values(): d['P'][:, 1] -= lo
    planes = {}
    from scipy.spatial import cKDTree
    for k, name in WINDOWS.items():
        P = out[name]['P']; big = k in ('windscreen', 'back'); rim = P[edge_of(out[name])] if big else P; c = rim.mean(0); n = np.linalg.svd(rim - c)[2][2]; n = n * np.sign(n @ (c - A([0, .8, 0]))); planes[k] = (c, n); near = cKDTree(P.copy())
        if not big: continue
        for part, d in out.items(): off = (d['P'] - c) @ n; far = near.query(d['P'])[0]; reach = .05 if 'INTERIOR' in part else .30; w = np.clip((reach - far) / (reach - .02), 0, 1); d['P'] -= (off * w * w * (3 - 2 * w))[:, None] * n
    return out, planes


def gaps(S, wide=.0055):
    """The gaps between the panels are hairlines in the model's relief, broken up by its pixels. Takes them out of it, and draws an even line where doors, bonnet, tailgate and bumpers end."""
    from PIL import Image, ImageDraw
    from scipy import ndimage as nd
    a = np.asarray(Image.open(f'{PIC}/Image_2.png').convert('RGB')) / 255.0; steep = (1 - a[..., 2]) > .018; hair = steep & ~nd.binary_dilation(nd.binary_erosion(steep, np.ones((4, 4))), np.ones((9, 9))); hair[:480] = False; w = (~nd.binary_dilation(steep, iterations=2)).astype(float); w[:480] = 1
    f = np.dstack([nd.gaussian_filter(a[..., k] * w, 4) for k in range(3)]) / np.maximum(nd.gaussian_filter(w, 4), 1e-3)[..., None]; m = nd.binary_dilation(hair, iterations=2)[..., None]; Image.fromarray((np.where(m, f, a) * 255 + .5).astype(np.uint8)).save(f'{PIC}/relief.png')
    n = 4096; im = Image.new('L', (n, n)); d = ImageDraw.Draw(im)
    for k, g in S.items():
        if '_body' not in k or not any(x in k for x in ('door', 'hood', 'bumper')): continue
        _, i = np.unique(np.concatenate([g['UV'].round(4), g['P'].round(3)], 1), axis=0, return_inverse=True); i = i.ravel(); E = np.concatenate([g['T'][:, [0, 1]], g['T'][:, [1, 2]], g['T'][:, [2, 0]]]); _, back, c = np.unique(np.sort(i[E], 1), axis=0, return_inverse=True, return_counts=True)
        for p, q in E[c[back.ravel()] == 1]:
            L, l = np.linalg.norm(g['P'][p] - g['P'][q]), np.linalg.norm(g['UV'][p] - g['UV'][q])
            if L < .002 or l < 1e-5: continue
            r = wide * l / L * n / 2; u, v = ([x * n, (1 - y) * n] for x, y in (g['UV'][p], g['UV'][q])); d.line([*u, *v], fill=255, width=max(1, round(2 * r))); [d.ellipse([x - r, y - r, x + r, y + r], fill=255) for x, y in (u, v)]
    Image.fromarray((nd.gaussian_filter(np.asarray(im).astype(np.float32), 1.6)).astype(np.uint8)).save(f'{PIC}/gaps.png')


def edge_of(d):
    """Corners on the open edge of a mesh."""
    _, w = np.unique(d['P'].round(5), axis=0, return_inverse=True); w = w.ravel(); E = np.sort(np.concatenate([w[d['T'][:, [0, 1]]], w[d['T'][:, [1, 2]]], w[d['T'][:, [2, 0]]]]), 1); u, c = np.unique(E, axis=0, return_counts=True); return np.isin(w, u[c == 1].ravel())


def islands(d):
    """Pieces of a mesh that hang together in its picture."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    _, w = np.unique(np.concatenate([d['UV'].round(4), d['P'].round(3)], 1), axis=0, return_inverse=True); w = w.ravel(); T = w[d['T']]; e = np.concatenate([T[:, [0, 1]], T[:, [1, 2]]]); n = w.max() + 1; return connected_components(coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)), directed=False)[1][w]


def shown(S):
    """Which faces anybody outside can see, through the windows too."""
    from mathutils import Vector
    r = np.random.default_rng(2); D = norm(np.stack([r.standard_normal(70), abs(r.standard_normal(70)) * .8 - .03, r.standard_normal(70)], 1)); names = [k for k in S if 'GLASS' not in k]; T = tree([S[k]['P'][t] for k in names for t in S[k]['T']]); out = {}
    for k in names:
        P, F = S[k]['P'], S[k]['T']; keep = np.zeros(len(F), bool)
        for i, f in enumerate(F):
            p = P[f]; n = norm(np.cross(p[1] - p[0], p[2] - p[0])); n = n * np.sign(n @ S[k]['N'][f].sum(0)); c = p.mean(0)
            for q in (c, *(c + (p - c) * .7)):
                if any(T.ray_cast(Vector(q + n * .002), Vector(v))[0] is None for v in D if v @ n > .05): keep[i] = True; break
        out[k] = keep
    return out


SHARE = dict(wheel=1.3, bumper=1.0, headlights=1.6, INTERIOR=.45)


HIDDEN = lambda look, lo: (look == 'body' and .1 < lo[0] < .55 and lo[1] > .44) or (look == 'inside' and lo[0] < .05 and lo[1] < .15)      # the underside, and the floor


def shape():
    S, planes = source(); see = shown(S); th = Thing('car', 1300); seen = set()
    for k, d in S.items():
        if 'GLASS' in k: continue
        isl = islands(d); look = 'inside' if 'INTERIOR' in k else 'wheel' if 'wheel' in k else 'lamp' if 'headl' in k else 'body'; w = next((v for a, v in SHARE.items() if a in k), 1.0)
        for i in np.unique(isl):
            f = isl[d['T'][:, 0]] == i; F = d['T'][f]; keep = see[k][f]; add = lambda F, where, **kw: (lambda u, T: th.add(look, d['P'][u], d['N'][u], T.reshape(-1, 3), src=d['UV'][u], where=where, **kw))(*np.unique(F, return_inverse=True)); add(F, 'high')
            if not keep.any(): continue
            p, q = d['P'][F], d['UV'][F]; area = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1).sum(); e, g = q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]; m = min(math.sqrt(area / max(abs(e[:, 0] * g[:, 1] - e[:, 1] * g[:, 0]).sum(), 1e-9)), 9.0); lo = q.reshape(-1, 2).min(0); u = np.unique(F[keep]); uv = (d['UV'][u] - lo) * m * [1, -1]
            name = f"{look}{np.round(lo, 2)}{np.round(q.reshape(-1, 2).max(0), 2)}"; add(F[keep], 'low', UV=uv, weight=w, same=name) if not HIDDEN(look, lo) else add(F[keep], 'low', UV=uv, weight=.18, same=name)
    for x, y, k in PLATES: th.box('plate', (.006, .111, .52), (x, y, 0), skip=((0, -k),), weight=1.1)
    return th


COLOUR = (.018, .046, .088)


def model(l, k):
    """The picture and relief a mesh came with. Returns its brightness and how steep its relief is."""
    n = l.found(f'{PIC}/' + ('relief.png' if k == 0 else 'Image_5.png'), True); l.col = l.found(f'{PIC}/Image_{k}.png'); l.base = l.N('ShaderNodeNormalMap', 1.0, n, uv_map='SRC'); return l.grey(l.col), l.ramp(l.N('ShaderNodeSeparateColor', n, out=2), .97, .86)


def road(l, a=1.0):
    """Film and splashes from the road: thick on the sills and behind the wheels, thin above, washed into streaks by rain."""
    y = l.m2('ADD', l.axis('y'), l.mul(l.m2('SUBTRACT', l.noise(.35, 6, .62, seed=2), .5), .34)); low = l.mul(l.inv(l.ramp(y, .16, .56)), l.lerp(.55, 1.0, l.noise(.03, 7, .7, seed=4))); run = l.mul(l.ramp(l.noise(.035, 5, .6, (1, .05, 1), seed=5), .50, .74), l.ramp(l.noise(.5, 3, seed=6), .45, .6))
    l.over(l.mul(low, .66 * a), (.115, .095, .074), .85); l.over(l.mul(run, .12 * a), (.15, .13, .105), .6); l.over(l.mul(l.up(.45, .95), l.lerp(.35, 1.0, l.ramp(l.noise(.16, 8, .7, seed=7), .35, .7)), .10 * a), (.30, .27, .23), .42); c = l.ramp(l.cavity(.05), .35, .9); l.over(l.mul(c, .5 * a), (.022, .019, .016), .85)


def body(l):
    b, steep = model(l, 0); y, z, x = l.axis('y'), l.m2('ABSOLUTE', l.axis('z')), l.axis('x'); on = l.ramp(b, .16, .30); trim = l.mix((.017, .017, .018), (.032, .031, .030), l.noise(.02, 6, .7)); red = l.m2('SUBTRACT', l.N('ShaderNodeSeparateColor', l.col, out=0), l.mul(b, 1.6)); red = l.mul(l.ramp(red, .006, .02), l.ramp(x, -1.2, -1.25)); lamp = l.mix(l.col, (.20, .005, .004), .6)
    blue = l.mix(COLOUR, (.021, .051, .094), l.noise(1.1, 2, .5, seed=1)); l.col = l.mix(l.mix(trim, blue, on), lamp, red); l.rough = l.lerp(l.lerp(.62, l.lerp(.17, .30, l.noise(.25, 8, .7, seed=3)), on), .16, red)
    uv = l.N('ShaderNodeSeparateXYZ', l.N('ShaderNodeUVMap', uv_map='SRC'), out=None); u, v = uv.outputs[0], uv.outputs[1]; g = l.mul(l.ramp(u, .385, .390), l.ramp(u, .600, .595), l.ramp(v, .700, .705), l.ramp(v, .870, .865)); slat = l.m2('PINGPONG', y, .024); bar = l.mul(g, l.ramp(y, .485, .480)); bar = l.max(bar, l.mul(g, l.ramp(y, .560, .565))); l.over(g, (.020, .020, .021), .55); l.over(l.mul(bar, l.ramp(slat, .0140, .0115)), (.004, .004, .004), .9); l.high = l.mul(bar, l.ramp(slat, .010, .017), .016)
    n = l.base.node; l.N.t.links.new(l.inv(g), n.inputs['Strength'])
    seam = l.mul(l.ramp(l.found(f'{PIC}/gaps.png', True), .35, .65), l.inv(g), on)
    # chips along the front, and rust that has come through on the arches and sills
    stone = l.mul(on, l.ramp(x, 1.5, 1.95), l.ramp(l.noise(.012, 3, .6, seed=8), .68, .71)); l.over(stone, (.20, .19, .18), .6)
    arch = l.m2('MINIMUM', *(l.N.vec('DISTANCE', l.co, (cx, 0, .29), out=1) if False else l.m2('SQRT', l.m2('ADD', l.m2('POWER', l.m2('SUBTRACT', x, cx), 2.0), l.m2('POWER', l.m2('SUBTRACT', y, .29), 2.0))) for cx in (1.208, -1.205))); lip = l.max(l.ramp(arch, .375, .335), l.ramp(y, .30, .255)); f = l.mul(lip, on, l.ramp(l.noise(.05, 8, .68, seed=9), .60, .64)); l.rust(f); l.over(l.mul(lip, on, l.ramp(l.noise(.05, 8, .68, seed=9), .56, .62), .5), (.17, .07, .03), .7)
    l.over(l.mul(on, l.ramp(l.ac('Scratches004', 1.3, 'Opacity'), .15, .6), l.ramp(l.noise(.5, 4, seed=10), .50, .62), .14), (.16, .19, .23), .40); road(l)
    l.over(seam, (.0035, .0035, .004), .9); l.high = l.m2('SUBTRACT', l.high, l.mul(seam, .003)); l.over(l.mul(g, .8), (.010, .010, .010), .6); l.over(l.mul(g, l.ramp(slat, .0140, .0115)), (.002, .002, .002), .95)


def wheel(l):
    b, _ = model(l, 0); a = l.ramp(b, .10, .28); tyre = l.mix((.020, .020, .021), (.075, .067, .058), l.ramp(l.noise(.06, 8, .7), .3, .75)); l.col = l.mix(tyre, l.mix((.20, .20, .20), (.10, .085, .07), l.ramp(l.noise(.05, 8, .7, seed=3), .35, .75)), a); l.rough = l.lerp(.85, .42, a); l.over(l.mul(l.ramp(l.cavity(.03), .3, .8), .7), (.022, .018, .015), .85); l.over(.18, (.15, .125, .1))


def lamp(l): b, _ = model(l, 0); l.col = l.mix(l.mix(l.col, (.42, .43, .43), l.ramp(b, .05, .35)), (.10, .10, .10), l.mul(l.inv(l.ramp(b, .0, .03)), .6)); l.rough = .10; l.over(l.mul(l.ramp(l.noise(.12, 6), .3, .7), .22), (.36, .33, .25), .3); road(l, .6)


def cabin(l): model(l, 3); l.col = l.mix(l.col, (1.5, 1.45, 1.4), 1.0, 'MULTIPLY'); l.rough = .78; l.dust(.10)


def plate(l):
    """British plates, white in front and yellow behind. No plate starts with these letters: I and Q are never given out."""
    from PIL import Image, ImageDraw, ImageFont
    import bpy
    p = f'{PIC}/plate.png'; im = Image.new('RGB', (1040, 222)); d = ImageDraw.Draw(im); f = ImageFont.truetype(FONT, 205); d.text((520, 106), 'IQ08 QTI', font=f, fill=(255, 0, 0), anchor='mm'); os.makedirs(PIC, exist_ok=True); im.save(p); g = bpy.data.images.load(p); g.colorspace_settings.name = 'Non-Color'; x = l.axis('x'); s = l.m2('SIGN', x)
    v = l.N('ShaderNodeCombineXYZ', l.m2('ADD', l.m2('DIVIDE', l.mul(l.axis('z'), s), .52), .5), l.m2('ADD', l.m2('DIVIDE', l.m2('SUBTRACT', l.axis('y'), l.lerp(PLATES[1][1], PLATES[0][1], l.ramp(x, -.1, .1))), .111), .5), 0.0); t = l.N('ShaderNodeSeparateColor', l.N('ShaderNodeTexImage', v, image=g, extension='CLIP', out=0), out=None).outputs[0]; l.over(1.0, l.mix((.62, .40, .02), (.62, .62, .60), l.ramp(x, -.1, .1)), .30); l.over(t, (.012, .012, .012), .35); road(l, .75)


PLATES = [(2.033, .515, 1), (-1.714, .695, -1)]
LOOKS = dict(body=body, wheel=wheel, lamp=lamp, inside=cabin, plate=plate)
MAKE = dict(car=Make(shape, LOOKS, dict(own=True, ground=0.0)))


def solids(put):
    """Skins of 0.8 mm steel and 3 mm bumper plastic, the inner skins of the doors, and what is behind them: engine, seats, floor, wheels."""
    D = json.load(open(FILE)); box = lambda lo, hi: [(x, y, z) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]; V = {p['id']: [A(p['pos']) + c[0] * A(p['axes'][0]) + c[1] * A(p['axes'][1]) for c in p['corners']] for p in D['panes']}; N = {p['id']: A(p['axes'][2]) for p in D['panes']}
    for i, d in enumerate(D['skin']): p = A(d['p']); put(f'skin{i:03d}', d['mat'], np.concatenate([p, p - A(d['n']) * d['t']]))
    for s, l in ((-1, 'l'), (1, 'r')):
        F, B = sorted(V[f'f{l}'], key=lambda p: p[0]), sorted(V[f'r{l}'], key=lambda p: p[0]); ends = lambda q: (sorted(q[:2], key=lambda p: p[1]), sorted(q[2:], key=lambda p: p[1])); (f0, f1), (f2, f3) = ends(F); (b0, b1), (b2, b3) = ends(B); w = sorted((p for p in V['windscreen'] if p[2] * s > 0), key=lambda p: p[1]); out = A([0, .012, .012 * s]); plate = lambda id, *p: put(f'{id}{l}', 'steel', [q + o for q in p for o in (out, out * -.25)])
        plate('pillar_b', f0, f1, b2, b3); plate('pillar_a', f2, f3, w[0], w[1]); plate('sail', f2, f3, f3 + [.16, -.02, 0], f2 + [.24, -.02, 0]); rail = lambda p: A([p[0], 1.385, s * .50]); plate('rail_f', f1, f3, rail(f1), rail(f3) - [0, .06, 0]); plate('rail_r', b1, b3, rail(b1) - [0, .02, 0], rail(b3))
        for i, (x0, x1) in enumerate(((-.17, .74), (-.86, -.24))): put(f'door_in{l}{i}', 'steel', box((x0, .33, s * .655), (x1, .93, s * .656))); put(f'door_trim{l}{i}', 'polymer', box((x0, .36, s * .640), (x1, .93, s * .643)))
        put(f'mirror{l}', 'polymer', box((.60, .935, s * .72), (.70, 1.06, s * .85)))
        put(f'seat{l}', 'mineral_wool', box((-.16, .30, s * .14), (.36, .52, s * .60))); q = quat('z', 14); M = qmat(q); put(f'seat_back{l}', 'mineral_wool', A(box((-.07, 0, s * .15), (.07, .60, s * .59))) @ M.T + [-.17, .48, 0]); put(f'seat_pan{l}', 'steel', box((-.14, .285, s * .16), (.34, .287, s * .58))); put(f'head{l}', 'mineral_wool', box((-.40, 1.07, s * .25), (-.31, 1.24, s * .48)))
        for i, x in enumerate((1.2085, -1.205)):
            ring = lambda r, z, n=10: [(x + r * math.cos(t), .29 + r * math.sin(t), s * z) for t in (np.arange(n) + .5) * 2 * math.pi / n]; put(f'tyre{l}{i}o', 'rubber', ring(.288, .792) + ring(.288, .784)); put(f'tyre{l}{i}i', 'rubber', ring(.288, .618) + ring(.288, .610)); put(f'rim{l}{i}', 'aluminium', ring(.20, .783) + ring(.20, .772)); put(f'drum{l}{i}', 'steel', ring(.12, .74) + ring(.12, .69))
            for k in range(10): a, b = ((k + j) * 2 * math.pi / 10 - math.pi / 2 - math.pi / 10 for j in (0, 1)); put(f'tread{l}{i}{k}', 'rubber', [(x + r * math.cos(t), max(.29 + r * math.sin(t), .0), s * z) for r in (.292, .278) for t in (a, b) for z in (.612, .790)])
    put('floor', 'steel', box((-1.70, .235, -.62), (.95, .236, .62))); put('bench', 'mineral_wool', box((-1.05, .30, -.60), (-.58, .50, .60))); q = qmat(quat('z', 16)); put('bench_back', 'mineral_wool', A(box((-.06, 0, -.60), (.06, .58, .60))) @ q.T + [-1.03, .47, 0]); put('shelf', 'polymer', box((-1.52, .93, -.55), (-1.17, .934, .55)))
    put('bulkhead', 'steel', box((.985, .24, -.66), (.986, .93, .66))); put('dash_top', 'polymer', box((.42, .925, -.62), (.95, .928, .62))); put('dash_face', 'polymer', box((.42, .58, -.62), (.423, .925, .62)))
    put('engine', 'steel', box((1.18, .30, -.36), (1.54, .56, .135))); put('engine_head', 'aluminium', box((1.20, .561, -.34), (1.52, .72, .115))); put('gearbox', 'aluminium', box((1.20, .28, .14), (1.52, .56, .46))); put('battery', 'lead', box((1.22, .58, .26), (1.44, .76, .43))); put('radiator', 'aluminium', box((1.72, .30, -.32), (1.745, .66, .32)))


def build(R):
    fixed(R, 'car', 'car', AT, YAW, solids); q = quat('y', YAW); M = qmat(q)
    for p in json.load(open(FILE))['panes']:
        E = M @ A(p['axes']).T; screen = p['id'] == 'windscreen'
        R.pane(f"car_{p['id']}", 'glass_annealed' if screen else 'glass_tempered', M @ A(p['pos']) + AT, *p['size'], .005 if screen else .0035, q=quat_of(E), look='car_glass', corners=p['corners'], **({'film': True} if screen else {}))


def quat_of(M):
    """The turn that a matrix makes."""
    from scipy.spatial.transform import Rotation
    return Rotation.from_matrix(M).as_quat().tolist()


# ---- what the simulation is told

def four(q, even=False):
    """The smallest four-sided outline round a flat set of points, counter-clockwise."""
    from scipy.spatial import ConvexHull
    P = [p for p in A(q)[ConvexHull(q).vertices]]
    def meet(a, b, c, d): r, s_ = b - a, d - c; k = r[0] * s_[1] - r[1] * s_[0]; return None if abs(k) < 1e-9 else a + r * (((c - a)[0] * s_[1] - (c - a)[1] * s_[0]) / k)
    while len(P) > 4:
        best = None
        for i in range(len(P)):
            a, b, c, d = (P[(i + k) % len(P)] for k in (-1, 0, 1, 2)); x = meet(a, b, d, c)
            if x is None or (x - b) @ (b - a) < 0 or (x - c) @ (c - d) < 0: continue
            grow = abs((x - b)[0] * (c - b)[1] - (x - b)[1] * (c - b)[0]) if even else np.linalg.norm(x - b) + np.linalg.norm(x - c) - np.linalg.norm(c - b)
            if best is None or grow < best[0]: best = (grow, i, x)
        _, i, x = best; j = (i + 1) % len(P); P[i] = x; del P[j]
    P = A(P); return (P + (P * [-1, 1])[[int(np.argmin(np.linalg.norm(P - p * [-1, 1], axis=1))) for p in P]]) / 2 if even else P


def shell(S):
    """The outer skin as few flat triangles, for one half of the car: it is looked at from the side, above, the front and behind, and each view keeps what faces it most."""
    import bpy
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    names = [k for k in S if 'GLASS' not in k]; V, F, of = [], [], []
    for k in names: o = len(V); V += S[k]['P'].tolist(); F += (S[k]['T'] + o).tolist(); of += [k] * len(S[k]['T'])
    tr = BVHTree.FromPolygons(V, F); out, worst = [], []; step = .025
    for name, ax, sg, (a0, a1), (b0, b1), many in (('side', 2, 1, (-1.80, 2.02), (.215, .955), 88), ('quarter', 2, 1, (-1.66, -1.0), (.93, 1.36), 8), ('roof', 1, 1, (-1.52, .44), (0, .60), 16), ('hood', 1, 1, (.94, 1.94), (0, .72), 18), ('front', 0, 1, (.215, .80), (0, .80), 24), ('rear', 0, -1, (.215, 1.02), (0, .80), 22)):
        o = [i for i in range(3) if i != ax]; A_, B_ = np.arange(a0, a1 + .01, step), np.arange(b0, b1 + .01, step); G = np.full((len(A_), len(B_), 3), np.nan)
        for i, p in enumerate(A_):
            for j, q in enumerate(B_):
                e = np.zeros(3); e[ax] = 3 * sg; e[o[0]], e[o[1]] = p, q; d = np.zeros(3); d[ax] = -sg; h = tr.ray_cast(Vector(e), Vector(d))
                if h[0] is not None and '_body' in of[h[2]] and 'wheel' not in of[h[2]] and h[0][ax] * sg > dict(side=.5, quarter=.5, roof=1.2, hood=.66, front=1.4, rear=1.35)[name]: G[i, j] = h[0]
        W, Q = [], []; idx = {}
        for i in range(len(A_) - 1):
            for j in range(len(B_) - 1):
                c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]; P = A([G[k] for k in c])
                if np.isnan(P).any() or np.ptp(P[:, ax]) > .045 or (ax == 2 and P[:, 2].max() > .815 and P[:, 1].min() > .85): continue
                n = np.cross(P[2] - P[0], P[3] - P[1]); n = abs(n / np.linalg.norm(n)); lim = .70 if ax != 0 else .60
                if n[ax] < lim and n.argmax() != ax or n[ax] < .5: continue
                Q.append([idx.setdefault(k, len(idx)) for k in c])
        W = [G[k].tolist() for k in idx]; me = bpy.data.meshes.new(name); me.from_pydata(W, [], Q); ob = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(ob); m = ob.modifiers.new('d', 'DECIMATE'); m.ratio = many / 2 / len(Q); m.use_collapse_triangulate = True; e = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); e.calc_loop_triangles(); X = A([v.co[:] for v in e.vertices]); T = A([t.vertices[:] for t in e.loop_triangles]); t2 = tree([X[t] for t in T]); far = A([t2.find_nearest(Vector(p))[3] for p in W]); print(name, len(Q) * 2, 'faces to', len(T), 'off by', np.percentile(far, [50, 90, 98, 100]).round(4)); d = np.zeros(3); d[ax] = sg
        for t in X[T]: n = norm(np.cross(t[1] - t[0], t[2] - t[0])); n = n * np.sign(n @ d); out += [(t, n), (t * [1, 1, -1], n * [1, 1, -1])]
    return out


def measure():
    S, planes = source(); out = dict(skin=[], panes=[])
    for t, n in shell(S):
        c = t.mean(0); area = np.linalg.norm(np.cross(t[1] - t[0], t[2] - t[0])) / 2
        if area < 4e-4: continue
        plastic = (c[0] > 1.55 and c[1] < .70) or (c[0] < -1.40 and c[1] < .60); out['skin'].append(dict(mat='polymer' if plastic else 'steel', t=.003 if plastic else .0008, p=t.round(4).tolist(), n=n.round(5).tolist()))
    for k, name in WINDOWS.items():
        c, n = planes[k]; u = norm(np.cross([0, 1, 0], n)); v = np.cross(n, u); P = S[name]['P'] - c; Q = four(np.stack([P @ u, P @ v], 1), k in ('windscreen', 'back')); m = (Q.min(0) + Q.max(0)) / 2; Q = Q - m; o = min((np.roll(range(4), -i) for i in range(4)), key=lambda o: ((Q[o] - A([[-1, -1], [1, -1], [1, 1], [-1, 1]]) * np.ptp(Q, 0) / 2) ** 2).sum())
        out['panes'].append(dict(id=k, pos=(c + u * m[0] + v * m[1] - n * .006).round(4).tolist(), axes=[u.round(6).tolist(), v.round(6).tolist(), n.round(6).tolist()], size=np.ptp(Q, 0).round(4).tolist(), corners=Q[o].round(4).tolist()))
    w = S['wheel_fr_body']['P'] - A([1.2085, .29, 0]); r = np.hypot(w[:, 0], w[:, 1])
    for a, b in ((0, .05), (.05, .1), (.1, .17), (.17, .21), (.21, .25), (.25, .28), (.28, .3)): q = w[(r >= a) & (r < b), 2]; print('wheel', a, b, q.min().round(3) if len(q) else None, q.max().round(3) if len(q) else None)
    json.dump(out, open(FILE, 'w')); print(len(out['skin']), 'plates', [p['size'] for p in out['panes']])


if __name__ == '__main__' and 'measure' in sys.argv: blender(); measure()
