"""What the street's surfaces are painted with, in the form of assets/room/looks.py: every look that street.py and yard.py name. street_paint.py paints the sets.

A set repeats every `rep` metres and may be laid by world position. `color` tints a neutral set; it is texture times this, and the exporter's vertex colour can
carry it instead, so that all looks of one set are drawn together (none is above the 1.6 a vertex colour can hold).
"""
from looks import L

ENAMEL, GLOSS, IRON, STEEL, TILE, PLAIN = (.25, .25, .25), (.62, .60, .54), (.05, .05, .05), (.35, .352, .35), (.50, .50, .49), (.60, .59, .565)      # how bright the neutral sets are


def on(base, want): return tuple(round(w / b, 4) for w, b in zip(want, base))
def paint(*want, rough=1.0, mat='pine', core='core_endgrain'): return L('s_enamel', mat, core, rep=(2.4, 1.2), color=on(ENAMEL, want), rough=rough)
def pale(*want, rough=1.0, mat='pine', core='core_endgrain'): return L('s_gloss', mat, core, rep=(2.4, 1.2), color=on(GLOSS, want), rough=rough)
def iron(*want, rough=1.0, mat='steel'): return L('s_iron', mat, 'core_' + mat, rep=(1.2, 1.2), color=on(IRON, want), rough=rough)
def steel(*want, rough=1.0, mat='steel'): return L('s_steel', mat, 'core_' + mat, rep=(1.2, 1.2), color=on(STEEL, want), rough=rough)
def tiles(*want): return L('s_tiles', 'tile', 'core_tile', rep=(1.2, 1.2), color=on(TILE, want))
def plain(mat, core, *want, rough=1.0): return L('s_plain', mat, core, rep=(1.2, 1.2), color=on(PLAIN, want), rough=rough)


LOOKS = {
    # ground
    'flags': L('s_flags', 'concrete', 'core_concrete', rep=(4.8, 4.8), detail=('concrete', 1.0, .7)),
    'asphalt': L('s_asphalt', 'concrete', 'core_concrete', rep=(6.5, 6.5), detail=('brick', .8, .7)),
    'asphalt_patch': L('s_patch', 'concrete', 'core_concrete', rep=(2.4, 2.4), detail=('brick', .8, .6)),
    'felt': L('s_patch', 'concrete', 'core_concrete', rep=(2.4, 2.4), detail=('brick', .8, .6), color=(1.35, 1.4, 1.5)),
    'kerb': L('s_kerb', 'concrete', 'core_concrete', rep=(3.66, .45), detail=('brick', .5, .5)),
    'setts': L('s_setts', 'brick', 'core_brick', rep=(2.7, 2.7), detail=('concrete', .8, .5)),
    'yard_concrete': L('s_yard', 'concrete', 'core_concrete', rep=(4.0, 4.0), detail=('concrete', 1.0, .9)),
    'earth': L('s_yard', 'concrete', 'core_concrete', rep=(4.0, 4.0), color=(.55, .48, .43)),
    # walls and roofs
    'stock_brick': L('s_stock', 'brick', 'core_brick', rep=(4.05, 4.05), detail=('brick', .5, .6)),
    'red_brick': L('s_red', 'brick', 'core_brick', rep=(3.15, 3.15), detail=('brick', .5, .6)),
    'ext_brick': L('s_red', 'brick', 'core_brick', rep=(3.15, 3.15), detail=('brick', .5, .6), color=(.8, .72, .66)),
    'dark_red_brick': L('s_dark', 'brick', 'core_brick', rep=(3.0375, 3.0), detail=('brick', .5, .6)),
    'painted_brick': L('s_white', 'brick', 'core_brick', rep=(3.0375, 3.0), detail=('plaster', .9, .5)),
    'stucco': L('s_stucco', 'brick', 'core_brick', rep=(3.6, 3.6), detail=('plaster', .9, .5)),
    'trim_white': L('s_trim', 'concrete', 'core_concrete', rep=(2.4, 1.2), detail=('plaster', .9, .3)),
    'stone': L('s_stone', 'concrete', 'core_concrete', rep=(2.0, 2.0), detail=('brick', .5, .5)),
    'slates': L('s_slates', 'tile', 'core_tile', rep=(4.0, 4.0)),
    'terracotta': plain('tile', 'core_tile', .36, .15, .085),
    # shop fronts
    'paint_own': paint(.055, .075, .070, rough=1.15), 'paint_own_sign': paint(.075, .100, .092, rough=1.35), 'paint_green': paint(.030, .085, .050), 'paint_green_sign': paint(.035, .100, .060),
    'paint_blue': paint(.030, .055, .120), 'paint_blue_sign': pale(.60, .56, .46), 'paint_cream': pale(.62, .54, .38, rough=.9), 'paint_cream_sign': paint(.100, .240, .200),
    'paint_red': paint(.200, .022, .018, rough=.9), 'paint_red_sign': paint(.200, .022, .018, rough=.9), 'paint_black': paint(.018, .018, .020, rough=.85), 'paint_black_sign': paint(.022, .022, .024, rough=.85),
    'sash_white': pale(.68, .66, .60), 'gate_paint': paint(.050, .090, .070, rough=1.3), 'gate_boards': L('s_boards', 'pine', 'core_endgrain', rep=(1.2, 2.4)),
    'stall_tiles': tiles(.55, .52, .44), 'stall_green': tiles(.022, .080, .052), 'stall_oxblood': tiles(.095, .019, .015),
    'shutter': L('s_shutter', 'steel', 'core_steel', rep=(4.8, 2.4)), 'shutter_box': steel(.34, .35, .35), 'signs': L('s_signs', 'pine', 'core_endgrain', rep=(1, 1)),
    # metal
    'cast_iron': iron(.030, .032, .032), 'bollard': iron(.024, .025, .025, rough=.9), 'shelter': iron(.060, .065, .070, mat='aluminium'), 'column_paint': steel(.100, .110, .110, rough=1.05), 'lead': steel(.20, .21, .22, rough=1.2),
    'galvanised': L('s_zinc', 'steel', 'core_steel', rep=(.6, .6)), 'aluminium': L('s_zinc', 'aluminium', 'core_aluminium', rep=(.6, .6), color=(1.25, 1.25, 1.25), rough=.7),
    # behind the glass
    'blind': plain('cloth', 'cloth', .72, .67, .55), 'dim': plain('plaster', 'core_plaster', .050, .045, .040), 'inner_wall': plain('plaster', 'core_plaster', .35, .32, .27), 'floorboards': L('s_planks', 'pine', 'core_endgrain', rep=(2.4, 1.2)),
    # the yard
    'corrugated': L('s_sheet', 'steel', 'core_steel', rep=(1.216, 2.4)), 'gate_sheet': steel(.060, .110, .085, rough=1.1), 'old_timber': L('s_planks', 'pine', 'core_endgrain', rep=(2.4, 1.2), color=(.72, .74, .78)), 'pallet': L('s_planks', 'pine', 'core_endgrain', rep=(2.4, 1.2), color=(1.3, 1.25, 1.1)),
    # stand-ins, until things of their own come: skip, barriers, cones, bins
    'skip_paint': steel(.52, .42, .075), 'barrier': plain('polymer', 'core_polymer', .52, .10, .015, rough=.55), 'cone': plain('polymer', 'core_polymer', .55, .075, .012, rough=.55), 'bin_green': plain('polymer', 'core_polymer', .020, .060, .035, rough=.55), 'bin_blue': plain('polymer', 'core_polymer', .020, .045, .130, rough=.55),
}

