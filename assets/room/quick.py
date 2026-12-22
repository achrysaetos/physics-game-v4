"""Untextured room.glb and props.glb drawn straight from the collision shapes in layout.py."""
import math, os, sys
import bpy, bmesh
import numpy as np
from mathutils import Matrix, Quaternion, Vector
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import layout as LY

OUT = os.path.join(LY.REPO, 'web', 'public', 'assets', 'room')
COL = {'concrete': (.42, .41, .39), 'brick': (.36, .17, .11), 'plaster': (.62, .59, .52), 'drywall': (.66, .65, .62), 'pine': (.62, .43, .24),
       'plywood': (.60, .42, .25), 'steel': (.36, .38, .40), 'aluminium': (.62, .63, .64), 'tile': (.72, .74, .70), 'polymer': (.62, .60, .55),
       'mineral_wool': (.62, .52, .20), 'cardboard': (.46, .31, .18), 'cloth': (.58, .56, .50), 'brass': (.60, .43, .17),
       'glass_tempered': (.80, .90, .88), 'glass_annealed': (.80, .88, .88)}
B = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))


def mat(id):
    m = bpy.data.materials.get(id)
    if not m:
        m = bpy.data.materials.new(id); m.use_nodes = True; b = m.node_tree.nodes['Principled BSDF']
        b.inputs['Base Color'].default_value = (*COL[id], 1); b.inputs['Roughness'].default_value = .7
        if 'glass' in id: b.inputs['Alpha'].default_value = .2; m.blend_method = 'BLEND'
        if id in ('steel', 'aluminium', 'brass'): b.inputs['Metallic'].default_value = 1; b.inputs['Roughness'].default_value = .45
    return m


def pose(pos, q): return Matrix.Translation(Vector(pos)) @ Quaternion((q[3], q[0], q[1], q[2])).to_matrix().to_4x4()


def add(bm, shape, M):
    t = bmesh.new()
    if 'box' in shape:
        bmesh.ops.create_cube(t, size=1)
        s = np.array(shape['box']) * 2
        bmesh.ops.transform(t, matrix=Matrix.Diagonal((*s, 1)), verts=t.verts)
        bmesh.ops.bevel(t, geom=t.edges, offset=min(.002, min(s) * .2), segments=1, affect='EDGES')
    elif 'cyl' in shape:
        r, h = shape['cyl']; bmesh.ops.create_cone(t, cap_ends=True, segments=16, radius1=r, radius2=r, depth=2 * h)
        bmesh.ops.transform(t, matrix=Matrix.Rotation(math.pi / 2, 4, 'X'), verts=t.verts)
    else:
        for p in shape['hull']: t.verts.new(p)
        bmesh.ops.convex_hull(t, input=t.verts)
        bmesh.ops.dissolve_limit(t, angle_limit=.01, verts=t.verts, edges=t.edges)
    bmesh.ops.transform(t, matrix=M, verts=t.verts)
    me = bpy.data.meshes.new('t'); t.to_mesh(me); t.free(); bm.from_mesh(me); bpy.data.meshes.remove(me)


def obj(name, bm, m, props):
    me = bpy.data.meshes.new(name); bmesh.ops.transform(bm, matrix=B, verts=bm.verts); bm.normal_update(); bm.to_mesh(me); bm.free()
    me.materials.append(mat(m)); o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o)
    for k, v in props.items(): o[k] = v
    return o


def clear():
    for c in (bpy.data.objects, bpy.data.meshes, bpy.data.materials):
        for x in list(c): c.remove(x)


def export(name):
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, name), export_format='GLB', export_extras=True, export_yup=True)


def main():
    os.makedirs(OUT, exist_ok=True); R = LY.build(); clear(); groups = {}
    for s in R.solids:
        bm = groups.setdefault((s['cut'] or 'none', s['mat']), bmesh.new()); M = pose(s['pos'], s['quat'])
        add(bm, {'box': np.array(s['size']) / 2} if s['shape'] == 'box' else {'hull': s['points']}, M)
    for (cut, m), bm in sorted(groups.items()): obj(f'{cut}__{m}', bm, m, {'cut': cut, 'mat': m})
    for p in R.panes:
        bm = bmesh.new(); add(bm, {'box': np.array(p['size']) / 2}, Matrix()); o = obj(p['id'], bm, p['mat'], {'cut': p.get('cut') or 'none', 'mat': p['mat'], 'pane': p['id']})
        o.matrix_world = B @ pose(p['pos'], p['quat']) @ B.inverted()
    export('room.glb'); clear(); done = set()
    for p in R.props:
        if p['mesh'] in done: continue
        done.add(p['mesh']); bm = bmesh.new()
        for s in p['shapes']: add(bm, s, pose(s.get('pos', (0, 0, 0)), s.get('quat', (0, 0, 0, 1))))
        obj(p['mesh'], bm, p['mat'], {'mat': p['mat']})
    export('props.glb')


main()
