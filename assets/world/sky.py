"""The evening sky over the street, for a sun at 10.5 degrees: computed air, the clouds of a photographed sky, and at the end of the side street the distance of the same photograph (Poly Haven "urban_street_04", CC0).
sky.py      -> web/areas/street/far/{sky,above}.webp, /tmp/world/sky.exr (all of it, as light for the bake and the pictures)"""
import json, math, os, sys
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates
import site_plan as SP, scene as SC

OUT = os.path.join(SP.SHOP.REPO, 'web', 'areas', 'street', 'far'); HDR = '/tmp/dl/street/hdri/urban_street_04_8k.hdr'; EXR = '/tmp/world/sky.exr'
KNIT = SC.SKY_KLUX / SC.HDR_SKY           # kilonits in one unit of the scan, which the pictures are coded in
SUN_EL = math.degrees(math.asin(-SC.LY.sun_dir()[1])); LUM = np.array([.2126, .7152, .0722])
STRIP, ABOVE = (-6.0, 16.5), (16.5, 90.0)
ROAD = 11.7                               # degrees from the scan's sun to the end of its road


def code(a): return np.clip(np.round(np.clip(a / 12, 0, 1) ** .25 * 255 + np.random.default_rng(1).uniform(-.5, .5, a.shape)), 0, 255).astype(np.uint8)


def smooth(x, a, b): t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)


def scan():
    """The photographed panorama, rows from the zenith down, its sun taken out and turned to the middle."""
    src = open(os.path.join(SP.SHOP.REPO, 'web', 'tools', 'street.py')).read().split('\na = read_hdr')[0]; ns = {}; exec(src, ns)
    a = ns['read_hdr'](HDR); L = a @ LUM.astype(np.float32); a *= np.minimum(1, 12 / np.maximum(L, 1e-6))[..., None]; return np.roll(a, -round(ns['SUN_AZ'] / 360 * a.shape[1]), 1)


def look(a, el, az):
    """The panorama `a` in given directions, degrees."""
    h, w = a.shape[:2]; y = np.clip((90 - el) / 180 * h - .5, 0, h - 1); x = (az + 180) / 360 * w - .5; return np.stack([map_coordinates(a[..., k], [y, x], order=1, mode='grid-wrap') for k in range(3)], -1)


