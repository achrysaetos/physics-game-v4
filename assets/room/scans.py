"""Turns the CC0 model scans into props: puts each in its authoring frame, resizes its textures to our naming,
caches the mesh in /tmp/room/build/scans, and writes collision shapes measured on the mesh to scan_shapes.json."""
import json, math, os, sys
import bpy
import numpy as np
from scipy import ndimage as ndi
from PIL import Image, ImageDraw, ImageFilter, ImageFont
import layout as LY

DL, HERE = '/tmp/dl/room/models', os.path.dirname(os.path.abspath(__file__)); CACHE = '/tmp/room/build/scans'; TEX = os.path.join(LY.REPO, 'web', 'public', 'assets', 'room', 'tex')
q = LY.quat; mul = LY.qmul
# prop mesh: model, object name filter, turn into the authoring frame, scale, how to cut it into boxes (axis, positions) or cylinder, texture size
SCANS = {
    'drill': ('Drill_01', '', None, 1, ('y', (.052, .118, .1345)), 512), 'radio': ('boombox', '', None, .8, ('y', (.215, .30)), 512), 'rusty_can': ('can_rusted', '', None, 1, 'cyl', 512),
    'cement_bag': ('cement_bag', '', None, .93, ('y', (.03, .13)), 1024), 'small_tin': ('cleaner_tin_01', '', None, 1, 'cyl', 512), 'extinguisher': ('korean_fire_extinguisher_01', '', None, .92, ('y', (.13, .47)), 512),
    'thermos': ('modified_thermos', '', None, 1, ('x', (.048,)), 512), 'crowbar': ('crowbar_01', '', q('z', -90), 1, ('x', (-.20, .20)), 512), 'dustpan': ('dustpan', '', None, 1, ('z', (-.10, .02)), 512),
    'handsaw': ('handsaw_wood', '', q('z', 90), 1, ('z', (.0, .06)), 512), 'tape_measure': ('measuring_tape_01', '', None, 1, ('z', (-.05,)), 512), 'stool': ('metal_stool_02', '', None, 1, None, 512),
    'toolbox': ('metal_toolbox', '', None, 1, ('y', (.122, .20)), 512), 'sledgehammer': ('sledgehammer_01', '', None, 1, ('y', (.02, .06, .895)), 512), 'screwdriver': ('screwdriver', '', q('z', -90), 1, ('x', (.005,)), 512),
    'broom': ('wooden_broom', '', None, 1, ('y', (.09, .165)), 512), 'stepladder': ('wooden_ladder', '', None, 1, None, 1024), 'work_lamp': ('flood_lights', 'standing_single', None, 1, None, 512),
    'rubble_bag': ('trashbag', '', None, .92, ('y', (.12, .34, .44)), 512), 'gloves': ('garden_gloves_01', '', None, 1, ('x', (0,)), 512), 'clipboard': ('clipboard', '', None, 1, ('z', (-.12,)), 512),
    'pliers': ('pliers', '', mul(q('x', 90), q('y', 0)), 1, ('z', (0,)), 512), 'spray_can': ('spray_paint_bottles', 'bottles_dirty', None, 1, 'cyl', 512), 'parked_car': ('covered_car', '', None, 1, None, 512),
}


def load(model, filt):
    """All meshes of a model as arrays in contract axes, grouped by material."""
    bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath=f'{DL}/{model}/{model}.gltf'); out = {}
    for o in bpy.data.objects:
        if o.type != 'MESH' or filt not in o.name: continue
        me = o.data; me.calc_loop_triangles(); M = np.array(o.matrix_world); n = len(me.vertices); co = np.empty(n * 3); me.vertices.foreach_get('co', co); co = co.reshape(-1, 3) @ M[:3, :3].T + M[:3, 3]
        nl = len(me.loops); nr = np.empty(nl * 3); me.corner_normals.foreach_get('vector', nr); nr = nr.reshape(-1, 3) @ np.linalg.inv(M[:3, :3]); vi = np.empty(nl, int); me.loops.foreach_get('vertex_index', vi); uv = np.empty(nl * 2); me.uv_layers.active.data.foreach_get('uv', uv); uv = uv.reshape(-1, 2)
        t = np.empty(len(me.loop_triangles) * 3, int); me.loop_triangles.foreach_get('loops', t); mi = np.empty(len(me.loop_triangles), int); me.loop_triangles.foreach_get('material_index', mi); t = t.reshape(-1, 3)
        for k, m in enumerate(me.materials):
            tt = t[mi == k]
            if not len(tt): continue
            key = np.round(np.c_[co[vi], nr * .5, uv][tt.ravel()], 5); _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True); l = tt.ravel()[first]; P, N, U = co[vi[l]], nr[l], uv[l]
            out.setdefault(m.name.split('.')[0], []).append((np.stack([P[:, 0], P[:, 2], -P[:, 1]], 1), np.stack([N[:, 0], N[:, 2], -N[:, 1]], 1), np.stack([U[:, 0], 1 - U[:, 1]], 1), inv.reshape(-1, 3), m))
    return out


