"""Downloads the CC0 scans the room is made from into /tmp/dl/room. Every source here is CC0 1.0."""
import concurrent.futures as cf, json, os, subprocess, sys, zipfile

DL = '/tmp/dl/room'
PH_TEX = {  # id: what it is used for
    'concrete_floor_worn_001': 'floor', 'concrete_floor_02': 'floor stains', 'scuffed_cement': 'floor, screed', 'garage_floor': 'floor wear',
    'dirty_concrete': 'floor, stall sills', 'concrete_wall_008': 'column', 'concrete_wall_007': 'column', 'granular_concrete': 'render, core faces',
    'rough_plasterbrick_05': 'cement render, adhesive', 'large_red_bricks': 'old brick', 'red_bricks_04': 'storefront brick', 'red_brick_plaster_patch_02': 'plaster residue on brick',
    'painted_plaster_wall': 'painted plaster', 'white_plaster_02': 'plaster', 'plaster_grey_04': 'new plaster', 'plastered_wall_04': 'drywall, skim', 'grey_plaster_03': 'old plaster relief',
    'peeling_painted_wall': 'flaking paint', 'hinoki_planks': 'framing timber', 'raw_plank_wall': 'framing timber', 'wood_planks': 'timber', 'brown_planks_09': 'old deck boards',
    'plywood': 'plywood', 'kitchen_wood': 'clear pine', 'wood_peeling_paint_weathered': 'painted frames', 'green_metal_rust': 'painted steel', 'blue_metal_plate': 'fire door',
    'rusty_painted_metal': 'railing', 'rusty_metal_04': 'steel wear', 'rusty_metal_sheet': 'galvanised', 'asphalt_04': 'road', 'asphalt_02': 'road cracks', 'concrete_pavement_02': 'pavement',
    'large_square_pattern_01': 'pavement', 'rough_linen': 'dust sheet', 'hessian_230': 'rubble bag', 'polystyrene': 'mineral wool base', 'raw_wooden_floor_01': 'bench top',
}
AC_TEX = ['SurfaceImperfections003', 'SurfaceImperfections013', 'SurfaceImperfections015', 'Fingerprints002', 'Smear008', 'Scratches003', 'Cardboard002', 'Cardboard004',
          'Leaking012A', 'Leaking014B', 'Leaking016A', 'Leaking018C', 'TreeEnd005', 'Paper001', 'Rust006', 'PaintedWood003', 'Plaster003', 'Chipboard006', 'Concrete034', 'Wood060', 'Sponge001']
PH_MODEL = ['Drill_01', 'measuring_tape_01', 'cement_bag', 'wooden_broom', 'dustpan', 'wooden_ladder', 'flood_lights', 'korean_fire_extinguisher_01', 'modified_thermos', 'crowbar_01',
            'handsaw_wood', 'pliers', 'screwdriver', 'trashbag', 'boombox', 'cleaner_tin_01', 'can_rusted', 'metal_toolbox', 'metal_stool_02', 'sledgehammer_01', 'covered_car', 'garden_gloves_01',
            'spray_paint_bottles', 'clipboard', 'street_lamp_01']
PH_HDRI = ['urban_street_04']


def get(url, out):
    if os.path.exists(out) and os.path.getsize(out) > 0: return True
    os.makedirs(os.path.dirname(out), exist_ok=True)
    r = subprocess.run(['curl', '-fsSL', '-m', '300', '--retry', '3', '-o', out + '.part', url])
    if r.returncode: print('failed', url); return False
    os.rename(out + '.part', out); return True


def api(id):
    p = f'{DL}/api/{id}.json'; get(f'https://api.polyhaven.com/files/{id}', p); return json.load(open(p))


def tex(id):
    j = api(id)
    for key, short in (('Diffuse', 'diff'), ('nor_gl', 'nor'), ('Rough', 'rough'), ('Displacement', 'disp'), ('AO', 'ao')):
        if key in j and '2k' in j[key]: get(j[key]['2k']['jpg']['url'], f'{DL}/tex/{id}/{short}.jpg')


def ac(id):
    z = f'{DL}/ac/{id}.zip'
    ok = any(get(f'https://ambientcg.com/get?file={id}_2K-{f}.zip', z) for f in ('JPG', 'PNG'))
    if ok and not os.path.isdir(z[:-4]):
        with zipfile.ZipFile(z) as f: f.extractall(z[:-4], [n for n in f.namelist() if n.lower().endswith(('.jpg', '.png')) and '..' not in n])


def model(id):
    j = api(id); g = j['gltf']['1k' if '1k' in j['gltf'] else '2k']['gltf']
    get(g['url'], f'{DL}/models/{id}/{id}.gltf')
    for k, v in g['include'].items(): get(v['url'], f'{DL}/models/{id}/{k}')


def hdri(id): get(api(id)['hdri']['4k']['hdr']['url'], f'{DL}/hdri/{id}.hdr')


if __name__ == '__main__':
    with cf.ThreadPoolExecutor(8) as ex:
        for f, ids in ((tex, PH_TEX), (ac, AC_TEX), (model, PH_MODEL), (hdri, PH_HDRI)):
            for id, fut in [(i, ex.submit(f, i)) for i in ids]:
                try: fut.result()
                except Exception as e: print('error', id, repr(e))
