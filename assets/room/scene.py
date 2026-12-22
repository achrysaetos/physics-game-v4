"""Blender scene of the finished room for Cycles: materials as shipped, sun and street, cameras, renders.

Light units: 1.0 is one kilolux of illuminance, or 1000 cd/m2 of radiance times pi over pi (so nits / 1000).
"""
import json, math, os, sys
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
import layout as LY
from looks import LOOKS, detail_repeat

HERE = os.path.dirname(os.path.abspath(__file__)); OUT = os.path.join(LY.REPO, 'web', 'public', 'assets', 'room'); TEX = os.path.join(OUT, 'tex')
HDRI = '/tmp/dl/room/hdri/urban_street_04.hdr'
SKY_KLUX = 9.0                      # horizontal illuminance of the street sky with the sun taken out
TOP_KLUX = 2.5                          # what the bake gives the tops of the walls
HDR_SKY, HDR_SUN_AZ = .8174, 35.95  # measured on the file: horizontal irradiance without the sun, sun azimuth from centre
B = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))


def kelvin_rgb(T):
    """Linear Rec.709 colour of a black body, luminance 1."""
    x = np.array([4.6070e9 / T**3 * -1 + 2.9678e6 / T**2 + .09911e3 / T + .244063 if T <= 7000 else -2.0064e9 / T**3 + 1.9018e6 / T**2 + .24748e3 / T + .237040])[0]; y = -3 * x * x + 2.87 * x - .275
    X, Y, Z = x / y, 1, (1 - x - y) / y; c = np.array([[3.2406, -1.5372, -.4986], [-.9689, 1.8758, .0415], [.0557, -.2040, 1.0570]]) @ [X, Y, Z]; c = np.clip(c, 0, None); return c / (c @ [.2126, .7152, .0722])


def img(name, data=True):
    p = os.path.join(TEX, name); im = bpy.data.images.load(p, check_existing=True); im.colorspace_settings.name = 'Non-Color' if data else 'sRGB'; return im


class Nodes:
    def __init__(self, mat): mat.use_nodes = True; self.t = mat.node_tree; self.t.nodes.clear()
    def __call__(self, kind, *inp, out=0, **attr):
        n = self.t.nodes.new(kind)
        for k, v in attr.items(): setattr(n, k, v)
        for i, v in enumerate(inp):
            if v is None: continue
            s = n.inputs[i]
            if hasattr(v, 'is_output'): self.t.links.new(v, s)
            else: s.default_value = v
        return n.outputs[out] if out is not None else n
    def math(self, op, a, b=None): return self('ShaderNodeMath', a, b, operation=op)
    def vec(self, op, a, b=None, out=0): return self('ShaderNodeVectorMath', a, b, operation=op, out=out)
    def tex(self, name, uv, data=True, out=0): return self('ShaderNodeTexImage', uv, image=img(name, data), out=out)


def material(name, spec):
    m = bpy.data.materials.new(name); N = Nodes(m); uv = N('ShaderNodeUVMap', uv_map='UV0'); col = N.tex(spec['tex'] + '_d.webp', uv, False); vc = N('ShaderNodeVertexColor', layer_name='Col')
    def product(a, b): n = N.t.nodes.new('ShaderNodeMix'); n.data_type = 'RGBA'; n.blend_type = 'MULTIPLY'; n.inputs[0].default_value = 1; [N.t.links.new(v, n.inputs[i]) if hasattr(v, 'is_output') else setattr(n.inputs[i], 'default_value', v) for i, v in ((6, a), (7, b))]; return n.outputs[2]
    col = product(col, vc)
    if tuple(spec['color']) != (1, 1, 1): col = product(col, (*spec['color'], 1))
    nx = N.tex(spec['tex'] + '_n.webp', uv); nv = N.vec('SUBTRACT', N.vec('SCALE', nx), (1, 1, 1)); nv.node.inputs[0].links[0].from_node.inputs['Scale'].default_value = 2
    if spec['detail']:
        dm, rep, k = spec['detail']; r = detail_repeat(name.split('|')[0]); duv = N.vec('MULTIPLY', uv, (r[0], r[1], 1)); s = N('ShaderNodeSeparateColor', N.tex(f'detail_{dm}.webp', duv), out=None)
        ratio = N.math('ADD', N.math('MULTIPLY', N.math('SUBTRACT', N.math('MULTIPLY', s.outputs[0], 2.0), 1.0), k), 1.0); c = N('ShaderNodeCombineColor', ratio, ratio, ratio); col = product(col, c)
        d = N('ShaderNodeCombineXYZ', N.math('MULTIPLY', N.math('SUBTRACT', s.outputs[1], .5), 2 * k), N.math('MULTIPLY', N.math('SUBTRACT', s.outputs[2], .5), 2 * k), 0.0); nv = N.vec('ADD', nv, d)
    ncol = N.vec('ADD', N.vec('SCALE', N.vec('NORMALIZE', nv)), (.5, .5, .5)); ncol.node.inputs[0].links[0].from_node.inputs['Scale'].default_value = .5; nrm = N('ShaderNodeNormalMap', spec['n'], ncol, uv_map='UV0')
    o = N('ShaderNodeSeparateColor', N.tex(spec['tex'] + '_o.webp', uv), out=None); b = N('ShaderNodeBsdfPrincipled', out=None); L = N.t.links.new; L(col, b.inputs['Base Color']); L(nrm, b.inputs['Normal']); L(N.math('MULTIPLY', o.outputs[1], spec['rough']), b.inputs['Roughness'])
    # wall tops only show once the ceiling is lifted off, so in stills they glow with the skylight they would get then
    at = N.t.nodes.new('ShaderNodeAttribute'); at.attribute_name = 'Top'; L(col, b.inputs['Emission Color']); L(N.math('MULTIPLY', at.outputs['Fac'], TOP_KLUX / math.pi), b.inputs['Emission Strength'])
    L(o.outputs[2], b.inputs['Metallic'])
    N('ShaderNodeOutputMaterial', b.outputs[0], out=None); return m


