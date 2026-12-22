"""Pictures of the plan before any of it is finished: the shop as it is, the areas from their layout data with plain scans on them.

concept.py [spp] [width] view...      writes /tmp/world/<view>.png
"""
import math, os, sys
import bpy
import numpy as np
from mathutils import Matrix, Vector
import site_plan as SP
import scene as SC
from meshlib import Bag, rbox, norm
import street, yard

OUT = '/tmp/world'; os.makedirs(OUT, exist_ok=True)
D1, D2 = '/tmp/dl/street/tex', '/tmp/dl/room/tex'
# look: (scan, metres a repeat, tint, roughness x, metal, grime)
M = dict(
    asphalt=('asphalt_01', 2.1, (.62, .63, .66), 1, 0, .5), flags=('concrete_pavement_02', 1.8, (.95, .92, .88), 1, 0, .5), kerb=('granular_concrete', 1.4, (1.0, .97, .93), 1, 0, .3), setts=('large_red_bricks', 1.6, (.40, .40, .42), 1, 0, .6),
    yard_concrete=('dirty_concrete', 2.4, (.85, .84, .82), 1, 0, .5), stock_brick=('yellow_brick', 2.0, (.62, .56, .48), 1, 0, .65), red_brick=('brick_wall_09', 2.0, (.66, .50, .45), 1, 0, .6), dark_red_brick=('brick_wall_001', 3.0, (.95, .78, .74), 1, 0, .4),
    ext_brick=('brick_wall_001', 3.0, (.8, .72, .66), 1, 0, .4), painted_brick=('whitewashed_brick', 2.0, (1.25, 1.22, 1.15), 1, 0, .45), stucco=('white_stucco', 2.0, (.92, .88, .80), 1, 0, .5), trim_white=('white_stucco', 2.0, (.98, .95, .88), 1, 0, .35),
    stone=('granular_concrete', 1.4, (1.25, 1.18, 1.05), 1, 0, .5), slates=('roof_slates_03', 3.0, (.7, .72, .78), 1, 0, .3), terracotta=(None, 1, (.42, .17, .09), .8, 0, .4), sash_white=('wood_peeling_paint_weathered', 1.5, (1.2, 1.2, 1.15), 1, 0, .2),
    paint_own=(None, 1, (.055, .075, .07), .42, 0, .5), paint_own_sign=(None, 1, (.075, .10, .092), .5, 0, .6), paint_green=(None, 1, (.03, .085, .05), .35, 0, .4), paint_green_sign=(None, 1, (.035, .10, .06), .35, 0, .4), paint_blue=(None, 1, (.03, .055, .12), .35, 0, .3), paint_blue_sign=(None, 1, (.6, .56, .46), .4, 0, .4),
    paint_cream=(None, 1, (.62, .54, .38), .35, 0, .4), paint_cream_sign=(None, 1, (.10, .24, .20), .35, 0, .4), paint_red=(None, 1, (.26, .025, .02), .3, 0, .3), paint_red_sign=(None, 1, (.20, .02, .016), .3, 0, .3), paint_black=(None, 1, (.018, .018, .02), .28, 0, .3), paint_black_sign=(None, 1, (.022, .022, .024), .28, 0, .3),
    stall_tiles=(None, 1, (.55, .52, .44), .12, 0, .3), stall_green=(None, 1, (.02, .11, .07), .08, 0, .2), stall_oxblood=(None, 1, (.16, .02, .015), .08, 0, .2), blind=('rough_linen', 1.0, (.9, .84, .7), 1, 0, 0), dim=(None, 1, (.05, .045, .04), 1, 0, 0), inner_wall=(None, 1, (.35, .32, .27), .9, 0, 0), floorboards=('raw_plank_wall', 1.5, (.8, .7, .6), 1, 0, 0),
    shutter=('painted_metal_shutter', 2.0, (.8, .82, .82), 1, .0, .5), shutter_box=(None, 1, (.34, .35, .35), .5, .3, .5), galvanised=(None, 1, (.42, .43, .43), .45, .7, .4), aluminium=(None, 1, (.55, .56, .56), .4, .9, .3), cast_iron=(None, 1, (.02, .022, .022), .5, 0, .4), lead=(None, 1, (.22, .23, .24), .6, .3, .4),
    column_paint=(None, 1, (.10, .11, .11), .45, .0, .5), bollard=(None, 1, (.016, .017, .017), .35, 0, .4), shelter=(None, 1, (.06, .065, .07), .35, .2, .3), skip_paint=('rusty_painted_metal', 2.0, (.62, .56, .16), 1, 0, .6), barrier=(None, 1, (.52, .10, .015), .45, 0, .6), cone=(None, 1, (.55, .075, .012), .45, 0, .6),
    corrugated=('corrugated_iron_02', 2.7, (1, 1, 1), 1, .3, .4), gate_sheet=('green_metal_rust', 2.0, (.9, .95, .9), 1, 0, .4), gate_paint=(None, 1, (.05, .09, .07), .5, 0, .5), old_timber=('raw_plank_wall', 1.5, (.55, .48, .42), 1, 0, .3), bin_green=(None, 1, (.02, .06, .035), .45, 0, .4), bin_blue=(None, 1, (.02, .045, .13), .45, 0, .4), pallet=('raw_plank_wall', 1.0, (.95, .85, .7), 1, 0, .3), earth=(None, 1, (.12, .10, .085), 1, 0, 0), section=(None, 1, (.035, .033, .031), .9, 0, 0),
    rubble=('red_brick_plaster_patch_02', 1.0, (1, .95, .9), 1, 0, .3))


