"""What is seen past the built street: plain houses that carry a picture of themselves with its light in it, and the sky. far.py [spp] [--sky]

Twelve house fronts are built like the near ones, stood where they belong, photographed square on and laid out on one picture. Then every
house down the street is a block with one of the fronts on it. Both pictures hold the fourth root of radiance / 12 in the units of the sky
scan, as web/public/assets/sky/street.webp does.
"""
import json, math, os, sys
import bpy
import numpy as np
from PIL import Image
import site_plan as SP, scene as SC, street
from site_plan import FOOT, ROAD, KX, FKX, FAR, FX, SN, PASS, END, SIDE_END, HALF, AXIS, OVER, Face, along
from mesh import Mesh
from meshlib import norm

OUT = os.path.join(SP.SHOP.REPO, 'web', 'areas', 'street', 'far'); PX, H = 64, 10.35; ATLAS = 2048
KNIT = SC.SKY_KLUX / SC.HDR_SKY           # what one unit of the sky scan is in kilonits
code = lambda a: np.round(np.clip(np.maximum(a, 0) / 12, 0, 1) ** .25 * 255).astype(np.uint8)
PAINTS = ['paint_red', 'paint_green', 'paint_blue', 'paint_cream', 'paint_black', 'paint_own']


def designs():
    """name: (origin, outward, width) of the twelve houses that sit for their picture."""
    d = {}; z = SN - 13.4
    for i, w in enumerate((6.8, 6.2, 6.9, 6.5)): z -= w; d[f'e{i}'] = ((FX, z), (-1, 0), w)
    z = -(END + 3)
    for i, w in enumerate((6.4, 6.9, 6.2, 6.7)): d[f'w{i}'] = ((FAR, z), (1, 0), w); z -= w
    for s, side in ((-1, 'n'), (1, 's')):
        t = SIDE_END
        for i, w in enumerate((6.6, 6.3)): d[f'{side}{i}'] = (tuple(along(t + w, -HALF) if s < 0 else along(t, HALF)), tuple(OVER * -s), w); t += w
    return d


def models():
    R = SP.Room(); rng = np.random.default_rng(12); D = designs()
    for k, (nm, (at, out, w)) in enumerate(D.items()):
        F = Face(R, nm, at, out, nm); wall = ['stock_brick', 'red_brick', 'painted_brick', 'stock_brick', 'dark_red_brick', 'stucco'][(k * 5 + 1) % 6]; pale = wall in ('painted_brick', 'stucco'); trim = 'trim_white' if pale else 'stone'; paint = PAINTS[(k * 5 + 2) % 6]
        street.frontage(F, w, 0, paint); F.wall('gf', 'brick', (0, w), (FOOT, 3.45), ([(.42, w - .42)], (FOOT, 2.92)), .33, wall)
        if k % 4 == 1: street.shutter(F, 'sh', (.455, w - .455), (0, 2.62)); F.box('dark', 'plaster', (.42, w - .42), (0, 2.92), (-.34, -.30), look='dim')
        else: street.shopfront(F, 'sf', (.42, w - .42), 2.92, [w * .4, .42, w - 1.37][k % 3], paint, stall=['stall_tiles', 'stall_green', 'stall_oxblood'][k % 3])
        street.upper(F, w, 0, street.floors(2 + k % 2, (1.2, 1.05) if k % 2 == 0 else (1.0, .95)), wall, trim=trim, head='hood' if k % 3 == 0 else 'flat', seed=60 + k)
    return R, D


def build_scene(R):
    from street_art import LOOKS, Dirt, turned, mouldings, OUT as S, WALLS, Art
    import pickle, concept
    m = Art(R, LOOKS, Dirt(R), turned, stained=lambda l: (.05, .15) if l in WALLS else None); mouldings(m); m.rest(); far = m.flush().merged(); near = pickle.load(open('/tmp/world/street.pkl', 'rb'))[0]
    bpy.ops.wm.read_factory_settings(use_empty=True); SC.world(); SC.sun(); mats = {}
    for nm, g in (('far', far), ('near', near)):
        for (cut, look), d in g.items():
            l = LOOKS[look]
            if look not in mats: mats[look] = SC.material('st_' + look, {**l, 'tex': os.path.join(S, 'tex', l['tex']), 'detail': None})
            o = SC.mesh(f'{nm}_{cut}__{look}', d, mats[look]); a = o.data.attributes.get('Top'); a.data.foreach_set('value', np.zeros(len(a.data), np.float32))
    G = SP.Room(); G.panes = R.panes + street.build().panes
    # stand-ins for the rows beyond the houses that sit, so that they get no more sky than they will have, and the ground before them
    G.box('g0', 'concrete', (FAR, -.3, -95), (FX, ROAD, -17), look='asphalt'); G.box('g1', 'concrete', (FAR + 2.7, -.2, -95), (KX, -.02, -95.1), look='asphalt')
    for i, (a, b) in enumerate((((FX, -95), (FX + 8, -44)), ((FAR - 8, -95), (FAR, -42.5)), ((FAR, -75), (FX, -70)))): G.box(f'b{i}', 'brick', (a[0], 0, a[1]), (b[0], 10, b[1]), look='stock_brick')
    concept.put(G, {}); return far


