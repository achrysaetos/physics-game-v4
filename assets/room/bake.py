"""Bakes the room's light with Cycles: bake.py [grid] [map] [finish] [--fast]. Units are kilolux.

`map finish` only filters the last map's samples again.

Everything holds skylight plus all bounced light, the sun's bounces included. The sun's own direct light is left out of the map and the grid.
Loose props are left out as well, because they move.
"""
import json, math, os, sys, time
import bpy
import numpy as np
import layout as LY, scene as SC
from looks import LOOKS

OUT = os.path.join(LY.REPO, 'web', 'public', 'assets', 'room', 'light'); TMP = '/tmp/room/build'
CELLS, ORIGIN, STEP = (24, 7, 15), (-5.75, .12, -3.5), .5      # the renderer's own grid
REACH = .024 * 2.9      # how far apart in metres texels may lie that are averaged, two texels of the coarsest chart
FAST = '--fast' in sys.argv; Q = .1 if FAST else 1


def image(name, w, h): i = bpy.data.images.new(name, w, h, float_buffer=True, alpha=False); i.colorspace_settings.name = 'Non-Color'; return i
def read(i): a = np.empty(i.size[0] * i.size[1] * 4, np.float32); i.pixels.foreach_get(a); return a.reshape(i.size[1], i.size[0], 4)[::-1, :, :3].copy()      # rows top first


def write(path, a, codec='DWAA'):
    h, w = a.shape[:2]; i = image('out', w, h); px = np.ones((h, w, 4), np.float32); px[..., :3] = a[::-1]; i.pixels.foreach_set(px.ravel()); i.update(); s = bpy.context.scene; f = s.render.image_settings; f.file_format = 'OPEN_EXR'; f.color_mode = 'RGB'; f.color_depth = '16'; f.exr_codec = codec; os.makedirs(os.path.dirname(path), exist_ok=True); i.save_render(path, scene=s); bpy.data.images.remove(i); print(os.path.relpath(path, LY.REPO), f'{os.path.getsize(path) / 1e6:.2f} MB  mean {a.mean():.3f} max {a.max():.2f}', flush=True)


def denoise(a):
    """OpenImageDenoise by way of the compositor, in a scene of its own."""
    h, w = a.shape[:2]; back = bpy.context.window.scene; s = bpy.data.scenes.new('dn'); bpy.context.window.scene = s; i = image('dn', w, h); px = np.ones((h, w, 4), np.float32); px[..., :3] = a[::-1]; i.pixels.foreach_set(px.ravel()); i.update()
    t = bpy.data.node_groups.new('dn', 'CompositorNodeTree'); t.interface.new_socket('Image', in_out='OUTPUT', socket_type='NodeSocketColor'); n = t.nodes.new('CompositorNodeImage'); n.image = i; d = t.nodes.new('CompositorNodeDenoise'); o = t.nodes.new('NodeGroupOutput'); t.links.new(n.outputs[0], d.inputs[0]); t.links.new(d.outputs[0], o.inputs[0]); s.compositing_node_group = t
    r = s.render; r.resolution_x, r.resolution_y, r.resolution_percentage = w, h, 100; r.engine = 'CYCLES'; s.cycles.samples = 1; r.use_compositing = True; r.compositor_device = 'CPU'; c = bpy.data.objects.new('dn', bpy.data.cameras.new('dn')); s.collection.objects.link(c); s.camera = c; f = r.image_settings; f.file_format = 'OPEN_EXR'; f.color_depth = '32'; r.filepath = f'{TMP}/dn.exr'; bpy.ops.render.render(write_still=True, scene='dn')
    q = bpy.data.images.load(r.filepath); q.colorspace_settings.name = 'Non-Color'; b = read(q); bpy.data.images.remove(q); bpy.data.images.remove(i); bpy.context.window.scene = back; bpy.data.scenes.remove(s); return np.maximum(b, 0)


def spread(a, ok, n):
    """Grows valid texels outward n times, so gutters and texels buried in other solids take their neighbours' light."""
    a = a * ok[..., None]; ok = ok.copy()
    for _ in range(n):
        s, k = np.zeros_like(a), np.zeros(ok.shape, np.float32)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                if dx or dy: s += np.roll(a * ok[..., None], (dy, dx), (0, 1)); k += np.roll(ok, (dy, dx), (0, 1))
        new = ~ok & (k > 0); a[new] = s[new] / k[new][:, None]; ok |= new
    return a, ok