def material(look):
    scan, metres, tint, rough, metal, grime = M[look]; m = bpy.data.materials.new('c_' + look); N = SC.Nodes(m); co = N('ShaderNodeTexCoord', out=None).outputs['Object']; b = N('ShaderNodeBsdfPrincipled', out=None); L = N.t.links.new
    def image(kind, data):
        for d in (D1, D2):
            p = f'{d}/{scan}/{kind}.jpg'
            if os.path.exists(p): im = bpy.data.images.load(p, check_existing=True); im.colorspace_settings.name = 'Non-Color' if data else 'sRGB'; return N('ShaderNodeTexImage', N.vec('MULTIPLY', co, (1 / metres,) * 3), image=im, projection='BOX', projection_blend=.1)
    def mix(a, c, f, blend='MULTIPLY'):
        n = N.t.nodes.new('ShaderNodeMix'); n.data_type = 'RGBA'; n.blend_type = blend
        for i, v in ((0, f), (6, a), (7, c)): L(v, n.inputs[i]) if hasattr(v, 'is_output') else setattr(n.inputs[i], 'default_value', v)
        return n.outputs[2]
    if scan: col = mix(image('diff', False), (*tint, 1), 1.0); r = N.math('MULTIPLY', image('rough', True), rough); b.inputs['Normal'].default_value = (0, 0, 0); h = image('disp', True); bump = N('ShaderNodeBump', out=None); bump.inputs['Strength'].default_value = .55; bump.inputs['Distance'].default_value = .012; L(h, bump.inputs['Height']); L(bump.outputs[0], b.inputs['Normal'])
    else:
        col = N('ShaderNodeRGB'); col.node.outputs[0].default_value = (*tint, 1); w = N('ShaderNodeTexNoise', N.vec('MULTIPLY', co, (9, 9, 9)), out=None); w.inputs['Detail'].default_value = 8; r = N.math('ADD', N.math('MULTIPLY', w.outputs[0], .35), rough - .12)
    if grime:
        big = N('ShaderNodeTexNoise', N.vec('MULTIPLY', co, (.9, .9, .35)), out=None); big.inputs['Detail'].default_value = 9; big.inputs['Roughness'].default_value = .65; run = N('ShaderNodeTexNoise', N.vec('MULTIPLY', co, (7, 7, .5)), out=None); run.inputs['Detail'].default_value = 5
        ramp = N('ShaderNodeMapRange', N.math('MULTIPLY', big.outputs[0], run.outputs[0]), .16, .36, 1.0, 0.0); col = mix(col, (.42, .38, .33, 1), N.math('MULTIPLY', ramp, grime))
    L(col, b.inputs['Base Color']); L(r, b.inputs['Roughness']); b.inputs['Metallic'].default_value = metal; N('ShaderNodeOutputMaterial', b.outputs[0], out=None); return m


def hull(points):
    from scipy.spatial import ConvexHull
    H = ConvexHull(points); P, NN, T = [], [], []
    for f, e in zip(H.simplices, H.equations):
        q = points[f]; n = e[:3]; q = q if np.dot(np.cross(q[1] - q[0], q[2] - q[0]), n) > 0 else q[::-1]; T.append([len(P), len(P) + 1, len(P) + 2]); P += list(q); NN += [n] * 3
    return np.array(P), np.array(NN), np.array(T)