def glass_material(name, tex, tint):
    """Clear pane plus a film of dust that scatters half forward, half back.

    Everything happens at the face a ray meets first. A second Fresnel on the way out would see the straight ray inside
    the pane as total reflection beyond 42 degrees, and the room would lose most of its skylight.
    """
    m = bpy.data.materials.new(name); N = Nodes(m); uv = N('ShaderNodeUVMap', uv_map='UV0'); t = N.tex(tex + '_d.webp', uv, False, out=None); a = t.outputs[1]
    f = N('ShaderNodeFresnel', 1.5); f = N.math('DIVIDE', N.math('MULTIPLY', f, 2.0), N.math('ADD', f, 1.0)); clear = N('ShaderNodeMixShader', f, N('ShaderNodeBsdfTransparent', (*(c * c for c in tint), 1)), N('ShaderNodeBsdfAnisotropic', (1, 1, 1, 1), .02)); film = N('ShaderNodeMixShader', .5, N('ShaderNodeBsdfDiffuse', t.outputs[0]), N('ShaderNodeBsdfTranslucent', t.outputs[0]))
    body = N('ShaderNodeMixShader', a, clear, film); back = N('ShaderNodeNewGeometry', out=None).outputs['Backfacing']; N('ShaderNodeOutputMaterial', N('ShaderNodeMixShader', back, body, N('ShaderNodeBsdfTransparent', (1, 1, 1, 1))), out=None); return m


def mesh(name, d, mat, uv1=None):
    P, N_, UV, T, C = d['P'], d['N'], d['UV'], d['T'], d['C']; me = bpy.data.meshes.new(name); me.vertices.add(len(P)); me.vertices.foreach_set('co', np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1).astype(np.float32).ravel()); me.loops.add(T.size); me.loops.foreach_set('vertex_index', T.ravel().astype(np.int32)); me.polygons.add(len(T)); me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype=np.int32)); me.update()
    for nm, u in (('UV0', UV), ('UV1', uv1)):
        if u is None: continue
        l = me.uv_layers.new(name=nm); w = u[T.ravel()].astype(np.float32).copy(); w[:, 1] = 1 - w[:, 1]; l.data.foreach_set('uv', w.ravel())
    top = (P[:, 1] > LY.H - .001) & (N_[:, 1] > .7) & (not name.startswith('ceiling')); me.attributes.new('Top', 'FLOAT', 'POINT').data.foreach_set('value', top.astype(np.float32))
    c = me.color_attributes.new('Col', 'FLOAT_COLOR', 'POINT'); c.data.foreach_set('color', C.astype(np.float32).ravel()); me.polygons.foreach_set('use_smooth', np.ones(len(T), bool)); n = np.stack([N_[:, 0], -N_[:, 2], N_[:, 1]], 1); me.normals_split_custom_set_from_vertices(n.astype(np.float32)); me.materials.append(mat); me.validate(); o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o); return o


def pane_mesh(p):
    """Each pane as a thin box in world space, uv0 on its wall's glass plane."""
    from meshlib import rbox, Bag
    from art import plane_uv
    w, h, t = p['size']; M = LY.qmat(p['quat']); b = Bag(); pl = 'glass_p' if p['look'] == 'clear_glass' else 'glass_w'
    for ax, sg, P, N, T, _ in rbox((w, h, t), .0008): W = P @ M.T + p['pos']; b.add('none', pl, W, N @ M.T, plane_uv(pl, W), T, P[:, :2], 0)
    return next(iter(b.merged().values())), pl


