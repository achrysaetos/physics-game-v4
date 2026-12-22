"""Material table shared by the mesh builder, Cycles and the glTF writer.

tex: texture set in tex/ (<tex>_d, _n, _o).  plane: laid once over layout.PLANES[plane].  rep: metres per repeat for tiling sets.
mat: id in spec/materials.json.  core: material of a cut face.  detail: (map, metres per repeat, strength).
"""
from layout import PLANES


def L(tex, mat, core, plane=None, rep=(1, 1), detail=None, n=1.0, **kw):
    d = dict(tex=tex, mat=mat, core=core, plane=plane, rep=rep, detail=detail, n=n, color=(1, 1, 1), rough=1.0, metal=None); d.update(kw); return d


LOOKS = {
    'floor': L('floor', 'concrete', 'core_concrete', 'floor', detail=('concrete', 1.0, .9)),
    'column': L('column', 'concrete', 'core_concrete', rep=(1.6, 3.2), detail=('concrete', .8, .8)),
    'concrete_cast': L('column', 'concrete', 'core_concrete', rep=(1.6, 3.2), detail=('concrete', .8, .8)),
    'brick_n': L('brick_n', 'brick', 'core_brick', 'brick_n', detail=('brick', .5, .8)),
    'ext_brick': L('ext_brick', 'brick', 'core_brick', rep=(3.15, 3.15), detail=('brick', .5, .6)),
    'plaster_n': L('plaster_n', 'plaster', 'core_plaster', 'plaster_n', detail=('plaster', .9, .7)),
    'plaster_s': L('plaster_s', 'plaster', 'core_plaster', 'plaster_s', detail=('plaster', .9, .7)),
    'plaster_e': L('plaster_e', 'plaster', 'core_plaster', 'plaster_e', detail=('plaster', .9, .6)),
    'plaster_w': L('plaster_w', 'plaster', 'core_plaster', 'plaster_w', detail=('plaster', .9, .7)),
    'plaster_edge': L('core_plaster', 'plaster', 'core_plaster', rep=(.5, .5)),
    'render': L('render', 'plaster', 'core_plaster', 'render', detail=('brick', .6, .7)),
    'adhesive': L('adhesive', 'plaster', 'core_plaster', rep=(1, 1)),
    'grout': L('grout', 'plaster', 'core_plaster', rep=(.5, .5)),
    'tile': L('tile', 'tile', 'core_tile', rep=(.8, .4)),
    'tile_body': L('core_gypsum', 'tile', 'core_tile', rep=(.25, .25), color=(.78, .60, .46)),
    'drywall_w': L('drywall_w', 'drywall', 'core_gypsum', 'drywall_w', detail=('paper', .5, .6)),
    'drywall_e': L('drywall_e', 'drywall', 'core_gypsum', 'drywall_e', detail=('paper', .5, .6)),
    'board': L('board', 'drywall', 'core_gypsum', rep=(2.4, 2.4), detail=('paper', .5, .6)),
    'gypsum': L('core_gypsum', 'drywall', 'core_gypsum', rep=(.25, .25)),
    'timber': L('timber', 'pine', 'core_endgrain', rep=(2.4, 1.2)),
    'plywood': L('plywood', 'plywood', 'core_plywood', rep=(2.44, 1.22)),
    'ply_edge': L('ply_edge', 'plywood', 'core_plywood', rep=(.5, .072)),
    'deck_boards': L('deck_boards', 'pine', 'core_endgrain', rep=(2, 1)),
    'primed': L('primed', 'pine', 'core_endgrain'),
    'cream_painted': L('cream_painted', 'pine', 'core_endgrain'),
    'frame_painted': L('frame_painted', 'pine', 'core_endgrain'),
    'railing': L('railing', 'steel', 'core_steel', rep=(.5, .5)),
    'beam': L('beam', 'steel', 'core_steel', rep=(2, 1)),
    'galvanised': L('galvanised', 'steel', 'core_steel', rep=(.35, .35)),
    'aluminium': L('aluminium', 'aluminium', 'core_aluminium', rep=(.5, .5)),
    'fire_door': L('fire_door', 'steel', 'core_steel', 'fire_door'),
    'mineral_wool': L('mineral_wool', 'mineral_wool', 'core_mineral_wool', rep=(.6, .6)),
    'plastic': L('grime', 'polymer', 'core_polymer', rep=(.4, .4), rough=.62),
    'metal_plain': L('grime', 'steel', 'core_steel', rep=(.4, .4), rough=.55, metal=1.0),
    'cardboard': L('cardboard', 'cardboard', 'core_cardboard', rep=(.5, .5)),
    'cloth': L('cloth', 'cloth', 'cloth', rep=(.54, .54), double=True),
    'core_brick': L('core_brick', 'brick', 'core_brick', rep=(.9, .45)),
    'core_concrete': L('core_concrete', 'concrete', 'core_concrete', rep=(.6, .6)),
    'pavement': L('pavement', 'concrete', 'core_concrete', rep=(3.6, 3.6)),
    'asphalt': L('asphalt', 'concrete', 'core_concrete', rep=(4, 4)),
}
# Faces shown where the renderer cuts a wall open. Lay them in metres over the cut plane.
CORES = {
    'core_concrete': ('core_concrete', .6, .6), 'core_brick': ('core_brick', .9, .45), 'core_plaster': ('core_plaster', .5, .5), 'core_gypsum': ('core_gypsum', .25, .25),
    'core_endgrain': ('core_endgrain', .4, .1), 'core_plywood': ('ply_edge', .5, .072), 'core_mineral_wool': ('mineral_wool', .6, .6), 'core_steel': ('aluminium', .5, .5),
    'core_aluminium': ('aluminium', .5, .5), 'core_tile': ('core_gypsum', .25, .25), 'core_polymer': ('grime', .4, .4), 'core_cardboard': ('cardboard', .5, .5),
}


def detail_repeat(look):
    """How many times the detail map repeats across uv0 0..1."""
    m = LOOKS[look]; s = m['detail'][1]; W, H = PLANES[m['plane']][3:] if m['plane'] else m['rep']; return [round(W / s, 4), round(H / s, 4)]
