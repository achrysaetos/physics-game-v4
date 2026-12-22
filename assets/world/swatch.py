"""Test pictures of the street's surfaces, on a wall and a floor in the street's own low sun, with the materials the bake uses.

swatch.py [samples] [width] wall:floor:view ...      writes /tmp/world/sw_<wall>_<floor>_<view>.png. The shop's own looks may be named too.
Views: near (1 m from the wall), mid (4 m), far (8 m), panels and strip (several looks side by side, a+b+c, at 3.6 m and 1.7 m), rake (light along the wall), feet (the floor from standing height), down (the floor at 4 m).
"""
import math, os, sys
import bpy
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); sys.path.insert(0, os.path.join(HERE, '..', 'room'))
import looks, scene as SC
from street_looks import LOOKS
looks.LOOKS.update(LOOKS); UP = {'paint_own', 'paint_green', 'paint_blue', 'paint_cream', 'paint_red', 'paint_black', 'sash_white', 'gate_paint'}      # shown as uprights, the brush up and down
AREA = os.path.join(HERE, '..', '..', 'web', 'areas', 'street', 'tex')


def img(name, data=True):
    p = next(q for q in (os.path.join(d, name) for d in (AREA, SC.TEX)) if os.path.exists(q)); im = bpy.data.images.load(p, check_existing=True); im.colorspace_settings.name = 'Non-Color' if data else 'sRGB'; return im
SC.img = img


def quad(name, look, o, u, v, W, H, along=(0, 1)):
    """A flat piece with its picture laid in metres; along says which picture axis runs along u and v."""
    o, u, v = (np.array(a, float) for a in (o, u, v)); P = np.array([o, o + u * W, o + u * W + v * H, o + v * H]); N = np.cross(v, u); r = looks.LOOKS[look]['rep']; uv = np.array([[0, 0], [W, 0], [W, H], [0, H]], float)[:, list(along)] / r
    T = np.array([[0, 2, 1], [0, 3, 2]]); ob = SC.mesh(name, dict(P=P, N=np.tile(N, (4, 1)), UV=uv, T=T, C=np.ones((4, 4))), SC.material(look, looks.LOOKS[look])); return ob


# wall in the plane x = 0 facing the sun's side (-x), floor in front of it
VIEWS = dict(near=((-1.0, 1.55, .5), (0, 1.35, .15), 46, 0), mid=((-4.0, 1.6, 1.4), (0, 1.5, .0), 46, 0), far=((-8.5, 1.7, 3.0), (0, 1.9, -.4), 50, 0), rake=((-1.5, 1.5, 1.9), (0, 1.3, -.6), 50, 1), feet=((-3.2, 1.66, .6), (-2.0, 0, -.1), 46, 0), down=((-7.6, 1.66, 2.2), (-3.2, 0, -1.2), 46, 0), panels=((-3.6, 1.55, 0), (0, 1.45, 0), 48, 0), strip=((-1.7, 1.0, .5), (0, .85, .15), 46, 0), flat=((-3.0, 2.6, 0), (-3.0001, 0, 0), 60, 0))

EV = dict(near=-3.1, mid=-3.1, far=-3.1, rake=-2.4, feet=-1.6, down=-1.6, flat=-1.6, panels=-3.1, strip=-3.1)


if __name__ == '__main__':
    a = sys.argv[1:]; spp, w = int(a[0]), int(a[1]); done = None
    for job in a[2:]:
        wl, fl, view = job.split(':'); p, t, f, rake = VIEWS[view]
        if done != (wl, fl, rake):
            bpy.ops.wm.read_factory_settings(use_empty=True); SC.world(); SC.sun(); SC.settings(spp, threads=3, bounces=4); done = wl, fl, rake
            # for raking light the wall is turned until the sun runs along it, 12 degrees off
            names = wl.split('+'); wide = 4.6 / len(names)
            for i, nm in enumerate(names): quad(f'wall{i}', nm, *(((0, 5.2, -5), (0, 0, 1), (0, -1, 0), 11, 5.2) if len(names) == 1 else ((-.02, 2.9, -2.3 + i * wide), (0, 0, 1), (0, -1, 0), wide - .02, 2.9)), along=(1, 0) if nm in UP else (0, 1))
            quad('floor', fl, (-12, 0, -8), (1, 0, 0), (0, 0, 1), 12, 16)
            if rake: o = bpy.data.objects['sun']; e = math.radians(10.5); h = math.radians(78); from mathutils import Vector; d = Vector((math.cos(e) * math.cos(h), -math.cos(e) * math.sin(h), -math.sin(e))); o.rotation_quaternion = d.to_track_quat('-Z', 'Y')
        s = bpy.context.scene; SC.set_camera(dict(pos=p, target=t, fov=f, cut=[], ev=EV[view]), w, w * 9 // 16); s.render.image_settings.file_format = 'PNG'; s.render.filepath = f'/tmp/world/sw_{wl}_{fl}_{view}.png'[:200]; bpy.ops.render.render(write_still=True); print('done', job, flush=True)
