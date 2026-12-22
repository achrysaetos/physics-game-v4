"""Turns the CC0 model scans into props: puts each in its authoring frame, resizes its textures to our naming,
caches the mesh in /tmp/room/build/scans, and writes collision shapes measured on the mesh to scan_shapes.json."""
import json, math, os, sys
import bpy
import numpy as np
from PIL import Image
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
            key = name if len(G) == 1 else f'{name}{i}'; al = textures(parts[0][4], key, size if i == 0 else 256); o = np.cumsum([0] + [len(p[0]) for p in parts]); P = np.concatenate([p[0] for p in parts]) @ R.T * sc + off; rec[key] = dict(P=P, N=np.concatenate([p[1] for p in parts]) @ R.T, UV=np.concatenate([p[2] for p in parts]), T=np.concatenate([p[3] + k for p, k in zip(parts, o)])); meta[key] = bool(al)
        np.savez_compressed(f'{CACHE}/{name}.npz', keys=list(rec), **{f'{k}/{a}': v for k, d in rec.items() for a, v in d.items()}); P = allP + off
        if how: shapes[name] = cut(P, how)
        print(name, sum(len(d['T']) for d in rec.values()), 'tris', P.min(0).round(3), P.max(0).round(3), list(rec), flush=True)
    json.dump(dict(shapes=shapes, alpha=[k for k, v in meta.items() if v]), open(os.path.join(HERE, 'scan_shapes.json'), 'w'), indent=0)


if __name__ == '__main__': main()
