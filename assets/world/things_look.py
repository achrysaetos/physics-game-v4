"""Pictures of finished things in the street's own light: things_look.py out.png [w=900] [h=600] thing[:x,z,yaw]... @view...

A view is `yaw,tilt,distance,height[,fov]`: from which side, how far down it looks, how far away, and how high up the thing it aims.
`@close` and `@far` stand for one metre and six metres off at eye level. Shade instead of sun: shade=1.
"""
import math, os, sys
from things_kit import *


def material(name, pics, alpha=None):
    import bpy
    m = bpy.data.materials.new(name); m.use_nodes = True; t = m.node_tree; b = t.nodes['Principled BSDF']; L = t.links.new
    def im(k, a): h, w = a.shape[:2]; i = bpy.data.images.new(f'{name}_{k}', w, h, float_buffer=True, alpha=True); i.colorspace_settings.name = 'Non-Color'; i.pixels.foreach_set(np.dstack([a, np.ones((h, w), np.float32) if a.shape[2] == 3 else a[..., 3:]])[::-1, :, :4].astype(np.float32).ravel() if a.shape[2] == 3 else a[::-1].astype(np.float32).ravel()); n = t.nodes.new('ShaderNodeTexImage'); n.image = i; return n
    d, o, n = (im(k, pics[k]) for k in 'don'); s = t.nodes.new('ShaderNodeSeparateColor'); L(o.outputs[0], s.inputs[0]); nm = t.nodes.new('ShaderNodeNormalMap'); nm.uv_map = 'UV0'; L(n.outputs[0], nm.inputs['Color']); L(nm.outputs[0], b.inputs['Normal']); L(s.outputs[1], b.inputs['Roughness']); L(s.outputs[2], b.inputs['Metallic']); v = t.nodes.new('ShaderNodeVertexColor'); v.layer_name = 'Tint'
    x = t.nodes.new('ShaderNodeMix'); x.data_type = 'RGBA'; x.blend_type = 'MULTIPLY'; x.inputs[0].default_value = 1; L(d.outputs[0], x.inputs[6]); L(v.outputs[0], x.inputs[7]); L(x.outputs[2], b.inputs['Base Color'])
    if pics['d'].shape[2] == 4: L(d.outputs[1], b.inputs['Alpha'])
    return m


def place(name, at=(0, 0, 0), yaw=0.0, mats={}):
    g, pics = load(name); mats.setdefault(name, None); m = mats[name] = mats[name] or material(name, pics); P = [dict(look='x', P=turn(d['P'], d['N'], quat('y', yaw), at)[0], N=turn(d['P'], d['N'], quat('y', yaw))[1], T=d['T'], tint=d['C']) for d in g.values()]; return mesh(name, P, m, [d['UV'] for d in g.values()])


def light(shade=False):
    import bpy, scene as SC
    SC.world(); bpy.context.scene.world.node_tree.nodes['Backdrop'].inputs[1].default_value = 0; SC.sun(not shade)
    f = bpy.data.materials.new('road'); f.use_nodes = True; t = f.node_tree; b = t.nodes['Principled BSDF']; i = t.nodes.new('ShaderNodeTexImage'); i.image = bpy.data.images.load(f'{RM}/tex/asphalt_02/diff.jpg'); i.projection = 'BOX'; c = t.nodes.new('ShaderNodeTexCoord'); v = t.nodes.new('ShaderNodeVectorMath'); v.operation = 'SCALE'; v.inputs['Scale'].default_value = .4; t.links.new(c.outputs['Object'], v.inputs[0]); t.links.new(v.outputs[0], i.inputs[0]); t.links.new(i.outputs[0], b.inputs['Base Color']); b.inputs['Roughness'].default_value = .85
    me = bpy.data.meshes.new('g'); me.from_pydata([(-40, -40, 0), (40, -40, 0), (40, 40, 0), (-40, 40, 0)], [], [(0, 1, 2, 3)]); me.materials.append(f); bpy.context.scene.collection.objects.link(bpy.data.objects.new('ground', me))


def shoot(out, views, w=900, h=600, spp=12, ev=-1.0):
    import bpy
    from mathutils import Vector
    from PIL import Image
    s = bpy.context.scene; s.render.resolution_x, s.render.resolution_y = w, h; s.cycles.samples = spp; s.cycles.use_denoising = True; s.cycles.max_bounces = 4; s.view_settings.view_transform = 'AgX'; s.view_settings.look = 'AgX - Medium High Contrast'; s.view_settings.exposure = ev; s.view_settings.use_white_balance = True; s.view_settings.white_balance_temperature = 5400; c = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); s.collection.objects.link(c); s.camera = c; c.data.clip_start = .02; c.data.clip_end = 300; pics = []
    for v in views:
        v = dict(close='35,12,1.6,.8,42', far='35,14,6.5,.7,38').get(v, v); yaw, tilt, dist, up, fov, *off = [float(x) for x in v.split(',')] + ([36.0] if v.count(',') == 3 else []); x0, z0 = (off + [0, 0])[:2]; a, b = math.radians(yaw), math.radians(tilt); d = Vector((math.cos(a) * math.cos(b), -math.sin(a) * math.cos(b), math.sin(b))); t = Vector((x0, -z0, up)); c.location = t + d * dist; c.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler(); c.data.angle = math.radians(fov); s.render.filepath = f'{out}.{len(pics)}.png'; bpy.ops.render.render(write_still=True); pics.append(Image.open(s.render.filepath).convert('RGB'))
    n = 1 if len(pics) == 1 else 2; S = Image.new('RGB', (w * n, h * -(-len(pics) // n))); [S.paste(p, ((i % n) * w, (i // n) * h)) for i, p in enumerate(pics)]; S.save(out)


if __name__ == '__main__':
    a = sys.argv[1:]; o = {k: float(v) for k, v in (x.split('=') for x in a if '=' in x)}; views = [x[1:] for x in a if x[0] == '@'] or ['close', 'far']; blender(); light(o.get('shade'))
    for x in a[1:]:
        if x[0] == '@' or '=' in x: continue
        n, _, p = x.partition(':'); q = [float(v) for v in p.split(',')] if p else [0, 0, 0]; place(n, (q[0], 0, q[1]), q[2])
    shoot(a[0], views, int(o.get('w', 900)), int(o.get('h', 600)), int(o.get('spp', 12)), o.get('ev', -1.0))
