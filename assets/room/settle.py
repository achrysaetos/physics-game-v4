"""Drops the loose screws into their box with Bullet and writes the poses they come to rest in to screws.json."""
import json, math, os, sys
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__)); OUT = os.path.join(HERE, 'screws.json')
if os.path.exists(OUT): os.remove(OUT)
import layout as LY

K = 25.0      # Bullet's margins are metres sized, so the box is simulated 25 times larger with gravity to match
B = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0)))
R = LY.build(); box = next(p for p in R.props if p['id'] == 'screw_box'); O = np.array([4.76, .9, 1.215]); rng = np.random.default_rng(11)
bpy.ops.wm.read_factory_settings(use_empty=True); s = bpy.context.scene; bpy.ops.rigidbody.world_add(); W = s.rigidbody_world; s.gravity = (0, 0, -9.81 * K); W.substeps_per_frame = 40; W.solver_iterations = 40; W.point_cache.frame_end = 260; s.frame_end = 260


def pose(o, p, q): o.rotation_mode = 'QUATERNION'; o.location = B @ Vector((np.array(p) - O) * K); o.rotation_quaternion = (B @ Quaternion((q[3], q[0], q[1], q[2])).to_matrix() @ B.transposed()).to_quaternion()
def body(o, kind, shape, mass=1): bpy.context.view_layer.objects.active = o; o.select_set(True); bpy.ops.rigidbody.object_add(type=kind); b = o.rigid_body; b.collision_shape = shape; b.mass = mass; b.friction = .45; b.restitution = .15; b.use_margin = True; b.collision_margin = .0004 * K; b.linear_damping = .12; b.angular_damping = .25; o.select_set(False)
def fixed(half, p, q=(0, 0, 0, 1)):
    bpy.ops.mesh.primitive_cube_add(size=2); o = bpy.context.object; o.data.transform(Matrix.Diagonal((half[0] * K, half[2] * K, half[1] * K, 1))); pose(o, p, q); body(o, 'PASSIVE', 'BOX')


M = LY.qmat(box['quat']); fixed((.5, .05, .3), (4.76, .85, 1.215))
for h in box['shapes']: fixed(h['box'], np.array(box['pos']) + M @ np.array(h['pos']), LY.qmul(np.array(box['quat']), np.array(h.get('quat', (0, 0, 0, 1)))))
for sx in (-1, 1): fixed((.004, .4, .06), np.array(box['pos']) + M @ np.array([sx * .0765, .48, 0]), box['quat'])
for sz in (-1, 1): fixed((.08, .4, .004), np.array(box['pos']) + M @ np.array([0, .48, sz * .054]), box['quat'])
r, ln = LY.SCREW['r'], LY.SCREW['len']; scr = []
loose = [p for p in R.props if p['mesh'] == 'screw'][46:]
for i in range(46):
    bpy.ops.mesh.primitive_cylinder_add(radius=r * K, depth=ln * K, vertices=14); o = bpy.context.object
    p = np.array(box['pos']) + M @ np.array([rng.uniform(-.040, .040), .02 + i * .0125, rng.uniform(-.018, .018)]); q = LY.qmul(LY.quat('y', rng.uniform(0, 360)), LY.quat('z', 90 + rng.normal(0, 12)))
    pose(o, p, q); body(o, 'ACTIVE', 'CYLINDER', .0042); scr.append(o)
for f in range(1, 261): s.frame_set(f)
g = bpy.context.evaluated_depsgraph_get(); out = []; res = []
for o in scr: m = o.evaluated_get(g).matrix_world; p = np.array(B.transposed() @ m.translation) / K + O; q = (B.transposed() @ m.to_3x3() @ B).to_quaternion(); res.append([np.round(p, 6).tolist(), np.round([q.x, q.y, q.z, q.w], 6).tolist()])
P = np.array([a[0] for a in res]); print('lowest', P[:, 1].min(), 'highest', P[:, 1].max(), 'fallen', (P[:, 1] < .9).sum())
json.dump(res + [[np.asarray(p[k]).tolist() for k in ('pos', 'quat')] for p in loose], open(OUT, 'w'))
