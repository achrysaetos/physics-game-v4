"""What stands about in the street. `build(R)` puts it all in place, `thing(name)` finds how one is made.

Every group is a module with two names in it: `MAKE`, a dict of name -> Make, how a thing's shape and surface are baked; and `build(R)`, which
stands its things in the street with `fixed` and `loose` from below. things_bake.py paints them, things_export.py writes what the game loads.
"""
import importlib, os
from dataclasses import dataclass, field
from typing import Callable
from site_plan import *

HERE = os.path.dirname(os.path.abspath(__file__))
GROUPS = [g for g in ('things_skip', 'things_rubble', 'things_car', 'things_cover', 'things_works', 'things_metal', 'things_loose', 'things_green', 'things_flat') if os.path.exists(f'{HERE}/{g}.py') and g in os.environ.get('ONLY', g).split(',')]
for _m in ('lead', 'mineral_wool', 'rubber', 'polymer', 'leather', 'cardboard', 'cloth'): SHOP.CORE.setdefault(_m, dict(lead='core_steel').get(_m, 'cloth'))      # what shows inside a hole, for materials the shop has no solids of


@dataclass
class Make:
    """`shape()` gives a kit Thing, `looks` a painter for each of its looks, `bake` further arguments for the kit's bake()."""
    shape: Callable
    looks: dict
    bake: dict = field(default_factory=dict)


def modules(): return [importlib.import_module(g) for g in GROUPS]


def thing(name): return next(m.MAKE[name] for m in modules() if name in m.MAKE)


def fixed(R, id, thing, at, yaw=0.0, solids=None, part=None, cut=None, tint=(1, 1, 1)):
    """Something nobody can push. `solids(put)` calls put(id, mat, points[, thing's own frame]) once for every plate, bar or lump it is made of.
    `part` draws only one named part of the baked thing."""
    q = quat('y', yaw); M = qmat(q); o = np.array(at, float); R.__dict__.setdefault('drawn', []).append(dict(id=id, thing=thing, part=part, pos=o, quat=q, cut=cut, tint=tint))
    if solids: solids(lambda k, mat, pts, **kw: R.hull(f'{id}_{k}', mat, np.asarray(pts, float) @ M.T + o, cut=cut, look=f't_{thing}', **kw))


def loose(R, id, thing, mat, mass, com, shapes, at, q=None, yaw=0.0, part=None):
    """Something that falls over when it is pushed. `shapes` as in the shop's props: bx(), cy(), {'hull': points}, each with its own 'mat' if it has one."""
    mesh = f'{thing}_{part}' if part else thing; R.__dict__.setdefault('meshes', {})[mesh] = (thing, part); R.prop(id, mesh, mat, mass, list(com), shapes, at, quat('y', yaw) if q is None else q)


def build(R):
    import things_plain as P
    for m in modules(): m.build(R)
    if 'things_metal' not in GROUPS: P.furniture(R)
    if 'things_works' not in GROUPS: P.loose(R)
