"""Proves the light map and the grid: the bare room path traced against the same room lit by the map plus direct sun alone.

bake_check.py [camera…] writes /tmp/room/map_<camera>.png (path traced, from the map, difference) and prints the error.
"""
import math, sys
import bpy
import numpy as np
from PIL import Image
import bake as BK, scene as SC


def shot(cam, path, w=640, h=360):
    s = bpy.context.scene; SC.set_camera(cam, w, h); f = s.render.image_settings; f.file_format = 'OPEN_EXR'; f.color_depth = '32'; s.render.filepath = path; bpy.ops.render.render(write_still=True); i = bpy.data.images.load(path, check_existing=False); i.colorspace_settings.name = 'Non-Color'; return BK.read(i)


def from_map(mats):
    """Adds the light map to every material as emitted light."""
    i = bpy.data.images.load(f'{BK.OUT}/lightmap.exr'); i.colorspace_settings.name = 'Non-Color'
    for m in mats.values():
        m.cycles.emission_sampling = 'NONE'      # else Cycles lights the room with the map once more
        t = m.node_tree; b = next(n for n in t.nodes if n.type == 'BSDF_DIFFUSE'); out = next(n for n in t.nodes if n.type == 'OUTPUT_MATERIAL'); N = SC.Nodes.__new__(SC.Nodes); N.t = t; e = N('ShaderNodeEmission', N.vec('MULTIPLY', b.inputs[0].links[0].from_socket, N('ShaderNodeTexImage', N('ShaderNodeUVMap', uv_map='UV1'), image=i, extension='EXTEND')), 1 / math.pi); t.links.new(N('ShaderNodeAddShader', b.outputs[0], e), out.inputs[0])


names = [a for a in sys.argv[1:] if a[0] != '-'] or ['studs_w', 'stair', 'brick']; C = SC.cameras(); st = BK.static_scene(); s = bpy.context.scene; SC.settings(64, 2, 10); full = {}
for k in names: C[k]['cut'] = []; full[k] = shot(C[k], f'{BK.TMP}/full_{k}.exr')
from_map(st[-1]); SC.world(sky=False); SC.settings(16, 2, 0); s.cycles.transparent_max_bounces = 16
for k in names:
    m = shot(C[k], f'{BK.TMP}/map_{k}.exr'); f = full[k]; L = lambda a: a @ [.2126, .7152, .0722]; seen = L(m) > 1e-3; r = np.log2((L(m)[seen] + .01) / (L(f)[seen] + .01)); print(k, f'median {np.median(r):+.3f} stops, 90% within {np.percentile(np.abs(r), 90):.3f} stops', flush=True); g = lambda a: (np.clip(a * .9, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8); Image.fromarray(np.concatenate([g(f), g(m), g(np.abs(f - m) * 2)], 1)).save(f'/tmp/room/map_{k}.png')