def shapes(R):
    """Everything in a layout as chunks: (cut, look, points, normals, triangles)."""
    for s in R.solids:
        if s['shape'] == 'box':
            Q = SP.qmat(s['quat'])
            for _, _, P, N, T, _ in rbox(s['size'], min(.006, min(s['size']) * .2)): yield s['cut'], s['look'], P @ Q.T + s['pos'], N @ Q.T, T
        else: P, N, T = hull(np.array(s['points']) + s['pos']); yield s['cut'], s['look'], P, N, T
    for p in R.props:
        Q = SP.qmat(p['quat'])
        for s in p['shapes']:
            q = SP.qmat(s.get('quat', SP.SHOP.Q0)) if 'quat' in s else np.eye(3)
            if 'box' in s: parts = [(P, N, T) for _, _, P, N, T, _ in rbox(np.array(s['box']) * 2, min(.008, min(s['box']) * .4))]
            else: r, h = s['cyl']; a = np.linspace(0, 2 * math.pi, 25)[:-1]; parts = [hull(np.array([[r * math.cos(t), y, r * math.sin(t)] for t in a for y in (-h, h)]))]
            for P, N, T in parts: yield None, p['mesh'], (P @ q.T + s['pos']) @ Q.T + p['pos'], N @ q.T @ Q.T, T


def link(name, me, cut): o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o); o['cut'] = cut or 'none'; return o


def put(R, mats):
    g = {}
    for cut, look, P, N, T in shapes(R): g.setdefault((cut, look), []).append((P, N, T))
    for (cut, look), cs in g.items():
        o = np.cumsum([0] + [len(c[0]) for c in cs]); P, N = np.concatenate([c[0] for c in cs]), np.concatenate([c[1] for c in cs]); T = np.concatenate([c[2] + a for c, a in zip(cs, o)])
        if look not in mats: mats[look] = material(look)
        ob = SC.mesh(f'{cut}__{look}', dict(P=P, N=N, UV=np.zeros((len(P), 2)), T=T, C=np.ones((len(P), 4))), mats[look]); ob['cut'] = cut or 'none'
    if 'glass' not in mats:
        m = mats['glass'] = bpy.data.materials.new('c_glass'); N = SC.Nodes(m); f = N('ShaderNodeFresnel', 1.5); f = N.math('DIVIDE', N.math('MULTIPLY', f, 2.0), N.math('ADD', f, 1.0)); mix = N('ShaderNodeMixShader', f, N('ShaderNodeBsdfTransparent', (.86, .90, .88, 1)), N('ShaderNodeBsdfAnisotropic', (1, 1, 1, 1), .03)); film = N('ShaderNodeMixShader', .05, mix, N('ShaderNodeBsdfDiffuse', (.5, .47, .4, 1)))
        back = N('ShaderNodeNewGeometry', out=None).outputs['Backfacing']; N('ShaderNodeOutputMaterial', N('ShaderNodeMixShader', back, film, N('ShaderNodeBsdfTransparent', (1, 1, 1, 1))), out=None)
    g = {}
    for p in R.panes:
        Q = SP.qmat(p['quat'])
        for _, _, P, N, T, _ in rbox(p['size'], .0008): g.setdefault(p.get('cut'), []).append((P @ Q.T + p['pos'], N @ Q.T, T))
    for cut, cs in g.items():
        o = np.cumsum([0] + [len(c[0]) for c in cs]); P, N = np.concatenate([c[0] for c in cs]), np.concatenate([c[1] for c in cs]); T = np.concatenate([c[2] + a for c, a in zip(cs, o)]); ob = SC.mesh(f'{cut}__glass', dict(P=P, N=N, UV=np.zeros((len(P), 2)), T=T, C=np.ones((len(P), 4))), mats['glass']); ob['cut'] = cut or 'none'


def scan(id, at, yaw=0, only=None, scale=1, room=False, lift=True):
    """A Poly Haven model set down at a place, yaw in degrees as in the layout."""
    p = f"/tmp/dl/{'room' if room else 'street'}/models/{id}/{id}.gltf"; was = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=p); new = [o for o in bpy.data.objects if o not in was]
    for o in new:
        if o.type != 'MESH' or (only and not any(k in o.name for k in only)): continue
        o['mine'] = 1
    ms = [o for o in new if o.type == 'MESH' and o.get('mine')]; bpy.context.view_layer.update(); W = [o.matrix_world.copy() for o in ms]
    pts = np.concatenate([np.array([w @ Vector(c) for c in o.bound_box]) for o, w in zip(ms, W)]); c = Vector(((pts[:, 0].min() + pts[:, 0].max()) / 2, (pts[:, 1].min() + pts[:, 1].max()) / 2, pts[:, 2].min() if lift else 0))
    A = Matrix.Translation(Vector((at[0], -at[2], at[1]))) @ Matrix.Rotation(math.radians(yaw), 4, 'Z') @ Matrix.Scale(scale, 4) @ Matrix.Translation(-c)
    for o, w in zip(ms, W): o.parent = None; o.matrix_world = A @ w; o['cut'] = 'none'
    for o in new:
        if o not in ms: bpy.data.objects.remove(o)