def world(sky=True, scale=1.0):
    s = bpy.context.scene; w = bpy.data.worlds.get('street') or bpy.data.worlds.new('street'); s.world = w; w.use_nodes = True; t = w.node_tree; t.nodes.clear(); im = bpy.data.images.load(HDRI, check_existing=True); n = t.nodes
    if 'street_nosun' not in bpy.data.images:
        iw, ih = im.size; a = np.empty(iw * ih * 4, np.float32); im.pixels.foreach_get(a); a = a.reshape(ih, iw, 4); L = a[..., :3] @ [.2126, .7152, .0722]; m = L > 12; f = np.minimum(1, 12 / np.maximum(L, 1e-6)); a[..., :3] *= f[..., None]; j = bpy.data.images.new('street_nosun', iw, ih, float_buffer=True); j.colorspace_settings.name = im.colorspace_settings.name; j.pixels.foreach_set(a.ravel()); j.pack()
    co = n.new('ShaderNodeTexCoord'); e = n.new('ShaderNodeTexEnvironment'); bg = n.new('ShaderNodeBackground'); o = n.new('ShaderNodeOutputWorld'); e.image = bpy.data.images['street_nosun']; bg.inputs[1].default_value = SKY_KLUX / HDR_SKY * scale * (1 if sky else 0)
    # Blender's equirect centre looks along +X (azimuth 0) and u runs clockwise, so a point at image azimuth a sits at world angle -a.
    d = -LY.sun_dir(); want = math.atan2(-d[2], d[0]); rot = n.new('ShaderNodeVectorRotate'); rot.rotation_type = 'Z_AXIS'; rot.inputs['Angle'].default_value = -(want + math.radians(HDR_SUN_AZ))
    t.links.new(co.outputs['Generated'], rot.inputs['Vector']); t.links.new(rot.outputs[0], e.inputs[0]); t.links.new(e.outputs[0], bg.inputs[0]); k = n.new('ShaderNodeBackground'); k.inputs[0].default_value = (.055, .052, .048, 1); lp = n.new('ShaderNodeLightPath'); mu = n.new('ShaderNodeMath'); mu.operation = 'MULTIPLY'; mu.name = 'Backdrop'; mu.inputs[1].default_value = 0; mx = n.new('ShaderNodeMixShader')
    t.links.new(lp.outputs['Is Camera Ray'], mu.inputs[0]); t.links.new(mu.outputs[0], mx.inputs[0]); t.links.new(bg.outputs[0], mx.inputs[1]); t.links.new(k.outputs[0], mx.inputs[2]); t.links.new(mx.outputs[0], o.inputs[0]); return w


def sun(on=True):
    s = bpy.context.scene; l = bpy.data.lights.get('sun') or bpy.data.lights.new('sun', 'SUN'); o = bpy.data.objects.get('sun')
    if not o: o = bpy.data.objects.new('sun', l); s.collection.objects.link(o)
    l.energy = LY.SUN_LUX / 1000 if on else 0; l.color = kelvin_rgb(LY.SUN_K); l.angle = math.radians(.53); d = B.to_3x3() @ Vector(LY.sun_dir()); o.rotation_mode = 'QUATERNION'; o.rotation_quaternion = d.to_track_quat('-Z', 'Y'); o.location = (-20, 0, 8); return o


def pose(p, q): return B @ Matrix.Translation(Vector(p)) @ Quaternion((q[3], q[0], q[1], q[2])).to_matrix().to_4x4() @ B.inverted()


CUTS = {'sw': ('south', 'west'), 'se': ('south', 'east'), 'nw': ('north', 'west'), 'ne': ('north', 'east')}


def cameras():
    c = {}
    for k, (sx, sz) in {'sw': (-1, 1), 'se': (1, 1), 'nw': (-1, -1), 'ne': (1, -1)}.items():
        el, D = math.radians(35), 25.5; t = np.array([0, .75, 0]); a = math.radians(42); v = np.array([sx * math.cos(el) * math.cos(a), math.sin(el), sz * math.cos(el) * math.sin(a)]); c[k] = dict(pos=(t + D * v).tolist(), target=t.tolist(), fov=20, cut=['ceiling', *CUTS[k]])
    close = dict(bench=((3.2, 2.0, .15), (4.75, .92, 1.38), 24, []), studs=((3.6, 2.0, -.6), (1.6, 1.25, 1.65), 32, []), studs_w=((-1.0, 1.9, .1), (1.6, 1.35, 1.9), 34, []), tiling=((3.3, 2.0, -1.0), (2.0, 1.15, -3.72), 30, []), brick=((-.6, 1.9, -.6), (-2.4, 1.1, -3.7), 34, []), column=((-3.0, 1.0, .6), (-1.2, .35, -.9), 22, []),
                 stair=((1.3, 2.1, -.2), (4.2, .8, -2.9), 34, []), door=((3.9, 2.4, -1.2), (6.0, 1.95, -2.95), 34, []), windows=((-1.2, 2.0, 1.1), (-6.0, 1.3, 1.2), 48, []), floor=((-1.2, 1.7, 1.9), (.4, 0, .5), 30, []), east=((2.4, 1.5, .1), (6, .8, .35), 40, []), screws=((4.35, 1.35, .82), (4.77, .93, 1.24), 18, []))
    for k, (p, t, f, cut) in close.items(): c[k] = dict(pos=list(p), target=list(t), fov=f, cut=cut)
    for k, ev in dict(bench=1.9, screws=2.2, door=1.6, windows=.2, floor=.4, tiling=.6, brick=.6).items(): c[k]['ev'] = ev
    return c