def plain(look, target):
    """Diffuse stand-in for a look: same colour, no gloss, metals grey, so every texel has something to divide by."""
    s = LOOKS[look]; m = bpy.data.materials.new('b_' + look); N = SC.Nodes(m); uv = N('ShaderNodeUVMap', uv_map='UV0'); t = N.tex(s['tex'] + '_d.webp', uv, False); vc = N('ShaderNodeVertexColor', layer_name='Col'); c = N.vec('MULTIPLY', N.vec('MULTIPLY', t, vc), s['color']); c = N.vec('MAXIMUM', c, (.02, .02, .02)); N('ShaderNodeOutputMaterial', N('ShaderNodeBsdfDiffuse', c), out=None); i = N('ShaderNodeTexImage', N('ShaderNodeUVMap', uv_map='UV1'), image=target, out=None); m.node_tree.nodes.active = i; return m


def one_mesh(name, groups, uv1, mats):
    """All static geometry as one object, so one bake call fills the atlas. What borrows its light from the floor stays out."""
    groups = {k: {**g, 'T': g['T'][g['W'][g['T'][:, 0]] > 0]} for k, g in groups.items()}
    ks = list(groups); o = np.cumsum([0] + [len(groups[k]['P']) for k in ks]); cat = lambda f: np.concatenate([groups[k][f] for k in ks]); looks = sorted({k[1] for k in ks}); d = dict(P=cat('P'), N=cat('N'), UV=cat('UV'), C=cat('C'), T=np.concatenate([groups[k]['T'] + a for k, a in zip(ks, o)])); ob = SC.mesh(name, d, mats[looks[0]], np.concatenate([uv1[k] for k in ks])); me = ob.data
    for l in looks[1:]: me.materials.append(mats[l])
    me.polygons.foreach_set('material_index', np.concatenate([np.full(len(groups[k]['T']), looks.index(k[1]), np.int32) for k in ks])); me.uv_layers.active = me.uv_layers['UV1']; me.uv_layers['UV1'].active_render = True; me.update(); return ob


def bake(ob, img, direct, spp):
    """Irradiance in kilolux: skylight alone when direct, all bounces of sun and sky otherwise."""
    s = bpy.context.scene; print(time.strftime('%H:%M:%S'), flush=True); SC.settings(max(4, int(spp * Q)), 4, 10); s.cycles.use_denoising = False; s.cycles.use_adaptive_sampling = False; s.cycles.sample_clamp_indirect = 60; SC.sun(not direct); bpy.ops.object.select_all(action='DESELECT'); ob.select_set(True); bpy.context.view_layer.objects.active = ob
    bpy.ops.object.bake(type='DIFFUSE', pass_filter={'DIRECT'} if direct else {'INDIRECT'}, margin=0, use_clear=True); print(ob.name, 'sky' if direct else 'bounce', time.strftime('%H:%M:%S'), flush=True); return read(img) * math.pi


def static_scene():
    import art, lightmap
    groups = art.build_room().merged(); uv1, density = lightmap.unwrap(groups); bpy.ops.wm.read_factory_settings(use_empty=True); img = image('lm', lightmap.SIZE, lightmap.SIZE); mats = {k[1]: None for k in groups}; mats = {l: plain(l, img) for l in mats}; ob = one_mesh('static', groups, uv1, mats); gm = {'glass_w': SC.glass_material('glass_w', 'glass_w', (.90, .93, .92)), 'glass_p': SC.glass_material('glass_p', 'glass_p', (.93, .965, .955))}
    for p in LY.build().panes: d, pl = SC.pane_mesh(p); SC.mesh(p['id'], d, gm[pl])
    SC.world(); SC.sun(); return groups, uv1, density, img, ob, mats


def guide(ob, img, kind):
    """World position or normal of every texel."""
    SC.settings(1, 4, 0); bpy.context.scene.cycles.use_denoising = False; bpy.ops.object.select_all(action='DESELECT'); ob.select_set(True); bpy.context.view_layer.objects.active = ob; bpy.ops.object.bake(type=kind, normal_space='OBJECT', margin=0, use_clear=True); return read(img)


