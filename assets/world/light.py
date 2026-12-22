"""Bakes an area's light with Cycles, the shop standing beside it: light.py [street] [grid] [map] [finish] [--fast]. What is stored is what assets/room/bake.py stores.

Needs the area's meshes from <area>_art.py in /tmp/world/<area>.pkl. `again=x,y,z,x,y,z` takes only the faces that reach into that box anew and leaves
the rest of /tmp/world/<area>/map.npz as it is; `map finish` afterwards makes the light map of it.
"""
import json, os, pickle, subprocess, sys
import bpy
import numpy as np
import site_plan as SP, scene as SC, bake as B, concept
from mesh import Convex

AREAS = dict(street=dict(cells=(28, 6, 34), origin=(-33.5, .3, -16.5), step=1.0, near=()), yard=dict(cells=(12, 5, 13), origin=(6.0, 1.3, -5.0), step=1.0, near=('street',)))
HERE = os.path.dirname(os.path.abspath(__file__)); id = next((a for a in sys.argv[1:] if a in AREAS), 'street'); A = AREAS[id]; DIR = os.path.join(SP.SHOP.REPO, 'web', 'areas', id)
B.OUT, B.TMP, B.CELLS, B.ORIGIN, B.STEP, B.REACH = os.path.join(DIR, 'light'), f'/tmp/world/{id}', A['cells'], A['origin'], A['step'], .26
os.makedirs(B.TMP, exist_ok=True); AREA = __import__(id); TEX = os.path.join(SP.SHOP.REPO, 'web', 'areas', 'street', 'tex'); LOOKS = __import__(f'{id}_art').LOOKS


def split(groups, lo, hi):
    """The faces that reach into a box, and all others."""
    def part(g, some): c = g['P'][g['T']]; into = ((c.max(1) > lo) & (c.min(1) < hi)).all(1); return {**g, 'T': g['T'][into == some]}
    return [{k: q for k, g in groups.items() if len((q := part(g, some))['T'])} for some in (True, False)]


def static_scene(box=None):
    import art, lightmap
    groups, uv1, density = pickle.load(open(f'/tmp/world/{id}.pkl', 'rb')); shop = {k: g for k, g in art.build_room().merged().items() if k[0] != 'street'}
    bpy.ops.wm.read_factory_settings(use_empty=True); img = B.image('lm', lightmap.SIZE, lightmap.SIZE); mats = {}
    for look in {k[1] for k in groups}: B.LOOKS[look] = {**LOOKS[look], 'tex': os.path.join(TEX, LOOKS[look]['tex'])}; mats[look] = B.plain(look, img)
    some, others = split(groups, *box) if box is not None else (groups, {}); ob = B.one_mesh('static', some, uv1, mats); fixed(); beside(img)
    if others: B.one_mesh('others', others, uv1, mats)
    import importlib, looks; importlib.reload(looks); B.LOOKS.clear(); B.LOOKS.update(looks.LOOKS); own = {}
    for (cut, look), g in shop.items():
        if look not in own: own[look] = B.plain(look, img)
        SC.mesh(f'shop_{cut}__{look}', g, own[look])
    gm = {k: SC.glass_material(k, k, c) for k, c in (('glass_w', (.90, .93, .92)), ('glass_p', (.93, .965, .955)))}
    for p in SP.SHOP.build().panes: d, pl = SC.pane_mesh(p); SC.mesh(p['id'], d, gm[pl])
    R = AREA.build(); R.solids, R.props = [], []; concept.put(R, {}); import far, sky; far.stand(False); sky.light(); SC.sun(); return groups, uv1, density, img, ob, mats


def beside(img):
    """The areas this one opens on, as they stand, without what it replaces."""
    for n in A['near']:
        g, _, _ = pickle.load(open(f'/tmp/world/{n}.pkl', 'rb')); own = {}
        for (cut, look), d in g.items():
            if cut in AREA.META.get('drops', ()): continue
            B.LOOKS[look] = {**LOOKS[look], 'tex': os.path.join(TEX, LOOKS[look]['tex'])}
            if look not in own: own[look] = B.plain(look, img)
            SC.mesh(f'{n}_{cut}__{look}', d, own[look])


def fixed():
    """What the area's things add: they shade and reflect, their own light comes from the grid."""
    p, plain = os.path.join(DIR, 'fixed.glb'), f'/tmp/world/{id}_fixed.glb'
    if os.path.exists(p): subprocess.run(['node', os.path.join(HERE, 'unpack.mjs'), p, plain], check=True); bpy.ops.import_scene.gltf(filepath=plain)


def inside(P):
    hit = np.zeros(len(P), bool)
    for s in [*AREA.build().solids, *(s for s in SP.SHOP.build().solids if s['id'] not in AREA.META['replaces'])]: c = Convex(s); hit |= np.all([(P - q[0]) @ n < .015 for n, q in c.faces], 0)
    return hit


def again(box):
    *_, img, ob, _ = static_scene(box); p = f'{B.TMP}/map.npz'; z = dict(np.load(p)); at = B.guide(ob, img, 'NORMAL').sum(-1) > 0
    for k, direct, n in (('sky', True, 64), ('bounce', False, 224)): z[k][at] = B.bake(ob, img, direct, n)[at]
    print('texels taken anew', at.mean()); np.savez_compressed(p, **z)


if __name__ == '__main__':
    if box := next((a[6:] for a in sys.argv[1:] if a.startswith('again=')), None): again(np.array([float(x) for x in box.split(',')]).reshape(2, 3)); sys.exit()
    B.inside = inside; todo = [x for x in sys.argv[1:] if x in ('map', 'grid')] or ['map', 'grid']; p = f'{B.OUT}/light.json'; j = json.load(open(p)) if os.path.exists(p) else {}
    j['units'] = {'irradiance': 'kilolux'}; j['sun'] = dict(dir=SP.SHOP.sun_dir().tolist(), kilolux=SP.SHOP.SUN_LUX / 1000, colour=SC.kelvin_rgb(SP.SHOP.SUN_K).tolist()); st = static_scene()
    # A probe gathers over 32 directions, so it needs a fifth of the shop's samples.
    if 'grid' in todo: q = B.Q; B.Q = min(q, .2); j['grid'] = B.probe_grid(st); B.Q = q
    if 'map' in todo: j['map'] = B.light_map(st)
    os.makedirs(B.OUT, exist_ok=True); json.dump(j, open(p, 'w'), indent=1); print('done')