def shoot(D, spp):
    s = bpy.context.scene; SC.settings(spp, 3, 6); s.view_settings.view_transform = 'Raw'; s.view_settings.look = 'None'; s.view_settings.exposure = 0; s.view_settings.use_white_balance = False; f = s.render.image_settings; f.file_format = 'OPEN_EXR'; f.color_depth = '16'; cam = bpy.data.objects.new('sq', bpy.data.cameras.new('sq')); s.collection.objects.link(cam); s.camera = cam; cam.data.type = 'ORTHO'; cam.data.clip_start = .01; cam.data.clip_end = 40; s.world.node_tree.nodes['Backdrop'].inputs[1].default_value = 0
    from mathutils import Matrix, Vector
    A = np.zeros((ATLAS, ATLAS, 3), np.float32); at = {}; x = y = 0
    for nm, (o, out, w) in D.items():
        W, Hh = round(w * PX), round((H - FOOT) * PX); n = norm(np.array([out[0], 0, out[1]])); r = np.cross([0, 1, 0], n); c = np.array([o[0], 0, o[1]]) + r * w / 2 + n * 1.2 + np.array([0, (H + FOOT) / 2, 0])
        if x + W > ATLAS: x, y = 0, y + Hh + 2
        s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = W, Hh, 100; cam.data.sensor_fit = 'HORIZONTAL' if W > Hh else 'VERTICAL'; cam.data.ortho_scale = max(w, H - FOOT); to = lambda v: Vector((v[0], -v[2], v[1])); X, Y, Z = to(r), to((0, 1, 0)), to(n); cam.matrix_world = Matrix.Translation(to(c)) @ Matrix((X, Y, Z)).transposed().to_4x4()
        s.render.filepath = '/tmp/world/far.exr'; bpy.ops.render.render(write_still=True); i = bpy.data.images.load(s.render.filepath); i.colorspace_settings.name = 'Non-Color'; a = np.empty(W * Hh * 4, np.float32); i.pixels.foreach_get(a); bpy.data.images.remove(i); A[y:y + Hh, x:x + W] = a.reshape(Hh, W, 4)[::-1, :, :3]; at[nm] = (x, y, W, Hh); x += W + 2; print('front', nm, flush=True)
    return A, at, y + Hh


