"""Downloads the scans the places around the shop are made from into /tmp/dl/street. Every source here is CC0 1.0 (Poly Haven, ambientCG).

Uses the downloader of assets/room/fetch.py. What the shop already uses stays in /tmp/dl/room.
"""
import concurrent.futures as cf, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'room'))
import fetch as F

F.DL = '/tmp/dl/street'
TEX = ['yellow_brick', 'brick_wall_001', 'brick_wall_09', 'white_stucco', 'precast_stone_paving', 'asphalt_01', 'road_damaged_clean', 'clean_asphalt', 'concrete_pavement_02',
       'painted_metal_shutter', 'corrugated_iron_02', 'roof_slates_03', 'whitewashed_brick', 'rusty_painted_metal', 'green_metal_rust', 'red_brick', 'beige_wall_002',
       'yellow_bricks', 'brick_4', 'red_brick_03', 'medieval_red_brick', 'tarred_gravel']      # this row for street_paint.py, with several of the above
AC = ['Granite002B', 'Moss001', 'GraffitiSet001']
MODEL = ['utility_box_02', 'propane_tank', 'outdoor_table_chair_set_01', 'standing_chalkboard_01', 'potted_plant_01', 'modular_metal_gutter', 'exterior_aircon_unit', 'planter_box_01',
         'plastic_crate_02', 'wooden_crate_01', 'old_tyre', 'street_lamp_01', 'security_light', 'hand_truck', 'cardboard_box_01', 'Barrel_02', 'ladder_sectioned_01', 'shrub_04', 'weed_plant_02']

if __name__ == '__main__':
    with cf.ThreadPoolExecutor(8) as ex:
        for i, f in [(i, ex.submit(g, i)) for g, ids in ((F.tex, TEX), (F.ac, AC), (F.model, MODEL)) for i in ids]:
            try: f.result()
            except Exception as e: print('error', i, repr(e))