def textures(mat, name, size):
    """Principled inputs to <name>_d/_n/_o.webp. Returns whether the cut-out alpha is used."""
    b = next(n for n in mat.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    def src(sock):
        s = b.inputs[sock]; seen = 0
        while s.is_linked and seen < 6:
            n = s.links[0].from_node
            if n.type == 'TEX_IMAGE': return n.image
            s = next((i for i in n.inputs if i.is_linked), None); seen += 1
            if s is None: return None
    def arr(im, ch=3):
        w, h = im.size; a = np.empty(w * h * 4, np.float32); im.pixels.foreach_get(a); a = (np.clip(a.reshape(h, w, 4)[::-1], 0, 1) * 255 + .5).astype(np.uint8); return np.asarray(Image.fromarray(a[..., :ch]).resize((size, size), Image.LANCZOS))
    sv = lambda a, s, q_: Image.fromarray(a).save(f'{TEX}/p_{name}_{s}.webp', quality=q_, method=5); d, n, r = src('Base Color'), src('Normal'), src('Roughness'); al = src('Alpha'); alpha = al is not None
    c = arr(d, 4) if d else np.full((size, size, 4), 128, np.uint8)
    if alpha: c = c.copy(); c[..., 3] = arr(al, 4)[..., 3]
    sv(c if alpha else c[..., :3], 'd', 84); sv(arr(n) if n else np.full((size, size, 3), (128, 128, 255), np.uint8), 'n', 84); o = arr(r).copy() if r else np.full((size, size, 3), (255, 150, 0), np.uint8); o[..., 0] = 255
    if not src('Metallic'): o[..., 2] = 0
    sv(o, 'o', 80); return alpha


def british(im):
    """The coloured band off the foot, a blue powder panel over the instructions, fire classes as square signs."""
    face = lambda n: ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf', n); a = np.asarray(im).copy(); r = np.random.default_rng(8); strip = a[300:1024, :30].astype(int); warm = (strip[..., 0] > 150) & (strip[..., 1] > 70) & (strip[..., 2] < 90)
    red = np.asarray(im.crop((60, 860, 90, 960)).resize((30, 724), Image.BICUBIC).filter(ImageFilter.GaussianBlur(3))).astype(float); g = strip[..., :1] / 215.0; a[300:1024, :30] = np.where(ndi.binary_dilation(warm, iterations=3)[..., None], np.clip(red * np.clip(g, .75, 1.1), 0, 255), strip).astype(np.uint8); im = Image.fromarray(a); d = ImageDraw.Draw(im)
    d.rectangle((192, 508, 438, 588), fill=(222, 220, 212)); d.rectangle((196, 512, 434, 584), fill=(26, 44, 122)); d.text((315, 535), 'ABC POWDER', font=face(29), fill=(232, 232, 226), anchor='mm'); d.text((315, 565), 'FIRE EXTINGUISHER', font=face(17), fill=(232, 232, 226), anchor='mm')
    for _ in range(60): x, y, q = r.uniform(192, 438), r.uniform(508, 588), r.uniform(.5, 1.6); d.ellipse((x - q, y - q, x + q, y + q), fill=(120, 40, 34))
    for k in range(3):
        x = 361 + 24 * k; d.rectangle((x - 1, 614, x + 20, 638), fill=(226, 225, 219)); d.rectangle((x, 616, x + 18, 636), fill=(188, 34, 28)); d.polygon([(x + 4, 632), (x + 5, 625), (x + 8, 628), (x + 9, 619), (x + 13, 626), (x + 14, 632)], fill=(236, 234, 226))
    return im


def blue_bar(im):
    """What is left of the crowbar's paint turns from the floor's own grey to a tool maker's blue."""
    a = np.asarray(im).astype(float); t = np.clip((a[..., 1] - a[..., 0]) / 10 + .1, 0, 1)[..., None]; l = a.mean(-1, keepdims=True) / 88; return Image.fromarray(np.clip(a * (1 - t) + l * np.array([38, 82, 150.]) * 1.15 * t, 0, 255).astype(np.uint8))


def dress(key):
    """Changes to a scan's pictures, once, after textures(): English print on the extinguisher, softer grain on the ladder, which low sun made look like bark."""
    f = lambda s: f'{TEX}/p_{key}_{s}.webp'; r = np.random.default_rng(5); face = lambda n, b=True: ImageFont.truetype(f'/usr/share/fonts/truetype/dejavu/DejaVuSans{"-Bold" if b else ""}.ttf', n)
    def worn(im, at, layer, keep=.93, cell=5):
        """Lays print on a picture and wears it with specks of `cell` texels."""
        w, h = layer.size; n = np.asarray(Image.fromarray((r.random((h // cell + 2, w // cell + 2)) * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC), float) / 255; a = np.asarray(layer).copy(); a[..., 3] = (a[..., 3] * np.clip((keep - n) * 9, .12, 1)).astype(np.uint8); im.paste(Image.fromarray(a), at, Image.fromarray(a))
    if key == 'crowbar': blue_bar(Image.open(f('d')).convert('RGB')).save(f('d'), quality=82, method=5)
    if key == 'stepladder':
        n = np.asarray(Image.open(f('n')).convert('RGB').filter(ImageFilter.GaussianBlur(.7)), float) / 127.5 - 1; n[..., :2] *= .38; n[..., 2] = np.sqrt(np.clip(1 - (n[..., :2] ** 2).sum(-1), 0, 1)); Image.fromarray(((n + 1) * 127.5 + .5).astype(np.uint8)).save(f('n'), quality=84, method=5)
    if key == 'extinguisher0':
        im = Image.open(f('d')).convert('RGB').resize((1024, 1024), Image.LANCZOS)
        box = (8, 8, 330, 136); red = im.crop((8, 150, 330, 162)).resize((322, 128)).filter(ImageFilter.GaussianBlur(5)); im.paste(red, box[:2]); L = Image.new('RGBA', (322, 128)); d = ImageDraw.Draw(L); white = (222, 216, 204, 255)
        for y in (9, 113): d.rectangle((14, y, 308, y + 4), fill=white)
        d.text((161, 44), 'FIRE', font=face(44), fill=white, anchor='mm'); d.text((161, 87), 'EXTINGUISHER', font=face(30), fill=white, anchor='mm'); worn(im, box[:2], L, .90)
        x0, y0, x1, y1 = 196, 598, 434, 690; L = Image.new('RGBA', (x1 - x0, y1 - y0), (226, 225, 219, 255)); d = ImageDraw.Draw(L); w, h = L.size; d.rectangle((0, 0, w, 11), fill=(196, 96, 32, 255)); d.rectangle((80, 0, 158, h), fill=(24, 40, 118, 255)); d.text((119, 14), 'POWDER', font=face(15), fill=(240, 240, 236, 255), anchor='mm'); d.text((119, 44), '3 kg', font=face(24), fill=(240, 240, 236, 255), anchor='mm'); d.text((119, 74), 'BS EN 3', font=face(11), fill=(240, 240, 236, 255), anchor='mm')
        for k in range(8): d.rectangle((6, 18 + k * 9, 6 + r.integers(48, 68), 21 + k * 9), fill=(70, 70, 74, 255))
        for k, c in enumerate('ABC'): d.ellipse((164 + k * 24, 18, 184 + k * 24, 38), outline=(176, 30, 26, 255), width=2); d.text((174 + k * 24, 28), c, font=face(13), fill=(40, 40, 44, 255), anchor='mm')
        for k in range(4): d.rectangle((164, 50 + k * 10, 164 + r.integers(44, 68), 53 + k * 10), fill=(70, 70, 74, 255))
        worn(im, (x0, y0), L, 1.05, 7); british(im).save(f('d'), quality=82, method=5)
    if key == 'extinguisher2':
        im = Image.open(f('d')).convert('RGBA').resize((512, 512), Image.LANCZOS); al = im.getchannel('A'); im = im.convert('RGB'); red, ink, pen = (178, 52, 46), (66, 64, 66), (38, 44, 88); L = Image.new('RGBA', (214, 296)); d = ImageDraw.Draw(L); paper = im.crop((280, 210, 494, 440)).resize((214, 296)); im.paste(paper, (20, 22))
        d.rectangle((3, 3, 210, 292), outline=red, width=5); d.rectangle((3, 3, 210, 40), fill=red); d.text((107, 15), 'FIRE EXTINGUISHER', font=face(15), fill=(236, 232, 224), anchor='mm'); d.text((107, 31), 'SERVICE RECORD', font=face(12), fill=(236, 232, 224), anchor='mm')
        for x, s in ((10, 'DATE'), (74, 'SIGNED'), (152, 'RESULT')): d.text((x, 47), s, font=face(11), fill=ink)
        for y in range(62, 290, 22): d.line((6, y, 208, y), fill=ink, width=1)
        for x in (70, 148): d.line((x, 42, x, 290), fill=ink, width=1)
        for k, s in enumerate(('11/02/21', '09/03/22', '14/02/23', '20/02/24', '18/03/25', '02/03/26')):
            y = 74 + 22 * k; d.text((11, y - 6), s, font=face(11, False), fill=pen); x = np.linspace(80, 136, 26); d.line([(a, y + 5 * np.sin(j * 1.35 + k * .7) * r.uniform(.4, 1)) for j, a in enumerate(x)], fill=pen, width=2); d.text((162, y - 7), 'OK', font=face(12, False), fill=pen)
        worn(im, (20, 22), L, 1.02, 6); im.putalpha(al); im.save(f('d'), quality=82, method=5)


def cut(P, how):
    if how == 'cyl': lo, hi = P.min(0), P.max(0); r = max(hi[0] - lo[0], hi[2] - lo[2]) / 2; c = (lo + hi) / 2; return [{'cyl': [round(r, 4), round((hi[1] - lo[1]) / 2, 4)], 'pos': c.round(4).tolist()}]
    ax = 'xyz'.index(how[0]); e = [-9, *how[1], 9]; out = []
    for a, b in zip(e[:-1], e[1:]):
        # vertices are dense on scans, so slab bounds from the vertices are enough
        m = (P[:, ax] >= a - .002) & (P[:, ax] <= b + .002)
        if m.sum() < 3: continue
        lo, hi = P[m].min(0), P[m].max(0); lo[ax], hi[ax] = max(lo[ax], a), min(hi[ax], b); out.append({'box': ((hi - lo) / 2).round(4).tolist(), 'pos': ((hi + lo) / 2).round(4).tolist()})
    return out


def main():
    os.makedirs(CACHE, exist_ok=True); os.makedirs(TEX, exist_ok=True); shapes, meta = {}, {}
    for name, (model, filt, rot, sc, how, size) in SCANS.items():
        G = load(model, filt); R = np.eye(3) if rot is None else LY.qmat(rot); allP = np.concatenate([p[0] for g in G.values() for p in g]) @ R.T * sc; lo, hi = allP.min(0), allP.max(0)
        off = np.array([0 if how and how != 'cyl' else -(lo[0] + hi[0]) / 2, -lo[1], 0 if how and how != 'cyl' else -(lo[2] + hi[2]) / 2]); 
        if name in ('stepladder', 'stool', 'work_lamp', 'parked_car'): off[[0, 2]] = 0 if name != 'work_lamp' else -np.array([1.0, 0])
        rec = {}
        for i, (m, parts) in enumerate(G.items()):
            key = name if len(G) == 1 else f'{name}{i}'; al = textures(parts[0][4], key, size if i == 0 else 256); dress(key); o = np.cumsum([0] + [len(p[0]) for p in parts]); P = np.concatenate([p[0] for p in parts]) @ R.T * sc + off; rec[key] = dict(P=P, N=np.concatenate([p[1] for p in parts]) @ R.T, UV=np.concatenate([p[2] for p in parts]), T=np.concatenate([p[3] + k for p, k in zip(parts, o)])); meta[key] = bool(al)
        np.savez_compressed(f'{CACHE}/{name}.npz', keys=list(rec), **{f'{k}/{a}': v for k, d in rec.items() for a, v in d.items()}); P = allP + off
        if how: shapes[name] = cut(P, how)
        print(name, sum(len(d['T']) for d in rec.values()), 'tris', P.min(0).round(3), P.max(0).round(3), list(rec), flush=True)
    json.dump(dict(shapes=shapes, alpha=[k for k, v in meta.items() if v]), open(os.path.join(HERE, 'scan_shapes.json'), 'w'), indent=0)


if __name__ == '__main__': main()