def houses(D, at, A):
    """Blocks down the street: front, the ledges that stand out from it, roof and chimney, all out of the one picture."""
    P, N, UV, T = [], [], [], []
    def quad(ps, uv, n): i = sum(map(len, P)); q = np.array(ps, float); f = np.cross(q[1] - q[0], q[2] - q[0]) @ n > 0; P.append(q); N.append(np.tile(np.array(n, float), (4, 1))); UV.append(np.array(uv, float) / ATLAS); T.append(np.array([[0, 1, 2], [0, 2, 3]] if f else [[0, 2, 1], [0, 3, 2]]) + i)
    dark = [(1, ATLAS - 6)] * 4; slate = [(12, ATLAS - 6)] * 4; brick = [(24, ATLAS - 6)] * 4; top = [(36, ATLAS - 6)] * 4
    def house(o, out, w, nm, flip=False, h=H, ledges=True):
        n = norm(np.array([out[0], 0, out[1]])); r = np.cross([0, 1, 0], n); o = np.array([o[0], 0, o[1]], float); x, y, W, Hh = at[nm]; V = lambda u, yy, d: o + r * u + n * d + np.array([0, yy, 0]); u0, u1 = (x + W - .5, x + .5) if flip else (x + .5, x + W - .5); v = lambda yy: y + (H - yy) * PX
        def front(y0, y1, d): quad([V(0, y0, d), V(w, y0, d), V(w, y1, d), V(0, y1, d)], [(u0, v(y0)), (u1, v(y0)), (u1, v(y1)), (u0, v(y1))], n)
        bands = [(9.15, 9.32, .24), (3.45, 3.54, .27), (2.90, 3.45, .10), (FOOT, 2.90, .0)] if ledges else []; last = H - .15
        for y0, y1, d in bands: front(y1, last, 0) if last > y1 + 1e-6 else None; front(y0, y1, d); last = y0
        if last > FOOT + 1e-6: front(FOOT, last, 0)
        for y0, y1, d in bands[:3]:
            quad([V(0, y1, 0), V(w, y1, 0), V(w, y1, d), V(0, y1, d)], [(u0, v(y1) + 1), (u1, v(y1) + 1)] + [(u1, v(y1) + 3), (u0, v(y1) + 3)], (0, 1, 0)); quad([V(0, y0, 0), V(w, y0, 0), V(w, y0, d), V(0, y0, d)], dark, (0, -1, 0))
            for u, g in ((0, -1), (w, 1)): quad([V(u, y0, 0), V(u, y0, d), V(u, y1, d), V(u, y1, 0)], [(u0, v(y0)), (u0, v(y0)), (u0, v(y1)), (u0, v(y1))], r * g)
        t = H - .15; quad([V(0, t, 0), V(w, t, 0), V(w, t, -.25), V(0, t, -.25)], top, (0, 1, 0)); quad([V(0, 9.1, -.25), V(w, 9.1, -.25), V(w, t, -.25), V(0, t, -.25)], brick, -n)
        for d0, d1 in ((-.25, -4.2), (-8.2, -4.2)): quad([V(0, 9.15, d0), V(w, 9.15, d0), V(w, 11.0, d1), V(0, 11.0, d1)], slate, norm(n * (1 if d0 > d1 else -1) * .42 + np.array([0, .9, 0])))
        for u in (0, w): quad([V(u, 0, 0), V(u, 0, -8.2), V(u, 9.15, -8.2), V(u, 9.15, 0)], brick, r * (1 if u else -1)); quad([V(u, 9.15, 0), V(u, 9.15, -8.2), V(u, 11, -4.2), V(u, 11, -4.2)], brick, r * (1 if u else -1))
        c = V(.4 if not flip else w - .4, 0, -4.2)
        for a, b in ((r * .3, n * .55), (n * .55, r * .3)):
            for g in (-1, 1): q = c + a * g; quad([q - b + (0, 10.2, 0), q + b + (0, 10.2, 0), q + b + (0, 12.4, 0), q - b + (0, 12.4, 0)], brick, norm(a) * g)
        quad([c - r * .3 - n * .55 + (0, 12.4, 0), c + r * .3 - n * .55 + (0, 12.4, 0), c + r * .3 + n * .55 + (0, 12.4, 0), c - r * .3 + n * .55 + (0, 12.4, 0)], dark, (0, 1, 0))
    rng = np.random.default_rng(3); width = {k: v[2] for k, v in D.items()}
    def row(kind, start, step, out, until, flipf=None):
        """Houses side by side from a point on, none like the one before it."""
        p = np.array(start, float); step = np.array(step, float) / np.linalg.norm(step); r = np.cross([0, 1, 0], norm(np.array([out[0], 0, out[1]])))[[0, 2]]; done, last, k = 0, None, 0
        while done < until:
            nm = kind[k % len(kind)] if k < len(kind) else rng.choice([x for x in kind if x != last]); w = width[nm]; o = p if r @ step > 0 else p + step * w; house(o, out, w, nm, flip=k >= len(kind) and rng.random() < .5); p = p + step * w; done += w; last = nm; k += 1
        return p
    e, w = ['e0', 'e1', 'e2', 'e3'], ['w0', 'w1', 'w2', 'w3']
    row(e, (FX, SN - 13.4), (0, -1), (-1, 0), 48); row([e[2], e[0], e[3], e[1]], (FX, PASS[1] + 7), (0, 1), (-1, 0), 50); row(w, (FAR, -(END + 3)), (0, -1), (1, 0), 50); row([w[1], w[3], w[0], w[2]], (FAR, END + 3), (0, 1), (1, 0), 48)
    row(['n0', 'n1'], along(SIDE_END, -HALF), AXIS, OVER, 60); row(['s0', 's1'], along(SIDE_END, HALF), AXIS, -OVER, 60)
    for z, out in ((-66.5, (0, 1)), (64.5, (0, -1))): row([w[2], w[0], w[3]], (-3.0, z) if out[1] < 0 else (-3.0, z), (-1, 0), out, 19)
    return [np.concatenate(x) for x in (P, N, UV, T)]


