"""Bakes the room's light with Cycles: bake.py [street] [map] [grid] [reflect] [--fast]. Units are kilolux and kilonits.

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
VIEWS = [('front', (-4.3, 1.4, .3)), ('glazed', (-1.7, 1.4, 2.0)), ('brick', (-.2, 1.4, -2.2)), ('middle', (2.9, 1.4, -.9)), ('bench', (3.6, 1.4, 2.2)), ('landing', (4.6, 2.0, -2.8))]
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
    """All static geometry as one object, so one bake call fills the atlas."""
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


def light_map(st):
    groups, uv1, density, img, ob, mats = st; import lightmap
    a = bake(ob, img, True, 48); b = bake(ob, img, False, 128); np.savez_compressed(f'{TMP}/map.npz', sky=a.astype(np.float16), bounce=b.astype(np.float16)); e = a + b
    # Tops of walls only show with the ceiling lifted off, so they get the light they would have then, dimmed to suit the exposure indoors.
    top = {}
    for k, g in groups.items():
        m = (g['P'][:, 1] > LY.H - .001)[g['T']].all(1)
        if m.any() and k[0] != 'ceiling': top[k] = {**g, 'T': g['T'][m]}
    rest = {k: g for k, g in groups.items() if k[0] != 'ceiling'}; bpy.data.objects.remove(ob); low = one_mesh('low', rest, uv1, mats); t = one_mesh('top', top, uv1, mats); f = bake(t, img, True, 48) + bake(t, img, False, 48); m = f.sum(-1) > 0; up = f[m]; e[m] = up * SC.TOP_KLUX / up.mean(); bpy.data.objects.remove(t); bpy.data.objects.remove(low)
    ok = e.sum(-1) > 3e-3; print('texels lit', ok.mean()); e, ok2 = spread(e, ok, 6); e = denoise(np.where(ok2[..., None], e, np.median(e[ok], 0))); write(f'{OUT}/lightmap.exr', e); return dict(file='lightmap.exr', size=lightmap.SIZE, texelsPerMetre=round(density, 1))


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


def reflections(where=VIEWS):
    SC.build(props=True); SC.settings(int(max(8, 160 * Q)), 2, 8); s = bpy.context.scene; s.render.film_transparent = False; c = bpy.data.objects.new('pano', bpy.data.cameras.new('pano')); s.collection.objects.link(c); s.camera = c; c.data.type = 'PANO'; c.data.panorama_type = 'EQUIRECTANGULAR'; s.render.resolution_x, s.render.resolution_y = 512, 256; s.render.resolution_percentage = 100; out = []
    for name, p in where:
        c.matrix_world = SC.B @ SC.Matrix.Translation(SC.Vector(p)) @ SC.Matrix(((0, 0, -1, 0), (0, 1, 0, 0), (1, 0, 0, 0), (0, 0, 0, 1))); f = s.render.image_settings; f.file_format = 'OPEN_EXR'; f.color_depth = '16'; f.color_mode = 'RGB'; f.exr_codec = 'DWAA'; s.render.filepath = f'{OUT}/reflect_{name}.exr'; bpy.ops.render.render(write_still=True); out.append(dict(file=f'reflect_{name}.exr', pos=p, boxMin=[-6, 0, -3.75], boxMax=[6, 3.2, 3.75]))
    return out


def street():
    """The street as seen from the shop: turned so that its sun stands where ours does, sun disc removed, in kilonits."""
    bpy.ops.wm.read_factory_settings(use_empty=True); SC.world(); a = read(bpy.data.images['street_nosun']); h, w = a.shape[:2]; W, Hh = 2048, 1024; d = -LY.sun_dir(); shift = math.atan2(d[2], d[0]) - math.radians(SC.HDR_SUN_AZ); u = ((np.arange(W) + .5) / W - shift / (2 * math.pi)) % 1; v = (np.arange(Hh) + .5) / Hh; k = max(1, w // W); a = a[:h // k * k, :w // k * k].reshape(h // k, k, w // k, k, 3).mean((1, 3)); x = u * a.shape[1] - .5; x0 = np.floor(x).astype(int); f = (x - x0)[None, :, None]; y = (v * a.shape[0]).astype(int); a = a[y]; write(f'{OUT}/street.exr', (a[:, x0 % a.shape[1]] * (1 - f) + a[:, (x0 + 1) % a.shape[1]] * f) * SC.SKY_KLUX / SC.HDR_SKY); return dict(file='street.exr')


if __name__ == '__main__':
    todo = [x for x in sys.argv[1:] if not x.startswith('-')] or ['street', 'map', 'grid', 'reflect']; p = f'{OUT}/light.json'; j = json.load(open(p)) if os.path.exists(p) else {}
    j['units'] = {'irradiance': 'kilolux', 'radiance': 'kilonit'}; j['sun'] = dict(dir=LY.sun_dir().tolist(), kilolux=LY.SUN_LUX / 1000, colour=SC.kelvin_rgb(LY.SUN_K).tolist())
    if 'street' in todo: j['street'] = street()
    if 'map' in todo or 'grid' in todo:
        st = static_scene()
        if 'grid' in todo: j['grid'] = probe_grid(st)
        if 'map' in todo: j['map'] = light_map(st)        # last, it swaps the scene's meshes
    if 'reflect' in todo: j['reflect'] = reflections()
    os.makedirs(OUT, exist_ok=True); json.dump(j, open(p, 'w'), indent=1); print('done')
