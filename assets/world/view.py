"""Pictures of the street as built, with the shop behind its windows, in Cycles: view.py spp width [cut=a,b] [--bare] [--yard] name... or x,y,z,tx,ty,tz,fov,ev      -> /tmp/world/v_<name>.png"""
import math, os, pickle, sys
import bpy
import numpy as np
import site_plan as SP, scene as SC, concept, sky
from street_art import LOOKS, OUT

VIEWS = dict(front=((-16.6, 1.75, 5.4), (-6.3, 2.35, -.6), 48, -.75), down=((-7.0, 1.66, 2.9), (-22, 1.75, 1.0), 48, -.55), north=((-12.0, 1.7, 1.5), (-9.0, 2.6, -12), 55, -.2), south=((-12.5, 1.7, -3.0), (-9.6, 2.6, 12), 55, -.2), opposite=((-7.2, 1.7, -3.0), (-18.3, 3.2, -6.5), 55, .3),
             passage=((-7.9, 1.6, 5.9), (6.0, 1.9, 4.6), 46, .2), ground=((-10.9, 1.7, 3.6), (-8.4, 0, 1.6), 50, -.6), door=((-9.6, 1.55, 9.6), (-6.3, 1.3, 9.4), 50, .6), shut=((-9.4, 1.6, -5.4), (-6.3, 1.5, -7.0), 55, .6), play=((-13.6, 4.4, 6.4), (-8.05, .9, -.35), 38, -.6),
             yard=((8.0, 2.7, 5.4), (14.6, 2.0, -2.6), 60, .1), gates=((7.4, 2.6, -2.6), (15.0, 2.2, 4.6), 60, .1), rear=((14.6, 2.7, 3.6), (6.3, 2.2, -2.2), 58, .1), yplay=((13.6, 6.2, 7.4), (9.4, 1.2, .2), 44, 0))


def scene(shop=True, yard=False):
    if shop:
        SC.build(props=False)
        for o in list(bpy.context.scene.objects):
            if o.name.startswith(('none__pavement', 'none__asphalt', 'none__concrete_cast')): bpy.data.objects.remove(o)
    else: bpy.ops.wm.read_factory_settings(use_empty=True); SC.sun()
    mats = {}
    for area in ['street'] + ['yard'] * yard:
        groups, _, _ = pickle.load(open(f'/tmp/world/{area}.pkl', 'rb'))
        for (cut, look), d in groups.items():
            if yard and cut == 'gate': continue
            l = LOOKS[look]
            if look not in mats: mats[look] = SC.material('st_' + look, {**l, 'tex': os.path.join(OUT, 'tex', l['tex']), 'detail': None})
            o = SC.mesh(f'st_{area}_{cut}__{look}', d, mats[look]); o['cut'] = cut
            a = o.data.attributes.get('Top'); a.data.foreach_set('value', np.zeros(len(a.data), np.float32))
    import street; R = street.build(); R.solids, R.props = [], []; concept.put(R, {})
    if yard: import yard as Y; R = Y.build(); R.solids = []; concept.put(R, {})
    if os.path.exists('/tmp/world/far.npz'): import far; far.stand()
    sky.light()


if __name__ == '__main__':
    a = sys.argv[1:]; spp, w = int(a[0]), int(a[1]); cut = [c for x in a[2:] if x.startswith('cut=') for c in x[4:].split(',')]; bare = '--bare' in a; scene(not bare, '--yard' in a); SC.settings(spp, threads=3, bounces=5); s = bpy.context.scene
    for i, k in enumerate(x for x in a[2:] if not x.startswith(('cut=', '--'))):
        p, t, f, ev = VIEWS[k] if k in VIEWS else (lambda v: (v[:3], v[3:6], v[6], v[7]))([float(x) for x in k.split(',')]); SC.set_camera(dict(pos=p, target=t, fov=f, cut=cut, ev=ev), w, w * 9 // 16)
        s.render.image_settings.file_format = 'PNG'; s.render.filepath = f'/tmp/world/v_{k if k in VIEWS else i}.png'; bpy.ops.render.render(write_still=True); print('done', s.render.filepath, flush=True)