def smooth(e, ok, P, N):
    """Averages each texel with those around it on the same flat piece of surface, wider where the samples were few and noisy, as in the bays between studs."""
    lum = e @ np.array([.2126, .7152, .0722], np.float32); out = [e]; rough = None
    for hop in (1, 2, 4, 8):
        a = out[-1]; la = a @ np.array([.2126, .7152, .0722], np.float32); s, w = np.zeros_like(a), np.zeros(ok.shape, np.float32); m1, m2 = np.zeros_like(w), np.zeros_like(w)
        for dy, ky in zip(range(-2, 3), (1, 4, 6, 4, 1)):
            for dx, kx in zip(range(-2, 3), (1, 4, 6, 4, 1)):
                r = lambda q: np.roll(q, (dy * hop, dx * hop), (0, 1)); d = r(P) - P; k = ky * kx * r(ok) * ((r(N) * N).sum(-1) > .9) * np.exp(-((d * N).sum(-1) / .006) ** 2) * ((d * d).sum(-1) < (REACH * hop) ** 2)
                if rough is not None: k = k * np.exp(-(np.log((r(la) + 1e-3) / (la + 1e-3)) / (.18 + 1.5 * rough)) ** 2)      # a step in the light, as from one side of a wall to the other, stays a step
                k = k.astype(np.float32); s += r(a) * k[..., None]; w += k
                if rough is None: m1 += r(lum) * k; m2 += r(lum) ** 2 * k
        out.append(np.where(ok[..., None], s / np.maximum(w, 1e-6)[..., None], a))
        if rough is None: m1 /= np.maximum(w, 1e-6); rough = np.sqrt(np.maximum(m2 / np.maximum(w, 1e-6) - m1 * m1, 0)) / np.maximum(m1, 1e-5)
    rough = np.where(ok, rough, 0); g = rough.copy()
    for _ in range(3): g = np.maximum(g, .25 * sum(np.roll(g, d, x) for d in (-1, 1) for x in (0, 1)))
    print('texel noise, median and worst tenth', np.percentile(rough[ok], [50, 90]).round(3)); at = np.clip(np.log2(np.maximum(g, 1e-3) / .08), 0, 3.999); i = at.astype(int); f = (at - i)[..., None]; o = np.stack(out); y, x = np.indices(i.shape); return o[i, y, x] * (1 - f) + o[i + 1, y, x] * f


def buried(P, N, ok):
    """Texels of faces that lie against another solid. They are seen only where a wall is cut away from the camera, and light creeping through the joint would leave them black with bright rims."""
    at = np.flatnonzero(ok); hit = np.zeros(len(at), bool)
    for q in (P[ok] + N[ok] * .012, P[ok] + N[ok] * .026):      # two depths, for joints up to the thickness of a coat of plaster
        for s in LY.spec(LY.build())['solids']:
            if s['shape'] != 'box': continue
            h = np.array(s['size']) / 2 - .003; M = LY.qmat(s.get('quat') or (0, 0, 0, 1)); r = np.abs(M) @ h; ax = np.argmin(r); near = np.flatnonzero(np.abs(q[:, ax] - s['pos'][ax]) < r[ax]); near = near[(np.abs(q[near] - s['pos']) < r).all(1)]
            if len(near): hit[near] |= (np.abs((q[near] - s['pos']) @ M) < h).all(1)
    out = np.zeros(ok.shape, bool); out.flat[at[hit]] = True; return out


def light_map(st):
    groups, uv1, density, img, ob, mats = st; import lightmap; raw = f'{TMP}/map.npz'
    if 'finish' in sys.argv: z = np.load(raw); a, b = z['sky'].astype(np.float32), z['bounce'].astype(np.float32)
    else: a = bake(ob, img, True, 64); b = bake(ob, img, False, 224); np.savez_compressed(raw, sky=a.astype(np.float16), bounce=b.astype(np.float16))
    P, N = guide(ob, img, 'POSITION'), guide(ob, img, 'NORMAL') * 2 - 1; N /= np.maximum(np.linalg.norm(N, axis=-1, keepdims=True), 1e-6)
    ok = (a + b).sum(-1) > 3e-3; print('texels lit', ok.mean()); hid = buried(P, N, ok) & ((a + b).sum(-1) < .35 * np.median((a + b).sum(-1)[ok])); ok &= ~hid; print('hidden faces', hid.mean()); e = smooth(a, ok, P, N) + smooth(b, ok, P, N)
    e, ok2 = spread(e, ok, 6); e = denoise(np.where(ok2[..., None], e, np.median(e[ok], 0))); write(f'{OUT}/lightmap.exr', e); return dict(file='lightmap.exr', size=lightmap.SIZE, texelsPerMetre=round(density, 1))


def inside(P):
    """Which points lie in a solid."""
    hit = np.zeros(len(P), bool)
    for s in LY.spec(LY.build())['solids']:
        if s['shape'] == 'box': q = (P - s['pos']) @ LY.qmat(s.get('quat') or (0, 0, 0, 1)); hit |= (np.abs(q) < np.array(s['size']) / 2 + .015).all(1)
        elif s['id'] == 'column': c = np.array(s['points']) + s['pos']; hit |= ((P > c.min(0) - .015) & (P < c.max(0) + .015)).all(1)
    return hit


