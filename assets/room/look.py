"""Pictures of the room from the player's own camera, in the game's renderer.

    cd web && node tools/shot.mjs --serve 5990 &
    /opt/tr/bin/python assets/room/look.py OUT [set or view ...] [w=960] [samples=4] [fresh=1] [file=moment.bin] [port=5990,5991] [name=views]

Views are x, y, z, yaw, tilt, tall of the crane in web/src/app/camera.ts: yaw 0 looks north, pi/2 west, -pi/2 east.
Writes OUT/<view>.png and OUT/<set>N.jpg with the views of a set four at a time. Several ports share the work between several servers.
"""
import json, math, os, sys, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor
from PIL import Image, ImageDraw

P = math.pi
SETS = {
    'round': {f'round{k}': (0, .9, 0, k * P / 4 + .35, .62, 7.0) for k in range(8)},
    'mid': {
        'brick': (-2.4, 1.3, -3.7, .25, .30, 2.9), 'tiling': (1.7, 1.1, -3.7, -.25, .30, 2.4), 'stairs': (3.9, .9, -2.7, -.45, .40, 2.6), 'landing': (5.0, 1.3, -2.9, -.95, .35, 2.4),
        'part_w': (1.55, 1.4, 2.3, -P / 2 + .35, .25, 2.9), 'part_e': (1.65, 1.4, 2.3, P / 2 + .30, .25, 2.9), 'part_n': (1.6, 1.3, 1.3, 2.75, .30, 2.6), 'glass': (-3, 1.2, 2.7, -1.0, .30, 2.8),
        'front': (-6, 1.4, 1.6, P / 2, .20, 3.2), 'front_n': (-5.4, .9, -2.6, 2.1, .35, 2.4), 'east': (6, 1.2, .9, -P / 2 - .2, .25, 3.0), 'back': (4.6, .7, 2.3, -.9 + P, .45, 2.8),
        'south': (-1.6, 1.3, 3.7, P - .3, .25, 3.0), 'south_f': (-4.6, 1.0, 3.6, P + .35, .30, 2.6), 'column': (-1.2, 1.2, -.9, -.6, .30, 2.6), 'ply': (-.5, .6, 2.4, 2.6, .45, 2.4)},
    'near': {
        'n_tile': (1.6, 1.25, -3.73, -.4, .15, .8), 'n_edge': (-3.1, 2.0, -3.74, .4, .15, .9), 'n_dado': (3.3, 1.1, -3.74, -.3, .15, .9), 'n_bay': (1.6, 1.0, 1.6, P / 2, .15, 1.0), 'n_boxes': (1.6, 1.25, 1.25, 2.0, .3, .6),
        'n_top': (1.6, 3.1, 1.7, -1.2, .5, .9), 'n_door': (6, 2.0, -2.95, -P / 2 + .3, .15, 1.2), 'n_tread': (2.9, .5, -3.0, -.6, .5, .9), 'n_post': (3.85, 1.1, -2.2, -.5, .4, .7), 'n_floor': (-.2, 0, .6, .3, .7, 1.0),
        'n_colfoot': (-1.2, .15, -.8, -.7, .3, .7), 'n_sash': (-6.05, 1.4, 1.9, P / 2 - .3, .15, .9), 'n_handle': (-6.05, 1.1, -.2, P / 2, .15, .9), 'n_socket': (6, .45, -.62, -P / 2 + .2, .15, .5), 'n_chase': (-3.92, .7, 3.75, P + .3, .15, .8),
        'n_boards': (3.0, .1, 2.5, .3, .4, .8), 'n_rubble': (-3.2, .05, -3.3, .3, .5, 1.1), 'n_bucket': (1.5, .2, -3.0, .2, .45, .9), 'n_under': (4.9, .4, -2.3, -.2, .15, 1.1), 'n_ladder': (-.35, .7, -2.95, .6, .3, 1.5)},
}
HITS = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../web/takes/breaks.json')))
SETS['hits'] = {k: (*h['to'], h['yaw'], h['tilt'], h['tall']) for k, h in HITS.items()}     # after takes/breaks.mjs
SETS['close'] = {'c_' + k: (*h['to'], h['yaw'], h['tilt'], .22) for k, h in HITS.items()}
ALL = {k: v for s in SETS.values() for k, v in s.items()}


def shoot(port, out, opt, views, w, h):
    """One request to one shot server: the pictures of these views, and its closing line."""
    q = f"scene={'moment&file=' + opt['file'] if 'file' in opt else 'empty'}&samples={opt.get('samples', 4)}&view=" + ','.join('~' + '_'.join(f'{x:.4f}' for x in v) for v in views.values()) + ('&' + opt['q'] if 'q' in opt else '')
    a = dict(out=f'{out}/v{port}.png', q=q, w=w, h=h, **({'fresh': 1} if 'fresh' in opt else {}))
    log = urllib.request.urlopen(f'http://localhost:{port}/shot?' + urllib.parse.urlencode(a), timeout=1200).read().decode(); files = [l for l in log.splitlines() if l.endswith('.png') and l.startswith('/')]
    if len(files) != len(views): sys.exit(log)
    for f, k in zip(files, views): os.replace(f, f'{out}/{k}.png')
    return log.splitlines()[-1]


def main(out, *rest):
    opt = dict(a.split('=', 1) for a in rest if '=' in a); names = [a for a in rest if '=' not in a] or ['round', 'mid', 'near']
    w = int(opt.get('w', 960)); h = w * 5 // 8; os.makedirs(out, exist_ok=True); ports = opt.get('port', '5990').split(','); sets = {n: SETS[n] for n in names if n in SETS}
    single = {n: ALL[n] if n in ALL else tuple(map(float, n.split(','))) for n in names if n not in SETS}
    if single: sets[opt.get('name', 'views')] = single
    for name, views in sets.items():
        ks = list(views); parts = [{k: views[k] for k in ks[i * len(ks) // len(ports):(i + 1) * len(ks) // len(ports)]} for i in range(len(ports))]
        with ThreadPoolExecutor() as pool: done = list(pool.map(lambda a: shoot(a[0], out, opt, a[1], w, h), [(p, v) for p, v in zip(ports, parts) if v]))
        opt.pop('fresh', None); ims = []
        for k in ks: im = Image.open(f'{out}/{k}.png').convert('RGB'); ImageDraw.Draw(im).text((8, 6), k, fill=(255, 220, 90)); ims.append(im)
        if len(ims) > 1:
            for s in range(0, len(ims), 4):
                part = ims[s:s + 4]; S = Image.new('RGB', (1920, 1200 if len(part) > 2 else 600)); [S.paste(i.resize((960, 600), Image.LANCZOS), (k % 2 * 960, k // 2 * 600)) for k, i in enumerate(part)]; S.save(f'{out}/{name}{s // 4}.jpg', quality=92)
        print(name, *done)


if __name__ == '__main__': main(*sys.argv[1:])
