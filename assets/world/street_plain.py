"""One plain colour for every surface of the street, for as long as street_looks.py is missing. The table has the form of assets/room/looks.py."""
C = dict(asphalt=(.085, .085, .09), flags=(.27, .25, .22), kerb=(.30, .28, .26), setts=(.075, .07, .072), yard_concrete=(.24, .23, .21), earth=(.12, .10, .085),
         stock_brick=(.24, .175, .105), red_brick=(.21, .085, .055), dark_red_brick=(.15, .055, .04), ext_brick=(.18, .08, .055), painted_brick=(.58, .56, .50), stucco=(.55, .51, .43), trim_white=(.62, .59, .52), stone=(.36, .33, .28),
         slates=(.075, .08, .09), terracotta=(.30, .13, .075), lead=(.20, .21, .22), felt=(.10, .10, .10), sash_white=(.62, .60, .55), blind=(.42, .38, .31), dim=(.05, .045, .04), inner_wall=(.35, .32, .27), floorboards=(.22, .13, .07),
         paint_own=(.055, .075, .07), paint_own_sign=(.075, .10, .092), paint_green=(.03, .085, .05), paint_green_sign=(.035, .10, .06), paint_blue=(.03, .055, .12), paint_blue_sign=(.6, .56, .46), paint_cream=(.62, .54, .38), paint_cream_sign=(.10, .24, .20),
         paint_red=(.26, .025, .02), paint_red_sign=(.20, .02, .016), paint_black=(.018, .018, .02), paint_black_sign=(.022, .022, .024), stall_tiles=(.55, .52, .44), stall_green=(.02, .11, .07), stall_oxblood=(.16, .02, .015),
         shutter=(.42, .43, .42), shutter_box=(.34, .35, .35), galvanised=(.42, .43, .43), aluminium=(.55, .56, .56), cast_iron=(.02, .022, .022), column_paint=(.10, .11, .11), bollard=(.016, .017, .017), shelter=(.06, .065, .07), skip_paint=(.42, .33, .05), gate_paint=(.05, .09, .07), gate_boards=(.10, .13, .09))
MAT = dict(asphalt='concrete', flags='concrete', kerb='concrete', setts='brick', yard_concrete='concrete', earth='concrete', painted_brick='brick', stucco='plaster', trim_white='concrete', stone='concrete', slates='tile', terracotta='tile', lead='steel', felt='concrete', blind='cloth', dim='plaster', inner_wall='plaster', shutter='steel', shutter_box='steel', galvanised='steel', aluminium='aluminium', cast_iron='steel', column_paint='steel', bollard='steel', shelter='aluminium', skip_paint='steel')
CORE = dict(brick='core_brick', concrete='core_concrete', plaster='core_plaster', pine='core_endgrain', tile='core_tile', steel='core_steel', aluminium='core_aluminium', cloth='cloth')


def mat(k): return MAT.get(k) or ('brick' if 'brick' in k else 'tile' if k.startswith('stall') else 'pine')


LOOKS = {k: dict(tex='s_plain', mat=mat(k), core=CORE[mat(k)], plane=None, rep=(1, 1), detail=None, n=0.0, color=c, rough=1.0) for k, c in C.items()}