# Which way a set lies. ALONG: u runs along the piece (the brush, the grain, the kerb); GRAIN_V: v does. FIXED: laid by world position, so that courses and joints meet and
# marks fall where they were made. Everything else takes a random offset for each piece.
ALONG = {k for k, m in LOOKS.items() if m['tex'] in ('s_enamel', 's_gloss', 's_trim', 's_planks', 's_kerb')}
GRAIN_V = {'gate_boards', 'corrugated', 'slates'}
FIXED = {'flags', 'asphalt', 'setts', 'yard_concrete', 'stock_brick', 'red_brick', 'ext_brick', 'dark_red_brick', 'painted_brick', 'stucco', 'shutter', 'stall_tiles', 'stall_green', 'stall_oxblood'}

SHEET = (2048, 1024)
# name: left, top, width, height in the pixels of s_signs, and how wide the board is in metres
BOARDS = dict(launderette=(0, 0, 1536, 144, 5.12), cafe=(0, 148, 1536, 144, 5.12), shoes=(0, 296, 1536, 144, 5.12), hardware=(0, 444, 1536, 144, 5.12), cleaning=(0, 592, 1536, 144, 5.12), open=(1544, 0, 248, 166, .30), closed=(1796, 0, 248, 166, .30),
              keys=(1544, 172, 248, 330, .45), tea=(1796, 172, 248, 330, .45), sale=(0, 742, 200, 282, .42), music=(204, 742, 200, 282, .42), lost=(408, 742, 200, 282, .30), let=(612, 742, 360, 282, .76), service=(976, 742, 400, 282, .60), bills=(1380, 742, 156, 282, .33), fair=(1544, 508, 248, 350, .50), hours=(1796, 508, 248, 350, .30))
# name: (u0, v0, u1, v1, width, height), v down, sizes in metres; half a pixel in from the edge so that no neighbour shows
SIGNS = {k: (round((x + .5) / SHEET[0], 5), round((y + .5) / SHEET[1], 5), round((x + a - .5) / SHEET[0], 5), round((y + b - .5) / SHEET[1], 5), w, round(w * b / a, 4)) for k, (x, y, a, b, w) in BOARDS.items()}
# whose fascia a painted board belongs on: its ground is that front's own sign colour
FASCIA = dict(launderette='paint_blue_sign', cafe='paint_cream_sign', shoes='paint_green_sign', hardware='paint_own_sign', cleaning='paint_red_sign')