def dressing():
    """Stand-ins for things that are still to be made, and scans that will be used."""
    scan('covered_car', (-14.55, SP.ROAD, 9.6), 180, room=True); scan('utility_box_02', (-17.9, SP.FOOT, -5.2), 90); scan('outdoor_table_chair_set_01', (-7.15, SP.FOOT, 8.6), 90); scan('standing_chalkboard_01', (-8.2, SP.FOOT, 7.3), 75)
    for x, y, z, s, yaw in ((-6.75, SP.FOOT, 11.3, .9, 10), (-6.75, SP.FOOT, 12.6, .82, 100), (-17.85, SP.FOOT, 8.0, .9, 50)): scan('potted_plant_01', (x, y, z), yaw, scale=s)
    for x, z, yaw in ((7.0, 3.0, 20), (7.35, 3.35, 80), (-7.0, -4.4, 0), (-7.4, -4.75, 70)): scan('trashbag', (x, SP.YARD if x > 0 else SP.FOOT, z), yaw, room=True)
    scan('propane_tank', (9.4, SP.YARD, 5.9), 10); scan('propane_tank', (9.85, SP.YARD, 5.95), 60); scan('exterior_aircon_unit', (12.0, SP.YARD + 1.4, SP.YN + .25), 0, only=['01', '_a', 'unit']); scan('wooden_crate_01', (11.2, SP.YARD, 5.8), 8); scan('plastic_crate_02', (11.25, SP.YARD + .36, 5.75), 20); scan('old_tyre', (13.2, SP.YARD, 5.9), 0); scan('Barrel_02', (12.4, SP.YARD, 5.9), 0)
    rng = np.random.default_rng(4); R = SP.Room()
    for i in range(420):
        s = rng.uniform(.05, .22); a = rng.uniform(0, 6.28); u, v = rng.uniform(-1.35, 1.35), rng.uniform(-.75, .75); y = .75 + .35 * (1 - (u / 1.6) ** 2) * (1 - (v / 1.1) ** 2) + rng.uniform(-.08, .08); R.obox(f'r{i}', 'brick', (s, s * .5, s * .6), (-10.55 + v, SP.ROAD + y - .15, -1.9 + u), SP.qmul(SP.quat('y', math.degrees(a)), SP.quat('x', rng.uniform(-40, 40))), look='rubble')
    return R


VIEWS = dict(
    # position, target, vertical field of view, cut groups left out, exposure
    front=((-16.6, 1.75, 5.4), (-6.3, 2.35, -.6), 48, [], -.75), down=((-7.0, 1.66, 2.9), (-22, 1.75, 1.0), 48, [], -.55), inside=((-1.2, 1.62, -.55), (-8.0, 1.25, .35), 58, [], .1),
    plan=((-39, 33, 31), (-4.6, .2, 1.2), 25, ['ceiling', 'west', 'south', 'opposite_s', 'opposite_n', 'terrace_s', 'yard_s', 'terrace_n'], -.35), yard=((14.9, 3.1, 5.3), (6.4, 1.75, -.6), 54, ['yard_e', 'yard_s'], .5), passage=((-7.9, 1.6, 5.9), (6.0, 1.9, 4.6), 46, [], -.1),
    crane=((-24.5, 12.5, 17.5), (-7.5, 1.0, 1.0), 26, ['opposite_s', 'terrace_s', 'ceiling', 'west'], -.6))


if __name__ == '__main__':
    a = sys.argv[1:]; spp, w = int(a[0]), int(a[1])
    SC.build(); s = bpy.context.scene
    for o in list(s.objects):
        if o.name.startswith(('none__pavement', 'none__asphalt', 'parked_car')) or (o.name.startswith('none__concrete_cast')): bpy.data.objects.remove(o)
    mats = {}
    for m in (street, yard): put(m.build(), mats)
    put(dressing(), mats); SC.settings(spp, threads=4, bounces=6); s.render.threads = 4
    for k in a[2:]:
        p, t, f, cut, ev = VIEWS[k]; SC.set_camera(dict(pos=p, target=t, fov=f, cut=cut, ev=ev), w, w * 9 // 16); s.world.node_tree.nodes['Backdrop'].inputs[1].default_value = 1 if k in ('plan', 'crane') else 0
        s.render.image_settings.file_format = 'PNG'; s.render.filepath = f'{OUT}/{k}.png'; bpy.ops.render.render(write_still=True); print('done', k, flush=True)