def set_camera(cd, w, h):
    s = bpy.context.scene; s.view_settings.exposure = cd.get('ev', EXPOSURE); s.world.node_tree.nodes['Backdrop'].inputs[1].default_value = 1 if cd['cut'] else 0; o = bpy.data.objects.get('cam')
    if not o: o = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); s.collection.objects.link(o)
    s.camera = o; p, t = (B.to_3x3() @ Vector(cd[k]) for k in ('pos', 'target')); o.location = p; o.rotation_mode = 'QUATERNION'; o.rotation_quaternion = (t - p).to_track_quat('-Z', 'Y'); o.data.sensor_fit = 'VERTICAL'; o.data.angle = math.radians(cd['fov']); o.data.clip_start = .02; o.data.clip_end = 200; s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = w, h, 100
    for ob in s.objects:
        if ob.type == 'MESH': ob.visible_camera = ob.get('cut') not in cd['cut']


def settings(spp, threads=2, bounces=8):
    s = bpy.context.scene; s.render.engine = 'CYCLES'; c = s.cycles; c.device = 'CPU'; c.samples = spp; c.use_adaptive_sampling = True; c.adaptive_threshold = .012; c.use_denoising = True; c.denoiser = 'OPENIMAGEDENOISE'; c.max_bounces = bounces; c.diffuse_bounces = bounces; c.glossy_bounces = 4; c.transparent_max_bounces = 16; c.transmission_bounces = 6; c.caustics_reflective = False; c.caustics_refractive = False; c.sample_clamp_indirect = 40; c.blur_glossy = .5; s.render.threads_mode = 'FIXED'; s.render.threads = threads; s.render.film_transparent = False; s.render.use_persistent_data = True
    s.view_settings.view_transform = 'AgX'; s.view_settings.look = 'AgX - Medium High Contrast'; s.view_settings.exposure = EXPOSURE; s.view_settings.use_white_balance = True; s.view_settings.white_balance_temperature = 5400; s.view_settings.white_balance_tint = 10


EXPOSURE = .85


def build(props=True, uv1=None, groups=None):
    if props: import props_art; lib = props_art.library()      # may run the cloth solver, which resets Blender
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if groups is None: import art; groups = art.build_room().merged()
    mats = {}
    for (cut, look), d in groups.items():
        if look not in mats: mats[look] = material(look, LOOKS[look])
        o = mesh(f'{cut}__{look}', d, mats[look], None if uv1 is None else uv1[(cut, look)]); o['cut'] = cut; o['static'] = 1
    gm = {'glass_w': glass_material('glass_w', 'glass_w', (.90, .93, .92)), 'glass_p': glass_material('glass_p', 'glass_p', (.93, .965, .955))}
    for p in LY.build().panes: d, pl = pane_mesh(p); o = mesh(p['id'], d, gm[pl]); o['cut'] = p.get('cut') or 'none'; o['pane'] = 1
    if props:
        props_art.place(mats, lib)
    world(); sun(); return groups


def render(name, cd, w=960, h=540, exr=False):
    s = bpy.context.scene; set_camera(cd, w, h); s.render.image_settings.file_format = 'PNG'; s.render.filepath = f'/tmp/room/{name}.png'; bpy.ops.render.render(write_still=True)
    if exr: r = bpy.data.images['Render Result']; s.render.image_settings.file_format = 'OPEN_EXR'; s.render.image_settings.color_depth = '16'; r.save_render(f'/tmp/room/{name}.exr', scene=s)


if __name__ == '__main__':
    # scene.py [--bare] [--exr] [spp] [width] camera...      --exr also keeps the linear picture
    a = sys.argv[1:]; build(props='--bare' not in a); exr = '--exr' in a; a = [x for x in a if x[:2] != '--']; settings(int(a[0])); w = int(a[1]); C = cameras()
    for k in a[2:]: render('r_' + k, C[k], w, w * 9 // 16, exr)