def air(w=2048):
    """Clear air with the haze of a town in it, without the sun's disc: rows from the zenith down, the sun in the middle."""
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True); s = bpy.context.scene; wd = bpy.data.worlds.new('air'); s.world = wd; wd.use_nodes = True; t = wd.node_tree; t.nodes.clear(); n = t.nodes.new('ShaderNodeTexSky')
    n.sky_type = 'MULTIPLE_SCATTERING'; n.sun_disc = False; n.sun_elevation = math.radians(SUN_EL); n.sun_rotation = 0; n.air_density = 1; n.aerosol_density = 2.2; n.ozone_density = 1; n.altitude = 30
    b, o = t.nodes.new('ShaderNodeBackground'), t.nodes.new('ShaderNodeOutputWorld'); t.links.new(n.outputs[0], b.inputs[0]); t.links.new(b.outputs[0], o.inputs[0])
    c = bpy.data.cameras.new('c'); c.type = 'PANO'; c.panorama_type = 'EQUIRECTANGULAR'; k = bpy.data.objects.new('c', c); s.collection.objects.link(k); k.rotation_euler = (math.pi / 2, 0, 0); s.camera = k
    s.render.engine = 'CYCLES'; s.cycles.samples = 4; s.cycles.use_denoising = False; s.render.resolution_x, s.render.resolution_y = w, w // 2; s.view_settings.view_transform = 'Raw'; s.render.image_settings.file_format = 'OPEN_EXR'; s.render.image_settings.color_depth = '32'; s.render.filepath = '/tmp/world/air.exr'
    bpy.ops.render.render(write_still=True); i = bpy.data.images.load('/tmp/world/air.exr'); i.colorspace_settings.name = 'Non-Color'; a = np.empty(w * (w // 2) * 4, np.float32); i.pixels.foreach_get(a); a = a.reshape(w // 2, w, 4)[::-1, :, :3]
    x = np.unravel_index((a @ LUM).argmax(), a.shape[:2])[1]; return np.roll(a, w // 2 - x, 1)


def clouds(a):
    """How much brighter and paler than its surroundings the photographed sky is, taken from above its roofs and drawn out down to the horizon."""
    small = np.stack([np.asarray(Image.fromarray(a[..., k]).resize((2048, 1024), Image.BOX)) for k in range(3)], -1); el, az = grid(2048, 512, 0, 90); s = look(small, 90 - 38 * (1 - el / 90) ** 2.1, az); wide = np.stack([gaussian_filter(s[..., k], (60, 60), mode=('nearest', 'wrap')) for k in range(3)], -1)
    return np.clip(s / wide, .5, 2.2)


def grid(w, h, lo, hi): e = hi - (np.arange(h) + .5) / h * (hi - lo); return np.meshgrid(e, (np.arange(w) + .5) / w * 360 - 180, indexing='ij')


def main():
    a = scan(); A = air(); C = clouds(a); el, az = grid(2048, 1024, -90, 90)
    up = np.array([np.sin(np.radians(el)).clip(0) * np.cos(np.radians(el))])[0] * math.radians(180 / 1024) * math.radians(360 / 2048); A[el < 0] = 0; A *= SC.SKY_KLUX / KNIT / float(((A @ LUM) * up).sum())

    row = A[int(89 / 180 * 1024)]; ground = np.median(row, 0) * .2

    def sky(e, z):
        """Radiance of the open sky in units of the scan. Under the horizon lies a dim far ground."""
        b = look(A, np.maximum(e, .3), z); c = look2(C, np.maximum(e, 0), z); thick = 1 - .55 * np.exp(-np.maximum(e, 0) / 7); s = b * (1 + (c - 1) * thick[..., None] * 1.15); return s * smooth(e, -.4, .2)[..., None] + ground * smooth(-e, -.2, .4)[..., None]

    def look2(c, e, z): h, w = c.shape[:2]; y = np.clip((90 - e) / 90 * h - .5, 0, h - 1); x = (z + 180) / 360 * w - .5; return np.stack([map_coordinates(c[..., k], [y, x], order=1, mode='grid-wrap') for k in range(3)], -1)

    def whole(w, h, lo, hi):
        e, z = grid(w, h, lo, hi); s = sky(e, z)
        if lo >= 16: return s
        road = look(a, e, z + ROAD); there = (np.abs(z) < 5) & (np.abs(z) > 1.5) & (e > 12) & (e < 16); open_ = np.median(road[there] @ LUM); solid = 1 - smooth(road @ LUM, .28 * open_, .62 * open_); solid = np.maximum(solid, smooth(-e, -.2, .2)); m = solid * (1 - smooth(np.abs(z), 7, 10.5)) * (1 - smooth(e, 13, 16)) * smooth(e, -8, -4); haze = .008; return s * (1 - m[..., None]) + (road * (1 - haze) + s * haze) * m[..., None]
    strip = whole(8192, 512, *STRIP); top = whole(2048, 512, *ABOVE); size = 0
    for n, p in (('sky', strip), ('above', top)): f = f'{OUT}/{n}.webp'; Image.fromarray(code(p)).save(f, quality=92, method=6); size += os.path.getsize(f)
    all_ = whole(4096, 2048, -90, 90).astype(np.float32); save(all_)
    p = f'{OUT}/far.json'; j = json.load(open(p)) if os.path.exists(p) else {}; j['coding'] = 'fourth root of radiance / 12, in units of ../../../assets/sky/street.webp; the azimuth of the sun in the middle, clockwise to the right'; j['sky'] = [dict(file='sky.webp', elevation=list(STRIP)), dict(file='above.webp', elevation=list(ABOVE))]; json.dump(j, open(p, 'w'), indent=1)
    print(size // 1024, 'KB; brightness at the horizon opposite, zenith, beside the sun', *(round(float(all_[int((90 - e) / 180 * 2048), int((z + 180) / 360 * 4096) % 4096] @ LUM), 2) for e, z in ((2, 179), (89, 0), (SUN_EL, 3))))


def save(a):
    import bpy
    h, w = a.shape[:2]; i = bpy.data.images.new('sky', w, h, float_buffer=True, is_data=True); i.pixels.foreach_set(np.concatenate([a[::-1], np.ones((h, w, 1), np.float32)], -1).ravel()); i.file_format = 'OPEN_EXR'; i.filepath_raw = EXR; i.save()


def light():
    """That sky as the world of the scene that is open. The sun's lamp is apart."""
    import bpy
    s = bpy.context.scene; w = bpy.data.worlds.new('evening'); s.world = w; w.use_nodes = True; t = w.node_tree; t.nodes.clear(); i = bpy.data.images.load(EXR, check_existing=True); i.colorspace_settings.name = 'Non-Color'; n = t.nodes; co, e, bg, o, r = (n.new('ShaderNode' + k) for k in ('TexCoord', 'TexEnvironment', 'Background', 'OutputWorld', 'VectorRotate'))
    d = -SC.LY.sun_dir(); r.rotation_type = 'Z_AXIS'; r.inputs['Angle'].default_value = -math.atan2(-d[2], d[0]); e.image = i; bg.inputs[1].default_value = KNIT; t.links.new(co.outputs['Generated'], r.inputs['Vector']); t.links.new(r.outputs[0], e.inputs[0]); t.links.new(e.outputs[0], bg.inputs[0]); t.links.new(bg.outputs[0], o.inputs[0]); n.new('ShaderNodeMath').name = 'Backdrop'; return w      # the last is what the shop's cameras set


if __name__ == '__main__': main()