def basis(n): x, y, z = n.T; return np.stack([np.ones_like(x), x, y, z, x * y, y * z, z * x, x * x - z * z, 3 * y * y - 1], 1)


def probe_grid(st):
    nx, ny, nz = CELLS; g = np.stack(np.meshgrid(np.arange(nx), np.arange(ny), np.arange(nz), indexing='ij'), -1).reshape(-1, 3); P = g * STEP + ORIGIN; bad = inside(P); K = 32; i = np.arange(K) + .5; y = 1 - 2 * i / K; ph = i * math.pi * (1 + 5 ** .5); D = np.stack([np.sqrt(1 - y * y) * np.cos(ph), y, np.sqrt(1 - y * y) * np.sin(ph)], 1); up = np.where(np.abs(D[:, 1:2]) < .9, [[0, 1, 0]], [[1, 0, 0]]); a = np.cross(up, D); a /= np.linalg.norm(a, axis=1, keepdims=True); b = np.cross(D, a)
    W = 256; n = len(P) * K; Hh = -(-n // W); tri = np.stack([a * math.cos(t) + b * math.sin(t) for t in (0, 2 * math.pi / 3, 4 * math.pi / 3)], 1) * .003; V_ = (P[:, None, None] + tri[None]).reshape(-1, 3); N_ = np.broadcast_to(D[None, :, None], (len(P), K, 3, 3)).reshape(-1, 3); k = np.arange(n); c = np.stack([k % W + .5, k // W + .5], 1); uv = (c[:, None] + np.array([(-.9, -.6), (.9, -.6), (0, 1.1)]) * .8).reshape(-1, 2) / (W, Hh)
    img = image('pg', W, Hh); m = bpy.data.materials.new('probe'); Nn = SC.Nodes(m); Nn('ShaderNodeOutputMaterial', Nn('ShaderNodeBsdfDiffuse', (.5, .5, .5, 1)), out=None); q = Nn('ShaderNodeTexImage', Nn('ShaderNodeUVMap', uv_map='UV1'), image=img, out=None); m.node_tree.nodes.active = q
    o = SC.mesh('probes', dict(P=V_, N=N_, UV=uv, C=np.ones((len(V_), 4)), T=np.arange(3 * n).reshape(-1, 3)), m, uv)
    for v in ('diffuse', 'glossy', 'transmission', 'volume_scatter', 'shadow', 'camera'): setattr(o, 'visible_' + v, False)
    e = (bake(o, img, True, 512) + bake(o, img, False, 2000)).reshape(-1, 3)[:n].reshape(len(P), K, 3); B9 = basis(D); C = np.einsum('ck,pkr->pcr', np.linalg.pinv(B9), e); print('fit error', np.abs(np.einsum('kc,pcr->pkr', B9, C) - e).mean() / e.mean())
    ok = ~bad & (e.mean((1, 2)) > .002); print('probes in solids', int(bad.sum()), 'dark', int((~ok).sum())); G = C.reshape(nx, ny, nz, 27); okg = ok.reshape(nx, ny, nz)
    while not okg.all():
        s, w = np.zeros_like(G), np.zeros(okg.shape)
        for ax in range(3):
            for d in (-1, 1):
                r = np.roll(G * okg[..., None], d, ax); kk = np.roll(okg, d, ax).astype(float); edge = [slice(None)] * 3; edge[ax] = 0 if d == 1 else -1; kk[tuple(edge)] = 0; s += r * (kk > 0)[..., None]; w += kk
        new = ~okg & (w > 0); G[new] = s[new] / w[new][:, None]; okg = okg | new
    os.makedirs(OUT, exist_ok=True); G.transpose(2, 1, 0, 3).astype('<f4').tofile(f'{OUT}/grid.bin'); bpy.data.objects.remove(o); return dict(file='grid.bin', cells=CELLS, origin=ORIGIN, step=STEP, coefficients=9)


if __name__ == '__main__':
    todo = [x for x in sys.argv[1:] if not x.startswith('-')] or ['map', 'grid']; p = f'{OUT}/light.json'; j = json.load(open(p)) if os.path.exists(p) else {}
    j['units'] = {'irradiance': 'kilolux'}; j['sun'] = dict(dir=LY.sun_dir().tolist(), kilolux=LY.SUN_LUX / 1000, colour=SC.kelvin_rgb(LY.SUN_K).tolist())
    if 'map' in todo or 'grid' in todo:
        st = static_scene()
        if 'grid' in todo: j['grid'] = probe_grid(st)
        if 'map' in todo: j['map'] = light_map(st)        # last, it swaps the scene's meshes
    os.makedirs(OUT, exist_ok=True); json.dump(j, open(p, 'w'), indent=1); print('done')