def stand(picture=True):
    """The far houses in the scene that is open: with their picture on, or as plain grey blocks that only shade and reflect."""
    d = dict(np.load('/tmp/world/far.npz')); d['C'] = np.ones((len(d['P']), 4)); m = bpy.data.materials.new('far'); N = SC.Nodes(m)
    if picture:
        i = bpy.data.images.load(f'{OUT}/houses.webp', check_existing=True); i.colorspace_settings.name = 'Non-Color'; c = N('ShaderNodeTexImage', N('ShaderNodeUVMap', uv_map='UV0'), image=i); c = N.vec('MULTIPLY', c, c); c = N.vec('MULTIPLY', c, c); N('ShaderNodeOutputMaterial', N('ShaderNodeEmission', c, 12 * KNIT), out=None)
    else: N('ShaderNodeOutputMaterial', N('ShaderNodeBsdfDiffuse', (.24, .19, .15, 1)), out=None)
    o = SC.mesh('far', d, m); o['cut'] = 'none'; return o


def patches(A, at):
    """Even colours for roofs, plain brick and what lies in the dark, in the last rows of the picture."""
    x, y, W, Hh = at['e0']; sun = A[y + 4:y + 40, x + 20:x + W - 20].mean((0, 1)); x, y, W, Hh = at['w1']; shade = A[y + 60:y + 100, x + 10:x + W - 10].mean((0, 1)); A[ATLAS - 12:, :] = 0
    for c, v in ((0, shade * .12), (1, np.array([.075, .08, .09]) * 9.5 / math.pi * .8 / KNIT), (2, shade * .6), (3, shade * 1.1)): A[ATLAS - 12:, c * 12:c * 12 + 11] = v
    return A


def sky():
    sys.path.insert(0, os.path.join(SP.SHOP.REPO, 'web', 'tools')); src = open(os.path.join(SP.SHOP.REPO, 'web', 'tools', 'street.py')).read().split('\na = read_hdr')[0]; ns = {}; exec(src, ns)
    a = ns['read_hdr']('/tmp/dl/street/hdri/urban_street_04_8k.hdr'); L = a @ np.array([.2126, .7152, .0722], np.float32); a *= np.minimum(1, 12 / np.maximum(L, 1e-6))[..., None]; h, w = a.shape[:2]; a = np.roll(a, -round(ns['SUN_AZ'] / 360 * w), 1); lo, hi = -6.0, 16.5
    y = (90 - np.linspace(hi, lo, 513)[:-1] - (hi - lo) / 1024) / 180 * h - .5; i = np.floor(y).astype(int); f = (y - i)[:, None, None]; b = a[i] * (1 - f) + a[i + 1] * f; Image.fromarray(code(b)).save(f'{OUT}/sky.webp', quality=90, method=6); print('sky', os.path.getsize(f'{OUT}/sky.webp') // 1024, 'KB'); return [lo, hi]


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True); p = f'{OUT}/far.json'; j = json.load(open(p)) if os.path.exists(p) else {}; j['coding'] = 'fourth root of radiance / 12, as sky/street.webp; the sun azimuth in the middle of the sky'
    if '--sky' in sys.argv: j['sky'] = dict(file='sky.webp', elevation=sky()); json.dump(j, open(p, 'w'), indent=1); sys.exit()
    spp = int(next((a for a in sys.argv[1:] if a.isdigit()), 32)); R, D = models(); build_scene(R); A, at, used = shoot(D, spp); print('rows used', used); A = patches(A / KNIT, at); Image.fromarray(code(A)).save(f'{OUT}/houses.webp', quality=88, method=6); P, N, UV, T = houses(D, at, A); np.savez('/tmp/world/far.npz', P=P, N=N, UV=UV, T=T)
    import export; G = export.Glb(); G.j['images'].append({'uri': 'houses.webp', 'mimeType': 'image/webp'}); G.j['textures'].append({'sampler': 0, 'source': 0}); G.j['materials'].append(dict(name='far', pbrMetallicRoughness=dict(baseColorTexture={'index': 0}, metallicFactor=0))); G.mat['far'] = 0
    G.node('far', [G.primitive(dict(P=P, N=N, UV=UV, T=T, C=np.ones((len(P), 4))), 'far')]); G.write(f'{OUT}/far.glb'); j['houses'] = 'far.glb'; json.dump(j, open(p, 'w'), indent=1)
